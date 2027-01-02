//! A script asks for a cutscene and hears what playback did with it: queued,
//! started, ended; or refused for an unknown id or one already seen.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::extension::{BodyRecords, ExtensionFaults, sdk::{FieldRef, SchemaKey, Value}};
use ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot;
use bevy::prelude::*;

const SOURCE: &str = r#"
fn declare() {
    #{provider: "scene_probe", key: "director", schemas: [
        #{key: "scene", fields: [
            #{tag: 1, name: "step", kind: "u32"},
            #{tag: 2, name: "heard", kind: "text 512"},
            #{tag: 3, name: "busy", kind: "text 128"},
        ]},
    ], entries: [
        #{key: "tick", phase: "actor_think", trigger: #{port: "story_tick", selector: "blink_run"},
          writes: ["scene"], requests: ["play_cutscene"], limit: 3},
        #{key: "lab", phase: "actor_think", trigger: #{port: "story_tick", selector: "switch_lab"},
          writes: ["scene"], requests: ["play_cutscene"], limit: 3},
        #{key: "hub", phase: "actor_think", trigger: #{port: "story_tick", selector: "central_hub_complex"},
          writes: ["scene"], requests: ["play_cutscene"], limit: 3},
        #{key: "answer", phase: "actor_think", trigger: #{port: "action_result", selector: "answer"}, writes: ["scene"]},
    ]}
}
fn ask(id, n) {
    request("play_cutscene", #{id: id, reply: #{request: n, selector: "scene_probe::director/answer"}})
}
fn hub() { this.tick(); }
fn lab() { this.tick(); }
fn tick() {
    if !this.trigger.flags.contains("scene_probe_begin") { return; }
    let scene = this.state.scene;
    scene.step += 1;
    if scene.step == 3 {
        this.requests.push(ask("probe_scene", 1));
        this.requests.push(ask("no_such_scene", 2));
        this.requests.push(ask("probe_seen", 3));
    }
    if scene.step == 8 {
        this.requests.push(ask("probe_scene", 4));
        this.requests.push(ask("probe_scene", 5));
        this.requests.push(ask("empty_scene", 6));
    }
    if scene.step % 10 == 5 { scene.busy += if this.trigger.busy { "B" } else { "-" }; }
    this.state.scene = scene;
}
fn answer() {
    if this.trigger.stage == "submitted" { return; }
    this.state.scene.heard += `${this.trigger.ticket.request}:${this.trigger.code};`;
}
"#;

/// ⭐ One request is answered `cutscene_queued`, `cutscene_started` and, after
/// its half-second beat, terminal `cutscene_ended`; an unknown id and a
/// cutscene whose seen flag is already set are refused. Sync-test host, so
/// every answer survives the rewinds it rides through.
#[test]
fn a_script_hears_its_cutscene_queued_started_and_ended() {
    let dir = std::env::temp_dir().join(format!("ambition_cutscene_outcomes_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("director.rhai");
    std::fs::write(&file, SOURCE).unwrap();
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options("blink_run")
        .with_extension_module_files(vec![file])
        .with_sync_test_rollback_settings(4, 12)).unwrap();
    sim.step_n(AgentAction::default(), 4);
    begin(sim.world_mut());
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 80);
    sim.rollback_health().unwrap();
    let faults = sim.world().resource::<ExtensionFaults>();
    assert_eq!(faults.total, 0, "{:?}", faults.recent.first());
    let world = sim.world_mut();
    let root = world.query_filtered::<Entity, With<RoomInstanceRoot>>().single(world).unwrap();
    let scene = world.get::<BodyRecords>(root).unwrap().get(&SchemaKey::new("scene_probe", "scene", 1)).cloned().unwrap();
    assert_eq!(scene.get(FieldRef(1)).unwrap(),
        &Value::Text(HEARD.into()), "each request must follow its own run");
    assert_eq!(scene.get(FieldRef(2)).unwrap(), &Value::Text("BBBBBB--".into()),
        "the room is busy for two consecutive runs, then free");
    let _ = std::fs::remove_dir_all(dir);
}

// Requests 4 and 5 join each other while 1 plays. The last scene has no beats.
const HEARD: &str = concat!(
    "1:cutscene_queued;2:unknown_cutscene;3:cutscene_already_seen;1:cutscene_started;",
    "4:cutscene_queued;5:cutscene_queued;6:cutscene_queued;1:cutscene_ended;",
    "4:cutscene_started;5:cutscene_started;4:cutscene_ended;5:cutscene_ended;",
    "6:cutscene_started;6:cutscene_ended;",
);

fn begin(world: &mut World) {
    use ambition_platformer2d::cutscene::{CutsceneBeat, CutsceneLibrary, CutsceneScript};
    {
        let mut library = world.resource_mut::<CutsceneLibrary>();
        library.insert(CutsceneScript::new("empty_scene", vec![]));
        library.insert(CutsceneScript::new("probe_scene", vec![CutsceneBeat::Wait { seconds: 0.5 }]));
        library.insert(CutsceneScript::new("probe_seen", vec![CutsceneBeat::Wait { seconds: 0.5 }])
            .with_seen_flag("scene_probe_seen"));
    }
    let mut save = world.resource_mut::<ambition_platformer2d::session::AmbitionGameSave>();
    save.data_mut().set_flag("scene_probe_seen", true);
    save.data_mut().set_flag("scene_probe_begin", true);
}

#[test]
fn two_rooms_play_the_same_scene_and_only_one_rewinds() {

    use crate::hosted_world::{alice_leaves, alice_on_the_hub_door};
    use crate::two_players_two_live_rooms::{bob_beside_alice, where_they_are, ROOM};
    use ambition_hosted_world::bevy_replicon::prelude::{ClientId, FromClient};
    use ambition_hosted_world::{GuestInput, GuestSeat, RewindsGuestRooms, RoomRollbackStats};
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::engine_core::ControlFrame;
    use ambition_platformer2d::time::SimTick;

    let dir = std::env::temp_dir().join(format!("ambition_two_directors_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("director.rhai");
    std::fs::write(&file, SOURCE).unwrap();
    let mut host = crate::a_world_post_crosses_rooms_once::boot(file);
    bob_beside_alice(&mut host, ROOM, Some(PlayerSlot(1)));
    for frame in 0..80 {
        if frame == 20 {
            alice_on_the_hub_door(&mut host);
        }
        host.drive_seat(
            0,
            if frame > 20 {
                alice_leaves(frame - 20)
            } else {
                ControlFrame::default()
            },
        );
        host.drive_seat(1, ControlFrame::default());
        host.app_mut().update();
    }
    let (hub, lab) = where_they_are(&mut host);
    assert!(hub.is_some() && lab.flatten().is_some() && hub != lab.flatten());
    begin(host.world_mut());
    host.world_mut().insert_resource(RewindsGuestRooms);
    let clients = [0, 1].map(|seat| host.world_mut().spawn(GuestSeat(PlayerSlot(seat))).id());
    let send = |host: &mut Platformer2dSimHarness, seat: usize, tick: u64, frame: ControlFrame| {
        host.world_mut().write_message(FromClient {
            client_id: ClientId::Client(clients[seat]),
            message: GuestInput {
                sequence: tick,
                tick,
                frame,
            },
        });
    };
    let next = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0 + 1;
    let right = || ControlFrame {
        axis_x: 1.0,
        ..Default::default()
    };
    let drive = |host: &mut Platformer2dSimHarness, frame: ControlFrame| {
        let tick = next(host);
        send(host, 0, tick, ControlFrame::default());
        send(host, 1, tick, frame);
        host.app_mut().update();
    };
    for _ in 0..6 {
        drive(&mut host, ControlFrame::default());
    }
    let stepped = next(&host);
    send(&mut host, 1, stepped, right());
    for _ in 0..7 {
        host.app_mut().update();
    }
    let rewinds = host.world().resource::<RoomRollbackStats>().rewinds;
    send(&mut host, 1, stepped + 1, ControlFrame::default());
    host.app_mut().update();
    assert!(host.world().resource::<RoomRollbackStats>().rewinds > rewinds);
    for _ in 0..76 {
        drive(&mut host, ControlFrame::default());
    }
    let world = host.world_mut();
    let faults = world.resource::<ExtensionFaults>();
    assert_eq!(faults.total, 0, "{:?}", faults.recent);
    let key = SchemaKey::new("scene_probe", "scene", 1);
    let mut count = 0;
    for records in world.query_filtered::<&BodyRecords, With<RoomInstanceRoot>>().iter(world) {
        if let Some(scene) = records.get(&key) {
            assert_eq!(scene.get(FieldRef(1)).unwrap(), &Value::Text(HEARD.into()));
            count += 1;
        }
    }
    assert_eq!(count, 2);
    let _ = std::fs::remove_dir_all(dir);
}
