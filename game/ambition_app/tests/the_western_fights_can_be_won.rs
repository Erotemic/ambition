//! Scout can win the fights of the Western arrival with the kit of that part
//! of the story: the sword and one jump, with no unlocked powers.
//!
//! The scenes in `cutscenes/west.ron` start and end each fight. The player
//! here is simple: it steps back from a windup, and strikes in the recovery.

#![cfg(feature = "rl_sim")]

use crate::common::base;
use crate::the_gate_network::room_with;
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::combat::moveset::MovePlayback;
use ambition_platformer2d::entity_catalog::WindowTag;
use ambition_platformer2d::dev_tools::dev_tools::EditableAbilitySet;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::session::AmbitionGameSaveData;
use bevy::prelude::Entity;

/// The save at the milestone `id`, with `facts` added.
pub(crate) fn story_at(id: &str, facts: &[&str]) -> AmbitionGameSaveData {
    let manifest = ambition_content::worlds::world_manifest();
    let vocabulary = ambition_platformer2d::ldtk_map::LdtkVocabulary::engine();
    let (rooms, _) = ambition_platformer2d::ldtk_map::LdtkProject::load_default_for_dev(&manifest)
        .unwrap()
        .to_room_parts(&manifest, &vocabulary)
        .unwrap();
    let (mut save, _) = ambition_content::start_profile::milestone_save(ambition_content::pack::shipped(), &rooms, id).unwrap();
    for fact in facts {
        save.set_flag(*fact, true);
    }
    save
}

fn has(sim: &Platformer2dSimHarness, flag: &str) -> bool {
    sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().flag(flag)
}

fn player(sim: &mut Platformer2dSimHarness) -> Entity {
    let world = sim.world_mut();
    world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).expect("one player")
}

fn body_of(sim: &mut Platformer2dSimHarness, character: &str) -> Option<Entity> {
    let world = sim.world_mut();
    let mut forms = world.query::<(Entity, &CharacterForm)>();
    forms.iter(world).find(|(_, form)| form.id() == character).map(|(body, _)| body)
}

fn health(sim: &Platformer2dSimHarness, body: Entity) -> (i32, i32) {
    sim.world().get::<BodyHealth>(body).map(|health| (health.current(), health.max())).unwrap_or_default()
}

/// The next input of the simple player against `foe`.
fn fight(sim: &Platformer2dSimHarness, me: Entity, foe: Entity, tick: u32) -> AgentAction {
    let world = sim.world();
    let (Some(mine), Some(its)) = (world.get::<BodyKinematics>(me), world.get::<BodyKinematics>(foe)) else {
        return base();
    };
    let gap = its.pos.x - mine.pos.x;
    // The sword's length: a player nearer than this is hit out of the swing.
    let reach = its.canonical_size.x * 0.5 + 50.0;
    let threat = world.get::<MovePlayback>(foe).is_some_and(|play| {
        play.spec.windows.iter().any(|window| {
            matches!(window.tag, WindowTag::Startup | WindowTag::Active) && (window.start_s..window.end_s).contains(&play.t)
        })
    });
    if threat && gap.abs() < reach + 90.0 {
        // Out of its reach; at a wall, over it.
        return AgentAction { move_x: -gap.signum(), jump: tick % 40 == 0, jump_held: tick % 40 < 16, ..base() };
    }
    if gap.abs() > reach {
        return AgentAction { move_x: gap.signum(), ..base() };
    }
    let press = tick % 20 == 0;
    AgentAction { move_x: if press { gap.signum() } else { 0.0 }, attack: press, attack_held: press, ..base() }
}

/// Fight `foe` until `over`, and give the ticks it took and the health lost.
fn fight_until(sim: &mut Platformer2dSimHarness, foe: Entity, seconds: u32, over: &str) -> Option<(u32, i32)> {
    let me = player(sim);
    let whole = health(sim, me).0;
    for tick in 0..60 * seconds {
        if has(sim, over) {
            return Some((tick, whole - health(sim, me).0));
        }
        let action = fight(sim, me, foe, tick);
        sim.step(action);
        assert!(sim.world().get::<BodyHealth>(me).is_some_and(|health| health.alive()), "Scout falls at tick {tick}, foe {:?}", health(sim, foe));
    }
    eprintln!("FIGHT not over: foe {:?}, Scout {:?}", health(sim, foe), health(sim, me));
    None
}

#[test]
fn scout_beats_papa_bear_with_the_kit_of_the_story() {
    let save = story_at("west.witnesses_wanted", &["west_witnesses_agreed", "west_warrant_read"]);
    let mut sim = room_with("frontier_capital_salvage", save);
    sim.world_mut().resource_mut::<EditableAbilitySet>().unlock_all_abilities = false;
    let baron = body_of(&mut sim, "npc_coal_bear").expect("Papa Bear counts his wagon");
    // The end of his talk (`capital_bear_live`).
    let body = {
        use ambition_platformer2d::platformer::lifecycle::LiveBodies;
        let mut ids = bevy::ecs::system::SystemState::<LiveBodies>::new(sim.world_mut());
        ids.get(sim.world()).expect("live bodies").id_of(baron).expect("he is a live body")
    };
    let character = CharacterForm::new("npc_coal_bear_elemental").character().clone();
    sim.world_mut().write_message(ambition_platformer2d::combat::wear::WearRequested { body, character });
    sim.step_n(base(), 90);
    let bear = body_of(&mut sim, "npc_coal_bear_elemental").expect("he turns the furnace up");
    let (ticks, lost) = fight_until(&mut sim, bear, 120, "west_bear_beaten").expect("he gives in");
    eprintln!("FIGHT Papa Bear: {} s, {lost} health lost, he keeps {:?}", ticks / 60, health(&sim, bear));
    assert!(ticks > 60 * 8, "he is not beaten in {} s", ticks / 60);
}

#[test]
fn scout_beats_rocq_on_the_roof_of_the_freight() {
    let mut sim = room_with("frontier_freight_tail", story_at("west.on_the_freight", &["west_rocq_fight"]));
    sim.world_mut().resource_mut::<EditableAbilitySet>().unlock_all_abilities = false;
    let rocq = body_of(&mut sim, "npc_rocq").expect("Rocq is on the roof");
    let (ticks, lost) = fight_until(&mut sim, rocq, 90, "west_rocq_fight_over").expect("the fight ends");
    let (left, whole) = health(&sim, rocq);
    eprintln!("FIGHT Rocq: {} s, {lost} health lost, he keeps {left} of {whole}", ticks / 60);
    assert!(left as f32 <= whole as f32 * 0.4, "Scout beats him back, and not his clock: {left} of {whole}");
}
