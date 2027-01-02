#![cfg(feature = "rl_sim")]
//! A window of a resident's day happens on an ordinary day: the walk to it
//! fits, the hour does not cut it, and a room that you open is under way.
//! (`docs/authoring/npc-routines.md`)

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::rl_sim::AmbitionSim as _;
use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::actors::body::journey::Journeys;
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::lives::life::{Doing, Life, LifeLedger, Value};
use ambition_platformer2d::lives::performance::PlayingItem;
use ambition_platformer2d::lives::seating::FurnitureUse;
use ambition_platformer2d::time::{DayClock, DayCycle};
use bevy::prelude::{Entity, World};

fn boot(room: &str, hour: f32) -> Platformer2dSimHarness {
    Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(room).with_start_hour(hour)).expect("the room boots")
}

/// `room` at `hour`, in a story that has the world flag `flag`.
fn boot_after(flag: &str, room: &str, hour: f32) -> Platformer2dSimHarness {
    let mut save = ambition_platformer2d::persistence::save_data::AmbitionGameSaveData::default();
    save.set_flag(flag, true);
    Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(room).with_start_hour(hour).with_save(save))
        .expect("the room boots")
}

fn hour(world: &World) -> f32 {
    world.resource::<DayClock>().hour(world.resource::<DayCycle>())
}

/// Put the clock at `hour` of the same day.
fn set_hour(world: &mut World, hour: f32) {
    let cycle = *world.resource::<DayCycle>();
    let day = world.resource::<DayClock>().day;
    *world.resource_mut::<DayClock>() = DayClock { day, ..DayClock::at_hour(&cycle, hour) };
}

fn body_of(world: &mut World, character: &str) -> Option<Entity> {
    world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, form)| form.id() == character).map(|(body, _)| body)
}

fn fact(world: &World, character: &str, window: &str) -> bool {
    world.resource::<LifeLedger>().rows.get(character).and_then(|row| row.facts.get(window)) == Some(&Value::Bool(true))
}

fn state(world: &mut World, character: &str) -> String {
    let life = body_of(world, character).and_then(|body| {
        let at = world.get::<ambition_platformer2d::engine_core::BodyKinematics>(body).map(|kin| kin.pos);
        world.get::<Life>(body).map(|life| format!("at {at:?} {life:?}"))
    });
    let roads: Vec<_> = world.resource::<Journeys>().records.values().map(|journey| (&journey.room, &journey.place)).collect();
    format!("{character}: {life:?}; journeys {roads:?}")
}

/// `character`'s window is done while Scout watches in `room`: the day starts
/// at `from`, an hour before it opens, and the window closes at `until`.
fn happens(room: &str, character: &str, window: &str, from: f32, until: f32) {
    happens_in(boot(room, from), character, window, until);
}

fn happens_in(mut sim: Platformer2dSimHarness, character: &str, window: &str, until: f32) {
    while hour(sim.world()) < until {
        sim.step(base());
        if fact(sim.world(), character, window) {
            println!("{character} `{window}` at {:.2}", hour(sim.world()));
            return;
        }
    }
    panic!("`{window}` did not happen by {until}: {}", state(sim.world_mut(), character));
}

#[test]
fn mutton_brings_purl_the_wool_while_her_stall_is_open() {
    happens("hobford_downtown", "npc_valley_shepherd", "wool_to_purl", 7.0, 10.0);
}

#[test]
fn rima_takes_merritt_his_bread() {
    happens("frontier_capital_salvage", "npc_capital_vendor", "took_merritt_his_bread", 12.0, 15.0);
}

#[test]
fn nell_has_a_roll_at_noon() {
    happens("frontier_capital_market", "npc_capital_dispatcher", "had_a_roll", 11.0, 13.0);
}

#[test]
fn purl_thanks_kit_before_he_goes_for_parts() {
    happens("intro_hobford", "npc_hobford_purl", "thanked_kit", 9.0, 12.0);
}

#[test]
fn rusk_delivers_the_flour() {
    happens("hobford_plough", "npc_valley_miller", "delivered_flour", 9.0, 12.0);
}

#[test]
fn kit_has_his_parts_checked() {
    happens("hobford_gate_goods", "npc_hobford_kit", "parts_checked", 11.0, 14.0);
}

/// The morning by the pond is done when it is over, at ten.
#[test]
fn goose_fishes_with_anvil() {
    happens("hobford_east_farm", "npc_hobford_goose", "morning_fishing", 6.9, 10.1);
}

#[test]
fn anvil_fishes_with_goose() {
    happens("hobford_east_farm", "npc_hobford_anvil", "morning_fishing", 6.9, 10.1);
}

#[test]
fn goose_calls_for_anvil() {
    happens("hobford_forge_home", "npc_hobford_goose", "called_for_anvil", 15.0, 18.0);
}

#[test]
fn gherkin_delivers_the_vegetables() {
    happens("hobford_plough", "npc_hobford_gherkin", "delivered_vegetables", 10.0, 13.0);
}

/// The mayor has a day in the town after the survey meeting.
#[test]
fn gherkin_shows_the_mayor_his_cabbage() {
    let sim = boot_after("intro_survey_meeting_ended", "intro_hobford", 12.0);
    happens_in(sim, "npc_hobford_gherkin", "showed_the_cabbage", 16.0);
}

#[test]
fn tuppence_orders_with_temper() {
    happens("hobford_gate_goods", "npc_valley_trader", "ordered_with_temper", 10.0, 12.0);
}

/// Oiler has his shop in the capital after the arrival at the siding.
#[test]
fn merritt_takes_oiler_a_housing() {
    let sim = boot_after("intro_siding_arrival_seen", "frontier_capital_workshop", 9.0);
    happens_in(sim, "npc_capital_salvager", "took_oiler_a_housing", 11.0);
}

/// Mutton has an hour or more by the inn's door, and he is in bed well
/// before midnight.
#[test]
fn mutton_has_time_at_the_inn_and_goes_home_to_bed() {
    let mut sim = boot("hobford_plough", 15.0);
    while hour(sim.world()) < 18.0 && !fact(sim.world(), "npc_valley_shepherd", "by_the_inn_door") {
        sim.step(base());
    }
    assert!(hour(sim.world()) < 18.0, "he is not at the inn at six: {}", state(sim.world_mut(), "npc_valley_shepherd"));
    // His hour there passes.
    set_hour(sim.world_mut(), 18.95);
    sim.step_n(base(), 240);
    crate::common::world::arrive_in(sim.app_mut(), "meadow_bothy");
    while hour(sim.world()) < 22.5 {
        sim.step(base());
        if asleep(sim.world_mut(), "npc_valley_shepherd") {
            return;
        }
    }
    panic!("he is not in bed at 22:30: {}", state(sim.world_mut(), "npc_valley_shepherd"));
}

fn asleep(world: &mut World, character: &str) -> bool {
    body_of(world, character).is_some_and(|body| {
        world.get::<FurnitureUse>(body).is_some()
            && world.get::<Life>(body).and_then(|life| life.claim.as_deref()).is_some_and(|bed| ["bed", "cot", "futon"].iter().any(|kind| bed.contains(kind)))
    })
}

/// A resident who lies down after midnight goes to bed again the same evening.
#[test]
fn kit_goes_to_bed_on_the_evening_after_a_night_that_began_past_midnight() {
    for start in [20.0, 1.0] {
        let mut sim = boot("hobford_rented_home", start);
        if start < 5.0 {
            for _ in 0..3600 {
                sim.step(base());
                if asleep(sim.world_mut(), "npc_hobford_kit") {
                    break;
                }
            }
            assert!(asleep(sim.world_mut(), "npc_hobford_kit"), "premise: {}", state(sim.world_mut(), "npc_hobford_kit"));
            // The bed keeps its own time, so the night is lived to its end.
            while hour(sim.world()) < 5.3 {
                sim.step(base());
            }
            assert!(!asleep(sim.world_mut(), "npc_hobford_kit"), "premise: he is up at five");
            set_hour(sim.world_mut(), 20.5);
        }
        while hour(sim.world()) < 21.75 {
            sim.step(base());
        }
        assert!(asleep(sim.world_mut(), "npc_hobford_kit"),
                "the day that began at {start}: {}", state(sim.world_mut(), "npc_hobford_kit"));
    }
}

/// The door of the Drover's Rest opens on a band that is playing.
#[test]
fn the_band_is_at_its_instruments_when_the_door_opens() {
    let mut sim = boot("hobford_plough", 19.0);
    sim.step_n(base(), 30);
    for player in ["npc_hobford_bard_mara", "npc_hobford_bard_roan"] {
        let body = body_of(sim.world_mut(), player).expect("the player is in the inn");
        assert!(sim.world().get::<FurnitureUse>(body).is_some(), "{}", state(sim.world_mut(), player));
    }
    // Goose comes from the river by the door.
    let goose = body_of(sim.world_mut(), "npc_hobford_goose");
    assert!(goose.is_none_or(|body| sim.world().get::<PlayingItem>(body).is_none()), "control: Goose is on the road");
}

/// Gherkin says his line at 11:52. Noon does not cut the visit short.
#[test]
fn an_hour_that_turns_does_not_say_the_greeting_twice() {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;
    let who = "npc_hobford_gherkin";
    let mut sim = boot("hobford_plough", 11.1);
    sim.world_mut().insert_resource(DormantJourneyPace(64));
    let (mut said, mut speaking) = (0, false);
    for _ in 0..14_000 {
        if said == 0 {
            set_hour(sim.world_mut(), 11.0 + 52.0 / 60.0);
        }
        sim.step(base());
        let world = sim.world_mut();
        let now = body_of(world, who).and_then(|body| world.get::<Life>(body)).is_some_and(|life| {
            life.steps.first().is_some_and(|step| step.action.verb == "say") && matches!(life.doing, Doing::Holding { .. })
        });
        said += usize::from(now && !speaking);
        speaking = now;
        if hour(world) >= 12.6 {
            break;
        }
    }
    assert!(fact(sim.world(), who, "delivered_vegetables"), "{}", state(sim.world_mut(), who));
    assert_eq!(said, 1, "the greeting is said once");
}

/// The Wet Whistle's trio plays from noon to midnight.
#[test]
fn the_trio_of_the_wet_whistle_plays_on_after_six_hours() {
    let mut sim = boot("frontier_wet_whistle", 12.0);
    let who = "npc_frontier_bassist";
    let plays = |world: &mut World| {
        body_of(world, who).filter(|body| world.get::<PlayingItem>(*body).is_some()).and_then(|body| world.get::<Life>(body))
            .is_some_and(|life| matches!(life.doing, Doing::Holding { .. }))
    };
    for _ in 0..3600 {
        sim.step(base());
        if plays(sim.world_mut()) {
            break;
        }
    }
    assert!(plays(sim.world_mut()), "premise: {}", state(sim.world_mut(), who));
    set_hour(sim.world_mut(), 19.5);
    sim.step_n(base(), 120);
    assert!(plays(sim.world_mut()), "{}", state(sim.world_mut(), who));
}

/// A rest that passes the evening finds the people of the town at home.
#[test]
fn a_rest_brings_the_travelers_home() {
    use ambition_platformer2d::actors::body::journey::{canonical_occurrence, whereabouts_of, Whereabouts};
    use ambition_platformer2d::platformer::lifecycle::{session_world_component, AuthoredOccurrences};
    use ambition_platformer2d::time::ClockAdvanceRequest;
    use ambition_platformer2d::world::rooms::RoomSet;

    let mut sim = boot("hobford_rented_home", 17.5);
    sim.step_n(base(), 30);
    ambition_platformer2d::platformer::host_intents::write_host_intent(sim.world_mut(), ClockAdvanceRequest::Hours(5));
    sim.step_n(base(), 5);
    assert!(hour(sim.world()) > 22.0, "premise: the clock jumped");
    let world = sim.world_mut();
    for (who, home) in [("npc_hobford_purl", "@tailor_hearth"), ("npc_valley_miller", "@mill_kitchen")] {
        let id = canonical_occurrence(world, who).expect("one placement");
        let rooms = session_world_component::<RoomSet>(world).expect("rooms");
        let room = rooms.anchor_room(home.trim_start_matches('@')).expect("a home").to_owned();
        let at = whereabouts_of(world.resource::<AuthoredOccurrences>(), rooms, &id);
        assert!(matches!(&at, Whereabouts::At { room: here, .. } if *here == room), "{who} is at {at:?}, not in {room}: {}", state(world, who));
    }
}

/// The rows that `character` plays at its tasks, and the places (to 20 px) where it is at
/// one, while the clock goes from `from` to `until` in `room`; and for how many seconds it
/// is. Between two gestures it stands at its task.
fn at_work(room: &str, character: &str, from: f32, until: f32) -> (Vec<String>, Vec<i32>, f32) {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let mut sim = boot(room, from);
    let (mut rows, mut places, mut ticks) = (Vec::new(), Vec::new(), 0);
    while hour(sim.world()) < until {
        sim.step(base());
        let world = sim.world_mut();
        let Some(body) = body_of(world, character) else { continue };
        let row = world.get::<PinnedRow>(body).and_then(|pinned| pinned.rows.first().map(ToString::to_string));
        let works = world.get::<Life>(body).is_some_and(|life| matches!(life.doing, Doing::Holding { .. }));
        if row.is_none() && !works {
            continue;
        }
        let x = world.get::<ambition_platformer2d::engine_core::BodyKinematics>(body).expect("a body").pos.x;
        ticks += 1;
        if let Some(row) = row.filter(|row| !rows.contains(row)) {
            rows.push(row);
        }
        let place = (x / 20.0).round() as i32;
        if !places.contains(&place) {
            places.push(place);
        }
    }
    (rows, places, ticks as f32 / 60.0)
}

/// Tuppence keeps her shop: she goes round it, and does a thing at each place.
#[test]
fn tuppence_goes_round_her_shop() {
    let (rows, places, seconds) = at_work("intro_hobford", "npc_valley_trader", 8.0, 9.0);
    assert!(rows.iter().any(|row| row == "interact") && rows.iter().any(|row| row == "idle_back"), "rows {rows:?}");
    assert!(places.len() >= 2 && seconds > 20.0, "places {places:?}, {seconds} s");
}

/// Kit repairs for the whole of his morning.
#[test]
fn kit_works_until_noon() {
    let (rows, _, seconds) = at_work("intro_hobford", "npc_hobford_kit", 9.0, 11.0);
    assert!(seconds > 100.0, "{seconds} s at {rows:?}");
}

/// The clock runs from `from` to `until` in `room`. Then: which of `people` are
/// still in it.
fn still_out(room: &str, from: f32, until: f32, people: &[&str]) -> Vec<String> {
    let mut sim = boot(room, from);
    while hour(sim.world()) < until {
        sim.step(base());
    }
    let world = sim.world_mut();
    people.iter().filter_map(|who| body_of(world, who).map(|_| state(world, who))).collect()
}

/// At eleven at night the streets are empty.
#[test]
fn the_street_of_hobford_is_empty_at_eleven() {
    let out = still_out("intro_hobford", 20.9, 23.0, &[
        "npc_valley_trader", "npc_hobford_gherkin", "npc_hobford_agnes", "npc_hobford_kit", "npc_hobford_anvil",
        "npc_hobford_purl", "npc_hobford_widdershins",
    ]);
    assert!(out.is_empty(), "{out:#?}");
}

const STREET_OF_MATH_TOWN: [&str; 6] =
    ["npc_peggy", "npc_victor", "npc_data_lovelace", "npc_olivia", "npc_leib_knives", "npc_hypatia_prime"];

#[test]
fn the_street_of_math_town_is_empty_at_eleven() {
    let out = still_out("math_town_street", 20.9, 23.0, &STREET_OF_MATH_TOWN);
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn the_shops_of_the_capital_have_no_keeper_at_eleven() {
    for (shop, keeper) in [
        ("frontier_capital_lobby_arcade_grocer", "npc_capital_grocer"),
        ("frontier_capital_lobby_arcade_clothier", "npc_capital_clothier"),
        ("frontier_capital_lobby_arcade_metal_shop", "npc_capital_tinsmith"),
        ("frontier_capital_lobby_arcade_corner_store", "npc_capital_shopkeeper"),
        ("frontier_capital_lobby_ward_1_upper_shop", "npc_capital_bookseller"),
        ("frontier_capital_lobby_rail_workers_artisan", "npc_capital_potter"),
    ] {
        let out = still_out(shop, 22.0, 23.0, &[keeper]);
        assert!(out.is_empty(), "{shop}: {out:#?}");
    }
}

/// `character` starts its day in `from` at `hour`. It comes to `place`, which is
/// in `to`, in `hours` hours.
fn comes_to(from: &str, character: &str, hour_of_day: f32, hours: f32, to: &str, place: &str) {
    use ambition_platformer2d::platformer::lifecycle::session_world_component;
    use ambition_platformer2d::world::rooms::RoomSet;

    let mut sim = boot(from, hour_of_day);
    sim.step_n(base(), 10);
    if from != to {
        crate::common::world::arrive_in(sim.app_mut(), to);
    }
    let rooms = session_world_component::<RoomSet>(sim.world()).expect("rooms");
    assert_eq!(rooms.anchor_room(place), Some(to), "the place is in the room");
    let anchor = rooms.rooms().iter().find(|room| room.id == to).and_then(|room| {
        ambition_platformer2d::actors::body::place::place_named(room, &format!("@{place}"), Default::default())
    }).expect("an anchor");
    while hour(sim.world()) < hour_of_day + hours {
        sim.step(base());
        let world = sim.world_mut();
        let Some(body) = body_of(world, character) else { continue };
        let at = world.get::<ambition_platformer2d::engine_core::BodyKinematics>(body).expect("a body").pos;
        if (at.x - anchor.x).abs() < 24.0 {
            println!("{character} at {place} at {:.2}", hour(world));
            return;
        }
    }
    panic!("{character} is not at {place}: {}", state(sim.world_mut(), character));
}

#[test]
fn the_people_of_the_street_have_an_hour_at_the_cafe() {
    comes_to("math_town_street", "npc_peggy", 10.0, 1.0, "math_cafe", "cafe_peggy");
    comes_to("math_town_street", "npc_leib_knives", 12.0, 1.0, "math_cafe", "cafe_leib");
    comes_to("math_town_street", "npc_hypatia_prime", 17.0, 1.0, "math_cafe", "cafe_hypatia");
}

/// It rains on Math Town: nobody walks in it.
#[test]
fn the_street_of_math_town_goes_in_from_the_rain() {
    let mut save = ambition_platformer2d::persistence::save_data::AmbitionGameSaveData::default();
    save.set_flag("region.weather_math_town.rain", true);
    let options = fixed_60hz_room_options("math_town_street").with_start_hour(13.1).with_save(save);
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the room boots");
    while hour(sim.world()) < 14.0 {
        sim.step(base());
    }
    let out: Vec<_> = STREET_OF_MATH_TOWN.iter().filter(|who| body_of(sim.world_mut(), who).is_some()).collect();
    assert!(out.is_empty(), "{out:?} walk in the rain");
}

#[test]
fn a_shopkeeper_of_the_capital_has_an_errand() {
    comes_to("frontier_capital_lobby_arcade_clothier", "npc_capital_clothier", 9.0, 1.5,
             "frontier_capital_lobby_arcade_corner_store", "capital_shopkeeper_across");
    comes_to("frontier_capital_lobby_ward_1_upper_shop", "npc_capital_bookseller", 14.0, 1.8,
             "frontier_capital_lobby_arcade_metal_shop", "capital_tinsmith_across");
}

/// One watchman keeps the gate of the castle by night and the other by day. The
/// way from the kitchens to the gatehouse is a ladder: they climb it, in view.
#[test]
fn the_castle_gate_has_two_watches() {
    comes_to("castle_godwin_kitchens", "npc_castle_osgood", 18.0, 1.5, "castle_godwin_gatehouse", "castle_gate_post");
    comes_to("castle_godwin_kitchens", "npc_castle_dunmore", 6.0, 1.5, "castle_godwin_gatehouse", "castle_gate_post");
}

/// Osgood comes up the ladder into the gatehouse, stands at the gate until six in
/// the morning, and goes down the ladder again, in view the whole time.
#[test]
fn a_watchman_climbs_to_the_gate_and_down_again() {
    let mut sim = boot("castle_godwin_gatehouse", 17.9);
    let away = wait_for(&mut sim, &["npc_castle_osgood"], true, 19.0);
    assert!(away.is_empty(), "he did not come up: {away:#?}");
    let at_the_gate = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        body_of(world, "npc_castle_osgood")
            .and_then(|body| world.get::<ambition_platformer2d::engine_core::BodyKinematics>(body))
            .is_some_and(|body| body.pos.x < 400.0)
    };
    while hour(sim.world()) < 20.0 && !at_the_gate(&mut sim) {
        sim.step_n(base(), 20);
    }
    assert!(at_the_gate(&mut sim), "{}", state(sim.world_mut(), "npc_castle_osgood"));
    set_hour(sim.world_mut(), 5.98);
    let late = wait_for(&mut sim, &["npc_castle_osgood"], false, 7.5);
    assert!(late.is_empty(), "he did not go down: {late:#?}");
}

#[test]
fn mudge_waits_at_the_complaints_office_in_its_hours() {
    let (rows, _, seconds) = at_work("castle_godwin_complaints", "npc_evil_mudge", 10.0, 10.5);
    assert!(seconds > 5.0 && rows.iter().all(|row| row != "idle_back"), "{seconds} s at {rows:?}");
    let out = still_out("castle_godwin_complaints", 17.0, 18.5, &["npc_evil_mudge"]);
    assert!(out.is_empty(), "{out:#?}");
}

#[test]
fn the_people_of_the_office_go_to_the_lecture() {
    comes_to("business_associates_lobby", "npc_sybil_reception", 18.0, 1.5, "business_college_lecture_hall", "college_seat_reception");
    let (rows, places, _) = at_work("business_associates_lobby", "npc_sybil_reception", 10.0, 10.5);
    assert!(!rows.is_empty() && places.len() >= 2, "{rows:?} at {places:?}");
}

/// Each scientist has a place for the night, and it is not the door of the lab.
#[test]
fn the_scientists_go_home_from_the_lab() {
    comes_to("eureka_coil_lab", "npc_science_nikobolt", 18.0, 1.5, "eureka_observatory", "nikobolt_night");
    comes_to("eureka_coil_lab", "npc_science_coulomba", 20.0, 1.5, "eureka_observatory", "coulomba_night");
}

/// Scout tells Rusk that Garrett is dead. Rusk brings his sister the flour, and
/// she knows it when Scout comes to the inn.
#[test]
fn tallow_hears_of_garrett_from_her_brother() {
    use crate::common::scenario::Scenario;

    let mut scene = Scenario::in_room("hobford_plough");
    let knows = |scene: &Scenario, who: &str| scene.holds(&format!("resident.knows {who} news.garrett_died"));
    set_hour(scene.sim.world_mut(), 9.5);
    scene.run("resident.learn npc_valley_miller news.garrett_died").unwrap();
    assert!(knows(&scene, "npc_valley_miller") && !knows(&scene, "npc_valley_innkeeper"));
    while hour(scene.sim.world()) < 12.0 && !knows(&scene, "npc_valley_innkeeper") {
        scene.sim.step(base());
    }
    assert!(knows(&scene, "npc_valley_innkeeper"), "{}", state(scene.sim.world_mut(), "npc_valley_miller"));
}

/// Any body whose art can sit does so on a stool that no list names, is drawn
/// seated, and stands again.
#[test]
fn scout_sits_on_a_stool_that_no_list_names() {
    use ambition_platformer2d::{characters::actor::CharacterForm, sprite_sheet::character::PinnedRow};
    for form in [None, Some("npc_valley_knight")] {
        let mut sim = boot("hobford_cottage", 12.0);
        sim.step(base());
        let scout = crate::common::walk::the_player(sim.world_mut());
        if let Some(form) = form {
            sim.world_mut().entity_mut(scout).insert(CharacterForm::new(form));
            sim.step_n(base(), 5);
        }
        let (approach, _) = crate::hobford_table_gathering::stool_points(sim.world(), scout, "port_tavern_stool");
        let half = sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(scout).unwrap().size().y * 0.5;
        sim.teleport_player((approach.x - 14.0, approach.y - half));
        sim.step_n(base(), 8);
        sim.step(ambition_app::AgentAction { interact: true, ..base() });
        sim.step_n(base(), 60);
        assert!(sim.world().get::<FurnitureUse>(scout).is_some(), "{form:?} sits");
        let row = sim.world().get::<PinnedRow>(scout).and_then(|pin| pin.rows.first().cloned());
        assert_eq!(row.as_deref(), Some("chair_sit_idle"), "{form:?} is drawn seated");
        sim.step(ambition_app::AgentAction { interact: true, ..base() });
        sim.step_n(base(), 90);
        assert!(sim.world().get::<FurnitureUse>(scout).is_none(), "{form:?} stands");
    }
}

/// Each chair, bench and couch that has seat points, on a floor beside Scout: how
/// many places of it Scout is offered.
#[test]
fn scout_is_offered_each_place_of_each_kind_of_seat() {
    use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
    use ambition_platformer2d::interaction_runtime::{InteractOperation, SeatOffer, SeatOffers};
    use ambition_platformer2d::world::rooms::RoomSet;

    const ROOM: &str = "hobford_cottage";
    // Kind, its box in the rooms, its places. Jean is a dinosaur: her furniture is
    // too high for Scout.
    let kinds: [(&str, f32, f32, usize); 21] = [
        ("western_bench", 96.0, 36.0, 2), ("math_hotel_desk_chair", 25.0, 49.0, 1), ("math_hotel_armchair", 54.0, 54.0, 1),
        ("math_hotel_chair", 40.0, 46.0, 1), ("authority_office_chair", 34.0, 55.0, 1), ("math_cafe_chair", 23.0, 48.0, 1),
        ("business_associates_sofa", 132.0, 40.0, 3), ("orbital_bench", 160.0, 40.0, 3), ("pond_cottage_log_seat", 37.0, 32.0, 1),
        ("pond_cottage_armchair", 83.0, 76.0, 1), ("authority_bench", 100.0, 72.0, 2), ("hill_guild_chair", 32.0, 62.0, 1),
        ("wolfenstein_bench", 174.0, 38.0, 4), ("automaton_cafe_chair_left", 20.0, 60.0, 1), ("automaton_cafe_chair_right", 20.0, 60.0, 1),
        ("springtime_bench", 131.0, 36.0, 3), ("art_directors_chair", 48.0, 60.0, 1), ("court_bench", 161.0, 64.0, 3),
        ("history_luanda_chair", 112.0, 88.0, 1), ("jean_kitchen_stool", 76.0, 68.0, 0), ("jean_parlour_sofa", 437.0, 126.0, 0),
    ];
    let mut sim = boot(ROOM, 12.0);
    sim.step(base());
    let scout = crate::common::walk::the_player(sim.world_mut());
    let (approach, _) = crate::hobford_table_gathering::stool_points(sim.world(), scout, "port_tavern_stool");
    let half = sim.world().get::<BodyKinematics>(scout).unwrap().size().y * 0.5;
    let mut wrong = Vec::new();
    for (kind, width, height, places) in kinds {
        let world = sim.world_mut();
        for mut set in world.query::<&mut RoomSet>().iter_mut(world) {
            if set.room_index_by_id(ROOM).is_some() {
                set.edit_room(ROOM, |room| {
                    let mut seat = room.props[0].clone();
                    seat.id = "a_seat".into();
                    seat.name = "a_seat".into();
                    seat.kind = kind.into();
                    seat.size = Vec2::new(width, height);
                    seat.pos = Vec2::new(500.0, approach.y - height * 0.5);
                    seat.present_when = None;
                    room.props = vec![seat];
                }).unwrap();
            }
        }
        crate::common::reseat_quietly(world);
        let mut offered = std::collections::BTreeSet::new();
        let mut x = 500.0 - width * 0.5;
        while x <= 500.0 + width * 0.5 {
            sim.teleport_player((x, approach.y - half));
            sim.step_n(base(), 6);
            if let Some(SeatOffer::Sit(choice)) = sim.world().resource::<SeatOffers>().0.get(&scout) {
                if let InteractOperation::Sit(place) = choice.selected.operation {
                    offered.insert(place);
                }
            }
            x += 12.0;
        }
        println!("{kind}: {offered:?}");
        if offered.len() != places {
            wrong.push(format!("{kind}: {} of {places} places", offered.len()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The clock runs until each of `people` is in the live room (`here`) or is
/// out of it, or until `deadline`. Then: which of them are not so.
fn wait_for(sim: &mut Platformer2dSimHarness, people: &[&str], here: bool, deadline: f32) -> Vec<String> {
    let late = |sim: &mut Platformer2dSimHarness| -> Vec<String> {
        let world = sim.world_mut();
        people.iter().filter(|who| body_of(world, who).is_some() != here).map(|who| who.to_string()).collect()
    };
    while hour(sim.world()) < deadline && !late(sim).is_empty() {
        sim.step_n(base(), 20);
    }
    late(sim).iter().map(|who| state(sim.world_mut(), who)).collect()
}

/// Each of `people` is at their post in `room` by day, leaves it in the evening
/// and is not there at 23:00.
fn a_post_by_day_and_a_roof_at_night(room: &str, people: &[&str]) {
    // One whose placement is at home has an hour to come to the post.
    let mut sim = boot(room, 9.0);
    let away = wait_for(&mut sim, people, true, 10.0);
    assert!(away.is_empty(), "{room} by day: {away:#?}");
    set_hour(sim.world_mut(), 17.98);
    let late = wait_for(&mut sim, people, false, 19.5);
    assert!(late.is_empty(), "{room} in the evening: {late:#?}");
    // The clock jumps from the evening to the night, so the walk home is in the
    // hour after it.
    set_hour(sim.world_mut(), 22.98);
    while hour(sim.world()) < 23.3 {
        sim.step_n(base(), 20);
    }
    let out = wait_for(&mut sim, people, false, 23.9);
    assert!(out.is_empty(), "{room} at eleven: {out:#?}");
}

#[test]
fn the_pirate_port_goes_in_at_night() {
    a_post_by_day_and_a_roof_at_night("pirate_port_gate_plaza", &["npc_port_ines", "npc_port_tomas"]);
    a_post_by_day_and_a_roof_at_night("pirate_port_waterfront", &["npc_port_agnes"]);
    a_post_by_day_and_a_roof_at_night("pirate_port_docks", &["npc_port_jory", "npc_port_bram"]);
    a_post_by_day_and_a_roof_at_night("pirate_wreckers_reef", &["npc_port_brine"]);
}

#[test]
fn the_ninja_village_goes_in_at_night() {
    a_post_by_day_and_a_roof_at_night("ninja_village_gate_shrine", &["npc_village_sato", "npc_village_nagisa", "npc_village_kenji"]);
    a_post_by_day_and_a_roof_at_night("ninja_village_street", &["npc_village_daichi", "npc_village_ume"]);
    a_post_by_day_and_a_roof_at_night("ninja_village_forest", &["npc_village_moriyama"]);
    a_post_by_day_and_a_roof_at_night("ninja_bamboo_pass", &["npc_village_matsuda"]);
}

#[test]
fn dry_dock_and_the_siding_goes_in_at_night() {
    a_post_by_day_and_a_roof_at_night("frontier_landing_pad", &["npc_frontier_clerk"]);
    a_post_by_day_and_a_roof_at_night("frontier_refinery", &["npc_frontier_foreman"]);
    a_post_by_day_and_a_roof_at_night("frontier_clinker_row", &["npc_frontier_laundress"]);
    a_post_by_day_and_a_roof_at_night("frontier_clinker_works", &["npc_frontier_crane_driver"]);
    a_post_by_day_and_a_roof_at_night("frontier_clinker_yard", &["npc_frontier_yardmaster"]);
    a_post_by_day_and_a_roof_at_night("frontier_siding_station", &["npc_frontier_station_agent"]);
    a_post_by_day_and_a_roof_at_night("frontier_sprocket_row", &["npc_frontier_mechanic"]);
}

#[test]
fn the_plaza_of_business_goes_in_at_night() {
    a_post_by_day_and_a_roof_at_night("business_founders_plaza", &["npc_business_barista", "npc_business_dirk_quarterly", "npc_business_solly_darity"]);
    a_post_by_day_and_a_roof_at_night("business_records_processing", &["npc_business_records_clerk"]);
    a_post_by_day_and_a_roof_at_night("business_exchange_street", &["npc_business_justin_case"]);
    a_post_by_day_and_a_roof_at_night("business_write_off", &["npc_business_ward_count"]);
}

#[test]
fn brackenford_goes_in_at_night() {
    a_post_by_day_and_a_roof_at_night("fantasy_brackenford", &["npc_fantasy_broker", "gnome_forager"]);
}

#[test]
fn the_painters_and_the_poet_go_in_at_night() {
    a_post_by_day_and_a_roof_at_night("art_painters_plaza", &["npc_art_pablo_peckasso"]);
    a_post_by_day_and_a_roof_at_night("art_story_stacks", &["npc_art_edgar_allan_crow"]);
}

/// The people of the towns of Art, apart from those of the clubs, who are out
/// at night.
#[test]
fn the_towns_of_art_go_in_at_night() {
    for (room, people) in [
        ("art_sculpture_garden", &["npc_art_piet_mondriangle"][..]),
        ("art_ultramarine_street", &["npc_art_basketch", "npc_art_salvador_dolly", "npc_art_gertrude_stain"]),
        ("art_lawn_green", &["npc_art_frida_collage", "npc_art_fanny_rabble", "npc_art_rob_boss", "npc_art_t71", "npc_art_ndr115"]),
        ("art_yellow_orchard", &["npc_art_vincent_van_goat", "npc_art_fran_millet", "npc_art_clementine"]),
        ("art_press_row", &["npc_art_ada_paren", "npc_art_ann_abel", "npc_art_scoop"]),
        ("art_crimson", &["npc_art_tommy_wiseowl", "npc_art_wanda_drobe", "npc_art_rhubarb"]),
        ("art_chartreuse", &["npc_art_andy_warhorse"]),
        ("art_alabaster", &["npc_art_antoni_gaudy", "npc_art_chip_ashlar", "npc_art_marge_inal"]),
        ("art_sad_purple", &["npc_art_friedrich_niche", "npc_art_mort_tise", "npc_art_ella_gee"]),
        ("art_umber", &["npc_art_matt_bevel", "npc_art_sienna_rawlings", "npc_art_char_cole"]),
    ] {
        a_post_by_day_and_a_roof_at_night(room, people);
    }
}

#[test]
fn the_old_street_of_goodhart_goes_in_at_night() {
    a_post_by_day_and_a_roof_at_night("goodhart_old_street", &["npc_goodhart_ma_scutes", "npc_goodhart_norma_gauge", "npc_goodhart_mrs_tureen"]);
    a_post_by_day_and_a_roof_at_night("goodhart_kitchen", &["npc_goodhart_vatt"]);
}

/// The florist sets her clock by it.
#[test]
fn the_ethicist_takes_his_walk_at_three() {
    comes_to("art_sad_purple_clinic", "npc_art_immanuel_cant", 15.0, 1.0, "art_sad_purple", "art_immanuel_cant_walk");
}

/// Fred is by the pond, Theo comes out to him at two, and they are at home
/// together at night.
#[test]
fn a_frog_and_a_toad_share_an_afternoon_and_a_house() {
    comes_to("magical_pond_cottage", "npc_toad_theo", 14.0, 1.0, "magical_lilypad_dell", "dell_theo_visit");
    comes_to("magical_lilypad_dell", "npc_frog_fred", 19.0, 1.0, "magical_pond_cottage", "cottage_fred_evening");
}

/// At eleven at night a person who has a bed is in it. You find them asleep.
#[test]
fn the_beds_of_hobford_are_not_empty_at_eleven() {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;
    let mut awake = Vec::new();
    // The way home is in the evening, out of view. Then the clock jumps.
    let mut sim = boot("hobford_town_office", 20.9);
    sim.world_mut().insert_resource(DormantJourneyPace(16));
    while hour(sim.world()) < 21.5 {
        sim.step_n(base(), 20);
    }
    set_hour(sim.world_mut(), 23.0);
    sim.step_n(base(), 60);
    for (room, who) in [
        ("hobford_rented_home", "npc_hobford_kit"),
        ("hobford_rented_home", "npc_hobford_agnes"),
        ("hobford_tailor_home", "npc_hobford_purl"),
        ("millstream_mill", "npc_valley_miller"),
        ("meadow_bothy", "npc_valley_shepherd"),
        ("hobford_forge_home", "npc_hobford_anvil"),
        ("millstream_goose_cottage", "npc_hobford_goose"),
    ] {
        crate::common::world::arrive_in(sim.app_mut(), room);
        sim.step_n(base(), 120);
        if !asleep(sim.world_mut(), who) {
            awake.push(format!("{room}: {}", state(sim.world_mut(), who)));
        }
    }
    assert!(awake.is_empty(), "{awake:#?}");
}

/// The people who are not in bed in their lodging when you come in at each of
/// `hours`. They have the evening to get there.
fn out_of_bed(hours: &[f32], lodgings: &[(&str, &[&str])]) -> Vec<String> {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;
    let mut awake = Vec::new();
    let mut sim = boot("hobford_town_office", 21.9);
    sim.world_mut().insert_resource(DormantJourneyPace(16));
    while hour(sim.world()) < 22.9 {
        sim.step_n(base(), 20);
    }
    for at in hours {
        set_hour(sim.world_mut(), *at);
        sim.step_n(base(), 180);
        for (room, people) in lodgings {
            crate::common::world::arrive_in(sim.app_mut(), room);
            sim.step_n(base(), 60);
            for who in *people {
                if !asleep(sim.world_mut(), who) {
                    awake.push(format!("{room} at {at}: {}", state(sim.world_mut(), who)));
                }
            }
        }
    }
    awake
}

/// Where the people of each town sleep. Hobford has a test of its own.
const LODGINGS: [(&str, &[&str]); 34] = [
    ("math_hotel_lobby", &["npc_peggy", "npc_victor"]),
    ("math_surveyors_office", &["npc_olivia", "npc_leib_knives", "npc_data_lovelace"]),
    ("frontier_capital_flat_arcade_lodging", &["npc_capital_landlady", "npc_capital_dispatcher", "npc_capital_vendor"]),
    ("frontier_capital_flat_cliff_block_0_0", &["npc_capital_clothier", "npc_capital_grocer"]),
    ("frontier_capital_flat_cliff_block_0_1", &["npc_capital_tinsmith"]),
    ("frontier_capital_flat_cliff_block_0_2", &["npc_capital_shopkeeper"]),
    ("frontier_capital_flat_cliff_block_1_0", &["npc_capital_salvager"]),
    ("frontier_capital_flat_ward_1_upper_house", &["npc_capital_bookseller"]),
    ("frontier_capital_flat_rail_workers_house", &["npc_capital_potter"]),
    ("pirate_sail_loft", &["npc_port_ines", "npc_port_agnes", "npc_port_bram", "npc_port_brine", "npc_port_tomas"]),
    ("pirate_port_tavern", &["npc_port_jory"]),
    ("ninja_village_dojo", &["npc_village_sato", "npc_village_kenji", "npc_village_moriyama", "npc_village_matsuda", "npc_village_daichi", "npc_village_ume"]),
    ("ninja_village_tea_room", &["npc_village_nagisa"]),
    ("frontier_livery", &["npc_frontier_clerk", "npc_frontier_foreman", "npc_frontier_crane_driver", "npc_frontier_yardmaster"]),
    ("frontier_wet_whistle", &["npc_frontier_laundress"]),
    ("frontier_lie_down_inn", &["npc_frontier_station_agent", "npc_frontier_mechanic"]),
    ("business_college_lecture_hall", &[
        "npc_business_barista", "npc_business_dirk_quarterly", "npc_business_solly_darity", "npc_business_records_clerk", "npc_sybil_reception",
        "npc_sybil_client",
    ]),
    ("business_patent_office", &["npc_business_justin_case"]),
    ("business_pawn_shop", &["npc_business_ward_count"]),
    ("brackenford_cooperage", &["npc_fantasy_cooper", "gnome_tinker"]),
    ("brackenford_cottage", &["npc_fantasy_broker", "gnome_forager"]),
    ("castle_godwin_kitchens", &["npc_castle_dunmore", "npc_evil_mudge"]),
    ("art_curators_studio", &["npc_art_pablo_peckasso"]),
    ("art_ultramarine_salon", &["npc_art_basketch", "npc_art_salvador_dolly", "npc_art_gertrude_stain", "npc_art_piet_mondriangle"]),
    ("art_lawn_green_house", &["npc_art_frida_collage", "npc_art_fanny_rabble", "npc_art_rob_boss"]),
    ("art_orchard_farmhouse", &["npc_art_vincent_van_goat", "npc_art_fran_millet", "npc_art_clementine"]),
    ("art_press_books", &["npc_art_quentin_leaf", "npc_art_ada_paren", "npc_art_ann_abel", "npc_art_scoop"]),
    ("art_crimson_stage", &["npc_art_tommy_wiseowl", "npc_art_wanda_drobe", "npc_art_rhubarb"]),
    ("art_alabaster_cathedral", &["npc_art_antoni_gaudy", "npc_art_chip_ashlar", "npc_art_marge_inal"]),
    ("art_sad_purple_clinic", &["npc_art_friedrich_niche", "npc_art_immanuel_cant", "npc_art_mort_tise", "npc_art_ella_gee"]),
    ("goodhart_rooms", &["npc_goodhart_ma_scutes", "npc_goodhart_norma_gauge", "npc_goodhart_mrs_tureen", "npc_goodhart_vatt"]),
    ("art_umber_shop", &["npc_art_matt_bevel", "npc_art_sienna_rawlings", "npc_art_char_cole"]),
    ("magical_pond_cottage", &["npc_frog_fred", "npc_toad_theo"]),
    ("eureka_observatory", &["npc_science_nikobolt", "npc_science_coulomba"]),
];

/// All of them are in bed from ten to four.
fn in_bed_at(hours: &[f32]) {
    let mut lodgings = LODGINGS.to_vec();
    lodgings.push(("art_library_of_endings", &["npc_art_edgar_allan_crow"]));
    let awake = out_of_bed(hours, &lodgings);
    assert!(awake.is_empty(), "{awake:#?}");
}

#[test]
fn the_lodgers_of_each_town_are_in_bed_before_midnight() {
    in_bed_at(&[22.9, 23.5]);
}

#[test]
fn the_lodgers_of_each_town_are_in_bed_after_midnight() {
    in_bed_at(&[0.5, 1.5]);
}

#[test]
fn the_lodgers_of_each_town_are_in_bed_until_four() {
    in_bed_at(&[2.5, 3.5]);
}

#[test]
fn the_streets_of_the_capital_are_empty_at_eleven() {
    let mut out = still_out("frontier_capital_market", 22.5, 23.0, &["npc_capital_vendor"]);
    out.extend(still_out("frontier_capital_terminus", 22.5, 23.0, &["npc_capital_dispatcher"]));
    out.extend(still_out("frontier_capital_salvage", 22.5, 23.0, &["npc_capital_salvager"]));
    assert!(out.is_empty(), "{out:#?}");
}

/// The residents here who are at work, on their way, or in a seat or a bed.
fn busy_people(world: &mut World) -> Vec<String> {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    // One who is at a stop of a round stands between two gestures.
    let works = |life: &Life| matches!(life.doing, Doing::Holding { .. });
    world
        .query::<(&CharacterForm, &Life, Option<&PinnedRow>, Option<&FurnitureUse>, &ambition_platformer2d::engine_core::BodyKinematics)>()
        .iter(world)
        .filter(|(_, life, row, seat, body)| works(life) || row.is_some_and(|row| !row.rows.is_empty()) || seat.is_some() || body.vel.x.abs() > 20.0)
        .map(|(form, ..)| form.id().to_owned())
        .collect()
}

/// You come into each of `rooms` at each hour from `from` to `until`. The people
/// have had the hour before to get there. In two seconds somebody there is at work, on their way, or in a seat or a bed.
/// Nobody waits for you to come.
fn busy_before_you_came(from: i32, until: i32, rooms: &[&str]) {
    use ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace;
    let mut still = Vec::new();
    let mut sim = boot("hobford_town_office", ((from + 23) % 24) as f32);
    // The clock jumps from hour to hour, so the walks out of view are short.
    sim.world_mut().insert_resource(DormantJourneyPace(32));
    sim.step_n(base(), 900);
    for at in from..until {
        set_hour(sim.world_mut(), at as f32 + 0.05);
        sim.step_n(base(), 180);
        for room in rooms {
            crate::common::world::arrive_in(sim.app_mut(), room);
            sim.step_n(base(), 120);
            let mut busy = busy_people(sim.world_mut());
            if busy.is_empty() {
                // One who comes in at the door in this tick does not move yet.
                sim.step_n(base(), 30);
                busy = busy_people(sim.world_mut());
            }
            println!("{room} at {at}: {busy:?}");
            if busy.is_empty() {
                let world = sim.world_mut();
                let there: Vec<String> = world.query::<(&CharacterForm, &Life)>().iter(world).map(|(form, _)| form.id().to_owned()).collect();
                let there: Vec<String> = there.iter().map(|who| state(sim.world_mut(), who)).collect();
                still.push(format!("{room} at {at}: {there:?} stand still"));
            }
        }
    }
    assert!(still.is_empty(), "nobody is busy in {still:#?}");
}

#[test]
fn a_room_is_busy_before_you_came_in_the_small_hours() {
    busy_before_you_came(0, 5, &["hobford_rented_home", "hobford_forge_home", "meadow_bothy", "business_associates_lobby"]);
}

#[test]
fn a_room_is_busy_before_you_came_early_in_the_morning() {
    busy_before_you_came(5, 8, &["frontier_capital_market", "business_associates_lobby", "pirate_port_tavern", "brackenford_inn", "hobford_plough"]);
}

const DAY_ROOMS: [&str; 9] = [
    "intro_hobford", "math_town_street", "frontier_capital_market", "pirate_port_gate_plaza", "ninja_village_street",
    "business_founders_plaza", "fantasy_brackenford", "art_painters_plaza", "magical_lilypad_dell",
];

#[test]
fn a_room_is_busy_before_you_came_in_the_morning() {
    busy_before_you_came(8, 12, &DAY_ROOMS);
}

#[test]
fn a_room_is_busy_before_you_came_in_the_afternoon() {
    // Rima has the stall alone, and from one to three she is out with the bread.
    let rooms: Vec<&str> = DAY_ROOMS.into_iter().filter(|room| *room != "frontier_capital_market").chain(["frontier_capital_salvage"]).collect();
    busy_before_you_came(12, 17, &rooms);
}

#[test]
fn a_room_is_busy_before_you_came_in_the_evening() {
    busy_before_you_came(17, 21, &[
        "hobford_plough", "frontier_wet_whistle", "pirate_port_tavern", "ninja_village_tea_room", "business_college_lecture_hall",
        "brackenford_inn",
    ]);
}

#[test]
fn a_room_is_busy_before_you_came_at_night() {
    busy_before_you_came(21, 24, &["hobford_plough", "hobford_forge_home", "meadow_bothy", "pirate_port_tavern", "business_associates_lobby"]);
}

/// The rooms where people live: supper, the last hour of the evening, and bed.
#[test]
fn a_home_is_busy_before_you_came_in_the_evening_and_at_night() {
    busy_before_you_came(20, 24, &[
        "frontier_capital_flat_cliff_block_0_0", "frontier_capital_flat_arcade_lodging", "castle_godwin_kitchens", "magical_pond_cottage",
        "eureka_observatory",
    ]);
}

#[test]
fn hypatia_is_busy_at_the_telescope_before_you_came_at_night() {
    // She walks the street until nine.
    busy_before_you_came(21, 24, &["math_observatory"]);
}

/// The company of the evening: they come in at the door, and they are there.
fn they_meet(rooms: &[(&str, &[&str])]) {
    for (room, people) in rooms {
        // The first shift ends at five and the second at six.
        let mut sim = boot(room, 17.9);
        let missing = wait_for(&mut sim, people, true, 20.5);
        assert!(missing.is_empty(), "{room}: {missing:#?} did not come");
    }
}

#[test]
fn the_port_and_the_village_meet_in_the_evening() {
    they_meet(&[
        ("pirate_port_tavern", &["npc_port_ines", "npc_port_tomas", "npc_port_agnes", "npc_port_jory", "npc_port_bram", "npc_port_brine"][..]),
        ("ninja_village_tea_room", &["npc_village_sato", "npc_village_nagisa", "npc_village_kenji", "npc_village_daichi", "npc_village_ume", "npc_village_moriyama", "npc_village_matsuda"][..]),
    ]);
}

#[test]
fn the_west_meets_in_the_evening() {
    they_meet(&[
        ("frontier_wet_whistle", &["npc_frontier_clerk", "npc_frontier_foreman", "npc_frontier_laundress", "npc_frontier_crane_driver", "npc_frontier_yardmaster"][..]),
        ("frontier_lie_down_inn", &["npc_frontier_station_agent", "npc_frontier_mechanic"][..]),
    ]);
}

#[test]
fn business_meets_in_the_evening() {
    they_meet(&[
        ("business_college_lecture_hall", &["npc_business_barista", "npc_business_dirk_quarterly", "npc_business_solly_darity", "npc_business_records_clerk"][..]),
        ("business_patent_office", &["npc_business_justin_case"][..]),
        ("business_pawn_shop", &["npc_business_ward_count"][..]),
    ]);
}

#[test]
fn brackenford_and_the_painters_meet_in_the_evening() {
    they_meet(&[
        ("art_curators_studio", &["npc_art_pablo_peckasso"][..]),
        ("art_library_of_endings", &["npc_art_edgar_allan_crow"][..]),
        ("brackenford_inn", &["npc_fantasy_cooper", "gnome_tinker", "npc_fantasy_broker", "gnome_forager"][..]),
    ]);
}

/// How the residents of `room` stand and walk from `from` until `until`: for how long
/// (s) two of them are over each other, for how long one shows the room its back, the
/// names, and the most people there at one time.
fn in_each_others_way(room: &str, from: f32, until: f32) -> (f32, f32, std::collections::BTreeMap<String, u32>, usize) {
    use ambition_platformer2d::engine_core::{AabbExt as _, BodyKinematics};
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let mut sim = boot(room, from);
    let (mut over, mut backs, mut who, mut most) = (0_u32, 0_u32, std::collections::BTreeMap::new(), 0);
    while hour(sim.world()) < until {
        sim.step(base());
        let world = sim.world_mut();
        let mut people: Vec<_> = world
            .query_filtered::<(&CharacterForm, &BodyKinematics, Option<&PinnedRow>), bevy::prelude::With<Life>>()
            .iter(world)
            .map(|(form, kin, row)| {
                let back = row.is_some_and(|row| row.rows.first().is_some_and(|row| *row == "idle_back"));
                (form.id().to_owned(), kin.aabb(), kin.vel.x, back)
            })
            .collect();
        people.sort_by(|a, b| a.0.cmp(&b.0));
        most = most.max(people.len());
        backs += people.iter().filter(|person| person.3).count() as u32;
        for (index, a) in people.iter().enumerate() {
            for b in &people[index + 1..] {
                // Two who meet go past each other.
                if a.1.strict_intersects(b.1) && a.2 * b.2 >= 0.0 && (a.2 != 0.0) == (b.2 != 0.0) {
                    over += 1;
                    *who.entry(format!("{} {}", a.0, b.0)).or_default() += 1;
                }
            }
        }
    }
    (over as f32 / 60.0, backs as f32 / 60.0, who, most)
}

/// The people of a village and of an inn do not stand or walk on each other, and none of
/// them turns their back to the room.
#[test]
fn people_keep_their_elbow_room() {
    // Two go back from the same door at the same time; they meet in the evening; the
    // master and his pupil; and the guests of an inn, who all come to one point.
    for (room, from, until, crowd) in
        [("ninja_village_street", 6.9, 7.8, 4), ("ninja_village_tea_room", 17.8, 19.0, 5), ("ninja_village_dojo", 9.0, 9.6, 2),
         ("hobford_plough", 18.0, 18.75, 6)]
    {
        let (over, backs, who, most) = in_each_others_way(room, from, until);
        println!("{room}: {over:.1} s over each other, {backs:.1} s backs, {who:?}, {most} people");
        assert!(most >= crowd, "premise: {most} people in {room}");
        assert!(over < 1.0, "{room}: {over} s over each other: {who:?}");
        assert_eq!(backs, 0.0, "{room}");
    }
}
