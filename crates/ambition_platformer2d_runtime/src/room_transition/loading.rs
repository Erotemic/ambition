//! Readiness-gated ordinary room transitions.
//!
//! It first becomes an exact [`ambition_load`] transaction, preflights the target without
//! mutating room authority, and may commit only after a later pass of the readiness set, when the
//! required barrier is ready and one-shot authorization succeeds.
//!
//! The transition now carries both construction preflight and concrete room presentation
//! readiness.

use std::sync::Arc;
use std::time::Duration;

use bevy::prelude::{DetectChanges, MessageWriter, NextState, Res, ResMut, Resource};

use ambition_load::{
    BarrierReadiness, LoadBarrierRef, LoadBarrierSpec, LoadCommitRejection, LoadCoordinator,
    LoadEvent, LoadFailure, LoadId, LoadPlanSpec, LoadWorkId, LoadWorkSpec, LoadWorkState,
};
use ambition_platformer2d_publication as publication;
use ambition_platformer2d_world::rooms as world_rooms;

use ambition_platformer2d_session::lifecycle_commit::{LifecycleIntent, PendingIntent};

use ambition_platformer2d_session::room_preparation::RoomPreparation;

const ROOM_READY_BARRIER: &str = "room-transition.ready";
const TARGET_LOOKUP_WORK: &str = "room-transition.target-lookup";
const ARRIVAL_VALIDATION_WORK: &str = "room-transition.arrival-validation";
const CONSTRUCTION_PREFLIGHT_WORK: &str = "room-transition.construction-preflight";
const ROOM_ASSET_WORK_PREFIX: &str = "room-transition.assets";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomTransitionLoadPhase {
    AwaitingReadiness,
    CommitAuthorized,
    Committed,
    Failed,
}

/// A run condition: the active room transition is in `phase`. The readiness
/// systems ask no question of a transition in another phase, or of none.
pub fn a_transition_is_in(phase: RoomTransitionLoadPhase) -> impl FnMut(Res<RoomTransitionLoadState>) -> bool + Clone {
    move |state: Res<RoomTransitionLoadState>| state.active.as_ref().is_some_and(|active| active.phase == phase)
}

/// Marker installed only by presentation-capable hosts.
///
/// When absent, a headless transition may commit as soon as readiness is authorized.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct RoomTransitionPresentationAvailable;

/// Marker installed by a host that answers the room-asset readiness contributor.
///
/// The barrier always DECLARES the asset work item, because "did the destination
/// room's art arrive" is a real question about a room transition whatever host
/// asks it. What differs is who can answer: a host with a sprite catalog, an
/// asset server, and a resolved visual quality builds the target room's manifest
/// and reports settled/failed against it; a headless or minimal host cannot, and
/// its work item is honestly `Skipped` rather than silently pretending an asset
/// loaded.
///
/// Present  the engine leaves the item `Running` and a host system
/// (`ambition_app`'s `contribute_room_transition_assets`) owns resolving it.
/// Absent  the engine skips it as it always did for headless.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct RoomTransitionAssetContributor;

/// Monotonic identity for the App-local inputs that define room construction.
///
/// This is the room-transition consumer of the broader immutable-content epoch:
/// any change to room data, lowering, stagers, or actor catalogs invalidates
/// prefetched plans and prevents an in-flight plan from committing stale content.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct RoomTransitionContentEpoch {
    value: u64,
}

impl RoomTransitionContentEpoch {
    pub fn get(&self) -> u64 {
        self.value
    }

    /// Invalidate every in-flight and prefetched plan.
    ///
    /// The engine advances this for the construction inputs it owns. A host with
    /// construction inputs of its own — Ambition's asset catalog and resolved
    /// visual quality, which decide what a committed room DRAWS — calls this
    /// when those change, instead of the engine naming them. Same epoch, one
    /// meaning: "anything a prepared plan assumed may no longer hold".
    pub fn bump(&mut self) {
        self.value = self.value.wrapping_add(1).max(1);
    }
}

/// Advance the transition content epoch when any construction input changes.
///
/// THE ROOM SET IS COMPARED BY VALUE, NOT BY `is_changed()`, AND THAT IS
/// NOT A STYLE CHOICE. `RoomSet` is rollback-registered state, and a rollback
/// host RESTORES it every frame — so `is_changed()` is TRUE every frame there,
/// whatever the content is doing. This system's write is not idempotent (a bump
/// is a bump), which is exactly the *"change ticks don't rewind"* trap.
///
/// It was invisible until, because the rollback host opened no readiness transactions at all.
///
/// The registries below are ordinary content resources, are not restored, and
/// keep their change-tick reads. The room set is compared against the ids it
/// last had: a restore reproduces them exactly and bumps nothing, while a
/// hot-reload that changes the world's rooms still bumps.
pub fn advance_room_transition_content_epoch_system(
    room_set: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<world_rooms::RoomSet>,
    placement_lowering: Res<
        ambition_platformer2d_construction::placements::PlacementLoweringRegistry,
    >,
    content_staging: Res<
        ambition_platformer2d_publication::construction::RoomContentStagingRegistry,
    >,
    character_catalog: Res<ambition_characters::actor::character_catalog::CharacterCatalog>,
    // Absent in a composition without the boss domain.
    boss_catalog: Option<Res<ambition_boss_encounter::BossCatalog>>,
    mut epoch: ResMut<RoomTransitionContentEpoch>,
    // The room ids this last saw. Allocation-free on the steady path: the
    // comparison walks the two lists and only clones when they genuinely differ.
    mut last_rooms: bevy::prelude::Local<Vec<String>>,
) {
    let rooms_changed = last_rooms.len() != room_set.rooms().len()
        || last_rooms
            .iter()
            .zip(room_set.rooms().iter())
            .any(|(had, now)| had != &now.id);
    if rooms_changed {
        last_rooms.clear();
        last_rooms.extend(room_set.rooms().iter().map(|room| room.id.clone()));
    }
    if rooms_changed
        || placement_lowering.is_changed()
        || content_staging.is_changed()
        || character_catalog.is_changed()
        || boss_catalog.is_some_and(|catalog| catalog.is_changed())
    {
        epoch.bump();
    }
}

#[derive(Clone, Debug)]
pub struct ActiveRoomTransitionLoad {
    pub sequence: u64,
    pub content_epoch: u64,
    pub session_scope: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId>,
    /// The definition of the room the crossing leaves.
    pub source_room: ambition_platformer2d_world::rooms::LiveRoomDefinition,
    pub source_room_id: String,
    /// The destination's definition, resolved once from [`Self::intent`]'s
    /// room address; `None` when it did not resolve. Host-side only: the
    /// intent names the room by address because it is rollback state.
    pub target_room: Option<ambition_platformer2d_world::rooms::LiveRoomDefinition>,
    /// What this transaction is FOR — the semantic crossing, subject
    /// included, exactly as detection recorded it.
    ///
    /// this was a `RoomTransitionRequested` message. The
    /// message described the same crossing a second time, with a resolved zone
    /// and no subject, and only an eager host ever produced one — which is why
    /// the shipped rollback host opened no transaction at all and every room
    /// change in the game went uncovered.
    /// ⭐ THE WHOLE LIFECYCLE INTENT, not only a crossing. A replay in a
    /// composition with no controlled body records
    /// `LifecycleIntent::ReconstituteRoom`, which has no subject and no arrival
    /// and therefore cannot be a `RoomTransitionIntent` — see the accessors
    /// (`target_room`, `subject`, `arrival`, `edge_exit`) this file reads it
    /// through, each of which answers for both shapes.
    pub intent: LifecycleIntent,
    /// The frame that recorded [`Self::intent`]: which transaction this is.
    /// A withdrawal names the transaction it ends by this frame
    /// (`WithdrawnIntent::recorded_on`), so a later intent for the same
    /// crossing is a different transaction.
    pub recorded_on: i32,
    /// The live room the crossing arrived in, from its commit: the subject's
    /// live room after it crossed. `None` before the commit, or when it
    /// cannot be told. The cover waits on this room's art, not on every live
    /// room of the target's definition.
    pub arrived_in: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    pub construction_plan: Option<Arc<publication::RoomConstructionPlan>>,
    pub preparation: Option<ambition_platformer2d_session::room_preparation::RoomPreparation>,
    pub barrier: LoadBarrierRef,
    /// The pass of the readiness set that opened this transaction is not
    /// over.
    ///
    /// `authorize_ready_room_transition_system` runs after the opener in each
    /// pass. In the opening pass it clears this and does no more. So the
    /// authorization comes on a later pass, also when each contributor was
    /// ready at once, and a request and its apply are never in one pass.
    ///
    /// ⛔ IT WAS A TICK UNTIL 2026-10-04 (`commit_not_before_tick`, the tick
    /// of the opening plus one), and a tick does not come while the simulation
    /// is held. A peer session holds the simulation while a crossing waits
    /// (`a_peer_commit_holds_the_simulation`), and its transaction opens after
    /// the hold began. Measured: the transaction stayed `AwaitingReadiness`
    /// with no end, and the crossing could not commit. The tick was a stand-in
    /// for "a later pass"; this is that pass.
    pub opened_this_pass: bool,
    pub cover_required: bool,
    pub cover_presented: bool,
    pub phase: RoomTransitionLoadPhase,
    pub failure: Option<String>,
    pub asset_work_id: LoadWorkId,
    /// The actor names this transition's plan stages, published for the host's
    /// asset contributor so it does not become a second authority on them.
    pub staged_actor_names: Vec<String>,
    pub asset_readiness_complete: bool,
    pub last_asset_progress: Option<(usize, usize)>,
    /// When `last_asset_progress` last MOVED, on the feel clock — the only
    /// thing that separates "waiting" from "stuck".
    ///
    /// The poll computes `RoomAssetReadiness`, which carries `pending` BY NAME, and then keeps
    /// `(settled, total)` and drops the names. Every frame. So a barrier correctly waiting on the
    /// slowest of 129 fetches and one deadlocked on an asset that will never arrive looked
    /// identical, and they want opposite fixes.
    pub asset_progress_since: Option<Duration>,
    /// The explanation for the current stall, once it has earned one — which
    /// assets are still pending, how many, and for how long.
    ///
    /// STATE rather than only a log line, and deliberately: a test can assert
    /// on it, a dev overlay can show it, and it stays available for whoever asks
    /// next instead of scrolling past once. `None` while the barrier is moving,
    /// which is also what makes it the "already explained" flag — one report per
    /// stall, not one per frame.
    pub asset_stall_report: Option<String>,
    pub prefetch_hit: bool,
    /// WHICH checkpoint restore this transaction is preparing, if it is one.
    ///
    /// ⛔⛔ RESOLVED ONCE, WHEN THE TRANSACTION OPENS, and carried from there.
    /// Asking "does an accepted restore have an equal intent" at each later stage
    /// is not the same question: two crossings to one room, with one subject and
    /// one arrival, compare EQUAL, so a transaction opened for a door could be
    /// served a later restore's snapshot — or the reverse — merely by looking
    /// alike. The key is the session's own admitted-operation identity and
    /// cannot be produced by resemblance.
    ///
    /// ⚠ `None` is an ordinary crossing, and it must stay possible: a door
    /// recorded while a restore is outstanding prepares and commits from LIVE
    /// state, which is exactly right.
    pub checkpoint_operation: Option<
        ambition_platformer2d_session::checkpoint::CheckpointOperationKey,
    >,
    /// The ticket of the travel request this crossing is, if it named one.
    pub travel: Option<ambition_platformer2d_session::rooms::TravelTicket>,
    pub construction_preflight_duration: Option<Duration>,
    pub asset_manifest_duration: Option<Duration>,
    pub requested_at: Option<Duration>,
    pub asset_ready_at: Option<Duration>,
    pub ready_at: Option<Duration>,
    pub cover_presented_at: Option<Duration>,
    pub commit_duration: Option<Duration>,
    pub committed_at: Option<Duration>,
}

impl ActiveRoomTransitionLoad {
    /// The destination room's authored id.
    ///
    /// ⭐ DERIVED, NOT STORED, and that is the point. This was a `String` field
    /// sitting beside `intent`, set once from `intent.target_room()` — one fact
    /// in two places on ONE struct, held in agreement by nothing but the
    /// constructor happening to be its only writer. Nothing enforced that, and a
    /// second writer would have been invisible.
    ///
    /// ⚠ IT IS NOT A CACHE. Sibling `target_room` (the `usize` index) IS one and
    /// stays a field: resolving it needs the live `RoomSet`, which this has no
    /// access to. The id needs nothing — the intent is right there — so storing
    /// it bought a copy and no lookup.
    pub fn target_room_id(&self) -> &str {
        self.intent.target_room()
    }

    /// Record settled asset progress and restart the stall clock only when the
    /// progress key changes. All writers use this method so progress and its
    /// timestamp cannot diverge.
    pub fn observe_asset_progress(&mut self, settled: usize, total: usize, now: Duration) -> bool {
        let key = (settled, total);
        if self.last_asset_progress == Some(key) {
            return false;
        }
        self.last_asset_progress = Some(key);
        self.asset_progress_since = Some(now);
        // A moving barrier is not a stalled one, and the next stall will be a
        // different stall — so the explanation is owed again.
        self.asset_stall_report = None;
        true
    }

    /// Match the full admission before a prepared plan or failure is used.
    pub fn describes(&self, operation: &PendingIntent) -> bool {
        self.recorded_on == operation.frame
            && self.intent == operation.kind
            && self.checkpoint_operation == operation.checkpoint_operation
            && self.travel == operation.travel
    }

    fn recorded_operation(&self) -> PendingIntent {
        PendingIntent {
            frame: self.recorded_on,
            kind: self.intent.clone(),
            checkpoint_operation: self.checkpoint_operation,
            travel: self.travel,
        }
    }

    fn same_destination(
        &self,
        operation: &ambition_platformer2d_session::lifecycle_commit::PendingIntent,
        session_scope: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId>,
        content_epoch: u64,
    ) -> bool {
        self.content_epoch == content_epoch
            && self.session_scope == session_scope
            && self.describes(operation)
    }

}

/// Host-side transaction authority for one ordinary room transition.
///
/// One preparation uses the active slot. Repeated detection from the same
/// loading zone is ignored while it is in flight. A different target can replace
/// preparation. Committed presentations settle outside the preparation slot.
#[derive(Resource, Default, Debug)]
pub struct RoomTransitionLoadState {
    next_sequence: u64,
    // Host retries belong to this load only. Do not write a new simulation
    // pin outside the rollback schedule. A rewind can restore the old pin.
    renewal: Option<(u64, RoomPreparation, RoomPreparation)>,
    pub active: Option<ActiveRoomTransitionLoad>,
    settling: Vec<ActiveRoomTransitionLoad>,
    /// The intent of the last transaction that failed, kept after a host with
    /// no loading screen retires it. A peer reads it to say in its input that
    /// it could not prepare the operation (`PreparationVerdict::Failed`): the
    /// next frame opens a new transaction for the same intent, so the failed
    /// one is visible for part of one `Update` only. Cleared when a
    /// transaction for that intent is authorized.
    pub last_failure: Option<PendingIntent>,
}

impl RoomTransitionLoadState {
    pub fn selected_attempt<'a>(&'a self, captured: &'a RoomPreparation) -> &'a RoomPreparation {
        if let Some((sequence, original, next)) = &self.renewal {
            if self.active.as_ref().is_some_and(|active| active.sequence == *sequence)
                && original == captured
            {
                return next;
            }
        }
        captured
    }

    /// Retain the admission and cover until the next load supersedes this barrier.
    pub fn renew(&mut self, previous: &RoomPreparation, next: RoomPreparation) -> bool {
        let Some(active) = self.active.as_mut().filter(|active|
            active.phase == RoomTransitionLoadPhase::CommitAuthorized
            && active.preparation.as_ref() == Some(previous)
            && active.describes(next.admission())) else { return false };
        let original = self.renewal.take().filter(|(seq, _, _)| *seq == active.sequence)
            .map_or_else(|| previous.clone(), |(_, original, _)| original);
        bevy::log::warn!(
            "renew room transition {} attempt={} frame={} epoch={} prefetched={} {:?}",
            active.sequence, next.attempt(), active.recorded_on, active.content_epoch,
            active.prefetch_hit, active.intent
        );
        self.renewal = Some((active.sequence, original, next));
        active.construction_plan = None;
        true
    }

    pub fn presentations(&self) -> impl Iterator<Item = &ActiveRoomTransitionLoad> {
        self.settling.iter().chain(self.active.iter())
    }

    pub fn presentation(&self, sequence: u64) -> Option<&ActiveRoomTransitionLoad> {
        self.presentations().find(|active| active.sequence == sequence)
    }

    pub fn presentation_mut(&mut self, sequence: u64) -> Option<&mut ActiveRoomTransitionLoad> {
        self.settling.iter_mut().chain(self.active.iter_mut()).find(|active| active.sequence == sequence)
    }

    pub fn retire_presentation(&mut self, sequence: u64) -> Option<ActiveRoomTransitionLoad> {
        if self.active.as_ref().is_some_and(|active| active.sequence == sequence) {
            return self.active.take();
        }
        let at = self.settling.iter().position(|active| active.sequence == sequence)?;
        Some(self.settling.remove(at))
    }

    /// The committed payload retains its cover without occupying preparation.
    pub fn begin_settling(&mut self) {
        let active = self.active.take().expect("a committed preparation exists");
        assert_eq!(active.phase, RoomTransitionLoadPhase::Committed);
        self.settling.push(active);
    }

    /// The active or last retired transaction failed for this admission.
    pub fn failed_to_prepare(&self, operation: &PendingIntent) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.phase == RoomTransitionLoadPhase::Failed && active.describes(operation))
            || self.last_failure.as_ref() == Some(operation)
    }

    fn mint_sequence(&mut self) -> u64 {
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.next_sequence
    }
}

/// A presentation belongs to the session that prepared its destination.
pub(super) fn retire_departed_room_presentations_system(
    active_session: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    mut state: ResMut<RoomTransitionLoadState>,
    mut loads: ResMut<LoadCoordinator>,
    mut events: MessageWriter<LoadEvent>,
) {
    let session = active_session.as_deref().and_then(|scope| scope.current());
    let stale: Vec<_> = state.presentations().filter(|active| active.session_scope != session)
        .map(|active| active.sequence).collect();
    for sequence in stale {
        if let Some(active) = state.retire_presentation(sequence) {
            apply_load_command(&mut loads, &mut events,
                ambition_load::LoadCommand::Cancel { load_id: active.barrier.load_id.clone() });
            loads.retire(&active.barrier.load_id);
        }
    }
}

fn apply_load_command(
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
    command: ambition_load::LoadCommand,
) {
    for event in loads.apply(command) {
        events.write(event);
    }
}

/// Cancel the active transaction's load and retire it, and say which
/// transaction it was. The caller has decided that the transaction lost its
/// authority.
fn cancel_active_transaction(
    state: &mut RoomTransitionLoadState,
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
) -> Option<u64> {
    let active = state.active.take()?;
    let load_id = active.barrier.load_id;
    apply_load_command(
        loads,
        events,
        ambition_load::LoadCommand::Cancel {
            load_id: load_id.clone(),
        },
    );
    loads.retire(&load_id);
    Some(active.sequence)
}

pub fn set_room_transition_work_state(
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
    load_id: &LoadId,
    work_id: LoadWorkId,
    state: LoadWorkState,
) {
    apply_load_command(
        loads,
        events,
        ambition_load::LoadCommand::SetWorkState {
            load_id: load_id.clone(),
            work_id,
            state,
        },
    );
}

fn set_work_state(
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
    load_id: &LoadId,
    work_id: &str,
    state: LoadWorkState,
) {
    set_room_transition_work_state(loads, events, load_id, LoadWorkId::new(work_id), state);
}

fn fail_work(
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
    load_id: &LoadId,
    work_id: &str,
    player_message: &str,
    developer_detail: String,
) {
    set_work_state(
        loads,
        events,
        load_id,
        work_id,
        LoadWorkState::Failed(LoadFailure::new(player_message, developer_detail).retryable(true)),
    );
}

fn close_discovery(
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
    barrier: &LoadBarrierRef,
) {
    apply_load_command(
        loads,
        events,
        ambition_load::LoadCommand::SetDiscovery {
            load_id: barrier.load_id.clone(),
            barrier_id: barrier.barrier_id.clone(),
            open: false,
            forecast: None,
        },
    );
}

/// The source room is still intact at every caller, so visible hosts can offer retry/cancel and
/// headless hosts can retire the failed transaction.
pub fn fail_room_transition_commit_precondition(
    state: &mut RoomTransitionLoadState,
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
    sequence: u64,
    detail: String,
) {
    let Some(active) = state
        .active
        .as_mut()
        .filter(|active| active.sequence == sequence)
    else {
        return;
    };
    set_work_state(
        loads,
        events,
        &active.barrier.load_id,
        CONSTRUCTION_PREFLIGHT_WORK,
        LoadWorkState::Failed(
            LoadFailure::new(
                "The destination room could not be activated.",
                detail.clone(),
            )
            .retryable(true),
        ),
    );
    active.phase = RoomTransitionLoadPhase::Failed;
    active.failure = Some(detail.clone());
    bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
}

/// The confirmed crossing waiting to be loaded, or nothing.
///
/// Three resources answer one question: the pending intent, the app's STABLE
/// simulation host, and (for rollback) how far the CURRENT session has confirmed.
/// Bundled because [`begin_room_transition_load_system`] sits at Bevy's
/// 16-parameter ceiling and because "is this crossing safe to act on yet" is one
/// question, not three.
///
/// `ConfirmedFrameBoundary` PRESENCE IS SESSION STATE, NOT HOST IDENTITY.
/// `rollback::stop_session` deliberately removes it while leaving
/// [`crate::SimulationHost::Rollback`] installed. That is a permanent loading screen.
///
/// The stable host owns the policy instead:
/// - render/fixed hosts confirm on arrival;
/// - a rollback host requires both a live boundary and healthy confirmation authority;
///   absence or invalidation means confirmation authority is unavailable, so no
///   transition may begin or continue toward commit.
///
/// ⛔⛔ AND THE AUTHORITY IT ASKS IS THE LIVE GAMEPLAY SESSION'S, which is why
/// [`SessionRollbackConfirmation`] is here rather than a bare resource read.
/// This gate is where the cross-game contamination SURFACED — quit a Smash match
/// to the title, start Ambition, and every door refused, because the unhealthy
/// value this read belonged to the match that had already ended. The fix is not
/// a check in this system; it is that the authority now names its owner and
/// there is no way to read it without naming a scope.
///
/// [`SessionRollbackConfirmation`]: crate::SessionRollbackConfirmation
#[derive(bevy::ecs::system::SystemParam)]
pub struct ConfirmedRoomTransitionIntent<'w, 's> {
    pending: Res<
        'w,
        ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit,
    >,
    host: Res<'w, crate::SimulationHost>,
    boundary: Option<Res<'w, ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    confirmation: crate::SessionRollbackConfirmation<'w, 's>,
    /// ⭐ HAS THE "every transition is refused" EPISODE ALREADY BEEN REPORTED?
    ///
    /// A `Local`, deliberately: this is a property of the LOG and not of the
    /// world, so it must never become rollback state or reach a snapshot. Its
    /// only job is to keep a per-frame condition from printing per frame.
    ///
    /// ⛔ It lives INSIDE this bundle rather than beside it because
    /// `begin_room_transition_load_system` sits at Bevy's system-parameter
    /// ceiling - which is what this module's own doc says, and adding a
    /// seventeenth parameter fails to compile with a `chain` trait-bound error
    /// that names none of this.
    refusal_reported: bevy::prelude::Local<'s, bool>,
}

fn confirmation_frame_for_host(
    host: crate::SimulationHost,
    boundary: Option<&ambition_platformer2d_core::ConfirmedFrameBoundary>,
    confirmation: crate::RollbackConfirmationState,
) -> Option<i32> {
    match host {
        crate::SimulationHost::Rollback => {
            if !confirmation.is_healthy() {
                return None;
            }
            boundary.map(|boundary| boundary.confirmed)
        }
        // An eager host confirms on arrival, unless it publishes a boundary:
        // a host that replays one room publishes one for the replay, so a
        // crossing the replay records waits until every room is back.
        crate::SimulationHost::RenderFrame | crate::SimulationHost::Fixed60Hz => {
            Some(boundary.map_or(i32::MAX, |boundary| boundary.confirmed))
        }
    }
}

impl ConfirmedRoomTransitionIntent<'_, '_> {
    /// Whether this APP is a rollback host. The boundary may disappear when its
    /// current session stops; that does not change the app's simulation host.
    fn is_rollback_host(&self) -> bool {
        self.host.is_rollback()
    }

    /// A stopped rollback session has no authority to promote a speculative intent
    /// into host-side loading work. Crucially, it is NOT an eager host.
    fn rollback_confirmation_unavailable(&self) -> bool {
        self.is_rollback_host()
            && confirmation_frame_for_host(
                *self.host,
                self.boundary.as_deref(),
                self.confirmation.state(),
            )
            .is_none()
    }

    /// The intent WITHOUT asking the confirmation authority — "is somebody
    /// waiting for a room change at all".
    ///
    /// ⛔ Only for reporting. Acting on an unconfirmed intent is exactly what
    /// [`Self::rollback_confirmation_unavailable`] exists to refuse; this is how
    /// the refusal can say whether it is refusing ANYTHING, so a silently
    /// stalled game is distinguishable from an idle one.
    fn get_unconfirmed(&self) -> Option<&LifecycleIntent> {
        Some(&self.pending.peek()?.kind)
    }

    /// The last withdrawal, once the frame it happened on is confirmed.
    fn withdrawn(
        &self,
    ) -> Option<&ambition_platformer2d_session::lifecycle_commit::WithdrawnIntent> {
        let confirmed = confirmation_frame_for_host(
            *self.host,
            self.boundary.as_deref(),
            self.confirmation.state(),
        )?;
        self.pending.confirmed_withdrawal(confirmed)
    }

    fn get(&self) -> Option<&ambition_platformer2d_session::lifecycle_commit::PendingIntent> {
        let confirmed = confirmation_frame_for_host(
            *self.host,
            self.boundary.as_deref(),
            self.confirmation.state(),
        )?;
        // ⭐ TWO VARIANTS NOW. The four in-place reset variants deleted in v140
        // are still gone — a same-room replay BY A BODY is a transition to the
        // room you are standing in. What v146 added is the case that is not a
        // crossing at all: a replay with no controlled body, which rebuilds the
        // room with nobody in it. This road serves both, through the accessors.
        self.pending.confirmed(confirmed)
    }
}

/// Convert loading-zone detections into exact load transactions and perform the
/// mutation-free target preflight.
///
/// Construction preflight is mutation-free, and presentation-capable hosts attach a concrete
/// room asset manifest whose Bevy handles remain required work until they settle.
#[allow(clippy::too_many_arguments)]
pub fn begin_room_transition_load_system(
    // The one description of a crossing, recorded by whatever detected it
    // (a loading zone, a checkpoint resume, a level flag, a retry) and read here
    // only once its originating frame can never be simulated again.
    //
    // Host identity comes from `SimulationHost`; an eager host confirms on arrival, while a
    // rollback host with no current boundary or an unhealthy timeline has no confirmation authority
    // and must not open a transaction.
    mut pending: ConfirmedRoomTransitionIntent,
    mut state: ResMut<RoomTransitionLoadState>,
    content_epoch: Res<RoomTransitionContentEpoch>,
    // ⛔ ON THE SESSION ROOT, beside the `RoomSet` below — see
    // `ActiveContentBinding`. `Option<Single<..>>`, because a bare `Single` would
    // skip this system where the binding is legitimately absent.
    active_binding: Option<
        ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
            ambition_platformer2d_publication::ActiveContentBinding,
        >,
    >,
    // The set, and which room of it each live room is. The room a crossing
    // leaves is its subject's live room (OW1 cut 6b), so a crossing in either
    // of two live rooms opens its own transaction.
    room_set: world_rooms::LiveRoomSpecs,
    construction_services: (
        Res<ambition_platformer2d_construction::placements::PlacementLoweringRegistry>,
        Res<ambition_platformer2d_publication::construction::RoomContentStagingRegistry>,
        Res<ambition_characters::actor::character_catalog::CharacterCatalog>,
        Res<ambition_platformer2d_construction::ActorConstructionRegistry>,
        // Provider-authored sheets (U1 stage B): room construction sizes bodies
        // from their sheets, so a transition needs it beside the catalog.
        Res<ambition_sprite_sheet::character::sheets::AuthoredSheets>,
        ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
            ambition_platformer2d_session::room_preparation::CapturedRoomPreparation,
        >,
    ),
    // `Option`, and absence is a legal answer: a composition with no registered characters is
    // the ordinary case, and an empty registry means "no character states a default" — which is
    // what this route assumed before a definition could state one.
    //
    // outside the `construction_services` tuple deliberately: that tuple reads
    // positionally at the call site (`construction_services.4`), so one more
    // member would be one more number for a reader to decode.
    // PAIRED, and only because a Bevy system stops at sixteen params. The
    // two authorities travel together anyway: a placement names a character and
    // may name the policy that drives it.
    character_authorities: (
        // The cast the running session was frozen with, which a door rebuilds
        // from (`GenerationMechanics::for_live_session`). Not the published
        // `PreparedCharacterRegistry`: that is the next session's.
        Option<Res<ambition_characters::prepared::ActiveSessionCast>>,
        // The published controller policies, so an enemy placement may name
        // one. A composition that publishes none is ordinary, and a placement
        // naming into an absent registry is what refuses.
        Option<Res<ambition_characters::actor::character_catalog::BrainProfileRegistry>>,
        // ⭐ AND WHAT A DEVELOPER HAS FORCED THEM ALL TO, which is a third
        // authority about the same subject and travels with the pair for the
        // same sixteen-parameter reason. Lowering consults it while BUILDING a
        // brain; it used to reach into `ambition_dev_tools` from inside the
        // actor kernel to ask. Absent = no developer tools = the author decides.
        //
        // ⛔ AND IT MUST BE STATED HERE OR THE KNOB IS DEAD ON THIS ROAD. Walking
        // into the Hall is a TRANSITION, and the hall is the one room the brain
        // override exists to re-cast.
        Option<Res<ambition_characters::brain::AuthoredBrainOverride>>,
        // The developer's actor population cap: the same class of authority,
        // stated here for the same reason (the hall is the room it caps).
        Option<Res<ambition_characters::actor::AuthoredPopulationCap>>,
        // ⛔⛤ **THE GENERATION THIS SESSION WAS ACTIVATED UNDER, AND IT OUTRANKS
        // THE APP REGISTRIES ABOVE.** A door is the road a review measured going
        // back to whatever the App held: a session prepared under generation N
        // could walk through a door and have the next room built from N+1's cast
        // because a reload had published one in between. The frozen values win
        // where they exist; see `SessionMechanics`.
        Option<Res<ambition_platformer2d_construction::mechanics::SessionMechanics>>,
        // ⛔ COMPOSITION MODE, in this bundle because a `SystemParam` stops at
        // sixteen and because it belongs with them: it is what says whether the
        // generation above is OWED. Installed only by `ambition_game_shell`'s
        // session plugin — "never inserted by direct-entry apps or headless
        // harnesses" — so its presence distinguishes "this composition owes a
        // generation" from "this one intentionally has none".
        Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SessionGatedSimulation>>,
        // The durable save: the room's `present_when` placements are answered
        // from its flags.
        Option<Res<ambition_persistence::save::AmbitionGameSave>>,
        // The boss catalog frozen with the cast.
        Option<Res<ambition_boss_encounter::ActiveSessionBosses>>,
    ),
    asset_contributor: Option<Res<RoomTransitionAssetContributor>>,
    mut plan_prefetch: Option<ResMut<super::prefetch::RoomConstructionPlanPrefetch>>,
    real_time: Option<Res<bevy::prelude::Time<bevy::prelude::Real>>>,
    active_session: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>>,
    presentation_available: Option<Res<RoomTransitionPresentationAvailable>>,
    mut loads: ResMut<LoadCoordinator>,
    mut load_events: MessageWriter<LoadEvent>,
    // PAIRED, and only because a Bevy system stops at sixteen params: the mode
    // a load may set, and the driven bodies that say whether it may set it.
    // And, for the same reason, the occurrences whose custody this crossing
    // ends (Q38): see `CustodyEndingAtCommit`.
    (mut next_mode, drivers): (
        ResMut<NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>>,
        bevy::prelude::Query<&ambition_characters::control::DrivingParticipant>,
    ),
) {
    let (
        frozen_cast,
        brain_profiles,
        _forced_brains,
        _population_cap,
        generation,
        _session_gate,
        world_save,
        frozen_bosses,
    ) = character_authorities;
    let save_flags = world_save.as_deref().map(|save| move |flag: &str| save.data().flag(flag));
    let world_flags = save_flags.as_ref().map(|flags| flags as &dyn Fn(&str) -> bool);
    // ⛔ THE GENERATION'S VALUES WHEN THERE IS ONE. See `GenerationMechanics`.
    // ⛔⛤ **A DOOR REBUILDS A LIVE ROOM, SO A SHELL SESSION WITHOUT ITS
    // GENERATION REFUSES RATHER THAN FALLING BACK TO THE App.** See
    // `GenerationMechanics::for_live_session` — the `None` here becomes a
    // preparation error below, on the road this system already has for a room it
    // cannot prepare.
    let mechanics =
        ambition_platformer2d_construction::mechanics::GenerationMechanics::for_live_session(
            generation.as_deref(),
            frozen_cast.as_deref(),
            frozen_bosses.as_deref().map(|bosses| bosses as &dyn ambition_platformer2d_construction::RoleRowPlanner),
        );

    // A rollback app stays a rollback app when its session is stopped. If readiness was already
    // in flight, retire only the HOST-SIDE derivative. The rollback-state intent is
    // deliberately untouched here: `Update` is outside the rewound schedule and has no
    // authority to spend it.
    //
    // `Committed` is exempt because the room mutation already happened and the
    // presentation adapter merely owes its post-commit settle/telemetry tail.
    if pending.rollback_confirmation_unavailable() {
        let orphan = state
            .active
            .as_ref()
            .filter(|active| active.phase != RoomTransitionLoadPhase::Committed)
            .map(|active| {
                (
                    active.sequence,
                    active.source_room_id.clone(),
                    active.target_room_id().to_string(),
                    active.barrier.load_id.clone(),
                )
            });
        if let Some((sequence, source_room_id, target_room_id, load_id)) = orphan {
            apply_load_command(
                &mut loads,
                &mut load_events,
                ambition_load::LoadCommand::Cancel {
                    load_id: load_id.clone(),
                },
            );
            loads.retire(&load_id);
            state.active = None;
            bevy::log::error!(
                target: "ambition_platformer2d::room_transition",
                "retired room transition {sequence} ({source_room_id} -> {target_room_id}) because \
                 rollback confirmation authority is unavailable (boundary_present={}, confirmation={:?}, \
                 authority_owner/live_scope={:?}); \
                 refusing to reinterpret a stopped or unhealthy rollback timeline as an eager host",
                pending.boundary.is_some(),
                pending.confirmation.state(),
                pending.confirmation.ownership(),
            );
        }
        // ⛔⛔ AND SAY SO WHEN THERE WAS NOTHING TO ORPHAN, WHICH IS THE CASE
        // THAT WAS SILENT. The error above only fires when a transition was
        // already in flight. A transition that is REFUSED BEFORE IT BEGINS
        // printed nothing at all — so a game that has silently stopped being
        // able to change rooms produced a log in which the only clue was a
        // downstream watchdog eight seconds later saying *"check the
        // room_transition log for a BEGIN with no retirement"*, in a capture
        // that contains no BEGIN because the transition never started.
        //
        // Jon, 2026-08-23, on Mary-O replaying 1-1 forever: *"I don't know why
        // this bug keeps coming back. There is a structural problem... Not sure
        // if logs give any useful information."* They did not, and this is why.
        //
        // ⭐ ONCE PER EPISODE, not per frame: the refusal repeats every tick for
        // as long as the authority is missing, and a per-frame line would bury
        // the thing it is trying to show. The latch clears the moment a
        // transition is admitted again, so a second episode reports a second
        // time.
        else if pending.get_unconfirmed().is_some() && !*pending.refusal_reported {
            *pending.refusal_reported = true;
            bevy::log::error!(
                target: "ambition_platformer2d::room_transition",
                "REFUSING every room transition: this app is a rollback host and its \
                 confirmation authority is unavailable (boundary_present={}, confirmation={:?}, \
                 authority_owner/live_scope={:?}). \
                 A pending intent cannot be promoted, so the room will never change and \
                 whatever asked for it will time out. This is session-scoped state - it is \
                 normally the shape of a session that stopped or never started healthily. \
                 When the two scopes DIFFER, the authority belongs to a session that is over \
                 and this one has none installed yet.",
                pending.boundary.is_some(),
                pending.confirmation.state(),
                pending.confirmation.ownership(),
            );
            ambition_platformer2d_shared_tangle::world_log::world_event(format_args!(
                "room-transition REFUSED boundary={} confirmation={:?} owner/live={:?}",
                pending.boundary.is_some(),
                pending.confirmation.state(),
                pending.confirmation.ownership(),
            ));
        }
        return;
    }
    if *pending.refusal_reported {
        *pending.refusal_reported = false;
        bevy::log::info!(
            target: "ambition_platformer2d::room_transition",
            "room transitions are admitted again; the confirmation authority came back",
        );
        ambition_platformer2d_shared_tangle::world_log::world_event(format_args!(
            "room-transition admitted-again"
        ));
    }

    // A confirmed withdrawal ends the transaction opened for the intent it
    // names. This is the one road by which a rollback host learns that an
    // intent ended without a commit: the absence below can be speculative,
    // the withdrawal's frame cannot.
    if let Some(withdrawn) = pending.withdrawn() {
        let ended = state.active.as_ref().is_some_and(|active| {
            active.phase != RoomTransitionLoadPhase::Committed
                && active.recorded_on == withdrawn.recorded_on
                && active.intent == withdrawn.kind
                && active.checkpoint_operation == withdrawn.checkpoint_operation
        });
        if ended {
            if let Some(sequence) = cancel_active_transaction(&mut state, &mut loads, &mut load_events) {
                // A rollback host never paused for the load, so only an
                // eager host has a mode to give back.
                if !pending.is_rollback_host() {
                    ambition_platformer2d_shared_tangle::world_log::note_game_mode_request(
                        ambition_platformer2d_shared_tangle::schedule::GameMode::Playing,
                        "room_transition_intent_withdrawn",
                    );
                    next_mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Playing);
                }
                bevy::log::info!(
                    target: "ambition_platformer2d::room_transition",
                    "room transition {sequence} cancelled because its intent (recorded on frame {}) \
                     was withdrawn on confirmed frame {}",
                    withdrawn.recorded_on,
                    withdrawn.withdrawn_on,
                );
            }
        }
    }

    let current_session = active_session.as_deref().and_then(|scope| scope.current());
    let Some(operation @ ambition_platformer2d_session::lifecycle_commit::PendingIntent {
        frame: recorded_on,
        kind: intent,
        checkpoint_operation,
        travel,
    }) = pending.get()
    else {
        // On a rollback host, absence in the current simulation can be
        // speculative. Host-side derived state may only be retired by the
        // confirmed lifecycle path or a confirmed withdrawal (above), never
        // inferred from that temporary absence.
        if pending.is_rollback_host() {
            return;
        }

        // A transaction is host-side DERIVED state for an eager simulation
        // intent. If the simulation retracts that intent — most importantly when
        // the crossing body dies — the transaction has lost its authority and
        // must not outlive it.
        //
        // `Committed` is the one deliberate exception: at that point the intent has been spent
        // successfully and the transaction has been handed to the presentation adapter for its
        // post-commit settle/telemetry retirement.
        let orphan = state
            .active
            .as_ref()
            .is_some_and(|active| active.phase != RoomTransitionLoadPhase::Committed);
        if let Some(sequence) = orphan
            .then(|| cancel_active_transaction(&mut state, &mut loads, &mut load_events))
            .flatten()
        {
            ambition_platformer2d_shared_tangle::world_log::note_game_mode_request(
                ambition_platformer2d_shared_tangle::schedule::GameMode::Playing,
                "room_transition_intent_retracted",
            );
            next_mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Playing);
            bevy::log::info!(
                target: "ambition_platformer2d::room_transition",
                "room transition {sequence} cancelled because its confirmed lifecycle intent was retracted"
            );
        }
        return;
    };
    let Some(preparation) = construction_services.5.for_operation(operation) else {
        return;
    };
    {
        let same = state.active.as_ref().is_some_and(|active|
            active.same_destination(operation, current_session, content_epoch.get()));
        let selected = if same { state.selected_attempt(preparation) } else { preparation };
        if same && state.active.as_ref().and_then(|active| active.preparation.as_ref()) == Some(selected) {
            // One transaction owns that destination; a still-pending crossing is not a new one.
            return;
        }

        // The room the crossing leaves. Not known (the subject's live room has
        // gone): the crossing is not described, and the intent waits.
        let Some(source) = room_set.left_by(intent.subject()) else {
            return;
        };
        let renewed = selected != preparation;
        let preparation = selected.clone();
        let superseded = state.active.take().map(|active| active.barrier.load_id);
        // A new attempt: the last one's failure is no longer the fact. A peer
        // that kept it would say `Failed` of the new attempt at once.
        if state.last_failure.as_ref() == Some(operation) {
            state.last_failure = None;
        }
        let sequence = state.mint_sequence();
        if renewed {
            if let Some((seq, _, _)) = &mut state.renewal {
                *seq = sequence;
            }
        } else {
            state.renewal = None;
        }
        let source_room = source.clone();
        let source_room_id = source.id().to_string();
        // The intent names its destination by ADDRESS, because it is rollback
        // state. Resolving it (from the catalog, or by the source that owns the
        // address) is this transaction's first job — and its first way to fail.
        let target = room_set.rooms().resolve(intent.target_room());
        // ⭐ THE INTENT'S OWN ID IS THE LABEL, and that is now a fact rather than
        // a coincidence. This used to resolve the index and read `rooms[i].id`
        // back out, falling back to the intent — a round trip that CANONICALISED,
        // because the lookup also accepted a room's display title. It matches the
        // authored id and nothing else now (`RoomSet::room_index_by_id`), so both
        // branches produced this string and the round trip only hid that a room
        // could arrive here under a second name.
        let target_label = intent.target_room().to_string();
        let load_id = LoadId::new(format!(
            "room-transition:{sequence}:{source_room_id}->{target_label}"
        ));
        let barrier = LoadBarrierRef::new(load_id.clone(), ROOM_READY_BARRIER);
        let asset_work_id = LoadWorkId::new(format!("{ROOM_ASSET_WORK_PREFIX}:{}", target_label,));

        let mut plan = LoadPlanSpec::new(load_id.clone(), format!("Prepare room {target_label}"));
        plan.supersedes = superseded.clone();
        apply_load_command(
            &mut loads,
            &mut load_events,
            ambition_load::LoadCommand::Begin(plan),
        );
        if let Some(old) = superseded {
            // The supersession event has already been published. The room
            // adapter owns no historical telemetry yet, so retire the obsolete
            // resident plan instead of leaking one record per retrigger.
            loads.retire(&old);
        }
        apply_load_command(
            &mut loads,
            &mut load_events,
            ambition_load::LoadCommand::DeclareBarrier {
                load_id: load_id.clone(),
                spec: LoadBarrierSpec::new(ROOM_READY_BARRIER, "Preparing destination room"),
            },
        );
        for spec in [
            LoadWorkSpec::required(
                TARGET_LOOKUP_WORK,
                "Resolve target room",
                ROOM_READY_BARRIER,
            ),
            LoadWorkSpec::required(
                ARRIVAL_VALIDATION_WORK,
                "Validate target arrival",
                ROOM_READY_BARRIER,
            ),
            LoadWorkSpec::required(
                CONSTRUCTION_PREFLIGHT_WORK,
                "Preflight room construction",
                ROOM_READY_BARRIER,
            ),
            LoadWorkSpec::required(
                asset_work_id.clone(),
                format!("Load presentation assets for {target_label}"),
                ROOM_READY_BARRIER,
            ),
        ] {
            apply_load_command(
                &mut loads,
                &mut load_events,
                ambition_load::LoadCommand::UpsertWork {
                    load_id: load_id.clone(),
                    spec,
                },
            );
        }

        // A ROLLBACK HOST DOES NOT PAUSE FOR ITS OWN LOADING SCREEN.
        //
        // and it is not merely unsound, it is wrong for the thing this
        // enables: peers do not stop simulating because one of them is loading.
        // The COVER still goes up — it is driven off `RoomTransitionLoadState`,
        // not off the mode — so the player sees the same screen; the world
        // behind it keeps its own time.
        //
        // AN EAGER HOST PAUSES ONLY WHEN NOTHING ELSE IS IN PLAY (OW1 cut 7t):
        // one live room, and no body of another seat that plays on in it. The
        // `RoomTransition` mode stops every gameplay system of every live room,
        // so a pause for one player's door stopped the other player's room.
        // A crossing no seat drove is the session's own, and it pauses with
        // one live room.
        let nothing_else_in_play = room_set.live_rooms().count() == 1
            && intent.participant().is_none_or(|participant| {
                drivers.iter().all(|driver| driver.0 == participant)
            });
        if !pending.is_rollback_host() && nothing_else_in_play {
            ambition_platformer2d_shared_tangle::world_log::note_game_mode_request(
                ambition_platformer2d_shared_tangle::schedule::GameMode::RoomTransition,
                "room_transition_begin",
            );
            next_mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::RoomTransition);
        }

        let cover_required = presentation_available.is_some();
        // A transition always says it started.
        //
        // The completion telemetry
        // (`ambition_platformer2d::room_transition::performance`) is emitted at RETIREMENT,
        // behind `runtime.owner.take()`, so a transition that never spawned a
        // cover reports nothing at all — and a 34.6s desktop capture containing a
        // real hub -> Hall transition produced ZERO lines from that target while
        // this module's other logs printed fine. An instrument that
        // is silent exactly when the thing it measures goes wrong is worse than
        // no instrument: it reads as "no transitions happened".
        //
        // This one is unconditional and at the START, so the pair (begin, retire)
        // is readable in any capture and a MISSING retirement is itself the
        // signal.
        bevy::log::info!(
            target: "ambition_platformer2d::room_transition::performance",
            "room transition {sequence} BEGIN {source_room_id} -> {target_label}              (cover_required={cover_required})",
        );
        // The same fact on the `[world-event]` marker channel. Not a second
        // emission point: the transition is announced here and only here, and
        // this is that announcement reaching the sink that survives to Android
        // logcat and to a profile timeline, carrying the frame number the
        // tracing line has no room for.
        ambition_platformer2d_shared_tangle::world_log::world_event(format_args!(
            "room-transition begin seq={sequence} {source_room_id} -> {target_label} \
             cover_required={cover_required}"
        ));
        let mut active = ActiveRoomTransitionLoad {
            sequence,
            content_epoch: content_epoch.get(),
            session_scope: current_session,
            source_room,
            source_room_id,
            target_room: target.as_ref().ok().cloned(),
            intent: intent.clone(),
            recorded_on: *recorded_on,
            arrived_in: None,
            construction_plan: None,
            preparation: Some(preparation.clone()),
            barrier: barrier.clone(),
            // Even when every contributor resolves immediately, the
            // authorization comes on a later pass. This makes readiness and
            // commit two real phases and gives Phase 3 a place to insert cover
            // rendering.
            opened_this_pass: true,
            cover_required,
            cover_presented: !cover_required,
            phase: RoomTransitionLoadPhase::AwaitingReadiness,
            failure: None,
            asset_work_id: asset_work_id.clone(),
            staged_actor_names: Vec::new(),
            asset_readiness_complete: false,
            last_asset_progress: None,
            asset_progress_since: None,
            asset_stall_report: None,
            prefetch_hit: false,
            checkpoint_operation: *checkpoint_operation,
            travel: *travel,
            construction_preflight_duration: None,
            asset_manifest_duration: None,
            requested_at: real_time.as_deref().map(|time| time.elapsed()),
            asset_ready_at: None,
            ready_at: None,
            cover_presented_at: None,
            commit_duration: None,
            committed_at: None,
        };

        let target = match target {
            Ok(target) => target,
            Err(refusal) => {
            let detail = format!(
                "transition from '{}' cannot enter: {refusal}",
                active.source_room_id,
            );
            fail_work(
                &mut loads,
                &mut load_events,
                &load_id,
                TARGET_LOOKUP_WORK,
                "The destination room is unavailable.",
                detail.clone(),
            );
            for work in [ARRIVAL_VALIDATION_WORK, CONSTRUCTION_PREFLIGHT_WORK] {
                set_work_state(
                    &mut loads,
                    &mut load_events,
                    &load_id,
                    work,
                    LoadWorkState::Skipped,
                );
            }
            set_room_transition_work_state(
                &mut loads,
                &mut load_events,
                &load_id,
                asset_work_id.clone(),
                LoadWorkState::Skipped,
            );
            close_discovery(&mut loads, &mut load_events, &barrier);
            active.phase = RoomTransitionLoadPhase::Failed;
            active.failure = Some(detail.clone());
            bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
            state.active = Some(active);
            return;
            }
        };
        let target_spec = target.spec();
        set_work_state(
            &mut loads,
            &mut load_events,
            &load_id,
            TARGET_LOOKUP_WORK,
            LoadWorkState::Complete,
        );

        // ⭐ A REBUILD WITH NOBODY IN IT HAS NO ARRIVAL TO VALIDATE, and that is
        // not the same as an arrival that failed validation — `is_finite` on a
        // substituted zero would PASS and place a body at the origin. `None`
        // skips the check because there is nothing being placed.
        // A symbolic arrival names a zone of the destination: one it does
        // not have fails here, in preparation, not at the commit.
        if intent.transfers().any(|transfer| {
            !transfer.arrival.is_finite()
                || transfer.arrival.through_zone().is_some_and(|zone| !target_spec.loading_zones.iter().any(|candidate| candidate.id == zone))
        }) {
            let detail = format!(
                "transition into '{}' has a non-finite arrival or one through a zone it does not have: {:?}",
                target_spec.id,
                intent.arrival(),
            );
            fail_work(
                &mut loads,
                &mut load_events,
                &load_id,
                ARRIVAL_VALIDATION_WORK,
                "The destination arrival is invalid.",
                detail.clone(),
            );
            set_work_state(
                &mut loads,
                &mut load_events,
                &load_id,
                CONSTRUCTION_PREFLIGHT_WORK,
                LoadWorkState::Skipped,
            );
            set_room_transition_work_state(
                &mut loads,
                &mut load_events,
                &load_id,
                asset_work_id.clone(),
                LoadWorkState::Skipped,
            );
            close_discovery(&mut loads, &mut load_events, &barrier);
            active.phase = RoomTransitionLoadPhase::Failed;
            active.failure = Some(detail.clone());
            bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
            state.active = Some(active);
            return;
        }
        set_work_state(
            &mut loads,
            &mut load_events,
            &load_id,
            ARRIVAL_VALIDATION_WORK,
            LoadWorkState::Complete,
        );

        let Some(session_scope) =
            ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::for_optional_active_session(
                active_session.as_deref(),
            )
        else {
            let detail = "room transition has no active session construction scope".to_string();
            fail_work(
                &mut loads,
                &mut load_events,
                &load_id,
                CONSTRUCTION_PREFLIGHT_WORK,
                "The destination room could not be prepared.",
                detail.clone(),
            );
            set_room_transition_work_state(
                &mut loads,
                &mut load_events,
                &load_id,
                asset_work_id.clone(),
                LoadWorkState::Skipped,
            );
            close_discovery(&mut loads, &mut load_events, &barrier);
            active.phase = RoomTransitionLoadPhase::Failed;
            active.failure = Some(detail.clone());
            bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
            state.active = Some(active);
            return;
        };
        // AMBITION_REVIEW(determinism): same as `commit_duration` — wall clock
        // feeding the write-only `construction_preflight_duration` diagnostic,
        // observed by no sim decision and not rollback-registered. Preflight cost
        // is a player-facing latency question, so the feel clock is the right one.
        // THIS WAS `#[cfg(not(target_arch = "wasm32"))] std::time::Instant`,
        // so the one platform whose numbers would explain a slow transition was
        // the one platform that recorded none. `bevy::platform::time::Instant`
        // is `web-time` on wasm and `std` elsewhere, already in the graph, and
        // sub-frame on both — `Time<Real>` is NOT a substitute here, because it
        // advances once per frame and a within-frame span measures zero.
        let construction_preflight_started = bevy::platform::time::Instant::now();
        let continuity = match preparation.continuity() {
            Ok(inputs) => inputs,
            Err(error) => {
                let detail = error.to_string();
                fail_work(&mut loads, &mut load_events, &load_id, CONSTRUCTION_PREFLIGHT_WORK,
                    "The destination room could not be prepared.", detail.clone());
                set_room_transition_work_state(&mut loads, &mut load_events, &load_id,
                    asset_work_id.clone(), LoadWorkState::Skipped);
                close_discovery(&mut loads, &mut load_events, &barrier);
                active.phase = RoomTransitionLoadPhase::Failed;
                active.failure = Some(detail.clone());
                bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
                state.active = Some(active);
                return;
            }
        };
        let selected_ledger = continuity.occurrences.as_ref();
        let selected_minted = continuity.minted.as_ref();
        // the outlook is ROOM-SCOPED, so it is derived for the room being built
        // and for no other: the same ledger answers differently for two rooms,
        // because an occurrence lying in one of them is reinstated there and is
        // simply not that other room's business.
        let occurrence_outlook = selected_ledger
            .map(|ledger| ledger.outlook_for(&target_spec.id))
            .unwrap_or_default();
        let prefetched_construction = plan_prefetch.as_deref_mut().and_then(|cache| {
            cache.promote(
                &super::prefetch::PrefetchIdentity::new(
                    content_epoch.get(),
                    current_session,
                    &active.source_room_id,
                ),
                target_spec,
                &occurrence_outlook,
                selected_minted,
                world_flags,
            )
        });
        active.prefetch_hit = prefetched_construction.is_some();
        let construction_plan_result = match (prefetched_construction, mechanics.as_ref()) {
            // ⛔⛤ **A CACHED PLAN IS NOT A SUBSTITUTE FOR THE AUTHORITY IT WAS
            // DERIVED FROM — MY FIRST VERSION OF THIS MATCH SAID IT WAS.** It
            // read `(Some(plan), _) => Ok(plan)` and argued that a prefetched
            // plan is still legal because it was prepared while the generation
            // WAS live. ⇒ A 2026-09-13 review named the hole that leaves: the
            // prefetch producer refuses to BUILD one without mechanics, but
            // nothing covered mechanics disappearing AFTER the prefetch.
            //
            // ⛔ And the room does not finish being built by the plan.
            // The brain tick's perception extent and the other readers consume
            // the generation at CONSUMPTION time, so the room would come out part
            // generation-N derivative and part current App — exactly the
            // fail-open shape the `for_live_session` rule exists to remove.
            (_, None) => Err(
                publication::RoomConstructionError::LiveGenerationMechanicsMissing,
            ),
            (Some(plan), Some(_)) => Ok(plan),
            (None, Some(mechanics)) => publication::RoomConstructionPlan::prepare_definition(
                target.clone(),
                &construction_services.0,
                &construction_services.1,
                mechanics.bosses(),
                session_scope,
                // A transition rebuilds a room the ACTIVE content already
                // defines, so the plan states the session's LIVE binding — the
                // transition-local counter is a prefetch cache key, not a
                // content generation (same fix reset received). Plus the cast,
                // and the policies a PLACEMENT may name: a room whose enemy
                // spawn authors `brain_profile` resolves it against those.
                ambition_platformer2d_publication::construction::ActorConstructionContext::for_live_room_construction(
                    &construction_services.3,
                    &construction_services.2,
                    mechanics,
                    // ⛔⛤ THE ACTIVE GENERATION, BECAUSE THAT IS WHAT THIS ROOM
                    // IS MADE OF. This passed `content_unstated` and reasoned
                    // *"a transition publishes no content, so it has no
                    // fingerprint of its own to name"* — true about the COMMIT
                    // BOUNDARY and false about provenance. The room behind the
                    // door is built from the generation already running, so that
                    // generation IS its incoming content identity and every root
                    // it mints is stamped with it. Stating nothing left two
                    // peers at different prepared content projecting the same
                    // `TransactionId`.
                    ambition_platformer2d_publication::ActiveContentBinding::live_or(
                        active_binding.as_deref().map(|binding| &**binding),
                        // ⚠ And the transition-local counter is what a fixture
                        // with no session binding has to name, nothing more: it
                        // is a prefetch cache key, not a content generation.
                        ambition_platformer2d_shared_tangle::construction::ContentBinding::content_unstated(
                            ambition_platformer2d_core::ContentEpoch(content_epoch.get()),
                        ),
                    ),
                    brain_profiles.as_deref(),
                    // THE ROAD THAT REBUILDS A ROOM THE SESSION LIVED IN.
                    // This is the only construction road that can meet an
                    // occurrence of its own making still alive, and it is
                    // therefore the only one that states a ledger.
                    //
                    // and it states the WORLD'S DEFINITIONS with it,
                    // because an occurrence lying in the destination may have
                    // been minted by a record next door: a body carried it
                    // through this very road and put it down. The ledger has
                    // already told that record's home room not to author it, so
                    // handing over the memory without the definitions to act on
                    // it would delete the object from the world. They are one
                    // value for exactly that reason.
                    selected_ledger.map(|remembered| {
                        ambition_platformer2d_publication::construction::OccurrenceContinuity {
                            remembered,
                            world: room_set.rooms(),
                            minted: selected_minted,
                        }
                    }),
                )
                .with_world_flags(world_flags),
            )
            .map(Arc::new),
        };
        let construction_plan = match construction_plan_result {
            Ok(plan) => plan,
            Err(error) => {
                let detail = error.to_string();
                fail_work(
                    &mut loads,
                    &mut load_events,
                    &load_id,
                    CONSTRUCTION_PREFLIGHT_WORK,
                    "The destination room could not be prepared.",
                    detail.clone(),
                );
                set_room_transition_work_state(
                    &mut loads,
                    &mut load_events,
                    &load_id,
                    asset_work_id.clone(),
                    LoadWorkState::Skipped,
                );
                close_discovery(&mut loads, &mut load_events, &barrier);
                active.phase = RoomTransitionLoadPhase::Failed;
                active.failure = Some(detail.clone());
                bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
                state.active = Some(active);
                return;
            }
        };
        active.construction_preflight_duration = Some(construction_preflight_started.elapsed());
        let staged_names = construction_plan.content_staged_names();
        active.construction_plan = Some(construction_plan);
        set_work_state(
            &mut loads,
            &mut load_events,
            &load_id,
            CONSTRUCTION_PREFLIGHT_WORK,
            LoadWorkState::Complete,
        );

        // ── The asset contributor seam ──────────────────────────────────
        //
        // "Has the destination room's art arrived" is a real question about a
        // room transition, so the work item is always DECLARED. Answering it
        // needs a sprite catalog, an asset server, and a resolved visual
        // quality — host property, not engine property. A host that has them
        // installs `RoomTransitionAssetContributor` and owns resolving this
        // item; a headless or minimal host has no presentation asset authority
        // and its barrier stays honest by SKIPPING the contributor rather than
        // pretending an asset loaded.
        //
        // `staged_names` is published for the contributor because it is derived
        // from the plan the engine just preflighted — recomputing it host-side
        // would be a second authority on what the target room stages.
        if asset_contributor.is_some() {
            active.staged_actor_names = staged_names;
            set_room_transition_work_state(
                &mut loads,
                &mut load_events,
                &load_id,
                asset_work_id.clone(),
                LoadWorkState::Running { progress: None },
            );
        } else {
            active.asset_readiness_complete = true;
            active.asset_ready_at = active.requested_at;
            set_room_transition_work_state(
                &mut loads,
                &mut load_events,
                &load_id,
                asset_work_id.clone(),
                LoadWorkState::Skipped,
            );
        }
        close_discovery(&mut loads, &mut load_events, &barrier);
        state.active = Some(active);
    }
}

/// Observe the required barrier and obtain one-shot commit authorization.
///
/// The deliberate next-pass gate prevents the old request/apply same-pass path
/// from reappearing even while all current contributors are immediate. See
/// [`ActiveRoomTransitionLoad::opened_this_pass`].
pub fn authorize_ready_room_transition_system(
    real_time: Option<Res<bevy::prelude::Time<bevy::prelude::Real>>>,
    mut state: ResMut<RoomTransitionLoadState>,
    mut loads: ResMut<LoadCoordinator>,
    mut load_events: MessageWriter<LoadEvent>,
) {
    let state = &mut *state;
    let Some(active) = state.active.as_mut() else {
        return;
    };
    if active.phase != RoomTransitionLoadPhase::AwaitingReadiness {
        return;
    }
    // THE NEXT-PASS GATE. This run is in the pass that opened the transaction:
    // end that pass, and authorize nothing in it.
    if std::mem::take(&mut active.opened_this_pass) {
        return;
    }
    let Some(snapshot) = loads.snapshot(&active.barrier.load_id, &active.barrier.barrier_id) else {
        return;
    };
    match snapshot.readiness {
        BarrierReadiness::Ready => {
            if active.ready_at.is_none() {
                active.ready_at = real_time.as_deref().map(|time| time.elapsed());
            }
            if active.cover_required && !active.cover_presented {
                return;
            }
            match loads.request_commit(&active.barrier.load_id, &active.barrier.barrier_id) {
                Ok(()) => {
                    load_events.write(LoadEvent::CommitAuthorized {
                        load_id: active.barrier.load_id.clone(),
                        barrier_id: active.barrier.barrier_id.clone(),
                    });
                    active.phase = RoomTransitionLoadPhase::CommitAuthorized;
                    if state.last_failure.as_ref().is_some_and(|failed| active.describes(failed)) {
                        state.last_failure = None;
                    }
                }
                Err(LoadCommitRejection::AlreadyAuthorized) => {
                    // The authorization belongs to this exact transaction. Treat an
                    // idempotent re-observation as authorized rather than opening a
                    // second commit path.
                    active.phase = RoomTransitionLoadPhase::CommitAuthorized;
                }
                Err(reason) => {
                    let detail = format!(
                        "room transition {} commit authorization was rejected: {reason:?}",
                        active.sequence,
                    );
                    load_events.write(LoadEvent::CommitRejected {
                        load_id: active.barrier.load_id.clone(),
                        barrier_id: active.barrier.barrier_id.clone(),
                        reason,
                    });
                    active.phase = RoomTransitionLoadPhase::Failed;
                    active.failure = Some(detail.clone());
                    bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
                }
            }
        }
        BarrierReadiness::Failed | BarrierReadiness::Cancelled | BarrierReadiness::Superseded => {
            let detail = format!(
                "room transition {} cannot commit because its barrier is {:?}",
                active.sequence, snapshot.readiness,
            );
            active.phase = RoomTransitionLoadPhase::Failed;
            active.failure = Some(detail.clone());
            bevy::log::error!(target: "ambition_platformer2d::room_transition", "{detail}");
        }
        BarrierReadiness::Preparing => {}
    }
}

/// Forward a terminal checkpoint-restore preparation failure for cleanup.
///
/// Record the failed operation from host-side load state; do not write
/// rollback-registered intent from `Update`. The simulation commit
/// executor cancels the operation. Ordinary door preparation failures
/// follow their own retry policy. `take()` prevents duplicate reports.
pub fn abandon_failed_checkpoint_restore_system(
    mut state: ResMut<RoomTransitionLoadState>,
    // ⚠ READ, NOT WRITTEN. Reading rollback state in `Update` is ordinary; what
    // the guard forbids — and what this system used to do — is WRITING it. The
    // note is value-complete because the live operation is right here, so a
    // caller cannot record half of an identity.
    accepted: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_platformer2d_session::checkpoint::AcceptedCheckpointRestore>,
    mut abandoned: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<ambition_platformer2d_session::checkpoint::AbandonedCheckpointOperation>,
) {
    let Some(active) = state.active.as_mut() else {
        return;
    };
    if active.phase != RoomTransitionLoadPhase::Failed {
        return;
    }
    let Some(key) = active.checkpoint_operation.take() else {
        return;
    };
    // The operation must still be the outstanding one. If it is not, it has
    // already been answered and there is nothing for a commit boundary to end.
    let Some(operation) = accepted.inputs_for_key(key) else {
        return;
    };
    abandoned.note(operation);
}

/// Retire failed transitions in hosts that deliberately install no visible
/// presentation adapter. A windowed host keeps the failed transaction resident
/// so the loading foreground can offer retry/cancel while the source room stays
/// intact.
pub fn finalize_unpresented_room_transition_failure_system(
    presentation_available: Option<Res<RoomTransitionPresentationAvailable>>,
    mut state: ResMut<RoomTransitionLoadState>,
    mut loads: ResMut<LoadCoordinator>,
    mut load_events: MessageWriter<LoadEvent>,
    mut next_mode: ResMut<NextState<ambition_platformer2d_shared_tangle::schedule::GameMode>>,
) {
    if presentation_available.is_some()
        || !state
            .active
            .as_ref()
            .is_some_and(|active| active.phase == RoomTransitionLoadPhase::Failed)
    {
        return;
    }
    let active = state
        .active
        .take()
        .expect("failed room transition was present above");
    state.last_failure = Some(active.recorded_operation());
    apply_load_command(
        &mut loads,
        &mut load_events,
        ambition_load::LoadCommand::Cancel {
            load_id: active.barrier.load_id.clone(),
        },
    );
    loads.retire(&active.barrier.load_id);
    ambition_platformer2d_shared_tangle::world_log::note_game_mode_request(
        ambition_platformer2d_shared_tangle::schedule::GameMode::Playing,
        "room_transition_abandoned",
    );
    next_mode.set(ambition_platformer2d_shared_tangle::schedule::GameMode::Playing);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;

    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    fn hero() -> SimId {
        SimId::placement("hero")
    }

    use ambition_platformer2d_session::lifecycle_commit::RoomTransitionIntent;

    fn request(target_room: &str) -> LifecycleIntent {
        request_by(target_room, ae::Vec2::ZERO, hero())
    }

    fn request_by(target_room: &str, arrival: ae::Vec2, subject: SimId) -> LifecycleIntent {
        LifecycleIntent::Transition(RoomTransitionIntent {
            disposition: Default::default(),
            source_zone: None,
                initiator: ambition_platformer2d_session::lifecycle_commit::RoomBodyTransfer {
                    requirement: ambition_platformer2d_session::lifecycle_commit::BodyTransferRequirement::InPlay,
                    subject: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(subject, None),
                    arrival: ambition_platformer2d_session::lifecycle_commit::RoomArrival::At(arrival),
                    participant: None,
                },
                companions: Vec::new(),
            target_room: target_room.to_string(),
            edge_exit: false,
            zone_sfx: None,
        })
    }

    /// A rebuild with nobody in it, of the same room a `request` crosses into.
    fn rebuild(target_room: &str) -> LifecycleIntent {
        LifecycleIntent::ReconstituteRoom(
            ambition_platformer2d_session::lifecycle_commit::RoomReconstitutionIntent {
                target_room: target_room.to_string(),
            },
        )
    }

    #[test]
    fn repeated_zone_detection_is_one_destination() {
        let recorded = |kind| ambition_platformer2d_session::lifecycle_commit::PendingIntent {
            frame: 0, kind, checkpoint_operation: None, travel: None,
        };
        let mut active = ActiveRoomTransitionLoad {
            sequence: 1,
            content_epoch: 1,
            session_scope: None,
            source_room: ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("a"),
            source_room_id: "a".to_string(),
            target_room: Some(ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("b")),
            intent: request("b"),
            recorded_on: 0,
            arrived_in: None,
            construction_plan: None,
            preparation: None,
            barrier: LoadBarrierRef::new("load", "ready"),
            opened_this_pass: false,
            cover_required: false,
            cover_presented: true,
            phase: RoomTransitionLoadPhase::AwaitingReadiness,
            failure: None,
            asset_work_id: LoadWorkId::new("room-transition.assets:b"),
            staged_actor_names: Vec::new(),
            asset_readiness_complete: false,
            last_asset_progress: None,
            asset_progress_since: None,
            asset_stall_report: None,
            prefetch_hit: false,
            checkpoint_operation: None,
            travel: None,
            construction_preflight_duration: None,
            asset_manifest_duration: None,
            requested_at: None,
            asset_ready_at: None,
            ready_at: None,
            cover_presented_at: None,
            commit_duration: None,
            committed_at: None,
        };
        // Trigger noise: the same body re-detecting the same crossing.
        assert!(active.same_destination(&recorded(request("b")), None, 1));
        let mut replacement = recorded(request("b"));
        replacement.frame = 1;
        assert!(!active.same_destination(&replacement, None, 1));
        replacement.frame = 0;
        replacement.checkpoint_operation = Some(ambition_platformer2d_session::checkpoint::CheckpointOperationKey {
            scope: None, sequence: 0,
        });
        assert!(!active.same_destination(&replacement, None, 1));
        // THE POISON, and the reason the key is not just `target_room`.
        // Two exits can lead to the same room at different arrivals. A room-only
        // key collapses them and lands this crossing at the other one's
        // coordinates.
        assert!(!active.same_destination(
            &recorded(request_by("b", ae::Vec2::new(0.0, 64.0), hero())),
            None,
            1
        ));
        // and a DIFFERENT BODY crossing to the same place is a different
        // crossing, not noise. Nothing can trigger this today — one participant
        // transits — which is why it is asserted rather than discovered later.
        assert!(!active.same_destination(
            &recorded(request_by("b", ae::Vec2::ZERO, SimId::placement("other_body"))),
            None,
            1
        ));
        // ⭐ AND A BODYLESS REBUILD OF THE SAME ROOM IS NOT THIS CROSSING (v146).
        // One places a body at an arrival and the other places nobody, so a
        // transaction opened for the crossing must not be reused for the
        // rebuild — the subject differs (`Some` vs `None`), which is the
        // difference that matters.
        assert!(!active.same_destination(&recorded(rebuild("b")), None, 1));
        assert!(!active.same_destination(&recorded(request("c")), None, 1));
        assert!(!active.same_destination(&recorded(request("b")), None, 2));
        assert!(!active.same_destination(
            &recorded(request("b")),
            Some(ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(9)),
            1,
        ));
        active.phase = RoomTransitionLoadPhase::Failed;
        let mut state = RoomTransitionLoadState { active: Some(active), ..Default::default() };
        let ordinary = recorded(request("b"));
        assert!(state.failed_to_prepare(&ordinary));
        assert!(!state.failed_to_prepare(&replacement));
        state.last_failure = Some(state.active.take().unwrap().recorded_operation());
        assert!(state.failed_to_prepare(&ordinary));
        assert!(!state.failed_to_prepare(&replacement));
    }

    #[test]
    fn stopped_rollback_session_is_not_reclassified_as_eager() {
        assert_eq!(
            confirmation_frame_for_host(
                crate::SimulationHost::Rollback,
                None,
                crate::RollbackConfirmationState::Healthy,
            ),
            None,
            "a rollback app without a live boundary has no confirmation authority"
        );
        assert_eq!(
            confirmation_frame_for_host(
                crate::SimulationHost::Fixed60Hz,
                None,
                crate::RollbackConfirmationState::Unavailable,
            ),
            Some(i32::MAX),
            "a true eager host confirms on arrival"
        );
        assert_eq!(
            confirmation_frame_for_host(
                crate::SimulationHost::RenderFrame,
                None,
                crate::RollbackConfirmationState::Unavailable,
            ),
            Some(i32::MAX),
            "the render-frame host is eager too"
        );
    }

    #[test]
    fn live_rollback_session_uses_its_confirmed_frame() {
        let boundary = ambition_platformer2d_core::ConfirmedFrameBoundary {
            current: 17,
            confirmed: 12,
            session: 4,
        };
        assert_eq!(
            confirmation_frame_for_host(
                crate::SimulationHost::Rollback,
                Some(&boundary),
                crate::RollbackConfirmationState::Healthy,
            ),
            Some(12)
        );
    }

    #[test]
    fn unhealthy_rollback_session_has_no_confirmation_authority_even_with_a_boundary() {
        let boundary = ambition_platformer2d_core::ConfirmedFrameBoundary {
            current: 17,
            confirmed: 12,
            session: 4,
        };
        assert_eq!(
            confirmation_frame_for_host(
                crate::SimulationHost::Rollback,
                Some(&boundary),
                crate::RollbackConfirmationState::Unhealthy,
            ),
            None,
            "a replacement session carrying an invalidation must not authorize a load"
        );
    }

    /// THE INVARIANT THE TICK STOOD FOR. A transaction opened in a pass is
    /// not authorized in that pass, also when its barrier is ready at once.
    /// It is authorized in the next pass, with no tick between the two.
    #[test]
    fn a_transaction_is_not_authorized_in_the_pass_that_opened_it() {
        use ambition_load::LoadCommand;
        use bevy::prelude::{App, Update};

        let barrier = LoadBarrierRef::new("load", "ready");
        let mut loads = LoadCoordinator::default();
        loads.apply(LoadCommand::Begin(LoadPlanSpec::new("load", "a crossing")));
        loads.apply(LoadCommand::DeclareBarrier {
            load_id: barrier.load_id.clone(),
            spec: LoadBarrierSpec {
                discovery_open: false,
                ..LoadBarrierSpec::new("ready", "ready")
            },
        });
        assert_eq!(
            loads
                .snapshot(&barrier.load_id, &barrier.barrier_id)
                .map(|snapshot| snapshot.readiness),
            Some(BarrierReadiness::Ready),
            "premise: the barrier is ready before the first pass, so only the \
             gate can hold the authorization"
        );

        let mut app = App::new();
        app.add_message::<LoadEvent>();
        app.insert_resource(loads);
        app.insert_resource(RoomTransitionLoadState {
            active: Some(ActiveRoomTransitionLoad {
                // As `begin_room_transition_load_system` leaves it.
                opened_this_pass: true,
                barrier,
                ..awaiting_readiness()
            }),
            ..Default::default()
        });
        // No `SimTick` is in this world: the gate reads no tick.
        app.add_systems(Update, authorize_ready_room_transition_system);
        let phase = |app: &App| {
            app.world()
                .resource::<RoomTransitionLoadState>()
                .active
                .as_ref()
                .map(|active| active.phase)
        };

        app.update();
        assert_eq!(
            phase(&app),
            Some(RoomTransitionLoadPhase::AwaitingReadiness),
            "the opening pass authorized a commit: a request and its apply can \
             be in one pass"
        );
        app.update();
        assert_eq!(
            phase(&app),
            Some(RoomTransitionLoadPhase::CommitAuthorized),
            "the pass after the opening pass did not authorize a ready barrier"
        );
    }

    /// A transaction with no cover that waits for its readiness.
    fn awaiting_readiness() -> ActiveRoomTransitionLoad {
        ActiveRoomTransitionLoad {
            sequence: 1,
            content_epoch: 1,
            session_scope: None,
            source_room: ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("a"),
            source_room_id: "a".to_string(),
            target_room: Some(ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("b")),
            intent: request("b"),
            recorded_on: 0,
            arrived_in: None,
            construction_plan: None,
            preparation: None,
            barrier: LoadBarrierRef::new("load", "ready"),
            opened_this_pass: false,
            cover_required: false,
            cover_presented: true,
            phase: RoomTransitionLoadPhase::AwaitingReadiness,
            failure: None,
            asset_work_id: LoadWorkId::new("room-transition.assets:b"),
            staged_actor_names: Vec::new(),
            asset_readiness_complete: false,
            last_asset_progress: None,
            asset_progress_since: None,
            asset_stall_report: None,
            prefetch_hit: false,
            checkpoint_operation: None,
            travel: None,
            construction_preflight_duration: None,
            asset_manifest_duration: None,
            requested_at: None,
            asset_ready_at: None,
            ready_at: None,
            cover_presented_at: None,
            commit_duration: None,
            committed_at: None,
        }
    }

    /// A ready barrier does not authorize a covered transition until its
    /// cover is on screen; the pass after the cover is presented does.
    #[test]
    fn a_ready_covered_transition_waits_for_its_cover() {
        use ambition_load::LoadCommand;
        use bevy::prelude::{App, Update};

        let barrier = LoadBarrierRef::new("load", "ready");
        let mut loads = LoadCoordinator::default();
        loads.apply(LoadCommand::Begin(LoadPlanSpec::new("load", "a covered crossing")));
        loads.apply(LoadCommand::DeclareBarrier {
            load_id: barrier.load_id.clone(),
            spec: LoadBarrierSpec {
                discovery_open: false,
                ..LoadBarrierSpec::new("ready", "ready")
            },
        });
        let mut app = App::new();
        app.add_message::<LoadEvent>();
        app.insert_resource(loads);
        app.insert_resource(RoomTransitionLoadState {
            active: Some(ActiveRoomTransitionLoad {
                barrier,
                cover_required: true,
                cover_presented: false,
                ..awaiting_readiness()
            }),
            ..Default::default()
        });
        app.add_systems(Update, authorize_ready_room_transition_system);
        let phase = |app: &App| app.world().resource::<RoomTransitionLoadState>().active.as_ref().map(|active| active.phase);

        app.update();
        app.update();
        assert_eq!(
            phase(&app),
            Some(RoomTransitionLoadPhase::AwaitingReadiness),
            "a ready barrier authorized a covered transition before its cover was presented"
        );
        app.world_mut().resource_mut::<RoomTransitionLoadState>().active.as_mut().unwrap().cover_presented = true;
        app.update();
        assert_eq!(
            phase(&app),
            Some(RoomTransitionLoadPhase::CommitAuthorized),
            "the presented cover did not release the ready transition"
        );
    }
}

#[cfg(test)]
mod checkpoint_failure_tests {
    use super::*;
    use ambition_platformer2d_session::checkpoint::{
        AcceptedCheckpointRestore, AcceptedRestore, RestoreCancellation, SessionCheckpointOperations, SessionCheckpointOutcomes,
    };
    use crate::room_transition::commit::terminalize_abandoned_checkpoint_restore_system;
    use bevy::prelude::IntoScheduleConfigs;
    use ambition_platformer2d_session::lifecycle_commit::{
        LifecycleIntent, PendingLifecycleCommit, RoomTransitionIntent,
    };
    use ambition_platformer2d_shared_tangle::sim_id::SimId;
    use bevy::prelude::App;

    fn crossing() -> LifecycleIntent {
        LifecycleIntent::Transition(RoomTransitionIntent {
            disposition: Default::default(),
            source_zone: None,
                initiator: ambition_platformer2d_session::lifecycle_commit::RoomBodyTransfer {
                    requirement: ambition_platformer2d_session::lifecycle_commit::BodyTransferRequirement::InPlay,
                    subject: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId::new(SimId::placement("hero"), None),
                    arrival: ambition_platformer2d_session::lifecycle_commit::RoomArrival::At(ambition_platformer2d_core::Vec2::ZERO),
                    participant: None,
                },
                companions: Vec::new(),
            target_room: "a_room_that_cannot_be_prepared".into(),
            edge_exit: false,
            zone_sfx: None,
        })
    }

    /// ⛔⛔ **AN ADMITTED RESTORE WHOSE PREPARATION FAILS MUST END, AND END ONCE.**
    ///
    /// This is the protocol's *"admitted / invalid preparation"* row, and before
    /// this system it was half-true. Preparation failure tore the transaction
    /// down and left the lifecycle intent PENDING, so readiness opened a new
    /// transaction for the same intent on the very next frame — against the same
    /// invalid definition, forever. The accepted operation was never retired and
    /// no outcome was ever published, so a session could spend every frame
    /// failing one preparation with nothing saying so.
    ///
    /// ⚠ "NOTHING DESTRUCTIVE RAN" WAS NOT ENOUGH, and I recorded this row as
    /// closed on exactly that argument. It proves only the *retain live state*
    /// half. TERMINALIZATION and *no permanent retry* are separate claims and
    /// needed this.
    ///
    /// ⛔⛔ AND THIS FIXTURE CANNOT SHOW THE *RETAIN LIVE STATE* HALF AT ALL. It
    /// composes no system that reads the restore's replay, so "nothing was
    /// applied" here is a fact about the fixture. On the composed path the
    /// admission had already returned the subject to spawn and undefeated the
    /// boss (review 2026-10-05, P1). The witness of that half is
    /// `app_it::a_cancelled_restore_changes_nothing`.
    #[test]
    fn a_failed_preparation_ends_the_operation_once_and_does_not_retry_it() {
        let mut app = App::new();
        app.init_resource::<RoomTransitionLoadState>();
        ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
            app.world_mut(),
            ambition_platformer2d_session::checkpoint::SessionCheckpointState::default(),
        );
        app.init_resource::<PendingLifecycleCommit>();

        let key = app.world_mut().resource_mut::<PendingLifecycleCommit>()
            .record_restore(0, crossing(), &mut SessionCheckpointOperations::default(), None)
            .expect("the restore takes the lifecycle slot");
        ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<AcceptedCheckpointRestore>(app.world_mut())
            .unwrap()
            .accept(AcceptedRestore {
                key,
                frame: 0,
                intent: crossing(),
                lifecycle: Some(ambition_platformer2d_shared_tangle::lifecycle::CheckpointRestoreInputs {
                    occurrences: Default::default(),
                    custody: Default::default(),
                    spared: Vec::new(),
                    minted: None,
                }),
                domains: Default::default(),
                facts: None,
                fresh: false,
                replay: None,
            });


        let mut active = ActiveRoomTransitionLoad {
            sequence: 1,
            content_epoch: 0,
            session_scope: None,
            source_room: ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("a"),
            source_room_id: "here".to_string(),
            target_room: Some(ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("b")),
            intent: crossing(),
            recorded_on: 0,
            arrived_in: None,
            construction_plan: None,
            preparation: None,
            barrier: LoadBarrierRef::new("load", "ready"),
            opened_this_pass: false,
            cover_required: false,
            cover_presented: true,
            phase: RoomTransitionLoadPhase::Failed,
            failure: Some("the destination room could not be prepared".into()),
            asset_work_id: LoadWorkId::new("room-transition.assets:x"),
            staged_actor_names: Vec::new(),
            asset_readiness_complete: false,
            last_asset_progress: None,
            asset_progress_since: None,
            asset_stall_report: None,
            prefetch_hit: false,
            checkpoint_operation: Some(key),
            travel: None,
            construction_preflight_duration: None,
            asset_manifest_duration: None,
            requested_at: None,
            asset_ready_at: None,
            ready_at: None,
            cover_presented_at: None,
            commit_duration: None,
            committed_at: None,
        };
        active.failure = Some("preparation failed".into());
        app.world_mut()
            .resource_mut::<RoomTransitionLoadState>()
            .active = Some(active);

        // ⭐ BOTH HALVES, because either alone proves nothing. The `Update` noter
        // may not touch rollback state and the commit executor never sees the
        // transaction; the terminal road only exists when they are composed.
        app.add_systems(bevy::prelude::Update, abandon_failed_checkpoint_restore_system);
        app.add_systems(
            bevy::prelude::Update,
            terminalize_abandoned_checkpoint_restore_system
                .after(abandon_failed_checkpoint_restore_system),
        );
        app.update();

        // ── ONE TERMINAL ANSWER, AND IT SAYS WHY ────────────────────────────
        let outcome = *ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<SessionCheckpointOutcomes>(app.world())
            .unwrap()
            .outcome_for(key)
            .expect("a failed preparation must terminate its operation");
        assert_eq!(
            outcome.cancellation(),
            Some(RestoreCancellation::PreparationFailed),
            "the operation ended without saying why, or ended as a FAILURE — \
             which would claim destructive application had run and left the world \
             unverified. Nothing was applied: this is a cancellation"
        );
        assert!(
            outcome.failure().is_none(),
            "a cancellation before destructive application must not report a \
             verification failure"
        );

        // ── AND IT WILL NOT BE TRIED AGAIN ──────────────────────────────────
        assert!(
            ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<AcceptedCheckpointRestore>(app.world())
            .unwrap()
                .accepted()
                .is_none(),
            "the candidate outlived the operation it belonged to"
        );
        assert!(
            app.world()
                .resource::<PendingLifecycleCommit>()
                .peek()
                .is_none(),
            "the lifecycle intent stayed pending after its preparation failed, so \
             readiness opens a NEW transaction for it next frame — against the \
             same invalid definition, forever"
        );

        // ⛔ IDEMPOTENT. The transaction is still `Failed` this frame; a second
        // pass must not publish a second answer for one operation.
        app.update();
        assert_eq!(
            ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<SessionCheckpointOutcomes>(app.world())
            .unwrap()
                .outcome_for(key)
                .map(|outcome| outcome.cancellation()),
            Some(Some(RestoreCancellation::PreparationFailed)),
            "a second terminal answer was published for one operation"
        );
    }

    /// ⛔ A FAILED DOOR IS NOT THIS SYSTEM'S BUSINESS. A transient preparation
    /// failure on an ordinary crossing may legitimately be retried; only the
    /// checkpoint road's protocol calls an invalid definition terminal, and only
    /// it recorded the intent this would spend.
    #[test]
    fn a_failed_ordinary_crossing_is_left_alone() {
        let mut app = App::new();
        app.init_resource::<RoomTransitionLoadState>();
        ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
            app.world_mut(),
            ambition_platformer2d_session::checkpoint::SessionCheckpointState::default(),
        );
        app.init_resource::<PendingLifecycleCommit>();
        assert!(app
            .world_mut()
            .resource_mut::<PendingLifecycleCommit>()
            .record(0, crossing())
            .admitted());

        let active = ActiveRoomTransitionLoad {
            sequence: 1,
            content_epoch: 0,
            session_scope: None,
            source_room: ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("a"),
            source_room_id: "here".to_string(),
            target_room: Some(ambition_platformer2d_world::rooms::LiveRoomDefinition::empty_room("b")),
            intent: crossing(),
            recorded_on: 0,
            arrived_in: None,
            construction_plan: None,
            preparation: None,
            barrier: LoadBarrierRef::new("load", "ready"),
            opened_this_pass: false,
            cover_required: false,
            cover_presented: true,
            phase: RoomTransitionLoadPhase::Failed,
            failure: Some("preparation failed".into()),
            asset_work_id: LoadWorkId::new("room-transition.assets:x"),
            staged_actor_names: Vec::new(),
            asset_readiness_complete: false,
            last_asset_progress: None,
            asset_progress_since: None,
            asset_stall_report: None,
            prefetch_hit: false,
            // No checkpoint operation: an ordinary door.
            checkpoint_operation: None,
            travel: None,
            construction_preflight_duration: None,
            asset_manifest_duration: None,
            requested_at: None,
            asset_ready_at: None,
            ready_at: None,
            cover_presented_at: None,
            commit_duration: None,
            committed_at: None,
        };
        app.world_mut()
            .resource_mut::<RoomTransitionLoadState>()
            .active = Some(active);
        app.add_systems(bevy::prelude::Update, abandon_failed_checkpoint_restore_system);
        app.add_systems(
            bevy::prelude::Update,
            terminalize_abandoned_checkpoint_restore_system
                .after(abandon_failed_checkpoint_restore_system),
        );
        app.update();

        assert!(
            app.world()
                .resource::<PendingLifecycleCommit>()
                .peek()
                .is_some(),
            "an ordinary crossing's intent was spent by the checkpoint road's \
             terminalization, so a retryable door failure became permanent"
        );
        assert!(ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<SessionCheckpointOutcomes>(app.world())
            .unwrap()
            .latest()
            .is_none());
    }
}
