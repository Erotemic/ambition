//! Check the selection in a session with the shipped start profile.
use crate::common::world::{arrive_in, live_room, settle, stand_primary_at};
use ambition_app::app::{VisibleRenderMode, build_visible_app_with};
use ambition_platformer2d::platformer::lifecycle::session_world_component;
use ambition_platformer2d::world::rooms::{DoorLockKind, DoorLockRegistry, RoomSet};

#[test]
#[ignore = "dev check: run for each AMBITION_SLICE before distribution"]
fn rooms_exits_and_encounters() {
    let demo = ambition_content::worlds::distribution().expect("set AMBITION_SLICE");
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, |_| {});
    app.finish();
    let mut app = crate::alices_reading_reaches_bob::the_player_enters(app, false);
    assert_eq!(live_room(&mut app), demo.spec.entry_room);
    let locks = app.world().resource::<DoorLockRegistry>();
    for zone in &demo.closed {
        assert!(
            matches!(locks.lock(zone), Some(DoorLockKind::Bars { until }) if until == "demo_full_game"),
            "{zone}"
        );
    }
    for id in &demo.rooms {
        let rooms = session_world_component::<RoomSet>(app.world()).unwrap();
        let room = rooms.resolve(id).unwrap();
        for zone in &room.spec().loading_zones {
            let transition = rooms.transition_through(&room, &zone.id);
            if demo.closed.contains(&zone.id) {
                assert!(transition.is_none(), "{id}/{}", zone.id);
            } else if room.exit_through(&zone.id).is_some() {
                assert!(transition.is_some(), "{id}/{}", zone.id);
            }
        }
        if live_room(&mut app) != *id {
            arrive_in(&mut app, id);
        }
        for trigger in &room.spec().encounter_triggers {
            stand_primary_at(&mut app, trigger.min + trigger.size * 0.5);
            settle(&mut app);
        }
    }
}

#[test]
#[ignore = "run with AMBITION_SLICE=story"]
fn story_starts_without_development_routes() {
    use ambition_content::gate_network::{GateDirectoryResource, GateWordsResource};
    use ambition_content::start_profile::AppliedStartProfile;
    let selection = ambition_content::worlds::distribution().expect("set AMBITION_SLICE=story");
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, true, |_| {});
    app.finish();
    let mut app = crate::alices_reading_reaches_bob::the_player_enters(app, false);
    assert_eq!(live_room(&mut app), "intro_wake_room");
    let profile = app.world().resource::<AppliedStartProfile>();
    assert_eq!(profile.name, "story");
    assert_eq!(profile.reveal_map(), Some(false));
    let rooms = session_world_component::<RoomSet>(app.world()).unwrap();
    assert!(rooms.resolve("central_hub_complex").is_err());
    for id in &selection.rooms {
        let room = rooms.resolve(id).unwrap();
        for zone in &room.spec().loading_zones {
            if selection.closed.contains(&zone.id) {
                assert!(room.exit_through(&zone.id).is_none(), "{id}/{}", zone.id);
            }
        }
    }
    let words = &app.world().resource::<GateWordsResource>().0;
    assert!(!words.dimensions.iter().any(|(id, _)| id == "development"));
    let directory = &app.world().resource::<GateDirectoryResource>().0;
    for address in directory.posted.values().flatten() {
        assert!(words.words.values().any(|word| word == address), "{address}");
    }
}
