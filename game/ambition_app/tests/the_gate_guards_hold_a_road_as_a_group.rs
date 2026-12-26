//! The gate guards hold a road as a group, and a player can go past them.
//!
//! The room is `gate_guard_practice`: three guards on a road, and a service
//! drain under it. The player drives with its own inputs.
//!
//! - The guards wake together, and each one's strike reaches the player.
//! - Each strike has a warning before its hit volume is live.
//! - The two on the road take turns, and the third holds its post.
//! - A player with the plain attack beats the two on the road.
//! - The way through the drain reaches the gate and wakes no guard.

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{Entity, World};

const ROOM: &str = "gate_guard_practice";
const GUARDS: [&str; 3] = ["npc_authority_patrol", "npc_authority_soldier", "npc_authority_soldier_female"];
/// Where the east hatch ends and the gate begins.
const GATE_X: f32 = 2100.0;

fn the_player(world: &mut World) -> Entity {
    let mut q = world.query_filtered::<Entity, PrimaryPlayerOnly>();
    q.single(world).expect("one primary player")
}

fn the_guards(world: &mut World) -> Vec<Entity> {
    let mut q = world.query::<(Entity, &CharacterForm)>();
    GUARDS
        .iter()
        .map(|id| q.iter(world).find(|(_, form)| form.id() == *id).unwrap_or_else(|| panic!("`{id}` is on duty")).0)
        .collect()
}

fn at(sim: &Platformer2dSimHarness, body: Entity) -> ambition_platformer2d::engine_core::Vec2 {
    sim.world().get::<BodyKinematics>(body).expect("a body").pos
}

/// A guard at rest: where it stands, and that it looks east, at its gate.
fn on_duty(sim: &Platformer2dSimHarness, guard: Entity) -> bool {
    let world = sim.world();
    world.get::<BodyKinematics>(guard).is_some_and(|body| body.facing > 0.0) && world.get::<MovePlayback>(guard).is_none()
}

fn walk(x: f32) -> AgentAction {
    AgentAction { move_x: x, ..base() }
}

#[test]
fn the_guards_wake_together_take_turns_and_show_each_strike() {
    use ambition_platformer2d::damage::{BodyHitResolution, BodyHitResolved};
    use bevy::ecs::message::Messages;
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 30);
    let player = the_player(sim.world_mut());
    let guards = the_guards(sim.world_mut());
    let post = at(&sim, guards[2]);
    let mut hits = sim.world().resource::<Messages<BodyHitResolved>>().get_cursor_current();
    let mut woke: Vec<Option<u32>> = vec![None; guards.len()];
    let mut damaged = 0u32;
    let mut reached = std::collections::BTreeMap::<&str, u32>::new();
    let mut strikes = std::collections::BTreeMap::<String, u32>::new();
    let (mut swinging, mut both) = (0u32, 0u32);
    let mut last: Vec<Option<String>> = vec![None; guards.len()];
    for tick in 0..60 * 14 {
        // Walk up to the guards, then stand and let the group fight.
        sim.step(if at(&sim, player).x < 880.0 { walk(1.0) } else { base() });
        let world = sim.world();
        for hit in hits.read(world.resource::<Messages<BodyHitResolved>>()) {
            // A strike in the player's mercy after another guard's hit still
            // reaches it.
            damaged += u32::from(hit.body == player && matches!(hit.resolution, BodyHitResolution::Damaged { .. }));
            if let (true, Some(attacker)) = (hit.body == player, hit.attacker) {
                if let Some(index) = guards.iter().position(|guard| *guard == attacker) {
                    *reached.entry(GUARDS[index]).or_default() += 1;
                }
            }
        }
        let mut melee = 0;
        for (index, guard) in guards.iter().enumerate() {
            if woke[index].is_none() && !on_duty(&sim, *guard) {
                woke[index] = Some(tick);
            }
            let play = world.get::<MovePlayback>(*guard);
            let now = play.map(|play| play.spec.id.clone());
            if let (Some(play), true) = (play, now != last[index]) {
                let warning = play.spec.windows[0].end_s;
                assert!(warning >= 0.25, "`{}` shows itself for {warning} s before it hits", play.spec.id);
                *strikes.entry(play.spec.id.clone()).or_default() += 1;
            }
            melee += u32::from(index < 2 && now.is_some());
            last[index] = now;
        }
        swinging += u32::from(melee > 0);
        both += u32::from(melee == 2);
    }
    let summary = format!("woke {woke:?}; strikes {strikes:?}; reached {reached:?}, {damaged} hurt; swinging {swinging} ticks, both {both}");
    eprintln!("GUARDS {summary}");
    let woke: Vec<u32> = woke.iter().map(|tick| tick.unwrap_or_else(|| panic!("a guard slept through it: {summary}"))).collect();
    let spread = woke.iter().max().unwrap() - woke.iter().min().unwrap();
    assert!(spread <= 90, "the group wakes within 1.5 s: {summary}");
    for id in GUARDS {
        assert!(reached.contains_key(id), "`{id}` reaches a body that only stands there: {summary}");
    }
    assert!(damaged >= 3, "to stand there is a mistake: {summary}");
    assert!(both * 4 <= swinging, "the two on the road take turns: {summary}");
    assert!((at(&sim, guards[2]).x - post.x).abs() < 8.0, "the third holds its post: {summary}");
}

#[test]
fn the_drain_goes_past_the_guards() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 30);
    let player = the_player(sim.world_mut());
    let guards = the_guards(sim.world_mut());
    let health = sim.world().get::<BodyHealth>(player).unwrap().current();
    let mut lowest = 0.0f32;
    for tick in 0..60 * 40 {
        let here = at(&sim, player);
        lowest = lowest.max(here.y);
        if here.x > GATE_X {
            break;
        }
        let action = if here.x < 530.0 {
            walk(1.0)
        } else if lowest < 700.0 {
            // Down through the west hatch and its rungs.
            AgentAction { move_y: 1.0, down_pressed: tick % 20 == 0, jump: tick % 20 == 1, ..base() }
        } else if here.x < 1890.0 {
            walk(1.0)
        } else if here.y > 385.0 {
            let phase = tick % 40;
            AgentAction { jump: phase == 0, jump_held: phase < 18, jump_released: phase == 18, ..base() }
        } else {
            walk(1.0)
        };
        sim.step(action);
        for (guard, id) in guards.iter().zip(GUARDS) {
            assert!(on_duty(&sim, *guard), "`{id}` noticed the player at {:?}, tick {tick}", at(&sim, player));
        }
    }
    let here = at(&sim, player);
    assert!(lowest > 700.0, "the way goes through the drain, lowest {lowest}");
    assert!(here.x > GATE_X, "the player reaches the gate with its own inputs, at {here:?}");
    assert_eq!(sim.world().get::<BodyHealth>(player).unwrap().current(), health, "nothing hurt the player");
}

/// A player who strikes when a guard is in front, with the plain attack, beats
/// the two on the road.
#[test]
fn a_player_with_the_plain_attack_beats_the_two_on_the_road() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 30);
    let player = the_player(sim.world_mut());
    let guards = the_guards(sim.world_mut());
    let standing = |sim: &Platformer2dSimHarness, guard: Entity| {
        sim.world().get::<BodyHealth>(guard).is_some_and(|health| health.alive())
    };
    for tick in 0..60 * 40u32 {
        let me = at(&sim, player);
        let near = guards[..2]
            .iter()
            .filter(|guard| standing(&sim, **guard))
            .map(|guard| at(&sim, *guard).x - me.x)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()));
        let Some(gap) = near else {
            let left = sim.world().get::<BodyHealth>(player).unwrap().current();
            eprintln!("GUARDS beaten at tick {tick} with {left} health left");
            return;
        };
        let press = gap.abs() < 60.0 && tick % 24 == 0;
        let action = if gap.abs() > 44.0 { walk(gap.signum()) } else { base() };
        sim.step(AgentAction { attack: press, attack_held: press, ..action });
        assert!(sim.world().get::<BodyHealth>(player).unwrap().alive(), "the player lost at tick {tick}");
    }
    panic!("two guards outlast 40 s of plain attacks");
}

/// At the Iron Road gate the three guards are at peace. They are friends: the
/// player who strikes one has all three to fight.
#[test]
fn who_strikes_a_guard_at_the_capital_gate_fights_all_three() {
    let mut sim = fixed_60hz_room_sim("frontier_capital_civic");
    sim.step_n(base(), 30);
    let player = the_player(sim.world_mut());
    let guards = the_guards(sim.world_mut());
    let trooper = guards[1];
    let near = |sim: &Platformer2dSimHarness| at(sim, trooper).x - at(sim, player).x < 44.0;
    for _ in 0..60 * 12 {
        if near(&sim) { break }
        sim.step(walk(1.0));
    }
    assert!(near(&sim), "the player walks up to the trooper");
    sim.step_n(base(), 60);
    assert!(guards.iter().all(|guard| sim.world().get::<MovePlayback>(*guard).is_none()), "nobody minds a traveler");
    let mut fought = [false; 3];
    for tick in 0..60 * 12 {
        sim.step(AgentAction { attack: tick < 90 && tick % 30 == 0, ..base() });
        for (index, guard) in guards.iter().enumerate() {
            fought[index] |= sim.world().get::<MovePlayback>(*guard).is_some();
        }
    }
    assert_eq!(fought, [true; 3], "each guard of {GUARDS:?} strikes back");
}
