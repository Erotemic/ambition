#![cfg(feature = "rl_sim")]
//! The first morning in the workshop: the cart, Garrett's two questions, the
//! walk to the desk, and the talk of three there. A person who is sent starts
//! at once and does not stop on the way.
//!
//! `AMBITION_OPENING_REVIEW=DIR` films it (`common::opening_review`).

use ambition_platformer2d::actors::body::furniture::FurnitureUse;
use ambition_platformer2d::engine_core::BodyKinematics;
use bevy::prelude::*;

use super::the_opening_is_played_to_the_inn::workshop;
use crate::alices_reading_reaches_bob::{answer, converse_walked, dialog_active, hurry_unseen_travelers, npc, run_line, tap, wait_for_the_greeting};

/// Press through the scene at the cart, and answer Garrett's first questions.
fn the_first_questions(app: &mut App, choices: &[&str]) {
    for frame in 0..1800 {
        // The scene shows its own line in the same box as a talk.
        let scene = app.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>().is_playing();
        if !scene && dialog_active(app) { break; }
        if scene && frame % 20 == 0 { tap(app, KeyCode::Space) } else { app.update() }
    }
    answer(app, "npc_creator", choices, &[]);
}

/// The ticks before the walk starts, its longest stop, and its whole length.
fn send(app: &mut App, who: Entity, mark: &str) -> (usize, usize, usize) {
    run_line(app, &format!("actor.walk_to npc_creator {mark} goes_on_its_way"));
    let (mut start, mut stop, mut longest, mut last) = (None, 0, 0, 0);
    let from = app.world().get::<BodyKinematics>(who).unwrap().pos;
    for tick in 0..900 {
        app.update();
        let kin = *app.world().get::<BodyKinematics>(who).unwrap();
        if kin.vel.length() > 8.0 {
            start.get_or_insert(tick);
            longest = longest.max(stop);
            stop = 0;
            last = tick;
        } else if start.is_some() {
            stop += 1;
        }
    }
    let to = app.world().get::<BodyKinematics>(who).unwrap().pos;
    eprintln!("[sent] to {mark}: {from:.0} -> {to:.0}, starts after {start:?}, longest stop {longest}, walks until {last}");
    (start.unwrap_or(usize::MAX), longest, last)
}

#[test]
#[ignore = "dev check: run when you change how a sent person walks, or the workshop's ground"]
fn garrett_starts_at_once_when_he_is_sent() {
    let mut app = workshop(false);
    the_first_questions(&mut app, &["I'm a robot.", "No.", "No.", "Ignore Garrett.", "Ignore Garrett again."]);
    let garrett = npc(&mut app, "npc_creator");
    let mut faults = Vec::new();
    // Alice's visit gives him other work.
    run_line(&mut app, "world.set_flag alice_left_workshop true");
    for mark in ["intro_writing_station", "intro_practice_station", "intro_bench_station", "intro_practice_station", "intro_writing_station"] {
        let (start, longest, _) = send(&mut app, garrett, mark);
        if start > 12 { faults.push(format!("he starts {start} ticks after he is sent to {mark}")); }
        if longest > 12 { faults.push(format!("he stops for {longest} ticks on the way to {mark}")); }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
#[ignore = "dev check: film the first morning when you change its staging"]
fn the_first_morning_is_played_from_the_cart_to_the_desk() {
    let mut app = workshop(false);
    hurry_unseen_travelers(&mut app);
    the_first_questions(&mut app, &["I'm a robot.", "Yes.", "Ignore Garrett.", "Ignore Garrett again."]);
    wait_for_the_greeting(&mut app);
    let (garrett, alice) = (npc(&mut app, "npc_creator"), npc(&mut app, "npc_alice"));
    converse_walked(&mut app, "npc_creator", &["Not today.", "I'll stay here today.", "‹go›"]);
    for _ in 0..240 { app.update(); }
    for who in [garrett, alice] {
        assert!(app.world().get::<FurnitureUse>(who).is_some(), "both sit at the desk");
    }
    // Talk to him while he sits.
    converse_walked(&mut app, "npc_alice", &["‹go›"]);
    for _ in 0..120 { app.update(); }
}
