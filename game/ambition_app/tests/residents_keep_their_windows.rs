#![cfg(feature = "rl_sim")]
//! A window of a resident's day happens on an ordinary day: the walk to it
//! fits, the hour does not cut it, and a room that you open is under way.
//! (`docs/planning/engine/resident-days-review.md`)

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
    let life = body_of(world, character).and_then(|body| world.get::<Life>(body)).map(|life| format!("{life:?}"));
    let roads: Vec<_> = world.resource::<Journeys>().records.values().map(|journey| (&journey.room, &journey.place)).collect();
    format!("{character}: {life:?}; journeys {roads:?}")
}

/// `character`'s window is done while Scout watches in `room`: the day starts
/// at `from`, an hour before it opens, and the window closes at `until`.
fn happens(room: &str, character: &str, window: &str, from: f32, until: f32) {
    let mut sim = boot(room, from);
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

/// Mutton has an hour or more by the inn's door, and he is in bed well
/// before midnight.
#[test]
fn mutton_has_time_at_the_inn_and_goes_home_to_bed() {
    let mut sim = boot("hobford_plough", 15.0);
    let mut arrived = None;
    while hour(sim.world()) < 19.0 {
        sim.step(base());
        if arrived.is_none() && fact(sim.world(), "npc_valley_shepherd", "by_the_inn_door") {
            arrived = Some(hour(sim.world()));
        }
    }
    assert!(arrived.is_some_and(|at| at <= 18.0), "he came at {arrived:?}: {}", state(sim.world_mut(), "npc_valley_shepherd"));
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
            && world.get::<Life>(body).and_then(|life| life.claim.as_deref()).is_some_and(|bed| bed.contains("bed"))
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

/// The rows that `character` holds a pose in, and the places (to 20 px) where it
/// does so, while the clock goes from `from` to `until` in `room`; and for how
/// many seconds it holds one.
fn at_work(room: &str, character: &str, from: f32, until: f32) -> (Vec<String>, Vec<i32>, f32) {
    use ambition_platformer2d::sprite_sheet::character::PinnedRow;
    let mut sim = boot(room, from);
    let (mut rows, mut places, mut ticks) = (Vec::new(), Vec::new(), 0);
    while hour(sim.world()) < until {
        sim.step(base());
        let world = sim.world_mut();
        let Some(body) = body_of(world, character) else { continue };
        let Some(row) = world.get::<PinnedRow>(body).and_then(|pinned| pinned.rows.first().map(ToString::to_string)) else { continue };
        let x = world.get::<ambition_platformer2d::engine_core::BodyKinematics>(body).expect("a body").pos.x;
        ticks += 1;
        if !rows.contains(&row) {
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
