#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::{
    actors::body::{life::Life, performance::PlayingItem, seating::FurnitureUse},
    characters::actor::CharacterForm,
    held_items::{GroundItem, ItemCustody},
    sprite_sheet::character::PinnedRow,
    time::{DayClock, DayCycle},
};
use bevy::prelude::{Entity, World};

const MUSICIANS: [&str; 3] = ["npc_hobford_bard_mara", "npc_hobford_bard_roan", "npc_hobford_bard_sable"];

fn musician(world: &mut World, name: &str) -> Entity {
    world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == name).unwrap().0
}

fn instrument(world: &mut World, id: &str) -> Entity {
    world.query::<(Entity, &GroundItem)>().iter(world).find(|(_, item)| item.spec.id.as_str() == id).unwrap().0
}

fn row(world: &World, body: Entity) -> Option<&str> {
    world.get::<PinnedRow>(body)?.rows.first().map(String::as_str)
}

#[test]
fn the_inn_band_plays_then_returns_the_guitar() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 21.75);
    sim.step(base());
    let [piano, drums, guitar] = MUSICIANS.map(|id| musician(sim.world_mut(), id));
    let item = instrument(sim.world_mut(), "band_guitar");
    let mut performed = false;
    for _ in 0..1600 {
        sim.step(base());
        let world = sim.world();
        if !performed && [piano, drums, guitar].map(|body| row(world, body))
            == [Some("band_piano"), Some("band_drums"), Some("band_guitar")]
        {
            assert!(world.get::<FurnitureUse>(piano).is_some());
            assert!(world.get::<FurnitureUse>(drums).is_some());
            assert!(world.get::<PlayingItem>(guitar).is_some());
            assert!(world.get::<ItemCustody>(item).unwrap().held_by(guitar));
            performed = true;
        }
        if performed && world.get::<ItemCustody>(item).unwrap().in_world()
            && world.get::<FurnitureUse>(piano).is_none() && world.get::<FurnitureUse>(drums).is_none()
        {
            assert!(world.get::<PlayingItem>(guitar).is_none());
            assert_eq!(world.get::<CharacterForm>(guitar).unwrap().id(), MUSICIANS[2]);
            return;
        }
    }
    for body in [piano, drums, guitar] {
        eprintln!("{:?}: {:?}", row(sim.world(), body), sim.world().get::<Life>(body));
    }
    panic!("The band must play together and put the guitar down. Performed together: {performed}");
}

#[test]
fn the_guitarist_can_use_the_triangle_if_the_guitar_is_gone() {
    let mut sim = fixed_60hz_room_sim("hobford_plough");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 18.0);
    sim.step(base());
    let guitar = instrument(sim.world_mut(), "band_guitar");
    sim.world_mut().despawn(guitar);
    let triangle = instrument(sim.world_mut(), "band_triangle");
    let player = musician(sim.world_mut(), MUSICIANS[2]);
    for _ in 0..1200 {
        sim.step(base());
        if row(sim.world(), player) == Some("band_triangle") {
            assert!(sim.world().get::<ItemCustody>(triangle).unwrap().held_by(player));
            return;
        }
    }
    panic!("The triangle stayed unused: {:?}", sim.world().get::<Life>(player));
}
