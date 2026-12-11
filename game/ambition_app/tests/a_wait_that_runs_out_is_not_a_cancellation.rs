#![cfg(feature = "rl_sim")]
//! Stopping waiting, cancelling and answering are three things.
//!
//! A caller that stops waiting for a command's answer leaves the work alone:
//! it goes on, and its owner still answers it. A cancellation goes to the
//! work's native owner, which stops it and answers the ticket `canceled`,
//! or refuses when the work already answered. The hub's dog walking to the
//! basement door is the work, and the scout drawing and throwing a bomb.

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
    for (if_late, walks_on) in [("Abandon", true), ("Cancel", false)] {
        let mut scenario = Scenario::in_room("central_hub_complex");
        let dog = the_dog(&mut scenario);
        scenario.play(&format!(
            r#"(beats: [Attempt(line: "{WALK}", seconds_at_most: 0.25, if_late: {if_late},
                otherwise: [Command(line: "world.set_flag scene_stopped_waiting true")])])"#
        ));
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

/// The scout, who draws and throws in these scenes.
const SCOUT: &str = "player_robot_v3";

/// A CANCELLED DRAW IS SETTLED BEFORE IT ANSWERS. The bomb the draw spent is
/// back in the scout's goods the moment the cancellation answers, so the
/// next draw takes it at once; a second cancellation, or one after the grip
/// answered, finds the answer. A throw cancelled before its release lets go
/// of nothing.
#[test]
fn a_cancelled_draw_gives_its_bomb_back_before_it_answers() {
    let mut scenario = Scenario::in_room("central_hub_complex");
    scenario.run(&format!("actor.give {SCOUT} bomb 1")).expect("the scout takes a bomb");
    let carries = format!("actor.carries {SCOUT} bomb 1");
    let holds = format!("actor.holds {SCOUT} bomb");
    let draw = format!("actor.draw {SCOUT} bomb");

    let first = scenario.ask(&draw);
    scenario.sim.step(base());
    assert!(!scenario.holds(&carries) && scenario.answer(&first).is_none(), "premise: the draw spent the bomb and has not gripped");
    assert_eq!(scenario.cancel(&first), Ok(()));
    assert!(scenario.holds(&carries), "the bomb is back in the goods when the cancellation answers");
    let answer = scenario.answer(&first).expect("a cancellation answers at once");
    assert!(answer.as_ref().is_err_and(|why| why.contains("caller_canceled")), "{answer:?}");
    assert_eq!(scenario.cancel(&first), Err("cancel_already_terminal"), "a second cancellation finds the answer");

    let again = scenario.ask(&draw);
    assert_eq!(scenario.until_answered(&again, 2.0).as_deref(), Ok("item_drawn"), "the returned bomb is drawn at once");
    assert!(scenario.holds(&holds));
    assert_eq!(scenario.cancel(&again), Err("cancel_already_terminal"), "a draw that answered first keeps its answer");

    let throw = scenario.ask(&format!("actor.throw_at {SCOUT} npc_door"));
    scenario.sim.step(base());
    assert_eq!(scenario.cancel(&throw), Ok(()));
    scenario.sim.step_n(base(), 40);
    assert!(scenario.holds(&holds), "the cancelled throw let go of nothing");
}

/// A SCENE THAT CANCELS A DRAW REWINDS TO THE SAME GOODS. Under the sync
/// test every tick runs twice; the scene's `Attempt` runs out before the
/// grip and cancels, and the bomb is back in the goods, the hand empty, on
/// every run of every tick.
#[test]
fn a_scene_that_cancels_a_draw_is_settled_the_same_on_every_rewind() {
    let mut scenario = Scenario::rewinding_in_room("central_hub_complex");
    scenario.play(&format!(
        r#"(beats: [Command(line: "actor.give {SCOUT} bomb 1"),
            Attempt(line: "actor.draw {SCOUT} bomb", seconds_at_most: 0.05, if_late: Cancel,
                otherwise: [Command(line: "world.set_flag draw_cancelled true")])])"#
    ));
    scenario.until("world.flag_set draw_cancelled", 2.0).expect("the scene cancelled the draw");
    assert!(scenario.holds(&format!("actor.carries {SCOUT} bomb 1")), "the cancelled draw gave its bomb back");
    scenario.sim.step_n(base(), 40);
    assert!(!scenario.holds(&format!("actor.holds {SCOUT} bomb")), "no grip came after the cancellation");
    assert!(scenario.holds(&format!("actor.carries {SCOUT} bomb 1")));
}
