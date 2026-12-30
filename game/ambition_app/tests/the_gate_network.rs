//! The gate network, played: a traveller walks to a terminal, presses it,
//! dials an address, walks into the ring when it is open, and comes out of
//! the far ring through the ordinary room transition
//! (`docs/planning/game/gate-network.md`).
//!
//! A terminal's requests are host intents, as the terminal panel writes them
//! (`write_host_intent`); everything else is the player's own input on the
//! shipped simulation. No step here puts the body in another room.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::AabbExt as _;
use ambition_content::gate_network::gate_address_known_flag;
use ambition_platformer2d::world::rooms::{
    GateNetworkState, GatePortalPhases, GateTerminalAction, GateTerminalIntent,
};

use crate::common::walk::{walk_to, Pad};
use crate::common::{base, finish_passages, fixed_60hz_room_options};

pub(crate) const HUB: &str = "central_hub_complex";
pub(crate) const HUB_RING: &str = "hub_public_gate_zone";
pub(crate) const HUB_TERMINAL: &str = "hub_public_terminal";
pub(crate) const CAPITAL: &str = "authority_concourse";
pub(crate) const CAPITAL_RING: &str = "authority_concourse_gate";
pub(crate) const CAPITAL_TERMINAL: &str = "authority_gate_terminal";
pub(crate) const MATH: &str = "math_gate_hall";
pub(crate) const MATH_RING: &str = "math_gate_return_zone";
pub(crate) const MATH_TERMINAL: &str = "math_gate_terminal";
pub(crate) const RING7: &str = "math_gate_home_zone";
pub(crate) const RING7_TERMINAL: &str = "ring7_terminal";
pub(crate) const RING7_BREAKER: &str = "math_gate_switch";

pub(crate) fn room_with(id: &str, save: ambition_platformer2d::session::AmbitionGameSaveData) -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(id).with_save(save))
        .unwrap_or_else(|e| panic!("`{id}` builds: {e}"));
    for _ in 0..30 {
        sim.step(base());
    }
    sim
}

pub(crate) fn room(id: &str) -> Platformer2dSimHarness {
    room_with(id, Default::default())
}

pub(crate) fn network(sim: &mut Platformer2dSimHarness) -> GateNetworkState {
    sim.world().resource::<GateNetworkState>().clone()
}

pub(crate) fn save(sim: &mut Platformer2dSimHarness) -> ambition_platformer2d::session::AmbitionGameSaveData {
    sim.world()
        .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data()
        .clone()
}

/// The box of the zone `id` in the live room.
pub(crate) fn zone(sim: &mut Platformer2dSimHarness, id: &str) -> ae::Aabb {
    let world = sim.world_mut();
    let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(world).cloned().expect("one live room");
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(world)
    .expect("the session keeps its room set");
    rooms
        .spec(&definition)
        .loading_zones
        .iter()
        .find(|zone| zone.id == id)
        .map(|zone| zone.aabb)
        .unwrap_or_else(|| panic!("the live room has no zone `{id}`"))
}

/// The centre of the switch `id` in the live room.
pub(crate) fn switch_at(sim: &mut Platformer2dSimHarness, id: &str) -> ae::Vec2 {
    let world = sim.world_mut();
    world
        .query::<(
            &ambition_platformer2d::interaction_runtime::switches::SwitchFeature,
            &ambition_platformer2d::engine_core::geometry::CenteredAabb,
        )>()
        .iter(world)
        .find(|(feature, _)| feature.activation.id == id)
        .map(|(_, aabb)| aabb.center)
        .unwrap_or_else(|| panic!("the live room has no switch `{id}`"))
}

pub(crate) fn room_id(sim: &mut Platformer2dSimHarness) -> String {
    sim.observation().active_room.clone()
}

/// Walk to the switch `id` with the player's own input and press Interact.
pub(crate) fn press_switch(sim: &mut Platformer2dSimHarness, id: &str) {
    let at = switch_at(sim, id);
    walk_to(&mut Pad::new(sim), at).unwrap_or_else(|e| panic!("to the switch `{id}`: {e}"));
    sim.step(AgentAction { interact: true, interact_held: true, ..base() });
    for _ in 0..4 {
        sim.step(base());
    }
}

pub(crate) fn terminal_subject(sim: &mut Platformer2dSimHarness) -> ambition_platformer2d::platformer::lifecycle::LiveBodyId {
    let world = sim.world_mut();
    let entity = world.query_filtered::<bevy::prelude::Entity,
        bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
        .single(world).unwrap();
    ambition_platformer2d::platformer::lifecycle::LiveBodyId::of_entity(world, entity).unwrap()
}

/// Walk to the terminal `id` and open it: the network names its ring open.
/// A press that a blow takes (the wildlife at the primeval trailhead bites)
/// is pressed again, as a player does.
pub(crate) fn open_terminal(sim: &mut Platformer2dSimHarness, id: &str, ring: &str) {
    for _ in 0..6 {
        press_switch(sim, id);
        if network(sim).terminals.get(&terminal_subject(sim)).map(String::as_str) == Some(ring) {
            return;
        }
        for _ in 0..20 {
            sim.step(base());
        }
    }
    panic!("the press at `{id}` never opened its ring's terminal");
}

/// Send one request to the open terminal of `ring`, as its panel does, and let
/// the simulation take it.
pub(crate) fn ask(sim: &mut Platformer2dSimHarness, ring: &str, action: GateTerminalAction) {
    let subject = terminal_subject(sim);
    ambition_platformer2d::platformer::host_intents::write_host_intent(
        sim.world_mut(),
        GateTerminalIntent { subject, ring: ring.to_string(), action },
    );
    for _ in 0..3 {
        sim.step(base());
    }
}

/// The chevrons the word `word` spells on the network's rings.
pub(crate) fn spell(sim: &Platformer2dSimHarness, word: &str) -> Vec<u8> {
    let words = sim.world().resource::<ambition_content::gate_network::GateWordsResource>();
    words.0.spell(word).unwrap_or_else(|letter| panic!("`{word}` has '{letter}', on no chevron"))
}

/// Dial the word `address` at the open terminal of `ring`; the answer's kind
/// (`"link"` or the refusal's kind).
pub(crate) fn dial(sim: &mut Platformer2dSimHarness, ring: &str, address: &str) -> String {
    let chevrons = spell(sim, address);
    dial_chevrons(sim, ring, &chevrons)
}

/// Dial the chevrons `address` at the open terminal of `ring`.
pub(crate) fn dial_chevrons(sim: &mut Platformer2dSimHarness, ring: &str, address: &[u8]) -> String {
    ask(sim, ring, GateTerminalAction::Dial(address.to_vec()));
    let report = network(sim).report_for(&terminal_subject(sim), ring).cloned().expect("the dial is answered");
    match report.outcome {
        Ok(_) => "link".to_string(),
        Err(refusal) => refusal.kind().to_string(),
    }
}

pub(crate) fn portal_on(sim: &mut Platformer2dSimHarness, ring: &str) -> bool {
    sim.world().resource::<GatePortalPhases>().is_open(ring)
}

/// Walk into the ring `ring` and press Interact until the room changes.
/// Returns the room the traveller is in after the passage.
pub(crate) fn go_through(sim: &mut Platformer2dSimHarness, ring: &str) -> String {
    let from = room_id(sim);
    let opening = zone(sim, ring);
    // A ring on a plinth (the Math gate's cradle) stands on a walk line the
    // surface graph does not hold: a traveller already in the ring stays.
    // Straight at the ring first: a ring on a plinth (the Math gate's cradle)
    // stands on a walk line the surface graph does not hold, and its stairs
    // are walked by holding the stick.
    for _ in 0..600 {
        if standing_in(sim, ring) {
            break;
        }
        let toward = (opening.center().x - sim.observation().player_pos.0).signum();
        sim.step(AgentAction { move_x: toward, ..base() });
    }
    if !standing_in(sim, ring) {
        walk_to(&mut Pad::new(sim), opening.center()).unwrap_or_else(|e| panic!("into the ring `{ring}`: {e}"));
    }
    for frame in 0..240 {
        if room_id(sim) != from {
            break;
        }
        let press = frame % 10 < 2;
        sim.step(AgentAction { interact: press, interact_held: press, ..base() });
    }
    if room_id(sim) == from {
        let at = sim.observation().player_pos;
        let world = sim.world();
        eprintln!(
            "[gate] no crossing from `{from}`: conversation {:?}, phase {:?}, link {:?}, at {:?}",
            world.resource::<ambition_platformer2d::conversation::ActiveConversation>().conversations().next().map(|live| &live.instance),
            world.resource::<GatePortalPhases>().phase(ring),
            world.resource::<GateNetworkState>().route_from(ring),
            at,
        );
    }
    finish_passages(sim);
    for _ in 0..10 {
        sim.step(base());
    }
    room_id(sim)
}

/// Dial from the terminal of `ring`, leave the terminal, wait for the ring to
/// open, and go through. Returns the room the traveller arrives in.
pub(crate) fn travel(sim: &mut Platformer2dSimHarness, terminal: &str, ring: &str, address: &str) -> String {
    open_terminal(sim, terminal, ring);
    assert_eq!(dial(sim, ring, address), "link", "`{address}` answers from `{ring}`");
    ask(sim, ring, GateTerminalAction::Close);
    // A ring that already holds a link (the way the traveller came in) closes
    // it before it opens to the new address: a redial is a full cycle.
    for _ in 0..360 {
        if portal_on(sim, ring) {
            break;
        }
        sim.step(base());
    }
    assert!(portal_on(sim, ring), "the ring `{ring}` opens after a dial that answers");
    go_through(sim, ring)
}

/// Has the traveller come out of the arch `arch`? A crossing lands the body
/// in front of the far ring (`GATE_LANDING`, 34 px), past the edge of an
/// arch's narrow opening: in front of an arch is within its half width
/// (66 px, the narrower arch's) of its middle.
pub(crate) fn landed_at(sim: &mut Platformer2dSimHarness, arch: &str) -> bool {
    let opening = zone(sim, arch);
    (sim.observation().player_pos.0 - opening.center().x).abs() <= 66.0
}

pub(crate) fn standing_in(sim: &mut Platformer2dSimHarness, ring: &str) -> bool {
    let opening = zone(sim, ring);
    let at = sim.observation().player_pos;
    (opening.min.x..=opening.max.x).contains(&at.0)
}

/// Acceptance 1: a fresh save dials TANGENT with no knowledge, walks into the
/// public gate and comes out of Math Town's ring; the address is known now,
/// the knowledge survives a save and a load, and the traveller comes home
/// without a known address: the Math terminal posts LEGAL, the capital's
/// ring (Q185), and the capital's terminal posts the sandbox hub.
#[test]
pub(crate) fn a_fresh_save_dials_tangent_reaches_math_town_and_comes_home() {
    let mut sim = room(HUB);
    let flag = gate_address_known_flag("TANGENT");
    assert!(!save(&mut sim).flag(&flag), "a fresh save knows no address");
    assert_eq!(travel(&mut sim, HUB_TERMINAL, HUB_RING, "TANGENT"), MATH);
    assert!(standing_in(&mut sim, MATH_RING), "the traveller comes out of the Math ring");
    assert!(save(&mut sim).flag(&flag), "a dial that answered taught the address");

    // The save is written and read back: the knowledge is in it.
    let file = std::env::temp_dir().join(format!("the_gate_network_{}.ron", std::process::id()));
    ambition_platformer2d::persistence::save::write_save(&file, &save(&mut sim)).expect("the save is written");
    let read = ambition_platformer2d::persistence::save::load_save(&file).data;
    let _ = std::fs::remove_file(&file);
    assert!(read.flag(&flag), "the knowledge survives a save and a load");
    let mut reloaded = room_with(MATH, read);
    assert!(save(&mut reloaded).flag(&flag));

    // Home, from the reloaded save, by the addresses posted on the way.
    assert_eq!(travel(&mut reloaded, MATH_TERMINAL, MATH_RING, "LEGAL"), CAPITAL);
    assert!(standing_in(&mut reloaded, CAPITAL_RING), "LEGAL comes out at the capital's Concourse");
    assert_eq!(travel(&mut reloaded, CAPITAL_TERMINAL, CAPITAL_RING, "TESTING"), HUB);
    assert!(standing_in(&mut reloaded, HUB_RING), "the traveller comes home out of the public gate");
}

/// GATE-REDIAL (Jon 2026-11-12): a new address at an open ring closes the
/// open wormhole, then opens one to the new address. Dialled TANGENT and
/// open, the ring is dialled GENESIS: its phase passes through Closing and
/// Off before Opening and On, it routes nowhere while it closes (and lets
/// nobody through until it is On), and then it routes to GENESIS. Before, the phase stayed On and only the route
/// (and its colour) changed.
#[test]
pub(crate) fn a_redial_closes_the_open_wormhole_and_opens_a_new_one() {
    let mut sim = room(HUB);
    open_terminal(&mut sim, HUB_TERMINAL, HUB_RING);
    assert_eq!(dial(&mut sim, HUB_RING, "TANGENT"), "link");
    for _ in 0..240 {
        if portal_on(&mut sim, HUB_RING) {
            break;
        }
        sim.step(AgentAction::default());
    }
    assert!(portal_on(&mut sim, HUB_RING), "control: the ring opened to TANGENT");
    assert_eq!(dial(&mut sim, HUB_RING, "GENESIS"), "link");
    let mut phases: Vec<&'static str> = Vec::new();
    let mut routed_while_shut = false;
    for _ in 0..240 {
        let phase = sim.world().resource::<GatePortalPhases>().phase(HUB_RING).label();
        if phases.last() != Some(&phase) {
            phases.push(phase);
        }
        if (phase == "closing" || phase == "shut") && network(&mut sim).route_from(HUB_RING).is_some() {
            routed_while_shut = true;
        }
        if phase == "open" && phases.len() > 1 {
            break;
        }
        sim.step(AgentAction::default());
    }
    // `dial` steps once, so the first phase read is the one after the dial.
    assert_eq!(phases, ["closing", "shut", "opening", "open"], "the ring's phases after the redial");
    assert!(!routed_while_shut, "the ring routed while its old wormhole closed");
    let far = network(&mut sim).route_from(HUB_RING).map(|route| route.far_room.to_string());
    assert_eq!(far.as_deref(), Some("primeval_trailhead"), "the reopened ring's destination");
}

/// The hidden short address NEST reaches the rookery's old survey ring, part
/// way up the primeval trail, though it is in no directory.
#[test]
pub(crate) fn a_hidden_address_is_dialed_like_any_other() {
    let mut sim = room(HUB);
    assert_eq!(travel(&mut sim, HUB_TERMINAL, HUB_RING, "nest"), "primeval_rookery");
    assert!(standing_in(&mut sim, "primeval_rookery_gate"));
}

/// Acceptance 3: each refusal has its own kind and changes nothing: no link,
/// no knowledge. A dial matches the exact chevrons: TANGENT with its plain Τ
/// twice is no address (its second Τ is the ringed one).
#[test]
pub(crate) fn each_failed_dial_says_why_and_opens_nothing() {
    let mut sim = room(HUB);
    open_terminal(&mut sim, HUB_TERMINAL, HUB_RING);
    let mut wrong_tau = spell(&sim, "TANGENT");
    *wrong_tau.last_mut().unwrap() = wrong_tau[0];
    for (address, kind) in [
        (vec![], "empty"),
        (vec![10, 15], "illegal"),
        (spell(&sim, "TANGENTT"), "unknown"),
        (spell(&sim, "TANGEN"), "unknown"),
        (wrong_tau, "unknown"),
        (spell(&sim, "SAND"), "unknown"),
        (spell(&sim, "TESTING"), "same_facility"),
    ] {
        assert_eq!(dial_chevrons(&mut sim, HUB_RING, &address), kind, "`{address:?}`");
        assert!(network(&mut sim).links.is_empty(), "`{address:?}` opened a link");
    }
    assert!(!save(&mut sim).flag(&gate_address_known_flag("SILENT")), "a refused dial teaches nothing");
    assert_eq!(dial(&mut sim, HUB_RING, "tangent"), "link", "case does not matter");
}

/// Cancel is safe and a redial works: leaving a terminal opens nothing, a
/// hangup shuts the ring, and a second dial replaces the first.
#[test]
pub(crate) fn a_terminal_can_be_left_hung_up_and_dialed_again() {
    let mut sim = room(HUB);
    open_terminal(&mut sim, HUB_TERMINAL, HUB_RING);
    ask(&mut sim, HUB_RING, GateTerminalAction::Close);
    assert!(network(&mut sim).terminals.is_empty() && network(&mut sim).links.is_empty());
    open_terminal(&mut sim, HUB_TERMINAL, HUB_RING);
    assert_eq!(dial(&mut sim, HUB_RING, "SAND"), "unknown");
    assert_eq!(dial(&mut sim, HUB_RING, "TANGENT"), "link");
    ask(&mut sim, HUB_RING, GateTerminalAction::Hangup);
    assert!(network(&mut sim).links.is_empty(), "a hangup shuts the link");
    for _ in 0..60 {
        sim.step(base());
    }
    assert!(!portal_on(&mut sim, HUB_RING), "the ring is shut after a hangup");
    assert_eq!(dial(&mut sim, HUB_RING, "CITADEL"), "link");
    assert_eq!(dial(&mut sim, HUB_RING, "TANGENT"), "link", "a redial replaces the ring's own link");
    let network = network(&mut sim);
    assert_eq!(network.links.len(), 1);
    // The new link waits for the CITADEL wormhole to close
    // (`a_redial_closes_the_open_wormhole_and_opens_a_new_one`).
    assert_eq!(network.links.values().next().map(|link| link.far.zone.as_str()), Some(MATH_RING));
}

/// Acceptance 5: an opening ring takes nobody; the traveller crosses once,
/// by one confirmed transition, and the connection stays open for a return.
#[test]
pub(crate) fn an_opening_ring_takes_nobody_and_an_open_one_takes_the_traveller_once() {
    let mut sim = room(HUB);
    open_terminal(&mut sim, HUB_TERMINAL, HUB_RING);
    let opening = zone(&mut sim, HUB_RING);
    // Dial while standing at the terminal, then step into the ring at once.
    assert_eq!(dial(&mut sim, HUB_RING, "TANGENT"), "link");
    ask(&mut sim, HUB_RING, GateTerminalAction::Close);
    assert!(!portal_on(&mut sim, HUB_RING), "the ring is still opening");
    sim.teleport_player((opening.center().x, opening.max.y - 30.0));
    for _ in 0..3 {
        sim.step(AgentAction { interact: true, interact_held: true, ..base() });
        sim.step(base());
    }
    assert_eq!(room_id(&mut sim), HUB, "an opening ring took the traveller");
    let mut rooms = vec![room_id(&mut sim)];
    for frame in 0..240 {
        let press = frame % 10 < 2;
        sim.step(AgentAction { interact: press, interact_held: press, ..base() });
        let now = room_id(&mut sim);
        if rooms.last() != Some(&now) {
            rooms.push(now);
            break;
        }
    }
    finish_passages(&mut sim);
    assert_eq!(rooms, [HUB, MATH], "one crossing, to the far ring's room");
    for _ in 0..120 {
        sim.step(base());
    }
    assert!(network(&mut sim).holds_open(MATH_RING), "the connection stays open after arrival");
    assert_eq!(go_through(&mut sim, MATH_RING), HUB, "the return needs no dial");
}

#[test]
pub(crate) fn a_second_participant_can_follow_the_connection_and_return_without_a_dial() {
    use ambition_platformer2d::characters::control::PlayerSlot;
    use crate::two_players_two_live_rooms::{bob_beside_alice, put_bob_at, where_they_are, live_rooms};
    let mut sim = Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options(HUB).with_rollback_players(2),
    ).unwrap();
    let first = bob_beside_alice(&mut sim, HUB, Some(PlayerSlot(1)));
    let opening = zone(&mut sim, HUB_RING);
    open_terminal(&mut sim, HUB_TERMINAL, HUB_RING);
    assert_eq!(dial(&mut sim, HUB_RING, "TANGENT"), "link");
    ask(&mut sim, HUB_RING, GateTerminalAction::Close);
    assert_eq!(go_through(&mut sim, HUB_RING), MATH);
    let (alice, bob) = where_they_are(&mut sim);
    let destination = alice.unwrap();
    assert_ne!(destination, first);
    assert_eq!(bob, Some(Some(first)));
    sim.step_n(base(), 120);
    assert!(network(&mut sim).holds_open(HUB_RING));
    put_bob_at(&mut sim, ae::Vec2::new(opening.center().x, opening.max.y - 16.0));
    sim.rebase_rollback_history().unwrap();
    for frame in 0..240 {
        let press = frame % 10 < 2;
        sim.drive_seat(1, ae::ControlFrame {
            buttons: ControlButtons::NONE.press_if(ControlButton::INTERACT, press).hold_if(ControlButton::INTERACT, press), ..Default::default()
        });
        sim.step(base());
        if where_they_are(&mut sim).1 == Some(Some(destination)) { break; }
    }
    sim.drive_seat(1, Default::default());
    finish_passages(&mut sim);
    assert_eq!(where_they_are(&mut sim), (Some(destination), Some(Some(destination))));
    assert_eq!(live_rooms(&mut sim).len(), 1);
    assert_eq!(go_through(&mut sim, MATH_RING), HUB);
    let (alice, _) = where_they_are(&mut sim);
    assert_ne!(alice, Some(destination));
    // A rebuilt room can contain another instance of an authored spawn.
    // The participant identifies the body that must stay in Math.
    let world = sim.world_mut();
    let followers: Vec<_> = world.query::<(
        &ambition_platformer2d::characters::control::DrivingParticipant,
        &ambition_platformer2d::platformer::lifecycle::InRoomInstance,
    )>().iter(world).filter(|(driver, _)| driver.0 == PlayerSlot(1)).map(|(_, room)| room.0).collect();
    assert_eq!(followers, [destination]);
    assert!(network(&mut sim).holds_open(HUB_RING));
    assert!(sim.rollback_health().is_ok());
}

/// Acceptance 7: the fully composed visible app builds its Update schedule
/// with no cycle and runs a frame of the Ambition route with the network's
/// systems in it. A cycle (as a door-visual change once made, which no unit
/// test saw) panics at the first update of the schedule.
#[test]
pub(crate) fn the_visible_app_builds_its_update_schedule_with_the_gate_network() {
    let mut app = ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    use bevy::prelude::*;
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));
    app.add_systems(Last, |portals: Option<Res<ambition_platformer2d::world::rooms::GatePortalRegistry>>,
        visuals: Query<(&ambition_platformer2d::render::rendering::LoadingZoneVisual, &Visibility)>| {
        let Some(portals) = portals else { return };
        for (zone, visibility) in &visuals {
            if portals.is_portal(&zone.id) {
                assert_eq!(*visibility, Visibility::Hidden,
                    "gate {} drew its generic door before its gate art", zone.id);
            }
        }
    });
    app.finish();
    app.update();
    app.world_mut().write_message(ambition_platformer2d::game_shell::ShellCommand::ReplaceWith {
        route: ambition_platformer2d::game_shell::ShellRouteId::new("ambition_gameplay"),
        request: None,
    });
    crate::common::step_until_route_is_active(&mut app, "ambition_gameplay");
    for _ in 0..5 {
        app.update();
    }
    // The rule above is about a gate's generic door, and a gate whose ring is
    // its picture (`presentation: SceneArt`) has no generic door at all. So
    // what proves the observer looked at a gate is a gate zone in the live
    // room, not a door drawn for one.
    let gates_in_the_room = {
        let world = app.world_mut();
        let portals = world
            .get_resource::<ambition_platformer2d::world::rooms::GatePortalRegistry>()
            .cloned()
            .expect("the route registers its gates");
        let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(world).cloned()
            .expect("the route has a live room");
        let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
            ambition_platformer2d::world::rooms::RoomSet,
        >(world)
        .expect("the session keeps its room set");
        rooms.spec(&definition).loading_zones.iter().filter(|zone| portals.is_portal(&zone.id)).count()
    };
    assert!(gates_in_the_room > 0, "the route's first room has no gate zone, so the rule above saw no gate");
    let mut names = Vec::new();
    app.world_mut().resource_scope::<bevy::ecs::schedule::Schedules, _>(|world, mut schedules| {
        let update = schedules.get_mut(bevy::prelude::Update).expect("an Update schedule");
        update.initialize(world).unwrap_or_else(|e| panic!("the visible Update schedule does not build: {e}"));
        names.extend(update.systems().expect("the Update schedule is built").map(|(_, system)| system.name().to_string()));
    });
    for wanted in ["drive_gate_terminal", "draw_gate_terminal", "declare_gate_terminal_context"] {
        assert!(names.iter().any(|name| name.contains(wanted)), "the visible app has no `{wanted}`");
    }
}

#[cfg(all(feature = "kaleidoscope_menu", feature = "bevy_ui_menu"))]
#[test]
pub(crate) fn contextual_input_preserves_the_gate_in_both_menu_backends() {
    use bevy::prelude::*;
    use ambition_content::gate_terminal::{TerminalFocus, TerminalUi, WheelSlot};
    use ambition_platformer2d::{input::{InputParticipant, ParticipantId},
        inventory_ui::{InventoryMenu, InventoryUiState},
        menu::backend::InventoryUiBackend, platformer::{lifecycle::LiveBodyId, schedule::GameMode}};

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
        for _ in 0..3 { app.update(); }
    }
    fn panel(app: &mut App) -> bool {
        let world = app.world_mut();
        world.query::<&Name>().iter(world).any(|name| name.as_str() == "Gate Terminal Root")
    }
    fn open_menu(app: &mut App) -> bool {
        let world = app.world_mut();
        world.query::<(&InventoryMenu, &InventoryUiState)>().iter(world)
            .any(|(menu, state)| menu.owner == ParticipantId::PRIMARY && state.visible)
    }
    for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
        let mut app = ambition_app::app::build_visible_app_with(
            ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)));
        app.insert_resource(backend);
        app.finish();
        app.update();
        app.world_mut().write_message(ambition_platformer2d::game_shell::ShellCommand::ReplaceWith {
            route: ambition_platformer2d::game_shell::ShellRouteId::new("ambition_gameplay"), request: None,
        });
        crate::common::step_until_route_is_active_and_settled(&mut app, "ambition_gameplay");
        let (participant, subject) = {
            let world = app.world_mut();
            let participant = world.query::<(Entity, &InputParticipant)>().iter(world)
                .find(|(_, input)| input.id == ParticipantId::PRIMARY).unwrap().0;
            let recipe = ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc);
            let (map, table) = recipe.resolve();
            world.entity_mut(participant).insert((map, table, recipe));
            let body = world.query_filtered::<Entity, With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
                .single(world).unwrap();
            (participant, LiveBodyId::of_entity(world, body).unwrap())
        };
        app.world_mut().resource_mut::<GateNetworkState>().terminals.insert(subject.clone(), HUB_RING.into());
        for _ in 0..3 { app.update(); }
        assert!(panel(&mut app), "{backend:?}: the terminal is drawn before pause");
        {
            let mut ui = app.world_mut().get_mut::<TerminalUi>(participant).unwrap();
            ui.focus = TerminalFocus::Wheel;
            ui.press_slot(WheelSlot::Chevron(2));
            ui.point(WheelSlot::Chevron(7));
            ui.list_cursor = 3;
        }
        app.update();
        tap(&mut app, KeyCode::Enter);
        assert!(!open_menu(&mut app));
        let before = app.world().get::<TerminalUi>(participant).unwrap().clone();
        assert_eq!(before.entered, [2, 7]);
        tap(&mut app, KeyCode::Escape);
        for _ in 0..10 { app.update(); }
        assert!(open_menu(&mut app));
        assert_eq!(*app.world().resource::<State<GameMode>>().get(), GameMode::Paused);
        assert!(!panel(&mut app), "{backend:?}: the gate cannot cover or intercept the menu");
        assert_eq!(app.world().get::<TerminalUi>(participant).unwrap(), &before);
        assert_eq!(app.world().resource::<GateNetworkState>().terminals.get(&subject).map(String::as_str), Some(HUB_RING));
        if backend == InventoryUiBackend::LunexKaleidoscope {
            let world = app.world_mut();
            assert!(world.query_filtered::<&Camera, With<ambition_menu_kaleidoscope::KaleidoscopePauseCamera>>()
                .iter(world).any(|camera| camera.is_active));
        } else {
            let world = app.world_mut();
            assert!(world.query::<&Name>().iter(world).any(|name| name.as_str() == "bevy_ui menu root"));
        }
        // Escape closes the pause menu at its root.
        tap(&mut app, KeyCode::Escape);
        assert!(!open_menu(&mut app));
        assert_eq!(*app.world().resource::<State<GameMode>>().get(), GameMode::Playing);
        assert!(panel(&mut app));
        assert_eq!(app.world().get::<TerminalUi>(participant).unwrap(), &before);
        for remaining in [1, 0, 0] {
            tap(&mut app, KeyCode::Backspace);
            assert!(!open_menu(&mut app), "Back cannot open the pause menu over the terminal");
            assert_eq!(app.world().get::<TerminalUi>(participant).unwrap().entered.len(), remaining);
            assert!(app.world().resource::<GateNetworkState>().terminals.contains_key(&subject));
        }
        tap(&mut app, KeyCode::Backspace);
        assert!(!open_menu(&mut app));
        assert!(!app.world().resource::<GateNetworkState>().terminals.contains_key(&subject));
    }
}

pub(crate) const TOWER: &str = "military_tower";
pub(crate) const ANNEX: &str = "military_gate_annex";
pub(crate) const ANNEX_RING: &str = "military_gate_zone";
pub(crate) const ANNEX_TERMINAL: &str = "military_gate_terminal";
pub(crate) const CLEARANCE: &str = "gate.clearance.military";
/// The checkpoint wall of the annex, `x` from its west face to its east face
/// (`specs/gate_network/make_gates.py`).
pub(crate) const CHECKPOINT: (f32, f32) = (448.0, 512.0);

/// The annex, entered from the General's tower by its door.
pub(crate) fn into_the_annex(save: ambition_platformer2d::session::AmbitionGameSaveData) -> Platformer2dSimHarness {
    let mut sim = room_with(TOWER, save);
    assert_eq!(go_through(&mut sim, "military_tower_annex_door"), ANNEX, "the tower's door leads to the annex");
    sim
}

/// Hold `action` up to `frames` frames, until `done` holds.
pub(crate) fn hold_until(
    sim: &mut Platformer2dSimHarness,
    action: AgentAction,
    frames: usize,
    done: impl Fn(&ambition_app::AgentObservation) -> bool,
) -> bool {
    for _ in 0..frames {
        if done(&sim.observation()) {
            return true;
        }
        sim.step(action.clone());
    }
    done(&sim.observation())
}

/// The crossing under a rollback session: the sync test replays each tick,
/// and the dial, the link and the crossing come out the same.
#[test]
pub(crate) fn a_dial_and_a_crossing_hold_under_rollback() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options(HUB).with_sync_test_rollback_settings(4, 10),
    )
    .expect("the hub builds under a sync-test rollback session");
    for _ in 0..30 {
        sim.step(base());
    }
    assert_eq!(travel(&mut sim, HUB_TERMINAL, HUB_RING, "TANGENT"), MATH);
    assert!(standing_in(&mut sim, MATH_RING));
}



#[test]
fn museum_pass_controls_both_directions_at_each_ring() {
    use ambition_platformer2d::items::{OwnedItems, test_item};
    let mut outside = room(HUB);
    let mut inside = room("museum_old_gates");
    for sim in [&mut outside, &mut inside] {
        assert_eq!(sim.world_mut().resource_mut::<OwnedItems>().take(test_item("museumpass"), 1), 1);
    }
    open_terminal(&mut outside, HUB_TERMINAL, HUB_RING);
    for (address, ring, terminal) in [
        ("STALE", "museum_old_gate_zone", "museum_gate_terminal"),
        ("GILT", "museum_bronze_gate_zone", "museum_bronze_terminal"),
    ] {
        assert_eq!(dial(&mut outside, HUB_RING, address), "call_refused");
        open_terminal(&mut inside, terminal, ring);
        assert_eq!(dial(&mut inside, ring, "LEGAL"), "unauthorized");
        ask(&mut inside, ring, GateTerminalAction::Close);

        let mut guest = room(HUB);
        assert_eq!(travel(&mut guest, HUB_TERMINAL, HUB_RING, address), "museum_old_gates");
        assert!(standing_in(&mut guest, ring));
        assert_eq!(travel(&mut guest, terminal, ring, "LEGAL"), CAPITAL);
    }
}
