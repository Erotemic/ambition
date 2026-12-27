//! A press to talk to a sleeper wakes them. They get up, and the talk opens by
//! itself when they are up (Jon, 2026-12-26, as in Skyrim).

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::AmbitionSim as _;
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::conversation::ActiveConversation;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::sprite_sheet::character::PinnedRow;
use bevy::prelude::Entity;

use crate::common::{base, fixed_60hz_room_options};

const SLEEPER: &str = "npc_hobford_goose";

/// The row the sleeper is held in, and where they are, when they are in the room.
fn in_the_room(sim: &mut Platformer2dSimHarness) -> Option<(Entity, String, Vec2)> {
    let world = sim.world_mut();
    let mut cast = world.query::<(Entity, &CharacterForm, Option<&PinnedRow>, &BodyKinematics)>();
    let (body, _, row, kin) = cast.iter(world).find(|(_, form, ..)| form.id() == SLEEPER)?;
    Some((body, row.and_then(|row| row.rows.first().cloned()).unwrap_or_default(), kin.pos))
}

fn sleeper(sim: &mut Platformer2dSimHarness) -> (Entity, String, Vec2) {
    in_the_room(sim).expect("Goose is home")
}

fn talks(sim: &Platformer2dSimHarness, body: Entity) -> bool {
    sim.world().resource::<ActiveConversation>().holds(body)
}

/// Goose sleeps in his cottage, and Scout stands beside him.
fn beside_a_sleeper() -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("intro_millstream").with_start_hour(22.1))
        .expect("the mill boots");
    sim.step_n(base(), 30);
    crate::common::world::arrive_in(sim.app_mut(), "millstream_goose_cottage");
    for _ in 0..7200 {
        sim.step(base());
        let Some((_, row, at)) = in_the_room(&mut sim) else { continue };
        if row == "sleep" {
            sim.teleport_player((at.x, at.y));
            sim.step_n(base(), 20);
            return sim;
        }
    }
    panic!("Goose did not go to bed");
}

fn press(sim: &mut Platformer2dSimHarness) {
    sim.step(AgentAction { interact: true, interact_held: true, ..base() });
}

#[test]
fn one_press_wakes_a_sleeper_and_the_talk_opens_when_they_are_up() {
    let mut sim = beside_a_sleeper();
    press(&mut sim);
    let mut rows: Vec<String> = Vec::new();
    let opened = (0..90).find(|_| {
        sim.step(base());
        let (body, row, _) = sleeper(&mut sim);
        let open = talks(&sim, body);
        if !open && rows.last() != Some(&row) {
            rows.push(row);
        }
        open
    });
    assert!(rows.contains(&"wake".to_string()), "they were not seen to get up: {rows:?}");
    let opened = opened.unwrap_or_else(|| panic!("the talk did not open: {rows:?}"));
    assert!(opened >= 30, "the talk opened after {opened} ticks, before they were up");
    sim.step_n(base(), 30);
    let (body, row, _) = sleeper(&mut sim);
    assert!(talks(&sim, body) && row != "sleep", "they talk in the row {row:?}");
}

#[test]
fn a_player_who_walks_away_gets_no_talk_and_the_sleeper_goes_back_to_bed() {
    let mut sim = beside_a_sleeper();
    press(&mut sim);
    sim.step_n(base(), 6);
    let (_, _, at) = sleeper(&mut sim);
    sim.teleport_player((at.x + 260.0, at.y));
    let mut woke = false;
    for _ in 0..600 {
        sim.step(base());
        let (body, row, _) = sleeper(&mut sim);
        assert!(!talks(&sim, body), "the talk opened with nobody beside them");
        woke |= row == "wake";
        if woke && row == "sleep" {
            return;
        }
    }
    panic!("woke: {woke}; they did not go back to bed");
}
