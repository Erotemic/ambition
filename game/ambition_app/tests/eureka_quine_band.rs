#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::{
    engine_core::BodyKinematics,
    actors::body::{life::Life, performance::PlayingItem, seating::FurnitureUse},
    characters::actor::CharacterForm,
    held_items::{GroundItem, ItemCustody},
    sprite_sheet::character::PinnedRow,
    time::{DayClock, DayCycle},
};
use bevy::prelude::{Entity, World};

/// Who plays, the row they play in, and what they pick up for it.
const QUINE: [(&str, &str, Option<&str>); 4] = [
    ("npc_quine_freddy", "band_vocals", Some("quine_microphone")),
    ("npc_quine_brian_maybe", "band_guitar", Some("quine_guitar")),
    ("npc_quine_john_beacon", "band_bass", Some("quine_bass")),
    ("npc_quine_roger_tailor", "band_drums", None),
];

fn member(world: &mut World, name: &str) -> Entity {
    world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == name).unwrap().0
}

fn item(world: &mut World, id: &str) -> Entity {
    world.query::<(Entity, &GroundItem)>().iter(world).find(|(_, item)| item.spec.id.as_str() == id).unwrap().0
}

/// Quine plays the evening set at QED Studios after the six o'clock news.
/// At ten each player puts the instrument down and leaves the stage.
#[test]
fn quine_plays_the_evening_set_then_puts_the_instruments_down() {
    let mut sim = fixed_60hz_room_sim("eureka_qed_studios");
    let cycle = *sim.world().resource::<DayCycle>();
    *sim.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 20.9);
    sim.step(base());
    let band = QUINE.map(|(name, row, held)| {
        let world = sim.world_mut();
        (member(world, name), row, held.map(|id| item(world, id)))
    });
    let report = |world: &World| {
        for (body, ..) in band {
            eprintln!("{:?}", world.get::<Life>(body));
        }
    };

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
    if !together {
        report(sim.world());
    }
    assert!(together, "The four must play together");

    // Do not move the clock here: a seated player counts the time it has sat.
    let finished = (0..4200).any(|_| {
        sim.step(base());
        let world = sim.world();
        band.iter().all(|&(body, _, held)| {
            world.get::<PlayingItem>(body).is_none()
                && world.get::<FurnitureUse>(body).is_none()
                && held.is_none_or(|held| world.get::<ItemCustody>(held).unwrap().in_world())
        })
    });
    if !finished {
        report(sim.world());
    }
    assert!(finished, "The set must end with every instrument back on the stage");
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
