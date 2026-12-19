//! The story's reward for the first victory over the Barrow King: his bomb
//! bag and two of his bombs, behind the grave goods grille in the royal tomb
//! (the grille opens when he falls).

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};

const FLOOR: f32 = 432.0;

fn count(sim: &mut ambition_app::Platformer2dSimHarness, id: &str) -> u32 {
    let world = sim.world_mut();
    let catalog = ambition_platformer2d::items::item_catalog(world).clone();
    let item = catalog.item_by_id(id).unwrap_or_else(|| panic!("items.ron has {id}"));
    world.resource::<ambition_platformer2d::items::OwnedItems>().count(item)
}

#[test]
fn scout_takes_the_kings_bomb_bag_and_two_bombs() {
    let mut sim = fixed_60hz_room_sim("intro_barrow_royal_tomb");
    sim.step_n(base(), 20);
    assert_eq!(count(&mut sim, "bombbag"), 0, "control: no bag yet");
    let bombs = count(&mut sim, "bomb");
    let half = sim.observation().player_size.1 / 2.0;
    for x in [1286.0, 1319.0, 1339.0] {
        sim.teleport_player((x, FLOOR - half));
        sim.step_n(base(), 12);
    }
    assert_eq!(count(&mut sim, "bombbag"), 1, "the bag is Scout's");
    assert_eq!(count(&mut sim, "bomb"), (bombs + 2).min(9), "and the two bombs beside it");
}
