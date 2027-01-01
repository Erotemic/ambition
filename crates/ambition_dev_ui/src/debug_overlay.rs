//! Debug drawing for the Bevy sandbox backend.
//!
//! These overlays intentionally live in the Bevy adapter layer. The movement
//! engine exposes simulation state; this module decides how to visualize that
//! state for tuning and feel work.

use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::AabbExt;
use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
use ambition_platformer2d::render::rendering::retained_drawings::{DrawingScope, RetainedDrawings};
use bevy::ecs::system::SystemParam;
use bevy::gizmos::{config::GizmoConfigGroup, gizmos::GizmoBuffer};
use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;

use ambition_platformer2d::dev_tools::DeveloperRuntimeState;
use ambition_platformer2d::dev_tools::dev_tools::DeveloperTools;
use ambition_platformer2d::engine_core::RoomGeometry;
use ambition_platformer2d::engine_core::config::world_to_bevy;
#[cfg(feature = "input")]
use ambition_platformer2d::input::InputAction;
use ambition_platformer2d::input::read_gameplay_control_frame;
use ambition_platformer2d::platformer::schedule::GameMode;
use ambition_platformer2d::render::rendering::CameraViewState;
use ambition_platformer2d::world::rooms::{LoadingZone, LoadingZoneActivation};
#[cfg(feature = "input")]
use leafwing_input_manager::prelude::ActionState;

mod gizmos;
mod prims;
pub use gizmos::*;
pub use prims::*;

// The engine-generic palette, primitives, and world layers live in the shared
// debug-viz module now (`DebugVizPlugin` gives them to any game); this richer
// overlay composes them with its game-specific layers below.
pub(crate) use ambition_platformer2d::render::rendering::debug_viz::{
    blue, cyan, draw_aabb, draw_aabb_styled, draw_arrow, draw_camera_frame,
    draw_combat_tuning_readout, draw_tick_against_drawn, draw_world_geometry,
    engine_delta_to_bevy, gray, green, magenta, red, w2, with_alpha,
    yellow,
};

#[derive(Component, Default)]
pub(crate) struct DebugOverlayDrawing;

#[derive(Component, Default)]
pub(crate) struct DebugLabelDrawing;

/// Draw labels through their room's geometry and native render mask.
pub(crate) fn render_debug_overlay_labels(
    mut drawings: RetainedDrawings<DebugLabelDrawing>,
    worlds: ambition_platformer2d::platformer::lifecycle::LiveRoomOf<RoomGeometry>,
    mut labels: ResMut<DebugOverlayLabels>,
) {
    let rooms: std::collections::BTreeSet<_> = labels.0.iter().map(|label| label.room).collect();
    for room in rooms {
        let Some(world) = worlds.in_room(room) else {
            continue;
        };
        drawings.draw(DrawingScope::Room(room), |picture| {
            for label in labels.0.iter().filter(|label| label.room == room) {
                picture.text_2d(
                    world_to_bevy(&world.0, label.world_pos, 0.0).truncate(),
                    &label.text,
                    DEBUG_LABEL_FONT_PX,
                    Vec2::ZERO,
                    label.color,
                );
            }
        });
    }
    labels.0.clear();
    drawings.finish();
}

#[derive(Component, Default)]
pub(crate) struct ObservedLabelDrawing;

/// Keep each report's labels and context in its own view mask.
pub(crate) fn label_observed_geometry(
    developer_tools: Res<DeveloperTools>,
    frame: Option<Res<ambition_platformer2d::render::rendering::observed_geometry::ObservedGeometryFrame>>,
    mut drawings: RetainedDrawings<ObservedLabelDrawing>,
    worlds: ambition_platformer2d::platformer::lifecycle::LiveRoomOf<RoomGeometry>,
    views: Query<&ambition_platformer2d::sim_view::camera_snapshot::ResolvedCameraSnapshot>,
) {
    let Some(frame) = frame else { drawings.finish(); return };
    for observed in &frame.views {
        let (Some(world), Ok(camera)) = (worlds.in_room(observed.room), views.get(observed.view)) else { continue };
        let Some(shown) = camera.frame() else { continue };
        let turn = bevy::math::Rot2::radians(shown.snapshot.rotation_radians);
        let from_view = |delta: ae::Vec2| {
            let rotated = turn * Vec2::new(delta.x, -delta.y);
            ae::Vec2::new(rotated.x, -rotated.y)
        };
        let corner = shown.snapshot.center_world + from_view(-shown.snapshot.visible_view * 0.5 + ae::Vec2::new(6.0, 10.0));
        let mut legend = Vec::new();
        match &observed.report {
            Ok(report) => {
                legend.push((format!("{} #{} | tick {} | {}", report.context.room,
                    report.context.room_instance, report.context.sim_tick.map_or_else(|| "unavailable".into(), |tick| tick.to_string()),
                    report.context.subject.as_deref().unwrap_or("room view")), Color::WHITE));
                legend.extend(ambition_platformer2d::render::rendering::observed_geometry::observation_legend(&report.layers));
            }
            Err(reason) => legend.push((format!("geometry unavailable: {reason}"), Color::srgb(1.0, 0.3, 0.3))),
        }
        drawings.draw(DrawingScope::View(observed.view), |picture| {
            let mut text_at = |pos, text: &str, color| picture.text_2d(
                bevy::math::Isometry2d::new(world_to_bevy(&world.0, pos, 0.0).truncate(), turn), text,
                DEBUG_LABEL_FONT_PX, Vec2::new(-0.5, 0.5), color,
            );
            for (n, (text, color)) in legend.iter().enumerate() {
                text_at(corner + from_view(ae::Vec2::new(0.0, n as f32 * (DEBUG_LABEL_FONT_PX + 3.0))), text, *color);
            }
            if developer_tools.observed_geometry_only.is_some() {
                if let Ok(report) = &observed.report {
                    for label in ambition_platformer2d::render::rendering::observed_geometry::observation_labels(&report.layers) {
                        text_at(label.at, &label.text, label.color);
                    }
                }
            }
        });
    }
    drawings.finish();
}

#[cfg(not(feature = "input"))]
pub(crate) fn draw_debug_overlay() {}

#[cfg(feature = "input")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_debug_overlay(
    mut drawings: RetainedDrawings<DebugOverlayDrawing>,
    worlds: ambition_platformer2d::platformer::lifecycle::LiveRoomOf<RoomGeometry>,
    dev_state: Res<DeveloperRuntimeState>,
    platform_sets: ambition_platformer2d::platformer::lifecycle::LiveRoomOf<
        ambition_platformer2d::world::collision::MovingPlatformSet,
    >,
    collision: ambition_platformer2d::world::collision::CollisionWorld,
    developer_tools: Res<DeveloperTools>,
    room_specs: ambition_platformer2d::world::rooms::LiveRoomSpecs,
    views: Query<
        (
            Entity,
            &ambition_platformer2d::sim_view::camera_snapshot::ResolvedCameraSnapshot,
            &CameraViewState,
        ),
        With<ambition_platformer2d::sim_view::LocalView>,
    >,
    mode: Res<State<GameMode>>,
    mut overlay_labels: ResMut<DebugOverlayLabels>,
    action_query: Query<(
        &ambition_platformer2d::input::InputParticipant,
        &ActionState<InputAction>,
    )>,
    bodies: Query<(
        Entity,
        ae::body_clusters::BodyClusterQueryDataReadOnly,
        &ae::MotionModel,
        Option<&ambition_platformer2d::characters::actor::BodyHealth>,
        Option<&ambition_platformer2d::sim_view::PresentedPose>,
        Option<&ambition_platformer2d::characters::control::DrivingParticipant>,
    ), With<ambition_platformer2d::characters::actor::CharacterForm>>,
    mut feature_q: FeatureDebugQueries,
    #[cfg(feature = "portal")] portals: Query<(
        Entity,
        &ambition_platformer2d::portal::PlacedPortal,
    )>,
) {
    overlay_labels.0.clear();
    if !dev_state.debug_enabled() || !developer_tools.gizmos_enabled {
        drawings.finish();
        return;
    }
    feature_q
        .bounce_trail
        .0
        .retain(|room, _| worlds.in_room(*room).is_some());
    let shown: std::collections::BTreeSet<_> = views
        .iter()
        .filter_map(|(_, view, _)| view.frame().map(|frame| frame.room))
        .collect();
    let gameplay_active = mode.get().allows_gameplay();
    for live in shown {
        let (Some(world), Some(definition)) =
            (worlds.in_room(live), room_specs.definition_in(live))
        else {
            continue;
        };
        let world = &world.0;
        let room_spec = room_specs.rooms().spec(definition);
        let mut labels = RoomLabels {
            room: live,
            labels: &mut overlay_labels.0,
        };
        drawings.draw(DrawingScope::Room(live), |gizmos| {
            draw_world_geometry(
                gizmos,
                world,
                &developer_tools,
                platform_sets
                    .in_room(live)
                    .map_or(&[][..], |platforms| &platforms.0[..]),
                feature_q
                    .base_gravity
                    .as_deref()
                    .map_or(ae::Vec2::Y, |gravity| gravity.dir_in(Some(live))),
            );
            if developer_tools.show_loading_zones {
                draw_loading_zones(gizmos, world, &room_spec.loading_zones);
                draw_authored_marks(gizmos, world, room_spec);
            }
            let combat = (developer_tools.show_feature_hitboxes || developer_tools.show_player_hitbox
                || developer_tools.show_combat_preview || developer_tools.show_presented_comparison)
                .then(|| feature_q.combat_bodies.read(|body| worlds.room_of(body) == Some(live)).collect::<Vec<_>>());
            if let Some(combat) = &combat {
                if developer_tools.show_combat_preview {
                    for body in combat {
                        let delta = feature_q.body_deltas.get(body.body).map_or(ae::Vec2::ZERO, |pose| pose.delta());
                        draw_combat_tuning_readout(gizmos, world, body, delta);
                    }
                }
                if developer_tools.show_presented_comparison {
                    draw_tick_against_drawn(gizmos, world, combat, &feature_q.body_deltas);
                }
            }
            for (
                entity,
                clusters,
                motion_model,
                health,
                presented,
                driver,
            ) in bodies
                .iter()
                .filter(|(entity, ..)| worlds.room_of(*entity) == Some(live))
            {
                let body_gameplay = gameplay_active
                    && driver.is_none_or(|driver| {
                        feature_q
                            .input_contexts
                            .as_deref()
                            .is_none_or(|contexts| contexts.gameplay_owned(driver.0.0))
                    });
                let actions = driver.filter(|_| body_gameplay).and_then(|driver| {
                    action_query
                        .iter()
                        .find(|(participant, _)| participant.id.0 == driver.0.0)
                        .map(|(_, actions)| actions)
                });
                let draw_pos =
                    presented.map_or(clusters.kinematics.pos, |presented| presented.presented());
                let solids = collision
                    .room(Some(&InRoomInstance(live)))
                    .and_then(|room| room.solids_for(entity));
                draw_body_debug(
                    gizmos,
                    world,
                    &clusters,
                    draw_pos,
                    motion_model,
                    solids.as_deref().unwrap_or(world),
                    actions,
                    body_gameplay,
                    &developer_tools,
                    &mut labels,
                );
                if developer_tools.show_health_bars {
                    let delta = presented.map_or(ae::Vec2::ZERO, |presented| presented.delta());
                    draw_health_bars(
                        gizmos,
                        world,
                        clusters
                            .kinematics
                            .aabb()
                            .translated(delta),
                        health,
                    );
                }
            }
            if developer_tools.show_feature_hitboxes {
                draw_feature_debug(gizmos, world, &feature_q, &developer_tools, &mut labels);
                #[cfg(feature = "portal")]
                draw_portals(
                    gizmos,
                    world,
                    portals
                        .iter()
                        .filter(|(entity, _)| worlds.room_of(*entity) == Some(live))
                        .map(|(_, portal)| portal),
                );
            }
            if let Some(combat) = &combat {
                draw_projectile_debug(gizmos, world, &mut feature_q, &mut labels);
                label_combat_properties(&feature_q, combat, &mut labels);
            }
            if developer_tools.show_feature_hitboxes || developer_tools.show_player_hitbox {
                draw_ground_item_debug(
                    gizmos,
                    world,
                    feature_q.ground_items.as_deref(),
                    live,
                    &developer_tools,
                );
            }
        });
    }
    if developer_tools.show_camera_frame {
        for (view, resolved, camera) in &views {
            if let Some(world) = resolved
                .frame()
                .and_then(|frame| worlds.in_room(frame.room))
            {
                drawings.draw(DrawingScope::View(view), |gizmos| {
                    draw_camera_frame(gizmos, &world.0, camera)
                });
            }
        }
    }
    drawings.finish();
}

#[cfg(all(feature = "test-support", feature = "input"))]
pub mod probe {
    use bevy::prelude::*;

    /// Whether the overlay drew the player's label on the last frame, and how
    /// many labels the renderer left. The renderer drains them in the same
    /// frame, so one probe reads them between the two and one after the
    /// renderer. It holds no collection, so it is not a per-attempt resource.
    #[derive(Resource, Default)]
    pub struct DrawnLabels(pub bool, pub usize);

    fn record_drawn_labels(labels: Res<super::DebugOverlayLabels>, mut drawn: ResMut<DrawnLabels>) {
        drawn.0 = labels.0.iter().any(|label| label.text == "body");
    }

    fn record_undrawn_labels(
        labels: Res<super::DebugOverlayLabels>,
        mut drawn: ResMut<DrawnLabels>,
    ) {
        drawn.1 = labels.0.len();
    }

    pub fn install(app: &mut App) {
        app.init_resource::<DrawnLabels>();
        app.add_systems(
            Update,
            record_drawn_labels
                .after(super::draw_debug_overlay)
                .before(super::render_debug_overlay_labels),
        );
        app.add_systems(
            Update,
            record_undrawn_labels.after(super::render_debug_overlay_labels),
        );
    }

    pub fn cleared(app: &mut App) -> bool {
            app.world_mut()
                .query_filtered::<Entity, Or<(
                    With<super::DebugOverlayDrawing>,
                    With<super::DebugLabelDrawing>
                )>>()
                .iter(app.world())
                .next()
                .is_none()
    }
}
