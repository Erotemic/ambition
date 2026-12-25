//! Live through-portal view windows.
//!
//! Each paired portal owns an offscreen capture camera and a window mesh. In
//! viewer mode, the visible wedge is derived from the viewer's body corners and
//! partner mapping, with line-of-sight sampling controlling visibility; static
//! and off modes bypass that calculation. Rigs update mesh/camera state in place
//! and are recreated only when pair topology or capture dimensions change.
//! Each nested window has its own view and draws only in its parent capture.

#![allow(unused_imports)]
use ambition_sprite_fx::planar::PreparedPlanarMesh;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use std::collections::HashSet;
use std::fmt::Write as _;

use ambition_platformer2d_core::cast::{raycast_solids, SolidWorldQuery};
use ambition_platformer2d_core::{self as ae, AabbExt};
use ambition_portal2d::pieces::PortalAperture;
use ambition_portal2d::view::{aperture_wedge_multi, blend_cones, view_cone, window_eye, ViewCone};
use ambition_portal2d::{find_portal, PlacedPortal, PortalChannel};

use ambition_platformer2d_shared_tangle::camera_layers::PrivateCameraLayer;
use ambition_platformer2d_shared_tangle::gameplay_presentation::ResolvedGameplayPresentation;

use crate::{PortalCameraContinuityHostView, PortalClipMaterial, PortalObserverViews, PortalViewer, PortalViewers, PortalWorldFrame};

/// Clear color of an offscreen capture: a dark tone shows through wherever the
/// exit room has no geometry (rare — parallax usually fills it). Opaque windows
/// draw it directly, so keep it unobtrusive.
const CAPTURE_CLEAR: Color = Color::srgb(0.03, 0.04, 0.05);

const WORLD_RENDER_LAYER: usize = 0;
/// Dedicated layer for portal view-window meshes. The constant is with the
/// other render-layer reservations, because the pass that keeps each camera
/// to its own live room moves a stamped window off this layer.
pub use ambition_platformer2d_shared_tangle::camera_layers::PORTAL_WINDOW_RENDER_LAYER;
mod nested;
pub use nested::NestedPortalCapture;
pub(crate) use nested::sync as sync_nested_portal_views;

fn portal_channel_render_slot(channel: PortalChannel) -> usize {
    match channel {
        PortalChannel::Gun(color) => color.slot as usize,
        PortalChannel::Authored(color) => {
            use ambition_portal2d::PortalChannelColor::*;
            8 + match color {
                Purple => 0,
                Yellow => 1,
                Teal => 2,
                Red => 3,
                Green => 4,
                Magenta => 5,
                Cyan => 6,
                Rose => 7,
                Indexed(n) => 8 + n as usize,
            }
        }
    }
}

/// The layers a capture draws. The backdrop is always one of them: a window
/// shows what is behind its partner, and the far side's backdrop is part of
/// that at every quality tier. The parallax budget sets which panels the room
/// has; the capture draws the same panels the main view draws.
fn capture_render_layers(
    parallax_layer: usize,
    room_band: Option<usize>,
) -> RenderLayers {
    let mut layers = RenderLayers::layer(WORLD_RENDER_LAYER);
    // While two rooms are live, the viewer room's world is on its room band
    // and not on the world layer, so the capture must add that band to see
    // it. The window mesh is not on a room band, so this adds no feedback.
    if let Some(band) = room_band {
        layers = layers.with(band);
    }
    layers
        .with(ambition_platformer2d_shared_tangle::camera_layers::captured_projection_layer(room_band))
        .with(parallax_layer)
}

/// Host seam: whether the F1 debug overlay is currently active. Portal debug
/// gizmos stay quiet unless this is on, even when their individual F3 toggles
/// are enabled.
#[derive(Resource, Clone, Debug, Default)]
pub struct PortalDebugOverlay {
    /// True while the host's F1 debug mode is active.
    pub enabled: bool,
}

/// Request latch for a one-shot portal view-cone debug dump.
///
/// The app-side inspector and the F8 hotkey both set this resource; the
/// presentation system clears it after writing/printing one snapshot of portal
/// configuration, route evidence, rig state, and render rectangles.
#[derive(Resource, Clone, Debug)]
pub struct PortalViewConeDebugDumpRequest {
    pub pending: bool,
    pub reason: String,
}

impl Default for PortalViewConeDebugDumpRequest {
    fn default() -> Self {
        Self {
            pending: false,
            reason: String::new(),
        }
    }
}

impl PortalViewConeDebugDumpRequest {
    pub fn request(&mut self, reason: impl Into<String>) {
        self.pending = true;
        self.reason = reason.into();
    }
}

/// Quality/performance knob for viewer-dependent portal aperture LOS.
///
/// `Low` preserves the original center-point test. `Medium` treats the aperture
/// as a short segment by sampling its left endpoint, center, and right endpoint.
#[derive(Clone, Copy, Debug, Reflect, PartialEq, Eq)]
pub enum PortalApertureLosQuality {
    /// One LOS ray per viewer corner, aimed at the lifted aperture center.
    Low,
    /// Three LOS rays per viewer corner: left endpoint, center, right endpoint.
    Medium,
}

impl Default for PortalApertureLosQuality {
    fn default() -> Self {
        Self::Low
    }
}

/// High-level mode for portal view windows.
#[derive(Clone, Copy, Debug, Reflect, PartialEq, Eq)]
pub enum PortalViewConeMode {
    /// No portal view window is drawn or captured. Portal rims/body pieces still render.
    Off,
    /// Always draw the authored/static `view_cone`; no viewer LOS is required.
    Static,
    /// Draw a viewer-dependent window when dynamic visibility admits the portal.
    Dynamic,
}

impl PortalViewConeMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::Static, Self::Dynamic];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Static => "Static",
            Self::Dynamic => "Dynamic",
        }
    }
}

/// `Dynamic` by default: the engine does not choose a game's look. A game
/// that wants the small authored cone states `Static` for its own rooms, as a
/// declared rule (`PortalViewConeRule`); Sanic and Smash do. A default is
/// read by every game that composes this crate, so a choice for one game
/// made here changed Ambition's cones too.
impl Default for PortalViewConeMode {
    fn default() -> Self {
        Self::Dynamic
    }
}

/// Host-supplied quality budget for portal capture rigs.
///
/// This resource is deliberately profile-free. The Ambition host resolves
/// Low/Medium/High into concrete fields once, then copies the portal slice here.
///
/// A tier sets how many captures are taken and how often. It does not change
/// what a window shows: a window is the far side at the density of the view,
/// with its backdrop, at every tier. A cheaper picture in the window is a seam
/// (`scripts/checks/check_portal_window_seams.py` measures it).
#[derive(Resource, Clone, Debug, Reflect, PartialEq)]
#[reflect(Resource)]
pub struct PortalCaptureQualityBudget {
    /// How many windows are captured at once. An open window is captured
    /// every frame: a window that shows an older picture than the world beside
    /// it is a seam (Jon 2026-10-25: a body half through a pair, whose carried
    /// part is drawn this frame, met an older picture of its other part).
    pub max_active_captures: u32,
}

impl Default for PortalCaptureQualityBudget {
    fn default() -> Self {
        Self { max_active_captures: 2 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectivePortalCaptureBudget {
    pub max_resolution: u32,
    pub texels_per_world_px: f32,
    pub recursion_depth: u32,
    pub max_active_captures: u32,
}

pub fn effective_portal_capture_budget(
    config: &PortalViewConeConfig,
    quality: &PortalCaptureQualityBudget,
) -> EffectivePortalCaptureBudget {
    EffectivePortalCaptureBudget {
        max_resolution: config.max_resolution,
        texels_per_world_px: config.texels_per_world_px,
        recursion_depth: config.recursion_depth,
        max_active_captures: quality.max_active_captures.max(1),
    }
}

/// Policy for which dynamic visibility routes can open and shape a view cone.
#[derive(Clone, Copy, Debug, Reflect, PartialEq, Eq)]
pub enum PortalViewConeVisibilityMode {
    /// Only direct LOS from the viewer to this portal face can admit and shape the cone.
    FaceLosOnly,
    /// Face LOS admits the cone; entry-side doorway continuity may also admit near crossing.
    FaceLosWithContinuity,
    /// Direct face, through-portal, or exit-side routes may independently admit the cone.
    AnyPortalRoute,
}

impl PortalViewConeVisibilityMode {
    pub const ALL: [Self; 3] = [
        Self::FaceLosOnly,
        Self::FaceLosWithContinuity,
        Self::AnyPortalRoute,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FaceLosOnly => "FaceLosOnly",
            Self::FaceLosWithContinuity => "FaceLosWithContinuity",
            Self::AnyPortalRoute => "AnyPortalRoute",
        }
    }

    pub(crate) fn admit_through_portal(self, face_los_fraction: f32, via_partner: bool) -> bool {
        match self {
            Self::FaceLosOnly => false,
            Self::FaceLosWithContinuity => !via_partner || face_los_fraction > 0.0,
            Self::AnyPortalRoute => true,
        }
    }

    pub(crate) fn admit_exit_side(self, _face_los_fraction: f32) -> bool {
        match self {
            Self::FaceLosOnly => false,
            Self::FaceLosWithContinuity | Self::AnyPortalRoute => true,
        }
    }
}

impl Default for PortalViewConeVisibilityMode {
    fn default() -> Self {
        Self::FaceLosWithContinuity
    }
}

/// Policy for reconciling the planned portal source rect with the final source
/// rect the mesh/UV/capture camera can sample this frame.
#[derive(Clone, Copy, Debug, Reflect, PartialEq, Eq)]
pub enum PortalViewConeSourceClipPolicy {
    /// Build the mesh from the planned entry quad, even if it reaches outside
    /// the active view rect. Useful only as a diagnostic escape hatch.
    AllowClip,
    /// Clip the entry polygon to the active frame before mapping to source
    /// space, then build mesh, UVs, and camera framing from that same final
    /// source rect.
    ClampToFrame,
    /// Preserve the same coherent final-source path as [`Self::ClampToFrame`].
    /// Kept as an explicit tuning label for future aspect-preserving fitting.
    FitToFrame,
}

impl PortalViewConeSourceClipPolicy {
    pub const ALL: [Self; 3] = [Self::AllowClip, Self::ClampToFrame, Self::FitToFrame];

    pub fn label(self) -> &'static str {
        match self {
            Self::AllowClip => "AllowClip",
            Self::ClampToFrame => "ClampToFrame",
            Self::FitToFrame => "FitToFrame",
        }
    }
}

impl Default for PortalViewConeSourceClipPolicy {
    fn default() -> Self {
        Self::ClampToFrame
    }
}

/// Camera model used by portal view-window capture rigs.
#[derive(Clone, Copy, Debug, Reflect, PartialEq, Eq)]
pub enum PortalCaptureCameraMode {
    /// Frame the exact cone source rect computed from viewer visibility.
    ConeRect,
    /// Frame a destination-side camera snapshot by mapping the host view
    /// through the portal pair. The cone mesh still controls admission and
    /// shape; the capture texture is sampled from the mapped camera frame.
    MappedCameraSnapshot,
}

impl PortalCaptureCameraMode {
    pub const ALL: [Self; 2] = [Self::ConeRect, Self::MappedCameraSnapshot];

    pub fn label(self) -> &'static str {
        match self {
            Self::ConeRect => "ConeRect",
            Self::MappedCameraSnapshot => "MappedCameraSnapshot",
        }
    }
}

impl Default for PortalCaptureCameraMode {
    fn default() -> Self {
        // The capture is what the main camera would draw from the far side:
        // the host view mapped through the pair, at the screen's own density.
        // Each texel of it is one pixel of the pane, so the far half of a
        // body that crosses joins its near half at the seam with no step. The
        // cone rect is drawn into a texture of a fixed size, at a scale that
        // is not the screen's on either axis: the far half was resampled and
        // sat up to half a texel off (about a pixel on screen).
        Self::MappedCameraSnapshot
    }
}

/// What the active room's game says about the view windows' mode, over the
/// host's own [`PortalViewConeConfig`]. `None` means the host's mode stands.
///
/// The host projects it every frame from the rule the active room's game
/// declared, so a game states its mode for its own rooms without writing the
/// host's configuration, which a developer may have changed. Nothing else
/// writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortalViewConeRule(pub Option<PortalViewConeMode>);

impl From<Option<PortalViewConeMode>> for PortalViewConeRule {
    fn from(mode: Option<PortalViewConeMode>) -> Self {
        Self(mode)
    }
}

impl PortalViewConeRule {
    /// The configuration in force: the host's, with the rule's mode when the
    /// rule states one. Every other field is the host's.
    pub fn over(self, config: &PortalViewConeConfig) -> std::borrow::Cow<'_, PortalViewConeConfig> {
        match self.0.filter(|mode| *mode != config.mode) {
            Some(mode) => std::borrow::Cow::Owned(PortalViewConeConfig {
                mode,
                ..config.clone()
            }),
            None => std::borrow::Cow::Borrowed(config),
        }
    }
}

/// The view-window configuration in force: the active room's rule over the
/// host's [`PortalViewConeConfig`]. Every reader of the live configuration
/// reads it here, so the windows and their debug views cannot disagree.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PortalViewCones<'w> {
    config: Res<'w, PortalViewConeConfig>,
    rule: Option<Res<'w, PortalViewConeRule>>,
    rooms: Option<Res<'w, crate::LiveRoomRules<PortalViewConeRule>>>,
}

impl PortalViewCones<'_> {
    /// The active room's configuration.
    pub fn config(&self) -> std::borrow::Cow<'_, PortalViewConeConfig> {
        let rule = self.rule.as_deref().copied().unwrap_or_default();
        rule.over(&self.config)
    }

    /// The configuration for the windows of live room `room`: that room's
    /// rule over the host's (portal R6/PV1). A room with no row reads the
    /// active room's, as [`Self::config`].
    pub fn config_in(
        &self,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    ) -> std::borrow::Cow<'_, PortalViewConeConfig> {
        match self.rooms.as_deref().and_then(|rooms| rooms.of(Some(room))) {
            Some(rule) => rule.over(&self.config),
            None => self.config(),
        }
    }
}

/// Tuning for the view windows. A host overwrites the resource to retune; set
/// [`PortalPresentationPlugin::view_cones`](crate::PortalPresentationPlugin)
/// to `false` to drop the feature (and its capture passes) entirely.
#[derive(Resource, Clone, Debug, Reflect, PartialEq)]
#[reflect(Resource)]
pub struct PortalViewConeConfig {
    /// High-level view-window behavior: off, static authored cone, or dynamic
    /// viewer-dependent cone. Use [`PortalViewConeMode::Static`] for an
    /// always-on `view_cone` and [`PortalViewConeMode::Dynamic`] for LOS-gated
    /// windows driven by [`PortalViewer`].
    pub mode: PortalViewConeMode,
    /// Dynamic visibility policy. In dynamic mode this selects which LOS route
    /// may admit/open the cone, and whether portal-continuity routes can shape
    /// the cone after face LOS exists or while crossing this portal's doorway.
    pub visibility_mode: PortalViewConeVisibilityMode,
    /// Aperture LOS quality. `Low` is the original single center ray per viewer
    /// corner. `Medium` samples the left endpoint, center, and right endpoint,
    /// then averages visible samples.
    pub aperture_los_quality: PortalApertureLosQuality,
    /// Source clipping/fitting policy. The default clamps the final entry
    /// polygon to the active frame before deriving mesh vertices, UVs, and the
    /// capture camera source rect, so the visible window never samples one rect
    /// while the camera captures another.
    pub source_clip_policy: PortalViewConeSourceClipPolicy,
    /// Capture camera policy. `ConeRect` preserves the current tight source
    /// rectangle; `MappedCameraSnapshot` lets portal preview request a
    /// destination-side capture frame derived from the host camera snapshot.
    pub capture_camera_mode: PortalCaptureCameraMode,
    /// Max dynamic window depth behind the surface (world px), reached when the
    /// viewer is within `dynamic_dist_close` of the aperture. The world bounds
    /// still clip it.
    pub dynamic_depth_close: f32,
    /// Min dynamic window depth behind the surface (world px), reached when the
    /// viewer is beyond `dynamic_dist_far`.
    pub dynamic_depth_far: f32,
    /// Viewer→aperture distance (world px) at/below which dynamic depth equals
    /// `dynamic_depth_close`.
    pub dynamic_dist_close: f32,
    /// Viewer→aperture distance (world px) at/beyond which dynamic depth equals
    /// `dynamic_depth_far`.
    pub dynamic_dist_far: f32,
    /// Body-edge distance to the finite aperture where the art-directed
    /// half-plane preview is fully applied. Keep near zero: the full 180-degree
    /// half-plane should arrive only when the viewer is essentially touching
    /// the aperture. Set to `0.0` for exact LOS geometry with no half-plane
    /// shape assist.
    pub half_plane_preview_full_distance: f32,
    /// Extra directed distance before [`Self::half_plane_preview_full_distance`]
    /// over which the view window opens from nothing to raw LOS geometry and
    /// eases toward the half-plane preview.
    pub half_plane_preview_blend_distance: f32,
    /// How close (body edge to the opening, world px) a viewer turned away
    /// from a portal still has its window. Inside it the window fades with
    /// the distance, so a body that comes out of a portal and walks away
    /// from it sees where it was ease out rather than vanish. `0.0` closes a
    /// turned-away window at once.
    pub turned_away_reach: f32,
    /// Maximum lateral reach of the half-plane preview behind the portal face
    /// (world px). `0.0` asks the renderer for a full-view half-plane that is
    /// clipped by the active camera frame.
    pub half_plane_preview_max_lateral: f32,
    /// Z range over which nearer portals' windows draw ON TOP of farther ones
    /// (added to `z` by an inverse-distance bias). Kept under the rim gap.
    pub z_proximity_span: f32,
    /// How quickly the window opens/closes between the minimum cone and the
    /// visible wedge (per second, exponential approach) — the temporal half of
    /// the smooth blend; the spatial half is the 4-corner visibility fraction.
    pub blend_rate: f32,
    /// The minimum cone shown once LOS admits the window (depth into the
    /// surface, world px). Blocked LOS hides the capture window instead of
    /// drawing the minimum through walls.
    pub min_depth: f32,
    /// Minimum-cone side widening per px of depth.
    pub min_spread: f32,
    /// Blend from the minimum cone (0) toward the visible wedge (1). Keep at
    /// 1.0 (default): once ANY visibility exists the window follows the real
    /// visibility wedge exactly and the minimum has no influence — the minimum
    /// only fills in when no wedge exists at all. Lower values are for tuning
    /// transitions only.
    pub viewer_blend: f32,
    /// Static-mode window depth into the surface (world px). Keep near wall scale.
    pub static_depth: f32,
    /// Static-mode side widening per px of depth (0 = straight corridor).
    pub static_spread: f32,
    /// Capture sharpness target: texels per world pixel along the window's
    /// long (lateral) axis. The wedge runs to the half-plane (clipped only by
    /// the world bounds), so the texture's long side is sized from the WORLD
    /// extent × this density, capped by `max_resolution`. The short side
    /// covers the window depth. 1.0  pixel-perfect up to the cap.
    pub texels_per_world_px: f32,
    /// Hard cap on the capture texture's long side (GPU memory guard; a
    /// 2048×256 RGBA capture is ~2 MB per portal).
    pub max_resolution: u32,
    /// Maximum number of nested captures along a window path.
    /// Zero shows only the room beyond the first portal.
    pub recursion_depth: u32,
    /// Render z of the window mesh. Defaults to [`crate::PORTAL_WINDOW_Z`], over
    /// the portal lines, the exit slices and the play plane.
    pub z: f32,
    /// Multiply the captured image by this tint at each window.
    pub tint: Color,
    /// Debug: draw gizmo outlines of each portal's EXIT sample zone (the
    /// `ViewCone::source` rect, in the portal's channel color, in front of its
    /// partner) and the entry window.
    pub debug_outline: bool,
    pub debug_los_rays: bool,
    /// Debug dump portal filter. Empty means dump all portals. A name like
    /// `c136` or `c137` resolves to that portal and its paired portal, so the
    /// text dump stays small enough to copy/paste while debugging one pair.
    pub debug_dump_portal: String,
}
impl Default for PortalViewConeConfig {
    fn default() -> Self {
        Self {
            mode: PortalViewConeMode::default(),
            visibility_mode: PortalViewConeVisibilityMode::FaceLosWithContinuity,
            aperture_los_quality: PortalApertureLosQuality::Low,
            source_clip_policy: PortalViewConeSourceClipPolicy::ClampToFrame,
            capture_camera_mode: PortalCaptureCameraMode::default(),
            // Large but not so deep it punches through thin "door" walls into
            // the far room (which is what drives the heaviest recursion); also
            // keeps the near-face↔deep-content parallax modest.
            dynamic_depth_close: 280.0,
            dynamic_depth_far: 44.0,
            dynamic_dist_close: 70.0,
            dynamic_dist_far: 900.0,
            half_plane_preview_full_distance: 1.0,
            half_plane_preview_blend_distance: 120.0,
            half_plane_preview_max_lateral: 0.0,
            turned_away_reach: 40.0,
            z_proximity_span: 0.35,
            blend_rate: 10.0,
            min_depth: 22.0,
            min_spread: 0.12,
            viewer_blend: 1.0,
            static_depth: 90.0,
            static_spread: 0.20,
            texels_per_world_px: 1.0,
            max_resolution: 4096,
            recursion_depth: 0,
            z: crate::PORTAL_WINDOW_Z,
            // Pure white: the view through a portal is exactly the exit chart.
            // A below-white tint gives a fading recursion tunnel instead.
            tint: Color::srgb(1.0, 1.0, 1.0),
            debug_outline: true,
            debug_los_rays: false,
            debug_dump_portal: String::new(),
        }
    }
}

/// Marks the prepared window mesh at a portal surface,
/// disjoint from the capture-camera entity that carries [`PortalViewRig`].
#[derive(Component)]
pub struct PortalConeMesh;

/// The prepared window mesh a [`PortalConeMesh`] carries: its geometry, the
/// same whichever view draws it (the plane binds a `Mesh2d` to it, the card
/// view a card).
pub type PortalWindowMesh = PreparedPlanarMesh<crate::PortalClipMaterial>;

/// The window is drawn for this observer's camera alone (V1). Set on a
/// window mesh while its room has the eyes of more than one observer: each
/// view has its own window of a portal, made from its own eye. The host's
/// renderer keeps it to that view (`PresentedForView`); this crate names no
/// view type.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalWindowFor(pub Entity);

/// Retire a view-cone rig: despawn every entity it is made of.
///
/// A rig is two entities: the root and `rig.cone`. This is the one teardown
/// for all four sites in `sync_portal_view_cones`. If a rig gets a third
/// entity, add it here, or an offscreen camera and its render target leak.
fn retire_rig(commands: &mut Commands, entity: Entity, rig: &PortalViewRig) {
    commands.entity(entity).despawn();
    commands.entity(rig.cone).despawn();
}

/// One rig, carried by the capture camera entity: which portal channel it
/// serves, the rebuild key it was built for, the live min↔wedge blend state,
/// and handles to its image + mesh + window-mesh entity. Geometry is updated
/// in place each frame; the rig is only respawned when `rebuild` drifts
/// (world size / texture dims) or the pair disappears.
#[derive(Component)]
pub struct PortalViewRig {
    /// The live room of the portal. A channel is not an identity: two live
    /// rooms can each hold a portal of one channel.
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    /// The observer whose eye the window is made from (`PortalViewer::observer`):
    /// a room has a rig for each portal and each observer that frames it.
    observer: Option<Entity>,
    /// The observer its window is kept to ([`PortalWindowFor`]), while its
    /// room has the eyes of more than one observer.
    drawn_for: Option<Entity>,
    channel: PortalChannel,
    view_map: Affine3A,
    exit_plane: Vec4,
    nested_seed: Option<nested::Seed>,
    backdrop_slot: usize,
    parallax_anchor: Vec2,
    parallax_view: Option<geometry::CaptureCameraFrame>,
    rebuild: RebuildKey,
    /// Temporal blend state, 0 = minimum cone, 1 = full visible wedge;
    /// approaches the 4-corner visibility fraction at `blend_rate`/s and is
    /// shaped by a smoothstep before use, so opening/closing feels smooth.
    blend: f32,
    /// The shape the window is drawn with, eased toward its plan's.
    shown: WindowShape,
    /// Size of the allocated target. Zero until the first capture.
    target_size: UVec2,
    spatial_output: Option<bool>,
    mesh: Handle<Mesh>,
    material: Handle<PortalClipMaterial>,
    cone: Entity,
    /// The capture its texture holds, where it was taken: what the window
    /// samples until the next one. `None` before the first.
    captured: Option<geometry::CaptureCameraFrame>,
    /// Sticky pairwise pane-dominance winner (see [`mesh::pane_z`]): keeps the
    /// two overlapping panes of a thin-wall pair from swapping draw order with
    /// sub-pixel eye jitter around the material midpoint.
    pane_dominant: bool,
    /// The window mesh has area. A shut window is written once with none
    /// ([`shut_window_mesh`]), not each frame.
    drawn: bool,
    /// How long it has gone without a capture, in seconds: past
    /// [`IDLE_TARGET_RELEASE_SECS`] its target is let go.
    idle_secs: f32,
}

/// How long a rig keeps its capture target without capturing (V4): a window
/// that loses its capture for a moment (the budget passing between two
/// windows, a blink of cover) takes it up again with no new allocation; one
/// that stays shut or over the budget holds no target.
const IDLE_TARGET_RELEASE_SECS: f32 = 0.5;

impl PortalViewRig {
    /// Portal channel served by this capture rig.
    pub fn channel(&self) -> PortalChannel {
        self.channel
    }

    /// The observer whose eye this rig's window is made from.
    pub fn observer(&self) -> Option<Entity> {
        self.observer
    }

    /// The live room of the portal this rig serves.
    pub fn room(&self) -> ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance {
        self.room
    }

    /// The surface that samples this rig's capture.
    pub fn window(&self) -> Entity {
        self.cone
    }

    /// Give the capture image to the selected renderer. Start with a blank
    /// image if a different renderer filled the previous one.
    pub fn set_spatial_output(
        &mut self,
        spatial: bool,
        target: &mut ImageRenderTarget,
        images: &mut Assets<Image>,
        materials: &mut Assets<PortalClipMaterial>,
    ) {
        if self.spatial_output.replace(spatial).is_some_and(|previous| previous != spatial) {
            target.handle = capture_image(images, self.target_size);
            if let Some(mut material) = materials.get_mut(&self.material) {
                material.color_texture = target.handle.clone();
            }
        }
    }

    /// Map a render-space view ray through the aperture path.
    pub fn map_view_direction(&self, direction: Vec3) -> Vec3 {
        self.view_map.transform_vector3(direction)
    }

    /// Map the eye through the same path as the points on the window.
    pub fn map_view_eye(&self, eye: Vec3) -> Vec3 {
        self.view_map.transform_point3(eye)
    }

    /// The exit point and inward normal in render space.
    pub fn exit_plane(&self) -> Vec4 {
        self.exit_plane
    }

    /// Whether this rig serves `portal` of live room `room`.
    pub fn serves(
        &self,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        channel: PortalChannel,
    ) -> bool {
        self.room == room && self.channel == channel
    }

    /// Private `RenderLayers` index for parallax sprites that should render
    /// only into this rig's capture texture.
    pub fn parallax_layer(&self) -> usize {
        PrivateCameraLayer::PortalBackdrop.at(self.backdrop_slot)
    }

    /// Sticky pairwise pane-dominance winner (see `mesh::pane_z`): true when
    /// this portal's pane — and its identifying frame — draw on top of the
    /// partner's. The portal frame overlay reuses this so the frame you are
    /// in front of stays whole while the far frame hides behind the glass,
    /// with the same hysteresis (no flicker at the material midpoint).
    pub fn pane_dominant(&self) -> bool {
        self.pane_dominant
    }

    /// Render-space viewpoint for the rig's parallax copies: the host camera
    /// centre mapped through the portal pair. The capture camera's own transform
    /// is wrong here, because the framing policy chooses its centre (for example
    /// a tight cone-rect frame).
    pub fn parallax_anchor(&self) -> Vec2 {
        self.parallax_anchor
    }

    /// Width and height of the full mapped view along the world axes.
    pub fn parallax_visible_view(&self) -> Option<Vec2> {
        self.parallax_view.map(geometry::CaptureCameraFrame::world_extent)
    }

    /// Height of the full mapped view along its own vertical axis.
    pub fn parallax_view_height(&self) -> Option<f32> {
        self.parallax_view.map(|view| view.size.y)
    }
}

/// Physical screen pixels the main camera spends per world pixel — the density
/// a "pixel-perfect" capture must match, or the window reads blurrier than the
/// world around it. With no window (a host that draws to a texture: a capture
/// tool, a stream) it is the size of the main camera's own target. Falls back
/// to 1.0 when neither is known, or the host view is not (headless, first
/// frame).
#[derive(bevy::ecs::system::SystemParam)]
pub struct GameplayScreenDensity<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    presentation: Option<Res<'w, ResolvedGameplayPresentation>>,
    cameras: Query<
        'w,
        's,
        &'static Camera,
        (
            With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>,
            // Disjoint from the capture rigs' cameras, which the same system
            // writes.
            Without<PortalViewRig>,
        ),
    >,
}

impl GameplayScreenDensity<'_, '_> {
    /// Per axis: a view whose aspect is not its viewport's has two densities,
    /// and a capture with one would be resampled on the other axis.
    fn texels_per_world(&self, host_view: Option<&PortalCameraContinuityHostView>) -> Vec2 {
        let Some(view) =
            host_view.filter(|v| v.initialized && v.visible_view.x >= 1.0 && v.visible_view.y >= 1.0)
        else {
            return Vec2::ONE;
        };
        let physical = match self.windows.single() {
            Ok(window) => {
                let logical = self
                    .presentation
                    .as_deref()
                    .map(|presentation| presentation.gameplay_rect.size())
                    .unwrap_or_else(|| Vec2::new(window.width(), window.height()));
                logical * window.scale_factor().max(f32::EPSILON)
            }
            // No window: the pixels of the target the main camera draws to.
            Err(_) => match self.cameras.iter().find_map(|camera| camera.physical_viewport_size()) {
                Some(size) => size.as_vec2(),
                None => return Vec2::ONE,
            },
        };
        // Below 1.0 too: a view zoomed out past one pixel a world unit has
        // fewer pixels than units, and a capture with more is resampled.
        limit_capture_density(physical / view.visible_view)
    }
}

fn limit_capture_density(density: Vec2) -> Vec2 {
    density.clamp(Vec2::splat(0.05), Vec2::splat(4.0))
}

/// How far past the viewer's own extent a portal still counts as "at the seam"
/// for capture priority (world px).
const PORTAL_SEAM_REACH: f32 = 64.0;

/// A portal is "at the seam" when the viewer is within its reach of the
/// aperture. Such a portal (and, on a thin wall, its partner) is always
/// captured, past the tier's cap on windows: a window missing at the opening
/// being crossed is the most visible flicker. Away from portals the ordinary
/// budget applies.
fn portal_at_seam(viewer: Option<&PortalViewer>, portal_pos: Vec2) -> bool {
    viewer
        .filter(|v| v.present)
        .is_some_and(|v| v.eye.distance(portal_pos) <= v.half_size.length() + PORTAL_SEAM_REACH)
}

/// The rect of the world a window is clipped to: what the observer's camera
/// shows, turned with it when it rolls, or the whole room with no sample.
fn portal_window_view(
    frame: &PortalWorldFrame,
    host_view: Option<&PortalCameraContinuityHostView>,
) -> geometry::CaptureCameraFrame {
    host_window_frame(host_view).unwrap_or_else(|| geometry::CaptureCameraFrame::aligned(Vec2::ZERO, frame.size))
}

fn host_window_frame(host_view: Option<&PortalCameraContinuityHostView>) -> Option<geometry::CaptureCameraFrame> {
    let view = host_view.filter(|view| view.initialized && view.visible_view.cmpge(Vec2::ONE).all())?;
    Some(geometry::CaptureCameraFrame {
        center: view.current_center_world,
        size: view.visible_view,
        axis: view.view_axis(),
        shown: view.visible_view,
    })
}

/// How fast a window's drawn area may change, in views per second: it opens
/// over at least a few tenths of a second, never in a frame (measured: an
/// ease in shape alone still grew one by a quarter of the view per frame).
const MAX_WINDOW_AREA_RATE: f32 = 2.5;

/// The window `shape` draws through `enter`, clipped to the view, as a
/// fraction of the view.
fn drawn_area(
    shape: WindowShape,
    enter: &PortalAperture,
    exit: &PortalAperture,
    convention: ambition_portal2d::pieces::MapConvention,
    view: geometry::CaptureCameraFrame,
) -> f32 {
    if shape.is_shut() {
        return 0.0;
    }
    let quad = shape.cone(enter, exit, convention).entry_quad;
    polygon_area(&view.clip(&quad)) / view.area().max(1.0)
}

/// `shown` eased toward `want` by `step`, held so its drawn area changes by
/// no more than [`MAX_WINDOW_AREA_RATE`] over `dt`.
#[allow(clippy::too_many_arguments)]
fn ease_window(
    shown: WindowShape,
    want: WindowShape,
    step: f32,
    dt: f32,
    enter: &PortalAperture,
    exit: &PortalAperture,
    convention: ambition_portal2d::pieces::MapConvention,
    view: geometry::CaptureCameraFrame,
) -> WindowShape {
    let area = |shape| drawn_area(shape, enter, exit, convention, view);
    let limit = MAX_WINDOW_AREA_RATE * dt;
    let from = area(shown);
    let full = shown.eased_toward(want, step);
    if (area(full) - from).abs() <= limit {
        return full;
    }
    let (mut lo, mut hi) = (0.0_f32, step);
    for _ in 0..10 {
        let mid = (lo + hi) * 0.5;
        if (area(shown.eased_toward(want, mid)) - from).abs() <= limit {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    shown.eased_toward(want, lo)
}

/// The area of a simple polygon (shoelace).
fn polygon_area(poly: &[Vec2]) -> f32 {
    let n = poly.len();
    (0..n).map(|i| poly[i].perp_dot(poly[(i + 1) % n])).sum::<f32>().abs() * 0.5
}

/// The mean of a polygon's vertices.
fn polygon_mean(poly: &[Vec2]) -> Vec2 {
    poly.iter().copied().sum::<Vec2>() / poly.len().max(1) as f32
}

fn portal_capture_camera_frame(
    config: &PortalViewConeConfig,
    host_view: Option<&PortalCameraContinuityHostView>,
    enter: &PortalAperture,
    exit: &PortalAperture,
    convention: ambition_portal2d::pieces::MapConvention,
) -> Option<geometry::CaptureCameraFrame> {
    mapped_camera_frame(host_window_frame(host_view), enter, exit, convention)
        .filter(|_| config.capture_camera_mode == PortalCaptureCameraMode::MappedCameraSnapshot)
}

fn mapped_camera_frame(
    view: Option<geometry::CaptureCameraFrame>,
    enter: &PortalAperture,
    exit: &PortalAperture,
    convention: ambition_portal2d::pieces::MapConvention,
) -> Option<geometry::CaptureCameraFrame> {
    let view = view?;
    // Map the whole host-view rect, not only its centre: a 90° pair rotates
    // the viewport and swaps width and height. With the unrotated size, mapped
    // cone vertices fell outside the capture rect and the window smeared.
    // `map_aabb` is exact for cardinal portals, and the mesh's entry polygon is
    // clipped to this same host rect, so every mapped vertex lands inside.
    //
    // The map turns the view's rect (a portal on a slope, or on a platform
    // that turns, by any angle): the capture camera turns with it, so it
    // frames the view's rect exactly and its texture is the view's size at
    // every angle. A box around the turned rect changed size with the angle,
    // and the texture was made again each frame.
    //
    // A scaling pair maps the view's rect to one the pair's scale times as
    // large: a window into a smaller exit shows the far side magnified, so the
    // far mouth's ends meet the near mouth's.
    let center = ambition_portal2d::pieces::map_through(view.center, enter, exit, convention);
    // A rolled view's rect is turned: its own `+x` is mapped.
    let axis = ambition_portal2d::pieces::portal_map_vec(view.axis, enter.frame.normal, exit.frame.normal, convention)
        .normalize_or(Vec2::X);
    let size = view.size * ambition_portal2d::pieces::scale_through(enter, exit);
    Some(geometry::CaptureCameraFrame { center, size, axis, shown: view.size })
}

fn render_view_map(
    frame: &crate::PortalWorldFrame,
    enter: &PortalAperture,
    exit: &PortalAperture,
    convention: ambition_portal2d::pieces::MapConvention,
) -> Affine3A {
    let render_y = Vec2::new(1.0, -1.0);
    let map = |axis| {
        ambition_portal2d::pieces::portal_map_vec(
            axis * render_y, enter.frame.normal, exit.frame.normal, convention,
        ) * render_y
    };
    let scale = ambition_portal2d::pieces::scale_through(enter, exit);
    let origin = ambition_portal2d::pieces::map_through(frame.size * 0.5, enter, exit, convention);
    Affine3A::from_mat3_translation(
        Mat3::from_cols(map(Vec2::X).extend(0.0), map(Vec2::Y).extend(0.0), Vec3::Z) * scale,
        frame.to_render(origin, 0.0),
    )
}

pub(super) mod first_capture;
mod geometry;
mod mesh;

// The debug overlay and text/PNG dump live in `debug.rs`, re-exported so
// `view_cones::<item>` paths stay valid.
mod debug;
pub use debug::*;
use geometry::{eased_blend, takes_over,
    aperture_los_rays, aperture_visibility_fraction, capture_dims, compute_cone, cone_render,
    inset_viewer_corners, visibility_route_summary, ApertureLosRay, ConeRender, RebuildKey,
    WindowShape,
};
pub(crate) use mesh::pane_dominance;
use mesh::{apply_mesh, make_mesh, pane_z, placeholder_mesh, smooth01};

/// Maintain + update one rig per placed portal with a placed partner: spawn
/// missing, despawn stale, and update every live rig's geometry in place each
/// frame (the viewer moves, so the cone changes continuously).
///
/// When [`crate::PortalEffectSelection`] is not on `ViewCones`, every rig is
/// DESPAWNED (cameras included) rather than hidden, so an A/B profile against
/// the other effects measures the true cost of the capture passes.
/// The asset stores the cone rig writes, grouped to stay inside Bevy's
/// sixteen-parameter limit.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ConeRigAssets<'w> {
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<PortalClipMaterial>>,
}

fn capture_image(images: &mut Assets<Image>, size: UVec2) -> Handle<Image> {
    let mut target = Image::new_uninit(
        Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
        TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, default(),
    );
    target.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
    images.add(target)
}

/// Prepare the opaque window pipeline before the first capture.
pub(crate) fn warm_the_window_material(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PortalClipMaterial>>,
) {
    commands.spawn((
        PreparedPlanarMesh {
            mesh: meshes.add(placeholder_mesh()),
            material: materials.add(PortalClipMaterial::window(
                Color::WHITE, Handle::default(), Vec3::ZERO,
            )),
        },
        bevy::camera::visibility::NoFrustumCulling,
        Name::new("Portal window material warm-up"),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync_portal_view_cones(
    mut commands: Commands,
    selection: Res<crate::PortalEffectSelection>,
    view_cones: PortalViewCones,
    quality: Res<PortalCaptureQualityBudget>,
    viewers: Option<Res<PortalViewers>>,
    frames: crate::PortalFrames,
    observer_views: Option<Res<PortalObserverViews>>,
    mut assets: ConeRigAssets,
    time: Res<Time>,
    portals: Query<(Entity, &PlacedPortal)>,
    held: Query<(), With<ambition_portal2d::extension::HeldPortalOf>>,
    presented_time: Option<Res<crate::PortalPresentedTime>>,
    mut rigs: Query<(
        Entity,
        &mut PortalViewRig,
        &mut Transform,
        &mut Projection,
        &mut Camera,
        &mut RenderTarget,
        &mut RenderLayers,
    ), Without<NestedPortalCapture>>,
    nested_rigs: Query<&PortalViewRig, With<NestedPortalCapture>>,
    mut cones: Query<&mut Transform, (With<PortalConeMesh>, Without<PortalViewRig>)>,
    screen_density: GameplayScreenDensity,
) {
    let (images, meshes, materials) = (
        &mut *assets.images,
        &mut *assets.meshes,
        &mut *assets.materials,
    );
    let config = view_cones.config();
    let config: &PortalViewConeConfig = &config;
    if selection.active != crate::PortalVisualEffect::ViewCones {
        for (entity, rig, ..) in &rigs {
            retire_rig(&mut commands, entity, rig);
        }
        return;
    }
    // A window is what an eye sees through a portal of its own live room, so
    // each live room that has an eye has its rigs, in that room's frame, and
    // a live room with no eye has none.
    // Each window at the time bodies are drawn (`PortalPresentedTime`).
    let presented = crate::presented_portals(portals.iter(), presented_time.as_deref());
    // The portals a body holds in the open: a window of one is a funnel as far
    // as its viewer is not through it (`geometry::share_through`).
    let held_at = |portal: &PlacedPortal| {
        presented.iter().any(|(entity, placed)| placed.channel == portal.channel && placed.pos == portal.pos && held.contains(*entity))
    };
    let by_room = frames.portals_by_room(presented.iter().map(|(entity, portal)| (*entity, portal)));
    let effective = effective_portal_capture_budget(&config, &quality);
    let mut eyes: Vec<RoomEye> = Vec::new();
    for viewer in viewers.iter().flat_map(|viewers| viewers.iter()) {
        let Some(placement) = frames.in_room(viewer.room) else {
            continue;
        };
        // Each room's windows take that room's rule (portal R6/PV1): with two
        // rooms live, one room's game may turn them off and the other's on.
        let room_config = view_cones.config_in(placement.room);
        if room_config.mode == PortalViewConeMode::Off {
            continue;
        }
        let host_view = observer_views.as_deref().and_then(|views| views.of(viewer.observer));
        let window = observer_views.as_deref().and_then(|views| views.window_of(viewer.observer));
        let mapped_from = window.map(|window| geometry::CaptureCameraFrame {
            center: window.center_world,
            size: window.visible_view,
            axis: window.axis,
            shown: window.visible_view,
        }).or_else(|| host_window_frame(host_view));
        let view = mapped_from.unwrap_or_else(|| geometry::CaptureCameraFrame::aligned(Vec2::ZERO, placement.frame.size));
        let screen_scale = window.map_or_else(
            || screen_density.texels_per_world(host_view),
            |window| limit_capture_density(window.texels_per_world),
        );
        eyes.push(RoomEye {
            config: room_config,
            placement,
            room_band: frames.band(placement.room),
            all: by_room.in_room(Some(placement.room)).to_vec(),
            viewer,
            mapped_from,
            view,
            screen_scale,
        });
    }
    if eyes.is_empty() {
        for (entity, rig, ..) in &rigs {
            retire_rig(&mut commands, entity, rig);
        }
        return;
    }
    let now_s = time.elapsed_secs();
    // Every window that wants a capture this frame, existing or new, ranked
    // once (portal R7): a far window kept from last frame does not take the
    // budget before a nearer new one can compete. Seam first, then nearest,
    // then channel slot, then a stable tie.
    let mut wanting: Vec<(bool, f32, usize, bool, Option<Entity>, RigKey)> = Vec::new();

    // The blend each window had, before this frame changes it: a window that
    // takes its viewer from its partner goes on from the partner's blend, and
    // a rig that is built again goes on from its own.
    type RigKey = (ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, Option<Entity>, PortalChannel);
    let before: Vec<(RigKey, f32)> =
        rigs.iter().map(|(_, rig, ..)| ((rig.room, rig.observer, rig.channel), rig.blend)).collect();
    let blend_before = |key: RigKey| before.iter().find(|(k, _)| *k == key).map_or(0.0, |(_, blend)| *blend);
    // The eye a rig's window is made from: its room's eye of its observer.
    let eye_of = |room, observer: Option<Entity>| {
        eyes.iter().find(|eye| eye.placement.room == room && eye.viewer.observer == observer)
    };
    // A room with the eyes of several observers keeps each window to its own.
    let shared_room = |room| eyes.iter().filter(|eye| eye.placement.room == room).count() > 1;
    let step = (config.blend_rate * time.delta_secs()).clamp(0.0, 1.0);

    // First pass: update each live rig in place, or despawn it if its pair is
    // gone / it needs a full rebuild.
    let mut served: Vec<RigKey> = Vec::new();
    // The windows that want a capture, and what applying it needs.
    let mut deferred = Vec::new();
    // Rigs are offered the capture budget in a fixed order, not the query's:
    // a window at the seam being crossed first, then the nearest to its eye,
    // then by channel slot.
    let mut order: Vec<(Entity, bool, f32, usize)> = rigs
        .iter()
        .map(|(entity, rig, ..)| {
            let eye = eye_of(rig.room, rig.observer);
            let portal = eye.and_then(|eye| eye.all.iter().find(|p| p.channel == rig.channel));
            let partner = eye.zip(portal).and_then(|(eye, p)| find_portal(&eye.all, p.channel.partner()));
            let (seam, distance) = match (eye, portal) {
                (Some(eye), Some(portal)) => (
                    portal_at_seam(Some(eye.viewer), portal.pos)
                        || partner.is_some_and(|partner| portal_at_seam(Some(eye.viewer), partner.pos)),
                    eye.viewer.eye.distance(portal.pos),
                ),
                _ => (false, f32::INFINITY),
            };
            (entity, seam, distance, portal_channel_render_slot(rig.channel))
        })
        .collect();
    order.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.total_cmp(&b.2)).then(a.3.cmp(&b.3)).then(a.0.cmp(&b.0)));
    for (entity, ..) in order {
        let Ok((entity, mut rig, _, _, mut cam, _, mut layers)) = rigs.get_mut(entity) else {
            continue;
        };
        let Some(eye) = eye_of(rig.room, rig.observer) else {
            retire_rig(&mut commands, entity, &rig);
            continue;
        };
        let drawn_for = rig.observer.filter(|_| shared_room(rig.room));
        if drawn_for != rig.drawn_for {
            match drawn_for {
                Some(observer) => commands.entity(rig.cone).insert(PortalWindowFor(observer)),
                None => commands.entity(rig.cone).remove::<PortalWindowFor>(),
            };
            rig.drawn_for = drawn_for;
        }
        let RoomEye { placement: _, room_band, all, viewer, mapped_from, view, screen_scale, .. } = eye;
        let (room_band, mapped_from, view, screen_scale) = (*room_band, *mapped_from, *view, *screen_scale);
        let viewer = Some(*viewer);
        let frame = eye.placement.frame;
        // A room with no size yet: leave its rigs as they are.
        if frame.size == Vec2::ZERO {
            served.push((rig.room, rig.observer, rig.channel));
            continue;
        }
        let portal = all.iter().find(|p| p.channel == rig.channel).cloned();
        let partner = portal
            .as_ref()
            .and_then(|p| find_portal(all, p.channel.partner()));
        let (Some(portal), Some(partner)) = (portal, partner) else {
            retire_rig(&mut commands, entity, &rig);
            continue;
        };
        let (enter, exit) = (portal.aperture(), partner.aperture());
        // The map of this pair's connection: the one bodies cross by.
        let convention = portal.convention;
        rig.view_map = render_view_map(&frame, &enter, &exit, convention);
        let mapped_view = mapped_camera_frame(mapped_from, &enter, &exit, convention);
        let capture_frame = mapped_view.filter(|_| {
            config.capture_camera_mode == PortalCaptureCameraMode::MappedCameraSnapshot
        });
        let rebuild = RebuildKey {
            world_size: frame.size,
            tex: capture_dims(
                &effective,
                &config,
                frame.size,
                partner.normal,
                capture_frame,
                screen_scale,
            ),
        };
        if rig.rebuild != rebuild {
            retire_rig(&mut commands, entity, &rig);
            continue;
        }
        served.push((rig.room, rig.observer, rig.channel));
        layers.set_if_neq(capture_render_layers(rig.parallax_layer(), room_band));

        let plan = compute_cone(&portal, &partner, &eye.config, viewer, frame.size, convention);
        // Which pane of the pair the viewer is in front of, before the window
        // can close: a closed window is still the near one or the far one, and
        // the portal's frame is drawn over or under the glass by this answer.
        // A window that closed when the viewer crossed kept its old answer,
        // and its frame was drawn over its partner's glass.
        let (z, pane_dominant) =
            pane_z(&config, viewer, &portal, &partner, Some(rig.pane_dominant));
        rig.pane_dominant = pane_dominant;
        // Temporal approach to the visibility fraction, smoothstep-shaped: a
        // window opens with an ease and closes with one.
        // A window that takes its viewer from its partner goes on from the
        // partner's blend.
        let taken_over = if viewer.is_some_and(|viewer| takes_over(viewer, portal.channel, &partner)) {
            blend_before((rig.room, rig.observer, rig.channel.partner()))
        } else {
            0.0
        };
        rig.blend = eased_blend(rig.blend, &plan, taken_over, step);
        // The shape the window is drawn with eases toward the plan's, in the
        // portal's own frame ([`WindowShape`]); a closed plan eases it shut
        // into the aperture. A crossing hands the window to its partner at
        // once (the cut), and the partner that takes it starts where it was.
        let reach = view.size.length();
        let want = if plan.target > 0.0 && rig.blend > 0.0 {
            WindowShape::of(
                &blend_cones(&plan.min, &plan.wedge, smooth01(rig.blend), &enter, &exit, convention),
                &enter,
                reach,
            )
        } else {
            WindowShape::SHUT
        };
        let whole = want;
        let through = held_at(&portal).then(|| viewer.map_or(0.0, |viewer| geometry::share_through(viewer, &enter)));
        let want = if through.is_some() { want.funnelled(enter.half_length) } else { want };
        rig.shown = if plan.cut {
            WindowShape::SHUT
        } else if rig.shown.is_shut() && taken_over > 0.0 {
            want
        } else {
            ease_window(rig.shown, want, step, time.delta_secs(), &enter, &exit, convention, view)
        };
        if rig.shown.is_shut() {
            rig.shown = WindowShape::SHUT;
            bevy::log::debug!(
                target: "ambition_portal::cone_trace",
                "cone t={:.4} ch={} blend=0.0000 target={:.4} area=0.00000 x=0.0 y=0.0 cut={}",
                now_s,
                rig.channel.name(),
                plan.target,
                u8::from(plan.cut)
            );
            cam.is_active = false;
            if std::mem::take(&mut rig.drawn) {
                shut_window_mesh(meshes, &rig.mesh);
            }
            continue;
        }
        // Drawn flush with the face as the viewer reaches the opening, by
        // where it is (`flush_with_the_face`), as far as the window is open.
        let opened = if plan.target > 0.0 { (rig.blend / plan.target).clamp(0.0, 1.0) } else { 0.0 };
        let drawn = through.map_or(rig.shown, |through| rig.shown.eased_toward(whole, through));
        let cone = drawn.flushed(plan.flush * opened * through.unwrap_or(1.0), reach).cone(&enter, &exit, convention);
        let render = cone_render(
            &cone,
            &enter,
            &exit,
            &frame,
            &config,
            view,
            z,
            capture_frame,
            convention,
        );
        // A measurement trace (`RUST_LOG=ambition_portal::cone_trace=debug`,
        // read by `scripts/measure/portal_cone_trace.py`): each window's drawn area,
        // as a fraction of the view, and where it is, each frame.
        if bevy::log::tracing::enabled!(target: "ambition_portal::cone_trace", bevy::log::Level::DEBUG) {
            let view_area = view.area().max(1.0);
            let (area, at) = render.as_ref().map_or((0.0, Vec2::ZERO), |r| {
                (polygon_area(&r.entry_poly_world) / view_area, polygon_mean(&r.entry_poly_world))
            });
            bevy::log::debug!(
                target: "ambition_portal::cone_trace",
                "cone t={:.4} ch={} blend={:.4} target={:.4} area={:.5} x={:.1} y={:.1} cut={} view={:.1},{:.1}",
                now_s,
                rig.channel.name(),
                rig.blend,
                plan.target,
                area,
                at.x,
                at.y,
                u8::from(plan.cut),
                view.center.x,
                view.center.y
            );
        }
        match render {
            Some(r) => {
                // An open window is captured every frame (see
                // `PortalCaptureQualityBudget`), as far as the tier has
                // captures; the portal (or its partner) you are crossing
                // always is, past the cap. Which windows those are is decided
                // below, with the new windows among them.
                let at_seam =
                    portal_at_seam(viewer, portal.pos) || portal_at_seam(viewer, partner.pos);
                let distance = viewer.map_or(f32::INFINITY, |viewer| viewer.eye.distance(portal.pos));
                let key = (rig.room, rig.observer, rig.channel);
                wanting.push((at_seam, distance, portal_channel_render_slot(rig.channel), false, Some(entity), key));
                deferred.push((entity, r, rebuild.tex, capture_frame.is_some(), frame, mapped_view, exit));
            }
            None => {
                // Occluded / behind the surface: stop capturing and draw nothing.
                cam.is_active = false;
                if std::mem::take(&mut rig.drawn) {
                    shut_window_mesh(meshes, &rig.mesh);
                }
            }
        }
    }

    // Second pass: prepare rigs for desired pairs not yet served, room by room;
    // they are spawned once the budget is ranked with the live rigs.
    let mut fresh = Vec::new();
    for eye in &eyes {
    let RoomEye { placement, room_band, all, viewer, mapped_from, view, screen_scale, .. } = eye;
    let (room_band, mapped_from, view, screen_scale) = (*room_band, *mapped_from, *view, *screen_scale);
    let viewer = Some(*viewer);
    let frame = placement.frame;
    if frame.size == Vec2::ZERO {
        continue;
    }
    for portal in all.iter() {
        let Some(partner) = find_portal(all, portal.channel.partner()) else {
            continue;
        };
        if served.contains(&(placement.room, viewer.and_then(|viewer| viewer.observer), portal.channel)) {
            continue;
        }
        let (enter, exit) = (portal.aperture(), partner.aperture());
        let convention = portal.convention;
        let mapped_view = mapped_camera_frame(mapped_from, &enter, &exit, convention);
        let capture_frame = mapped_view.filter(|_| {
            config.capture_camera_mode == PortalCaptureCameraMode::MappedCameraSnapshot
        });
        let rebuild = RebuildKey {
            world_size: frame.size,
            tex: capture_dims(
                &effective,
                &config,
                frame.size,
                partner.normal,
                capture_frame,
                screen_scale,
            ),
        };
        let plan = compute_cone(portal, &partner, &eye.config, viewer, frame.size, convention);
        // A rig that is built again goes on from the blend it had. A window
        // that is new opens with the ease, from nothing or from its partner.
        let taken_over = if viewer.is_some_and(|viewer| takes_over(viewer, portal.channel, &partner)) {
            blend_before((placement.room, viewer.and_then(|viewer| viewer.observer), portal.channel.partner()))
        } else {
            0.0
        };
        let observer = viewer.and_then(|viewer| viewer.observer);
        let blend = eased_blend(blend_before((placement.room, observer, portal.channel)), &plan, taken_over, step);
        let reach = view.size.length();
        let want = if plan.target > 0.0 && blend > 0.0 {
            WindowShape::of(
                &blend_cones(&plan.min, &plan.wedge, smooth01(blend), &enter, &exit, convention),
                &enter,
                reach,
            )
        } else {
            WindowShape::SHUT
        };
        let whole = want;
        let through = held_at(portal).then(|| viewer.map_or(0.0, |viewer| geometry::share_through(viewer, &enter)));
        let want = if through.is_some() { want.funnelled(enter.half_length) } else { want };
        // A new window opens out of its aperture; one that takes its viewer
        // from its partner starts where the partner was.
        let shown = if taken_over > 0.0 {
            want
        } else {
            ease_window(WindowShape::SHUT, want, step, time.delta_secs(), &enter, &exit, convention, view)
        };
        let opened = if plan.target > 0.0 { (blend / plan.target).clamp(0.0, 1.0) } else { 0.0 };
        let drawn = through.map_or(shown, |through| shown.eased_toward(whole, through));
        let flush = plan.flush * opened * through.unwrap_or(1.0);
        let cone = (!shown.is_shut()).then(|| drawn.flushed(flush, reach).cone(&enter, &exit, convention));
        let (z, pane_dominant) = pane_z(&config, viewer, portal, &partner, None);
        let render = cone.as_ref().and_then(|cone| {
            cone_render(
                cone,
                &enter,
                &exit,
                &frame,
                &config,
                view,
                z,
                capture_frame,
                convention,
            )
        });
        let at_seam = portal_at_seam(viewer, portal.pos) || portal_at_seam(viewer, partner.pos);
        if render.is_some() {
            let distance = viewer.map_or(f32::INFINITY, |viewer| viewer.eye.distance(portal.pos));
            wanting.push((at_seam, distance, portal_channel_render_slot(portal.channel), true, None,
                (placement.room, observer, portal.channel)));
        }
        fresh.push((render, capture_frame, rebuild, exit, z, portal, placement, observer, frame, partner, room_band,
            mapped_view, blend, shown, pane_dominant));
    }
    }

    // The ranked windows take the budget: a window at a seam always, the
    // rest in order while captures remain.
    wanting.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2))
        .then(a.3.cmp(&b.3)).then(a.4.cmp(&b.4)).then(a.5.0.cmp(&b.5.0)).then(a.5.1.cmp(&b.5.1)));
    let mut captures = 0u32;
    let admitted: Vec<RigKey> = wanting.iter()
        .filter(|(seam, ..)| {
            let admit = *seam || captures < effective.max_active_captures;
            if admit { captures += 1; }
            admit
        })
        .map(|(.., key)| *key)
        .collect();
    for (entity, mut r, tex, crop, frame, mapped_view, exit) in deferred {
        let Ok((_, mut rig, mut cam_tf, mut proj, mut cam, mut target, _)) = rigs.get_mut(entity) else {
            continue;
        };
        {
                cam.is_active = admitted.contains(&(rig.room, rig.observer, rig.channel));
                let uncropped_center = r.capture.center;
                if cam.is_active {
                    let size = if crop {
                        r.crop_capture(tex, rig.target_size)
                    } else {
                        tex
                    };
                    rig.nested_seed = nested::Seed::from_render(effective.recursion_depth, &r, mapped_view, exit);
                    if size != rig.target_size {
                        let image = capture_image(images, size);
                        *target = RenderTarget::Image(ImageRenderTarget::from(image));
                        rig.target_size = size;
                        rig.spatial_output = None;
                    }
                    rig.captured = Some(r.capture);
                    cam_tf.translation = frame.to_render(r.capture.center, 0.0);
                    cam_tf.rotation = r.capture.render_rotation();
                    if let Projection::Orthographic(o) = &mut *proj {
                        o.scaling_mode = ScalingMode::Fixed {
                            width: r.capture.size.x,
                            height: r.capture.size.y,
                        };
                    }
                } else {
                    // Over the capture budget there is no current picture of
                    // this view: the window shows none (the rims still draw),
                    // never an older capture standing in for a live view.
                    if std::mem::take(&mut rig.drawn) {
                        shut_window_mesh(meshes, &rig.mesh);
                    }
                    continue;
                }
                if let Some(mut mesh) = meshes.get_mut(&rig.mesh) {
                    apply_mesh(&mut mesh, &r);
                    rig.drawn = true;
                }
                let anchor = mapped_view.map_or(uncropped_center, |view| view.center);
                rig.parallax_anchor = frame.to_render(anchor, 0.0).truncate();
                rig.parallax_view = mapped_view;
                rig.exit_plane = crate::clip_plane_render(&frame, exit.frame.origin, exit.frame.normal);
                if let RenderTarget::Image(image) = &*target {
                    let draw = PortalClipMaterial::window(
                        config.tint,
                        image.handle.clone(),
                        r.capture.visible_half(exit.frame.origin, exit.frame.normal),
                    );
                    if materials.get(&rig.material) != Some(&draw) {
                        materials.insert(rig.material.id(), draw).ok();
                    }
                }
                if let Ok(mut ctf) = cones.get_mut(rig.cone) {
                    ctf.translation = r.centroid;
                }
        }
    }

    // A rig that has not captured for a while lets its target go: only a
    // window that is captured holds one (V4). The image is removed, and the
    // material forgets it.
    for (_, mut rig, _, _, cam, mut target, _) in &mut rigs {
        if cam.is_active {
            rig.idle_secs = 0.0;
            continue;
        }
        rig.idle_secs += time.delta_secs();
        if rig.idle_secs < IDLE_TARGET_RELEASE_SECS || rig.target_size == UVec2::ZERO {
            continue;
        }
        if let RenderTarget::Image(image) = &*target {
            images.remove(image.handle.id());
        }
        *target = RenderTarget::None { size: UVec2::ONE };
        if let Some(mut material) = materials.get_mut(&rig.material) {
            material.color_texture = Handle::default();
        }
        rig.target_size = UVec2::ZERO;
        rig.spatial_output = None;
        rig.captured = None;
    }

    // Spawn the new rigs, each with the budget's answer.
    let mut free_backdrop_slots = None;
    for (mut render, capture_frame, rebuild, exit, z, portal, placement, observer, frame, partner, room_band,
        mapped_view, blend, shown, pane_dominant) in fresh
    {
        // A rig waits for its first capture before it draws a window.
        if !admitted.contains(&(placement.room, observer, portal.channel)) {
            render = None;
        }
        let target_size = render.as_mut().map_or(UVec2::ZERO, |r| {
            if capture_frame.is_some() {
                r.crop_capture(rebuild.tex, UVec2::ZERO)
            } else {
                rebuild.tex
            }
        });
        let image = render.as_ref().map(|_| capture_image(images, target_size));
        let mesh = meshes.add(match &render {
            Some(r) => make_mesh(r),
            None => placeholder_mesh(),
        });
        let visible_half = render.as_ref().map_or(Vec3::ZERO, |r| {
            r.capture.visible_half(exit.frame.origin, exit.frame.normal)
        });
        let material = materials.add(PortalClipMaterial::window(
            config.tint, image.clone().unwrap_or_default(), visible_half,
        ));
        let cone_tf = match &render {
            Some(r) => Transform::from_translation(r.centroid),
            None => Transform::from_translation(Vec3::new(0.0, 0.0, z)),
        };
        let cone_entity = commands
            .spawn((
                PreparedPlanarMesh { mesh: mesh.clone(), material: material.clone() },
                cone_tf,
                // Always visible: a shut window is a mesh with no area
                // ([`shut_window_mesh`]), never a hidden entity.
                Visibility::Inherited,
                PortalConeMesh,
                RenderLayers::layer(PORTAL_WINDOW_RENDER_LAYER),
                // The window is of this live room: only a camera that frames
                // the room draws it while two rooms are live.
                placement.stamp(),
                // The vertices are rewritten each frame, but Bevy computes a mesh
                // entity's culling Aabb only once. A stale Aabb (possibly the
                // degenerate placeholder) would cull a correct window. Never cull it.
                bevy::camera::visibility::NoFrustumCulling,
                Name::new(format!("Portal view window ({})", portal.channel.name())),
            ))
            .id();
        let drawn_for = observer.filter(|_| shared_room(placement.room));
        if let Some(observer) = drawn_for {
            commands.entity(cone_entity).insert(PortalWindowFor(observer));
        }
        let (cam_tf, scaling) = match &render {
            Some(r) => (
                Transform::from_translation(frame.to_render(r.capture.center, 0.0))
                    .with_rotation(r.capture.render_rotation()),
                ScalingMode::Fixed {
                    width: r.capture.size.x,
                    height: r.capture.size.y,
                },
            ),
            None => (
                Transform::default(),
                ScalingMode::Fixed {
                    width: 1.0,
                    height: 1.0,
                },
            ),
        };
        let active = render.is_some();
        // Commands release old rigs after this system. Keep their layers in
        // use until then.
        let backdrop_slot = free_backdrop_slots
            .get_or_insert_with(|| {
                let used: HashSet<_> = rigs.iter().map(|(_, rig, ..)| rig.backdrop_slot)
                    .chain(nested_rigs.iter().map(|rig| rig.backdrop_slot)).collect();
                (0..).filter(move |slot| !used.contains(slot))
            })
            .next()
            .expect("there is always a free backdrop slot");
        commands.spawn((
            Camera2d,
            Camera {
                order: nested::ROOT_CAMERA_ORDER,
                is_active: active,
                clear_color: ClearColorConfig::Custom(CAPTURE_CLEAR),
                ..default()
            },
            // A single-sampled target needs a single-sampled camera: a default
            // 4×-MSAA camera renders nothing into it.
            Msaa::Off,
            image.map_or(RenderTarget::None { size: UVec2::ONE }, |image| {
                RenderTarget::Image(ImageRenderTarget::from(image))
            }),
            capture_render_layers(
                PrivateCameraLayer::PortalBackdrop.at(backdrop_slot),
                room_band,
            ),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: scaling,
                ..OrthographicProjection::default_2d()
            }),
            cam_tf,
            PortalViewRig {
                room: placement.room,
                observer,
                drawn_for,
                channel: portal.channel,
                view_map: render_view_map(&frame, &portal.aperture(), &partner.aperture(), portal.convention),
                exit_plane: crate::clip_plane_render(&frame, exit.frame.origin, exit.frame.normal),
                nested_seed: render.as_ref().and_then(|r| nested::Seed::from_render(effective.recursion_depth, r, mapped_view, exit)),
                backdrop_slot,
                parallax_anchor: frame
                    .to_render(
                        mapped_view.map(|view| view.center)
                        .or_else(|| render.as_ref().map(|r| r.capture.center))
                        .unwrap_or(exit.frame.origin),
                        0.0,
                    )
                    .truncate(),
                parallax_view: mapped_view,
                rebuild,
                blend,
                shown,
                target_size,
                spatial_output: None,
                mesh,
                material,
                cone: cone_entity,
                captured: render.as_ref().map(|r| r.capture),
                pane_dominant,
                drawn: active,
                idle_secs: 0.0,
            },
            Name::new(format!("Portal view capture ({})", portal.channel.name())),
        ));
    }
}

/// Draw a shut window as a mesh with no area.
///
/// The window entity is never hidden. A hidden mesh entity that is shown
/// again is not drawn on the frame it is shown. A crossing opens the window
/// of the far end whole, on one frame, so a hidden window was absent for
/// that frame: the part of a body through the portal and the room behind it
/// were not drawn at the exit line.
fn shut_window_mesh(meshes: &mut Assets<Mesh>, mesh: &Handle<Mesh>) {
    if let Some(mut mesh) = meshes.get_mut(mesh) {
        let shut = placeholder_mesh();
        for attribute in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_UV_0] {
            if let Some(values) = shut.attribute(attribute) {
                mesh.insert_attribute(attribute, values.clone());
            }
        }
        if let Some(indices) = shut.indices() {
            mesh.insert_indices(indices.clone());
        }
    }
}

/// One live room that has an eye, and what its windows are made from.
struct RoomEye<'a> {
    /// The window configuration of the eye's room.
    config: std::borrow::Cow<'a, PortalViewConeConfig>,
    placement: crate::PortalPlacement,
    /// The render band of the room while two or more rooms are live.
    room_band: Option<usize>,
    /// The placed portals of the room.
    all: Vec<PlacedPortal>,
    viewer: &'a PortalViewer,
    /// The camera sample of the observer the eye is for.
    mapped_from: Option<geometry::CaptureCameraFrame>,
    /// What the observer's camera shows, the rect its windows are clipped to.
    view: geometry::CaptureCameraFrame,
    screen_scale: Vec2,
}

/// `Shift+F8` requests a portal view-cone dump. Plain F8 remains the gameplay
/// trace dump, so the two expensive diagnostics are explicit and independent.

#[cfg(test)]
mod rule_tests {
    use super::*;

    /// The room's rule changes only the mode. Every other field is the host's,
    /// and the host's configuration is never written.
    #[test]
    fn a_rooms_cone_rule_changes_only_the_mode_of_the_host_configuration() {
        use bevy::ecs::system::RunSystemOnce as _;

        fn live(world: &mut World) -> PortalViewConeConfig {
            world
                .run_system_once(|cones: PortalViewCones| cones.config().into_owned())
                .expect("the reader runs")
        }

        let hosts = PortalViewConeConfig {
            mode: PortalViewConeMode::Dynamic,
            dynamic_depth_close: 999.0,
            ..Default::default()
        };
        let mut world = World::new();
        world.insert_resource(hosts.clone());
        assert_eq!(live(&mut world), hosts, "with no rule the host's configuration stands");

        world.insert_resource(PortalViewConeRule(Some(PortalViewConeMode::Static)));
        assert_eq!(
            live(&mut world),
            PortalViewConeConfig {
                mode: PortalViewConeMode::Static,
                ..hosts.clone()
            },
            "the room's rule must change the mode and keep every other host field"
        );
        assert_eq!(
            world.resource::<PortalViewConeConfig>(),
            &hosts,
            "reading the rule wrote the host's configuration"
        );
    }
}

#[cfg(test)]
mod rig_tests;
