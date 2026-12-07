//! Durable persistence for occurrence, custody, and minted-item checkpoint state.
//!
//! The on-disk representation stores domain descriptions, not ECS component snapshots:
//! authored occurrence whereabouts, custody links, and dynamic-mint identity/provenance/spec ids.
//! Loading installs those baselines and triggers the ordinary checkpoint-reset path, so the
//! checkpoint restore remains the single reconstruction authority.
//!
//! Placed runtime mints can be recreated from their saved description. In-flight mints that were
//! never admitted to the occurrence ledger are outside this horizon. `OwnedItems` remains a
//! quantity table; consumed occurrences round-trip but currently have no live producer.

use std::collections::BTreeMap;

use bevy::prelude::*;

pub use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::save_data::{
    PersistedCustody, PersistedMintedItem, PersistedOccurrence, PersistedWhereabouts,
};
use ambition_platformer2d_shared_tangle::lifecycle::{
    live_custody_rows, AuthoredOccurrences, CustodyBaseline, CustodyDurability, InCustodyOf,
    OccurrenceBaseline,
    OccurrenceWhereabouts, ResetToCheckpoint, RoomScopedEntity, SessionWorldMut,
};
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use ambition_platformer2d_shared_tangle::sim_id::SimId;

// The slots and the latch are the durable horizon's VOCABULARY, which the
// domains that join them name too; this module installs and orders them.
use ambition_platformer2d_shared_tangle::lifecycle::{
    DurableHorizonSet, DurableRestoreSet, SaveRestored,
};

/// Run condition of the [`DurableRestoreSet`] slots: the loaded save is not yet
/// applied. A read of rollback state, so a rewind to before the latch rose runs
/// the slots again.
fn the_save_waits_to_be_applied(restored: Option<Res<SaveRestored>>) -> bool {
    restored.is_some_and(|restored| !restored.0)
}

/// Adopt the lifecycle/occurrence domain from a loaded file.
///
/// The continuity the file holds: the ledger, custody and the mint recipes
/// keyed by them. The item domain's bag and purse are adopted by
/// `items::persist::restore_inventory_from_save`, beside the item state the file
/// actually restores.
pub fn adopt_occurrence_checkpoint_from_save(
    restored: Res<SaveRestored>,
    save: Res<AmbitionGameSave>,
    bodies: Query<
        &ambition_characters::actor::BodyWallet,
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    occurrences: Option<ResMut<AuthoredOccurrences>>,
    occurrence_baseline: Option<SessionWorldMut<OccurrenceBaseline>>,
    custody_baseline: Option<SessionWorldMut<CustodyBaseline>>,
    // Where an item domain keeps the recipes; absent, there is none to adopt.
    minted_baseline: Option<SessionWorldMut<ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>>,
) {
    // ⛔ THE POPULATION IS "EXACTLY ONE", NOT "AT LEAST ONE", AND THE SPELLING
    // IS `complete_durable_restore`'S ON PURPOSE. The completer raises the
    // latch only for one primary body with a wallet. A wider guard here adopts
    // the ledger on a population where the latch can never rise, so the write
    // repeats on every tick and overwrites the baselines the checkpoint commit
    // keeps. Held by
    // `a_population_the_restore_cannot_complete_on_is_written_to_by_nobody`.
    if restored.0 || bodies.single().is_err() {
        return;
    }
    let Some(occurrences) = occurrences else {
        return;
    };
    adopt_the_ledger(
        save.data(),
        occurrences,
        occurrence_baseline,
        custody_baseline,
    );
    if let Some(mut baseline) = minted_baseline {
        let recipes = mint_recipes_from_save(save.data());
        if **baseline != recipes {
            **baseline = recipes;
        }
    }
}

/// Read the durable save for the experience whose session is being
/// prepared. A candidate may belong to a different experience from
/// the live one. It must not read or overwrite the live experience's
/// save. Adoption installs the candidate's validated horizon.
/// A separate latched path handles a save loaded during a live session.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CandidateSave<'w> {
    /// Absent in a composition with no durable horizon. An empty horizon is
    /// the answer there.
    live: Option<Res<'w, AmbitionGameSave>>,
    /// Absent in an App that hosts one experience: the live save is its save.
    ownership: Option<ResMut<'w, ambition_persistence::save::SaveOwner>>,
    /// Absent in an App that persists nothing: no file is read.
    root: Option<Res<'w, ambition_persistence::PersistenceRoot>>,
}

impl CandidateSave<'_> {
    /// The durable horizon of a candidate session of `experience`, and the
    /// save value it was read from.
    pub fn horizon_of(&mut self, experience: &str) -> (CandidateDurableHorizon, PreparedFromSave) {
        let Some(live) = self.live.as_deref() else {
            return (CandidateDurableHorizon::default(), PreparedFromSave(None));
        };
        let save = match self.ownership.as_deref_mut() {
            None => live.data(),
            Some(ownership) => ambition_persistence::save::prepare_the_save_of(
                experience,
                ownership,
                live,
                self.root.as_deref().map(|root| root.0.as_path()),
            ),
        };
        (CandidateDurableHorizon::from_save(save), PreparedFromSave(Some(save.clone())))
    }
}

/// The save value used to prepare a candidate session.
///
/// Before adoption, compare it with the experience's current save.
/// If it changed, discard and rebuild the candidate instead of
/// repairing it or restoring the old save. Compare the entire save
/// so newly added construction inputs are not silently omitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PreparedFromSave(Option<ambition_persistence::save_data::AmbitionGameSaveData>);

impl PreparedFromSave {
    /// The frozen save used to prepare this candidate.
    pub fn data(&self) -> Option<&ambition_persistence::save_data::AmbitionGameSaveData> {
        self.0.as_ref()
    }

    /// A candidate built from `save`. `None`: a composition with no save.
    pub fn of(save: Option<ambition_persistence::save_data::AmbitionGameSaveData>) -> Self {
        Self(save)
    }

    /// Does `experience` get this same value if it is activated now?
    pub fn is_current(&self, world: &World, experience: &str) -> bool {
        let now = world.get_resource::<AmbitionGameSave>().and_then(|live| {
            match world.get_resource::<ambition_persistence::save::SaveOwner>() {
                None => Some(live.data()),
                Some(ownership) => {
                    ambition_persistence::save::the_save_of(experience, ownership, live)
                }
            }
        });
        self.0.as_ref() == now
    }
}

/// Durable state prepared as a value for one candidate session.
/// It is installed only after adoption; a refused candidate must
/// never modify the live session's occurrences or checkpoint state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CandidateDurableHorizon {
    occurrences: AuthoredOccurrences,
    custody: BTreeMap<SimId, SimId>,
    /// ⛔⛤ **THE SECOND DESCRIPTOR CANDIDATE CONSTRUCTION NEEDS — REVIEW FINDING
    /// 2.** A ledger row says WHERE a runtime-minted occurrence is; only this
    /// says WHAT it is. Carrying the first without the second made the candidate
    /// plan from B's whereabouts and A's descriptions.
    ///
    /// ⚠ **THE RULE IS NARROW, deliberately**: every durable value consumed in
    /// deciding whether candidate B's world can be CONSTRUCTED comes from B's
    /// horizon. `OwnedItemsBaseline`, the wallet and the rest do not participate
    /// in candidate room construction and are not pulled in here.
    minted: ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline,
    /// What the save says about the bodies of the first room (dead, provoked,
    /// cleared). The third value that construction reads from a save. It is
    /// not installed: the first room commit reads it and no resource holds it.
    fates: ambition_platformer2d_construction::PersistedFates,
}

impl CandidateDurableHorizon {
    /// Read the save into a value. Touches no resource.
    ///
    /// ⛔ THE SAVE OF THE CANDIDATE'S EXPERIENCE, which is not the live save
    /// while another experience plays. [`CandidateSave::horizon_of`] is the
    /// production caller.
    pub fn from_save(save: &ambition_persistence::save_data::AmbitionGameSaveData) -> Self {
        let (rows, custody, mints) = ledger_from_save(save);
        let mut occurrences = AuthoredOccurrences::default();
        occurrences.adopt_rows(rows);
        occurrences.adopt_mints(mints);
        Self {
            occurrences,
            custody,
            minted: mint_recipes_from_save(save),
            fates: ambition_platformer2d_construction::PersistedFates::from_save(save),
        }
    }

    /// What the commit of the candidate's first room reads for the fates of
    /// its bodies: the candidate's own save. No occurrence is scheduled to
    /// return, because the world-time schedule of a new session is empty.
    pub fn first_room_fates(&self) -> ambition_platformer2d_construction::PersistedFates {
        self.fates.clone()
    }

    /// What the candidate's construction reads to rebuild a runtime mint.
    pub fn minted(&self) -> &ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline {
        &self.minted
    }

    /// What the candidate's construction reads for `OccurrenceContinuity` —
    /// the candidate's own ledger, never the live session's.
    pub fn occurrences(&self) -> &AuthoredOccurrences {
        &self.occurrences
    }

    /// Make this horizon authoritative. Called by ADOPTION and by nothing else.
    ///
    /// It installs the ledger and gives back the checkpoint half, which is the
    /// candidate root's own state.
    ///
    /// ⛔ THE CHECKPOINT HALF IS NOT WRITTEN HERE. At this point the candidate
    /// root is not yet a `SessionRoot` and the outgoing root still is, so a
    /// write through "the live root" lands on the session that ends. The
    /// caller adopts the half with [`CandidateCheckpointBaselines::adopt_onto`]
    /// after the candidate's root is promoted.
    #[must_use = "the checkpoint half belongs on the candidate's root"]
    pub fn install(self, world: &mut bevy::prelude::World) -> CandidateCheckpointBaselines {
        let Self {
            occurrences,
            custody,
            minted,
            fates: _,
        } = self;
        if let Some(mut live) = world.get_resource_mut::<AuthoredOccurrences>() {
            *live = occurrences.clone();
        }
        CandidateCheckpointBaselines {
            occurrences,
            custody,
            minted,
        }
    }
}

/// The checkpoint half of a candidate's durable horizon: what a death after
/// the load restores to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CandidateCheckpointBaselines {
    occurrences: AuthoredOccurrences,
    custody: BTreeMap<SimId, SimId>,
    minted: ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline,
}

impl CandidateCheckpointBaselines {
    /// Write the half onto `root`, which must be a promoted `SessionRoot`.
    ///
    /// A baseline is written only where the root carries it. The checkpoint
    /// offers require their baselines on every root, so a composition that
    /// leaves an offer out has no baseline to write, and the restore pins
    /// nothing for that domain: absent is not empty.
    pub fn adopt_onto(self, world: &mut bevy::prelude::World, root: Entity) {
        use ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut_at;
        let Self {
            occurrences,
            custody,
            minted,
        } = self;
        if let Some(mut baseline) = session_world_component_mut_at::<OccurrenceBaseline>(world, root) {
            baseline.adopt(occurrences);
        }
        if let Some(mut baseline) = session_world_component_mut_at::<CustodyBaseline>(world, root) {
            baseline.adopt(custody);
        }
        if let Some(mut baseline) = session_world_component_mut_at::<
            ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline,
        >(world, root)
        {
            *baseline = minted;
        }
    }
}

/// The save's two ledgers, as plain maps. Pure: the half of `adopt_the_ledger`
/// that reads, split out so a candidate can have the value without the write.
fn ledger_from_save(
    data: &ambition_persistence::save_data::AmbitionGameSaveData,
) -> (
    BTreeMap<SimId, OccurrenceWhereabouts>,
    BTreeMap<SimId, SimId>,
    Vec<SimId>,
) {
    let ledger_rows: BTreeMap<SimId, OccurrenceWhereabouts> = data
        .occurrences()
        .iter()
        .map(|row| {
            (
                SimId::from_snapshot(row.id.clone()),
                match &row.whereabouts {
                    PersistedWhereabouts::InCustody => OccurrenceWhereabouts::InCustody,
                    PersistedWhereabouts::Placed { room, x, y } => OccurrenceWhereabouts::Placed {
                        room: room.clone(),
                        at: Vec2::new(*x as f32, *y as f32),
                    },
                    PersistedWhereabouts::Consumed => OccurrenceWhereabouts::Consumed,
                    PersistedWhereabouts::Spent => OccurrenceWhereabouts::Spent,
                },
            )
        })
        .collect();
    let held: BTreeMap<SimId, SimId> = data
        .custody()
        .iter()
        .map(|row| {
            (
                SimId::from_snapshot(row.occurrence.clone()),
                SimId::from_snapshot(row.custodian.clone()),
            )
        })
        .collect();

    // The rows the file marks as runtime mints (provenance, beside the row).
    let mints: Vec<SimId> = data
        .occurrences()
        .iter()
        .filter(|row| row.mint)
        .map(|row| SimId::from_snapshot(row.id.clone()))
        .collect();

    (ledger_rows, held, mints)
}

/// The save's mint rows, as recipes: how to remake each runtime mint the file
/// describes. Pure; read beside the ledger the rows are keyed by.
pub fn mint_recipes_from_save(
    data: &ambition_persistence::save_data::AmbitionGameSaveData,
) -> ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline {
    use ambition_platformer2d_shared_tangle::lifecycle::{MintedItemBaseline, MintedItemDescription};
    MintedItemBaseline::from_rows(
        data.minted_items()
            .iter()
            .map(|row| {
                (
                    SimId::from_snapshot(row.occurrence.clone()),
                    MintedItemDescription {
                        origin: ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic {
                            parent: SimId::from_snapshot(row.parent.clone()),
                            sequence: row.sequence,
                        },
                        held_item: row.held_item.clone(),
                        half_extent: MintedItemDescription::half_extent_of_row(row.half_extent),
                    },
                )
            })
            .collect(),
    )
}

/// The descriptions of every runtime mint that exists, as the durable save's
/// minted rows: the live ones, and the dormant ones (OW3).
///
/// The durable-horizon writer writes them in the same call as the occurrence
/// rows they are keyed by, so the save cannot hold a minted row for an
/// occurrence it does not hold. The item domain keeps the recipes.
///
/// An export of [`RetainedMintRecipes`] and nothing else (IR2). The rows were
/// once also the one record of a dormant mint's recipe, read back each time
/// they were rebuilt; no simulation reader reads them now.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MintedItemRows<'w, 's> {
    retained: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<'w, 's, ambition_platformer2d_shared_tangle::lifecycle::RetainedMintRecipes>>,
    // The recipes the rows were last encoded from, and the rows: a cache of
    // rollback state, not state.
    built: bevy::prelude::Local<'s, Option<(ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline, std::sync::Arc<Vec<ambition_persistence::save_data::PersistedMintedItem>>)>>,
}

impl MintedItemRows<'_, '_> {
    /// The minted rows of the retained recipes.
    ///
    /// ⭐ ENCODED ONLY WHEN THE RECIPES CHANGED (FI9), matched by allocation.
    /// A tick that moves an item but mints or retires none reuses the rows.
    pub fn rows(&mut self) -> std::sync::Arc<Vec<ambition_persistence::save_data::PersistedMintedItem>> {
        let recipes = self.retained.as_ref().map(|retained| retained.recipes().clone()).unwrap_or_default();
        if let Some((built_from, rows)) = self.built.as_ref() {
            if built_from.shares(&recipes) {
                return rows.clone();
            }
        }
        let rows: Vec<ambition_persistence::save_data::PersistedMintedItem> = recipes
            .rows()
            .filter_map(|(occurrence, description)| {
                let ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic { parent, sequence } = &description.origin else {
                    return None;
                };
                Some(ambition_persistence::save_data::PersistedMintedItem {
                    occurrence: occurrence.as_str().to_string(),
                    parent: parent.as_str().to_string(),
                    sequence: *sequence,
                    held_item: description.held_item.clone(),
                    half_extent: description.persisted_half_extent(),
                })
            })
            .collect();
        let rows = std::sync::Arc::new(rows);
        *self.built = Some((recipes, rows.clone()));
        rows
    }
}

fn adopt_the_ledger(
    data: &ambition_persistence::save_data::AmbitionGameSaveData,
    mut occurrences: ResMut<AuthoredOccurrences>,
    occurrence_baseline: Option<SessionWorldMut<OccurrenceBaseline>>,
    custody_baseline: Option<SessionWorldMut<CustodyBaseline>>,
) {
    let (ledger_rows, held, mints) = ledger_from_save(data);
    occurrences.adopt_rows(ledger_rows);
    occurrences.adopt_mints(mints);
    if let Some(mut baseline) = occurrence_baseline {
        baseline.adopt(occurrences.clone());
    }
    if let Some(mut baseline) = custody_baseline {
        baseline.adopt(held);
    }
}

/// Mark durable adoption complete and request the ordinary checkpoint resume.
///
/// This is the only global completion point. Domain adopters run before it and
/// touch only their own state; this system states that every adopter in the
/// chain has had its turn. Keeping the request here prevents an item or lifecycle
/// domain from becoming the coordinator for its siblings.
pub fn complete_durable_restore(
    mut restored: ResMut<SaveRestored>,
    save: Res<AmbitionGameSave>,
    ready_body: Query<
        &ambition_characters::actor::BodyWallet,
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    mut resets: MessageWriter<ResetToCheckpoint>,
) {
    if restored.0 || ready_body.single().is_err() {
        return;
    }
    restored.0 = true;
    let data = save.data();
    if !data.occurrences().is_empty()
        || !data.custody().is_empty()
        || !data.minted_items().is_empty()
    {
        resets.write(ResetToCheckpoint);
    }
}

/// Install the session's durable-save application/mirroring chain and the
/// slots other domains' adapters join. The generic runtime composes this with
/// each domain's own installation.
pub fn install_durable_save_horizon(app: &mut App) {
    crate::fact_horizon::install_fact_horizon(app);
    // ⭐ A NEW GAME'S FRESH-RUN STATE IS NOT RESET HERE. A New Game is a
    // checkpoint restore to the fresh baseline, so each domain's fresh-run
    // reducer runs in `CheckpointDomainApply`, on the confirmed-frame commit.
    // The mirrors below then copy the fresh live state into the wiped save.
    let sim = app.sim_schedule();
    // ⛔⛤ **THE LIVE→SAVE MIRRORS CROSS THE SAME ROLLBACK BOUNDARY AS THE STATE
    // THEY MIRROR.** They ran in top-level `Update` — once per FRAME — while
    // `AmbitionGameSave` is `rollback_resource_clone_checksum` and is compared
    // once per TICK. A rewind re-simulates ticks and does not replay `Update`, so
    // the same historical frame saw a different save: measured, 1 of 364 probed
    // checksum entries diverged and it was this one, with the replay xor CONSTANT
    // across frames 2, 3 and 4 while the first-pass xor moved every frame.
    //
    // ⚠ NO DISK I/O MOVES HERE. These three derive the save RESOURCE from live
    // simulation state and nothing else; autosave and the file write stay outside
    // the simulation. The layering is rollback-owned durable representation →
    // persistence projection → disk, and only the first hop is in this schedule.
    //
    // ⚠ `.chain()` is load-bearing rather than tidy: all three take
    // `ResMut<AmbitionGameSave>`, so an unordered set would leave their relative
    // order ambiguous, and an ambiguous order inside a rewinding schedule is
    // nondeterminism the checksum would then report as a desync.
    //
    // ⭐ AND THE VISIT COUNTER JOINS THEM, for the `ResMut<AmbitionGameSave>`
    // reason the `.chain()` note above gives. Its `.after` edge is the one thing
    // it needs beyond theirs: it fires on the tick a conversation OPENED, so
    // running before the opening would mean the edge is gone by the next tick and
    // the visit is never counted at all.
    //
    // ⛔ AND AFTER THE ITEM RESIDENCY CHAIN. The custody rows are read from
    // `InCustodyOf`, which is derived: a rollback load does not restore it, and
    // `project_custody_onto_residency` inserts it again through `Commands` each
    // tick. A mirror that ran before that projection read the value the latest
    // forward frame left, not the value of the frame being resimulated, and the
    // sync test saw the save's custody rows diverge after a release
    // (SAVE-DIVERGES-AFTER-RELEASE). The edge also brings the command flush.
    app.configure_sets(
        sim,
        (DurableHorizonSet::DomainMirror, DurableHorizonSet::SessionMirror)
            .chain()
            .after(ambition_platformer2d_shared_tangle::schedule::ResidencyStep::Project),
    );
    app.add_systems(sim, persist_occurrence_horizon_to_save.in_set(DurableHorizonSet::SessionMirror));
    // Host-side, before the autosave reads it (IR4).
    app.add_systems(
        Update,
        publish_durable_pose_overlay
            .run_if(ambition_platformer2d_core::world_state_is_confirmed)
            .before(ambition_persistence::save::autosave_sandbox_save),
    );
    #[cfg(feature = "dialogue")]
    app.add_systems(
        sim,
        count_the_dialogue_visit_when_a_conversation_opens
            // It counts the tick a conversation opens: none is live, nothing to count.
            .run_if(|conversation: Option<Res<ambition_conversation::ActiveConversation>>| {
                conversation.is_some_and(|conversation| conversation.is_live())
            })
            .after(ambition_platformer2d_actor::body::interact_ecs_actors_and_switches)
            .after(persist_occurrence_horizon_to_save)
            .in_set(DurableHorizonSet::SessionMirror),
    );
    // ⭐ THE SAVE IS APPLIED BY THE SIMULATION (BODY-BORN-ON-THE-TIMELINE,
    // 2026-10-03). The save, the latch and every value the chain writes are
    // rollback state, so a step that applies the file is an ordinary
    // deterministic step: a rewind past it restores the unapplied save and the
    // resimulation applies it again, on the same tick, to the same values. Two
    // peers with the same file apply it on the same tick, whether the body was
    // built before the timeline started or by it.
    //
    // ⛔ IT USED TO RUN IN `Update`, and that needed three guards to be safe:
    // a session-start gate (`Q135`) that waited for hydration, a check that no
    // save was applied over a live timeline, and a declared exception for the
    // compositions whose body is born on the timeline (where the gate had
    // nothing to wait for). All three are gone with the window.
    //
    // ⚠ AT THE HEAD OF THE GAMEPLAY ROOT, after the clock names the tick and
    // before the core step, so a conversation that opens on the first tick a
    // body exists finds the save applied (the visit counter's `!restored` guard
    // has nothing to drop).
    app.init_resource::<SaveRestored>()
        .configure_sets(
            sim,
            (
                DurableRestoreSet::Validate,
                DurableRestoreSet::Lifecycle,
                DurableRestoreSet::Domains,
                DurableRestoreSet::Complete,
            )
                .chain()
                // Every member returns at once when the latch is up, so the
                // slots run only while the save waits to be applied.
                .run_if(the_save_waits_to_be_applied)
                .in_set(ambition_platformer2d_shared_tangle::schedule::GameplaySimulationRoot)
                .after(ambition_platformer2d_shared_tangle::schedule::SimClockHead)
                .before(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::CoreSimulation,
                ),
        )
        .add_systems(
            sim,
            (
                // Lifecycle state first: the room/custody baseline must be present
                // before the load asks the ordinary checkpoint-resume road to act.
                adopt_occurrence_checkpoint_from_save.in_set(DurableRestoreSet::Lifecycle),
                // The completion point comes last: only now is the file fully
                // applied, and only now may a checkpoint resume be requested.
                complete_durable_restore.in_set(DurableRestoreSet::Complete),
            )
                .chain(),
        );
}

/// Count a dialogue visit on the tick its conversation opened. (sim)
///
/// ⛔⛤ THIS REPLACES AN INCREMENT IN `dispatch_pending_dialog_requests`, WHICH
/// RAN IN TOP-LEVEL `Update` AND LOST THE VISIT ON EVERY REWIND. Measured: an
/// `Update` write to this save is taken back by the restore, while the same
/// increment inside this schedule lands exactly once per tick across every
/// replay of that tick — `a_dialogue_visit_counted_from_update_is_taken_back_by_the_rewind`
/// and `an_increment_inside_the_tick_is_made_idempotent_by_the_restore` in
/// `game/ambition_app/tests/a_bag_changed_mid_window_reaches_the_save.rs`.
///
/// ⭐ THE RESTORE IS WHAT MAKES AN INCREMENT SAFE HERE, and that is the
/// non-obvious part. A resimulated tick does not add to the value the previous
/// run left: the snapshot puts the save back to its state before the tick, so
/// every replay adds one to the same base. The sibling mirrors above converge
/// because they DERIVE the save from sim state; this one converges for a
/// different reason, and needs no derivation.
///
/// ⚠ THE EDGE IS `opened_at == now`, NOT CHANGE DETECTION. A restore marks a
/// rollback-registered resource changed, so `Res::is_changed` fires every frame
/// under GGRS. The instance's opening tick is a pure function of rollback state
/// and names exactly one tick, so the same tick replayed re-fires it and no
/// other tick does.
///
/// ⚠ NO TIMELINE, NO VISIT. Without `SimTick` every frame would match
/// `opened_at == 0` and the count would climb forever. That is the degenerate
/// clock `ConversationInstanceId::opened_at` documents rather than a case to
/// support: a composition that cannot tell two visits apart has no visit edge.
/// Every shipped composition has the clock.
#[cfg(feature = "dialogue")]
pub fn count_the_dialogue_visit_when_a_conversation_opens(
    // `Option` because a composition may install the save without the
    // conversation domain, or the clock without either.
    conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    tick: Option<Res<ambition_time::SimTick>>,
    restored: Res<SaveRestored>,
    save: Option<ResMut<AmbitionGameSave>>,
) {
    // The siblings' guard, for the siblings' reason: before the latch the save is
    // still being applied from the file, and a visit written into it now is
    // written into a value the load is about to replace.
    if !restored.0 {
        return;
    }
    let (Some(conversation), Some(tick), Some(mut save)) = (conversation, tick, save) else {
        return;
    };
    // Each conversation that opened this tick is a visit in its own seat's history.
    for live in conversation.conversations().filter(|live| live.opened_at() == tick.0) {
        save.data_mut().increment_dialog_visit(live.history_seat(), live.dialogue_id());
    }
}

/// Publish where each item lying in a live room is now, for the save file
/// (IR4). The simulation's save holds each `Placed` row as of its last cut
/// (IR3); the writer joins these positions at output, so motion changes no
/// rollback value and the file still learns where things lie.
///
/// Host-side and confirmed-only: a prediction never reaches the overlay, so
/// it never reaches the disk. In the file's integer pixels, so a sub-pixel
/// move changes nothing.
pub fn publish_durable_pose_overlay(
    occurrences: Option<Res<AuthoredOccurrences>>,
    resting: ambition_held_items::RestingItemPoses,
    owner: Option<Res<ambition_persistence::save::SaveOwner>>,
    overlay: Option<ResMut<ambition_persistence::save::DurablePoseOverlay>>,
) {
    let (Some(occurrences), Some(owner), Some(mut overlay)) = (occurrences, owner, overlay) else {
        return;
    };
    let positions: ambition_persistence::save::PlacedPositions = resting
        .of(&occurrences)
        .into_iter()
        .flat_map(|(room, placed)| {
            placed.into_iter().map(move |(sim_id, at)| {
                (sim_id.as_str().to_owned(), (room.clone(), at.x.round() as i32, at.y.round() as i32))
            })
        })
        .collect();
    let next = ambition_persistence::save::DurablePoseOverlay::new(owner.current(), positions);
    if *overlay != next {
        *overlay = next;
    }
}

/// Mirror the current occurrence horizon into the save after restore completes. Writes are
/// value-compared so an unchanged horizon does not retrigger autosave.
///
/// ⭐ THE LEDGER ROWS ARE MIRRORED ONLY WHEN SOMETHING THEY DEPEND ON CHANGED
/// (FI9). The rows are a function of the ledger, the save they are compared
/// with, and the restorable set. When none of them changed since this system
/// last ran, the rows in the save are still right, and the walk over every
/// row (each dormant `Placed` row of every room that is not live) is skipped.
/// Measured before the gate: 6.1 ms a tick with 10,000 dormant rows, 65 µs with
/// none. The live custody rows are read from live bodies only, so they are
/// compared every tick.
///
/// ⛔ THE GATE ASKS WHETHER THE INPUTS ARE THE SAME VALUES, NOT WHETHER THEY WERE
/// WRITTEN (M2 cut C). It asked `is_changed()` of the ledger, the save and
/// `SaveRestored`. A rollback load writes all three on every resimulated
/// frame, so under a rollback host the gate opened on every frame and walked
/// every row: 10 ms a tick with 10,000 dormant rows in the sync test. The key
/// ([`OccurrenceMirrorKey`]) holds the ledger's shared rows and the save's
/// shared rows, so a load of unchanged rows matches it by allocation, and a
/// load of other rows does not.
///
/// Persist a custody relationship only when its owning domain can reconstruct that custody after
/// process restart. `ItemCustody` qualifies; transient body possession does not. Other occurrence
/// states cross the durable horizon directly.
#[allow(clippy::too_many_arguments)]
pub fn persist_occurrence_horizon_to_save(
    restored: Res<SaveRestored>,
    occurrences: Option<Res<AuthoredOccurrences>>,
    carried: Query<(&SimId, &InCustodyOf), With<RoomScopedEntity>>,
    custodians: Query<(&SimId, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    // The occurrences whose custody survives a process boundary, because the item
    // domain saves `ItemCustody` and applies it again on load.
    //
    // ⚠ THIS MATCHES THE COMPONENT, NOT THE `Held` VARIANT, and the two readings differ:
    // `ItemCustody` is an enum with `InWorld` as well as `Held { holder }`, so this set
    // also contains items lying on the ground. That is WIDER than the filter comment
    // below claims ("a hand it can reconstruct"), and wider is the safe direction — it
    // drops FEWER occurrence rows, so it cannot strand a `custody` or `minted_items` row
    // whose occurrence went missing. ⇒ Recorded rather than tightened: narrowing this to
    // `Held` would change what the save omits, which is a durability decision and not a
    // tidy-up. See `docs/planning/engine/item-custody-and-accounting.md`.
    durably_held: Query<&SimId, With<ambition_held_items::ItemCustody>>,
    // How to remake each runtime mint, which the item domain describes. Written
    // in the same call as the occurrence rows it is keyed by.
    mut minted: MintedItemRows,
    mut save: ResMut<AmbitionGameSave>,
    // The inputs the rows were last mirrored with: a cache of live inputs,
    // not state. A rewind that changes one is seen as a difference.
    mut mirrored_with: Local<Option<OccurrenceMirrorKey>>,
) {
    if !restored.0 {
        return;
    }
    let Some(occurrences) = occurrences else {
        return;
    };
    let restorable_now: std::collections::BTreeSet<SimId> = durably_held.iter().cloned().collect();
    let key_now = OccurrenceMirrorKey {
        ledger: occurrences.clone(),
        save_rows: save.data().occurrences_shared().clone(),
        restorable: restorable_now,
        // Encoded only when the item owner's retained recipes changed, so the
        // same allocation comes back on a quiet tick.
        minted_rows: minted.rows(),
        save_minted: save.data().minted_items_shared().clone(),
    };
    let rows_may_differ = mirrored_with.as_ref() != Some(&key_now);
    let rows: Option<Vec<PersistedOccurrence>> = rows_may_differ.then(|| {
        let restorable: std::collections::BTreeSet<&str> =
            key_now.restorable.iter().map(SimId::as_str).collect();
        occurrences
            .rows()
            // An `InCustody` row is a claim that something is holding this, and the
            // file may only make that claim about a hand it can reconstruct. Every
            // other whereabouts — `Placed`, `Consumed` — is a fact about the world
            // itself and crosses unconditionally.
            .filter(|(sim_id, whereabouts)| {
                !matches!(whereabouts, OccurrenceWhereabouts::InCustody)
                    || restorable.contains(sim_id.as_str())
            })
            .map(|(sim_id, whereabouts)| {
                PersistedOccurrence::new(
                    sim_id.as_str(),
                    match whereabouts {
                        OccurrenceWhereabouts::InCustody => PersistedWhereabouts::InCustody,
                        // The ledger's cut (IR3). Where a placed item in a live
                        // room is now reaches the file host-side, through
                        // `DurablePoseOverlay` (IR4), not this rollback value.
                        OccurrenceWhereabouts::Placed { room, at } => PersistedWhereabouts::Placed {
                            room: room.clone(),
                            // INTEGER pixels — see `PersistedWhereabouts::Placed`.
                            // A float would cost the save's `Eq` and make a NaN
                            // rewrite the file every frame forever.
                            x: at.x.round() as i32,
                            y: at.y.round() as i32,
                        },
                        OccurrenceWhereabouts::Consumed => PersistedWhereabouts::Consumed,
                        OccurrenceWhereabouts::Spent => PersistedWhereabouts::Spent,
                    },
                )
                .minted(occurrences.is_mint(sim_id))
            })
            .collect()
    });
    // ⭐⭐ **THE LIVE CUSTODY ROWS ASK THE RELATION, NOT THE SUBJECT'S DOMAIN.**
    // `InCustodyOf::durability` is stated by whichever producer wrote the row —
    // `Restored` for an item in a hand, `SessionOnly` for a rider, a limb or a
    // possession. This was `restorable`, i.e. *"does the subject carry
    // `ambition_held_items::ItemCustody`"*, which made a THIRD producer
    // non-durable by default and silently: the accepted-control writer map named
    // that risk in writing, and the field is the answer to it.
    //
    // ⚠ THE OCCURRENCE FILTER ABOVE STILL ASKS `restorable`, AND THE TWO
    // POPULATIONS ARE NOT THE SAME ONE. That filter runs over
    // `AuthoredOccurrences` ROWS, not over live entities, so an occurrence
    // recorded `InCustody` whose entity carries no `InCustodyOf` — an
    // inconsistent state, but one this function must not make worse — is kept by
    // the wider marker and would be DROPPED by the field. Dropping a save row is
    // the dangerous direction; see this parameter's own note.
    let durable: std::collections::BTreeSet<&str> = carried
        .iter()
        .filter(|(_, custody)| custody.durability == CustodyDurability::Restored)
        .map(|(sim_id, _)| sim_id.as_str())
        .collect();
    let custody: Vec<PersistedCustody> = live_custody_rows(&carried, &custodians)
        .into_iter()
        .filter(|(occurrence, _)| durable.contains(occurrence.as_str()))
        .map(|(occurrence, custodian)| {
            PersistedCustody::new(occurrence.as_str(), custodian.sim_id.as_str())
        })
        .collect();
    let data = save.data();
    // A minted row is kept only beside its occurrence row (the setter's rule),
    // so it is compared as the setter would keep it. Like the rows, only when
    // an input changed.
    let minted_rows: Option<Vec<PersistedMintedItem>> = rows.as_ref().map(|rows| {
        let known: std::collections::BTreeSet<&str> = rows.iter().map(|row| row.id.as_str()).collect();
        key_now
            .minted_rows
            .iter()
            .filter(|row| known.contains(row.occurrence.as_str()))
            .cloned()
            .collect()
    });
    let rows_differ = rows.as_ref().is_some_and(|rows| data.occurrences() != rows.as_slice());
    let minted_differ = minted_rows.as_ref().is_some_and(|minted| data.minted_items() != minted.as_slice());
    if rows_differ || minted_differ || data.custody() != custody {
        let rows = rows.unwrap_or_else(|| data.occurrences().to_vec());
        let minted_rows = minted_rows.unwrap_or_else(|| data.minted_items().to_vec());
        // ⛔ `data_mut()` ONLY PAST THE GUARD ABOVE. Reaching it derefs the
        // `ResMut`, which marks the resource changed whether or not the value
        // differs -- that is what the guard protects.
        save.data_mut().set_durable_horizon(rows, custody, minted_rows);
    }
    // The key holds the save's rows as they are now, after the write, so the
    // write does not open the gate on the next tick.
    *mirrored_with = Some(OccurrenceMirrorKey {
        save_rows: save.data().occurrences_shared().clone(),
        save_minted: save.data().minted_items_shared().clone(),
        ..key_now
    });
}

/// The inputs the save's occurrence rows were last mirrored with: the
/// ledger, the save's rows, and the restorable set. The ledger and the save's
/// rows are shared allocations, so a match is by allocation first and costs
/// nothing while they are unchanged.
pub struct OccurrenceMirrorKey {
    ledger: AuthoredOccurrences,
    save_rows: std::sync::Arc<Vec<PersistedOccurrence>>,
    restorable: std::collections::BTreeSet<SimId>,
    minted_rows: std::sync::Arc<Vec<PersistedMintedItem>>,
    save_minted: std::sync::Arc<Vec<PersistedMintedItem>>,
}

impl PartialEq for OccurrenceMirrorKey {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.save_rows, &other.save_rows)
            && std::sync::Arc::ptr_eq(&self.minted_rows, &other.minted_rows)
            && std::sync::Arc::ptr_eq(&self.save_minted, &other.save_minted)
            && self.ledger == other.ledger
            && self.restorable == other.restorable
    }
}

#[cfg(test)]
mod tests;
