//! Mara Town has one pencil, and the town lends it round (quest
//! `mara_pencil`, `dialogue/sandbox/mara_town.yarn`).

use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::session::AmbitionGameSave;
use bevy::prelude::App;

use crate::alices_reading_reaches_bob::{converse, converse_without_options, the_shipped_session};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};

/// Three of Mara Voss live on the street: the clocks, the gears, the pencils.
const CLOCKS: &str = "npc_mara_voss@620";
const GEARS: &str = "npc_mara_voss@2340";
const PENCILS: &str = "npc_mara_voss@2780";
const BEHIND_HER_EAR: [&str; 2] = ["What does it say on the side?", "Which Mara?"];

fn go(app: &mut App, room: &str) {
    let body = primary_body(app);
    cross(app, body, PlayerSlot::PRIMARY, room);
}

fn flag(app: &App, id: &str) -> bool {
    app.world().resource::<AmbitionGameSave>().data().flag(id)
}

fn ask_at_the_factory(app: &mut App) {
    go(app, "mara_town");
    converse_without_options(app, "npc_mara_vance", &["‹go›"], &["Is that a pencil behind your ear?"]);
    converse(app, PENCILS, &["Just the one?", "Why not make another?", "I could look for it."]);
    assert!(flag(app, "mara_pencil_asked"));
}

fn bring_it_back(app: &mut App) {
    assert!(flag(app, "mara_pencil_found"));
    let said = converse(app, PENCILS, &["Is this your pencil?", "So you can make another one?", "Go on, then."]);
    assert!(said.iter().any(|line| line.contains("That was the whole pencil")), "{said:?}");
    for _ in 0..30 {
        app.update();
    }
    assert!(flag(app, "mara_pencil_reward_granted"), "the quest is complete");
    converse_without_options(app, PENCILS, &["How is the second pencil coming along?", "Couldn't you sign them with a pen?"], &["Just the one?", "Is this your pencil?"]);
}

#[test]
fn the_pencil_goes_from_mara_to_mara() {
    let mut app = the_shipped_session();
    ask_at_the_factory(&mut app);
    converse(&mut app, CLOCKS, &["Do you have a pencil that belongs to the factory?", "Where is it now?"]);
    go(&mut app, "mara_tavern");
    converse(&mut app, "npc_mara_elara", &["Did Mara lend you a pencil?", "Do you still have it?"]);
    go(&mut app, "mara_town");
    converse(&mut app, GEARS, &["Did you finish your pencil sharpener?", "And where did the pencil go?"]);
    go(&mut app, "mara_light");
    converse(&mut app, "npc_mara_elias", &["Have you got a pencil?", "Who has it now?"]);
    go(&mut app, "mara_town");
    converse(&mut app, "npc_mara_warden", &["Can I see your list of visitors?", "Do you still have the pencil?"]);
    let ask = ["The Warden says she handed in a pencil.", "Who did you lend it to?", "There's a pencil behind your ear."];
    converse(&mut app, "npc_mara_vance", &[&ask[..], &BEHIND_HER_EAR[..]].concat());
    bring_it_back(&mut app);
}

#[test]
fn who_looks_at_her_ear_can_ask_at_once() {
    let mut app = the_shipped_session();
    ask_at_the_factory(&mut app);
    let ask = ["Is that a pencil behind your ear?"];
    converse(&mut app, "npc_mara_vance", &[&ask[..], &BEHIND_HER_EAR[..]].concat());
    bring_it_back(&mut app);
}
