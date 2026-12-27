//! Castle Godwin as one connected place: its lower floor of staff
//! (`game/ambition_map_assets/ambition_content/generators/castle_kitchens/make_specs.py`, talk in
//! `dialogue/sandbox/castle_godwin.yarn`) joined to its upper floor of combat
//! (`game/ambition_map_assets/ambition_content/generators/castle_godwin/make_specs.py`) by their edges on a faithful flat
//! map.
//!
//! Jon (2026-10-30): "It needs to feel like a connected world, not a series
//! of disconnected doors." Inside the castle the rooms touch and join by
//! edge exits: a stair down from the gatehouse to the kitchens, east along
//! the lower floor to the Complaints Department and the cells and into the
//! lab tower partway up; the workshop off the tower's foot; the barracks into
//! the tower above; the tower's top into the great hall. One region on the
//! map; the forest outside is behind the front door.

use ambition_platformer2d::ldtk_map::ActiveLdtkProject;
use ambition_platformer2d::menu::map::view::region;
use ambition_platformer2d::menu::map::{map_room_node, MapMenuState};

use crate::common::world::{a_session_in, clear_the_foes, go, talk};

const KITCHENS: &str = "castle_godwin_kitchens";
const GATEHOUSE: &str = "castle_godwin_gatehouse";
const COMPLAINTS: &str = "castle_godwin_complaints";
const CELLS: &str = "castle_godwin_cells";
const TOWER: &str = "castle_godwin_tower";
const WORKSHOP: &str = "castle_godwin_workshop";

/// The staff keep hours. This is `room` at ten in the morning.
fn a_morning_in(room: &str) -> bevy::prelude::App {
    let mut app = a_session_in(room);
    set_the_hour(&mut app, 10.0);
    app
}

fn set_the_hour(app: &mut bevy::prelude::App, hour: f32) {
    use ambition_platformer2d::time::{DayClock, DayCycle};
    let cycle = *app.world().resource::<DayCycle>();
    *app.world_mut().resource_mut::<DayClock>() = DayClock::at_hour(&cycle, hour);
}

/// `character` comes to the live room and stands at a place there.
fn wait_for(app: &mut bevy::prelude::App, character: &str) {
    use ambition_platformer2d::{character::CharacterForm, engine_core::BodyKinematics};
    let mut still = 0;
    for _ in 0..60 * 90 {
        app.update();
        let world = app.world_mut();
        let rests = world
            .query::<(&CharacterForm, &BodyKinematics)>()
            .iter(world)
            .any(|(form, body)| form.id() == character && body.vel.length() < 1.0);
        still = if rests { still + 1 } else { 0 };
        if still > 60 {
            return;
        }
    }
    panic!("`{character}` did not come");
}

/// The staff talk in the kitchens, and the day watch at the gate; the stair goes up through the ceiling to
/// the gatehouse, and back down.
#[test]
#[ignore = "dev check: change the rooms or people of Castle Godwin's lower floor"]
fn the_castle_staff_talk_in_the_kitchens_under_the_gatehouse() {
    let mut app = a_morning_in(KITCHENS);
    talk(&mut app, "npc_castle_hargreave", "What are you cooking?");
    go(&mut app, GATEHOUSE, Some("kitchens_stair"));
    clear_the_foes(&mut app);
    // Scout comes up over the stair. A fall with no input goes down it again,
    // so go to the floor on the left.
    {
        use crate::common::walk::{Keys, Press, Walker};
        let mut keys = Keys::new(&mut app);
        for _ in 0..40 {
            keys.step(Press { axis: -1.0, ..Press::default() });
        }
        for _ in 0..30 {
            keys.step(Press::default());
        }
    }
    wait_for(&mut app, "npc_castle_dunmore");
    talk(&mut app, "npc_castle_dunmore", "What does the Guild want?");
    go(&mut app, KITCHENS, Some("castle_godwin_gatehouse_stair"));
    // Osgood has the night watch, and sleeps until three.
    set_the_hour(&mut app, 16.0);
    wait_for(&mut app, "npc_castle_osgood");
    talk(&mut app, "npc_castle_osgood", "What do you do here?");
}

/// East along the lower floor: the Complaints Department (Agnes Mudge, ticket
/// 4,117), the cells (Ambrose Quill, the trusty), and into the lab tower
/// partway up, and back.
#[test]
#[ignore = "dev check: change the rooms or people of Castle Godwin's lower floor"]
fn the_lower_floor_runs_from_the_kitchens_through_the_cells_into_the_tower() {
    let mut app = a_morning_in(KITCHENS);
    go(&mut app, COMPLAINTS, Some("kitchens_east"));
    wait_for(&mut app, "npc_evil_mudge");
    talk(&mut app, "npc_evil_mudge", "What number are you?");
    go(&mut app, CELLS, Some("complaints_east"));
    talk(&mut app, "npc_castle_quill", "What are you in for?");
    go(&mut app, TOWER, Some("cells_east"));
    go(&mut app, CELLS, Some("castle_godwin_tower_cells"));
    go(&mut app, COMPLAINTS, Some("cells_west"));
}

/// The Prototype Workshop, off the lab tower's foot: Dr. Gideon Sprocket
/// talks, and the tower is back west.
#[test]
#[ignore = "dev check: change the rooms or people of Castle Godwin's lower floor"]
fn the_castle_engineer_talks_in_the_prototype_workshop() {
    let mut app = a_session_in(WORKSHOP);
    talk(&mut app, "npc_castle_sprocket", "What do you make here?");
    go(&mut app, TOWER, Some("workshop_west"));
    go(&mut app, WORKSHOP, Some("castle_godwin_tower_foot"));
}

/// The castle is one region of the map: every room inside it joined to the
/// others by edges, the forest outside its front door not.
#[test]
#[ignore = "dev check: change the rooms or people of Castle Godwin's lower floor"]
fn castle_godwin_is_one_connected_region() {
    let app = a_session_in(KITCHENS);
    let project = app.world().resource::<ActiveLdtkProject>();
    let map = MapMenuState { rooms: project.0.levels.iter().map(map_room_node).collect(), ..Default::default() };
    let start = map.rooms.iter().position(|r| r.id == GATEHOUSE).expect("the gatehouse is on the map");
    let ids: Vec<&str> = region(&map.rooms, start).iter().map(|&i| map.rooms[i].id.as_str()).collect();
    for room in [GATEHOUSE, "castle_godwin_barracks", TOWER, "castle_godwin_great_hall", KITCHENS, COMPLAINTS, CELLS, WORKSHOP] {
        assert!(ids.contains(&room), "{room} is in the castle's region: {ids:?}");
    }
    assert!(!ids.contains(&"evil_gate_forest"), "the forest is outside the front door: {ids:?}");
}

/// The shortcut: the lever by the jailer's desk opens the cracked trapdoor
/// in the barracks' floor over the cells, and the ladder goes up through it
/// to the barracks and back down. Before the lever, the stone is whole.
#[test]
#[ignore = "dev check: change the rooms or people of Castle Godwin's lower floor"]
fn the_lever_in_the_cells_opens_the_trapdoor_up_to_the_barracks() {
    use crate::alices_reading_reaches_bob::tap;
    use ambition_platformer2d::engine_core as ae;
    use bevy::prelude::KeyCode;

    let lever = |app: &bevy::prelude::App| {
        app.world()
            .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
            .data()
            .switch("castle_godwin_trapdoor_lever")
    };
    let mut app = a_session_in(CELLS);
    assert!(!lever(&app), "control: the lever is not pulled");
    crate::common::world::go_to(&mut app, ae::Vec2::new(612.0, 560.0), "the trapdoor lever");
    tap(&mut app, KeyCode::KeyF);
    for _ in 0..30 {
        app.update();
    }
    assert!(lever(&app), "the lever is pulled");
    go(&mut app, "castle_godwin_barracks", Some("cells_trapdoor"));
    go(&mut app, CELLS, Some("castle_godwin_barracks_trapdoor"));
}

/// The secret: the kitchens' west wall is false at the floor. Walk into it
/// and you are in the Henchpersons' Guild's room (the strike fund in its
/// chest; a meeting in session, off the clock: the clubman talks), and back. The map does not show the room behind it until it is
/// found.
#[test]
#[ignore = "dev check: change the rooms or people of Castle Godwin's lower floor"]
fn a_false_wall_in_the_kitchens_hides_the_guild_room() {
    use ambition_platformer2d::menu::map::view::map_view;

    let mut app = a_session_in(KITCHENS);
    let shown = |app: &bevy::prelude::App, visited: &[&str]| -> Vec<String> {
        let project = app.world().resource::<ActiveLdtkProject>();
        let map = MapMenuState {
            rooms: project.0.levels.iter().map(map_room_node).collect(),
            visited: visited.iter().map(|v| v.to_string()).collect(),
            // The player's map: a secret room is hidden by its fog of war.
            reveal_all: false,
            ..Default::default()
        };
        map_view(&map, KITCHENS, 1.7).expect("the kitchens are on the map").rooms.iter().map(|r| r.id.clone()).collect()
    };
    let before = shown(&app, &[KITCHENS]);
    assert!(!before.contains(&"castle_godwin_guild_room".to_string()), "the secret room is not on the map: {before:?}");
    assert!(before.contains(&COMPLAINTS.to_string()), "control: the open way east is: {before:?}");
    go(&mut app, "castle_godwin_guild_room", Some("secret_kitchens_west"));
    talk(&mut app, "npc_fascist_clubman", "What's on the agenda?");
    talk(&mut app, "npc_evil_failed_prototype", "Seconded.");
    go(&mut app, KITCHENS, Some("secret_guild_east"));
    let after = shown(&app, &[KITCHENS, "castle_godwin_guild_room"]);
    assert!(after.contains(&"castle_godwin_guild_room".to_string()), "found, it is on the map: {after:?}");
}
