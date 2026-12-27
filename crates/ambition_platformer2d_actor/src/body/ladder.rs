//! Ladders for a body that no player drives: up or down one to an exit in the
//! ceiling or the floor, and off the ladder that it arrives on.
//!
//! The navigation graph joins standing surfaces and has no ladder in it. A
//! journey whose exit is at the end of a ladder walks to a landing of that
//! ladder ([`way_to`]), and [`climb_ladders`] takes the body from there to the
//! zone. In the next room the body hangs in a shaft, over no floor that the
//! graph has. The same system takes it to the nearest landing.
//!
//! The kernel does the climb (`BodyMode::Climbing`). This module only writes
//! the control and the mode, so it keeps no state of its own. Only a body with
//! the `climb` ability climbs, and only when it falls toward +Y.

use ambition_platformer2d_core as ae;
use ae::{AabbExt, Vec2};
use ambition_platformer2d_world::rooms::{LoadingZone, LoadingZoneActivation};
use bevy::prelude::{Entity, Has, Query, Without};

use super::direction::Leaving;
use super::journey::{Journey, JourneyOutcome};
use super::visit::{Visit, VisitOutcome};

/// The feet of a climbing body are at least this far over a landing when it
/// steps off.
const STEP_OFF_RISE: f32 = 1.0;
/// The body is on the line of the ladder when it is this near to it. One tick
/// of a climb is 3 px.
const NEAR: f32 = 3.0;
/// The gap between the ladder and a body that stands beside it.
const BESIDE: f32 = 4.0;

/// The ladder that ends at `zone`, when `zone` is an exit in the floor or the
/// ceiling.
fn ladder_at<'a>(world: &'a ae::World, zone: &LoadingZone) -> Option<&'a ae::ClimbableRegion> {
    if zone.activation != LoadingZoneActivation::EdgeExit || zone.is_side_exit() {
        return None;
    }
    let reach = Vec2::splat(ae::navigation::ARRIVE_TOLERANCE);
    let near = ae::Aabb { min: zone.aabb.min - reach, max: zone.aabb.max + reach };
    world.climbable_regions.iter().find(|region| region.aabb.strict_intersects(near))
}

/// Whether `zone` is an exit that a body climbs to. A body that stands at the
/// landing of the ladder is not at the zone yet.
pub fn is_ladder_exit(world: &ae::World, zone: &LoadingZone) -> bool {
    ladder_at(world, zone).is_some()
}

fn is_free(world: &ae::World, center: Vec2, half: Vec2) -> bool {
    !world.body_overlaps_any(ae::Aabb::new(center, half), |block| {
        ae::collision_semantics::is_full_collision_surface(block.kind) || block.kind == ae::BlockKind::Hazard
    })
}

/// The feet points where a body of half size `half` stands and holds the
/// ladder, or stands beside it: on the line of the ladder, and at each side.
fn landings(world: &ae::World, ladder: ae::Aabb, half: Vec2) -> Vec<Vec2> {
    let line = (ladder.min.x + ladder.max.x) * 0.5;
    let beside = half.x + BESIDE;
    let mut found = Vec::new();
    for x in [line, ladder.min.x - beside, ladder.max.x + beside] {
        for block in world.blocks.iter() {
            let top = block.aabb.min.y;
            if ae::collision_semantics::is_support_surface(block.kind)
                && (block.aabb.min.x..=block.aabb.max.x).contains(&x)
                && top > ladder.min.y
                && top <= ladder.max.y + BESIDE
                && is_free(world, Vec2::new(x, top - half.y - 0.5), half)
            {
                found.push(Vec2::new(x, top));
            }
        }
    }
    found
}

/// Where a body with half size `half` stands (its centre) to take the ladder
/// to `zone`: the landing nearest to the zone, and after each setback the next
/// one. `None` when no ladder goes there, or it has no landing.
pub fn way_to(world: &ae::World, zone: &LoadingZone, half: Vec2, setbacks: u8) -> Option<Vec2> {
    let ladder = ladder_at(world, zone)?.aabb;
    let end = zone.aabb.center().y;
    let mut ways = landings(world, ladder, half);
    ways.sort_by(|a, b| (a.y - end).abs().total_cmp(&(b.y - end).abs()).then(a.x.total_cmp(&b.x)));
    ways.dedup();
    let feet = *ways.get(usize::from(setbacks) % ways.len().max(1))?;
    Some(feet - Vec2::Y * half.y)
}

/// One tick on a ladder: the mode of the body, and its stick.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rung {
    climbing: bool,
    axis: Vec2,
}

/// Toward `zone` along `ladder`: onto its line first, and then up or down.
fn toward_zone(body: ae::Aabb, holds: bool, ladder: ae::Aabb, zone: ae::Aabb) -> Rung {
    let off_line = ladder.center().x - body.center().x;
    if !holds {
        return Rung { climbing: false, axis: Vec2::new(off_line.signum() * 0.5, 0.0) };
    }
    let reach = Vec2::splat(ae::navigation::ARRIVE_TOLERANCE * 0.5);
    let axis = if off_line.abs() > NEAR {
        Vec2::new(off_line.signum(), 0.0)
    } else if body.strict_intersects(ae::Aabb { min: zone.min - reach, max: zone.max + reach }) {
        // At the zone: it holds on until the zone lets it through.
        Vec2::ZERO
    } else {
        Vec2::new(0.0, (zone.center().y - body.center().y).signum())
    };
    Rung { climbing: true, axis }
}

/// Toward the landing at `feet`: to its height first, and then off the ladder.
fn toward_landing(body: ae::Aabb, landing: Vec2) -> Rung {
    // Over the edge of the floor, and not only near its height: the wall of
    // the shaft stops a step to the side.
    let over = landing.y - body.max.y;
    if !(STEP_OFF_RISE..=STEP_OFF_RISE + 2.0 * NEAR).contains(&over) {
        return Rung { climbing: true, axis: Vec2::new(0.0, (over - STEP_OFF_RISE).signum()) };
    }
    let along = landing.x - body.center().x;
    // On the line of the ladder the landing is under the feet: let go.
    if along.abs() <= NEAR {
        return Rung { climbing: false, axis: Vec2::ZERO };
    }
    Rung { climbing: true, axis: Vec2::new(along.signum(), 0.0) }
}

/// The landing that a body on the ladder goes to when no zone waits for it:
/// the nearest over its feet, or the nearest under them.
fn nearest_landing(landings: &[Vec2], body: ae::Aabb) -> Option<Vec2> {
    let feet = body.max.y;
    let from = |landing: &Vec2| ((landing.y - feet).abs(), (landing.x - body.center().x).abs());
    let nearest = |over: bool| {
        landings
            .iter()
            .filter(|landing| (landing.y <= feet + NEAR) == over)
            .min_by(|a, b| {
                let (a, b) = (from(a), from(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
            .copied()
    };
    nearest(true).or_else(|| nearest(false))
}

/// Climb each body whose way is by a ladder. After the brains and the scripts
/// wrote the control, and before the body integrates it.
#[allow(clippy::type_complexity)]
pub fn climb_ladders(
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    mut bodies: Query<
        (
            Entity,
            &ae::BodyKinematics,
            &ae::BodyGroundState,
            &ae::BodyAbilities,
            &ae::BodyEnvironmentContact,
            &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
            &ambition_characters::actor::BodyHealth,
            &mut ae::BodyModeState,
            &mut ambition_characters::control::ActorControl,
            Option<&Journey>,
            Option<&Visit>,
            Option<&Leaving>,
            Has<ambition_characters::control::ControlHolds>,
        ),
        Without<ambition_characters::control::DrivingParticipant>,
    >,
) {
    let Some(specs) = specs else { return };
    for (entity, kinematics, ground, abilities, contact, frame, health, mut mode, mut control, journey, visit, leaving, held) in
        &mut bodies
    {
        let climbing = mode.body_mode == ae::BodyMode::Climbing;
        let travels = journey.is_some_and(|journey| journey.outcome == JourneyOutcome::Pending)
            || visit.is_some_and(|visit| visit.outcome == VisitOutcome::Pending);
        if !climbing && !travels {
            continue;
        }
        let let_go = |mode: &mut ae::BodyModeState| {
            if climbing {
                mode.body_mode = ae::BodyMode::Standing;
            }
        };
        if !health.alive() || !abilities.abilities.climb || frame.down() != Vec2::Y {
            let_go(&mut mode);
            continue;
        }
        // A conversation or a scene holds the body: it hangs where it is.
        if held {
            continue;
        }
        let Some(spec) = specs.live().of(entity).and_then(|room| specs.definition_in(room)).map(|room| room.spec()) else {
            continue;
        };
        let (zones, world) = (&spec.loading_zones, &spec.world);
        let body = kinematics.aabb();
        let half = kinematics.size() * 0.5;
        let holds = contact.climbable.is_some();
        // The visit of the leg ends at the landing, and the climb starts there.
        let exit = leaving
            .filter(|_| climbing || visit.is_some_and(|visit| visit.outcome == VisitOutcome::Arrived && !visit.paused))
            .and_then(|leaving| zones.iter().find(|zone| zone.id == leaving.zone))
            .and_then(|zone| Some((zone, ladder_at(world, zone)?)));
        let rung = if let Some((zone, ladder)) = exit {
            toward_zone(body, holds, ladder.aabb, zone.aabb)
        } else {
            let Some(contact) = contact.climbable else {
                let_go(&mut mode);
                continue;
            };
            let landings = landings(world, contact.region_aabb, half);
            if ground.on_ground && landings.iter().any(|landing| (landing.y - body.max.y).abs() <= ae::navigation::LAND_TOLERANCE) {
                let_go(&mut mode);
                continue;
            }
            // A body that only goes past a ladder does not take it. In a shaft
            // there is no other way, and a body that stands in one stands on
            // the exit in its floor.
            let beside = Vec2::X * (contact.region_aabb.half_size().x + half.x + BESIDE);
            let line = Vec2::new(contact.center_x, body.center().y);
            let shut_in = !is_free(world, line - beside, half) && !is_free(world, line + beside, half);
            if !climbing && !shut_in {
                continue;
            }
            let Some(landing) = nearest_landing(&landings, body) else {
                let_go(&mut mode);
                continue;
            };
            toward_landing(body, landing)
        };
        mode.body_mode = if rung.climbing { ae::BodyMode::Climbing } else { ae::BodyMode::Standing };
        control.0 = ambition_characters::actor::control::ActorControlFrame::neutral();
        control.0.facing = kinematics.facing;
        control.0.locomotion = ae::LocalAxes::new(rung.axis.x, rung.axis.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae::{Aabb, Block, ClimbableKind, ClimbableRegion, ClimbableSpec};

    const HALF: Vec2 = Vec2::new(12.0, 30.0);

    /// A ladder in a hole (200 to 248) of a floor at 700. It goes up to 640.
    fn room(world: &mut ae::World) -> Aabb {
        let ladder = Aabb { min: Vec2::new(200.0, 640.0), max: Vec2::new(248.0, 832.0) };
        world.blocks.push(Block::solid("left", Vec2::new(0.0, 700.0), Vec2::new(200.0, 132.0)));
        world.blocks.push(Block::solid("right", Vec2::new(248.0, 700.0), Vec2::new(300.0, 132.0)));
        world.climbable_regions.push(ClimbableRegion::new(ladder, ClimbableKind::Ladder, ClimbableSpec::default()));
        ladder
    }

    fn empty() -> ae::World {
        ae::World::new("shaft", Vec2::new(600.0, 832.0), Vec2::new(100.0, 600.0), Vec::new())
    }

    #[test]
    fn a_shaft_has_a_landing_at_each_side() {
        let mut world = empty();
        let ladder = room(&mut world);
        let found = landings(&world, ladder, HALF);
        assert_eq!(found, vec![Vec2::new(184.0, 700.0), Vec2::new(264.0, 700.0)]);
        let hanging = Aabb::new(Vec2::new(224.0, 780.0), HALF);
        assert_eq!(nearest_landing(&found, hanging).map(|landing| landing.y), Some(700.0));
    }

    /// Up to the height of the floor first, and only then to the side: in the
    /// shaft a step to the side goes into the wall.
    #[test]
    fn a_body_leaves_a_shaft_over_its_floor() {
        let landing = Vec2::new(184.0, 700.0);
        let at = |feet: f32, x: f32| toward_landing(Aabb::new(Vec2::new(x, feet - HALF.y), HALF), landing);
        assert_eq!(at(816.0, 224.0), Rung { climbing: true, axis: Vec2::new(0.0, -1.0) });
        assert_eq!(at(700.4, 224.0), Rung { climbing: true, axis: Vec2::new(0.0, -1.0) }, "the edge is in the way");
        assert_eq!(at(698.0, 224.0), Rung { climbing: true, axis: Vec2::new(-1.0, 0.0) });
        assert_eq!(at(698.0, 184.0), Rung { climbing: false, axis: Vec2::ZERO });
    }

    #[test]
    fn a_body_takes_the_line_of_the_ladder_before_it_climbs() {
        let ladder = Aabb { min: Vec2::new(200.0, 640.0), max: Vec2::new(248.0, 832.0) };
        let zone = Aabb { min: Vec2::new(190.0, 816.0), max: Vec2::new(258.0, 832.0) };
        let at = |x: f32, y: f32, holds: bool| toward_zone(Aabb::new(Vec2::new(x, y), HALF), holds, ladder, zone);
        assert_eq!(at(184.0, 670.0, false), Rung { climbing: false, axis: Vec2::new(0.5, 0.0) });
        assert_eq!(at(192.0, 670.0, true), Rung { climbing: true, axis: Vec2::new(1.0, 0.0) });
        assert_eq!(at(224.0, 670.0, true), Rung { climbing: true, axis: Vec2::new(0.0, 1.0) });
        assert_eq!(at(224.0, 790.0, true), Rung { climbing: true, axis: Vec2::ZERO }, "at the zone it holds on");
    }
}
