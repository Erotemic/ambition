#![cfg(feature = "rl_sim")]
//! A fetch asked in the words a scene uses, through the composed engine's
//! own admission (`common::scenario`).
//!
//! The hub's dog is first walked to the basement's NPC door by a line that
//! asks for its result, which the walk answers when the dog stands there.
//! Then it is sent for the Blink by an authored line, and the question a
//! scene waits on says when it holds it. A second fetch, with that hand full,
//! is refused when it is asked, with its reason: a body holds one thing, and a
//! scene that waited on a fetch the errand would refuse at the item waited
//! for nothing.

use crate::common::scenario::Scenario;

const FETCH: &str = "actor.fetch npc_companion_dog ground_blink runs_where_sent";
const HOLDS: &str = "actor.holds_item npc_companion_dog ground_blink";
const WALK: &str = "actor.walk_to npc_companion_dog npc_door runs_where_sent";

#[test]
fn the_dog_fetches_the_blink_and_a_fetch_with_its_hand_full_is_refused_when_asked() {
    let mut scenario = Scenario::in_room("central_hub_complex");
    assert!(!scenario.holds(HOLDS), "premise: the Blink lies in the hub");
    assert_eq!(scenario.result_of(WALK, 30.0).as_deref(), Ok("arrived"), "the walk answers when it ends");
    scenario.run(FETCH).expect("the dog, its hand empty, is sent for the Blink");
    scenario.until(HOLDS, 30.0).expect("the dog takes the Blink");

    let refused = scenario.run(FETCH).expect_err("a fetch with a full hand is refused when it is asked");
    assert!(refused.contains("hand is not empty"), "the refusal does not say why: {refused}");
    assert!(scenario.holds(HOLDS), "the refused fetch changed nothing");
}
