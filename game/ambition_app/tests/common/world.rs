//! The steps of a walk through the shipped game's rooms: a session in a
//! room, a walk by keys through an exit or to a place, a talk with a
//! resident, a wall broken by hits. The tests of each world, and the dev checks
//! that walk them (`crate::dev_checks`), share these.

use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core as ae;
use bevy::prelude::{App, KeyCode};

use crate::common::walk::{Keys, walk_through, walk_through_zone, walk_to};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross, room_of};
use crate::alices_reading_reaches_bob::{dialog_active, first_choice, npc, tap, the_shipped_session};

pub(crate) fn live_room(app: &mut App) -> String {
    let body = primary_body(app);
    room_of(app, body).expect("the player is in a live room")
}

pub(crate) fn settle(app: &mut App) {
    for _ in 0..30 {
        app.update();
    }
}

/// The session, with the player in `room` (where a gate arrives).
pub(crate) fn a_session_in(room: &str) -> App {
    a_session_of(the_shipped_session(), room)
}

/// `a_session_in`, with the session holding a seat for a second player.
pub(crate) fn a_session_accepting_joins_in(room: &str) -> App {
    a_session_of(crate::alices_reading_reaches_bob::the_shipped_session_accepting_joins(true), room)
}

/// The session `app`, with the player taken to `room`.
pub(crate) fn moved_to(app: App, room: &str) -> App {
    a_session_of(app, room)
}

fn a_session_of(mut app: App, room: &str) -> App {
    arrive_in(&mut app, room);
    app
}

/// Bring the player to `room` as a gate does, with no walk.
pub(crate) fn arrive_in(app: &mut App, room: &str) {
    let body = primary_body(app);
    cross(app, body, PlayerSlot(0), room);
    settle(app);
    assert_eq!(live_room(app), room);
}

/// Place the primary body through the motion authority.
pub(crate) fn stand_primary_at(app: &mut App, at: ae::Vec2) {
    let body = primary_body(app);
    stand_body_at(app, body, at);
}

/// Put `body` at `at`, at rest.
pub(crate) fn stand_body_at(app: &mut App, body: bevy::prelude::Entity, at: ae::Vec2) {
    let mut state = bevy::ecs::system::SystemState::<
        bevy::prelude::Query<(ae::BodyClusterQueryData, &mut ambition_platformer2d::actor::MotionModel)>,
    >::new(app.world_mut());
    let mut bodies = state.get_mut(app.world_mut()).expect("the body query is valid");
    let (mut clusters, mut model) = bodies.get_mut(body).expect("the primary body has a motion model");
    let mut clusters = clusters.as_clusters_mut();
    ae::movement::transit_body(&mut model, &mut clusters, at, ae::movement::TransitVelocity::Zero);
    state.apply(app.world_mut());
}

/// Walk by keys through the exit of the live room to `target`; `zone` names
/// the exit when two lead there.
pub(crate) fn go(app: &mut App, target: &str, zone: Option<&str>) {
    let from = live_room(app);
    let walked = match zone {
        Some(zone) => walk_through_zone(&mut Keys::new(app), target, zone),
        None => walk_through(&mut Keys::new(app), target),
    };
    if let Err(why) = walked {
        panic!("the player did not walk from `{from}` to `{target}` ({zone:?}): {why}");
    }
    settle(app);
    assert_eq!(live_room(app), target);
}

/// Whether the breakable `id` of the live room is broken (`None`: no live
/// room builds it).
pub(crate) fn wall_broken(app: &mut App, id: &str) -> Option<bool> {
    use ambition_platformer2d::breakables::BreakableFeature;
    use ambition_platformer2d::combat::components::FeatureId;
    let world = app.world_mut();
    let mut walls = world.query::<(&FeatureId, &BreakableFeature)>();
    walls.iter(world).find(|(wall, _)| wall.as_str() == id).map(|(_, wall)| wall.broken())
}

/// Walk by keys to `at`, face the breakable wall `id` (`facing` -1 west, 1
/// east) and hit it until it breaks, as a player does.
pub(crate) fn break_the_wall(app: &mut App, id: &str, at: ae::Vec2, facing: f32) {
    use crate::common::walk::{Press, Walker};
    assert_eq!(wall_broken(app, id), Some(false), "control: the wall {id} stands");
    go_to(app, at, id);
    let mut swings = 0;
    while wall_broken(app, id) == Some(false) {
        assert!(swings < 12, "the wall {id} did not break after {swings} swings");
        let mut keys = Keys::new(app);
        keys.step(Press { axis: facing, ..Press::default() });
        keys.step(Press { attack: true, ..Press::default() });
        for _ in 0..24 {
            keys.step(Press::default());
        }
        drop(keys);
        swings += 1;
    }
}

/// Walk by keys to stand at `at` in the live room.
pub(crate) fn go_to(app: &mut App, at: ae::Vec2, what: &str) {
    let room = live_room(app);
    if let Err(why) = walk_to(&mut Keys::new(app), at) {
        panic!("the player did not walk to {what} in `{room}`: {why}");
    }
    for _ in 0..10 {
        app.update();
    }
}

/// Take every hostile body out of the world.
pub(crate) fn clear_the_foes(app: &mut App) {
    use ambition_platformer2d::combat::components::ActorDisposition;
    let foes: Vec<bevy::prelude::Entity> = {
        let world = app.world_mut();
        let mut query = world.query::<(bevy::prelude::Entity, &ActorDisposition)>();
        query.iter(world).filter(|(_, disposition)| disposition.is_hostile()).map(|(foe, _)| foe).collect()
    };
    for foe in foes {
        app.world_mut().entity_mut(foe).despawn();
    }
    app.update();
}

/// Walk by keys to the resident `character`, press Interact, take the first
/// choice (it must read `choice`), and press through the rest. Answers what
/// the resident said first.
///
/// This is a test of what a resident says, not of a fight: the room's foes go
/// first. In a dangerous room a resident who can fight joins a fight the walk
/// starts (`body::rally_allies_to_the_fight`) and leaves its post. It can
/// still move on its own, so the walk goes again to where it stands now, up
/// to three times, before the talk fails.
pub(crate) fn talk(app: &mut App, character: &str, choice: &str) -> String {
    open_talk(app, character);
    let mut offered = None;
    for _ in 0..20 {
        if let Some(label) = first_choice(app) {
            offered = Some(label);
            break;
        }
        tap(app, KeyCode::Space);
    }
    assert_eq!(offered.as_deref(), Some(choice), "`{character}` did not offer `{choice}` first");
    tap(app, KeyCode::Space);
    for _ in 0..20 {
        if !dialog_active(app) {
            break;
        }
        tap(app, KeyCode::Space);
    }
    assert!(!dialog_active(app), "the talk with `{character}` did not end");
    settle(app);
    offered.unwrap()
}

/// Walk by keys to the resident `character` and press Interact: its talk is
/// open after this. [`talk`] says how a dangerous room is handled.
pub(crate) fn open_talk(app: &mut App, character: &str) {
    clear_the_foes(app);
    let mut opened = false;
    for _ in 0..3 {
        let at = {
            let body = npc(app, character);
            app.world().get::<ae::BodyKinematics>(body).expect("a live resident").pos
        };
        go_to(app, at, character);
        tap(app, KeyCode::KeyF);
        for _ in 0..30 {
            app.update();
            if dialog_active(app) {
                opened = true;
                break;
            }
        }
        if opened {
            break;
        }
    }
    assert!(opened, "Interact beside `{character}` in `{}` did not open its talk", live_room(app));
}

/// Press through the lines until the talk offers choices; answers them.
pub(crate) fn the_choices(app: &mut App) -> Vec<String> {
    for _ in 0..40 {
        let offered: Vec<String> = app
            .world()
            .resource::<ambition_platformer2d::dialog::DialogState>()
            .options()
            .iter()
            .map(|choice| choice.label.clone())
            .collect();
        if !offered.is_empty() {
            return offered;
        }
        tap(app, KeyCode::Space);
    }
    panic!("the talk offered no choices");
}

/// Take the choice `label` with the arrow keys and Confirm (Space; Enter is Start).
pub(crate) fn choose(app: &mut App, label: &str) {
    let offered = the_choices(app);
    let wanted = offered
        .iter()
        .position(|offered| offered == label)
        .unwrap_or_else(|| panic!("the talk does not offer `{label}`; it offers {offered:?}"));
    let selected = |app: &App| app.world().resource::<ambition_platformer2d::dialog::DialogState>().selected_option();
    for _ in 0..offered.len() {
        if selected(app) == wanted {
            break;
        }
        tap(app, KeyCode::ArrowDown);
    }
    assert_eq!(selected(app), wanted, "the arrow keys did not reach `{label}`");
    tap(app, KeyCode::Space);
    for _ in 0..4 {
        app.update();
    }
}

/// Take the choice the dialogue tags `#route` (story mechanics SM22): the
/// intended story choice, read from the Yarn data. Returns its label.
#[allow(dead_code)]
pub(crate) fn choose_route(app: &mut App) -> String {
    let offered = the_choices(app);
    let route = app
        .world()
        .resource::<ambition_platformer2d::dialog::DialogState>()
        .route_option()
        .unwrap_or_else(|| panic!("no offered choice is tagged #route; it offers {offered:?}"));
    let label = offered[route].clone();
    choose(app, &label);
    label
}

pub(crate) fn quest_completed(app: &App, id: &str) -> bool {
    app.world()
        .resource::<ambition_content::quest::QuestRegistry>()
        .get(id)
        .is_some_and(|state| {
            state.progression == ambition_platformer2d::persistence::save_data::PersistedQuestState::Completed
        })
}

/// Where the pickup that sets `flag` lies in the live room.
pub(crate) fn pickup_at(app: &mut App, flag_id: &str) -> ae::Vec2 {
    let world = app.world_mut();
    world
        .query::<(&ambition_platformer2d::item_runtime::pickups::PickupFeature, &ae::geometry::CenteredAabb)>()
        .iter(world)
        .find(|(feature, _)| {
            matches!(&feature.pickup.kind, ambition_platformer2d::interaction::PickupKind::StoryFlag { flag } if flag == flag_id)
        })
        .map(|(_, aabb)| aabb.center)
        .unwrap_or_else(|| panic!("the room has the pickup of `{flag_id}`"))
}
