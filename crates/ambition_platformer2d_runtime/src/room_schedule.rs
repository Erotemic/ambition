//! Room-transition schedule anchors. Detection emits the request, apply prepares
//! and commits it, and `Reset` retires what an ADMITTED same-room replay
//! invalidates.
//!
//! ⭐ `Reset` NO LONGER BUILDS ANYTHING. A same-room replay is admitted in
//! `sandbox_reset::admit_room_replay` and rebuilt by the transition road like
//! any other room change; what runs here is the one sweep that road cannot make
//! — the previous attempt's session-scoped residue. See
//! `ambition_platformer2d_session::rooms::retire_the_previous_attempt`.

use ambition_platformer2d_core as ae;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::schedule::GameplayGated;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use ambition_platformer2d_shared_tangle::schedule::{
    Platformer2dSimulationPhase, RoomTransitionSet,
};

/// The simulation can continue during confirmation and room preparation.
/// Keep each traveller at the exit with its momentum until commit or withdrawal.
/// The reaction system supplies a new action interval on each step.
pub(crate) fn hold_crossing_bodies(
    pending: Res<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    carried: Query<(Entity, &ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf)>,
    mut steps: Query<&mut ambition_characters::actor::BodyActionStep>,
) {
    let Some(operation) = pending.peek().filter(|op| op.kind.source_zone().is_some()) else {
        return;
    };
    let travellers = operation.kind.transfers().filter_map(|transfer| bodies.entity_of(&transfer.subject));
    // A mount can carry its rider out of the room.
    let edges: Vec<_> = carried.iter().map(|(entity, custody)| (entity, custody.custodian)).collect();
    for entity in ambition_platformer2d_shared_tangle::lifecycle::custody_closure(travellers, &edges) {
        if let Ok(mut step) = steps.get_mut(entity) {
            step.released = 0.0;
        }
    }
}

/// A held traveller goes on with the platform that it stands on: a passenger
/// does not lose the train while the next room is prepared.
pub(crate) fn carry_crossing_bodies(
    pending: Res<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    rooms: Query<(Entity, &ambition_platformer2d_world::collision::MovingPlatformSet)>,
    mut kinematics: Query<(&mut ae::BodyKinematics, &ae::BodyGroundState)>,
) {
    use ae::AabbExt as _;
    let Some(operation) = pending.peek().filter(|op| op.kind.edge_exit()) else {
        return;
    };
    for entity in operation.kind.transfers().filter_map(|transfer| bodies.entity_of(&transfer.subject)) {
        let Ok((mut kin, ground)) = kinematics.get_mut(entity) else { continue };
        if !ground.on_ground {
            continue;
        }
        let (body, room) = (kin.aabb(), live.of(entity));
        let carried = rooms.iter().filter(|(root, _)| live.of(*root) == room).flat_map(|(_, set)| &set.0).find_map(|platform| {
            let delta = platform.last_delta();
            let was = platform.aabb().translated(-delta);
            ((was.top() - body.bottom()).abs() <= 2.0 && was.left() < body.right() && was.right() > body.left()).then_some(delta)
        });
        if let Some(delta) = carried {
            ae::movement::carry_body(&mut kin, None, delta);
        }
    }
}

/// Registers room-transition detection + the per-room feature reset, and
/// anchors the content room-reset slot. Part of
/// [`crate::PlatformerEnginePlugins`].
pub struct RoomTransitionSchedulePlugin;

impl Plugin for RoomTransitionSchedulePlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_session::rooms::{admit_room_travel, RoomTravelRequested};
        use ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin;

        let sim = app.sim_schedule();
        app.add_plugins(HostIntentPlugin::<RoomTravelRequested>::default());
        // A press on a locked door, reported by the crossing and answered
        // after it: a held key unlocks a key lock, anything else rattles.
        app.add_message::<ambition_platformer2d_world::rooms::DoorLockPressed>();
        // Live zone routes: each owner states its routes before detection,
        // and hears the presses on a closed one after it.
        app.add_message::<ambition_platformer2d_world::rooms::ZoneRouteRefused>();
        app.configure_sets(
            sim,
            ambition_platformer2d_world::rooms::ZoneRouteSet::State
                .in_set(Platformer2dSimulationPhase::RoomTransition)
                .before(RoomTransitionSet::Detect),
        );
        app.add_systems(
            sim,
            crate::door_locks::answer_door_lock_presses
                .in_set(GameplayGated)
                .after(RoomTransitionSet::Detect)
                .before(RoomTransitionSet::Apply)
                .in_set(Platformer2dSimulationPhase::RoomTransition),
        );
        app.add_systems(
            sim,
            (
                ambition_platformer2d_session::party_travel::apply_party_preferences
                    .in_set(GameplayGated)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::PlayerInputSet::CharacterProjection),
                ambition_platformer2d_session::party_travel::request_party_return
                    .in_set(GameplayGated)
                    .in_set(RoomTransitionSet::Detect)
                    .after(ambition_platformer2d_session::rooms::passage::run_zone_passages),
                ambition_platformer2d_session::rooms::contribute_party_exit_barriers
                    .in_set(GameplayGated)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlayContributions),
                ambition_platformer2d_session::rooms::contribute_loading_zone_walls
                    .in_set(GameplayGated)
                    .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlayContributions),
                ambition_platformer2d_session::rooms::detect_room_transition_system
                    .run_if(ambition_platformer2d_shared_tangle::schedule::crossings_allowed)
                    .in_set(RoomTransitionSet::Detect),
                // Observe a live transfer before the passage checks its room.
                ambition_platformer2d_session::rooms::exit::advance_directed_exits
                    .after(ambition_platformer2d_actor::body::direction::leave_through_zones)
                    .run_if(any_with_component::<ambition_platformer2d_actor::body::direction::Leaving>
                        .or_else(any_with_component::<ambition_platformer2d_session::rooms::passage::ZonePassage>))
                    .in_set(GameplayGated)
                    .in_set(RoomTransitionSet::Detect)
                    .before(ambition_platformer2d_session::rooms::passage::run_zone_passages),
                // A passage starts at detection and places its body after it.
                ambition_platformer2d_session::rooms::passage::run_zone_passages
                    .in_set(GameplayGated)
                    .in_set(RoomTransitionSet::Detect)
                    .after(ambition_platformer2d_session::rooms::detect_room_transition_system),
                admit_room_travel
                    .in_set(Platformer2dSimulationPhase::RoomTransition)
                    .after(RoomTransitionSet::Detect)
                    .before(RoomTransitionSet::Apply),
                // Each admitted ticket learns whether its crossing applied.
                ambition_platformer2d_session::rooms::settle_travel_outcomes
                    .in_set(Platformer2dSimulationPhase::RoomTransition)
                    .after(RoomTransitionSet::Apply),
                ambition_platformer2d_session::rooms::retire_the_previous_attempt
                    .run_if(ambition_combat::events::a_replay_is_admitted)
                    .in_set(RoomTransitionSet::Reset),
            ),
        );
        // A checkpoint restore's replay, at its publication: the residue goes
        // before the content room resets, as in the simulation.
        app.add_systems(
            ambition_combat::events::RestoreConsequences,
            ambition_platformer2d_session::rooms::retire_the_previous_attempt
                .in_set(ambition_combat::events::RestoreConsequenceSet::RoomReset)
                .before(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomResetSet),
        );
        // Content-specific room resets run after the engine feature reset;
        // generic plugins order against this set rather than naming content systems.
        app.configure_sets(
            sim,
            ambition_platformer2d_shared_tangle::lifecycle::ContentRoomResetSet
                .in_set(Platformer2dSimulationPhase::RoomTransition)
                // The PHASE, not the reset system's name.
                .after(RoomTransitionSet::Reset),
        );
    }
}
