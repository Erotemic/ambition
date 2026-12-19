//! Temper's health plates (`ambition_content::health_plates`): each plate in
//! the bag raises a player body's pool by 10 over its catalog pool, and
//! fills the room it adds.

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};

fn pool(sim: &mut ambition_app::Platformer2dSimHarness) -> (i32, i32) {
    let player = crate::common::walk::the_player(sim.world_mut());
    let health = sim.world().get::<ambition_platformer2d::characters::actor::BodyHealth>(player).expect("the player has health").health;
    (health.current, health.max)
}

#[test]
fn a_health_plate_raises_the_pool_and_fills_it() {
    let mut sim = fixed_60hz_room_sim("hobford_gate_goods");
    sim.step_n(base(), 20);
    let (current, max) = pool(&mut sim);
    assert_eq!(current, max, "control: a full pool");
    {
        let world = sim.world_mut();
        let catalog = ambition_platformer2d::items::item_catalog(world).clone();
        let plate = catalog.item_by_id("healthplate").expect("items.ron has the plate");
        world.resource_mut::<ambition_platformer2d::items::OwnedItems>().grant(&catalog, plate, 1);
    }
    sim.step_n(base(), 4);
    assert_eq!(pool(&mut sim), (max + 10, max + 10), "one plate: ten more, filled");
}
