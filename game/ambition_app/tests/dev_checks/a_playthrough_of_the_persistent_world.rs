//! Dev checks of `crate::a_playthrough_of_the_persistent_world`: run when you change the rendered composition or its render app.

#![allow(unused_imports)]

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::{App, Entity, KeyCode};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, room_of};
use crate::alices_reading_reaches_bob::{
    the_player_enters, the_shipped_session, bag, flag, quest_step, talk_and_choose, ALICE_CHOICE, BOB_CHOICE,
    NOTE_FLAG, SURVEY_FLAG,
};
use crate::a_playthrough_of_the_persistent_world::*;

/// ⭐ PLAYABLE WHERE IT IS DRAWN. The same capability, route and hand-over in
/// the composition with a render app, and the same facts: the Blink in the
/// hand at Alice, the reading to Bob, and Alice's survey line open. The render
/// app runs on its own thread after `cleanup` (pipelined rendering), so the
/// test holds the wgpu device that the render app was given; a pixel of the
/// lock is `capture_scene`'s question. The control is `NoWindow`, which has
/// no device and no render app.
#[test]
#[ignore = "dev check: change the rendered composition or its render app"]
fn the_playthrough_runs_in_the_composition_that_draws_it() {
    let mut app = a_rendered_shipped_session();
    assert!(
        app.world().contains_resource::<bevy::render::renderer::RenderDevice>(),
        "this composition has no wgpu device, so nothing in it is drawn"
    );
    assert_eq!(live_room(&mut app), "central_hub_complex");
    let blink = SimId::placement(BLINK);
    take(&mut app, &blink);
    for room in ROUTE_TO_ALICE {
        go_through(&mut app, room);
    }
    assert!(the_player_holds(&mut app, &blink), "the Blink did not come along to Alice");
    talk_and_choose(&mut app, "npc_alice", ALICE_CHOICE);
    go_route(&mut app, TO_BOB);
    talk_and_choose(&mut app, "npc_bob", BOB_CHOICE);
    go_route(&mut app, BACK_TO_ALICE);
    assert!(
        flag(&app, SURVEY_FLAG) && !gate_stands(&app, RETURN_LOCK),
        "in the drawn game, the survey was handed over and Alice's survey line still stands"
    );
}

