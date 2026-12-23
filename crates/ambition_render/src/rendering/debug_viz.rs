//! Engine-generic debug visualizations: the F1 gizmo layers any game can use.
//!
//! The movement engine exposes simulation state; this module draws the
//! generic part: world collision blocks (colour-keyed by `BlockKind`),
//! momentum surface chains with normal and tangent quills, rebound-pad
//! impulses, moving platforms, room bounds, grids, and a body/feature layer.
//! That layer reads the sim-view read models (`BodyPoseView`,
//! `FeatureViewIndex`), never live sim components, so it works in any host
//! that renders.
//!
//! Two consumers:
//!
//! - [`DebugVizPlugin`]: the whole package for a game with no debug stack of
//!   its own (the demo apps). An F1 toggle on the shared
//!   [`DeveloperRuntimeState::debug`] seam, plus one draw system. The viz
//!   starts off.
//! - The sandbox's overlay (`ambition_app::dev::debug_overlay`) imports the
//!   layer functions and adds game-specific layers (authored combat volumes,
//!   boss clusters, LDtk spine, portals). It does not add the plugin; it owns
//!   its hotkeys.
//!
//! This module draws shapes only; it is not a dev HUD.

use super::retained_drawings::{DrawingScope, RetainedDrawings};
use ambition_dev_tools::DeveloperRuntimeState;
use ambition_dev_tools::dev_tools::DeveloperTools;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_core::{AabbExt, RoomGeometry};
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_world::collision::MovingPlatformSet;
use ambition_platformer2d_world::platforms::MovingPlatformState;
use ambition_sim_view::{BodyPoseView, CombatBodyGeometry, FeatureViewIndex};
use bevy::gizmos::{config::GizmoConfigGroup, gizmos::GizmoBuffer};
use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;

#[derive(Component, Default)]
pub struct DebugVizDrawing;

// ───────────────────────────── palette ─────────────────────────────

pub fn cyan() -> Color {
    Color::srgba(0.30, 0.92, 1.00, 0.92)
}
pub fn blue() -> Color {
    Color::srgba(0.30, 0.55, 1.00, 0.90)
}
pub fn green() -> Color {
    Color::srgba(0.25, 1.00, 0.45, 0.90)
}
pub fn yellow() -> Color {
    Color::srgba(1.00, 0.92, 0.22, 0.95)
}
pub fn orange() -> Color {
    Color::srgba(1.00, 0.55, 0.16, 0.90)
}
pub fn magenta() -> Color {
    Color::srgba(1.00, 0.32, 0.92, 0.88)
}
pub fn red() -> Color {
    Color::srgba(1.00, 0.18, 0.22, 0.82)
}
pub fn white_dim() -> Color {
    Color::srgba(0.90, 0.95, 1.00, 0.40)
}
pub fn gray() -> Color {
    Color::srgba(0.62, 0.66, 0.75, 0.46)
}

// ──────────────────────────── primitives ────────────────────────────

pub fn with_alpha(color: Color, alpha: f32) -> Color {
    let srgba = color.to_srgba();
    Color::srgba(srgba.red, srgba.green, srgba.blue, alpha.clamp(0.0, 1.0))
}

/// World-space point → Bevy 2D gizmo space (the y-flip in one place).
pub fn w2(world: &ae::World, p: ae::Vec2) -> BVec2 {
    world_to_bevy(world, p, 0.0).truncate()
}

/// World-space delta (direction/offset) → Bevy 2D (y-flip, no origin shift).
pub fn engine_delta_to_bevy(delta: ae::Vec2) -> BVec2 {
    BVec2::new(delta.x, -delta.y)
}

pub fn draw_aabb(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    aabb: ae::Aabb,
    color: Color,
) {
    let min = aabb.min;
    let max = aabb.max;
    let tl = w2(world, ae::Vec2::new(min.x, min.y));
    let tr = w2(world, ae::Vec2::new(max.x, min.y));
    let br = w2(world, ae::Vec2::new(max.x, max.y));
    let bl = w2(world, ae::Vec2::new(min.x, max.y));
    gizmos.line_2d(tl, tr, color);
    gizmos.line_2d(tr, br, color);
    gizmos.line_2d(br, bl, color);
    gizmos.line_2d(bl, tl, color);
}

/// Outline + optional translucent fill. Fills are controlled directly by the
/// current debug view mode instead of being coupled to sprite hiding; choose
/// Collision/Combat/Triggers when the filled volume view is useful.
pub fn draw_aabb_styled(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    aabb: ae::Aabb,
    color: Color,
    developer_tools: &DeveloperTools,
) {
    draw_aabb(gizmos, world, aabb, color);
    if !developer_tools.fill_debug_boxes {
        return;
    }
    let size = aabb.half_size() * 2.0;
    let center = w2(world, aabb.center());
    let fill = with_alpha(color, 0.22);
    // `rect_2d` draws only an outline. For a fill, draw horizontal lines
    // 2px apart. This works on every gizmo backend without a mesh path, and
    // the cost is small (AABBs are small and the toggle is usually off).
    let step = 2.0;
    let half_h = (size.y * 0.5).max(0.5);
    let mut y = -half_h;
    while y < half_h {
        let a = BVec2::new(center.x - size.x * 0.5, center.y + y);
        let b = BVec2::new(center.x + size.x * 0.5, center.y + y);
        gizmos.line_2d(a, b, fill);
        y += step;
    }
}

/// Tick against drawn (GOBS-4): each body's collision box where the
/// simulation tick put it (magenta) and where this frame draws it (white,
/// `PresentedPose::delta` away), joined centre to centre. The other layers
/// draw one or the other; this draws both, so a gap between the art and the
/// physics is seen as a gap, not inferred.
pub fn draw_tick_against_drawn(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    combat: &[ambition_sim_view::CombatBodyGeometryView],
    bodies: &bevy::prelude::Query<&ambition_sim_view::presented_pose::PresentedPose>,
) {
    for body in combat {
        let Ok(pose) = bodies.get(body.body) else { continue };
        let delta = pose.delta();
        let drawn = body.collision.translated(delta);
        draw_aabb(gizmos, world, body.collision, magenta());
        draw_aabb(gizmos, world, drawn, Color::WHITE);
        gizmos.line_2d(w2(world, body.collision.center()), w2(world, drawn.center()), Color::WHITE);
    }
}

/// The tuning readout: what a designer reads instead of a log.
///
/// Drawn per body with gizmos only, so it needs no font. Four facts:
///
/// * A phase bar above the body: the move's duration as a track, filled to
///   the clock, coloured by the authored window (Startup yellow, Active red,
///   Recovery blue). Shows whether a connect happened in active or in
///   recovery.
/// * A launch arrow during hitstun: the velocity the body was thrown with,
///   which is what knockback tuning is about.
/// * Two facing ticks: the body's live facing above, the move's committed
///   attack orientation below. When they differ, it is visible.
/// * Lock bars under the body: hitstun, hitlag, and landing lag as three
///   lengths. On screen all three look like "the fighter is not moving".
///
/// No controller, faction, or primary-player check: it draws every combat
/// body the read model publishes.
pub fn draw_combat_tuning_readout(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    body: &ambition_sim_view::CombatBodyGeometryView,
    // The readout hangs off the body's box, so it takes the same translation
    // as the box.
    delta: ae::Vec2,
) {
    /// Width of the phase / lock tracks, in world px.
    const TRACK_W: f32 = 44.0;
    /// Gap above the body's box for the phase track.
    const TRACK_GAP: f32 = 10.0;

    let center = body.collision.center() + delta;
    let half = body.collision.half_size();
    let left = center.x - TRACK_W * 0.5;

    // ── the move timeline ────────────────────────────────────────────────
    if let Some(state) = &body.move_state {
        let y = center.y - half.y - TRACK_GAP;
        let track_l = w2(world, ae::Vec2::new(left, y));
        let track_r = w2(world, ae::Vec2::new(left + TRACK_W, y));
        gizmos.line_2d(track_l, track_r, with_alpha(white_dim(), 0.55));

        let progress = if state.duration_s > 0.0 {
            (state.elapsed_s / state.duration_s).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let phase_color = match state.phase {
            Some(ambition_entity_catalog::WindowTag::Startup) => yellow(),
            Some(ambition_entity_catalog::WindowTag::Active) => red(),
            Some(ambition_entity_catalog::WindowTag::Recovery) => blue(),
            // Invuln, Armor, and Cancel windows read as "some authored window"
            // until a designer needs them told apart.
            Some(_) => cyan(),
            None => white_dim(),
        };
        let filled = w2(world, ae::Vec2::new(left + TRACK_W * progress, y));
        gizmos.line_2d(track_l, filled, phase_color);
        // A connect already banked — why a cancel became available.
        if state.landed_hit {
            let tick_top = w2(world, ae::Vec2::new(left + TRACK_W * progress, y - 3.0));
            gizmos.line_2d(filled, tick_top, cyan());
        }

        // The move's committed orientation, below the body's live one.
        let facing_y = center.y + half.y + 6.0;
        gizmos.line_2d(
            w2(world, ae::Vec2::new(center.x, facing_y)),
            w2(
                world,
                ae::Vec2::new(center.x + state.attack_facing * 12.0, facing_y),
            ),
            red(),
        );
    }

    // The body's live facing.
    let live_y = center.y - half.y - 4.0;
    gizmos.line_2d(
        w2(world, ae::Vec2::new(center.x, live_y)),
        w2(world, ae::Vec2::new(center.x + body.facing * 12.0, live_y)),
        with_alpha(white_dim(), 0.8),
    );

    // ── the launch that put this body in hitstun ─────────────────────────
    if body.hitstun_s > 0.0 && body.velocity.length_squared() > 1.0 {
        draw_arrow(
            gizmos,
            w2(world, center),
            w2(world, center + body.velocity * 0.12),
            orange(),
        );
    }

    // ── three locks that look the same on screen ─────────────────────────
    let locks = [
        (body.hitstun_s, cyan()),
        (body.hitlag_s, red()),
        (body.landing_lag_s, yellow()),
        (body.jump_squat_s, green()),
    ];
    for (row, (seconds, color)) in locks.iter().enumerate() {
        if *seconds <= 0.0 {
            continue;
        }
        // A half-second lock fills the track; longer values are clamped so a
        // very long lock stays on screen.
        let width = (seconds / 0.5).clamp(0.0, 1.0) * TRACK_W;
        let y = center.y + half.y + 10.0 + row as f32 * 3.0;
        gizmos.line_2d(
            w2(world, ae::Vec2::new(left, y)),
            w2(world, ae::Vec2::new(left + width, y)),
            *color,
        );
    }
}

pub fn draw_arrow(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    start: BVec2,
    end: BVec2,
    color: Color,
) {
    gizmos.line_2d(start, end, color);
    let delta = end - start;
    let len = delta.length();
    if len <= 1.0 {
        return;
    }
    let dir = delta / len;
    let side = BVec2::new(-dir.y, dir.x);
    let head = 9.0_f32.min(len * 0.28);
    gizmos.line_2d(end, end - dir * head + side * head * 0.55, color);
    gizmos.line_2d(end, end - dir * head - side * head * 0.55, color);
}

// ─────────────────────────── world layers ───────────────────────────

pub fn draw_room_bounds(gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>, world: &ae::World) {
    let room = ae::aabb_from_min_size(ae::Vec2::ZERO, world.size);
    draw_aabb(gizmos, world, room, white_dim());
}

/// Where the world ends, drawn beside where it is bounded. Shares
/// `show_room_bounds` with the room bounds.
///
/// `gravity_dir` matters: the gate measures every margin along the body's own
/// `down`, so a line at `y = size.y + margin` is correct only under
/// down-gravity (wrong in the Noether Chamber). The lines are rotated through
/// the live frame, like the gate.
///
/// The fall line is always drawn: every room has one. Side and ceiling lines
/// appear only when the stage opts in, so a missing line means that direction
/// does not kill.
pub fn draw_world_edges(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    gravity_dir: ae::Vec2,
) {
    // Red: crossing this is death. The opt-in pair is dimmer, so the
    // always-live direction reads as the default.
    let fall = Color::srgba(1.0, 0.25, 0.25, 0.55);
    let opt_in = Color::srgba(1.0, 0.45, 0.30, 0.42);
    for line in world_edge_lines(world, gravity_dir) {
        let color = if line.always_lethal { fall } else { opt_in };
        gizmos.line_2d(w2(world, line.from), w2(world, line.to), color);
    }
}

/// One drawn world-edge boundary, in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldEdgeLine {
    pub from: ae::Vec2,
    pub to: ae::Vec2,
    /// Whether this direction ends a body unconditionally (the fall margin) or
    /// only because the stage opted in (the side and rise margins).
    pub always_lethal: bool,
}

/// The out-of-bounds boundaries of `world` as world-space segments, in the
/// body's frame.
///
/// Pure and separate from drawing, so the geometry can be tested: margins are
/// measured along the body's own `down`, which a fixed `+y` line gets wrong
/// under other gravity. A segment can be asserted; a gizmo call cannot.
pub fn world_edge_lines(world: &ae::World, gravity_dir: ae::Vec2) -> Vec<WorldEdgeLine> {
    let frame = ae::AccelerationFrame::new(gravity_dir);
    let centre = world.size * 0.5;
    // Half-extents along the body's own axes, so a sideways-gravity room
    // reports its own "how far down".
    let half_side = centre.dot(frame.side).abs();
    let half_fall = centre.dot(frame.down).abs();

    // A segment perpendicular to `axis`, `distance` along it from the
    // centre, extended past the room so it reads as a boundary.
    let segment = |axis: ae::Vec2, distance: f32, span: f32, always_lethal: bool| {
        let along = axis * distance;
        let across = ae::Vec2::new(-axis.y, axis.x) * (span + 240.0);
        WorldEdgeLine {
            from: centre + along - across,
            to: centre + along + across,
            always_lethal,
        }
    };

    // The fall line is always present. The other two appear only when the
    // stage opts in.
    let mut lines = vec![segment(
        frame.down,
        half_fall + world.edges.fall,
        half_side,
        true,
    )];
    if let Some(margin) = world.edges.rise {
        lines.push(segment(-frame.down, half_fall + margin, half_side, false));
    }
    if let Some(margin) = world.edges.side {
        lines.push(segment(frame.side, half_side + margin, half_fall, false));
        lines.push(segment(-frame.side, half_side + margin, half_fall, false));
    }
    lines
}

pub fn draw_micro_grid(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    minor: f32,
    major: f32,
) {
    if minor <= 0.0 || major <= 0.0 {
        return;
    }
    let minor_color = Color::srgba(0.45, 0.55, 0.70, 0.13);
    let major_color = Color::srgba(0.70, 0.80, 1.00, 0.23);
    let cols = (world.size.x / minor).ceil() as i32;
    let rows = (world.size.y / minor).ceil() as i32;
    for i in 0..=cols {
        let x = (i as f32 * minor).min(world.size.x);
        let is_major = (x / major).fract().abs() < 0.01;
        let color = if is_major { major_color } else { minor_color };
        gizmos.line_2d(
            w2(world, ae::Vec2::new(x, 0.0)),
            w2(world, ae::Vec2::new(x, world.size.y)),
            color,
        );
    }
    for i in 0..=rows {
        let y = (i as f32 * minor).min(world.size.y);
        let is_major = (y / major).fract().abs() < 0.01;
        let color = if is_major { major_color } else { minor_color };
        gizmos.line_2d(
            w2(world, ae::Vec2::new(0.0, y)),
            w2(world, ae::Vec2::new(world.size.x, y)),
            color,
        );
    }
}

/// Coarse grid drawn with gizmos. Used when `DebugArtMode::Hidden` removes the
/// authored sprite grid, so there is still a spatial reference. Spacing is
/// [`ambition_platformer2d_core::config::GRID_STEP`], like the sprite grid.
pub fn draw_world_grid(gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>, world: &ae::World) {
    let step = ambition_platformer2d_core::config::GRID_STEP;
    if step <= 0.0 {
        return;
    }
    let color = Color::srgba(0.45, 0.55, 0.70, 0.32);
    let cols = (world.size.x / step).ceil() as i32;
    let rows = (world.size.y / step).ceil() as i32;
    for i in 0..=cols {
        let x = (i as f32 * step).min(world.size.x);
        gizmos.line_2d(
            w2(world, ae::Vec2::new(x, 0.0)),
            w2(world, ae::Vec2::new(x, world.size.y)),
            color,
        );
    }
    for j in 0..=rows {
        let y = (j as f32 * step).min(world.size.y);
        gizmos.line_2d(
            w2(world, ae::Vec2::new(0.0, y)),
            w2(world, ae::Vec2::new(world.size.x, y)),
            color,
        );
    }
}

/// Draw the tangent and normal of each ride surface segment.
fn draw_surface_vectors(gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>, world: &ae::World) {
    let normal_color = Color::srgba(1.00, 0.90, 0.20, 0.85); // yellow — ridden side
    let tangent_color = Color::srgba(0.40, 1.00, 0.55, 0.75); // green — arc direction
    for chain in &world.chains {
        for i in 0..chain.segment_count() {
            let (a, b) = chain.segment(i);
            let mid = (a + b) * 0.5;
            // Normal + tangent quills (world-space lengths; handles the flip).
            let n = chain.normal(i);
            let t = chain.tangent(i);
            gizmos.line_2d(w2(world, mid), w2(world, mid + n * 22.0), normal_color);
            gizmos.line_2d(w2(world, mid), w2(world, mid + t * 14.0), tangent_color);
        }
    }
}

pub fn draw_rebound_vectors(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
) {
    for block in &world.blocks {
        let ae::BlockKind::Rebound { impulse } = block.kind else {
            continue;
        };
        let start = w2(world, block.aabb.center());
        let direction = impulse.normalize_or(ae::Vec2::new(0.0, -1.0));
        let end = start + engine_delta_to_bevy(direction * 70.0);
        draw_arrow(gizmos, start, end, orange());
    }
}

pub fn draw_moving_platform_debug(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    moving_platforms: &[MovingPlatformState],
) {
    for platform in moving_platforms {
        let aabb = platform.aabb();
        draw_aabb(gizmos, world, aabb, blue());
        let center = w2(world, aabb.center());
        draw_arrow(gizmos, center, center + BVec2::new(44.0, 0.0), blue());
    }
}

// ─────────────────────────── the plugin ───────────────────────────

/// The opt-in F1 debug-visualization package for a game host: an F1 toggle on
/// the shared [`DeveloperRuntimeState::debug`] seam plus one draw pass over
/// the generic layers and a body/feature layer from the sim-view read models.
/// Shapes only. The per-layer [`DeveloperTools`] flags choose what F1 shows.
///
/// The sandbox app does not add this plugin; it uses the layer functions in
/// its own overlay and owns its hotkeys.
pub struct DebugVizPlugin {
    /// Whether the viz starts enabled. Games default to `false`: gameplay
    /// first, F1 to peek under the hood.
    pub start_enabled: bool,
}

impl Default for DebugVizPlugin {
    fn default() -> Self {
        Self {
            start_enabled: false,
        }
    }
}

impl Plugin for DebugVizPlugin {
    fn build(&self, app: &mut App) {
        // Thin-host safety: the shared sim stack normally owns these, but the
        // plugin must not panic without it.
        app.add_message::<ambition_platformer2d_shared_tangle::developer_hotkeys::DeveloperAction>(
        );
        app.init_resource::<DeveloperRuntimeState>();
        app.init_resource::<DeveloperTools>();
        app.init_resource::<FeatureViewIndex>();
        if !app.is_plugin_added::<super::observed_geometry::ObservedGeometryPlugin>() {
            app.add_plugins(super::observed_geometry::ObservedGeometryPlugin);
        }
        let start_enabled = self.start_enabled;
        app.add_systems(
            Startup,
            move |mut dev_state: ResMut<DeveloperRuntimeState>| {
                // Shared state defaults to off; an embedding host can opt in for a
                // diagnostic build.
                dev_state.debug = start_enabled;
            },
        );
        // `.after(PresentedPoseSet)`: the overlay draws bodies and features at
        // their presented positions, so the resample must run first. Without
        // the edge Bevy picks an order for the conflict, and here it picked the
        // wrong one: the box used last frame's pose through this frame's camera
        // and shook beside a still sprite.
        app.add_systems(
            Update,
            (
                toggle_debug_viz,
                draw_debug_viz
                    .after(ambition_sim_view::PresentedPoseSet)
                    // Simulation-only hosts do not install gizmo assets.
                    .run_if(
                        bevy::ecs::schedule::common_conditions::resource_exists::<
                            bevy::asset::Assets<bevy::gizmos::GizmoAsset>,
                        >,
                    ),
            )
                .chain(),
        );
    }
}

/// F1 toggles the shared debug flag, the same seam the sandbox's hotkeys and
/// the portal debug overlay bridge read.
pub fn toggle_debug_viz(
    mut actions: MessageReader<
        ambition_platformer2d_shared_tangle::developer_hotkeys::DeveloperAction,
    >,
    mut dev_state: ResMut<DeveloperRuntimeState>,
) {
    if actions.read().any(|action| {
        *action
            == ambition_platformer2d_shared_tangle::developer_hotkeys::DeveloperAction::ToggleDebugOverlay
    }) {
        dev_state.debug = !dev_state.debug;
    }
}

/// The feature rows whose feature is in live room `room`.
pub(crate) fn features_in(
    features: &FeatureViewIndex,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
) -> impl Iterator<Item = (&str, &ambition_sim_view::FeatureView)> {
    features
        .iter()
        .filter(move |(_, view)| view.room == Some(room))
}

/// Draw one view's requested and visible camera frames.
pub fn draw_camera_frame(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    view: &ambition_sim_view::camera_snapshot::CameraViewState,
) {
    let requested = ae::Aabb::new(view.target_world, view.requested_view * 0.5);
    let visible = ae::Aabb::new(view.center_world, view.visible_view * 0.5);
    draw_aabb(gizmos, world, visible, Color::srgba(0.20, 0.95, 1.00, 0.22));
    draw_aabb(
        gizmos,
        world,
        requested,
        Color::srgba(1.00, 0.95, 0.20, 0.22),
    );
}

/// Draw the common F1 world layers with this room's geometry and gravity.
pub fn draw_world_geometry(
    gizmos: &mut GizmoBuffer<impl GizmoConfigGroup, ()>,
    world: &ae::World,
    developer_tools: &DeveloperTools,
    platforms: &[MovingPlatformState],
    gravity_dir: ae::Vec2,
) {
    if developer_tools.show_room_bounds {
        draw_room_bounds(gizmos, world);
        draw_world_edges(gizmos, world, gravity_dir);
    }
    if developer_tools.show_surface_vectors {
        draw_surface_vectors(gizmos, world);
    }
    if developer_tools.show_micro_grid {
        draw_micro_grid(gizmos, world, 8.0, 16.0);
    }
    if developer_tools.debug_art_mode == ambition_dev_tools::dev_tools::DebugArtMode::Hidden {
        draw_world_grid(gizmos, world);
    }
    if developer_tools.show_rebound_vectors {
        draw_rebound_vectors(gizmos, world);
    }
    if developer_tools.show_moving_platform {
        draw_moving_platform_debug(gizmos, world, platforms);
    }
}

/// One pass over the generic layers. Bodies and features come from the
/// sim-view read models, never live sim clusters.
#[allow(clippy::too_many_arguments)]
pub fn draw_debug_viz(
    mut drawings: RetainedDrawings<DebugVizDrawing>,
    views: Query<
        (
            Entity,
            &ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot,
            &ambition_sim_view::camera_snapshot::CameraViewState,
        ),
        With<ambition_sim_view::LocalView>,
    >,
    worlds: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<RoomGeometry>,
    dev_state: Res<DeveloperRuntimeState>,
    developer_tools: Res<DeveloperTools>,
    platform_sets: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<MovingPlatformSet>,
    features: Res<FeatureViewIndex>,
    combat_bodies: CombatBodyGeometry,
    // Gizmos are drawn through the camera, which moves on the render clock.
    // A box at the raw tick pose is a step function seen by a smooth camera,
    // so it shakes at the tick rate. Sampling the same frame clock as the
    // camera and sprite keeps it still; size, shape, and relation to the
    // art are unchanged.
    presented_features: Res<ambition_sim_view::PresentedFeaturePoses>,
    bodies: Query<(
        Entity,
        &BodyPoseView,
        Option<&ambition_sim_view::PresentedPose>,
    )>,
    // The body presentation translation for every body in the combat view,
    // including bosses and actors, which `bodies` cannot reach
    // (`BodyPoseView` is player-bodied only).
    presented_bodies: Query<&ambition_sim_view::PresentedPose>,
    // Live gravity for the world-edge lines. `Option` because headless and
    // test apps do not insert it; then "down" is used.
    gravity: Option<Res<ambition_platformer2d_shared_tangle::gravity::BaseGravity>>,
) {
    if !dev_state.debug_enabled() || !developer_tools.gizmos_enabled {
        drawings.finish();
        return;
    }
    let shown: std::collections::BTreeSet<_> = views
        .iter()
        .filter_map(|(_, view, _)| view.frame().map(|frame| frame.room))
        .collect();
    for room in shown {
        let Some(world) = worlds.in_room(room) else {
            continue;
        };
        let world = &world.0;
        drawings.draw(DrawingScope::Room(room), |gizmos| {
            // Only what is in the shown room is drawn, by that room's geometry.
            let shown_here = |entity: Entity| worlds.room_of(entity) == Some(room);
            draw_world_geometry(
                gizmos,
                world,
                &developer_tools,
                platform_sets
                    .in_room(room)
                    .map_or(&[][..], |platforms| &platforms.0[..]),
                gravity
                    .as_deref()
                    .map_or(ae::Vec2::Y, |gravity| gravity.dir_in(Some(room))),
            );
            if developer_tools.show_player_vectors {
                for (_, pose, presented) in bodies.iter().filter(|(body, _, _)| shown_here(*body)) {
                    let draw_pos = ambition_sim_view::presented_pose::draw_pos(pose, presented);
                    let start = w2(world, draw_pos);
                    // Velocity at ~0.15s of travel; facing as a short baseline tick.
                    draw_arrow(
                        gizmos,
                        start,
                        start + engine_delta_to_bevy(pose.vel * 0.15),
                        green(),
                    );
                    let facing = ae::Vec2::new(pose.facing.signum() * 18.0, 0.0);
                    draw_arrow(
                        gizmos,
                        start,
                        start + engine_delta_to_bevy(facing),
                        yellow(),
                    );
                }
            }
            if developer_tools.show_feature_hitboxes {
                for (id, view) in features_in(&features, room) {
                    let color = match view.kind {
                        FeatureVisualKind::Actor => continue,
                        FeatureVisualKind::Hazard => red(),
                        FeatureVisualKind::Breakable => orange(),
                        FeatureVisualKind::Chest => green(),
                        FeatureVisualKind::Pickup => cyan(),
                        FeatureVisualKind::Switch if view.switch_on => green(),
                        FeatureVisualKind::Switch => red(),
                    };
                    // Same frame clock as the body box above, so an enemy's gizmo does not
                    // shake against the camera.
                    let aabb =
                        ae::Aabb::new(presented_features.presented(id, view.room, view.pos), view.size * 0.5);
                    draw_aabb_styled(gizmos, world, aabb, color, &developer_tools);
                }
            }
            if developer_tools.show_combat_preview || developer_tools.show_presented_comparison {
                let combat: Vec<_> = combat_bodies.read(shown_here).collect();
                if developer_tools.show_combat_preview {
                    for body in &combat {
                        let delta = presented_bodies.get(body.body).map_or(ae::Vec2::ZERO, |pose| pose.delta());
                        draw_combat_tuning_readout(gizmos, world, body, delta);
                    }
                }
                if developer_tools.show_presented_comparison {
                    draw_tick_against_drawn(gizmos, world, &combat, &presented_bodies);
                }
            }
        });
    }
    if developer_tools.show_camera_frame {
        for (view, resolved, camera) in &views {
            if let Some(world) = resolved.frame().and_then(|frame| worlds.in_room(frame.room)) {
                drawings.draw(DrawingScope::View(view), |gizmos| draw_camera_frame(gizmos, &world.0, camera));
            }
        }
    }
    drawings.finish();
}

#[cfg(test)]
mod world_edge_overlay_tests {
    use super::*;

    fn stage(side: Option<f32>, ceiling: Option<f32>) -> ae::World {
        let mut world = ae::World::new(
            "overlay rig",
            ae::Vec2::new(960.0, 540.0),
            ae::Vec2::new(480.0, 270.0),
            Vec::new(),
        )
        .with_fall_out_margin(96.0);
        world.edges.side = side;
        world.edges.rise = ceiling;
        world
    }

    const DOWN: ae::Vec2 = ae::Vec2::new(0.0, 1.0);

    /// A room that opts into nothing shows one line. A side boundary here would
    /// tell a stage author that the corridor kills.
    #[test]
    fn a_room_that_opted_into_nothing_draws_only_its_pit() {
        let lines = world_edge_lines(&stage(None, None), DOWN);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].always_lethal);
        // 270 (half height) + 96 (margin) below the centre.
        assert!((lines[0].from.y - (270.0 + 270.0 + 96.0)).abs() < 0.01);
        assert!((lines[0].to.y - lines[0].from.y).abs() < 0.01, "level line");
    }

    /// Opting in adds exactly the opted-in boundaries: two sides and a ceiling,
    /// none marked always lethal.
    #[test]
    fn opting_in_draws_the_directions_that_were_opted_into() {
        let lines = world_edge_lines(&stage(Some(160.0), Some(64.0)), DOWN);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines.iter().filter(|l| l.always_lethal).count(), 1);
        let xs: Vec<f32> = lines
            .iter()
            .filter(|l| (l.from.x - l.to.x).abs() < 0.01)
            .map(|l| l.from.x)
            .collect();
        assert_eq!(xs.len(), 2, "two vertical boundaries, one per side");
        // 480 (half width) + 160, either side of the centre.
        assert!(
            xs.iter()
                .any(|x| (*x - (480.0 + 480.0 + 160.0)).abs() < 0.01)
        );
        assert!(xs.iter().any(|x| (*x + 160.0).abs() < 0.01));
    }

    /// The lines follow gravity, like the gate.
    ///
    /// Rotate gravity a quarter turn and the pit boundary becomes vertical.
    /// Otherwise the Noether Chamber would show a line the simulation does not
    /// use.
    #[test]
    fn the_boundaries_rotate_with_gravity() {
        let world = stage(None, None);
        let sideways = world_edge_lines(&world, ae::Vec2::new(1.0, 0.0));
        assert_eq!(sideways.len(), 1);
        let line = sideways[0];
        assert!(
            (line.from.x - line.to.x).abs() < 0.01,
            "under rightward gravity the pit boundary is a VERTICAL line, not a \
             horizontal one: {line:?}"
        );
        // Half-width along the fall axis is 480, plus the 96px margin.
        assert!(
            (line.from.x - (480.0 + 480.0 + 96.0)).abs() < 0.01,
            "{line:?}"
        );
    }
}

#[cfg(test)]
mod room_drawing_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
    use ambition_sim_view::camera_snapshot::{ResolvedCameraFrame, ResolvedCameraSnapshot};
    use ambition_sim_view::{LocalView, LocalViewId};
    use bevy::camera::visibility::RenderLayers;

    #[test]
    fn debug_drawings_follow_visible_rooms_and_retire_without_rebuilding_their_handles() {
        let mut app = App::new();
        app.init_resource::<Assets<bevy::gizmos::GizmoAsset>>();
        app.init_resource::<super::super::observed_geometry::ObservedGeometryFrame>();
        app.init_resource::<FeatureViewIndex>();
        app.init_resource::<ambition_sim_view::PresentedFeaturePoses>();
        app.insert_resource(DeveloperRuntimeState {
            debug: true,
            ..default()
        });
        app.insert_resource(DeveloperTools {
            gizmos_enabled: true,
            show_room_bounds: true,
            ..default()
        });
        let rooms = [7, 12].map(LiveRoomInstance::from_ordinal);
        let roots: Vec<_> = rooms
            .into_iter()
            .enumerate()
            .map(|(index, room)| {
                app.world_mut()
                    .spawn((
                        RoomInstanceRoot,
                        room,
                        RoomGeometry(ae::World::new(
                            "debug room",
                            ae::Vec2::new(320.0 + 480.0 * index as f32, 180.0),
                            ae::Vec2::ZERO,
                            Vec::new(),
                        )),
                    ))
                    .id()
            })
            .collect();
        for (index, room) in [rooms[0], rooms[1], rooms[1]].into_iter().enumerate() {
            app.world_mut().spawn((
                LocalView,
                LocalViewId(index as u8),
                ambition_sim_view::camera_snapshot::CameraViewState::default(),
                ResolvedCameraSnapshot(Some(ResolvedCameraFrame {
                    snapshot: Default::default(),
                    follow_world: ae::Vec2::ZERO,
                    room,
                })),
            ));
        }
        app.add_systems(
            Update,
            (
                draw_debug_viz,
                super::super::view_isolation::isolate_live_rooms,
            )
                .chain(),
        );
        app.update();
        let drawings = |world: &mut World| {
            let mut rows: Vec<_> = world
                .query_filtered::<(
                    Entity,
                    &DrawingScope,
                    &bevy::gizmos::retained::Gizmo,
                    &RenderLayers,
                ), With<DebugVizDrawing>>()
                .iter(world)
                .map(|(entity, scope, gizmo, layers)| {
                    (*scope, entity, gizmo.handle.clone(), layers.clone())
                })
                .collect();
            rows.sort_by_key(|(scope, ..)| *scope);
            rows
        };
        let first = drawings(app.world_mut());
        assert_eq!(
            first.len(),
            2,
            "two cameras of one room must share its geometry"
        );
        for (index, (scope, _, handle, layers)) in first.iter().enumerate() {
            assert_eq!(*scope, DrawingScope::Room(rooms[index]));
            assert_eq!(
                *layers,
                RenderLayers::none().with(
                    ambition_platformer2d_shared_tangle::camera_layers::live_room_render_layer(
                        index
                    )
                )
            );
            let picture = app
                .world()
                .resource::<Assets<bevy::gizmos::GizmoAsset>>()
                .get(handle)
                .unwrap();
            let extent = 160.0 + 240.0 * index as f32;
            let bounds: Vec<_> = picture
                .buffer()
                .list_positions
                .iter()
                .zip(&picture.buffer().list_colors)
                .filter(|(_, color)| **color == white_dim().to_linear())
                .map(|(point, _)| point.x)
                .collect();
            assert_eq!(
                bounds.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                extent
            );
            assert_eq!(
                bounds.iter().copied().fold(f32::INFINITY, f32::min),
                -extent
            );
        }
        app.update();
        assert_eq!(drawings(app.world_mut()), first);
        app.world_mut().entity_mut(roots[1]).despawn();
        app.update();
        assert_eq!(
            drawings(app.world_mut()).len(),
            1,
            "a retired room must leave no geometry"
        );
        app.world_mut()
            .resource_mut::<DeveloperRuntimeState>()
            .debug = false;
        app.update();
        assert!(
            drawings(app.world_mut()).is_empty(),
            "turning F1 off must retire its drawings"
        );
    }
}
