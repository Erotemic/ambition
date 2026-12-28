//! An enemy whose brain is a script presses the buttons of its body and reads
//! the walls and the gaps near it: the second example of
//! `docs/planning/engine/script-ports.md`.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::characters::control::{ControlHold, ControlHolds};
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::engine_core::{self as ae, BodyKinematics, RoomGeometry};
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::extension::ExtensionFaults;
use ambition_platformer2d::platformer::markers::{PrimaryPlayer, PrimaryPlayerOnly};
use ambition_platformer2d::projectiles::entity::ProjectileOwner;
use bevy::prelude::*;

const SCRIPT: &str = r#"
const NEAR = 70.0; const FAR = 420.0;
fn declare() { #{ provider: "my_game", key: "bog_guard",
    schemas: [ #{ key: "guard", fields: [ #{ tag: 1, name: "way", kind: "f32", initial: 1.0 }, #{ tag: 2, name: "wait", kind: "f32" } ] } ],
    entries: [ #{ key: "think", phase: "actor_think", trigger: #{ port: "actor_think_sighted", selector: "my_game.bog_guard" },
        reads: ["surroundings"], writes: ["guard"], requests: ["intent", "fire"] } ] } }

fn think() {
    let me = this.trigger;
    let s = this.state.guard;
    s.wait = max(0.0, s.wait - this.dt);
    if me.target != () {
        let to = [me.target[0] - me.position[0], me.target[1] - me.position[1]];
        let way = if to[0] < 0.0 { -1.0 } else { 1.0 };
        let away = to[0] * way;
        if away < global::FAR { s.way = way; }
        let attack = away < global::NEAR;
        let shoot = !attack && s.wait <= 0.0 && away < global::FAR;
        if attack || shoot {
            this.requests.push(request("intent", #{ face: s.way, press: if attack { ["attack"] } else { [] } }));
            if shoot { this.requests.push(request("fire", #{ direction: to })); s.wait = 1.6; }
            this.state.guard = s;
            return;
        }
    }
    let ahead = if s.way > 0.0 { this.observe.surroundings.right } else { this.observe.surroundings.left };
    let gap = ahead.gap;
    let edge = gap != () && gap.distance < 14.0;
    let jump = edge && gap.width != () && gap.width < 130.0 && gap.rise < 40.0;
    if me.on_ground && !jump && (edge || (ahead.wall != () && ahead.wall < 12.0)) { s.way = -s.way; }
    this.requests.push(request("intent", #{ stick: [s.way, 0.0], press: if jump && me.on_ground { ["jump"] } else { [] },
        hold: if jump || !me.on_ground { ["jump"] } else { [] } }));
    this.state.guard = s;
}
"#;

/// A guard that orders moves by name and keeps each answer.
const DRILL: &str = r#"
fn declare() { #{ provider: "my_game", key: "drill",
    schemas: [ #{ key: "seen", fields: [ #{ tag: 1, name: "ticks", kind: "u32" }, #{ tag: 2, name: "codes", kind: "seq 8 text 24" } ] } ],
    entries: [ #{ key: "think", phase: "actor_think", trigger: #{ port: "actor_think", selector: "my_game.bog_guard" },
            replies: ["my_game::drill/heard"], writes: ["seen"], requests: ["intent"] },
        #{ key: "heard", phase: "actor_think", trigger: #{ port: "action_result", selector: "heard" }, writes: ["seen"] } ] } }

fn think() {
    this.state.seen.ticks += 1;
    let ticks = this.state.seen.ticks;
    // Start one, ask for another while it plays, and name one that is not there.
    let id = if ticks == 40 || ticks == 44 { "UP" } else if ticks == 160 { "no_such_move" } else { () };
    this.requests.push(request("intent", #{ start_move: id, reply: if id == () { () } else { #{ request: ticks, selector: "my_game::drill/heard" } } }));
}
fn heard() { if this.trigger.terminal { this.state.seen.codes.push(this.trigger.code); } }
"#;

const GUARD: &str = "bog_guard";
const FLOOR_Y: f32 = 800.0;
/// The gap of the test room, and the wall after it.
const GAP: (f32, f32) = (900.0, 1000.0);
const WALL_X: f32 = 1300.0;

/// A room with a gap and a wall, the guard before the gap, and the player at
/// `player_x`. The script runs under a sync test, so each tick is replayed.
fn sim(player_x: f32) -> Platformer2dSimHarness {
    sim_with(player_x, SCRIPT, "guard")
}

fn sim_with(player_x: f32, script: &str, name: &str) -> Platformer2dSimHarness {
    let file = std::env::temp_dir().join(format!("ambition_bog_{name}_{}.rhai", std::process::id()));
    std::fs::write(&file, script).unwrap();
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("combat_calibration_lab")
            .with_extension_module_files(vec![file])
            .with_sync_test_rollback_settings(4, 10),
    )
    .unwrap();
    let world = sim.world_mut();
    let v = ae::Vec2::new;
    {
        let mut room = world.query::<&mut RoomGeometry>().single_mut(world).unwrap();
        room.0.size = v(4000.0, 1200.0);
        *room.0.blocks.to_mut() = vec![
            ae::Block::solid("far floor", v(GAP.1, FLOOR_Y), v(4000.0 - GAP.1, 60.0)),
            ae::Block::solid("wall", v(WALL_X, FLOOR_Y - 300.0), v(60.0, 300.0)),
        ];
    }
    let mut player = world.query_filtered::<&mut BodyKinematics, PrimaryPlayerOnly>();
    player.single_mut(world).unwrap().pos = v(player_x, FLOOR_Y - 60.0);
    // The lab's own bodies are targets too.
    let mut others = world.query_filtered::<Entity, (With<FeatureId>, Without<PrimaryPlayer>)>();
    for other in others.iter(world).collect::<Vec<_>>() {
        world.entity_mut(other).despawn();
    }
    // The last block of the setup also starts the replay from here.
    sim.add_block(ae::Block::solid("near floor", v(0.0, FLOOR_Y), v(GAP.0, 60.0)));
    sim.spawn_enemy_character_at(
        GUARD,
        "Bog guard",
        (500.0, FLOOR_Y - 60.0),
        (14.0, 23.0),
        CharacterBrain::Custom("my_game.bog_guard".into()),
        "perfect_cellular_automaton",
    );
    sim
}

fn guard(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    let mut ids = world.query::<(Entity, &FeatureId)>();
    ids.iter(world).find(|(_, id)| id.as_str() == GUARD).unwrap().0
}

fn healthy(sim: &mut Platformer2dSimHarness) {
    sim.rollback_health().unwrap();
    let faults = sim.world().resource::<ExtensionFaults>();
    assert_eq!(faults.total, 0, "{:?}", faults.recent);
}

#[test]
fn a_guard_jumps_the_gap_turns_at_the_wall_and_comes_back() {
    let mut sim = sim(2900.0);
    let guard = guard(&mut sim);
    let mut path = Vec::new();
    for _ in 0..600 {
        sim.step(AgentAction::default());
        path.push(sim.world().get::<BodyKinematics>(guard).unwrap().pos);
    }
    healthy(&mut sim);
    assert!(path.iter().all(|at| at.y < FLOOR_Y), "it fell into the gap: {:?}", path.iter().find(|at| at.y >= FLOOR_Y));
    let far = path.iter().position(|at| at.x > WALL_X - 60.0).unwrap_or_else(|| {
        panic!("it did not reach the wall: {:?}", path.iter().step_by(60).collect::<Vec<_>>())
    });
    assert!(path[far..].iter().any(|at| at.x < GAP.0 - 60.0), "it did not turn and cross back: {:?}", path[far..].iter().step_by(15).collect::<Vec<_>>());
}

#[test]
fn a_guard_shoots_far_and_hits_near() {
    let shots_and_moves = |player_x: f32| {
        let mut sim = sim(player_x);
        let guard = guard(&mut sim);
        let (mut shots, mut moves) = (0, std::collections::BTreeSet::new());
        for _ in 0..90 {
            sim.step(AgentAction::default());
            let world = sim.world_mut();
            shots += world.query::<&ProjectileOwner>().iter(world).filter(|owner| owner.0 == guard).count();
            moves.extend(world.get::<MovePlayback>(guard).map(|playback| playback.spec.id.clone()));
        }
        healthy(&mut sim);
        (shots, moves)
    };
    let (shots, far) = shots_and_moves(800.0);
    assert!(shots > 0, "no shot at a far target: {far:?}");
    let (shots, near) = shots_and_moves(550.0);
    assert!(shots == 0 && !near.is_empty(), "near, it attacks: {shots} shots, {near:?}");
    assert!(near.is_disjoint(&far), "an attack is another move than a shot: {near:?} {far:?}");
}

#[test]
fn a_script_orders_a_move_by_name_and_hears_the_answer() {
    use ambition_platformer2d::extension::sdk::{FieldRef, SchemaKey, Value};
    use ambition_platformer2d::extension::BodyRecords;
    const MOVE: &str = "causal_cone_expand";
    let mut sim = sim_with(2900.0, &DRILL.replace("UP", MOVE), "drill");
    let guard = guard(&mut sim);
    let mut moves = std::collections::BTreeSet::new();
    for _ in 0..200 {
        sim.step(AgentAction::default());
        moves.extend(sim.world().get::<MovePlayback>(guard).map(|playback| playback.spec.id.clone()));
    }
    healthy(&mut sim);
    assert_eq!(moves.into_iter().collect::<Vec<_>>(), [MOVE]);
    let records = sim.world().get::<BodyRecords>(guard).unwrap();
    let seen = records.get(&SchemaKey::new("my_game", "seen", 1)).unwrap();
    let codes = ["started", "busy", "unknown_move"].map(|code| Value::Text(code.into())).to_vec();
    assert_eq!(seen.get(FieldRef(1)).unwrap(), &Value::Seq(codes));
}

/// The script's buttons go through the same gate as a brain's.
#[test]
fn a_held_guard_does_nothing() {
    let mut sim = sim(2900.0);
    let guard = guard(&mut sim);
    sim.step_n(AgentAction::default(), 30);
    sim.world_mut().entity_mut(guard).insert(ControlHolds::only(ControlHold::Sequence));
    sim.add_block(ae::Block::solid("hold", ae::Vec2::new(3900.0, 0.0), ae::Vec2::new(10.0, 10.0)));
    sim.step_n(AgentAction::default(), 30);
    let from = sim.world().get::<BodyKinematics>(guard).unwrap().pos.x;
    sim.step_n(AgentAction::default(), 60);
    let to = sim.world().get::<BodyKinematics>(guard).unwrap().pos.x;
    assert!((to - from).abs() < 1.0, "a held body walked from {from} to {to}");
    healthy(&mut sim);
}
