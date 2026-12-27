//! ACT3: a ledge hang and its getup are the movement kernel's. Combat starts
//! a move from a hang only for the press the kernel took as the ledge attack
//! (`LedgeGetupAttack`), and that press starts one move.
//!
//! Alice catches the right face of a floating block in the sandbox, through
//! the real schedule: the kernel's step, then combat's trigger. The rules here
//! catch a fall with no input and make the hang wait before it acts. A press
//! in that wait starts no move from the hang; when the wait ends, the kernel
//! takes it as the ledge attack, and it starts one move (Alice binds no
//! `attack_ledge`, so her ordinary attack answers it). A press during the lift
//! starts nothing.

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{AmbitionSim as _, AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::markers::PrimaryPlayer;
use bevy::prelude::{Entity, With};

use crate::common::base;

const ROOM: &str = "combat_calibration_lab";

fn alice(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    world
        .query_filtered::<Entity, With<PrimaryPlayer>>()
        .single(world)
        .expect("Alice's body is in the world")
}

/// Alice's hang, if any: `Some(climbing)`.
fn hang(sim: &mut Platformer2dSimHarness, body: Entity) -> Option<bool> {
    match sim.world().get::<ae::MotionModel>(body) {
        Some(ae::MotionModel::AxisSwept(axis)) => axis.state.ledge_grab.as_ref().map(|hang| hang.climbing),
        _ => None,
    }
}

/// The instance of the move Alice plays, if any.
fn playing(sim: &mut Platformer2dSimHarness, body: Entity) -> Option<u32> {
    sim.world().get::<MovePlayback>(body).map(|playback| playback.instance)
}

fn press() -> AgentAction {
    AgentAction { attack: true, attack_held: true, ..base() }
}

#[test]
fn a_ledge_attack_starts_one_move() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ROOM),
    )
    .expect("the sandbox builds in the calibration lab");
    sim.world_mut().resource_mut::<ae::ActiveMovementTuning>().0.ledge =
        ae::LedgeRules { act_delay: 0.06, ..ae::LedgeRules::LEGACY };
    for _ in 0..10 {
        sim.step(base());
    }
    let alice = alice(&mut sim);
    let floor = sim.world().get::<ae::BodyKinematics>(alice).expect("Alice has kinematics").pos;
    let (face, lip) = (floor.x - 40.0, floor.y - 260.0);
    sim.add_block(ae::Block::solid("ledge", ae::Vec2::new(face - 120.0, lip), ae::Vec2::new(120.0, 24.0)));
    {
        let mut entity = sim.world_mut().entity_mut(alice);
        entity.get_mut::<ae::body_clusters::AbilityBase>().expect("an ability base").abilities.ledge_grab = true;
        entity.get_mut::<ae::body_clusters::BodyAbilities>().expect("abilities").abilities.ledge_grab = true;
    }
    {
        let mut kin = sim.world_mut().get_mut::<ae::BodyKinematics>(alice).expect("Alice has kinematics");
        let half = kin.size() * 0.5;
        kin.pos = ae::Vec2::new(face + half.x + 1.0, lip - 20.0 + half.y);
        kin.vel = ae::Vec2::ZERO;
    }

    let mut caught = false;
    for _ in 0..60 {
        sim.step(base());
        if hang(&mut sim, alice) == Some(false) {
            caught = true;
            break;
        }
    }
    assert!(caught, "precondition: Alice did not catch the ledge");

    // The hang still waits: the kernel holds the press, and combat starts
    // nothing from the hang.
    sim.step(press());
    assert_eq!(hang(&mut sim, alice), Some(false), "a press in the wait moved the hang");
    assert_eq!(playing(&mut sim, alice), None, "a press on the hang started a move");

    // The wait ends. The kernel takes the press as the ledge attack, and combat
    // starts the move it answers it with, on that tick and not before.
    let mut lifted = false;
    for _ in 0..10 {
        sim.step(base());
        if hang(&mut sim, alice) == Some(true) {
            lifted = true;
            break;
        }
        assert_eq!(playing(&mut sim, alice), None, "a move started from the hang");
    }
    assert!(lifted, "the press in the wait was lost");
    let started = playing(&mut sim, alice).expect("the ledge attack started no move");

    // A press during the lift starts nothing more.
    sim.step(base());
    sim.step(press());
    assert_eq!(hang(&mut sim, alice), Some(true), "precondition: the lift ended");
    assert_eq!(playing(&mut sim, alice), Some(started), "a press during the lift started another move");
}
