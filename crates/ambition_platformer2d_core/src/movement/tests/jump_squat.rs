//! Jump-squat: the grounded startup a jump owes before the body leaves the
//! floor.
//!
//! this is what makes a jump COMMITTAL — the window in which a platform
//! fighter can be struck out of its own takeoff and an opponent can react to the
//! crouch. It is authored per body rather than globally because a body without a
//! squat is not a badly-tuned fighter, it is a different game: Mary-O's SMB1
//! convergence requires the leap on the press tick, and the default `0.0`
//! preserves that byte-for-byte.

use super::super::*;
use super::{test_world, TEST_TUNING};
use crate::body_clusters::BodyClusterScratch;
use crate::test_support::update_player_with_tuning_scratch;
use crate::{AbilitySet, Vec2};

const DT: f32 = 1.0 / 60.0;

/// A body at REST on the shared test world's floor. the world's spawn hangs a
/// little above the floor, so the body is dropped onto it rather than having
/// `on_ground` set by hand — a hand-set flag survives exactly one tick here and
/// then the integrator corrects it, which silently un-grounds the fixture.
fn grounded_body() -> (crate::World, BodyClusterScratch) {
    let world = test_world();
    let mut scratch =
        BodyClusterScratch::new_with_abilities(world.spawn, AbilitySet::sandbox_all());
    for _ in 0..120 {
        update_player_with_tuning_scratch(
            &world,
            &mut scratch,
            InputState::default(),
            DT,
            TEST_TUNING,
        );
        if scratch.ground.on_ground {
            break;
        }
    }
    assert!(
        scratch.ground.on_ground,
        "the fixture body must be standing"
    );
    (world, scratch)
}

fn jump_input(pressed: bool, held: bool, released: bool) -> InputState {
    InputState {
        movement: ActionEdges::EMPTY.with(
            MovementAction::Jump,
            Edge {
                pressed,
                held,
                released,
            },
        ),
        ..Default::default()
    }
}

/// The second half is the poison that matters, because EVERY body in the game today is in it —
/// a squat that leaked into the default would change how Mary-O jumps, and nothing else here
/// would notice.
#[test]
fn a_squat_delays_the_leap_and_no_squat_leaves_the_press_tick_untouched() {
    let squat_s = 3.0 * DT;

    // --- authored squat: grounded through the crouch, airborne after it ---
    let (world, mut body) = grounded_body();
    let mut tuning = TEST_TUNING;
    tuning.jump_squat_time = squat_s;
    let start_y = body.kinematics.pos.y;

    update_player_with_tuning_scratch(&world, &mut body, jump_input(true, true, false), DT, tuning);
    assert!(
        body.ground.on_ground,
        "the press tick is the FIRST crouch tick, not the takeoff"
    );
    assert_eq!(
        body.kinematics.pos.y, start_y,
        "a crouching body has not left the floor"
    );

    // Two more crouch ticks, the button merely held — the press is already spent.
    update_player_with_tuning_scratch(
        &world,
        &mut body,
        jump_input(false, true, false),
        DT,
        tuning,
    );
    assert!(body.ground.on_ground, "mid-squat is still grounded");
    update_player_with_tuning_scratch(
        &world,
        &mut body,
        jump_input(false, true, false),
        DT,
        tuning,
    );
    assert!(
        !body.ground.on_ground,
        "the squat expires and the SAME ground leap fires"
    );
    let squat_launch = body.kinematics.vel.y;

    // --- the default: no squat, so the leap is on the press tick ---
    let (world, mut instant) = grounded_body();
    assert_eq!(
        TEST_TUNING.jump_squat_time, 0.0,
        "⛔ the default must stay instant — see the module docs"
    );
    update_player_with_tuning_scratch(
        &world,
        &mut instant,
        jump_input(true, true, false),
        DT,
        TEST_TUNING,
    );
    assert!(
        !instant.ground.on_ground,
        "⛔ POISON: an unauthored body must leave the ground on the press tick"
    );

    // And the delay is the ONLY difference: the leap itself is one rule.
    assert!(
        (squat_launch - instant.kinematics.vel.y).abs() < 1e-3,
        "the squat must not change the launch, only when it happens: \
         squat={squat_launch} instant={}",
        instant.kinematics.vel.y
    );
}

/// a squat is the thing you can be knocked OUT of. Losing the floor mid-crouch
/// voids the leap rather than owing it in the air — without this the startup
/// buys the attacker nothing, which is the entire reason it exists.
#[test]
fn losing_the_floor_mid_squat_voids_the_leap() {
    let (world, mut body) = grounded_body();
    let mut tuning = TEST_TUNING;
    tuning.jump_squat_time = 3.0 * DT;

    update_player_with_tuning_scratch(&world, &mut body, jump_input(true, true, false), DT, tuning);
    assert!(body.ground.on_ground, "crouching");

    // Struck off the floor mid-crouch, launched sideways with no ascent.
    body.ground.on_ground = false;
    body.kinematics.vel = Vec2::new(200.0, 0.0);
    for _ in 0..3 {
        update_player_with_tuning_scratch(
            &world,
            &mut body,
            jump_input(false, true, false),
            DT,
            tuning,
        );
    }
    assert!(
        body.kinematics.vel.y <= 0.0,
        "⛔ the voided squat must not pay out a leap in mid-air, got vy={}",
        body.kinematics.vel.y
    );
}

/// The release edge that shortens a hop lands DURING the crouch, where there is no ascent to
/// cut.
#[test]
fn a_button_released_during_the_squat_still_shortens_the_hop() {
    let squat = 3.0 * DT;

    let mut tap = TEST_TUNING;
    tap.jump_squat_time = squat;
    let (world, mut tapped) = grounded_body();
    update_player_with_tuning_scratch(&world, &mut tapped, jump_input(true, true, false), DT, tap);
    // Button comes up on the very next tick — entirely inside the crouch.
    update_player_with_tuning_scratch(&world, &mut tapped, jump_input(false, false, true), DT, tap);
    update_player_with_tuning_scratch(
        &world,
        &mut tapped,
        jump_input(false, false, false),
        DT,
        tap,
    );

    let (world, mut held) = grounded_body();
    for i in 0..3 {
        update_player_with_tuning_scratch(
            &world,
            &mut held,
            jump_input(i == 0, true, false),
            DT,
            tap,
        );
    }

    assert!(
        !tapped.ground.on_ground && !held.ground.on_ground,
        "both took off"
    );
    // Up is -y in this fixture's frame, so a shorter hop is the LESS negative one.
    assert!(
        tapped.kinematics.vel.y > held.kinematics.vel.y + 1.0,
        "⛔ the release swallowed by the crouch must still shorten the hop: \
         tapped={} held={}",
        tapped.kinematics.vel.y,
        held.kinematics.vel.y
    );
}

/// THE SQUAT DECIDES THE HOP (`AxisJumpLaw::SquatDecided`), the platform
/// fighter's law: a press that is up at takeoff launches the short hop at its
/// own fraction (the short-hop button is exactly that, a press with no hold),
/// a press held through the squat is the full hop, and a release once airborne
/// changes nothing. Under `VelocityCut` the same airborne release cuts the arc,
/// which is the control: the law, not the fixture, makes the difference.
#[test]
fn a_squat_decided_jump_is_short_only_when_the_button_is_up_at_takeoff() {
    let squat = 3.0 * DT;
    let frac = 0.69;
    let mut law = TEST_TUNING;
    law.jump_squat_time = squat;
    law.jump_law = crate::AxisJumpLaw::SquatDecided(crate::SquatDecidedJumpTuning {
        short_hop_speed_frac: frac,
    });

    // Rise speed (up is -y) on the takeoff tick and a few ticks into the air.
    let hop = |tuning, held_ticks: usize| -> (f32, f32) {
        let (world, mut body) = grounded_body();
        let mut takeoff = None;
        for i in 0..12 {
            update_player_with_tuning_scratch(
                &world,
                &mut body,
                jump_input(i == 0, i < held_ticks, i == held_ticks),
                DT,
                tuning,
            );
            if takeoff.is_none() && !body.ground.on_ground {
                takeoff = Some(-body.kinematics.vel.y);
            }
        }
        (takeoff.expect("the body took off"), -body.kinematics.vel.y)
    };

    // The short-hop button: pressed, never held.
    let (short, _) = hop(law, 0);
    let (full, full_later) = hop(law, 99);
    assert!(
        (short / full - frac).abs() < 0.03,
        "a press that is up at takeoff launches the short hop at {frac} of the \
         full one: short {short} full {full}"
    );

    // Let go after takeoff (tick 5): nothing changes under this law.
    let (_, released_later) = hop(law, 5);
    assert!(
        (released_later - full_later).abs() < 0.5,
        "an airborne release shortened a squat-decided jump: released {released_later} \
         held {full_later}"
    );
    // Control: the same release does cut a `VelocityCut` jump.
    let mut cut = law;
    cut.jump_law = crate::AxisJumpLaw::VelocityCut;
    let (_, cut_released) = hop(cut, 5);
    let (_, cut_held) = hop(cut, 99);
    assert!(
        cut_released < cut_held - 1.0,
        "the control is vacuous: a VelocityCut release did not cut ({cut_released} vs {cut_held})"
    );
}

/// Jump and attack together is a short hop with the jump still held: the
/// platform fighter's short-hop aerial.
#[test]
fn an_attack_in_a_deciding_squat_makes_the_hop_short() {
    let mut law = TEST_TUNING;
    law.jump_squat_time = 3.0 * DT;
    law.jump_law = crate::AxisJumpLaw::SquatDecided(crate::SquatDecidedJumpTuning { short_hop_speed_frac: 0.69 });
    let takeoff = |attack_at: Option<usize>| -> f32 {
        let (world, mut body) = grounded_body();
        for i in 0..12 {
            let mut input = jump_input(i == 0, true, false);
            input.attack_pressed = attack_at == Some(i);
            update_player_with_tuning_scratch(&world, &mut body, input, DT, law);
            if !body.ground.on_ground {
                return -body.kinematics.vel.y;
            }
        }
        panic!("the body never took off");
    };
    let full = takeoff(None);
    for tick in 0..3 {
        let short = takeoff(Some(tick));
        assert!((short / full - 0.69).abs() < 0.03, "attack on squat tick {tick}: {short} against {full}");
    }
}
