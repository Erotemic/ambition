//! The residents of a town fight with their own moves when it is attacked.
//!
//! - A raider strikes a resident: the others who see it join, in a street
//!   that is not marked `dangerous`.
//! - Each defender swings a move of its own kit, at the raider only.
//! - They go back to their own day when the raider is gone.
//! - The player's blow on a resident does not raise the town.

#![cfg(feature = "rl_sim")]

use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::actor::ActorFaction;
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::components::{ActorAggression, ActorDisposition, ActorTarget, Grudge};
use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
use ambition_platformer2d::combat::moveset::{ActorMoveset, MeleeSwingQuery, MovePlayback};
use ambition_platformer2d::damage::wounds::WoundedBy;
use ambition_platformer2d::engine_core::{Aabb, BodyKinematics, Vec2};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::Entity;
use std::collections::BTreeSet;

const STREET: &str = "intro_hobford";

fn residents(sim: &mut Platformer2dSimHarness) -> Vec<(Entity, String, Vec2)> {
    let world = sim.world_mut();
    let mut bodies = world.query::<(Entity, &CharacterForm, &ActorFaction, &BodyKinematics, &BodyHealth)>();
    let mut here: Vec<_> = bodies
        .iter(world)
        .filter(|(_, _, faction, _, health)| **faction == ActorFaction::Npc && health.alive())
        .map(|(body, form, _, kin, _)| (body, form.id().to_owned(), kin.pos))
        .collect();
    here.sort_by(|a, b| a.2.x.total_cmp(&b.2.x));
    here
}

/// One blow of `attacker` that lands on `victim`.
fn strike(sim: &mut Platformer2dSimHarness, attacker: Entity, victim: Entity) {
    let at = sim.world().get::<BodyKinematics>(victim).unwrap().pos;
    sim.world_mut().write_message(HitEvent {
        origin: None,
        properties: Default::default(),
        contact: None,
        volume: Aabb::new(at, Vec2::splat(16.0)).into(),
        pieces: Vec::new(),
        damage: 1,
        source: HitSource::Melee,
        attacker: Some(attacker),
        room: None,
        target: HitTarget::Body(victim),
        mode: HitMode::Knockback,
        knockback: None,
        status: None,
        ignored_targets: Vec::new(),
        strike_sfx: None,
        attacker_move_instance: None,
    });
}

fn a_street_with_people() -> (Platformer2dSimHarness, Vec<(Entity, String, Vec2)>) {
    let mut sim = fixed_60hz_room_sim(STREET);
    sim.step_n(base(), 60);
    let people = residents(&mut sim);
    eprintln!("TOWN {STREET}: {:?}", people.iter().map(|(_, id, at)| (id, at.x as i32, at.y as i32)).collect::<Vec<_>>());
    assert!(people.len() >= 3, "a street with people: {people:?}");
    (sim, people)
}

fn defenders(sim: &Platformer2dSimHarness, people: &[(Entity, String, Vec2)], foe: Entity) -> BTreeSet<Entity> {
    people
        .iter()
        .map(|(body, ..)| *body)
        .filter(|body| sim.world().get::<ActorAggression>(*body).is_some_and(|aggression| aggression.grudge == Some(Grudge::Body(foe))))
        .collect()
}

#[test]
fn neighbours_defend_a_resident_with_their_own_moves_and_go_back_to_their_day() {
    let (mut sim, people) = a_street_with_people();
    // Put two more neighbours at the market: how many are there at the hour of
    // the test is their day's business, and this is about a town, not a pair.
    for (who, x) in [("npc_hobford_gherkin", 900.0), ("npc_hobford_agnes", 940.0)] {
        let (body, ..) = people.iter().find(|(_, id, _)| id == who).expect("a neighbour");
        sim.world_mut().get_mut::<BodyKinematics>(*body).unwrap().pos.x = x;
    }
    sim.step_n(base(), 2);
    // Between the trader and the smith. A civilian keeps the fight near home
    // (`hobford_civilian_defender`: 200 px).
    let (victim, _, at) = people.iter().find(|(_, id, _)| id == "npc_valley_trader").expect("the trader's stall").clone();
    sim.spawn_enemy_character_at(
        "raider", "Raider", (at.x + 90.0, at.y - 60.0), (30.0, 60.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom("combatant".to_string()),
        "npc_lab_raider",
    );
    let raider = {
        let world = sim.world_mut();
        let mut forms = world.query::<(Entity, &CharacterForm)>();
        forms.iter(world).find(|(_, form)| form.id() == "npc_lab_raider").map(|(body, _)| body).expect("a raider")
    };
    strike(&mut sim, raider, victim);
    sim.step_n(base(), 2);
    let joined: BTreeSet<Entity> = defenders(&sim, &people, raider).into_iter().filter(|body| *body != victim).collect();
    assert!(!joined.is_empty(), "a neighbour joins at the first blow");

    let mut swung = BTreeSet::new();
    let up = |sim: &Platformer2dSimHarness, body: Entity| sim.world().get::<BodyHealth>(body).is_some_and(|health| health.alive());
    // The raider fights on with its own moves.
    for _ in 0..60 * 30 {
        if !up(&sim, raider) {
            break;
        }
        sim.step(base());
        let world = sim.world_mut();
        let mut swings = world.query::<(MeleeSwingQuery, Option<&MovePlayback>, &ActorMoveset, &ActorTarget)>();
        for body in &joined {
            let Ok((swing, playback, kit, target)) = swings.get(world, *body) else { continue };
            if swing.swing().is_none() {
                continue;
            }
            assert_eq!(target.entity, Some(raider), "a defender swings at the raider");
            if let Some(playback) = playback {
                assert!(kit.0.moves.iter().any(|spec| spec.id == playback.spec.id), "`{}` is its own move", playback.spec.id);
                swung.insert(*body);
            }
        }
    }
    let world = sim.world();
    let record = world.get::<WoundedBy>(raider).cloned();
    let hit = joined.iter().filter(|body| record.as_ref().is_some_and(|record| world.get::<SimId>(**body).is_some_and(|id| record.by(id)))).count();
    let standing = people.iter().filter(|(body, ..)| up(&sim, *body)).count();
    eprintln!("TOWN joined {} swung {} hit {hit} standing {standing} of {}, raider up {}", joined.len(), swung.len(), people.len(), up(&sim, raider));
    assert!(!swung.is_empty() && hit > 0, "they fight with their own moves, and hit");
    assert!(!up(&sim, raider), "one raider does not take the town");
    assert!(standing + 1 >= people.len(), "the town pays little for one raider");

    sim.step_n(base(), 60 * 5);
    for body in joined.into_iter().filter(|body| up(&sim, *body)).collect::<Vec<_>>() {
        assert_eq!(sim.world().get::<ActorDisposition>(body).copied(), Some(ActorDisposition::Peaceful), "back to its own day");
    }
}

#[test]
fn a_blow_of_the_player_does_not_raise_the_town() {
    let (mut sim, people) = a_street_with_people();
    let player = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap()
    };
    let (victim, _, at) = people[people.len() / 2].clone();
    sim.teleport_player((at.x + 40.0, at.y));
    strike(&mut sim, player, victim);
    sim.step_n(base(), 30);
    let angry: Vec<_> = defenders(&sim, &people, player).into_iter().filter(|body| *body != victim).collect();
    assert!(angry.is_empty(), "{} neighbours came for the player", angry.len());
}
