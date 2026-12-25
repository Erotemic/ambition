use super::*;

/// The shared teleport rule (player blink and any actor body): full distance
/// over open space, stopped a body-half short of a wall, never embedding.
#[test]
fn blink_target_travels_full_distance_then_clamps_at_a_wall() {
    let half = ae::Vec2::new(12.0, 20.0);
    // Open world (no blocks): blink the full distance to the right.
    let empty = ae::World::new("t", ae::Vec2::new(2000.0, 600.0), ae::Vec2::ZERO, vec![]);
    let from = ae::Vec2::new(0.0, 0.0);
    let open = blink_target(&empty, from, ae::Vec2::new(1.0, 0.0), 150.0, half);
    assert!(
        (open.x - 150.0).abs() < 1e-3,
        "open blink travels full distance: {open:?}"
    );

    // A wall whose left face is at x=100 (Block::solid takes the MIN corner):
    // the body stops a half-width (+margin) short of it, never crossing in.
    let walled = ae::World::new(
        "t",
        ae::Vec2::new(2000.0, 600.0),
        ae::Vec2::ZERO,
        vec![ae::Block::solid(
            "wall",
            ae::Vec2::new(100.0, -300.0),
            ae::Vec2::new(120.0, 600.0),
        )],
    );
    let clamped = blink_target(&walled, from, ae::Vec2::new(1.0, 0.0), 150.0, half);
    assert!(
        clamped.x + half.x <= 100.0 + 1e-3,
        "clamped blink must not cross the wall's left face at x=100: right edge={}",
        clamped.x + half.x
    );
    assert!(
        clamped.x > 0.0,
        "but it should still carry toward the wall: {clamped:?}"
    );
}

/// The centre ray misses a solid that the box would clip at the arrival: the
/// safety net asks the box, and the body stays where it is. The control: a
/// solid just past the box does not stop the move. (Moved here from the
/// native dive's tests when the dive became a module: the rule is this one.)
#[test]
fn blink_target_stays_put_when_the_arrival_box_would_clip_a_corner() {
    // A body lying along a floor at +x: 20 deep on x, 12 on y. It moves 140
    // toward -y, to (100, -40).
    let half = ae::Vec2::new(20.0, 12.0);
    let from = ae::Vec2::new(100.0, 100.0);
    let up = ae::Vec2::new(0.0, -1.0);
    let world = |x: f32| {
        ae::World::new(
            "t",
            ae::Vec2::new(600.0, 600.0),
            ae::Vec2::ZERO,
            vec![ae::Block::solid("corner", ae::Vec2::new(x, -50.0), ae::Vec2::new(16.0, 20.0))],
        )
    };
    // From x = 114: inside the 20 the box reaches, off the centre ray.
    assert_eq!(blink_target(&world(114.0), from, up, 140.0, half), from, "the arrival clips the corner");
    // From x = 122: past the box.
    assert_eq!(blink_target(&world(122.0), from, up, 140.0, half), ae::Vec2::new(100.0, -40.0));
}

/// A body exactly as tall as its corridor blinks along it: touching the floor
/// and the ceiling is not embedding, even when its half extent is rounded a
/// few millionths over its size (the player is 48 tall in `blink_run`'s
/// 48-high corridor, half extent 24.000002, at y 104.00001).
#[test]
fn a_body_that_fills_its_corridor_blinks_along_it() {
    let half = ae::Vec2::new(15.0, 24.000002);
    let corridor = ae::World::new(
        "t",
        ae::Vec2::new(2000.0, 600.0),
        ae::Vec2::ZERO,
        vec![
            ae::Block::solid("ceiling", ae::Vec2::new(0.0, 0.0), ae::Vec2::new(2000.0, 80.0)),
            ae::Block::solid("floor", ae::Vec2::new(0.0, 128.0), ae::Vec2::new(2000.0, 80.0)),
        ],
    );
    // The player's y in `blink_run`: its bottom face rounds one f32 step
    // (1.5e-5) into the floor.
    let from = ae::Vec2::new(100.0, 104.00001);
    let to = blink_target(&corridor, from, ae::Vec2::new(1.0, 0.0), 150.0, half);
    assert!((to.x - 250.0).abs() < 1e-3, "a body filling its corridor did not blink: {from:?} -> {to:?}");
}

/// A solid outline (a block that a portal turned) stops a line teleport and a
/// shift in hitlag as a block does.
#[test]
fn a_solid_outline_stops_a_line_teleport_and_a_frozen_shift() {
    let diamond = ae::SurfaceChain::solid("diamond", vec![
        ae::Vec2::new(200.0, 60.0), ae::Vec2::new(240.0, 100.0), ae::Vec2::new(200.0, 140.0), ae::Vec2::new(160.0, 100.0),
    ]);
    let world = ae::World::new("outline", ae::Vec2::splat(1000.0), ae::Vec2::ZERO, vec![]).with_chains(vec![diamond]);
    let half = ae::Vec2::new(8.0, 12.0);
    let from = ae::Vec2::new(100.0, 100.0);
    for distance in [100.0, 400.0] {
        let to = blink_target(&world, from, ae::Vec2::X, distance, half);
        assert!(to.x < 160.0, "a blink of {distance} px went through, to {to:?}");
        assert!(!ae::solid_lines::in_solid_line(&world, ae::Aabb::new(to, half)), "it ended in the outline, at {to:?}");
    }
    assert_eq!(blink_target(&world, from, -ae::Vec2::X, 50.0, half), ae::Vec2::new(50.0, 100.0), "away from it is free");

    let mut kin = ae::BodyKinematics { pos: ae::Vec2::new(145.0, 100.0), canonical_size: half * 2.0, ..Default::default() };
    ae::movement::shift_frozen_body(&world, &mut kin, ae::Vec2::new(12.0, 0.0));
    assert!(!ae::solid_lines::in_solid_line(&world, kin.aabb()), "the shift left the body in the outline, at {:?}", kin.pos);
}
