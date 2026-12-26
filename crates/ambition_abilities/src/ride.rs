//! The adapters of a summoned ride: `ambition.world.summon_ride`, the facts
//! `ambition.body.ride`, `ambition.body.saddle`, `ambition.body.presses`,
//! `ambition.body.tumbling` and `ambition.body.room`, and the requests
//! `ambition.mount.dismount`, `ambition.body.hold_course` and
//! `ambition.world.dismiss`. See the port cards in
//! `ambition_combat_port::ride`.
//!
//! The mount system keeps riding; this keeps only the course a body holds,
//! so the module that summons a ride needs no component of its own.

mod motor;

use ambition_characters::control::ActorControl;
use ambition_combat_port::{
    BodyPresses, BodyPressesPort, BodyRoom, BodyRoomPort, DismissPort, DismountPort, DismountWhy, HoldCoursePort, Ride,
    RidePort, Saddle, SaddlePort, SummonRidePort, TumblingPort,
};
use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox};
use ambition_extension_sdk::phases::TECHNIQUE_EXECUTION;
use ambition_mount::{DismountReason, DismountRequested, MountReservedFor, MountSlot};
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_shared_tangle::body::MountDied;
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::schedule::{ActorDecisionSet, GameplayGated, PlayerInputSet, SimScheduleExt};
use bevy::prelude::*;

/// What a summoned ride answers: admitted, then the summon executor's
/// terminal at its commit (the mount as subject, or nothing made).
const SUMMON_RIDE_OUTCOMES: &[ambition_platformer2d_shared_tangle::action_results::ActionOutcome] = &[
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome { code: "ride_summoning", stage: ambition_extension_sdk::action::ActionStage::Admitted, terminal: false, subjects: &[],
        meaning: "the summon request is queued for the executor" },
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("ride_summoned", ambition_extension_sdk::action::ActionStage::Completed, "the mount was built; the subject names it"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::ends("ride_not_made", ambition_extension_sdk::action::ActionStage::Failed, "the executor refused the batch; nothing was built"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("invalid_label", "the ride's label is empty"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("no_body", "the asker has no body to summon beside"),
    ambition_platformer2d_shared_tangle::action_results::ActionOutcome::refusal("invalid_ride_entry", "an entry speed that is not positive, or a room with no edge"),
];

/// Install the summoned ride's ports in `technique_execution`, and the steer
/// of a held course.
pub fn install_for_technique_execution(app: &mut App) {
    app.add_message::<ambition_characters::summon::SummonRequest>();
    app.add_message::<DismountRequested>();
    app.add_message::<ambition_mount::RiderDismounted>();
    app.add_message::<MountDied>();
    app.install_extension_submitted_request::<SummonRidePort, _>(TECHNIQUE_EXECUTION, "ambition_abilities", lower_summon_rides);
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app,
        ambition_combat_port::ride::SUMMON_RIDE_DOMAIN,
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, SUMMON_RIDE_OUTCOMES);
    app.install_extension_observation::<RidePort>(TECHNIQUE_EXECUTION, "ambition_abilities", ride_of);
    app.install_extension_observation::<SaddlePort>(TECHNIQUE_EXECUTION, "ambition_abilities", saddle_of);
    app.install_extension_observation::<BodyPressesPort>(TECHNIQUE_EXECUTION, "ambition_abilities", presses_of);
    app.install_extension_observation::<TumblingPort>(TECHNIQUE_EXECUTION, "ambition_abilities", tumbling_of);
    app.install_extension_observation::<BodyRoomPort>(TECHNIQUE_EXECUTION, "ambition_abilities", room_of);
    app.install_extension_submitted_request::<DismountPort, _>(TECHNIQUE_EXECUTION, "ambition_abilities", lower_dismounts);
    app.install_extension_submitted_request::<HoldCoursePort, _>(TECHNIQUE_EXECUTION, "ambition_abilities", lower_held_courses);
    app.install_extension_submitted_request::<DismissPort, _>(TECHNIQUE_EXECUTION, "ambition_abilities", lower_dismissals);
    // After the brains publish, so a brain cannot write over the course
    // before movement, and before the control gate, so every restriction
    // sees it.
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        motor::resolve_impacts
            .run_if(any_with_component::<ambition_mount::MotorRun>)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        end_ride_move
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
            .in_set(GameplayGated),
    );
    app.add_systems(
        sim,
        steer_held_courses
            .run_if(any_with_component::<HeldCourse>)
            .after(ActorDecisionSet::Publish)
            .before(PlayerInputSet::ControlGate)
            .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep)
            .in_set(GameplayGated),
    );
}

/// The course a body steers in place of its brain
/// (`ambition.body.hold_course`).
///
/// Rollback state: it decides where the body goes each tick.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct HeldCourse(pub Vec2);

/// The rollback value projection: both axes of the velocity.
pub fn held_course_probe(course: &HeldCourse) -> u64 {
    ((course.0.x.to_bits() as u64) << 32) ^ course.0.y.to_bits() as u64
}

/// Summon each ride a module asked for, where its asker is.
fn lower_summon_rides(world: &mut World) {
    use ambition_extension_sdk::action::ActionStage;
    use ambition_platformer2d_shared_tangle::action_results::{begin_action_request, publish_action_result};
    let submitted = world.resource_mut::<ExtensionOutbox>().drain::<SummonRidePort>(&TECHNIQUE_EXECUTION);
    for submitted in submitted {
        let dispatch = begin_action_request::<SummonRidePort>(world, submitted.state_scope, &submitted.entry, &submitted.value);
        if !dispatch.execute { continue; }
        let summon = submitted.value;
        let checked = if summon.label.is_empty() {
            Err("invalid_label")
        } else {
            world.get::<BodyKinematics>(submitted.scope).map(|kin| kin.pos).ok_or("no_body")
        };
        let mut pos = match checked {
            Ok(pos) => pos,
            Err(code) => {
                if dispatch.reply.is_none() {
                    warn!("extension entry {} asked for a ride: {code}; refused", submitted.entry);
                }
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true, code, "", Vec::new());
                continue;
            }
        };
        if let Some(speed) = summon.entry_speed {
            let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(submitted.scope);
            let edge = ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
                (room.base().size.x, room.base().edges.side.unwrap_or(0.0))
            });
            let Some((width, margin)) = edge.filter(|_| speed.is_finite() && speed > 0.0) else {
                publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Rejected, true, "invalid_ride_entry", "", Vec::new());
                continue;
            };
            let inset = (summon.half_size[0] + 16.0).min(margin);
            let left = inset - margin;
            let right = width + margin - inset;
            let entry_x = if pos.x < width * 0.5 { left } else { right };
            if (entry_x - pos.x).abs() <= summon.board_within {
                pos.y -= summon.board_within + summon.half_size[1];
            }
            pos.x = entry_x;
        }
        // The executor answers the terminal result at its commit: the mount
        // its receipt names, or `ride_not_made` when the batch was refused.
        let answer = dispatch.reply.as_ref().map(|reply| ambition_characters::summon::SummonReply {
            recipient: reply.recipient.reference(),
            ticket: reply.ticket.clone(),
            built: "ride_summoned".into(),
            refused: "ride_not_made".into(),
        });
        world.write_message(ambition_characters::summon::SummonRequest {
            reply: answer,
            owner: submitted.scope,
            spec: ambition_characters::summon::SummonSpec {
                pos,
                half_size: Vec2::from(summon.half_size),
                character_id: summon.character_id,
                // The ride has no boss encounter.
                encounter_id: summon.label.clone(),
                id: summon.label,
                faction: ambition_characters::actor::ActorFaction::Neutral,
                calling: ambition_characters::summon::SummonCalling::Fight,
                ridden_by_summoner: Some(ambition_characters::summon::SummonedRide {
                    seconds: summon.seconds,
                    board_within: summon.board_within,
                    board_deadline_s: summon.board_deadline_s,
                    entry_speed: summon.entry_speed,
                }),
                health: summon.health,
                keeps_contact_damage: summon.keeps_contact_damage,
                holds: if summon.holds.is_empty() { Vec::new() } else { vec![summon.holds] },
            },
        });
        publish_action_result(world, dispatch.reply.as_ref(), ActionStage::Admitted, false, "ride_summoning", "", Vec::new());
    }
}

/// What `scope` rides (`ambition.body.ride`).
fn ride_of(world: &World, scope: Entity) -> Option<Ride> {
    // In a saddle: the active ride, not a ride record a dead rider keeps for
    // its revival.
    if let Some(mount) = ambition_mount::active_mount_in(world, scope) {
        let mount_alive = world.get::<ambition_characters::actor::BodyHealth>(mount).is_some_and(|health| health.alive());
        return Some(Ride::Aboard { mount_alive });
    }
    let Some(mut reservations) = world.try_query::<&MountReservedFor>() else {
        return Some(Ride::None);
    };
    let awaiting = reservations.iter(world).any(|reservation| reservation.rider == scope);
    Some(if awaiting { Ride::Awaiting } else { Ride::None })
}

/// Who is in `scope`'s saddle, or coming (`ambition.body.saddle`).
fn saddle_of(world: &World, scope: Entity) -> Option<Saddle> {
    Some(Saddle {
        ridden: world.get::<MountSlot>(scope).is_some_and(|slot| slot.rider.is_some()),
        awaiting: world.get::<MountReservedFor>(scope).is_some(),
    })
}

/// The edges `scope`'s control pressed (`ambition.body.presses`).
fn presses_of(world: &World, scope: Entity) -> Option<BodyPresses> {
    world
        .get::<ActorControl>(scope)
        .map(|control| BodyPresses { jump: control.0.jump_pressed(), burst: control.0.burst_pressed() })
}

/// Whether `scope` tumbles (`ambition.body.tumbling`).
fn tumbling_of(world: &World, scope: Entity) -> Option<bool> {
    world.get::<ambition_platformer2d_core::BodyMotionFacts>(scope).map(|facts| facts.tumbling)
}

/// The size of `scope`'s live room (`ambition.body.room`).
fn room_of(world: &World, scope: Entity) -> Option<BodyRoom> {
    let room = world.get::<ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>(scope);
    let size = ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
        let size = room.base().size;
        [size.x, size.y]
    });
    Some(BodyRoom { size })
}

/// Ask the mount system to take each rider off. The mount system ends each
/// ride once, whatever number of requests name it (`apply_dismount_requests`).
fn lower_dismounts(mut outbox: ResMut<ExtensionOutbox>, mut dismounts: MessageWriter<DismountRequested>) {
    for submitted in outbox.drain::<DismountPort>(&TECHNIQUE_EXECUTION) {
        let reason = match submitted.value.why {
            DismountWhy::Bailed => DismountReason::RiderBailed,
            DismountWhy::Launched => DismountReason::RiderLaunched,
            DismountWhy::LeftPlay => DismountReason::RiderLeftPlay,
            DismountWhy::MountLost => DismountReason::MountLost,
        };
        dismounts.write(DismountRequested { rider: submitted.scope, reason, answering: None });
    }
}

/// Hold or let go of each body's course, in the order asked.
fn lower_held_courses(mut commands: Commands, mut outbox: ResMut<ExtensionOutbox>, bodies: Query<(), With<BodyKinematics>>) {
    for submitted in outbox.drain::<HoldCoursePort>(&TECHNIQUE_EXECUTION) {
        if !bodies.contains(submitted.scope) {
            continue;
        }
        match submitted.value.velocity {
            Some(velocity) if velocity.iter().all(|v| v.is_finite()) => {
                commands.entity(submitted.scope).try_insert(HeldCourse(Vec2::from(velocity)));
            }
            Some(velocity) => {
                warn!("extension entry {} asked for the course {velocity:?}; refused", submitted.entry);
            }
            None => {
                commands.entity(submitted.scope).try_remove::<HeldCourse>();
            }
        }
    }
}

/// Remove each summoned body a module dismissed.
fn lower_dismissals(mut commands: Commands, mut outbox: ResMut<ExtensionOutbox>, origins: Query<&SpawnOrigin>) {
    let mut gone: Vec<Entity> = Vec::new();
    for submitted in outbox.drain::<DismissPort>(&TECHNIQUE_EXECUTION) {
        if !matches!(origins.get(submitted.scope), Ok(SpawnOrigin::Dynamic { .. })) {
            warn!(
                "extension entry {} asked to dismiss {:?}, which the simulation did not make; refused",
                submitted.entry, submitted.scope
            );
            continue;
        }
        gone.push(submitted.scope);
    }
    gone.sort();
    gone.dedup();
    for body in gone {
        commands.entity(body).despawn();
    }
}

/// Steer each body that holds a course by it: an intent, so one integrator
/// owns the position.
pub fn steer_held_courses(mut bodies: Query<(&HeldCourse, &mut ActorControl)>) {
    for (course, mut control) in &mut bodies {
        control.0.velocity_target = ambition_platformer2d_core::WorldVec2(course.0);
        control.0.locomotion = Default::default();
    }
}

#[cfg(test)]
mod tests;

/// Remove the riding pose and its hitboxes when the mount leaves.
/// A separate attack that the rider started in the saddle can continue.
fn end_ride_move(
    mut commands: Commands,
    mut left: ambition_platformer2d_core::replay_messages::ReplayMessageReader<ambition_mount::RiderDismounted>,
    mut lost: ambition_platformer2d_core::replay_messages::ReplayMessageReader<MountDied>,
    mut moves: Query<&mut ambition_combat::moveset::MovePlayback, Without<ambition_mount::Mounted>>,
) {
    use ambition_combat::moveset::{cancel_move_playback, MoveEnd};
    use ambition_entity_catalog::{smash_ride::SUMMON_RIDE, MoveEventKind};
    let riders = left.read().map(|event| event.rider).chain(lost.read().map(|event| event.rider));
    for rider in riders {
        let Ok(mut playback) = moves.get_mut(rider) else { continue };
        if playback.spec.events.iter().any(|ev| {
            ev.at_s <= playback.t && matches!(&ev.kind, MoveEventKind::Effect(effect) if effect.key == SUMMON_RIDE)
        }) {
            cancel_move_playback(&mut commands, rider, &mut playback, MoveEnd::Interrupted);
        }
    }
}
