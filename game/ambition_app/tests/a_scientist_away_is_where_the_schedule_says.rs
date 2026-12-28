#![cfg(feature = "rl_sim")]
//! RADIANT-NPC-HTN slice 5: offscreen and re-entry.
//!
//! The player leaves the coil lab at half past ten and comes back at half
//! past seven in the evening. Nobody simulated the lab in between: the room was
//! not live. Each scientist stands where the schedule puts them at that hour,
//! read against the schedule, not against a recorded run: Nikobolt (8-12-18)
//! has gone home to the observatory; Coulomba (10-13-20) is still at the bench,
//! with the facts of a working day: experiments done, and lunch eaten.

use crate::breakable_respawn_across_rooms::cross_to;
use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::lives::life::{Life, Value};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::time::{DayClock, DayCycle};
use bevy::prelude::Entity;

const LAB: &str = "eureka_coil_lab";
const QUAD: &str = "eureka_quad";
const OBSERVATORY: &str = "eureka_observatory";
const NIKOBOLT: &str = "npc_science_nikobolt";
const COULOMBA: &str = "npc_science_coulomba";
const WORKBENCH_X: f32 = 1072.0;

fn body(sim: &mut ambition_app::Platformer2dSimHarness, character: &str) -> Option<Entity> {
    let world = sim.world_mut();
    world.query::<(Entity, &CharacterForm)>().iter(world).find(|(_, worn)| worn.id() == character).map(|(entity, _)| entity)
}

fn set_the_clock(sim: &mut ambition_app::Platformer2dSimHarness, hour: f32) {
    let world = sim.world_mut();
    let cycle = *world.resource::<DayCycle>();
    *world.resource_mut::<DayClock>() = DayClock::at_hour(&cycle, hour);
}

fn life_of(sim: &mut ambition_app::Platformer2dSimHarness, character: &str) -> (Life, ae::Vec2) {
    let body = body(sim, character).unwrap_or_else(|| panic!("the lab stages {character}"));
    let life = sim.world().get::<Life>(body).cloned().unwrap_or_else(|| panic!("{character} has a life"));
    (life, sim.world().get::<ae::BodyKinematics>(body).expect("a body").pos)
}

#[test]
fn back_in_the_evening_each_scientist_is_where_the_schedule_says() {
    // Coulomba is at home until ten.
    use ambition_app::rl_sim::AmbitionSim;
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options(LAB).with_start_hour(10.5),
    )
    .expect("the lab boots");
    sim.step_n(base(), 60);
    let (nikobolt, _) = life_of(&mut sim, NIKOBOLT);
    assert_eq!(nikobolt.facts.get("ate"), Some(&Value::Bool(false)), "premise: nobody has eaten at half past ten");

    // Leave; the lab is not live while the player is away.
    assert_eq!(cross_to(&mut sim, QUAD), QUAD);
    sim.step_n(base(), 30);
    assert!(body(&mut sim, NIKOBOLT).is_none(), "premise: the lab is not live, and nobody in it is simulated");
    set_the_clock(&mut sim, 19.5);
    // The clock jumped, so his walk home is short.
    sim.world_mut().insert_resource(ambition_platformer2d::runtime::journey_dormancy::DormantJourneyPace(32));
    sim.step_n(base(), 600);

    // Come back at half past seven in the evening.
    assert_eq!(cross_to(&mut sim, LAB), LAB);
    sim.step_n(base(), 60);
    assert!(body(&mut sim, NIKOBOLT).is_none(), "after six Nikobolt is still in the lab");
    let (coulomba, at) = life_of(&mut sim, COULOMBA);
    println!("Coulomba at x {} (the bench at {WORKBENCH_X}): {:?}", at.x, coulomba.facts);
    assert_eq!(coulomba.facts.get("at_lab"), Some(&Value::Bool(true)), "before eight Coulomba is not at the lab");
    assert_eq!(coulomba.facts.get("ate"), Some(&Value::Bool(true)), "her lunch at one did not happen while she was away");
    assert!(experiments(&coulomba) >= 1, "a working day away did no experiment");
    assert!((at.x - WORKBENCH_X).abs() < 64.0, "at work, Coulomba stands at x {} and not at the bench", at.x);

    crate::common::world::arrive_in(sim.app_mut(), OBSERVATORY);
    sim.step_n(base(), 60);
    let (nikobolt, at) = life_of(&mut sim, NIKOBOLT);
    println!("Nikobolt at {at:?}: {:?}", nikobolt.facts);
    assert_eq!(nikobolt.facts.get("at_home"), Some(&Value::Bool(true)), "after six Nikobolt has not gone home");

    // The next morning nobody sees him walk to work.
    assert_eq!(cross_to(&mut sim, QUAD), QUAD);
    set_the_clock(&mut sim, 7.9);
    sim.step_n(base(), 30);
    set_the_clock(&mut sim, 8.1);
    sim.step_n(base(), 600);
    assert_eq!(cross_to(&mut sim, LAB), LAB);
    sim.step_n(base(), 60);
    assert!(body(&mut sim, NIKOBOLT).is_some(), "at eight Nikobolt is not back in the lab");
}

fn experiments(life: &Life) -> i64 {
    match life.facts.get("experiments") {
        Some(Value::Int(count)) => *count,
        _ => 0,
    }
}

/// ⭐ A SAVED DAY COMES BACK AFTER A LOAD. Nikobolt's experiment at half past
/// nine is in the save's lives; a session started from that save builds him
/// with it (his life is the saved one, caught up to the new clock). The
/// control: a session started without the save builds him with none.
#[test]
fn a_saved_life_comes_back_in_a_session_started_from_the_save() {
    let mut sim = fixed_60hz_room_sim(LAB);
    sim.step(base());
    set_the_clock(&mut sim, 9.5);
    let mut done = false;
    for _ in 0..60 * 40 {
        sim.step(base());
        if experiments(&life_of(&mut sim, NIKOBOLT).0) >= 1 {
            done = true;
            break;
        }
    }
    assert!(done, "premise: Nikobolt did an experiment at half past nine");
    sim.step_n(base(), 5);
    let save = sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().clone();
    let saved = save.lives().iter().find(|life| life.character == NIKOBOLT).cloned();
    assert!(
        saved.as_ref().is_some_and(|life| life.facts.contains("\"experiments\":Int(1)")),
        "the save does not keep Nikobolt's experiment: {saved:?}"
    );

    use ambition_app::rl_sim::AmbitionSim;
    let mut loaded = ambition_app::Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options(LAB).with_save(save.clone()),
    )
    .expect("the lab boots from the save");
    loaded.step_n(base(), 60);
    let (life, _) = life_of(&mut loaded, NIKOBOLT);
    assert_eq!(experiments(&life), 1, "the session started from the save built Nikobolt without his experiment: {life:?}");
    // And the clock goes on at the saved hour, the one his life planned in,
    // not at the cycle's start hour.
    let saved_clock = save
        .section::<ambition_platformer2d::lives::life::DayClockSection>()
        .value()
        .expect("the save keeps the day clock");
    assert!(saved_clock.day == 1 && saved_clock.seconds > 0, "premise: a clock of day 1: {saved_clock:?}");
    let saved_hour = {
        let cycle = *sim.world().resource::<DayCycle>();
        DayClock { day: saved_clock.day, seconds: saved_clock.seconds as f32 }.hour(&cycle)
    };
    assert!((9.0..10.5).contains(&saved_hour), "premise: the save's clock is at the experiment's hour: {saved_hour}");
    assert!((hour(&loaded) - saved_hour).abs() < 0.5, "the session from the save is at {} o'clock, not the saved {saved_hour}", hour(&loaded));

    let mut fresh = fixed_60hz_room_sim(LAB);
    fresh.step_n(base(), 60);
    let (life, _) = life_of(&mut fresh, NIKOBOLT);
    assert_eq!(experiments(&life), 0, "control: a session without the save built Nikobolt with an experiment");
    assert!((hour(&fresh) - saved_hour).abs() > 1.0, "control: a session without the save is at the saved hour too");
}

/// The hour of `sim`'s day clock.
fn hour(sim: &ambition_app::Platformer2dSimHarness) -> f32 {
    let world = sim.world();
    world.resource::<DayClock>().hour(world.resource::<DayCycle>())
}
