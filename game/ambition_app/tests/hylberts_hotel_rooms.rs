//! Hylbert's Hotel in the shipped game: rooms resolved from their address
//! (`ambition_content::hotel`), entered and left through the ordinary
//! crossing, publication and arrival of every other room.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core as ae;

use crate::common::world::{a_session_in, go, live_room, settle};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};

const LOBBY: &str = "math_hotel_lobby";
const GROUND: &str = "hotel/floor/0";
/// The lift cabin and its express keypad.
const LIFT: &str = "math_hotel_lift";

/// Where the primary body stands.
fn standing(app: &mut bevy::prelude::App) -> ae::Vec2 {
    let body = primary_body(app);
    app.world().get::<ae::BodyKinematics>(body).expect("the body has kinematics").pos
}

/// The middle of the zone `zone` of the live room.
fn zone_centre(app: &mut bevy::prelude::App, zone: &str) -> ae::Vec2 {
    use ae::AabbExt as _;
    let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(app.world())
        .expect("one live room")
        .clone();
    definition.spec().loading_zones.iter().find(|candidate| candidate.id == zone)
        .unwrap_or_else(|| panic!("`{}` has no zone `{zone}`", definition.id()))
        .aabb
        .center()
}

/// The body came out of `zone`: within a door's reach of its middle.
fn came_out_of(app: &mut bevy::prelude::App, zone: &str) {
    let (at, door) = (standing(app), zone_centre(app, zone));
    assert!((at.x - door.x).abs() < 96.0, "the body is at {at:?}, not at `{zone}` ({door:?})");
}

/// Floor 0 is walked from the lobby into the rooms at both of its ends and
/// back: each door leads to its own room, and the way back comes out of the
/// same door.
#[test]
fn floor_zero_is_walked_from_the_lobby_into_its_end_rooms_and_back() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, "hotel/floor/0", Some("math_hotel_lobby_east"));
    for (room, door) in [("hotel/guest/1", "guest_door_0"), ("hotel/guest/6", "guest_door_5")] {
        go(&mut app, room, Some(door));
        go(&mut app, "hotel/floor/0", Some("guest_room_door"));
        came_out_of(&mut app, door);
    }
    go(&mut app, LOBBY, Some("corridor_west"));
    // An edge exit sets the body down a step inside the edge.
    assert!(standing(&mut app).x > 1100.0, "back at the lobby's east end, not {:?}", standing(&mut app));
}

#[test]
fn fast_travel_to_hotel_templates_keeps_their_doors_connected() {
    use ambition_content::hotel::source::{authored, guest_address, HylbertHotel};
    use ambition_platformer2d::platformer::{host_intents::write_host_intent, lifecycle::LiveBodyId};
    use ambition_platformer2d::session::rooms::passage::ZonePassage;
    use ambition_platformer2d::session::rooms::{RoomTravelRequested, TravelOutcome, TravelOutcomes, TravelTicket};

    let mut app = a_session_in(LOBBY);
    let apartment = guest_address(&HylbertHotel::girdle_room());
    for (index, (map_room, live, door, next)) in [
        ("math_hotel_room_goras", "hotel/guest/6", authored::ROOM_DOOR, GROUND),
        (authored::COURTYARD, "hotel/courtyard/0", authored::COURTYARD_DOOR, apartment.as_str()),
    ].into_iter().enumerate() {
        for _ in 0..240 {
            let body = primary_body(&mut app);
            if app.world().get::<ZonePassage>(body).is_none() {
                break;
            }
            app.update();
        }
        let body = primary_body(&mut app);
        assert!(app.world().get::<ZonePassage>(body).is_none());
        let subject = LiveBodyId::of_entity(app.world(), body).expect("the controlled body has an ID");
        let ticket = TravelTicket(index as u64);
        write_host_intent(app.world_mut(), RoomTravelRequested {
            body: subject, destination: map_room.into(), arrive_through: None, ticket: Some(ticket),
        });
        for _ in 0..240 {
            app.update();
            if app.world().resource::<TravelOutcomes>().of(ticket).is_some_and(TravelOutcome::settled) {
                break;
            }
        }
        let outcome = app.world().resource::<TravelOutcomes>().of(ticket);
        assert!(matches!(outcome, Some(TravelOutcome::Committed { .. })), "{map_room}: {outcome:?}");
        settle(&mut app);
        assert_eq!(live_room(&mut app), live);
        go(&mut app, next, Some(door));
    }
}

/// Hold one arrow key, and nothing else, until the live room is `target`:
/// no jump, no up, no door. Returns the frames it took. Panics, naming where
/// the body stood, if the room does not change.
fn hold_until(app: &mut bevy::prelude::App, key: bevy::prelude::KeyCode, target: &str) -> usize {
    use leafwing_input_manager::prelude::Buttonlike;
    let from = live_room(app);
    key.press(app.world_mut());
    for frame in 0..1200 {
        app.update();
        if live_room(app) == target {
            key.release(app.world_mut());
            return frame;
        }
    }
    key.release(app.world_mut());
    panic!("holding {key:?} from `{from}` never reached `{target}`; the body stands at {:?} in `{}`", standing(app), live_room(app));
}

/// The body stands on ground (it is not falling) after `frames` frames.
fn stands_on_ground(app: &mut bevy::prelude::App) -> bool {
    let body = primary_body(app);
    app.world().get::<ae::BodyGroundState>(body).is_some_and(|ground| ground.on_ground)
}

/// The hotel is one continuous place: holding right from the lobby walks
/// through floor 0 (past the named guests' doors), up its stair into floor 1
/// and on, floor after floor; holding left walks back down to the lobby.
/// Each arrival stands on the floor at once (no fall: the stair's top meets
/// the next corridor's floor).
#[test]
fn holding_right_climbs_floor_after_floor_and_holding_left_comes_back() {
    use bevy::prelude::KeyCode;
    let mut app = a_session_in(LOBBY);
    let mut path = vec![LOBBY.to_string()];
    for floor in 0..=3 {
        let target = format!("hotel/floor/{floor}");
        hold_until(&mut app, KeyCode::ArrowRight, &target);
        app.update();
        assert!(stands_on_ground(&mut app), "the arrival on `{target}` stands on its floor at {:?}", standing(&mut app));
        assert!(standing(&mut app).x < 120.0, "`{target}` is entered at its west end, not {:?}", standing(&mut app));
        path.push(target);
    }
    for floor in (0..=2).rev() {
        let target = format!("hotel/floor/{floor}");
        hold_until(&mut app, KeyCode::ArrowLeft, &target);
        app.update();
        assert!(stands_on_ground(&mut app), "the arrival on `{target}` stands at the top of its stair: {:?}", standing(&mut app));
        assert!(standing(&mut app).x > 1480.0, "`{target}` is entered at the top of its stair, not {:?}", standing(&mut app));
    }
    hold_until(&mut app, KeyCode::ArrowLeft, LOBBY);
    assert_eq!(path, [LOBBY, "hotel/floor/0", "hotel/floor/1", "hotel/floor/2", "hotel/floor/3"]);
}

/// Each floor's corridor leads to its neighbours, by address, at every
/// size: floor 0 west to the lobby, floor f east to floor f + 1's west end
/// and west to floor f − 1's stair top, at the floors of a few digits, of
/// five hundred, and at the end of the budget, where the last floor's stair
/// ends at a wall. Each arrival zone is a body tall at its floor (so an
/// arrival stands on it), and the two sides of each seam are the same height
/// over their floors.
#[test]
fn each_floor_leads_to_its_neighbours_at_every_size() {
    use ambition_content::hotel::number::{last_room, FloorIndex};
    use ambition_content::hotel::source::floor_address;
    let mut app = crate::alices_reading_reaches_bob::the_shipped_session();
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(app.world_mut())
    .expect("the session keeps its room set")
    .clone();
    let exit = |address: &str, zone: &str| {
        rooms.resolve(address).unwrap().exit_through(zone).map(|exit| (exit.to_room.clone(), exit.to_zone.clone()))
    };
    assert_eq!(exit("hotel/floor/0", "corridor_west"), Some((LOBBY.to_string(), "math_hotel_lobby_east".to_string())));
    let big = |lead: char, digits: usize| FloorIndex::parse(&std::iter::once(lead).chain(std::iter::repeat_n('9', digits - 1)).collect::<String>()).unwrap();
    let last = last_room().floor();
    let below_last = last.below().unwrap();
    for floor in [FloorIndex::ground(), FloorIndex::from_u64(1).unwrap(), FloorIndex::from_u64(41).unwrap(), big('4', 500), below_last.clone()] {
        let above = floor.above().expect("a floor above");
        let (here, there) = (floor_address(&floor), floor_address(&above));
        assert_eq!(exit(&here, "corridor_east"), Some((there.clone(), "corridor_west".to_string())), "{here} up");
        assert_eq!(exit(&there, "corridor_west"), Some((here.clone(), "corridor_east".to_string())), "{there} down");
        // The seam's two zones: a body tall, over their floors.
        let zone = |address: &str, id: &str| {
            rooms.resolve(address).unwrap().spec().loading_zones.iter().find(|zone| zone.id == id).unwrap().aabb
        };
        let (up, down) = (zone(&here, "corridor_east"), zone(&there, "corridor_west"));
        assert_eq!(up.max.y - up.min.y, down.max.y - down.min.y, "the seam's zones are one height");
    }
    let last_address = floor_address(&last);
    let room = rooms.resolve(&last_address).unwrap();
    assert!(room.exit_through("corridor_east").is_none(), "the last floor in budget has no way up");
    assert!(room.spec().loading_zones.iter().all(|zone| zone.id != "corridor_east"));
    assert!(room.spec().world.blocks.iter().any(|block| block.name == "east_cap"), "its stair ends at a wall");
    assert_eq!(exit(&last_address, "corridor_west"), Some((floor_address(&below_last), "corridor_east".to_string())));
}

/// The haunted spectral wing is entered from the lobby by its own door and
/// left back into the lobby at that door: never into a template room (the
/// 2026-12-10 trap: its way back led into the template corridor, whose
/// ends led nowhere).
#[test]
fn the_spectral_wing_is_entered_from_the_lobby_and_left_back_to_it() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, "math_hotel_spectral_landing", Some("math_hotel_lobby_spectral"));
    go(&mut app, LOBBY, Some("math_hotel_spectral_landing_entry"));
    came_out_of(&mut app, "math_hotel_lobby_spectral");
}

#[test]
fn the_spectral_treasury_is_reachable_after_the_reaper_and_has_a_staff_return() {
    use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedEncounterState};
    const SERVICE: &str = "math_hotel_service_landing";
    const ARENA: &str = "math_hotel_gram_reaper";
    const TREASURY: &str = "math_hotel_spectral_treasury";
    let mut app = a_session_in(SERVICE);
    app.world_mut().resource_mut::<AmbitionGameSave>().data_mut()
        .set_boss("hylbert_hotel.gram_reaper", PersistedEncounterState::Cleared);
    go(&mut app, ARENA, Some("math_hotel_service_landing_east"));
    go(&mut app, TREASURY, Some("math_hotel_gram_reaper_east"));
    go(&mut app, ARENA, Some("math_hotel_spectral_treasury_west"));
    go(&mut app, TREASURY, Some("math_hotel_gram_reaper_east"));
    go(&mut app, LOBBY, Some("math_hotel_spectral_treasury_return"));
    came_out_of(&mut app, "math_hotel_lobby_staff");
}

/// A room of a thousand digits is entered by the ordinary crossing, cold,
/// and left by its door into its own floor, whose lift landing goes back
/// to the lift: nobody walks back past every number before it.
#[test]
fn a_room_of_a_thousand_digits_is_a_room_with_a_way_home() {
    let digits: String = std::iter::once('3').chain(std::iter::repeat_n('1', 999)).collect();
    let room = ambition_content::hotel::number::RoomNumber::parse(&digits).expect("a room number");
    let address = ambition_content::hotel::source::guest_address(&room);
    let floor = ambition_content::hotel::source::floor_address(&room.floor());
    let door = format!("guest_door_{}", room.door());
    let mut app = a_session_in(LOBBY);
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), &address);
    settle(&mut app);
    assert_eq!(live_room(&mut app), address);
    go(&mut app, &floor, Some("guest_room_door"));
    came_out_of(&mut app, &door);
}

/// The characters an address's room places (its `NpcSpawn`s).
fn characters_in(rooms: &ambition_platformer2d::world::rooms::RoomSet, address: &str) -> Vec<String> {
    use ambition_platformer2d::world::rooms::InteractionKindSpec;
    let room = rooms.resolve(address).unwrap_or_else(|why| panic!("`{address}`: {why:?}"));
    room.spec()
        .placements
        .iter()
        .filter_map(|record| match &record.schema {
            ambition_platformer2d::entity_catalog::placements::PlacementSchema::Interactable(spec) => match &spec.kind {
                InteractionKindSpec::Npc { character_id, .. } => character_id.clone(),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn label_text(rooms: &ambition_platformer2d::world::rooms::RoomSet, address: &str, name: &str) -> Option<String> {
    let room = rooms.resolve(address).ok()?;
    room.spec().debug_labels.iter().find(|label| label.name == name).map(|label| label.payload.text.clone())
}

/// Ordinary rooms hold no named guest (an occupied one holds one guest
/// of the hotel's unnamed pool): each named guest has one room
/// (Girdle his apartment). Occupancy and the number's pattern are a
/// function of the number: the same each time, and both kinds occur.
#[test]
fn named_guests_do_not_multiply_and_ordinary_rooms_vary_by_number() {
    use ambition_content::hotel::number::{FloorIndex, RoomNumber};
    use ambition_content::hotel::source::{floor_address, guest_address, HylbertHotel};
    let mut app = crate::alices_reading_reaches_bob::the_shipped_session();
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(app.world_mut())
    .expect("the session keeps its room set")
    .clone();
    let mut states = std::collections::BTreeMap::<String, usize>::new();
    // Each furniture group keeps one variant in a room; over the rooms,
    // every variant of every group occurs.
    let mut seen = std::collections::BTreeSet::<(String, String)>::new();
    let mut guests = std::collections::BTreeSet::<String>::new();
    for n in (1..=300u64).filter(|n| ![3, 4, 6, 42, 57, 101].contains(n)) {
        let address = guest_address(&RoomNumber::from_u64(n).unwrap());
        // No named character: at most one guest, of the hotel's pool.
        let characters = characters_in(&rooms, &address);
        assert!(characters.len() <= 1 && characters.iter().all(|id| id.starts_with("npc_hotel_guest_")), "`{address}` places {characters:?}");
        guests.extend(characters.iter().cloned());
        let resolved = rooms.resolve(&address).unwrap();
        let mut kept = std::collections::BTreeMap::<String, std::collections::BTreeSet<String>>::new();
        let spec = resolved.spec();
        let names = spec.props.iter().map(|prop| prop.name.as_str())
            .chain(spec.scenery.iter().map(|card| card.id.as_str()));
        for name in names {
            if let Some(rest) = name.strip_prefix("pick.") {
                let mut parts = rest.split('.');
                let (group, variant) = (parts.next().unwrap().to_string(), parts.next().unwrap().to_string());
                kept.entry(group.clone()).or_default().insert(variant.clone());
                seen.insert((group, variant));
            }
        }
        for (group, variants) in &kept {
            assert_eq!(variants.len(), 1, "`{address}` keeps {variants:?} of `{group}`");
        }
        assert!(kept.contains_key("paper"), "`{address}` has wallpaper");
        if let Some(state) = label_text(&rooms, &address, "guest_room_state") {
            let luggage = resolved.spec().props.iter().any(|prop| prop.name.starts_with("pick.luggage."));
            assert_eq!(luggage, state == "Do not disturb", "`{address}`: {state}, luggage {luggage}");
            assert_eq!(characters.len() == 1, state == "Do not disturb", "`{address}`: {state}, guests {characters:?}");
            assert_eq!(label_text(&rooms, &address, "guest_room_state").as_deref(), Some(state.as_str()));
            *states.entry(state).or_default() += 1;
        }
    }
    assert_eq!(states.len(), 2, "both occupied and vacant rooms: {states:?}");
    assert_eq!(guests.len(), 8, "every guest of the pool stays somewhere in 1..=300: {guests:?}");
    for (group, variant) in [("paper", "claret"), ("paper", "green"), ("paper", "blue"), ("bed", "claret"), ("bed", "green"),
        ("bed", "blue"), ("bed", "cream"), ("west", "wardrobe"), ("west", "washstand"), ("seat", "desk"), ("seat", "armchair"),
        ("art", "harbour"), ("art", "hylbert"), ("art", "proof"), ("luggage", "rack"), ("luggage", "trunk")]
    {
        assert!(seen.contains(&(group.to_string(), variant.to_string())), "no room of 1..=300 has the {variant} {group}");
    }
    let girdle = guest_address(&HylbertHotel::girdle_room());
    assert_eq!(characters_in(&rooms, &girdle), ["npc_girdle"]);
    // The named guests of floor 0 are in their own numbered rooms, and in
    // no corridor.
    let band = guest_address(&RoomNumber::from_u64(8_675_309).unwrap());
    assert_eq!(characters_in(&rooms, &band), ["npc_twin_connie_composite", "npc_twin_terry_prime", "npc_twin_perry_prime"]);
    // The numbers that a player may know.
    let known = |digits: &str| guest_address(&RoomNumber::parse_canonical(digits).unwrap());
    for (digits, characters) in [
        ("42", &["npc_hotel_hitchhiker"][..]),
        ("25519", &["npc_hotel_edward", "npc_hotel_montgomery"][..]),
        ("57", &["npc_hotel_grotendeck", "npc_hotel_herman_while"]),
        ("101", &["giant_rat"]),
        ("404", &[]),
        ("451", &[]),
        ("1337", &["npc_tech_bro_disruptor"]),
        ("9000", &[]),
        ("9001", &["npc_hotel_prince_fajita"]),
        ("3735928559", &["cow"]),
        ("808017424794512875886459904961710757005754368000000000", &["npc_monster"]),
    ] {
        assert_eq!(characters_in(&rooms, &known(digits)), characters, "room {digits}");
    }
    assert_eq!(characters_in(&rooms, &known("58008")).iter().collect::<std::collections::BTreeSet<_>>().len(), 8);
    let overflow = rooms.resolve(&known("18446744073709551615")).unwrap();
    assert_eq!(overflow.spec().boss_spawns.len(), 1, "Overflow is in the last room of sixty-four bits");
    let books = rooms.resolve(&known("451")).unwrap();
    assert!(books.spec().props.iter().any(|prop| prop.name.starts_with("hotel_burning_books_")));
    // The guest of 404 is on its floor, and on no other.
    let lost = |floor: u64| characters_in(&rooms, &floor_address(&FloorIndex::from_u64(floor).unwrap())).contains(&"npc_hotel_guest_tourist".to_string());
    assert!(lost(67) && !lost(66) && !lost(68));
    for (n, character) in [(3, "npc_paradox_barber"), (4, "npc_joseph_furrier"), (6, "npc_python_goras")] {
        assert_eq!(characters_in(&rooms, &guest_address(&RoomNumber::from_u64(n).unwrap())), [character]);
    }
    // A corridor has at most its housekeeper, on one floor in three.
    let mut housekept = 0;
    for floor in 0..60u64 {
        let characters = characters_in(&rooms, &format!("hotel/floor/{floor}"));
        assert!(characters.iter().all(|id| id == "npc_hotel_housekeeper") && characters.len() <= 1, "floor {floor}: {characters:?}");
        let cart = rooms.resolve(&format!("hotel/floor/{floor}")).unwrap().spec().props.iter().any(|prop| prop.name == "housekeeping_cart");
        assert_eq!(cart, characters.len() == 1, "floor {floor}: the cart and the housekeeper go together");
        housekept += characters.len();
    }
    assert!((5..=40).contains(&housekept), "{housekept} of 60 floors housekept");
    // Girdle's apartment and the courtyard: every way out is a way back
    // (only row 0 has the gate, since the apartment's door comes back there).
    for address in [girdle.clone(), "hotel/courtyard/0".into(), "hotel/courtyard/1".into(), "hotel/courtyard/7".into()] {
        let room = rooms.resolve(&address).unwrap();
        for zone in &room.spec().loading_zones {
            assert_eq!(
                rooms.way_of(&room, &zone.id),
                ambition_platformer2d::world::rooms::ZoneWay::BothWays,
                "`{address}` zone `{}`",
                zone.id
            );
        }
    }
    let sign = |n: &str| label_text(&rooms, &guest_address(&RoomNumber::parse(n).unwrap()), "guest_room_sign").unwrap();
    assert!(sign("12321").ends_with("(a palindrome)"), "{}", sign("12321"));
    assert!(sign("1000").ends_with("(a round number)"), "{}", sign("1000"));
    assert_eq!(sign("1729"), "Room 1729");
}

/// The lift, ridden as a player rides it: walk in through its doors, press
/// its panel, press keys, wait for the journey, walk out.
mod lift {
    use ambition_content::hotel::express::{ExpressKey, ExpressPresses, HotelExpress, PanelMode};
    use ambition_content::hotel::lift::{CallStatus, HotelLift, LiftPhase};
    use ambition_content::hotel::number::{FloorIndex, RoomNumber, MAX_ROOM_NUMBER_DIGITS};
    use ambition_content::hotel::source::{floor_address, guest_address, landing, HylbertHotel};

    use super::*;

    const LIFT_DOOR: &str = "math_hotel_lift_door";
    const LANDING: &str = "lift_landing";

    fn lift(app: &bevy::prelude::App) -> HotelLift {
        app.world().resource::<HotelLift>().clone()
    }

    /// Where the cabin's panel is.
    fn panel_at(app: &mut bevy::prelude::App) -> ae::Vec2 {
        use ambition_platformer2d::engine_core::AabbExt as _;
        assert_eq!(live_room(app), LIFT, "the panel is in the cabin");
        let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(app.world()).unwrap().clone();
        let switch = definition
            .spec()
            .placements
            .iter()
            .find(|record| record.id.as_str().contains("hotel_lift_panel") || record.name == "the lift panel")
            .expect("the cabin has its panel")
            .aabb;
        switch.center()
    }

    /// Walk to the panel and press Interact until the keypad is open.
    pub(super) fn press_the_panel(app: &mut bevy::prelude::App) {
        let panel = panel_at(app);
        crate::common::world::go_to(app, panel, "the lift panel");
        for _ in 0..4 {
            if app.world().resource::<HotelExpress>().open.is_some() {
                break;
            }
            crate::alices_reading_reaches_bob::tap(app, bevy::prelude::KeyCode::KeyF);
        }
        assert!(app.world().resource::<HotelExpress>().open.is_some(), "Interact at the panel opens the keypad");
        for _ in 0..2 {
            app.update();
        }
    }

    /// Press keys as a finger does on the panel.
    fn press(app: &mut bevy::prelude::App, keys: impl IntoIterator<Item = ExpressKey>) {
        app.world_mut().resource_mut::<ExpressPresses>().keys.extend(keys);
        app.update();
        app.update();
    }

    fn digits_of(number: &str) -> Vec<ExpressKey> {
        number.bytes().map(|digit| ExpressKey::Digit(digit - b'0')).collect()
    }

    fn panel_message(app: &bevy::prelude::App) -> Option<String> {
        app.world().resource::<HotelExpress>().open.as_ref().and_then(|open| open.keypad.message.clone())
    }

    /// Run until the journey under way has opened its doors: how many frames
    /// that took.
    fn ride(app: &mut bevy::prelude::App) -> usize {
        let mut frames = 0;
        while !lift(app).doors_open() && frames < 600 {
            app.update();
            frames += 1;
        }
        assert!(lift(app).doors_open(), "the journey ends with its doors open");
        settle(app);
        frames
    }

    /// At the panel: ask for `floor` (Floor mode), ride, and stay in the cabin.
    fn go_to_floor(app: &mut bevy::prelude::App, floor: &FloorIndex) -> usize {
        press_the_panel(app);
        press(app, [ExpressKey::Clear].into_iter().chain(digits_of(&floor.digits())).chain([ExpressKey::Go]));
        if lift(app).stop != *floor {
            assert!(lift(app).journey.is_some(), "GO starts a journey: {:?}", panel_message(app));
        }
        let frames = ride(app);
        assert_eq!(lift(app).stop, *floor);
        assert_eq!(live_room(app), LIFT, "the lift does not move the player out of the cabin");
        assert!(app.world().resource::<HotelExpress>().open.is_none(), "the panel closes when the doors open");
        frames
    }

    /// Walk out through the cabin's doors: to the landing of the lift's stop.
    fn walk_out(app: &mut bevy::prelude::App) {
        let (room, zone) = landing(&lift(app).stop);
        go(app, &room, Some(LIFT_DOOR));
        came_out_of(app, &zone);
    }

    /// Walk in through the landing's doors.
    fn walk_in(app: &mut bevy::prelude::App) {
        let (_, zone) = landing(&lift(app).stop);
        go(app, LIFT, Some(&zone));
        came_out_of(app, LIFT_DOOR);
    }

    #[test]
    fn the_pigeon_gives_control_back_after_each_reply() {
        use crate::alices_reading_reaches_bob::converse;
        use bevy::prelude::KeyCode;
        use leafwing_input_manager::prelude::Buttonlike;

        let mut app = a_session_in(LOBBY);
        go(&mut app, GROUND, Some("math_hotel_lobby_east"));
        go(&mut app, LIFT, Some(LANDING));
        go_to_floor(&mut app, &FloorIndex::from_u64(4253).unwrap());
        walk_out(&mut app);
        for (choice, reply) in [
            ("How do you find your room?", "Digits are directions"),
            ("Is the lift safe?", "Very."),
            ("Enjoy your stay.", "Mind how you go"),
        ] {
            go(&mut app, "hotel/guest/25521", Some("guest_door_2"));
            let lines = converse(&mut app, "npc_hotel_guest_homing_pigeon", &[choice]);
            assert!(lines.iter().any(|line| line.contains(reply)), "{lines:?}");
            let start = standing(&mut app).x;
            let key = if start > zone_centre(&mut app, "guest_room_door").x {
                KeyCode::ArrowLeft
            } else {
                KeyCode::ArrowRight
            };
            key.press(app.world_mut());
            for _ in 0..16 {
                app.update();
            }
            key.release(app.world_mut());
            assert!((standing(&mut app).x - start).abs() > 1., "control after {choice}");
            converse(&mut app, "npc_hotel_guest_homing_pigeon", &["Enjoy your stay."]);
            go(&mut app, "hotel/floor/4253", Some("guest_room_door"));
        }
    }

    /// Walk from the lobby to the first landing. Ride to floors 5 and 9,
    /// then return to floor 0 and walk back to the lobby.
    #[test]
    fn the_lift_stops_at_floors_and_the_player_walks_in_and_out() {
        let mut app = a_session_in(LOBBY);
        go(&mut app, GROUND, Some("math_hotel_lobby_east"));
        go(&mut app, LIFT, Some(LANDING));
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), GROUND);
        walk_in(&mut app);
        let five = FloorIndex::from_u64(5).unwrap();
        go_to_floor(&mut app, &five);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), floor_address(&five));
        walk_in(&mut app);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), floor_address(&five), "in and out again: the same floor");
        walk_in(&mut app);
        let nine = FloorIndex::from_u64(9).unwrap();
        go_to_floor(&mut app, &nine);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), floor_address(&nine));
        walk_in(&mut app);
        press_the_panel(&mut app);
        press(&mut app, [ExpressKey::Ground]);
        ride(&mut app);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), GROUND);
        go(&mut app, LOBBY, Some("corridor_west"));
    }

    /// Find a room: the lift goes to its floor, the panel names its door,
    /// and the player walks to it, goes in and comes back out of it.
    #[test]
    fn finding_a_room_stops_at_its_floor_and_the_player_walks_to_its_door() {
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        press_the_panel(&mut app);
        press(&mut app, [ExpressKey::Mode(PanelMode::Room)].into_iter().chain(digits_of("1729")));
        let summary = app.world().resource::<HotelExpress>().open.as_ref().unwrap().keypad.summary();
        assert_eq!(summary, "4 digits · floor 288, the 1st door from the lift", "the destination is shown before the journey");
        press(&mut app, [ExpressKey::Go]);
        ride(&mut app);
        let room = RoomNumber::from_u64(1729).unwrap();
        assert_eq!(lift(&app).sought, Some(room.clone()), "the lift keeps the room sought");
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), "hotel/floor/288");
        go(&mut app, &guest_address(&room), Some("guest_door_0"));
        go(&mut app, "hotel/floor/288", Some("guest_room_door"));
        came_out_of(&mut app, "guest_door_0");
    }

    /// The keypad closed without GO, an invalid number, the floor the lift
    /// stands at: none moves the lift.
    #[test]
    fn a_cancelled_or_refused_request_leaves_the_lift_where_it_stands() {
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        let before = lift(&app).stop.clone();
        press_the_panel(&mut app);
        press(&mut app, digits_of("77").into_iter().chain([ExpressKey::Close]));
        assert!(app.world().resource::<HotelExpress>().open.is_none());
        assert_eq!((lift(&app).stop, lift(&app).journey), (before.clone(), None), "closing the keypad asks nothing");
        press_the_panel(&mut app);
        press(&mut app, [ExpressKey::Mode(PanelMode::Room), ExpressKey::Digit(0), ExpressKey::Go]);
        assert!(app.world().resource::<HotelExpress>().open.as_ref().unwrap().keypad.refused, "no room 0");
        let over: String = std::iter::once('9').chain(std::iter::repeat_n('9', MAX_ROOM_NUMBER_DIGITS - 1)).collect();
        press(&mut app, [ExpressKey::Mode(PanelMode::Floor), ExpressKey::Clear]);
        press(&mut app, digits_of(&over));
        press(&mut app, [ExpressKey::Go]);
        assert!(
            panel_message(&app).is_some_and(|message| message.contains("No room on that floor")),
            "a floor with no room in budget is refused: {:?}",
            panel_message(&app)
        );
        press(&mut app, [ExpressKey::Clear, ExpressKey::Digit(0), ExpressKey::Go]);
        assert_eq!(panel_message(&app).as_deref(), Some("This is floor 0."));
        assert_eq!((lift(&app).stop, lift(&app).journey), (before, None), "nothing moved the lift");
    }

    /// While the cabin moves its doors are shut: a press on them does
    /// nothing, and the player is in the cabin when it arrives. The keypad
    /// is folded under way: it reads no digit and no GO, and Close closes it
    /// (the journey goes on).
    #[test]
    fn the_doors_do_not_open_while_the_lift_moves() {
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        press_the_panel(&mut app);
        press(&mut app, digits_of("3").into_iter().chain([ExpressKey::Go]));
        assert!(lift(&app).journey.is_some());
        let before = app.world().resource::<HotelExpress>().open.clone().unwrap();
        assert!(before.folded(&lift(&app)), "the keypad folds into the travel bar");
        press(&mut app, [ExpressKey::Clear, ExpressKey::Digit(4), ExpressKey::Mode(PanelMode::Room), ExpressKey::Here, ExpressKey::Go]);
        let after = app.world().resource::<HotelExpress>().open.clone().unwrap();
        assert_eq!(
            (&after.keypad.digits, after.keypad.ticket, after.keypad.mode),
            (&before.keypad.digits, before.keypad.ticket, before.keypad.mode),
            "under way the keypad reads no key but Close"
        );
        assert_eq!(lift(&app).journey.as_ref().map(|journey| journey.to.digits()), Some("3".to_string()));
        press(&mut app, [ExpressKey::Close]);
        assert!(app.world().resource::<HotelExpress>().open.is_none(), "Close closes the travel bar");
        assert!(lift(&app).journey.is_some(), "the journey goes on");
        assert_eq!(lift(&app).holder, None, "a closed keypad lets the panel go");
        let doors = zone_centre(&mut app, LIFT_DOOR);
        crate::common::world::go_to(&mut app, doors, "the cabin's doors");
        while lift(&app).journey.as_ref().is_some_and(|journey| journey.phase != LiftPhase::Arriving) {
            crate::alices_reading_reaches_bob::tap(&mut app, bevy::prelude::KeyCode::KeyF);
            assert_eq!(live_room(&mut app), LIFT, "no way out while the lift moves");
        }
        ride(&mut app);
        assert_eq!(lift(&app).stop.digits(), "3", "the first request stands; the second was refused");
        assert_eq!(live_room(&mut app), LIFT);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), "hotel/floor/3");
        let _ = doors.x;
    }

    /// The keypad is its body's: a body that leaves the cabin takes no
    /// keypad with it, and a request in its name (a stale keypad's) moves
    /// nothing. A body in the cabin that has not pressed the panel is not
    /// answered with a journey either.
    #[test]
    fn a_stale_keypad_and_a_body_not_at_the_panel_ask_nothing() {
        use ambition_platformer2d::platformer::host_intents::write_host_intent;
        use ambition_platformer2d::platformer::lifecycle::LiveBodyId;
        use ambition_content::hotel::lift::{LiftAnswer, LiftRequested};
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        press_the_panel(&mut app);
        let keypad_body = app.world().resource::<HotelExpress>().open.as_ref().unwrap().body.clone();
        press(&mut app, digits_of("6"));
        // The body leaves with its keypad open: a scene sends it to floor 0.
        write_host_intent(app.world_mut(), ambition_platformer2d::session::rooms::RoomTravelRequested {
            body: keypad_body.clone(),
            destination: GROUND.to_string(),
            arrive_through: Some(LANDING.to_string()),
            ticket: None,
        });
        for _ in 0..600 {
            if live_room(&mut app) == GROUND {
                break;
            }
            app.update();
        }
        settle(&mut app);
        assert_eq!(live_room(&mut app), GROUND);
        assert!(app.world().resource::<HotelExpress>().open.is_none(), "the keypad closes when its body leaves the cabin");
        let ask = |app: &mut bevy::prelude::App, body: LiveBodyId, ticket: u32| {
            let to = FloorIndex::from_u64(6).unwrap();
            write_host_intent(app.world_mut(), LiftRequested { body: body.clone(), to, sought: None, ticket });
            settle(app);
            lift(app).answer_to(&body, ticket).cloned()
        };
        assert_eq!(ask(&mut app, keypad_body.clone(), 900), Some(LiftAnswer::NotInTheCabin));
        assert_eq!(lift(&app).journey, None, "a stale keypad moves nothing");
        go(&mut app, LIFT, Some(LANDING));
        came_out_of(&mut app, LIFT_DOOR);
        settle(&mut app);
        let body = primary_body(&mut app);
        let now = LiveBodyId::of_entity(app.world(), body).unwrap();
        assert_ne!(now, keypad_body, "a body that came back is in the cabin anew");
        assert_eq!(ask(&mut app, now, 901), Some(LiftAnswer::NotAtThePanel));
        assert_eq!(lift(&app).journey, None, "only a body at the panel asks for a journey");
    }

    /// Two players in the cabin: the first asks for floor 5, and the second,
    /// standing idle (an unattended body), rides too. The first walks out
    /// onto floor 5; the second, left in the cabin, walks out later onto the
    /// same landing.
    #[test]
    fn two_players_ride_one_cabin_and_an_idle_one_rides_too() {
        use crate::a_playthrough_of_the_persistent_world::{join_the_second_seat, SECOND_SEAT};
        use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
        let mut app = crate::common::world::a_session_accepting_joins_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        let second = join_the_second_seat(&mut app);
        let first = primary_body(&mut app);
        let cabin = app.world().get::<InRoomInstance>(first).copied();
        assert_eq!(app.world().get::<InRoomInstance>(second).copied(), cabin, "both are in the cabin");
        let five = FloorIndex::from_u64(5).unwrap();
        go_to_floor(&mut app, &five);
        assert_eq!(app.world().get::<InRoomInstance>(second).copied(), cabin, "the idle body rode in the cabin");
        // Out onto floor 5: the cabin stays live, the second player in it.
        go(&mut app, "hotel/floor/5", Some(LIFT_DOOR));
        // The second player walks out through the cabin's doors.
        let doors = {
            let world = app.world_mut();
            let mut rooms = world.query::<(&ambition_platformer2d::platformer::lifecycle::LiveRoomInstance, &ambition_platformer2d::world::rooms::LiveRoomDefinition)>();
            let definition = rooms.iter(world).find(|(live, _)| Some(InRoomInstance(**live)) == cabin).map(|(_, def)| def.clone()).expect("the cabin is live");
            { use ambition_platformer2d::engine_core::AabbExt as _; definition.spec().loading_zones.iter().find(|zone| zone.id == LIFT_DOOR).unwrap().aabb.center() }
        };
        crate::common::world::stand_body_at(&mut app, second, doors);
        for frame in 0..120 {
            let press = ae::ControlFrame { buttons: ControlButtons::NONE.press_if(ControlButton::INTERACT, frame % 4 == 0), ..ae::ControlFrame::default() };
            ambition_platformer2d::rollback::drive_slot_frame(app.world_mut(), SECOND_SEAT, press);
            app.update();
            if app.world().get::<InRoomInstance>(second).copied() != cabin {
                break;
            }
        }
        settle(&mut app);
        let first = primary_body(&mut app);
        let primary_room = app.world().get::<InRoomInstance>(first).copied();
        assert_eq!(app.world().get::<InRoomInstance>(second).copied(), primary_room, "the second player came out on floor 5 too");
    }

    /// A seat that stops driving its body (a controller change hands it
    /// another, or none) closes the keypad that body opened, and the panel
    /// is free: no keypad drives a body its seat does not.
    #[test]
    fn a_controller_change_closes_the_keypad_and_frees_the_panel() {
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        press_the_panel(&mut app);
        let body = primary_body(&mut app);
        let driver = app.world_mut().entity_mut(body).take::<ambition_platformer2d::characters::control::DrivingParticipant>();
        assert!(driver.is_some(), "the seat drove the body");
        for _ in 0..4 {
            app.update();
        }
        assert!(app.world().resource::<HotelExpress>().open.is_none(), "the keypad closes");
        assert_eq!(lift(&app).holder, None, "the panel is free");
        assert_eq!(lift(&app).journey, None, "nothing moved the lift");
    }

    /// A holder that dies lets the panel go, and its keypad closes: no keypad
    /// outlives its body. The cabin stays where it stands.
    #[test]
    fn a_holder_that_dies_lets_the_panel_go() {
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        press_the_panel(&mut app);
        press(&mut app, digits_of("5"));
        let stop = lift(&app).stop.clone();
        crate::a_playthrough_of_the_persistent_world::die(&mut app);
        assert!(app.world().resource::<HotelExpress>().open.is_none(), "the keypad closes with its body");
        assert_eq!(lift(&app).holder, None, "the panel is free");
        assert_eq!((lift(&app).stop, lift(&app).journey), (stop, None), "nothing moved the lift");
    }

    /// Requests the panel takes no receipt for change nothing: a second
    /// request with a ticket in use, and any request when the book is full
    /// (the keypad says so). Two requests in one step are answered in order.
    #[test]
    fn a_request_with_no_receipt_changes_nothing_and_the_panel_says_so() {
        use ambition_content::hotel::express::PANEL_BUSY;
        use ambition_content::hotel::lift::{LiftAnswer, LiftRequested};
        use ambition_platformer2d::platformer::host_intents::write_host_intent;
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        press_the_panel(&mut app);
        let body = app.world().resource::<HotelExpress>().open.as_ref().unwrap().body.clone();
        let floor = |n: u64| FloorIndex::from_u64(n).unwrap();
        let ask = |app: &mut bevy::prelude::App, to: u64, ticket: u32| {
            write_host_intent(app.world_mut(), LiftRequested { body: body.clone(), to: floor(to), sought: None, ticket });
        };
        // The same ticket twice in one step: the first stands.
        ask(&mut app, 2, 7000);
        ask(&mut app, 5, 7000);
        // Two tickets in one step: the second finds the cabin moving.
        ask(&mut app, 4, 7001);
        app.update();
        app.update();
        assert_eq!(lift(&app).answer_to(&body, 7000), Some(&LiftAnswer::Departing { to: floor(2) }));
        assert_eq!(lift(&app).answer_to(&body, 7001), Some(&LiftAnswer::Moving));
        assert_eq!(lift(&app).journey.as_ref().map(|journey| journey.to.clone()), Some(floor(2)), "the duplicate moved nothing");
        ride(&mut app);
        assert_eq!(lift(&app).stop, floor(2));
        // A full book (other requesters' outstanding receipts): a request
        // gets no receipt and moves nothing.
        press_the_panel(&mut app);
        {
            let other = ambition_platformer2d::platformer::lifecycle::LiveBodyId { room: None, ..body.clone() };
            let mut lift = app.world_mut().resource_mut::<HotelLift>();
            // As if the asker's own answers were forgotten (600 ticks on):
            // it has none to make room from.
            lift.answers.forget_settled(|key| key.0 == body);
            let mut ticket = 50_000;
            while lift.answers.open((other.clone(), ticket), LiftAnswer::Asked, false).is_ok() {
                ticket += 1;
            }
        }
        press(&mut app, [ExpressKey::Clear, ExpressKey::Digit(7), ExpressKey::Go]);
        settle(&mut app);
        assert_eq!(panel_message(&app).as_deref(), Some(PANEL_BUSY), "the keypad does not wait for an answer that will not come");
        assert_eq!((lift(&app).stop, lift(&app).journey), (floor(2), None), "no receipt, no journey");
    }

    /// The panel has one user. A second player who presses it while the
    /// first holds it opens nothing and sees why; the first player's keypad
    /// stays as it is. When the first closes it, the second can use it.
    #[test]
    fn the_panel_has_one_user_and_a_second_player_waits_for_it() {
        use crate::a_playthrough_of_the_persistent_world::{join_the_second_seat, SECOND_SEAT};
        use ambition_content::hotel::lift::{LiftAnswer, LiftRequested, PANEL_IN_USE};
        use ambition_platformer2d::platformer::host_intents::write_host_intent;
        use ambition_platformer2d::platformer::lifecycle::LiveBodyId;
        let mut app = crate::common::world::a_session_accepting_joins_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        press_the_panel(&mut app);
        let first = app.world().resource::<HotelExpress>().open.as_ref().unwrap().body.clone();
        let second = join_the_second_seat(&mut app);
        let panel = panel_at(&mut app);
        crate::common::world::stand_body_at(&mut app, second, panel);
        settle(&mut app);
        let second_id = LiveBodyId::of_entity(app.world(), second).unwrap();
        assert_eq!(second_id.room, first.room, "the second player is in the cabin");
        let second_presses = |app: &mut bevy::prelude::App| {
            let mut shown = false;
            for frame in 0..8 {
                let press = ae::ControlFrame { buttons: ControlButtons::NONE.press_if(ControlButton::INTERACT, frame % 2 == 0), ..ae::ControlFrame::default() };
                ambition_platformer2d::rollback::drive_slot_frame(app.world_mut(), SECOND_SEAT, press);
                app.update();
                shown |= app
                    .world()
                    .resource::<ambition_platformer2d::combat::events::GameplayBanner>()
                    .shown()
                    .any(|text| text == PANEL_IN_USE);
            }
            shown
        };
        assert!(second_presses(&mut app), "the second player sees that the panel is in use");
        assert_eq!(lift(&app).holder.as_ref(), Some(&first), "the first player holds the panel");
        let open = app.world().resource::<HotelExpress>().open.clone().unwrap();
        assert_eq!((open.seat, &open.body), (0, &first), "the first player's keypad is not replaced");
        // The second player's request is not a journey.
        let to = FloorIndex::from_u64(8).unwrap();
        write_host_intent(app.world_mut(), LiftRequested { body: second_id.clone(), to, sought: None, ticket: 1 });
        settle(&mut app);
        assert_eq!(lift(&app).answer_to(&second_id, 1), Some(&LiftAnswer::NotAtThePanel));
        assert_eq!(lift(&app).journey, None);
        // The first closes the keypad: the panel is the second's to take.
        press(&mut app, [ExpressKey::Close]);
        assert_eq!(lift(&app).holder, None);
        second_presses(&mut app);
        assert_eq!(lift(&app).holder.as_ref(), Some(&second_id), "the second player holds the panel");
        let open = app.world().resource::<HotelExpress>().open.clone().expect("the second player's keypad is open");
        assert_eq!((open.seat, &open.body), (SECOND_SEAT.0, &second_id));
    }

    /// At a landing the cabin is not at, a press on its doors calls it: the
    /// landing's lamp says so, the cabin comes when it is free, its doors
    /// open, and the player walks in.
    #[test]
    fn a_landing_calls_an_empty_lift() {
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        go_to_floor(&mut app, &FloorIndex::from_u64(7).unwrap());
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), "hotel/floor/7");
        // Another player has taken the empty cabin down to floor 0 (set
        // here: this session has one player).
        app.world_mut().resource_mut::<HotelLift>().stop = FloorIndex::ground();
        let landing_doors = zone_centre(&mut app, "lift_landing");
        crate::common::world::go_to(&mut app, landing_doors, "the landing's doors");
        settle(&mut app);
        let prompt = app.world().resource::<ambition_platformer2d::sim_view::affordances::NearestInteractable>().0.clone();
        assert_eq!(
            prompt,
            ambition_platformer2d::sim_view::affordances::InteractVariant::Call,
            "the landing's doors say a press calls the lift"
        );
        crate::alices_reading_reaches_bob::tap(&mut app, bevy::prelude::KeyCode::KeyF);
        let seven = FloorIndex::from_u64(7).unwrap();
        assert!(
            matches!(lift(&app).call_status(&seven), CallStatus::Waiting | CallStatus::Coming),
            "the press is a call: {:?}",
            lift(&app).call_status(&seven)
        );
        for _ in 0..(ambition_content::hotel::lift::DWELL_TICKS + 10) {
            if lift(&app).journey.is_some() {
                break;
            }
            app.update();
        }
        assert_eq!(live_room(&mut app), "hotel/floor/7", "the press calls; it does not go in");
        assert!(lift(&app).journey.as_ref().is_some_and(|journey| journey.called), "the cabin answers the call");
        assert_eq!(lift(&app).call_status(&seven), CallStatus::Coming);
        ride(&mut app);
        assert_eq!(lift(&app).stop.digits(), "7");
        assert_eq!(lift(&app).call_status(&seven), CallStatus::Here);
        assert!(lift(&app).calls.is_empty(), "an answered call is put out");
        walk_in(&mut app);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), "hotel/floor/7");
    }

    /// Floors of 10, 100 and 1,000 digits and the last floor in budget: the
    /// lift goes to each, the player walks out and back in, and the floors
    /// between are not resolved. A journey of 1,000 digits is as long as a
    /// short one's cap.
    #[test]
    fn the_lift_goes_to_floors_of_every_size() {
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        let largest: String = std::iter::repeat_n('9', MAX_ROOM_NUMBER_DIGITS).collect();
        let last = RoomNumber::parse(&largest).unwrap().floor();
        for floor in [
            FloorIndex::parse(&"1".repeat(10)).unwrap(),
            FloorIndex::parse(&"2".repeat(100)).unwrap(),
            FloorIndex::parse(&"3".repeat(1000)).unwrap(),
            last,
        ] {
            let frames = go_to_floor(&mut app, &floor);
            assert!(frames < 60 * 5, "a journey to {} digits took {frames} frames", floor.digits().len());
            walk_out(&mut app);
            assert_eq!(live_room(&mut app), floor_address(&floor));
            walk_in(&mut app);
        }
        let _ = HylbertHotel::girdle_room();
    }

    /// Use Hylbert's note to enter the apartment. Return by the courtyard gate
    /// and the same corridor door.
    #[test]
    fn girdles_note_reaches_the_apartment_and_its_courtyard() {
        use ambition_platformer2d::persistence::save::AmbitionGameSave;
        let mut app = a_session_in(GROUND);
        go(&mut app, LIFT, Some(LANDING));
        let girdle = HylbertHotel::girdle_room();
        press_the_panel(&mut app);
        press(&mut app, [ExpressKey::Notes, ExpressKey::PickNote(0)]);
        assert!(app.world().resource::<HotelExpress>().open.as_ref().unwrap().keypad.digits.is_empty());
        press(&mut app, [ExpressKey::Close]);
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("hotel_girdle_number_known", true);
        press_the_panel(&mut app);
        press(&mut app, [ExpressKey::Notes, ExpressKey::PickNote(0)]);
        assert_eq!(app.world().resource::<HotelExpress>().open.as_ref().unwrap().keypad.digits, girdle.digits());
        assert!(lift(&app).journey.is_none());
        press(&mut app, [ExpressKey::Go]);
        ride(&mut app);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), floor_address(&girdle.floor()));
        go(&mut app, &guest_address(&girdle), Some(&format!("guest_door_{}", girdle.door())));
        go(&mut app, "hotel/courtyard/0", Some("courtyard_door"));
        go(&mut app, "hotel/courtyard/1", Some("courtyard_east"));
        go(&mut app, "hotel/courtyard/0", Some("courtyard_west"));
        go(&mut app, &guest_address(&girdle), Some("courtyard_door"));
        go(&mut app, &floor_address(&girdle.floor()), Some("guest_room_door"));
        walk_in(&mut app);
        press_the_panel(&mut app);
        press(&mut app, [ExpressKey::Ground]);
        ride(&mut app);
        walk_out(&mut app);
        assert_eq!(live_room(&mut app), GROUND);
    }
}

/// The shifting wing: a small seeded dungeon of the same resolver (AW7).
mod shifting_wing {
    use ambition_content::hotel::shifting_wing::{authored, WingAddress, WingLayout};

    use super::*;
    use crate::common::world::{clear_the_foes, go_to};

    /// Send the primary body to the entry of a stay, as Hylbert does: by an
    /// ordinary travel request, arriving at the exit door.
    fn begin_stay(app: &mut bevy::prelude::App, seed: u64, stay: u64) {
        use ambition_platformer2d::platformer::host_intents::write_host_intent;
        use ambition_platformer2d::platformer::lifecycle::LiveBodyId;
        use ambition_platformer2d::session::rooms::passage::ZonePassage;
        use ambition_platformer2d::session::rooms::RoomTravelRequested;
        use ambition_platformer2d::session::rooms::{TravelOutcome, TravelOutcomes, TravelTicket};
        // A ticketed request waits for a busy lifecycle slot (a player at
        // Hylbert's desk holds it), and its outcome says what became of it.
        for _ in 0..240 {
            let body = primary_body(app);
            if app.world().get::<ZonePassage>(body).is_none() {
                break;
            }
            app.update();
        }
        let body = primary_body(app);
        let subject = LiveBodyId::of_entity(app.world(), body).expect("the body has an ID");
        let ticket = TravelTicket(0x5445_5354 ^ stay);
        write_host_intent(app.world_mut(), RoomTravelRequested {
            ticket: Some(ticket),
            body: subject,
            destination: WingAddress::entry(seed, stay).address(),
            arrive_through: Some(authored::EXIT.into()),
        });
        let mut outcome = None;
        for _ in 0..600 {
            app.update();
            outcome = app.world().resource::<TravelOutcomes>().of(ticket).cloned();
            if outcome.as_ref().is_some_and(TravelOutcome::settled) {
                break;
            }
        }
        assert!(matches!(outcome, Some(TravelOutcome::Committed { .. })), "the stay's travel: {outcome:?}");
        settle(app);
        assert_eq!(live_room(app), WingAddress::entry(seed, stay).address());
        came_out_of(app, authored::EXIT);
    }

    fn invulnerable(app: &mut bevy::prelude::App) {
        use ambition_platformer2d::characters::actor::{BodyHealth, Invulnerability};
        let world = app.world_mut();
        let mut q = world.query_filtered::<&mut BodyHealth, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
        for mut health in q.iter_mut(world) {
            health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
        }
    }

    fn balance(app: &mut bevy::prelude::App) -> i64 {
        let world = app.world_mut();
        world
            .query_filtered::<&ambition_platformer2d::characters::actor::BodyWallet, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .single(world)
            .map_or(0, |wallet| wallet.balance as i64)
    }

    /// Open the checkout chest by Interact; what it gave.
    fn open_the_checkout_chest(app: &mut bevy::prelude::App) -> i64 {
        clear_the_foes(app);
        let before = balance(app);
        go_to(app, ae::Vec2::new(898.0, 560.0), "the checkout chest");
        crate::alices_reading_reaches_bob::tap(app, bevy::prelude::KeyCode::KeyF);
        for _ in 0..30 {
            app.update();
        }
        balance(app) - before
    }

    /// Go through the main line from the entry, room by room, by its side
    /// exits, to checkout: through the doors the seed put there.
    fn walk_to_checkout(app: &mut bevy::prelude::App, seed: u64, stay: u64) -> usize {
        let layout = WingLayout::of_seed(seed);
        let mut room = 0;
        while layout.rooms[room].template != authored::CHECKOUT {
            let (_, next, _) = *layout.rooms[room]
                .links
                .iter()
                .find(|(zone, _, _)| *zone == authored::EAST)
                .expect("the main line goes east");
            let address = WingAddress { seed, stay, room: next }.address();
            let body = primary_body(app);
            cross(app, body, PlayerSlot(0), &address);
            settle(app);
            assert_eq!(live_room(app), address);
            room = next;
        }
        room
    }

    /// Two seeds make two different wings of the same templates; each is
    /// entered from the lobby, gone through to checkout, and left by the
    /// checkout door to the lobby. A side room is entered by its door and
    /// left by it.
    #[test]
    fn two_seeds_make_two_wings_each_with_a_way_through() {
        let mut app = a_session_in(LOBBY);
        invulnerable(&mut app);
        let mut seen = Vec::new();
        for seed in ambition_content::hotel::SHIFTING_WING_SEEDS {
            begin_stay(&mut app, seed, 0);
            let layout = WingLayout::of_seed(seed);
            // A side room off the main line, by its door and back.
            let (closet, (door, room)) = layout
                .rooms
                .iter()
                .enumerate()
                .find_map(|(index, room)| {
                    (room.template == authored::CLOSET).then(|| (index, (room.links[0].2, room.links[0].1)))
                })
                .expect("a wing has a side room");
            if room != 0 {
                let body = primary_body(&mut app);
                cross(&mut app, body, PlayerSlot(0), &WingAddress { seed, stay: 0, room }.address());
                settle(&mut app);
            }
            go(&mut app, &WingAddress { seed, stay: 0, room: closet }.address(), Some(door));
            go(&mut app, &WingAddress { seed, stay: 0, room }.address(), Some(authored::DOOR_A));
            came_out_of(&mut app, door);
            walk_to_checkout(&mut app, seed, 0);
            go(&mut app, LOBBY, Some(authored::EXIT));
            seen.push(layout);
        }
        assert_ne!(seen[0], seen[1], "the two seeds made the same wing");
    }

    /// A chest opened in one stay is open when that stay is visited again,
    /// and shut in the next stay of the same seed: each stay keeps its own
    /// durable state, apart from every other stay's.
    #[test]
    fn each_stay_keeps_its_own_chests() {
        let mut app = a_session_in(LOBBY);
        invulnerable(&mut app);
        begin_stay(&mut app, 1, 0);
        let checkout = walk_to_checkout(&mut app, 1, 0);
        assert_eq!(open_the_checkout_chest(&mut app), 80, "the checkout chest gives its money");
        go(&mut app, LOBBY, Some(authored::EXIT));
        begin_stay(&mut app, 1, 1);
        walk_to_checkout(&mut app, 1, 1);
        assert_eq!(open_the_checkout_chest(&mut app), 80, "the next stay's chest is shut, and gives again");
        let body = primary_body(&mut app);
        let first = WingAddress { seed: 1, stay: 0, room: checkout }.address();
        cross(&mut app, body, PlayerSlot(0), &first);
        settle(&mut app);
        assert_eq!(live_room(&mut app), first);
        assert_eq!(open_the_checkout_chest(&mut app), 0, "the first stay's chest stays open");
    }
}

/// Two seats, each in a different room of 500 digits, at the same time.
mod two_live {
    use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
    use ambition_content::hotel::number::RoomNumber;
    use ambition_content::hotel::source::guest_address;
    use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
    use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveBodyId};
    use ambition_platformer2d::session::rooms::RoomTravelRequested;
    use bevy::prelude::Entity;

    use crate::a_second_seat_joins_the_session::{bodies_of_the_seat, join, the_primary};
    use crate::common::fixed_60hz_room_options;

    fn travel(sim: &mut Platformer2dSimHarness, body: Entity, destination: &str) {
        let subject = LiveBodyId::of_entity(sim.world(), body).expect("the body has an ID");
        ambition_platformer2d::platformer::host_intents::write_host_intent(
            sim.world_mut(),
            RoomTravelRequested { ticket: None, body: subject, destination: destination.into(), arrive_through: None },
        );
        for _ in 0..240 {
            sim.step(AgentAction::default());
            let rooms = crate::two_players_two_live_rooms::live_rooms(sim);
            let here = sim.world().get::<InRoomInstance>(body).copied();
            if rooms.iter().any(|(live, id)| Some(InRoomInstance(*live)) == here && id == destination) {
                return;
            }
        }
        panic!("the body did not reach `{destination}`");
    }

    /// The primary goes to one room of 500 digits and seat 1 to another;
    /// both rooms are live at once, each with its own body, and each body
    /// plays on in its own room.
    #[test]
    fn two_rooms_of_five_hundred_digits_are_live_at_once() {
        let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(super::LOBBY))
            .unwrap_or_else(|error| panic!("the lobby boots: {error:?}"));
        sim.step_n(AgentAction::default(), 10);
        let (seat, _) = join(&mut sim, 4).expect("seat 1 joined");
        sim.drive_seat(1, Default::default());
        let digits = |lead: char| -> String { std::iter::once(lead).chain(std::iter::repeat_n('7', 499)).collect() };
        let first = guest_address(&RoomNumber::parse(&digits('5')).unwrap());
        let second = guest_address(&RoomNumber::parse(&digits('8')).unwrap());
        let primary = the_primary(&mut sim);
        travel(&mut sim, primary, &first);
        let seat = bodies_of_the_seat(&mut sim).first().copied().unwrap_or(seat);
        travel(&mut sim, seat, &second);
        sim.step_n(AgentAction::default(), 30);
        let rooms: Vec<String> = crate::two_players_two_live_rooms::live_rooms(&mut sim).into_iter().map(|(_, id)| id).collect();
        assert!(rooms.contains(&first) && rooms.contains(&second), "the live rooms: {rooms:?}");
        let primary = the_primary(&mut sim);
        let seat = bodies_of_the_seat(&mut sim).first().copied().unwrap_or(seat);
        assert_ne!(sim.world().get::<InRoomInstance>(primary), sim.world().get::<InRoomInstance>(seat));
        assert_eq!(sim.world().get::<DrivingParticipant>(seat).map(|driver| driver.0), Some(PlayerSlot(1)));
    }
}

mod carried {
    use ambition_platformer2d::sim::{ControlButton, ControlButtons};
    use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
    use ambition_platformer2d::engine_core::{AabbExt as _, ControlFrame};
    use ambition_platformer2d::platformer::sim_id::SimId;
    use bevy::prelude::Entity;

    use crate::common::{base, fixed_60hz_room_sim};

    #[test]
    fn starting_at_girdles_apartment_keeps_the_corridor_exit() {
        use ambition_content::hotel::source::{authored, floor_address, guest_address, HylbertHotel};
        let room = HylbertHotel::girdle_room();
        let mut sim = fixed_60hz_room_sim(authored::GIRDLE_APARTMENT);
        assert_eq!(sim.observation().active_room, guest_address(&room));
        assert_eq!(through(&mut sim, authored::ROOM_DOOR), floor_address(&room.floor()));
    }

    /// Through the zone `zone` of the active room, by standing in it and
    /// pressing toward its edge and Interact, until the room changes.
    fn through(sim: &mut Platformer2dSimHarness, zone: &str) -> String {
        let before = sim.observation().active_room.clone();
        let (centre, axis) = {
            let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world())
                .expect("one live room")
                .clone();
            let found = definition.spec().loading_zones.iter().find(|candidate| candidate.id == zone)
                .unwrap_or_else(|| panic!("`{before}` has no zone `{zone}`"))
                .aabb;
            let width = definition.spec().world.size.x;
            (found.center(), if found.center().x > width * 0.5 { 1.0 } else { -1.0 })
        };
        sim.teleport_player((centre.x, centre.y));
        for frame in 0..180 {
            let room = sim
                .step(AgentAction { move_x: axis, interact: frame % 2 == 0, interact_held: frame % 2 == 0, ..base() })
                .active_room;
            if room != before {
                crate::common::finish_passages(sim);
                settle(sim, 20);
                return room;
            }
        }
        panic!("`{zone}` of `{before}` led nowhere");
    }

    fn settle(sim: &mut Platformer2dSimHarness, frames: usize) {
        for _ in 0..frames {
            sim.step(base());
        }
    }

    fn occurrences(sim: &mut Platformer2dSimHarness, authored: &SimId) -> Vec<Entity> {
        let mut query = sim.world_mut().query::<(Entity, &SimId)>();
        query.iter(sim.world()).filter(|(_, id)| *id == authored).map(|(entity, _)| entity).collect()
    }

    fn custody(sim: &Platformer2dSimHarness, item: Entity) -> Option<ambition_platformer2d::held_items::ItemCustody> {
        sim.world().get::<ambition_platformer2d::held_items::ItemCustody>(item).copied()
    }

    fn pos(sim: &Platformer2dSimHarness, item: Entity) -> (f32, f32) {
        let kinematics = sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(item).expect("a body");
        (kinematics.pos.x, kinematics.pos.y)
    }

    /// An apple put down on the cabin's floor rides a journey: it is where it
    /// was put down when the cabin stops, one apple. A body that walks out
    /// leaves it in the cabin, and finds it there, once, on coming back.
    #[test]
    fn an_apple_left_in_the_lift_rides_and_stays_one_apple() {
        use ambition_content::hotel::lift::{HotelLift, LiftRequested};
        use ambition_content::hotel::number::FloorIndex;
        const LIFT: &str = "math_hotel_lift";
        let mut sim = fixed_60hz_room_sim(super::LOBBY);
        settle(&mut sim, 10);
        assert_eq!(through(&mut sim, "math_hotel_lobby_east"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "guest_door_0"), "hotel/guest/1");
        let (item, authored) = {
            let mut query = sim.world_mut().query::<(Entity, &SimId, &ambition_platformer2d::held_items::ItemCustody)>();
            query
                .iter(sim.world())
                .find(|(_, id, custody)| custody.in_world() && id.as_str().contains("guest%2F1#") && id.as_str().ends_with("_apple"))
                .map(|(entity, id, _)| (entity, id.clone()))
                .expect("room 1 has its apple")
        };
        sim.teleport_player(pos(&sim, item));
        sim.step(AgentAction { attack: true, ..base() });
        sim.step(base());
        assert!(matches!(custody(&sim, item), Some(ambition_platformer2d::held_items::ItemCustody::Held { .. })), "picked up");
        assert_eq!(through(&mut sim, "guest_room_door"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "lift_landing"), LIFT);
        // Put down in the middle of the cabin.
        let middle = {
            let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).unwrap().clone();
            let size = definition.spec().world.size;
            (size.x * 0.5, size.y * 0.5)
        };
        sim.teleport_player(middle);
        settle(&mut sim, 30);
        sim.step_frame(ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD), ..ControlFrame::default() });
        settle(&mut sim, 60);
        let item = occurrences(&mut sim, &authored)[0];
        assert!(custody(&sim, item).is_some_and(|custody| custody.in_world()), "put down in the cabin");
        let dropped = pos(&sim, item);
        // Take the panel, and ask for floor 4.
        let panel = {
            let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).unwrap().clone();
            definition
                .spec()
                .placements
                .iter()
                .find(|record| record.id.as_str().contains("hotel_lift_panel") || record.name == "the lift panel")
                .expect("the cabin has its panel")
                .aabb
                .center()
        };
        sim.teleport_player((panel.x, panel.y));
        for frame in 0..40 {
            sim.step(AgentAction { interact: frame % 4 == 0, ..base() });
            if sim.world().resource::<HotelLift>().holder.is_some() {
                break;
            }
        }
        let holder = sim.world().resource::<HotelLift>().holder.clone().expect("the panel is taken");
        let to = FloorIndex::from_u64(4).unwrap();
        ambition_platformer2d::platformer::host_intents::write_host_intent(
            sim.world_mut(),
            LiftRequested { body: holder, to: to.clone(), sought: None, ticket: 1 },
        );
        settle(&mut sim, 5);
        assert!(sim.world().resource::<HotelLift>().journey.is_some(), "the journey starts");
        for _ in 0..600 {
            if sim.world().resource::<HotelLift>().journey.is_none() {
                break;
            }
            sim.step(base());
        }
        assert_eq!(sim.world().resource::<HotelLift>().stop, to);
        let riding = occurrences(&mut sim, &authored);
        assert_eq!(riding.len(), 1, "one apple after the journey");
        let after = pos(&sim, riding[0]);
        assert!((after.0 - dropped.0).abs() < 2.0 && (after.1 - dropped.1).abs() < 8.0, "where it was put down: {after:?} vs {dropped:?}");
        // Out onto floor 4 and back: the apple stayed in the cabin.
        assert_eq!(through(&mut sim, "math_hotel_lift_door"), "hotel/floor/4");
        assert_eq!(occurrences(&mut sim, &authored), Vec::<Entity>::new(), "the apple is not on the landing");
        assert_eq!(through(&mut sim, "lift_landing"), LIFT);
        let back = occurrences(&mut sim, &authored);
        assert_eq!(back.len(), 1, "the cabin builds the apple again, once");
        let again = pos(&sim, back[0]);
        assert!((again.0 - dropped.0).abs() < 2.0 && (again.1 - dropped.1).abs() < 8.0, "where it was put down: {again:?} vs {dropped:?}");
    }

    /// Take the lift's panel (Interact at it) and ask for `to`; run until the
    /// journey ends.
    fn ride_to(sim: &mut Platformer2dSimHarness, to: &ambition_content::hotel::number::FloorIndex) {
        use ambition_content::hotel::lift::{HotelLift, LiftRequested};
        let panel = {
            let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).unwrap().clone();
            definition
                .spec()
                .placements
                .iter()
                .find(|record| record.id.as_str().contains("hotel_lift_panel") || record.name == "the lift panel")
                .expect("the cabin has its panel")
                .aabb
                .center()
        };
        sim.teleport_player((panel.x, panel.y));
        for frame in 0..60 {
            sim.step(AgentAction { interact: frame % 4 == 0, ..base() });
            if sim.world().resource::<HotelLift>().holder.is_some() {
                break;
            }
        }
        let holder = sim.world().resource::<HotelLift>().holder.clone().expect("the panel is taken");
        let ticket = sim.world().resource::<HotelLift>().arrivals + 100;
        ambition_platformer2d::platformer::host_intents::write_host_intent(
            sim.world_mut(),
            LiftRequested { body: holder, to: to.clone(), sought: None, ticket },
        );
        settle(sim, 5);
        for _ in 0..800 {
            if sim.world().resource::<HotelLift>().journey.is_none() && sim.world().resource::<HotelLift>().stop == *to {
                break;
            }
            sim.step(base());
        }
        assert_eq!(sim.world().resource::<HotelLift>().stop, *to, "the lift stopped at the floor asked for");
        settle(sim, 10);
    }

    /// Press the lift doors at the landing of the live floor (a call), and
    /// wait until the cabin stands there with its doors open.
    fn call_the_lift(sim: &mut Platformer2dSimHarness, here: &ambition_content::hotel::number::FloorIndex) {
        use ambition_content::hotel::lift::HotelLift;
        let doors = {
            let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).unwrap().clone();
            definition.spec().loading_zones.iter().find(|zone| zone.id == "lift_landing").expect("a landing").aabb.center()
        };
        sim.teleport_player((doors.x, doors.y));
        for frame in 0..12 {
            sim.step(AgentAction { interact: frame % 4 == 0, ..base() });
        }
        for _ in 0..1200 {
            let lift = sim.world().resource::<HotelLift>();
            if lift.stop == *here && lift.doors_open() {
                break;
            }
            sim.step(base());
        }
        let lift = sim.world().resource::<HotelLift>();
        assert!(lift.stop == *here && lift.doors_open(), "the call brought the lift: {:?} {:?}", lift.stop, lift.journey);
    }

    /// Barber's room (room 3) is one room on foot and by lift: walked to from
    /// the lobby, its apple taken; then reached by riding to floor 1 and
    /// walking down the stair to floor 0: the same barber, and no second
    /// apple.
    #[test]
    fn a_named_guests_room_is_one_room_on_foot_and_by_lift() {
        let mut sim = fixed_60hz_room_sim(super::LOBBY);
        settle(&mut sim, 10);
        assert_eq!(through(&mut sim, "math_hotel_lobby_east"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "guest_door_2"), "hotel/guest/3");
        let barbers = |sim: &mut Platformer2dSimHarness| {
            let mut query = sim.world_mut().query::<&ambition_platformer2d::characters::actor::CharacterForm>();
            query.iter(sim.world()).filter(|form| form.id() == "npc_paradox_barber").count()
        };
        assert_eq!(barbers(&mut sim), 1, "the barber is at home");
        let (item, authored) = {
            let mut query = sim.world_mut().query::<(Entity, &SimId, &ambition_platformer2d::held_items::ItemCustody)>();
            query
                .iter(sim.world())
                .find(|(_, id, custody)| custody.in_world() && id.as_str().contains("guest%2F3#") && id.as_str().ends_with("math_hotel_room_barber_apple"))
                .map(|(entity, id, _)| (entity, id.clone()))
                .expect("room 3 has its apple")
        };
        sim.teleport_player(pos(&sim, item));
        sim.step(AgentAction { attack: true, ..base() });
        sim.step(base());
        assert!(matches!(custody(&sim, item), Some(ambition_platformer2d::held_items::ItemCustody::Held { .. })), "picked up");
        assert_eq!(through(&mut sim, "guest_room_door"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "lift_landing"), "math_hotel_lift");
        ride_to(&mut sim, &ambition_content::hotel::number::FloorIndex::from_u64(1).unwrap());
        assert_eq!(through(&mut sim, "math_hotel_lift_door"), "hotel/floor/1");
        assert_eq!(through(&mut sim, "corridor_west"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "guest_door_2"), "hotel/guest/3");
        assert_eq!(barbers(&mut sim), 1, "the same barber, once");
        let apples = occurrences(&mut sim, &authored);
        assert_eq!(apples.len(), 1, "one apple: the one in hand");
        assert!(matches!(custody(&sim, apples[0]), Some(ambition_platformer2d::held_items::ItemCustody::Held { .. })));
    }

    /// Ride to a floor of twenty-one digits, walk up to the floor above and
    /// down to the floor below. Call the lift there and ride to floor 0.
    /// Then walk up two floors and call it again.
    #[test]
    fn the_lift_and_the_stairs_are_one_hotel() {
        use ambition_content::hotel::number::FloorIndex;
        use ambition_content::hotel::source::floor_address;
        let far = FloorIndex::parse("100000000000000000000").unwrap();
        let (above, below) = (far.above().unwrap(), far.below().unwrap());
        let mut sim = fixed_60hz_room_sim("math_hotel_lift");
        settle(&mut sim, 10);
        ride_to(&mut sim, &far);
        assert_eq!(through(&mut sim, "math_hotel_lift_door"), floor_address(&far));
        assert_eq!(through(&mut sim, "corridor_east"), floor_address(&above));
        assert_eq!(through(&mut sim, "corridor_west"), floor_address(&far));
        assert_eq!(through(&mut sim, "corridor_west"), floor_address(&below));
        call_the_lift(&mut sim, &below);
        assert_eq!(through(&mut sim, "lift_landing"), "math_hotel_lift");
        ride_to(&mut sim, &FloorIndex::ground());
        assert_eq!(through(&mut sim, "math_hotel_lift_door"), super::GROUND);
        // Walk up two floors and call the lift.
        assert_eq!(through(&mut sim, "corridor_east"), "hotel/floor/1");
        assert_eq!(through(&mut sim, "corridor_east"), "hotel/floor/2");
        let two = FloorIndex::from_u64(2).unwrap();
        call_the_lift(&mut sim, &two);
        assert_eq!(through(&mut sim, "lift_landing"), "math_hotel_lift");
        ride_to(&mut sim, &FloorIndex::ground());
        assert_eq!(through(&mut sim, "math_hotel_lift_door"), super::GROUND);
    }

    /// AW4: an apple of a guest room, carried to the lobby and put down,
    /// stays in the lobby when the lobby is built again, and its own room
    /// does not make a second one: the lobby resolves the apple's record from
    /// the origin the ledger noted (`hotel/guest/1`), a room no catalog lists.
    #[test]
    fn an_apple_carried_from_a_guest_room_to_the_lobby_stays_there_and_is_one_apple() {
        let mut sim = fixed_60hz_room_sim(super::LOBBY);
        settle(&mut sim, 10);
        assert_eq!(through(&mut sim, "math_hotel_lobby_east"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "guest_door_0"), "hotel/guest/1");
        let apple = {
            let mut query = sim.world_mut().query::<(Entity, &SimId, &ambition_platformer2d::held_items::ItemCustody)>();
            query.iter(sim.world())
                .find(|(_, id, custody)| custody.in_world() && id.as_str().contains("guest%2F1#") && id.as_str().ends_with("_apple"))
                .map(|(entity, id, _)| (entity, id.clone()))
                .unwrap_or_else(|| {
                    let mut ids = sim.world_mut().query::<(&SimId, Option<&ambition_platformer2d::held_items::ItemCustody>)>();
                    let ids: Vec<_> = ids.iter(sim.world()).map(|(id, custody)| format!("{} {:?}", id.as_str(), custody)).collect();
                    panic!("room 1 has no apple of its own: {ids:#?}")
                })
        };
        let (item, authored) = apple;
        let (x, y) = pos(&sim, item);
        sim.teleport_player((x, y));
        sim.step(AgentAction { attack: true, ..base() });
        sim.step(base());
        assert!(matches!(custody(&sim, item), Some(ambition_platformer2d::held_items::ItemCustody::Held { .. })), "picked up");
        assert_eq!(through(&mut sim, "guest_room_door"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "corridor_west"), super::LOBBY);
        sim.teleport_player((600.0, 400.0));
        settle(&mut sim, 30);
        sim.step_frame(ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD), ..ControlFrame::default() });
        settle(&mut sim, 60);
        assert!(custody(&sim, item).is_some_and(|custody| custody.in_world()), "put down in the lobby");
        let dropped = pos(&sim, item);
        // Re-enter the lobby from Hotel Square.
        assert_eq!(through(&mut sim, "math_hotel_lobby_door"), "math_hotel_square");
        assert_eq!(occurrences(&mut sim, &authored), Vec::<Entity>::new(), "the apple left with the lobby");
        assert_eq!(through(&mut sim, "math_hotel_lobby_street"), super::LOBBY);
        let back = occurrences(&mut sim, &authored);
        assert_eq!(back.len(), 1, "the lobby builds the apple again, once");
        let again = pos(&sim, back[0]);
        assert!((again.0 - dropped.0).abs() < 2.0 && (again.1 - dropped.1).abs() < 8.0, "where it was put down: {again:?} vs {dropped:?}");
        // Its own room does not make a second one.
        assert_eq!(through(&mut sim, "math_hotel_lobby_east"), "hotel/floor/0");
        assert_eq!(through(&mut sim, "guest_door_0"), "hotel/guest/1");
        assert_eq!(occurrences(&mut sim, &authored), Vec::<Entity>::new(), "room 1 did not make a second apple");
    }

    fn thousand_digit_room(lead: char) -> (String, String) {
        let digits: String = std::iter::once(lead).chain(std::iter::repeat_n('7', 999)).collect();
        let room = ambition_content::hotel::number::RoomNumber::parse(&digits).expect("a room number");
        (ambition_content::hotel::source::guest_address(&room), digits)
    }

    /// AW5: a save whose checkpoint is a room of a thousand digits, written
    /// to text and read back, resumes in that room in a new process: the room
    /// is resolved cold from its address at startup, as the first room built.
    #[test]
    fn a_save_resumes_in_a_room_of_a_thousand_digits_in_a_new_process() {
        use ambition_platformer2d::persistence::save_data::PersistedCheckpoint;
        let (address, _) = thousand_digit_room('2');
        let mut data = ambition_platformer2d::session::AmbitionGameSaveData::default();
        data.set_checkpoint(PersistedCheckpoint::new(&address, 160, 330));
        let text = ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()).expect("the save writes");
        let data: ambition_platformer2d::session::AmbitionGameSaveData = ron::from_str(&text).expect("the save reads");
        assert_eq!(data.checkpoint().expect("a checkpoint").room_id, address, "no digit is lost on disk");
        let mut sim = Platformer2dSimHarness::new_with_options(
            crate::common::fixed_60hz_room_options(super::LOBBY).with_save(data),
        )
        .expect("the session boots");
        for _ in 0..900 {
            if sim.step(base()).active_room == address {
                break;
            }
        }
        assert_eq!(sim.observation().active_room, address, "the session resumes at the checkpoint");
        assert_eq!(through(&mut sim, "guest_room_door").len(), "hotel/floor/".len() + 999, "out to its own floor");
    }

    /// AW5: a restore to a checkpoint in a room of a thousand digits, taken
    /// while the player is elsewhere, rebuilds that room.
    #[test]
    fn a_restore_returns_to_a_checkpoint_in_a_room_of_a_thousand_digits() {
        use ambition_platformer2d::persistence::{save::AmbitionGameSave, save_data::PersistedCheckpoint};
        let (address, _) = thousand_digit_room('5');
        let mut sim = fixed_60hz_room_sim(super::LOBBY);
        settle(&mut sim, 10);
        sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_checkpoint(PersistedCheckpoint::new(&address, 160, 330));
        sim.world_mut().write_message(ambition_platformer2d::platformer::lifecycle::ResetToCheckpoint);
        for _ in 0..900 {
            if sim.step(base()).active_room == address {
                break;
            }
        }
        assert_eq!(sim.observation().active_room, address);
    }
}

/// AW5: ten thousand distinct addresses resolve, each a pure function of its
/// address (two orders give the same rooms), and the world holds nothing per
/// address afterwards.
#[test]
fn ten_thousand_addresses_resolve_and_the_world_keeps_none_of_them() {
    let world_of = || {
        ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::world::rooms::RoomSet>(
            a_session_in(LOBBY).world(),
        )
        .expect("a room set")
        .clone()
    };
    // Two worlds built apart, as two peers or a restore build theirs.
    let (first, second) = (world_of(), world_of());
    let alive = (first.resolved_alive(), second.resolved_alive());
    let address = |n: u64| match n % 3 {
        0 => format!("hotel/floor/{}", n * 7919),
        1 => format!("hotel/guest/{}", n * 104_729 + 1),
        _ => format!("hotel/courtyard/{n}"),
    };
    // The complete definition: every field of the spec and the exits.
    let digest = |world: &ambition_platformer2d::world::rooms::RoomSet, n: u64| {
        world.resolve(&address(n)).expect("resolves").canonical_digest()
    };
    let forward: Vec<u64> = (0..10_000).map(|n| digest(&first, n)).collect();
    let backward: Vec<u64> = (0..10_000).rev().map(|n| digest(&second, n)).collect();
    assert!(
        forward.iter().eq(backward.iter().rev()),
        "a room is the same in two worlds and does not depend on the order it was resolved in"
    );
    let distinct: std::collections::BTreeSet<_> = forward.iter().collect();
    assert_eq!(distinct.len(), forward.len(), "ten thousand addresses are ten thousand rooms");
    assert_eq!(
        (first.resolved_alive(), second.resolved_alive()),
        alive,
        "no resolved room outlives its caller: the set keeps none of them"
    );
}

/// AW5: a long walk through rooms that changes nothing leaves nothing
/// behind: forty distinct addresses entered by the ordinary crossing add no
/// save flag and no ledger row, keep one live room, and keep the resident
/// load plans and resolved-room state where they were after the first few.
#[test]
fn a_long_walk_through_unchanged_rooms_leaves_nothing_behind() {
    let mut app = a_session_in(LOBBY);
    let body = primary_body(&mut app);
    let measure = |app: &mut bevy::prelude::App| {
        let save = app.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().clone();
        let ledger = app.world().resource::<ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences>().rows().count();
        let roots = app
            .world_mut()
            .query_filtered::<(), bevy::prelude::With<ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot>>()
            .iter(app.world())
            .count();
        let plans = app.world().get_resource::<ambition_platformer2d::load::LoadCoordinator>().map_or(0, |loads| loads.len());
        // Every resolved definition still alive: in live roots, rollback
        // frames, prepared plans and pending loads.
        let definitions = ambition_platformer2d::platformer::lifecycle::session_world_component::<
            ambition_platformer2d::world::rooms::RoomSet,
        >(app.world())
        .expect("a room set")
        .resolved_alive();
        (save.flags().len(), ledger, roots, plans, definitions)
    };
    let addresses: Vec<String> = (0..40u64)
        .map(|n| if n % 2 == 0 { format!("hotel/floor/{}", 1_000 + n * 37) } else { format!("hotel/guest/{}", 90_000 + n * 101) })
        .collect();
    for address in &addresses[..4] {
        cross(&mut app, body, PlayerSlot(0), address);
    }
    let warm = measure(&mut app);
    for address in &addresses[4..] {
        cross(&mut app, body, PlayerSlot(0), address);
        assert_eq!(live_room(&mut app), *address);
    }
    let after = measure(&mut app);
    eprintln!("[aw5] save flags, ledger rows, live roots, load plans, resolved definitions alive: warm {warm:?} after {after:?}");
    assert_eq!(after, warm, "thirty-six more rooms that changed nothing left something behind");
    assert_eq!(after.2, 1, "one live room");
}

/// The express keypad in the visible host, by a gamepad's d-pad and South
/// button through the real gamepad event path. (A finger's road is Bevy
/// picking, which needs a render target: `capture_scene --hotel-express x
/// --press touch:...` drives it.)
mod input_roads {
    use ambition_content::hotel::express::HotelExpress;
    use bevy::input::gamepad::{RawGamepadButtonChangedEvent, RawGamepadEvent};
    use bevy::prelude::*;

    fn visible_app_in_the_lift() -> App {
        let mut app = ambition_app::app::build_visible_app_with(
            ambition_app::app::VisibleRenderMode::NoWindow,
            true,
            |app: &mut App| {
                app.insert_resource(ambition_app::app::StartRoomOverride(super::LIFT.to_string()));
            },
        );
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 60.0)));
        app.finish();
        app.update();
        app.world_mut().write_message(ambition_platformer2d::game_shell::ShellCommand::ReplaceWith {
            route: ambition_platformer2d::game_shell::ShellRouteId::new("ambition_gameplay"),
            request: None,
        });
        crate::common::step_until_route_is_active_and_settled(&mut app, "ambition_gameplay");
        app
    }

    fn room(app: &mut App) -> String {
        crate::common::world::live_room(app)
    }

    /// Walk to the panel and press Interact, as a player does.
    fn open(app: &mut App) {
        super::lift::press_the_panel(app);
        for _ in 0..4 {
            app.update();
        }
        let world = app.world_mut();
        assert!(
            world.query::<&Name>().iter(world).any(|name| name.as_str() == "Hotel Express Panel"),
            "the keypad panel is drawn"
        );
    }

    fn digits(app: &App) -> String {
        app.world().resource::<HotelExpress>().open.as_ref().map(|open| open.keypad.digits.clone()).unwrap_or_default()
    }

    fn pad_tap(app: &mut App, pad: Entity, button: GamepadButton) {
        app.world_mut().write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(pad, button, 1.0)));
        app.update();
        app.world_mut().write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(pad, button, 0.0)));
        for _ in 0..3 {
            app.update();
        }
    }

    /// A gamepad works the lift's panel: the d-pad moves the lit key, South
    /// presses it. The lift goes to floor 42 and the panel closes when its
    /// doors open; the player is still in the cabin.
    #[test]
    fn a_gamepad_works_the_lift_panel() {
        let mut app = visible_app_in_the_lift();
        assert_eq!(room(&mut app), super::LIFT);
        // A gamepad: the d-pad moves the lit key, South presses it.
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        app.update();
        open(&mut app);
        // The cursor starts on 1: down to 4, press; up and right to 2,
        // press; down three and right to GO.
        pad_tap(&mut app, pad, GamepadButton::DPadDown);
        pad_tap(&mut app, pad, GamepadButton::South);
        pad_tap(&mut app, pad, GamepadButton::DPadUp);
        pad_tap(&mut app, pad, GamepadButton::DPadRight);
        pad_tap(&mut app, pad, GamepadButton::South);
        assert_eq!(digits(&app), "42", "the gamepad entered 42");
        for button in [GamepadButton::DPadDown, GamepadButton::DPadDown, GamepadButton::DPadDown, GamepadButton::DPadRight] {
            pad_tap(&mut app, pad, button);
        }
        pad_tap(&mut app, pad, GamepadButton::South);
        for _ in 0..600 {
            if app.world().resource::<HotelExpress>().open.is_none() {
                break;
            }
            app.update();
        }
        assert!(app.world().resource::<HotelExpress>().open.is_none(), "the panel closes when the doors open");
        let lift = app.world().resource::<ambition_content::hotel::lift::HotelLift>().clone();
        assert_eq!((lift.stop.digits().as_str(), lift.doors_open()), ("42", true));
        assert_eq!(room(&mut app), super::LIFT, "the lift does not move the player out of the cabin");
    }
}

/// The lift under rollback and in the save.
mod lift_state {
    use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
    use ambition_content::hotel::lift::{HotelLift, HotelLiftSection, LiftPhase, LiftRequested};
    use ambition_content::hotel::number::FloorIndex;
    use ambition_platformer2d::engine_core as ae;
    use ambition_platformer2d::platformer::lifecycle::LiveBodyId;

    const LIFT: &str = "math_hotel_lift";

    fn lift(sim: &Platformer2dSimHarness) -> HotelLift {
        sim.world().resource::<HotelLift>().clone()
    }

    /// The primary body, placed at the panel at rest.
    fn stand_at_the_panel(sim: &mut Platformer2dSimHarness) -> LiveBodyId {
        use ambition_platformer2d::engine_core::AabbExt as _;
        let panel = {
            let definition = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).unwrap().clone();
            definition
                .spec()
                .placements
                .iter()
                .find(|record| record.id.as_str().contains("hotel_lift_panel") || record.name == "the lift panel")
                .expect("the cabin has its panel")
                .aabb
                .center()
        };
        let body = crate::neighbor_prefetch_prepares_rooms::alice(sim.app_mut());
        let world = sim.world_mut();
        let mut state = bevy::ecs::system::SystemState::<
            bevy::prelude::Query<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel)>,
        >::new(world);
        let mut bodies = state.get_mut(world).expect("the body query is valid");
        let (mut clusters, mut model) = bodies.get_mut(body).expect("the primary body has a motion model");
        let mut clusters = clusters.as_clusters_mut();
        ae::movement::transit_body(&mut model, &mut clusters, panel, ae::movement::TransitVelocity::Zero);
        state.apply(world);
        LiveBodyId::of_entity(sim.world(), body).expect("the body has an ID")
    }

    /// A journey in a sync-test session, which rewinds and replays every
    /// frame: each phase (doors closing, moving, arriving, opening) is
    /// replayed and agrees with itself. While the cabin moves, the save
    /// keeps the floor it goes to; when it stops, it is there.
    #[test]
    fn a_journey_replays_in_every_phase_and_the_save_keeps_where_it_goes() {
        let mut sim = Platformer2dSimHarness::new_with_options(
            crate::common::fixed_60hz_room_options(LIFT).with_sync_test_rollback_settings(4, 10),
        )
        .expect("a sync-test session in the cabin");
        let body = stand_at_the_panel(&mut sim);
        for frame in 0..40 {
            sim.step(AgentAction { interact: frame % 4 == 0, ..AgentAction::default() });
            if lift(&sim).holder.is_some() {
                break;
            }
        }
        assert_eq!(lift(&sim).holder.as_ref(), Some(&body), "Interact at the panel takes it");
        let to = FloorIndex::from_u64(7).unwrap();
        ambition_platformer2d::platformer::host_intents::write_host_intent(
            sim.world_mut(),
            LiftRequested { body: body.clone(), to: to.clone(), sought: None, ticket: 1 },
        );
        let mut phases = Vec::new();
        let mut saved_while_moving = None;
        for _ in 0..600 {
            sim.step(AgentAction::default());
            sim.rollback_health().unwrap_or_else(|why| panic!("the journey replays the same in {phases:?}: {why}"));
            let now = lift(&sim);
            if let Some(journey) = &now.journey {
                if phases.last() != Some(&journey.phase) {
                    phases.push(journey.phase);
                }
                if journey.phase == LiftPhase::Moving && saved_while_moving.is_none() {
                    let save = sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
                    saved_while_moving = save.data().section::<HotelLiftSection>().value();
                }
            } else if !phases.is_empty() {
                break;
            }
        }
        assert_eq!(phases, [LiftPhase::Closing, LiftPhase::Moving, LiftPhase::Arriving, LiftPhase::Opening]);
        assert_eq!(saved_while_moving.as_deref(), Some("7"), "a save taken under way keeps where the cabin goes");
        assert_eq!((lift(&sim).stop, lift(&sim).journey), (to, None));
        assert_eq!(lift(&sim).holder, None, "the end of the journey frees the panel");
    }

    /// A save taken while the cabin moves to a floor of a thousand digits,
    /// written to text and read back, starts a session with the cabin at that
    /// floor (the journey under way is kept as its end), its doors open and
    /// leading to that floor's landing. The section is the lift's own,
    /// written by its declared mirror.
    #[test]
    fn a_save_taken_under_way_to_a_distant_floor_finds_the_lift_there() {
        use ambition_platformer2d::persistence::save_data::PersistedCheckpoint;
        let digits: String = std::iter::once('3').chain(std::iter::repeat_n('1', 999)).collect();
        let floor = FloorIndex::parse(&digits).expect("a floor in budget");
        let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(LIFT))
            .expect("a session in the cabin");
        let body = stand_at_the_panel(&mut sim);
        for frame in 0..40 {
            sim.step(AgentAction { interact: frame % 4 == 0, ..AgentAction::default() });
            if lift(&sim).holder.is_some() {
                break;
            }
        }
        ambition_platformer2d::platformer::host_intents::write_host_intent(
            sim.world_mut(),
            LiftRequested { body, to: floor.clone(), sought: None, ticket: 1 },
        );
        for _ in 0..200 {
            sim.step(AgentAction::default());
            if lift(&sim).journey.as_ref().is_some_and(|journey| journey.phase == LiftPhase::Moving) {
                break;
            }
        }
        assert!(lift(&sim).journey.as_ref().is_some_and(|journey| journey.phase == LiftPhase::Moving), "the cabin moves");
        let mut data = sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().clone();
        assert_eq!(data.section::<HotelLiftSection>().value().as_deref(), Some(digits.as_str()), "the mirror keeps where it goes");
        data.set_checkpoint(PersistedCheckpoint::new(LIFT, 160, 330));
        let text = ron::ser::to_string_pretty(&data, ron::ser::PrettyConfig::default()).expect("the save writes");
        let data: ambition_platformer2d::session::AmbitionGameSaveData = ron::from_str(&text).expect("the save reads");
        drop(sim);
        let mut sim = Platformer2dSimHarness::new_with_options(
            crate::common::fixed_60hz_room_options(super::LOBBY).with_save(data),
        )
        .expect("the session boots");
        for _ in 0..900 {
            if sim.step(AgentAction::default()).active_room == LIFT {
                break;
            }
        }
        for _ in 0..30 {
            sim.step(AgentAction::default());
        }
        assert_eq!(sim.observation().active_room, LIFT);
        assert_eq!((lift(&sim).stop, lift(&sim).journey, lift(&sim).holder), (floor.clone(), None, None), "the cabin is where it went");
        let routes = sim.world().resource::<ambition_platformer2d::world::rooms::ZoneRoutes>();
        let (landing, zone) = ambition_content::hotel::source::landing(&floor);
        assert_eq!(
            routes.route(LIFT, "math_hotel_lift_door"),
            Some(&ambition_platformer2d::world::rooms::ZoneRoute::To { room: landing, zone }),
            "the doors lead to that floor's landing"
        );
    }
}

#[cfg(feature = "rl_sim")]
#[test]
fn the_packing_flies_apart_once_even_under_rewinds() {
    use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
    use ambition_platformer2d::{
        breakables::BreakableFeature, platformer::markers::PrimaryPlayerOnly,
    };
    use bevy::prelude::Entity;

    let run = |rewind| {
        let mut options = crate::common::sandbox_options()
            .with_timestep(ambition_app::rl_sim::TimestepMode::fixed_60hz())
            .with_required_start_room("math_hotel_spectral_landing");
        if rewind {
            options = options.with_sync_test_rollback_settings(4, 10);
        }
        let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
        let world = sim.world_mut();
        let center = world.query::<(&BreakableFeature, &ae::CenteredAabb)>().iter(world)
            .find(|(prop, _)| prop.appearance().is_some_and(|art| art.look == "math_luggage_bidwell17_open"))
            .expect("the landing has a case").1.center;
        let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
        let mut body = world.get_mut::<ae::BodyKinematics>(player).unwrap();
        body.pos = center - ae::Vec2::new(80.0, -16.0);
        body.facing = 1.0;
        let mut path = Vec::new();
        for tick in 0..155 {
            sim.try_step(AgentAction { attack: tick == 10, ..crate::common::base() }).unwrap();
            let world = sim.world_mut();
            let mut pieces = world.query::<(&BreakableFeature, &ae::BodyKinematics)>().iter(world)
                .filter_map(|(prop, body)| {
                    let art = prop.appearance()?;
                    art.look.starts_with("math_packed_cube_").then(||
                        (prop.creation_key.clone(), body.pos, art.turn))
                }).collect::<Vec<_>>();
            if pieces.is_empty() && path.is_empty() { continue; }
            pieces.sort_by(|a,b| a.0.cmp(&b.0));
            assert_eq!(pieces.len(), 17, "tick {tick}, rewind {rewind}");
            path.push(pieces);
        }
        assert!(!path.is_empty(), "no cubes after the blow");
        assert_ne!(path.first(), path.last());
        path
    };
    assert_eq!(run(false), run(true));
}
