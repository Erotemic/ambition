//! The script of `docs/recipes/awarding-an-item.md` awards its item when the
//! placed enemy it names is defeated. The test runs the recipe's own text.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::extension::ExtensionFaults;
use ambition_platformer2d::items::{test_item, OwnedItems};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::{Entity, With};

const RECIPE: &str = include_str!("../../../docs/recipes/awarding-an-item.md");

fn the_named_enemy(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    world.query_filtered::<(Entity, &SimId), With<BodyHealth>>().iter(world)
        .find(|(_, id)| id.as_str().ends_with("EnemySpawn-0140"))
        .expect("the enemy the recipe names").0
}

fn defeat(sim: &mut Platformer2dSimHarness, enemy: Entity) {
    let world = sim.world_mut();
    let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    let volume = world.get::<BodyKinematics>(enemy).unwrap().aabb().into();
    world.write_message(HitEvent { status: None,
        origin: None, properties: Default::default(), contact: None, pieces: Vec::new(), strike_sfx: None,
        volume, damage: 999, source: HitSource::Contact, attacker: Some(player), room: None,
        target: HitTarget::Body(enemy), mode: HitMode::Knockback, knockback: None, ignored_targets: Vec::new(),
        attacker_move_instance: None,
    });
}

#[test]
fn the_recipe_awards_an_item_for_a_defeated_enemy() {
    let script = RECIPE.split("```rhai\n").nth(1).and_then(|rest| rest.split("```").next()).expect("the recipe has a script");
    let path = std::env::temp_dir().join(format!("ambition_award_{}.rhai", std::process::id()));
    std::fs::write(&path, script).unwrap();
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("basement_enemies").with_extension_module_files(vec![path.clone()]),
    ).unwrap();
    sim.world_mut().insert_resource(OwnedItems::default());
    sim.rebase_rollback_history().unwrap();
    sim.step_n(AgentAction::default(), 20);
    let owned = |sim: &Platformer2dSimHarness| sim.world().resource::<OwnedItems>().count(test_item("manacell"));
    assert_eq!(owned(&sim), 0, "nothing is awarded for coming in");

    let enemy = the_named_enemy(&mut sim);
    defeat(&mut sim, enemy);
    sim.step_n(AgentAction::default(), 30);
    assert!(sim.world().get::<BodyHealth>(enemy).is_none_or(|health| !health.alive()), "the premise: it is defeated");
    assert_eq!(owned(&sim), 1, "one defeat, one award");
    assert_eq!(sim.world().resource::<ExtensionFaults>().total, 0);
    let _ = std::fs::remove_file(path);
}

/// The other road, with no script: the drops a placement's `reward` puts on an
/// ordinary enemy fall where it is defeated, and Scout picks the item up.
#[test]
fn an_ordinary_enemy_drops_the_item_it_awards() {
    use ambition_platformer2d::combat::components::DefeatDrops;
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options("basement_enemies")).unwrap();
    sim.world_mut().insert_resource(OwnedItems::default());
    sim.step_n(AgentAction::default(), 20);
    let enemy = the_named_enemy(&mut sim);
    sim.world_mut().entity_mut(enemy).insert(DefeatDrops {
        source: "EnemySpawn-0140".into(), ability: Some("shuriken".into()), ..Default::default()
    });
    let at = sim.world().get::<BodyKinematics>(enemy).unwrap().pos;
    defeat(&mut sim, enemy);
    sim.step_n(AgentAction::default(), 2);
    let owned = |sim: &Platformer2dSimHarness| sim.world().resource::<OwnedItems>().count(test_item("shuriken"));
    assert_eq!(owned(&sim), 0, "it falls; it is not in the bag yet");
    sim.teleport_player((at.x, at.y));
    sim.step_n(AgentAction::default(), 5);
    assert_eq!(owned(&sim), 1, "Scout picks it up");
}
