//! Dev checks of `crate::the_gate_network`: run when you change the rooms that the gates reach, or their routes.

#![allow(unused_imports)]

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::AabbExt as _;
use ambition_content::gate_network::gate_address_known_flag;
use ambition_platformer2d::world::rooms::{
    GateNetworkState, GatePortalPhases, GateTerminalAction, GateTerminalIntent,
};
use crate::common::walk::{walk_to, Pad};
use crate::common::{base, finish_passages, fixed_60hz_room_options};
use crate::the_gate_network::*;

/// Acceptance 2: each public address reaches its arrival from a fresh save
/// with nothing known, and the arrival's terminal takes the traveller to the
/// capital by the address written on it (LEGAL; the capital posts home). ASCENT starts the gravity trail, not GNU-ton's
/// arena; CITADEL lands in the forest outside Castle Godwin, not its throne.
#[test]
#[ignore = "dev check: change the rooms that the gates reach, or their routes"]
fn each_destination_is_reached_from_the_hub_and_its_terminal_leads_to_the_capital() {
    for (address, room_id, ring, terminal) in [
        ("GENESIS", "primeval_trailhead", "primeval_trailhead_gate", "primeval_gate_terminal"),
        ("CITADEL", "evil_gate_forest", "evil_gate_return_zone", "evil_gate_terminal"),
        ("ASCENT", "gnu_ton_orchard", "orchard_gate", "orchard_gate_terminal"),
        ("GALACTIC", "orbital_station_gate_dock", "orbital_station_gate_arrival", "orbital_station_gate_terminal"),
        ("SAILING", "pirate_port_gate_plaza", "pirate_port_gate_arrival", "pirate_port_gate_terminal"),
        ("SILENT", "ninja_village_gate_shrine", "ninja_village_gate_arrival", "ninja_village_gate_terminal"),
        ("ALDENTE", "noodle_village_square", "noodle_village_gate", "noodle_village_gate_terminal"),
        ("DESTINY", "magical_gate_garden", "magical_gate_zone", "magical_gate_terminal"),
        ("EASEL", "art_painters_plaza", "art_plaza_gate", "art_gate_terminal"),
        ("DYNASTIC", "history_cradle", "history_cradle_gate", "history_gate_terminal"),
        ("ANTILLES", "history_haitian_revolution", "history_ayiti_gate", "history_ayiti_terminal"),
        ("TILLAGE", "intro_gate_clearing", "hobford_gate_zone", "hobford_gate_terminal"),
    ] {
        let mut sim = room(HUB);
        assert_eq!(travel(&mut sim, HUB_TERMINAL, HUB_RING, address), room_id, "`{address}`");
        assert!(standing_in(&mut sim, ring), "`{address}` comes out of `{ring}`");
        assert_eq!(travel(&mut sim, terminal, ring, "LEGAL"), CAPITAL, "LEGAL from `{address}`");
        assert!(standing_in(&mut sim, CAPITAL_RING), "out of the capital's ring from `{address}`");
    }
}


/// Item 7, the early way: without clearance the annex's checkpoint stops a
/// standing traveller, and the maintenance crawlway under it takes a
/// crouching one. The military ring dials its survey ring (TESLA). No faction
/// refuses a dial (Jon, 2026-10-24): the public gate dials both military
/// addresses too, and the crawlway grants no clearance.
#[test]
#[ignore = "dev check: change the rooms that the gates reach, or their routes"]
fn the_military_gate_is_reached_early_by_the_crawlway() {
    let mut sim = into_the_annex(Default::default());
    let walk = AgentAction { move_x: 1.0, ..base() };
    let past = |o: &ambition_app::AgentObservation| o.player_pos.0 > CHECKPOINT.1 + 20.0;
    assert!(!hold_until(&mut sim, walk.clone(), 240, past), "a standing traveller walked through the checkpoint");
    assert!(sim.observation().player_pos.0 < CHECKPOINT.0, "the checkpoint stops a standing traveller at its face");
    // Back off the face, then crouch and walk the crawlway.
    hold_until(&mut sim, AgentAction { move_x: -1.0, ..base() }, 30, |o| o.player_pos.0 < CHECKPOINT.0 - 80.0);
    let crawl = AgentAction { move_x: 1.0, move_y: 1.0, ..base() };
    assert!(
        hold_until(&mut sim, crawl, 600, past),
        "a crouching traveller goes under the checkpoint by the crawlway (at {:?}, {})",
        sim.observation().player_pos,
        sim.observation().body_mode,
    );
    assert!(!save(&mut sim).flag(CLEARANCE), "the crawlway grants no clearance");
    // Stand up past the checkpoint before the walk to the terminal.
    for _ in 0..20 {
        sim.step(base());
    }

    assert_eq!(travel(&mut sim, ANNEX_TERMINAL, ANNEX_RING, "TESLA"), "gnu_ton_works_approach");
    assert!(standing_in(&mut sim, "trail_survey_gate"), "the traveller comes out of the survey ring");

    let mut hub = room_with(HUB, save(&mut sim));
    open_terminal(&mut hub, HUB_TERMINAL, HUB_RING);
    assert_eq!(dial(&mut hub, HUB_RING, "SENTINEL"), "link", "no faction refuses the public gate");
    assert_eq!(dial(&mut hub, HUB_RING, "TESLA"), "link");
}


/// Item 7, the later way: the clearance (the General gives it once Castle
/// Godwin's dog is down) opens the checkpoint for a standing traveller who
/// came by the public gate.
#[test]
#[ignore = "dev check: change the rooms that the gates reach, or their routes"]
fn the_military_clearance_opens_the_checkpoint() {
    let mut cleared = ambition_platformer2d::session::AmbitionGameSaveData::default();
    cleared.set_flag(CLEARANCE, true);
    let mut sim = room_with(HUB, cleared);
    assert_eq!(travel(&mut sim, HUB_TERMINAL, HUB_RING, "SENTINEL"), ANNEX);
    assert!(standing_in(&mut sim, ANNEX_RING));
    let walk_west = AgentAction { move_x: -1.0, ..base() };
    assert!(
        hold_until(&mut sim, walk_west, 600, |o| o.player_pos.0 < CHECKPOINT.0 - 40.0),
        "the checkpoint is open with the clearance (at {:?})",
        sim.observation().player_pos,
    );
}


/// Magical's local arches (WORLD-LAYERS MG-2), played: from the heights' arch
/// a gate address is the wrong kind and the heart's arch is out of reach; the
/// keep's arch answers and the traveller comes out of it in the Void Castle;
/// from there the heart's arch answers, so the heart is two hops from the
/// heights.
#[test]
#[ignore = "dev check: change the rooms that the gates reach, or their routes"]
fn magicals_arches_hop_within_their_reach_and_chain_past_it() {
    const HEIGHTS_ARCH: &str = "magical_heights_arch";
    const KEEP_ARCH: &str = "magical_keep_arch";
    let mut sim = room("magical_starlight_heights");
    open_terminal(&mut sim, "magical_heights_arch_terminal", HEIGHTS_ARCH);
    assert_eq!(dial(&mut sim, HEIGHTS_ARCH, "DESTINY"), "wrong_kind", "an arch does not dial a gate");
    assert_eq!(dial(&mut sim, HEIGHTS_ARCH, "CANDLE"), "out_of_reach", "the heart is farther than the heights' arch reaches");
    ask(&mut sim, HEIGHTS_ARCH, GateTerminalAction::Close);
    assert_eq!(travel(&mut sim, "magical_heights_arch_terminal", HEIGHTS_ARCH, "CASTLE"), "magical_void_keep");
    assert!(landed_at(&mut sim, KEEP_ARCH), "the traveller comes out of the keep's arch");
    // The keep's arch is still the open end of the link the traveller came
    // by, so this dial is a redial: the old wormhole closes before the new
    // one opens (GATE-REDIAL), longer than `travel` waits.
    open_terminal(&mut sim, "magical_keep_arch_terminal", KEEP_ARCH);
    assert_eq!(dial(&mut sim, KEEP_ARCH, "CANDLE"), "link", "the keep's arch reaches the heart's");
    ask(&mut sim, KEEP_ARCH, GateTerminalAction::Close);
    for _ in 0..300 {
        if portal_on(&mut sim, KEEP_ARCH) && network(&mut sim).route_from(KEEP_ARCH).is_some() {
            break;
        }
        sim.step(base());
    }
    assert_eq!(go_through(&mut sim, KEEP_ARCH), "magical_void_heart");
    assert!(landed_at(&mut sim, "magical_heart_arch"), "and out of the heart's arch");
}


/// The Jungle's arches (WORLD-LAYERS JL-2), played from the trailhead.
/// Opening an arch's terminal attunes it, and the arch down the chain is
/// not yet known. A gate address is the wrong kind, and the canopy's arch is
/// out of the trailhead's reach. The treetops' arch answers, and the
/// traveller comes out of it on the branch. From there the dig camp's arch is
/// out of reach and the canopy's answers, and from the canopy the dig camp's
/// does: the trail's far end is three hops from the trailhead.
#[test]
#[ignore = "dev check: change the rooms that the gates reach, or their routes"]
fn the_jungles_arches_chain_along_the_trail() {
    const TRAILHEAD_ARCH: &str = "primeval_trailhead_arch";
    const TREETOPS_ARCH: &str = "primeval_treetops_arch";
    const CANOPY_ARCH: &str = "primeval_canopy_arch";
    let knows = |sim: &mut Platformer2dSimHarness, address: &str| save(sim).flag(&gate_address_known_flag(address));
    let mut sim = room("primeval_trailhead");
    open_terminal(&mut sim, "primeval_trailhead_arch_terminal", TRAILHEAD_ARCH);
    assert!(knows(&mut sim, "GIANTS"), "opening an arch's terminal attunes it");
    assert!(!knows(&mut sim, "TALLEST"), "an arch nobody visited is not known");
    assert_eq!(dial(&mut sim, TRAILHEAD_ARCH, "GENESIS"), "wrong_kind", "an arch does not dial a gate");
    assert_eq!(dial(&mut sim, TRAILHEAD_ARCH, "LIANAS"), "out_of_reach", "the canopy is farther than the trailhead's arch reaches");
    ask(&mut sim, TRAILHEAD_ARCH, GateTerminalAction::Close);
    assert_eq!(travel(&mut sim, "primeval_trailhead_arch_terminal", TRAILHEAD_ARCH, "TALLEST"), "primeval_treetops");
    assert!(landed_at(&mut sim, TREETOPS_ARCH), "the traveller comes out of the treetops' arch");
    assert!(knows(&mut sim, "TALLEST"), "the address the traveller went by is known");
    // A redial from the end of the link the traveller came by: the old
    // wormhole closes before the new one opens (GATE-REDIAL).
    open_terminal(&mut sim, "primeval_treetops_arch_terminal", TREETOPS_ARCH);
    assert_eq!(dial(&mut sim, TREETOPS_ARCH, "DIGSITE"), "out_of_reach", "the dig camp is farther than the treetops' arch reaches");
    assert_eq!(dial(&mut sim, TREETOPS_ARCH, "LIANAS"), "link", "the treetops' arch reaches the canopy's");
    ask(&mut sim, TREETOPS_ARCH, GateTerminalAction::Close);
    for _ in 0..300 {
        if portal_on(&mut sim, TREETOPS_ARCH) && network(&mut sim).route_from(TREETOPS_ARCH).is_some() {
            break;
        }
        sim.step(base());
    }
    assert_eq!(go_through(&mut sim, TREETOPS_ARCH), "primeval_canopy");
    assert!(landed_at(&mut sim, CANOPY_ARCH), "and out of the canopy's arch");
    open_terminal(&mut sim, "primeval_canopy_arch_terminal", CANOPY_ARCH);
    assert_eq!(dial(&mut sim, CANOPY_ARCH, "DIGSITE"), "link", "the canopy's arch reaches the dig camp's");
    ask(&mut sim, CANOPY_ARCH, GateTerminalAction::Close);
    for _ in 0..300 {
        if portal_on(&mut sim, CANOPY_ARCH) && network(&mut sim).route_from(CANOPY_ARCH).is_some() {
            break;
        }
        sim.step(base());
    }
    assert_eq!(go_through(&mut sim, CANOPY_ARCH), "primeval_tar_pits");
    assert!(landed_at(&mut sim, "primeval_tar_pits_arch"), "and out of the dig camp's arch");
}

/// Acceptance 4: a source ring answers by its own rules. Ring 7 of the gate
/// stack has no power until its breaker is thrown and never dials its own
/// facility (ring 1 of the stack); a ring in a link is busy for another.
#[test]
#[ignore = "dev check: change the rooms that the gates reach, or their routes"]
fn ring_seven_answers_by_its_power_and_its_facility() {
    let mut sim = room("gate_stack_lower");
    open_terminal(&mut sim, RING7_TERMINAL, RING7);
    assert_eq!(dial(&mut sim, RING7, "TANGENT"), "offline", "no power yet");
    ask(&mut sim, RING7, GateTerminalAction::Close);
    press_switch(&mut sim, RING7_BREAKER);
    open_terminal(&mut sim, RING7_TERMINAL, RING7);
    // Ring 1 is in ring 7's facility, the gate stack: a walk, not a dial.
    let ring1 = {
        let catalog = sim.world().resource::<ambition_platformer2d::world::rooms::GateNetworkCatalog>();
        catalog.ring("intro_portal_zone").map(|ring| ring.address.clone()).expect("ring 1 has an address")
    };
    assert_eq!(dial_chevrons(&mut sim, RING7, &ring1), "same_facility");
    assert_eq!(dial(&mut sim, RING7, "TANGENT"), "link");
    // The Math ring is in ring 7's link: the public gate finds it busy.
    let state = network(&mut sim);
    let catalog = sim.world().resource::<ambition_platformer2d::world::rooms::GateNetworkCatalog>().clone();
    let facts = ambition_platformer2d::world::rooms::GateFacts {
        switch_on: &|_: &str| true,
        flag: &|_: &str| false,
        zone_exists: &|_: &str, _: &str| true,
        distance: &|_: &str, _: &str| None,
        fits: &ambition_content::gate_inscription::address_fits,
        caller: None,
        has_item: &|_| false,
        authority_waived: false,
    };
    let tangent = spell(&sim, "TANGENT");
    let busy = ambition_platformer2d::world::rooms::resolve_dial(&catalog, &state, HUB_RING, &tangent, &facts);
    assert_eq!(busy.map(|ring| ring.zone.clone()).unwrap_err().kind(), "busy");
}

