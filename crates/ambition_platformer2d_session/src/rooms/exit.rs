//! Directed travelers use the same door motion as controlled bodies.
//! A permanent departure also consumes the placement without a death or corpse.

use bevy::prelude::*;

use ambition_platformer2d_actor::body::direction::{DeparturePassage, Departed, Leaving};
use ambition_platformer2d_actor::body::visit::{Visit, VisitOutcome};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, LoadingZoneActivation};

use super::passage::{PassageKind, PassageStage, ZonePassage};

/// The journey or permanent departure owns the transfer.
fn exits(passage: &ZonePassage) -> bool {
    passage.stage == PassageStage::Entering && passage.crossing.is_none()
}

/// Start the door motion and release the transfer when the body is inside.
/// (sim, before the passages run)
#[allow(clippy::type_complexity)]
pub fn advance_directed_exits(
    mut sfx: ambition_sfx::SfxWriter,
    mut commands: Commands,
    specs: Option<LiveRoomSpecs>,
    tick: Option<Res<ambition_time::SimTick>>,
    routing: ambition_platformer2d_world::rooms::JourneyRouting,
    journeys: Query<&ambition_platformer2d_actor::body::journey::Journey>,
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
        Query<(Entity, &mut ZonePassage, Option<&Leaving>, Option<&Departed>, &ae::BodyKinematics)>,
    )>,
) {
    use ae::AabbExt as _;
    let Some(specs) = specs else { return };
    for (body, mut passage, leave, departed, kin) in &mut bodies.p1() {
        if !exits(&passage) {
            continue;
        }
        if departed.is_some_and(|trip| Some(trip.from) == passage.room && trip.zone == passage.zone
            && specs.live().of(body) != passage.room)
        {
            passage.recorded = true;
            passage.arrived(kin.facing, Some(kin.pos));
        } else if !leave.is_some_and(|leave| leave.zone == passage.zone && leave.refused.is_none()
            && (leave.for_good || leave.passage != DeparturePassage::Approach))
        {
            super::passage::end_passage(&mut commands, body, None);
        }
    }
    for (body, mut leave, mut visit, kin, passage, kept) in &mut bodies.p0() {
        if (!leave.for_good && leave.passage == DeparturePassage::Approach) || leave.refused.is_some() {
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
        let trip = journeys.get(body).ok().and_then(|journey| journey.unaccompanied_trip());
        if passage.is_none() && (!reached || !routing.admission.admits_trip(&leave.zone, trip)) {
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
                    let portal = routing.admission.is_portal(&zone.id);
                    let arrival = routing.crossing(specs.rooms(), definition, &zone.id).and_then(|trip| {
                        trip.target.spec().loading_zones.iter().find(|far| far.id == trip.target_zone)
                            .map(|far| super::passage::PassageArrival::through(far, routing.admission.is_portal(&far.id)))
                    });
                    let kind = if portal { PassageKind::Gate } else { PassageKind::Door };
                    commands.entity(body).insert(ZonePassage::enter(
                        kind, &zone.id, zone.aabb, kin.pos, kin.size().y * 0.5,
                        kin.facing, None, arrival,
                    ));
                    sfx.write(kind.opening_sound(kin.pos));
                    continue;
                }
                Some(passage) if exits(passage) && passage.elapsed < ZonePassage::entering_s(passage.kind) => continue,
                Some(current) if !exits(current) => continue,
                Some(_) => {}
            }
        }
        if !leave.for_good {
            leave.passage = DeparturePassage::Through;
            continue;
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
