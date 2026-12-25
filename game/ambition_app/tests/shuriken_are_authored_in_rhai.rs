//! The shuriken ability uses the inventory, technique and projectile paths:
//! a straight star for each press, and one after another while the slot is
//! held.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::extension::ExtensionFaults;
use ambition_platformer2d::items::{test_item, Item, ItemEquipRequested};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::projectiles::{ProjectileEmission, ProjectileSpawnRequest};
use bevy::prelude::{Entity, Messages};

fn equip(sim: &mut Platformer2dSimHarness, item: Item) {
    ambition_platformer2d::platformer::host_intents::write_host_intent(sim.world_mut(), ItemEquipRequested {
        participant: ambition_platformer2d::characters::control::PlayerSlot(0), item,
    });
    sim.step_n(AgentAction::default(), 3);
}

fn thrown(sim: &Platformer2dSimHarness, owner: Entity) -> Vec<ProjectileSpawnRequest> {
    sim.world().resource::<Messages<ProjectileEmission>>().iter_current_update_messages()
        .filter(|shot| shot.owner == owner).map(|emission| emission.request.clone()).collect()
}

fn throwing(pressed: bool) -> AgentAction {
    AgentAction { projectile: pressed, projectile_held: true, aim_x: 1.0, ..AgentAction::default() }
}

#[test]
fn a_press_throws_one_star_and_a_hold_throws_them_one_after_another() {
    let options = crate::common::sandbox_options().with_timestep(ambition_app::TimestepMode::fixed_60hz());
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    sim.step_n(AgentAction::default(), 30);
    let world = sim.world_mut();
    let body = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    equip(&mut sim, test_item("shuriken"));

    sim.step(throwing(true));
    assert_eq!(thrown(&sim, body).len(), 1, "a star on the tick of the press");
    let mut stars = 1;
    for _ in 0..59 {
        sim.step(throwing(false));
        stars += thrown(&sim, body).len();
    }
    assert!((4..=5).contains(&stars), "one star each 0.24 s of a second's hold: {stars}");

    sim.step(AgentAction { projectile_released: true, ..AgentAction::default() });
    for _ in 0..40 {
        sim.step(AgentAction::default());
        assert!(thrown(&sim, body).is_empty(), "letting go stops it");
    }
    equip(&mut sim, test_item("fireball"));
    sim.step(throwing(true));
    assert!(thrown(&sim, body).is_empty(), "the fireball charges: it does not leave on the press");
    assert_eq!(sim.world().resource::<ExtensionFaults>().total, 0);
}
