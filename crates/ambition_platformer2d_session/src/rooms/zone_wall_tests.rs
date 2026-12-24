//! An edge exit is a wall for a body that cannot travel through it.

use super::systems::contribute_loading_zone_walls;
use ambition_characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay;
use ambition_platformer2d_shared_tangle::lifecycle::*;
use ambition_platformer2d_world::rooms::*;
use bevy::prelude::*;

fn body(app: &mut App, x: f32) -> Entity {
    app.world_mut()
        .spawn((
            InRoomInstance(LiveRoomInstance::ACTIVATION),
            ae::BodyKinematics {
                material: Default::default(),
                pos: ae::Vec2::new(x, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(24.0, 16.0),
                facing: 1.0,
            },
        ))
        .id()
}

/// Who the room's exit and door are walls for, after one tick.
fn walled(app: &mut App) -> Vec<(String, Vec<Entity>)> {
    app.update();
    let mut overlays = app.world_mut().query::<&FeatureEcsWorldOverlay>();
    overlays
        .single(app.world())
        .expect("one live room")
        .body_barriers
        .iter()
        .map(|barrier| (barrier.block.name.clone(), barrier.bodies.clone()))
        .collect()
}

/// A crawler went out of a room through an edge exit and crawled round the
/// outside of the level. An edge exit is a wall for each body near it that
/// does not travel; a driven body passes with what it takes along (the mount
/// it rides is in its custody), a body far from it is not listed, and a door
/// (pressed, not walked through) is no wall.
#[test]
fn an_edge_exit_is_a_wall_for_each_body_near_it_that_does_not_travel() {
    let zone = |id: &str, x, activation| LoadingZone { presentation: Default::default(),
        id: id.into(),
        name: id.into(),
        activation,
        aabb: ae::Aabb::new(ae::Vec2::new(x, 100.0), ae::Vec2::splat(24.0)),
    };
    let mut room = RoomSpec::new("room", ae::World::new("room", ae::Vec2::new(640.0, 480.0), ae::Vec2::new(96.0, 96.0), Vec::new()));
    room.loading_zones = vec![zone("exit", 616.0, LoadingZoneActivation::EdgeExit), zone("door", 300.0, LoadingZoneActivation::Door)];
    let mut app = App::new();
    insert_room_set(app.world_mut(), RoomSet::from_parts_or_panic("room", vec![room], Vec::new()));
    insert_live_room_component(app.world_mut(), LiveRoomInstance::ACTIVATION);
    insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default());
    app.add_systems(Update, contribute_loading_zone_walls);

    let crawler = body(&mut app, 580.0);
    let far = body(&mut app, 200.0);
    let driven = body(&mut app, 585.0);
    app.world_mut().entity_mut(driven).insert(DrivingParticipant(PlayerSlot(0)));
    let ridden = body(&mut app, 590.0);
    app.world_mut().entity_mut(ridden).insert(InCustodyOf { custodian: driven, durability: CustodyDurability::SessionOnly });
    let beside_the_door = body(&mut app, 300.0);

    let walls = walled(&mut app);
    assert_eq!(walls, vec![("zone-wall:exit".to_string(), vec![crawler])], "far {far:?}, ridden {ridden:?}, beside the door {beside_the_door:?}");
}

/// The border stops a crawler that clings and does not travel. A walker, a
/// crawler that falls and a driven crawler are not stopped.
#[test]
fn the_room_border_is_a_wall_for_a_clinging_crawler() {
    let room = RoomSpec::new("room", ae::World::new("room", ae::Vec2::new(640.0, 480.0), ae::Vec2::new(96.0, 96.0), Vec::new()));
    let mut app = App::new();
    insert_room_set(app.world_mut(), RoomSet::from_parts_or_panic("room", vec![room], Vec::new()));
    insert_live_room_component(app.world_mut(), LiveRoomInstance::ACTIVATION);
    insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default());
    app.add_systems(Update, contribute_loading_zone_walls);
    let crawler = |attached: bool| {
        let mut motion = ae::movement::AdhesiveCrawlerMotion::default();
        if attached {
            motion.state = ae::movement::CrawlerState::attached(ae::Vec2::new(0.0, -1.0));
        }
        ae::MotionModel::AdhesiveCrawler(motion)
    };
    let clinging = body(&mut app, 600.0);
    app.world_mut().entity_mut(clinging).insert(crawler(true));
    let falling = body(&mut app, 600.0);
    app.world_mut().entity_mut(falling).insert(crawler(false));
    let driven = body(&mut app, 600.0);
    app.world_mut().entity_mut(driven).insert((crawler(true), DrivingParticipant(PlayerSlot(0))));
    body(&mut app, 600.0);
    // The bodies are near the top border also.
    let near = |side: &str| (format!("room-border:{side}"), vec![clinging]);
    assert_eq!(walled(&mut app), vec![near("right"), near("top")]);
}

/// With the border as a wall, a crawler stays in a room whose side is open and
/// whose floor has a pit; without it, the crawler goes round the outside.
#[test]
fn the_border_holds_a_crawler_in_an_open_room() {
    use ae::movement::{containment::*, MotionModelSpec};
    let size = ae::Vec2::new(480.0, 320.0);
    let mut open = ae::World::new("open", size, ae::Vec2::new(100.0, 270.0), vec![
        ae::Block::solid("floor", ae::Vec2::new(0.0, 288.0), ae::Vec2::new(200.0, 32.0)),
        ae::Block::solid("far floor", ae::Vec2::new(280.0, 288.0), ae::Vec2::new(200.0, 32.0)),
    ]);
    let bounds = ae::Aabb { min: ae::Vec2::ZERO, max: size };
    let crawl = |world: &ae::World, axis: f32| {
        probe_containment(world, MotionModelSpec::AdhesiveCrawler(Default::default()), world.spawn, bounds,
            ContainmentProbe { steps: 6000, ..ContainmentProbe::holding(ae::LocalAxes::new(axis, 0.0)) }.with_body_size(ae::Vec2::new(24.0, 16.0)))
    };
    assert!(!crawl(&open, 1.0).contained() && !crawl(&open, -1.0).contained(), "premise: the crawler leaves the open room");
    open.blocks.extend(super::systems::border_walls(size));
    for axis in [1.0, -1.0] {
        let held = crawl(&open, axis);
        assert!(held.contained(), "left by {:.1}px, ended at {:?}", held.max_escape_px, held.final_pos);
    }
}
