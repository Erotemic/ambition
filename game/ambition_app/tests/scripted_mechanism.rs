//! W2: one scripted request builds a mechanism from parts of different native
//! domains: a lift the platform domain moves, a door in the gate road, and
//! switches that send the lift or open the door. A switch names its part by
//! local key, so two copies made with the same keys bind each to its own.

#![cfg(feature = "rl_sim")]
use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::{
    engine_core::geometry::CenteredAabb,
    extension::{
        sdk::{FieldRef, SchemaKey, Value},
        BodyRecords,
    },
    interaction_runtime::switches::SwitchFeature,
    platformer::lifecycle::RoomInstanceRoot,
    world::{collision::MovingPlatformSet, platforms::LiftStage},
};
use ambition_platformer2d::engine_core as ae;
use bevy::prelude::*;

const ROOM: &str = r#"
fn declare() {
    #{provider: "mechanism_probe", key: "yard", schemas: [
        #{key: "memory", fields: [
            #{tag: 1, name: "sent", kind: "bool"},
            #{tag: 2, name: "created", kind: "u32"},
            #{tag: 3, name: "refused", kind: "u32"},
            #{tag: 4, name: "message", kind: "text 256"},
            #{tag: 5, name: "first", kind: "opt object"},
            #{tag: 6, name: "retired", kind: "bool"},
            #{tag: 7, name: "first_lift", kind: "opt object"},
            #{tag: 8, name: "lift_retired", kind: "bool"},
            #{tag: 9, name: "door_sent", kind: "bool"},
            #{tag: 10, name: "careful_door_sent", kind: "bool"},
            #{tag: 11, name: "careful_door", kind: "opt object"},
            #{tag: 12, name: "door_step", kind: "u32"},
            #{tag: 13, name: "door_code", kind: "text 64"},
            #{tag: 14, name: "over_step", kind: "u32"},
        ]},
    ], entries: [
        #{key: "tick", phase: "actor_think", trigger: #{port: "story_tick", selector: "intro_wake_room"},
          writes: ["memory"], requests: ["create_mechanism", "retire_creation", "set_door"], limit: 4},
        #{key: "result", phase: "actor_think", trigger: #{port: "action_result", selector: "result"}, writes: ["memory"]},
    ]}
}
// One lift and the switch beside it that sends it, made at `x`.
fn lift_and_call(request, x, floor, sends) {
    #{reply: #{request: request, selector: "mechanism_probe::yard/result"},
      lifts: [#{key: "lift", at: [x, floor - 8.0], size: [96.0, 16.0], rise: -160.0, speed: 600.0}],
      switches: [#{key: "call", at: [x - 90.0, floor - 16.0], sends: #{local: sends}}]}
}
fn tick() {
    // W4: a mechanism whose door starts shut and asks for a clear space,
    // 110 px right of the driven body (between the two doors made before).
    for n in [2, 1] {
        if this.trigger.flags.contains("door_over_" + n) && this.state.memory.over_step < n {
            this.state.memory.over_step = n;
            let p = this.trigger.bodies[0].position;
            for body in this.trigger.bodies { if body.driven { p = body.position; } }
            this.requests.push(request("create_mechanism", #{reply: #{request: 10 + n, selector: "mechanism_probe::yard/result"},
                doors: [#{key: "gate", at: [p[0] + 110.0, p[1] - 8.0], size: [16.0, 64.0], close_if_clear: true}]}));
            return;
        }
    }
    // W4: the script stands the careful door itself: step 1 opens it, every
    // later step asks to shut it (only when its space is clear).
    for n in [4, 3, 2, 1] {
        if this.trigger.flags.contains("door_step_" + n) && this.state.memory.door_step < n {
            this.state.memory.door_step = n;
            this.requests.push(request("set_door", #{door: this.state.memory.careful_door, open: n == 1,
                reply: #{request: 5 + n, selector: "mechanism_probe::yard/result"}}));
            return;
        }
    }
    // W4: an open door whose switch shuts it only when its space is clear.
    if this.trigger.flags.contains("mechanism_careful_door") && !this.state.memory.careful_door_sent {
        this.state.memory.careful_door_sent = true;
        let p = this.trigger.bodies[0].position;
        for body in this.trigger.bodies { if body.driven { p = body.position; } }
        let floor = p[1] + 24.0;
        this.requests.push(request("create_mechanism", #{reply: #{request: 5, selector: "mechanism_probe::yard/result"},
            doors: [#{key: "door", at: [p[0] + 400.0, floor - 32.0], size: [16.0, 64.0], open: true}],
            switches: [#{key: "lever", at: [p[0] + 250.0, floor - 16.0], sends: #{local: "door"}, close_if_clear: true}]}));
        return;
    }
    // A door and the switch that opens it, beside the driven body.
    if this.trigger.flags.contains("mechanism_door") && !this.state.memory.door_sent {
        this.state.memory.door_sent = true;
        let p = this.trigger.bodies[0].position;
        for body in this.trigger.bodies { if body.driven { p = body.position; } }
        let floor = p[1] + 24.0;
        this.requests.push(request("create_mechanism", #{reply: #{request: 4, selector: "mechanism_probe::yard/result"},
            doors: [#{key: "door", at: [p[0] + 200.0, floor - 32.0], size: [16.0, 64.0]}],
            switches: [#{key: "lever", at: [p[0] - 120.0, floor - 16.0], sends: #{local: "door"}}]}));
        return;
    }
    // The first copy's lift leaves the world by its own occurrence.
    if this.trigger.flags.contains("mechanism_retire_lift") && !this.state.memory.lift_retired {
        this.state.memory.lift_retired = true;
        this.requests.push(request("retire_creation", #{object: this.state.memory.first_lift,
            reply: #{request: 10, selector: "mechanism_probe::yard/result"}}));
        return;
    }
    // The first copy's switch leaves the world; the second copy keeps working.
    if this.trigger.flags.contains("mechanism_retire") && !this.state.memory.retired {
        this.state.memory.retired = true;
        this.requests.push(request("retire_creation", #{object: this.state.memory.first,
            reply: #{request: 9, selector: "mechanism_probe::yard/result"}}));
        return;
    }
    if !this.trigger.flags.contains("mechanism_begin") || this.state.memory.sent { return; }
    this.state.memory.sent = true;
    let p = this.trigger.bodies[0].position;
    for body in this.trigger.bodies { if body.driven { p = body.position; } }
    this.requests.push(request("create_mechanism", lift_and_call(1, p[0] + 300.0, p[1] + 24.0, "lift")));
    this.requests.push(request("create_mechanism", lift_and_call(2, p[0] + 700.0, p[1] + 24.0, "lift")));
    this.requests.push(request("create_mechanism", lift_and_call(3, p[0] + 1100.0, p[1] + 24.0, "nowhere")));
}
fn result() {
    if !this.trigger.terminal { return; }
    if this.trigger.code == "mechanism_created" {
        this.state.memory.created += 1;
        // The switch, then the lift's occurrence.
        if this.trigger.ticket.request == 1 {
            this.state.memory.first = this.trigger.subjects[0].object;
            this.state.memory.first_lift = this.trigger.subjects[1].object;
        }
        // The careful mechanism answers its lever, then its door.
        if this.trigger.ticket.request == 5 {
            this.state.memory.careful_door = this.trigger.subjects[1].object;
        }
    }
    if this.trigger.ticket.request > 5 {
        this.state.memory.door_code = this.trigger.code;
    }
    if this.trigger.code == "mechanism_refused" {
        this.state.memory.refused += 1;
        this.state.memory.message = this.trigger.message;
    }
}
"#;

fn switches(sim: &mut Platformer2dSimHarness) -> Vec<(String, String, (f32, f32))> {
    let world = sim.world_mut();
    let mut q = world.query::<(&SwitchFeature, &CenteredAabb)>();
    let mut rows: Vec<_> = q
        .iter(world)
        .filter(|(feature, _)| feature.activation.action == "MoveLift")
        .map(|(feature, aabb)| (feature.activation.id.clone(), feature.activation.target_encounter.clone(), (aabb.center.x, aabb.center.y)))
        .collect();
    rows.sort_by(|a, b| a.2 .0.total_cmp(&b.2 .0));
    rows
}

fn lift(sim: &mut Platformer2dSimHarness, id: &str) -> Option<(f32, Option<LiftStage>)> {
    let world = sim.world_mut();
    let mut q = world.query_filtered::<&MovingPlatformSet, With<RoomInstanceRoot>>();
    q.iter(world)
        .flat_map(|set| set.0.iter())
        .find(|platform| platform.id == id)
        .map(|platform| (platform.pos.y, platform.lift_stage()))
}

/// ⭐ Two copies of one mechanism, made with the same local keys in one room,
/// each bind their switch to their own lift; a press on the first sends only
/// its lift. A third request whose switch names a key the request does not
/// make is refused whole, saying which switch, which field and which key.
/// It runs under sync-test rollback, so every step is resimulated and checked.
#[test]
fn a_scripted_mechanism_binds_each_switch_to_its_own_lift() {
    let dir = std::env::temp_dir().join(format!("ambition_mechanism_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("yard.rhai");
    std::fs::write(&file, ROOM).unwrap();
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("intro_wake_room")
            .with_save(save)
            .with_extension_module_files(vec![file])
            .with_sync_test_rollback_settings(4, 12),
    )
    .unwrap();
    sim.step_n(AgentAction::default(), 4);
    let platforms_before = {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<&MovingPlatformSet, With<RoomInstanceRoot>>();
        q.iter(world).map(|set| set.0.len()).sum::<usize>()
    };
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::session::AmbitionGameSave>()
        .data_mut()
        .set_flag("mechanism_begin", true);
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 12);

    let root = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, With<RoomInstanceRoot>>().single(world).unwrap()
    };
    let memory = sim
        .world()
        .get::<BodyRecords>(root)
        .unwrap()
        .get(&SchemaKey::new("mechanism_probe", "memory", 1))
        .unwrap()
        .clone();
    assert_eq!(memory.get(FieldRef(1)).ok(), Some(&Value::U32(2)), "both good mechanisms were made");
    assert_eq!(memory.get(FieldRef(2)).ok(), Some(&Value::U32(1)), "the mechanism with a dangling key was refused");
    let message = memory.get(FieldRef(3)).ok().and_then(|value| value.as_text()).unwrap_or_default().to_owned();
    assert!(
        message.contains("\"call\"") && message.contains("sends") && message.contains("\"nowhere\""),
        "the refusal names the switch, the field and the key: {message:?}"
    );

    let made = switches(&mut sim);
    assert_eq!(made.len(), 2, "two switches, and none from the refused request: {made:?}");
    let platforms_after = {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<&MovingPlatformSet, With<RoomInstanceRoot>>();
        q.iter(world).map(|set| set.0.len()).sum::<usize>()
    };
    assert_eq!(platforms_after, platforms_before + 2, "two lifts, and none from the refused request");
    let (first, second) = (&made[0], &made[1]);
    assert_ne!(first.1, second.1, "both switches send the same lift: {made:?}");
    let first_rest = lift(&mut sim, &first.1).expect("the first switch's lift is in the room");
    let second_rest = lift(&mut sim, &second.1).expect("the second switch's lift is in the room");
    assert_eq!(first_rest.1, Some(LiftStage::Resting), "setup: the first lift waits");

    sim.teleport_player(first.2);
    sim.step(crate::common::base());
    sim.step(AgentAction { interact: true, ..crate::common::base() });
    for _ in 0..40 {
        sim.step(crate::common::base());
    }
    assert_eq!(
        lift(&mut sim, &first.1),
        Some((first_rest.0 - 160.0, Some(LiftStage::Parked))),
        "the pressed switch did not send its own lift to the far stop"
    );
    assert_eq!(lift(&mut sim, &second.1), Some(second_rest), "the press sent the other copy's lift");

    // Retire the first copy's switch (still under sync-test rollback): it
    // leaves, its lift stays parked, and the second copy's switch still sends
    // only its own lift.
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::session::AmbitionGameSave>()
        .data_mut()
        .set_flag("mechanism_retire", true);
    // A rewind restores the save, so the flag joins the history as a new base.
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 8);
    let left = switches(&mut sim);
    assert_eq!(left.iter().map(|row| &row.0).collect::<Vec<_>>(), vec![&second.0], "only the first copy's switch left");
    assert_eq!(lift(&mut sim, &first.1).map(|(_, stage)| stage), Some(Some(LiftStage::Parked)), "retiring the switch moved its lift");
    sim.teleport_player(second.2);
    sim.step(crate::common::base());
    sim.step(AgentAction { interact: true, ..crate::common::base() });
    for _ in 0..40 {
        sim.step(crate::common::base());
    }
    assert_eq!(
        lift(&mut sim, &second.1),
        Some((second_rest.0 - 160.0, Some(LiftStage::Parked))),
        "after the other copy's retirement, the second switch did not send its own lift"
    );

    // W2: a lift is an object of its own. Each copy's lift has an
    // occurrence; retiring the first copy's (still under sync-test rollback)
    // takes its row out of the room and leaves the second copy's lift where
    // it stands.
    let occurrences = {
        let world = sim.world_mut();
        let mut q = world.query::<&ambition_platformer2d::world::platforms::MechanismLift>();
        let mut rows: Vec<_> = q.iter(world).map(|lift| lift.platform.clone()).collect();
        rows.sort();
        rows
    };
    let mut expected = vec![first.1.clone(), second.1.clone()];
    expected.sort();
    assert_eq!(occurrences, expected, "each lift has one occurrence naming its row");
    let second_parked = lift(&mut sim, &second.1);
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::session::AmbitionGameSave>()
        .data_mut()
        .set_flag("mechanism_retire_lift", true);
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 8);
    assert_eq!(lift(&mut sim, &first.1), None, "the retired lift left its room");
    assert_eq!(lift(&mut sim, &second.1), second_parked, "the other copy's lift stayed where it was");
    let left = {
        let world = sim.world_mut();
        let mut q = world.query::<&ambition_platformer2d::world::platforms::MechanismLift>();
        q.iter(world).map(|lift| lift.platform.clone()).collect::<Vec<_>>()
    };
    assert_eq!(left, vec![second.1.clone()], "only the retired lift's occurrence left");

    // W2: a door is an object of its own room. One request makes a door and
    // the switch that works it; the shut door stands in its own room's gate
    // solids, a press opens it, and the next press shuts it again (still
    // under sync-test rollback).
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::session::AmbitionGameSave>()
        .data_mut()
        .set_flag("mechanism_door", true);
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 8);
    let memory = sim
        .world()
        .get::<BodyRecords>(root)
        .unwrap()
        .get(&SchemaKey::new("mechanism_probe", "memory", 1))
        .unwrap()
        .clone();
    assert_eq!(memory.get(FieldRef(1)).ok(), Some(&Value::U32(3)), "the door's mechanism was made");
    let lever = {
        let world = sim.world_mut();
        let mut q = world.query::<(&SwitchFeature, &CenteredAabb)>();
        let rows: Vec<_> = q
            .iter(world)
            .filter(|(feature, _)| feature.activation.action == "ToggleDoor")
            .map(|(feature, aabb)| (feature.activation.target_encounter.clone(), (aabb.center.x, aabb.center.y)))
            .collect();
        assert_eq!(rows.len(), 1, "one door switch: {rows:?}");
        rows[0].clone()
    };
    let door = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut q = world.query::<&ambition_platformer2d::world::mechanism_doors::MechanismDoor>();
        let doors: Vec<_> = q.iter(world).filter(|door| door.id == lever.0).map(|door| (door.id.clone(), door.open)).collect();
        assert_eq!(doors.len(), 1, "one door: {doors:?}");
        let mut overlays = world.query_filtered::<
            &ambition_platformer2d::world::FeatureEcsWorldOverlay,
            With<RoomInstanceRoot>,
        >();
        let standing = overlays
            .iter(world)
            .flat_map(|overlay| overlay.gate_solids.iter())
            .filter(|block| block.name == format!("mechanism_door:{}", doors[0].0))
            .count();
        (doors[0].0.clone(), doors[0].1, standing)
    };
    let (door_id, open, standing) = door(&mut sim);
    assert_eq!(door_id, lever.0, "the switch names its own door");
    assert_eq!((open, standing), (false, 1), "a new door is shut and stands in its room's gate solids");
    let press = |sim: &mut Platformer2dSimHarness| {
        sim.teleport_player(lever.1);
        sim.step(crate::common::base());
        sim.step(AgentAction { interact: true, ..crate::common::base() });
        for _ in 0..10 {
            sim.step(crate::common::base());
        }
    };
    press(&mut sim);
    let (_, open, standing) = door(&mut sim);
    assert_eq!((open, standing), (true, 0), "the press opened the door, and an open door is no wall");
    press(&mut sim);
    let (_, open, standing) = door(&mut sim);
    assert_eq!((open, standing), (false, 1), "the next press shut it again");

    // W4: a door shuts over a body only when its switch says so. A pirate
    // stands in the space of each door in turn.
    sim.spawn_enemy_character_at(
        "w4_occupant",
        "Pirate Raider",
        (lever.1 .0, lever.1 .1 - 200.0),
        (22.0, 39.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
        "npc_pirate_raider",
    );
    let pirate = {
        let world = sim.world_mut();
        world
            .query::<(Entity, &ambition_platformer2d::combat::components::FeatureId)>()
            .iter(world)
            .find(|(_, feature)| feature.as_str() == "w4_occupant")
            .map(|(entity, _)| entity)
            .expect("the pirate spawned")
    };
    sim.world_mut().entity_mut(pirate).insert(ambition_platformer2d::characters::brain::Brain::stand_still());
    let door_box = |sim: &mut Platformer2dSimHarness, id: &str| {
        let world = sim.world_mut();
        let mut q = world.query::<&ambition_platformer2d::world::mechanism_doors::MechanismDoor>();
        let door = q.iter(world).find(|door| door.id == id).expect("the door").clone();
        (door.min + door.size * 0.5, door.open)
    };
    // Stand the pirate in a door's space (or `beside` it), and let it settle.
    let stand_pirate = |sim: &mut Platformer2dSimHarness, at: Vec2| {
        let mut kin = sim.world_mut().get_mut::<ae::BodyKinematics>(pirate).expect("the pirate's body");
        kin.pos = at;
        kin.vel = Vec2::ZERO;
        sim.rebase_rollback_history().unwrap();
        sim.step_n(AgentAction::default(), 20);
    };
    // The immediate policy (`ToggleDoor`) is the control: it shuts over him.
    press(&mut sim);
    let (centre, open) = door_box(&mut sim, &lever.0);
    assert!(open, "setup: the press opened the first door");
    stand_pirate(&mut sim, centre);
    press(&mut sim);
    let (_, open, standing) = door(&mut sim);
    assert_eq!((open, standing), (false, 1), "the immediate door did not shut over the pirate");

    sim.world_mut()
        .resource_mut::<ambition_platformer2d::session::AmbitionGameSave>()
        .data_mut()
        .set_flag("mechanism_careful_door", true);
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 8);
    let careful = {
        let world = sim.world_mut();
        let mut q = world.query::<(&SwitchFeature, &CenteredAabb)>();
        let rows: Vec<_> = q
            .iter(world)
            .filter(|(feature, _)| feature.activation.action == "ToggleDoorIfClear")
            .map(|(feature, aabb)| (feature.activation.target_encounter.clone(), (aabb.center.x, aabb.center.y)))
            .collect();
        assert_eq!(rows.len(), 1, "one careful door switch: {rows:?}");
        rows[0].clone()
    };
    let careful_press = |sim: &mut Platformer2dSimHarness| {
        sim.teleport_player(careful.1);
        sim.step(crate::common::base());
        sim.step(AgentAction { interact: true, ..crate::common::base() });
        for _ in 0..10 {
            sim.step(crate::common::base());
        }
    };
    let (centre, open) = door_box(&mut sim, &careful.0);
    assert!(open, "setup: the careful door starts open");
    stand_pirate(&mut sim, centre);
    let pirate_at = sim.world().get::<ae::BodyKinematics>(pirate).expect("the pirate").pos;
    careful_press(&mut sim);
    let (_, open) = door_box(&mut sim, &careful.0);
    assert!(open, "the careful door shut with the pirate in its space at {pirate_at:?} (door at {centre:?})");
    stand_pirate(&mut sim, centre - Vec2::new(200.0, 0.0));
    careful_press(&mut sim);
    let (_, open) = door_box(&mut sim, &careful.0);
    assert!(!open, "the careful door did not shut once its space was clear");

    // W4: the script's own request, by the same door operation. Each step
    // is one `set_door`; its answer is the step's code.
    let ask = |sim: &mut Platformer2dSimHarness, step: u32| -> String {
        sim.world_mut()
            .resource_mut::<ambition_platformer2d::session::AmbitionGameSave>()
            .data_mut()
            .set_flag(&format!("door_step_{step}"), true);
        sim.rebase_rollback_history().unwrap();
        sim.step_n(AgentAction::default(), 8);
        let memory = sim
            .world()
            .get::<BodyRecords>(root)
            .unwrap()
            .get(&SchemaKey::new("mechanism_probe", "memory", 1))
            .unwrap()
            .clone();
        memory.get(FieldRef(12)).ok().and_then(|value| value.as_text()).unwrap_or_default().to_owned()
    };
    assert_eq!(ask(&mut sim, 1), "door_opened", "the script's open");
    assert!(door_box(&mut sim, &careful.0).1, "the script's open left the door shut");
    stand_pirate(&mut sim, centre);
    assert_eq!(ask(&mut sim, 2), "door_occupied", "the script's shut over the pirate");
    assert!(door_box(&mut sim, &careful.0).1, "a refused shut changed the door");
    stand_pirate(&mut sim, centre - Vec2::new(200.0, 0.0));
    assert_eq!(ask(&mut sim, 3), "door_shut", "the script's shut once the space was clear");
    assert!(!door_box(&mut sim, &careful.0).1, "the script's shut left the door open");
    assert_eq!(ask(&mut sim, 4), "door_unchanged", "a second shut of a shut door");
    assert!(!door_box(&mut sim, &careful.0).1, "a second shut opened the door");

    // W4: a mechanism whose door starts shut over a body, and asks for a
    // clear space, is refused whole; with the space clear it is made.
    let over = |sim: &mut Platformer2dSimHarness, step: u32| {
        sim.world_mut()
            .resource_mut::<ambition_platformer2d::session::AmbitionGameSave>()
            .data_mut()
            .set_flag(&format!("door_over_{step}"), true);
        sim.rebase_rollback_history().unwrap();
        sim.step_n(AgentAction::default(), 8);
        let memory = sim
            .world()
            .get::<BodyRecords>(root)
            .unwrap()
            .get(&SchemaKey::new("mechanism_probe", "memory", 1))
            .unwrap()
            .clone();
        let count = |n: usize| match memory.get(FieldRef(n)).ok() { Some(Value::U32(n)) => *n, _ => 0 };
        let message = memory.get(FieldRef(3)).ok().and_then(|value| value.as_text()).unwrap_or_default().to_owned();
        (count(1), count(2), message)
    };
    let gates = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut q = world.query::<&ambition_platformer2d::world::mechanism_doors::MechanismDoor>();
        q.iter(world).count()
    };
    let player = {
        let world = sim.world_mut();
        world
            .query_filtered::<&ae::BodyKinematics, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>()
            .single(world)
            .expect("one player body")
            .pos
    };
    stand_pirate(&mut sim, Vec2::new(player.x + 110.0, player.y));
    let doors_before = gates(&mut sim);
    let (created_before, refused_before, _) = over(&mut sim, 0);
    let (created, refused, message) = over(&mut sim, 1);
    assert_eq!((created, refused), (created_before, refused_before + 1), "a door shut over the pirate was not refused");
    assert!(message.contains("\"gate\""), "the refusal names the door: {message:?}");
    assert_eq!(gates(&mut sim), doors_before, "a refused mechanism made a door");
    stand_pirate(&mut sim, Vec2::new(player.x - 200.0, player.y));
    let (created, _, _) = over(&mut sim, 2);
    assert_eq!(created, created_before + 1, "with its space clear, the door's mechanism was not made");
    assert_eq!(gates(&mut sim), doors_before + 1, "the clear mechanism made no door");
    let _ = std::fs::remove_dir_all(dir);
}

/// The lift has the same name at all three stops. Arrival releases the
/// next request, including the return to the first floor.
#[test]
fn a_script_drives_a_rider_to_two_floors_and_back() {
    use ambition_platformer2d::world::platforms::MovingPlatformState;
    let dir = std::env::temp_dir().join(format!("ambition_tower_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tower.rhai");
    std::fs::write(&file, r#"
fn declare() {
    #{provider: "lift_probe", key: "tower", schemas: [
        #{key: "trip", fields: [
            #{tag: 1, name: "asked", kind: "u32"},
            #{tag: 2, name: "landed", kind: "u32"},
        ]},
    ], entries: [
        #{key: "tick", phase: "actor_think", trigger: #{port: "story_tick", selector: "intro_wake_room"},
          writes: ["trip"], requests: ["drive_platform"]},
        #{key: "came", phase: "actor_think", trigger: #{port: "action_result", selector: "came"}, writes: ["trip"]},
    ]}
}
fn tick() {
    let n = this.state.trip.landed;
    if n != this.state.trip.asked || n >= 3 || !this.trigger.flags.contains("tower_run") { return; }
    for body in this.trigger.bodies {
        if !body.driven || !body.on_ground { continue; }
        let y = body.position[1] + body.size[1] * 0.5 + 8.0;
        let delta = if n == 2 { 96.0 } else { -48.0 };
        this.state.trip.asked += 1;
        this.requests.push(request("drive_platform", #{platform: "tower_lift",
            to: [body.position[0], y + delta], speed: 240.0,
            reply: #{request: n + 1, selector: "lift_probe::tower/came"}}));
        return;
    }
}
fn came() { if this.trigger.code == "arrived" { this.state.trip.landed += 1; } }
"#).unwrap();
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("intro_wake_room").with_save(save)
            .with_extension_module_files(vec![file]).with_sync_test_rollback_settings(4, 12),
    ).unwrap();
    sim.step_n(crate::common::base(), 30);
    let world = sim.world_mut();
    let body = crate::common::walk::the_player(world);
    let kin = world.get::<ae::BodyKinematics>(body).unwrap();
    let start = Vec2::new(kin.pos.x, kin.aabb().max.y - 24.0);
    let stand = (kin.pos.x, kin.pos.y - 32.0);
    let root = world.query_filtered::<Entity, With<RoomInstanceRoot>>().single(world).unwrap();
    world.entity_mut(root).entry::<MovingPlatformSet>().or_default().into_mut().0.push(
        MovingPlatformState::lift("tower_lift", "Tower", start, Vec2::new(96.0, 16.0), -160.0, 120.0).sent_by_switch(),
    );
    world.resource_mut::<ambition_platformer2d::session::AmbitionGameSave>().data_mut().set_flag("tower_run", true);
    sim.teleport_player(stand);
    sim.rebase_rollback_history().unwrap();
    let mut highest = stand.1;
    for _ in 0..85 {
        sim.step(crate::common::base());
        highest = highest.min(sim.observation().player_pos.1);
    }
    let trip = sim.world().get::<BodyRecords>(root).unwrap().get(&SchemaKey::new("lift_probe", "trip", 1)).unwrap();
    assert_eq!(trip.get(FieldRef(1)).ok(), Some(&Value::U32(3)));
    assert!((highest - stand.1 + 96.0).abs() < 2.0, "highest {highest}, start {stand:?}");
    assert!((sim.observation().player_pos.1 - stand.1).abs() < 2.0);
    ambition_platformer2d::rollback::session_health(sim.world()).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_room_carries_a_named_body_around_a_corner_under_rollback() {
    let dir = std::env::temp_dir().join(format!("ambition_path_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("path.rhai");
    std::fs::write(&file, r#"
fn declare() {
    #{provider: "path_probe", key: "carry", schemas: [
        #{key: "trip", fields: [#{tag: 1, name: "stage", kind: "u32"}]},
    ], entries: [
        #{key: "tick", phase: "actor_think", trigger: #{port: "story_tick", selector: "intro_wake_room"},
          writes: ["trip"], requests: ["body_path"]},
        #{key: "came", phase: "actor_think", trigger: #{port: "action_result", selector: "came"}, writes: ["trip"]},
    ]}
}
fn tick() {
    if this.state.trip.stage != 0 || !this.trigger.flags.contains("path_run") { return; }
    for body in this.trigger.bodies {
        if !body.driven { continue; }
        this.state.trip.stage = 1;
        this.requests.push(request("body_path", #{who: #{id: body.id}, seconds: 0.5, through_walls: true,
            points: [#{offset: [0.0, -48.0]}, #{offset: [24.0, -48.0]}, #{offset: [24.0, 0.0]}],
            reply: #{request: 1, selector: "path_probe::carry/came"}}));
        return;
    }
}
fn came() { if this.trigger.code == "arrived" { this.state.trip.stage = 2; } }
"#).unwrap();
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("intro_wake_room").with_save(save)
            .with_extension_module_files(vec![file]).with_sync_test_rollback_settings(4, 12),
    ).unwrap();
    sim.step_n(crate::common::base(), 30);
    let start = sim.observation().player_pos;
    let world = sim.world_mut();
    let root = world.query_filtered::<Entity, With<RoomInstanceRoot>>().single(world).unwrap();
    world.resource_mut::<ambition_platformer2d::session::AmbitionGameSave>().data_mut().set_flag("path_run", true);
    sim.rebase_rollback_history().unwrap();
    sim.step_n(crate::common::base(), 16);
    assert!((sim.observation().player_pos.1 - start.1 + 48.0).abs() < 2.0);
    sim.step_n(crate::common::base(), 24);
    let trip = sim.world().get::<BodyRecords>(root).unwrap().get(&SchemaKey::new("path_probe", "trip", 1)).unwrap();
    assert_eq!(trip.get(FieldRef(1)).ok(), Some(&Value::U32(2)));
    assert!((sim.observation().player_pos.0 - start.0 - 24.0).abs() < 2.0);
    ambition_platformer2d::rollback::session_health(sim.world()).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
