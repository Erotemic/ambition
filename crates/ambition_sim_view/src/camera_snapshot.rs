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

/// How fast a view follows a [`ViewPullBack`] (Hz): as the views of a sky do.
const PULL_ZOOM_HZ: f32 = 20.0;
const PULL_TARGET_HZ: f32 = 45.0;

/// Asked of this view for now: show more of the world, and let go of the room.
/// It writes nothing in the simulation. A view with no component, or with a
/// zoom that is not over 1, is not changed.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewPullBack {
    /// How much of the world, on the scale of a camera zone's zoom. The room
    /// still stops it, as far as `release` holds it to the room.
    pub zoom: f32,
    /// How far the view looks past its subject when it is let go (px).
    pub lean: ae::Vec2,
    /// How far the view is free of its room, from 0 to 1.
    pub release: f32,
}

/// Where a game writes what it asks of a view: the subject of each view is
/// known, and no view is resolved yet.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewRequestSet;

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
    pub pull: Option<ViewPullBack>,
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
    let pull = input.pull.filter(|pull| pull.zoom > 1.0 && !input.overview_camera);
    if let Some(pull) = pull {
        target_scale = target_scale.max(pull.zoom);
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
    if let Some(pull) = pull {
        target_scale += (pull.zoom - target_scale) * pull.release;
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
                    let step = match pull.map(|_| PULL_ZOOM_HZ).or_else(|| active_zone.and_then(|zone| zone.composition.zoom_hz)) {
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

    // A view that turns to its subject's down turns with it what moves its
    // target: the framing's bias and its zones' offsets.
    // During a turn the view offset must rotate at the same rate as the
    // picture. An immediate change can put the subject outside the view.
    let offset_down = match input.reference_frame {
        CameraReferenceFrame::WorldFixed => None,
        CameraReferenceFrame::SubjectFrame if input.chart_transit.is_none() && rotation_radians != target_roll => {
            let (x, y) = rotation_radians.sin_cos();
            Some(ae::Vec2::new(x, y))
        }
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
    let goal = pull.map_or(goal, |pull| goal.lerp(desired_target_world + pull.lean, pull.release));
    let response = pull
        .map(|_| PULL_TARGET_HZ)
        .or(intent.response_hz)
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
    let released = |[x, y]: [f32; 2]| match pull {
        Some(pull) => {
            let free = world_to_centered_render(input.world, presented);
            (x + (free.x - x) * pull.release, y + (free.y - y) * pull.release)
        }
        None => (x, y),
    };
    let (presented_x, presented_y) = released([presented_x, presented_y]);
    // Padding must remain until the presented center can use the normal bounds.
    let (unpadded_x, unpadded_y) = if release_bounds {
        (presented_x, presented_y)
    } else {
        clamp_to_world_bounds(input.world, world_to_centered_render(input.world, presented),
            clamp_half_w, clamp_half_h, None, input.must_frame_world, transition_bounds)
    };
    let (unpadded_x, unpadded_y) = released([unpadded_x, unpadded_y]);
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

/// What a view of a player who stands still depends on beside the room.
#[derive(Clone, Copy, Debug)]
pub struct StillLens {
    pub base_view: ae::Vec2,
    pub viewport_px: ae::Vec2,
    pub aspect_policy: CameraAspectPolicy,
    pub framing: CameraFramingPreset,
    pub ease_tuning: CameraEaseTuning,
    pub reference_frame: CameraReferenceFrame,
    pub subject_down: Option<ae::Vec2>,
}

/// The view of a player who stands at `at` in `world`, framed by `zones`: the
/// game's own rule, with nothing eased. A capture of a fixed place and the room
/// editor's rectangle are this.
pub fn still_view(world: &ae::World, zones: &[CameraZoneSpec], at: ae::Vec2, lens: StillLens) -> CameraSnapshot2d {
    let size = ae::Vec2::new(30.0, 48.0);
    resolve_follow_camera_snapshot(
        CameraSnapshotResolveInput {
            pull: None,
            policy: None,
            cutscene: None,
            world,
            camera_zones: zones,
            focus: CameraFocus2d {
                center_world: at,
                tick_center_world: at,
                grounded: true,
                size,
                base_size: size,
                facing: 1.0,
                velocity_world: ae::Vec2::ZERO,
                look: 0.0,
                scale: 1.0,
            },
            base_view: lens.base_view,
            viewport_px: lens.viewport_px,
            aspect_policy: lens.aspect_policy,
            framing: lens.framing,
            overview_scale: 1.0,
            room_zoom_scale: 1.0,
            overview_camera: false,
            snap_camera: true,
            blink: None,
            dt: 0.0,
            mode: CameraSnapshotResolveMode::Instant,
            extra_clamp_center_world: None,
            chart_transit: None,
            must_frame_world: None,
            view_box: None,
            ease_tuning: lens.ease_tuning,
            screen_framing: None,
            reference_frame: lens.reference_frame,
            subject_down: lens.subject_down,
        },
        None,
    )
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
    // Each view eases as the game of the room it frames states.
    ease_looks: ambition_platformer2d_world::game_look::LookOfSpec<CameraEaseTuning>,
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
            Option<&ViewPullBack>,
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
        bevy::prelude::Query<&ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState>,
    ),
) {
    let (framed, cast_framing, interests, blinks, _teleports) = cast;
    let cast_framing_tuning = cast_framing.as_deref().copied().unwrap_or_default();
    let (body_kinematics, presented, subject_frames, poses, grounds, view_observations, ids, admitted, codecs, cutscene, blink_states) = followed_body;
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
                            let shown = views.iter().find_map(|(_, _, _, _, _, subject, seat, body, _, resolved, ..)| {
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
    // A body's blink, for the view that frames that body.
    let blink_of = |body: bevy::prelude::Entity, state: &ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState| CameraBlinkInput {
        blink_in_timer: state.blink_in_timer,
        blink_in_duration: state.blink_in_duration,
        blink_camera_from: state.blink_camera_from,
        planned_arrival: if cast_declared {
            None
        } else {
            blinks.iter().flat_map(|preview| &preview.reticles)
                .find(|reticle| reticle.owner == body).map(|reticle| reticle.target)
        },
    };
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
            blink: Some(blink_of(followed, &blink_cam)),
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
        let mut kin = *body_kinematics.get(subject).ok()?.1;
        // The drawn sample's scale, as its place is (portal R6).
        kin.material = presented.get(subject).map_or(kin.material, |p| p.material(kin.material));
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
                // The pose's is canonical, as the home avatar's is.
                base_size: poses.get(subject).map_or(kin.size(), |pose| pose.base_size * kin.material.scale()),
                facing: kin.facing,
                velocity_world: kin.vel,
                look: poses.get(subject).map_or(0.0, |pose| camera_look(pose.gaze_secs)),
                scale: kin.material.scale(),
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
        pull,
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
                    // The subject's own blink, never the home avatar's: that
                    // would yank a pane that watches somebody else.
                    // `must_frame_world`, `view_box` and the eased base size
                    // belong to the view framing the declared cast.
                    blink: blink_states.get(subject).ok().map(|state| blink_of(subject, state)),
                    blink_snap: blink_states.get(subject).is_ok_and(|state| state.camera_snap_timer > 0.0),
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
            pull: pull.copied(),
            world: &room_geometry.0,
            camera_zones: if debug_view.look_at.is_some() { &[] } else { &active_spec.camera_zones },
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
            ease_tuning: ease_looks.of(active_spec),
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
            // The room editor looks past the sides of the room too: at the room
            // next door, and at what stands outside.
            view_box: debug_view.look_at.map_or(view_box, |_| {
                let past = ae::Vec2::splat(8192.0);
                Some(ae::Aabb { min: (-past).into(), max: (room_geometry.0.size + past).into() })
            }),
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
    views: bevy::prelude::Query<'w, 's, (&'static ResolvedCameraSnapshot, Option<&'static crate::local_view::LocalViewId>)>,
    /// `None` at a launcher: a system that draws a stick there still runs.
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs<'w, 's>>,
}

impl ViewedStick<'_, '_> {
    /// `mode`, the player's own, under the frame of the first view's room: the
    /// touch stick is that of the first player, whatever order the views are in.
    pub fn mode(&self, mode: ae::InputFrameMode) -> ae::InputFrameMode {
        self.views
            .iter()
            .filter_map(|(view, id)| Some((view.frame()?, id)))
            .min_by_key(|(_, id)| id.map_or(0, |id| id.0))
            .map(|(frame, _)| frame)
            .and_then(|frame| self.rooms.as_ref()?.definition_in(frame.room)?.spec().metadata.view_frame)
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
        app.configure_sets(bevy::prelude::Update, ViewRequestSet.in_set(CameraObservationSet));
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
                crate::local_view::resolve_view_subjects.before(ViewRequestSet),
                // Each view's HUD meters follow the subject just resolved.
                crate::facts::rebuild_view_hud_facts,
                ambition_extension_host::collect_view_observations,
                resolve_camera_observation.after(ViewRequestSet),
                #[cfg(feature = "simulation")]
                crate::facts::rebuild_party_return_prompts,
            )
                .chain()
                .in_set(CameraObservationSet),
        );
    }
}

#[cfg(test)]
mod tests;
