#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::{
    boss_encounter::BossConfig,
    characters::actor::BodyHealth,
    engine_core::BodyKinematics,
    extension::ExtensionFaults,
    vfx::{
        ignition::{IgnitionLook, IgnitionLooks},
        ignition_leases::IgnitionLeases,
    },
    world::scoped_rules::{DeclaredRules, RulesScope},
};
use bevy::prelude::*;

const PLACEMENT: &str = "cove.mockingbird";

fn boss(world: &mut World) -> Entity {
    world
        .query::<(Entity, &BossConfig)>()
        .iter(world)
        .find_map(|(entity, config)| (config.id == PLACEMENT).then_some(entity))
        .expect("the sky has the Mockingbird")
}

fn exercise(script: bool, rewind: bool) -> Vec<(i32, [f32; 2], [f32; 2], [f32; 2])> {
    let mut options = crate::common::fixed_60hz_room_options("mockingbird_sky");
    if script {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/ignition_threshold.rhai");
        options = options.with_extension_module_files(vec![fixture]);
    }
    if rewind {
        options = options.with_sync_test_rollback_settings(4, 12);
    }
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sky starts");
    let mut looks = IgnitionLooks::default();
    let violet = IgnitionLook {
        palette: ambition_platformer2d::vfx::ignition::FlamePalette {
            edge: [0.14, 0.02, 0.26],
            middle: [0.38, 0.08, 0.68],
            core: [0.89, 0.52, 0.92],
        },
        ..IgnitionLook::FIRE
    };
    looks.looks.insert("ignition_test.violet".into(), violet);
    sim.world_mut()
        .get_resource_or_init::<DeclaredRules<IgnitionLooks>>()
        .restate(RulesScope::UntaggedRooms, Some(looks));
    sim.teleport_player((350.0, 255.0));
    sim.step_n(AgentAction::default(), 90);

    let mut result = Vec::new();
    for (health, expected) in [
        (25, Some("fire")),
        (10, Some("ignition_test.violet")),
        (35, None),
    ] {
        let target = boss(sim.world_mut());
        sim.world_mut()
            .get_mut::<BodyHealth>(target)
            .unwrap()
            .health
            .current = health;
        if rewind {
            sim.rebase_rollback_history().unwrap();
        }
        for _ in 0..8 {
            sim.step(AgentAction::default());
            let target = boss(sim.world_mut());
            let view = sim.world().resource::<IgnitionLeases>().winner(target);
            assert_eq!(view.map(|(_, look, _)| look), expected.filter(|_| script));
            if let Some((_, "ignition_test.violet", intent)) = view {
                assert_eq!(intent.look, violet);
            }
            let kin = sim.world().get::<BodyKinematics>(target).unwrap();
            result.push((
                sim.world().get::<BodyHealth>(target).unwrap().current(),
                kin.pos.to_array(),
                kin.vel.to_array(),
                kin.canonical_size.to_array(),
            ));
        }
    }
    assert_eq!(sim.world().resource::<ExtensionFaults>().total, 0);
    if rewind {
        assert!(sim.rollback_execution_stats().unwrap().lifetime_load_runs > 0);
    }
    result
}

#[test]
fn the_boss_switches_palette_and_retracts_fire_without_changing_headless_gameplay() {
    let control = exercise(false, false);
    assert_eq!(exercise(true, false), control);
    assert_eq!(exercise(true, true), exercise(false, true));
}

#[test]
fn a_pack_prepares_ignition_and_refuses_bad_looks_and_targets() {
    use ambition_platformer2d::content::{
        compile, engine_schemas, lowered_rules, AssetsUnchecked, ContentPackDraft,
    };
    use ambition_platformer2d::vfx::ignition::SCHEMA;

    let prepared = |text: &str| {
        let draft = ContentPackDraft::from_manifest_ron(
            r#"(id: "fixture", version: "0.1.0", namespace: "fixture", sources: [
                (path: "ignition.ron", schema: "ignition_looks", version: 1),
                (path: "props.ron", schema: "prop_sheets", version: 1),
            ])"#,
            [
                ("ignition.ron".to_owned(), text.to_owned()),
                ("props.ron".to_owned(), r#"{"brazier": ()}"#.to_owned()),
            ],
        )?;
        compile(&draft, &engine_schemas(), &AssetsUnchecked)
    };
    let good = prepared(
        r#"(
        default: Some("violet"),
        looks: {"violet": (palette: (edge: (0.14, 0.02, 0.26)))},
        props: {"brazier": ()},
    )"#,
    )
    .unwrap();
    let looks = lowered_rules::<IgnitionLooks>(&good, SCHEMA).unwrap();
    assert_eq!(
        looks.resolve(None).unwrap().palette.edge,
        [0.14, 0.02, 0.26]
    );
    assert_eq!(looks.props["brazier"].intensity, 1.0);
    for (data, problem, location) in [
        (
            r#"(looks: {"overgrown": (reach: 250.0)})"#,
            "reach",
            "ignition.ron",
        ),
        (
            r#"(looks: {"same": (), "same": ()})"#,
            "Duplicate ignition name",
            "ignition.ron",
        ),
        (
            r#"(characters: {"unknown": ()})"#,
            "character `unknown`",
            "characters",
        ),
        (
            r#"(characters: {"pilot": (look: Some("missing"))})"#,
            "missing",
            "ignition.ron",
        ),
        (
            r#"(props: {"wrong_brazier": ()})"#,
            "prop sheet `wrong_brazier`",
            "props",
        ),
    ] {
        let failure = prepared(data).expect_err(data).render();
        assert!(failure.contains(problem), "{failure}");
        assert!(failure.contains(location), "{failure}");
    }
}
