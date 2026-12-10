//! Hylbert's Hotel in the shipped game: rooms resolved from their address
//! (`ambition_content::hotel`), entered and left through the ordinary
//! crossing, publication and arrival of every other room.

use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core as ae;

use crate::common::world::{a_session_in, go, live_room, settle};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};

const LOBBY: &str = "math_hotel_lobby";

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

/// Walk east from the lobby through sections 0 and 1, into a room on each
/// side of their boundary, and back: each door leads to its own room, and
/// the way back comes out of the same door of the same section.
#[test]
fn the_corridor_goes_on_section_by_section_and_each_door_is_its_room() {
    let mut app = a_session_in(LOBBY);
    go(&mut app, "hotel/corridor/0", Some("math_hotel_lobby_east"));
    // Room 6 is the last door of section 0 and room 7 the first of section 1.
    go(&mut app, "hotel/guest/6", Some("guest_door_5"));
    go(&mut app, "hotel/corridor/0", Some("guest_room_door"));
    came_out_of(&mut app, "guest_door_5");
    go(&mut app, "hotel/corridor/1", Some("corridor_east"));
    go(&mut app, "hotel/guest/7", Some("guest_door_0"));
    go(&mut app, "hotel/corridor/1", Some("guest_room_door"));
    came_out_of(&mut app, "guest_door_0");
    go(&mut app, "hotel/corridor/2", Some("corridor_east"));
    go(&mut app, "hotel/corridor/1", Some("corridor_west"));
    go(&mut app, "hotel/corridor/0", Some("corridor_west"));
    go(&mut app, LOBBY, Some("corridor_west"));
}

/// A room of a thousand digits is entered by the ordinary crossing, cold,
/// and left by its door into its own section, whose service lift goes down
/// to the lobby: nobody walks back past every number before it.
#[test]
fn a_room_of_a_thousand_digits_is_a_room_with_a_way_home() {
    let digits: String = std::iter::once('3').chain(std::iter::repeat_n('1', 999)).collect();
    let room = ambition_content::hotel::number::RoomNumber::parse(&digits).expect("a room number");
    let address = ambition_content::hotel::source::guest_address(&room);
    let section = ambition_content::hotel::source::corridor_address(&room.section());
    let door = format!("guest_door_{}", room.door());
    let mut app = a_session_in(LOBBY);
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot(0), &address);
    settle(&mut app);
    assert_eq!(live_room(&mut app), address);
    go(&mut app, &section, Some("guest_room_door"));
    came_out_of(&mut app, &door);
    go(&mut app, LOBBY, Some("service_lift"));
}

/// Express travel, as Hylbert's keypad sends it.
mod express {
    use ambition_content::hotel::express::{ExpressKey, ExpressPresses, HotelExpress};
    use ambition_content::hotel::number::RoomNumber;
    use ambition_content::hotel::source::{corridor_address, guest_address, HylbertHotel};

    use super::*;

    /// Open the keypad for the primary seat, as `<<hotel_express>>` does:
    /// once the body has finished coming through a door (travel does not
    /// take a body that is in a passage, and nobody talks to Hylbert then).
    fn open_the_keypad(app: &mut bevy::prelude::App) {
        use ambition_platformer2d::session::rooms::passage::ZonePassage;
        for _ in 0..240 {
            let body = primary_body(app);
            if app.world().get::<ZonePassage>(body).is_none() {
                break;
            }
            app.update();
        }
        app.world_mut().resource_mut::<HotelExpress>().open(0);
        app.update();
    }

    /// Press keys as a finger does on the panel.
    fn press(app: &mut bevy::prelude::App, keys: impl IntoIterator<Item = ExpressKey>) {
        app.world_mut().resource_mut::<ExpressPresses>().keys.extend(keys);
        app.update();
    }

    fn digits_of(number: &str) -> Vec<ExpressKey> {
        number.bytes().map(|digit| ExpressKey::Digit(digit - b'0')).collect()
    }

    /// Type a number on the keyboard's digit keys.
    fn type_on_the_keyboard(app: &mut bevy::prelude::App, number: &str) {
        use bevy::input::keyboard::{Key, KeyboardInput};
        use bevy::input::ButtonState;
        use bevy::prelude::KeyCode;
        const KEYS: [KeyCode; 10] = [
            KeyCode::Digit0, KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4,
            KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9,
        ];
        for digit in number.bytes() {
            app.world_mut().write_message(KeyboardInput {
                key_code: KEYS[usize::from(digit - b'0')],
                logical_key: Key::Character(char::from(digit).to_string().into()),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: bevy::prelude::Entity::PLACEHOLDER,
            });
        }
        app.update();
    }

    /// Send the lift to `room` and arrive at its door in its section.
    fn express_to(app: &mut bevy::prelude::App, room: &RoomNumber) {
        open_the_keypad(app);
        press(app, digits_of(&room.digits()).into_iter().chain([ExpressKey::Go]));
        assert!(app.world().resource::<HotelExpress>().open.is_none(), "GO closes the keypad");
        settle(app);
        assert_eq!(live_room(app), corridor_address(&room.section()));
        came_out_of(app, &format!("guest_door_{}", room.door()));
    }

    /// Numbers of 10, 100, 500 and 1,000 digits each send the lift to their
    /// own section, at their own door; the 10- and 1,000-digit rooms are
    /// entered, left by their door, and the service lift goes home. No
    /// section between is resolved: the lobby's neighbour is section 0.
    #[test]
    fn the_keypad_sends_the_lift_to_rooms_of_every_size() {
        let mut app = a_session_in(LOBBY);
        for (length, enter) in [(10, true), (100, false), (500, false), (1000, true)] {
            let digits: String = (0..length).map(|i| char::from(b'1' + ((i * 7) % 9) as u8)).collect();
            let room = RoomNumber::parse(&digits).expect("a room number");
            express_to(&mut app, &room);
            let door = format!("guest_door_{}", room.door());
            if enter {
                go(&mut app, &guest_address(&room), Some(&door));
                go(&mut app, &corridor_address(&room.section()), Some("guest_room_door"));
                came_out_of(&mut app, &door);
            }
            go(&mut app, LOBBY, Some("service_lift"));
        }
    }

    /// The keyboard's digits are typed, Enter-by-cursor is GO, and an empty
    /// GO is refused with words and does not travel.
    #[test]
    fn the_keyboard_types_and_an_empty_number_is_refused() {
        let mut app = a_session_in(LOBBY);
        open_the_keypad(&mut app);
        press(&mut app, [ExpressKey::Go]);
        let keypad = app.world().resource::<HotelExpress>().open.clone().expect("a refusal keeps it open").keypad;
        assert!(keypad.refused);
        assert_eq!(keypad.message.as_deref(), Some("Enter a room number."));
        type_on_the_keyboard(&mut app, "1729");
        let keypad = app.world().resource::<HotelExpress>().open.clone().expect("open").keypad;
        assert_eq!(keypad.digits, "1729");
        assert_eq!(keypad.key_under_cursor(), ExpressKey::Go, "typed digits put the cursor on GO");
        press(&mut app, [ExpressKey::Go]);
        settle(&mut app);
        assert_eq!(live_room(&mut app), "hotel/corridor/288");
        came_out_of(&mut app, "guest_door_0");
    }

    /// Girdle's apartment is reached by its full number, on a run that has
    /// not done Hylbert's favour, and its courtyard leads on to the next.
    #[test]
    fn girdles_number_reaches_the_apartment_and_its_courtyard() {
        let mut app = a_session_in(LOBBY);
        let girdle = HylbertHotel::girdle_room();
        express_to(&mut app, &girdle);
        go(&mut app, &guest_address(&girdle), Some(&format!("guest_door_{}", girdle.door())));
        go(&mut app, "hotel/courtyard/0", Some("courtyard_door"));
        go(&mut app, "hotel/courtyard/1", Some("courtyard_east"));
        go(&mut app, "hotel/courtyard/0", Some("courtyard_west"));
        go(&mut app, &guest_address(&girdle), Some("courtyard_door"));
    }
}

mod carried {
    use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
    use ambition_platformer2d::engine_core::{AabbExt as _, ControlFrame};
    use ambition_platformer2d::platformer::sim_id::SimId;
    use bevy::prelude::Entity;

    use crate::common::{base, fixed_60hz_room_sim};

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

    /// AW4: an apple of a guest room, carried to the lobby and put down,
    /// stays in the lobby when the lobby is built again, and its own room
    /// does not make a second one: the lobby resolves the apple's record from
    /// the origin the ledger noted (`hotel/guest/1`), a room no catalog lists.
    #[test]
    fn an_apple_carried_from_a_guest_room_to_the_lobby_stays_there_and_is_one_apple() {
        let mut sim = fixed_60hz_room_sim(super::LOBBY);
        settle(&mut sim, 10);
        assert_eq!(through(&mut sim, "math_hotel_lobby_east"), "hotel/corridor/0");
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
        assert_eq!(through(&mut sim, "guest_room_door"), "hotel/corridor/0");
        assert_eq!(through(&mut sim, "corridor_west"), super::LOBBY);
        sim.teleport_player((600.0, 400.0));
        settle(&mut sim, 30);
        sim.step_frame(ControlFrame { attack_pressed: true, shield_held: true, ..ControlFrame::default() });
        settle(&mut sim, 60);
        assert!(custody(&sim, item).is_some_and(|custody| custody.in_world()), "put down in the lobby");
        let dropped = pos(&sim, item);
        // Out to the street and back: the lobby is built again.
        assert_eq!(through(&mut sim, "math_hotel_lobby_door"), "math_town_street");
        assert_eq!(occurrences(&mut sim, &authored), Vec::<Entity>::new(), "the apple left with the lobby");
        assert_eq!(through(&mut sim, "math_hotel_lobby_street"), super::LOBBY);
        let back = occurrences(&mut sim, &authored);
        assert_eq!(back.len(), 1, "the lobby builds the apple again, once");
        let again = pos(&sim, back[0]);
        assert!((again.0 - dropped.0).abs() < 2.0 && (again.1 - dropped.1).abs() < 8.0, "where it was put down: {again:?} vs {dropped:?}");
        // Its own room does not make a second one.
        assert_eq!(through(&mut sim, "math_hotel_lobby_east"), "hotel/corridor/0");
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
        assert_eq!(through(&mut sim, "guest_room_door").len(), "hotel/corridor/".len() + 999, "out to its own section");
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
    let world = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(a_session_in(LOBBY).world())
    .expect("a room set")
    .clone();
    let before = format!("{world:?}").len();
    let address = |n: u64| match n % 3 {
        0 => format!("hotel/corridor/{}", n * 7919),
        1 => format!("hotel/guest/{}", n * 104_729 + 1),
        _ => format!("hotel/courtyard/{n}"),
    };
    let fingerprint = |n: u64| {
        let room = world.resolve(&address(n)).expect("resolves");
        (room.id().to_string(), room.spec().metadata.title.clone(), room.spec().placements.len(), room.exits().to_vec())
    };
    let forward: Vec<_> = (0..10_000).map(fingerprint).collect();
    let backward: Vec<_> = (0..10_000).rev().map(fingerprint).collect();
    assert!(forward.iter().eq(backward.iter().rev()), "a room does not depend on the order it was resolved in");
    assert_eq!(format!("{world:?}").len(), before, "the set stores nothing per address resolved");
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
        (save.flags().len(), ledger, roots, plans)
    };
    let addresses: Vec<String> = (0..40u64)
        .map(|n| if n % 2 == 0 { format!("hotel/corridor/{}", 1_000 + n * 37) } else { format!("hotel/guest/{}", 90_000 + n * 101) })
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
    eprintln!("[aw5] save flags, ledger rows, live roots, load plans: warm {warm:?} after {after:?}");
    assert_eq!(after, warm, "thirty-six more rooms that changed nothing left something behind");
    assert_eq!(after.2, 1, "one live room");
}
