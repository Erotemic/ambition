//! The navigation overlay: the surface graph a navigating body is advised
//! from, drawn over the room.
//!
//! It draws the graphs in use and the current navigation advice for each room.
//! Enable it with "Navigation Graph" in the developer menu or
//! `capture_scene --nav-overlay`.
//!
//! - green line: a standing surface (where the feet centre can be);
//! - yellow arrow: a hop, from its take-off to its landing;
//! - orange arrow: a drop;
//! - magenta cross: the place a body is going to; cyan cross: the place
//!   beside its target, when a route goes there.

use ambition_platformer2d::actors::body::navigation::NavigationAdvice;
use ambition_platformer2d::actors::body::navigation::RoomNavigation;
use ambition_platformer2d::engine_core::navigation::NavLegKind;
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance, LiveRooms, RoomInstanceRoot};
use ambition_platformer2d::render::rendering::debug_viz::{cyan, draw_arrow, green, magenta, orange, w2, yellow};
use ambition_platformer2d::render::rendering::retained_drawings::{DrawingScope, RetainedDrawings};
use ambition_platformer2d::world::collision::CollisionWorld;
use ambition_platformer2d::world::navigation::geometry_stamp;
use bevy::gizmos::GizmoAsset;
use ambition_platformer2d::{
    actors::body::{direction::Fighting, journey::{Journey, Journeys}, lead::{Company, Leading}, visit::Visit},
    engine_core as ae, platformer::sim_id::SimId,
    sim_view::camera_snapshot::ResolvedCameraSnapshot,
};
use bevy::prelude::*;

/// Draw the navigation overlay, whatever the developer menu says. For a tool.
#[derive(Resource, Default)]
pub struct NavigationOverlay {
    pub shown: bool,
}

#[derive(Component, Default)]
pub(crate) struct NavigationDrawing;

pub(crate) fn navigation_overlay_is_shown_or_drawn(
    overlay: Res<NavigationOverlay>,
    developer: Option<Res<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>>,
    drawings: Query<(), With<NavigationDrawing>>,
) -> bool {
    overlay.shown || developer.is_some_and(|developer| developer.show_navigation || developer.show_journeys) || !drawings.is_empty()
}

pub(crate) fn draw_navigation_overlay(
    overlay: Res<NavigationOverlay>,
    developer: Option<Res<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>>,
    mut drawings: RetainedDrawings<NavigationDrawing>,
    collision: CollisionWorld,
    specs: ambition_platformer2d::world::rooms::LiveRoomSpecs,
    roots: Query<&LiveRoomInstance, With<RoomInstanceRoot>>,
    room_of_body: LiveRooms,
    navigation: Option<Res<RoomNavigation>>,
    advice: Option<Res<NavigationAdvice>>,
    journeys: Option<Res<Journeys>>,
    bodies: Query<(&SimId, Entity, &ae::BodyKinematics, &Journey, Option<&Visit>, Option<&Leading>, Option<&Company>, Has<Fighting>)>,
    cameras: Query<&ResolvedCameraSnapshot>,
    menu: Option<Res<ambition_platformer2d::menu::map::MapMenuState>>,
    ledger: Option<Res<ambition_platformer2d::lives::life::LifeLedger>>,
    book: Option<Res<ambition_platformer2d::lives::life::LifeBook>>,
    players: Query<(Entity, &SimId, &ae::BodyKinematics), With<ambition_platformer2d::characters::control::DrivingParticipant>>,
) {
    let routes = overlay.shown || developer.as_ref().is_some_and(|d| d.show_navigation);
    let trips = developer.as_ref().is_some_and(|d| d.show_journeys);
    if !trips && !routes { drawings.finish(); return; }
    let Some(navigation) = navigation else { drawings.finish(); return };
    for &room in &roots {
        let Some(walls) = collision.room(Some(&InRoomInstance(room))) else {
            continue;
        };
        let world = walls.base();
        let stamp = geometry_stamp(&walls.navigation_ground(), &specs.edge_barriers(room));
        let mut graphs = navigation.graphs_in_use_stamped(stamp).peekable();
        let mut room_advice = advice.iter().flat_map(|advice| advice.iter())
            .filter(|(body, _)| room_of_body.of(*body) == Some(room)).peekable();
        if !trips && graphs.peek().is_none() && room_advice.peek().is_none() {
            continue;
        }
        drawings.draw(DrawingScope::Room(room), |gizmos| {
            if trips {
                for (id, body, kin, journey, leg, lead, company, fights) in &bodies {
                    if room_of_body.of(body) != Some(room) { continue; }
                    let at = w2(world, kin.pos);
                    if let Some(leg) = leg { draw_arrow(gizmos, at, w2(world, leg.place), cyan()); }
                    let state = if fights { "fights" } else if journey.is_blocked() || lead.is_some_and(Leading::waits) {
                        "waits"
                    } else if company.is_some_and(|c| c.catching) { "catches up" }
                    else if lead.is_some() { "leads" } else { "walks" };
                    let label = format!("{} {state} {:.0} px/s", id.as_str(), kin.vel.length());
                    gizmos.text_2d(at + Vec2::Y * 42.0, &label, 10.0, Vec2::ZERO, cyan());
                }
                for frame in cameras.iter().filter_map(|cam| cam.frame()).filter(|f| f.room == room) {
                    let half = frame.snapshot.visible_view * 0.5;
                    let corner = frame.snapshot.center_world - half;
                    let mut line = corner + ae::Vec2::splat(16.0);
                    if let (Some(ledger), Some(book), Some(journeys)) = (&ledger, &book, &journeys) {
                        for label in ledger.trip_progress(book, journeys) {
                            gizmos.text_2d(w2(world, line), &label, 10.0, Vec2::ZERO, green());
                            line.y += 14.0;
                        }
                    }
                    for (id, record) in journeys.iter().flat_map(|j| j.records.iter()) {
                        let progress = if let Some(leg) = &record.dormant {
                            format!("{} {}/{} {:?}", leg.room, leg.walked, leg.ticks, leg.waiting)
                        } else {
                            bodies.iter().find(|v| v.0 == id).and_then(|v| specs.spec_of(v.1))
                                .map_or_else(|| "between rooms".into(), |r| r.id.clone())
                        };
                        let label = format!("{}  {progress}  -> {}", id.as_str(), record.place);
                        gizmos.text_2d(w2(world, line), &label, 10.0, Vec2::ZERO, yellow());
                        line.y += 14.0;
                    }
                    let scale = (half.x * 0.6 / world.size.x).min(half.y * 0.5 / world.size.y);
                    let inset = frame.snapshot.center_world + ae::Vec2::new(half.x * 0.33, -half.y * 0.85);
                    let point = |p| w2(world, inset + p * scale);
                    let mini = menu.as_ref().is_some_and(|map| map.minimap_enabled);
                    if mini {
                        for block in world.blocks.iter().filter(|b| matches!(b.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay)) {
                            let a = block.aabb.min;
                            gizmos.line_2d(point(a), point(ae::Vec2::new(block.aabb.max.x, a.y)), green());
                        }
                        if let Some(def) = specs.definition_in(room) {
                            for zone in &def.spec().loading_zones { cross(gizmos, point(zone.aabb.min), yellow()); }
                        }
                        for (e, _, kin) in &players {
                            if room_of_body.of(e) == Some(room) { cross(gizmos, point(kin.pos), magenta()); }
                        }
                    }
                    for (id, e, kin, journey, ..) in &bodies {
                        if room_of_body.of(e) != Some(room) { continue; }
                        if mini { cross(gizmos, point(kin.pos), cyan()); }
                        let delta = kin.pos - frame.snapshot.center_world;
                        if journey.commitment.is_none() || delta.abs().cmple(half).all() { continue; }
                        if !ledger.as_ref().is_some_and(|ledger| players.iter().any(|(e, guest, _)| {
                            room_of_body.of(e) == Some(room) && ledger.companions_of(guest).any(|member| member == *id)
                        })) { continue; }
                        let edge = frame.snapshot.center_world + delta / (delta.abs() / half).max_element() * 0.88;
                        draw_arrow(gizmos, w2(world, edge), w2(world, edge + delta.normalize_or_zero() * 22.0), cyan());
                        gizmos.text_2d(w2(world, edge), id.as_str(), 10.0, Vec2::ZERO, cyan());
                    }
                }
            }
            if !routes { return; }
            for graph in graphs {
                for surface in &graph.ground.surfaces {
                    let left = graph.ground.frame.point(surface.left, surface.top);
                    let right = graph.ground.frame.point(surface.right, surface.top);
                    for lift in [2.0, 4.0] {
                        let up = graph.ground.frame.down * -lift;
                        gizmos.line_2d(w2(world, left + up), w2(world, right + up), green());
                    }
                }
                for link in &graph.links {
                    let color = if link.leg.kind == NavLegKind::Drop { orange() } else { yellow() };
                    draw_arrow(gizmos, w2(world, link.leg.takeoff), w2(world, link.leg.land), color);
                }
            }
            for (_, advice) in room_advice {
                if let Some(goal) = advice.goal {
                    cross(gizmos, w2(world, goal), magenta());
                }
                if let Some(place) = advice.target_place {
                    cross(gizmos, w2(world, place), cyan());
                }
            }
        });
    }
    drawings.finish();
}

fn cross(gizmos: &mut GizmoAsset, at: Vec2, color: Color) {
    let rising = Vec2::new(10.0, 10.0);
    let falling = Vec2::new(10.0, -10.0);
    gizmos.line_2d(at - rising, at + rising, color);
    gizmos.line_2d(at - falling, at + falling, color);
}
