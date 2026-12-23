use super::*;
#[allow(unused_imports)]
use crate::test_support::*;
use crate::world::Block;

/// The gravity direction of every probe in this file: down.
const DOWN: Vec2 = Vec2::new(0.0, 1.0);

fn world_with(blocks: Vec<Block>) -> World {
    World::new("ledge", Vec2::new(800.0, 600.0), Vec2::ZERO, blocks)
}

#[test]
fn finds_ledge_when_clinging_to_a_wall_with_open_space_above() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    // Player center to the left of the wall (player's right edge
    // touches the block's left face). wall_normal_x = -1 (wall on
    // the player's right pushes them left).
    let player_pos = Vec2::new(86.0, 110.0);
    let player_size = Vec2::new(28.0, 46.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(contact.is_some(), "expected ledge contact");
    let contact = contact.unwrap();
    assert!(contact.wall_normal_x < 0.0);
    // Anchor hugs the wall edge (block.left = 100) just outboard
    // of the player (player half is 14 → anchor.x ≈ 87).
    assert!(
        (contact.anchor.x - 87.0).abs() < 4.0,
        "anchor.x = {}, expected ~87",
        contact.anchor.x
    );
    // Climb target is on top of the block, slightly inboard from
    // the edge.
    assert!(contact.climb_target.x > 100.0);
    assert!(contact.climb_target.y < contact.anchor.y);
}

#[test]
fn rejects_when_above_is_blocked() {
    let world = world_with(vec![
        Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0)),
        Block::solid("low_ceiling", Vec2::new(60.0, 50.0), Vec2::new(100.0, 50.0)),
    ]);
    let player_pos = Vec2::new(86.0, 110.0);
    let player_size = Vec2::new(28.0, 46.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(
        contact.is_none(),
        "should not return a ledge whose top has another block above"
    );
}

#[test]
fn rejects_when_hang_space_has_wall_in_front_of_ledge() {
    let world = world_with(vec![
        Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0)),
        // A blocking wall occupies the player's hang lane outside the ledge.
        // The climb target on top of the ledge is clear, but snapping to the
        // hang anchor would overlap this wall and let the getup path clip
        // through it.
        Block::solid("front_wall", Vec2::new(70.0, 82.0), Vec2::new(20.0, 96.0)),
    ]);
    let player_pos = Vec2::new(86.0, 110.0);
    let player_size = Vec2::new(28.0, 46.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(
        contact.is_none(),
        "ledge should be rejected when the hang space in front is blocked"
    );
}

#[test]
fn rejects_when_no_wall_present() {
    let world = world_with(vec![]);
    let player_pos = Vec2::new(50.0, 50.0);
    let player_size = Vec2::new(28.0, 46.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(contact.is_none());
}

#[test]
fn rejects_zero_wall_normal() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let contact = probe_ledge_grab_in_frame(Vec2::new(86.0, 110.0), Vec2::new(28.0, 46.0), 0.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(contact.is_none());
}

/// This was the May 2026 mob_lab teleport-loop bug: a ceiling tile near y=0 produced a climb_target
/// above the world, the climb-up snapped the player OOB, and the engine's collision-correction
/// yanked them back, looping.
#[test]
fn rejects_ledge_when_player_would_land_above_world_top() {
    // Ceiling block: top edge at y=1 (world ranges y=0..600).
    // Player half-height is 23, so a body sitting on this ledge
    // would have its top at y = 1 - 46 - 1 = -46 (above world).
    let world = world_with(vec![Block::solid(
        "ceiling",
        Vec2::new(100.0, 1.0),
        Vec2::new(200.0, 80.0),
    )]);
    // Player wall-clinging just below the ceiling block, with
    // their head right under the block's top.
    let player_pos = Vec2::new(86.0, 24.0);
    let player_size = Vec2::new(28.0, 46.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(
        contact.is_none(),
        "ceiling-adjacent ledge must be rejected (climb_target would be OOB)"
    );
}

#[test]
fn finds_ledge_on_left_facing_wall() {
    // Block from x=0 to x=100. Player to the right of the block
    // with `wall_normal_x = +1` (wall on player's left, normal
    // pushes player right).
    let world = world_with(vec![Block::solid(
        "left_wall",
        Vec2::new(0.0, 100.0),
        Vec2::new(100.0, 200.0),
    )]);
    let player_size = Vec2::new(28.0, 46.0);
    let player_pos = Vec2::new(114.0, 110.0); // hugging right edge of block
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, 1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(contact.is_some(), "should find ledge on the right face");
    let contact = contact.unwrap();
    assert!(contact.wall_normal_x > 0.0);
    // Climb target is to the left of the anchor (toward the
    // block's interior on top).
    assert!(contact.climb_target.x < contact.anchor.x);
}

#[test]
fn finds_ledge_when_player_is_slightly_low() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let player_size = Vec2::new(28.0, 46.0);
    // Head is at y=127, so the lip at y=100 is 27px above the
    // head. The previous 12px upward reach rejected this common
    // near-miss; the forgiving reach should still catch it.
    let player_pos = Vec2::new(86.0, 150.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(
        contact.is_some(),
        "ledge slightly above the old chin band should be reachable"
    );
}

#[test]
fn finds_ledge_when_player_is_slightly_off_wall() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let player_size = Vec2::new(28.0, 46.0);
    let player_pos = Vec2::new(78.0, 110.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(
        contact.is_some(),
        "a small horizontal near-miss should still grab the ledge"
    );
}

#[test]
fn forgiving_vertical_grab_is_not_precise_for_boost() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let player_size = Vec2::new(28.0, 46.0);
    let player_pos = Vec2::new(86.0, 150.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL)
        .expect("forgiving ledge probe should still catch the player");
    assert!(
        !classify_ledge_grab_in_frame(player_pos, player_size, contact, DOWN).is_precise(),
        "outer vertical forgiveness should latch but not earn boost precision"
    );
}

#[test]
fn forgiving_horizontal_grab_is_not_precise_for_boost() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let player_size = Vec2::new(28.0, 46.0);
    let player_pos = Vec2::new(78.0, 110.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL)
        .expect("forgiving ledge probe should still catch the player");
    assert!(
        !classify_ledge_grab_in_frame(player_pos, player_size, contact, DOWN).is_precise(),
        "outer horizontal forgiveness should latch but not earn boost precision"
    );
}

#[test]
fn precise_grab_keeps_momentum_boost_reward() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    scratch.kinematics.vel = Vec2::new(240.0, -120.0);
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(latched, "tight-window grab should latch");
    let state = scratch
        .axis()
        .ledge_grab
        .expect("grab state should be active");
    assert!(
        state.grab_quality.is_precise(),
        "old tight window should be precise"
    );
    let tuning = TestTuning::default();
    assert!(
        ledge_boost_for_state(state, &tuning).length_squared() > 0.0,
        "precise grab should keep the momentum-carry reward"
    );
    assert!(
        ledge_boost_weight_for_state(state, &tuning.axis_swept_params()) > 0.0,
        "precise grab should keep the fast-getup reward"
    );
}

#[test]
fn forgiving_grab_latches_but_suppresses_momentum_boost_reward() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 150.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    scratch.kinematics.vel = Vec2::new(240.0, -120.0);
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(latched, "outer-window grab should still latch");
    let state = scratch
        .axis()
        .ledge_grab
        .expect("grab state should be active");
    assert!(
        !state.grab_quality.is_precise(),
        "outer-window grab should be forgiving, not precise"
    );
    let tuning = TestTuning::default();
    assert_eq!(
        ledge_boost_for_state(state, &tuning),
        Vec2::ZERO,
        "forgiving grab should not receive the momentum boost"
    );
    assert_eq!(
        ledge_boost_weight_for_state(state, &tuning.axis_swept_params()),
        0.0,
        "forgiving grab should not receive the fast-getup reward"
    );
}

#[test]
fn forgiving_grab_still_allows_regular_ledge_jump_without_bonus_velocity() {
    let contact = rightward_ledge_contact();
    let mut scratch = make_hanging_player_with_momentum(contact, Vec2::new(240.0, -120.0));
    let hanging = scratch.axis().ledge_grab.expect("hanging state");
    scratch.axis_mut().ledge_grab = Some(LedgeGrabState {
        grab_quality: LedgeGrabQuality::Forgiving,
        ..hanging
    });
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        movement: crate::ActionEdges::EMPTY.with(
            crate::MovementAction::Jump,
            crate::Edge {
                pressed: true,
                held: false,
                released: false,
            },
        ),
        ..InputState::default()
    };

    let consumed = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);

    assert!(consumed);
    assert!(scratch.axis().ledge_grab.is_none());
    let expected_regular_x = into_platform_axis(contact) * tuning.jump_speed * 0.35;
    assert!(
        (scratch.kinematics.vel.x - expected_regular_x).abs() < 0.01,
        "forgiving ledge jump should keep only the regular inboard hop velocity; got vx={} expected {}",
        scratch.kinematics.vel.x,
        expected_regular_x,
    );
    assert!(
        (scratch.kinematics.vel.y + tuning.jump_speed).abs() < 0.01,
        "forgiving ledge jump should not add upward momentum boost; got vy={} expected {}",
        scratch.kinematics.vel.y,
        -tuning.jump_speed,
    );
}

#[test]
fn precise_grab_quality_is_reported_as_an_explicit_state() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let player_size = Vec2::new(28.0, 46.0);
    let precise_pos = Vec2::new(86.0, 110.0);
    let forgiving_pos = Vec2::new(86.0, 150.0);
    let precise_contact = probe_ledge_grab_in_frame(precise_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL)
        .expect("precise ledge probe should catch");
    let forgiving_contact = probe_ledge_grab_in_frame(forgiving_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL)
        .expect("forgiving ledge probe should catch");

    assert_eq!(
        classify_ledge_grab_in_frame(precise_pos, player_size, precise_contact, DOWN),
        LedgeGrabQuality::Precise,
    );
    assert_eq!(
        classify_ledge_grab_in_frame(forgiving_pos, player_size, forgiving_contact, DOWN),
        LedgeGrabQuality::Forgiving,
    );
}

#[test]
fn finds_ledge_on_blink_wall() {
    let world = world_with(vec![Block::blink_wall(
        "blink_ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
        crate::world::BlinkWallTier::Soft,
    )]);
    let contact = probe_ledge_grab_in_frame(Vec2::new(86.0, 110.0), Vec2::new(28.0, 46.0), -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(
        contact.is_some(),
        "blink walls are standable ledge surfaces"
    );
}

#[test]
fn finds_ledge_on_one_way_platform_edge() {
    let world = world_with(vec![Block::one_way(
        "thin_ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 16.0),
    )]);
    let contact = probe_ledge_grab_in_frame(Vec2::new(86.0, 110.0), Vec2::new(28.0, 46.0), -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(contact.is_some(), "one-way platforms can be pulled up onto");
}

#[test]
fn rejects_when_lock_door_blocks_pull_up_space() {
    let world = world_with(vec![
        Block::one_way("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 16.0)),
        Block::solid("lock_door", Vec2::new(104.0, 40.0), Vec2::new(48.0, 80.0)),
    ]);
    let contact = probe_ledge_grab_in_frame(Vec2::new(86.0, 110.0), Vec2::new(28.0, 46.0), -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    assert!(
        contact.is_none(),
        "a solid lock door in the climb target must block the grab"
    );
}

/// Tests that the probe's "find the closest block to the chin band" logic doesn't snag on the lower
/// block and miss the actual ledge above it.
#[test]
fn finds_ledge_at_top_of_stacked_solid_wall() {
    // Two stacked 200×100 solids form a continuous wall from
    // x=[100, 300], y=[100, 300]. The actual ledge is the top
    // of the upper block at y=100.
    let world = world_with(vec![
        Block::solid(
            "wall_lower",
            Vec2::new(100.0, 200.0),
            Vec2::new(200.0, 100.0),
        ),
        Block::solid(
            "wall_upper",
            Vec2::new(100.0, 100.0),
            Vec2::new(200.0, 100.0),
        ),
    ]);
    // Player clinging on the wall's left face (wall_normal_x = -1
    // pushes player left), with head near the upper block's top.
    let player_pos = Vec2::new(86.0, 110.0);
    let player_size = Vec2::new(28.0, 46.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    let contact = contact.expect("stacked-wall ledge must surface a contact");
    assert!(contact.wall_normal_x < 0.0);
    // Anchor should hug the wall edge (block.left = 100) just
    // outboard of the player.
    assert!(
        (contact.anchor.x - 87.0).abs() < 4.0,
        "anchor.x = {}, expected ~87",
        contact.anchor.x
    );
    // Climb target is on top of the UPPER block (y < 100), not
    // wedged between the two stacked blocks at y≈200.
    assert!(
        contact.climb_target.y < 100.0,
        "climb_target.y = {}, expected < 100 (top of upper block)",
        contact.climb_target.y
    );
    assert!(contact.climb_target.x > 100.0);
}

#[test]
fn finds_ledge_at_l_corner_when_clinging_to_upper_block() {
    // Upper block: x=[100, 200], y=[100, 200].
    // Lower block: x=[100, 300], y=[200, 300] (extends further right).
    // The composite shape is an L; clinging the upper block's
    // left face should find its top corner at y=100, not the
    // lower block's top at y=200.
    let world = world_with(vec![
        Block::solid("upper", Vec2::new(100.0, 100.0), Vec2::new(100.0, 100.0)),
        Block::solid("lower", Vec2::new(100.0, 200.0), Vec2::new(200.0, 100.0)),
    ]);
    let player_pos = Vec2::new(86.0, 110.0);
    let player_size = Vec2::new(28.0, 46.0);
    let contact = probe_ledge_grab_in_frame(player_pos, player_size, -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL);
    let contact = contact.expect("L-corner ledge must surface a contact");
    assert!(
        contact.climb_target.y < 100.0,
        "climb_target.y = {}, expected < 100 (top of UPPER block, not lower)",
        contact.climb_target.y
    );
}

use crate::body_clusters::BodyClusterScratch;

fn make_hanging_player(contact: LedgeContact) -> BodyClusterScratch {
    make_hanging_player_with_momentum(contact, Vec2::ZERO)
}

fn make_hanging_player_with_momentum(contact: LedgeContact, momentum: Vec2) -> BodyClusterScratch {
    let mut scratch = scratch_at(Vec2::ZERO);
    scratch.abilities.abilities.ledge_grab = true;
    scratch.abilities.abilities.shield = true;
    scratch.axis_mut().ledge_grab = Some(LedgeGrabState {
        contact,
        elapsed: LEDGE_MIN_CLIMB_DELAY + 0.01,
        climbing: false,
        getup_kind: LedgeGetupKind::Climb,
        climb_elapsed: 0.0,
        momentum_at_grab: momentum,
        grab_quality: LedgeGrabQuality::Precise,
    });
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.on_wall = true;
    scratch
}

fn scratch_at(pos: Vec2) -> BodyClusterScratch {
    BodyClusterScratch::new_with_abilities(pos, crate::AbilitySet::sandbox_all())
}

#[test]
fn ledge_jump_away_launches_player_outward() {
    // Wall on the right of the player (wall_normal_x = -1, pushes left).
    // away_from_platform = left = negative x.
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        movement: crate::ActionEdges::EMPTY.with(
            crate::MovementAction::Jump,
            crate::Edge {
                pressed: true,
                held: false,
                released: false,
            },
        ),
        axes: crate::LocalAxes::new(-1.0, 0.0),
        ..InputState::default()
    };
    let consumed = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    assert!(consumed, "tick should consume the frame");
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "ledge should be released"
    );
    // Player should move left (away from the right-side wall).
    assert!(
        scratch.kinematics.vel.x < -100.0,
        "should have leftward velocity, got {}",
        scratch.kinematics.vel.x
    );
    assert!(
        scratch.kinematics.vel.y < -100.0,
        "should have upward velocity, got {}",
        scratch.kinematics.vel.y
    );
    assert!(!scratch.wall.on_wall, "should not be on wall");
}

#[test]
fn jump_toward_platform_now_hops_up_not_climbs() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        movement: crate::ActionEdges::EMPTY.with(
            crate::MovementAction::Jump,
            crate::Edge {
                pressed: true,
                held: false,
                released: false,
            },
        ),
        axes: crate::LocalAxes::new(1.0, 0.0),
        ..InputState::default()
    };
    let consumed = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    assert!(consumed);
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "ledge should be released by the hop"
    );
    assert!(
        scratch.kinematics.vel.y < -100.0,
        "ledge jump should fling upward, got vy={}",
        scratch.kinematics.vel.y
    );
    // Inboard drift: for a -1 wall_normal, into_x = +1, so vx > 0.
    assert!(
        scratch.kinematics.vel.x > 0.0,
        "ledge jump should drift inboard, got vx={}",
        scratch.kinematics.vel.x
    );
    assert!(!scratch.wall.on_wall);
}

#[test]
fn jump_with_no_horizontal_input_hops_up() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        movement: crate::ActionEdges::EMPTY.with(
            crate::MovementAction::Jump,
            crate::Edge {
                pressed: true,
                held: false,
                released: false,
            },
        ),
        ..InputState::default()
    };
    let consumed = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    assert!(consumed);
    assert!(scratch.axis().ledge_grab.is_none());
    assert!(
        scratch.kinematics.vel.y < -100.0,
        "pure jump should still go up, got vy={}",
        scratch.kinematics.vel.y
    );
}

/// `Up` (without jump) is still the slow climb path. The split
/// must NOT have broken the regular pull-up.
#[test]
fn up_alone_still_starts_a_climb() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        axes: crate::LocalAxes::new(0.0, -1.0), // up
        ..InputState::default()
    };
    let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    let state = scratch
        .axis()
        .ledge_grab
        .expect("climb should leave transitioning state");
    assert!(state.climbing, "Up should start a climb");
    assert_eq!(state.getup_kind, LedgeGetupKind::Climb);
}

/// The climb path is a quadratic Bezier whose control point sits
/// at `(anchor.x, climb_target.y)` — so the player goes UP the
/// wall first and ACROSS onto the platform second. At t=0.5 the
/// player's position should be much closer to the bend (above
/// the anchor on the wall) than to the midpoint of a straight
/// line between anchor and climb_target. This is the curved-feel
#[test]
fn climb_path_curves_up_before_going_over() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mid_curved = climb_position(contact, 0.5);
    let mid_straight = (contact.anchor + contact.climb_target) * 0.5;
    // The curved midpoint should be closer to `(anchor.x, target.y)`
    // — the control point — than the straight-line midpoint is.
    let control = Vec2::new(contact.anchor.x, contact.climb_target.y);
    let curved_to_ctrl = (mid_curved - control).length();
    let straight_to_ctrl = (mid_straight - control).length();
    assert!(
        curved_to_ctrl < straight_to_ctrl,
        "curved midpoint should bias toward the bend; got {:.2} vs straight {:.2}",
        curved_to_ctrl,
        straight_to_ctrl,
    );
}

/// Falling fast past a ledge should auto-snap to it, even with
/// no stick input — the Smash recovery snap. Without this you
/// have to hold a stick INTO the wall to grab; in practice
/// players want a near-miss snap.
#[test]
fn falling_player_auto_snaps_to_nearby_ledge() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.kinematics.vel = Vec2::new(0.0, 150.0); // falling fast, no horizontal input
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(latched, "fast-falling near a ledge should auto-snap");
    assert!(scratch.axis().ledge_grab.is_some());
}

#[test]
fn a_ledge_snap_cannot_put_the_body_through_an_open_portal() {
    use crate::frame::thread::{MotionAdmission, PieceBudget, PortalLink};
    use crate::frame::{MapConvention, PortalAperture, PortalFrame};
    use crate::movement::MotionModel;

    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let entry = PortalAperture {
        frame: PortalFrame::fixed(Vec2::new(100.0, 125.0), Vec2::NEG_X),
        half_length: 38.0,
    };
    let exit = PortalAperture {
        frame: PortalFrame::fixed(Vec2::new(400.0, 125.0), Vec2::X),
        half_length: 38.0,
    };
    let links = PortalLink::both_ways(0, (entry, exit), crate::frame::MapConvention::Reflection);
    for aperture in [Some(links.as_slice()), None] {
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = Vec2::Y * 150.0;
        let (model, mut clusters) = scratch.parts();
        let MotionModel::AxisSwept(axis) = model else { unreachable!() };
        let mut events = crate::movement::FrameEvents::default();
        let latched = try_start_ledge_grab_clusters_in_frame(
            &world, &mut clusters, &mut axis.state, InputState::default(),
            crate::MotionFrame::from_direction(Vec2::Y, 0.0), &axis.params, &mut events,
            aperture.map(|links| MotionAdmission { span: Default::default(),
                links, first: None, budget: PieceBudget::COMPOSED }), None,
        );
        assert_eq!(latched, aperture.is_none());
    }
}

/// A loitering player (slow descent, no stick input) should NOT
/// auto-snap — only an active recovery does. Keeps the snap
/// from feeling like sticky-wall.
#[test]
fn drifting_player_does_not_auto_snap() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.kinematics.vel = Vec2::new(0.0, 20.0); // gentle drift, well below FALL_SNAP_MIN_VY
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(!latched, "slow drift must not auto-snap");
}

#[test]
fn light_horizontal_intent_can_request_a_ledge_grab() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    let mut events = crate::movement::FrameEvents::default();
    let latched = try_start_ledge_grab_scratch(
        &world,
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(0.30, 0.0),
            ..InputState::default()
        },
        &mut events,
    );
    assert!(
        latched,
        "sub-0.4 horizontal intent should still request a ledge probe"
    );
}

/// Holding shield while hanging on a ledge triggers a Smash-Bros
/// style roll: the getup_kind switches to Roll, the player starts
/// climbing (interpolating along the roll trajectory), and
/// `ledge_invuln_timer` is set so the player is invulnerable for
/// the duration of the roll.
#[test]
fn shield_held_starts_a_ledge_roll() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        shield_held: true,
        ..InputState::default()
    };
    let consumed = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    assert!(consumed);
    let state = scratch
        .axis()
        .ledge_grab
        .expect("roll should leave a transitioning state");
    assert!(state.climbing, "roll must enter the climbing state");
    assert_eq!(state.getup_kind, LedgeGetupKind::Roll);
    assert!(
        scratch.axis().ledge_invuln_timer > 0.0,
        "ledge roll must arm the ledge's own intangibility timer",
    );
}

/// Shield wins over climb when both inputs are present (e.g. Up
/// + Shield). Matches Smash where shield-from-ledge is the
/// universal roll cue regardless of stick direction.
#[test]
fn shield_overrides_climb_when_both_inputs_are_held() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        shield_held: true,
        axes: crate::LocalAxes::new(0.0, -1.0), // up — would otherwise climb
        ..InputState::default()
    };
    let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    let state = scratch.axis().ledge_grab.expect("active transition");
    assert_eq!(state.getup_kind, LedgeGetupKind::Roll);
}

/// At the end of the roll the player lands FURTHER inboard than a
/// climb would, by ``LEDGE_ROLL_OVERSHOOT`` along the into-platform
/// axis. That overshoot is what makes the roll feel like a real
/// commitment past the ledge edge instead of a snappier climb.
#[test]
fn ledge_roll_lands_further_inboard_than_climb() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    // Start the roll.
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState {
            shield_held: true,
            ..InputState::default()
        },
        0.001,
        tuning,
        &mut events,
    );
    // Run the full roll duration in one big tick to land.
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState::default(),
        LEDGE_ROLL_TIME + 0.05,
        tuning,
        &mut events,
    );
    // After the roll finishes, the player should be at the roll
    // landing position which is past climb_target along the
    // into-platform axis. For a -1 wall normal that's +x.
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "roll should have finished"
    );
    assert!(
        scratch.ground.on_ground,
        "roll lands the player on the platform"
    );
    let expected = roll_target(contact);
    assert!(
        (scratch.kinematics.pos.x - expected.x).abs() < 0.5,
        "expected roll landing x ≈ {}, got {}",
        expected.x,
        scratch.kinematics.pos.x,
    );
    assert!(
        (expected.x - contact.climb_target.x).abs() >= LEDGE_ROLL_OVERSHOOT - 0.01,
        "roll target must overshoot the climb target by ~{}px",
        LEDGE_ROLL_OVERSHOOT,
    );
}

/// The roll path should arc up onto the platform before sweeping
/// across it. A midpoint on the trajectory must sit above the
/// straight-line diagonal between start and end, otherwise the
/// roll still reads as a diagonal slide.
#[test]
fn ledge_roll_uses_a_curved_arc_not_a_diagonal() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mid = roll_position(contact, 0.5);
    let target = roll_target(contact);
    let diagonal_mid = contact.anchor + (target - contact.anchor) * 0.5;

    assert!(
        mid.y < diagonal_mid.y - 4.0,
        "roll midpoint should ride higher onto the platform than a diagonal lerp: mid_y={} diagonal_mid_y={}",
        mid.y,
        diagonal_mid.y,
    );
    assert!(
        mid.x > contact.anchor.x + 2.0,
        "roll midpoint should already be committing inboard rather than staying glued to the ledge wall"
    );
}

/// Smash-Bros regrab guard: after the player voluntarily drops
/// from a ledge, `try_start_ledge_grab` must not re-snap the same
/// lip while the cooldown is still ticking. Without this the
/// auto-snap-on-fall path fires the moment gravity pushes
/// `vel.y` past `FALL_SNAP_MIN_VY` — roughly two frames after
/// release, while the player is still inside the chin-band.
#[test]
fn voluntary_drop_arms_a_regrab_cooldown() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let mut scratch = make_hanging_player(contact);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        axes: crate::LocalAxes::new(0.0, 1.0), // down
        ..InputState::default()
    };
    let consumed = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    assert!(consumed);
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "drop should release the ledge"
    );
    assert!(
        scratch.ledge.release_cooldown >= LEDGE_REGRAB_COOLDOWN - 0.001,
        "drop should arm the regrab cooldown, got {}",
        scratch.ledge.release_cooldown,
    );
}

/// While the regrab cooldown is live, `try_start_ledge_grab` must return false even if the player
/// is falling fast past the same ledge.
#[test]
fn regrab_cooldown_blocks_auto_snap_on_fall() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    // Player is falling fast — would normally trigger the
    // Smash-style auto-snap path.
    scratch.kinematics.vel = Vec2::new(0.0, 200.0);
    scratch.ledge.release_cooldown = LEDGE_REGRAB_COOLDOWN;
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(
        !latched,
        "regrab cooldown should block the auto-snap-on-fall path"
    );
    assert!(scratch.axis().ledge_grab.is_none());
}

/// After the cooldown expires the player can grab again normally.
/// Guards against the cooldown being permanent / never decaying.
#[test]
fn regrab_cooldown_expires_and_allows_fresh_grab() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.kinematics.vel = Vec2::new(0.0, 200.0);
    // Cooldown has already expired (e.g. simulation_timers ticked
    // it down past zero between frames). Auto-snap should be free
    // to fire again.
    scratch.ledge.release_cooldown = 0.0;
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(
        latched,
        "with cooldown cleared, the same fall trajectory should re-grab"
    );
}

/// Both the outward ledge-release-jump and the vertical ledge-jump
/// also arm the cooldown — any voluntary release should prevent
/// instant regrab.
#[test]
fn ledge_jump_options_also_arm_regrab_cooldown() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    // Outward release (jump + away).
    {
        let mut scratch = make_hanging_player(contact);
        let mut events = crate::movement::FrameEvents::default();
        let tuning = TestTuning::default();
        let input = InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: true,
                    held: false,
                    released: false,
                },
            ),
            axes: crate::LocalAxes::new(-1.0, 0.0),
            ..InputState::default()
        };
        let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
        assert!(scratch.axis().ledge_grab.is_none());
        assert!(
            scratch.ledge.release_cooldown >= LEDGE_REGRAB_COOLDOWN - 0.001,
            "ledge release should arm cooldown",
        );
    }
    // Vertical hop (jump alone).
    {
        let mut scratch = make_hanging_player(contact);
        let mut events = crate::movement::FrameEvents::default();
        let tuning = TestTuning::default();
        let input = InputState {
            movement: crate::ActionEdges::EMPTY.with(
                crate::MovementAction::Jump,
                crate::Edge {
                    pressed: true,
                    held: false,
                    released: false,
                },
            ),
            ..InputState::default()
        };
        let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
        assert!(scratch.axis().ledge_grab.is_none());
        assert!(
            scratch.ledge.release_cooldown >= LEDGE_REGRAB_COOLDOWN - 0.001,
            "ledge jump should arm cooldown",
        );
    }
}

/// Grabbing a ledge grants brief intangibility via
/// ``AxisManeuverState::ledge_invuln_timer`` so an edge-guarding hit can't
/// punish the moment of contact.
#[test]
fn ledge_grab_arms_intangibility_window() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(latched, "expected ledge grab to latch");
    assert!(
        scratch.axis().ledge_invuln_timer >= LEDGE_GRAB_INVULN_TIME - 0.001,
        "grab should arm at least {}s of invuln, got {}",
        LEDGE_GRAB_INVULN_TIME,
        scratch.axis().ledge_invuln_timer,
    );
}

/// A LEDGE YOU JUST LEFT IS WORTH LESS THAN ONE YOU FELL BACK TO.
///
/// the ledge-camping rule, and both ends of it are the assertion: a fresh
/// body earns the FULL window (the test above), and one that let go a moment ago
/// earns near the floor. Asserting only the second would also pass if grabbing
/// had stopped granting anything at all.
///
/// the mechanism is AIRTIME, not a regrab counter — a counter would punish a
/// fighter who was knocked away and recovered exactly as hard as one stalling on
/// the edge, and only the second is the behaviour anybody wants to discourage.
#[test]
fn a_regrab_earns_less_intangibility_than_a_recovery() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let earned = |time_off_ledge: f32| {
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
        scratch.axis_mut().time_off_ledge = time_off_ledge;
        scratch.wall.wall_normal_x = -1.0;
        let mut events = crate::movement::FrameEvents::default();
        assert!(
            try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events),
            "expected ledge grab to latch, so this measured nothing"
        );
        // and the clock is SPENT by the grab: the next one starts from zero.
        assert_eq!(scratch.axis().time_off_ledge, 0.0);
        scratch.axis().ledge_invuln_timer
    };

    let recovered = earned(crate::ledge_grab::LEDGE_INVULN_FULL_AIRTIME);
    let stalled = earned(0.0);
    assert!(
        (recovered - LEDGE_GRAB_INVULN_TIME).abs() < 0.001,
        "a full recovery earned {recovered}s, not the whole window"
    );
    assert!(
        (stalled - crate::ledge_grab::LEDGE_INVULN_MIN_TIME).abs() < 0.001,
        "an instant regrab earned {stalled}s, not the floor"
    );
    assert!(
        stalled < recovered,
        "the edge is a free reset you can hold forever"
    );
}

// ---- Momentum-carry boost tests ----
//
// Invariants under test:
// 1. The boost is captured at grab time and rides the LedgeGrabState.
// 2. Eligible getup options (climb, roll, attack, ledge_jump) get
//    the boost folded into their exit velocity.
// 3. The DROP and outward LEDGE-RELEASE options DO NOT get the
//    boost — those are deliberate disengage actions.
// 4. The boost decays linearly across the configured window and
//    fires zero once the window has elapsed.
// 5. Setting `LedgeMomentumTuning::OFF` (or window=0.0) fully
//    disables the mechanic — restores the original "vel zeroed
//    on grab" feel.
// 6. Only INTO-platform horizontal and UPWARD vertical momentum
//    is counted; reverse / downward components are discarded.

fn into_platform_for(contact: LedgeContact) -> f32 {
    // Helper so tests don't have to memoize the sign convention.
    into_platform_axis(contact)
}

fn rightward_ledge_contact() -> LedgeContact {
    // Wall on player's RIGHT (wall_normal_x = -1). Platform is to
    // the right of the player, so into_platform_axis = +1.
    LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    }
}

#[test]
fn try_start_ledge_grab_captures_incoming_velocity() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    // Player arriving at the ledge with rightward + upward momentum
    // (i.e. running up against the wall during a jump).
    scratch.kinematics.vel = Vec2::new(180.0, -240.0);
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(latched);
    // After grab, vel is zeroed for the hang animation...
    assert_eq!(scratch.kinematics.vel, Vec2::ZERO);
    // ...but the state retains the pre-grab velocity for the
    // boost path.
    let state = scratch.axis().ledge_grab.unwrap();
    assert!(
        (state.momentum_at_grab - Vec2::new(180.0, -240.0)).length() < 0.01,
        "momentum_at_grab should mirror pre-grab vel, got {:?}",
        state.momentum_at_grab,
    );
}

#[test]
fn ledge_boost_decays_linearly_across_window() {
    let tuning = TestTuning::default();
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(200.0 * into_platform_for(contact), 0.0);
    // t=0: full boost.
    let early = ledge_boost(momentum, contact, 0.0, &tuning);
    // t=window/2: roughly half.
    let mid = ledge_boost(
        momentum,
        contact,
        tuning.ledge_momentum.window * 0.5,
        &tuning,
    );
    // t=window: zero (or right at zero per the linear weight).
    let late = ledge_boost(momentum, contact, tuning.ledge_momentum.window, &tuning);
    // t>window: zero.
    let past = ledge_boost(
        momentum,
        contact,
        tuning.ledge_momentum.window * 2.0,
        &tuning,
    );
    assert!(
        early.x.abs() > mid.x.abs(),
        "early > mid: {} > {}",
        early.x,
        mid.x
    );
    assert!(
        mid.x.abs() > late.x.abs(),
        "mid > late: {} > {}",
        mid.x,
        late.x
    );
    assert!(late.x.abs() < 0.01, "late ≈ 0, got {}", late.x);
    assert_eq!(past, Vec2::ZERO);
}

#[test]
fn ledge_boost_off_disables_mechanic() {
    let mut tuning = TestTuning::default();
    tuning.ledge_momentum = crate::movement::LedgeMomentumTuning::OFF;
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(300.0 * into_platform_for(contact), -300.0);
    let boost = ledge_boost(momentum, contact, 0.0, &tuning);
    assert_eq!(boost, Vec2::ZERO, "OFF tuning must produce zero boost");
}

#[test]
fn ledge_boost_ignores_reverse_horizontal_momentum() {
    let tuning = TestTuning::default();
    let contact = rightward_ledge_contact();
    // Momentum AWAY from the platform — into_platform is +1 here,
    // so a leftward (negative) vel doesn't earn a boost.
    let momentum = Vec2::new(-200.0, -200.0);
    let boost = ledge_boost(momentum, contact, 0.0, &tuning);
    assert_eq!(boost.x, 0.0, "reverse momentum should produce zero x boost");
    // Upward momentum is still rewarded though.
    assert!(
        boost.y < 0.0,
        "upward momentum should still produce a y boost"
    );
}

#[test]
fn ledge_boost_ignores_downward_vertical_momentum() {
    let tuning = TestTuning::default();
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(200.0 * into_platform_for(contact), 300.0); // falling
    let boost = ledge_boost(momentum, contact, 0.0, &tuning);
    assert_eq!(
        boost.y, 0.0,
        "downward (falling) y momentum should not boost"
    );
    // Forward horizontal momentum still counts.
    assert!(boost.x.abs() > 0.0);
}

#[test]
fn ledge_boost_clamps_at_caps() {
    let tuning = TestTuning::default();
    let contact = rightward_ledge_contact();
    // Extreme incoming momentum (e.g. dash + air jump combo).
    let momentum = Vec2::new(2_000.0 * into_platform_for(contact), -2_000.0);
    let boost = ledge_boost(momentum, contact, 0.0, &tuning);
    assert!(
        boost.x.abs() <= tuning.ledge_momentum.x_cap + 0.01,
        "x boost should clamp to x_cap"
    );
    assert!(
        boost.y.abs() <= tuning.ledge_momentum.y_cap + 0.01,
        "y boost should clamp to y_cap"
    );
}

#[test]
fn ledge_jump_with_quick_action_carries_momentum() {
    let contact = rightward_ledge_contact();
    // Player came in with strong rightward (into-platform) momentum
    // before grabbing.
    let momentum = Vec2::new(220.0, -100.0);
    let mut scratch = make_hanging_player_with_momentum(contact, momentum);
    let baseline_player = make_hanging_player_with_momentum(contact, Vec2::ZERO);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        movement: crate::ActionEdges::EMPTY.with(
            crate::MovementAction::Jump,
            crate::Edge {
                pressed: true,
                held: false,
                released: false,
            },
        ),
        ..InputState::default()
    };
    let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    // Replay the same input on the zero-momentum baseline so we
    // can compare "with boost" vs "without boost" exit velocities.
    let mut baseline = baseline_player;
    let mut baseline_events = crate::movement::FrameEvents::default();
    let _ =
        tick_active_ledge_grab_scratch(&mut baseline, input, 0.016, tuning, &mut baseline_events);
    // The boosted exit velocity should be larger in magnitude
    // along the carried axes than the unboosted one.
    assert!(
        scratch.kinematics.vel.x.abs() > baseline.kinematics.vel.x.abs(),
        "expected boosted ledge-jump to exceed baseline x: {} vs {}",
        scratch.kinematics.vel.x,
        baseline.kinematics.vel.x,
    );
    assert!(
        scratch.kinematics.vel.y < baseline.kinematics.vel.y,
        "expected boosted ledge-jump to exceed baseline upward (more negative): {} vs {}",
        scratch.kinematics.vel.y,
        baseline.kinematics.vel.y,
    );
}

#[test]
fn drop_does_not_apply_boost() {
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(220.0, -120.0);
    let mut scratch = make_hanging_player_with_momentum(contact, momentum);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    let input = InputState {
        axes: crate::LocalAxes::new(0.0, 1.0), // down
        ..InputState::default()
    };
    let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    assert!(scratch.axis().ledge_grab.is_none());
    // After a drop the player has no claimed launch velocity —
    // the existing behavior is that vel is whatever it was when
    // the ledge released, and for `want_drop` we leave it
    // untouched (vel was ZERO from the hang). Importantly, we
    // do NOT add any boost.
    assert_eq!(
        scratch.kinematics.vel,
        Vec2::ZERO,
        "drop must not pick up momentum boost"
    );
}

#[test]
fn outward_ledge_release_does_not_apply_boost() {
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(220.0, -120.0);
    let mut scratch = make_hanging_player_with_momentum(contact, momentum);
    let baseline_player = make_hanging_player_with_momentum(contact, Vec2::ZERO);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    // jump + AWAY from platform. away_from_platform here is -1
    // (left) since wall_normal_x is -1.
    let away = away_from_platform_axis(contact);
    let input = InputState {
        movement: crate::ActionEdges::EMPTY.with(
            crate::MovementAction::Jump,
            crate::Edge {
                pressed: true,
                held: false,
                released: false,
            },
        ),
        axes: crate::LocalAxes::new(away, 0.0),
        ..InputState::default()
    };
    let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
    // Replay with zero momentum to confirm both produce the SAME
    // exit vel (i.e. no boost applied).
    let mut baseline = baseline_player;
    let mut baseline_events = crate::movement::FrameEvents::default();
    let _ =
        tick_active_ledge_grab_scratch(&mut baseline, input, 0.016, tuning, &mut baseline_events);
    assert!(
        (scratch.kinematics.vel - baseline.kinematics.vel).length() < 0.5,
        "outward release must produce identical vel with and without momentum, \
         got boosted={:?} baseline={:?}",
        scratch.kinematics.vel,
        baseline.kinematics.vel,
    );
}

#[test]
fn climb_finish_carries_momentum_when_grabbed_with_speed() {
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(220.0, -120.0);
    let mut scratch = make_hanging_player_with_momentum(contact, momentum);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    // Start the climb (Up).
    let input = InputState {
        axes: crate::LocalAxes::new(0.0, -1.0),
        ..InputState::default()
    };
    let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.001, tuning, &mut events);
    // Run the full climb in one big tick.
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState::default(),
        LEDGE_CLIMB_TIME + 0.05,
        tuning,
        &mut events,
    );
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "climb should have finished"
    );
    // Carried x velocity into platform. The forward-into is +x
    // here (right-side wall_normal, into = +1).
    assert!(
        scratch.kinematics.vel.x > 0.0,
        "expected positive x exit velocity from carry, got {}",
        scratch.kinematics.vel.x,
    );
}

/// Climb / roll / attack finish must zero the Y component of the boost; ledge-jump (a vertical hop)
/// still keeps both.
#[test]
fn climb_finish_does_not_carry_vertical_boost() {
    let contact = rightward_ledge_contact();
    // Strong upward incoming momentum (e.g. recovery via double-jump).
    let momentum = Vec2::new(220.0, -500.0);
    let mut scratch = make_hanging_player_with_momentum(contact, momentum);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    // Start + complete the climb in two big ticks.
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(0.0, -1.0),
            ..InputState::default()
        },
        0.001,
        tuning,
        &mut events,
    );
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState::default(),
        LEDGE_CLIMB_TIME + 0.05,
        tuning,
        &mut events,
    );
    assert!(scratch.axis().ledge_grab.is_none());
    assert!(
        scratch.kinematics.vel.x > 0.0,
        "horizontal carry should still apply, got vx={}",
        scratch.kinematics.vel.x,
    );
    assert_eq!(
        scratch.kinematics.vel.y, 0.0,
        "climb-finish must NOT launch the player upward off the platform; got vy={}",
        scratch.kinematics.vel.y,
    );
}

/// The boost mechanic now ALSO shortens the getup transition
/// when momentum was carried. Without this, a 0.24-s climb of
/// dead-zero velocity feels sluggish — the post-transition kick
/// can't compensate. Tests that a fresh-momentum getup completes
/// in noticeably less time than a baseline getup with the
/// speedup disabled.
#[test]
fn getup_transition_completes_faster_with_momentum_carry() {
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(220.0, -120.0);
    let mut boosted = make_hanging_player_with_momentum(contact, momentum);
    let mut baseline = make_hanging_player_with_momentum(contact, momentum);
    let tuning = TestTuning::default();
    // Disable just the speedup on the baseline so the comparison
    // isolates THIS knob.
    let mut baseline_tuning = tuning;
    baseline_tuning.ledge_momentum.getup_speedup_gain = 0.0;
    let input = InputState {
        axes: crate::LocalAxes::new(0.0, -1.0),
        ..InputState::default()
    };
    // Start both climbs.
    let mut events = crate::movement::FrameEvents::default();
    let _ = tick_active_ledge_grab_scratch(&mut boosted, input, 0.001, tuning, &mut events);
    let _ =
        tick_active_ledge_grab_scratch(&mut baseline, input, 0.001, baseline_tuning, &mut events);
    // Step both forward by exactly the BASELINE climb time. The
    // baseline should be ~done; the boosted player should be
    // OFF the ledge already (we're past their shortened duration).
    let _ = tick_active_ledge_grab_scratch(
        &mut boosted,
        InputState::default(),
        LEDGE_CLIMB_TIME * 0.6,
        tuning,
        &mut events,
    );
    let _ = tick_active_ledge_grab_scratch(
        &mut baseline,
        InputState::default(),
        LEDGE_CLIMB_TIME * 0.6,
        baseline_tuning,
        &mut events,
    );
    assert!(
        boosted.axis().ledge_grab.is_none(),
        "boosted climb should have completed by 60% of base duration"
    );
    assert!(
        baseline.axis().ledge_grab.is_some(),
        "baseline climb should still be in progress at 60% of base duration"
    );
}

#[test]
fn grab_prefers_pre_wall_vel_when_fresh() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    // Simulate "wall-cling killed our approach velocity": current
    // vel.x is zero (collision zeroed it), but pre_wall_vel
    // still has the approach momentum from a frame ago.
    scratch.kinematics.vel = Vec2::new(0.0, 50.0);
    scratch.axis_mut().pre_wall_vel = Vec2::new(260.0, -180.0);
    scratch.axis_mut().pre_wall_vel_age = 0.05; // fresh
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(latched);
    let state = scratch.axis().ledge_grab.unwrap();
    assert!(
        (state.momentum_at_grab - Vec2::new(260.0, -180.0)).length() < 0.01,
        "grab should snapshot the pre-wall vel, got {:?}",
        state.momentum_at_grab,
    );
}

/// Once `pre_wall_vel_age` exceeds the freshness threshold, the
/// grab falls back to `scratch.kinematics.vel` so a player who clung the
/// wall for ages can't claim a fossil approach.
#[test]
fn grab_falls_back_to_current_vel_when_pre_wall_stale() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.kinematics.vel = Vec2::new(0.0, 50.0);
    scratch.axis_mut().pre_wall_vel = Vec2::new(260.0, -180.0);
    scratch.axis_mut().pre_wall_vel_age = LEDGE_REGRAB_COOLDOWN * 4.0; // very stale
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    let mut events = crate::movement::FrameEvents::default();
    let latched =
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
    assert!(latched);
    let state = scratch.axis().ledge_grab.unwrap();
    // Should fall back to current vel, NOT the stale pre_wall.
    assert!(
        (state.momentum_at_grab - Vec2::new(0.0, 50.0)).length() < 0.01,
        "stale pre_wall must be discarded; got {:?}",
        state.momentum_at_grab,
    );
}

#[test]
fn boost_decays_to_zero_outside_window() {
    // If the player lingers on the ledge past the boost window
    // and THEN climbs, the carry should be zero. Verifies the
    // window gate uses the grab-to-action time, not zero.
    let contact = rightward_ledge_contact();
    let momentum = Vec2::new(220.0, -120.0);
    let mut scratch = make_hanging_player_with_momentum(contact, momentum);
    let mut events = crate::movement::FrameEvents::default();
    let tuning = TestTuning::default();
    // Sit on the ledge for longer than the boost window with no
    // input (so we don't auto-climb).
    let dt = tuning.ledge_momentum.window + 0.05;
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState::default(),
        dt,
        tuning,
        &mut events,
    );
    // Now climb.
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState {
            axes: crate::LocalAxes::new(0.0, -1.0),
            ..InputState::default()
        },
        0.001,
        tuning,
        &mut events,
    );
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState::default(),
        LEDGE_CLIMB_TIME + 0.05,
        tuning,
        &mut events,
    );
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "climb should have finished"
    );
    assert_eq!(
        scratch.kinematics.vel,
        Vec2::ZERO,
        "post-window climb should NOT carry momentum, got {:?}",
        scratch.kinematics.vel,
    );
}

/// A block that MOVES: a moving platform composites into the collision world as
/// exactly this — an ordinary solid whose `velocity` is its displacement this
/// frame. Deliberately `Solid` rather than the `BlinkWall` a platform actually
/// gets, so the wall test below cannot pass by accident of block KIND: the
/// carrier is excluded from it by identity or not at all.
fn moving_solid(name: &str, min: Vec2, size: Vec2, velocity: Vec2) -> Block {
    let mut block = Block::solid(name, min, size);
    block.velocity = velocity;
    block
}

/// The contact `probe_ledge_grab_in_frame` produces for a body hanging on the
/// left lip of `block` under down gravity — built from the probe's own formulas
/// so the test cannot drift from the matcher independently of the probe.
fn hang_on_left_lip(block: Aabb, body_size: Vec2) -> LedgeContact {
    let half = body_size * 0.5;
    LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(block.left() - (half.x - 1.0), block.top() + half.y - 4.0),
        climb_target: Vec2::new(block.left() + (half.x + 4.0), block.top() - half.y - 1.0),
    }
}

/// A ledge hang is carried by the carrying solid's own `Block::velocity`, and
/// by nothing else. The rule that replaced a player-only `&[MovingPlatformState]`
/// scan (K4): the hang rides for the same reason a grounded body rides, so
/// static geometry is the `velocity == ZERO` degenerate case rather than a
/// separate road, and the solid doing the carrying is the one solid that cannot
/// be the wall the carry knocks the body into.
#[test]
fn a_ledge_hang_is_carried_by_the_solid_it_is_latched_to() {
    let body_size = Vec2::new(28.0, 46.0);
    let ledge = Aabb::new(Vec2::new(300.0, 200.0), Vec2::new(40.0, 10.0));
    let ledge_min = ledge.center() - ledge.half_size();
    let ledge_size = ledge.half_size() * 2.0;
    let contact = hang_on_left_lip(ledge, body_size);
    let body = Aabb::new(contact.anchor, body_size * 0.5);
    let down = Vec2::new(0.0, 1.0);
    // Travels LEFT, away from the platform it belongs to, so the wall below can
    // sit in open space rather than inside the carrier.
    let travel = Vec2::new(-3.0, 0.0);

    // The block the hang is on is moving → the hang rides it by that velocity.
    let world = world_with(vec![moving_solid("lift", ledge_min, ledge_size, travel)]);
    assert_eq!(
        ledge_carry_for_frame(&world, contact, body, body_size, down),
        LedgeCarry::Carry(travel),
        "a hang latched to a moving solid rides it by that solid's own velocity"
    );

    // The SAME geometry standing still carries nothing — the ride is a property
    // of the surface MOVING, not of the surface existing.
    let still = world_with(vec![moving_solid(
        "lift",
        ledge_min,
        ledge_size,
        Vec2::ZERO,
    )]);
    assert_eq!(
        ledge_carry_for_frame(&still, contact, body, body_size, down),
        LedgeCarry::Stay,
        "static geometry carries nothing"
    );

    // Carried into a DIFFERENT solid, the hang breaks rather than the body being
    // shoved through it (#126). The wall sits just past where the carry would put
    // the body's right edge, so it is only reachable after the carry is applied —
    // and the carrier itself is `Solid`, so this only passes if the carrier is
    // excluded from the wall test by IDENTITY.
    let wall_right = body.left() + travel.x + 1.0;
    let wall = Block::solid(
        "wall",
        Vec2::new(wall_right - 20.0, 0.0),
        Vec2::new(20.0, 600.0),
    );
    let blocked = world_with(vec![
        moving_solid("lift", ledge_min, ledge_size, travel),
        wall,
    ]);
    assert_eq!(
        ledge_carry_for_frame(&blocked, contact, body, body_size, down),
        LedgeCarry::KnockOff,
        "a carry into another solid knocks the hang off instead of pushing through it"
    );
}

/// ⭐ A LEDGE GRAB IS NOT A DODGE ROLL, and the published facts have to say so.
///
/// The two shared `dodge_roll_timer` on the argument that "that field already
/// gates damage". They do grant the same TERM — and joining them at the field
/// rather than at [`crate::BodyMotionFacts::evading`] meant nothing downstream
/// could tell a body hanging on an edge from one mid-evade: the blink could not
/// colour them apart, a `spot_dodging` flag left over from an earlier evade drew
/// a ledge grab as a spot dodge, and neither window could be tuned without the
/// other.
///
/// Both halves are pinned here, because either alone is the bug: the grab is
/// still untouchable, and it is untouchable for its OWN reason.
#[test]
fn a_ledge_grab_is_intangible_without_reading_as_a_dodge_roll() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    // Pre-poisoned: a stale spot-dodge flag from an earlier evade. While the two
    // shared a timer this alone drew the grab as a spot dodge.
    scratch.axis_mut().spot_dodging = true;
    let mut events = crate::movement::FrameEvents::default();
    assert!(try_start_ledge_grab_scratch(
        &world,
        &mut scratch,
        InputState::default(),
        &mut events
    ));

    // ⭐ THE CATCH IS EXPOSED FIRST — `LEDGE_GRAB_VULNERABLE_TIME`, the sliver
    // that makes contesting a ledge possible at all. The window below is ARMED
    // here, it simply has not started.
    let caught = crate::BodyMotionFacts::from_model(&scratch.model, &scratch.effects);
    assert!(
        !caught.ledge_intangible,
        "the ledge was untouchable on the very frame it was caught — nothing can \
         contest an edge that is safe on contact"
    );
    assert!(
        scratch.axis().ledge_invuln_timer > 0.0,
        "the grab armed no ledge intangibility to start"
    );

    // ...and once the exposure passes, the window is the grab's own.
    scratch.axis_mut().ledge_vulnerable_timer = 0.0;
    let facts = crate::BodyMotionFacts::from_model(&scratch.model, &scratch.effects);
    assert!(
        facts.ledge_intangible,
        "the grab armed no ledge intangibility"
    );
    assert!(
        facts.evading(),
        "a body inside its ledge window is not answering the damage rule's one \
         question, so an edge-guarding hit punishes the moment of contact"
    );
    assert!(
        !facts.dodge_rolling && !facts.spot_dodging,
        "a ledge grab still reads as a dodge roll, so nothing downstream can \
         tell the two apart"
    );
}

/// ⭐ THE TAIL OF A LEDGE ATTACK IS EXPOSED, and that exposure is the mechanic.
///
/// A ledge option with no punish is not a read. The intangibility covers the
/// swing and ends while the body is still rising, so a defender who guessed the
/// attack has something to hit. It covered the WHOLE attack once — not by
/// decision, but because the maneuver borrowed the dodge roll's timer and
/// inherited its duration with it.
#[test]
fn a_ledge_getup_attack_stops_being_intangible_before_it_ends() {
    assert!(
        super::LEDGE_GETUP_ATTACK_INVULN > 0.0,
        "the swing itself has to be covered, or contesting the edge is free \
         for the defender instead"
    );
    assert!(
        super::LEDGE_GETUP_ATTACK_INVULN < super::LEDGE_GETUP_ATTACK_TIME,
        "the attack is intangible for its whole duration, so it is the one \
         ledge option that cannot be punished"
    );
}

/// ⭐ CATCHING THE LEDGE IS WHERE THE AIR RECOVERY IS EARNED — at the LATCH,
/// not at whichever way out of the hang the body eventually picks.
///
/// Jon, 2026-08-24: *"just grabbing the ledge should restore the jumps."*
///
/// ⛔⛔ THE REFRESH USED TO LIVE ON TWO OF THE FIVE EXITS. Ledge jump and ledge
/// release called it; drop, climb and getup attack did not. So a fighter that
/// reached the lip with an empty budget and DROPPED off it to reposition fell
/// with nothing — having just touched the thing the genre says restores it —
/// while the same fighter pressing jump instead got everything back. One rule,
/// five doors, two of them open.
///
/// The DROP is what this drives, deliberately: it is the door that had nothing.
#[test]
fn catching_the_ledge_restores_the_air_budget_and_dropping_off_keeps_it() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
    scratch.wall.wall_normal_x = -1.0;
    // ⭐ THE GRANTED count, not the authored one: `air_jump_count` returns 0
    // without the ability whatever the tuning says, so reading the tuning number
    // would let this pass against a body that has no jump to restore.
    let authored = scratch
        .abilities
        .abilities
        .air_jump_count(TEST_TUNING.params().locomotion.air_jumps);
    assert!(
        authored > 0,
        "the fixture grants no air jump, so a restore restores nothing and this \
         test cannot fail"
    );
    // Everything spent, which is the state a fighter reaching for the lip at the
    // end of a recovery is actually in.
    scratch.jump.air_jumps_available = 0;
    scratch.dodge.air_dodge_spent = true;

    let mut events = crate::movement::FrameEvents::default();
    assert!(
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events),
        "expected the ledge grab to latch"
    );
    // The catch is paid on the hang's first tick (after combat's same-tick
    // arbitration of a contested edge).
    let _ = tick_active_ledge_grab_scratch(&mut scratch, InputState::default(), 1.0 / 60.0, TestTuning::default(), &mut events);
    assert_eq!(
        scratch.jump.air_jumps_available, authored,
        "the catch itself did not give the jump back"
    );
    assert!(
        !scratch.dodge.air_dodge_spent,
        "the catch itself did not give the air dodge back"
    );

    // ... AND DROPPING OFF KEEPS IT. The exit that never refreshed.
    let mut events = crate::movement::FrameEvents::default();
    let input = InputState {
        axes: crate::LocalAxes::new(0.0, 1.0), // down
        ..InputState::default()
    };
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        input,
        0.016,
        TestTuning::default(),
        &mut events,
    );
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "the fixture never dropped off the ledge"
    );
    assert_eq!(
        scratch.jump.air_jumps_available, authored,
        "a fighter that caught the lip and dropped off fell with no jump"
    );
    assert!(
        !scratch.dodge.air_dodge_spent,
        "a fighter that caught the lip and dropped off fell with no air dodge"
    );
}

/// ⭐ THE LEDGE LETS GO OF A CAMPER, AND THE GENRE SAYS SO.
///
/// Jon, 2026-08-24: *"A character can just stay on the ledge, and there is no
/// way to knock them off."* A hit takes the hang now, but a fighter nobody is
/// contesting could still hold the edge for the rest of the match.
///
/// ⛔⛔ THE ROW THAT TRACKED THIS ARGUED AGAINST BUILDING IT, on the research
/// claim that Melee and Ultimate both allow an indefinite hang. They do not:
/// Smash 4 and Ultimate force the fighter off after 6.5 s below 100% damage and
/// 5 s at or above. The rationale was false, so the mechanic is here.
///
/// ⭐ THREE ASSERTIONS, because a limit is a fence and a fence needs both sides:
/// the hang SURVIVES a moment before the deadline (or a bug that dropped every
/// hang instantly would pass), it is GONE after it, and the drop arms the
/// re-grab lockout (without which the body re-latches on the very next frame and
/// the limit does nothing at all).
#[test]
fn the_ledge_lets_go_of_a_body_that_hangs_past_the_limit() {
    let contact = rightward_ledge_contact();
    let mut scratch = make_hanging_player_with_momentum(contact, Vec2::ZERO);
    let tuning = TestTuning::default();
    let mut events = crate::movement::FrameEvents::default();
    assert!(
        LEDGE_HANG_MAX_TIME > 0.0,
        "the limit is disabled, so nothing below can fail"
    );

    // Hold the stick neutral: this measures the CLOCK, not an input.
    let hang_for = |scratch: &mut BodyClusterScratch, seconds: f32| {
        let steps = (seconds / 0.016).round() as i32;
        for _ in 0..steps {
            let mut events = crate::movement::FrameEvents::default();
            let _ = tick_active_ledge_grab_scratch(
                scratch,
                InputState::default(),
                0.016,
                tuning,
                &mut events,
            );
        }
    };

    hang_for(&mut scratch, LEDGE_HANG_MAX_TIME - 0.5);
    assert!(
        scratch.axis().ledge_grab.is_some(),
        "the ledge let go half a second early — a limit that fires before its \
         deadline is a body that cannot hold an edge at all"
    );

    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState::default(),
        0.6,
        tuning,
        &mut events,
    );
    assert!(
        scratch.axis().ledge_grab.is_none(),
        "the body hung past {LEDGE_HANG_MAX_TIME}s and kept the ledge"
    );
    assert!(
        scratch.ledge.release_cooldown > 0.0,
        "the forced drop did not arm the re-grab lockout, so the body re-latches \
         on the next frame and the limit does nothing"
    );
}

/// ... AND IT DOES NOT CANCEL A GETUP ALREADY IN FLIGHT.
///
/// The limit ends a HANG. A climb, roll or getup attack is an animation the
/// player already spent an input on, and taking it away mid-way would read as
/// the ledge eating that input — so the check sits before the getup branch and
/// asks `!climbing`. Without that a slow getup started at the deadline would
/// drop the body into the pit it was climbing out of.
#[test]
fn the_hang_limit_does_not_interrupt_a_getup_already_underway() {
    let contact = rightward_ledge_contact();
    let mut scratch = make_hanging_player_with_momentum(contact, Vec2::ZERO);
    let tuning = TestTuning::default();
    {
        let axis = scratch.axis_mut();
        let state = axis.ledge_grab.as_mut().expect("the fixture is hanging");
        // At the deadline, mid-climb — the exact tick the naive check breaks.
        state.elapsed = LEDGE_HANG_MAX_TIME + 1.0;
        state.climbing = true;
        state.getup_kind = crate::ledge_grab::LedgeGetupKind::Climb;
        state.climb_elapsed = 0.0;
    }
    let mut events = crate::movement::FrameEvents::default();
    let _ = tick_active_ledge_grab_scratch(
        &mut scratch,
        InputState::default(),
        0.016,
        tuning,
        &mut events,
    );
    assert!(
        scratch.axis().ledge_grab.is_some(),
        "the hang limit cancelled a getup the player had already committed to"
    );
}

/// THE REGRAB LIMIT (Ultimate, LEDGE-OCCUPANCY). With full airtime, the
/// grabs a body made before this one since it landed or was hit scale the
/// window: all of it, then 0.8, then 0.5, then none. The seventh grab is
/// refused. The control is the sixth, which latches.
#[test]
fn each_regrab_before_landing_earns_less_and_the_seventh_is_refused() {
    let world = world_with(vec![Block::solid(
        "ledge",
        Vec2::new(100.0, 100.0),
        Vec2::new(200.0, 200.0),
    )]);
    // The full window is 0.5 s (`LEDGE_GRAB_INVULN_TIME`).
    assert_eq!(LEDGE_GRAB_INVULN_TIME, 0.5, "precondition: the expected windows below");
    let grab_after = |grabs_before: u8| -> Option<f32> {
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = Vec2::new(0.0, 150.0);
        scratch.axis_mut().time_off_ledge = crate::ledge_grab::LEDGE_INVULN_FULL_AIRTIME;
        scratch.axis_mut().ledge_grabs = grabs_before;
        let mut events = crate::movement::FrameEvents::default();
        try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events)
            .then(|| {
                let window = (scratch.axis().ledge_invuln_timer * 1000.0).round() / 1000.0;
                // The count is paid on the hang's first tick.
                let _ = tick_active_ledge_grab_scratch(&mut scratch, InputState::default(), 1.0 / 60.0, TestTuning::default(), &mut events);
                assert_eq!(scratch.axis().ledge_grabs, grabs_before + 1, "the grab is counted");
                window
            })
    };
    assert_eq!(
        (0..7).map(grab_after).collect::<Vec<_>>(),
        vec![
            Some(0.5),
            Some(0.4),
            Some(0.25),
            Some(0.0),
            Some(0.0),
            Some(0.0),
            None,
        ],
        "the intangibility of grabs 1 to 7 without landing (None: refused)"
    );
}

/// A world with one one-way line from `lip` going in to the right, tilted
/// `deg` degrees up from level, and its motion this tick.
fn world_with_line(lip: Vec2, deg: f32, velocity: Vec2) -> World {
    let mut world = world_with(Vec::new());
    let (sin, cos) = deg.to_radians().sin_cos();
    let mut line = crate::world::SurfaceChain::open("line", vec![lip, lip + Vec2::new(cos, -sin) * 100.0]);
    line.velocity = velocity;
    world.chains.push(line);
    world
}

/// The end of a tilted one-way line is a ledge (the corner of a block is the
/// level case of the same rule): the body hangs with its head at the lip, and
/// climbs onto the tilted surface, its feet on the highest point under them.
#[test]
fn grabs_the_end_of_a_tilted_one_way_line_under_the_limit() {
    let world = world_with_line(Vec2::new(100.0, 100.0), 10.0, Vec2::ZERO);
    let contact = probe_ledge_grab_in_frame(Vec2::new(86.0, 110.0), Vec2::new(28.0, 46.0), -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL)
        .expect("the end of a line tilted 10 degrees is a ledge");
    assert_eq!(contact.wall_normal_x, -1.0);
    assert!(contact.anchor.distance(Vec2::new(87.0, 119.0)) < 0.01, "anchor {:?}", contact.anchor);
    // 18 in from the lip, over [104, 132] of the line: its highest point is
    // at 132, 32 * tan(10) over the lip.
    let feet = 100.0 - 32.0 * 10.0_f32.to_radians().tan();
    assert!(contact.climb_target.distance(Vec2::new(118.0, feet - 24.0)) < 0.01, "climb {:?}", contact.climb_target);
}

/// A line tilted past `LEDGE_TILT_LIMIT_DEG` is no ledge.
#[test]
fn no_grab_on_a_line_tilted_past_the_limit() {
    let world = world_with_line(Vec2::new(100.0, 100.0), LEDGE_TILT_LIMIT_DEG + 5.0, Vec2::ZERO);
    assert!(probe_ledge_grab_in_frame(Vec2::new(86.0, 110.0), Vec2::new(28.0, 46.0), -1.0, &world, DOWN, crate::ledge_grab::LedgeReach::CANONICAL).is_none());
}

/// A hang on a moving line is carried with its lip, and a line that tilts
/// past the limit while a body hangs on it lets the body fall.
#[test]
fn a_moving_line_carries_its_hanger_and_knocks_it_off_past_the_limit() {
    let size = Vec2::new(28.0, 46.0);
    let held = world_with_line(Vec2::new(100.0, 100.0), 10.0, Vec2::ZERO);
    let contact = probe_ledge_grab_in_frame(Vec2::new(86.0, 110.0), size, -1.0, &held, DOWN, crate::ledge_grab::LedgeReach::CANONICAL).expect("a grab");
    let body = Aabb::new(contact.anchor, size * 0.5);
    // The line rose 6 this tick and is still level enough: it carries.
    let rose = world_with_line(Vec2::new(100.0, 94.0), 15.0, Vec2::new(0.0, -6.0));
    assert_eq!(ledge_carry_for_frame(&rose, contact, body, size, DOWN), LedgeCarry::Carry(Vec2::new(0.0, -6.0)));
    // It tilted past the limit: the body falls.
    let tilted = world_with_line(Vec2::new(100.0, 94.0), LEDGE_TILT_LIMIT_DEG + 5.0, Vec2::new(0.0, -6.0));
    assert_eq!(ledge_carry_for_frame(&tilted, contact, body, size, DOWN), LedgeCarry::KnockOff);
}


#[test]
fn a_carried_body_faces_the_ledge_on_acquisition_and_while_hanging() {
    let world = world_with(vec![Block::solid(
        "ledge", Vec2::splat(100.0), Vec2::splat(200.0),
    )]);
    for scale in [0.5, 2.0] {
        for angle in [0.0, 0.35] {
            for reflected in [false, true] {
                for normal in [-1.0, 1.0] {
                    let rotation = bevy_math::Mat2::from_angle(angle);
                    let side = if reflected { -Vec2::X } else { Vec2::X };
                    let material = crate::frame::BodyMaterial::new(scale,
                        rotation * bevy_math::Mat2::from_cols(side, Vec2::Y)).unwrap();
                    let mut scratch = scratch_at(Vec2::ZERO);
                    scratch.kinematics.material = material;
                    let half = scratch.kinematics.size() * 0.5;
                    let wall_side = if normal < 0.0 { 100.0 } else { 300.0 };
                    scratch.kinematics.pos = Vec2::new(wall_side + normal * half.x, 100.0 + half.y - 10.0);
                    scratch.wall.wall_normal_x = normal;
                    scratch.axis_mut().wall_hold = crate::WallHold::Clinging;
                    scratch.kinematics.facing = material.project_facing(normal, Vec2::X);
                    let mut events = crate::movement::FrameEvents::default();
                    assert!(try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events),
                        "latch at scale {scale}, angle {angle}, reflection {reflected}, normal {normal}");
                    let material_side = material.orthogonal().x_axis;
                    assert!(material_side.x * scratch.kinematics.facing * normal < 0.0);
                    // Each phase must set facing from the contact, not from the previous pose.
                    scratch.kinematics.facing = -scratch.kinematics.facing;
                    assert!(tick_active_ledge_grab_scratch(&mut scratch, InputState::default(),
                        1.0 / 60.0, TEST_TUNING, &mut events));
                    assert!(scratch.axis().ledge_grab.is_some());
                    assert!(material_side.x * scratch.kinematics.facing * normal < 0.0);
                    assert_eq!(scratch.kinematics.material, material);
                }
            }
        }
    }
}

/// SR2 (SCALE-FEEL): a body's ledge reach is its own. In equivalent scenes
/// at 0.5, 1 and 2 (the wall, the body and its fall all scaled together), a
/// body falling past a wall with its head 20 body-pixels under the lip snaps
/// to it, and one 34 under does not: the canonical reach up is 28. A fixed
/// reach missed the first at twice the size and caught the second at half.
#[test]
fn a_ledge_reach_is_the_bodys_own_at_every_scale() {
    for (under, grabs) in [(20.0_f32, true), (34.0, false)] {
        for scale in [0.5_f32, 1.0, 2.0] {
            let world = World::new("ledge", Vec2::new(800.0, 600.0) * scale, Vec2::ZERO,
                vec![Block::solid("ledge", Vec2::splat(100.0 * scale), Vec2::splat(200.0 * scale))]);
            let mut scratch = scratch_at(Vec2::ZERO);
            scratch.abilities.abilities.ledge_grab = true;
            scratch.kinematics.material = crate::frame::BodyMaterial::new(scale, bevy_math::Mat2::IDENTITY).unwrap();
            let half = scratch.kinematics.size() * 0.5;
            scratch.kinematics.pos = Vec2::new(100.0 * scale - half.x, 100.0 * scale + under * scale + half.y);
            scratch.kinematics.vel = Vec2::new(0.0, 200.0 * scale);
            let mut events = crate::movement::FrameEvents::default();
            let latched = try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events);
            assert_eq!(latched, grabs, "scale {scale}, head {under} under the lip");
        }
    }
}

/// A deliberate descent catches nothing: the stick held down, or a committed
/// platform drop still in its grace, vetoes the falling snap and the directed
/// reach alike (`docs/planning/engine/ledge-interaction.md` L1).
#[test]
fn a_deliberate_descent_catches_no_ledge() {
    let world = world_with(vec![Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0))]);
    let falling = || {
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = Vec2::new(0.0, 150.0);
        scratch
    };
    let mut events = crate::movement::FrameEvents::default();
    // Down held, toward the ledge as well: no catch.
    let mut scratch = falling();
    assert!(!try_start_ledge_grab_scratch(&world, &mut scratch, InputState::with_axes(0.6, 0.8), &mut events));
    // A platform drop in its grace, stick released: no catch.
    let mut scratch = falling();
    scratch.axis_mut().drop_through_timer = 0.1;
    assert!(!try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events));
    // The drop over and down released: the falling snap is back.
    let mut scratch = falling();
    assert!(try_start_ledge_grab_scratch(&world, &mut scratch, InputState::default(), &mut events));
}

/// Walking is not recovering: a body whose feet still rest on a floor (the
/// tick of lost ground at a seam or a step) does not catch the raised lip it
/// is walking toward, however the stick is held; the same body in the air
/// beside it does.
#[test]
fn a_body_on_its_feet_does_not_catch_the_lip_it_walks_toward() {
    let probe = scratch_at(Vec2::new(86.0, 110.0));
    let feet = probe.kinematics.aabb().max.y;
    let floor = Block::solid("floor", Vec2::new(0.0, feet), Vec2::new(100.0, 40.0));
    let ledge = Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0));
    let mut events = crate::movement::FrameEvents::default();
    for (blocks, expect) in [(vec![floor, ledge.clone()], false), (vec![ledge], true)] {
        let world = world_with(blocks);
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = Vec2::new(60.0, 10.0);
        let latched = try_start_ledge_grab_scratch(&world, &mut scratch, InputState::with_axes(1.0, 0.0), &mut events);
        assert_eq!(latched, expect);
    }
}

/// The ruleset's ledge rules decide what a catch grants and how many there
/// are: a catch under rules with no protection grants none (no latent window,
/// no exposure clock), and an unlimited budget never refuses one.
#[test]
fn a_rulesets_ledge_rules_decide_the_catch() {
    use crate::movement::MotionModel;
    let world = world_with(vec![Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0))]);
    let catch = |rules: crate::LedgeRules, grabs_before: u8| {
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = Vec2::Y * 150.0;
        let (model, mut clusters) = scratch.parts();
        let MotionModel::AxisSwept(axis) = model else { unreachable!() };
        axis.params.abilities.ledge = rules;
        axis.state.ledge_grabs = grabs_before;
        axis.state.time_off_ledge = 10.0;
        let mut events = crate::movement::FrameEvents::default();
        let latched = try_start_ledge_grab_clusters_in_frame(
            &world, &mut clusters, &mut axis.state, InputState::default(),
            crate::MotionFrame::from_direction(Vec2::Y, 0.0), &axis.params, &mut events, None, None,
        );
        (latched, axis.state.ledge_invuln_timer, axis.state.ledge_vulnerable_timer)
    };
    let legacy = crate::LedgeRules::LEGACY;
    let (latched, invuln, exposed) = catch(legacy, 0);
    assert!(latched && invuln > 0.0 && exposed > 0.0);
    let unprotected = crate::LedgeRules { catch_protection: None, ..legacy };
    assert_eq!(catch(unprotected, 0), (true, 0.0, 0.0));
    assert!(!catch(legacy, 6).0, "the legacy budget refuses a seventh catch");
    assert!(catch(crate::LedgeRules { max_grabs: None, ..legacy }, 200).0);
}

/// Under a same-ledge lockout, the lip a body let go of catches nothing until
/// the body has left its reach; without one, only the cooldown holds it.
#[test]
fn a_released_ledge_is_locked_out_until_the_body_leaves_it() {
    use crate::movement::MotionModel;
    let world = world_with(vec![Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0))]);
    let attempt = |scratch: &mut BodyClusterScratch, rules: crate::LedgeRules| {
        scratch.kinematics.vel = Vec2::Y * 150.0;
        let (model, mut clusters) = scratch.parts();
        let MotionModel::AxisSwept(axis) = model else { unreachable!() };
        axis.params.abilities.ledge = rules;
        axis.state.ledge_grab = None;
        let mut events = crate::movement::FrameEvents::default();
        try_start_ledge_grab_clusters_in_frame(
            &world, &mut clusters, &mut axis.state, InputState::default(),
            crate::MotionFrame::from_direction(Vec2::Y, 0.0), &axis.params, &mut events, None, None,
        )
    };
    let rules = crate::LedgeRules { same_ledge_lockout: true, release_cooldown: 0.0, ..crate::LedgeRules::LEGACY };
    let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
    scratch.abilities.abilities.ledge_grab = true;
    assert!(attempt(&mut scratch, rules));
    let contact = scratch.axis().ledge_grab.unwrap().contact;
    // Let go of it, as a drop does.
    let half = scratch.kinematics.size() * 0.5;
    scratch.ledge.released_lip = super::runtime::Ledge::lip_of_for_tests(contact, half, Vec2::Y);
    scratch.ledge.released_side = contact.wall_normal_x.signum();
    scratch.kinematics.pos = Vec2::new(86.0, 110.0);
    assert!(!attempt(&mut scratch, rules), "the released lip is held out");
    // Far below it, the lockout lifts.
    scratch.kinematics.pos = Vec2::new(86.0, 400.0);
    attempt(&mut scratch, rules);
    assert_eq!(scratch.ledge.released_side, 0.0);
    scratch.kinematics.pos = Vec2::new(86.0, 110.0);
    assert!(attempt(&mut scratch, rules));
}

/// A move's ledge gate: `Snap` catches a lip in reach with no input even
/// rising; `Refuse` catches nothing even falling fast; neither lifts the
/// deliberate-descent veto.
#[test]
fn a_moves_ledge_gate_overrides_the_catch_while_it_plays() {
    let world = world_with(vec![Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0))]);
    let mut events = crate::movement::FrameEvents::default();
    let attempt = |vel: Vec2, input: InputState, events: &mut crate::movement::FrameEvents| {
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = vel;
        try_start_ledge_grab_scratch(&world, &mut scratch, input, events)
    };
    let gate = |gate: crate::LedgeCatchGate, y: f32| InputState { ledge_catch: gate, ..InputState::with_axes(0.0, y) };
    let rising = Vec2::new(0.0, -120.0);
    assert!(!attempt(rising, InputState::default(), &mut events), "a rising body with no input catches nothing");
    assert!(attempt(rising, gate(crate::LedgeCatchGate::Snap, 0.0), &mut events));
    assert!(!attempt(Vec2::Y * 150.0, gate(crate::LedgeCatchGate::Refuse, 0.0), &mut events));
    assert!(!attempt(rising, gate(crate::LedgeCatchGate::Snap, 0.9), &mut events), "holding down still descends");
}

/// A direct mantle climbs a caught ledge with no input; the hang that is not
/// a mantle waits, and a mantle still lets the stick drop off instead.
#[test]
fn a_mantle_climbs_with_no_input_unless_the_stick_drops() {
    let contact = LedgeContact {
        wall_normal_x: -1.0,
        anchor: Vec2::new(86.0, 110.0),
        climb_target: Vec2::new(115.0, 77.0),
    };
    let run = |mantle: bool, input: InputState| {
        let mut scratch = make_hanging_player(contact);
        let mut events = crate::movement::FrameEvents::default();
        let mut tuning = TestTuning::default();
        tuning.base.ledge.mantle = mantle;
        for _ in 0..8 {
            let _ = tick_active_ledge_grab_scratch(&mut scratch, input, 0.016, tuning, &mut events);
        }
        scratch.axis().ledge_grab.map(|state| state.climbing)
    };
    assert_eq!(run(true, InputState::default()), Some(true));
    assert_eq!(run(false, InputState::default()), Some(false));
    assert_eq!(run(true, InputState::with_axes(0.0, 0.9)), None, "down drops off the mantle");
}

/// A fall fast enough to carry the head past a lip's whole reach band in one
/// tick still catches it: the lip is found along the leg travelled.
#[test]
fn a_fall_that_crosses_a_lip_between_samples_still_catches_it() {
    use crate::movement::MotionModel;
    let world = world_with(vec![Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 400.0))]);
    let attempt = |swept_from: Option<Vec2>| {
        let mut scratch = scratch_at(Vec2::new(86.0, 260.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = Vec2::Y * 3000.0;
        let (model, mut clusters) = scratch.parts();
        let MotionModel::AxisSwept(axis) = model else { unreachable!() };
        let mut events = crate::movement::FrameEvents::default();
        try_start_ledge_grab_clusters_in_frame(
            &world, &mut clusters, &mut axis.state, InputState::default(),
            crate::MotionFrame::from_direction(Vec2::Y, 0.0), &axis.params, &mut events, None, swept_from,
        )
    };
    assert!(!attempt(None), "from its end sample alone the lip is out of reach");
    assert!(attempt(Some(Vec2::new(86.0, 40.0))), "the leg crossed it");
}

/// The ruleset's reach band decides what is in reach, and a catch under
/// rules that refresh nothing still answers the spent recovery.
#[test]
fn the_rulesets_reach_and_refresh_decide_the_catch() {
    use crate::movement::MotionModel;
    let world = world_with(vec![Block::solid("ledge", Vec2::new(100.0, 100.0), Vec2::new(200.0, 200.0))]);
    let catch = |rules: crate::LedgeRules| {
        let mut scratch = scratch_at(Vec2::new(86.0, 110.0));
        scratch.abilities.abilities.ledge_grab = true;
        scratch.kinematics.vel = Vec2::Y * 150.0;
        scratch.jump.air_jumps_available = 0;
        scratch.jump.post_recovery_helpless = true;
        let latched = {
            let (model, mut clusters) = scratch.parts();
            let MotionModel::AxisSwept(axis) = model else { unreachable!() };
            axis.params.abilities.ledge = rules;
            let mut events = crate::movement::FrameEvents::default();
            let frame = crate::MotionFrame::from_direction(Vec2::Y, 0.0);
            let latched = try_start_ledge_grab_clusters_in_frame(
                &world, &mut clusters, &mut axis.state, InputState::default(),
                frame, &axis.params, &mut events, None, None,
            );
            // The catch is paid on the hang's first tick.
            tick_active_ledge_grab_clusters_in_frame(
                &mut clusters, &mut axis.state, InputState::default(), 1.0 / 60.0, frame, axis.params, &mut events,
            );
            latched
        };
        (latched, scratch.jump.air_jumps_available, scratch.jump.post_recovery_helpless)
    };
    let legacy = crate::LedgeRules::LEGACY;
    assert!(catch(legacy).0);
    assert!(!catch(crate::LedgeRules { reach_up: 0.0, reach_down: 0.0, ..legacy }).0, "no band, no catch");
    let (latched, jumps, helpless) = catch(crate::LedgeRules { refresh_on_catch: false, ..legacy });
    assert!(latched && jumps == 0 && !helpless);
}
