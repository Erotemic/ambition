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

mod carried {
    use ambition_app::{AgentAction, Platformer2dSimHarness};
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
}
