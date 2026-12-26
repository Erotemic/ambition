//! The first voyage (`docs/planning/engine/continuous-space-travel-spike.md`,
//! S5), by the player's own answers: Carl tells of a house on a comet, its
//! owner asks for guests, three people of three places say yes, and there is
//! dinner. The flights are the trips of `the_western_sky_leads_to_space_and_back`.

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::session::AmbitionGameSave;
use bevy::prelude::App;

use crate::alices_reading_reaches_bob::{converse, converse_without_options, the_shipped_session};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
use crate::the_barrow_king_keeps_a_cartographer::set_flags;

const LAWN: &str = "comet_lawn";
const TO_WESTERN: &str = "A man on a comet wants dinner guests.";

/// Where each guest with a home in the game stands when there is no dinner.
const HOMES: [(&str, &str); 4] = [
    ("frontier_wet_whistle", "npc_frontier_prospector"),
    ("business_patent_office", "special_patent_clerk"),
    ("eureka_observatory", "npc_carl_stargan"),
    ("alien_moon_flats", "green_alien_mechanic"),
];

fn go(app: &mut App, room: &str) {
    let body = primary_body(app);
    cross(app, body, PlayerSlot::PRIMARY, room);
}

fn flag(app: &App, id: &str) -> bool {
    app.world().resource::<AmbitionGameSave>().data().flag(id)
}

/// The dinner guests who stand in the live room.
fn guests(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let own = ["npc_carl_stargan", "npc_anne_druid", "npc_frontier_prospector", "special_patent_clerk", "green_alien_mechanic"];
    let mut here: Vec<_> = world
        .query::<&CharacterForm>()
        .iter(world)
        .map(|form| form.id().to_owned())
        .filter(|id| own.contains(&id.as_str()))
        .collect();
    here.sort();
    here
}

#[test]
fn three_guests_come_to_dinner_on_a_comet() {
    let mut app = the_shipped_session();
    set_flags(&mut app, &["frontier_prospector_met"]);

    // Nobody talks of a dinner that is not on.
    go(&mut app, "frontier_wet_whistle");
    converse_without_options(&mut app, "npc_frontier_prospector", &["‹go›"], &[TO_WESTERN]);

    go(&mut app, "eureka_observatory");
    converse(&mut app, "npc_carl_stargan", &["Have you found anything new?"]);
    assert!(flag(&app, "comet_sighted"));

    go(&mut app, LAWN);
    assert!(guests(&mut app).is_empty(), "nobody is there yet");
    converse(&mut app, "npc_weird_hermit", &["Who is the table for?", "I could bring somebody."]);
    assert!(flag(&app, "comet_dinner_on"));

    go(&mut app, "frontier_wet_whistle");
    converse(&mut app, "npc_frontier_prospector", &[TO_WESTERN]);
    go(&mut app, "business_patent_office");
    converse(&mut app, "special_patent_clerk", &["You are invited to dinner on a comet."]);
    assert!(!flag(&app, "comet_guests_ready"), "two are not three");
    go(&mut app, LAWN);
    assert!(guests(&mut app).is_empty(), "they come together");
    go(&mut app, "alien_moon_flats");
    converse(&mut app, "green_alien_mechanic", &["There is a dinner on a comet."]);
    assert!(flag(&app, "comet_guests_ready"));

    go(&mut app, LAWN);
    assert_eq!(guests(&mut app).len(), 5, "three guests, and Carl and Anne");
    for (room, away) in HOMES {
        go(&mut app, room);
        assert!(!guests(&mut app).iter().any(|id| id == away), "`{away}` is at dinner, not in `{room}`");
    }
    go(&mut app, LAWN);
    let said = converse(&mut app, "npc_weird_hermit", &["Let's eat."]);
    assert!(said.iter().any(|line| line.contains("At what time was this?")), "{said:?}");
    assert!(flag(&app, "comet_dinner_over"));
    for _ in 0..30 {
        app.update();
    }
    assert!(flag(&app, "comet_dinner_reward_granted"), "the host gives the warp drive");

    // They go home, and the hermit has the next one planned.
    for (room, back) in HOMES {
        go(&mut app, room);
        assert!(guests(&mut app).iter().any(|id| id == back), "`{back}` is back in `{room}`");
    }
    go(&mut app, LAWN);
    assert!(guests(&mut app).is_empty(), "{:?}", guests(&mut app));
    converse(&mut app, "npc_weird_hermit", &["When is it?"]);
}
