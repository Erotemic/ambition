//! The Pirate Port (gate address SAILING): the gate plaza, the waterfront,
//! the tavern and the docks (`game/ambition_map_assets/ambition_content/generators/pirate_port/`).
//!
//! The shipped session puts the player in the gate plaza, where the gate
//! arrives. From there the player walks by keys (`common::walk`): the low road
//! east to the docks, the brig's yards to the crow's nest, and the high road
//! back west over the roofs to the plaza. It talks to each resident on the
//! way, takes the clerk's page and gives it back, and goes through the door
//! to the pirate cove and back. No step puts the body anywhere after the
//! arrival.

use ambition_platformer2d::engine_core as ae;

use crate::alices_reading_reaches_bob::flag;
use crate::common::world::{a_session_in, go, go_to, pickup_at, quest_completed, stand_primary_at, talk};
use crate::neighbor_prefetch_prepares_rooms::alice as primary_body;

const PLAZA: &str = "pirate_port_gate_plaza";
const WATERFRONT: &str = "pirate_port_waterfront";
const TAVERN: &str = "pirate_port_tavern";
const DOCKS: &str = "pirate_port_docks";
const COVE: &str = "pirate_cove";

/// ⭐ THE PORT IS A PLACE TO WALK AND TALK. The low road goes east from the
/// gate plaza to the docks; the brig's yards go up to the crow's nest, where
/// the clerk's page is; the high road goes back west over the roofs to the
/// plaza's balcony. Each resident talks. The page goes back to the clerk and
/// the quest is done. The docks' door goes to the pirate cove and back.
#[test]
#[ignore = "dev check: change the rooms or people of the Pirate Port"]
fn the_pirate_port_is_walked_round_its_loop_and_its_people_talk() {
    let mut app = a_session_in(PLAZA);

    talk(&mut app, "npc_port_ines", "You look worried.");
    assert!(flag(&app, "npc_pirate_port_ines_talked"), "talking to Ines is recorded");
    talk(&mut app, "npc_port_tomas", "Is the gate always like this?");

    // The low road.
    go(&mut app, WATERFRONT, Some("plaza_east_low"));
    talk(&mut app, "npc_port_agnes", "Ginger for the gate-sick?");
    go(&mut app, TAVERN, None);
    talk(&mut app, "npc_port_wren", "What do you serve?");
    talk(&mut app, "npc_pirate_heavy_broadside_bess", "Are you based in the cove?",
    );
    go(&mut app, WATERFRONT, None);
    go(&mut app, DOCKS, Some("waterfront_east_low"));
    talk(&mut app, "npc_port_jory", "What do you catch?");

    // Up the brig to the crow's nest, for the page. This is before the way
    // east: a body with the full kit can go east over the flying ship's
    // gangway and the crow's nest, and take the page as it passes.
    assert!(!flag(&app, "pirate_port_manifest_found"), "control: the page is not taken before the climb");
    let page = pickup_at(&mut app, "pirate_port_manifest_found");
    go_to(&mut app, page, "the page in the crow's nest");
    assert!(flag(&app, "pirate_port_manifest_found"), "the page is taken in the crow's nest at {page:?}");

    // The way on to the cove, and back.
    talk(&mut app, "npc_port_bram", "What is past that door?");
    go(&mut app, COVE, None);
    go(&mut app, DOCKS, Some("pirate_cove_port_door"));

    // The high road home.
    go(&mut app, WATERFRONT, Some("docks_west_high"));
    go(&mut app, PLAZA, Some("waterfront_west_high"));
    let at = primary_body(&mut app);
    let y = app.world().get::<ae::BodyKinematics>(at).expect("a body").pos.y;
    assert!(y < 500.0, "the high road arrives on the plaza's balcony (y {y})");

    assert!(!quest_completed(&app, "pirate_port_lost_manifest"), "control: the quest waits for the page to go back");
    talk(&mut app, "npc_port_ines", "Hand her the page.");
    assert!(flag(&app, "pirate_port_manifest_returned"), "Ines has her page");
    assert!(quest_completed(&app, "pirate_port_lost_manifest"), "the quest is done");
}

/// The crane's sling waits on the pier, takes a rider up to the warehouse
/// roof, and the roof leads to the flying ship's gangway.
#[test]
#[ignore = "dev check: change the crane's sling or the flying ship of the docks"]
fn the_cranes_sling_lifts_a_rider_to_the_warehouse_roof() {
    let mut app = a_session_in(DOCKS);
    let feet = |app: &mut bevy::app::App| {
        let body = primary_body(app);
        let body = *app.world().get::<ae::BodyKinematics>(body).expect("a body");
        body.pos.y + body.size().y / 2.0
    };
    // Over the sling, which rests with its top at y 752.
    stand_primary_at(&mut app, ae::Vec2::new(1275.0, 715.0));
    let start = feet(&mut app);
    assert!(start > 700.0, "control: the ride starts at the pier (feet at y {start})");
    let mut top = start;
    for _ in 0..400 {
        app.update();
        top = top.min(feet(&mut app));
    }
    // The roof is at y 448. The sling stops its own thickness (16) over it, as
    // it rests on the pier.
    assert!((top - 432.0).abs() < 4.0, "the rider comes up a step over the roof (feet at y {top})");
}
