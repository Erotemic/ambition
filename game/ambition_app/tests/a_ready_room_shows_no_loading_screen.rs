//! The loading foreground appears when a room crossing misses its readiness deadline.

use ambition_app::app::{build_visible_app_with, VisibleRenderMode};
use ambition_platformer2d::load_presentation::LoadPresentations;
use ambition_platformer2d::runtime::room_transition::RoomTransitionLoadState;

use crate::neighbor_prefetch_prepares_rooms::{alice, neighbours_of};

use ambition_platformer2d::characters::control::PlayerSlot;
type LiveBodyId = ambition_platformer2d::platformer::lifecycle::LiveBodyId;

/// One frame of 1/60 s on the app's clocks, with real time for the async
/// decoders to run in.
fn step(app: &mut bevy::prelude::App) {
    app.update();
    std::thread::sleep(std::time::Duration::from_millis(4));
}

/// A host whose frames each take `frame` on the app's clocks: 1/60 s models
/// fast hardware, 250 ms a machine slow enough that work outlasts the
/// loading screen's reveal grace.
fn gameplay_after_startup(frame: std::time::Duration) -> bevy::prelude::App {
    let mut app = build_visible_app_with(VisibleRenderMode::NoWindow, false, crate::common::in_the_sandbox_hub);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(frame));
    ambition_app::app::readiness::step_until_settled(&mut app)
        .unwrap_or_else(|missing| panic!("the boot did not settle: {missing:?}"));
    app
}

const FAST: std::time::Duration = std::time::Duration::from_nanos(16_666_667);
const SLOW: std::time::Duration = std::time::Duration::from_millis(250);

fn live_room(app: &bevy::prelude::App) -> String {
    let live = ambition_platformer2d::world::rooms::sole_live_room_definition(app.world()).expect("a live room");
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::world::rooms::RoomSet>(app.world())
        .expect("the session keeps its room set");
    rooms.rooms.get(live.index()).expect("the live room is in the set").id.clone()
}

/// What a crossing looked like, frame by frame.
#[derive(Debug, Default)]
struct Crossing {
    prefetch_hit: bool,
    /// Frames the loading foreground was visible.
    foreground_frames: usize,
    /// Frames the foreground was visible after the destination committed.
    foreground_frames_after_ready: usize,
    frames: usize,
}

/// Stage Alice's crossing to `target` and run it to its end.
fn cross(app: &mut bevy::prelude::App, target: &str, hold_work: bool) -> Crossing {
    use ambition_platformer2d::load::{LoadCommand, LoadCoordinator, LoadWorkSpec, LoadWorkState};
    use ambition_platformer2d::session::lifecycle_commit::{LifecycleIntent, PendingLifecycleCommit, RoomTransitionIntent};
    use ambition_platformer2d::runtime::room_transition::RoomTransitionLoadPhase;

    let body = alice(app);
    let subject = LiveBodyId::of_entity(app.world(), body).expect("the body has a SimId");
    let intent = LifecycleIntent::Transition(RoomTransitionIntent {
        disposition: Default::default(),
        source_zone: None,
                initiator: ambition_platformer2d::session::lifecycle_commit::RoomBodyTransfer {
                    requirement: ambition_platformer2d::session::lifecycle_commit::BodyTransferRequirement::InPlay,
                    subject: subject,
                    arrival: ambition_platformer2d::session::lifecycle_commit::RoomArrival::At(ambition_platformer2d::engine_core::Vec2::new(200.0, 200.0)),
                    participant: Some(PlayerSlot(0)),
                },
                companions: Vec::new(),
        target_room: target.to_owned(),
        edge_exit: false,
        zone_sfx: None,
    });
    assert!(
        app.world_mut().resource_mut::<PendingLifecycleCommit>().record(0, intent).admitted(),
        "the lifecycle slot refused the crossing to `{target}`"
    );
    let mut crossing = Crossing::default();
    let mut began = false;
    let mut added_work = false;
    const WORK: &str = "fixture.pending_room_art";
    for _ in 0..1200 {
        step(app);
        crossing.frames += 1;
        let visible = app.world().resource::<LoadPresentations>().iter().any(|entry| entry.model.visible);
        let state = app.world().resource::<RoomTransitionLoadState>();
        let active = state.presentations().next();
        match active {
            Some(active) => {
                began = true;
                crossing.prefetch_hit = active.prefetch_hit;
                if visible {
                    crossing.foreground_frames += 1;
                    if active.asset_readiness_complete && active.phase == RoomTransitionLoadPhase::Committed {
                        crossing.foreground_frames_after_ready += 1;
                    }
                }
                if hold_work && !added_work {
                    let barrier = active.barrier.clone();
                    let _ = app.world_mut().resource_mut::<LoadCoordinator>().apply(LoadCommand::UpsertWork {
                        load_id: barrier.load_id,
                        spec: LoadWorkSpec::required(WORK, "Pending room art", barrier.barrier_id),
                    });
                    added_work = true;
                } else if hold_work && visible && crossing.foreground_frames == 1 {
                    assert_eq!(active.phase, RoomTransitionLoadPhase::AwaitingReadiness);
                    let load_id = active.barrier.load_id.clone();
                    let _ = app.world_mut().resource_mut::<LoadCoordinator>().apply(LoadCommand::SetWorkState {
                        load_id, work_id: WORK.into(), state: LoadWorkState::Complete,
                    });
                }
            }
            None if began => {
                assert!(!visible, "the loading foreground outlived its transition");
                return crossing;
            }
            None => {}
        }
    }
    panic!("the crossing to `{target}` did not end in 1200 frames: {crossing:?}");
}

fn prepared_neighbour() -> (bevy::prelude::App, String) {
    let mut app = gameplay_after_startup(FAST);
    let source = live_room(&app);
    let target = "character_gallery_foyer".to_owned();
    let neighbours = neighbours_of(&app, &source);
    assert!(neighbours.iter().skip(4).any(|room| room == &target));
    assert!(neighbours_of(&app, &target).contains(&source));
    // At its door: the prefetch prepares the nearest doors first.
    stand_at_the_door_to(&mut app, &target);
    // Let the neighbour prefetch prepare it, plan and art, in the open.
    for _ in 0..360 {
        step(&mut app);
    }
    (app, target)
}

#[test]
fn a_prepared_crossing_shows_loading_only_if_its_first_draw_is_late() {
    use ambition_platformer2d::render::rendering::presentation_settling::{
        PresentationSettling, PresentationSettlingSet,
    };
    use ambition_platformer2d::runtime::room_transition::RoomTransitionLoadPhase;
    use ambition_platformer2d::world_flow::RoomTransitionCoverSet;
    use bevy::prelude::*;

    let (mut app, target) = prepared_neighbour();
    let source = live_room(&app);
    let crossing = cross(&mut app, &target, false);
    assert!(crossing.prefetch_hit, "the target was not prefetched: {crossing:?}");
    assert_eq!(crossing.foreground_frames, 0, "the prepared crossing drew a foreground");
    stand_at_the_door_to(&mut app, &source);
    for _ in 0..60 {
        step(&mut app);
    }
    app.add_systems(
        Update,
        (|mut waited: Local<std::time::Duration>,
          time: Res<Time<Real>>,
          transitions: Res<RoomTransitionLoadState>,
          mut settling: ResMut<PresentationSettling>| {
            if let Some(active) = transitions
                .presentations()
                .find(|active| active.phase == RoomTransitionLoadPhase::Committed)
            {
                *waited += time.delta();
                if *waited < std::time::Duration::from_secs(1) {
                    settling.hold_in(active.arrived_in, "fixture waits to draw");
                }
            }
        })
        .after(PresentationSettlingSet)
        .before(RoomTransitionCoverSet),
    );
    let crossing = cross(&mut app, &source, false);
    assert!(crossing.prefetch_hit, "{crossing:?}");
    assert!(crossing.foreground_frames_after_ready > 0, "{crossing:?}");
    assert_eq!(crossing.foreground_frames_after_ready, crossing.foreground_frames);
}

#[test]
fn an_unprepared_room_shows_the_loading_screen_only_while_work_remains() {
    let mut app = gameplay_after_startup(SLOW);
    let crossing = cross(&mut app, "intro_woods", true);
    assert!(!crossing.prefetch_hit, "control: the fixture room was already prepared");
    assert!(crossing.foreground_frames > 0, "pending art did not reveal loading: {crossing:?}");
    assert!(
        crossing.foreground_frames_after_ready <= 2,
        "the loading screen stayed up {} frames after the room was ready and committed: {crossing:?}",
        crossing.foreground_frames_after_ready
    );
}

/// Stand Alice, at rest, at the centre of the door of the live room that leads
/// to `target`, through the motion authority (ADR 0024).
pub(crate) fn stand_at_the_door_to(app: &mut bevy::prelude::App, target: &str) {
    use ambition_platformer2d::engine_core as ae;
    use ambition_platformer2d::engine_core::AabbExt;
    let door = {
        let world = app.world_mut();
        let live = ambition_platformer2d::world::rooms::sole_live_room_definition(world).expect("a live room");
        let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::world::rooms::RoomSet>(world)
            .expect("the session keeps its room set");
        rooms
            .spec(live)
            .loading_zones
            .iter()
            .find(|zone| {
                rooms
                    .transition_for_player(live, zone.aabb, ae::Vec2::ZERO, true)
                    .is_some_and(|transition| rooms.rooms[transition.target_room].id == target)
            })
            .unwrap_or_else(|| panic!("the live room has no door to `{target}`"))
            .aabb
            .center()
    };
    crate::common::world::stand_primary_at(app, door);
}
