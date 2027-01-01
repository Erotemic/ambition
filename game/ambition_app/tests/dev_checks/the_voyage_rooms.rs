//! The rooms of the Voyage of the Beagle: Captain Badely's ship, the parrots'
//! island and the rival's ship
//! (`game/ambition_map_assets/ambition_content/generators/voyage/`).
//!
//! The player goes by keys (`common::walk`) to each place that the rooms
//! offer: the crow's nest, the three filming spots by the low road and by the
//! high road, the birds' store behind the cracked rock, the rival's hold, and
//! over each exit in the two directions. The story itself is played in
//! `the_voyage_of_the_beagle.rs`.

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
use bevy::prelude::App;

use crate::common::walk::{the_designed_kit, Keys, Press, Walker};
use crate::common::world::{a_session_in, break_the_wall, clear_the_foes, go, go_to, live_room, settle, stand_primary_at};
use crate::neighbor_prefetch_prepares_rooms::alice as primary_body;

const SHIP: &str = "pvn_voyage_ship";
const ISLE: &str = "pvn_voyage_isle";
const RAID: &str = "pvn_voyage_raid";
const DOCKS: &str = "pirate_port_docks";

fn at(x: f32, floor: f32) -> ae::Vec2 {
    ae::Vec2::new(x, floor - 30.0)
}

fn beaten(app: &mut App, encounter: &str) {
    app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_encounter(encounter, PersistedEncounterState::Cleared);
}

/// Hold `press` until `done`, for `seconds` at the most.
fn hold(app: &mut App, press: Press, seconds: usize, what: &str, mut done: impl FnMut(&mut App) -> bool) {
    let mut hands = Keys::new(app).pause();
    for _ in 0..seconds * 60 {
        if done(app) {
            drop(Keys::resume(app, hands));
            return;
        }
        let mut keys = Keys::resume(app, hands);
        keys.step(press);
        hands = keys.pause();
    }
    let at = place(app);
    panic!("{what}: did not walk there in {seconds} s, the body is at {at:?} in `{}`", live_room(app));
}

fn place(app: &mut App) -> ae::Vec2 {
    let body = primary_body(app);
    app.world().get::<ae::BodyKinematics>(body).expect("a body").pos
}

/// ⭐ EACH PLACE OF THE SHIP AND THE ISLAND IS REACHED, AND LEFT. The rigging
/// goes up to the crow's nest; the ladder goes down to the island and up
/// again; the high road and the low road each go to the wreck and back.
#[test]
#[ignore = "dev check: change the rooms of the Voyage of the Beagle"]
fn the_ship_and_the_island_are_climbed_by_each_road() {
    let mut app = a_session_in(SHIP);
    the_designed_kit(&mut Keys::new(&mut app));
    go_to(&mut app, at(1200.0, 288.0), "the crow's nest");
    go_to(&mut app, at(320.0, 688.0), "the quarterdeck");
    go(&mut app, ISLE, None);

    // The low road.
    go_to(&mut app, at(1440.0, 960.0), "the bank of the pool");
    go_to(&mut app, at(1840.0, 960.0), "the far bank of the pool");
    go_to(&mut app, at(260.0, 848.0), "the wreck");
    break_the_wall(&mut app, "voyage_isle_store_face", at(935.0, 1120.0), 1.0);
    go_to(&mut app, at(1090.0, 1120.0), "the birds' store");

    // The high road home: the wreck, the vine, the great tree, the palms.
    go_to(&mut app, at(560.0, 736.0), "the top of the wreck");
    go_to(&mut app, at(1190.0, 320.0), "the roost");
    go_to(&mut app, at(1630.0, 592.0), "the arch over the pool");
    go_to(&mut app, at(2020.0, 656.0), "the last palm");
    // The rope ladder is climbed with the stick held up, and no more keys: the
    // body comes over the ship's rail and stays there.
    go_to(&mut app, at(2288.0, 704.0), "the foot of the ladder");
    hold(&mut app, Press { up: true, ..Press::default() }, 20, "up the ladder", |app| live_room(app) == SHIP);
    settle(&mut app);
    assert_eq!(live_room(&mut app), SHIP, "the body stays on the ship");
    go_to(&mut app, at(980.0, 832.0), "the main deck");
}

/// Cross both ways after the fights. Test the hatch and hold on the way.
#[test]
#[ignore = "dev check: change the rooms of the Voyage of the Beagle"]
fn the_rivals_ship_is_boarded_by_the_plank_and_left_again() {
    let mut app = a_session_in(RAID);
    the_designed_kit(&mut Keys::new(&mut app));
    beaten(&mut app, "beagle.boarders");
    beaten(&mut app, "beagle.rival_captain");
    let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
    for scene in ["beagle_thermidor_met", "beagle_thermidor_fell", "beagle_back_aboard"] {
        save.data_mut().set_flag(scene, true);
    }
    clear_the_foes(&mut app);
    go_to(&mut app, at(2224.0, 688.0), "the plank");
    go_to(&mut app, at(160.0, 656.0), "the stern deck");
    // Down through the hatch, and up its ladder again.
    go_to(&mut app, at(1400.0, 752.0), "the hatch");
    Keys::new(&mut app).step(Press { down: true, jump_pressed: true, jump_held: true, ..Press::default() });
    hold(&mut app, Press { down: true, ..Press::default() }, 6, "down the hatch", |app| place(app).y > 918.0);
    let west = Press { axis: -1.0, ..Press::default() };
    hold(&mut app, west, 4, "off the foot of the ladder", |app| place(app).x < 1340.0);
    go_to(&mut app, at(760.0, 944.0), "the booty in the hold");
    go_to(&mut app, at(1400.0, 944.0), "the ladder of the hold");
    hold(&mut app, Press { up: true, ..Press::default() }, 6, "up the hatch", |app| place(app).y < 730.0);
    hold(&mut app, west, 4, "off the head of the ladder", |app| place(app).x < 1340.0);
    assert!(place(&mut app).y < 752.0, "the body stands on the deck again");
    go_to(&mut app, at(1120.0, 560.0), "the yard");
    go_to(&mut app, at(2224.0, 688.0), "the plank from the rival deck");
    assert_eq!(live_room(&mut app), RAID);
}

/// ⭐ OVERBOARD IS NOT THE END: from each side of each ship a body that falls
/// is brought back, and stands on a deck again.
#[test]
#[ignore = "dev check: change the rooms of the Voyage of the Beagle"]
fn a_body_that_falls_overboard_comes_back_to_the_deck() {
    for (room, x) in [(SHIP, 2450.0), (RAID, 2036.0), (RAID, 2224.0), (RAID, 2272.0), (RAID, 4754.0)] {
        let mut app = a_session_in(room);
        stand_primary_at(&mut app, ae::Vec2::new(x, 900.0));
        let mut lowest = 0.0_f32;
        for _ in 0..60 * 25 {
            app.update();
            let body = primary_body(&mut app);
            lowest = lowest.max(app.world().get::<ae::BodyKinematics>(body).expect("a body").pos.y);
        }
        let body = primary_body(&mut app);
        let now = app.world().get::<ae::BodyKinematics>(body).expect("a body").pos;
        eprintln!("OVERBOARD {room}: lowest {lowest}, then {now:?}");
        assert!(lowest > 1000.0, "control: the body fell past the hull (lowest {lowest})");
        assert_eq!(live_room(&mut app), room);
        assert!(now.y < 832.0, "the shark brings the body up to a deck of {room}: {now:?}");
    }
}

/// ⭐ THE GANGWAY GOES BOTH WAYS.
#[test]
#[ignore = "dev check: change the rooms of the Voyage of the Beagle"]
fn the_gangway_joins_the_ship_and_the_docks() {
    let mut app = a_session_in(SHIP);
    // The docks' side is barred until the player signs on.
    app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("beagle_signed_on", true);
    go(&mut app, DOCKS, None);
    go(&mut app, SHIP, None);
}
