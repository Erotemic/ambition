//! Unit tests for map state: zoom clamping and the short-room-label helper.

use super::*;
use super::{MapMenuState, MAP_ZOOM_MAX, MAP_ZOOM_MIN};

#[test]
fn map_zoom_in_clamps_to_max() {
    let mut map = MapMenuState::default();
    for _ in 0..20 {
        map.zoom_in();
    }
    assert!(map.zoom <= MAP_ZOOM_MAX + 1e-4);
    assert!(map.zoom > 1.0);
}

#[test]
fn map_zoom_out_clamps_to_min() {
    let mut map = MapMenuState::default();
    for _ in 0..20 {
        map.zoom_out();
    }
    assert!(map.zoom >= MAP_ZOOM_MIN - 1e-4);
    assert!(map.zoom < 1.0);
}

#[test]
fn map_zoom_reset_returns_to_one() {
    let mut map = MapMenuState::default();
    map.zoom_in();
    map.zoom_in();
    map.zoom_reset();
    assert_eq!(map.zoom, 1.0);
}

#[test]
fn map_zoom_step_is_round_trip_friendly() {
    let mut map = MapMenuState::default();
    let initial = map.zoom;
    map.zoom_in();
    let zoomed = map.zoom;
    map.zoom_out();
    assert!(
        (map.zoom - initial).abs() < 1e-3,
        "zoom_in then zoom_out should return near 1.0 (got {} from {})",
        map.zoom,
        zoomed
    );
}

#[test]
fn short_room_label_initializes_underscore_id() {
    assert_eq!(short_room_label("central_hub_complex"), "CHC");
    assert_eq!(short_room_label("water_world"), "WW");
    assert_eq!(short_room_label("goblin_encounter"), "GE");
}

#[test]
fn short_room_label_uppercase_truncates_single_word() {
    assert_eq!(short_room_label("alpha"), "ALPHA");
    assert_eq!(short_room_label("verylongname"), "VERYLONG");
}

/// The map menu installer registers its systems. No app-level map-menu test
/// exists, so without this the map could stop running and the suite would
/// stay green. It checks the schedule, not behavior; other tests cover what
/// the systems do.
#[test]
fn installing_the_map_menu_adds_the_systems_it_owns() {
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_plugins(super::MapStatePlugin);
    // The install is a separate call from the plugin (the plugin declares
    // vocabulary only), so test the installer.
    super::install_map_menu_systems(&mut app);
    // The schedule builds its graph on first run; an uninitialized schedule
    // reports nothing.
    let mut update = app
        .world_mut()
        .resource_mut::<bevy::ecs::schedule::Schedules>()
        .remove(Update)
        .expect("the plugin added systems to Update");
    update
        .initialize(app.world_mut())
        .expect("the Update schedule initializes");
    // Counted, not named: Bevy strips system names without its `debug`
    // feature, so a name check would pass vacuously. With `ldtk`,
    // `populate_map_rooms` joins Update, run when the session's project arrives.
    let owned = 4 + usize::from(cfg!(feature = "ldtk"));
    let installed = update.systems().expect("initialized").count();
    assert_eq!(
        installed, owned,
        "`install_map_menu_systems` added {installed} Update system(s); it owns \
         `handle_map_menu_hotkeys`, `map_menu_pointer_dismiss`, \
         `paint_map_frame` and `sync_map_menu`, and with `ldtk` `populate_map_rooms`. ⇒ If this DROPPED, the map menu is dead in every \
         composition and nothing else in the tree says so (there is no app-level \
         map-menu test). If it GREW, raise this number deliberately and say what \
         joined them.\n\n\
         ⭐ It went 2 → 3 on 2026-09-06 when `sync_map_menu` was carved out of the \
         shell, and this assertion is what made that a decision instead of a drift."
    );
}

/// The installed systems are session-gated, so a host with no session world
/// does not crash without input.
///
/// `install_map_menu_systems` puts its Update systems behind
/// `.run_if(session_world_exists)`. The parameter failure comes on the first
/// update where a session world exists without the input resources. A quiet
/// session-less host is not evidence that the composition is correct.
#[test]
fn the_installed_map_systems_are_session_gated() {
    use bevy::prelude::*;

    let mut app = App::new();
    // `InputPlugin` supplies `ButtonInput<KeyCode>` but not
    // `MenuControlFrame`, so the hotkey system would fail if it ran. No
    // session world exists, so it does not run; completing the update is the
    // assertion.
    app.add_plugins((MinimalPlugins, bevy::input::InputPlugin));
    app.add_plugins(super::MapStatePlugin);
    super::install_map_menu_systems(&mut app);
    app.update();

    // The systems must be present, or this passes on an empty schedule.
    let mut update = app
        .world_mut()
        .resource_mut::<bevy::ecs::schedule::Schedules>()
        .remove(Update)
        .expect("the installer added systems to Update");
    update
        .initialize(app.world_mut())
        .expect("the Update schedule initializes");
    assert_eq!(
        update.systems_len(),
        4 + usize::from(cfg!(feature = "ldtk")),
        "the installer's Update systems are missing, so 'they did not run' proves \
         nothing about the session gate"
    );
}

/// The simulation installer registers both map-truth systems.
///
/// Removing `install_map_simulation_systems` from the composition leaves the
/// app suite green, although `track_room_visits` persists visits through
/// `ResMut<AmbitionGameSave>`. The suite does not check map-visit persistence,
/// so this test checks the install.
///
/// Counted, not named (Bevy strips names without `debug`). Two, not three:
/// Bevy inserts `apply_deferred` between chained members only where the
/// earlier system leaves deferred work, and neither takes `Commands`. Do not
/// derive the count from the chain shape; run it.
#[test]
fn the_map_simulation_installer_registers_both_systems() {
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_plugins(super::MapStatePlugin);
    super::install_map_simulation_systems(&mut app, Update);

    let mut update = app
        .world_mut()
        .resource_mut::<bevy::ecs::schedule::Schedules>()
        .remove(Update)
        .expect("the installer added systems to Update");
    update
        .initialize(app.world_mut())
        .expect("the Update schedule initializes");
    assert_eq!(
        update.systems_len(),
        2,
        "the map simulation half lost a system: track_room_visits + sync_map_from_save"
    );
}

/// A session world with one room, so `track_room_visits` has a room to record.
#[cfg(test)]
fn one_room_session(app: &mut bevy::prelude::App, room_id: &str) {
    use ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope;
    app.init_resource::<ActiveSessionScope>();
    app.world_mut().resource_mut::<ActiveSessionScope>().begin();
    let world = ambition_platformer2d_world::prelude::AuthoredWorld::new(
        room_id,
        bevy::prelude::Vec2::new(640.0, 480.0),
        bevy::prelude::Vec2::new(32.0, 400.0),
        Vec::new(),
    );
    ambition_platformer2d_world::rooms::insert_room_set(
        app.world_mut(),
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            room_id,
            vec![ambition_platformer2d_world::rooms::RoomSpec::new(
                room_id, world,
            )],
            Vec::new(),
        ),
    );
}

fn visited(app: &bevy::prelude::App) -> Vec<String> {
    app.world()
        .resource::<super::MapMenuState>()
        .visited
        .iter()
        .cloned()
        .collect()
}

/// The visited set has the save's lifetime, not the process's. Three saves in
/// one process: the set follows each one exactly, and rooms from the previous
/// save do not carry over.
#[test]
fn the_visited_set_follows_whichever_save_is_live() {
    use ambition_persistence::save::AmbitionGameSave;
    use ambition_persistence::save_data::AmbitionGameSaveData;
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_plugins(super::MapStatePlugin);
    let mut first = AmbitionGameSaveData::default();
    first.set_flag(super::room_visited_flag("hall"), true);
    first.set_flag(super::room_visited_flag("lab"), true);
    app.insert_resource(AmbitionGameSave::opened(first));
    app.add_systems(Update, super::sync_map_from_save);
    app.update();
    assert_eq!(
        visited(&app),
        vec!["hall", "lab"],
        "the first save hydrates"
    );

    // A different save becomes live in the same process (a load in place).
    let mut second = AmbitionGameSaveData::default();
    second.set_flag(super::room_visited_flag("vault"), true);
    *app.world_mut()
        .resource_mut::<AmbitionGameSave>()
        .data_mut() = second;
    app.update();
    assert_eq!(
        visited(&app),
        vec!["vault"],
        "the second save was not read, or the first save's rooms carried over"
    );

    // New game: the save is wiped the way `NewGameReset` wipes it.
    *app.world_mut()
        .resource_mut::<AmbitionGameSave>()
        .data_mut() = AmbitionGameSaveData::default();
    app.update();
    assert!(
        visited(&app).is_empty(),
        "a new game shows rooms the previous game visited: {:?}",
        visited(&app)
    );
}

/// After a new game, the room you stand in is visited again. The last-room
/// edge is the save's own flag, so it re-derives after the wipe; the map does
/// not open empty in the current room.
#[test]
fn a_new_game_records_the_room_the_player_is_already_standing_in() {
    use ambition_persistence::save::AmbitionGameSave;
    use ambition_persistence::save_data::AmbitionGameSaveData;
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_plugins(super::MapStatePlugin);
    app.init_resource::<AmbitionGameSave>();
    one_room_session(&mut app, "hall");
    super::install_map_simulation_systems(&mut app, Update);
    app.update();
    assert_eq!(
        visited(&app),
        vec!["hall"],
        "premise: the first visit is recorded"
    );
    assert!(
        app.world()
            .resource::<AmbitionGameSave>()
            .data()
            .flag(&super::room_visited_flag("hall")),
        "premise: and flagged on the save"
    );

    // New game, standing in the same room.
    *app.world_mut()
        .resource_mut::<AmbitionGameSave>()
        .data_mut() = AmbitionGameSaveData::default();
    app.update();
    assert!(
        app.world()
            .resource::<AmbitionGameSave>()
            .data()
            .flag(&super::room_visited_flag("hall")),
        "the fresh save never learned the player is in `hall`: the last-room \
         edge outlived the save it was an edge of"
    );
    assert_eq!(visited(&app), vec!["hall"]);
}

/// Two rooms side by side, `hall` live at the activation room. With `lab_live`,
/// `lab` is live beside it as a second room. The primary body stands in
/// `body_in`. The map is open over both rooms.
fn map_over_two_rooms(lab_live: bool, body_in: &str) -> bevy::prelude::App {
    map_over_rooms(
        &[("hall", "", 0.0), ("lab", "", 640.0)],
        lab_live.then_some("lab"),
        body_in,
    )
}

/// Rooms `(id, world, x)`, each 640x480 at `(x, 0)`. The first room is live at
/// the activation room; `second_live` is live beside it. The primary body
/// stands in `body_in`. The map is open over every room.
fn map_over_rooms(
    nodes: &[(&str, &str, f32)],
    second_live: Option<&str>,
    body_in: &str,
) -> bevy::prelude::App {
    use ambition_platformer2d_shared_tangle::lifecycle::{
        spawn_live_room, ActiveSessionScope, InRoomInstance, LiveRoomInstance,
    };
    use ambition_platformer2d_world::rooms::{insert_room_set, RoomSet, RoomSpec};
    use bevy::prelude::*;

    let mut app = App::new();
    app.init_resource::<ActiveSessionScope>();
    app.world_mut().resource_mut::<ActiveSessionScope>().begin();
    let room = |id: &str| {
        let world = ambition_platformer2d_world::prelude::AuthoredWorld::new(
            id,
            Vec2::new(640.0, 480.0),
            Vec2::new(32.0, 400.0),
            Vec::new(),
        );
        RoomSpec::new(id, world)
    };
    let rooms = RoomSet::from_parts_or_panic(
        nodes[0].0,
        nodes.iter().map(|(id, _, _)| room(id)).collect(),
        Vec::new(),
    );
    let second_room = LiveRoomInstance::from_ordinal(1);
    if let Some(second) = second_live {
        let definition = rooms.definition_by_id(second).expect("authored");
        insert_room_set(app.world_mut(), rooms);
        spawn_live_room(app.world_mut(), second_room, definition);
    } else {
        insert_room_set(app.world_mut(), rooms);
    }
    let body_room = if Some(body_in) == second_live {
        second_room
    } else {
        LiveRoomInstance::ACTIVATION
    };
    app.world_mut().spawn((
        ambition_platformer2d_shared_tangle::body::PrimaryBody,
        InRoomInstance(body_room),
    ));
    app.insert_resource(super::MapMenuState {
        open: true,
        rooms: nodes
            .iter()
            .map(|(id, world, x)| super::MapRoomNode {
                id: id.to_string(),
                area: id.to_string(),
                world: world.to_string(),
                world_min: Vec2::new(*x, 0.0),
                world_size: Vec2::new(640.0, 480.0),
                // The rooms of a world side by side, joined by side exits:
                // one region.
                edge_exits: nodes.iter().filter(|(other, w, _)| other != id && w == world).map(|(other, ..)| crate::map::view::MapDoor { target_room: other.to_string(), ..Default::default() }).collect(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    });
    app.world_mut().spawn(super::ui::MapMenuCanvas);
    app.world_mut().spawn((super::ui::MapMenuStatus, Text::default()));
    app.add_systems(Update, super::sync_map_menu);
    app.update();
    app
}

/// The status line of the map, and the room whose box has the active colour.
fn shown_active(app: &mut bevy::prelude::App) -> (String, Vec<String>) {
    use bevy::prelude::*;
    let status = app
        .world_mut()
        .query_filtered::<&Text, With<super::ui::MapMenuStatus>>()
        .single(app.world())
        .expect("one status line")
        .0
        .clone();
    let [r, g, b, a] = crate::ui_theme::UiTheme::default().colors.map_here;
    let active = Color::srgba(r, g, b, a);
    let mut boxes: Vec<String> = app
        .world_mut()
        .query::<(&super::ui::MapRoomBox, &BackgroundColor)>()
        .iter(app.world())
        .filter(|(_, colour)| colour.0 == active)
        .map(|(room_box, _)| room_box.room_id.clone())
        .collect();
    boxes.sort();
    (status, boxes)
}

/// OW1: with two live rooms the map shows the primary body's room as active,
/// and a crossing between the two live rooms moves it. Before, the map read
/// the sole live room, so while two rooms were live it did not run. The
/// control is one live room, which shows the room the body stands in.
#[test]
fn the_map_shows_the_primary_bodys_room_while_two_rooms_are_live() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    use bevy::prelude::*;

    let mut one = map_over_two_rooms(false, "hall");
    let (status, boxes) = shown_active(&mut one);
    assert!(status.contains("hall active"), "control: one live room: {status}");
    assert_eq!(boxes, vec!["hall"], "control: one live room");

    let mut two = map_over_two_rooms(true, "lab");
    let (status, boxes) = shown_active(&mut two);
    assert!(status.contains("lab active"), "two live rooms: {status}");
    assert_eq!(boxes, vec!["lab"], "two live rooms");

    // The body crosses back into the hall, which is still live. No resource
    // changes, so only the room the map last showed tells the map to redraw.
    let body = two
        .world_mut()
        .query_filtered::<Entity, With<ambition_platformer2d_shared_tangle::body::PrimaryBody>>()
        .single(two.world())
        .unwrap();
    two.world_mut()
        .entity_mut(body)
        .insert(InRoomInstance(LiveRoomInstance::ACTIVATION));
    two.update();
    let (status, boxes) = shown_active(&mut two);
    assert!(status.contains("hall active"), "after the crossing: {status}");
    assert_eq!(boxes, vec!["hall"], "after the crossing, the boxes were not redrawn");
}

/// Two world files, each its own coordinate space: `gate` of world `math`
/// sits at the same coordinates as `hall` of world `sandbox`. The map shows
/// only the active room's world, so the two never draw on top of each other.
#[test]
fn the_map_shows_only_the_rooms_of_the_active_rooms_world() {
    let nodes = [
        ("hall", "sandbox", 0.0),
        ("lab", "sandbox", 640.0),
        ("gate", "math", 0.0),
    ];
    let drawn = |app: &mut bevy::prelude::App| {
        let mut ids: Vec<String> = app
            .world_mut()
            .query::<&super::ui::MapRoomBox>()
            .iter(app.world())
            .map(|room_box| room_box.room_id.clone())
            .collect();
        ids.sort();
        ids
    };

    let mut sandbox = map_over_rooms(&nodes, None, "hall");
    assert_eq!(drawn(&mut sandbox), vec!["hall", "lab"], "in the sandbox world");
    let (status, _) = shown_active(&mut sandbox);
    assert!(status.contains("of 2 rooms"), "the count is of one world: {status}");

    let mut math = map_over_rooms(&nodes, Some("gate"), "gate");
    assert_eq!(drawn(&mut math), vec!["gate"], "in the math world");
}

mod view_tests {
    use bevy::math::Vec2;

    use super::super::view::{map_view, region, MapBeyond, MapDoor, MapPin, MapPinKind};
    use super::super::{MapMenuState, MapRoomNode};

    fn node(id: &str, x: f32, y: f32, w: f32, h: f32, edges: &[&str], doors: &[(&str, f32)]) -> MapRoomNode {
        MapRoomNode {
            id: id.to_string(),
            area: id.to_string(),
            title: id.to_uppercase(),
            world: "w".to_string(),
            world_min: Vec2::new(x, y),
            world_size: Vec2::new(w, h),
            edge_exits: edges.iter().map(|e| MapDoor { target_room: e.to_string(), ..Default::default() }).collect(),
            doors: doors.iter().map(|(t, at)| MapDoor { at: Vec2::new(*at, 50.0), target_room: t.to_string(), ..Default::default() }).collect(),
            pins: vec![MapPin { at: Vec2::new(w * 0.5, h * 0.5), kind: MapPinKind::Resident }],
            ..Default::default()
        }
    }

    /// A street joined east to a field by an edge exit, west to a moor by an
    /// exit only the moor names; a tavern off the street by a door, and a
    /// cellar off the tavern by a door.
    fn town(visited: &[&str]) -> MapMenuState {
        MapMenuState {
            rooms: vec![
                node("street", 0.0, 0.0, 100.0, 100.0, &["field"], &[("tavern", 40.0)]),
                node("field", 100.0, 0.0, 200.0, 100.0, &["street"], &[]),
                node("moor", -100.0, 0.0, 100.0, 100.0, &["street"], &[]),
                node("far", 300.0, 0.0, 100.0, 100.0, &["field"], &[]),
                node("tavern", 5000.0, 5000.0, 80.0, 40.0, &[], &[("street", 10.0)]),
            ],
            visited: visited.iter().map(|v| v.to_string()).collect(),
            // These tests are about the player's map, with its fog of war.
            reveal_all: false,
            ..Default::default()
        }
    }

    #[test]
    fn a_region_is_joined_by_edge_exits_either_way_and_not_by_doors() {
        let map = town(&[]);
        let mut ids: Vec<&str> = region(&map.rooms, 0).iter().map(|&i| map.rooms[i].id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, ["far", "field", "moor", "street"]);
        assert_eq!(region(&map.rooms, 4), [4], "the tavern, behind its door, is a region of its own");
    }

    #[test]
    fn without_a_way_to_write_it_a_visit_draws_nothing() {
        let shown = |map: &MapMenuState| -> Vec<String> {
            map_view(map, "street", 1.5).unwrap().rooms.iter().map(|r| r.id.clone()).collect()
        };
        let mut map = town(&["street", "field", "moor"]);
        map.rooms[3].charted = true;
        map.drawing = super::super::MapDrawing::Charted;
        assert_eq!(shown(&map), ["street", "far"], "the current room and the charted one, not the visited ones");
        map.drawing = super::super::MapDrawing::HereOnly;
        assert_eq!(shown(&map), ["street"], "no map: the current room only");
        map.reveal_all = true;
        assert!(shown(&map).len() > 1, "the developer map overrides it");
    }

    #[test]
    fn the_map_shows_visited_rooms_and_the_ways_on_from_them() {
        let view = map_view(&town(&["street"]), "street", 1.5).expect("the street is on the map");
        let shown: Vec<(&str, bool, bool)> = view.rooms.iter().map(|r| (r.id.as_str(), r.visited, r.here)).collect();
        // The field and the moor are a step away; the far room is not shown.
        assert_eq!(shown, [("street", true, true), ("field", false, false), ("moor", false, false)]);
        assert_eq!(view.doors.len(), 1, "the tavern's door on the street");
        assert_eq!(view.pins.len(), 1, "the street's resident; the field's waits for a visit");
        assert!(view.inside.is_none());
    }

    #[test]
    fn a_room_behind_a_secret_exit_is_not_shown_until_it_is_visited() {
        let mut map = town(&["street"]);
        // The field is behind a false wall of the street: secret from both
        // sides.
        map.rooms[0].edge_exits[0].secret = true;
        map.rooms[1].edge_exits[0].secret = true;
        let shown = |map: &MapMenuState| -> Vec<String> {
            map_view(map, "street", 1.5).unwrap().rooms.iter().map(|r| r.id.clone()).collect()
        };
        assert!(!shown(&map).contains(&"field".to_string()), "the secret room is hidden: {:?}", shown(&map));
        assert!(shown(&map).contains(&"moor".to_string()), "control: an open way is shown");
        map.visited.insert("field".to_string());
        assert!(shown(&map).contains(&"field".to_string()), "found, it is on the map");
        assert_eq!(super::super::view::region(&map.rooms, 0).len(), 4, "a secret exit still joins the region");
    }

    #[test]
    fn inside_a_building_the_map_shows_the_region_outside_and_its_door() {
        let view = map_view(&town(&["street", "field"]), "tavern", 1.5).expect("the tavern's door is on the map");
        assert_eq!(view.inside.as_deref(), Some("TAVERN"));
        assert_eq!(view.here_title, "TAVERN");
        let here: Vec<&str> = view.rooms.iter().filter(|r| r.here).map(|r| r.id.as_str()).collect();
        assert_eq!(here, ["street"], "the room the player went in from is marked");
        assert_eq!(view.marked_door, Some(0));
    }

    #[test]
    fn the_frame_keeps_the_regions_proportions() {
        let view = map_view(&town(&["street", "field", "moor", "far"]), "street", 1.5).unwrap();
        for room in &view.rooms {
            // Every room is 100 high; widths in frame fractions times the
            // aspect are in world proportion to the heights.
            let ratio = room.size.x * view.aspect / room.size.y;
            let world = if room.id == "field" { 2.0 } else { 1.0 };
            assert!((ratio - world).abs() < 1e-4, "{}: {ratio} != {world}", room.id);
            assert!(room.min.x >= -1e-4 && room.min.x + room.size.x <= 1.0001);
            assert!(room.min.y >= -1e-4 && room.min.y + room.size.y <= 1.0001);
        }
        assert_eq!(view.beyond, MapBeyond::default(), "a region that fits shows whole");
    }

    #[test]
    fn the_developer_map_shows_the_whole_dimension_unlocked() {
        let mut map = town(&[]);
        map.rooms[1].edge_exits[0].secret = true;
        map.rooms[0].edge_exits[0].secret = true;
        // A room of another dimension (world) is not drawn.
        let mut elsewhere = node("elsewhere", 0.0, 0.0, 100.0, 100.0, &[], &[]);
        elsewhere.world = "other".to_string();
        map.rooms.push(elsewhere);
        map.reveal_all = true;
        let view = map_view(&map, "street", 1.5).expect("the street is on the map");
        let mut shown: Vec<(&str, bool)> = view.rooms.iter().map(|r| (r.id.as_str(), r.visited)).collect();
        shown.sort();
        // Every room of the dimension, the far one, the secret one and the
        // tavern behind its door too, all as visited; nothing from the other world.
        assert_eq!(
            shown,
            [("far", true), ("field", true), ("moor", true), ("street", true), ("tavern", true)]
        );
        assert_eq!(view.pins.len(), 5, "every room's pins");
        // Control: the same map with fog shows less.
        map.reveal_all = false;
        assert!(map_view(&map, "street", 1.5).unwrap().rooms.len() < 5);
    }

    #[test]
    fn the_developer_map_is_the_default_and_fits_the_whole_dimension() {
        assert_eq!(MapMenuState::default().reveal_all, super::super::DEVELOPER_MAP_BY_DEFAULT);
        let mut map = corridor();
        map.reveal_all = true;
        let view = map_view(&map, "r15", 1.5).unwrap();
        assert_eq!(view.rooms.len(), 30, "no window: the whole corridor");
        assert_eq!(view.beyond, MapBeyond::default());
    }

    /// A corridor of 30 rooms, each 1600 wide, all visited.
    fn corridor() -> MapMenuState {
        let ids: Vec<String> = (0..30).map(|i| format!("r{i}")).collect();
        MapMenuState {
            rooms: (0..30)
                .map(|i| {
                    let next: Vec<&str> = ids.get(i + 1).map(|n| n.as_str()).into_iter().collect();
                    node(&ids[i], i as f32 * 1600.0, 0.0, 1600.0, 800.0, &next, &[])
                })
                .collect(),
            visited: ids.iter().cloned().collect(),
            reveal_all: false,
            ..Default::default()
        }
    }

    #[test]
    fn a_region_too_wide_for_the_frame_shows_a_window_round_the_player() {
        let map = corridor();
        let view = map_view(&map, "r15", 1.5).unwrap();
        let here = view.rooms.iter().find(|r| r.here).unwrap();
        let centre = here.min.x + here.size.x * 0.5;
        assert!((centre - 0.5).abs() < 0.01, "the player's room is in the middle: {centre}");
        assert!(here.size.x > 0.1, "a room is a readable part of the frame: {}", here.size.x);
        assert!(view.rooms.len() < 30);
        assert_eq!(view.beyond, MapBeyond { left: true, right: true, up: false, down: false });
        for room in &view.rooms {
            assert!(room.min.x >= -1e-4 && room.min.x + room.size.x <= 1.0001, "{} is cut to the frame", room.id);
        }
        // At the corridor's end, the window stops at the end.
        let view = map_view(&map, "r0", 1.5).unwrap();
        assert_eq!(view.beyond, MapBeyond { left: false, right: true, up: false, down: false });
        assert!(view.rooms[0].min.x.abs() < 1e-4);
    }
}
