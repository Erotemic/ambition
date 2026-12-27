//! NAVIGATION, MISSING 2: a route over rooms at run time.
//!
//! `RoomSet::route` gives the fewest-rooms chain of zones from one room to
//! another. Each hop is held against the authority a crossing uses: the zone
//! is a zone of its room, and `transition_for_player` on that zone takes the
//! body to the hop's room.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::world::rooms::RoomSet;

use crate::common::{base, fixed_60hz_room_sim};

#[test]
#[ignore = "full Castle Godwin playthrough through the gauntlet and into the boss fight"]
fn autoplay_fights_through_castle_godwin_and_reaches_wolfenstein() {
    use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
    use ambition_platformer2d::scripted_input::install_autoplay;
    use crate::common::fixed_60hz_room_options;

    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("central_hub_complex")).expect("the hub builds");
    install_autoplay(sim.app_mut(), ambition_content::autoplay::CASTLE_AUTOPLAY);
    let mut visits = Vec::new();
    for frame in 0..60 * 600 {
        sim.app_mut().update();
        let seen = sim.observation();
        if visits.last() != Some(&seen.active_room) {
            eprintln!("[castle autoplay] frame={frame} room={}", seen.active_room);
            visits.push(seen.active_room.clone());
        }
        if frame % 600 == 0 {
            eprintln!("[castle autoplay] frame={frame} room={} pos={:?} hp={} mana={} resets={}",
                seen.active_room, seen.player_pos, seen.hp, seen.mana, seen.resets);
        }
        let fighting_wolfenstein = if seen.active_room == "castle_godwin_throne" && frame % 30 == 0 {
            let world = sim.world_mut();
            world.query::<(&ambition_platformer2d::boss_encounter::BossConfig,
                &ambition_platformer2d::boss_encounter::BossEncounter,
                &ambition_platformer2d::characters::actor::BodyHealth)>().iter(world)
                .any(|(config, encounter, health)| config.behavior.id == "wolfenstein_boss"
                    && encounter.encounter_phase() != ambition_platformer2d::boss_encounter::BossEncounterPhase::Dormant
                    && health.current() < health.max())
        } else { false };
        if fighting_wolfenstein {
            for room in ["evil_gate_forest", "castle_godwin_gatehouse", "castle_godwin_barracks",
                "castle_godwin_tower", "castle_godwin_great_hall", "castle_godwin_throne"] {
                assert!(visits.iter().any(|visited| visited == room), "the run skipped {room}: {visits:?}");
            }
            return;
        }
        std::thread::yield_now();
    }
    panic!("Castle Godwin autoplay did not finish: {visits:?}; last={:?}", sim.observation());
}

fn shipped_rooms() -> RoomSet {
    let mut sim = fixed_60hz_room_sim("central_hub_complex");
    sim.step_n(base(), 2);
    ambition_platformer2d::platformer::lifecycle::session_world_component::<RoomSet>(sim.world())
        .expect("the session keeps its room set")
        .clone()
}

/// Where the zone `zone` of room `room` takes a body, by the crossing rule.
fn crossing(rooms: &RoomSet, room: usize, zone: &str) -> Option<usize> {
    let definition = rooms.definition(room)?;
    let zone = rooms.spec(&definition).loading_zones.iter().find(|z| z.id == zone)?;
    // An exit that the scene goes on through is crossed when the middle of the
    // body is past the side of the room.
    let past = (zone.aabb.max.x - zone.aabb.min.x) * 0.5 + 1.0;
    [0.0, past, -past].into_iter().find_map(|x| {
        let mut body = zone.aabb;
        (body.min.x, body.max.x) = (body.min.x + x, body.max.x + x);
        rooms.transition_for_player(&definition, body, ae::Vec2::ZERO, true)?.target.catalog_index()
    })
}

#[test]
fn a_route_over_rooms_goes_by_zones_that_cross_where_it_says() {
    let rooms = shipped_rooms();
    let id = |name: &str| rooms.room_index_by_id(name).unwrap_or_else(|| panic!("no room `{name}`"));
    let (hub, alice) = (id("central_hub_complex"), id("intro_wake_room"));

    let route = rooms.route(hub, alice).expect("the hub reaches Alice");
    assert!(!route.is_empty());
    assert_eq!(route.first().map(|hop| hop.from), Some(hub));
    assert_eq!(route.last().map(|hop| hop.to), Some(alice));
    for pair in route.windows(2) {
        assert_eq!(pair[0].to, pair[1].from, "the route is not a chain: {route:?}");
    }
    for hop in &route {
        assert_eq!(
            crossing(&rooms, hop.from, &hop.zone),
            Some(hop.to),
            "the zone `{}` of `{}` does not cross to `{}`",
            hop.zone,
            rooms.rooms()[hop.from].id,
            rooms.rooms()[hop.to].id
        );
    }
    // Fewest rooms, measured by the crossing rule itself: the rooms each zone
    // of the last layer crosses to, layer by layer from the hub.
    let mut layer = vec![hub];
    let mut seen = vec![hub];
    let mut distance = 0;
    while !layer.contains(&alice) {
        layer = layer
            .iter()
            .flat_map(|room| rooms.rooms()[*room].loading_zones.iter().filter_map(|z| crossing(&rooms, *room, &z.id)))
            .collect();
        layer.retain(|room| !seen.contains(room));
        layer.sort_unstable();
        layer.dedup();
        seen.extend(&layer);
        distance += 1;
        assert!(!layer.is_empty() && distance < 100, "the crossings never reach Alice");
    }
    assert_eq!(route.len(), distance, "the route is not the fewest rooms: {route:?}");
    assert_eq!(rooms.route(alice, alice), Some(Vec::new()));
    assert_eq!(rooms.route(hub, rooms.rooms().len()), None);
}

/// A room no zone leads into has no route to it. The control is the same
/// room with its zones: it is reached.
#[test]
fn a_room_that_no_zone_leads_into_has_no_route() {
    let rooms = shipped_rooms();
    let hub = rooms.room_index_by_id("central_hub_complex").expect("hub");
    let reached: Vec<usize> = (0..rooms.rooms().len()).filter(|room| rooms.route(hub, *room).is_some()).collect();
    let alice = rooms.room_index_by_id("intro_wake_room").expect("alice");
    assert!(reached.contains(&alice), "control: the hub reaches Alice");
    // Every room some route reaches is reached by its last hop's zone.
    for room in &reached {
        if let Some(last) = rooms.route(hub, *room).and_then(|route| route.last().cloned()) {
            let name = |room: usize| rooms.rooms()[room].id.as_str();
            assert_eq!(crossing(&rooms, last.from, &last.zone), Some(*room), "{} of {} into {}", last.zone, name(last.from), name(*room));
        }
    }
    let never: Vec<&str> = (0..rooms.rooms().len())
        .filter(|room| !reached.contains(room))
        .map(|room| rooms.rooms()[room].id.as_str())
        .collect();
    eprintln!("ROUTE reached {} of {} rooms from the hub; not reached: {never:?}", reached.len(), rooms.rooms().len());
    for room in (0..rooms.rooms().len()).filter(|room| !reached.contains(room)) {
        let entered = (0..rooms.rooms().len()).any(|from| {
            rooms.rooms()[from]
                .loading_zones
                .iter()
                .any(|zone| crossing(&rooms, from, &zone.id) == Some(room) && reached.contains(&from))
        });
        assert!(!entered, "`{}` is entered from a reached room and has no route", rooms.rooms()[room].id);
    }
}

/// The shipped policy opens terminals, dials, crosses the Trail, and comes
/// home through ordinary simulation input and host intents.
#[test]
#[ignore = "full autoplay round trip over the gate network to the Primeval trail; Math Town is the routine itinerary"]
fn autoplay_uses_the_gate_network_and_returns_from_the_primeval_trail() {
    use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
    use ambition_platformer2d::scripted_input::install_autoplay;
    use ambition_platformer2d::world::rooms::GateNetworkState;
    use crate::common::fixed_60hz_room_options;

    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("central_hub_complex")).expect("the hub builds");
    install_autoplay(sim.app_mut(), ambition_content::autoplay::AUTOPLAY_GAME);
    let mut visits = Vec::new();
    let mut went_to_trail = false;
    let mut reached_tyrant = false;
    let mut returned = false;
    let mut came_home_by_gate = false;
    for _ in 0..12000 {
        // Autoplay owns the seat. Advance its fixed clock without a second
        // participant source that replaces its input with a neutral frame.
        sim.app_mut().update();
        let seen = sim.observation();
        if visits.last() != Some(&seen.active_room) {
            eprintln!("[autoplay trip] room={}", seen.active_room);
            visits.push(seen.active_room.clone());
        }
        went_to_trail |= seen.active_room == "primeval_trailhead";
        reached_tyrant |= seen.active_room == "primeval_tyrant_hall";
        if reached_tyrant && seen.active_room == "central_hub_complex" {
            returned = true;
            // How the traveller came home: the passage it arrives by.
            let world = sim.world_mut();
            let mut q = world.query::<&ambition_platformer2d::session::rooms::passage::ZonePassage>();
            came_home_by_gate = q.iter(world).any(|passage| {
                passage.kind == ambition_platformer2d::session::rooms::passage::PassageKind::Gate
                    && passage.zone == "hub_public_gate_zone"
            });
            break;
        }
        std::thread::yield_now();
    }
    assert!(went_to_trail && reached_tyrant && returned, "autoplay did not finish its trip: {visits:?}");
    let world = sim.world();
    let words = world.resource::<ambition_content::gate_network::GateWordsResource>();
    let network = world.resource::<GateNetworkState>();
    let dialed = |destination: &str| {
        let address = words.0.spell(destination).expect("the address spells");
        network.reports.values().any(|report| report.address == address && report.outcome.is_ok())
    };
    assert!(dialed("GENESIS"), "autoplay never dialed GENESIS: {network:?}; visits={visits:?}");
    // Home is TESTING, the sandbox hub's ring (LEGAL is the capital's). A trip shorter than the idle timeout
    // (30 s) finds the outbound wormhole still open and walks home through
    // it without dialing, which is the same gate home; the arch chain made
    // the trip that short (2026-11-18).
    assert!(
        came_home_by_gate && (dialed("TESTING") || network.route_from("hub_public_gate_zone").is_some()),
        "autoplay did not come home through the hub's gate: {network:?}; visits={visits:?}"
    );
}

#[test]
fn math_town_autoplay_reaches_the_street_and_stays_there() {
    use ambition_content::autoplay::Itinerary;
    use ambition_platformer2d::scripted_input::install_autoplay;

    let mut sim = fixed_60hz_room_sim("central_hub_complex");
    install_autoplay(sim.app_mut(), "math_town");
    for _ in 0..7200 {
        sim.app_mut().update();
        if sim.world().resource::<Itinerary>().completed {
            assert_eq!(sim.observation().active_room, "math_town_street");
            for _ in 0..120 {
                sim.app_mut().update();
            }
            assert_eq!(sim.observation().active_room, "math_town_street");
            return;
        }
        std::thread::yield_now();
    }
    panic!("Math Town autoplay did not finish: {:?}", sim.observation());
}

#[test]
#[ignore = "dev check: the profiling route along the whole belt and back"]
fn railway_autoplay_goes_along_the_belt_and_back() {
    use ambition_platformer2d::scripted_input::install_autoplay;

    let mut sim = fixed_60hz_room_sim("frontier_siding_rail_station");
    install_autoplay(sim.app_mut(), "railway");
    let (mut entered, mut east) = (None, None);
    for tick in 0..24_000 {
        sim.app_mut().update();
        let seen = sim.observation();
        if seen.active_room != "frontier_belt" {
            assert_eq!(entered, None, "the route left the belt for {}", seen.active_room);
            continue;
        }
        entered.get_or_insert(tick);
        let (x, y) = seen.player_pos;
        if tick % 300 == 0 { eprintln!("[railway] tick={tick} x={x} y={y}"); }
        if x > 56_000.0 && east.is_none() { east = Some(tick); }
        if x < 2_000.0 {
            if let Some(east) = east {
                eprintln!("[railway] entered at {entered:?}, east end at {east}, back at {tick}");
                return;
            }
        }
        std::thread::yield_now();
    }
    panic!("the route did not go along the belt and back: {:?}", sim.observation());
}

#[test]
#[ignore = "dev check: the profiling route along the desert road, under the trains"]
fn railway_road_autoplay_goes_under_the_rails() {
    use ambition_platformer2d::scripted_input::install_autoplay;

    // The rails are at y 708 and the road is near y 1400.
    const UNDER_THE_RAILS: f32 = 800.0;
    let mut sim = fixed_60hz_room_sim("frontier_capital_lower_wards");
    install_autoplay(sim.app_mut(), "railway_road");
    let (mut ticks, mut under, mut from, mut to) = (0, 0, f32::MAX, f32::MIN);
    for _ in 0..7_200 {
        sim.app_mut().update();
        let seen = sim.observation();
        if seen.active_room == "frontier_belt" {
            let (x, y) = seen.player_pos;
            if ticks % 300 == 0 { eprintln!("[railway road] tick={ticks} x={x} y={y}"); }
            ticks += 1;
            under += usize::from(y > UNDER_THE_RAILS);
            (from, to) = (from.min(x), to.max(x));
        }
        std::thread::yield_now();
    }
    assert!(ticks > 1_800, "the route was in the belt for {ticks} ticks only: {:?}", sim.observation());
    assert!(under * 10 > ticks * 8, "under the rails for {under} of {ticks} ticks");
    assert!(to - from > 8_000.0, "the route stayed between x {from} and {to}");
    let last = sim.observation().player_pos.0;
    assert!(to - last > 4_000.0, "the route stopped at x {last}, near its east end {to}");
}

#[test]
#[ignore = "full Hall traversal at five rendered frames per second"]
fn autoplay_returns_from_the_hall_with_slow_render_frames() {
    use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
    use ambition_platformer2d::scripted_input::install_autoplay;
    use bevy::time::TimeUpdateStrategy;
    use crate::common::fixed_60hz_room_options;

    let options = fixed_60hz_room_options("central_hub_complex")
        .with_sync_test_rollback_settings(0, 12);
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the hub builds");
    install_autoplay(sim.app_mut(), ambition_content::autoplay::AUTOPLAY_GAME);
    sim.app_mut().insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(200)));
    let mut visited_hall = false;
    let mut visits = Vec::new();
    for _ in 0..2000 {
        sim.app_mut().update();
        let seen = sim.observation();
        if visits.last() != Some(&seen.active_room) {
            eprintln!("[slow autoplay] room={}", seen.active_room);
            visits.push(seen.active_room.clone());
        }
        visited_hall |= seen.active_room == "hall_of_characters";
        if visited_hall && seen.active_room == "central_hub_complex" {
            return;
        }
        std::thread::yield_now();
    }
    panic!("autoplay did not return from the Hall: {visits:?}; last={:?}", sim.observation());
}

#[test]
fn autoplay_press_is_consumed_once_during_catchup() {
    use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
    use ambition_platformer2d::autopilot::AutopilotOrder;
    use ambition_platformer2d::characters::control::SlotControls;
    use ambition_platformer2d::scripted_input::install_autoplay;
    use ambition_platformer2d::sim::{SimScheduleExt as _, Platformer2dSimulationPhase};
    use bevy::prelude::*;
    use bevy::time::TimeUpdateStrategy;
    use crate::common::fixed_60hz_room_options;

    #[derive(Resource, Default)]
    struct Received(std::collections::BTreeMap<u64, ae::ControlFrame>);

    for rollback in [false, true] {
        let options = fixed_60hz_room_options("central_hub_complex");
        let options = if rollback {
            options.with_sync_test_rollback_settings(3, 12)
        } else {
            options.with_fixed_tick(true)
        };
        let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the hub builds");
        sim.step_n(base(), 60);
        install_autoplay(sim.app_mut(), "input_sample_test");
        let schedule = sim.app_mut().sim_schedule();
        sim.app_mut().init_resource::<Received>().add_systems(schedule,
            (|tick: Res<ambition_platformer2d::sim::SimTick>, slots: Res<SlotControls>, mut received: ResMut<Received>| {
                received.0.insert(tick.0, slots.get(ambition_platformer2d::characters::control::PlayerSlot::PRIMARY));
            }).after(Platformer2dSimulationPhase::PlayerInput));
        sim.app_mut().insert_resource(AutopilotOrder::Press(ae::ControlFrame { axis_x: 0.3,
            buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP), ..Default::default()
        }));
        sim.app_mut().insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(200)));
        sim.app_mut().update();
        sim.app_mut().update();
        let frames = &sim.world().resource::<Received>().0;
        assert!(frames.len() >= 20, "the host did not catch up: rollback={rollback}, {frames:?}");
        assert_eq!(frames.values().filter(|frame| frame.pressed(ControlButton::JUMP)).count(), 1,
            "one press must reach one new tick: rollback={rollback}, {frames:?}");
        assert!(frames.values().filter(|frame| frame.held(ControlButton::JUMP)).count() >= 15,
            "the held input must reach later ticks: rollback={rollback}, {frames:?}");
    }
}
