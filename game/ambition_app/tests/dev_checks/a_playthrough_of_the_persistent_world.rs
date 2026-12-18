//! Dev checks of `crate::a_playthrough_of_the_persistent_world`: run when you change the rendered composition or its render app.

#![allow(unused_imports)]

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::{App, Entity, KeyCode};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, room_of};
use crate::alices_reading_reaches_bob::{
    the_player_enters, the_shipped_session, bag, flag, talk_and_choose, ACCEPT_CHOICE, BOB, DELIVERED_FLAG,
    MAP_CHOICE, FIELD_SURVEY,
};
use crate::a_playthrough_of_the_persistent_world::*;

/// ⭐ PLAYABLE WHERE IT IS DRAWN. The same capability, route and errand in
/// the composition with a render app, and the same facts: the Blink in the
/// hand at Alice, the message to Bob, and the map in the bag. The render
/// app runs on its own thread after `cleanup` (pipelined rendering), so the
/// test holds the wgpu device that the render app was given. The control is
/// `NoWindow`, which has no device and no render app.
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
    go_route(&mut app, ROUTE_TO_ALICE);
    assert!(the_player_holds(&mut app, &blink), "the Blink did not come along to Alice");
    talk_and_choose(&mut app, "npc_alice", ACCEPT_CHOICE);
    go_route(&mut app, &["intro_hobford_lane", "intro_woods", "intro_high_meadow", BOB]);
    talk_and_choose(&mut app, "npc_bob", MAP_CHOICE);
    assert!(
        flag(&app, DELIVERED_FLAG) && bag(&app, FIELD_SURVEY) == 1,
        "in the drawn game, the message reached Bob and the map is in the bag"
    );
}
