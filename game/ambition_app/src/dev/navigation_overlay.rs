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
    characters::actor::{CharacterForm, character_catalog::CharacterCatalog},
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
    bodies: Query<(&SimId, Entity, &ae::BodyKinematics, &Journey, Option<&Visit>, Option<&Leading>, Option<&Company>, Has<Fighting>, Option<&CharacterForm>)>,
    cameras: Query<&ResolvedCameraSnapshot>,
    menu: Option<Res<ambition_platformer2d::menu::map::MapMenuState>>,
    ledger: Option<Res<ambition_platformer2d::lives::life::LifeLedger>>,
    (book, catalog): (Option<Res<ambition_platformer2d::lives::life::LifeBook>>, Option<Res<CharacterCatalog>>),
    players: Query<(Entity, &SimId, &ae::BodyKinematics), With<ambition_platformer2d::characters::control::DrivingParticipant>>,
) {
    let routes = overlay.shown || developer.as_ref().is_some_and(|d| d.show_navigation);
    let trips = developer.as_ref().is_some_and(|d| d.show_journeys);
    if !trips && !routes { drawings.finish(); return; }
    let Some(navigation) = navigation else { drawings.finish(); return };
    let name = |id: &SimId, form: Option<&CharacterForm>| {
        form.and_then(|form| catalog.as_ref()?.display_name(form.id())).unwrap_or(id.as_str()).to_owned()
    };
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
                for (id, body, kin, journey, leg, lead, company, fights, form) in &bodies {
                    if room_of_body.of(body) != Some(room) { continue; }
                    let at = w2(world, kin.pos);
                    if let Some(leg) = leg { draw_arrow(gizmos, at, w2(world, leg.place), cyan()); }
                    let state = if fights { "fights" } else if journey.wait > 0 || leg.is_some_and(|v| v.paused) || lead.is_some_and(Leading::waits) {
                        "waits"
                    } else if company.is_some_and(|c| c.catching)
                        || lead.is_some_and(|l| (l.player_at - kin.pos).dot(kin.vel) > 0.0) { "catches up" }
                    else if lead.is_some() { "leads" } else { "walks" };
                    let label = format!("{} {state} {:.0} px/s", name(id, form), kin.vel.length());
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
                        let (who, progress) = if let Some(leg) = &record.dormant {
                            let wait = leg.waiting.map_or_else(String::new, |why| format!(" {why:?}"));
                            let left = leg.at().distance(leg.to);
                            (id.as_str().to_owned(), format!("{}  {left:.0} px  {}/{}{wait}", leg.room, leg.walked, leg.ticks))
                        } else if let Some((_, body, kin, journey, visit, lead, _, fights, form)) = bodies.iter().find(|v| v.0 == id) {
                            let here = specs.spec_of(body).map_or("between rooms", |r| r.id.as_str());
                            let progress = if fights {
                                "in combat".to_owned()
                            } else if journey.wait > 0 {
                                format!("retry in {} ticks", journey.wait)
                            } else if lead.is_some_and(Leading::waits) {
                                "waiting for companion".to_owned()
                            } else if let Some(visit) = visit {
                                format!("{:.0} px to next stop", kin.pos.distance(visit.place))
                            } else {
                                "choosing next leg".to_owned()
                            };
                            (name(id, form), format!("{here}  {progress}"))
                        } else {
                            (id.as_str().to_owned(), "between rooms".to_owned())
                        };
                        let label = format!("{who}  {progress}  -> {}", record.place);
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
                    if mini {
                        for (_, e, kin, ..) in &bodies {
                            if room_of_body.of(e) == Some(room) { cross(gizmos, point(kin.pos), cyan()); }
                        }
                    }
                    let Some(ledger) = &ledger else { continue };
                    let members = players.iter().filter(|(e, ..)| room_of_body.of(*e) == Some(room))
                        .flat_map(|(_, guest, _)| ledger.companions_of(guest))
                        .collect::<std::collections::BTreeSet<_>>();
                    let Some(def) = specs.definition_in(room) else { continue };
                    let rooms = specs.rooms();
                    let Some(from) = rooms.room_index_by_id(&def.spec().id) else { continue };
                    let mut at_exit = std::collections::BTreeMap::<String, Vec<String>>::new();
                    let mut mark = |target: ae::Vec2, names: &[String]| {
                        let delta = target - frame.snapshot.center_world;
                        let edge = frame.snapshot.center_world + delta / (delta.abs() / half).max_element().max(1.0) * 0.88;
                        draw_arrow(gizmos, w2(world, edge), w2(world, edge + delta.normalize_or_zero() * 22.0), cyan());
                        for (i, who) in names.iter().enumerate() {
                            gizmos.text_2d(w2(world, edge) + Vec2::Y * (i as f32 * 12.0), who, 10.0, Vec2::ZERO, cyan());
                        }
                    };
                    for id in members {
                        let live = bodies.iter().find(|v| *v.0 == id);
                        let who = name(&id, live.and_then(|v| v.8));
                        if let Some((_, _, kin, ..)) = live.filter(|v| room_of_body.of(v.1) == Some(room)) {
                            if !(kin.pos - frame.snapshot.center_world).abs().cmple(half).all() {
                                mark(kin.pos, &[who]);
                            }
                            continue;
                        }
                        // Group the names of members who are past the same exit.
                        let other = live.and_then(|v| specs.spec_of(v.1)).map(|r| &r.id)
                            .or_else(|| Some(&journeys.as_ref()?.records.get(&id)?.dormant.as_ref()?.room));
                        let Some(to) = other.and_then(|r| rooms.room_index_by_id(r)) else { continue };
                        if let Some(hop) = rooms.route(from, to).and_then(|path| path.into_iter().next()) {
                            at_exit.entry(hop.zone).or_default().push(who);
                        }
                    }
                    for zone in &def.spec().loading_zones {
                        if let Some(names) = at_exit.get(&zone.id) {
                            mark((zone.aabb.min + zone.aabb.max) * 0.5, names);
                        }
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
