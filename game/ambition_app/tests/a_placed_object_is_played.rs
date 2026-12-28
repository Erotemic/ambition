//! An `Object` of a map in the running game: its parts save, rewind, and are
//! built again as the things that an author places by hand are, and each object
//! of one template has its own state. The project here has no Rust.
//!
//! What a map with objects converts to is the converter's test
//! (`ambition_platformer2d_ldtk::objects`).

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::combat::components::{CenteredAabb, FeatureId};
use ambition_platformer2d::persistence::save::{load_save, write_save, AmbitionGameSave};
use ambition_platformer2d::persistence::save_data::AmbitionGameSaveData;
use ambition_platformer2d::platformer::lifecycle::SaveRestored;
use ambition_platformer2d::world::gated_lock_walls::GatedLockWallVerdicts;
use ambition_platformer2d::world_items::containers::Opened;

use crate::common::base;

const TEMPLATES: &str = r#"{
    "vault": (
        params: { "coins": Int(default: 1, min: 1) },
        size: (96, 96),
        parts: {
            "gate": (noun: "LockWall", at: (80, 0), size: (16, 32), fields: { "gated_by": "{id}_open" }),
            "lever": (noun: "Switch", at: (0, 64), size: (16, 32), fields: {
                "action": "Activate", "on_activate": "world.set_flag {id}_open true",
            }),
            "chest": (noun: "ChestSpawn", at: (40, 64), size: (24, 24), fields: { "name": "{id} chest", "reward": "currency:{coins}" }),
        },
    ),
}"#;

const SCRIPTED: &str = r#"{
    "vault": (
        params: { "coins": Int(default: 1, min: 1) },
        size: (96, 96),
        parts: {
            "gate": (noun: "LockWall", at: (80, 0), size: (16, 32), fields: { "gated_by": "{id}_open" }),
            "lever": (noun: "Switch", at: (0, 64), size: (16, 32), fields: { "action": "Activate" }),
            "chest": (noun: "ChestSpawn", at: (40, 64), size: (24, 24), fields: { "name": "{id} chest", "reward": "currency:{coins}" }),
        },
        scripts: [(on: "lever", module: "vault::keeper")],
    ),
}"#;

/// The keeper opens the gate of its own vault, whose id is a parameter.
const KEEPER: &str = r#"
fn declare() {
    #{provider: "vault", key: "keeper", schemas: [
        #{key: "keeper", fields: [#{tag: 1, name: "presses", kind: "u32"}, #{tag: 2, name: "coins", kind: "u32"}, #{tag: 3, name: "chest", kind: "bool"}]},
    ], entries: [
        #{key: "activated", phase: "actor_think", trigger: #{port: "object_activated", selector: "activated"},
          reads: ["behavior"], writes: ["keeper"], requests: ["story_command"], limit: 1},
    ]}
}
fn activated() {
    let of = this.observe.behavior;
    this.state.keeper.presses += 1;
    this.state.keeper.coins = of.params.coins;
    this.state.keeper.chest = of.references.contains("chest");
    this.requests.push(request("story_command", #{line: `world.set_flag ${of.params.id}_open true`}));
}
"#;

/// The bridge warden's project with two vaults in its yard and one in the next
/// room, in a folder of its own.
pub fn project_with_objects(label: &str, templates: &str) -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let shipped = root.join("examples/projects/bridge_warden");
    let out = root.join("target/object_template_projects").join(label);
    for folder in ["content", "worlds", "modules"] {
        std::fs::create_dir_all(out.join(folder)).unwrap();
        for file in std::fs::read_dir(shipped.join(folder)).unwrap().map(|file| file.unwrap().path()).filter(|file| file.is_file()) {
            std::fs::copy(&file, out.join(folder).join(file.file_name().unwrap())).unwrap();
        }
    }
    std::fs::copy(shipped.join("project.ron"), out.join("project.ron")).unwrap();
    std::fs::write(out.join("content/object_templates.ron"), templates).unwrap();
    let pack = std::fs::read_to_string(shipped.join("content/pack.ron")).unwrap()
        .replace("../../../../game", root.join("game").to_str().unwrap())
        .replace("sources: [", "sources: [\n(path: \"object_templates.ron\", schema: \"object_templates\", version: 1),");
    std::fs::write(out.join("content/pack.ron"), pack).unwrap();
    let mut map: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(shipped.join("worlds/warden.ldtk")).unwrap()).unwrap();
    for (room, id, x, params) in [
        ("warden_yard", "north", 176, "coins=5"), ("warden_yard", "south", 288, ""), ("warden_bridge", "east", 176, "coins=2"),
    ] {
        let level = map["levels"].as_array_mut().unwrap().iter_mut().find(|level| level["identifier"] == room).unwrap();
        let layer = level["layerInstances"].as_array_mut().unwrap().iter_mut().find(|layer| layer["__identifier"] == "Ambition").unwrap();
        layer["entityInstances"].as_array_mut().unwrap().push(serde_json::json!({
            "iid": format!("{id}-iid"), "__identifier": "Object", "__pivot": [0, 0], "px": [x, 256], "width": 96, "height": 96,
            "fieldInstances": [
                {"__identifier": "id", "__value": id}, {"__identifier": "template", "__value": "vault"},
                {"__identifier": "params", "__value": params},
            ],
        }));
    }
    std::fs::write(out.join("worlds/warden.ldtk"), serde_json::to_string(&map).unwrap()).unwrap();
    out
}

/// `rewinds`: the host rewinds and replays each tick. A death does not restore
/// a checkpoint there, for any chest.
fn sim_of(project: &std::path::Path, rewinds: bool) -> Platformer2dSimHarness {
    let mut options = crate::common::fixed_60hz_room_options("warden_yard");
    if rewinds {
        options = options.with_sync_test_rollback_settings(4, 12);
    }
    let mut sim = ambition_app::app::project::Project::load(project).expect("the project loads").sim(options).expect("it builds");
    sim.step_n(base(), 30);
    sim
}

fn part_at(sim: &mut Platformer2dSimHarness, id: &str) -> (f32, f32) {
    let world = sim.world_mut();
    let mut parts = world.query::<(&FeatureId, &CenteredAabb)>();
    let ids: Vec<String> = parts.iter(world).map(|(id, _)| id.as_str().to_owned()).collect();
    parts.iter(world).find(|(part, _)| part.as_str() == id).map(|(_, at)| (at.center.x, at.center.y))
        .unwrap_or_else(|| panic!("the room has no `{id}`: {ids:?}"))
}

fn use_part(sim: &mut Platformer2dSimHarness, id: &str) {
    let at = part_at(sim, id);
    sim.teleport_player(at);
    sim.rebase_rollback_history().unwrap();
    sim.step(base());
    sim.step(AgentAction { interact: true, ..base() });
    sim.step_n(base(), 12);
}

/// Each vault of the room the player is in: its gate is shut, its chest is open.
fn vaults(sim: &mut Platformer2dSimHarness, ids: &[&str]) -> Vec<(bool, bool)> {
    ids.iter()
        .map(|id| {
            let shut = sim.world().resource::<GatedLockWallVerdicts>().why_standing(&format!("{id}/gate")).is_some();
            let chest = format!("{id}/chest");
            let world = sim.world_mut();
            let open = world.query::<(&FeatureId, Option<&Opened>)>().iter(world)
                .find(|(part, _)| part.as_str() == chest).unwrap_or_else(|| panic!("no {chest}")).1.is_some();
            (shut, open)
        })
        .collect()
}

fn walk_to(sim: &mut Platformer2dSimHarness, room: &str, toward: f32) {
    let edge = if toward > 0.0 { 900.0 } else { 60.0 };
    sim.teleport_player((edge, 320.0));
    sim.rebase_rollback_history().unwrap();
    let action = AgentAction { move_x: toward, right_pressed: toward > 0.0, left_pressed: toward < 0.0, ..base() };
    for _ in 0..600 {
        if sim.step(action).active_room == room {
            break;
        }
    }
    assert_eq!(sim.observation().active_room, room);
    sim.step_n(base(), 30);
}

fn saved(sim: &Platformer2dSimHarness) -> AmbitionGameSaveData {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/object_template_projects/played.ron");
    write_save(&path, &sim.world().resource::<AmbitionGameSave>().0).expect("the save is written");
    load_save(&path).data
}

const SHUT: (bool, bool) = (true, false);
const USED: (bool, bool) = (false, true);

/// The host rewinds and replays each tick. The vault that the player uses
/// stays open, and is open when its room is built again; its neighbour and the
/// one in the next room, of the same template, are not.
#[test]
fn an_objects_parts_rewind_and_are_built_again_each_with_its_own_state() {
    let mut sim = sim_of(&project_with_objects("rewinds", TEMPLATES), true);
    assert_eq!(vaults(&mut sim, &["north", "south"]), [SHUT, SHUT], "the premise: both are as authored");
    use_part(&mut sim, "north/lever");
    use_part(&mut sim, "north/chest");
    assert_eq!(vaults(&mut sim, &["north", "south"]), [USED, SHUT]);
    sim.rollback_health().unwrap();
    walk_to(&mut sim, "warden_bridge", 1.0);
    assert_eq!(vaults(&mut sim, &["east"]), [SHUT], "the next room has its own");
    walk_to(&mut sim, "warden_yard", -1.0);
    assert_eq!(vaults(&mut sim, &["north", "south"]), [USED, SHUT], "the room is built again");
    sim.rollback_health().unwrap();
}

/// The save file knows each part by its object and its name, and a death puts
/// back a part that was used after the checkpoint.
#[test]
fn an_objects_parts_are_saved_and_a_death_puts_them_back() {
    let project = project_with_objects("saves", TEMPLATES);
    let mut sim = sim_of(&project, false);
    use_part(&mut sim, "north/lever");
    use_part(&mut sim, "north/chest");
    crate::death_restores_the_checkpoint::commit_a_checkpoint(&mut sim);
    let file = saved(&sim);
    use_part(&mut sim, "south/chest");
    assert_eq!(vaults(&mut sim, &["north", "south"]), [USED, (true, true)]);
    crate::death_restores_the_checkpoint::die(&mut sim);
    sim.step_n(base(), 4);
    assert_eq!(vaults(&mut sim, &["north", "south"]), [USED, SHUT], "a death goes back to the checkpoint");
    drop(sim);

    let mut sim = sim_of(&project, false);
    assert_eq!(vaults(&mut sim, &["north", "south"]), [SHUT, SHUT], "the control: a new game");
    sim.world_mut().resource_mut::<AmbitionGameSave>().0 = file;
    sim.world_mut().resource_mut::<SaveRestored>().0 = false;
    sim.step_n(base(), 90);
    assert!(sim.world().resource::<SaveRestored>().0, "the premise: the load landed");
    assert_eq!(vaults(&mut sim, &["north", "south"]), [USED, SHUT]);
}

/// The keepers' records: the presses, the coins and whether it knows its chest.
fn keepers(sim: &mut Platformer2dSimHarness) -> Vec<(u32, u32, bool)> {
    use ambition_platformer2d::extension::{sdk::{FieldRef, SchemaKey, Value}, BodyRecords};
    let world = sim.world_mut();
    let mut found: Vec<_> = world.query::<&BodyRecords>().iter(world)
        .filter_map(|records| records.get(&SchemaKey::new("vault", "keeper", 1)))
        .map(|record| {
            let number = |field| match record.get(FieldRef(field)) { Ok(Value::U32(value)) => *value, other => panic!("{other:?}") };
            (number(0), number(1), record.get(FieldRef(2)).unwrap() == &Value::Bool(true))
        })
        .collect();
    found.sort();
    found
}

/// A template binds a script to its lever. Each object has its own script
/// state, with its own parameters, and the script knows the parts by name. A
/// room that is built again has its scripts again.
#[test]
fn a_template_binds_a_script_to_each_of_its_objects() {
    let project = project_with_objects("scripted", SCRIPTED);
    std::fs::write(project.join("modules/keeper.rhai"), KEEPER).unwrap();
    let mut sim = sim_of(&project, true);
    let faults = |sim: &Platformer2dSimHarness| {
        let faults = sim.world().resource::<ambition_platformer2d::extension::ExtensionFaults>();
        assert_eq!(faults.total, 0, "{:?}", faults.recent.first());
    };
    use_part(&mut sim, "north/lever");
    faults(&sim);
    assert_eq!(vaults(&mut sim, &["north", "south"]), [(false, false), SHUT], "the script of one opened its own gate");
    assert_eq!(keepers(&mut sim), [(1, 5, true)]);
    use_part(&mut sim, "south/lever");
    assert_eq!(keepers(&mut sim), [(1, 1, true), (1, 5, true)]);
    sim.rollback_health().unwrap();
    walk_to(&mut sim, "warden_bridge", 1.0);
    use_part(&mut sim, "east/lever");
    assert_eq!(vaults(&mut sim, &["east"]), [(false, false)]);
    walk_to(&mut sim, "warden_yard", -1.0);
    use_part(&mut sim, "north/lever");
    assert!(keepers(&mut sim).contains(&(1, 5, true)), "{:?}", keepers(&mut sim));
    faults(&sim);
    sim.rollback_health().unwrap();
}

const AMBUSH: &str = r#"{
    "vault": (size: (96, 96), parts: { "lever": (noun: "Switch", size: (16, 32)) }),
    "ambush": (
        params: { "health": Int(default: 1), "word": Text(default: "crate") },
        size: (96, 48),
        parts: {
            "guard": (noun: "EnemySpawn", at: (64, 0), size: (32, 48), fields: { "character_id": "bridge_post", "facing": "Left" }),
            "crate": (noun: "BreakablePlatform", at: (0, 16), size: (32, 32), fields: { "name": "{id} {word}", "collision": "Solid", "max_hp": "{health}" }),
        },
        scripts: [(on: "crate", module: "vault::ambush", entries: ["ping"], hears: ["guard"])],
    ),
}"#;

/// The room makes two ambushes, and asks each crate's script what it is.
const AMBUSHER: &str = r#"
fn declare() {
    #{provider: "vault", key: "ambush", schemas: [
        #{key: "room", fields: [#{tag: 1, name: "log", kind: "text 512"}, #{tag: 2, name: "made", kind: "u32"}]},
        #{key: "keeper", fields: [#{tag: 1, name: "presses", kind: "u32"}, #{tag: 2, name: "coins", kind: "u32"}, #{tag: 3, name: "chest", kind: "bool"}]},
    ], entries: [
        #{key: "begin", phase: "actor_think", trigger: #{port: "story_began", selector: "warden_yard"}, requests: ["create_object"], limit: 4},
        #{key: "made", phase: "actor_think", trigger: #{port: "action_result", selector: "made"}, writes: ["room"], requests: ["call_object"], limit: 1},
        #{key: "ping", phase: "actor_think", trigger: #{port: "object_method", selector: "ping"},
          reads: ["behavior"], writes: ["keeper"], requests: ["complete_object_call"], limit: 1},
        #{key: "ack", phase: "actor_think", trigger: #{port: "action_result", selector: "ack"}},
    ]}
}
fn make(number, template, id, x, params) {
    request("create_object", #{template: template, id: id, at: [x, 304.0], params: params,
        reply: #{request: number, selector: "vault::ambush/made"}})
}
fn begin() {
    this.requests.push(make(1, "ambush", "left", 300.0, #{health: 5}));
    this.requests.push(make(2, "ambush", "right", 420.0, ()));
    this.requests.push(make(3, "vault", "v", 200.0, ()));
    this.requests.push(make(4, "ambush", "bad", 200.0, #{healt: 5}));
}
fn made() {
    if !this.trigger.terminal { return; }
    this.state.room.log += this.trigger.code + ":";
    for subject in this.trigger.subjects { this.state.room.log += subject.key + ","; }
    this.state.room.log += this.trigger.message + ";";
    if this.trigger.stage != "applied" { return; }
    this.state.room.made += 1;
    for subject in this.trigger.subjects {
        if subject.key == "crate" {
            this.requests.push(request("call_object", #{target: subject.object, binding: "crate", method: "ping",
                reply: #{request: this.state.room.made, selector: "vault::ambush/ack"}}));
        }
    }
}
fn ping() {
    let of = this.observe.behavior;
    this.state.keeper.presses += 1;
    this.state.keeper.coins = of.params.health;
    this.state.keeper.chest = of.references.contains("guard");
    this.requests.push(request("complete_object_call", #{sequence: this.trigger.sequence, code: "pinged",
        reply: #{request: 1, selector: "vault::ambush/ack"}}));
}
fn ack() {}
"#;

/// A script makes an object of a template while the room runs. Each one has
/// its parts and its own script. What a script cannot make is refused whole,
/// with the reason.
#[test]
fn a_script_creates_an_object_of_a_template() {
    let project = project_with_objects("ambush", AMBUSH);
    std::fs::write(project.join("modules/ambush.rhai"), AMBUSHER).unwrap();
    // The map's own objects here have no parameter.
    let map = std::fs::read_to_string(project.join("worlds/warden.ldtk")).unwrap().replace("coins=5", "").replace("coins=2", "");
    std::fs::write(project.join("worlds/warden.ldtk"), map).unwrap();
    let mut sim = sim_of(&project, true);
    let faults = sim.world().resource::<ambition_platformer2d::extension::ExtensionFaults>();
    assert_eq!(faults.total, 0, "{:?}", faults.recent.first());
    let world = sim.world_mut();
    let log = world.query::<&ambition_platformer2d::extension::BodyRecords>().iter(world)
        .filter_map(|records| records.get(&ambition_platformer2d::extension::sdk::SchemaKey::new("vault", "room", 1)))
        .map(|record| format!("{:?}", record.get(ambition_platformer2d::extension::sdk::FieldRef(0)).unwrap())).collect::<String>();
    assert_eq!(log.matches("object_created:").count(), 2, "{log}");
    assert!(log.contains("guard,crate,"), "{log}");
    assert!(log.contains("part `lever`: a `Switch` cannot be made"), "{log}");
    assert!(log.contains("no parameter `healt`"), "{log}");
    let mut crates: Vec<String> = world.query::<&ambition_platformer2d::combat::components::FeatureName>().iter(world)
        .map(|name| name.0.to_string()).filter(|name| name.ends_with(" crate")).collect();
    crates.sort();
    assert_eq!(crates, ["left crate", "right crate"]);
    assert_eq!(keepers(&mut sim), [(1, 1, true), (1, 5, true)], "each crate's script has its own parameters");
    sim.rollback_health().unwrap();
}

/// An edit of the templates while the game runs is applied as an edit of the
/// map is: it waits for Apply Reload, and then the rooms have the new parts.
#[test]
fn an_edit_of_the_templates_is_applied_as_an_edit_of_the_map() {
    use ambition_platformer2d::dev_tools::WorldSourceHotReload;
    use ambition_platformer2d::platformer::lifecycle::session_world_component;
    use ambition_platformer2d::world::rooms::RoomSet;
    let project = project_with_objects("edited", TEMPLATES);
    let mut app = ambition_app::app::project::Project::load(&project).unwrap().app(ambition_app::app::VisibleRenderMode::NoWindow);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_nanos(16_666_667)));
    let gates = |app: &bevy::prelude::App| {
        session_world_component::<RoomSet>(app.world())
            .and_then(|rooms| rooms.rooms().iter().find(|room| room.id == "warden_yard").cloned())
            .map(|room| room.lock_walls.iter().map(|wall| wall.size.y).collect::<Vec<_>>())
    };
    let wait = |app: &mut bevy::prelude::App, what: &str, done: &dyn Fn(&bevy::prelude::App) -> bool| {
        let started = std::time::Instant::now();
        while !done(app) {
            assert!(started.elapsed().as_secs() < 90, "{what}: {:?}", app.world().resource::<WorldSourceHotReload>());
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    };
    wait(&mut app, "the project starts", &|app| gates(app).is_some());
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(gates(&app).unwrap(), [32.0, 32.0], "the premise: the gates of the two vaults");
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(project.join("content/object_templates.ron"), TEMPLATES.replace("size: (16, 32), fields: { \"gated_by\"", "size: (16, 48), fields: { \"gated_by\"")).unwrap();
    wait(&mut app, "the edit is published", &|app| app.world().resource::<WorldSourceHotReload>().pending);
    assert_eq!(gates(&app).unwrap(), [32.0, 32.0], "the rooms wait for the developer");
    crate::an_edit_reaches_the_shipped_game::press_apply_reload(&mut app);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(gates(&app).unwrap(), [48.0, 48.0], "{:?}", app.world().resource::<WorldSourceHotReload>());
}
