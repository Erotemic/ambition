//! Prospective script capabilities run through the same body services.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::combat::extension::status::{BodyStatuses, StatusClocks};
use ambition_platformer2d::extension::{BodyRecords, ExtensionFaults};
use ambition_platformer2d::extension::sdk::{FieldRef, SchemaKey, Value};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::characters::actor::{BodyActionStep, BodyCombat};
use ambition_platformer2d::combat::components::ActiveCombatant;
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::combat::events::{
    HitEvent, HitMode, HitSource, HitTarget, PendingPlayerHitEvents, StagedPlayerHit,
};
use ambition_platformer2d::engine_core::{self as ae, BodyKinematics};
use ambition_platformer2d::entity_catalog::{HitStatus, HitStatusKind};
use ambition_platformer2d::time::ClockDilation;
use bevy::prelude::*;

const RECORD: SchemaKey = SchemaKey::new("capability_probe", "status.clock", 1);
const SOURCE: &str = r#"
fn declare() {
    #{ provider: "capability_probe", key: "status",
       schemas: [#{ key: "status.clock", fields: [
           #{ tag: 1, name: "ticks", kind: "u32" },
           #{ tag: 2, name: "credit", kind: "u64" },
           #{ tag: 3, name: "seed", kind: "u64", initial: "18446744073709551615" },
       ] }],
       entries: [#{ key: "tick", phase: "technique_execution",
           trigger: #{ port: "status_tick", selector: "capability_probe.slow" },
           reads: ["credit", "in_play"], writes: ["status.clock"],
           requests: ["time_scale", "status_clock", "blast"], limit: 4 }],
    }
}
fn tick() {
    if !this.observe.in_play { return; }
    let state = this.state.clock;
    state.ticks += 1;
    state.credit = this.observe.credit;
    this.requests.push(request("time_scale", #{ scale: 0.5 }));
    this.requests.push(request("status_clock", #{ kind: "capability_probe.slow", remaining: 0.75 }));
    this.requests.push(request("blast", #{
        center: [5000.0, 5000.0], half_extent: [4.0, 4.0], damage: 1,
        lifetime_s: 0.1, credit: this.observe.credit,
    }));
    if state.ticks == 3 { this.requests.push(request("time_scale", #{ scale: 0.0 })); }
    this.state.clock = state;
}
"#;

#[test]
fn scripts_can_compose_status_clocks_credit_and_area_strikes_for_any_controller() {
    let dir = std::env::temp_dir().join(format!("ambition_status_ports_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("status.rhai");
    std::fs::write(&file, SOURCE).unwrap();
    let mut save = ambition_platformer2d::session::AmbitionGameSaveData::default();
    save.set_flag("intro_wake_seen", true);
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("intro_wake_room").with_save(save)
            .with_extension_module_files(vec![file]).with_sync_test_rollback_settings(4, 12),
    ).unwrap();
    sim.step_n(AgentAction::default(), 30);
    let world = sim.world_mut();
    let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    let teacher = world.query::<(Entity, &CharacterForm)>().iter(world)
        .find(|(_, form)| form.id() == "npc_creator").unwrap().0;
    // An accepted Paralyze hit on each road: the player's staged hit is
    // drained by the home receiver, the teacher's by the actor receiver.
    let paralyze = |target| HitEvent {
        status: Some(HitStatus { kind: HitStatusKind::Paralyze, duration_s: 0.303 }),
        origin: None, properties: Default::default(), contact: None, pieces: Vec::new(),
        strike_sfx: None, volume: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(8.0)).into(),
        damage: 1, source: HitSource::Contact, attacker: None, room: None,
        target: HitTarget::Body(target), mode: HitMode::Knockback, knockback: None,
        ignored_targets: Vec::new(), attacker_move_instance: None,
    };
    world.resource_mut::<PendingPlayerHitEvents>().0.push(StagedPlayerHit {
        reaction_replaced: false,
        event: paralyze(player), attacker_id: None, victim_id: None,
    });
    // A bystander only registers a hit; a combatant takes its status.
    world.entity_mut(teacher).insert(ActiveCombatant);
    world.write_message(paralyze(teacher));
    for body in [player, teacher] {
        world.entity_mut(body).insert(BodyStatuses(vec!["capability_probe.slow".into()]));
    }
    // The sync test replays from its saved history, so what is put into the
    // world must become that history before a tick runs.
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 2);
    for body in [player, teacher] {
        let combat = sim.world().get::<BodyCombat>(body).unwrap();
        assert!(combat.paralysis_timer > 0.25, "{body:?}: the hit was not accepted: {combat:?}");
    }
    // ACT2: paralysis is proper time, so under the module's 0.5 dilation it
    // is spent at half rate; and while any remains, no action is released
    // and a held stick moves nobody.
    let held = |sim: &Platformer2dSimHarness, body| {
        let world = sim.world();
        (world.get::<BodyCombat>(body).unwrap().paralysis_timer,
         world.get::<BodyActionStep>(body).unwrap().released,
         world.get::<BodyKinematics>(body).unwrap().pos.x)
    };
    let before = [player, teacher].map(|body| held(&sim, body));
    let right = AgentAction { move_x: 1.0, ..Default::default() };
    for _ in 0..12 {
        sim.step(right.clone());
        for (body, (_, _, x)) in [player, teacher].into_iter().zip(before) {
            let (left, released, now_x) = held(&sim, body);
            assert!(left > 0.0, "{body:?}: the paralysis ran out early");
            assert_eq!(released, 0.0, "{body:?}: an action was released while paralysed");
            assert_eq!(now_x, x, "{body:?}: a paralysed body travelled");
        }
    }
    for (body, (start, _, _)) in [player, teacher].into_iter().zip(before) {
        let spent = start - held(&sim, body).0;
        // 12 ticks at half rate is 0.1 s (one more tick if the first dilation
        // lands a tick late); an undilated clock would spend 0.2 s.
        assert!((0.095..0.11).contains(&spent), "{body:?}: spent {spent} s of paralysis in 12 dilated ticks");
    }
    // The rest runs out on the same slow clock; the step it ends on releases
    // a share of the step, and then the held stick moves the player again.
    let left = held(&sim, player).0;
    let due = (left / (0.5 / 60.0)).ceil() as u32;
    let mut ticks = 0;
    let mut released_at_expiry = 0.0;
    while held(&sim, player).0 > 0.0 && ticks < due + 4 {
        sim.step(right.clone());
        ticks += 1;
        released_at_expiry = held(&sim, player).1;
    }
    assert!(ticks.abs_diff(due) <= 1, "the paralysis ended after {ticks} ticks, not about {due}");
    assert!(released_at_expiry > 0.0, "the step the paralysis ended on released nothing");
    let x = held(&sim, player).2;
    sim.step_n(right.clone(), 6);
    assert!(held(&sim, player).2 > x, "the player did not walk once the paralysis ended");
    // A move the freed player starts runs on the same dilated clock: half a
    // step of move time a tick.
    sim.step(AgentAction { attack: true, ..Default::default() });
    let move_time = |sim: &Platformer2dSimHarness| sim.world().get::<MovePlayback>(player).map(|playback| playback.t);
    let started = move_time(&sim).expect("the attack started a move");
    sim.step_n(AgentAction::default(), 3);
    let ran = move_time(&sim).expect("the move ended early") - started;
    assert!((ran - 3.0 * 0.5 / 60.0).abs() < 1e-5, "the move ran {ran} s in 3 dilated ticks");
    for body in [player, teacher] {
        let world = sim.world();
        assert_eq!(world.get::<ClockDilation>(body).unwrap().0, 0.5, "zero scale was refused");
        assert!(world.get::<StatusClocks>(body).is_some());
        assert!(matches!(world.get::<BodyRecords>(body).and_then(|r| r.get(&RECORD))
            .and_then(|r| r.get(FieldRef(0)).ok()), Some(Value::U32(ticks)) if *ticks > 3));
        let record = world.get::<BodyRecords>(body).unwrap().get(&RECORD).unwrap();
        assert_eq!(record.get(FieldRef(1)).unwrap(), &Value::U64(
            ambition_platformer2d::combat::extension::blast::credit_of_scope(world, body).unwrap()));
        assert_eq!(record.get(FieldRef(2)).unwrap(), &Value::U64(u64::MAX));
        assert!(world.resource::<ambition_platformer2d::sim_view::CombatStrikesView>().strikes.iter()
            .any(|strike| strike.owner == body), "the token credits the scope body's real strike");
    }
    assert_eq!(sim.world().resource::<ExtensionFaults>().total, 0);
    sim.rollback_health().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
