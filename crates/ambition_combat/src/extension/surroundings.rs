//! The supplier of `ambition.body.surroundings`. See the port card in
//! `ambition_combat_port::surroundings`.

use ambition_combat_port::{Gap, Side, Surroundings, SurroundingsPort, SURROUNDINGS_REACH};
use ambition_extension_host::ExtensionAppExt;
use ambition_extension_sdk::phases::{ACTOR_THINK, BOSS_CONDUCT, TECHNIQUE_EXECUTION};
use ambition_platformer2d_core::{self as ae, cast::raycast_surfaces};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use bevy::prelude::*;

/// The distance between two looks at the floor.
const STEP: f32 = 16.0;
/// A floor from this much above the feet to this much below them is a floor
/// to walk on.
const ABOVE: f32 = 40.0;
const BELOW: f32 = 72.0;
/// How much above the feet the lowest look for a wall is.
const KERB: f32 = 4.0;

pub fn install(app: &mut App) {
    for phase in [ACTOR_THINK, TECHNIQUE_EXECUTION, BOSS_CONDUCT] {
        app.install_extension_observation::<SurroundingsPort>(phase, "ambition_combat", surroundings_of);
    }
}

fn surroundings_of(world: &World, scope: Entity) -> Option<Surroundings> {
    let kin = world.get::<ae::BodyKinematics>(scope)?;
    let down = world.get::<ResolvedMotionFrame>(scope).map_or(ae::DEFAULT_GRAVITY_DIR, ResolvedMotionFrame::down);
    let grounded = world.get::<ae::BodyGroundState>(scope).is_some_and(|ground| ground.on_ground);
    let room = world.get::<InRoomInstance>(scope);
    ambition_platformer2d_world::collision::with_room_in_world(world, room, |room| {
        room.solids_for(scope).map(|walls| look(&walls, kin.pos, kin.size() * 0.5, down, grounded))
    })
    .flatten()
}

fn look(walls: &ae::World, centre: ae::Vec2, half: ae::Vec2, down: ae::Vec2, grounded: bool) -> Surroundings {
    let right = ae::AccelerationFrame::new(down).to_world(ae::Vec2::X);
    let along = |axis: ae::Vec2| (axis.x * half.x).abs() + (axis.y * half.y).abs();
    let (half_width, half_height) = (along(right), along(down));
    let ray = |from: ae::Vec2, dir: ae::Vec2, reach: f32, one_way: bool| {
        raycast_surfaces(walls, from, dir, reach, one_way).map(|hit| hit.distance)
    };
    // From inside the box, so that a floor the feet touch is at distance 0.
    let vertical = |dir: ae::Vec2, one_way: bool| {
        ray(centre, dir, half_height + SURROUNDINGS_REACH, one_way).map(|distance| (distance - half_height).max(0.0))
    };
    let gap = |dir: ae::Vec2| {
        let floor = |out: f32| {
            let from = centre + dir * (half_width + out) + down * (half_height - ABOVE);
            ray(from, down, ABOVE + BELOW, true).map(|distance| ABOVE - distance)
        };
        let steps = || (0..=(SURROUNDINGS_REACH / STEP) as u32).map(|step| step as f32 * STEP);
        let distance = steps().find(|out| floor(*out).is_none())?;
        let far = steps().filter(|out| *out > distance).find_map(|out| Some((out, floor(out)?)));
        Some(Gap { distance, width: far.map(|(out, _)| out - distance), rise: far.map_or(0.0, |(_, rise)| rise) })
    };
    let side = |dir: ae::Vec2| {
        let reach = half_width + SURROUNDINGS_REACH;
        // At the feet a slope is a floor; a steep face stops the body.
        let kerb = raycast_surfaces(walls, centre + down * (half_height - KERB), dir, reach, false)
            .filter(|hit| hit.normal.dot(dir) < -0.7)
            .map(|hit| hit.distance);
        let wall = [0.5, -0.75]
            .into_iter()
            .filter_map(|height| ray(centre + down * half_height * height, dir, reach, false))
            .chain(kerb)
            .min_by(f32::total_cmp)
            .map(|distance| (distance - half_width).max(0.0));
        Side { wall, gap: grounded.then(|| gap(dir)).flatten() }
    };
    Surroundings { right: side(right), left: side(-right), floor: vertical(down, true), ceiling: vertical(-down, false) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A floor with a gap of 100 on the right that ends on a step 20 higher,
    /// and a wall on the left.
    fn room() -> ae::World {
        let v = ae::Vec2::new;
        ae::World::new(
            "surroundings",
            v(2000.0, 1000.0),
            v(0.0, 0.0),
            vec![
                ae::Block::solid("floor", v(0.0, 500.0), v(600.0, 40.0)),
                ae::Block::one_way("step", v(700.0, 480.0), v(400.0, 40.0)),
                ae::Block::solid("wall", v(300.0, 300.0), v(40.0, 200.0)),
                ae::Block::solid("kerb", v(560.0, 490.0), v(20.0, 10.0)),
                ae::Block::solid("roof", v(400.0, 300.0), v(200.0, 40.0)),
            ],
        )
    }

    #[test]
    fn a_body_reads_the_wall_the_gap_and_the_roof_around_it() {
        let half = ae::Vec2::new(10.0, 20.0);
        let seen = look(&room(), ae::Vec2::new(550.0, 480.0), half, ae::Vec2::Y, true);
        assert_eq!((seen.floor, seen.ceiling), (Some(0.0), Some(120.0)));
        assert_eq!(seen.left, Side { wall: Some(200.0), gap: None });
        assert_eq!(seen.right.wall, Some(0.0), "a low box is a wall");
        let gap = seen.right.gap.unwrap();
        assert!((gap.distance - 40.0).abs() <= STEP && (gap.width.unwrap() - 100.0).abs() <= STEP, "{gap:?}");
        assert_eq!(gap.rise, 20.0);
        let falling = look(&room(), ae::Vec2::new(650.0, 480.0), half, ae::Vec2::Y, false);
        assert_eq!((falling.floor, falling.right.gap, falling.left.gap), (None, None, None));
    }

    /// With gravity to the left, the wall at x 340 is the floor, and its
    /// ends are the edges.
    #[test]
    fn the_sides_turn_with_the_gravity() {
        let seen = look(&room(), ae::Vec2::new(360.0, 400.0), ae::Vec2::new(20.0, 10.0), -ae::Vec2::X, true);
        assert_eq!(seen.floor, Some(0.0));
        let walls = [seen.right.wall, seen.left.wall];
        assert!(walls.contains(&Some(90.0)) && walls.contains(&None), "the old floor is a wall: {seen:?}");
    }
}
