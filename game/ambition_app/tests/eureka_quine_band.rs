#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::{
    engine_core::BodyKinematics,
    lives::{life::Life, performance::PlayingItem},
    characters::actor::CharacterForm,
    held_items::GroundItem,
    time::{DayClock, DayCycle},
};
use bevy::prelude::{Entity, World};

fn member(world: &mut World, name: &str) -> Entity {
    world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == name).unwrap().0
}

fn item(world: &mut World, id: &str) -> Entity {
    world.query::<(Entity, &GroundItem)>().iter(world).find(|(_, item)| item.spec.id.as_str() == id).unwrap().0
}

/// A player can leave the bass anywhere in the studio, and its place is saved.
/// John fetches it, and plays at his own station.
#[test]
fn john_fetches_a_bass_that_lies_away_from_the_stage() {
    let mut sim = fixed_60hz_room_sim("eureka_qed_studios");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 19.1);
    sim.step(base());
    let world = sim.world_mut();
    let (john, bass) = (member(world, "npc_quine_john_beacon"), item(world, "quine_bass"));
    let mut lying = world.get_mut::<BodyKinematics>(bass).unwrap();
    let stage = lying.pos.x;
    lying.pos.x -= 260.0;

    let plays = (0..3000).any(|_| {
        sim.step(base());
        sim.world().get::<PlayingItem>(john).is_some_and(|item| item.playing_at() == Some("quine_stage_bass"))
    });
    let world = sim.world();
    assert!(plays, "John must fetch the bass and play: {:?}", world.get::<Life>(john));
    let at = world.get::<BodyKinematics>(john).unwrap().pos.x;
    assert!((at - stage).abs() < 40.0, "He plays at x {at}, not at his station near {stage}");
}
