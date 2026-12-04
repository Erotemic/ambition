//! The encore's stage jets use the shared boss and projectile contracts.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::extension::{BodyRecords, ExtensionGeneration};
use ambition_platformer2d::extension::sdk::SchemaKey;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::projectiles::{ProjectileSpawnRequest, ProjectilePresentation};
use bevy::prelude::{Entity, Messages};

const BEAT: SchemaKey = SchemaKey::new("ambition", "boss_stage_pyro.beat", 1);
const SOURCE: &str = include_str!("../../ambition_content/rhai/boss_stage_pyro.rhai");

fn stage(check_distance: Option<usize>, files: Vec<std::path::PathBuf>) -> (Platformer2dSimHarness, Entity, Entity) {
    let mut options = crate::common::fixed_60hz_room_options("hall_bossofthegame_stage")
        .with_extension_module_files(files);
    if let Some(distance) = check_distance { options = options.with_sync_test_rollback_settings(distance, 12); }
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    sim.step_n(AgentAction::default(), 160);
    let (boss, player) = {
        let world = sim.world_mut();
        let boss = world.query::<(Entity, &BossConfig)>().iter(world)
            .find(|(_, config)| config.behavior.id == "bossofthegame").unwrap().0;
        let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
        (boss, player)
    };
    // The west middle riser is at y=864 and includes x=480 in both stages.
    sim.teleport_player((480.0, 840.0));
    sim.world_mut().get_mut::<BodyHealth>(boss).unwrap().health.current = 15;
    sim.rebase_rollback_history().unwrap();
    (sim, boss, player)
}

fn shots(sim: &Platformer2dSimHarness, boss: Entity) -> Vec<&ProjectileSpawnRequest> {
    sim.world().resource::<Messages<ambition_platformer2d::projectiles::ProjectileEmission>>()
        .iter_current_update_messages().filter(|shot| shot.owner == boss
            && matches!(&shot.presentation, ProjectilePresentation::OpenVisual(id) if id == "stage_pyro")).map(|emission| &emission.request).collect()
}

#[test]
fn a_dead_boss_cannot_finish_its_warned_attack() {
    let (mut sim, boss, _) = stage(None, vec![]);
    for _ in 0..650 {
        sim.step(AgentAction::default());
        if sim.world().get::<BodyRecords>(boss).and_then(|r| r.get(&BEAT)).is_some() {
            sim.world_mut().get_mut::<BodyHealth>(boss).unwrap().health.current = 0;
            for _ in 0..120 {
                sim.step(AgentAction::default());
                assert!(shots(&sim, boss).is_empty());
            }
            return;
        }
    }
    panic!("the encore did not warn of its jets");
}

#[test]
fn the_prebuilt_session_accepts_a_script_edit_and_keeps_bad_code_out() {
    let dir = std::env::temp_dir().join(format!("ambition_pyro_edit_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("boss_stage_pyro.rhai");
    std::fs::write(&file, SOURCE).unwrap();
    let (mut sim, boss, _) = stage(None, vec![file.clone()]);
    let before = sim.world().resource::<ExtensionGeneration>().clone();
    std::fs::write(&file, "fn declare() { bad source").unwrap();
    sim.step_n(AgentAction::default(), 40);
    assert_eq!(*sim.world().resource::<ExtensionGeneration>(), before);
    let started = std::time::Instant::now();
    std::fs::write(&file, SOURCE.replace("const JET_SPEED = 720.0;", "const JET_SPEED = 500.0;")).unwrap();
    sim.step_n(AgentAction::default(), 40);
    assert_ne!(*sim.world().resource::<ExtensionGeneration>(), before);
    for _ in 0..650 {
        sim.step(AgentAction::default());
        let bolts = shots(&sim, boss);
        if !bolts.is_empty() {
            assert_eq!(bolts.len(), 2);
            assert!(bolts.iter().all(|b| (b.projectile.body.kin.vel.length() - 500.0).abs() < 0.01));
            println!("PYRO_EDIT edited_source_to_live_jets_us={}", started.elapsed().as_micros());
            std::fs::remove_file(file).unwrap();
            return;
        }
    }
    panic!("the edited encore fired no jets");
}
