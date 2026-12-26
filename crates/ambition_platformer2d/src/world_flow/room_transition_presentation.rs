//! Adaptive visible presentation for ordinary room-transition transactions.
//!
//! The simulation-side coordinator owns readiness and commit authority. This
//! adapter owns only the player-visible cover and generic loading foreground:
//!
//! - every visible transition gets an opaque cover;
//! - the cover must have existed across a rendered frame before the synchronous
//!   room commit may begin;
//! - the generic loading foreground remains in hidden grace for fast loads and
//!   reveals honest barrier evidence only when preparation takes long enough;
//! - after commit, the cover and loading foreground stay until the target
//!   frame is ready or the presentation deadline expires.

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use bevy::prelude::*;

use crate::load::{AmbitionLoadSet, LoadCommand, LoadCoordinator, LoadEvent};
use crate::load_presentation::{
    LoadExperienceSpec, LoadPresentationCommand, LoadPresentationEvent, LoadPresentations,
    LoadPresentationOwnerId, LoadPresentationSet, ReadyTransitionPolicy,
};
use crate::platformer::schedule::GameMode;
use crate::render::rendering::presentation_settling::{PresentationSettling, PresentationSettlingSet};
use crate::render::rendering::room_transition_cover::{
    spawn_room_transition_cover, CoverStroke, RoomTransitionCover, RoomTransitionCoverAnimationSet, RoomTransitionStyles,
};
use crate::render::rendering::UnclaimedFeatureViews;
use crate::sim::Platformer2dSimulationPhase;

use super::transition_surfaces::{TransitionSurface, TransitionSurfaces, place_transition_surfaces};

use super::room_transition_assets::{
    contribute_room_transition_assets_system, poll_room_transition_asset_readiness_system,
    prefetch_neighbor_room_preparation_system, ContributedRoomAssets, RoomPreparationPrefetchState,
};
use crate::runtime::room_transition::{
    authorize_ready_room_transition_system, begin_room_transition_load_system, RoomTransitionLoadPhase,
    RoomTransitionLoadState, RoomTransitionPresentationAvailable,
};
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;

const ROOM_TRANSITION_EXPERIENCE: &str = "ambition.room-transition";

/// Where the cover decides whether the destination room is presentable.
///
/// One member ([`drive_room_transition_presentation`]), and it exists so the
/// ordering against the presentation floor's census is a NAMED, testable edge
/// rather than an attribute nobody can check.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomTransitionCoverSet;

/// Check the selected room images before load authorization.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomArtReadinessSet;

/// Visible-host policy for adaptive room-transition presentation.
///
/// The opaque cover is immediate and correctness-critical. The explicit loading
/// foreground is delayed so a normal room change does not flash a progress UI.
#[derive(Resource, Clone, Debug)]
pub(crate) struct RoomTransitionPresentationConfig {
    pub(crate) loading_reveal_after: Duration,
    /// A commit below this budget should ordinarily be hidden by the normal
    /// transition treatment rather than requiring explicit load foreground.
    pub(crate) no_cover_commit_budget: Duration,
    /// Covered commits above this provisional budget are correctness-safe but
    /// still performance regressions that need construction/render optimization.
    pub(crate) covered_commit_budget: Duration,
    /// How long the cover may wait, after commit, for the target room to become
    /// PRESENTABLE — every feature view the sim published has a render family's
    /// picture on it.
    ///
    /// Generous on purpose. It is not a performance budget; it is the point at
    /// which waiting longer is worse than showing the diagnosis, and a room that
    /// legitimately draws slowly should get the loading screen rather than a
    /// flash of magenta. The `warn!` on expiry is what turns a slow room into a
    /// reported number instead of a feeling.
    pub(crate) presentation_settle_deadline: Duration,
}

impl Default for RoomTransitionPresentationConfig {
    fn default() -> Self {
        Self {
            loading_reveal_after: Duration::from_millis(250),
            no_cover_commit_budget: Duration::from_millis(4),
            covered_commit_budget: Duration::from_millis(50),
            presentation_settle_deadline: Duration::from_secs(8),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct RoomTransitionTimingSample {
    pub(crate) sequence: u64,
    pub(crate) source_room: String,
    pub(crate) target_room: String,
    pub(crate) construction_preflight: Option<Duration>,
    pub(crate) asset_manifest_build: Option<Duration>,
    pub(crate) asset_wait: Option<Duration>,
    pub(crate) request_to_ready: Option<Duration>,
    pub(crate) cover_request_to_presented: Option<Duration>,
    /// Time spent enqueueing the covered construction commit itself.
    pub(crate) commit_enqueue: Option<Duration>,
    /// Wall-clock interval from commit start through the first complete target
    /// presentation frame. This includes deferred-command application and is
    /// the meaningful Hall hitch budget.
    pub(crate) commit_to_first_target_frame: Option<Duration>,
    pub(crate) covered: bool,
    pub(crate) prefetch_hit: bool,
    pub(crate) loading_foreground_visible: bool,
    pub(crate) loading_foreground_visible_duration: Duration,
}

#[derive(Resource, Debug)]
pub(crate) struct RoomTransitionTelemetry {
    samples: VecDeque<RoomTransitionTimingSample>,
    capacity: usize,
}

impl Default for RoomTransitionTelemetry {
    fn default() -> Self {
        Self {
            samples: VecDeque::new(),
            capacity: 64,
        }
    }
}

impl RoomTransitionTelemetry {
    #[cfg(test)]
    pub(crate) fn samples(&self) -> impl DoubleEndedIterator<Item = &RoomTransitionTimingSample> {
        self.samples.iter()
    }

    fn record(
        &mut self,
        sample: RoomTransitionTimingSample,
        config: &RoomTransitionPresentationConfig,
    ) {
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        let budget = if sample.covered {
            config.covered_commit_budget
        } else {
            config.no_cover_commit_budget
        };
        let observed_commit = sample
            .commit_to_first_target_frame
            .or(sample.commit_enqueue);
        if observed_commit.is_some_and(|duration| duration > budget) {
            bevy::log::warn!(
                target: "crate::room_transition::performance",
                "room transition {} {} -> {} commit-to-first-frame {:.3} ms exceeded {:.3} ms budget (covered={}, prefetch_hit={}, loading_visible={})",
                sample.sequence,
                sample.source_room,
                sample.target_room,
                observed_commit
                    .map(|duration| duration.as_secs_f64() * 1000.0)
                    .unwrap_or_default(),
                budget.as_secs_f64() * 1000.0,
                sample.covered,
                sample.prefetch_hit,
                sample.loading_foreground_visible,
            );
        }
        bevy::log::info!(
            target: "crate::room_transition::performance",
            "room transition {} {} -> {}: construction_preflight_ms={:?} asset_manifest_ms={:?} asset_wait_ms={:?} ready_ms={:?} cover_present_ms={:?} commit_enqueue_ms={:?} commit_to_first_frame_ms={:?} loading_visible_ms={:.3} covered={} prefetch_hit={} loading_visible={}",
            sample.sequence,
            sample.source_room,
            sample.target_room,
            sample.construction_preflight.map(|d| d.as_secs_f64() * 1000.0),
            sample.asset_manifest_build.map(|d| d.as_secs_f64() * 1000.0),
            sample.asset_wait.map(|d| d.as_secs_f64() * 1000.0),
            sample.request_to_ready.map(|d| d.as_secs_f64() * 1000.0),
            sample.cover_request_to_presented.map(|d| d.as_secs_f64() * 1000.0),
            sample.commit_enqueue.map(|d| d.as_secs_f64() * 1000.0),
            sample.commit_to_first_target_frame.map(|d| d.as_secs_f64() * 1000.0),
            sample.loading_foreground_visible_duration.as_secs_f64() * 1000.0,
            sample.covered,
            sample.prefetch_hit,
            sample.loading_foreground_visible,
        );
        self.samples.push_back(sample);
    }
}

#[derive(Resource, Default, Debug)]
struct RoomTransitionPresentationState {
    update_serial: u64,
    entries: BTreeMap<u64, TransitionPresentation>,
}

#[derive(Default, Debug)]
struct TransitionPresentation {
    cover_opaque_at: Option<u64>,
    commit_observed_at: Option<u64>,
    visible_elapsed: Duration,
    foreground_revealed: bool,
}

fn a_cover_is_owed(
    transitions: Res<RoomTransitionLoadState>,
    runtime: Res<RoomTransitionPresentationState>,
    covers: Query<&RoomTransitionCover>,
) -> bool {
    transitions.presentations().next().is_some() || !runtime.entries.is_empty()
        || covers.iter().any(|cover| !cover.is_lifting())
}

/// Why a transition's loading screen appeared: what the readiness gate was
/// still waiting on when it did. Pure, so the naming contract is testable.
pub(crate) fn loading_screen_reason(
    sequence: u64,
    target_room_id: &str,
    phase: RoomTransitionLoadPhase,
    pending: &[String],
) -> String {
    const NAMED: usize = 12;
    if pending.is_empty() {
        return format!(
            "room transition {sequence} -> {target_room_id}: loading screen shown in phase {phase:?} \
             with no asset work pending (waiting on construction, commit or presentation)"
        );
    }
    let named = pending.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    let more = pending.len().saturating_sub(NAMED);
    format!(
        "room transition {sequence} -> {target_room_id}: loading screen shown, waiting on {} \
         activation-critical asset(s): {named}{}",
        pending.len(),
        if more > 0 { format!(" (+{more} more)") } else { String::new() },
    )
}

fn owner_for(sequence: u64) -> LoadPresentationOwnerId {
    LoadPresentationOwnerId::new(format!("room-transition:{sequence}"))
}

/// A held picture looks like the game: a player waits longer at it before a
/// loading screen helps.
const HELD_REVEAL_AFTER: Duration = Duration::from_millis(600);

fn experience(config: &RoomTransitionPresentationConfig) -> LoadExperienceSpec {
    let mut spec = LoadExperienceSpec::basic(ROOM_TRANSITION_EXPERIENCE);
    spec.reveal_after = config.loading_reveal_after;
    spec.ready_policy = ReadyTransitionPolicy::AutoAdvance;
    spec.activity = None;
    // ⭐ NO PERCENTAGE. The gate counts settled ITEMS, and a room tile settles
    // as one item while a character's pages settle as one more: the bar opened
    // near 80% and crawled (2026-10-04). There is no honest scalar
    // denominator, so the player sees the named work instead.
    spec.show_estimated_percentage = false;
    spec
}

/// Install the visible half of room-transition loading.
///
/// Headless simulation does not install this adapter and therefore does not
/// require a cover acknowledgment. Windowed and no-window presentation hosts
/// install it through `add_presentation_plugins` and use the exact same room
/// transaction state as simulation.
pub(crate) fn install_room_transition_presentation(app: &mut App) {
    let room_art = (
        contribute_room_transition_assets_system
            .run_if(super::room_transition_assets::a_transition_is_active_or_contributed),
        poll_room_transition_asset_readiness_system.run_if(super::room_transition_assets::a_transition_is_active),
    ).chain()
        .in_set(RoomArtReadinessSet)
        .after(begin_room_transition_load_system)
        .before(authorize_ready_room_transition_system)
        .before(LoadPresentationSet::Observe);
    // A frame-clock host observes feature views after its room commit set.
    // The contributor requests the destination props directly in that host.
    if app.sim_is(Update) {
        app.add_systems(Update, room_art);
    } else {
        app.add_systems(Update, room_art.after(crate::game_assets::PropSheetDemandSet));
    }
    app.configure_sets(Update, RoomArtReadinessSet
        .after(ambition_platformer2d_assets::character_sprites::rigged::attach_rigged_sprite_pages));
    // Visible hosts resolve the same asset work for startup and room changes.
    app.init_resource::<crate::runtime::room_transition::RoomTransitionAssetContributor>()
        // And the same answer for a shell route's FIRST room, before it
        // activates: the provider leaves `prepare-first-room-art` running for
        // a host that installs this marker, and the system below completes it.
        .init_resource::<crate::provider::FirstRoomArtContributor>()
        .init_resource::<super::first_room_art::FirstRoomArtJobs>()
        .init_resource::<super::first_room_cover::FirstRoomCover>()
        .init_resource::<super::room_transition_assets::ContributedRoomAssets>()
        .init_resource::<RoomTransitionPresentationAvailable>()
        // The presentation floor owns this and fills it every frame. Named here
        // too because a `Res<..>` that does not EXIST fails param validation and
        // silently skips the system — which is a cover that never retires. A
        // host without the render plugin then behaves as it does today: nothing
        // is undrawn because nothing is drawing.
        .init_resource::<UnclaimedFeatureViews>()
        .init_resource::<PresentationSettling>()
        .init_resource::<RoomTransitionPresentationConfig>()
        .add_systems(PostUpdate, place_transition_surfaces.before(bevy::ui::UiSystems::Prepare))
        .init_resource::<RoomTransitionPresentationState>()
        .init_resource::<RoomTransitionTelemetry>()
        .init_resource::<RoomTransitionStyles>()
        .init_resource::<RoomPreparationPrefetchState>()
        .add_systems(
            Update,
            super::first_room_art::prepare_first_room_art_system
                .run_if(super::first_room_art::first_room_art_is_owed)
                .in_set(RoomArtReadinessSet)
                .in_set(AmbitionLoadSet::Contributors),
        )
        .add_systems(
            Update,
            drive_room_transition_presentation
                .run_if(a_cover_is_owed)
                .in_set(RoomTransitionCoverSet),
        )
        .configure_sets(
            Update,
            RoomTransitionCoverSet
                .after(Platformer2dSimulationPhase::PresentationVisualSync)
                .after(PresentationSettlingSet)
                // It reads whether its cover is whole this frame.
                .after(RoomTransitionCoverAnimationSet)
                // Camera input resolves before the renderer reports readiness.
                // Finalize applies the cover commands after that report.
                .after(LoadPresentationSet::Actions)
                .before(LoadPresentationSet::Finalize),
        )
        .add_systems(
            Update,
            prefetch_neighbor_room_preparation_system
                .after(LoadPresentationSet::Finalize)
                .after(crate::game_assets::PropSheetDemandSet)
                .run_if(crate::platformer::lifecycle::session_world_exists),
        )
        // ⭐ Residency, not presentation — but this is where the room-change
        // systems are wired and the policy needs the same `session_world_exists`
        // guard. Ordered AFTER the prefetch deliberately: the prefetch may load a
        // neighbour's theme this frame, and retiring before it would drop what it
        // just decided to keep.
        .add_systems(
            Update,
            super::parallax_residency::retire_departed_parallax_themes
                .after(prefetch_neighbor_room_preparation_system)
                .run_if(crate::platformer::lifecycle::session_world_exists),
        )
        .add_systems(
            Update,
            handle_room_transition_presentation_events
                .run_if(crate::engine_core::a_message_waits::<LoadPresentationEvent>)
                .after(RoomTransitionCoverSet)
                .before(LoadPresentationSet::Finalize),
        );
    app.add_systems(
        Update,
        super::first_room_cover::cover_first_room.after(PresentationSettlingSet),
    );
    #[cfg(feature = "audio")]
    app.init_resource::<super::music_preparation::RoomMusicPreparation>()
        .add_systems(Update, super::music_preparation::prepare_room_music
            .after(prefetch_neighbor_room_preparation_system)
            .after(super::first_room_art::prepare_first_room_art_system))
        .add_systems(Update, super::room_alert::rooms_with_alert_songs.pipe(super::room_alert::follow_room_alerts));
}

/// Synchronize each transaction's cover and loading foreground.
///
/// A newly spawned cover is never acknowledged in the same update. Seeing the
/// exact root on a later update proves it survived one presentation frame,
/// which is the gate the simulation-side authorizer consumes.
#[allow(clippy::too_many_arguments)]
fn drive_room_transition_presentation(
    mut commands: Commands,
    time: Res<Time<Real>>,
    config: Res<RoomTransitionPresentationConfig>,
    presentations: Res<LoadPresentations>,
    mut runtime: ResMut<RoomTransitionPresentationState>,
    mut transitions: ResMut<RoomTransitionLoadState>,
    // This adapter's covers. One that is lifting belongs to no transaction:
    // the engine animates it out and despawns it.
    mut covers: Query<(Entity, &mut RoomTransitionCover, Option<&TransitionSurface>)>,
    surfaces: TransitionSurfaces,
    (styles, held_ready): (Res<RoomTransitionStyles>, Option<Res<crate::render::held_frame::HeldFrameReady>>),
    // Features the sim published that no render family has drawn yet. The cover
    // waits on these: see the retirement block below.
    //
    // NOT the magenta placeholders. That marker is a diagnostic with a
    // grace period, so its population is deliberately EMPTY during the first
    // frames of a room draw — precisely the frames the cover must not retire in.
    // See `UnclaimedFeatureViews`, and `RoomTransitionCoverSet` for the ordering
    // this read depends on.
    //
    // And everything else of the room that is still coming in: its terrain
    // skin, its doors' art, pipelines compiling (`PresentationSettling`, which
    // names the undrawn feature views too).
    settling: Res<PresentationSettling>,
    // Which live rooms the cover may be over (`cover_rooms`).
    live_rooms: Query<
        (
            &crate::platformer::lifecycle::LiveRoomInstance,
            &crate::world::rooms::LiveRoomDefinition,
        ),
        With<crate::platformer::lifecycle::RoomInstanceRoot>,
    >,
    contributed: Res<ContributedRoomAssets>,
    mut presentation: MessageWriter<LoadPresentationCommand>,
    mut loads: ResMut<LoadCoordinator>,
    // The outcomes say whether a restore blocks play.
    (mode, mut next_mode, outcomes): (
        Res<State<GameMode>>,
        ResMut<NextState<GameMode>>,
        Option<crate::platformer::lifecycle::SessionWorldRef<crate::session::checkpoint::SessionCheckpointOutcomes>>,
    ),
    mut telemetry: ResMut<RoomTransitionTelemetry>,
) {
    runtime.update_serial = runtime.update_serial.saturating_add(1);
    let update_serial = runtime.update_serial;
    runtime.entries.retain(|sequence, _| {
        if transitions.presentation(*sequence).is_some() { return true; }
        presentation.write(LoadPresentationCommand::Cancel { owner: owner_for(*sequence) });
        false
    });
    for (_, mut cover, _) in &mut covers {
        if transitions.presentation(cover.sequence).is_none() { cover.lift(); }
    }
    let snapshots: Vec<_> = transitions.presentations().cloned().collect();
    for active_snapshot in snapshots {
        let sequence = active_snapshot.sequence;
        let owner = owner_for(sequence);
        if !runtime.entries.contains_key(&sequence) {
            let target = surfaces.target(&active_snapshot);
            let held_view = held_ready.as_ref().filter(|ready| ready.get()).and_then(|_| surfaces.view(target));
            let style = styles.resolve(&active_snapshot.source_room_id, active_snapshot.target_room_id());
            let style = if held_view.is_some() { style } else { style.without_hold() };
            let mut from_coverage = 0.0f32;
            for (entity, cover, previous_target) in &covers {
                if previous_target.copied().unwrap_or(TransitionSurface::Display) == target {
                    // A held picture is of the world, without the colour that a
                    // cover still has over it: that cover goes on lifting.
                    if !(style.held && cover.is_lifting() && !cover.holds()) {
                        from_coverage = from_coverage.max(cover.coverage());
                        commands.entity(entity).despawn();
                    }
                    if let Some(previous) = transitions.retire_presentation(cover.sequence) {
                        loads.retire(&previous.barrier.load_id);
                    }
                    runtime.entries.remove(&cover.sequence);
                    presentation.write(LoadPresentationCommand::Cancel { owner: owner_for(cover.sequence) });
                }
            }
            let mut spec = experience(&config);
            if style.held {
                spec.reveal_after = spec.reveal_after.max(HELD_REVEAL_AFTER);
            }
            spec.input_owner = if active_snapshot.intent.subject().is_none() {
                Some(crate::input::InputOwner::AllParticipants)
            } else {
                active_snapshot.intent.participant().map(|participant|
                    crate::input::InputOwner::Participant(crate::input::ParticipantId(participant.0)))
            };
            presentation.write(LoadPresentationCommand::Begin { owner: owner.clone(), barrier: active_snapshot.barrier.clone(), spec });
            let cover = spawn_room_transition_cover(&mut commands, sequence, style, from_coverage);
            commands.entity(cover).insert(target);
            if let Some(view) = held_view.filter(|_| style.held) {
                commands.entity(cover).insert(crate::render::held_frame::HoldsView(view));
            }
            let spawned_whole = style.cover == CoverStroke::Cut || from_coverage >= 1.0;
            runtime.entries.insert(sequence, TransitionPresentation {
                cover_opaque_at: spawned_whole.then_some(update_serial), ..default()
            });
            continue;
        }
        let entry = runtime.entries.get_mut(&sequence).unwrap();
        let visible = presentations.get(&owner).is_some_and(|entry| entry.model.visible);
        if visible {
            entry.visible_elapsed = entry.visible_elapsed.saturating_add(time.delta());
            if !entry.foreground_revealed {
                entry.foreground_revealed = true;
                bevy::log::info!(target: "crate::room_transition::performance", "{}",
                    loading_screen_reason(sequence, active_snapshot.target_room_id(), active_snapshot.phase,
                        if active_snapshot.phase == RoomTransitionLoadPhase::Committed { &[] } else { contributed.pending() }));
            }
        }
        let opaque = covers.iter().any(|(_, cover, _)| cover.sequence == sequence && cover.is_opaque());
        if opaque && entry.cover_opaque_at.is_none() { entry.cover_opaque_at = Some(update_serial); }
        if active_snapshot.cover_required && !active_snapshot.cover_presented && opaque
            && entry.cover_opaque_at.is_some_and(|opaque_at| update_serial > opaque_at) {
            if let Some(active) = transitions.presentation_mut(sequence) {
                active.cover_presented = true;
                active.cover_presented_at = Some(time.elapsed());
            }
        }
        if active_snapshot.phase != RoomTransitionLoadPhase::Committed {
            entry.commit_observed_at = None;
            continue;
        }
        // The destination must have one complete presentation frame under its cover.
        let observed = *entry.commit_observed_at.get_or_insert(update_serial);
        if update_serial <= observed { continue; }
        let targets = cover_rooms(
            active_snapshot.arrived_in,
            active_snapshot.target_room.as_ref(),
            live_rooms.iter().map(|(instance, definition)| (*instance, definition)),
        );
        let waiting = settling.pending_for(&targets);
        let unsettled = waiting.len();
        let since_commit = active_snapshot
            .committed_at
            .map(|committed| time.elapsed().saturating_sub(committed))
            .unwrap_or_default();
        if unsettled > 0 {
            // never a hang.
            if since_commit < config.presentation_settle_deadline {
                continue;
            }
            bevy::log::warn!(
                target: "crate::room_transition::performance",
                "room transition {} {} -> {} revealed with {unsettled} thing(s) \
                 still undrawn after {:.0} ms — the cover gave up waiting. A feature \
                 view here is one the sim published and no render family claimed, so \
                 either a spawn path is missing its family marker or this room draws \
                 more slowly than the deadline allows. Undrawn: {:?}",
                active_snapshot.sequence,
                active_snapshot.source_room_id,
                active_snapshot.target_room_id(),
                since_commit.as_secs_f64() * 1000.0,
                waiting,
            );
        }


        presentation.write(LoadPresentationCommand::Finish { owner });
        for (_, mut cover, _) in &mut covers {
            if cover.sequence == sequence { cover.lift(); }
        }
        let now = time.elapsed();
        telemetry.record(
            RoomTransitionTimingSample {
                sequence: active_snapshot.sequence,
                source_room: active_snapshot.source_room_id.clone(),
                target_room: active_snapshot.target_room_id().to_string(),
                construction_preflight: active_snapshot.construction_preflight_duration,
                asset_manifest_build: active_snapshot.asset_manifest_duration,
                asset_wait: active_snapshot
                    .requested_at
                    .zip(active_snapshot.asset_ready_at)
                    .map(|(start, ready)| ready.saturating_sub(start)),
                request_to_ready: active_snapshot
                    .requested_at
                    .zip(active_snapshot.ready_at)
                    .map(|(start, ready)| ready.saturating_sub(start)),
                cover_request_to_presented: active_snapshot
                    .requested_at
                    .zip(active_snapshot.cover_presented_at)
                    .map(|(requested, covered)| covered.saturating_sub(requested)),
                commit_enqueue: active_snapshot.commit_duration,
                commit_to_first_target_frame: active_snapshot
                    .committed_at
                    .map(|committed| now.saturating_sub(committed)),
                covered: active_snapshot.cover_required,
                prefetch_hit: active_snapshot.prefetch_hit,
                loading_foreground_visible: entry.foreground_revealed,
                loading_foreground_visible_duration: entry.visible_elapsed,
            },
            &config,
        );

        loads.retire(&active_snapshot.barrier.load_id);
        transitions.retire_presentation(sequence);
        runtime.entries.remove(&sequence);
        // A talk that went on across the edge keeps its mode, and a restore
        // that did not come back whole keeps its pause.
        let blocked = outcomes.as_ref().is_some_and(|outcomes| outcomes.blocks_play());
        if transitions.active.is_none() && *mode.get() != GameMode::Dialogue && !blocked {
            crate::platformer::world_log::note_game_mode_request(GameMode::Playing, "room_transition_retire");
            next_mode.set(GameMode::Playing);
        }
    }
}

fn apply_load_command(
    loads: &mut LoadCoordinator,
    events: &mut MessageWriter<LoadEvent>,
    command: LoadCommand,
) {
    for event in loads.apply(command) {
        events.write(event);
    }
}

/// Route generic loading actions back to the room-transition owner.
///
/// Retry mints a fresh room request instead of attempting to resurrect a failed
/// load record. Cancel and Quit both return to the still-valid source room.
#[allow(clippy::too_many_arguments)]
fn handle_room_transition_presentation_events(
    mut events: MessageReader<LoadPresentationEvent>,
    mut transitions: ResMut<RoomTransitionLoadState>,
    mut loads: ResMut<LoadCoordinator>,
    mut load_events: MessageWriter<LoadEvent>,
    mut presentation: MessageWriter<LoadPresentationCommand>,
    mut next_mode: ResMut<NextState<GameMode>>,
) {
    for event in events.read() {
        let event_owner = match event {
            LoadPresentationEvent::ContinueRequested { owner }
            | LoadPresentationEvent::RetryRequested { owner, .. }
            | LoadPresentationEvent::CancelRequested { owner }
            | LoadPresentationEvent::QuitRequested { owner } => owner,
        };
        let Some(active) = transitions.presentations().find(|active| owner_for(active.sequence) == *event_owner).cloned() else { continue };
        let expected_owner = owner_for(active.sequence);

        match event {
            LoadPresentationEvent::ContinueRequested { .. } => {
                // Room transitions use AutoAdvance and should never require an
                // extra confirmation after readiness.
            }
            LoadPresentationEvent::RetryRequested { .. } => {
                // RETRY RE-ISSUES NOTHING, and that is the whole change.
                //
                // It re-minted a `RoomTransitionRequested` from the failed transaction — a
                // description that could not name a body, so a retry after a possession change
                // transited whoever was driving by then. Dropping the transaction is the entire
                // retry: `begin` opens a fresh one for the same crossing on the next frame.
                //
                // and re-recording it would have been worse than redundant.
                // `PendingLifecycleCommit` is ROLLBACK STATE and this system runs
                // in `Update`, which never rewinds — writing it here would drift
                // from the peers' copy on every rewind, silently.
                let load_id = active.barrier.load_id.clone();
                apply_load_command(
                    &mut loads,
                    &mut load_events,
                    LoadCommand::Cancel {
                        load_id: load_id.clone(),
                    },
                );
                loads.retire(&load_id);
                transitions.retire_presentation(active.sequence);
                presentation.write(LoadPresentationCommand::Cancel {
                    owner: expected_owner,
                });
            }
            // What abandonment needs is for the `PendingLifecycleCommit` intent to STOP being
            // pending — and the arm above spells out why this system may not do that: the intent is
            // ROLLBACK STATE and this runs in `Update`, which never rewinds, so a write here drifts
            // from the peers' copy silently. So this arm does the only thing it can — drop the
            // transaction — and `begin_room_transition_load_system` sees the same still-pending
            // intent on the very next frame and opens an identical transaction, new sequence and
            // all. Escape during a Hall load therefore RESTARTS the load (discarding a prepared
            // plan and its asset manifest); it does not leave it. `shell_actions.back` is ungated
            // by phase (`basic_load_keyboard`), so this is reachable throughout, not only on a
            // failure.
            //
            // A player pressing Escape is a player INTENT, and the deterministic channel for one is
            // the input stream the sim already reads — not a presentation message, which
            // `clear_message_on_rollback` wipes. That is a slice with a design decision in it (does
            // a crossing become abandonable at all, or is a transition committed-on-request once
            // the body has crossed the zone?), so it is NAMED here rather than improvised: the
            // honest answer today is that a room transition is committed on request, and this arm
            // is a restart button.
            //
            // Quit rides the same arm and wants the same drop for a different
            // reason — it is leaving the session, so the transaction must not
            // outlive it.
            LoadPresentationEvent::CancelRequested { .. }
            | LoadPresentationEvent::QuitRequested { .. } => {
                let load_id = active.barrier.load_id.clone();
                apply_load_command(
                    &mut loads,
                    &mut load_events,
                    LoadCommand::Cancel {
                        load_id: load_id.clone(),
                    },
                );
                loads.retire(&load_id);
                transitions.retire_presentation(active.sequence);
                presentation.write(LoadPresentationCommand::Cancel {
                    owner: expected_owner,
                });
                if transitions.active.is_none() {
                    crate::platformer::world_log::note_game_mode_request(GameMode::Playing, "room_transition_cancelled");
                    next_mode.set(GameMode::Playing);
                }
            }
        }
    }
}

/// The live rooms a transition's cover waits on: the one the crossing arrived
/// in, which its commit recorded.
///
/// ⛔ NOT EVERY LIVE ROOM OF THE TARGET'S DEFINITION. Two live rooms can be of
/// one definition, and the art of the one nobody arrived in held the cover.
/// Only a transaction that does not know its room (before its commit, or a
/// commit that could not tell) asks the definition.
fn cover_rooms<'a>(
    arrived_in: Option<crate::platformer::lifecycle::LiveRoomInstance>,
    target_room: Option<&crate::world::rooms::LiveRoomDefinition>,
    live_rooms: impl IntoIterator<
        Item = (
            crate::platformer::lifecycle::LiveRoomInstance,
            &'a crate::world::rooms::LiveRoomDefinition,
        ),
    >,
) -> Vec<crate::platformer::lifecycle::LiveRoomInstance> {
    match arrived_in {
        Some(room) => vec![room],
        None => live_rooms
            .into_iter()
            .filter(|(_, definition)| Some(*definition) == target_room)
            .map(|(instance, _)| instance)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review b2c36ae4, finding 7. Two live rooms of the target's definition:
    /// the cover waits on the one the crossing arrived in. Measured before:
    /// it waited on both. Control: a transaction that does not know its room
    /// asks the definition, and a room of another definition is never one.
    /// Poison: ask the definition always.
    #[test]
    fn a_cover_waits_on_the_live_room_it_arrived_in() {
        use crate::platformer::lifecycle::LiveRoomInstance;
        use crate::world::rooms::LiveRoomDefinition;
        let first = LiveRoomInstance::ACTIVATION;
        let (second, third) = (first.next(), first.next().next());
        let room = |id: &str| LiveRoomDefinition::standalone(crate::world::rooms::RoomSpec::new(
            id,
            ambition_platformer2d_core::World::new(id, ambition_platformer2d_core::Vec2::splat(100.0), ambition_platformer2d_core::Vec2::ZERO, Vec::new()),
        ));
        let (hub, lab) = (room("hub"), room("lab"));
        let live = [(first, &hub), (second, &hub), (third, &lab)];
        assert_eq!(cover_rooms(Some(second), Some(&hub), live), vec![second]);
        assert_eq!(cover_rooms(None, Some(&hub), live), vec![first, second], "control: the definition");
    }

    #[test]
    fn room_transition_experience_auto_advances_after_hidden_grace() {
        let config = RoomTransitionPresentationConfig::default();
        let spec = experience(&config);
        assert_eq!(spec.reveal_after, Duration::from_millis(250));
        assert_eq!(spec.ready_policy, ReadyTransitionPolicy::AutoAdvance);
        assert!(spec.activity.is_none());
    }

    /// The player sees named work, not a percentage counted in items (a room
    /// tile and a character's pages each settle as one item).
    #[test]
    fn room_transition_experience_shows_no_percentage() {
        assert!(!experience(&RoomTransitionPresentationConfig::default()).show_estimated_percentage);
    }

    /// A loading screen names what it waits on, the same facts the gate holds,
    /// and says so when no asset work is pending.
    #[test]
    fn a_loading_screen_names_the_work_it_waits_on() {
        let pending: Vec<String> = (0..14).map(|i| format!("sprites/full/npc_{i:02}_parts.png")).collect();
        let reason = loading_screen_reason(3, "hall_of_characters", RoomTransitionLoadPhase::AwaitingReadiness, &pending);
        assert!(reason.contains("waiting on 14 activation-critical asset(s)"), "{reason}");
        assert!(reason.contains("sprites/full/npc_00_parts.png") && reason.contains("(+2 more)"), "{reason}");
        let none = loading_screen_reason(3, "hall_of_characters", RoomTransitionLoadPhase::Committed, &[]);
        assert!(none.contains("no asset work pending") && none.contains("Committed"), "{none}");
    }

    #[test]
    fn room_transition_owner_is_exact_per_sequence() {
        assert_eq!(owner_for(7).as_str(), "room-transition:7");
        assert_ne!(owner_for(7), owner_for(8));
    }

    fn timing_sample(sequence: u64) -> RoomTransitionTimingSample {
        RoomTransitionTimingSample {
            sequence,
            source_room: "source".to_string(),
            target_room: "target".to_string(),
            construction_preflight: None,
            asset_manifest_build: None,
            asset_wait: None,
            request_to_ready: None,
            cover_request_to_presented: None,
            commit_enqueue: None,
            commit_to_first_target_frame: None,
            covered: true,
            prefetch_hit: false,
            loading_foreground_visible: false,
            loading_foreground_visible_duration: Duration::ZERO,
        }
    }

    #[test]
    fn transition_telemetry_is_bounded_and_keeps_newest_samples() {
        let mut telemetry = RoomTransitionTelemetry {
            samples: VecDeque::new(),
            capacity: 2,
        };
        let config = RoomTransitionPresentationConfig::default();
        telemetry.record(timing_sample(1), &config);
        telemetry.record(timing_sample(2), &config);
        telemetry.record(timing_sample(3), &config);
        assert_eq!(
            telemetry
                .samples()
                .map(|sample| sample.sequence)
                .collect::<Vec<_>>(),
            vec![2, 3],
        );
    }
}
