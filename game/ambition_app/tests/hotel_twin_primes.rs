#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::{
    actors::body::{life::Life, seating::FurnitureUse},
    characters::actor::CharacterForm,
    held_items::{GroundItem, ItemCustody},
    sprite_sheet::character::PinnedRow,
};
use bevy::prelude::Entity;

/// Who plays, the row they play in, and what they pick up for it.
const BAND: [(&str, &str, Option<&str>); 3] = [
    ("npc_twin_perry_prime", "band_guitar", Some("twin_guitar")),
    ("npc_twin_terry_prime", "band_bass", Some("twin_bass")),
    ("npc_twin_connie_composite", "band_drums", None),
];

/// The band of room 8675309 plays in a room that no world file has: the hotel
/// makes it from a template when somebody comes in. Their stage is that room,
/// not the template.
#[test]
fn the_twin_primes_play_in_room_8675309() {
    let mut sim = fixed_60hz_room_sim("hotel/guest/8675309");
    sim.step(base());
    let band = BAND.map(|(name, row, held)| {
        let world = sim.world_mut();
        let body = world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == name).unwrap().0;
        let held = held.map(|id| world.query::<(Entity, &GroundItem)>().iter(world).find(|(_, item)| item.spec.id.as_str() == id).unwrap().0);
        (body, row, held)
    });
    let together = (0..3000).any(|_| {
        sim.step(base());
        let world = sim.world();
        band.iter().all(|&(body, row, held)| {
            world.get::<PinnedRow>(body).and_then(|pinned| pinned.rows.first()).map(String::as_str) == Some(row)
                && match held {
                    Some(held) => world.get::<ItemCustody>(held).unwrap().held_by(body),
                    None => world.get::<FurnitureUse>(body).is_some(),
                }
        })
    });
    let lives = band.map(|(body, ..)| format!("{:?}", sim.world().get::<Life>(body)));
    assert!(together, "the three must play together: {lives:#?}");
}
