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
    // The west truss is at y=608 and includes x=480 in both stages.
    sim.teleport_player((480.0, 584.0));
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

/// Each of his named agents by character: its body, the row pinned on it, and
/// whether a blow can hurt it.
fn agents(sim: &mut Platformer2dSimHarness) -> std::collections::BTreeMap<String, (Entity, String, bool, f32)> {
    use ambition_platformer2d::characters::actor::CharacterForm;
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let world = sim.world_mut();
    let mut found = std::collections::BTreeMap::new();
    for (body, form, pin, health, kin) in world
        .query::<(Entity, &CharacterForm, Option<&PinnedRow>, &BodyHealth, &ambition_platformer2d::engine_core::BodyKinematics)>()
        .iter(world)
    {
        if ["npc_geppetto", "npc_wren", "npc_clause"].contains(&form.id()) {
            let row = pin.and_then(|pin| pin.rows.first().cloned()).unwrap_or_default();
            let old = found.insert(form.id().to_owned(), (body, row.to_string(), !health.health.invulnerable.any(), kin.pos.x));
            assert!(old.is_none(), "{} is on the stage twice", form.id());
        }
    }
    found
}

#[test]
fn an_agent_leaves_the_band_for_the_fight_as_the_same_body() {
    let (mut sim, boss, player) = stage(Some(1), vec![]);
    let guard = |sim: &mut Platformer2dSimHarness| {
        use ambition_platformer2d::characters::actor::Invulnerability;
        sim.world_mut().get_mut::<BodyHealth>(player).unwrap().health.invulnerable.set(Invulnerability::SCRIPTED, true);
    };
    guard(&mut sim);
    let full = sim.world().get::<BodyHealth>(boss).unwrap().health.max;
    let health = |sim: &mut Platformer2dSimHarness, share: f32| {
        sim.world_mut().get_mut::<BodyHealth>(boss).unwrap().health.current = (full as f32 * share) as i32;
        sim.rebase_rollback_history().unwrap();
    };
    health(&mut sim, 1.0);
    let band = agents(&mut sim);
    let rows: Vec<_> = band.iter().map(|(who, (_, row, hurt, _))| (who.as_str(), row.as_str(), *hurt)).collect();
    assert_eq!(rows, [("npc_clause", "band_drums", false), ("npc_geppetto", "band_guitar", false), ("npc_wren", "band_triangle", false)]);
    let wren = band["npc_wren"].0;
    assert!(sim.world().get::<ambition_platformer2d::actors::body::life::Life>(wren).is_none(), "a summoned Wren keeps no Hobford hours");
    assert!(sim.world().get::<ambition_platformer2d::characters::actor::WornSkin>(wren).is_none(), "and has no hood");
    sim.step_n(AgentAction::default(), 120);
    for (who, (_, _, _, x)) in agents(&mut sim) {
        assert!((x - band[&who].3).abs() < 2.0, "{who} plays where it stands");
    }

    health(&mut sim, 0.5);
    let mut went = 0.0_f32;
    for _ in 0..32 {
        sim.step_n(AgentAction::default(), 15);
        let x = agents(&mut sim)["npc_geppetto"].3;
        went = went.max((x - band["npc_geppetto"].3).abs());
    }
    let second = agents(&mut sim);
    let geppetto = &second["npc_geppetto"];
    assert_eq!(geppetto.0, band["npc_geppetto"].0, "the guitarist and the fighter are one body");
    assert!(geppetto.2 && geppetto.1 != "band_guitar", "he put the guitar down: {geppetto:?}");
    assert!(went > 40.0, "and he came for the player: he went {went} px, {geppetto:?}");
    assert!(!second["npc_clause"].2 && second["npc_clause"].1 == "band_drums", "the drummer plays on");

    health(&mut sim, 0.2);
    sim.step_n(AgentAction::default(), 60 * 8);
    let encore = agents(&mut sim);
    for who in ["npc_clause", "npc_wren"] {
        assert_eq!(encore[who].0, band[who].0);
        assert!(encore[who].2 && !encore[who].1.starts_with("band_"), "{who} joined the fight: {:?}", encore[who]);
    }
}
