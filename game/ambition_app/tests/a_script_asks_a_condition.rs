//! A room script asks the engine's conditions and acts on the answer.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::extension::sdk::{FieldRef, SchemaKey, Value};
use ambition_platformer2d::extension::{BodyRecords, ExtensionFaults};
use ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot;
use bevy::prelude::*;

const SCRIPT: &str = r#"
fn declare() { #{ provider: "ask_probe", key: "door", schemas: [#{ key: "seen", fields: [
        #{ tag: 1, name: "shut", kind: "u32" }, #{ tag: 2, name: "open", kind: "u32" }, #{ tag: 3, name: "nobody", kind: "u32" } ] }],
    entries: [#{ key: "tick", phase: "actor_think", trigger: #{ port: "story_tick", selector: "switch_lab" },
        asks: #{ open: "world.flag_set ask_probe_open and not world.flag_set ask_probe_shut",
                 nobody: "not actor.near no_such_character player 10" },
        writes: ["seen"], requests: ["story_command"] }] } }
fn tick() {
    if this.asks.nobody == () { this.state.seen.nobody += 1; }
    if this.asks.open { this.state.seen.open += 1; return; }
    this.state.seen.shut += 1;
    if this.state.seen.shut == 5 {
        this.requests.push(request("story_command", #{ line: "world.set_flag ask_probe_open true" }));
    }
}
"#;

/// The answer changes on the tick after the flag, and a rewind of each tick
/// gives the same answers.
#[test]
fn a_flag_changes_the_answer_on_the_next_tick_and_a_rewind_agrees() {
    let file = std::env::temp_dir().join(format!("ambition_script_asks_{}.rhai", std::process::id()));
    std::fs::write(&file, SCRIPT).unwrap();
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("switch_lab")
            .with_extension_module_files(vec![file])
            .with_sync_test_rollback_settings(4, 12),
    )
    .unwrap();
    sim.step_n(AgentAction::default(), 40);
    sim.rollback_health().unwrap();
    let world = sim.world_mut();
    assert_eq!(world.resource::<ExtensionFaults>().total, 0, "{:?}", world.resource::<ExtensionFaults>().recent);
    let root = world.query_filtered::<Entity, With<RoomInstanceRoot>>().single(world).unwrap();
    let seen = world.get::<BodyRecords>(root).unwrap().get(&SchemaKey::new("ask_probe", "seen", 1)).unwrap();
    let count = |field| match seen.get(FieldRef(field)).unwrap() {
        Value::U32(count) => *count,
        other => panic!("{other:?}"),
    };
    assert_eq!(count(0), 5, "the flag was not seen on the next tick");
    assert!(count(1) > 20, "the answer did not stay yes: {}", count(1));
}
