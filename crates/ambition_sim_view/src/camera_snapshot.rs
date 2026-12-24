//! Pure 2D camera-follow snapshot policy.
//!
//! This module is the non-rendering half of the camera system: given a room,
//! a focus point/body, and camera policy inputs, it resolves the camera that
//! should view that focus. The visible Bevy camera, future portal captures, and
//! no-GPU/headless PNG tools can all consume the same [`CameraSnapshot2d`]
//! without depending on each other.

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;
use bevy_math::UVec2;

use ambition_persistence::settings::video::CameraFramingPreset;
use ambition_persistence::settings::CameraAspectPolicy;
use ambition_platformer2d_world::rooms::{apply_forward_only_x, CameraClampMode, CameraScrollPolicy, CameraZoneSpec};
use ambition_camera_presentation::CameraEaseState;
use ambition_platformer2d_shared_tangle::camera_ease::CameraEaseTuning;
use ambition_platformer2d_shared_tangle::gameplay_presentation::NormalizedScreenRegion;

/// Upper bound on `dt` for camera scale + target easing.
///
/// Smoothing is dt-correct in steady state, but a single render hitch is still
/// perceived as a large per-frame camera jump. Capping policy resolution to a
/// 30 FPS step keeps a one-frame hitch from visually overshooting.
pub const MAX_CAMERA_SMOOTH_DT: f32 = 1.0 / 30.0;

/// Concrete, renderer-agnostic 2D camera snapshot.
///
/// The normal Bevy camera path writes this data every frame; headless renderers
/// and future capture requests can ask for the same data for an arbitrary focus
/// point. Ambition world coordinates are used throughout: +Y points downward.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraSnapshot2d {
    /// Authored/default design view before encounter/camera-zone zoom.
    pub base_view: ae::Vec2,
    /// Requested gameplay view after zoom policy, before physical window aspect
    /// expansion.
    pub requested_view: ae::Vec2,
    /// Actual visible world-space rectangle after applying window aspect policy.
    pub visible_view: ae::Vec2,
    /// Live zoom multiplier applied to [`Self::base_view`].
    pub zoom_multiplier: f32,
    /// Bevy orthographic scale required to show [`Self::visible_view`] in the
    /// current physical viewport.
    pub orthographic_scale: f32,
    /// Composed goal after framing and constraints, before temporal response.
    pub target_world: ae::Vec2,
    /// Final world-space camera center before presentation-only shake.
    pub center_world: ae::Vec2,
    /// A room director owns this center. Continuity adapters must retain it.
    pub director_applied: bool,
    /// Camera center without optional clamp padding. Equal to
    /// [`Self::center_world`] for ordinary/headless captures.
    pub unpadded_center_world: ae::Vec2,
    /// Camera roll in radians. Ordinary 2D follow is zero; portal/capture
    /// adapters can apply a non-zero value after resolving the snapshot.
    pub rotation_radians: f32,
    /// Number of camera zones the focus overlaps this frame.
    pub active_camera_zones: usize,
    /// Highest-priority active camera-zone id, when any zone applies.
    pub active_camera_zone: Option<String>,
}

/// Which frame a view presents the world in, shared with input-frame policy.
/// [`ae::InputFrameMode::under_camera`] defines the corresponding input semantics.
pub use ae::CameraReferenceFrame;

/// Base camera roll for a view frame before any chart transit.
///
/// In subject-relative mode, render space flips world Y, so a normalized world-down `(dx, dy)`
/// maps to the camera angle `atan2(dx, dy)`. [`presented_roll_radians`] composes transit rotation.
pub fn observer_roll_radians(frame: CameraReferenceFrame, subject_down: Option<ae::Vec2>) -> f32 {
    match frame {
        CameraReferenceFrame::WorldFixed => 0.0,
        // No subject to orient on is not an error — a view may be framing a cast or nothing at
        // all.
        CameraReferenceFrame::SubjectFrame => match subject_down {
            Some(down) if down.length_squared() > f32::EPSILON => {
                let down = down.normalize();
                down.x.atan2(down.y)
            }
            _ => 0.0,
        },
    }
}

/// A chart rotation the view is presenting through, and the roll it had
/// adopted when that began.
///
/// A portal maps one part of the world onto another through a rotation; while a
/// subject is crossing, the view must present the DESTINATION chart or the image
/// tears at the seam. `chart_roll_radians` is that map's render-space rotation
/// (`portal_transit_roll`), which is a property of the portal PAIR — not of
/// gravity, not of the observer, and not of the body.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraChartTransit {
    /// The map's render-space rotation while the crossing is active.
    pub chart_roll_radians: f32,
    /// The roll the view had already adopted when the crossing began, which
    /// is what stops the composition double-counting. See
    /// [`presented_roll_radians`].
    pub observer_roll_at_entry: f32,
}

/// Roll actually presented by the view.
///
/// During a chart transit, compose the map rotation with the observer roll captured at entry rather
/// than the live base roll. This avoids double-counting a rotation already absorbed by a
/// [`CameraReferenceFrame::SubjectFrame`] subject.
pub fn presented_roll_radians(
    frame: CameraReferenceFrame,
    subject_down: Option<ae::Vec2>,
    transit: Option<CameraChartTransit>,
) -> f32 {
    match transit {
        None => observer_roll_radians(frame, subject_down),
        Some(transit) => transit.observer_roll_at_entry + transit.chart_roll_radians,
    }
}

/// Concrete scene-capture request: camera policy produces the snapshot, and
/// render backends consume this data to fill a target.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneCaptureRequest {
    pub snapshot: CameraSnapshot2d,
    pub target_size_px: UVec2,
    pub include_world: bool,
    pub include_backgrounds_or_parallax: bool,
    pub include_actors: bool,
    pub include_ui: bool,
    pub capture_depth: u32,
    pub debug_name: Option<String>,
}

impl SceneCaptureRequest {
    pub fn new(snapshot: CameraSnapshot2d, target_size_px: UVec2) -> Self {
        Self {
            snapshot,
            target_size_px,
            include_world: true,
            include_backgrounds_or_parallax: true,
            include_actors: true,
            include_ui: false,
            capture_depth: 0,
            debug_name: None,
        }
    }
}

/// The framing a snapshot carries before anything has resolved one, taken from
/// the shipped default preset so there is exactly one place that decides it.
fn default_base_view() -> ae::Vec2 {
    let (w, h) = ambition_persistence::settings::video::CameraZoomPreset::default().base_view();
    ae::Vec2::new(w, h)
}

impl Default for CameraSnapshot2d {
    fn default() -> Self {
        Self {
            // ⛔ DERIVED, NOT RESTATED. This used to hardcode 800x450 — the
            // `Combat` preset's view, and the default framing at the time. When
            // the default moved to `Duel` (568x320) on 2026-09-03 this became a
            // SECOND, disagreeing statement of "the default framing", which is
            // the one-authority failure in miniature: nothing reads a default
            // snapshot in production today, so the disagreement would have sat
            // here silently until something did.
            base_view: default_base_view(),
            requested_view: default_base_view(),
            visible_view: default_base_view(),
            zoom_multiplier: 1.0,
            orthographic_scale: 1.0,
            target_world: ae::Vec2::ZERO,
            center_world: ae::Vec2::ZERO,
            director_applied: false,
            unpadded_center_world: ae::Vec2::ZERO,
            rotation_radians: 0.0,
            active_camera_zones: 0,
            active_camera_zone: None,
        }
    }
}

/// Include a nearby body in views that follow its subject in the same room.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct FrameAlongside {
    /// Subject to match. A missing subject includes all nearby views in the room.
    pub subject: Option<bevy::prelude::Entity>,
    pub max_distance: f32,
    /// Room kept around the body on each side, past its own extent: the
    /// space it works in (a giant's reach). Zero frames the body alone.
    pub pad: ae::Vec2,
    /// Frame this world box in place of the body: a place it is about to
    /// arrive at, framed before it is there. `max_distance` is from its middle.
    pub region: Option<ae::Aabb>,
}

impl FrameAlongside {
    /// Frame the body alone, for views within `max_distance` of it.
    pub fn body(subject: Option<bevy::prelude::Entity>, max_distance: f32) -> Self {
        Self { subject, max_distance, pad: ae::Vec2::ZERO, region: None }
    }

    /// The world box this frames for a body at `at` of `size`.
    pub fn bounds(&self, at: ae::Vec2, size: ae::Vec2) -> ae::Aabb {
        self.region.unwrap_or_else(|| ae::Aabb::new(at, size * 0.5 + self.pad))
    }
}

/// How fast a view takes in a body framed beside its subject, and lets it go.
const ALONGSIDE_EASE_HZ: f32 = 3.0;

/// The box a view holds for the bodies beside its `subject`: eased from the
/// `held` one toward `wanted`, or back to the subject when there is none, and
/// gone once it is the subject's own. The subject is always in it.
fn ease_alongside(
    held: Option<[ae::Vec2; 2]>,
    wanted: Option<ae::Aabb>,
    subject: ae::Aabb,
    share: f32,
) -> Option<[ae::Vec2; 2]> {
    if held.is_none() && wanted.is_none() {
        return None;
    }
    let corners = |bounds: ae::Aabb| -> [ae::Vec2; 2] { [bounds.min.into(), bounds.max.into()] };
    let subject = corners(subject);
    let from = held.unwrap_or(subject);
    let to = wanted.map_or(subject, corners);
    let min = from[0].lerp(to[0], share).min(subject[0]);
    let max = from[1].lerp(to[1], share).max(subject[1]);
    let over = (subject[0] - min).max(max - subject[1]).max_element();
    (wanted.is_some() || over > 4.0).then_some([min, max])
}

/// The body/focus that a follow camera should frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraFocus2d {
    /// Current body/focus center in world coordinates: where the body is DRAWN.
    pub center_world: ae::Vec2,
    /// Where the body IS on the simulation tick. The drawn centre runs ahead
    /// of it by up to a tick of travel. A camera zone is a rule about where
    /// the body is, so the zone is found from this centre: a body that came
    /// down on the top line of a zone was drawn in the zone for one frame, and
    /// the camera went to the zone and back (Mary-O 1-2, 2026-10-12). A focus
    /// that is not drawn ahead of a tick gives its centre.
    pub tick_center_world: ae::Vec2,
    /// Whether the subject has ground support on this tick.
    pub grounded: bool,
    /// Current body/focus size in world units.
    pub size: ae::Vec2,
    pub base_size: ae::Vec2,
    /// Horizontal facing sign used by camera-framing presets.
    pub facing: f32,
    /// Current body velocity in world units per second. Soft framing folds
    /// this into the protected bounds as look-ahead; every other policy stage
    /// ignores it.
    pub velocity_world: ae::Vec2,
    /// The subject's held look, -1 (up) to 1 (down): see [`camera_look`].
    /// The view leans by [`LOOK_SHARE_OF_VIEW`] of its height at full look.
    pub look: f32,
    /// The subject's physical scale (its body material's). The view is in
    /// the subject's frame: a body a portal pair shrank sees the world
    /// larger, not itself smaller. 1 for a focus that is not a scaled body.
    pub scale: f32,
}

/// How long a still look is held before the camera follows it.
pub const LOOK_DELAY_SECS: f32 = 0.8;
/// How long the camera's look takes to reach full once it starts.
pub const LOOK_RAMP_SECS: f32 = 0.5;
/// How far a full look leans the view, as a share of its height.
pub const LOOK_SHARE_OF_VIEW: f32 = 0.3;

/// The camera's look from a body's held gaze (`BodyPoseView::gaze_secs`):
/// nothing for [`LOOK_DELAY_SECS`], so a glance or a crouch to dodge does not
/// move the view, then up to full over [`LOOK_RAMP_SECS`]. Signed as the gaze
/// is, up negative.
pub fn camera_look(gaze_secs: f32) -> f32 {
    let held = ((gaze_secs.abs() - LOOK_DELAY_SECS) / LOOK_RAMP_SECS).clamp(0.0, 1.0);
    gaze_secs.signum() * smoothstep(held)
}

impl CameraFocus2d {
    /// The box that says which camera zone the subject is in.
    pub fn zone_aabb(self) -> ae::Aabb {
        ae::Aabb::new(self.tick_center_world, self.size * 0.5)
    }

    pub fn stable_center(self) -> ae::Vec2 {
        let resize_offset = (self.base_size.y - self.size.y) * 0.5;
        ae::Vec2::new(self.center_world.x, self.center_world.y - resize_offset)
    }
}

/// Optional blink-arrival interpolation input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraBlinkInput {
    pub blink_in_timer: f32,
    pub blink_in_duration: f32,
    pub blink_camera_from: ae::Vec2,
    pub planned_arrival: Option<ae::Vec2>,
}

impl CameraBlinkInput {
    fn arriving(self) -> bool {
        self.blink_in_timer > 0.0 && self.blink_in_duration > 0.0
    }
}

/// Where the controlled subject should preferably appear on screen.
///
/// The presentation layer resolves this from the active gameplay-presentation
/// profile (gameplay viewport ∩ device safe area − control occupancy) and
/// publishes it as an OBSERVER FACT, exactly like [`CameraViewport`]. The
/// resolver consumes it and nothing else in the sim reads it: mobile
/// conditions never enter actor simulation or collision.
///
/// Inactive by default, which is ordinary centering.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct CameraScreenFraming {
    /// Whether soft framing applies at all.
    pub active: bool,
    /// The subject-safe region, normalized within the gameplay viewport with a
    /// top-left origin. Ambition world space is also +Y down, so this needs no
    /// axis flip.
    pub subject_safe_region: NormalizedScreenRegion,
    /// Extra padding around the subject's protected bounds, in gameplay
    /// viewport pixels.
    pub subject_padding_px: ae::Vec2,
    /// Seconds of subject velocity folded into the protected bounds.
    pub look_ahead_seconds: f32,
}

impl Default for CameraScreenFraming {
    fn default() -> Self {
        Self {
            active: false,
            subject_safe_region: NormalizedScreenRegion::FULL,
            subject_padding_px: ae::Vec2::ZERO,
            look_ahead_seconds: 0.0,
        }
    }
}

/// Whether policy resolution should mutate/reuse live presentation easing state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraSnapshotResolveMode {
    /// Stateless resolution for capture tools and deterministic screenshots.
    #[default]
    Instant,
    /// Live presentation resolution: use and update [`CameraEaseState`].
    Eased,
}

/// Pure input bundle for resolving a follow-camera snapshot.
pub struct CameraSnapshotResolveInput<'a> {
    pub policy: Option<&'a ambition_world_port::camera::CameraIntent>,
    pub cutscene: Option<ambition_platformer2d_shared_tangle::lifecycle::SceneCamera>,
    pub world: &'a ae::World,
    pub camera_zones: &'a [CameraZoneSpec],
    pub focus: CameraFocus2d,
    pub base_view: ae::Vec2,
    pub viewport_px: ae::Vec2,
    pub aspect_policy: CameraAspectPolicy,
    pub framing: CameraFramingPreset,
    pub overview_scale: f32,
    pub room_zoom_scale: f32,
    pub overview_camera: bool,
    pub snap_camera: bool,
    pub blink: Option<CameraBlinkInput>,
    pub dt: f32,
    pub mode: CameraSnapshotResolveMode,
    /// Optional extra center that should remain inside the clamp bounds. Live
    /// presentation adapters can use this to temporarily widen room clamps;
    /// ordinary captures pass `None`.
    pub extra_clamp_center_world: Option<ae::Vec2>,
    pub ease_tuning: CameraEaseTuning,
    /// Optional screen-framing fact from the presentation layer. `None` (and
    /// an inactive value) means ordinary centering — captures, headless runs,
    /// and games that declare no framing policy all pass nothing.
    pub screen_framing: Option<CameraScreenFraming>,
    /// Which frame this view presents in.
    pub reference_frame: CameraReferenceFrame,
    /// The view subject's resolved down axis, read by `SubjectFrame`. `None`
    /// when the view has no subject to orient on.
    pub subject_down: Option<ae::Vec2>,
    /// Chart rotation currently presented by this view, if any.
    pub chart_transit: Option<CameraChartTransit>,
    /// World box the room clamp must keep visible, such as a platform-fighter cast extending into
    /// blast margins outside the authored room bounds. [`hold_camera_target`] applies the minimum
    /// correction needed after the ordinary clamp.
    ///
    /// This is distinct from [`Self::extra_clamp_center_world`]: that input is a portal-padding
    /// point and is intentionally excluded from `unpadded_center_world` diagnostics.
    pub must_frame_world: Option<ae::Aabb>,
    /// The box, in world units, the view clamps to instead of the room: a
    /// cast's camera bounds ([`CastCameraBounds`]). `None` clamps to the room.
    ///
    /// [`CastCameraBounds`]: ambition_platformer2d_shared_tangle::markers::CastCameraBounds
    pub view_box: Option<ae::Aabb>,
}

/// Fit a requested world view to a logical viewport with the selected aspect policy.
pub(crate) fn fit_camera_view(
    requested: ae::Vec2,
    viewport: ae::Vec2,
    aspect: CameraAspectPolicy,
) -> (ae::Vec2, f32) {
    let viewport = ae::Vec2::new(viewport.x.max(1.0), viewport.y.max(1.0));
    let scale_by_height = requested.y / viewport.y;
    let scale_by_width = requested.x / viewport.x;
    let scale = match aspect {
        CameraAspectPolicy::FitDesign => scale_by_height.max(scale_by_width),
        CameraAspectPolicy::FixedHeight => scale_by_height,
        CameraAspectPolicy::FixedWidth => scale_by_width,
    };
    let half = viewport * (scale * 0.5);
    (half * 2.0, scale)
}

/// Resolve a camera snapshot for an arbitrary focus.
///
/// In [`CameraSnapshotResolveMode::Instant`] this is deterministic and does not
/// require live state, which makes it suitable for headless PNG tools and future
/// capture requests. In [`CameraSnapshotResolveMode::Eased`] pass the live
/// [`CameraEaseState`] to preserve the visible game's smoothing behavior.
pub fn resolve_follow_camera_snapshot(
    input: CameraSnapshotResolveInput<'_>,
    mut ease_state: Option<&mut CameraEaseState>,
) -> CameraSnapshot2d {
    let previous_composition = ease_state
        .as_deref()
        .and_then(|state| state.active_composition);
    let native_intent;
    let intent = match input.policy {
        Some(intent) => intent,
        None => {
            native_intent = ambition_world_port::camera::native_policy(
                &crate::camera_policy::facts(&input, ease_state.as_deref()),
            );
            &native_intent
        }
    };
    let mut weights: Vec<(Option<&CameraZoneSpec>, f32)> = intent
        .regions
        .iter()
        .filter_map(|weight| {
            input
                .camera_zones
                .iter()
                .find(|zone| zone.id == weight.id)
                .map(|zone| (Some(zone), weight.weight))
        })
        .filter(|(_, weight)| *weight > 0.0)
        .collect();
    let total: f32 = weights.iter().map(|(_, weight)| weight).sum();
    if total < 1.0 {
        weights.push((None, 1.0 - total));
    }
    let active_camera_zones = weights.iter().filter(|(zone, _)| zone.is_some()).count();
    let active_zone = weights
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .and_then(|(zone, _)| *zone);

    let selection = active_zone.and_then(|zone| {
        input
            .camera_zones
            .iter()
            .position(|candidate| std::ptr::eq(candidate, zone))
    });
    let composition_changed = selection != previous_composition;
    let camera_zone_scale: f32 = weights
        .iter()
        .map(|(zone, weight)| zone.map_or(1.0, CameraZoneSpec::effective_zoom) * weight)
        .sum();
    let mut target_scale = if input.overview_camera {
        input.overview_scale
    } else {
        input.room_zoom_scale.max(camera_zone_scale)
    }
    .max(1.0);
    if let Some(zoom) = intent.zoom {
        target_scale = zoom;
    }
    // A scene that frames a part of the stage asks for its zoom, as a script
    // does; it eases there at the view's zoom rate.
    if let Some(zoom) = input.cutscene.filter(|_| intent.honor_director).and_then(|camera| camera.zoom) {
        target_scale = zoom;
    }
    // The footprint the view is held in: the clamp's box, when it has one.
    let hold_bounds = if input.overview_camera {
        None
    } else {
        use ambition_world_port::camera::BoundsRequest;
        match &intent.bounds {
            BoundsRequest::Footprint(rect) => Some(ae::Aabb {min:rect.min.into(),max:rect.max.into()}),
            BoundsRequest::Centers(_) | BoundsRequest::Unbounded => None,
            BoundsRequest::Inherit => match active_zone.map_or(CameraClampMode::default(), |zone| zone.clamp_mode) {
                CameraClampMode::None => None,
                CameraClampMode::RoomBounds => Some(input.view_box.unwrap_or(ae::Aabb {min:ae::Vec2::ZERO.into(),max:input.world.size.into()})),
                CameraClampMode::ZoneBounds => active_zone
                    .filter(|zone| zone.composition.bounds_space == ambition_platformer2d_world::rooms::CameraBoundsSpace::Footprint)
                    .map(|zone| zone.composition.bounds.unwrap_or(zone.aabb)),
            },
        }
    };
    if let Some(bounds) = hold_bounds {
        let (view, _) = fit_camera_view(
            input.base_view * target_scale * input.focus.scale,
            input.viewport_px,
            input.aspect_policy,
        );
        let span: ae::Vec2 = (bounds.max - bounds.min).into();
        let fit = (span.x / view.x).min(span.y / view.y).min(1.0);
        let fit_view = active_zone.is_some_and(|zone| zone.composition.fit == ambition_platformer2d_world::rooms::CameraFit::FitView);
        target_scale = if fit_view {
            target_scale * fit
        } else {
            // A zoom out (a zone's, an encounter's, a script's) shows more of
            // the box, never the void past it: it stops where the view fills
            // the box. It never zooms in past the player's own view, so a box
            // smaller than that view still shows past its edges.
            (target_scale * fit).max(target_scale.min(1.0))
        };
    }
    let dt = input.dt.clamp(0.0, MAX_CAMERA_SMOOTH_DT);
    let cut = input.snap_camera
        || intent.cut
        || input.overview_camera
        || active_zone.is_some_and(|zone| zone.composition.cut);
    let camera_scale = match input.mode {
        CameraSnapshotResolveMode::Instant => target_scale,
        CameraSnapshotResolveMode::Eased => {
            if let Some(state) = ease_state.as_deref_mut() {
                if cut {
                    state.live_scale = target_scale;
                    target_scale
                } else {
                    let rate = if target_scale > state.live_scale {
                        input.ease_tuning.zoom_out_rate
                    } else {
                        input.ease_tuning.zoom_in_rate
                    };
                    let delta = (target_scale - state.live_scale).abs();
                    let step = match active_zone.and_then(|zone| zone.composition.zoom_hz) {
                        Some(hz) => delta * (1.0 - (-hz.max(0.0) * dt).exp()),
                        None => (rate * dt).min(delta),
                    };
                    state.live_scale = if target_scale > state.live_scale {
                        state.live_scale + step
                    } else {
                        state.live_scale - step
                    };
                    if (state.live_scale - target_scale).abs() < input.ease_tuning.snap_epsilon {
                        state.live_scale = target_scale;
                    }
                    state.live_scale
                }
            } else {
                target_scale
            }
        }
    };

    // The subject's scale is a chart fact, adopted at once like a chart
    // roll: it changes only where its body crosses a scaling pair, and the
    // continuity maps the camera through that pair on the same frame.
    let camera_scale = if input.overview_camera {
        camera_scale
    } else {
        camera_scale * input.focus.scale
    };
    let target_view_w = input.base_view.x * camera_scale;
    let target_view_h = input.base_view.y * camera_scale;
    let (visible_view, orthographic_scale) = fit_camera_view(
        ae::Vec2::new(target_view_w, target_view_h),
        input.viewport_px,
        input.aspect_policy,
    );
    let half_view_w = visible_view.x * 0.5;
    let half_view_h = visible_view.y * 0.5;

    // A view that turns to its subject's down turns with it what moves its
    // target: the framing's bias and its zones' offsets.
    let offset_down = match input.reference_frame {
        CameraReferenceFrame::WorldFixed => None,
        CameraReferenceFrame::SubjectFrame => input.subject_down.and_then(|down| down.try_normalize()),
    }
    .unwrap_or(ae::Vec2::Y);
    let desired_target_world = if input.overview_camera {
        input.focus.stable_center()
    } else {
        let mut desired = input.focus.stable_center();
        let tracking = intent.tracking == ambition_world_port::camera::TrackingRequest::Grounded
            || (intent.tracking == ambition_world_port::camera::TrackingRequest::Authored
                && active_zone.is_some_and(|zone| {
                    zone.composition.tracking
                        == ambition_platformer2d_world::rooms::CameraTracking::Grounded
                }));
        if let Some(state) = ease_state.as_deref_mut() {
            let selection = active_zone.and_then(|zone| {
                input
                    .camera_zones
                    .iter()
                    .position(|candidate| std::ptr::eq(candidate, zone))
            });
            if state.active_composition != selection || input.snap_camera {
                state.ground_focus = None;
            }
            state.active_composition = selection;
            if tracking
                && !input.overview_camera
                && input.must_frame_world.is_none()
                && input.chart_transit.is_none()
                && input.extra_clamp_center_world.is_none()
            {
                let down = input.subject_down.unwrap_or(ae::Vec2::Y);
                let at = input.focus.tick_center_world
                    - ae::Vec2::new(0.0, (input.focus.base_size.y - input.focus.size.y) * 0.5);
                let anchor = state.ground_focus.get_or_insert(at);
                if input.focus.grounded || at.dot(down) > anchor.dot(down) {
                    *anchor = at;
                }
                let hold = (anchor.dot(down) - at.dot(down)).max(0.0);
                if hold > 0.0 {
                    desired += down
                        * (hold
                            - (input.focus.center_world - input.focus.tick_center_world).dot(down));
                }
            } else {
                state.ground_focus = None;
            }
        }
        let (bias_x, bias_y) =
            input
                .framing
                .target_offset(target_view_w, target_view_h, input.focus.facing);
        desired += ae::Vec2::new(offset_down.y, -offset_down.x) * bias_x + offset_down * bias_y;

        // Zone composition and bounds set the goal before temporal response.

        if let Some(blink) = input.blink.filter(|blink| blink.arriving()) {
            let from = ease_state.as_deref_mut().map_or(blink.blink_camera_from, |state| {
                let previous = if state.target_initialized { state.live_target_world } else { blink.blink_camera_from };
                *state.blink_start.get_or_insert(previous)
            });
            let raw_t = 1.0 - (blink.blink_in_timer / blink.blink_in_duration).clamp(0.0, 1.0);
            desired = from.lerp(desired, smoothstep(raw_t));
        } else {
            if let Some(state) = ease_state.as_deref_mut() {
                state.blink_start = None;
            }
            if let Some(arrival) = input.blink.and_then(|blink| blink.planned_arrival) {
                desired += (arrival - input.focus.tick_center_world) * 0.5;
            }
        }
        desired
    };

    // Skip the framing dead zone during blink preparation and arrival.
    let target_roll = presented_roll_radians(
        input.reference_frame,
        input.subject_down,
        input.chart_transit,
    );
    // Ease ordinary subject-frame roll changes in the resolver. Chart transits adopt immediately so
    // the portal seam stays aligned; stateless captures use the raw target roll.
    let rotation_radians = match ease_state.as_deref_mut() {
        Some(state) if input.chart_transit.is_none() => {
            let eased = match state.live_observer_roll {
                // First resolve for this view: ADOPT.
                None => target_roll,
                Some(current) => {
                    ambition_camera_presentation::ease_roll_radians(current, target_roll, input.dt)
                }
            };
            state.live_observer_roll = Some(eased);
            eased
        }
        Some(state) => {
            state.live_observer_roll = Some(target_roll);
            target_roll
        }
        None => target_roll,
    };

    let soft_framing = input
        .screen_framing
        .filter(|framing| framing.active)
        .filter(|_| !input.overview_camera && !input.snap_camera)
        .filter(|_| !active_zone.is_some_and(|zone| zone.cinematic_lock))
        .filter(|_| {
            !input
                .blink
                .is_some_and(|blink| blink.arriving() || blink.planned_arrival.is_some())
        });
    let desired_target_world = match soft_framing {
        None => desired_target_world,
        Some(framing) => {
            let previous = ease_state
                .as_deref()
                .filter(|state| state.target_initialized)
                .map(|state| state.live_target_world)
                .unwrap_or(desired_target_world);
            apply_soft_subject_framing(
                desired_target_world,
                previous,
                input.focus,
                visible_view,
                orthographic_scale,
                framing,
                // The roll this view is presenting, resolved above — the screen
                // region is a fraction of what the participant SEES.
                rotation_radians,
            )
        }
    };

    // A held look leans the view along the subject's down, after the soft
    // framing so its deadzone cannot swallow the lean; the ease below pans
    // it, and the clamp keeps it in the room.
    let desired_target_world = if input.overview_camera
        || input.focus.look == 0.0
        || !intent.allow_look
        || active_zone.is_some_and(|zone| !zone.composition.allow_look)
    {
        desired_target_world
    } else {
        let down = input.subject_down.unwrap_or(ae::Vec2::Y);
        desired_target_world + down * (input.focus.look * LOOK_SHARE_OF_VIEW * visible_view.y)
    };

    let target_world = desired_target_world;
    let policy_bounds = match &intent.bounds {
        ambition_world_port::camera::BoundsRequest::Footprint(rect)
        | ambition_world_port::camera::BoundsRequest::Centers(rect) => Some(ae::Aabb {
            min: rect.min.into(),
            max: rect.max.into(),
        }),
        _ => None,
    };
    let center_bounds = matches!(
        intent.bounds,
        ambition_world_port::camera::BoundsRequest::Centers(_)
    );
    let release_bounds = matches!(
        intent.bounds,
        ambition_world_port::camera::BoundsRequest::Unbounded
    );
    // Clamp the axis-aligned footprint of the rolled view, not the upright viewport dimensions.
    let (clamp_half_w, clamp_half_h) =
        rolled_view_half_extents(half_view_w, half_view_h, rotation_radians);
    // Compose and constrain each spatial contribution before the temporal response.
    let frame_in = |zone: Option<&CameraZoneSpec>, padding: Option<ae::Vec2>| {
        let composed = if input.overview_camera {
            target_world
        } else {
            compose_zone(target_world, zone, offset_down)
        };
        let composed = intent.target.map(ae::Vec2::from).unwrap_or(composed);
        let composed = ae::Vec2::new(
            intent.target_x.unwrap_or(composed.x),
            intent.target_y.unwrap_or(composed.y),
        );
        let composed = if center_bounds {
            let bounds = policy_bounds.expect("center bounds");
            composed.clamp(bounds.min.into(), bounds.max.into())
        } else {
            composed
        };
        let mode = if center_bounds || release_bounds {
            CameraClampMode::None
        } else if policy_bounds.is_some() {
            CameraClampMode::RoomBounds
        } else {
            zone.map(|zone| zone.clamp_mode).unwrap_or_default()
        };
        clamp_camera_target(
            input.world,
            world_to_centered_render(input.world, composed),
            clamp_half_w,
            clamp_half_h,
            mode,
            zone,
            padding,
            //  the must-frame relaxation applies to the UNPADDED diagnostic too:
            // `unpadded_center_world` reports the camera without the portal
            // adapter's PADDING, not without the framing the game asked for.
            input.must_frame_world,
            policy_bounds.or(input.view_box),
        )
    };
    let mix = |padding: Option<ae::Vec2>| {
        weights.iter().fold((0.0, 0.0), |(x, y), (zone, weight)| {
            let (zx, zy) = frame_in(*zone, padding);
            (x + zx * weight, y + zy * weight)
        })
    };
    let (normal_host_x, normal_host_y) = mix(None);
    let (host_x, host_y) = match input.extra_clamp_center_world {
        Some(padding) => mix(Some(padding)),
        None => (normal_host_x, normal_host_y),
    };
    let goal = ae::Vec2::new(
        host_x + input.world.size.x * 0.5,
        input.world.size.y * 0.5 - host_y,
    );
    let response = intent
        .response_hz
        .or_else(|| active_zone.and_then(|zone| zone.easing_hz))
        .unwrap_or(DEFAULT_TARGET_EASE_HZ);
    let mut presented = match ease_state
        .as_deref_mut()
        .filter(|_| input.mode == CameraSnapshotResolveMode::Eased)
    {
        Some(state) => {
            let duration = intent
                .transition_seconds
                .or_else(|| active_zone.and_then(|zone| zone.composition.transition_seconds));
            let composition_changed =
                composition_changed || intent.transition_id != state.transition_id;
            let previous_goal = state.previous_goal_world.replace(goal);
            if composition_changed && state.target_initialized {
                state.transition_from = state.live_target_world;
                state.transition_elapsed = 0.0;
                state.transition_duration = duration.unwrap_or(0.0);
                state.transition_active = state.transition_duration > 0.0;
            }
            state.transition_id = intent.transition_id;
            let at = if cut || !state.target_initialized {
                state.transition_active = false;
                goal
            } else if state.transition_active {
                state.transition_elapsed =
                    (state.transition_elapsed + dt).min(state.transition_duration);
                let t = smoothstep(state.transition_elapsed / state.transition_duration);
                if state.transition_elapsed == state.transition_duration {
                    state.transition_active = false;
                }
                state.transition_from + (goal - state.transition_from) * t
            } else {
                let from = previous_goal.filter(|_| !composition_changed).unwrap_or(goal);
                ease_moving_goal(state.live_target_world, from, goal, response.max(0.0) * dt)
            };
            state.target_initialized = true;
            state.live_target_world = at;
            at
        }
        None => goal,
    };
    let recover = intent.keep_visible
        && active_zone.is_none_or(|zone| {
            zone.composition.visibility
                == ambition_platformer2d_world::rooms::CameraVisibility::Recover
        });
    if recover
        && !input.overview_camera
        && input.must_frame_world.is_none()
        && (input.cutscene.is_none() || !intent.honor_director)
    {
        // Recovery keeps the body ON SCREEN: the whole view is its region and
        // the body box its only protected extent. The deadzone and look-ahead
        // belong to the eased goal above; enforced here, after the response,
        // they would move the view at the runner's speed with no easing.
        //
        // The window is measured from the SUBJECT (`desired` is its anchor). Measured
        // from the presented center itself, it ignored where the subject was:
        // it was a no-op without a lead, and with one it pushed the view a
        // lead's excess ahead every frame, which the ease state kept.
        let padding = input
            .screen_framing
            .map_or(ae::Vec2::ZERO, |framing| framing.subject_padding_px);
        presented = apply_soft_subject_framing(
            input.focus.stable_center(),
            presented,
            input.focus,
            visible_view,
            orthographic_scale,
            CameraScreenFraming {
                active: true,
                subject_safe_region: NormalizedScreenRegion::FULL,
                subject_padding_px: padding,
                look_ahead_seconds: 0.0,
            },
            rotation_radians,
        );
    }
    let transition_bounds = policy_bounds
        .filter(|_| !center_bounds)
        .or_else(|| active_zone.and_then(|zone| zone.composition.transition_bounds))
        .or(input.view_box);
    let (presented_x, presented_y) = if release_bounds {
        (
            presented.x - input.world.size.x * 0.5,
            input.world.size.y * 0.5 - presented.y,
        )
    } else {
        clamp_to_world_bounds(
            input.world,
            world_to_centered_render(input.world, presented),
            clamp_half_w,
            clamp_half_h,
            input.extra_clamp_center_world,
            input.must_frame_world,
            transition_bounds,
        )
    };
    // Padding must remain until the presented center can use the normal bounds.
    let (unpadded_x, unpadded_y) = if release_bounds {
        (presented_x, presented_y)
    } else {
        clamp_to_world_bounds(input.world, world_to_centered_render(input.world, presented),
            clamp_half_w, clamp_half_h, None, input.must_frame_world, transition_bounds)
    };
    let (host_x, host_y) = (presented_x, presented_y);
    let target_world = goal;
    // `host_x` is centered-render x, which is monotone in world x.
    //
    // Leaving the zone clears the watermark: the clamp is per-visit, not per-room.
    let forward_only =
        active_zone.is_some_and(|zone| zone.scroll_policy == CameraScrollPolicy::ForwardOnlyX);
    // `normal_host_x` is the UNPADDED diagnostic center; it is deliberately left
    // un-watermarked so a trace can still see where the camera wanted to be.
    let host_x = match ease_state.as_deref_mut() {
        Some(state) if forward_only => apply_forward_only_x(host_x, &mut state.scroll_watermark_x),
        Some(state) => {
            state.scroll_watermark_x = None;
            host_x
        }
        None => host_x,
    };

    let center_world = ae::Vec2::new(
        host_x + input.world.size.x * 0.5,
        input.world.size.y * 0.5 - host_y,
    );
    let unpadded_center_world = ae::Vec2::new(
        unpadded_x + input.world.size.x * 0.5,
        input.world.size.y * 0.5 - unpadded_y,
    );

    if let Some(state) = ease_state.as_deref_mut() {
        state.live_target_world = center_world;
        state.active_composition = selection;
    }
    let center_world = if let Some(camera) = input.cutscene.filter(|_| intent.honor_director) {
        let at = camera.center([center_world.x, center_world.y]);
        let (x, y) = clamp_to_world_bounds(
            input.world,
            world_to_centered_render(input.world, ae::Vec2::new(at[0], at[1])),
            clamp_half_w,
            clamp_half_h,
            None,
            None,
            None,
        );
        ae::Vec2::new(x + input.world.size.x * 0.5, input.world.size.y * 0.5 - y)
    } else {
        center_world
    };
    let director_applied = input.cutscene.is_some() && intent.honor_director;
    let unpadded_center_world = if director_applied {
        center_world
    } else {
        unpadded_center_world
    };
    CameraSnapshot2d {
        director_applied,
        base_view: input.base_view,
        requested_view: ae::Vec2::new(target_view_w, target_view_h),
        visible_view,
        zoom_multiplier: camera_scale,
        orthographic_scale,
        target_world,
        center_world,
        unpadded_center_world,
        rotation_radians,
        active_camera_zones,
        active_camera_zone: active_zone.map(|zone| zone.id.clone()),
    }
}

fn smoothstep(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Where a zone puts the camera's target: at the zone's middle under a
/// cinematic lock, then moved by the zone's offset, which is stated for a view
/// whose down is `down`.
fn compose_zone(target_world: ae::Vec2, zone: Option<&CameraZoneSpec>, down: ae::Vec2) -> ae::Vec2 {
    match zone {
        Some(zone) => {
            let at = if zone.cinematic_lock {
                zone.aabb.center()
            } else {
                target_world
            } + ae::Vec2::new(down.y, -down.x) * zone.target_offset.x
                + down * zone.target_offset.y;
            ae::Vec2::new(
                zone.composition.target_x.unwrap_or(at.x),
                zone.composition.target_y.unwrap_or(at.y),
            )
        }
        None => target_world,
    }
}

/// The rate of the ease of the target where the zone gives no `easing_hz`.
const DEFAULT_TARGET_EASE_HZ: f32 = 8.0;

/// Integrate the exponential response while the goal moves from `from` to `to`.
fn ease_moving_goal(current: ae::Vec2, from: ae::Vec2, to: ae::Vec2, step: f32) -> ae::Vec2 {
    let weight = -(-step).exp_m1();
    // Use the series near zero to preserve precision in the ramp weight.
    let ramp_weight = if step < 0.01 {
        step * (0.5 - step / 6.0)
    } else {
        1.0 - weight / step
    };
    current + (from - current) * weight + (to - from) * ramp_weight
}

/// Return the camera target that keeps the subject's protected bounds inside
/// the safe region, moving `previous` as little as possible.
///
/// With camera center `C`, a world point `P` projects to the normalized screen
/// position `n = 0.5 + (P - C) / visible_view`. Requiring the whole protected
/// box to satisfy `region.min <= n <= region.max` yields a closed interval of
/// admissible camera centers per axis; the correction is then a plain clamp.
///
/// While a view is upright the two frames coincide and nothing could tell the difference; under a
/// rolled view — a gravity flip in `SubjectFrame` mode, a portal seam — they diverge by the roll,
/// and the deadzone protected the wrong screen edge. Rolling a quarter turn swapped which axis the
/// region constrained entirely.
///
///  the transform is a plain rotation by +roll, and that is worth deriving
/// rather than guessing. World is y-DOWN, render is y-UP, and screen space is
/// y-down again. World→render flips y; the camera's roll takes view-space to
/// render-space as `R(θ)`, so render→view is `R(-θ)`; view→screen flips y back.
/// Composing, `flip ∘ R(-θ) ∘ flip = R(θ)` — conjugating a rotation by a
/// reflection negates its angle — so a world delta becomes a screen delta under
/// `R(+θ)` with no sign surprises left over.
///
///  `visible_view` is deliberately the UNROTATED extent and that is exactly
/// what this needs: it describes the view's own width and height, which is what
/// a normalized screen region is a fraction OF. The rotated footprint is a
/// different question, asked by the room clamp.
fn apply_soft_subject_framing(
    desired: ae::Vec2,
    previous: ae::Vec2,
    focus: CameraFocus2d,
    visible_view: ae::Vec2,
    orthographic_scale: f32,
    framing: CameraScreenFraming,
    roll_radians: f32,
) -> ae::Vec2 {
    let visible = visible_view.max(ae::Vec2::splat(f32::EPSILON));
    let anchor = focus.stable_center();

    // World delta -> screen delta, and back. At zero roll both are the identity,
    // so every upright view resolves exactly as it did.
    let (sin, cos) = roll_radians.sin_cos();
    let to_screen = |v: ae::Vec2| ae::Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
    let to_world = |v: ae::Vec2| ae::Vec2::new(v.x * cos + v.y * sin, -v.x * sin + v.y * cos);

    let bias = to_screen(desired - anchor);

    // Protected bounds: the standing body box (so a crouch does not shrink the
    // protection), padding in viewport pixels converted to world units, and the
    // look-ahead sweep.
    //
    //  the body box is an EXTENT, not a point: rotated, it occupies a larger
    // axis-aligned rectangle on screen, which is the same footprint question the
    // room clamp asks — so it goes through the same helper rather than being
    // rotated as if it were a position.
    let half_world = focus.size.max(focus.base_size) * 0.5
        + framing.subject_padding_px.abs() * orthographic_scale.max(0.0);
    let (half_x, half_y) = rolled_view_half_extents(half_world.x, half_world.y, roll_radians);
    let half = ae::Vec2::new(half_x, half_y);
    let lead = to_screen(focus.velocity_world * framing.look_ahead_seconds.max(0.0));
    let origin = ae::Vec2::ZERO;
    let swept_min = origin.min(origin + lead) - half;
    let swept_max = origin.max(origin + lead) + half;

    let region = framing.subject_safe_region;
    let low = swept_max + bias - visible * (region.max - ae::Vec2::splat(0.5));
    let high = swept_min + bias - visible * (region.min - ae::Vec2::splat(0.5));

    // Protected bounds wider than the region on an axis: no camera center can
    // satisfy it, so center the bounds in the region rather than snapping to an
    // arbitrary edge.
    let centered =
        (swept_min + swept_max) * 0.5 + bias - visible * (region.center() - ae::Vec2::splat(0.5));

    let previous_screen = to_screen(previous - anchor);
    let resolved = ae::Vec2::new(
        if low.x <= high.x {
            previous_screen.x.clamp(low.x, high.x)
        } else {
            centered.x
        },
        if low.y <= high.y {
            previous_screen.y.clamp(low.y, high.y)
        } else {
            centered.y
        },
    );
    anchor + to_world(resolved)
}


fn world_to_centered_render(world: &ae::World, p: ae::Vec2) -> ae::Vec2 {
    ae::Vec2::new(p.x - world.size.x * 0.5, world.size.y * 0.5 - p.y)
}

/// Axis-aligned world-space half-extents of a rolled rectangular view.
///
/// The clamp must contain the rotated footprint. Absolute sine/cosine terms make the result
/// independent of rotation sign, and zero roll is the identity.
fn rolled_view_half_extents(half_view_w: f32, half_view_h: f32, roll_radians: f32) -> (f32, f32) {
    if roll_radians == 0.0 {
        return (half_view_w, half_view_h);
    }
    let (sin, cos) = roll_radians.sin_cos();
    let (sin, cos) = (sin.abs(), cos.abs());
    (
        half_view_w * cos + half_view_h * sin,
        half_view_w * sin + half_view_h * cos,
    )
}

#[allow(clippy::too_many_arguments)]
fn clamp_camera_target(
    world: &ae::World,
    target: ae::Vec2,
    half_view_w: f32,
    half_view_h: f32,
    mode: CameraClampMode,
    zone: Option<&CameraZoneSpec>,
    extra_clamp_center_world: Option<ae::Vec2>,
    must_frame_world: Option<ae::Aabb>,
    view_box: Option<ae::Aabb>,
) -> (f32, f32) {
    match mode {
        CameraClampMode::None => (target.x, target.y),
        CameraClampMode::ZoneBounds => {
            let Some(zone) = zone else {
                return clamp_to_world_bounds(
                    world,
                    target,
                    half_view_w,
                    half_view_h,
                    extra_clamp_center_world,
                    must_frame_world,
                    view_box,
                );
            };
            let bounds = zone.composition.bounds.unwrap_or(zone.aabb);
            let (half_view_w,half_view_h) = if zone.composition.bounds_space == ambition_platformer2d_world::rooms::CameraBoundsSpace::Centers {(0.0,0.0)} else {(half_view_w,half_view_h)};
            let min_x = bounds.left() + half_view_w - world.size.x * 0.5;
            let max_x = bounds.right() - half_view_w - world.size.x * 0.5;
            let min_y = world.size.y * 0.5 - (bounds.bottom() - half_view_h);
            let max_y = world.size.y * 0.5 - (bounds.top() + half_view_h);
            let (min_x, max_x, min_y, max_y) = expand_clamp_bounds_for_padding(
                world,
                min_x,
                max_x,
                min_y,
                max_y,
                extra_clamp_center_world,
            );
            hold_camera_target(
                world,
                (
                    clamp_or_center(target.x, min_x, max_x),
                    clamp_or_center(target.y, min_y, max_y),
                ),
                half_view_w,
                half_view_h,
                must_frame_world,
            )
        }
        CameraClampMode::RoomBounds => clamp_to_world_bounds(
            world,
            target,
            half_view_w,
            half_view_h,
            extra_clamp_center_world,
            must_frame_world,
            view_box,
        ),
    }
}

fn clamp_to_world_bounds(
    world: &ae::World,
    target: ae::Vec2,
    half_view_w: f32,
    half_view_h: f32,
    extra_clamp_center_world: Option<ae::Vec2>,
    must_frame_world: Option<ae::Aabb>,
    view_box: Option<ae::Aabb>,
) -> (f32, f32) {
    // The box the view stays inside, in centred render units: the room, or
    // the cast's camera bounds when the match declares them.
    let (lo, hi) = match view_box {
        Some(view_box) => {
            let a = world_to_centered_render(world, view_box.min.into());
            let b = world_to_centered_render(world, view_box.max.into());
            (a.min(b), a.max(b))
        }
        None => (-world.size * 0.5, world.size * 0.5),
    };
    let min_x = lo.x + half_view_w;
    let max_x = hi.x - half_view_w;
    let min_y = lo.y + half_view_h;
    let max_y = hi.y - half_view_h;
    let (min_x, max_x, min_y, max_y) = expand_clamp_bounds_for_padding(
        world,
        min_x,
        max_x,
        min_y,
        max_y,
        extra_clamp_center_world,
    );
    hold_camera_target(
        world,
        (
            clamp_or_center(target.x, min_x, max_x),
            clamp_or_center(target.y, min_y, max_y),
        ),
        half_view_w,
        half_view_h,
        must_frame_world,
    )
}

/// Pull a clamped camera centre back until it HOLDS `must_frame_world`, moving
/// it as little as possible. See
/// [`CameraSnapshotResolveInput::must_frame_world`].
///
/// The centres that hold the box on one axis are exactly `[box_max - half_view,
/// box_min + half_view]` — the closed interval on which the whole box projects
/// inside the view — so the correction is a plain clamp into it, exactly the
/// shape [`apply_soft_subject_framing`] uses for a screen region.
///
/// it runs AFTER the room clamp and wins, and that ordering is the whole point rather than an
/// ordering detail: this is the one caller that is asking to look outside the room on purpose.
/// While the box sits comfortably inside the view the interval is wide, the eased target is already
/// inside it, and this changes nothing — so the ordinary smoothing is untouched and only the frames
/// where the cast would otherwise leave the screen are corrected.
///
///  a box wider than the view centres on it instead, which is the honest
/// answer to an impossible request: nothing holds it, so show the middle. In
/// practice the framing floor has already widened the view past the cast, so
/// this arm is the degenerate case rather than the working one.
fn hold_camera_target(
    world: &ae::World,
    clamped: (f32, f32),
    half_view_w: f32,
    half_view_h: f32,
    must_frame_world: Option<ae::Aabb>,
) -> (f32, f32) {
    let Some(box_world) = must_frame_world else {
        return clamped;
    };
    // World→centered-render flips y, so the box's world TOP becomes its render
    // maximum. Convert both corners and re-derive the extents rather than
    // assuming which one is which.
    let a = world_to_centered_render(world, box_world.min);
    let b = world_to_centered_render(world, box_world.max);
    let render_min = ae::Vec2::new(a.x.min(b.x), a.y.min(b.y));
    let render_max = ae::Vec2::new(a.x.max(b.x), a.y.max(b.y));

    let axis = |value: f32, low: f32, high: f32, half: f32| -> f32 {
        let lo = high - half;
        let hi = low + half;
        if lo <= hi {
            value.clamp(lo, hi)
        } else {
            (low + high) * 0.5
        }
    };
    (
        axis(clamped.0, render_min.x, render_max.x, half_view_w),
        axis(clamped.1, render_min.y, render_max.y, half_view_h),
    )
}

fn expand_clamp_bounds_for_padding(
    world: &ae::World,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    extra_clamp_center_world: Option<ae::Vec2>,
) -> (f32, f32, f32, f32) {
    let Some(center_world) = extra_clamp_center_world else {
        return (min_x, max_x, min_y, max_y);
    };
    let x = center_world.x - world.size.x * 0.5;
    let y = world.size.y * 0.5 - center_world.y;
    (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y))
}

fn clamp_or_center(value: f32, min: f32, max: f32) -> f32 {
    if min <= max {
        value.clamp(min, max)
    } else {
        (min + max) * 0.5
    }
}

// Camera observation has one writer. Presentation may transform copies; simulation never consumes
// the resolved presentation snapshot.

/// Screen rectangle occupied by this view, published by the windowed host.
///
/// Size and origin are in logical display pixels. Window and image targets use
/// the same conversion to physical pixels.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct CameraViewport {
    /// Size of this view's rectangle, logical pixels (world-frame-free — a
    /// screen fact). Consumed by the observation resolve below for orthographic
    /// scale, visible-world extent and clamp half-extents.
    pub px: ae::Vec2,
    /// Top-left of this view's rectangle within the display, in logical pixels. Camera scale does
    /// not depend on origin; presentation uses it to place the view.
    pub origin_px: ae::Vec2,
}

impl CameraViewport {
    /// Convert this view to a physical target rectangle. A full display needs no crop.
    pub fn physical_rect(
        self,
        display: ambition_platformer2d_shared_tangle::gameplay_presentation::ScreenRect,
        target: UVec2,
    ) -> Option<(UVec2, UVec2)> {
        if self.origin_px == display.min && self.px == display.size() {
            return None;
        }
        let logical = display.size();
        let scale_x = target.x as f32 / logical.x.max(1.0);
        let scale_y = target.y as f32 / logical.y.max(1.0);
        let point = |at: ae::Vec2| UVec2::new(
            (at.x * scale_x).round().clamp(0.0, target.x as f32) as u32,
            (at.y * scale_y).round().clamp(0.0, target.y as f32) as u32,
        );
        let min = point(self.origin_px - display.min);
        let max = point(self.origin_px + self.px - display.min);
        Some((min, UVec2::new(max.x.saturating_sub(min.x).max(1), max.y.saturating_sub(min.y).max(1))))
    }
}

impl Default for CameraViewport {
    fn default() -> Self {
        Self {
            px: ae::Vec2::new(ae::config::WINDOW_W as f32, ae::config::WINDOW_H as f32),
            origin_px: ae::Vec2::ZERO,
        }
    }
}

/// Presentation-owned inputs applied before camera resolution.
///
/// Writers clear inactive values each frame. Rotation is an input so the resolver can clamp the
/// actual rolled footprint.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default)]
pub struct CameraPresentationInputs {
    /// Optional extra center that should remain inside the clamp bounds.
    pub extra_clamp_center_world: Option<ae::Vec2>,
    /// The chart rotation this view is presenting through, if any.
    pub chart_transit: Option<CameraChartTransit>,
}

/// Follow-camera observation resolved once per rendered frame, **or `None` on a
/// frame the cast could not be framed**.
///
/// Presentation transforms copies of this state; simulation does not consume it.
///
/// ⛔⛔ THE `Option` IS THE POINT, AND IT REPLACES A DEFAULT THAT WAS A LIE.
/// This component is inserted at view spawn so a reader never sees a view whose
/// state is missing — and its `Default` used to be a full, plausible frame:
/// `center_world: ZERO` with `default_base_view()`'s real dimensions. Meanwhile
/// the resolver honours its own contract by RETURNING rather than inventing an
/// origin when the cast is unresolvable.
///
/// ⇒ Two individually correct decisions composed into the behaviour the contract
/// forbids: a reader got a snapshot that was syntactically present and
/// semantically a world-origin fallback nobody wrote. Measured 2026-09-04 —
/// a smash frame check reported both fighters "132 units outside a 568x320 frame
/// centred (0,0)" on tick 3, and a probe found NOTHING in the world at the
/// origin on any tick. The frame was `Default`, verbatim, dimensions and all.
///
/// ⭐ So absence is representable now and the compiler asks every reader about
/// it. The decomposition doctrine's rule (`docs/planning/engine/architecture.md`)
/// in one line: **a default that is a plausible
/// member of the value space it replaces turns a composition error into a silent
/// measurement error.**
#[derive(bevy::prelude::Component, Clone, Debug, Default)]
pub struct ResolvedCameraSnapshot(pub Option<ResolvedCameraFrame>);

/// The frame itself — only ever constructed by the resolver.
#[derive(Clone, Debug)]
pub struct ResolvedCameraFrame {
    pub snapshot: CameraSnapshot2d,
    /// World-frame position of the followed body (the controlled subject)
    /// this tick — the un-eased follow point presentation adapters (portal
    /// continuity) key their offsets from.
    pub follow_world: ae::Vec2,
    /// The live room this frame is in: the live room of the body the view
    /// frames. A camera places the frame by the geometry of this room, and
    /// two views can be in two rooms.
    pub room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
}

impl ResolvedCameraSnapshot {
    /// The frame, if this view has been framed at all.
    pub fn frame(&self) -> Option<&ResolvedCameraFrame> {
        self.0.as_ref()
    }
}

/// What one view frames, chosen before anything about framing is derived:
/// the session default (home avatar, controlled subject or declared cast) or
/// the subject the view named. Every dependency below — focus, base size,
/// blink, the cast's box — comes from this one selection, so a pane watching
/// one body cannot inherit another population's zoom or snap.
#[derive(Clone, Copy)]
struct SelectedFraming {
    framed: bevy::prelude::Entity,
    focus: CameraFocus2d,
    subject_down: Option<ae::Vec2>,
    follow_world: ae::Vec2,
    blink: Option<CameraBlinkInput>,
    blink_snap: bool,
    must_frame_world: Option<ae::Aabb>,
    view_box: Option<ae::Aabb>,
    base_view: ae::Vec2,
    frames_the_cast: bool,
}

/// Resolve the follow camera for this frame; this is the sole writer of [`CameraEaseState`].
///
/// It runs after simulation and presentation-input adapters. Consumers of the published snapshot
/// order after [`CameraObservationSet`].
#[allow(clippy::too_many_arguments)]
/// Framing bounds and stable anchor for a declared cast.
///
/// Empty or unresolvable casts return `None`; callers must not invent a world-origin fallback.
struct CastFraming {
    /// Cast bounds drive target center, minimum view size, and must-frame clamp relaxation.
    bounds: ae::Aabb,
    /// How many bodies the cast resolved to. A DROP in this is ONE of the two
    /// discontinuities the close-rate cap exists for — see
    /// [`CAST_FRAMING_CLOSE_MAX_UNITS_PER_S`].
    members: usize,
    /// A cast member did not TRAVEL to where it now is — it was put there.
    ///
    /// The other discontinuity, and the one that was missed: a fighter that
    /// loses a stock never leaves the cast, it is teleported from the blast
    /// zone back onto the respawn platform, so the population is unchanged and
    /// the box collapses inward by the width of the stage in a single tick.
    teleported: bool,
    /// The body the presented-pose sample is taken from — the first seat, so
    /// the choice is stable rather than whichever entity sorted first.
    anchor: bevy::prelude::Entity,
    /// Each member's body: its centre and half size.
    bodies: Vec<(ae::Vec2, ae::Vec2)>,
}

/// Half the extra room left around the cast's bounding box, in world units.
/// The box with this margin is the composition the view asks for.
#[cfg(test)]
const CAST_FRAMING_MARGIN: f32 = 48.0;

/// The hard bound on how far a framed cast may zoom the view in, and the room
/// around its box, are `CastFramingTuning` (the match's, or the engine's
/// default of 0.75 and `CAST_FRAMING_MARGIN`): a cast whose members stand
/// together asks for a view smaller than that, and the bound clamps it.
#[cfg(test)]
const CAST_FRAMING_MIN_VIEW_SCALE: f32 = 0.75;

/// The view a framed cast asks for (`Q86`).
///
/// The authored view, scaled so that the cast box and its margin
/// (`presented`) fill it in the tighter axis. It is a TARGET in both
/// directions: a cast that spreads out asks for a larger view, and a cast
/// that closes in asks for a smaller one. The hard bound
/// ([`CAST_FRAMING_MIN_VIEW_SCALE`]) clamps the target and does not replace
/// it. The smoothing is the eased cast box, and the room constraint is the
/// clamp downstream.
fn cast_view_target(authored: ae::Vec2, presented: ae::Vec2, min_view_scale: f32) -> ae::Vec2 {
    let desired = (presented.x / authored.x).max(presented.y / authored.y);
    authored * desired.max(min_view_scale)
}

/// The box a cast's view stays inside, in world units: the room grown by the
/// match's camera bounds.
fn cast_camera_box(world: &ae::World, bounds: ambition_platformer2d_shared_tangle::markers::CastCameraBounds) -> ae::Aabb {
    ae::Aabb {
        min: ae::Vec2::new(-bounds.side, -bounds.rise).into(),
        max: ae::Vec2::new(world.size.x + bounds.side, world.size.y + bounds.fall).into(),
    }
}

/// A cast's box, clipped to the camera box: a body past the bounds is framed
/// AT the bounds, so the camera stops there and the body leaves the frame.
/// The VIEW is not capped to the box (Melee clamps the framing points, not
/// the picture): a cast as tall as the box still fits on screen, and the
/// view overshoots the box in the other axis as its aspect demands.
fn clip_cast_to_box(cast: ae::Aabb, view_box: ae::Aabb) -> ae::Aabb {
    let lo: ae::Vec2 = view_box.min.into();
    let hi: ae::Vec2 = view_box.max.into();
    ae::Aabb {
        min: ae::Vec2::from(cast.min).clamp(lo, hi).into(),
        max: ae::Vec2::from(cast.max).clamp(lo, hi).into(),
    }
}

/// Ceiling on how fast an inward cast edge may close WHILE A DISCONTINUITY IS
/// SETTLING, in world units per second.
///
/// Two facts make this a special case rather than a general speed limit.
///
/// Exponential easing moves a FRACTION of the remaining gap, so its first step
/// is proportional to the size of the discontinuity: a fighter leaving play
/// collapsed the cast box by 241 units and the "eased" close still moved the
/// framing further on that one frame than any ordinary frame of the match — the
/// cut the easing exists to prevent, and the bigger the jump the bigger the
/// jerk.
///
/// But a cap that is always on cannot tell a collapse from an APPROACH. Bodies
/// close the box under their own power all match long — a fall or a reversed
/// launch closes an edge as fast as a body travels — so a general cap makes the
/// view lag the fight continuously and never catch up. Shipping one at 240
/// units/s did exactly that.
///
/// So it is gated on the thing that actually IS discontinuous: the cast losing
/// a member. A cast that shrank did not move, it changed shape. During ordinary
/// play this never binds at all, and the rate alone governs.
///
/// Because it is gated, its VALUE is free: it trades only how long a collapse
/// takes to settle against how much of it lands on one frame. At 400 units/s a
/// 241-unit collapse contributes ~3 units to the framing centre on the frame it
/// happens — well inside ordinary per-frame motion — and is gone in about six
/// tenths of a second. An ungated cap could not be set here; it would have
/// throttled every approach in the match.
pub const CAST_FRAMING_CLOSE_MAX_UNITS_PER_S: f32 = 400.0;

/// How long the cap stays armed after the cast loses a member.
///
/// Long enough to spread the collapse the population change caused, short
/// enough that it is gone before ordinary play resumes. At the cap above, a
/// 241-unit collapse closes in about a fifth of a second.
const CAST_FRAMING_SETTLE_SECONDS: f32 = 0.5;

/// Does this frame's cast population mean a discontinuity is starting?
///
/// A DROP only. A cast that GAINED a member grew its box outward, and outward
/// edges are adopted immediately — there is nothing to smooth.
///
/// ⛔ This is not the whole question, and reading it as though it were is how
/// the respawn lurch survived: a fighter losing a stock is a member that
/// neither left nor joined. See [`CastFraming::teleported`].
fn a_cast_member_was_lost(previous: Option<usize>, now: usize) -> bool {
    previous.is_some_and(|previous| now < previous)
}

/// Which cast members arrived somewhere they could not have travelled to?
///
/// `last_seen` is this system's own record of where each member was on the
/// previous resolve, updated in place. A member with no record yet is new and
/// cannot have teleported.
///
/// ⭐ THE PREDICATE IS `presented_pose`'s, deliberately. That module already
/// refuses to EXTRAPOLATE across a teleport; this one must refuse to CHASE
/// one, and both are the same question about the same bodies. A second
/// implementation here would be a second opinion that drifts.
///
/// One tick is assumed rather than measured, which is the conservative
/// direction: a frame that advanced two ticks could read a very fast body as a
/// teleport, and the only consequence is that the cap arms for half a second
/// during play it would not otherwise touch.
fn placed_cast_members(
    last_seen: &mut Vec<(bevy::prelude::Entity, ae::Vec2)>,
    now: &[(bevy::prelude::Entity, ae::Vec2, ae::Vec2)],
) -> Vec<bevy::prelude::Entity> {
    let mut placed = Vec::new();
    for (entity, pos, vel) in now {
        if let Some((_, was)) = last_seen.iter().find(|(seen, _)| seen == entity) {
            if !crate::presented_pose::travelled_under_own_power(*was, *pos, *vel, 1) {
                placed.push(*entity);
            }
        }
    }
    last_seen.clear();
    last_seen.extend(now.iter().map(|(entity, pos, _)| (*entity, *pos)));
    placed
}

/// How far an inward edge may move this frame, in world units.
///
/// `f32::INFINITY` during ordinary play: the exponential rate alone governs an
/// approach, and anything finite here lags the fight. Finite only while a
/// population drop is settling.
fn cast_close_allowance(settling_seconds: f32, dt: f32) -> f32 {
    if settling_seconds > 0.0 {
        CAST_FRAMING_CLOSE_MAX_UNITS_PER_S * dt
    } else {
        f32::INFINITY
    }
}

/// A cast's presented frame: where the view is centred and how big it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CastFrame {
    centre: ae::Vec2,
    size: ae::Vec2,
}

impl CastFrame {
    fn of(bounds: ae::Aabb) -> Self {
        Self {
            centre: bounds.center().into(),
            size: (bounds.max - bounds.min).into(),
        }
    }

    fn aabb(self) -> ae::Aabb {
        ae::Aabb::new(self.centre, self.size * 0.5)
    }
}

/// One tick's share of the way to the target for each part of the frame
/// (`1 - e^(-hz dt)`), and the discontinuity cap in world units.
#[derive(Clone, Copy, Debug)]
struct CastEase {
    pan: f32,
    zoom_out: f32,
    zoom_in: f32,
    max_step: f32,
}

/// The frame a cast asks for this tick: `framed` (the members' padded boxes,
/// stopped at the camera box) with `floor_share` of the view below it,
/// scaled from the authored view to fit and floored at `min_view_scale`.
fn cast_frame_target(
    framed: ae::Aabb,
    authored: ae::Vec2,
    tuning: &ambition_platformer2d_shared_tangle::markers::CastFramingTuning,
) -> CastFrame {
    let span: ae::Vec2 = (framed.max - framed.min).into();
    // The view's height H holds the box and the floor: H = span + share × H.
    let tall = span.y / (1.0 - tuning.floor_share.clamp(0.0, 0.9));
    let size = cast_view_target(authored, ae::Vec2::new(span.x, tall), tuning.min_view_scale);
    let centre: ae::Vec2 = framed.center().into();
    CastFrame {
        centre: centre + ae::Vec2::new(0.0, (tall - span.y) * 0.5),
        size,
    }
}

/// The presented frame one tick on, toward `target`.
///
/// The centre and the size follow separately (Melee eases the camera's
/// interest and its position on their own terms): a fight that moves pans the
/// view without zooming it, and a fight that spreads zooms it without
/// dragging the centre. The size opens at the zoom-out share and closes at
/// the zoom-in share. While a discontinuity settles, the centre and each
/// edge move at most `max_step` a tick, so the jerk of a member leaving or
/// being put back does not scale with how far it went.
fn ease_cast_frame(previous: CastFrame, target: CastFrame, ease: CastEase) -> CastFrame {
    let pan = (target.centre - previous.centre) * ease.pan;
    let pan = pan.clamp_length_max(ease.max_step);
    let opening = target.size.x > previous.size.x;
    let size = previous.size + (target.size - previous.size) * if opening { ease.zoom_out } else { ease.zoom_in };
    let size = if opening { size } else { size.max(previous.size - ae::Vec2::splat(2.0 * ease.max_step)) };
    CastFrame {
        centre: previous.centre + pan,
        size,
    }
}

/// Framing bounds and stable anchor for the declared cast.
///
/// ⛔ EVERY MEMBER IS IN THE BOX, INCLUDING ONE THAT WAS JUST PLACED. Leaving a
/// respawning fighter out looks like the clean way to absorb the teleport — it
/// took the stock-loss lurch from 143 units to 6.7 — and
/// `every_live_fighter_stays_inside_the_frame` refused it on 8 body-frames at up
/// to 97 units, correctly: the excluded body IS the respawning fighter, it is
/// alive and drawn on the respawn platform, and a frame that does not contain it
/// is a frame with a live fighter outside it. The camera has to move.
///
/// ⛔ EACH MEMBER IS FRAMED WHERE IT IS DRAWN (its presented pose), not where
/// its last tick left it. The view eases every rendered frame; framed on tick
/// poses, its target stood still between ticks and jumped a tick's travel at
/// each one, so on a display faster than the sim the view lurched once a tick
/// under bodies drawn moving smoothly (MEASURED, `cast_camera_jerk_on_a_fast_display`:
/// 6.56 px of step change a frame at 144 Hz, two fighters at 400 px/s). The
/// teleport predicate still reads the tick poses: it is about where the
/// bodies WENT.
fn frame_the_cast(
    cast: &[bevy::prelude::Entity],
    bodies: &bevy::prelude::Query<(bevy::prelude::Entity, &ambition_platformer2d_core::BodyKinematics, Option<&FrameAlongside>)>,
    presented: &bevy::prelude::Query<&crate::presented_pose::PresentedPose>,
    last_seen: &mut Vec<(bevy::prelude::Entity, ae::Vec2)>,
) -> Option<CastFraming> {
    let mut anchor = None;
    let mut members = 0usize;
    let mut member_bodies = Vec::new();
    let mut now: Vec<(bevy::prelude::Entity, ae::Vec2, ae::Vec2)> = Vec::new();
    let (mut min, mut max) = (
        ae::Vec2::new(f32::MAX, f32::MAX),
        ae::Vec2::new(f32::MIN, f32::MIN),
    );
    for entity in cast {
        let Ok((_, kin, _)) = bodies.get(*entity) else {
            continue;
        };
        anchor.get_or_insert(*entity);
        members += 1;
        now.push((*entity, kin.pos, kin.vel));
        let at = kin.pos + presented.get(*entity).map_or(ae::Vec2::ZERO, |pose| pose.delta());
        let half = kin.size() / 2.0;
        member_bodies.push((at, half));
        min.x = min.x.min(at.x - half.x);
        min.y = min.y.min(at.y - half.y);
        max.x = max.x.max(at.x + half.x);
        max.y = max.y.max(at.y + half.y);
    }
    let teleported = !placed_cast_members(last_seen, &now).is_empty();
    let anchor = anchor?;
    Some(CastFraming {
        bounds: ae::Aabb {
            min: min.into(),
            max: max.into(),
        },
        members,
        teleported,
        anchor,
        bodies: member_bodies,
    })
}

pub fn resolve_camera_observation(
    // Each view reads the live room of the body it frames. A sole-room read
    // does not run while two rooms are live, and then every view keeps the
    // frame from before the second room opened.
    geometry: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<ae::RoomGeometry>,
    room_specs: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    time: bevy::prelude::Res<bevy::prelude::Time>,
    // What the developer tools ask of every view, in the camera's vocabulary.
    debug_view: bevy::prelude::Res<ambition_platformer2d_shared_tangle::camera_ease::CameraDebugView>,
    // `Option`: with no live session nothing asks for a zoom.
    room_zooms: Option<
        ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
            ambition_platformer2d_shared_tangle::camera_ease::RoomZoomRequests,
        >,
    >,
    user_settings: bevy::prelude::Res<ambition_persistence::settings::UserSettings>,
    ease_tuning: bevy::prelude::Res<
        ambition_platformer2d_shared_tangle::camera_ease::CameraEaseTuning,
    >,
    // They are components on a view entity now, so reading one requires naming WHICH view, and a
    // second local view is an extra row rather than an architecture. See `local_view`.
    mut views: bevy::prelude::Query<
        (
            bevy::prelude::Entity,
            &CameraViewport,
            &CameraScreenFraming,
            &CameraPresentationInputs,
            &CameraReferenceFrame,
            // `None` — every single-view composition — frames the session's, resolved once
            // above the loop.
            &crate::local_view::ResolvedViewSubject,
            Option<&crate::local_view::ViewParticipant>,
            Option<&crate::local_view::ViewSubject>,
            &mut ambition_camera_presentation::CameraEaseState,
            &mut ResolvedCameraSnapshot,
            &mut crate::camera_policy::CameraPolicyState,
        ),
        bevy::prelude::With<crate::local_view::LocalView>,
    >,
    // The room each view framed on its last resolve, by view: two views can
    // frame two rooms.
    mut last_camera_room: bevy::prelude::Local<Vec<(bevy::prelude::Entity, ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance)>>,
    // WHERE THE FOLLOWED SUBJECT WAS on the previous resolve, so a body that
    // was PUT somewhere can be told from one that travelled there.
    //
    // ⭐⭐ THE CAST CAMERA ALREADY HAD THIS TERM and the single-subject FOLLOW
    // had none — `snap_camera` was `blink || room_changed`, so a teleport
    // INSIDE one room was chased at the ease rate. Measured by Jon: a synthetic
    // teleport panned the view 440px over about 40 ticks.
    //
    // A `Local` for the same reason `last_camera_room` is one: it is this
    // system's own record of what it last presented, not simulation state.
    // And the velocity it carried then: a body that stopped dead at the end of
    // a short move (a ledge grab zeroes it on the tick it pulls the body to
    // the lip) travelled with the speed it had going in.
    //
    // By view: (view, the body it framed, where, how fast). A pane watching
    // one body must not snap because a different body was put somewhere.
    mut last_subject_placement: bevy::prelude::Local<Vec<(bevy::prelude::Entity, bevy::prelude::Entity, ae::Vec2, ae::Vec2)>>,
    // THE CAST FRAMING'S PRESENTED STATE, as one param.
    //
    //  `Local`s rather than fields on `CameraEaseState`, and for the same
    // reason `last_camera_room` is one: what the CAST spans is a fact about the
    // world this system resolves ONCE, above the per-observer loop, while
    // `CameraEaseState` is per view. Presentation-only either way — nothing in
    // the simulation reads any of it.
    //
    //  grouped into a tuple because this system is at Bevy's parameter
    // ceiling, which is the same pressure that produced `followed_body` below.
    // They are one thing anyway: the box being presented, the population and
    // the positions it was last seen at, and how long the discontinuity cap
    // stays armed.
    cast_framing_state: (
        // The box eased toward the cast's real bounds, at the match's rates
        // (`CastFramingTuning::open_hz` / `close_hz`).
        bevy::prelude::Local<Option<ae::Aabb>>,
        // The population last seen — a DROP arms the cap.
        bevy::prelude::Local<Option<usize>>,
        // Where each member was last seen — a member that did not TRAVEL to
        // where it now is arms the cap too. See `placed_cast_members`.
        bevy::prelude::Local<Vec<(bevy::prelude::Entity, ae::Vec2)>>,
        // How long the cap stays armed.
        bevy::prelude::Local<f32>,
    ),
    player: bevy::prelude::Query<
        (
            bevy::prelude::Entity,
            &ambition_platformer2d_core::BodyKinematics,
            &ae::BodyBaseSize,
            &ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState,
        ),
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    // The session's default subject, for a view that names none of its own.
    controlled: bevy::prelude::Res<ambition_platformer2d_shared_tangle::markers::ControlledSubject>,
    cast: (
        bevy::prelude::Res<ambition_platformer2d_shared_tangle::markers::FramedCast>,
        Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::markers::CastFramingTuning>>,
        bevy::prelude::Query<&ambition_platformer2d_shared_tangle::markers::CastFramingInterest>,
        Option<bevy::prelude::Res<crate::BlinkPreviewFact>>,
        (
            ambition_platformer2d_world::collision::CollisionWorld,
            bevy::prelude::Query<(
                &ambition_combat::moveset::MovePlayback,
                &ae::BodyKinematics,
                &ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame,
                Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            )>,
        ),
    ),
    // Subject resolution moved to `resolve_view_subjects` and the headroom came back; the grouping
    // stayed because it was always the honest shape.
    //
    // The camera frames the PRESENTED subject, not the raw tick pose: this and
    // the sprite must sample the same frame-clock position, or they disagree by
    // up to a tick of travel and the subject shudders — see `presented_pose`.
    followed_body: (
        bevy::prelude::Query<(bevy::prelude::Entity, &ambition_platformer2d_core::BodyKinematics, Option<&FrameAlongside>)>,
        bevy::prelude::Query<&crate::presented_pose::PresentedPose>,
        // The frame the followed body resolved this tick (ADR 0024), for a
        // view that presents in its subject's frame rather than the world's. Read
        // off the SAME entity the framing follows, so orientation and framing
        // cannot disagree about whose view this is — and read as an
        // already-resolved fact, never by asking gravity anything.
        bevy::prelude::Query<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        // The followed body's held look (`BodyPoseView::gaze_secs`).
        bevy::prelude::Query<&crate::pose_view::BodyPoseView>,
        bevy::prelude::Query<&ae::BodyGroundState>,
        bevy::prelude::Query<&ambition_extension_host::ViewObservations>,
        bevy::prelude::Query<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        Option<bevy::prelude::Res<ambition_extension_host::AdmittedExtensions>>,
        Option<bevy::prelude::Res<ambition_extension_host::InstalledPortCodecs>>,
        Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::ScenePresentation>>,
    ),
) {
    let (framed, cast_framing, interests, blinks, _teleports) = cast;
    let cast_framing_tuning = cast_framing.as_deref().copied().unwrap_or_default();
    let (body_kinematics, presented, subject_frames, poses, grounds, view_observations, ids, admitted, codecs, cutscene) = followed_body;
    let (mut live_cast, mut live_members, mut cast_last_seen, mut settling) = cast_framing_state;
    // The dev tools can replace the player's view size for a while.
    let (base_view_w, base_view_h) = match debug_view.view_size {
        Some(size) => (size.x.max(64.0), size.y.max(64.0)),
        None => user_settings.video.camera_zoom.base_view(),
    };
    let mut base_view = ae::Vec2::new(base_view_w, base_view_h);
    // Before the cast eases `base_view`: the eased extent belongs to the views
    // framing the cast, and a pane watching its own subject keeps this one.
    let authored_base_view = base_view;
    let overview_scale = debug_view.overview_scale.max(1.0);

    // That is the failure mode this repo has been bitten by repeatedly: presentation not
    // running looks exactly like presentation running badly.
    //
    // The home avatar remains the source of blink easing and the base size when
    // there IS one, because those are its presentation state. When there is not,
    // the CONTROLLED SUBJECT supplies the frame on its own.
    // Set only by the FRAMED-CAST arm below: every other follow has a single
    // subject the ordinary clamp already keeps on screen, and relaxing a room
    // clamp for one of those would just show the void beside the room.
    let mut must_frame_world: Option<ae::Aabb> = None;
    let mut view_box: Option<ae::Aabb> = None;
    // A DECLARED CAST IS THE SUBJECT. Only a match fills `FramedCast` (its
    // seats, `match_activation`), and a match frames every seat, whoever is
    // sitting in one: the home avatar and the controlled subject are members
    // of the cast, not the thing the camera follows. Before this, a human
    // seat was the avatar, so human play got the single-body follow and the
    // cast framing ran only CPU-versus-CPU (capture_scene films, 2026-10-30).
    let cast_declared = !framed.0.is_empty();
    let home = if cast_declared {
        None
    } else {
        player.single().ok().map(|(e, b, bs, bc)| (e, *b, *bs, *bc))
    };
    // `None`: the session has no default subject this tick. Only the views
    // that frame the default lose their frame; a view that names its own
    // subject does not depend on it.
    let default_subject = 'default: { Some(match home {
        Some((entity, body, base_size, blink)) => (body, base_size, blink, entity),
        None => {
            // What to frame is a presentation decision this resolver is TOLD (`FramedCast`), never
            // one it guesses: a scan for bodies would have to decide which ones matter, and whoever
            // published the cast already knows.
            match controlled
                .0
                .filter(|_| !cast_declared)
                .and_then(|subject| body_kinematics.get(subject).ok().map(|(_, kin, _)| (*kin, subject)))
            {
                Some((kin, subject)) => (
                    kin,
                    ae::BodyBaseSize {
                        base_size: kin.size(),
                    },
                    // No home avatar means no blink state to ease from, which is
                    // correct rather than a fallback: a fighter does not blink.
                    ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default(),
                    subject,
                ),
                None => {
                    if !cast_last_seen.is_empty()
                        && !cast_last_seen.iter().any(|(entity, _)| framed.0.contains(entity))
                    {
                        *live_cast = None;
                        *live_members = None;
                        *settling = 0.0;
                    }
                    let Some(cast) =
                        frame_the_cast(&framed.0, &body_kinematics, &presented, &mut cast_last_seen)
                    else {
                        //  forget the eased framing with the cast, or the next
                        // match opens by closing in from the last one's final
                        // spread instead of at its own true framing.
                        *live_cast = None;
                        *live_members = None;
                        cast_last_seen.clear();
                        *settling = 0.0;
                        // Every view that frames the default clears below
                        // (`withdraw`), with its ease: a view that published
                        // no frame has nothing to interpolate from.
                        break 'default None;
                    };
                    let dt = time.delta_secs().max(0.0);
                    let rate = |hz: f32| (1.0 - (-hz * dt).exp()).clamp(0.0, 1.0);
                    view_box = cast_framing_tuning.bounds.and_then(|bounds| {
                        let room = geometry.room_of(cast.anchor)?;
                        Some(cast_camera_box(&geometry.in_room(room)?.0, bounds))
                    });
                    let clip = |bounds: ae::Aabb| view_box.map_or(bounds, |view_box| clip_cast_to_box(bounds, view_box));
                    // THE CAP IS FOR DISCONTINUITIES, and this resolve has
                    // TWO. A cast can lose a member, and a member can be put
                    // somewhere rather than travel there. Arm on either; leave
                    // ordinary following to the rates alone, or the view lags
                    // every approach for the whole match.
                    let discontinuity = a_cast_member_was_lost(*live_members, cast.members) || cast.teleported;
                    if discontinuity {
                        *settling = CAST_FRAMING_SETTLE_SECONDS;
                    }
                    *live_members = Some(cast.members);
                    let max_step = cast_close_allowance(*settling, dt);
                    *settling = (*settling - dt).max(0.0);
                    // THE TARGET, raw this tick: each member's padded box,
                    // stopped at the camera box, so a body past the box is
                    // framed at the box with no padding beyond it.
                    let margin = cast_framing_tuning.margin_for(cast.members);
                    #[cfg(feature = "simulation")]
                    let upcoming = framed.0.iter().filter_map(|entity| {
                        let (world, bodies) = &_teleports;
                        let (playback, body, frame, room) = bodies.get(*entity).ok()?;
                        let target = ambition_platformer2d_actor::abilities::traversal::teleport::forecast_directional_teleport(
                            playback, body, frame.down(), || world.room(room)?.solids(),
                        )?;
                        Some(clip(ae::Aabb::new(target, body.half_extent() + ae::Vec2::splat(margin))))
                    });
                    #[cfg(not(feature = "simulation"))]
                    let upcoming = std::iter::empty();
                    let framed = cast
                        .bodies
                        .iter()
                        .map(|(at, half)| clip(ae::Aabb::new(*at, *half + ae::Vec2::splat(margin))))
                        .chain(interests.iter().filter(|region| framed.0.contains(&region.owner)
                            && region.approach.is_none_or(|areas| cast.bodies.iter().any(|(at, _)| {
                                areas.iter().any(|area| at.cmpge(area.min).all() && at.cmple(area.max).all())
                            })))
                            .map(|region| clip(region.bounds)))
                        .chain(blinks.iter().flat_map(|preview| &preview.reticles).filter_map(|reticle| {
                            if !framed.0.contains(&reticle.owner) { return None; }
                            let (_, body, _) = body_kinematics.get(reticle.owner).ok()?;
                            Some(clip(ae::Aabb::new(reticle.target, body.size() * 0.5)))
                        }))
                        .chain(upcoming)
                        .reduce(|a, b| ae::Aabb {
                            min: ae::Vec2::from(a.min).min(b.min.into()).into(),
                            max: ae::Vec2::from(a.max).max(b.max.into()).into(),
                        })
                        .unwrap_or(cast.bounds);
                    let target = cast_frame_target(framed, base_view, &cast_framing_tuning);
                    // THE VIEW follows the target: the centre at the pan
                    // rate, the size at the zoom-out or zoom-in rate. The
                    // first frame of a cast ADOPTS: a match opens framed.
                    let previous = live_cast.map(CastFrame::of).map(|mut frame| {
                        if discontinuity {
                            // The view can shift to keep a fighter on screen. Start
                            // from that center when the fighter leaves or moves instantly.
                            let shown = views.iter().find_map(|(_, _, _, _, _, subject, seat, body, _, resolved, _)| {
                                if subject.0.is_some() || seat.is_some() || body.is_some() {
                                    return None;
                                }
                                let snapshot = &resolved.0.as_ref()?.snapshot;
                                // The follow resolver adds the preset offset after the pan.
                                // Remove it from the displayed center before we pan again.
                                let size = snapshot.requested_view;
                                let (x, y) = user_settings.video.camera_framing.target_offset(
                                    size.x, size.y, ae::BodyKinematics::default().facing,
                                );
                                Some(snapshot.center_world - ae::Vec2::new(x, y))
                            });
                            frame.centre = shown.unwrap_or(frame.centre);
                        }
                        frame
                    });
                    let eased = match previous {
                        Some(previous) => ease_cast_frame(
                            previous,
                            target,
                            CastEase {
                                pan: rate(cast_framing_tuning.pan_hz),
                                zoom_out: cast_framing_tuning.zoom_out_hz.map_or(1.0, rate),
                                zoom_in: rate(cast_framing_tuning.zoom_in_hz),
                                max_step,
                            },
                        ),
                        None => target,
                    };
                    // THE BODIES ARE NEVER CUT OFF inside the camera box: the
                    // view is never smaller than the one that holds them, and
                    // the clamp downstream moves the centre to hold them
                    // (`must_frame_world`). A launch leads the view out at
                    // once; the padding follows at the zoom rate. A settling
                    // discontinuity caps only the close and the pan.
                    let bodies = clip(cast.bounds);
                    let eased = CastFrame {
                        size: eased.size.max(cast_view_target(base_view, ae::Vec2::from(bodies.max - bodies.min), 0.0)),
                        ..eased
                    };
                    *live_cast = Some(eased.aabb());
                    base_view = eased.size;
                    let centre = eased.centre;
                    let presented = eased.size;
                    must_frame_world = Some(bodies);
                    (
                        ae::BodyKinematics {
                            pos: centre,
                            //  the framed CAST is not a body that crouches:
                            // its extent and its baseline extent are the same
                            // number by construction, so saying so once here
                            // makes the compensation vanish instead of being
                            // special-cased downstream.
                            canonical_size: presented,
                            ..Default::default()
                        },
                        // The PRESENTED framing, not the raw box — the two must
                        // be one number or the base size would close on the
                        // frame the view is still easing through.
                        ae::BodyBaseSize {
                            base_size: presented,
                        },
                        ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default(
                        ),
                        cast.anchor,
                    )
                }
            }
        }
    }) };
    let default_framing = default_subject.map(|(mut player_body, player_base_size, blink_cam, mut followed)| {
        // Follow the CONTROLLED SUBJECT's body. Zoom + blink easing stay on the
        // home avatar's presentation state; only the follow point tracks the
        // driven body.
        //
        // ⛔ NOT WHILE A CAST IS DECLARED. The cast's centre is the follow point
        // then, and the driven body is one of its members: following it here
        // pulled a human's match frame toward the human's own fighter (MEASURED:
        // 49 px left and 50 px down of the pair's centre, two fighters).
        if let Some(subject) = controlled.0.filter(|_| !cast_declared) {
            if let Ok((_, kin, _)) = body_kinematics.get(subject) {
                player_body.pos = kin.pos;
                // Soft framing leads the DRIVEN body; leading the home avatar's
                // velocity while possessing something else would aim the camera at
                // where a body the participant is not controlling is going.
                player_body.vel = kin.vel;
                followed = subject;
            }
        }
        // The SIM position, kept before the presented offset is folded in — the
        // placement predicate is about where the BODY went. Framing samples the
        // presented pose, on the frame clock the sprite is drawn on, or the two
        // disagree by up to a tick of travel and the subject shudders.
        let subject_sim_pos = player_body.pos;
        // A cast's centre is already framed from its members' presented poses
        // (`frame_the_cast`); carrying it by one member's lead as well moved the
        // pair's view by seat 0's tick sawtooth.
        if let Some(presented) = presented.get(followed).ok().filter(|_| !cast_declared) {
            player_body.pos += presented.delta();
            // Its scale too: drawn before a scaling crossing, it is framed
            // at the scale it is drawn at (portal R6).
            player_body.material = presented.material(player_body.material);
        }
        SelectedFraming {
            framed: followed,
            focus: CameraFocus2d {
                center_world: player_body.pos,
                tick_center_world: subject_sim_pos,
                grounded: grounds.get(followed).is_ok_and(|g| g.on_ground),
                size: player_body.size(),
                // The standing shape is canonical; the size it is compared with is
                // physical. Unscaled, a shrunk body read as crouched.
                base_size: player_base_size.base_size * player_body.material.scale(),
                facing: player_body.facing,
                velocity_world: player_body.vel,
                look: poses.get(followed).map_or(0.0, |pose| camera_look(pose.gaze_secs)),
                scale: player_body.material.scale(),
            },
            subject_down: subject_frames.get(followed).ok().map(|frame| frame.down()),
            follow_world: player_body.pos,
            blink: Some(CameraBlinkInput {
                blink_in_timer: blink_cam.blink_in_timer,
                blink_in_duration: blink_cam.blink_in_duration,
                blink_camera_from: blink_cam.blink_camera_from,
                planned_arrival: if cast_declared {
                    None
                } else {
                    blinks.iter().flat_map(|preview| &preview.reticles)
                        .find(|reticle| reticle.owner == followed).map(|reticle| reticle.target)
                },
            }),
            blink_snap: blink_cam.camera_snap_timer > 0.0,
            must_frame_world,
            view_box,
            base_view,
            frames_the_cast: cast_declared,
        }
    });
    // THIS VIEW's own subject, framed on its own terms. Same three answers
    // the session resolve produces — where to look, which way is down there, and
    // what the snapshot should report as the follow point — for a body the
    // session is not following.
    //
    //  its own extent is its own baseline, which is the same answer the
    // no-home-avatar arm above gives: the crouch compensation in
    // `CameraFocus2d::stable_center` subtracts `(base_size.y - size.y) / 2`, and
    // there is no baseline pose to compare a spectated body against.
    let view_focus = |subject: bevy::prelude::Entity| {
        let (_, kin, _) = body_kinematics.get(subject).ok()?;
        // The PRESENTED position, on the frame clock, for the same reason the
        // session subject uses it: framing the tick pose while the sprite is
        // drawn on the frame clock makes the subject shudder at speed.
        let center = kin.pos + presented.get(subject).map_or(ae::Vec2::ZERO, |p| p.delta());
        Some((
            CameraFocus2d {
                center_world: center,
                tick_center_world: kin.pos,
                grounded: grounds.get(subject).is_ok_and(|g| g.on_ground),
                size: kin.size(),
                base_size: poses.get(subject).map_or(kin.size(), |pose| pose.base_size),
                facing: kin.facing,
                velocity_world: kin.vel,
                look: poses.get(subject).map_or(0.0, |pose| camera_look(pose.gaze_secs)),
                // The drawn sample's scale, as its place is (portal R6).
                scale: presented.get(subject).map_or(kin.material, |p| p.material(kin.material)).scale(),
            },
            subject_frames.get(subject).ok().map(|frame| frame.down()),
            center,
        ))
    };
    let cast_subjects = &framed.0;
    //  what to look at is a world question; how to present it is a VIEW
    // question. Everything above is resolved once — the followed body and the
    // framing focus — and everything below is answered per observer, the room
    // too: two views can frame two live rooms.
    for (
        view,
        viewport,
        screen_framing,
        presentation,
        reference_frame,
        view_subject,
        declared_participant,
        declared_body,
        mut camera_state,
        mut resolved,
        mut policy_state,
    ) in &mut views
    {
        // A view that named a subject frames that subject or nothing: a named
        // body that is gone, or a seat nothing drives, withdraws the view
        // rather than turning it into a second view of the default.
        let explicit = view_subject.0.is_some() || declared_participant.is_some() || declared_body.is_some();
        let selection = if explicit {
            view_subject.0.and_then(|subject| {
                let (focus, subject_down, follow_world) = view_focus(subject)?;
                Some(SelectedFraming {
                    framed: subject,
                    focus,
                    subject_down,
                    follow_world,
                    // `blink` is the HOME AVATAR's arrival easing: handing it to
                    // a pane watching somebody else would yank that pane when
                    // the participant blinks. `must_frame_world`, `view_box`
                    // and the eased base size belong to the view framing the
                    // declared cast.
                    blink: None,
                    blink_snap: false,
                    must_frame_world: None,
                    view_box: None,
                    base_view: authored_base_view,
                    frames_the_cast: false,
                })
            })
        } else {
            default_framing
        };
        // ⛔⛔ A VIEW WITH NOTHING TO FRAME SAYS SO, or `ResolvedCameraSnapshot`
        // keeps `Some(the frame from before its subject went away)`, which a
        // reader cannot tell from a frame resolved this tick; the camera stage
        // would present it, and local views outlive sessions.
        //
        // ⭐ THE EASE IS RESET WITH IT. A view that published no frame has
        // nothing to interpolate FROM, so its next subject is ADOPTED as a
        // first frame, the rule `live_observer_roll`'s `None` states for roll.
        let Some(SelectedFraming {
            framed,
            focus,
            subject_down,
            follow_world,
            blink,
            blink_snap,
            must_frame_world,
            view_box,
            base_view,
            frames_the_cast,
        }) = selection
        else {
            *resolved = ResolvedCameraSnapshot(None);
            camera_state.target_initialized = false;
            camera_state.live_observer_roll = None;
            camera_state.blink_start = None;
            *policy_state = Default::default();
            last_subject_placement.retain(|(seen, ..)| *seen != view);
            continue;
        };
        // ⭐⭐ THE SUBJECT WAS PUT THERE RATHER THAN TRAVELLING. Without this
        // term a teleport inside one room was chased at the ease rate (Jon
        // measured a 440px pan over about 40 ticks). The predicate is
        // `presented_pose`'s, which the cast path uses too: one opinion.
        // Sampled on the TICK pose; the presented sample is a sub-tick offset
        // the velocity cannot explain. Per view, about the body THIS view
        // frames.
        let at = focus.tick_center_world;
        let moving = focus.velocity_world;
        let record = last_subject_placement.iter().position(|(seen, ..)| *seen == view);
        let subject_placed = match record.map(|index| last_subject_placement[index]) {
            // A DIFFERENT subject is not a teleport — possession and view changes
            // hand the camera a new body, and the room/blink terms cover the rest.
            Some((_, was, ..)) if was != framed => false,
            // The faster of the velocities either side of the tick: a ledge grab
            // pulls the body up to 30 units to the lip and zeroes its velocity
            // on the same tick, which the velocity after alone read as a teleport
            // and snapped the view.
            Some((_, _, was_at, was_moving)) => !crate::presented_pose::travelled_under_own_power(
                was_at,
                at,
                if was_moving.length_squared() > moving.length_squared() { was_moving } else { moving },
                1,
            ),
            None => false,
        };
        match record {
            Some(index) => last_subject_placement[index] = (view, framed, at, moving),
            None => last_subject_placement.push((view, framed, at, moving)),
        }
        // The room this view frames is the live room of its framed body. When
        // that room cannot be told, the view keeps its last frame.
        let Some(room) = geometry.room_of(framed) else {
            continue;
        };
        let (Some(room_geometry), Some(definition)) = (geometry.in_room(room), room_specs.definition_in(room)) else {
            continue;
        };
        let mut bounds = must_frame_world.unwrap_or_else(|| ae::Aabb::new(focus.center_world, focus.size * 0.5));
        let mut companions = false;
        for (entity, kin, relation) in &body_kinematics {
            if !relation.is_some_and(|relation| relation.subject.is_none_or(|subject| subject == framed)) || geometry.room_of(entity) != Some(room) {
                continue;
            }
            let relation = relation.expect("a companion relation");
            let at = kin.pos + presented.get(entity).map_or(ae::Vec2::ZERO, |pose| pose.delta());
            let framed_box = relation.bounds(at, kin.size());
            let middle = (ae::Vec2::from(framed_box.min) + ae::Vec2::from(framed_box.max)) * 0.5;
            if middle.distance(focus.center_world) > relation.max_distance {
                continue;
            }
            companions = true;
            bounds.min = bounds.min.min(framed_box.min);
            bounds.max = bounds.max.max(framed_box.max);
        }
        let active_spec = room_specs.rooms().spec(definition);
        let room_changed = match last_camera_room.iter_mut().find(|(seen, _)| *seen == view) {
            Some((_, last)) if *last == room => false,
            Some((_, last)) => {
                *last = room;
                true
            }
            None => {
                last_camera_room.push((view, room));
                true
            }
        };
        let subject_changed = camera_state.ground_subject != Some(framed);
        if subject_changed {
            camera_state.ground_focus = None;
            camera_state.ground_subject = Some(framed);
            camera_state.blink_start = None;
        }
        let subject = must_frame_world.unwrap_or_else(|| ae::Aabb::new(focus.center_world, focus.size * 0.5));
        let adopt = subject_changed || room_changed || !camera_state.target_initialized;
        camera_state.alongside = ease_alongside(
            camera_state.alongside.filter(|_| !adopt),
            companions.then_some(bounds),
            subject,
            if adopt { 1.0 } else { 1.0 - (-ALONGSIDE_EASE_HZ * time.delta_secs().max(0.0)).exp() },
        );
        let (base_view, must_frame_world) = match camera_state.alongside {
            Some([min, max]) => {
                // The zoom this view already has shows part of that room.
                let span = (max - min + ae::Vec2::splat(cast_framing_tuning.margin * 2.0)) / camera_state.live_scale.max(1.0);
                (
                    cast_view_target(base_view, span, cast_framing_tuning.min_view_scale).max(base_view),
                    Some(ae::Aabb { min: min.into(), max: max.into() }),
                )
            }
            None => (base_view, must_frame_world),
        };
        // A cast's frame was eased above at the match's pan rate; the follow
        // resolve adopts it rather than easing the centre a second time.
        let snap_camera = blink_snap || room_changed || frames_the_cast;
        if room_changed {
            // Disjoint LDtk areas: reset target easing so it never interpolates
            // through unrelated world coordinates. PER VIEW, because each view
            // eases toward its own target.
            camera_state.target_initialized = false;
            camera_state.live_observer_roll = None;
        }
        // ⛔⛔ A TELEPORT A PORTAL IS ALREADY PRESENTING IS NOT OURS TO SNAP.
        // Portal continuity translates the body and holds it at the SAME SCREEN
        // POSITION by offsetting the view; snapping to the body on top of that
        // is two policies answering one discontinuity, and it showed up as a
        // 178px visible step through a floor-ceiling transit.
        //
        // ⭐ THE PORTAL'S OWN INPUTS SAY SO — written pre-resolve by the
        // presentation adapter, and already read three lines down for the
        // chart roll. No new channel, and no dependency on the portal crate
        // from here.
        //
        // A room change still resets the camera. Blink and portal transit each
        // supply their own continuity during relocation.
        let portal_presents_this_translation =
            presentation.extra_clamp_center_world.is_some() || presentation.chart_transit.is_some();
        let smooths_relocation = portal_presents_this_translation || blink.is_some_and(CameraBlinkInput::arriving);
        let snap_camera = snap_camera || (subject_placed && !smooths_relocation);
        // The room editor's pan: the view is centred on its point, not on the
        // subject, and held by nothing (the overview's rules).
        let focus = match debug_view.look_at {
            Some(at) => CameraFocus2d { center_world: at, tick_center_world: at, velocity_world: ae::Vec2::ZERO, look: 0.0, ..focus },
            None => focus,
        };
        let mut resolve_input = CameraSnapshotResolveInput {
            policy: None,
            cutscene: None,
            world: &room_geometry.0,
            camera_zones: &active_spec.camera_zones,
            focus,
            base_view,
            viewport_px: viewport.px,
            aspect_policy: user_settings.video.camera_aspect,
            framing: user_settings.video.camera_framing,
            overview_scale,
            // The zoom the gameplay of the room this view frames asks for.
            room_zoom_scale: room_zooms
                .as_deref()
                .map_or(1.0, |requests| requests.zoom_in(Some(room)))
                .max(1.0),
            overview_camera: debug_view.overview || debug_view.look_at.is_some(),
            snap_camera,
            blink,
            dt: time.delta_secs(),
            mode: CameraSnapshotResolveMode::Eased,
            extra_clamp_center_world: presentation.extra_clamp_center_world,
            ease_tuning: *ease_tuning,
            screen_framing: Some(*screen_framing),
            // THIS VIEW's frame policy, read off the view that is being resolved.
            // The room's own frame, where it has one, is over it.
            reference_frame: active_spec.metadata.view_frame.unwrap_or(*reference_frame),
            subject_down,
            // Written pre-resolve by the portal adapter, exactly like the
            // extra clamp beside it — so the snapshot states the view's
            // ACTUAL final orientation instead of one the renderer
            // overwrites afterwards.
            chart_transit: presentation.chart_transit,
            must_frame_world,
            view_box,
        };
        resolve_input.cutscene = cutscene.as_deref().and_then(|scenes| scenes.camera_in(room.ordinal()));
        let program = active_spec
            .metadata
            .camera_policy
            .as_deref()
            .unwrap_or(ambition_world_port::camera::DEFAULT_POLICY);
        let reset_policy = room_changed
            || subject_changed
            || (blink_snap && !policy_state.was_snapping)
            || (subject_placed && !smooths_relocation);
        policy_state.was_snapping = blink_snap;
        if reset_policy || policy_state.program != program {
            camera_state.previous_goal_world = None;
            camera_state.scroll_watermark_x = None;
            camera_state.active_composition = None;
            camera_state.transition_active = false;
            policy_state.records = Default::default();
            policy_state.last_intent = None;
            policy_state.program = program.to_owned();
        }
        policy_state.frame = policy_state.frame.wrapping_add(1);
        let mut observation = crate::camera_policy::facts(&resolve_input, Some(&camera_state));
        observation.reset = reset_policy;
        use ambition_world_port::camera::CameraContinuity;
        observation.continuity = if room_changed {
            CameraContinuity::RoomChanged
        } else if subject_changed {
            CameraContinuity::SubjectChanged
        } else if portal_presents_this_translation {
            CameraContinuity::ChartTransit
        } else if subject_placed && !smooths_relocation {
            CameraContinuity::Placed
        } else {
            CameraContinuity::Continuous
        };
        observation.subjects[0].id = ids
            .get(framed)
            .map_or_else(|_| String::new(), |id| id.to_string());
        observation.previous_center = resolved
            .0
            .as_ref()
            .map_or(focus.center_world, |frame| frame.snapshot.center_world)
            .into();
        observation.room = active_spec.id.clone();
        observation.room_instance = u64::from(room.ordinal());
        if frames_the_cast {
            observation.subjects = cast_subjects
                .iter()
                .filter_map(|subject| {
                    let (_, kin, _) = body_kinematics.get(*subject).ok()?;
                    if geometry.room_of(*subject) != Some(room) {
                        return None;
                    }
                    Some(ambition_world_port::camera::CameraSubject {
                        id: ids
                            .get(*subject)
                            .map_or_else(|_| String::new(), |id| id.to_string()),
                        previous_position: None,
                        position: (kin.pos
                            + presented
                                .get(*subject)
                                .map_or(ae::Vec2::ZERO, |pose| pose.delta()))
                        .into(),
                        physical_position: kin.pos.into(),
                        size: kin.size().into(),
                        standing_size: poses
                            .get(*subject)
                            .map_or(kin.size(), |pose| pose.base_size)
                            .into(),
                        velocity: kin.vel.into(),
                        down: subject_frames
                            .get(*subject)
                            .map_or(ae::Vec2::Y, |frame| frame.down())
                            .into(),
                        grounded: grounds.get(*subject).is_ok_and(|ground| ground.on_ground),
                        facing: kin.facing,
                        look: poses
                            .get(*subject)
                            .map_or(0.0, |pose| camera_look(pose.gaze_secs)),
                    })
                })
                .collect();
        }
        observation.subjects.sort_by(|a, b| a.id.cmp(&b.id));
        if !reset_policy && observation.continuity == CameraContinuity::Continuous {
            if let Some(previous) = policy_state.last_observation.as_ref() {
                for subject in &mut observation.subjects {
                    subject.previous_position = previous
                        .subjects
                        .iter()
                        .find(|was| !subject.id.is_empty() && was.id == subject.id)
                        .map(|was| was.physical_position);
                }
            }
        }
        let result = match (admitted.as_deref(), codecs.as_deref()) {
            (Some(admitted), Some(codecs)) => ambition_extension_host::invoke_view_policy::<
                ambition_world_port::camera::CameraPolicyPort,
                ambition_world_port::camera::CameraIntentPort,
            >(
                &admitted.0,
                codecs,
                program,
                policy_state.frame,
                time.delta_secs(),
                &observation,
                &view_observations
                    .get(view)
                    .expect("view observation bundle")
                    .0,
                &mut policy_state.records,
                |intent| crate::camera_policy::validate(intent, &observation),
            ),
            _ if program == ambition_world_port::camera::DEFAULT_POLICY => {
                Ok(ambition_world_port::camera::native_policy(&observation))
            }
            _ => Err(ambition_extension_sdk::Fault::Module(
                format!("camera policy {program} needs an extension host").into(),
            )),
        };
        match result {
            Ok(intent) => {
                policy_state.last_intent = Some(intent);
                policy_state.fault = None;
            }
            Err(fault) => {
                let message = fault.to_string();
                if policy_state.fault.as_deref() != Some(&message) {
                    bevy::log::error!("camera policy {program}: {message}");
                }
                policy_state.fault = Some(message);
            }
        }
        policy_state.last_observation = Some(observation);
        let Some(intent) = policy_state.last_intent.as_ref() else {
            *resolved = ResolvedCameraSnapshot(None);
            continue;
        };
        resolve_input.policy = Some(intent);
        let snapshot = resolve_follow_camera_snapshot(resolve_input, Some(&mut camera_state));

        *resolved = ResolvedCameraSnapshot(Some(ResolvedCameraFrame {
            snapshot,
            follow_world,
            room,
        }));
    }
    // A view that is gone has no last room.
    last_camera_room.retain(|(view, _)| views.contains(*view));
    last_subject_placement.retain(|(view, ..)| views.contains(*view));
}

/// How the stick reads in the room that the view frames. A room can have a view
/// frame of its own (`RoomMetadata::view_frame`), and the stick then follows
/// it: `tick_controlled_brains` reads the stick by the same rule. What draws a
/// stick asks here, so its marks agree with what the stick does.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ViewedStick<'w, 's> {
    views: bevy::prelude::Query<'w, 's, &'static ResolvedCameraSnapshot>,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>,
}

impl ViewedStick<'_, '_> {
    /// `mode`, the player's own, under the frame of the first framed view's room.
    pub fn mode(&self, mode: ae::InputFrameMode) -> ae::InputFrameMode {
        self.views
            .iter()
            .find_map(ResolvedCameraSnapshot::frame)
            .and_then(|frame| self.rooms.definition_in(frame.room))
            .and_then(|room| room.spec().metadata.view_frame)
            .map_or(mode, |frame| mode.under_camera(frame))
    }
}

/// Ordering handle for the camera observation resolve.
///
/// Everything that FEEDS the resolve (the host's presentation layout) orders
/// `.before` this; everything that CONSUMES it (the camera stage, the physical
/// viewport application, the surround) orders `.after`. One handle, one
/// schedule, so the relationship is expressible rather than assumed.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct CameraObservationSet;

/// Camera observation runs once per rendered frame in `Update`.
///
/// [`CameraViewState`] stores diagnostics on each view rather than in a global
/// resource so multi-view readers always consume the state for their own view.
#[derive(bevy::prelude::Component, Clone, Debug)]
pub struct CameraViewState {
    pub base_view: ambition_platformer2d_core::Vec2,
    pub requested_view: ambition_platformer2d_core::Vec2,
    pub visible_view: ambition_platformer2d_core::Vec2,
    pub zoom_multiplier: f32,
    pub orthographic_scale: f32,
    pub target_world: ambition_platformer2d_core::Vec2,
    pub center_world: ambition_platformer2d_core::Vec2,
    pub active_camera_zones: usize,
    pub active_camera_zone: Option<String>,
}

impl Default for CameraViewState {
    fn default() -> Self {
        Self::from(&CameraSnapshot2d::default())
    }
}

impl From<&CameraSnapshot2d> for CameraViewState {
    fn from(snapshot: &CameraSnapshot2d) -> Self {
        Self {
            base_view: snapshot.base_view,
            requested_view: snapshot.requested_view,
            visible_view: snapshot.visible_view,
            zoom_multiplier: snapshot.zoom_multiplier,
            orthographic_scale: snapshot.orthographic_scale,
            target_world: snapshot.target_world,
            center_world: snapshot.center_world,
            active_camera_zones: snapshot.active_camera_zones,
            active_camera_zone: snapshot.active_camera_zone.clone(),
        }
    }
}

/// Resolve the single view presented by the main camera for diagnostics.
///
/// A camera with `PresentsView` selects that view. An unlinked single-camera,
/// single-view composition selects its only view. Multiple views without a link,
/// or multiple main cameras, are ambiguous and return no presented view rather
/// than choosing by iteration order. Draw systems that support multiview should
/// iterate views directly instead of using this single-view helper.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PresentedViewState<'w, 's> {
    cameras: bevy::prelude::Query<
        'w,
        's,
        Option<&'static crate::local_view::PresentsView>,
        bevy::prelude::With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>,
    >,
    views: bevy::prelude::Query<
        'w,
        's,
        (bevy::prelude::Entity, &'static CameraViewState),
        bevy::prelude::With<crate::local_view::LocalView>,
    >,
}

impl PresentedViewState<'_, '_> {
    /// The presented view's state, or `None` when there is no view to read (a
    /// headless or pre-composition host).
    pub fn get(&self) -> Option<&CameraViewState> {
        let mut presenting = self.cameras.iter();
        let first = presenting.next();
        if presenting.next().is_some() {
            bevy::log::error_once!(
                "a draw system asked for THE presented view state while several main \
                 cameras exist; refusing to guess. Each camera presents its own view, \
                 so this reader has to be keyed by view before split-screen can land."
            );
            return None;
        }
        // The binding rule is stated once, in `local_view` — this reader shares
        // it with the camera stage and the physical viewport applier rather than
        // keeping a third copy that can drift.
        let on_hand =
            crate::local_view::ViewsOnHand::survey(self.views.iter().map(|(view, _)| view));
        let view = on_hand.presented_by(first.flatten().copied())?;
        self.views.get(view).ok().map(|(_, state)| state)
    }
}

/// The player's camera-frame setting, applied to the local view.
///
///  the component is still the selection; this only gives it a player-facing source. left
/// the selection unbuilt on purpose so the policy could not become a process-global mode, and
/// that constraint is intact: this writes a per-view COMPONENT, so when views become indexed
/// each one can take its policy from wherever it likes and nothing here has to be removed.
///
///  writes only on a real change. An unconditional write would mark the
/// component changed every frame, and `is_changed()` ticks do not rewind — a
/// rollback resimulation would see a fresh "changed" on every replayed tick.
///
///  absent settings leave the component alone rather than forcing a default, so
/// a host that has no `UserSettings` (the unit tests, a headless probe) keeps the
/// "a game can just write the component" path that `local_view` pins.
///
/// Only views bound to the preference ([`ReferenceFrameSource::Preference`])
/// follow it. A view whose composition authored its frame keeps it: the
/// writer used to reach every view, so a world-fixed pane became
/// player-relative on the next Update whenever the setting said so.
fn apply_camera_reference_frame_setting(
    user_settings: Option<bevy::prelude::Res<ambition_persistence::settings::UserSettings>>,
    mut views: bevy::prelude::Query<(&mut CameraReferenceFrame, Option<&ReferenceFrameSource>)>,
) {
    let Some(settings) = user_settings.as_deref() else {
        return;
    };
    let wanted = settings.gameplay.camera_reference_frame;
    for (mut frame, source) in &mut views {
        if source.copied().unwrap_or_default() == ReferenceFrameSource::Preference && *frame != wanted {
            *frame = wanted;
        }
    }
}

/// Where a view's [`CameraReferenceFrame`] comes from.
///
/// A binding, stated, rather than inferred from whether the view's value
/// happens to equal the setting's.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReferenceFrameSource {
    /// The player's Gameplay-menu setting (`camera_reference_frame`), the
    /// default for every local view.
    #[default]
    Preference,
    /// The composition chose this view's frame; the setting does not touch it.
    Authored,
}

impl ReferenceFrameSource {
    /// A view whose frame the composition chose: insert on the view.
    pub fn authored(frame: CameraReferenceFrame) -> impl bevy::prelude::Bundle {
        (frame, Self::Authored)
    }
}

/// EVERY FACT A LOCAL VIEW CARRIES, IN ONE PLACE.
///
///  it is a function, not a comment, because the alternative is a
/// hand-kept carry list. The single-view path
/// ([`CameraObservationPlugin`]) and the N-view composition helper
/// ([`crate::local_view::compose_local_views`]) both need a view that satisfies
/// the resolve's query, and a component present in one and missing in the other
/// is not a compile error, not a panic, and not a log line — it is a view that
/// silently does not match `resolve_camera_observation`'s query, which reads as
/// a camera frozen at the origin. With one definition the two paths cannot
/// differ; adding a fact here reaches both by construction.
///
///  `local_view:tests` pins the two spawn paths to one component set. The identity
/// ([`crate:local_view:LocalViewId`]) is passed separately, so what is here is exactly the
/// facts each view owns.
pub fn local_view_facts() -> impl bevy::prelude::Bundle {
    (
        crate::camera_policy::CameraPolicyState::default(),
        ambition_extension_host::ViewObservations::default(),
        CameraViewport::default(),
        CameraScreenFraming::default(),
        CameraPresentationInputs::default(),
        CameraReferenceFrame::default(),
        ReferenceFrameSource::default(),
        ambition_camera_presentation::CameraEaseState::default(),
        ResolvedCameraSnapshot::default(),
        // Where this view is looking, resolved from its own declaration before
        // anything frames it. Here rather than at the two spawn sites for the
        // reason this whole function exists.
        crate::local_view::ResolvedViewSubject::default(),
        // The meters this view's HUD shows (Q150). Here so a view the split
        // opens has a HUD from its first frame.
        crate::facts::ViewHudFacts::default(),
        crate::facts::SharedViewHudFacts::default(),
        crate::facts::ViewHudSeat::default(),
        // Carried here for the same reason as the others — a reader must never see a frame
        // where the view exists and its state does not.
        CameraViewState::default(),
    )
}

pub struct CameraObservationPlugin;

impl bevy::prelude::Plugin for CameraObservationPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        app.init_resource::<crate::facts::PartyReturnPrompts>();
        // Nothing asked of the camera until the dev tools publish a request.
        app.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::CameraDebugView>();
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
        use bevy::prelude::IntoScheduleConfigs as _;
        //  THE VIEW IS SPAWNED HERE, at plugin BUILD time, and that is not
        // a detail. From a startup system there would be one frame with no
        // view, so every reader would need `single()` + `else { return }` — the
        // shape that has produced four production defects in this repository,
        // because a system that silently does nothing looks exactly like one
        // that ran. A view that exists before any schedule runs cannot produce
        // that frame.
        crate::local_view::spawn_local_view(
            app.world_mut(),
            crate::local_view::LocalViewId::FIRST,
            local_view_facts(),
        );

        // Declared ONLY when the sim shares this schedule.
        if app.sim_is(bevy::prelude::Update) {
            app.configure_sets(
                bevy::prelude::Update,
                CameraObservationSet
                    .after(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::CoreSimulation),
            );
        }
        // The resolve frames the PRESENTED subject, so the frame-clock resample
        // must already have happened this frame.
        app.configure_sets(
            bevy::prelude::Update,
            CameraObservationSet
                .after(crate::presented_pose::PresentedPoseSet)
                .after(ambition_platformer2d_shared_tangle::camera_ease::CameraDebugViewPublished),
        );
        app.add_systems(
            bevy::prelude::Update,
            (
                apply_camera_reference_frame_setting,
                // A view per seat while the seats are in different live
                // rooms (V5). A view it opens is resolved from the next frame.
                #[cfg(feature = "simulation")]
                crate::local_view::split_views_by_live_room,
                // WHO EACH VIEW IS WATCHING, before anything frames one.
                // Chained, so the resolve below reads a fact rather than
                // searching control authority for it.
                crate::local_view::resolve_view_subjects,
                // Each view's HUD meters follow the subject just resolved.
                crate::facts::rebuild_view_hud_facts,
                ambition_extension_host::collect_view_observations,
                resolve_camera_observation,
                #[cfg(feature = "simulation")]
                crate::facts::rebuild_party_return_prompts,
            )
                .chain()
                .in_set(CameraObservationSet),
        );
    }
}

#[cfg(test)]
mod m2_forward_scroll_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    fn world() -> ae::World {
        ae::World::new(
            "m2",
            ae::Vec2::new(4000.0, 600.0),
            ae::Vec2::ZERO,
            Vec::new(),
        )
    }

    fn zone(policy: CameraScrollPolicy) -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: "scroll".into(),
            name: "scroll".into(),
            aabb: ae::Aabb::new(ae::Vec2::new(2000.0, 300.0), ae::Vec2::new(2000.0, 300.0)),
            priority: 0,
            zoom: Some(1.0),
            target_offset: ae::Vec2::ZERO,
            easing_hz: None,
            cinematic_lock: false,
            clamp_mode: CameraClampMode::None,
            scroll_policy: policy,
        }
    }

    fn resolve(
        world: &ae::World,
        zones: &[CameraZoneSpec],
        x: f32,
        ease: &mut CameraEaseState,
    ) -> f32 {
        let snap = resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                policy: None, cutscene: None,
                world,
                camera_zones: zones,
                focus: CameraFocus2d {
                    center_world: ae::Vec2::new(x, 300.0),
                    tick_center_world: ae::Vec2::new(x, 300.0),
                    grounded: false,
                    size: ae::Vec2::new(24.0, 40.0),
                    base_size: ae::Vec2::new(24.0, 40.0),
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(480.0, 270.0),
                viewport_px: ae::Vec2::new(480.0, 270.0),
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: true,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing: None,
                reference_frame: Default::default(),
                subject_down: None,
            },
            Some(ease),
        );
        snap.center_world.x
    }

    /// The wiring, not just the clamp. A player who runs right and then walks
    /// back left leaves the camera where it was. This is the whole of Mary-O's
    /// scroll rule, resolved through the real snapshot path.
    #[test]
    fn a_forward_only_zone_refuses_to_scroll_back() {
        let w = world();
        let zones = [zone(CameraScrollPolicy::ForwardOnlyX)];
        let mut ease = CameraEaseState::default();

        let far = resolve(&w, &zones, 1800.0, &mut ease);
        let back = resolve(&w, &zones, 1400.0, &mut ease);
        assert!(
            (back - far).abs() < 0.5,
            "camera followed the player back: {far} -> {back}"
        );
        // ...and forward progress still works.
        let further = resolve(&w, &zones, 2200.0, &mut ease);
        assert!(further > far + 100.0, "{far} -> {further}");
    }

    /// A `Free` zone — every zone authored before — follows the player both ways, and clears
    /// any watermark it inherited from a forward-only zone it just left.
    #[test]
    fn a_free_zone_follows_both_ways_and_clears_the_watermark() {
        let w = world();
        let zones = [zone(CameraScrollPolicy::Free)];
        let mut ease = CameraEaseState {
            scroll_watermark_x: Some(9999.0),
            ..Default::default()
        };

        let far = resolve(&w, &zones, 1800.0, &mut ease);
        assert!(ease.scroll_watermark_x.is_none(), "leaving clears it");
        let back = resolve(&w, &zones, 1400.0, &mut ease);
        assert!(
            back < far - 100.0,
            "a free camera comes back: {far} -> {back}"
        );
    }
}

#[cfg(test)]
mod follow_ease_tests {
    use super::*;

    #[test]
    fn steady_follow_has_the_same_speed_on_short_and_long_frames() {
        let room = ae::World::new(
            "steady_follow",
            ae::Vec2::new(8000.0, 1600.0),
            ae::Vec2::ZERO,
            Vec::new(),
        );
        let mut state = CameraEaseState::default();
        let speed = 400.0;
        let mut x = 2000.0;
        let mut previous_center = x;
        let mut max_error: f32 = 0.0;
        for frame in 0..180 {
            let dt = if frame % 2 == 0 { 1.0 / 120.0 } else { 1.0 / 40.0 };
            x += speed * dt;
            let position = ae::Vec2::new(x, 800.0);
            let body = ae::Vec2::new(24.0, 40.0);
            let view = ae::Vec2::new(640.0, 360.0);
            let camera = resolve_follow_camera_snapshot(
                CameraSnapshotResolveInput {
                    policy: None,
                    cutscene: None,
                    world: &room,
                    camera_zones: &[],
                    focus: CameraFocus2d {
                        center_world: position,
                        tick_center_world: position,
                        grounded: true,
                        size: body,
                        base_size: body,
                        facing: 1.0,
                        velocity_world: ae::Vec2::new(speed, 0.0),
                        look: 0.0,
                        scale: 1.0,
                    },
                    base_view: view,
                    viewport_px: view,
                    aspect_policy: CameraAspectPolicy::FixedHeight,
                    framing: CameraFramingPreset::default(),
                    overview_scale: 1.0,
                    room_zoom_scale: 1.0,
                    overview_camera: false,
                    snap_camera: false,
                    blink: None,
                    dt,
                    mode: CameraSnapshotResolveMode::Eased,
                    extra_clamp_center_world: None,
                    ease_tuning: CameraEaseTuning::default(),
                    screen_framing: None,
                    reference_frame: CameraReferenceFrame::default(),
                    subject_down: None,
                    chart_transit: None,
                    must_frame_world: None,
                    view_box: None,
                },
                Some(&mut state),
            );
            if frame >= 90 {
                let pan_speed = (camera.center_world.x - previous_center) / dt;
                max_error = max_error.max((pan_speed - speed).abs());
            }
            previous_center = camera.center_world.x;
        }
        assert!(max_error < 0.5, "the pan speed varied by {max_error} units per second");
    }
}

/// A room as high as two views, with a zone on its lower rows: the corridor
/// of Mary-O 1-2 under its top road.
#[cfg(test)]
mod zone_change_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    const ZONE_TOP: f32 = 256.0;
    const BODY: ae::Vec2 = ae::Vec2::new(24.0, 40.0);
    /// A sample well inside the lower corridor.
    const DEEP: f32 = 200.0;

    fn world() -> ae::World {
        ae::World::new("rows", ae::Vec2::new(4000.0, 672.0), ae::Vec2::ZERO, Vec::new())
    }

    fn corridor() -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: "corridor".into(),
            name: "corridor".into(),
            aabb: ae::Aabb::new(ae::Vec2::new(2000.0, 464.0), ae::Vec2::new(2000.0, 208.0)),
            priority: 0,
            zoom: Some(1.0),
            target_offset: ae::Vec2::ZERO,
            easing_hz: None,
            cinematic_lock: false,
            clamp_mode: CameraClampMode::ZoneBounds,
            scroll_policy: CameraScrollPolicy::Free,
        }
    }

    /// `feet` is the bottom of the body on the tick; `drawn_ahead` is how far
    /// down the frame clock has carried the drawn body from it.
    fn resolve(
        zones: &[CameraZoneSpec],
        feet: f32,
        drawn_ahead: f32,
        ease: &mut CameraEaseState,
    ) -> CameraSnapshot2d {
        let tick = ae::Vec2::new(2000.0, feet - BODY.y * 0.5);
        resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                policy: None,
                cutscene: None,
                world: &world(),
                camera_zones: zones,
                focus: CameraFocus2d {
                    center_world: tick + ae::Vec2::new(0.0, drawn_ahead),
                    tick_center_world: tick,
                    grounded: false,
                    size: BODY,
                    base_size: BODY,
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(480.0, 270.0),
                viewport_px: ae::Vec2::new(480.0, 270.0),
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: false,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing: None,
                reference_frame: Default::default(),
                subject_down: None,
            },
            Some(ease),
        )
    }

    #[test]
    fn fitting_uses_viewing_bounds_instead_of_the_activation_gate() {
        use ambition_platformer2d_world::rooms::CameraFit;
        let mut gate = corridor();
        gate.aabb = ae::Aabb::new(ae::Vec2::new(2000.0,380.0),ae::Vec2::new(10.0,10.0));
        gate.composition.fit = CameraFit::FitView;
        gate.clamp_mode = CameraClampMode::RoomBounds;
        let frame = resolve(&[gate.clone()],400.0,0.0,&mut CameraEaseState::default());
        assert_eq!(frame.zoom_multiplier,1.0);
        gate.clamp_mode = CameraClampMode::ZoneBounds;
        gate.composition.bounds = Some(ae::Aabb::new(ae::Vec2::new(2000.0,336.0),ae::Vec2::new(2000.0,336.0)));
        let frame = resolve(&[gate],400.0,0.0,&mut CameraEaseState::default());
        assert_eq!(frame.zoom_multiplier,1.0);
    }

    #[test]
    fn a_fixed_roof_composition_holds_a_jump_and_releases_on_drop() {
        let mut upper = corridor();
        upper.id = "upper".into();
        upper.aabb = ae::Aabb::new(ae::Vec2::new(2000.0,128.0),ae::Vec2::new(2000.0,128.0));
        upper.priority = 10;
        upper.composition.sample = ambition_platformer2d_world::rooms::CameraActivationSample::Feet;
        upper.composition.target_y = Some(240.0);
        upper.clamp_mode = CameraClampMode::RoomBounds;
        let zones = [corridor(),upper];
        let mut ease = CameraEaseState::default();
        let resolve = |y: f32, grounded: bool, snap: bool, state: &mut CameraEaseState| {
            let at = ae::Vec2::new(2000.0, y);
            resolve_follow_camera_snapshot(
                CameraSnapshotResolveInput {
                    policy: None,
                    cutscene: None,
                    world: &world(),
                    camera_zones: &zones,
                    focus: CameraFocus2d {
                        center_world: at
                            + ae::Vec2::new(
                                0.0,
                                if !grounded && y < ZONE_TOP - BODY.y * 0.5 {
                                    -3.0
                                } else {
                                    0.0
                                },
                            ),
                        tick_center_world: at,
                        grounded,
                        size: BODY,
                        base_size: BODY,
                        facing: 1.0,
                        velocity_world: ae::Vec2::ZERO,
                        look: 0.0,
                        scale: 1.0,
                    },
                    base_view: ae::Vec2::new(568.0, 320.0),
                    viewport_px: ae::Vec2::new(1200.0, 900.0),
                    aspect_policy: CameraAspectPolicy::FitDesign,
                    framing: CameraFramingPreset::default(),
                    overview_scale: 1.0,
                    room_zoom_scale: 1.0,
                    overview_camera: false,
                    snap_camera: snap,
                    blink: None,
                    dt: 1.0 / 120.0,
                    mode: CameraSnapshotResolveMode::Eased,
                    extra_clamp_center_world: None,
                    chart_transit: None,
                    must_frame_world: None,
                    view_box: None,
                    ease_tuning: CameraEaseTuning {
                        ..Default::default()
                    },
                    screen_framing: None,
                    reference_frame: Default::default(),
                    subject_down: None,
                },
                Some(state),
            )
        };
        let roof = ZONE_TOP - BODY.y * 0.5;
        let standing = resolve(roof, true, true, &mut ease).center_world.y;
        for y in (0..115)
            .chain((0..115).rev())
            .map(|rise| roof - rise as f32)
        {
            let jump = resolve(y, false, false, &mut ease);
            assert!((jump.center_world.y - standing).abs() < 0.001);
        }
        assert!((resolve(roof, true, false, &mut ease).center_world.y - standing).abs() < 0.001);
        for y in 0..240 {
            resolve(roof + y as f32, false, false, &mut ease);
        }
        assert!(resolve(roof + 240.0, true, false, &mut ease).center_world.y > standing + 100.0);
        let airborne = resolve(roof - 64.0, false, false, &mut ease);
        assert_eq!(airborne.active_camera_zone.as_deref(),Some("upper"));
        assert_eq!(airborne.target_world.y,240.0);
        let landed = resolve(roof, true, false, &mut ease);
        assert_eq!(landed.target_world.y,airborne.target_world.y);
    }

    /// She comes down on the top line of the zone. The drawn body is under the
    /// line for a frame; the body is not, and the camera stays where it is.
    #[test]
    fn a_body_drawn_ahead_of_its_tick_is_not_in_a_zone_it_has_not_reached() {
        let zones = [corridor()];
        let mut ease = CameraEaseState::default();
        let mut still = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        for _ in 0..120 {
            still = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        }
        assert_eq!(still.active_camera_zone, None, "feet on the line are not in the zone");

        let landing = resolve(&zones, ZONE_TOP, 6.0, &mut ease);
        assert_eq!(
            landing.active_camera_zone, None,
            "the drawn body put her in the zone, and the body on the tick is not in it"
        );
        assert!(
            (landing.center_world.y - still.center_world.y).abs() < 8.0,
            "the camera went {} units in the frame she landed",
            landing.center_world.y - still.center_world.y
        );
    }

    /// She goes down through the line and into the zone, at a walk. The zone
    /// takes the frame over across its band, and the centre goes to the zone's
    /// clamp with her and never steps.
    #[test]
    fn the_centre_does_not_step_when_the_zone_changes() {
        let zones = [corridor()];
        let mut ease = CameraEaseState::default();
        let mut last = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        for _ in 0..120 {
            last = resolve(&zones, ZONE_TOP, 0.0, &mut ease);
        }
        let above = last.center_world.y;

        let mut largest = 0.0f32;
        for k in 0..240 {
            // Down 2 units a tick until her centre is past the band.
            let feet = ZONE_TOP + (2.0 * k as f32).min(DEEP);
            let next = resolve(&zones, feet, 0.0, &mut ease);
            largest = largest.max((next.center_world.y - last.center_world.y).abs());
            last = next;
        }
        assert_eq!(last.active_camera_zone.as_deref(), Some("corridor"));
        let travelled = last.center_world.y - above;
        assert!(travelled > 100.0, "the zone did not move the camera: {travelled}");
        assert!(
            largest < travelled * 0.2,
            "the camera went {largest} of {travelled} units in one tick"
        );
        // The centre ends where the zone frames her alone (a camera that
        // starts there, with no history).
        let alone = resolve(&zones, ZONE_TOP + DEEP, 0.0, &mut CameraEaseState::default());
        assert!(
            (last.center_world.y - alone.center_world.y).abs() < 0.5,
            "{} against {}",
            last.center_world.y,
            alone.center_world.y
        );
    }

}

#[cfg(test)]
mod cast_framing_tests {
    use super::*;

    fn frame(x: f32, w: f32) -> CastFrame {
        CastFrame { centre: ae::Vec2::new(x, 0.0), size: ae::Vec2::new(w, w * 0.5625) }
    }

    fn ease(pan: f32, zoom_out: f32, zoom_in: f32, max_step: f32) -> CastEase {
        CastEase { pan, zoom_out, zoom_in, max_step }
    }

    /// A match may ease the zoom OUT too (Smash: a launch leads the view out
    /// at its own rate); the engine's `None` (a share of 1) adopts it at once.
    #[test]
    fn the_view_opens_at_the_zoom_out_rate_and_at_once_without_one() {
        let alpha = 1.0 - (-4.0_f32 / 60.0).exp();
        let eased = ease_cast_frame(frame(0.0, 100.0), frame(0.0, 200.0), ease(0.5, alpha, 0.5, f32::INFINITY));
        assert!(eased.size.x > 100.0 && eased.size.x < 110.0, "a 4 Hz open moves ~6% of the gap: {:?}", eased.size);
        let adopted = ease_cast_frame(frame(0.0, 100.0), frame(0.0, 200.0), ease(0.5, 1.0, 0.5, f32::INFINITY));
        assert_eq!(adopted.size.x, 200.0, "no zoom-out rate adopts");
    }

    /// The centre and the size follow on their own rates: a fight that moves
    /// pans without zooming, a fight that spreads zooms without panning.
    #[test]
    fn pan_and_zoom_follow_separately() {
        let moved = ease_cast_frame(frame(0.0, 300.0), frame(100.0, 300.0), ease(0.25, 0.1, 0.1, f32::INFINITY));
        assert_eq!(moved.centre.x, 25.0, "the pan share of the gap");
        assert_eq!(moved.size.x, 300.0, "a move does not zoom");
        let spread = ease_cast_frame(frame(0.0, 300.0), frame(0.0, 400.0), ease(0.25, 0.1, 0.1, f32::INFINITY));
        assert_eq!(spread.centre.x, 0.0, "a spread does not pan");
        assert!((spread.size.x - 310.0).abs() < 1e-3);
    }

    /// The camera box: a body past the match's bounds is framed AT the bound.
    #[test]
    fn the_cast_stops_at_the_camera_box() {
        let world = ae::World::new("stage", ae::Vec2::new(640.0, 480.0), ae::Vec2::ZERO, Vec::new());
        let bounds = ambition_platformer2d_shared_tangle::markers::CastCameraBounds { side: 280.0, rise: 170.0, fall: 100.0 };
        let view_box = cast_camera_box(&world, bounds);
        assert_eq!(ae::Vec2::from(view_box.min), ae::Vec2::new(-280.0, -170.0));
        assert_eq!(ae::Vec2::from(view_box.max), ae::Vec2::new(920.0, 580.0));

        // One body on stage, one launched 350 px past the right side.
        let cast = ae::Aabb { min: ae::Vec2::new(300.0, 250.0).into(), max: ae::Vec2::new(990.0, 300.0).into() };
        let clipped = clip_cast_to_box(cast, view_box);
        assert_eq!(ae::Vec2::from(clipped.max).x, 920.0, "the launched body is framed at the bound");
        assert_eq!(ae::Vec2::from(clipped.min), ae::Vec2::new(300.0, 250.0), "the body on stage is untouched");
    }

    /// A fighter leaving play collapses the cast box, and the frame it happens
    /// on must look like every other frame.
    ///
    /// Exponential easing alone cannot promise that: it moves a FRACTION of the
    /// gap, so the step it takes scales with the size of the discontinuity —
    /// the bigger the cut, the bigger the jerk. This is the regression that
    /// produced a visible camera cut on the frame a stock was taken.
    #[test]
    fn a_collapse_of_any_size_closes_at_the_same_speed() {
        let dt = 1.0 / 60.0;
        let alpha = (1.0 - (-10.0_f32 * dt).exp()).clamp(0.0, 1.0);
        let max_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S * dt;
        let close = |to: f32| {
            let eased = ease_cast_frame(frame(0.0, 600.0), frame(0.0, to), ease(alpha, 1.0, alpha, max_step));
            (eased.size.x - 600.0) * 0.5
        };

        // An edge collapsing inward by a little, and by a lot.
        let small = close(560.0);
        let huge = close(-400.0);
        assert!(small < 0.0 && huge < 0.0, "both close inward");
        assert!(
            huge.abs() <= max_step + 1e-3,
            "a 500-unit collapse must not move {max_step} in one frame: moved {huge}"
        );
        // THE PROPERTY, stated as size-independence: once past the cap, how far
        // the framing moves this frame stops depending on how big the
        // discontinuity was. Uncapped, a 500-unit collapse steps 40 and a
        // 50,000-unit one steps 4,000 — the jerk scaling with the cut is the
        // whole defect.
        let enormous = close(-50_000.0);
        assert_eq!(
            huge, enormous,
            "a collapse 100x larger must move the framing exactly as far"
        );
        assert!(
            small.abs() < max_step,
            "a small collapse still eases rather than riding the cap: {small}"
        );
    }

    /// THE OTHER HALF of what the cap owes, and the one it originally broke.
    ///
    /// Size-independence says a big collapse and a small one move the framing
    /// equally. It says nothing about whether the framing KEEPS UP with a
    /// fight, and the first cap traded one property for the other: a general
    /// speed limit cannot tell a collapse from an APPROACH, so at 240 units/s
    /// it throttled ordinary play and the view lagged the fight forever.
    ///
    /// The cap is armed by a population DROP now, so during ordinary play the
    /// allowance is unbounded and the exponential rate alone governs. This is
    /// that rule, and it is the one that failed on the gate.
    #[test]
    fn ordinary_play_is_never_governed_by_the_cap() {
        let dt = 1.0 / 60.0;
        assert_eq!(
            cast_close_allowance(0.0, dt),
            f32::INFINITY,
            "an approach must be tracked by the rate alone"
        );
        assert!(
            cast_close_allowance(CAST_FRAMING_SETTLE_SECONDS, dt).is_finite(),
            "a settling collapse must be capped"
        );

        // And ONE of the two arming rules — the population half.
        assert!(a_cast_member_was_lost(Some(4), 3), "an elimination arms it");
        assert!(
            !a_cast_member_was_lost(Some(3), 3),
            "a steady cast does not"
        );
        assert!(
            !a_cast_member_was_lost(Some(3), 4),
            "a respawn grows the box OUTWARD, which is adopted immediately"
        );
        assert!(
            !a_cast_member_was_lost(None, 2),
            "the first frame adopts rather than settling"
        );
    }

    /// A FIGHTER THAT LOSES A STOCK NEVER LEAVES THE CAST, and that is why the
    /// population test alone could not see it.
    ///
    /// Measured before this existed: over one 5,400-tick CPU match the three
    /// largest single-tick camera steps were the three stock losses — 143.7,
    /// 86.3 and 82.1 world units against a p99 of 13.1 for every other tick in
    /// the match. The elimination, which DOES drop the population, was already
    /// smooth at 3.3. The cap was doing its job perfectly for the case it knew
    /// about and was blind to its sibling.
    ///
    /// The negative cases are the whole test: a body travelling fast under its
    /// own power must NOT arm the cap, or this becomes the general speed limit
    /// that was already tried and reverted for lagging every approach.
    #[test]
    fn a_respawned_fighter_is_a_discontinuity_even_though_the_cast_is_the_same_size() {
        use bevy::prelude::Entity;
        let body = Entity::from_raw_u32(1).unwrap();
        let other = Entity::from_raw_u32(2).unwrap();

        // First sight of a member cannot be a teleport.
        let mut seen = Vec::new();
        assert!(placed_cast_members(
            &mut seen,
            &[(body, ae::Vec2::new(100.0, 0.0), ae::Vec2::ZERO)]
        )
        .is_empty());

        // Ordinary travel, at a speed a launch really reaches.
        assert!(placed_cast_members(
            &mut seen,
            &[(body, ae::Vec2::new(125.0, 0.0), ae::Vec2::new(1500.0, 0.0))]
        )
        .is_empty());

        // THE RESPAWN: `reset_body_clusters` zeroes velocity and puts the body
        // over the platform, so the step is enormous and nothing was moving.
        assert_eq!(
            placed_cast_members(
                &mut seen,
                &[(body, ae::Vec2::new(900.0, -400.0), ae::Vec2::ZERO)]
            ),
            vec![body],
            "and it names WHICH body, so the caller can sit it out of the box"
        );

        // A second member joining is not a teleport — it has no history, and a
        // cast that GREW is the case the population rule already handles by
        // adopting the outward edge immediately.
        assert!(placed_cast_members(
            &mut seen,
            &[
                (body, ae::Vec2::new(900.0, -400.0), ae::Vec2::ZERO),
                (other, ae::Vec2::new(-900.0, -400.0), ae::Vec2::ZERO),
            ]
        )
        .is_empty());
    }

    /// The cap has to be small enough that a collapse lands as ordinary motion.
    ///
    /// It used to owe a second, contradictory thing — clearing the speed a body
    /// travels — because an ungated cap governed ordinary play too. Gating it on
    /// a population drop removed that constraint, which is what made a value
    /// this low possible: what it now trades is settle TIME against how much of
    /// the collapse lands on one frame, and nothing else.
    #[test]
    fn a_collapse_lands_as_ordinary_motion() {
        let dt = 1.0 / 60.0;
        // The elimination that started this: 241 units of collapse.
        const OBSERVED_COLLAPSE: f32 = 241.4;
        // The largest step the camera takes on an ordinary frame of a real
        // match, measured by `the_framing_centre_absorbs_an_elimination…`.
        const ORDINARY_CENTRE_STEP: f32 = 20.0;

        let edge_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S * dt;
        // One edge collapsing moves the box CENTRE by half as much.
        let centre_step = edge_step / 2.0;
        assert!(
            centre_step < ORDINARY_CENTRE_STEP / 2.0,
            "a collapse contributes {centre_step} to the centre, which is not \
             comfortably inside an ordinary frame's {ORDINARY_CENTRE_STEP}"
        );

        // And it still settles promptly rather than crawling for seconds.
        let settle_seconds = OBSERVED_COLLAPSE / CAST_FRAMING_CLOSE_MAX_UNITS_PER_S;
        assert!(
            settle_seconds < CAST_FRAMING_SETTLE_SECONDS * 1.5,
            "a {OBSERVED_COLLAPSE}-unit collapse takes {settle_seconds}s, longer \
             than the window that arms the cap"
        );
    }

    /// With no zoom-out rate the view opens at once, however far: a body
    /// leaving across the whole room is never left behind by the frame.
    #[test]
    fn an_unrated_view_opens_at_once() {
        let max_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S / 60.0;
        let opened = ease_cast_frame(frame(0.0, 200.0), frame(0.0, 5_000.0), ease(0.5, 1.0, 0.5, max_step));
        assert_eq!(opened.size.x, 5_000.0);
    }

    /// The close never overshoots the size it is chasing, however small the gap.
    #[test]
    fn closing_settles_exactly_on_the_target() {
        let alpha = (1.0 - (-10.0_f32 / 60.0).exp()).clamp(0.0, 1.0);
        let max_step = CAST_FRAMING_CLOSE_MAX_UNITS_PER_S / 60.0;
        let settled = ease_cast_frame(frame(0.0, 200.0), frame(0.0, 199.8), ease(alpha, 1.0, alpha, max_step));
        assert!((199.8..=200.0).contains(&settled.size.x), "closing overshot its target: {:?}", settled.size);
    }
}

#[cfg(test)]
mod soft_framing_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    /// ⛔⛔ ONE PLACE DECIDES THE DEFAULT FRAMING.
    ///
    /// `CameraSnapshot2d::default()` used to hardcode `800x450` — correct while
    /// `Combat` was the shipped default, and silently wrong the moment the
    /// default moved to `Duel` (568x320) for Smash-like readability. Nothing
    /// reads a default snapshot in production today, so the disagreement would
    /// have waited here until something did.
    ///
    /// ⇒ This test fails if the two ever diverge again, which is the only thing
    /// that makes "derived" true rather than merely currently-equal.
    #[test]
    fn the_default_snapshot_frames_itself_from_the_shipped_preset() {
        let (w, h) = ambition_persistence::settings::video::CameraZoomPreset::default().base_view();
        let snapshot = CameraSnapshot2d::default();

        assert_eq!(snapshot.base_view, ae::Vec2::new(w, h));
        assert_eq!(snapshot.requested_view, ae::Vec2::new(w, h));
        assert_eq!(snapshot.visible_view, ae::Vec2::new(w, h));
    }

    const VIEW: ae::Vec2 = ae::Vec2::new(800.0, 450.0);
    const BODY: ae::Vec2 = ae::Vec2::new(24.0, 40.0);

    fn world() -> ae::World {
        ae::World::new(
            "framing",
            ae::Vec2::new(40_000.0, 40_000.0),
            ae::Vec2::ZERO,
            Vec::new(),
        )
    }

    /// A generous centered region with no padding and no look-ahead, so the
    /// admissible interval is easy to state by hand.
    fn framing(region: NormalizedScreenRegion) -> CameraScreenFraming {
        CameraScreenFraming {
            active: true,
            subject_safe_region: region,
            subject_padding_px: ae::Vec2::ZERO,
            look_ahead_seconds: 0.0,
        }
    }

    fn zone(cinematic_lock: bool) -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: "lock".into(),
            name: "lock".into(),
            aabb: ae::Aabb::new(ae::Vec2::splat(20_000.0), ae::Vec2::splat(10_000.0)),
            priority: 0,
            zoom: Some(1.0),
            target_offset: ae::Vec2::ZERO,
            easing_hz: None,
            cinematic_lock,
            clamp_mode: CameraClampMode::None,
            scroll_policy: CameraScrollPolicy::Free,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn resolve(
        world: &ae::World,
        zones: &[CameraZoneSpec],
        pos: ae::Vec2,
        vel: ae::Vec2,
        screen_framing: Option<CameraScreenFraming>,
        ease: &mut CameraEaseState,
    ) -> CameraSnapshot2d {
        resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                policy: None, cutscene: None,
                world,
                camera_zones: zones,
                focus: CameraFocus2d {
                    center_world: pos,
                    tick_center_world: pos,
                    grounded: false,
                    size: BODY,
                    base_size: BODY,
                    facing: if vel.x < 0.0 { -1.0 } else { 1.0 },
                    velocity_world: vel,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: VIEW,
                viewport_px: VIEW,
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: false,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing,
                reference_frame: Default::default(),
                subject_down: None,
            },
            Some(ease),
        )
    }

    /// Seed the ease state so `target_initialized` is true and the camera has a
    /// definite "where it is now" for the deadzone to hold.
    fn seeded(at: ae::Vec2) -> CameraEaseState {
        CameraEaseState {
            target_initialized: true,
            live_target_world: at,
            ..Default::default()
        }
    }

    /// The deadzone: while the subject stays inside the region the camera
    /// target does not move at all. This is the whole point — a camera that
    /// still crept toward center would not be "soft", just slow.
    #[test]
    fn the_camera_holds_still_while_the_subject_stays_inside_the_region() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let mut ease = seeded(start);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);

        // Half the region is 200px wide in world units here, so ±100 is well
        // inside it.
        for dx in [0.0, 40.0, -60.0, 90.0] {
            let snap = resolve(
                &w,
                &[],
                start + ae::Vec2::new(dx, 0.0),
                ae::Vec2::ZERO,
                Some(framing(region)),
                &mut ease,
            );
            assert!(
                (snap.target_world - start).length() < 0.001,
                "camera drifted to {:?} for dx={dx}",
                snap.target_world,
            );
        }
    }

    /// Crossing an edge moves the camera by exactly the correction needed to
    /// put the protected bounds back on that edge — no more.
    #[test]
    fn crossing_an_edge_applies_only_the_needed_correction() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);
        let mut ease = seeded(start);

        // Region right edge sits at 0.75 of an 800-wide view => 200 world units
        // right of centre. The body half-width is 12, so the camera must start
        // moving once the subject centre passes +188.
        let overshoot = 60.0;
        let subject = start + ae::Vec2::new(200.0 - BODY.x * 0.5 + overshoot, 0.0);

        // The deadzone sets the TARGET; the existing 8 Hz ease carries the
        // camera there, so settle before measuring the correction.
        let mut snap = resolve(
            &w,
            &[],
            subject,
            ae::Vec2::ZERO,
            Some(framing(region)),
            &mut ease,
        );
        for _ in 0..400 {
            snap = resolve(
                &w,
                &[],
                subject,
                ae::Vec2::ZERO,
                Some(framing(region)),
                &mut ease,
            );
        }

        assert!(
            (snap.target_world.x - (start.x + overshoot)).abs() < 0.5,
            "expected a {overshoot} correction, camera settled at {:?}",
            snap.target_world,
        );
        assert!(
            (snap.target_world.y - start.y).abs() < 0.5,
            "an x-axis crossing must not move y",
        );
    }

    /// Look-ahead extends the protected bounds along the velocity, so a fast
    /// runner pushes the camera earlier than a stationary one at the same spot.
    #[test]
    fn look_ahead_pushes_the_camera_earlier_when_moving_fast() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);
        let subject = start + ae::Vec2::new(100.0, 0.0);

        let settle = |velocity, screen_framing, ease: &mut CameraEaseState| {
            let mut snap = resolve(&w, &[], subject, velocity, Some(screen_framing), ease);
            for _ in 0..400 {
                snap = resolve(&w, &[], subject, velocity, Some(screen_framing), ease);
            }
            snap
        };

        let mut still_ease = seeded(start);
        let still = settle(ae::Vec2::ZERO, framing(region), &mut still_ease);

        let mut fast_ease = seeded(start);
        let fast = settle(
            ae::Vec2::new(1200.0, 0.0),
            CameraScreenFraming {
                look_ahead_seconds: 0.25,
                ..framing(region)
            },
            &mut fast_ease,
        );

        assert!(
            (still.target_world.x - start.x).abs() < 0.5,
            "a standing subject at +100 is still inside the region",
        );
        assert!(
            fast.target_world.x > still.target_world.x + 50.0,
            "look-ahead should lead the runner: {} vs {}",
            fast.target_world.x,
            still.target_world.x,
        );
    }

    /// A cinematic camera zone has taken authorship of the composition; a
    /// deadzone must not fight it.
    #[test]
    fn a_cinematic_lock_bypasses_soft_framing() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let region = NormalizedScreenRegion::centered_inset(0.25, 0.25);
        let zones = [zone(true)];
        let mut ease = seeded(start);

        let snap = resolve(
            &w,
            &zones,
            start + ae::Vec2::new(3000.0, 0.0),
            ae::Vec2::ZERO,
            Some(framing(region)),
            &mut ease,
        );
        // The locked zone's centre wins outright.
        assert!(
            (snap.target_world - zones[0].aabb.center()).length() < 1.0,
            "cinematic lock lost to the deadzone: {:?}",
            snap.target_world,
        );
    }

    /// Protected bounds wider than the region on an axis cannot be satisfied;
    /// centering them beats snapping to an arbitrary edge.
    #[test]
    fn bounds_larger_than_the_region_center_instead_of_snapping() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);
        let subject = start + ae::Vec2::new(500.0, 0.0);
        // A one-percent-wide region no body can fit inside.
        let region = NormalizedScreenRegion::centered_inset(0.495, 0.495);
        let mut ease = seeded(start);

        let mut snap = resolve(
            &w,
            &[],
            subject,
            ae::Vec2::ZERO,
            Some(framing(region)),
            &mut ease,
        );
        for _ in 0..400 {
            snap = resolve(
                &w,
                &[],
                subject,
                ae::Vec2::ZERO,
                Some(framing(region)),
                &mut ease,
            );
        }
        assert!(
            (snap.target_world.x - subject.x).abs() < 1.0,
            "an unsatisfiable axis should centre on the subject, got {:?}",
            snap.target_world,
        );
    }

    /// Oracle 9's sim-side half: an inactive framing fact resolves BIT-IDENTICALLY
    /// to passing nothing, so a game that declares no profile — and every
    /// headless run and capture — is untouched by this feature existing.
    #[test]
    fn inactive_framing_is_identical_to_no_framing() {
        let w = world();
        let start = ae::Vec2::new(20_000.0, 20_000.0);

        for offset in [0.0, 250.0, -900.0] {
            let subject = start + ae::Vec2::new(offset, 30.0);
            let velocity = ae::Vec2::new(offset, 0.0);

            let mut none_ease = seeded(start);
            let none = resolve(&w, &[], subject, velocity, None, &mut none_ease);

            let mut off_ease = seeded(start);
            let off = resolve(
                &w,
                &[],
                subject,
                velocity,
                Some(CameraScreenFraming::default()),
                &mut off_ease,
            );

            assert_eq!(none, off, "inactive framing changed the snapshot");
            assert_eq!(none_ease.live_target_world, off_ease.live_target_world);
        }
    }
}

#[cfg(test)]
mod reference_frame_tests {
    use super::*;

    const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;

    /// A view that never states a policy must present exactly as it did before
    /// the policy existed, whatever its subject is doing.
    #[test]
    fn world_fixed_never_rolls() {
        for down in [
            ae::Vec2::new(0.0, 1.0),
            ae::Vec2::new(1.0, 0.0),
            ae::Vec2::new(0.0, -1.0),
            ae::Vec2::new(-0.7, 0.7),
        ] {
            assert_eq!(
                observer_roll_radians(CameraReferenceFrame::default(), Some(down)),
                0.0,
                "the default policy rolled for a subject down of {down:?}"
            );
        }
    }

    /// A subject-relative view puts the subject's feet at the bottom.
    ///
    /// Ordinary gravity must be the identity or every existing room would tilt the moment the mode
    /// is selected.
    #[test]
    fn subject_frame_orients_on_the_subjects_down_axis() {
        let roll = |x: f32, y: f32| {
            observer_roll_radians(
                CameraReferenceFrame::SubjectFrame,
                Some(ae::Vec2::new(x, y)),
            )
        };
        assert_eq!(roll(0.0, 1.0), 0.0, "ordinary gravity must not tilt a view");
        assert!(
            (roll(0.0, -1.0).abs() - std::f32::consts::PI).abs() < 1e-5,
            "inverted gravity turns the view over, got {}",
            roll(0.0, -1.0)
        );
        assert!(
            (roll(1.0, 0.0) - HALF_PI).abs() < 1e-5,
            "gravity toward +x rolls one quarter turn, got {}",
            roll(1.0, 0.0)
        );
        assert!(
            (roll(-1.0, 0.0) + HALF_PI).abs() < 1e-5,
            "gravity toward -x rolls the OTHER quarter turn, got {}",
            roll(-1.0, 0.0)
        );
        // Not only the cardinals: the frame model permits any orientation, and a
        // policy that quantised to four would be a different feature.
        assert!(
            (roll(1.0, 1.0) - HALF_PI / 2.0).abs() < 1e-5,
            "a diagonal frame rolls by its own angle, got {}",
            roll(1.0, 1.0)
        );
        // Magnitude is irrelevant — this is a direction.
        assert!((roll(0.0, 42.0)).abs() < 1e-6);
        assert!((roll(9.0, 0.0) - HALF_PI).abs() < 1e-5);
    }

    /// No subject is not an error. A view framing a cast, or nothing, reads
    /// as world-fixed rather than as a missing value to unwrap.
    #[test]
    fn a_subject_frame_view_without_a_subject_stays_upright() {
        assert_eq!(
            observer_roll_radians(CameraReferenceFrame::SubjectFrame, None),
            0.0
        );
        assert_eq!(
            observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(ae::Vec2::ZERO)),
            0.0,
            "a degenerate down axis must not produce a NaN roll"
        );
    }

    ///  this is the behaviour that shipped, and it must be preserved to the
    /// bit: the renderer overwrote `rotation_radians` with the portal roll, and
    /// under `WorldFixed` the composed rule has to agree exactly — the base is
    /// identically zero, so the composition is the identity on the chart roll.
    #[test]
    fn a_world_fixed_view_presents_exactly_the_chart_rotation() {
        for chart in [0.0, HALF_PI, -HALF_PI, std::f32::consts::PI, 0.37] {
            assert_eq!(
                presented_roll_radians(
                    CameraReferenceFrame::WorldFixed,
                    Some(ae::Vec2::new(0.0, 1.0)),
                    Some(CameraChartTransit {
                        chart_roll_radians: chart,
                        observer_roll_at_entry: 0.0,
                    }),
                ),
                chart,
                "a world-fixed view must present the portal's roll unchanged"
            );
        }
        // And gives it back when the crossing ends.
        assert_eq!(
            presented_roll_radians(
                CameraReferenceFrame::WorldFixed,
                Some(ae::Vec2::new(0.0, 1.0)),
                None
            ),
            0.0
        );
    }

    /// A subject-frame view adds the chart rotation when the portal did not
    /// move its frame.
    ///
    /// Body somersaults, gravity is the same on both sides: the base roll never
    /// changes, so the crossing needs the map's rotation on top of it to keep
    /// the image continuous, and returns to base afterwards.
    #[test]
    fn a_crossing_that_leaves_the_frame_alone_adds_its_rotation() {
        let inverted = ae::Vec2::new(0.0, -1.0);
        let base = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(inverted));
        let presented = presented_roll_radians(
            CameraReferenceFrame::SubjectFrame,
            Some(inverted),
            Some(CameraChartTransit {
                chart_roll_radians: HALF_PI,
                // The frame did not move, so the roll adopted at entry is still
                // the live base.
                observer_roll_at_entry: base,
            }),
        );
        assert!(
            (presented - (base + HALF_PI)).abs() < 1e-5,
            "expected {} + {HALF_PI}, got {presented}",
            base
        );
    }

    ///  A CROSSING THAT ROTATES THE BODY'S OWN FRAME MUST NOT COUNT TWICE.
    ///
    /// This is the case the naive rule gets wrong, and it is the reason the
    /// composition is not an addition of two independently-derived angles. A
    /// floor→wall portal rotates the map by a quarter turn AND leaves the body
    /// standing on what is now its floor — so a subject-frame view's base roll
    /// has already moved by that same quarter turn the instant the body crossed.
    /// Adding the chart rotation to the LIVE base would spin the world a full
    /// half turn through the seam and then spin it back.
    ///
    /// The rule composes against the roll adopted at ENTRY, so the presented
    /// roll during the crossing is exactly the destination's base roll: the view
    /// arrives where it was always going to arrive, with no overshoot.
    #[test]
    fn a_crossing_that_rotates_the_frame_does_not_double_count() {
        let before = ae::Vec2::new(0.0, 1.0);
        let after = ae::Vec2::new(1.0, 0.0);
        let base_before = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(before));
        let base_after = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(after));
        // The portal's map rotation IS the frame change here.
        let chart = base_after - base_before;
        let presented = presented_roll_radians(
            CameraReferenceFrame::SubjectFrame,
            // The body has crossed: its live down is already the destination's.
            Some(after),
            Some(CameraChartTransit {
                chart_roll_radians: chart,
                observer_roll_at_entry: base_before,
            }),
        );
        assert!(
            (presented - base_after).abs() < 1e-5,
            "a frame-rotating crossing must present the destination's own roll \
             ({base_after}), not it plus the map again; got {presented}"
        );
        // The poison: the rule this replaces.
        let naive = base_after + chart;
        assert!(
            (naive - presented).abs() > 1e-3,
            "this test proves nothing unless the naive rule actually differs"
        );
    }

    /// An upright view's clamp footprint is its viewport, exactly.
    ///
    /// The rotation-aware clamp must be the identity for every view that is not
    /// rolled, which is every view outside a transit. If this drifts, every room
    /// in the game re-frames.
    #[test]
    fn an_upright_view_clamps_by_its_own_extents() {
        for (w, h) in [(400.0, 225.0), (225.0, 400.0), (1.0, 1.0), (960.0, 540.0)] {
            assert_eq!(rolled_view_half_extents(w, h, 0.0), (w, h));
        }
    }

    /// `portal_transit_roll` returns ±π/2 for a floor↔wall pair, so this is not
    /// a future mode's problem: it is what a portal does today. A 400×225 view
    /// rolled a quarter turn is 225 wide and 400 tall in the world, and clamping
    /// it as 400×225 lets it show past the room's floor and ceiling.
    #[test]
    fn a_quarter_turn_swaps_the_footprint() {
        let (w, h) = (400.0f32, 225.0f32);
        for quarter in [HALF_PI, -HALF_PI] {
            let (rw, rh) = rolled_view_half_extents(w, h, quarter);
            assert!(
                (rw - h).abs() < 1e-3 && (rh - w).abs() < 1e-3,
                "a quarter turn must swap the footprint, got ({rw}, {rh})"
            );
        }
        // Half a turn is upright again.
        let (rw, rh) = rolled_view_half_extents(w, h, std::f32::consts::PI);
        assert!((rw - w).abs() < 1e-3 && (rh - h).abs() < 1e-3);
    }

    /// A diagonal roll grows BOTH extents, and rolling either way is the same
    /// footprint.
    ///
    /// The second half is the sign claim in the helper's own docs: the roll is a
    /// render-space angle and the clamp is world-space, a y flip apart, and this
    /// is why that does not matter here.
    #[test]
    fn a_diagonal_roll_grows_both_extents_symmetrically() {
        let (w, h) = (400.0f32, 225.0f32);
        let eighth = HALF_PI / 2.0;
        let (rw, rh) = rolled_view_half_extents(w, h, eighth);
        let expected = (w + h) / 2.0f32.sqrt();
        assert!((rw - expected).abs() < 1e-2, "got {rw}, want {expected}");
        assert!((rh - expected).abs() < 1e-2, "got {rh}, want {expected}");
        assert!(rw > w && rh > h, "a rolled view cannot occupy less");
        assert_eq!(
            rolled_view_half_extents(w, h, eighth),
            rolled_view_half_extents(w, h, -eighth),
            "the footprint must not depend on which way the view rolled"
        );
    }
}

#[cfg(test)]
mod observer_roll_continuity_tests {
    use super::*;
    use ambition_camera_presentation::{ease_roll_radians, CameraEaseState, OBSERVER_ROLL_EASE_RAD_PER_S};

    fn world() -> ae::World {
        ae::World::new(
            "roll",
            ae::Vec2::new(4000.0, 2000.0),
            ae::Vec2::ZERO,
            Vec::new(),
        )
    }

    /// One resolve at `down`, through the real snapshot path.
    fn resolve(
        w: &ae::World,
        ease: &mut CameraEaseState,
        down: ae::Vec2,
        transit: Option<CameraChartTransit>,
    ) -> f32 {
        let snap = resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                policy: None,
                cutscene: None,
                world: w,
                camera_zones: &[],
                focus: CameraFocus2d {
                    center_world: ae::Vec2::new(2000.0, 1000.0),
                    tick_center_world: ae::Vec2::new(2000.0, 1000.0),
                    grounded: false,
                    size: ae::Vec2::new(24.0, 40.0),
                    base_size: ae::Vec2::new(24.0, 40.0),
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look: 0.0,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(800.0, 450.0),
                viewport_px: ae::Vec2::new(1600.0, 900.0),
                aspect_policy: Default::default(),
                framing: Default::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: false,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Eased,
                extra_clamp_center_world: None,
                chart_transit: transit,
                must_frame_world: None,
                view_box: None,
                ease_tuning: Default::default(),
                screen_framing: None,
                reference_frame: CameraReferenceFrame::SubjectFrame,
                subject_down: Some(down),
            },
            Some(ease),
        );
        snap.rotation_radians
    }

    const DOWN: ae::Vec2 = ae::Vec2::new(0.0, 1.0);
    const UP: ae::Vec2 = ae::Vec2::new(0.0, -1.0);

    /// A GRAVITY FLIP MUST NOT CUT.
    ///
    /// `presented_roll_radians` has no history, so before this the world rotated a half turn in
    /// ONE frame the instant the subject's down axis flipped — which is also what possessing a
    /// body on a different surface did.
    #[test]
    fn a_gravity_flip_turns_the_world_instead_of_cutting_it() {
        let w = world();
        let mut ease = CameraEaseState::default();

        // The view opens ADOPTED, not spun up from zero.
        let settled = resolve(&w, &mut ease, DOWN, None);
        assert_eq!(
            settled,
            observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(DOWN)),
            "a view must open already oriented"
        );

        // Flip. One frame may only move by one frame's worth.
        let after_one = resolve(&w, &mut ease, UP, None);
        let per_frame = OBSERVER_ROLL_EASE_RAD_PER_S / 60.0;
        assert!(
            (after_one - settled).abs() <= per_frame + 1.0e-4,
            "the world turned {:.3} rad in a single frame — that is the snap this \
             exists to remove (budget {per_frame:.3})",
            (after_one - settled).abs(),
        );

        //  the non-vacuity half: it must actually ARRIVE.
        let target = observer_roll_radians(CameraReferenceFrame::SubjectFrame, Some(UP));
        let mut last = after_one;
        for _ in 0..120 {
            last = resolve(&w, &mut ease, UP, None);
        }
        assert!(
            (last - target).abs() < 1.0e-3,
            "the roll never reached its target: {last} vs {target}"
        );
    }

    /// THE SEAM IS EXEMPT, and that is not an oversight.
    ///
    /// A portal transit's discontinuity is the point — the view presents the
    /// chart's rotation immediately so both sides line up across the seam — so it
    /// must ADOPT rather than ease. Smoothing through it reintroduces exactly the
    /// overshoot C4's composition rule was derived to avoid.
    #[test]
    fn a_chart_transit_is_adopted_whole_rather_than_eased_through() {
        let w = world();
        let mut ease = CameraEaseState::default();
        resolve(&w, &mut ease, DOWN, None);

        let transit = CameraChartTransit {
            observer_roll_at_entry: observer_roll_radians(
                CameraReferenceFrame::SubjectFrame,
                Some(DOWN),
            ),
            chart_roll_radians: std::f32::consts::FRAC_PI_2,
        };
        let presented = resolve(&w, &mut ease, DOWN, Some(transit));
        assert_eq!(
            presented,
            transit.observer_roll_at_entry + transit.chart_roll_radians,
            "the seam must be presented whole, on the frame it is asked for"
        );
        assert_eq!(
            ease.live_observer_roll,
            Some(presented),
            "and the adopted roll must be REMEMBERED, or leaving the transit \
             snaps back to where the view was before the seam"
        );
    }

    /// ±π are the same orientation, so a roll must never take the long way
    /// round to reach an angle it is already at.
    #[test]
    fn easing_takes_the_shortest_way_around_the_circle() {
        use std::f32::consts::PI;
        let dt = 1.0 / 60.0;
        let step = OBSERVER_ROLL_EASE_RAD_PER_S * dt;

        // Just below +π easing to just above -π: 0.02 radians of turn, not a
        // full rotation backwards.
        //
        // Assert angular distance rather than numeric ordering across the ±π wrap.
        let current = PI - 0.01;
        let target = -PI + 0.01;
        let next = ease_roll_radians(current, target, dt);
        let travelled = {
            let mut d = (next - current) % (2.0 * PI);
            if d > PI {
                d -= 2.0 * PI;
            } else if d < -PI {
                d += 2.0 * PI;
            }
            d
        };
        assert!(
            travelled > 0.0,
            "wrapped the wrong way: {current} -> {next} (target {target})"
        );
        assert!(
            travelled.abs() <= step + 1.0e-5,
            "turned {travelled} rad, more than one frame's budget {step}"
        );

        // A change smaller than one frame's step lands exactly, without
        // oscillating past it.
        assert_eq!(ease_roll_radians(0.0, 0.001, dt), 0.001);
    }
}

#[cfg(test)]
mod rolled_safe_area_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::gameplay_presentation::NormalizedScreenRegion;

    /// A region that pins the subject into the TOP band of the SCREEN, so the
    /// camera must move screen-DOWNWARD relative to it. Asymmetric on purpose: a
    /// centred region cannot tell +90° from -90°.
    fn top_band() -> CameraScreenFraming {
        CameraScreenFraming {
            active: true,
            subject_safe_region: NormalizedScreenRegion {
                min: ae::Vec2::new(0.0, 0.0),
                max: ae::Vec2::new(1.0, 0.25),
            },
            subject_padding_px: ae::Vec2::ZERO,
            look_ahead_seconds: 0.0,
        }
    }

    fn framed(roll: f32) -> ae::Vec2 {
        let focus = CameraFocus2d {
            center_world: ae::Vec2::ZERO,
            tick_center_world: ae::Vec2::ZERO,
            grounded: false,
            size: ae::Vec2::new(20.0, 20.0),
            base_size: ae::Vec2::new(20.0, 20.0),
            facing: 1.0,
            velocity_world: ae::Vec2::ZERO,
            look: 0.0,
            scale: 1.0,
        };
        apply_soft_subject_framing(
            ae::Vec2::ZERO,
            ae::Vec2::ZERO,
            focus,
            ae::Vec2::new(800.0, 400.0),
            1.0,
            top_band(),
            roll,
        )
    }

    /// "THE LOWER THIRD" MEANS THE SCREEN'S, NOT THE WORLD'S.
    ///
    /// The safe region is a normalized SCREEN rectangle and was applied in world
    /// axes. Upright the two frames coincide and nothing could tell; rolled — a
    /// gravity flip in `SubjectFrame`, a portal seam — the deadzone protected the
    /// wrong screen edge, and a quarter turn swapped which axis it constrained.
    ///
    ///  the two quarter turns must DISAGREE, which is what makes this a
    /// sign test rather than a "rotation happens somewhere" test. Conjugating a
    /// rotation by the world's y-down/render's y-up reflection negates its angle,
    /// so getting that wrong lands the camera on the opposite side and every
    /// symmetric assertion still passes.
    #[test]
    fn the_safe_region_follows_the_screen_when_the_view_rolls() {
        use std::f32::consts::FRAC_PI_2;

        // Upright: screen-down is world +y, so the camera sits BELOW the subject
        // to push it up the screen.
        let upright = framed(0.0);
        assert!(
            upright.x.abs() < 1.0e-3 && upright.y > 1.0,
            "upright framing should push the camera along world +y, got {upright:?}"
        );
        let distance = upright.y;

        // A quarter turn one way sends the same screen-down along world +x...
        let cw = framed(FRAC_PI_2);
        assert!(
            (cw.x - distance).abs() < 1.0e-2 && cw.y.abs() < 1.0e-2,
            "at +90° the same screen constraint should act along world +x by \
             {distance}, got {cw:?}"
        );

        // ...and the other way along world -x. If these two agreed, the rotation
        // would be signless and the fix would be half-done.
        let ccw = framed(-FRAC_PI_2);
        assert!(
            (ccw.x + distance).abs() < 1.0e-2 && ccw.y.abs() < 1.0e-2,
            "at -90° it should act along world -x by {distance}, got {ccw:?}"
        );
    }

    ///  zero roll is byte-identical to the behaviour that shipped, which is
    /// what makes this safe for every upright view in the game — and what the 68
    /// existing resolve tests are implicitly asserting.
    #[test]
    fn an_upright_view_is_unchanged_by_the_rotation_path() {
        let focus = CameraFocus2d {
            center_world: ae::Vec2::new(100.0, 50.0),
            tick_center_world: ae::Vec2::new(100.0, 50.0),
            grounded: false,
            size: ae::Vec2::new(24.0, 40.0),
            base_size: ae::Vec2::new(24.0, 40.0),
            facing: 1.0,
            velocity_world: ae::Vec2::new(120.0, -30.0),
            look: 0.0,
            scale: 1.0,
        };
        let framing = CameraScreenFraming {
            active: true,
            subject_safe_region: NormalizedScreenRegion {
                min: ae::Vec2::new(0.3, 0.55),
                max: ae::Vec2::new(0.7, 0.9),
            },
            subject_padding_px: ae::Vec2::new(8.0, 12.0),
            look_ahead_seconds: 0.4,
        };
        let desired = ae::Vec2::new(140.0, 20.0);
        let previous = ae::Vec2::new(90.0, 44.0);
        let visible = ae::Vec2::new(640.0, 360.0);

        let rolled_path =
            apply_soft_subject_framing(desired, previous, focus, visible, 1.5, framing, 0.0);

        // The pre-rotation arithmetic, inline, as the shipped version computed it.
        let anchor = focus.stable_center();
        let bias = desired - anchor;
        let half = focus.size.max(focus.base_size) * 0.5 + framing.subject_padding_px.abs() * 1.5;
        let lead = focus.velocity_world * framing.look_ahead_seconds;
        let swept_min = anchor.min(anchor + lead) - half;
        let swept_max = anchor.max(anchor + lead) + half;
        let region = framing.subject_safe_region;
        let low = swept_max + bias - visible * (region.max - ae::Vec2::splat(0.5));
        let high = swept_min + bias - visible * (region.min - ae::Vec2::splat(0.5));
        let expected = ae::Vec2::new(
            previous.x.clamp(low.x, high.x),
            previous.y.clamp(low.y, high.y),
        );

        assert!(
            (rolled_path - expected).length() < 1.0e-3,
            "zero roll changed an upright framing: {rolled_path:?} vs {expected:?}"
        );
    }
}

#[cfg(test)]
mod default_framing_calibration_tests {
    /// ⭐ THE CROSS-DOMAIN CALIBRATION GUARD, IN THE ONE PLACE THAT CAN READ BOTH
    /// AUTHORITIES.
    ///
    /// The default framing is derived, not chosen by eye: Jon asked for a more
    /// zoomed-in default and named `pointed_polygon` as the reference. That
    /// character is `body_kind: Standard`, so what a player sees is
    /// `Standard::default_standing_height() / CameraZoomPreset::default().base_view().1`
    /// and the target is Smash-like readability at roughly 14–16% of screen
    /// height.
    ///
    /// ⛔⛔ IT LIVES HERE BECAUSE THE TEST THAT CLAIMED THIS LIVED SOMEWHERE THAT
    /// CANNOT SEE IT. `ambition_persistence` does not depend on
    /// `ambition_characters`, so its version wrote `const
    /// STANDARD_STANDING_HEIGHT: f32 = 48.0` and asserted against its own copy —
    /// while its doc said *"if `Standard`'s standing height changes, this test is
    /// the thing that notices"*. Changing the real authority to 50.0 left it
    /// green. A guard that duplicates the value it is guarding cannot fail for
    /// the reason it exists.
    ///
    /// `ambition_sim_view` depends on both crates and already derives the
    /// snapshot's default view from the preset, so both halves are real reads
    /// here and either one moving reddens this.
    #[test]
    fn the_default_framing_puts_a_standard_humanoid_at_fifteen_percent_of_screen_height() {
        let standing = ambition_characters::actor::character_catalog::CharacterBodyKind::Standard
            .default_standing_height()
            .expect("a Standard body authors a standing height");
        let (_, view_h) =
            ambition_persistence::settings::video::CameraZoomPreset::default().base_view();
        let ratio = standing / view_h;

        assert!(
            (ratio - 0.15).abs() < 0.005,
            "the default framing must put a standard humanoid at ~15% of screen \
             height (Smash-like readability); got {:.1}% from a {standing}-unit \
             body in a {view_h}-unit view",
            ratio * 100.0,
        );
    }

    /// NON-VACUITY: the arithmetic above discriminates. A wider preset that
    /// happens to exist puts the same body materially below the target, so the
    /// assertion is not satisfied by any pair of numbers the workspace contains.
    #[test]
    fn a_wider_preset_would_not_satisfy_the_readability_target() {
        let standing = ambition_characters::actor::character_catalog::CharacterBodyKind::Standard
            .default_standing_height()
            .expect("a Standard body authors a standing height");
        let (_, wide_h) =
            ambition_persistence::settings::video::CameraZoomPreset::Combat.base_view();
        let ratio = standing / wide_h;

        assert!(
            ratio < 0.145,
            "the `Combat` preset must sit outside the target band, or the check \
             above passes for any preset; got {:.1}%",
            ratio * 100.0,
        );
    }
}

/// ⛔⛔ THE `Option` MUST HOLD ACROSS THE VIEW'S WHOLE LIFETIME, not only until
/// the first successful resolve.
///
/// `ResolvedCameraSnapshot` was widened to `Option` so a reader can tell "no
/// frame has been resolved" from "a frame was resolved at the world origin".
/// That promise is kept at spawn by `Default`, and it was broken the moment the
/// resolve ran once: the arm that gives up (no home avatar, no controlled
/// subject, an unframeable cast) returned WITHOUT touching the views, so each
/// one kept the frame from the tick before the subject went away. A reader
/// cannot tell that from a frame resolved this tick, so the defect the `Option`
/// removed from before initialisation reappeared after it — and local views
/// outlive sessions, so the stale frame can bridge a whole lifecycle gap.
///
/// The sequence: cast A → `Some`, cast gone → `None`, a new subject →
/// `Some(B)` ADOPTED rather than eased from A.
#[cfg(test)]
mod resolved_snapshot_lifetime_tests {
    use super::*;
    use bevy::prelude::*;

    fn app_with_a_framed_cast() -> App {
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin);
        app.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::CameraDebugView>();
        app.init_resource::<ambition_persistence::settings::UserSettings>();
        app.init_resource::<ambition_platformer2d_shared_tangle::camera_ease::CameraEaseTuning>();
        app.init_resource::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>();
        app.init_resource::<ambition_platformer2d_shared_tangle::markers::FramedCast>();
        app.add_plugins(CameraObservationPlugin);

        let world = ae::World::new(
            "lifetime",
            ae::Vec2::new(4_000.0, 4_000.0),
            ae::Vec2::ZERO,
            Vec::new(),
        );
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ae::RoomGeometry(world.clone()),
        );
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                "lifetime",
                vec![ambition_platformer2d_world::rooms::RoomSpec::new(
                    "lifetime",
                    world,
                )],
                Vec::new(),
            ),
        );
        app
    }

    /// A body the cast can frame, at `at`.
    fn cast_member(app: &mut App, at: ae::Vec2) -> Entity {
        let mut kin = ambition_platformer2d_core::BodyKinematics::default();
        kin.pos = at;
        kin.canonical_size = ae::Vec2::new(24.0, 40.0);
        app.world_mut().spawn(kin).id()
    }

    fn frame_of(app: &App) -> Option<ResolvedCameraFrame> {
        let mut views = app
            .world()
            .iter_entities()
            .filter_map(|entity| entity.get::<ResolvedCameraSnapshot>());
        let view = views.next().expect("the plugin spawns one view");
        assert!(views.next().is_none(), "one view in this fixture");
        view.frame().cloned()
    }

    /// The scene's direction of a live room directs the shared snapshot of
    /// that room only. Which scene directs which room is playback's
    /// (`publish_scene_presentation`).
    #[test]
    fn a_cutscene_directs_the_shared_snapshot_only_in_its_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{SceneCamera, ScenePresentation};
        let here =
            ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION.ordinal();
        for (directed, expected) in [(here, 1400.0), (here + 1, 1000.0)] {
            let mut app = app_with_a_framed_cast();
            let subject = cast_member(&mut app, ae::Vec2::new(1000.0, 2000.0));
            app.world_mut()
                .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
                .0 = vec![subject];
            let pan = SceneCamera { from: None, to: Some([1400.0, 2000.0]), progress: 1.0, zoom: None };
            app.insert_resource(ScenePresentation { cameras: vec![(directed, pan)], lines: Vec::new() });
            for _ in 0..3 {
                app.update();
            }
            let snapshot = frame_of(&app).unwrap().snapshot;
            assert!((snapshot.center_world.x - expected).abs() < 0.001);
            assert_eq!(snapshot.director_applied, directed == here);
            assert_eq!(snapshot.unpadded_center_world, snapshot.center_world);
        }
    }

    /// A match frames its cast whoever is seated in it. The home avatar is a
    /// member, not the subject: with a primary player at one end of the room
    /// and a CPU seat at the other, the frame holds both (human play got the
    /// single-body follow before this).
    #[test]
    fn a_declared_cast_is_framed_even_when_a_primary_player_is_seated() {
        let mut app = app_with_a_framed_cast();
        let human = cast_member(&mut app, ae::Vec2::new(1_000.0, 2_000.0));
        app.world_mut().entity_mut(human).insert((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ambition_platformer2d_shared_tangle::markers::PrimaryPlayer,
            ae::BodyBaseSize { base_size: ae::Vec2::new(24.0, 40.0) },
            ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default(),
        ));
        let cpu = cast_member(&mut app, ae::Vec2::new(2_200.0, 2_000.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
            .0 = vec![human, cpu];
        for _ in 0..3 {
            app.update();
        }
        let frame = frame_of(&app).expect("a cast resolves a frame");
        let centre = frame.snapshot.center_world;
        let half = frame.snapshot.visible_view * 0.5;
        for (who, x) in [("the human", 1_000.0), ("the cpu", 2_200.0)] {
            assert!(
                (x - centre.x).abs() <= half.x,
                "{who} at x {x} is outside a {:.0}-wide frame centred {:.0}: the avatar was followed alone",
                half.x * 2.0,
                centre.x
            );
        }
    }

    /// A HUMAN SEAT DOES NOT MOVE THE FRAME. Two, three and four fighters at
    /// the same places frame the same centre and size whether a seat is
    /// driven by the player (`ControlledSubject`) or nobody is: the controlled
    /// body is a member of the cast, and following it alone is the
    /// single-subject camera's rule.
    #[test]
    fn a_controlled_seat_frames_the_same_cast_as_a_cpu_seat() {
        let spots = [
            ae::Vec2::new(1_000.0, 2_000.0),
            ae::Vec2::new(1_600.0, 1_900.0),
            ae::Vec2::new(1_250.0, 1_700.0),
            ae::Vec2::new(1_450.0, 2_000.0),
        ];
        for fighters in 2..=4 {
            let frame = |controlled: bool| {
                let mut app = app_with_a_framed_cast();
                let cast: Vec<_> = spots[..fighters].iter().map(|at| cast_member(&mut app, *at)).collect();
                app.world_mut()
                    .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
                    .0 = cast.clone();
                if controlled {
                    app.world_mut()
                        .resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
                        .0 = Some(cast[0]);
                }
                for _ in 0..3 {
                    app.update();
                }
                frame_of(&app).expect("a cast resolves a frame").snapshot
            };
            let (cpu, human) = (frame(false), frame(true));
            assert!(
                (cpu.center_world - human.center_world).length() < 0.01,
                "{fighters} fighters: the frame centred {:?} with CPUs and {:?} with a human in seat 0",
                cpu.center_world,
                human.center_world
            );
            assert!(
                (cpu.visible_view - human.visible_view).length() < 0.01,
                "{fighters} fighters: the frame is {:?} with CPUs and {:?} with a human",
                cpu.visible_view,
                human.visible_view
            );
        }
    }

    #[test]
    fn a_companion_stays_visible_only_in_views_of_its_subject() {
        let mut app = app_with_a_framed_cast();
        let subject = cast_member(&mut app, ae::Vec2::new(2000.0, 2000.0));
        let companion = cast_member(&mut app, ae::Vec2::new(1300.0, 1600.0));
        app.world_mut().entity_mut(companion).insert(FrameAlongside::body(Some(subject), 1000.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
            .0 = Some(subject);
        app.update();
        let paired = frame_of(&app).expect("the subject has a view").snapshot;
        for entity in [subject, companion] {
            let kin = app.world().get::<ambition_platformer2d_core::BodyKinematics>(entity).unwrap();
            let extent = (kin.pos - paired.center_world).abs() + kin.size() * 0.5;
            assert!(extent.x <= paired.visible_view.x * 0.5 + 0.01);
            assert!(extent.y <= paired.visible_view.y * 0.5 + 0.01);
        }
        let other = cast_member(&mut app, ae::Vec2::new(2000.0, 2000.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>()
            .0 = Some(other);
        app.update();
        let alone = frame_of(&app).expect("the other subject has a view").snapshot;
        assert!(alone.visible_view.x < paired.visible_view.x);
        assert!(alone.visible_view.y < paired.visible_view.y);
    }

    #[test]
    fn a_distant_companion_does_not_expand_the_subjects_view() {
        let mut app = app_with_a_framed_cast();
        let subject = cast_member(&mut app, ae::Vec2::new(2000.0, 2000.0));
        let companion = cast_member(&mut app, ae::Vec2::new(300.0, 300.0));
        app.world_mut().entity_mut(companion).insert(FrameAlongside::body(Some(subject), 1000.0));
        app.world_mut().resource_mut::<ambition_platformer2d_shared_tangle::markers::ControlledSubject>().0 = Some(subject);
        app.update();
        let distant = frame_of(&app).unwrap().snapshot;
        app.world_mut().entity_mut(companion).remove::<FrameAlongside>();
        app.update();
        let alone = frame_of(&app).unwrap().snapshot;
        assert_eq!(distant.visible_view, alone.visible_view);
        assert_eq!(distant.center_world, alone.center_world);
    }

    #[test]
    fn a_view_says_none_again_when_its_cast_goes_away_and_adopts_the_next_subject() {
        let mut app = app_with_a_framed_cast();
        assert!(
            frame_of(&app).is_none(),
            "premise: a view that has resolved nothing publishes no frame"
        );

        // ── cast A, far to the left ──────────────────────────────────────────
        let a = cast_member(&mut app, ae::Vec2::new(-900.0, 0.0));
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
            .0 = vec![a];
        app.update();
        let framed_a = frame_of(&app).expect("a framed cast resolves a frame");
        assert!(
            framed_a.follow_world.x < -400.0,
            "premise: the view followed cast A to {}",
            framed_a.follow_world
        );

        // ── the cast goes away ───────────────────────────────────────────────
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
            .0
            .clear();
        app.world_mut().entity_mut(a).despawn();
        app.update();
        assert!(
            frame_of(&app).is_none(),
            "nothing is being framed, and a view that publishes `Some` here is \
             telling every reader that the frame from the tick before the cast \
             went away was resolved this tick"
        );

        // ── a home avatar appears, far to the right ──────────────────────────
        //
        // ⭐ A HOME AVATAR RATHER THAN A SECOND CAST, and that is what makes the
        // ease reset observable. The cast arm carries `must_frame_world` — the
        // declared box the view MUST cover — so a cast is adopted by the clamp
        // whatever the ease state says. The single-subject follow has no such
        // constraint: its centre is purely the eased target, so a view still
        // holding `target_initialized` from before the gap opens on the cast's
        // last position and creeps toward the avatar. Which is the whole reason
        // the ease is reset with the snapshot: a view that has published no
        // frame has nothing to interpolate FROM.
        let home = {
            let mut kin = ambition_platformer2d_core::BodyKinematics::default();
            kin.pos = ae::Vec2::new(900.0, 0.0);
            kin.canonical_size = ae::Vec2::new(24.0, 40.0);
            app.world_mut()
                .spawn((
                    kin,
                    ae::BodyBaseSize { base_size: kin.size() },
                    ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState::default(),
                    ambition_platformer2d_shared_tangle::markers::PlayerEntity,
                    ambition_platformer2d_shared_tangle::markers::PrimaryPlayer,
                ))
                .id()
        };
        let _ = home;
        app.update();
        let framed_b = frame_of(&app).expect("the home avatar resolves a frame");
        assert!(
            framed_b.follow_world.x > 400.0,
            "the avatar sits at +900 and the view is following {}",
            framed_b.follow_world
        );
        assert!(
            framed_b.snapshot.center_world.x > 400.0,
            "the first frame after the gap is ADOPTED, not interpolated from a \
             target that predates it: the camera centre resolved to {}. Nothing \
             else snaps here — the room did not change, there is no blink, and a \
             DIFFERENT subject is explicitly not a teleport — so the only thing \
             that can open the view on the avatar is the ease reset that went \
             with the `None`.",
            framed_b.snapshot.center_world
        );
    }

    /// ⭐ Q86: A FRAMED CAST ASKS FOR A COMPOSITION, NOT ONLY A FLOOR.
    ///
    /// Two fighters that stand close ask for a view smaller than the authored
    /// one, so the view zooms in. Two that stand on top of each other ask
    /// for less than the hard bound, and the bound clamps the target. The
    /// control is a wide cast: the view grows to hold it, as it did before.
    #[test]
    fn a_cast_that_closes_in_zooms_the_view_in_down_to_the_hard_bound() {
        let view_for = |gap: f32| {
            let mut app = app_with_a_framed_cast();
            let a = cast_member(&mut app, ae::Vec2::new(-gap / 2.0, 0.0));
            let b = cast_member(&mut app, ae::Vec2::new(gap / 2.0, 0.0));
            app.world_mut()
                .resource_mut::<ambition_platformer2d_shared_tangle::markers::FramedCast>()
                .0 = vec![a, b];
            app.update();
            frame_of(&app).expect("a framed cast resolves a frame").snapshot.base_view
        };
        let (w, h) = ambition_persistence::settings::UserSettings::default()
            .video
            .camera_zoom
            .base_view();
        let authored = ae::Vec2::new(w, h);

        // The cast box is the gap plus one body (24 wide) plus the margin.
        let close_gap = 0.9 * authored.x - 24.0 - CAST_FRAMING_MARGIN * 2.0;
        let close = view_for(close_gap);
        assert!(
            (close.x - 0.9 * authored.x).abs() < 0.5 && (close.y - 0.9 * authored.y).abs() < 0.5,
            "a cast that fills 0.9 of the authored width asks for 0.9 of the view: {close} \
             (authored {authored})"
        );

        let together = view_for(0.0);
        assert!(
            (together - authored * CAST_FRAMING_MIN_VIEW_SCALE).length() < 0.5,
            "a cast at one spot is clamped by the hard bound: {together}"
        );

        let wide = view_for(2.0 * authored.x);
        assert!(
            wide.x > authored.x * 2.0,
            "control: a wide cast grows the view to hold it: {wide}"
        );
    }
}

#[cfg(test)]
mod zone_blend_tests {
    use super::*;
    use ambition_camera_presentation::CameraEaseState;

    fn zone(id: &str, x0: f32, x1: f32, offset: f32, zoom: Option<f32>, clamp: CameraClampMode) -> CameraZoneSpec {
        CameraZoneSpec {
            composition: Default::default(),
            id: id.into(),
            name: id.into(),
            aabb: ae::Aabb::new(ae::Vec2::new((x0 + x1) * 0.5, 1880.0), ae::Vec2::new((x1 - x0) * 0.5, 424.0)),
            priority: 0,
            zoom,
            target_offset: ae::Vec2::new(offset, 0.0),
            easing_hz: None,
            cinematic_lock: false,
            clamp_mode: clamp,
            scroll_policy: CameraScrollPolicy::Free,
        }
    }

    /// A body flies up at full speed through a region whose zoom goes from 2
    /// to 11 with its height. With the region's `zoom_hz` the zoom keeps up;
    /// at the view's own rate it falls far behind (the control).
    #[test]
    fn a_region_with_its_own_zoom_rate_keeps_up_with_a_fast_body() {
        let world = ae::World::new("sky", ae::Vec2::new(8000.0, 8000.0), ae::Vec2::ZERO, Vec::new());
        let behind = |zoom_hz: Option<f32>| {
            let mut zones = [
                zone("space", 0.0, 8000.0, 0.0, Some(11.0), CameraClampMode::None),
                zone("road", 0.0, 8000.0, 0.0, Some(2.0), CameraClampMode::None),
            ];
            for zone in &mut zones {
                zone.aabb = ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(8000.0, 8000.0));
                zone.composition.zoom_hz = zoom_hz;
            }
            zones[1].aabb = ae::aabb_from_min_size(ae::Vec2::new(0.0, 5400.0), ae::Vec2::new(8000.0, 2600.0));
            zones[1].priority = zones[0].priority + 1;
            zones[1].composition.selection = ambition_platformer2d_world::rooms::CameraRegionSelection::BlendY;
            zones[1].composition.blend_width = 2250.0;
            let mut ease = CameraEaseState::default();
            let mut worst = 0.0f32;
            for k in 0..240 {
                let at = ae::Vec2::new(4000.0, 7900.0 - 760.0 / 60.0 * k as f32);
                let resolve = |mode, ease: Option<&mut CameraEaseState>| {
                    resolve_follow_camera_snapshot(
                        CameraSnapshotResolveInput {
                            policy: None,
                            cutscene: None,
                            world: &world,
                            camera_zones: &zones,
                            focus: CameraFocus2d { center_world: at, tick_center_world: at, grounded: false, size: ae::Vec2::new(30.0, 48.0), base_size: ae::Vec2::new(30.0, 48.0), facing: 1.0, velocity_world: ae::Vec2::new(0.0, -760.0), look: 0.0, scale: 1.0 },
                            base_view: default_base_view(),
                            viewport_px: ae::Vec2::new(1280.0, 720.0),
                            aspect_policy: CameraAspectPolicy::FixedHeight,
                            framing: CameraFramingPreset::default(),
                            overview_scale: 1.0,
                            room_zoom_scale: 1.0,
                            overview_camera: false,
                            snap_camera: false,
                            blink: None,
                            dt: 1.0 / 60.0,
                            mode,
                            extra_clamp_center_world: None,
                            chart_transit: None,
                            must_frame_world: None,
                            view_box: None,
                            screen_framing: None,
                            reference_frame: CameraReferenceFrame::default(),
                            subject_down: None,
                            ease_tuning: Default::default(),
                        },
                        ease,
                    )
                    .zoom_multiplier
                };
                let goal = resolve(CameraSnapshotResolveMode::Instant, None);
                let shown = resolve(CameraSnapshotResolveMode::Eased, Some(&mut ease));
                worst = worst.max((goal - shown).abs());
            }
            worst
        };
        let (own, control) = (behind(Some(12.0)), behind(None));
        assert!(own < 1.0, "the zoom falls {own} behind");
        assert!(control > 2.0, "control: at the view's rate it does not fall behind: {control}");
    }

    /// A body walks out of an arena (a clamped zone, at the legacy breath
    /// zoom) into a gallery (no clamp, its own zoom and a look-ahead), as out
    /// of the Inugami's throne room. The two frame it 400 units apart; the
    /// camera goes from one to the other as the body goes, and its step changes
    /// smoothly from tick to tick: no hold, no jump. (The arena's own clamp
    /// stops the camera at its edge before that, as a room's edge does.)
    #[test]
    fn walking_out_of_an_arena_the_camera_never_steps() {
        let world = ae::World::new("throne", ae::Vec2::new(9600.0, 2304.0), ae::Vec2::ZERO, Vec::new());
        let mut zones = [
            zone("throne", 0.0, 1920.0, 0.0, None, CameraClampMode::ZoneBounds),
            zone("gallery", 1920.0, 4480.0, 160.0, Some(0.85), CameraClampMode::default()),
        ];
        for zone in &mut zones {
            zone.composition.selection = ambition_platformer2d_world::rooms::CameraRegionSelection::BlendEdge;
            zone.composition.blend_width = 512.0;
        }
        let mut ease = CameraEaseState::default();
        let mut last: Option<ae::Vec2> = None;
        let mut last_step: Option<ae::Vec2> = None;
        let mut jerk = 0.0f32;
        for k in 0..200 {
            let x = 1500.0 + 5.0 * k as f32;
            let at = ae::Vec2::new(x, 2180.0);
            let snap = resolve_follow_camera_snapshot(
                CameraSnapshotResolveInput {
                    policy: None,
                    cutscene: None,
                    world: &world,
                    camera_zones: &zones,
                    focus: CameraFocus2d { center_world: at, tick_center_world: at, grounded: false, size: ae::Vec2::new(30.0, 48.0), base_size: ae::Vec2::new(30.0, 48.0), facing: 1.0, velocity_world: ae::Vec2::new(300.0, 0.0), look: 0.0, scale: 1.0 },
                    base_view: default_base_view(),
                    viewport_px: ae::Vec2::new(1280.0, 720.0),
                    aspect_policy: CameraAspectPolicy::FixedHeight,
                    framing: CameraFramingPreset::default(),
                    overview_scale: 1.0,
                    room_zoom_scale: 1.0,
                    overview_camera: false,
                    snap_camera: false,
                    blink: None,
                    dt: 1.0 / 60.0,
                    mode: CameraSnapshotResolveMode::Eased,
                    extra_clamp_center_world: None,
                    chart_transit: None,
                    must_frame_world: None,
                    view_box: None,
                    screen_framing: None,
                    reference_frame: CameraReferenceFrame::default(),
                    subject_down: None,
                    ease_tuning: Default::default(),
                },
                Some(&mut ease),
            );
            if let Some(l) = last {
                let step = snap.center_world - l;
                // From where the arena's clamp has stopped the camera, through
                // the hand-over to the gallery.
                if let Some(before) = last_step.filter(|_| x > 1650.0) {
                    jerk = jerk.max((step - before).length());
                }
                last_step = Some(step);
            }
            last = Some(snap.center_world);
        }
        // The body steps 5 a tick; at the old hand-over the camera held still
        // for a tick and then went on at 14.
        assert!(jerk < 1.5, "the camera's step changed by {jerk} in one tick");
    }
}

#[cfg(test)]
mod held_look_tests {
    use super::*;

    fn centre_y(look: f32, subject_down: Option<ae::Vec2>) -> f32 {
        let world = ae::World::new("look", ae::Vec2::new(4000.0, 4000.0), ae::Vec2::ZERO, Vec::new());
        let at = ae::Vec2::new(2000.0, 2000.0);
        resolve_follow_camera_snapshot(
            CameraSnapshotResolveInput {
                policy: None,
                cutscene: None,
                world: &world,
                camera_zones: &[],
                focus: CameraFocus2d {
                    center_world: at,
                    tick_center_world: at,
                    grounded: false,
                    size: ae::Vec2::new(24.0, 40.0),
                    base_size: ae::Vec2::new(24.0, 40.0),
                    facing: 1.0,
                    velocity_world: ae::Vec2::ZERO,
                    look,
                    scale: 1.0,
                },
                base_view: ae::Vec2::new(480.0, 270.0),
                viewport_px: ae::Vec2::new(480.0, 270.0),
                aspect_policy: CameraAspectPolicy::FixedHeight,
                framing: CameraFramingPreset::default(),
                overview_scale: 1.0,
                room_zoom_scale: 1.0,
                overview_camera: false,
                snap_camera: true,
                blink: None,
                dt: 1.0 / 60.0,
                mode: CameraSnapshotResolveMode::Instant,
                extra_clamp_center_world: None,
                chart_transit: None,
                must_frame_world: None,
                view_box: None,
                ease_tuning: CameraEaseTuning::default(),
                screen_framing: None,
                reference_frame: Default::default(),
                subject_down,
            },
            None,
        )
        .center_world
        .y
    }

    /// A glance does nothing; a held look leans the view by its share of the
    /// view's height, up for up and down for down, and no further.
    #[test]
    fn a_look_held_past_the_beat_leans_the_view_that_way() {
        assert_eq!(camera_look(-0.3), 0.0, "a glance must not move the view");
        assert_eq!(camera_look(0.3), 0.0);
        assert_eq!(camera_look(-(LOOK_DELAY_SECS + LOOK_RAMP_SECS)), -1.0);
        assert_eq!(camera_look(LOOK_DELAY_SECS + 10.0), 1.0);
        let half = camera_look(LOOK_DELAY_SECS + LOOK_RAMP_SECS * 0.5);
        assert!(half > 0.0 && half < 1.0, "the look ramps in, got {half}");

        let level = centre_y(0.0, None);
        let lean = LOOK_SHARE_OF_VIEW * 270.0;
        assert!((centre_y(-1.0, None) - (level - lean)).abs() < 0.5, "up is world -y");
        assert!((centre_y(1.0, None) - (level + lean)).abs() < 0.5, "down is world +y");
        // Under flipped gravity his down is world -y, so his look down is too.
        assert!((centre_y(1.0, Some(-ae::Vec2::Y)) - (level - lean)).abs() < 0.5);
    }
}
