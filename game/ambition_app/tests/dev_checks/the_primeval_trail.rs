//! Dev checks of `crate::the_primeval_trail`: run when you change the rooms, cast or coconuts of the Primeval Trail.

#![allow(unused_imports)]

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_content::bosses::trex::{conductor_of, TREX_ID};
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::ldtk_map::LdtkProject;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::Entity;
use crate::the_primeval_trail::*;

#[test]
#[ignore = "dev check: change the rooms, cast or coconuts of the Primeval Trail"]
fn each_room_places_its_cast_and_its_coconuts() {
    for (id, cast) in CAST {
        let mut sim = room(id);
        for (kind, count) in cast {
            let here = wearing(&mut sim, kind);
            assert_eq!(here.len(), *count, "`{id}` places {count} `{kind}`; it has {here:?}");
        }
        let world = sim.world_mut();
        let mut items = world.query::<&ambition_platformer2d::held_items::GroundItem>();
        let coconuts = items.iter(world).filter(|item| item.spec.id == "coconut").count();
        assert_eq!(coconuts, 2, "`{id}` has two coconuts: to throw, and for a swallow to carry");
    }
}

