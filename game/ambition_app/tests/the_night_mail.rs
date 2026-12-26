//! The night mail: Nell's job at the capital's terminus, alone or with Galwah.
//! The fight itself is that of `the_fight_on_the_train.rs`.

#![cfg(feature = "rl_sim")]

use crate::common::base;
use crate::the_gate_network::{room_with, save};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::authored_logic::{AuthoredArg, AuthoredAsk, CommandId, RunAuthoredCommand};
use ambition_platformer2d::characters::actor::{BodyHealth, BodyWallet, CharacterForm};
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::{Entity};

const TERMINUS: &str = "frontier_capital_terminus";
const TRAIN: &str = "frontier_night_mail";
const OUTLAWS: [&str; 2] = ["one_armed_bandit", "multi_armed_bandit"];

fn run(sim: &mut Platformer2dSimHarness, command: &str, args: Vec<AuthoredArg>) {
    let ask = AuthoredAsk::new("test", "night_mail");
    sim.world_mut().write_message(RunAuthoredCommand::new(CommandId::new("wallet", command), args, ask));
    sim.step_n(base(), 2);
}

fn aboard(with_galwah: bool) -> Platformer2dSimHarness {
    let mut story = crate::the_western_fights_can_be_won::story_at("west.the_part_is_clean", &[]);
    story.set_flag("west_mail_agreed", true);
    story.set_flag("west_mail_with_galwah", with_galwah);
    let mut sim = room_with(TERMINUS, story);
    until(&mut sim, 20, "the train leaves", |sim| sim.observation().active_room == TRAIN);
    sim.step_n(base(), 30);
    sim
}

fn until(sim: &mut Platformer2dSimHarness, seconds: u32, what: &str, holds: impl Fn(&mut Platformer2dSimHarness) -> bool) {
    for _ in 0..60 * seconds {
        if holds(sim) {
            return;
        }
        sim.step(base());
    }
    panic!("{what}: not in {seconds} s, in `{}`", sim.observation().active_room);
}

fn standing(sim: &mut Platformer2dSimHarness, who: &str) -> Vec<Entity> {
    let world = sim.world_mut();
    world.query::<(Entity, &CharacterForm, &BodyHealth)>().iter(world)
        .filter(|(_, form, health)| form.id() == who && health.alive()).map(|(body, ..)| body).collect()
}

/// Galwah comes too and fights. The mail is won when the outlaws are down, the
/// two are back at the terminus in the morning, and he goes home.
#[test]
fn galwah_comes_along_and_the_mail_comes_in() {
    let mut sim = aboard(true);
    let galwah = standing(&mut sim, "npc_galwah");
    assert_eq!(galwah.len(), 1, "Galwah is on the train");
    let start = sim.world().get::<BodyKinematics>(galwah[0]).unwrap().pos.x;
    sim.step_n(base(), 60 * 3);
    let now = sim.world().get::<BodyKinematics>(galwah[0]).unwrap().pos.x;
    assert!(now - start > 250.0, "the car carries him: {start} to {now}");
    // The fight has its own test: here the outlaws are gone.
    for who in OUTLAWS {
        for outlaw in standing(&mut sim, who) {
            sim.world_mut().despawn(outlaw);
        }
    }
    until(&mut sim, 25, "they come in", |sim| sim.observation().active_room == TERMINUS);
    let data = save(&mut sim);
    assert!(data.flag("west_mail_won") && !data.flag("west_mail_running") && !data.flag("west_mail_held_out"));
    until(&mut sim, 5, "Galwah goes home", |sim| !save(sim).flag("west_mail_with_galwah"));
    assert!(standing(&mut sim, "npc_galwah").is_empty(), "he is not at the terminus");
}

#[test]
fn a_fall_ends_at_copper_flats_and_nell_sends_scout_again() {
    let mut sim = aboard(false);
    for _ in 0..60 * 12 {
        if sim.observation().active_room == "frontier_belt" { break }
        sim.step(AgentAction { move_x: -1.0, ..base() });
    }
    assert_eq!(sim.observation().active_room, "frontier_belt", "Scout lands by the line");
    sim.step_n(base(), 60);
    let data = save(&mut sim);
    assert!(data.flag("west_mail_fell") && !data.flag("west_mail_running") && !data.flag("west_mail_won"));
}

/// Her pay goes in the purse of the player who talks to her.
#[test]
fn a_bounty_goes_in_the_purse() {
    use ambition_platformer2d::platformer::sim_id::SimId;
    let mut sim = room_with(TERMINUS, Default::default());
    let world = sim.world_mut();
    let (me, id, before) = {
        let (me, id, purse) = world.query_filtered::<(Entity, &SimId, &BodyWallet), PrimaryPlayerOnly>().single(world).unwrap();
        (me, id.clone(), purse.balance)
    };
    run(&mut sim, "pay", vec![AuthoredArg::Reference(id), AuthoredArg::Number(60.0)]);
    assert_eq!(sim.world().get::<BodyWallet>(me).unwrap().balance, before + 60);
}
