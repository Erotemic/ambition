//! A body sent out of the world for good (`actor.exit_through`).
//!
//! The actor's direction walks it to its zone ([`Leaving::for_good`]). Here
//! it goes: through a door it plays the door's passage, as any body going
//! through a door does (the door opens, it walks into the dark), and at an
//! edge it goes when it touches it. Then it is gone. Its ticket answers
//! `departed`, its placement keeps the record a death that stays keeps (so
//! the room does not build it again), and the body is despawned, with no
//! death row and no corpse.

use bevy::prelude::*;

use ambition_platformer2d_actor::body::direction::Leaving;
use ambition_platformer2d_actor::body::visit::{Visit, VisitOutcome};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, LoadingZoneActivation};

use super::passage::{PassageKind, PassageStage, ZonePassage};

/// A passage that carries a body out of the world: going in, with no
/// crossing to record. Every other going-in half records a crossing.
fn exits(passage: &ZonePassage) -> bool {
    passage.stage == PassageStage::Entering && passage.crossing.is_none()
}

/// Carry each body leaving for good out of the world through its zone.
/// (sim, before the passages run)
#[allow(clippy::type_complexity)]
pub fn exit_for_good(
    mut commands: Commands,
    specs: Option<LiveRoomSpecs>,
    tick: Option<Res<ambition_time::SimTick>>,
    admission: ambition_platformer2d_world::rooms::CrossingAdmission,
    mut bodies: ParamSet<(
        Query<(
            Entity,
            &mut Leaving,
            &mut Visit,
            &ae::BodyKinematics,
            Option<&ZonePassage>,
            Option<(&ambition_combat::components::ActorIdentity, &ambition_combat::actor_tuning::ActorConfig)>,
        )>,
        // An exit's passage whose departure was taken back (a cancellation,
        // a new direction): the body comes out of the dark where it went in.
        Query<(Entity, &ZonePassage, Option<&Leaving>)>,
    )>,
) {
    use ae::AabbExt as _;
    for (body, passage, leave) in &bodies.p1() {
        if exits(passage) && !leave.is_some_and(|leave| leave.for_good) {
            super::passage::end_passage(&mut commands, body, None);
        }
    }
    let Some(specs) = specs else { return };
    for (body, mut leave, mut visit, kin, passage, kept) in &mut bodies.p0() {
        if !leave.for_good || leave.refused.is_some() {
            continue;
        }
        let Some(room) = specs.live().of(body) else { continue };
        let Some(definition) = specs.definition_in(room) else { continue };
        let Some(zone) = specs.rooms().spec(definition).loading_zones.iter().find(|zone| zone.id == leave.zone) else {
            continue;
        };
        // Touching the zone is reaching it, as for any departure.
        let reach = ae::Vec2::splat(ae::navigation::ARRIVE_TOLERANCE);
        let near = ae::Aabb { min: zone.aabb.min - reach, max: zone.aabb.max + reach };
        let reached = visit.outcome == VisitOutcome::Arrived || kin.aabb().strict_intersects(near);
        if passage.is_none() && (!reached || !admission.lets_through(&leave.zone)) {
            continue;
        }
        // It stands at its zone (`actor.arrived`) while it goes through. A
        // departure's walk answers no one, so this settles nothing.
        if visit.outcome == VisitOutcome::Pending {
            visit.outcome = VisitOutcome::Arrived;
        }
        if zone.activation == LoadingZoneActivation::Door {
            match passage {
                None => {
                    let center = zone.aabb.center();
                    commands.entity(body).insert((
                        ZonePassage {
                            kind: PassageKind::Door,
                            stage: PassageStage::Entering,
                            elapsed: 0.0,
                            from: kin.pos,
                            zone: zone.id.clone(),
                            foot: center + ae::Vec2::new(0.0, zone.aabb.half_size().y),
                            heart: center,
                            half_h: kin.size().y * 0.5,
                            facing: if kin.facing < 0.0 { -1.0 } else { 1.0 },
                            crossing: None,
                            recorded: false,
                            recorded_at: 0.0,
                            arrival: None,
                            room: None,
                        },
                    ));
                    continue;
                }
                Some(passage) if exits(passage) && passage.elapsed < ZonePassage::entering_s(passage.kind) => continue,
                Some(_) => {}
            }
        }
        leave.answer(&mut commands, ambition_extension_sdk::action::ActionStage::Applied, "departed");
        if let Some((identity, config)) = kept.filter(|(identity, _)| !identity.id.starts_with("encounter:")) {
            if let Some(flag) = ambition_platformer2d_actor::body::enemy_death_flag(config.tuning.respawn, &identity.id) {
                commands.write_message(ambition_combat::events::SetFlagsRequested {
                    reply: None,
                    changes: vec![(flag, true)],
                    written: tick.as_ref().map(|tick| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: tick.0 }),
                });
            }
        }
        commands.entity(body).despawn();
    }
}
