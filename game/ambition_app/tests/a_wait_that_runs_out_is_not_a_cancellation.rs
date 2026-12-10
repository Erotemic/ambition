#![cfg(feature = "rl_sim")]
//! Stopping waiting, cancelling and answering are three things.
//!
//! A caller that stops waiting for a command's answer leaves the work alone:
//! it goes on, and its owner still answers it. A cancellation goes to the
//! work's native owner, which stops it and answers the ticket `canceled`,
//! or refuses when the work already answered. The hub's dog walking to the
//! basement door is the work.

use crate::common::base;
use crate::common::scenario::Scenario;
use ambition_platformer2d::actors::body::visit::{Visit, VisitOutcome};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use bevy::prelude::Entity;

const WALK: &str = "actor.walk_to npc_companion_dog npc_door runs_where_sent";

fn the_dog(scenario: &mut Scenario) -> Entity {
    let world = scenario.sim.world_mut();
    world
        .query::<(Entity, &CharacterForm)>()
        .iter(world)
        .find(|(_, worn)| worn.id() == "npc_companion_dog")
        .map(|(entity, _)| entity)
        .expect("the hub stages the authored dog")
}

fn where_is(scenario: &Scenario, dog: Entity) -> ae::Vec2 {
    scenario.sim.world().get::<ae::BodyKinematics>(dog).expect("the dog has a body").pos
}

#[test]
fn a_walk_left_alone_still_answers_and_a_cancelled_walk_stops_where_it_is() {
    let mut scenario = Scenario::in_room("central_hub_complex");
    let dog = the_dog(&mut scenario);

    // Cancelled while it walks: the dog stops where it stands, and the
    // ticket says so instead of `arrived`.
    let asked = scenario.ask(WALK);
    scenario.sim.step_n(base(), 30);
    assert_eq!(scenario.answer(&asked), None, "premise: the walk is still under way");
    let start = where_is(&scenario, dog);
    let far = scenario.sim.world().get::<Visit>(dog).expect("premise: the walk's place").place;
    assert!((far - start).length() > 32.0, "premise: the dog is not at the door yet");
    assert_eq!(scenario.cancel(&asked), Ok(()), "the walk's owner stops it");
    let answer = scenario.answer(&asked).expect("a cancellation answers the ticket at once");
    assert!(answer.as_ref().is_err_and(|why| why.contains("caller_canceled")), "{answer:?}");
    assert!(
        scenario.sim.world().get::<Visit>(dog).is_some_and(|visit| visit.reply.is_none() && visit.place != far),
        "the dog is held where it stood, not at the door"
    );
    // The walk ends where the dog stood, as if it had arrived there; what it
    // does after an arrival is its brain preset's, as after any walk.
    scenario.sim.step_n(base(), 20);
    let held = scenario.sim.world().get::<Visit>(dog).expect("the dog is held").clone();
    assert_eq!((held.place, held.outcome), (start, VisitOutcome::Arrived), "the cancelled walk did not end where it stood");
    assert_eq!(scenario.answer(&asked), Some(answer), "the walk answered nothing more");

    // Left alone after its caller stopped waiting: it goes on, and answers.
    let asked = scenario.ask(WALK);
    assert!(scenario.until_answered(&asked, 0.2).is_err(), "premise: the caller stops waiting before the end");
    assert_eq!(scenario.until_answered(&asked, 30.0).as_deref(), Ok("arrived"), "the walk went on to its end");

    // Cancelled after it answered: the answer stands.
    assert_eq!(scenario.cancel(&asked), Err("cancel_already_terminal"));
    assert_eq!(scenario.answer(&asked).map(|answer| answer.ok()), Some(Some("arrived".to_owned())));
}

/// A SCENE'S `Attempt` THAT RUNS OUT SAYS WHAT BECOMES OF ITS WORK. Either way
/// the scene goes on with `otherwise`; `Abandon` leaves the walk going, and
/// `Cancel` has the walk's owner stop it first.
#[test]
fn a_scene_that_stops_waiting_leaves_or_cancels_the_walk_as_it_says() {
    use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneRuntime, CutsceneScript};
    use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
    use bevy::prelude::With;
    for (if_late, walks_on) in [("Abandon", true), ("Cancel", false)] {
        let mut scenario = Scenario::in_room("central_hub_complex");
        let dog = the_dog(&mut scenario);
        let world = scenario.sim.world_mut();
        let room = world
            .query_filtered::<&LiveRoomInstance, With<RoomInstanceRoot>>()
            .iter(world)
            .next()
            .expect("the hub is live")
            .ordinal();
        let scene = format!(
            r#"(beats: [Attempt(line: "{WALK}", seconds_at_most: 0.25, if_late: {if_late},
                otherwise: [Command(line: "world.set_flag scene_stopped_waiting true")])])"#
        );
        let script = CutsceneScript::composed("stops_waiting", &scene).expect("the scene composes");
        world.insert_resource(ActiveCutscene::playing(CutsceneRuntime::new(script), Some(room)));
        scenario.until("world.flag_set scene_stopped_waiting", 2.0).expect("the scene went on without an answer");
        // The walk's own visit, at the door, still answering the scene.
        let walking = scenario.sim.world().get::<Visit>(dog).is_some_and(|visit| visit.reply.is_some());
        assert_eq!(
            walking,
            walks_on,
            "`{if_late}`: the walk {} after the scene stopped waiting",
            if walks_on { "was stopped" } else { "went on" }
        );
    }
}
