//! A move in a project's data calls a script and gives it numbers. No Rust
//! names the move, the key or the script.

#![cfg(feature = "rl_sim")]

use ambition_app::app::project::Project;
use ambition_app::{AgentAction, Platformer2dSimHarness, Platformer2dSimHarnessOptions, TimestepMode};
use ambition_platformer2d::extension::sdk::{FieldRef, SchemaKey, Value};
use ambition_platformer2d::extension::{BodyRecords, ExtensionFaults, ExtensionGeneration};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::Entity;
use std::path::{Path, PathBuf};

const SCRIPT: &str = r#"
fn declare() { #{ provider: "probe", key: "shock", schemas: [#{ key: "seen", fields: [
        #{ tag: 1, name: "calls", kind: "u32" }, #{ tag: 2, name: "reach", kind: "f32" },
        #{ tag: 3, name: "ahead", kind: "vec2" }, #{ tag: 4, name: "look", kind: "text 40" },
        #{ tag: 5, name: "by", kind: "text 40" }, #{ tag: 6, name: "driven", kind: "bool" } ] }],
    entries: [#{ key: "shock", phase: "technique_execution",
        trigger: #{ port: "move_effect", selector: "probe.shock" },
        params: [#{ name: "reach", kind: "f32" }, #{ name: "ahead", kind: "vec2" },
                 #{ name: "look", kind: "text 40", initial: "calm" }],
        tables: ["shocks"], writes: ["seen"], requests: ["effect"] }] } }
fn shock() {
    let p = this.trigger.params;
    let seen = this.state.seen;
    seen.calls += 1;
    seen.reach = p.reach * this.tables.shocks[p.look].scale;
    seen.ahead = p.ahead;
    seen.look = p.look;
    seen.by = this.trigger.move_id;
    seen.driven = this.trigger.driven;
    this.state.seen = seen;
}
"#;

const MOVES: &str = r#"(schema_version: 1, entities: [(id: "forge_keeper", contracts: (moveset: Some((
    verbs: { "attack": "forge_shock" },
    moves: [(id: "forge_shock", clip: (clip: "slash"), duration_s: 0.4,
        windows: [(start_s: 0.0, end_s: 0.4, tag: Startup, volumes: [])],
        events: [(at_s: 0.1, kind: Effect((key: "probe.shock",
            params: ({ "reach": 70.0, "ahead": (12.0, -4.0) }))))])],
))))])"#;

const TABLES: &str = r#"{ "shocks": ( shape: { "scale": "f32" }, rows: { "calm": ( scale: 2.0 ) } ) }"#;

/// A project with these three files, and the rest from an example. Each run
/// writes the same folder again.
fn project(name: &str) -> PathBuf {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/projects/pulse_forge");
    // As deep below the repository as the example, so its library paths hold.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/a_move_calls_a_script").join(name);
    for part in ["modules", "worlds", "content"] {
        std::fs::create_dir_all(dir.join(part)).unwrap();
    }
    std::fs::copy(example.join("worlds/drill.ldtk"), dir.join("worlds/drill.ldtk")).unwrap();
    for entry in std::fs::read_dir(example.join("content")).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), dir.join("content").join(entry.file_name())).unwrap();
    }
    let edit = |file: &str, from: &str, to: &str| {
        let path = dir.join("content").join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file} has no `{from}`");
        std::fs::write(path, text.replacen(from, to, 1)).unwrap();
    };
    edit(
        "pack.ron",
        "    sources: [",
        "    sources: [\n(path: \"moves.ron\", schema: \"moveset\", version: 1),\n(path: \"script_tables.ron\", schema: \"script_tables\", version: 1),",
    );
    edit("characters.ron", "Some([RunJump, Interact])", "Some([RunJump, Interact, Attack])");
    // The example's own technique needs the example's own script.
    edit(
        "characters.ron",
        r#"techniques: [(
                id: ("pulse_forge"), slot: Projectile,
                display_name: Some("Pulse Forge"), gate: Technique("pulse_forge"),
            )],"#,
        "",
    );
    std::fs::write(dir.join("content/moves.ron"), MOVES).unwrap();
    std::fs::write(dir.join("content/script_tables.ron"), TABLES).unwrap();
    std::fs::write(dir.join("modules/shock.rhai"), SCRIPT).unwrap();
    std::fs::write(
        dir.join("project.ron"),
        "(schema: \"ambition.project.v1\", name: \"a move calls a script\", content: Some(\"content\"), worlds: Some(\"worlds\"), modules: [\"modules\"], starting_items: Some([]))",
    )
    .unwrap();
    dir
}

fn started(dir: &Path, rollback: bool) -> Platformer2dSimHarness {
    let options = Platformer2dSimHarnessOptions::default().with_timestep(TimestepMode::fixed_60hz());
    let options = if rollback { options.with_sync_test_rollback_settings(4, 10) } else { options };
    let mut sim = Project::load(dir).unwrap().sim(options).expect("the project builds");
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    sim
}

fn attack(sim: &mut Platformer2dSimHarness) {
    sim.step(AgentAction { attack: true, ..Default::default() });
    for _ in 0..40 {
        sim.step(AgentAction::default());
    }
}

fn seen(sim: &mut Platformer2dSimHarness) -> Vec<Value> {
    let world = sim.world_mut();
    assert_eq!(world.resource::<ExtensionFaults>().total, 0, "{:?}", world.resource::<ExtensionFaults>().recent);
    let body = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    let record = world
        .get::<BodyRecords>(body)
        .and_then(|records| records.get(&SchemaKey::new("probe", "seen", 1)))
        .expect("the move called the script");
    (0..6).map(|field| record.get(FieldRef(field)).unwrap().clone()).collect()
}

#[test]
fn a_press_runs_the_script_with_the_numbers_of_the_move_and_a_rewind_agrees() {
    let mut sim = started(&project("press"), true);
    attack(&mut sim);
    attack(&mut sim);
    sim.rollback_health().unwrap();
    assert_eq!(
        seen(&mut sim),
        [
            Value::U32(2),
            Value::F32(140.0),
            Value::Vec2([12.0, -4.0]),
            Value::Text("calm".into()),
            Value::Text("forge_shock".into()),
            Value::Bool(true),
        ]
    );
}

/// An edit of the script that a running move cannot call is refused, and the
/// code that runs stays.
#[test]
fn an_edit_that_breaks_a_running_move_is_refused() {
    let dir = project("reload");
    let mut sim = started(&dir, false);
    let generation = sim.world().resource::<ExtensionGeneration>().clone();
    let save = |sim: &mut Platformer2dSimHarness, text: String| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("modules/shock.rhai"), text).unwrap();
        for _ in 0..50 {
            sim.step(AgentAction::default());
        }
    };
    save(&mut sim, SCRIPT.replace("name: \"reach\", kind: \"f32\" }, #{ name", "name: \"width\", kind: \"f32\" }, #{ name").replace("p.reach", "p.width"));
    assert_eq!(*sim.world().resource::<ExtensionGeneration>(), generation, "the move states `reach`");
    save(&mut sim, SCRIPT.replace("p.reach *", "p.reach + 1.0 +"));
    assert_ne!(*sim.world().resource::<ExtensionGeneration>(), generation);
    attack(&mut sim);
    assert_eq!(seen(&mut sim)[1], Value::F32(73.0));
}
