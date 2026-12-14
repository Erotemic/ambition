//! ACT1 acceptance through the normal combat schedule, under the sync test.
//!
//! Alice plays her attack, and a goblin's forward tilt strikes her from
//! behind. The hit ends her move, and her recoil lock then refuses every
//! move. A press made while the lock has longer to run than the action buffer
//! starts nothing, during the lock or after it. A press inside the buffer
//! starts exactly one move, on the first tick the lock lets it, while her
//! softer hitstun still runs (Ambition permits an attack out of hitstun once
//! the hard recoil is over).
//!
//! A press made in the landing lag of an aerial waits for it the same way, and
//! a landing after the aerial's autocancel point charges no lag.
//!
//! The hit fixture sets Alice's action buffer to 0.05 s. The authored buffer
//! (0.167 s) is longer than this hit's lock (0.12 s), so no press inside this
//! reaction could expire with it.

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::attack_gesture::AttackGestureTuning;
use ambition_platformer2d::characters::actor::{BodyCombat, BodyHealth, Health};
use ambition_platformer2d::characters::brain::Brain;
use ambition_platformer2d::combat::components::{ActiveCombatant, FeatureId};
use ambition_platformer2d::combat::hitbox::ResolvedBodyHit;
use ambition_platformer2d::combat::moveset::{ActorMoveset, MovePlayback};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayer;
use bevy::ecs::message::{MessageCursor, Messages};
use bevy::prelude::{Entity, With};

use crate::common::{base, fixed_60hz_room_options};

const STRIKER: &str = "act1_striker";
const BUFFER_S: f32 = 0.05;

fn press() -> AgentAction {
    AgentAction { attack: true, attack_held: true, ..base() }
}

/// The instance of the move a body plays, if any.
fn playing(sim: &mut Platformer2dSimHarness, body: Entity) -> Option<u32> {
    sim.world().get::<MovePlayback>(body).map(|playback| playback.instance)
}

fn combat(sim: &mut Platformer2dSimHarness, body: Entity) -> BodyCombat {
    sim.world().get::<BodyCombat>(body).expect("Alice fights").clone()
}

struct Struck {
    sim: Platformer2dSimHarness,
    alice: Entity,
    /// The instance of the move the hit ended.
    hers: u32,
}

/// Alice is playing her attack when the goblin's tilt strikes her. Returns on
/// the tick of the hit, with the premises checked.
fn struck_during_her_move() -> Struck {
    let mut sim = Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options("switch_lab").with_sync_test_rollback(),
    )
    .expect("the room boots");
    for _ in 0..10 {
        sim.step(base());
    }
    sim.spawn_enemy_character_at(STRIKER, STRIKER, (560.0, 300.0), (12.0, 16.0), CharacterBrain::Passive, "goblin");
    sim.teleport_player((600.0, 300.0));
    for _ in 0..40 {
        sim.step(base());
    }
    let (alice, striker) = {
        let world = sim.world_mut();
        let alice = world.query_filtered::<Entity, With<PrimaryPlayer>>().single(world).expect("Alice");
        let striker = world
            .query::<(Entity, &FeatureId)>()
            .iter(world)
            .find(|(_, feature)| feature.0 == STRIKER)
            .map(|(entity, _)| entity)
            .expect("the striker");
        (alice, striker)
    };
    {
        // Alice faces away from the goblin, so her own move cannot strike it
        // first and end its tilt.
        let world = sim.world_mut();
        world.entity_mut(striker).insert((Brain::stand_still(), ActiveCombatant));
        world.entity_mut(alice).insert(BodyHealth::new(Health::new(200)));
        world.get_mut::<BodyKinematics>(alice).unwrap().facing = 1.0;
        world.get_mut::<AttackGestureTuning>(alice).unwrap().action_buffer_s = BUFFER_S;
    }
    sim.rebase_rollback_history().expect("the setup rebases its rollback history");
    for _ in 0..10 {
        sim.step(base());
    }

    sim.step(press());
    for _ in 0..3 {
        sim.step(base());
    }
    let hers = playing(&mut sim, alice).expect("the premise: Alice's press started her attack");
    {
        // The goblin stands behind her, inside its tilt's reach (24 ahead,
        // 18 each way), and its tilt starts.
        let world = sim.world_mut();
        let x = world.get::<BodyKinematics>(alice).unwrap().pos.x;
        let mut kin = world.get_mut::<BodyKinematics>(striker).unwrap();
        kin.pos.x = x - 26.0;
        kin.vel = bevy::math::Vec2::ZERO;
        kin.facing = 1.0;
        let tilt = world.get::<ActorMoveset>(striker).unwrap().0.moves.iter().find(|spec| spec.id == "tilt_forward").unwrap().clone();
        world.entity_mut(striker).insert(MovePlayback::new(std::sync::Arc::new(tilt), 1.0));
        world.get_mut::<BodyCombat>(alice).unwrap().damage_invuln_timer = 0.0;
    }
    sim.rebase_rollback_history().expect("the strike rebases its rollback history");

    let mut hits = MessageCursor::<ResolvedBodyHit>::default();
    for _ in 0..30 {
        assert_eq!(playing(&mut sim, alice), Some(hers), "the premise: Alice's move ended before the hit");
        sim.step(base());
        let world = sim.world_mut();
        let struck = hits
            .read(world.resource::<Messages<ResolvedBodyHit>>())
            .any(|hit| hit.attacker == Some(striker) && hit.victim == alice);
        if struck {
            // The hit ends her move: it plays no further window.
            assert_eq!(playing(&mut sim, alice), None, "the hit did not end the move it interrupted");
            let lock = combat(&mut sim, alice).hard_lock_timer();
            assert!(lock > BUFFER_S * 2.0, "the premise: the recoil lock ({lock} s) outlasts the buffer");
            return Struck { sim, alice, hers };
        }
    }
    panic!("the goblin's tilt never struck Alice");
}

#[test]
fn a_press_older_than_the_buffer_starts_nothing_after_the_lock() {
    let Struck { mut sim, alice, .. } = struck_during_her_move();
    sim.step(press());
    let mut free_for = 0;
    for _ in 0..120 {
        sim.step(base());
        assert_eq!(playing(&mut sim, alice), None, "a press that expired in the lock started a move");
        if combat(&mut sim, alice).hard_lock_timer() <= 0.0 {
            free_for += 1;
        }
    }
    assert!(free_for > 60, "the premise: the lock ended");
}

#[test]
fn a_buffered_press_starts_one_move_when_the_lock_ends() {
    let Struck { mut sim, alice, hers } = struck_during_her_move();
    // Wait until the lock has less than the buffer to run.
    for _ in 0..60 {
        let lock = combat(&mut sim, alice).hard_lock_timer();
        if lock > 0.0 && lock < BUFFER_S - 1.0 / 60.0 {
            break;
        }
        sim.step(base());
        assert_eq!(playing(&mut sim, alice), None, "a move started in the lock");
    }
    let lock = combat(&mut sim, alice).hard_lock_timer();
    assert!(lock > 0.0 && lock < BUFFER_S, "the premise: the press is made inside the lock and the buffer ({lock} s)");

    sim.step(press());
    let mut started = None;
    let mut instances = Vec::new();
    for tick in 0..120 {
        let combat = combat(&mut sim, alice);
        let now = playing(&mut sim, alice);
        if combat.hard_lock_timer() > 0.0 {
            assert_eq!(now, None, "the press started a move while the lock still ran");
        } else if started.is_none() {
            let start = now.expect("the buffered press did not start a move on the first tick the lock let it");
            assert_ne!(start, hers, "the interrupted move came back");
            assert!(combat.hitstun_timer > 0.0, "the premise: the move starts out of the softer hitstun");
            started = Some(tick);
        }
        if let Some(instance) = now {
            if instances.last() != Some(&instance) {
                instances.push(instance);
            }
        }
        sim.step(base());
    }
    assert!(started.is_some(), "the lock never ended");
    assert_eq!(instances.len(), 1, "one buffered press started more than one move: {instances:?}");
}

/// Alice, dropped from `lift` above the floor, plays her down-aerial
/// (`air_down`: 0.28 s of authored landing lag, autocancelled after 0.4 s)
/// until she lands. Returns on the landing tick.
fn landing_out_of_her_down_aerial(lift: f32) -> (Platformer2dSimHarness, Entity) {
    let mut sim = Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options("switch_lab").with_sync_test_rollback(),
    )
    .expect("the room boots");
    for _ in 0..10 {
        sim.step(base());
    }
    sim.teleport_player((600.0, 300.0));
    for _ in 0..40 {
        sim.step(base());
    }
    let alice = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, With<PrimaryPlayer>>().single(world).expect("Alice")
    };
    let floor = sim.world().get::<BodyKinematics>(alice).unwrap().pos;
    sim.teleport_player((floor.x, floor.y - lift));
    sim.rebase_rollback_history().expect("the drop rebases its rollback history");
    sim.step(base());
    sim.step(AgentAction { attack: true, attack_held: true, move_y: 1.0, ..base() });
    let aerial = sim.world().get::<MovePlayback>(alice).map(|playback| playback.spec.id.clone());
    assert_eq!(aerial.as_deref(), Some("air_down"), "the premise: the press in the air started the down-aerial");
    for _ in 0..60 {
        sim.step(base());
        let grounded = sim.world().get::<ambition_platformer2d::engine_core::BodyGroundState>(alice).unwrap().on_ground;
        if grounded {
            return (sim, alice);
        }
    }
    panic!("Alice never landed");
}

#[test]
fn a_press_in_the_landing_lag_waits_for_it_and_an_autocancelled_landing_pays_none() {
    // The control: landing after the autocancel point charges no lag.
    let (mut sim, alice) = landing_out_of_her_down_aerial(240.0);
    assert_eq!(combat(&mut sim, alice).landing_lag_timer, 0.0, "a landing after the autocancel point paid lag");

    // Landing before it charges the lag, and a press made in the lag starts
    // one move, on the first tick the lag lets it.
    let (mut sim, alice) = landing_out_of_her_down_aerial(120.0);
    assert!(combat(&mut sim, alice).landing_lag_timer > 1.0 / 60.0, "the premise: the early landing pays lag");
    assert_eq!(playing(&mut sim, alice), None, "the premise: the landing ended the aerial");
    sim.step(press());
    let mut started = false;
    let mut instances = Vec::new();
    for _ in 0..60 {
        let lag = combat(&mut sim, alice).landing_lag_timer;
        let now = playing(&mut sim, alice);
        if lag > 0.0 {
            assert_eq!(now, None, "the press started a move inside the landing lag");
        } else if !started {
            assert!(now.is_some(), "the press did not start a move on the first tick the lag let it");
            started = true;
        }
        if let Some(instance) = now {
            if instances.last() != Some(&instance) {
                instances.push(instance);
            }
        }
        sim.step(base());
    }
    assert!(started, "the landing lag never ended");
    assert_eq!(instances.len(), 1, "one press started more than one move: {instances:?}");
}
