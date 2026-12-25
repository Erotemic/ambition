//! Each character of Ambition swims, unless its file says that it drowns, and
//! none says so. A body that drowns dies of it; it does not stand in the water
//! for good.
//!
//! See `docs/systems/swimming.md`.

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim, scenario::Scenario};
use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::characters::prepared::PreparedCharacterRegistry;
use ambition_platformer2d::combat::HitSource;
use ambition_platformer2d::damage::{BodyHitResolution, BodyHitResolved};
use ambition_platformer2d::engine_core::{self as ae, AbilityBase, BodyKinematics};
use bevy::ecs::message::Messages;
use bevy::prelude::Entity;

fn wearing(sim: &mut Platformer2dSimHarness, id: &str) -> Vec<Entity> {
    let world = sim.world_mut();
    let mut found: Vec<Entity> =
        world.query::<(Entity, &CharacterForm)>().iter(world).filter(|(_, form)| form.id() == id).map(|(body, _)| body).collect();
    found.sort();
    found
}

fn at(sim: &Platformer2dSimHarness, body: Entity) -> ae::Vec2 {
    sim.world().get::<BodyKinematics>(body).expect("a live body").pos
}

fn wet(sim: &Platformer2dSimHarness, body: Entity) -> bool {
    sim.world().get::<ae::BodyEnvironmentContact>(body).is_some_and(|contact| contact.water.is_some())
}

fn put(sim: &mut Platformer2dSimHarness, body: Entity, pos: ae::Vec2) {
    let mut kin = sim.world_mut().get_mut::<BodyKinematics>(body).expect("a live body");
    (kin.pos, kin.vel) = (pos, ae::Vec2::ZERO);
}

#[test]
fn no_character_of_ambition_drowns() {
    let sim = fixed_60hz_room_sim("npc_review_kappa");
    let registry = sim.world().resource::<PreparedCharacterRegistry>();
    let mut asked = 0;
    let mut drown = Vec::new();
    for (id, prepared) in registry.iter().filter(|(_, prepared)| prepared.provider.as_str() == "ambition") {
        asked += 1;
        if !prepared.actor_abilities.swim {
            drown.push(id.to_string());
        }
    }
    assert!(asked > 300, "the cast is registered: {asked}");
    assert!(drown.is_empty(), "who drowns is Jon's choice: {drown:?}");
}

/// The animals that stood still in their pools, each in its own room.
#[test]
fn the_water_animals_move_in_their_rooms() {
    for (room, animal, count) in [
        ("history_dong_son", "saltwater_crocodile", 1),
        ("history_angkor", "saltwater_crocodile", 1),
        ("history_budj_bim", "kooyang", 1),
        ("history_nan_madol", "coral_crab", 2),
    ] {
        let mut sim = fixed_60hz_room_sim(room);
        sim.step_n(base(), 20);
        let bodies = wearing(&mut sim, animal);
        assert_eq!(bodies.len(), count, "{room}");
        for body in bodies {
            let first = at(&sim, body);
            assert!(wet(&sim, body), "premise: the {animal} of {room} is in water at {first:?}");
            // It lies in wait until it sees somebody.
            sim.teleport_player((first.x - 180.0, 540.0));
            let mut furthest = 0.0_f32;
            for _ in 0..60 * 8 {
                sim.step(base());
                furthest = furthest.max((at(&sim, body).x - first.x).abs());
            }
            assert!(furthest > 24.0, "the {animal} of {room} moved {furthest} px");
            assert!(sim.world().get::<BodyHealth>(body).unwrap().alive(), "{animal} of {room}");
        }
    }
}

/// The causes of the killing hits on `body` over `ticks`.
fn deaths(sim: &mut Platformer2dSimHarness, body: Entity, ticks: usize) -> Vec<HitSource> {
    let mut read = sim.world().resource::<Messages<BodyHitResolved>>().get_cursor_current();
    let mut out = Vec::new();
    for _ in 0..ticks {
        sim.step(base());
        out.extend(
            read.read(sim.world().resource::<Messages<BodyHitResolved>>())
                .filter(|hit| hit.body == body && matches!(hit.resolution, BodyHitResolution::Damaged { died: true, .. }))
                .map(|hit| hit.source),
        );
    }
    out
}

#[test]
fn a_body_that_cannot_swim_drowns_once() {
    let mut sim = fixed_60hz_room_sim("history_dong_son");
    sim.step_n(base(), 20);
    let body = wearing(&mut sim, "saltwater_crocodile")[0];
    assert_eq!(deaths(&mut sim, body, 60), [], "control: it swims, and lives");
    sim.world_mut().get_mut::<AbilityBase>(body).unwrap().abilities.swim = false;
    assert_eq!(deaths(&mut sim, body, 60 * 3), [HitSource::Drowned]);
    assert!(!sim.world().get::<BodyHealth>(body).is_some_and(|health| health.alive()), "it is dead");
}

/// The channel of `history_dong_son`: 48 px deep, with a wall at each side.
const CHANNEL: (f32, f32) = (1300.0, 1720.0);
const BANK_TOP: f32 = 568.0;

/// An enemy that chases the player gets out of the water it fell into.
#[test]
fn a_chasing_enemy_climbs_out_of_the_water() {
    let mut sim = fixed_60hz_room_sim("npc_review_kappa");
    sim.step_n(base(), 20);
    let half = 20.0;
    sim.teleport_player((480.0, 370.0));
    sim.spawn_enemy_character_at(
        "fell_in",
        "Tiger",
        (800.0, 400.0 - half - 2.0),
        (24.0, half),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom("tiger".to_string()),
        "tiger",
    );
    sim.step_n(base(), 3);
    let tiger = wearing(&mut sim, "tiger")[0];
    assert!(wet(&sim, tiger), "premise: it is in the shallows at {:?}", at(&sim, tiger));
    let out = (0..60 * 10).any(|_| {
        sim.step(base());
        !wet(&sim, tiger)
    });
    assert!(out, "the tiger is still in the shallows at {:?}", at(&sim, tiger));

    let mut sim = fixed_60hz_room_sim("history_dong_son");
    sim.step_n(base(), 20);
    let tiger = wearing(&mut sim, "tiger")[0];
    let half = sim.world().get::<BodyKinematics>(tiger).unwrap().size().y * 0.5;
    put(&mut sim, tiger, ae::Vec2::new(CHANNEL.1 - 120.0, BANK_TOP + 48.0 - half - 1.0));
    sim.teleport_player((CHANNEL.1 + 120.0, BANK_TOP - 26.0));
    sim.step_n(base(), 2);
    assert!(wet(&sim, tiger), "premise: the tiger is in the channel at {:?}", at(&sim, tiger));
    let out = (0..60 * 10).any(|_| {
        sim.step(base());
        !wet(&sim, tiger) && at(&sim, tiger).x > CHANNEL.1
    });
    assert!(out, "the tiger is still in the channel at {:?}", at(&sim, tiger));
}

/// A companion goes after its leader through water too wide to jump. The
/// channel is not deep, so a hop can end the way out: the graph tests have the
/// deep pool (`a_swimmer_crosses_a_pool_and_leaves_it_at_a_bank`).
#[test]
fn a_companion_follows_over_a_pool() {
    let mut scene = Scenario::in_room("history_dong_son");
    scene.sim.step_n(base(), 20);
    let friend = wearing(&mut scene.sim, "npc_history_drum_caster")[0];
    let half = scene.sim.world().get::<BodyKinematics>(friend).unwrap().size().y * 0.5;
    put(&mut scene.sim, friend, ae::Vec2::new(CHANNEL.0 - 60.0, BANK_TOP - half - 1.0));
    scene.sim.teleport_player((CHANNEL.1 + 160.0, BANK_TOP - 26.0));
    scene.run("actor.follow npc_history_drum_caster player goes_on_its_way").unwrap();
    let mut swam = false;
    let over = (0..60 * 25).any(|_| {
        scene.sim.step(base());
        swam |= wet(&scene.sim, friend);
        at(&scene.sim, friend).x > CHANNEL.1 && !wet(&scene.sim, friend)
    });
    assert!(over, "the friend is at {:?}", at(&scene.sim, friend));
    assert!(swam, "it went through the water");
}
