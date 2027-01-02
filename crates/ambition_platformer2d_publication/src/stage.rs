//! Canonical prepared room construction.
//!
//! Every room lifecycle path prepares the same mutation-free
//! [`RoomConstructionPlan`] before it retires live entities. The plan freezes
//! target identity, authored geometry, resolved placement interpreters,
//! content-staged actor requests, catalogs, moving-platform starts, and the
//! expected authoritative roster. Startup, reset, ordinary transition, LDtk
//! hot reload, and snapshot reconstruction execute this one artifact.
//!
//! Snapshot reconstruction also executes this canonical construction plan; it
//! is not a second construction authority.

use std::collections::BTreeSet;

use bevy::ecs::entity::Entity;
use bevy::prelude::{Commands, Resource};

use super::transaction;
use crate::construction::{self as features, RoomFeatureConstructionPlan};
use ambition_platformer2d_construction::placements::PlacementLoweringRegistry;
use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
use ambition_platformer2d_world::platforms::MovingPlatformState;
use ambition_platformer2d_world::rooms::{RoomSet, RoomSpec};

/// Stable same-build identity for one prepared construction artifact.
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub struct RoomConstructionPlanId(String);

impl RoomConstructionPlanId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A content-bound construction identity with no local activation or session counters.
/// The operation and commit-time world facts must be checked separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PeerRoomConstructionIdentity {
    incoming: ambition_platformer2d_core::PeerContentIdentity,
    expected: ambition_platformer2d_core::PeerContentIdentity,
    data: u64,
}

impl PeerRoomConstructionIdentity {
    pub fn incoming_content(self) -> ambition_platformer2d_core::PeerContentIdentity { self.incoming }
    pub fn expected_content(self) -> ambition_platformer2d_core::PeerContentIdentity { self.expected }
    pub fn data_digest(self) -> u64 { self.data }
}

/// Why canonical room construction could not be prepared. Every variant is
/// detected before any live-room mutation.
#[derive(Clone, Debug, PartialEq)]
pub enum RoomConstructionError {
    UnknownRoom {
        room: String,
    },
    InvalidFeatures {
        room: String,
        reason: features::RoomFeatureConstructionError,
    },
    /// ⛔⛤ **THE LIVE GENERATION'S MECHANICS ARE ABSENT IN A COMPOSITION THAT
    /// OWES THEM.** A shell-routed session's rooms are rebuilt from the
    /// registries its generation was prepared against; falling back to whatever
    /// the App holds now rebuilds a live world out of a generation it was never
    /// prepared for. ⇒ A road that rebuilds a LIVE room refuses instead. See
    /// `ambition_platformer2d_construction::mechanics::GenerationMechanics::for_live_session`.
    LiveGenerationMechanicsMissing,
}

impl std::fmt::Display for RoomConstructionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownRoom { room } => {
                write!(f, "no room named `{room}` in the prepared RoomSet")
            }
            Self::InvalidFeatures { room, reason } => {
                write!(f, "room `{room}` construction is invalid: {reason}")
            }
            Self::LiveGenerationMechanicsMissing => write!(
                f,
                "this composition routes gameplay through a shell session, so its \
                 rooms are rebuilt from the generation's own registries — and \
                 `SessionMechanics` is absent. Rebuilding from the App's current \
                 registries would construct a world this session was never \
                 prepared for."
            ),
        }
    }
}

impl std::error::Error for RoomConstructionError {}

/// Last successfully scheduled room-construction commit.
///
/// This is developer evidence, not simulation authority: the active RoomSet and
/// spawned ECS entities remain authoritative. It lets diagnostics and tests join
/// a committed room to the exact immutable plan and root roster that produced it.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct LastRoomConstructionCommit {
    pub plan_id: RoomConstructionPlanId,
    pub room_id: String,
    pub authoritative_ids: BTreeSet<String>,
    pub moving_platform_count: usize,
}

/// What a committed room stamps on [`LastRoomConstructionCommit`] beyond its
/// receipt. A harness that builds a feature plan directly has no such identity
/// and passes `None`.
pub(crate) struct RoomCommitStamp {
    pub(crate) plan_id: RoomConstructionPlanId,
    pub(crate) room_id: String,
    pub(crate) moving_platform_count: usize,
}

/// Build one room's candidate population — INTO A WORLD THAT CAN HIDE ONE, and
/// into no other.
///
/// ⛔⛤ **THE PREREQUISITE AND THE ACTION IT AUTHORIZES HAVE ONE OWNER.** This is
/// ONE exclusive-world command: it consults `opening_refused` and applies its own
/// `CommandQueue` only if the opening decision was to proceed, so a world that
/// cannot hide a candidate performs ZERO candidate construction.
///
/// ⛔ **DO NOT QUEUE THE CONSTRUCTION ONTO THE CALLER'S `Commands` AGAIN.** Queued
/// behind `transaction::open`, an opening refusal cannot stop the commands
/// already sitting behind it — the roots get built, VISIBLY in the
/// filter-missing case, and cleaned up afterwards. A refusal that has to be
/// repaired is not a refusal, and the window is observable: component hooks and
/// lifecycle observers run during `queue.apply` even though no scheduled system
/// does. `verify_and_publish`'s retirement is the BACKSTOP, not the fix.
///
/// ⚠ Recipes gain no `World` access; only the queue's application point moved.
///
/// ⛔ A free function because the test harness calls it too — a harness holding
/// its own copy of this road is how an arm keeps passing after production stops
/// using it.
pub(crate) fn construct_room_candidate(
    commands: &mut Commands,
    publication: transaction::PublicationHandle,
    plan: &RoomFeatureConstructionPlan,
    session_scope: SessionSpawnScope,
    stamp: Option<RoomCommitStamp>,
    predicted: Option<BTreeSet<String>>,
    facts: crate::CommitFactsSource,
) {
    let plan = plan.clone();
    commands.queue(move |world: &mut bevy::prelude::World| {
        if transaction::opening_refused(world, publication) {
            // ⛔ BUILD NOTHING. Not "build, then retire".
            return;
        }
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let facts = match facts {
            // Read HERE, on the world this commit lands in — not with the
            // plan, which a replay commits again after the save has moved.
            // A publication that retires residents moves what must outlive
            // them at its cut (OW5: a live return timer's remainder); a room it
            // rebuilds in place is built from what that leaves.
            crate::CommitFactsSource::TheWorldAtTheCommit => {
                use ambition_platformer2d_construction::{CommitMoment, PersistedFates};
                let retiring: Vec<_> = world
                    .get::<transaction::PendingWorldReplacement>(publication.0)
                    .map(|pending| pending.outgoing_entities().into_iter().collect())
                    .unwrap_or_default();
                let moment = if retiring.is_empty() { CommitMoment::Now } else { CommitMoment::AfterRetiring(&retiring) };
                PersistedFates::saved_in(world).as_of(world, moment)
            }
            // ⛔ NOT THE WORLD. The session of this room is not live yet, so
            // the save and the schedule in the world are another session's.
            crate::CommitFactsSource::Stated(facts) => facts,
            crate::CommitFactsSource::AfterTheRestore(key) => {
                ambition_platformer2d_session::checkpoint::prospective_commit_fates(world, key)
            }
        };
        let receipt = {
            let mut inner = Commands::new(&mut queue, &*world);
            let receipt = (&plan).spawn(&mut inner, session_scope, &facts);
            // no platform VISUAL is spawned here any more. The commit installs
            // platform STATE (the receipt counts it); the picture is reconciled
            // by a render family from `MovingPlatformSet`, like every other room
            // feature. That is what let the visual adapter leave the actor
            // monolith at all — see `world::platforms`.
            //
            // ⛔ AND IT IS INSIDE THE AUTHORIZED BRANCH: a room that was refused
            // committed nothing, so it must not leave a record saying it did.
            if let Some(stamp) = stamp {
                inner.insert_resource(LastRoomConstructionCommit {
                    plan_id: stamp.plan_id,
                    room_id: stamp.room_id,
                    authoritative_ids: receipt.authoritative_ids().clone(),
                    moving_platform_count: stamp.moving_platform_count,
                });
            }
            receipt
        };
        queue.apply(world);
        if let Some(predicted) = predicted {
            debug_assert_eq!(
                receipt.authoritative_ids(),
                &predicted,
                "room construction execution diverged from its prepared root roster",
            );
        }
        if let Ok(mut entity) = world.get_entity_mut(publication.0) {
            entity.insert(transaction::PendingConstructionReceipt(receipt));
        }
    });
}

/// The one prepared artifact for a room's authoritative simulation contents.
#[derive(Clone)]
pub struct RoomConstructionPlan {
    id: RoomConstructionPlanId,
    data_digest: u64,
    /// The room this plan builds: the definition the published root seats.
    pub(crate) definition: ambition_platformer2d_world::rooms::LiveRoomDefinition,
    features: RoomFeatureConstructionPlan,
    platform_states: Vec<MovingPlatformState>,
    session_scope: SessionSpawnScope,
}

impl std::fmt::Debug for RoomConstructionPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoomConstructionPlan")
            .field("id", &self.id)
            .field("definition", &self.definition)
            .field("room", &self.features.room().id)
            .field(
                "expected_authoritative_ids",
                self.features.expected_authoritative_ids(),
            )
            .field("platform_count", &self.platform_states.len())
            .field("session_scope", &self.session_scope)
            .finish()
    }
}

impl RoomConstructionPlan {
    /// Prepare the room `definition` from already-borrowed services. This is
    /// the system-facing seam used by activation, reset, transition, hot
    /// reload and prefetch. A hot reload passes a definition of its candidate
    /// set; a definition a source resolved needs no set at all.
    pub fn prepare_definition(
        definition: ambition_platformer2d_world::rooms::LiveRoomDefinition,
        placement_lowering: &PlacementLoweringRegistry,
        content_staging: &features::RoomContentStagingRegistry,
        boss_rows: Option<&dyn ambition_platformer2d_construction::RoleRowPlanner>,
        session_scope: SessionSpawnScope,
        // ⛔ WHO EXISTS AND WHAT THEY LOOK LIKE RIDE HERE. This signature used to
        // take the character catalog and the authored sheets as two more
        // positional arguments and pass them straight down, while three other
        // authorities from the SAME snapshot arrived on this one value. See
        // [`features::ActorConstructionContext::characters`].
        construction: features::ActorConstructionContext<'_>,
    ) -> Result<Self, RoomConstructionError> {
        let spec = definition.spec();
        let feature_plan = RoomFeatureConstructionPlan::prepare(
            spec,
            placement_lowering,
            content_staging,
            boss_rows,
            construction,
        )
        .map_err(|reason| RoomConstructionError::InvalidFeatures {
            room: spec.id.clone(),
            reason,
        })?;
        let platform_states =
            ambition_platformer2d_world::platforms::moving_platforms_for_room(spec);
        let data_digest = construction_data_digest(spec, &feature_plan, &platform_states);
        let id = construction_plan_id(&feature_plan, data_digest);
        Ok(Self {
            id,
            data_digest,
            definition,
            features: feature_plan,
            platform_states,
            session_scope,
        })
    }

    pub fn id(&self) -> &RoomConstructionPlanId {
        &self.id
    }

    /// Bind the retained data to stated content before offering it to a peer.
    pub fn peer_identity(&self) -> Option<PeerRoomConstructionIdentity> {
        let scope = self.features.construction().scope();
        let incoming = scope.incoming().peer_content().filter(|content| content.is_stated())?;
        let expected = scope.expected_live().peer_content().filter(|content| content.is_stated())?;
        Some(PeerRoomConstructionIdentity { incoming, expected, data: self.data_digest })
    }

    /// The room this plan builds.
    pub fn definition(&self) -> &ambition_platformer2d_world::rooms::LiveRoomDefinition {
        &self.definition
    }

    pub fn content_scope(&self) -> &ambition_platformer2d_shared_tangle::construction::ConstructionScope {
        self.features.construction().scope()
    }

    pub fn room_id(&self) -> &str {
        &self.features.room().id
    }

    pub fn spec(&self) -> &RoomSpec {
        self.features.room()
    }

    /// Whether a currently installed room definition is byte-for-byte the
    /// authored spec this plan prepared. This rejects a same-id hot reload from
    /// committing a stale in-flight transition.
    pub fn matches_room_spec(&self, candidate: &RoomSpec) -> bool {
        let prepared =
            serde_json::to_vec(self.spec()).expect("prepared RoomSpec must remain serializable");
        let current =
            serde_json::to_vec(candidate).expect("candidate RoomSpec must remain serializable");
        prepared == current
    }

    pub fn platform_states(&self) -> &[MovingPlatformState] {
        &self.platform_states
    }

    /// ⚠ Not `pub`: every caller is in this file. `RoomConstructionPlan` is a
    /// public type, so a public accessor on it is public API whether or not
    /// anyone outside uses it.
    fn predicted_authoritative_ids(&self) -> &BTreeSet<String> {
        self.features.expected_authoritative_ids()
    }

    /// Check the mutable inputs used to construct this destination.
    pub fn continuity_change(&self,
        outlook: &ambition_platformer2d_shared_tangle::lifecycle::RoomOccurrenceOutlook,
        minted: Option<&ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>,
    ) -> String {
        self.features.continuity_change(outlook, minted)
    }

    pub fn matches_continuity(&self,
        outlook: &ambition_platformer2d_shared_tangle::lifecycle::RoomOccurrenceOutlook,
        minted: Option<&ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>,
    ) -> bool {
        self.features.matches_continuity(outlook, minted)
    }

    /// Check the world flags this destination's `present_when` records read.
    pub fn matches_presence(&self, world_flags: Option<&dyn Fn(&str) -> bool>, party: Option<&ambition_characters::control::SessionParticipants>) -> bool {
        self.features.matches_presence(world_flags, party)
    }

    /// The occurrence outlook read during preparation, for inspection.
    /// Reuse checks the consumed dependencies with `matches_continuity`.
    pub fn occurrence_outlook(
        &self,
    ) -> &ambition_platformer2d_shared_tangle::lifecycle::RoomOccurrenceOutlook {
        self.features.occurrence_outlook()
    }

    pub fn content_staged_names(&self, near: impl Fn(f32) -> bool) -> Vec<String> {
        self.features.content_staged_names(near)
    }

    /// Rebuild one authored authoritative root through this plan's frozen
    /// interpreter/catalog decisions.
    pub fn respawn_authoritative_entity(
        &self,
        commands: &mut Commands,
        facts: &ambition_platformer2d_construction::PersistedFates,
        authored_id: &str,
    ) -> bool {
        self.features
            .respawn_authoritative_entity(commands, self.session_scope, facts, authored_id)
    }

    /// Rebuild one PLANNED root by its stable identity — the only form that can
    /// name a derived row like a giant's hand (`SimId::spawned`), which no
    /// authored-id spelling reaches.
    pub fn respawn_authoritative_sim_id(
        &self,
        commands: &mut Commands,
        facts: &ambition_platformer2d_construction::PersistedFates,
        sim_id: &ambition_platformer2d_shared_tangle::sim_id::SimId,
    ) -> bool {
        self.features
            .respawn_authoritative_sim_id(commands, self.session_scope, facts, sim_id)
    }

    pub fn session_scope(&self) -> SessionSpawnScope {
        self.session_scope
    }

    /// Enqueue the prepared room contents without changing active-room
    /// resources. Session startup uses this after those resources are installed.
    ///
    /// This is the room transaction boundary. Everything the room is made of is queued
    /// between [`transaction::open`] and [`transaction::close`], so the verification that
    /// publishes `RoomLoaded` runs after ALL of it: the feature families, the planned roots,
    /// the planned relationships, the moving-platform bodies, and the last-commit receipt.
    ///
    /// The bracket sits HERE rather than inside the feature plan because the
    /// feature plan does not know when the room is complete — it is one
    /// participant. When it owned the bracket, the platform bodies and the
    /// commit receipt below were queued after its verification had already run
    /// and published, so `RoomLoaded` described a room that was still being
    /// built.
    ///
    /// ⚠ **THE CALLER DECLARES WHAT HAPPENS TO THE RECEIPT.** A caller that
    /// drops the handle says [`transaction::PublicationRetention::UntilTheVerdictIsRecorded`]
    /// and the publication ends with its verdict; a caller that will ask
    /// `publication_succeeded` later says `UntilOwnerRetires` and owes a
    /// [`transaction::retire_publication`].
    pub fn spawn_contents(
        &self,
        commands: &mut Commands,
        retention: transaction::PublicationRetention,
        facts: crate::CommitFactsSource,
    ) -> transaction::PublicationHandle {
        let publication = transaction::begin_publication(
            commands,
            self.room_id().to_string(),
            self.features.construction_transactions(self.session_scope),
            retention,
        );
        self.spawn_contents_for(publication, commands, self.session_scope, facts);
        publication
    }

    /// As [`Self::spawn_contents`], into a publication the caller already began
    /// — which is how `replace_live_world` gets its staged world onto the SAME
    /// publication the transaction will verify.
    ///
    /// `session_scope` is the plan's own scope, or that scope with the live
    /// room the publication will mint: a plan is prepared per room and reused
    /// across visits, so the instance is a fact of the publication.
    fn spawn_contents_for(
        &self,
        publication: transaction::PublicationHandle,
        commands: &mut Commands,
        session_scope: SessionSpawnScope,
        facts: crate::CommitFactsSource,
    ) {
        // The room declares what it will rebuild before it creates candidates.
        transaction::open(commands, publication, &self.features, session_scope);
        // The exclusive-world construction command checks the opening record
        // before creating candidates. Roots remain hidden until admission;
        // a refusal preserves the current live room and its residents.
        construct_room_candidate(
            commands,
            publication,
            &self.features,
            session_scope,
            Some(RoomCommitStamp {
                plan_id: self.id.clone(),
                room_id: self.room_id().to_string(),
                moving_platform_count: self.platform_states.len(),
            }),
            Some(self.predicted_authoritative_ids().clone()),
            facts,
        );
        transaction::close(commands, publication, &self.features, session_scope);
    }

    /// Replace the live world with this prepared room, IF the room verifies.
    ///
    /// ⛔⛤ **THIS IS THE A10 BOUNDARY, AND AS OF 2026-09-14 IT KEEPS ITS
    /// PROMISE.** Its doc used to end: *"Collapsing the pair here does NOT
    /// remove the destructive window; it gives it one address. A10's stronger
    /// last-good-world guarantee is the fix … and when it lands it lands HERE."*
    /// It landed here. Nothing below changes the live world:
    ///
    /// ```text
    /// stage the whole replacement off to the side   (PendingWorldReplacement)
    ///   -> build the room as HIDDEN CANDIDATES      (spawn_contents)
    ///   -> declare what publication would do        (superseding / retiring)
    ///   -> PROJECT and VALIDATE that world          (verify_projected_roster)
    ///        refusal   -> candidates dropped, staged world dropped, N untouched
    ///        admission -> publish candidates, THEN sweep N and publish its state
    /// ```
    ///
    /// ⚠ **THE OUTGOING ROOM IS STILL STANDING WHILE THE CANDIDATE IS BUILT**,
    /// and that is deliberate rather than tolerated: it is what the candidate is
    /// being validated AGAINST. Two rooms' worth of bodies coexist for the length
    /// of one command flush, which no SCHEDULED system can observe — the same
    /// bound `publish_candidate` states, and the same reason the old order could
    /// be described as safe.
    ///
    /// `next_rooms` is `Some` when the caller is replacing the ROOM SET as well
    /// as the active room — a hot reload rebuilds the set from re-read content; a
    /// transition walks within the set it already has.
    ///
    /// `arrivals` contains all bodies that enter the destination together.
    /// The publication checks the complete batch before it retires anything.
    /// Arrival bodies are excluded from `outgoing`. `carry_bodies` can exempt
    /// other survivors that do not need an arrival reset.
    ///
    /// `replaces` is the live room this publication replaces: the room the
    /// crossing body is in. Its root receives the new geometry, and the
    /// publication mints the next instance. The staged occupants are stamped
    /// with that next instance, so they never carry the room they replace.
    ///
    /// ⛔ **A CALLER MUST NOT READ THE LIVE GEOMETRY OR ROOM SET AFTER CALLING
    /// THIS AND EXPECT THE NEW ROOM.** It has not been written yet and may never
    /// be. Read the plan instead — [`Self::spec`] and `next_rooms` are the same
    /// values, named at their source.
    pub fn replace_live_world<'a>(
        &self,
        commands: &mut Commands,
        outgoing: impl IntoIterator<Item = (Entity, bool)> + 'a,
        carry_bodies: impl IntoIterator<Item = Entity>,
        next_rooms: Option<RoomSet>,
        arrivals: impl IntoIterator<Item = transaction::StagedArrival>,
        succession: Option<transaction::LiveRoomSuccession>,
        // The other live rooms this publication retires whole: a whole-session
        // restart's. Empty for every other publication.
        retires_beside: Vec<ambition_platformer2d_world::rooms::LiveRoomInstance>,
    ) -> transaction::PublicationHandle {
        self.replace_live_world_restoring(
            commands,
            outgoing,
            carry_bodies,
            next_rooms,
            arrivals,
            succession,
            retires_beside,
            None,
        )
    }

    /// [`Self::replace_live_world`] for a crossing that may be checkpoint
    /// restore `restore`. Its room is built from the facts the restore's
    /// consequences will leave (`CommitFactsSource::AfterTheRestore`), and the
    /// publication runs those consequences when its verdict accepts the room,
    /// before the room it replaces is retired
    /// (`session::checkpoint::run_restore_consequences`). A refused room ran
    /// none of them.
    #[allow(clippy::too_many_arguments)]
    pub fn replace_live_world_restoring<'a>(
        &self,
        commands: &mut Commands,
        outgoing: impl IntoIterator<Item = (Entity, bool)> + 'a,
        carry_bodies: impl IntoIterator<Item = Entity>,
        next_rooms: Option<RoomSet>,
        arrivals: impl IntoIterator<Item = transaction::StagedArrival>,
        succession: Option<transaction::LiveRoomSuccession>,
        retires_beside: Vec<ambition_platformer2d_world::rooms::LiveRoomInstance>,
        restore: Option<ambition_platformer2d_session::checkpoint::CheckpointOperationKey>,
    ) -> transaction::PublicationHandle {
        self.stage_live_world(
            commands,
            outgoing,
            carry_bodies,
            next_rooms,
            arrivals,
            succession,
            retires_beside,
            restore,
            false,
        )
    }

    /// [`Self::replace_live_world`] for one room of a sequence that publishes
    /// all or none. The verdict waits for the owner of the sequence: a room
    /// that passes promotes nothing until the owner calls
    /// [`transaction::commit_held_publication`] or
    /// [`transaction::refuse_held_publication`].
    #[allow(clippy::too_many_arguments)]
    pub fn replace_live_world_held<'a>(
        &self,
        commands: &mut Commands,
        outgoing: impl IntoIterator<Item = (Entity, bool)> + 'a,
        carry_bodies: impl IntoIterator<Item = Entity>,
        next_rooms: Option<RoomSet>,
        arrivals: impl IntoIterator<Item = transaction::StagedArrival>,
        succession: Option<transaction::LiveRoomSuccession>,
        retires_beside: Vec<ambition_platformer2d_world::rooms::LiveRoomInstance>,
    ) -> transaction::PublicationHandle {
        self.stage_live_world(
            commands,
            outgoing,
            carry_bodies,
            next_rooms,
            arrivals,
            succession,
            retires_beside,
            None,
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn stage_live_world<'a>(
        &self,
        commands: &mut Commands,
        outgoing: impl IntoIterator<Item = (Entity, bool)> + 'a,
        carry_bodies: impl IntoIterator<Item = Entity>,
        next_rooms: Option<RoomSet>,
        arrivals: impl IntoIterator<Item = transaction::StagedArrival>,
        succession: Option<transaction::LiveRoomSuccession>,
        retires_beside: Vec<ambition_platformer2d_world::rooms::LiveRoomInstance>,
        restore: Option<ambition_platformer2d_session::checkpoint::CheckpointOperationKey>,
        held: bool,
    ) -> transaction::PublicationHandle {
        // Collected HERE rather than inside the staged closure: the roster comes
        // from the caller's own query, which cannot outlive this call.
        let arrivals: Vec<_> = arrivals.into_iter().collect();
        let carry_bodies: BTreeSet<_> = carry_bodies.into_iter()
            .chain(arrivals.iter().map(|arrival| arrival.subject)).collect();
        let outgoing: Vec<(Entity, bool)> = outgoing
            .into_iter()
            .filter(|(entity, _)| !carry_bodies.contains(entity))
            .collect();
        let mut pending = transaction::PendingWorldReplacement::new(
            outgoing,
            next_rooms,
            self.definition.clone(),
            self.spec().world.clone(),
            self.platform_states.clone(),
        );
        // ⛔ THE ARRIVING BODY IS A PUBLICATION EFFECT LIKE THE REST. A
        // transition that places it before the verdict leaves a refused player
        // standing at the coordinates of a room that does not exist.
        pending = pending.arriving(arrivals);
        pending = pending
            .replacing(succession)
            .retiring_beside(retires_beside)
            .restoring(restore)
            .holding(held);
        let publishes_as = pending.publishes_as();
        // ⛔ **ON THE PUBLICATION ITSELF, and inserted BEFORE the transaction
        // opens**, because `transaction::open` READS it: the identities standing
        // on the outgoing bodies are what the transaction declares it is RETIRING,
        // and a declaration made after the baseline is captured would be a claim
        // about a world nobody looked at. Being ON the publication is what makes
        // `staged world(P)` and `baseline(P)` the same P by construction rather
        // than by a search that could find somebody else's.
        let publication = transaction::begin_publication(
            commands,
            self.room_id().to_string(),
            self.features.construction_transactions(self.session_scope),
            // ⛔ A WORLD REPLACEMENT ALWAYS HAS AN OWNER. Every caller of
            // `replace_live_world` reads this verdict — the transition finalizes
            // behind it, the hot reload and the reset queue their effects behind
            // it — so the receipt stands until that owner retires it.
            transaction::PublicationRetention::UntilOwnerRetires,
        );
        commands.entity(publication.0).insert(pending);
        let scope = self.session_scope.in_room(publishes_as);
        if matches!(succession, Some(transaction::LiveRoomSuccession::Join { .. })) {
            // The joined room is built and live, so this publication builds
            // nothing: the same transactions, an empty roster.
            let nothing = self.features.emptied();
            transaction::open(commands, publication, &nothing, scope);
            construct_room_candidate(
                commands,
                publication,
                &nothing,
                scope,
                None,
                Some(BTreeSet::new()),
                crate::CommitFactsSource::TheWorldAtTheCommit,
            );
            transaction::close(commands, publication, &nothing, scope);
        } else {
            // A room of the session that plays: its save is the live save, as
            // a restore's consequences will leave it.
            self.spawn_contents_for(
                publication,
                commands,
                scope,
                match restore {
                    Some(key) => crate::CommitFactsSource::AfterTheRestore(key),
                    None => crate::CommitFactsSource::TheWorldAtTheCommit,
                },
            );
        }
        publication
    }

}

/// Identity of the exact retained data, independent of local activation history.
fn construction_data_digest(
    spec: &RoomSpec,
    features: &RoomFeatureConstructionPlan,
    platforms: &[MovingPlatformState],
) -> u64 {
    let data = ambition_platformer2d_core::snapshot::canonical::encode(&(spec, platforms))
        .expect("room construction data must serialize");
    ambition_platformer2d_core::snapshot::PeerDigest::in_domain("room-construction-data-v1")
        .bytes(&data)
        .u64(features.semantics_digest().expect("retained construction services must serialize"))
        .finish()
}

/// The local key adds activation bindings to the same retained data identity.
fn construction_plan_id(
    features: &RoomFeatureConstructionPlan,
    data_digest: u64,
) -> RoomConstructionPlanId {
    let scope = features.construction().scope();
    let binding = |binding: ambition_platformer2d_shared_tangle::construction::ContentBinding| (
        binding.content_epoch().map(|epoch| epoch.0),
        binding.peer_content().map(|content| *content.as_bytes()),
    );
    let bindings = ambition_platformer2d_core::snapshot::canonical::encode(&(
        binding(scope.incoming()), binding(scope.expected_live()),
    )).expect("content bindings must serialize");
    let hash = ambition_platformer2d_core::snapshot::PeerDigest::in_domain("room-construction-plan-v3")
        .u64(data_digest).bytes(&bindings).finish();
    RoomConstructionPlanId(format!("room-plan:{hash:016x}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::construction::ContentBinding;
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomScopedEntity};

    fn empty_spec(id: &str) -> RoomSpec {
        RoomSpec::new(
            id,
            ae::World::new(
                id,
                ae::Vec2::new(640.0, 480.0),
                ae::Vec2::new(96.0, 96.0),
                Vec::new(),
            ),
        )
    }

    /// THE FIXTURE CAST, because every body is built from a character (AC6)
    /// and a placement that names none is refused at construction.
    ///
    /// `'static`: `ActorConstructionContext` BORROWS the cast, so a per-test
    /// local would not outlive the plan it is handed to.
    fn fixture_cast() -> &'static ambition_characters::prepared::PreparedCharacterRegistry {
        static CAST: std::sync::OnceLock<ambition_characters::prepared::PreparedCharacterRegistry> =
            std::sync::OnceLock::new();
        CAST.get_or_init(|| {
            let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
            // `npc_giant_gnu_hands` is minted by `giant_cluster_rows` for the two
            // limb rows, so a cast without it refuses the whole giant cluster.
            // A boss is an instance of its character: the fixture boss
            // resolves to the clockwork warden's profile, which names this one.
            for id in ["combatant", "npc_giant_gnu_hands", "npc_clockwork_warden"] {
                let mut definition =
                    ambition_characters::actor::definition::CharacterDefinition::new(
                        id, id, "test",
                    )
                    .with_locomotion(
                        ambition_characters::actor::CharacterLocomotion {
                            run_speed: 155.0,
                            ..Default::default()
                        },
                    );
                definition.vitals.max_health = Some(4);
                let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
                    definition,
                    &ambition_characters::prepared::CharacterBindings::default(),
                );
                registry.insert_prepared(finalized.prepared);
            }
            registry
        })
    }

    fn prepare(sprite_content: &ambition_sprite_sheet::SpriteContent, spec: RoomSpec) -> Result<RoomConstructionPlan, RoomConstructionError> {
        let recipes = ambition_platformer2d_construction::engine_construction_registry();
        let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
        let sheets = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let schemas = ambition_platformer2d_shared_tangle::construction::ConstructionSchemaCatalog::default();
        RoomConstructionPlan::prepare_definition(ambition_platformer2d_world::rooms::LiveRoomDefinition::standalone(spec),
            &PlacementLoweringRegistry::default(),
            &features::RoomContentStagingRegistry::default(),
            None,
            SessionSpawnScope::UNSCOPED,
            features::ActorConstructionContext::new(&sprite_content, &recipes, &catalog, &sheets, ambition_characters::held_items::test_held_items(), ContentBinding::content_unstated(Default::default()),
            )
                .with_prepared(fixture_cast()).with_construction_schemas(&schemas),
        )
    }

    #[test]
    fn equivalent_room_construction_has_stable_identity() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let a = prepare(&sprite_content, empty_spec("same")).expect("first plan");
        let b = prepare(&sprite_content, empty_spec("same")).expect("second plan");
        assert_eq!(a.id(), b.id());
        assert_eq!(
            a.predicted_authoritative_ids(),
            b.predicted_authoritative_ids()
        );
    }

    #[test]
    fn staged_position_and_health_change_identity_with_the_same_room_and_summary() {
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let spec = empty_spec("staged-payload");
        let recipes = ambition_platformer2d_construction::engine_construction_registry();
        let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
        let sheets = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let bosses = ambition_boss_encounter::test_boss_catalog();
        let prepare = |pos, health| {
            let mut staging = features::RoomContentStagingRegistry::default();
            staging.register("staged-payload", "fixture", "boss", "fixture.boss.v1", move |_| {
                vec![ambition_platformer2d_actor_spawn::SpawnActorRequest {
                    id: "boss".into(), name: "clockwork_warden".into(), pos,
                    half_size: ae::Vec2::splat(24.0),
                    faction: ambition_characters::actor::ActorFaction::Enemy,
                    grudge_against: None,
                    kind: ambition_platformer2d_actor_spawn::SpawnActorKind::Boss {
                        brain: ambition_entity_catalog::placements::BossBrain::Dormant,
                        overrides: ambition_boss_encounter::BossOverrides {
                            max_hp: Some(health), ..Default::default()
                        },
                    },
                }]
            }).unwrap();
            RoomConstructionPlan::prepare_definition(ambition_platformer2d_world::rooms::LiveRoomDefinition::standalone(spec.clone()), &PlacementLoweringRegistry::default(), &staging,
                Some(bosses), SessionSpawnScope::UNSCOPED,
                features::ActorConstructionContext::new(
                    &sprites, &recipes, &catalog, &sheets, ambition_characters::held_items::test_held_items(),
                    ContentBinding::content_unstated(Default::default()),
                ).with_prepared(fixture_cast()),
            ).unwrap()
        };
        let first = prepare(ae::Vec2::new(20.0, 30.0), 40);
        let equal = prepare(ae::Vec2::new(20.0, 30.0), 40);
        assert_eq!(first.id(), equal.id());
        for changed in [prepare(ae::Vec2::new(70.0, 30.0), 40), prepare(ae::Vec2::new(20.0, 30.0), 80)] {
            assert_eq!(serde_json::to_value(first.features.room()).unwrap(), serde_json::to_value(changed.features.room()).unwrap());
            assert_eq!(first.features.construction_deterministic_dump(), changed.features.construction_deterministic_dump());
            assert_ne!(first.id(), changed.id(), "resolved execution inputs did not reach the plan key");
        }
    }

    #[test]
    fn capability_payloads_are_part_of_room_identity() {
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let mut spec = empty_spec("gravity-payload");
        spec.gravity_zones.push(ambition_platformer2d_world::rooms::GravityZoneSpec {
            id: "gravity".into(), name: "gravity".into(),
            center: ae::Vec2::new(80.0, 80.0), half_extent: ae::Vec2::splat(20.0),
            dir: ae::Vec2::Y, oscillate_amplitude: 0.0, oscillate_freq: 0.0,
        });
        let first = prepare(&sprites, spec.clone()).unwrap();
        spec.gravity_zones[0].dir = ae::Vec2::X;
        let other = prepare(&sprites, spec).unwrap();
        assert_eq!(first.features.construction().payload_bytes().unwrap(), other.features.construction().payload_bytes().unwrap());
        assert_ne!(first.features.construction_payload_bytes().unwrap(), other.features.construction_payload_bytes().unwrap());
        assert_ne!(first.id(), other.id());
    }

    /// Prepare a room with the selected cast and local content epoch.
    fn prepare_with(sprite_content: &ambition_sprite_sheet::SpriteContent,
        spec: RoomSpec,
        cast: &ambition_characters::prepared::PreparedCharacterRegistry,
        epoch: ae::ContentEpoch,
    ) -> Result<RoomConstructionPlan, RoomConstructionError> {
        prepare_with_binding(sprite_content, spec, cast, ContentBinding::content_unstated(epoch))
    }

    fn prepare_with_binding(
        sprite_content: &ambition_sprite_sheet::SpriteContent,
        spec: RoomSpec,
        cast: &ambition_characters::prepared::PreparedCharacterRegistry,
        binding: ContentBinding,
    ) -> Result<RoomConstructionPlan, RoomConstructionError> {
        let recipes = ambition_platformer2d_construction::engine_construction_registry();
        let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
        let sheets = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        RoomConstructionPlan::prepare_definition(ambition_platformer2d_world::rooms::LiveRoomDefinition::standalone(spec),
            &PlacementLoweringRegistry::default(),
            &features::RoomContentStagingRegistry::default(),
            None,
            SessionSpawnScope::UNSCOPED,
            features::ActorConstructionContext::new(&sprite_content, &recipes, &catalog, &sheets, ambition_characters::held_items::test_held_items(), binding,
            ).with_prepared(cast),
        )
    }

    #[test]
    fn peer_plan_identity_binds_retained_services_without_local_history() {
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let mut spec = empty_spec("retained-cast");
        spec.enemy_spawns.push(ambition_platformer2d_world::rooms::Authored::new(
            "enemy", "enemy", ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(16.0)),
            ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                ambition_entity_catalog::placements::CharacterBrain::Custom("combatant".into()),
                "combatant",
            ),
        ));
        let binding = |epoch, content| ContentBinding::content(
            ae::ContentEpoch(epoch), ae::PeerContentIdentity::from_bytes([content; 32]),
        );
        let original = fixture_cast().clone();
        let first = prepare_with_binding(&sprites, spec.clone(), &original, binding(4, 1)).unwrap();
        let identity = first.peer_identity().expect("stated content");
        let mut republished = original.clone();
        republished.insert_prepared(original.get("combatant").unwrap().clone());
        assert_ne!(original.generation(), republished.generation());
        let equal = prepare_with_binding(&sprites, spec.clone(), &republished, binding(90, 1)).unwrap();
        assert_ne!(first.id(), equal.id(), "local activation belongs to the local key");
        assert_eq!(Some(identity), equal.peer_identity(), "publication history is not peer data");
        let mut different = original.clone();
        let mut character = different.get("combatant").unwrap().clone();
        character.vitals.max_health = Some(80);
        different.insert_prepared(character);
        assert_eq!(different.generation(), republished.generation());
        let changed = prepare_with_binding(&sprites, spec.clone(), &different, binding(4, 1)).unwrap();
        assert_eq!(first.features.construction_payload_bytes().unwrap(), changed.features.construction_payload_bytes().unwrap(),
            "the health comes from the frozen service, not a placement override");
        assert_ne!(first.id(), changed.id());
        assert_ne!(Some(identity), changed.peer_identity());
        assert_eq!(Some(identity), first.peer_identity(), "an edited source must not change the retained plan");
        let constructed_health = |plan: &RoomConstructionPlan| {
            let mut app = bevy::prelude::App::new();
            app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
            app.add_message::<ambition_platformer2d_actor_spawn::SpawnActorRequest>();
            ambition_platformer2d_shared_tangle::construction::register_inactive_candidate_filter(app.world_mut());
            plan.spawn_contents(
                &mut app.world_mut().commands(),
                transaction::PublicationRetention::UntilTheVerdictIsRecorded,
                crate::CommitFactsSource::TheWorldAtTheCommit,
            );
            app.world_mut().flush();
            assert!(app.world().resource::<crate::LastConstructionVerification>().published);
            let world = app.world_mut();
            let mut bodies = world.query::<(&ambition_platformer2d_shared_tangle::sim_id::SimId, &ambition_characters::actor::BodyHealth)>();
            bodies.iter(world).find(|(id, _)| **id == ambition_platformer2d_shared_tangle::sim_id::SimId::placement("enemy"))
                .expect("constructed enemy").1.health.max
        };
        assert_eq!(constructed_health(&first), 4);
        assert_eq!(constructed_health(&changed), 80);
        let other_content = prepare_with_binding(&sprites, spec.clone(), &original, binding(4, 2)).unwrap();
        assert_ne!(Some(identity), other_content.peer_identity());
        assert_eq!(identity.data_digest(), other_content.peer_identity().unwrap().data_digest());
        assert!(prepare_with(&sprites, spec, &original, ae::ContentEpoch(4)).unwrap().peer_identity().is_none());
    }

    #[test]
    fn art_demand_comes_from_resolved_hosts_and_limbs() {
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let plan = prepare_with(&sprites, giant_spec("art"), &giant_cast(Some("giant")), ae::ContentEpoch(4)).unwrap();
        assert_eq!(plan.content_staged_names(|_| true), vec!["giant_gnu", "npc_giant_gnu_hands"]);
        assert!(plan.features.emptied().content_staged_names(|_| true).is_empty());
    }

    /// A cast whose `"giant_gnu"` is a limbed host: a mount of `mount_class`
    /// with hands. `None`: it is neither.
    fn giant_cast(
        mount_class: Option<&str>,
    ) -> ambition_characters::prepared::PreparedCharacterRegistry {
        let mut definition = ambition_characters::actor::definition::CharacterDefinition::new(
            "giant_gnu",
            "Giant GNU",
            "test",
        )
        .with_locomotion(ambition_characters::actor::CharacterLocomotion {
            run_speed: 0.0,
            ..Default::default()
        });
        definition.vitals.max_health = Some(42);
        if let Some(class) = mount_class {
            definition.mount = Some(ambition_characters::actor::CharacterMount {
                class: Some(class.to_string()),
                ..Default::default()
            });
            definition.hands = Some(ambition_characters::actor::CharacterHands {
                character: "npc_giant_gnu_hands".to_string(),
                rest: None,
                more: Vec::new(),
            });
        }
        let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        );
        // The hands travel with the host: `giant_cluster_rows` mints two limb
        // rows naming `npc_giant_gnu_hands`.
        let mut registry = fixture_cast().clone();
        registry.insert_prepared(finalized.prepared);
        registry
    }

    fn giant_spec_sized(id: &str, half: f32) -> RoomSpec {
        let mut spec = empty_spec(id);
        let payload = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom("giant_gnu".into()),
            "giant_gnu",
        );
        spec.enemy_spawns
            .push(ambition_platformer2d_world::rooms::Authored::new(
                "gnu",
                "Giant GNU",
                ae::Aabb::new(ae::Vec2::new(100.0, 100.0), ae::Vec2::splat(half)),
                payload,
            ));
        spec
    }

    fn giant_spec(id: &str) -> RoomSpec {
        giant_spec_sized(id, 60.0)
    }

    /// The same authored room can have different resolved limb positions.
    #[test]
    fn the_plan_id_tracks_the_derived_relation_payloads() {
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let original = giant_cast(Some("giant"));
        let mut changed = original.clone();
        let mut giant = changed.get("giant_gnu").unwrap().clone();
        giant.hands.as_mut().unwrap().rest = Some((90.0, 20.0));
        changed.insert_prepared(giant);
        let first = prepare_with(&sprites, giant_spec("arena"), &original, ae::ContentEpoch(4)).unwrap();
        let other = prepare_with(&sprites, giant_spec("arena"), &changed, ae::ContentEpoch(4)).unwrap();
        assert_eq!(serde_json::to_value(first.features.room()).unwrap(), serde_json::to_value(other.features.room()).unwrap());
        let relations = |plan: &RoomConstructionPlan| {
            plan.features.construction().relations().iter()
                .map(|row| ambition_platformer2d_core::snapshot::canonical::encode(row.relation()).unwrap())
                .collect::<Vec<_>>()
        };
        assert_ne!(relations(&first), relations(&other));
        assert_ne!(first.features.construction_payload_bytes().unwrap(), other.features.construction_payload_bytes().unwrap());
        assert_ne!(first.id(), other.id());
    }

    /// The id also tracks the giant-vs-ordinary shape of the plan itself: the
    /// same spec whose brain key stops resolving as a limbed host loses
    /// its host/hand rows AND their relations.
    #[test]
    fn the_plan_id_tracks_the_giant_expansion() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let giant = prepare_with(&sprite_content,
            giant_spec("arena"),
            &giant_cast(Some("giant")),
            ae::ContentEpoch(4),
        )
        .expect("giant plan");
        // Same spec, but the cast has no idea "giant_gnu" is a giant.
        let plain = prepare_with(&sprite_content, giant_spec("arena"), &giant_cast(None), ae::ContentEpoch(4))
            .expect("plain plan");
        assert_ne!(giant.id(), plain.id());
    }

    /// The id tracks the prepared-content epoch: the same room prepared against
    /// re-prepared content is a different transaction target.
    #[test]
    fn the_plan_id_tracks_the_content_epoch() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let four = prepare_with(&sprite_content,
            giant_spec("arena"),
            &giant_cast(Some("giant")),
            ae::ContentEpoch(4),
        )
        .expect("epoch-4 plan");
        let five = prepare_with(&sprite_content,
            giant_spec("arena"),
            &giant_cast(Some("giant")),
            ae::ContentEpoch(5),
        )
        .expect("epoch-5 plan");
        assert_ne!(four.id(), five.id());
    }

    /// Frozen room path content reaches the id (through the spec AND through the
    /// giant host row that now carries the paths).
    #[test]
    fn the_plan_id_tracks_frozen_path_content() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let bare = prepare_with(&sprite_content,
            giant_spec("arena"),
            &giant_cast(Some("giant")),
            ae::ContentEpoch(4),
        )
        .expect("pathless plan");
        let mut with_path = giant_spec("arena");
        with_path
            .kinematic_paths
            .push(ambition_platformer2d_world::rooms::KinematicPathSpec::new(
                "patrol",
                "patrol",
                ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(8.0)),
                ae::KinematicPath::line(ae::Vec2::ZERO, ae::Vec2::new(64.0, 0.0), 24.0),
            ));
        let pathed = prepare_with(&sprite_content, with_path, &giant_cast(Some("giant")), ae::ContentEpoch(4))
            .expect("pathed plan");
        assert_ne!(bare.id(), pathed.id());
    }

    /// One giant, every roster surface, one answer. The prepared plan, the
    /// predicted outer roster, the commit receipt, and the boundary verifier all
    /// name the same three-cluster — and the hands are welcome plan rows, not
    /// unexpected or legacy findings.
    #[test]
    fn a_giant_rooms_rosters_agree_from_plan_to_receipt_to_verifier() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let plan = prepare_with(&sprite_content,
            giant_spec("arena"),
            &giant_cast(Some("giant")),
            ae::ContentEpoch(4),
        )
        .expect("giant plan");

        let host = ambition_platformer2d_shared_tangle::sim_id::SimId::placement("gnu");
        let cluster: BTreeSet<String> = [
            host.to_string(),
            ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(&host, 0).to_string(),
            ambition_platformer2d_shared_tangle::sim_id::SimId::spawned(&host, 1).to_string(),
        ]
        .into();

        // Prepared plan: three giant-cluster identities.
        let planned: BTreeSet<String> = plan
            .features
            .construction()
            .planned_ids()
            .iter()
            .map(std::string::ToString::to_string)
            .collect();
        assert_eq!(planned, cluster, "host + two hands are the plan rows");
        // Predicted outer roster: the same three (nothing else in this room).
        assert_eq!(plan.predicted_authoritative_ids(), &cluster);

        let expected_plan_id = plan.id().clone();
        let mut app = bevy::prelude::App::new();
        app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
        // ⛔ THE COMPOSITION PRODUCTION BUILDS. Room construction builds
        // every root hidden, and `transaction::open` REFUSES a world that cannot
        // hide one rather than validating candidates in plain sight — so a bare
        // `App` here is a fixture that never reaches the subject.
        ambition_platformer2d_shared_tangle::construction::register_inactive_candidate_filter(
            app.world_mut(),
        );
        {
            let mut commands = app.world_mut().commands();
            plan.spawn_contents(
                &mut commands,
                transaction::PublicationRetention::UntilTheVerdictIsRecorded,
                crate::CommitFactsSource::TheWorldAtTheCommit,
            );
        }
        app.world_mut().flush();

        // Commit receipt: the same three.
        let commit = app.world().resource::<LastRoomConstructionCommit>();
        assert_eq!(commit.plan_id, expected_plan_id);
        assert_eq!(commit.authoritative_ids, cluster);

        // Boundary verifier: published, and NOTHING flagged — a hand read as
        // unexpected or legacy would appear here.
        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>();
        assert!(
            verification.published,
            "the giant room publishes: {:?}",
            verification.violations
        );
        assert_eq!(
            verification.violations,
            Vec::new(),
            "no hand is unexpected, legacy, or malformed"
        );
    }

    #[test]
    fn duplicate_authoritative_roots_fail_before_commit() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut spec = empty_spec("duplicate");
        let aabb = ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(16.0));
        spec.enemy_spawns
            .push(ambition_platformer2d_world::rooms::Authored::new(
                "same-id",
                "first",
                aabb,
                ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                    ambition_entity_catalog::placements::CharacterBrain::Custom("combatant".into()),
                    "combatant",
                ),
            ));
        spec.enemy_spawns
            .push(ambition_platformer2d_world::rooms::Authored::new(
                "same-id",
                "second",
                aabb,
                ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                    ambition_entity_catalog::placements::CharacterBrain::Custom("combatant".into()),
                    "combatant",
                ),
            ));
        let error = prepare(&sprite_content, spec).expect_err("duplicate roots must fail preparation");
        assert!(matches!(
            error,
            RoomConstructionError::InvalidFeatures {
                reason: features::RoomFeatureConstructionError::DuplicateAuthoritativeId { .. },
                ..
            }
        ));
    }

    /// `RoomLoaded` is published only after the WHOLE room is applied.
    ///
    /// The transaction boundary is `spawn_contents`, not the feature plan. An observer reads
    /// the world the instant `RoomLoaded` is delivered and proves the platforms, the commit
    /// receipt, and the authoritative bodies are already present.
    #[test]
    fn room_loaded_observes_a_fully_committed_room() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut spec = empty_spec("published");
        spec.moving_platforms
            .push(MovingPlatformState::from_authored(
                ae::Vec2::new(0.0, 200.0),
                ae::Vec2::new(96.0, 16.0),
                120.0,
                60.0,
            ));
        // A CONTENT-STAGED actor, so it is a plan row: the executor stamps its
        // `SimId` during construction, which is what lets an observer at
        // publication time see it. An `enemy_spawn` gets its id from
        // `ensure_sim_id` in a later system that this minimal app does not run.
        let mut staging = features::RoomContentStagingRegistry::default();
        staging
            .register("published", "test_provider", "occ", "occ.v1", |_room| {
                vec![ambition_platformer2d_actor_spawn::SpawnActorRequest {
                    id: "occupant".into(),
                    name: "occupant".into(),
                    pos: ae::Vec2::ZERO,
                    half_size: ae::Vec2::splat(10.0),
                    faction: ambition_characters::actor::ActorFaction::Npc,
                    grudge_against: None,
                    kind: ambition_platformer2d_actor_spawn::SpawnActorKind::Enemy {
                        brain: ambition_entity_catalog::placements::CharacterBrain::Custom(
                            "combatant".into(),
                        ),
                        character: ambition_entity_catalog::CharacterId::from("combatant"),
                    },
                }]
            })
            .expect("stager registers");
        let recipes = ambition_platformer2d_construction::engine_construction_registry();
        let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
        let sheets = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let plan = RoomConstructionPlan::prepare_definition(ambition_platformer2d_world::rooms::LiveRoomDefinition::standalone(spec),
            &PlacementLoweringRegistry::default(),
            &staging,
            None,
            SessionSpawnScope::UNSCOPED,
            features::ActorConstructionContext::new(&sprite_content, &recipes, &catalog, &sheets, ambition_characters::held_items::test_held_items(), ContentBinding::content_unstated(Default::default()),
            )
                .with_prepared(fixture_cast()),
        )
        .expect("plan");

        let mut app = bevy::prelude::App::new();
        app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
        // ⛔ THE COMPOSITION PRODUCTION BUILDS. Room construction builds
        // every root hidden, and `transaction::open` REFUSES a world that cannot
        // hide one rather than validating candidates in plain sight — so a bare
        // `App` here is a fixture that never reaches the subject.
        ambition_platformer2d_shared_tangle::construction::register_inactive_candidate_filter(
            app.world_mut(),
        );
        app.add_message::<ambition_platformer2d_actor_spawn::SpawnActorRequest>();

        let observed = std::sync::Arc::new(std::sync::Mutex::new(None));
        let sink = observed.clone();
        app.add_systems(
            bevy::prelude::Update,
            move |mut reader: bevy::ecs::message::MessageReader<
                ambition_platformer2d_world::rooms::RoomLoaded,
            >,
                  commit: Option<bevy::prelude::Res<LastRoomConstructionCommit>>,
                  ids: bevy::prelude::Query<
                &ambition_platformer2d_shared_tangle::sim_id::SimId,
            >| {
                if reader.read().next().is_some() {
                    *sink.lock().unwrap() = Some((
                        commit.map(|c| c.moving_platform_count),
                        ids.iter().any(|id| id.as_str() == "placement:occupant"),
                    ));
                }
            },
        );

        {
            let mut commands = app.world_mut().commands();
            plan.spawn_contents(
                &mut commands,
                transaction::PublicationRetention::UntilTheVerdictIsRecorded,
                crate::CommitFactsSource::TheWorldAtTheCommit,
            );
        }
        app.update();

        let (commit_platforms, saw_occupant) = observed
            .lock()
            .unwrap()
            .expect("RoomLoaded must have published for a valid room");
        assert_eq!(
            commit_platforms,
            Some(1),
            "the last-commit receipt existed before RoomLoaded"
        );
        // What the test defends is unchanged — the receipt, and therefore the room's STATE, is
        // complete before `RoomLoaded` publishes.
        assert!(
            saw_occupant,
            "the authoritative occupant existed before RoomLoaded"
        );
    }

    // ═══════════════════════════════════════════════════════════════════════
    // A10 ACCEPTANCE: A REFUSED CANDIDATE LEAVES THE PLAYABLE WORLD INTACT
    // ═══════════════════════════════════════════════════════════════════════
    //
    // ⛔⛤ **THESE TWO ARMS ARE THE PROPERTY, NOT A HELPER'S BEHAVIOUR.** They go
    // through `replace_live_world` — the one production entry every room
    // lifecycle path takes — and assert on the WHOLE live world either side of
    // the verdict: the bodies, the geometry, the active room, and the
    // moving-platform state. A10 is not closed because candidates can coexist;
    // it is closed when a refusal costs the running game nothing.

    /// N: a session root carrying the OLD room's geometry and room set, the OLD
    /// platform state, and two bodies wearing authored identities.
    ///
    /// ⚠ The room set holds BOTH rooms and the live room instantiates index 0,
    /// so seating index 1 is an observable write rather than a no-op — a
    /// fixture whose "before" and "after" agree cannot fail.
    fn last_good_world(platform: MovingPlatformState) -> (bevy::prelude::App, Vec<Entity>) {
        let mut app = bevy::prelude::App::new();
        ambition_platformer2d_shared_tangle::construction::register_inactive_candidate_filter(
            app.world_mut(),
        );
        app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
        app.add_message::<ambition_platformer2d_actor_spawn::SpawnActorRequest>();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ambition_platformer2d_core::RoomGeometry(empty_spec("n").world.clone()),
        );
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ambition_platformer2d_world::collision::MovingPlatformSet(vec![platform]),
        );
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            RoomSet::from_parts_or_panic("n", vec![empty_spec("n"), candidate_spec()], Vec::new()),
        );
        // The session's content generation, as a session setup states it: a
        // root that a room publishes into owes one (C07). The fixture's plans
        // are prepared under it.
        ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
            app.world_mut(),
            super::transaction::ActiveContentBinding(ContentBinding::content_unstated(Default::default(),
            )),
        );
        let outgoing = ["n_body_a", "n_body_b"]
            .into_iter()
            .map(|id| {
                app.world_mut()
                    .spawn((
                        ambition_platformer2d_shared_tangle::sim_id::SimId::placement(id),
                        RoomScopedEntity,
                    ))
                    .id()
            })
            .collect();
        (app, outgoing)
    }

    /// The room the candidate would become: a DIFFERENT geometry, at index 1,
    /// carrying its own platform and one content-staged occupant.
    fn candidate_spec() -> RoomSpec {
        let mut spec = RoomSpec::new(
            "candidate",
            ae::World::new(
                "candidate",
                ae::Vec2::new(1280.0, 960.0),
                ae::Vec2::new(64.0, 64.0),
                Vec::new(),
            ),
        );
        spec.moving_platforms
            .push(MovingPlatformState::from_authored(
                ae::Vec2::new(300.0, 300.0),
                ae::Vec2::new(64.0, 16.0),
                100.0,
                50.0,
            ));
        spec
    }

    fn candidate_plan(sprite_content: &ambition_sprite_sheet::SpriteContent) -> RoomConstructionPlan {
        candidate_plan_for(&sprite_content, SessionSpawnScope::UNSCOPED)
    }

    /// The same plan, prepared under an explicit session.
    ///
    /// ⛔ A transaction's SESSION is what tells the verifiers which root it is
    /// publishing into — see `session_root_for_scope`. An `UNSCOPED` plan can
    /// only ask *"which root is live"*, which is the wrong question the moment
    /// the root it belongs to is a hidden candidate.
    fn candidate_plan_for(sprite_content: &ambition_sprite_sheet::SpriteContent, session: SessionSpawnScope) -> RoomConstructionPlan {
        let mut staging = features::RoomContentStagingRegistry::default();
        staging
            .register("candidate", "test_provider", "occ", "occ.v1", |_room| {
                vec![ambition_platformer2d_actor_spawn::SpawnActorRequest {
                    id: "occupant".into(),
                    name: "occupant".into(),
                    pos: ae::Vec2::ZERO,
                    half_size: ae::Vec2::splat(10.0),
                    faction: ambition_characters::actor::ActorFaction::Npc,
                    grudge_against: None,
                    kind: ambition_platformer2d_actor_spawn::SpawnActorKind::Enemy {
                        brain: ambition_entity_catalog::placements::CharacterBrain::Custom(
                            "combatant".into(),
                        ),
                        character: ambition_entity_catalog::CharacterId::from("combatant"),
                    },
                }]
            })
            .expect("stager registers");
        let recipes = ambition_platformer2d_construction::engine_construction_registry();
        let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
        let sheets = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        RoomConstructionPlan::prepare_definition(ambition_platformer2d_world::rooms::LiveRoomDefinition::standalone(candidate_spec()),
            &PlacementLoweringRegistry::default(),
            &staging,
            None,
            session,
            features::ActorConstructionContext::new(&sprite_content, &recipes, &catalog, &sheets, ambition_characters::held_items::test_held_items(), ContentBinding::content_unstated(Default::default()),
            )
                .with_prepared(fixture_cast()),
        )
        .expect("the candidate room plans")
    }

    /// What the live world holds right now, in the four places
    /// `replace_live_world` used to write before anyone had verified anything.
    fn live_world(app: &mut bevy::prelude::App) -> (String, String, usize, Vec<String>) {
        let geometry = ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<
            ambition_platformer2d_core::RoomGeometry,
        >(app.world())
        .expect("the live room root carries geometry")
        .0
        .name
        .clone();
        let active = ambition_platformer2d_world::rooms::sole_live_room_definition(app.world())
            .expect("the live room root carries its definition")
            .id()
            .to_string();
        let platforms = ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<
            ambition_platformer2d_world::collision::MovingPlatformSet,
        >(app.world())
        .expect("the live room root carries its moving platforms")
        .0
        .len();
        // The live room's own root is the sink, not an occupant.
        let mut ids: Vec<String> = app
            .world_mut()
            .query_filtered::<
                &ambition_platformer2d_shared_tangle::sim_id::SimId,
                bevy::prelude::Without<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
            >()
            .iter(app.world())
            .map(|id| id.as_str().to_string())
            .collect();
        ids.sort();
        (geometry, active, platforms, ids)
    }

    /// Every staged world still standing, whoever holds it.
    ///
    /// ⛔ Ask the PUBLICATION entity. The staged
    /// world is a `PendingWorldReplacement` component on the entity
    /// `begin_publication` spawns, and that entity is spawned plain — no
    /// disabling marker — so an ordinary query sees it. A query keyed on the
    /// candidate's transaction answers ZERO unconditionally: the publication
    /// carries no `TransactionId`.
    fn staged_worlds_alive(app: &mut bevy::prelude::App, _plan: &RoomConstructionPlan) -> usize {
        let world = app.world_mut();
        let mut query = world.query::<&transaction::PendingWorldReplacement>();
        query.iter(world).count()
    }

    /// The live room the fixture's session mints next, as the production
    /// roads pin it. Found through the root of the session's scope, so a
    /// hidden candidate session counts: a room can publish into one.
    fn next_mint(app: &mut bevy::prelude::App) -> Option<LiveRoomInstance> {
        let root = ambition_platformer2d_shared_tangle::lifecycle::session_root_for_scope(
            app.world_mut(),
            ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(0),
        )?;
        app.world().get::<RoomSet>(root).map(RoomSet::next_live_room)
    }

    /// Replace `replaces` with `mints`.
    fn succession(
        replaces: Option<LiveRoomInstance>,
        mints: Option<LiveRoomInstance>,
    ) -> Option<super::transaction::LiveRoomSuccession> {
        replaces
            .zip(mints)
            .map(|(replaces, mints)| {
            super::transaction::LiveRoomSuccession::replacing(replaces, mints)
        })
    }

    fn stage_the_candidate(app: &mut bevy::prelude::App, plan: RoomConstructionPlan, outgoing: Vec<Entity>,
    ) {
        let mints = next_mint(app);
        app.add_systems(
            bevy::prelude::Update,
            // The room it replaces is the live one, read as the production
            // roads read it.
            move |mut commands: Commands,
                  live: Option<ambition_platformer2d_shared_tangle::lifecycle::SoleLiveRoom<LiveRoomInstance>,
            >| {
                plan.replace_live_world(
                    &mut commands,
                    outgoing.iter().map(|entity| (*entity, false)),
                    None,
                    None,
                    None,
                    succession(live.map(|live| **live), mints),
                    Vec::new(),
                );
            },
        );
        app.update();
    }

    /// Stage a candidate through the production road and KEEP its receipt.
    ///
    /// `run_system_once` rather than `add_systems` + `update`, because two
    /// staged candidates need two ONE-SHOT runs: a system added twice runs twice
    /// on the next update and would stage the first plan a second time.
    fn stage_and_keep_the_receipt(
        app: &mut bevy::prelude::App,
        plan: RoomConstructionPlan,
        outgoing: Vec<Entity>,
    ) -> super::transaction::PublicationHandle {
        let mints = next_mint(app);
        bevy::ecs::system::RunSystemOnce::run_system_once(
            app.world_mut(),
            move |mut commands: Commands,
                  live: Option<ambition_platformer2d_shared_tangle::lifecycle::SoleLiveRoom<LiveRoomInstance>,
            >| {
                plan.replace_live_world(
                    &mut commands,
                    outgoing.iter().map(|entity| (*entity, false)),
                    None,
                    None,
                    None,
                    succession(live.map(|live| **live), mints),
                    Vec::new(),
                )
            },
        )
        .expect("the staging system runs")
    }

    /// ⛔⛤ **AN UNRELATED PUBLICATION MUST NOT INVALIDATE AN OWNER'S RECEIPT.**
    ///
    /// `begin_publication` used to reap every finished publication in the world,
    /// so this sequence — A finishes, the caller still holds A's handle, B
    /// begins — silently turned `publication_succeeded(A)` from `true` into
    /// `false`. The owner's follow-up writes are conditional on that answer, so
    /// an unrelated room beginning to publish would have skipped them.
    ///
    /// ⚠ **BOTH PUBLICATIONS ARE REAL ONES**, from `replace_live_world` on the
    /// production road, not hand-spawned entities: what is under test is
    /// `begin_publication`'s own behaviour, and a fixture that spawned its own
    /// publications would certify nothing about it.
    #[test]
    fn a_later_publication_does_not_invalidate_an_earlier_owners_receipt() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use super::transaction::{publication_succeeded, retire_publication};

        let (mut app, outgoing) = last_good_world(MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(30.0, 8.0),
            40.0,
            5.0,
        ));

        let first = stage_and_keep_the_receipt(&mut app, candidate_plan(&sprite_content), outgoing);
        assert!(
            publication_succeeded(app.world(), first),
            "the fixture's premise: the first candidate publishes. Without that              this arm would be asking whether a refusal survives a later              publication, which is a different question"
        );

        // B begins — and finishes — while A's owner still holds A's handle.
        let second = stage_and_keep_the_receipt(&mut app, candidate_plan(&sprite_content), Vec::new());
        assert!(
            publication_succeeded(app.world(), first),
            "⛔ A LATER PUBLICATION ATE AN EARLIER OWNER'S RECEIPT. Every caller              whose writes are gated on `publication_succeeded` would skip them              because an unrelated room began publishing"
        );
        assert!(
            publication_succeeded(app.world(), second),
            "the second publication's own receipt"
        );

        // ⭐ AND RETIRING ONE ENDS EXACTLY ONE. This is the only thing that ends
        // a publication now.
        retire_publication(app.world_mut(), first);
        assert!(
            !publication_succeeded(app.world(), first),
            "a retired receipt is consumed: its owner has read it and said so"
        );
        assert!(
            publication_succeeded(app.world(), second),
            "⛔ RETIRING ONE PUBLICATION DESTROYED ANOTHER'S CONTROL PLANE"
        );
    }

    /// ⛔ **THE VERDICT READER, ASKED THE WAYS A CALLER CAN GET IT WRONG.**
    ///
    /// ⛔⛤ **IT USED TO BE KEYED BY ROOM NAME AND THAT WAS THE DEFECT.** The old
    /// reader asked `LastConstructionVerification` — last-writer-wins — whether
    /// the last verdict for a room with this NAME said published, so two
    /// operations on one room were indistinguishable and a caller could authorize
    /// its own follow-up mutations from somebody else's success. The reader is
    /// keyed by the exact publication the caller started, so "another
    /// publication's success" is not a case that needs checking: it is a
    /// different entity.
    ///
    /// ⚠ **THIS TESTS THE READER, NOT THE WIRING.** The dev hot reload's call is
    /// still not exercised — forcing a reload to be refused needs a reload
    /// harness this repository does not have.
    #[test]
    fn the_verdict_reader_answers_about_one_publication_and_not_about_any() {
        use super::transaction::{PublicationHandle, PublicationVerdict, publication_succeeded};

        let mut app = bevy::prelude::App::new();
        let mine = PublicationHandle(app.world_mut().spawn_empty().id());
        let theirs = PublicationHandle(app.world_mut().spawn_empty().id());

        assert!(
            !publication_succeeded(app.world(), mine),
            "a publication with NO verdict yet read as a success: a caller whose \
             writes are conditional on it would make them mid-flight"
        );

        app.world_mut()
            .entity_mut(theirs.0)
            .insert(PublicationVerdict { published: true });
        assert!(
            !publication_succeeded(app.world(), mine),
            "⛔ ANOTHER PUBLICATION'S SUCCESS READ AS THIS ONE'S"
        );
        assert!(publication_succeeded(app.world(), theirs));

        app.world_mut()
            .entity_mut(mine.0)
            .insert(PublicationVerdict { published: false });
        assert!(
            !publication_succeeded(app.world(), mine),
            "a REFUSED publication read as published"
        );

        app.world_mut().entity_mut(mine.0).despawn();
        assert!(
            !publication_succeeded(app.world(), mine),
            "a publication that no longer exists read as a success"
        );
    }

    /// ⛔⛤ **ANOTHER SESSION'S BODY IS NOT THIS TRANSACTION'S TO RETIRE.**
    ///
    /// Two sessions of one experience legitimately hold the same authored
    /// placement ids, and a candidate session prepared beside a live one puts both
    /// populations in the world at once. A whole-world BASELINE then finds the
    /// other session's body wearing an identity this room plans, declares it
    /// SUPERSEDED, and publication despawns it. MEASURED 2026-09-15 on the shipped
    /// handoff: *"18 declared departures retired"* one frame before the incoming
    /// session even started — the candidate destroying the world that was playing.
    ///
    /// ⭐ **THE CONTROL IS WHAT MAKES THIS ARM MEAN ANYTHING.** The SAME body,
    /// owned by THIS session, must still be retired: that is an ordinary
    /// supersession and it proves the identity really is one this room builds and
    /// that the retirement mechanism really is live. Without it, "the other
    /// session's body survived" would also be true of an id nothing plans.
    #[test]
    fn a_rooms_publication_retires_its_own_sessions_predecessor_and_not_another_sessions() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_platformer2d_shared_tangle::lifecycle::{SessionScopeId, SessionScopedEntity};

        fn stage_beside(sprite_content: &ambition_sprite_sheet::SpriteContent, owner: SessionScopeId) -> (bool, bool) {
            let (mut app, outgoing) = last_good_world(MovingPlatformState::from_authored(
                ae::Vec2::new(10.0, 20.0),
                ae::Vec2::new(30.0, 8.0),
                40.0,
                5.0,
            ));
            // A body wearing an identity the candidate room is about to build,
            // owned by `owner`.
            let predecessor = app
                .world_mut()
                .spawn((
                    ambition_platformer2d_shared_tangle::sim_id::SimId::placement("occupant"),
                    SessionScopedEntity(owner),
                ))
                .id();
            stage_the_candidate(
                &mut app,
                candidate_plan_for(&sprite_content, SessionSpawnScope::scoped(SessionScopeId(0))),
                outgoing,
            );
            let published = app
                .world()
                .resource::<crate::LastConstructionVerification>()
                .published;
            (published, app.world().get_entity(predecessor).is_ok())
        }

        // ⭐ THE CONTROL: this session's own predecessor IS superseded and retired.
        let (published, survived) = stage_beside(&sprite_content, SessionScopeId(0));
        assert!(
            published,
            "the control's room did not publish, so it says nothing about retirement"
        );
        assert!(
            !survived,
            "the control did not collide: `placement:occupant` is not an identity \
             this room supersedes, so the arm below would be true of nothing"
        );

        // And the identical identity owned by ANOTHER session is left alone.
        let (published, survived) = stage_beside(&sprite_content, SessionScopeId(99));
        assert!(published, "the room refused over another session's identity");
        assert!(
            survived,
            "⛔ A ROOM'S PUBLICATION DESPAWNED ANOTHER SESSION'S BODY. This is the \
             defect that made the candidate session destroy the world that was \
             playing: a whole-world baseline declares another session's identities \
             superseded"
        );
    }

    /// ⛔⛤ **A ROOM PUBLISHES INTO A SESSION THAT IS ITSELF STILL A CANDIDATE.**
    ///
    /// The session root carries a canonical `SimId` and no room `TransactionId`,
    /// because the transaction that owns it is the SESSION's publication. While
    /// that root is a hidden candidate, the room's own verifiers see an identity
    /// that is in no plan, in no baseline (the baseline is the LIVE world) and
    /// stamped by nobody — and call the room's own session a stray.
    ///
    /// ⚠ **THE SHIPPED ORDER AVOIDS THIS BY ACCIDENT, WHICH IS WHY THIS ARM
    /// EXISTS.** Session activation hides its root only after the room's
    /// transaction has opened, so the baseline sees it published and nothing
    /// complains. Nothing states that ordering as a rule, and the moment a
    /// candidate session is prepared off to the side — hidden at spawn, which is
    /// the whole point — the accident stops holding. MEASURED 2026-09-15:
    /// without the exemption this arm defends, the room refuses with
    /// `UnownedIdentity { sim_id: SimId("session:...") }`.
    #[test]
    fn a_room_publishes_into_a_session_root_that_is_still_a_hidden_candidate() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let (mut app, outgoing) = last_good_world(MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(30.0, 8.0),
            40.0,
            5.0,
        ));
        // The fixture's root, given the canonical identity a real session root
        // carries and then HIDDEN — the shape a candidate session's root has
        // while its first room is being verified.
        let root = ambition_platformer2d_shared_tangle::lifecycle::session_world_entity(app.world())
            .expect("the fixture carries a session root");
        app.world_mut().entity_mut(root).insert(
            ambition_platformer2d_shared_tangle::sim_id::SimId::singleton("session", "7"));
        bevy::ecs::system::RunSystemOnce::run_system_once(
            app.world_mut(),
            move |mut commands: Commands| {
                ambition_platformer2d_shared_tangle::construction::hide_candidate_session_root(
                    &mut commands,
                    root,
                );
            },
        )
        .expect("the hiding system runs");

        // ⛔ A SCOPED PLAN, because the question the verifiers must ask is *"which
        // root does THIS transaction publish into"*, and only a scoped plan can
        // pose it. The fixture's root is `SessionRoot(SessionScopeId(0))`.
        stage_the_candidate(
            &mut app,
            candidate_plan_for(&sprite_content, SessionSpawnScope::scoped(
                ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(0),
            )),
            outgoing,
        );

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(
            verification.published,
            "⛔ A ROOM COULD NOT PUBLISH INTO ITS OWN SESSION while that session \
             was still a hidden candidate: {verification:?}"
        );
        let about_the_session = |violations: &[String]| -> Vec<String> {
            violations
                .iter()
                .filter(|violation| violation.contains("session:7"))
                .cloned()
                .collect()
        };
        let roster: Vec<String> = verification
            .violations
            .iter()
            .map(|violation| format!("{violation:?}"))
            .collect();
        let projected: Vec<String> = verification
            .projection_violations
            .iter()
            .map(|violation| format!("{violation:?}"))
            .collect();
        assert!(
            about_the_session(&roster).is_empty() && about_the_session(&projected).is_empty(),
            "⛔ THE ROOM CALLED ITS OWN SESSION A STRAY. A session root is not a \
             room-constructed identity, published or hidden: roster {:?}, projected {:?}",
            about_the_session(&roster),
            about_the_session(&projected)
        );

        // ⚠ **AND THE STAGED-WORLD CHECK IS A SEPARATE, STILL-OPEN GAP**, named
        // rather than asserted away: `verify_staged_world` asks
        // `session_world_entity` — *"which root is LIVE"* — so a staged
        // replacement into a candidate session refuses with
        // `NoSessionRootToPublishInto`. This fixture's plan is `UNSCOPED`, so it
        // cannot even ask the scoped question. Recorded in the A10 row; it is the
        // same lesson as `verify_and_publish`'s own root precondition, one layer
        // further in.
    }

    /// ⭐ C07: A ROOT WITH NO CONTENT BINDING REFUSES THE ROOM IN A DIRECT
    /// COMPOSITION TOO. The fixture has no `SessionGatedSimulation`, as a
    /// direct host has none, and its root carries no `ActiveContentBinding`:
    /// the room is refused and the live world does not move. Before C07 closed,
    /// only a shell-routed composition refused here, and a direct one published
    /// a room whose staleness nothing checked. The control: the same fixture
    /// with its binding publishes.
    #[test]
    fn a_direct_root_with_no_content_binding_refuses_the_room() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let publishes = |strip_binding: bool| {
            let (mut app, outgoing) = last_good_world(platform.clone());
            assert!(
                !app.world()
                    .contains_resource::<ambition_platformer2d_shared_tangle::lifecycle::SessionGatedSimulation>(),
                "precondition: the fixture is a direct composition"
            );
            if strip_binding {
                let root = ambition_platformer2d_shared_tangle::lifecycle::session_world_entity(app.world(),
                )
                    .expect("precondition: the fixture has a session root");
                app.world_mut()
                    .entity_mut(root)
                    .remove::<super::transaction::ActiveContentBinding>();
            }
            let before = live_world(&mut app);
            stage_the_candidate(&mut app, candidate_plan(&sprite_content), outgoing);
            let published = app
                .world()
                .resource::<crate::LastConstructionVerification>()
                .published;
            (published, live_world(&mut app) == before)
        };
        assert_eq!(publishes(false), (true, false), "control: with its binding the room publishes and the world moves");
        assert_eq!(
            publishes(true),
            (false, true),
            "a direct root with no content binding published the room, or the refusal moved the live world"
        );
    }

    /// ⛔⛤ **A REFUSED CANDIDATE LEAVES WORLD N EXACTLY AS IT WAS.**
    ///
    /// The refusal is a REAL production one: the room transaction compares the
    /// generation it was prepared under against the session's live
    /// `ActiveContentBinding` and refuses a stale room. Nothing test-only is
    /// wired into the construction path to produce it.
    #[test]
    fn a_refused_candidate_room_leaves_the_playable_world_untouched() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform.clone());
        let before = live_world(&mut app);
        assert_eq!(
            before,
            (
                "n".to_string(),
                "n".to_string(),
                1,
                vec![
                    "placement:n_body_a".to_string(),
                    "placement:n_body_b".to_string()
                ]
            ),
            "the fixture is not the world this arm claims to be protecting"
        );

        // ⛔ THE INJECTED FAILURE: the session runs under a content generation
        // this plan was not prepared against.
        ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
            app.world_mut(),
            super::transaction::ActiveContentBinding::content(ambition_platformer2d_core::ContentEpoch(7), Default::default(),
            ),
        );

        stage_the_candidate(&mut app, candidate_plan(&sprite_content), outgoing.clone());

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(
            !verification.published,
            "the fixture did not actually reach a refusal, so nothing below is \
             about a failed candidate: {verification:?}"
        );
        assert_eq!(
            app.world_mut()
                .resource_mut::<bevy::ecs::message::Messages<
                    ambition_platformer2d_world::rooms::RoomLoaded,
                >>()
                .drain()
                .count(),
            0,
            "a refused room published `RoomLoaded`"
        );

        assert_eq!(
            live_world(&mut app),
            before,
            "⛔ THE LAST-GOOD-WORLD GUARANTEE IS BROKEN. A candidate that was \
             REFUSED changed the world the session is playing: geometry, active \
             room, platform state or the live roster moved. N must be \
             byte-identical to what it was before the attempt."
        );
        for entity in &outgoing {
            assert!(
                app.world().get_entity(*entity).is_ok(),
                "a refused candidate swept the OUTGOING room's bodies: the \
                 session is now playing a room with nothing in it"
            );
        }
        // ⛔ **AND THE CANDIDATE-OWNED STATE IS GONE TOO, which is the half a
        // resource could not be asked about.** The staged world is an entity
        // under this room's transaction, so `retire_candidate` takes it with
        // everything else the candidate made.
        assert_eq!(
            staged_worlds_alive(&mut app, &candidate_plan(&sprite_content)),
            0,
            "a refused candidate left its staged world standing; a leak like that \
             is invisible to every assertion about the LIVE world"
        );
    }

    /// ⛔⛤ **A ROOM THAT WOULD SEAT THE SESSION OUT OF RANGE IS REFUSED, AND THE
    /// DEFECT IT CATCHES IS SILENT.**
    ///
    /// `RoomSet::set_active` WAS `self.active = index.min(len - 1)`. An
    /// out-of-range index did not panic — it CLAMPED, and the session woke in
    /// the last room of the set wearing the geometry of the one it was told to
    /// build. ⭐ MEASURED BY ACCIDENT 2026-09-14: a poison written to test
    /// something else staged `usize::MAX` and moved the active room instead of
    /// failing.
    ///
    /// ⚠ The clamp is gone — `RoomSet::definition` returns `None` for an index
    /// out of range — and this road still refuses, because the two refusals
    /// happen at different moments. This one is a PREFLIGHT: it says no while
    /// the outgoing room is still standing. The set's `None` arrives inside
    /// `apply_world_replacement`, after the teardown, where the only honest
    /// answer left is a panic. What this test pins is that the plan never gets
    /// that far.
    #[test]
    fn a_room_the_live_set_does_not_resolve_is_refused() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform);
        let before = live_world(&mut app);

        // A plan for a room the live set of two does not resolve.
        let mut plan = candidate_plan(&sprite_content);
        let mut elsewhere = plan.spec().clone();
        elsewhere.id = "a_room_of_another_world".to_string();
        plan.definition = ambition_platformer2d_world::rooms::LiveRoomDefinition::standalone(elsewhere);
        stage_the_candidate(&mut app, plan, outgoing);

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(
            !verification.published,
            "a room that would be seated out of range PUBLISHED: {verification:?}"
        );
        assert_eq!(
            verification.staged_violations,
            vec![super::transaction::StagedWorldViolation::TargetRoomUnresolved {
                room: "a_room_of_another_world".to_string(),
            }]
        );
        assert_eq!(
            live_world(&mut app),
            before,
            "the refusal still moved the live world"
        );
    }

    /// ⛔ **AND A SESSION ROOT WITH NO ROOM SET IS REFUSED — THE THIRD AND LAST
    /// ACCESSOR THAT COULD ANSWER `None`.**
    ///
    /// ⚠ **THE ONLY ONE OF THE THREE I CANNOT NAME A PRODUCTION ROAD TO**, and
    /// saying so is the point: a session root always carries a room set. It is
    /// checked because the alternative is a PARTIAL publication reported as
    /// success — the geometry and platform state written, the active room
    /// silently left where it was, a session colliding against one room while
    /// believing it is in another.
    #[test]
    fn a_session_root_with_no_room_set_is_refused() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component;

        let mut app = bevy::prelude::App::new();
        ambition_platformer2d_shared_tangle::construction::register_inactive_candidate_filter(
            app.world_mut(),
        );
        app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
        app.add_message::<ambition_platformer2d_actor_spawn::SpawnActorRequest>();
        // A root that carries geometry and its content binding, and no room set.
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ambition_platformer2d_core::RoomGeometry(empty_spec("n").world.clone()),
        );
        insert_session_world_component(
            app.world_mut(),
            super::transaction::ActiveContentBinding(ContentBinding::content_unstated(Default::default(),
            )),
        );
        // ⛔ THE PREMISE, both halves: there IS a root (or this arm is the
        // no-root one wearing a different name), and it carries no room set.
        assert!(
            ambition_platformer2d_shared_tangle::lifecycle::session_world_entity(app.world())
                .is_some(),
            "the fixture built no session root at all"
        );
        assert!(
            ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(
                app.world()
            )
            .is_none(),
            "the fixture's root carries a room set, so there is nothing to refuse"
        );

        stage_the_candidate(&mut app, candidate_plan(&sprite_content), Vec::new());

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(
            !verification.published,
            "a room published a world into a root that cannot seat it: {verification:?}"
        );
        assert!(
            verification.staged_violations.contains(
                &super::transaction::StagedWorldViolation::NoRoomSetToPublishInto
            ),
            "got {:?}",
            verification.staged_violations
        );
    }

    /// ⛔⛤ **A ROOM THAT STAGES A WORLD WITH NOWHERE TO PUT IT IS REFUSED.**
    ///
    /// `apply_world_replacement` writes onto the root handed in by the
    /// transaction's own scope (`session_world_component_mut_at`), and there is
    /// no root to hand in when none is live. ⚠ THIS SAID
    /// `session_world_component_mut` UNTIL 2026-09-18 — the *"which root is LIVE
    /// right now"* question that the 2026-09-15 review moved the publication OFF.
    /// Without this check the room
    /// would PUBLISH, report `room-loaded`, and leave the geometry, the active
    /// room and the platform state exactly as they were — and a caller that
    /// staged a whole world and got nothing would have no way to tell that from
    /// success.
    ///
    /// ⚠ **REACHABLE BY ORDERING, NOT ONLY BY MISUSE.** Session activation queues
    /// its room build BEFORE it spawns the session root, which is exactly why
    /// activation commits through `spawn_contents` and stages no world at all.
    #[test]
    fn a_room_that_stages_a_world_with_no_session_root_is_refused() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut app = bevy::prelude::App::new();
        ambition_platformer2d_shared_tangle::construction::register_inactive_candidate_filter(
            app.world_mut(),
        );
        app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
        app.add_message::<ambition_platformer2d_actor_spawn::SpawnActorRequest>();
        // ⛔ THE PREMISE: no session root at all, which is the whole subject.
        assert!(
            ambition_platformer2d_shared_tangle::lifecycle::session_world_entity(app.world())
                .is_none(),
            "the fixture has a session root, so this arm is about something else"
        );

        stage_the_candidate(&mut app, candidate_plan(&sprite_content), Vec::new());

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(
            !verification.published,
            "a room published a world into nothing and called it success: \
             {verification:?}"
        );
        assert!(
            verification.staged_violations.contains(
                &super::transaction::StagedWorldViolation::NoSessionRootToPublishInto
            ),
            "got {:?}",
            verification.staged_violations
        );
    }

    /// Stage the candidate to replace the live room `replaces` and run it.
    fn stage_the_candidate_as(
        app: &mut bevy::prelude::App,
        plan: RoomConstructionPlan,
        outgoing: Vec<Entity>,
        replaces: Option<LiveRoomInstance>,
    ) {
        let mints = next_mint(app);
        bevy::ecs::system::RunSystemOnce::run_system_once(
            app.world_mut(),
            move |mut commands: Commands| {
                plan.replace_live_world(
                    &mut commands,
                    outgoing.iter().map(|entity| (*entity, false)),
                    None,
                    None,
                    None,
                    succession(replaces, mints),
                    Vec::new(),
                );
            },
        )
        .expect("the staging system runs");
    }

    /// The live room each planned root stands in, by its identity.
    fn rooms_of_planned_roots(
        app: &mut bevy::prelude::App,
    ) -> Vec<(String, Option<LiveRoomInstance>)> {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(
            &ambition_platformer2d_shared_tangle::sim_id::SimId,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        ), bevy::prelude::Without<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot,
        >>();
        let mut rooms: Vec<_> = query
            .iter(world)
            .map(|(id, room)| (id.as_str().to_string(), room.map(|room| room.0)))
            .collect();
        rooms.sort_by(|a, b| a.0.cmp(&b.0));
        rooms
    }

    /// OW1 cut 1: a staged room's occupants belong to the live room its
    /// publication mints, not to the room they replace.
    ///
    /// A plan is prepared per room and reused on every visit, so the instance
    /// is a fact of the publication. The room root the publication replaces is
    /// re-seated as the minted instance (OW1 cut 3).
    #[test]
    fn a_staged_room_belongs_to_the_live_room_its_publication_mints() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform);
        let replaced = *ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<
            LiveRoomInstance,
        >(app.world())
        .expect("the fixture has a live room root");
        assert_eq!(replaced, LiveRoomInstance::ACTIVATION);
        stage_the_candidate_as(&mut app, candidate_plan(&sprite_content), outgoing, Some(replaced));

        let live = *ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<
            LiveRoomInstance,
        >(app.world())
        .expect("the live room root survives its publication");
        assert_eq!(live, replaced.next(), "the publication minted another live room");
        let rooms = rooms_of_planned_roots(&mut app);
        assert!(!rooms.is_empty(), "the candidate room built no roots");
        assert!(
            rooms.iter().all(|(_, room)| *room == Some(live)),
            "the published room's occupants do not all belong to live room {live}: {rooms:?}"
        );
    }

    /// OW1 cut 3a: a publication writes the live room it replaces, and no other.
    ///
    /// The session holds a second live room, #7, with its own geometry. The
    /// control: replacing #0 creates root #1 with the candidate's geometry.
    /// The subject: #7 keeps its instance and its
    /// geometry. With one geometry on the session root, as before this cut,
    /// the two rooms could not be told apart.
    #[test]
    fn a_publication_writes_only_the_live_room_it_replaces() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_platformer2d_shared_tangle::lifecycle::{
            RoomInstanceRoot, SessionRoot, live_room_root, session_world_component,
        };
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform);
        let scope = session_world_component::<SessionRoot>(app.world())
            .expect("the fixture has a session root")
            .0;
        let elsewhere = (0..7).fold(LiveRoomInstance::ACTIVATION, |room, _| room.next());
        let mut other = empty_spec("n").world.clone();
        other.name = "elsewhere".into();
        app.world_mut()
            .spawn((live_room_root(scope, elsewhere), ambition_platformer2d_core::RoomGeometry(other)));

        stage_the_candidate_as(
            &mut app,
            candidate_plan(&sprite_content),
            outgoing,
            Some(LiveRoomInstance::ACTIVATION),
        );

        let world = app.world_mut();
        let mut rooms: Vec<(String, String)> = world
            .query_filtered::<(&LiveRoomInstance, &ambition_platformer2d_core::RoomGeometry), bevy::prelude::With<RoomInstanceRoot>>()
            .iter(world)
            .map(|(live, geometry)| (live.to_string(), geometry.0.name.clone()))
            .collect();
        rooms.sort();
        assert_eq!(
            rooms,
            vec![
                (LiveRoomInstance::ACTIVATION.next().to_string(), "candidate".to_string()),
                (elsewhere.to_string(), "elsewhere".to_string()),
            ],
            "the publication did not write exactly the live room it replaces"
        );
    }

    /// Stage the candidate with an explicit succession, and run it.
    fn stage_the_candidate_with(
        app: &mut bevy::prelude::App,
        plan: RoomConstructionPlan,
        outgoing: Vec<Entity>,
        succession: super::transaction::LiveRoomSuccession,
    ) {
        bevy::ecs::system::RunSystemOnce::run_system_once(app.world_mut(), move |mut commands: Commands| {
            plan.replace_live_world(
                &mut commands,
                outgoing.iter().map(|entity| (*entity, false)),
                None,
                None,
                None,
                Some(succession),
                Vec::new(),
            );
        },
        )
        .expect("the staging system runs");
    }

    /// A session with live rooms #0 and #1: the activation room, and a second
    /// live room the session has already minted.
    fn two_live_rooms() -> (bevy::prelude::App, Vec<Entity>) {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            SessionRoot, live_room_root, session_world_component, session_world_component_mut,
        };
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform);
        let scope = session_world_component::<SessionRoot>(app.world())
            .expect("the fixture has a session root")
            .0;
        let second = LiveRoomInstance::ACTIVATION.next();
        assert!(
            session_world_component_mut::<RoomSet>(app.world_mut())
                .expect("the fixture has a room set")
                .mint_live_room(second),
            "a fresh session mints #1 first"
        );
        let mut other = empty_spec("n").world.clone();
        other.name = "elsewhere".into();
        let n = session_world_component::<RoomSet>(app.world())
            .and_then(|rooms| rooms.definition_by_id("n"))
            .expect("the fixture's set has room `n`");
        app.world_mut()
            .spawn((live_room_root(scope, second), ambition_platformer2d_core::RoomGeometry(other), n));
        (app, outgoing)
    }

    /// The live rooms, by instance, and the id of the room each instantiates.
    fn live_room_definitions(app: &mut bevy::prelude::App) -> Vec<(LiveRoomInstance, String)> {
        let world = app.world_mut();
        let mut roots = world.query_filtered::<
            (&LiveRoomInstance, &ambition_platformer2d_world::rooms::LiveRoomDefinition,
        ),
            bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot,
        >>();
        let definitions: Vec<_> = roots.iter(world).map(|(live, definition)| (*live, definition.clone())).collect();
        let rooms = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet,
        >(world)
            .expect("the session keeps its room set");
        let mut named: Vec<_> = definitions
            .into_iter()
            .map(|(live, definition)| (live, rooms.spec(&definition).id.clone()))
            .collect();
        named.sort();
        named
    }

    /// OW1 cut 5e: which room a live room instantiates is a fact of its own
    /// root, and a publication writes only the root it replaces.
    ///
    /// Live rooms #0 and #1 both instantiate room `n`. The candidate, room
    /// `candidate`, replaces #0. The control: before publication, both roots
    /// read `n`. The subject: after it, the replaced root (now #2) reads
    /// `candidate` and #1 still reads `n`. With one `RoomSet::active` index,
    /// as before this cut, the publication moved it for every live room, so
    /// #1 read `candidate` too.
    #[test]
    fn a_publication_seats_only_the_live_room_it_replaces_in_its_room() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let first = LiveRoomInstance::ACTIVATION;
        let (second, third) = (first.next(), first.next().next());
        let (mut app, outgoing) = two_live_rooms();
        assert_eq!(
            live_room_definitions(&mut app),
            vec![(first, "n".to_string()), (second, "n".to_string())],
            "control: the fixture's two live rooms do not both instantiate `n`"
        );
        stage_the_candidate_as(&mut app, candidate_plan(&sprite_content), outgoing, Some(first));
        assert_eq!(
            live_room_definitions(&mut app),
            vec![(second, "n".to_string()), (third, "candidate".to_string())],
            "the publication did not seat exactly the live room it replaces in the candidate's room"
        );
    }

    /// The live rooms, by instance, and the geometry each holds.
    fn live_rooms(app: &mut bevy::prelude::App) -> Vec<(LiveRoomInstance, String)> {
        let world = app.world_mut();
        let mut rooms: Vec<_> = world
            .query_filtered::<(&LiveRoomInstance, &ambition_platformer2d_core::RoomGeometry), bevy::prelude::With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>>()
            .iter(world)
            .map(|(live, geometry)| (*live, geometry.0.name.clone()))
            .collect();
        rooms.sort();
        rooms
    }

    /// OW1 cut 5a: a publication mints the session's next live room, not the
    /// next one after the room it replaces.
    ///
    /// Live rooms #0 and #1 are both live. Replacing #0 seats that root as #2,
    /// and #1 keeps its identity. Advancing the replaced root, as before this
    /// cut, gave it #1 too: two live rooms with one identity. The control is a
    /// room staged to mint #1, as that rule pinned it: it is refused
    /// (`StaleMint`) before anything is torn down.
    #[test]
    fn a_publication_mints_the_sessions_next_live_room() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let first = LiveRoomInstance::ACTIVATION;
        let (second, third) = (first.next(), first.next().next());

        let (mut app, outgoing) = two_live_rooms();
        stage_the_candidate_with(
            &mut app,
            candidate_plan(&sprite_content),
            outgoing,
            super::transaction::LiveRoomSuccession::replacing(first, second),
        );
        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(!verification.published, "control: a room pinned to an identity already minted published");
        assert!(
            verification.staged_violations.contains(&super::transaction::StagedWorldViolation::StaleMint {
                mints: second,
                next: third,
            }),
            "got {:?}",
            verification.staged_violations
        );

        let (mut app, outgoing) = two_live_rooms();
        stage_the_candidate_as(&mut app, candidate_plan(&sprite_content), outgoing, Some(first));
        assert_eq!(
            live_rooms(&mut app),
            vec![(second, "elsewhere".to_string()), (third, "candidate".to_string())],
            "the publication did not seat the replaced root as the session's next live room"
        );
        assert_eq!(
            ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(app.world())
                .expect("the session keeps its room set")
                .next_live_room(),
            third.next(),
            "the session's counter did not move past the room it minted"
        );
    }

    /// OW1 cut 5b: a publication's world is the live room it replaces and the
    /// one it mints, not every live room of the session.
    ///
    /// Live rooms #0 and #1 are both live. A body with the identity the candidate
    /// authors stands in one of them, and the candidate replaces #0. The
    /// control puts the body in #0: the candidate supersedes it, and
    /// publication despawns it. The subject puts it in #1: it is another
    /// instance's occupant, and it stands. With the baseline and the verifier
    /// scoped to the session, #1's body was superseded by a candidate in
    /// another room.
    #[test]
    fn a_publication_leaves_the_other_live_rooms_occupants_standing() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        let authored = candidate_plan(&sprite_content)
            .features
            .planned_sim_ids()
            .into_iter()
            .find(|id| id.as_str().contains("occupant"))
            .expect("the candidate authors its occupant");
        let after_publication = |room: LiveRoomInstance| {
            let (mut app, outgoing) = two_live_rooms();
            let world = app.world_mut();
            let body = world
                .spawn((authored.clone(), RoomScopedEntity, InRoomInstance(room)))
                .id();
            stage_the_candidate_as(&mut app, candidate_plan(&sprite_content), outgoing, Some(first));
            let verification = app
                .world()
                .resource::<crate::LastConstructionVerification>()
                .clone();
            (verification.published, app.world().get_entity(body).is_ok())
        };
        assert_eq!(
            after_publication(first),
            (true, false),
            "control: the candidate did not supersede an occupant of the room it replaces"
        );
        assert_eq!(
            after_publication(second),
            (true, true),
            "the publication did not publish, or took an occupant of another live room"
        );
    }

    /// OW1 cut 6c: a publication that opens a live room leaves the room it
    /// leaves whole.
    ///
    /// Live room #0 is room `n`. Two bodies stand in it, and a third wears the
    /// identity the candidate authors. The subject opens #1 from #0 as the
    /// candidate: #0 is still `n` with all three bodies in it, and #1 is
    /// `candidate` with its occupant in it. The control replaces #0 with the
    /// same candidate: one live room is left, its two bodies are retired and
    /// the third is superseded. When "replace" was the only succession, as
    /// before this cut, a crossing always retired the room it left.
    #[test]
    fn a_publication_that_opens_a_live_room_leaves_the_room_it_leaves_whole() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use super::transaction::LiveRoomSuccession;
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        let authored = candidate_plan(&sprite_content)
            .features
            .planned_sim_ids()
            .into_iter()
            .find(|id| id.as_str().contains("occupant"))
            .expect("the candidate authors its occupant");
        let occupant = authored.as_str().to_string();
        let after_publication = |succession: LiveRoomSuccession| {
            let platform = MovingPlatformState::from_authored(
                ae::Vec2::new(10.0, 20.0),
                ae::Vec2::new(32.0, 8.0),
                64.0,
                10.0,
            );
            let (mut app, outgoing) = last_good_world(platform);
            for body in &outgoing {
                app.world_mut().entity_mut(*body).insert(InRoomInstance(first));
            }
            app.world_mut()
                .spawn((authored.clone(), RoomScopedEntity, InRoomInstance(first)));
            // A room that stays live retires nothing, so the crossing that
            // opens a room stages no outgoing roster.
            let outgoing = if succession.keeps_left() { Vec::new() } else { outgoing };
            stage_the_candidate_with(&mut app, candidate_plan(&sprite_content), outgoing, succession);
            let published = app
                .world()
                .resource::<crate::LastConstructionVerification>()
                .published;
            let mut bodies = rooms_of_planned_roots(&mut app);
            bodies.sort();
            (published, live_room_definitions(&mut app), bodies)
        };
        assert_eq!(
            after_publication(LiveRoomSuccession::replacing(first, second)),
            (
                true,
                vec![(second, "candidate".to_string())],
                vec![(occupant.clone(), Some(second))],
            ),
            "control: replacing the room did not retire it and everything in it"
        );
        assert_eq!(
            after_publication(LiveRoomSuccession::opening(first, second)),
            (
                true,
                vec![(first, "n".to_string()), (second, "candidate".to_string())],
                vec![
                    ("placement:n_body_a".to_string(), Some(first)),
                    ("placement:n_body_b".to_string(), Some(first)),
                    (occupant.clone(), Some(first)),
                    (occupant.clone(), Some(second)),
                ],
            ),
            "the publication that opens a live room did not leave the room it leaves whole"
        );
    }

    /// OW1 cut 6e: a crossing into a room another player holds joins that
    /// live room, and builds nothing.
    ///
    /// Live room #0 is room `n` with two bodies. Live room #1 is room
    /// `candidate`, and the other player's body `held` is in it. The subject
    /// joins #1 from #0 as the candidate. When it retires #0 (nobody stays),
    /// #1 is the one live room, with `held` in it, and the candidate's
    /// occupant is not built. When it keeps #0 (a player stays), #0 and its
    /// bodies stand beside #1. Nothing is minted either way. A publication
    /// that opens or replaces into `candidate` instead would build a second
    /// live room of it, #2, which is what every crossing into a held room did
    /// before this cut: it is refused (`DefinitionAlreadyLive`), and both live
    /// rooms stand as they were. A crossing staged to join a room that is not
    /// there is refused.
    #[test]
    fn a_crossing_into_a_room_another_player_holds_joins_it() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use super::transaction::LiveRoomSuccession;
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, SessionRoot, live_room_root, session_world_component, session_world_component_mut,
        };
        let first = LiveRoomInstance::ACTIVATION;
        let (second, third) = (first.next(), first.next().next());
        let claims_after = std::cell::Cell::new(Vec::new());
        let after_publication = |succession: LiveRoomSuccession| {
            let platform = MovingPlatformState::from_authored(
                ae::Vec2::new(10.0, 20.0),
                ae::Vec2::new(32.0, 8.0),
                64.0,
                10.0,
            );
            let (mut app, outgoing) = last_good_world(platform);
            for body in &outgoing {
                app.world_mut().entity_mut(*body).insert(InRoomInstance(first));
            }
            // Bob: slot 1 drives a body in #0 (OW4's claims).
            app.world_mut()
                .entity_mut(outgoing[0])
                .insert(ambition_characters::control::DrivingParticipant(ambition_characters::control::PlayerSlot(1),
                ),
            );
            let scope = session_world_component::<SessionRoot>(app.world())
                .expect("the fixture has a session root")
                .0;
            assert!(
                session_world_component_mut::<RoomSet>(app.world_mut())
                    .expect("the fixture has a room set")
                    .mint_live_room(second),
                "a fresh session mints #1 first"
            );
            let candidate = session_world_component::<RoomSet>(app.world())
                .and_then(|rooms| rooms.definition_by_id("candidate"))
                .expect("the fixture's set has room `candidate`");
            app.world_mut()
                .spawn((
                    live_room_root(scope, second),
                    ambition_platformer2d_core::RoomGeometry(candidate_spec().world.clone()),
                ))
                .insert(candidate);
            app.world_mut().spawn((
                ambition_platformer2d_shared_tangle::sim_id::SimId::placement("held"),
                RoomScopedEntity,
                InRoomInstance(second),
                // The player who holds #1: slot 0.
                ambition_characters::control::DrivingParticipant(ambition_characters::control::PlayerSlot(0),
                ),
            ));
            let outgoing = if succession.keeps_left() { Vec::new() } else { outgoing };
            stage_the_candidate_with(&mut app, candidate_plan(&sprite_content), outgoing, succession);
            let verification = app
                .world()
                .resource::<crate::LastConstructionVerification>()
                .clone();
            let mut bodies = rooms_of_planned_roots(&mut app);
            bodies.sort();
            let next = session_world_component::<RoomSet>(app.world())
                .expect("the session keeps its room set")
                .next_live_room();
            // Who holds each live room after the publication: (room, slots).
            let claims: Vec<(LiveRoomInstance, Vec<u8>)> = ambition_platformer2d_session::rooms::residency::live_room_claims_in(app.world_mut(),
                )
                .into_iter()
                .map(|(room, claims)| (room, claims.iter().map(|claim| claim.slot.0).collect()))
                .collect();
            claims_after.set(claims);
            (verification, live_room_definitions(&mut app), bodies, next)
        };
        let held = |room| ("placement:held".to_string(), Some(room));
        let n_bodies = |room| {
            vec![
                ("placement:n_body_a".to_string(), Some(room)),
                ("placement:n_body_b".to_string(), Some(room)),
            ]
        };

        // One live room per room. With a player staying, the publication
        // opens; with nobody staying, it replaces #0.
        for (succession, outgoing_bodies) in [
            (LiveRoomSuccession::opening(first, third), n_bodies(first)),
            (LiveRoomSuccession::replacing(first, third), n_bodies(first)),
        ] {
            let (verification, rooms, bodies, next) = after_publication(succession);
            assert_eq!(
                (
                    verification.published,
                    verification
                        .staged_violations
                        .contains(&super::transaction::StagedWorldViolation::DefinitionAlreadyLive { live: second }),
                    rooms,
                    bodies,
                    next,
                ),
                (
                    false,
                    true,
                    vec![(first, "n".to_string()), (second, "candidate".to_string())],
                    [vec![held(second)], outgoing_bodies].concat(),
                    third,
                ),
                "{succession:?} built a second live room of `candidate` beside #1, or did not keep both \
                 rooms whole: (published, refused, rooms, bodies, next): {:?}",
                verification.staged_violations
            );
        }

        let (verification, rooms, bodies, next) = after_publication(LiveRoomSuccession::joining(first, second, true));
        assert!(verification.published, "{:?}", verification.staged_violations);
        assert_eq!(
            (rooms, bodies, next),
            (vec![(second, "candidate".to_string())], vec![held(second)], third),
            "a crossing that joins the held room and retires the one it leaves did not leave that room the one live room"
        );

        let (verification, rooms, bodies, next) = after_publication(LiveRoomSuccession::joining(first, second, false));
        assert!(verification.published, "{:?}", verification.staged_violations);
        assert_eq!(
            (rooms, bodies, next),
            (
                vec![(first, "n".to_string()), (second, "candidate".to_string())],
                [vec![held(second)], n_bodies(first)].concat(),
                third,
            ),
            "a crossing that joins the held room and keeps the one it leaves did not leave both whole"
        );

        // OW2's refused arm: a refused transfer retains state. Both live rooms
        // and their bodies stand as they were, and nothing is minted.
        let stale = (0..7).fold(first, |room, _| room.next());
        let (verification, rooms, bodies, next) =
            after_publication(LiveRoomSuccession::joining(first, stale, true));
        assert_eq!(
            (
                verification.published,
                verification
                    .staged_violations
                    .contains(&super::transaction::StagedWorldViolation::StaleJoinedRoom { joins: stale }),
                rooms,
                bodies,
                next,
            ),
            (
                false,
                true,
                vec![(first, "n".to_string()), (second, "candidate".to_string())],
                [vec![held(second)], n_bodies(first)].concat(),
                third,
            ),
            "a crossing staged to join a room that is not there was not refused with both live rooms \
             and their bodies retained: (published, refused as stale, rooms, bodies, next): {:?}",
            verification.staged_violations
        );
        // OW4: a refused crossing releases no claim. Bob (slot 1) still holds
        // #0 and the player in #1 (slot 0) still holds #1.
        assert_eq!(
            claims_after.take(),
            vec![(first, vec![1]), (second, vec![0])],
            "a refused crossing released a claim: (room, slots that hold it)"
        );
    }

    /// A publication that brings its own room set (a hot reload) carries each
    /// live room it keeps into that set by the room's id. Alice reloads her
    /// room `n` (#0) while Bob holds `candidate` (#1), and the reloaded set
    /// orders the rooms another way: `[other, n, candidate]`. The reload
    /// publishes #2, and Bob's room is still `candidate`, where the index he
    /// had (1) is `n` in the new set. A set without `candidate` is refused,
    /// and both rooms stand. A reload whose room is the room Bob holds is
    /// refused as a second live room of it.
    #[test]
    fn a_reload_that_brings_a_room_set_keeps_the_other_live_rooms_rooms() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use super::transaction::{LiveRoomSuccession, StagedWorldViolation};
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, SessionRoot, live_room_root, session_world_component, session_world_component_mut,
        };
        let first = LiveRoomInstance::ACTIVATION;
        let (second, third) = (first.next(), first.next().next());
        let plan_of = |definition: ambition_platformer2d_world::rooms::LiveRoomDefinition| {
            let recipes = ambition_platformer2d_construction::engine_construction_registry();
            let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
            let sheets = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
            RoomConstructionPlan::prepare_definition(definition,
                &PlacementLoweringRegistry::default(),
                &features::RoomContentStagingRegistry::default(),
                None,
                SessionSpawnScope::UNSCOPED,
                features::ActorConstructionContext::new(&sprite_content, &recipes, &catalog, &sheets, ambition_characters::held_items::test_held_items(), ContentBinding::content_unstated(Default::default()),
                )
                    .with_prepared(fixture_cast()),
            )
            .expect("the reloaded room plans")
        };
        let reload = |next: Vec<RoomSpec>, room: &str| {
            let platform = MovingPlatformState::from_authored(
                ae::Vec2::new(10.0, 20.0),
                ae::Vec2::new(32.0, 8.0),
                64.0,
                10.0,
            );
            let (mut app, outgoing) = last_good_world(platform);
            for body in &outgoing {
                app.world_mut().entity_mut(*body).insert(InRoomInstance(first));
            }
            let scope = session_world_component::<SessionRoot>(app.world())
                .expect("the fixture has a session root")
                .0;
            assert!(
                session_world_component_mut::<RoomSet>(app.world_mut())
                    .expect("the fixture has a room set")
                    .mint_live_room(second),
                "a fresh session mints #1 first"
            );
            let candidate = session_world_component::<RoomSet>(app.world())
                .and_then(|rooms| rooms.definition_by_id("candidate"))
                .expect("the fixture's set has room `candidate`");
            app.world_mut()
                .spawn((
                    live_room_root(scope, second),
                    ambition_platformer2d_core::RoomGeometry(candidate_spec().world.clone()),
                ))
                .insert(candidate);
            let next = RoomSet::from_parts_or_panic(room, next, Vec::new());
            let plan = plan_of(next.definition_by_id(room).expect("the reloaded set has the room"));
            bevy::ecs::system::RunSystemOnce::run_system_once(app.world_mut(), move |mut commands: Commands| {
                plan.replace_live_world(
                    &mut commands,
                    outgoing.iter().map(|entity| (*entity, false)),
                    None,
                    Some(next.clone()),
                    None,
                    Some(LiveRoomSuccession::replacing(first, third)),
                    Vec::new(),
                );
            },
            )
            .expect("the staging system runs");
            let verification = app
                .world()
                .resource::<crate::LastConstructionVerification>()
                .clone();
            (verification.published, verification.staged_violations, live_room_definitions(&mut app),
            )
        };

        let (published, violations, rooms) =
            reload(vec![empty_spec("other"), empty_spec("n"), candidate_spec()], "n",
        );
        assert!(published, "the reload of Alice's room was refused: {violations:?}");
        assert_eq!(
            rooms,
            vec![(second, "candidate".to_string()), (third, "n".to_string())],
            "Bob's room did not keep its room across the new set, or Alice's reload did not publish"
        );

        let (published, violations, rooms) = reload(vec![empty_spec("other"), empty_spec("n")], "n");
        assert_eq!(
            (published, violations, rooms),
            (
                false,
                vec![StagedWorldViolation::LiveRoomNotInNextSet { live: second, room: "candidate".to_string() }],
                vec![(first, "n".to_string()), (second, "candidate".to_string())],
            ),
            "a set that deletes Bob's room: (published, violations, rooms)"
        );

        let (published, violations, rooms) =
            reload(vec![candidate_spec(), empty_spec("n")], "candidate");
        assert_eq!(
            (published, violations.contains(&StagedWorldViolation::DefinitionAlreadyLive { live: second }), rooms),
            (false, true, vec![(first, "n".to_string()), (second, "candidate".to_string())]),
            "a reload into the room Bob holds: (published, refused as a second live room, rooms)"
        );
    }

    /// A room staged for a live room another publication has already minted is
    /// refused before anything is torn down: its occupants would belong to a
    /// room the session is not in.
    #[test]
    fn a_room_staged_for_a_stale_live_room_is_refused() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform);
        let live = LiveRoomInstance::ACTIVATION.next().next();
        // Two publications have replaced the activation room since.
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            live,
        );
        let before = live_world(&mut app);
        let stale = LiveRoomInstance::ACTIVATION;
        stage_the_candidate_as(&mut app, candidate_plan(&sprite_content), outgoing, Some(stale));

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(
            !verification.published,
            "a room staged to replace live room {stale} published over live room {live}"
        );
        assert!(
            verification.staged_violations.contains(
                &super::transaction::StagedWorldViolation::StaleRoomInstance { replaces: stale }
            ),
            "got {:?}",
            verification.staged_violations
        );
        assert_eq!(live_world(&mut app), before, "a refused room changed the live world");
    }

    /// ⛔ **AND A ROOM WHOSE GEOMETRY IS NOT ITS OWN IS REFUSED.**
    ///
    /// The index and the geometry travel together from one plan, so this is a
    /// caller pairing a plan with an index into a different SET — which is
    /// exactly what the hot-reload road does, and the one place they can
    /// disagree. Publishing it seats the session in one room and collides it
    /// against another.
    #[test]
    fn a_room_whose_geometry_is_not_its_own_is_refused() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform);
        let before = live_world(&mut app);

        // The plan seats room `n` and still carries the candidate room's geometry.
        let mut plan = candidate_plan(&sprite_content);
        plan.definition = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<RoomSet>(app.world())
            .and_then(|rooms| rooms.definition_by_id("n"))
            .expect("the live set has room `n`");
        stage_the_candidate(&mut app, plan, outgoing);

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(
            !verification.published,
            "a room published one room's index with another's geometry: {verification:?}"
        );
        assert!(
            verification.staged_violations.iter().any(|violation| matches!(
                violation,
                super::transaction::StagedWorldViolation::GeometryIsNotTheTargetRoom { .. }
            )),
            "got {:?}",
            verification.staged_violations
        );
        assert_eq!(
            live_world(&mut app),
            before,
            "the refusal still moved the live world"
        );
    }

    /// ⭐ **AND THE SUCCESS ARM, WHICH IS WHAT MAKES THE ONE ABOVE FALSIFIABLE.**
    /// The identical fixture, minus the stale binding: the candidate publishes,
    /// N's bodies are swept, and all four pieces of world state move together.
    #[test]
    fn an_admitted_candidate_room_replaces_the_playable_world_completely() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let platform = MovingPlatformState::from_authored(
            ae::Vec2::new(10.0, 20.0),
            ae::Vec2::new(32.0, 8.0),
            64.0,
            10.0,
        );
        let (mut app, outgoing) = last_good_world(platform);
        stage_the_candidate(&mut app, candidate_plan(&sprite_content), outgoing.clone());

        let verification = app
            .world()
            .resource::<crate::LastConstructionVerification>()
            .clone();
        assert!(verification.published, "{:?}", verification.staged_violations);
        assert_eq!(
            app.world_mut()
                .resource_mut::<bevy::ecs::message::Messages<
                    ambition_platformer2d_world::rooms::RoomLoaded,
                >>()
                .drain()
                .count(),
            1,
            "an admitted room publishes `RoomLoaded` exactly once"
        );

        let (geometry, active, platforms, ids) = live_world(&mut app);
        assert_eq!(geometry, "candidate", "the geometry never became the candidate's");
        assert_eq!(active, "candidate", "the session is still pointed at the old room");
        assert_eq!(platforms, 1, "the candidate's platform state never published");
        assert_eq!(
            ids,
            vec!["placement:occupant".to_string()],
            "the published roster is not exactly the candidate's: N's bodies \
             survived their own retirement, or the candidate never became visible"
        );
        for entity in &outgoing {
            assert!(
                app.world().get_entity(*entity).is_err(),
                "the outgoing room was never swept, so two rooms' bodies are live"
            );
        }
        // ⛔ PUBLICATION ADOPTS THE STATE AND THEN DROPS THE CARRIER. A published
        // entity still holding a replacement that has already been applied is a
        // second copy of the world waiting for somebody to apply again.
        assert_eq!(
            staged_worlds_alive(&mut app, &candidate_plan(&sprite_content)),
            0,
            "publication left the staged world standing after adopting it"
        );
    }

    #[test]
    fn commit_receipt_matches_the_prepared_root_roster() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut spec = empty_spec("receipt");
        spec.enemy_spawns
            .push(ambition_platformer2d_world::rooms::Authored::new(
                "enemy-1",
                "enemy",
                ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(16.0)),
                ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                    ambition_entity_catalog::placements::CharacterBrain::Custom("combatant".into()),
                    "combatant",
                ),
            ));
        let plan = prepare(&sprite_content, spec).expect("plan");
        let expected = plan.predicted_authoritative_ids().clone();
        let expected_id = plan.id().clone();

        let mut app = bevy::prelude::App::new();
        app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
        // ⛔ THE COMPOSITION PRODUCTION BUILDS. Room construction builds
        // every root hidden, and `transaction::open` REFUSES a world that cannot
        // hide one rather than validating candidates in plain sight — so a bare
        // `App` here is a fixture that never reaches the subject.
        ambition_platformer2d_shared_tangle::construction::register_inactive_candidate_filter(
            app.world_mut(),
        );
        app.add_message::<ambition_platformer2d_actor_spawn::SpawnActorRequest>();
        {
            let mut commands = app.world_mut().commands();
            plan.spawn_contents(
                &mut commands,
                transaction::PublicationRetention::UntilTheVerdictIsRecorded,
                crate::CommitFactsSource::TheWorldAtTheCommit,
            );
        }
        app.world_mut().flush();

        let receipt = app.world().resource::<LastRoomConstructionCommit>();
        assert_eq!(receipt.plan_id, expected_id);
        assert_eq!(receipt.room_id, "receipt");
        assert_eq!(receipt.authoritative_ids, expected);

        // The roster speaks the `SimId` namespace now (it is derived from the
        // construction plan, whose derived rows have no authored spelling). A
        // family-loop enemy's body only receives its `SimId` from `ensure_sim_id`
        // AFTER verification, so map its authored `FeatureId` through the same
        // `placement:` spelling the roster uses for authored roots.
        let actual = {
            let mut query = app
                .world_mut()
                .query::<&ambition_combat::components::FeatureId>();
            query
                .iter(app.world())
                .map(|feature| {
                    ambition_platformer2d_shared_tangle::sim_id::SimId::placement(&feature.0)
                        .to_string()
                })
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(
            actual, expected,
            "the committed authoritative roots must match the prepared roster",
        );
    }

    #[test]
    fn plan_rejects_a_same_id_room_spec_changed_after_preparation() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let plan = prepare(&sprite_content, empty_spec("mutable")).expect("plan");
        let mut changed = empty_spec("mutable");
        changed.world.spawn.x += 1.0;
        assert!(plan.matches_room_spec(plan.spec()));
        assert!(!plan.matches_room_spec(&changed));
    }

    /// Prepare room `index` of a WORLD, against what that world remembers about
    /// its occurrences. The pair is one argument on purpose — see
    /// [`features::OccurrenceContinuity`].
    fn prepare_in_world(sprite_content: &ambition_sprite_sheet::SpriteContent,
        world: &[RoomSpec],
        index: usize,
        remembered: &ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences,
    ) -> Result<RoomConstructionPlan, RoomConstructionError> {
        prepare_in_world_with_minted(sprite_content, world, index, remembered, None)
    }

    fn prepare_in_world_with_minted(sprite_content: &ambition_sprite_sheet::SpriteContent,
        world: &[RoomSpec], index: usize,
        remembered: &ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences,
        minted: Option<&ambition_platformer2d_shared_tangle::lifecycle::MintedItemBaseline>,
    ) -> Result<RoomConstructionPlan, RoomConstructionError> {
        let recipes = ambition_platformer2d_construction::engine_construction_registry();
        let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
        let sheets = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let mut construction =
            features::ActorConstructionContext::new(&sprite_content, &recipes, &catalog, &sheets, ambition_characters::held_items::test_held_items(), ContentBinding::content_unstated(Default::default()),
        )
                .with_prepared(fixture_cast());
        let set = RoomSet::from_parts_or_panic(&world[index].id, world.to_vec(), Vec::new());
        construction.continuity = Some(features::OccurrenceContinuity {
            remembered,
            world: &set,
            minted,
        });
        RoomConstructionPlan::prepare_definition(ambition_platformer2d_world::rooms::LiveRoomDefinition::standalone(world[index].clone()),
            &PlacementLoweringRegistry::default(),
            &features::RoomContentStagingRegistry::default(),
            None,
            SessionSpawnScope::UNSCOPED,
            construction,
        )
    }

    /// Where one planned row would put the occurrence it builds.
    fn planned_position(
        plan: &RoomConstructionPlan,
        sim_id: &ambition_platformer2d_shared_tangle::sim_id::SimId,
    ) -> Option<ae::Vec2> {
        plan.features
            .construction()
            .entities()
            .iter()
            .find(|entity| entity.sim_id() == sim_id)
            .map(|entity| match entity.parameters() {
                ambition_platformer2d_construction::ActorConstructionParams::GroundItem { spec, .. } => spec.pos,
                other => {
                    panic!("the planned row is not the ground item it was authored as: {other:?}")
                }
            })
    }

    /// A ROOM REBUILDS AN OCCURRENCE WHOSE RECORD LIVES NEXT DOOR — and the
    /// room that owns the record does NOT rebuild it. One row, both halves.
    ///
    /// This is room construction ceasing to be a pure function of one
    /// `RoomSpec`: what a room owes the world is its current RESIDENCY, derived
    /// from the world's definitions plus the authoritative disposition of every
    /// occurrence, and an occurrence carried out of the room that minted it and
    /// put down elsewhere belongs to the room it is lying in.
    #[test]
    fn a_room_reinstates_an_occurrence_whose_record_lives_next_door() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut home = empty_spec("blink_run");
        home.ground_items
            .push(ambition_platformer2d_world::rooms::GroundItemSpec {
                regrow_seconds: None,
                regrow_limit: None,
                hang_seconds: None,
                errand_only_where_placed: false,
                id: "axe".into(),
                name: "Axe".into(),
                held_item: "gun_sword".into(),
                pos: ae::Vec2::new(10.0, 20.0),
                half_extent: ae::Vec2::splat(8.0),
            });
        let world = vec![home, empty_spec("portal_bridge")];
        let axe = ambition_platformer2d_shared_tangle::sim_id::SimId::placement("axe");
        let left_at = ae::Vec2::new(300.0, 64.0);

        // ── NOBODY HAS TOUCHED IT: the home room authors it where it says ────
        // The baseline that makes the two claims below changes rather than
        // coincidences.
        let untouched = Default::default();
        let plan = prepare_in_world(&sprite_content, &world, 0, &untouched).expect("home plan");
        assert_eq!(
            planned_position(&plan, &axe),
            Some(ae::Vec2::new(10.0, 20.0)),
            "an untouched record is authored at its own coordinates"
        );
        assert!(prepare_in_world(&sprite_content, &world, 1, &untouched)
            .expect("neighbour plan")
            .predicted_authoritative_ids()
            .is_empty());

        // ── IT WAS CARRIED NEXT DOOR AND PUT DOWN ───────────────────────────
        let mut remembered =
            ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences::default();
        // ⚠ CARRIED, then put down — in that order, because that is the road.
        // The ledger refuses a placement for an id it does not already hold as
        // a live occurrence, so a fixture that jumps straight to `Placed` is
        // modelling a relocation that cannot happen.
        remembered.republish_custody([axe.clone()].into_iter().collect());
        assert!(
            remembered
                .republish_placements(
                    "portal_bridge",
                    [(axe.clone(), left_at)].into_iter().collect(),
                )
                .is_empty(),
            "an occurrence that passed through custody may be put down"
        );

        // HALF ONE: the room it is lying in builds it, at the position it was
        // left, from a record that room does not own.
        let away = prepare_in_world(&sprite_content, &world, 1, &remembered).expect("destination plan");
        assert_eq!(
            planned_position(&away, &axe),
            Some(left_at),
            "'portal_bridge' owes the world this occurrence: it is lying there, \
             and the only record that can rebuild it belongs to 'blink_run'"
        );
        let row = away
            .features
            .construction()
            .entities()
            .iter()
            .find(|entity| entity.sim_id() == &axe)
            .expect("the row asserted above");
        assert!(
            matches!(
                row.origin(),
                ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { source, .. }
                    if source.as_str() == "blink_run"
            ),
            "and its PROVENANCE still names the room that authored it — it was \
             moved, not re-created somewhere else: {:?}",
            row.origin(),
        );

        // HALF TWO: the room that authors the record does not build it.
        let home_again = prepare_in_world(&sprite_content, &world, 0, &remembered).expect("home plan");
        assert_eq!(
            planned_position(&home_again, &axe),
            None,
            "'blink_run' must not mint a second occurrence of a record whose \
             first one is lying in 'portal_bridge'"
        );
    }
    #[test]
    fn continuity_rechecks_authored_and_suppressed_records_without_other_room_dependencies() {
        use ambition_platformer2d_shared_tangle::{lifecycle::AuthoredOccurrences, sim_id::SimId};
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let mut spec = empty_spec("east");
        spec.ground_items.push(ambition_platformer2d_world::rooms::GroundItemSpec {
            regrow_seconds: None,
            regrow_limit: None,
            hang_seconds: None,
            errand_only_where_placed: false,
            id: "axe".into(), name: "Axe".into(), held_item: "gun_sword".into(),
            pos: ae::Vec2::new(80.0, 80.0), half_extent: ae::Vec2::splat(8.0),
        });
        spec.gravity_zones.push(ambition_platformer2d_world::rooms::GravityZoneSpec {
            id: "gravity".into(), name: "gravity".into(), center: ae::Vec2::splat(80.0),
            half_extent: ae::Vec2::splat(20.0), dir: ae::Vec2::Y,
            oscillate_amplitude: 0.0, oscillate_freq: 0.0,
        });
        let world = vec![spec];
        let initial = AuthoredOccurrences::default();
        let plan = prepare_in_world(&sprites, &world, 0, &initial).unwrap();
        let mut unrelated = initial.clone();
        unrelated.consume([SimId::placement("another-room")]);
        assert!(plan.matches_continuity(&unrelated.outlook_for("east"), None));
        let replanned = prepare_in_world(&sprites, &world, 0, &unrelated).unwrap();
        assert_eq!(plan.id(), replanned.id(), "cache history must not change an equivalent plan identity");
        for id in ["axe", "gravity"] {
            let mut taken = unrelated.clone(); taken.consume([SimId::placement(id)]);
            assert!(!plan.matches_continuity(&taken.outlook_for("east"), None));
            let suppressed = prepare_in_world(&sprites, &world, 0, &taken).unwrap();
            assert!(suppressed.matches_continuity(&taken.outlook_for("east"), None));
            assert!(!suppressed.matches_continuity(&initial.outlook_for("east"), None),
                "a record omitted from the plan remains a dependency");
        }
    }

    #[test]
    fn continuity_rechecks_foreign_arrivals_and_their_positions() {
        use ambition_platformer2d_shared_tangle::{lifecycle::AuthoredOccurrences, sim_id::SimId};
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let mut home = empty_spec("west");
        home.ground_items.push(ambition_platformer2d_world::rooms::GroundItemSpec {
            regrow_seconds: None,
            regrow_limit: None,
            hang_seconds: None,
            errand_only_where_placed: false,
            id: "axe".into(), name: "Axe".into(), held_item: "gun_sword".into(),
            pos: ae::Vec2::splat(80.0), half_extent: ae::Vec2::splat(8.0),
        });
        let world = vec![home, empty_spec("east")];
        let initial = AuthoredOccurrences::default();
        let empty = prepare_in_world(&sprites, &world, 1, &initial).unwrap();
        let mut arrived = initial.clone();
        assert!(arrived.admit_crossing(SimId::placement("axe"), "east", ae::Vec2::splat(120.0)));
        assert!(!empty.matches_continuity(&arrived.outlook_for("east"), None));
        let planned = prepare_in_world(&sprites, &world, 1, &arrived).unwrap();
        assert!(planned.matches_continuity(&arrived.outlook_for("east"), None));
        assert!(arrived.admit_crossing(SimId::placement("axe"), "east", ae::Vec2::splat(160.0)));
        assert!(!planned.matches_continuity(&arrived.outlook_for("east"), None));
        assert!(arrived.admit_crossing(SimId::placement("axe"), "west", ae::Vec2::splat(160.0)));
        assert!(!planned.matches_continuity(&arrived.outlook_for("east"), None));
        assert!(arrived.admit_crossing(SimId::placement("axe"), "east", ae::Vec2::new(0.0, 80.0)));
        let positive_zero = prepare_in_world(&sprites, &world, 1, &arrived).unwrap();
        assert!(arrived.admit_crossing(SimId::placement("axe"), "east", ae::Vec2::new(-0.0, 80.0)));
        let negative_zero = prepare_in_world(&sprites, &world, 1, &arrived).unwrap();
        assert_ne!(positive_zero.id(), negative_zero.id());
        assert!(!positive_zero.matches_continuity(&arrived.outlook_for("east"), None),
            "cache equivalence must use the same float policy as peer identity");
    }

    #[test]
    fn continuity_rechecks_the_recipe_of_a_reinstated_runtime_mint() {
        use ambition_platformer2d_shared_tangle::{lifecycle::AuthoredOccurrences, sim_id::SimId};
        use ambition_platformer2d_shared_tangle::lifecycle::{MintedItemBaseline, MintedItemDescription};
        let sprites = ambition_sprite_sheet::test_support::shared_sprites();
        let world = vec![empty_spec("east")];
        let id = SimId::placement("mint");
        let mut ledger = AuthoredOccurrences::default();
        ledger.admit_mints("east", [(id.clone(), ae::Vec2::splat(80.0))].into_iter().collect());
        let mut minted = MintedItemBaseline::default();
        minted.adopt([(id.clone(), MintedItemDescription {
            origin: ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic {
                parent: SimId::placement("maker"), sequence: 1 }, held_item: "gun_sword".into(),
            half_extent: ae::Vec2::new(7.0, 5.5),
        })].into_iter().collect());
        let plan = prepare_in_world_with_minted(&sprites, &world, 0, &ledger, Some(&minted)).unwrap();
        let outlook = ledger.outlook_for("east");
        assert!(plan.matches_continuity(&outlook, Some(&minted)));
        assert!(!plan.matches_continuity(&outlook, None));
        let mut description = minted.description_of(&id).unwrap().clone();
        description.origin = ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Dynamic {
            parent: SimId::placement("maker"), sequence: 2 };
        minted.adopt([(id, description)].into_iter().collect());
        assert!(!plan.matches_continuity(&outlook, Some(&minted)));
    }

    mod batch_arrivals {
        use super::*;
        use super::super::transaction::{LiveRoomSuccession, StagedArrival, StagedWorldViolation};
        use ambition_platformer2d_shared_tangle::lifecycle::{
            CustodyDurability, InCustodyOf, InRoomInstance,
        };

        fn body(world: &mut bevy::prelude::World, room: LiveRoomInstance, id: &str) -> Entity {
            let sprites = ambition_sprite_sheet::test_support::shared_sprites();
            let seed = ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed::new(
                &sprites, id, id,
                ae::Aabb::new(ae::Vec2::new(20.0, 30.0), ae::Vec2::splat(8.0)),
                ambition_entity_catalog::placements::CharacterBrain::Passive, &[],
            );
            world.spawn((seed.into_components(), ae::MotionModel::default(),
                ambition_platformer2d_shared_tangle::sim_id::SimId::placement(id),
                RoomScopedEntity, InRoomInstance(room))).id()
        }

        fn stage(
            app: &mut bevy::prelude::App,
            subjects: [Entity; 2],
            outgoing: Vec<Entity>,
            held: bool,
            succession: LiveRoomSuccession,
        ) -> transaction::PublicationHandle {
            let sprites = ambition_sprite_sheet::test_support::shared_sprites();
            let plan = candidate_plan(&sprites);
            bevy::ecs::system::RunSystemOnce::run_system_once(app.world_mut(), move |mut commands: Commands| {
                let arrivals = subjects.into_iter().enumerate().map(|(index, subject)| StagedArrival {
                    subject, arrival: ae::Vec2::new(100.0 + index as f32 * 40.0, 200.0),
                    air_jumps: 1, momentum: ae::movement::ArrivalMomentum::Reset,
                    material: None,
                });
                let succession = Some(succession);
                if held {
                    plan.replace_live_world_held(&mut commands,
                        outgoing.iter().map(|entity| (*entity, false)),
                        None, None, arrivals, succession, Vec::new())
                } else {
                    plan.replace_live_world(&mut commands,
                        outgoing.iter().map(|entity| (*entity, false)),
                        None, None, arrivals, succession, Vec::new())
                }
            }).expect("the batch staging system runs")
        }

        #[test]
        fn bodies_from_two_rooms_arrive_together_with_their_custody() {
            let first = LiveRoomInstance::ACTIVATION;
            let (second, third) = (first.next(), first.next().next());
            let (mut app, outgoing) = two_live_rooms();
            let a = body(app.world_mut(), first, "member-a");
            let b = body(app.world_mut(), second, "member-b");
            let stays = body(app.world_mut(), second, "stays");
            let carried = app.world_mut().spawn((InRoomInstance(second), InCustodyOf {
                custodian: b, durability: CustodyDurability::Restored,
            })).id();
            let nested = app.world_mut().spawn((InRoomInstance(second), InCustodyOf {
                custodian: carried, durability: CustodyDurability::Restored,
            })).id();
            stage(&mut app, [a, b], vec![a, b], false, LiveRoomSuccession::opening(first, third));
            let verification = app.world().resource::<crate::LastConstructionVerification>();
            assert!(verification.published, "{:?}", verification.staged_violations);
            for (index, member) in [a, b].into_iter().enumerate() {
                assert_eq!(app.world().get::<InRoomInstance>(member), Some(&InRoomInstance(third)));
                assert_eq!(app.world().get::<ae::BodyKinematics>(member).unwrap().pos,
                    ae::Vec2::new(100.0 + index as f32 * 40.0, 200.0));
            }
            for item in [carried, nested] {
                assert_eq!(app.world().get::<InRoomInstance>(item), Some(&InRoomInstance(third)));
            }
            assert_eq!(app.world().get::<InCustodyOf>(nested).unwrap().custodian, carried);
            assert_eq!(app.world().get::<InCustodyOf>(carried).unwrap().custodian, b);
            assert_eq!(app.world().get::<InRoomInstance>(stays), Some(&InRoomInstance(second)));
            assert!(outgoing.into_iter().all(|entity| app.world().get_entity(entity).is_ok()));
            assert_eq!(live_room_definitions(&mut app).len(), 3);
        }

        #[test]
        fn a_batch_can_join_a_live_destination_without_rebuilding_it() {
            use ambition_platformer2d_shared_tangle::lifecycle::{
                SessionRoot, live_room_root_for, session_world_component,
            };
            let first = LiveRoomInstance::ACTIVATION;
            let second = first.next();
            let (mut app, mut outgoing) = two_live_rooms();
            let scope = session_world_component::<SessionRoot>(app.world()).unwrap().0;
            let target_root = live_room_root_for(app.world(), scope, second).unwrap();
            let definition = session_world_component::<RoomSet>(app.world()).unwrap()
                .definition_by_id("candidate").unwrap();
            app.world_mut().entity_mut(target_root).insert((definition,
                ae::RoomGeometry(candidate_spec().world.clone())));
            let a = body(app.world_mut(), first, "member-a");
            let b = body(app.world_mut(), second, "member-b");
            let stays = body(app.world_mut(), second, "stays");
            outgoing.extend([a, b]);
            stage(&mut app, [a, b], outgoing, false,
                LiveRoomSuccession::joining(first, second, true));
            assert!(app.world().resource::<crate::LastConstructionVerification>().published);
            for member in [a, b, stays] {
                assert_eq!(app.world().get::<InRoomInstance>(member), Some(&InRoomInstance(second)));
            }
            assert!(app.world().get_entity(target_root).is_ok());
            assert_eq!(live_room_definitions(&mut app), vec![(second, "candidate".into())]);
            assert_eq!(rooms_of_planned_roots(&mut app), vec![
                ("placement:member-a".into(), Some(second)),
                ("placement:member-b".into(), Some(second)),
                ("placement:stays".into(), Some(second)),
            ]);
        }

        #[test]
        fn a_batch_cannot_place_the_same_body_twice() {
            let first = LiveRoomInstance::ACTIVATION;
            let (mut app, outgoing) = two_live_rooms();
            let a = body(app.world_mut(), first, "member-a");
            stage(&mut app, [a, a], outgoing.clone(), false,
                LiveRoomSuccession::opening(first, first.next().next()));
            let verification = app.world().resource::<crate::LastConstructionVerification>();
            assert!(!verification.published);
            assert_eq!(verification.staged_violations,
                vec![StagedWorldViolation::DuplicateArrival { subject: a }]);
            assert_eq!(app.world().get::<InRoomInstance>(a), Some(&InRoomInstance(first)));
            assert!(outgoing.into_iter().all(|entity| app.world().get_entity(entity).is_ok()));
        }

        #[test]
        fn one_incomplete_member_refuses_the_whole_batch() {
            let first = LiveRoomInstance::ACTIVATION;
            let (mut app, outgoing) = two_live_rooms();
            let a = body(app.world_mut(), first, "member-a");
            let b = body(app.world_mut(), first.next(), "member-b");
            let before = app.world().get::<ae::BodyKinematics>(a).unwrap().pos;
            app.world_mut().entity_mut(b).remove::<ae::BodyJumpState>();
            stage(&mut app, [a, b], outgoing.clone(), false,
                LiveRoomSuccession::opening(first, first.next().next()));
            let verification = app.world().resource::<crate::LastConstructionVerification>();
            assert!(!verification.published);
            assert!(verification.staged_violations.contains(&StagedWorldViolation::SubjectCannotArrive { subject: b }));
            assert_eq!(app.world().get::<ae::BodyKinematics>(a).unwrap().pos, before);
            assert_eq!(app.world().get::<InRoomInstance>(a), Some(&InRoomInstance(first)));
            assert!(outgoing.into_iter().all(|entity| app.world().get_entity(entity).is_ok()));
            assert_eq!(live_room_definitions(&mut app).len(), 2);
        }

        #[test]
        fn a_held_batch_rechecks_every_member_before_it_publishes() {
            let first = LiveRoomInstance::ACTIVATION;
            let (mut app, outgoing) = two_live_rooms();
            let a = body(app.world_mut(), first, "member-a");
            let b = body(app.world_mut(), first.next(), "member-b");
            let before = app.world().get::<ae::BodyKinematics>(a).unwrap().pos;
            let publication = stage(&mut app, [a, b], outgoing.clone(), true,
                LiveRoomSuccession::opening(first, first.next().next()));
            app.world_mut().despawn(b);
            assert!(!transaction::commit_held_publication(app.world_mut(), publication));
            assert!(!transaction::publication_succeeded(app.world(), publication));
            assert_eq!(app.world().get::<ae::BodyKinematics>(a).unwrap().pos, before);
            assert_eq!(app.world().get::<InRoomInstance>(a), Some(&InRoomInstance(first)));
            assert!(outgoing.into_iter().all(|entity| app.world().get_entity(entity).is_ok()));
            assert_eq!(live_room_definitions(&mut app).len(), 2);
        }

        /// ⭐ REL3: A LATE REFUSAL CHANGES NO RELATION, AND AN ACCEPTED CUT
        /// SETTLES THEM. Member `a` holds a captive that stays and rides a
        /// mount. Held, the batch is refused at its final check because `b`
        /// is gone: the hold, the ride and every member's room are as they
        /// were. The same batch committed takes the mount with its rider (an
        /// attachment, though the rider is room-scoped and the mount in no
        /// custody) and releases the hold the crossing splits.
        #[test]
        fn a_late_refusal_keeps_relations_and_an_accepted_batch_settles_them() {
            use ambition_combat::capture::CapturedBy;
            use ambition_mount::{MountSlot, RidingOn};
            let first = LiveRoomInstance::ACTIVATION;
            let relate = |app: &mut bevy::prelude::App| {
                let a = body(app.world_mut(), first, "member-a");
                let b = body(app.world_mut(), first.next(), "member-b");
                let captive = body(app.world_mut(), first, "captive");
                let mount = body(app.world_mut(), first, "mount");
                app.world_mut().entity_mut(captive).insert(CapturedBy {
                    captor: a, hold_offset_local: ae::Vec2::new(10.0, 0.0), hold_point: None,
                });
                app.world_mut().entity_mut(a).insert(RidingOn { mount });
                app.world_mut().entity_mut(mount).insert(MountSlot { rider: Some(a) });
                (a, b, captive, mount)
            };

            let (mut app, outgoing) = two_live_rooms();
            let (a, b, captive, mount) = relate(&mut app);
            let publication = stage(&mut app, [a, b], outgoing.clone(), true,
                LiveRoomSuccession::opening(first, first.next().next()));
            app.world_mut().despawn(b);
            assert!(!transaction::commit_held_publication(app.world_mut(), publication));
            app.update();
            assert_eq!(app.world().get::<CapturedBy>(captive).map(|held| held.captor), Some(a), "a refused crossing released the hold");
            assert_eq!(ambition_mount::active_mount_in(app.world(), a), Some(mount), "a refused crossing ended the ride");
            for member in [a, captive, mount] {
                assert_eq!(app.world().get::<InRoomInstance>(member), Some(&InRoomInstance(first)), "a refused crossing moved {member:?}");
            }

            let (mut app, outgoing) = two_live_rooms();
            let (a, b, captive, mount) = relate(&mut app);
            let third = first.next().next();
            let publication = stage(&mut app, [a, b], outgoing, true, LiveRoomSuccession::opening(first, third));
            assert!(transaction::commit_held_publication(app.world_mut(), publication));
            app.update();
            assert_eq!(app.world().get::<InRoomInstance>(mount), Some(&InRoomInstance(third)), "the mount stayed behind its rider");
            assert_eq!(ambition_mount::active_mount_in(app.world(), a), Some(mount), "the ride did not survive a crossing that took both");
            assert_eq!(app.world().get::<InRoomInstance>(captive), Some(&InRoomInstance(first)), "the captive crossed though nothing carries it");
            assert!(app.world().get::<CapturedBy>(captive).is_none(), "a hold between two rooms was kept");
        }
    }

}
