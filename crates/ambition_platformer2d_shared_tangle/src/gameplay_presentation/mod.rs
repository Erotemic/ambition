//! Gameplay presentation policy: where the gameplay camera renders on the
//! physical display, and where important subjects should stay inside it.
//!
//! Design of record: `docs/planning/triage/gameplay-presentation-profiles.md`.
//!
//! Four INDEPENDENT axes, deliberately not collapsed into one enum:
//!
//! 1. Viewport — where the gameplay camera renders ([`GameplayViewportPolicy`]);
//! 2. Framing — where subjects should remain inside it ([`SubjectFramingPolicy`]);
//! 3. Screen occupancy — what controls/HUD reserve ([`ScreenOccluder`]);
//! 4. Activation — which profile applies ([`PresentationEnvironment`]).
//!
//! Shared defense effects are authored beside those layout policies but remain
//! a separate concern: semantic defense causes are mapped to presentation cues
//! by the active route, never by the damage rule or a game-name branch.
//!
//! Everything here is pure: no windows, no rendering, no touch input, no game
//! content, no provider. The host resolves once per frame and every consumer
//! reads the single [`ResolvedGameplayPresentation`] — no camera, HUD, touch,
//! pointer, or transition system recalculates margins on its own.

use ambition_platformer2d_core as ae;
use bevy::prelude::{Component, Resource};

mod control_regions;
mod defense;
mod entrance;
mod glow;
mod hud;
mod hud_file;
mod presets;
mod resolve;

#[cfg(test)]
mod tests;

pub use defense::{
    ActiveDefensePresentationPolicy, DefenseCueCauses, DefensePresentationCatalog,
    DefensePresentationCues, DefensePresentationPolicy,
};
pub use entrance::ActorEntrance;
// A light about an actor, and the route's rule for which bodies wear one.
pub use glow::{ActivePlayerGlow, ActorGlow, CastsLight, GlowLayer, GlowLook, GlowPulse, LightBeam, PlayerGlowCatalog, PlayerLight};
pub use control_regions::{
    ControlAnchor, ControlFootprint, ControlFootprints, ControlPlacement, ControlPlacementPolicy,
    PlacedControl, ResolvedControlRegions,
};
// The DECLARED-HUD seam: a game says what its HUD reads, the engine never
// learns what any of it means. Pairs with `hud_region` below, which already
// owned WHERE a HUD may live.
pub use hud::{
    ActiveHudDeclaration, HudAudience, HudDeclaration, HudDeclarationCatalog, HudFace, HudFigure, HudReadout,
    HudKey, HudPlace, HudReadouts, HudResults, HudResultsRow, HudResultsWinner, HudSlotId, HudSlotSpec, HudStanding,
    NameplateTints,
};
pub use hud_file::{
    hex_color, HudFile, HudSeatView, HudSeats, HudShow, HudSource, HudSourceAppExt, HudSources, HudSubject, HudValue,
    HudValuesSet, HudWhose, BASIC_HUD, ENGINE_PICTURES, HUD_SCHEMA, MOST_PIPS,
};
pub use presets::profiles;
pub use resolve::{resolve_gameplay_presentation, GameplayPresentationInput};

/// This UI region hides the gameplay behind it with an opaque cover.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PresentationCover;

// ---------------------------------------------------------------------------
// Normalized screen geometry
// ---------------------------------------------------------------------------

/// Axis-aligned rectangle in screen pixels: origin at the display's top-left,
/// +Y downward. This is Bevy's window/cursor convention, and also Ambition's
/// world convention, which is why screen-space framing math needs no Y flip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    pub min: ae::Vec2,
    pub max: ae::Vec2,
}

impl ScreenRect {
    pub fn from_min_size(min: ae::Vec2, size: ae::Vec2) -> Self {
        Self {
            min,
            max: min + size.max(ae::Vec2::ZERO),
        }
    }

    pub fn from_corners(a: ae::Vec2, b: ae::Vec2) -> Self {
        Self {
            min: a.min(b),
            max: a.max(b),
        }
    }

    pub fn size(self) -> ae::Vec2 {
        (self.max - self.min).max(ae::Vec2::ZERO)
    }

    pub fn width(self) -> f32 {
        self.size().x
    }

    pub fn height(self) -> f32 {
        self.size().y
    }

    pub fn center(self) -> ae::Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn area(self) -> f32 {
        let size = self.size();
        size.x * size.y
    }

    pub fn is_empty(self) -> bool {
        self.max.x <= self.min.x || self.max.y <= self.min.y
    }

    pub fn contains(self, point: ae::Vec2) -> bool {
        point.x >= self.min.x
            && point.x <= self.max.x
            && point.y >= self.min.y
            && point.y <= self.max.y
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.min.x < other.max.x
            && other.min.x < self.max.x
            && self.min.y < other.max.y
            && other.min.y < self.max.y
    }

    /// Intersection, clamped so the result is never inverted.
    pub fn intersect(self, other: Self) -> Self {
        let min = self.min.max(other.min);
        let max = self.max.min(other.max).max(min);
        Self { min, max }
    }

    /// Shrink by per-side insets.
    ///
    /// Over-consuming insets collapse the affected axis to a point rather than
    /// swapping the corners — a swapped rect would read as a large valid area
    /// and silently pass an emptiness check. Callers decide whether to fall
    /// back on the collapse.
    pub fn inset(self, insets: ScreenInsets) -> Self {
        let min = self.min + ae::Vec2::new(insets.left, insets.top);
        let max = self.max - ae::Vec2::new(insets.right, insets.bottom);
        let midpoint = (min + max) * 0.5;
        Self {
            min: min.min(midpoint),
            max: max.max(midpoint),
        }
    }

    /// Express this rect as fractions of `outer`. A zero-sized `outer` yields
    /// [`NormalizedScreenRegion::FULL`].
    pub fn normalized_within(self, outer: Self) -> NormalizedScreenRegion {
        let size = outer.size();
        if size.x <= 0.0 || size.y <= 0.0 {
            return NormalizedScreenRegion::FULL;
        }
        NormalizedScreenRegion {
            min: (self.min - outer.min) / size,
            max: (self.max - outer.min) / size,
        }
    }
}

/// Fractions of a reference rectangle, origin top-left: `(0,0)..(1,1)` is the
/// whole rectangle. Normalized so a region authored once survives every
/// display size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalizedScreenRegion {
    pub min: ae::Vec2,
    pub max: ae::Vec2,
}

impl NormalizedScreenRegion {
    pub const FULL: Self = Self {
        min: ae::Vec2::ZERO,
        max: ae::Vec2::ONE,
    };

    pub fn new(min: ae::Vec2, max: ae::Vec2) -> Self {
        Self {
            min: min.min(max),
            max: min.max(max),
        }
    }

    /// A centered region inset by a fraction on each axis.
    pub fn centered_inset(x: f32, y: f32) -> Self {
        let x = x.clamp(0.0, 0.49);
        let y = y.clamp(0.0, 0.49);
        Self {
            min: ae::Vec2::new(x, y),
            max: ae::Vec2::new(1.0 - x, 1.0 - y),
        }
    }

    pub fn size(self) -> ae::Vec2 {
        (self.max - self.min).max(ae::Vec2::ZERO)
    }

    pub fn center(self) -> ae::Vec2 {
        (self.min + self.max) * 0.5
    }

    /// Project onto a concrete rectangle.
    pub fn resolve(self, outer: ScreenRect) -> ScreenRect {
        let size = outer.size();
        ScreenRect {
            min: outer.min + self.min * size,
            max: outer.min + self.max * size,
        }
    }

    /// Interpolate toward `other`. Used for framing hysteresis so controls
    /// appearing or disappearing do not step the camera.
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            min: self.min + (other.min - self.min) * t,
            max: self.max + (other.max - self.max) * t,
        }
    }
}

impl Default for NormalizedScreenRegion {
    fn default() -> Self {
        Self::FULL
    }
}

/// Per-side screen insets in pixels — platform safe area (notch, cutout,
/// gesture bar) or any other reserved border.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenInsets {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl ScreenInsets {
    pub const ZERO: Self = Self {
        left: 0.0,
        right: 0.0,
        top: 0.0,
        bottom: 0.0,
    };

    pub fn new(left: f32, right: f32, top: f32, bottom: f32) -> Self {
        Self {
            left: left.max(0.0),
            right: right.max(0.0),
            top: top.max(0.0),
            bottom: bottom.max(0.0),
        }
    }

    pub fn is_zero(self) -> bool {
        self == Self::ZERO
    }
}

/// Platform safe-area insets for the primary display.
///
/// The platform host supplies the insets in physical pixels. Use zero when
/// the platform supplies no insets.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplaySafeAreaInsets(pub ScreenInsets);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AspectRatio {
    pub width: f32,
    pub height: f32,
}

impl AspectRatio {
    pub const FOUR_THREE: Self = Self {
        width: 4.0,
        height: 3.0,
    };
    pub const SIXTEEN_NINE: Self = Self {
        width: 16.0,
        height: 9.0,
    };

    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(f32::EPSILON),
            height: height.max(f32::EPSILON),
        }
    }

    pub fn ratio(self) -> f32 {
        (self.width / self.height).max(f32::EPSILON)
    }
}

// ---------------------------------------------------------------------------
// Axis 1 — viewport
// ---------------------------------------------------------------------------

/// Where the gameplay camera renders on the physical display.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum GameplayViewportPolicy {
    /// Gameplay covers the whole device-safe display.
    #[default]
    FullBleed,
    /// Gameplay is fitted to a fixed aspect inside the device-safe display;
    /// the remainder becomes surround.
    FixedAspect {
        aspect: AspectRatio,
        fit: FixedAspectFit,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FixedAspectFit {
    #[default]
    Center,
    /// Pin to the top edge — leaves all vertical slack below, which is where
    /// thumbs are.
    Top,
    Bottom,
}

// ---------------------------------------------------------------------------
// Axis 2 — framing
// ---------------------------------------------------------------------------

/// Where important subjects should remain inside the gameplay viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SubjectFramingPolicy {
    /// Ordinary camera behavior: the existing follow/zoom/clamp policy alone.
    #[default]
    Normal,
    /// Soft-region framing against the authored region only.
    SoftSafeRegion(SoftFramingProfile),
    /// Soft-region framing, additionally reduced by active screen occupancy.
    OcclusionAware(SoftFramingProfile),
}

impl SubjectFramingPolicy {
    pub fn profile(self) -> Option<SoftFramingProfile> {
        match self {
            Self::Normal => None,
            Self::SoftSafeRegion(profile) | Self::OcclusionAware(profile) => Some(profile),
        }
    }

    pub fn consumes_occlusions(self) -> bool {
        matches!(self, Self::OcclusionAware(_))
    }
}

/// Tuning for soft subject framing.
///
/// The camera behaves normally while the subject stays inside the region; when
/// the subject's protected bounds cross an edge, only the correction needed to
/// return them is applied. That deadzone IS the softness — there is no separate
/// "correction strength" knob to fight the existing target easing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftFramingProfile {
    /// Authored subject-safe region, normalized within the gameplay rectangle.
    pub safe_region: NormalizedScreenRegion,
    /// Seconds of subject velocity folded into the protected bounds. Gives
    /// high-speed movement room ahead of itself without an asymmetric anchor.
    pub look_ahead_seconds: f32,
    /// Exponential rate at which the resolved region follows a change in
    /// occupancy. This is the hysteresis: controls appearing or disappearing
    /// must not twitch the camera.
    pub region_ease_hz: f32,
    /// Extra padding around the subject's body box, in gameplay-viewport
    /// pixels — held items, attack anticipation, large controlled bodies.
    pub subject_padding_px: ae::Vec2,
    /// The resolved region is never carved below this fraction of the gameplay
    /// rectangle. Prevents dense occupancy from collapsing framing to a point.
    pub min_region_fraction: ae::Vec2,
}

impl Default for SoftFramingProfile {
    fn default() -> Self {
        Self::platformer()
    }
}

impl SoftFramingProfile {
    /// General platformer framing: a generous central region, mild look-ahead.
    pub fn platformer() -> Self {
        Self {
            safe_region: NormalizedScreenRegion::centered_inset(0.18, 0.14),
            look_ahead_seconds: 0.12,
            region_ease_hz: 4.0,
            subject_padding_px: ae::Vec2::splat(24.0),
            min_region_fraction: ae::Vec2::new(0.25, 0.25),
        }
    }

    /// High-speed framing: a tighter vertical band and much stronger
    /// look-ahead, so a fast runner sees where it is going instead of where it
    /// has been.
    pub fn high_speed() -> Self {
        Self {
            safe_region: NormalizedScreenRegion::centered_inset(0.26, 0.16),
            look_ahead_seconds: 0.28,
            region_ease_hz: 3.0,
            subject_padding_px: ae::Vec2::new(36.0, 24.0),
            min_region_fraction: ae::Vec2::new(0.22, 0.25),
        }
    }
}

// ---------------------------------------------------------------------------
// Axis 3 — screen occupancy
// ---------------------------------------------------------------------------

/// A display corner (or the center) that a screen region anchors to.
///
/// Occupancy is anchored rather than normalized because on-screen controls are
/// authored as fixed-size touch targets at a fixed inset from a corner — a
/// thumbstick does not grow with the display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScreenAnchor {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

impl ScreenAnchor {
    /// Resolve a rectangle whose `offset_px` runs from the anchor toward the
    /// display interior.
    pub fn resolve_rect(
        self,
        display: ScreenRect,
        offset_px: ae::Vec2,
        size: ae::Vec2,
    ) -> ScreenRect {
        let size = size.max(ae::Vec2::ZERO);
        let min = match self {
            Self::TopLeft => display.min + offset_px,
            Self::TopRight => ae::Vec2::new(
                display.max.x - offset_px.x - size.x,
                display.min.y + offset_px.y,
            ),
            Self::BottomLeft => ae::Vec2::new(
                display.min.x + offset_px.x,
                display.max.y - offset_px.y - size.y,
            ),
            Self::BottomRight => ae::Vec2::new(
                display.max.x - offset_px.x - size.x,
                display.max.y - offset_px.y - size.y,
            ),
            Self::Center => display.center() - size * 0.5 + offset_px,
        };
        ScreenRect::from_min_size(min, size)
    }
}

/// What a reserved screen region is for.
///
/// Purpose exists so policy can distinguish "this hides the actor and matters"
/// from "this is chrome the participant can look past" WITHOUT the presentation
/// subsystem knowing which crate produced it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScreenOcclusionPurpose {
    #[default]
    VirtualMovementStick,
    VirtualActionCluster,
    ContextualAction,
    PersistentHud,
    SystemMenuControl,
    Dialogue,
}

impl ScreenOcclusionPurpose {
    /// Whether the controlled subject should be kept out of this region.
    ///
    /// Movement/action controls sit under a thumb for the whole session, so the
    /// actor must not live behind them. System menu chrome is small, cornered,
    /// and glanced at; dialogue already takes the camera's attention through
    /// its own presentation. Neither should shrink gameplay framing.
    pub fn reserves_subject_space(self) -> bool {
        match self {
            Self::VirtualMovementStick
            | Self::VirtualActionCluster
            | Self::ContextualAction
            | Self::PersistentHud => true,
            Self::SystemMenuControl | Self::Dialogue => false,
        }
    }

    /// Whether a READING panel — dialogue body, choice list, any block of text
    /// the player has to parse and tap — should be kept out of this region.
    ///
    /// It differs from the subject predicate in one place, and the difference is
    /// the point. `SystemMenuControl` does not shrink gameplay framing — it is
    /// small, cornered and glanced at — but it is exactly the corner Back button
    /// described. A camera can afford to ignore it; a paragraph cannot.
    ///
    /// `Dialogue` is false because it is the panel itself. Carving a region
    /// against its own occupancy is the placement-depends-on-occupancy-depends-on-
    /// placement loop `ResolvedControlRegions::occlusions` documents.
    pub fn reserves_reading_space(self) -> bool {
        match self {
            Self::VirtualMovementStick
            | Self::VirtualActionCluster
            | Self::ContextualAction
            | Self::PersistentHud
            | Self::SystemMenuControl => true,
            Self::Dialogue => false,
        }
    }
}

/// Where an occluder's rectangle comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OccluderGeometry {
    /// Derive it from this entity's own computed `bevy_ui` layout.
    ///
    /// The common case, and the reason this is the default: a producer tags the
    /// `Node` it already has and restates nothing. Moving, resizing,
    /// percentage sizing, parent constraints, safe-area reflow and compact
    /// fallback layouts are all picked up automatically, because the occupancy
    /// IS the layout rather than a second description of it.
    #[default]
    ComputedUi,
    /// An explicit rectangle in logical display pixels, for sources that
    /// genuinely have no `bevy_ui` node.
    Explicit(ScreenRect),
    /// A display-corner-anchored box, for non-UI sources that must track an
    /// edge.
    Anchored {
        anchor: ScreenAnchor,
        offset_px: ae::Vec2,
        size_px: ae::Vec2,
    },
}

/// Generic screen occupancy published by whatever draws over the display.
///
/// Producers tag their existing UI entities and publish nothing else — they do
/// not own camera policy, do not compute margins, and do not know which
/// framing profile is active:
///
/// ```ignore
/// commands.spawn((node, ScreenOccluder::action_controls()));
/// ```
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenOccluder {
    pub purpose: ScreenOcclusionPurpose,
    /// Breathing room added on every side when composing the safe region.
    pub padding_px: ae::Vec2,
    pub geometry: OccluderGeometry,
}

impl ScreenOccluder {
    /// Occupancy derived from this entity's computed UI layout.
    pub fn new(purpose: ScreenOcclusionPurpose) -> Self {
        Self {
            purpose,
            padding_px: ae::Vec2::ZERO,
            geometry: OccluderGeometry::ComputedUi,
        }
    }

    pub fn movement_stick() -> Self {
        Self::new(ScreenOcclusionPurpose::VirtualMovementStick)
    }

    pub fn action_controls() -> Self {
        Self::new(ScreenOcclusionPurpose::VirtualActionCluster)
    }

    pub fn contextual_action() -> Self {
        Self::new(ScreenOcclusionPurpose::ContextualAction)
    }

    pub fn hud() -> Self {
        Self::new(ScreenOcclusionPurpose::PersistentHud)
    }

    pub fn system_controls() -> Self {
        Self::new(ScreenOcclusionPurpose::SystemMenuControl)
    }

    pub fn dialogue() -> Self {
        Self::new(ScreenOcclusionPurpose::Dialogue)
    }

    /// An explicit rectangle, for a producer with no `bevy_ui` node.
    pub fn explicit(purpose: ScreenOcclusionPurpose, rect: ScreenRect) -> Self {
        Self {
            purpose,
            padding_px: ae::Vec2::ZERO,
            geometry: OccluderGeometry::Explicit(rect),
        }
    }

    /// A display-corner-anchored box, for a producer with no `bevy_ui` node.
    pub fn anchored(
        purpose: ScreenOcclusionPurpose,
        anchor: ScreenAnchor,
        offset_px: ae::Vec2,
        size_px: ae::Vec2,
    ) -> Self {
        Self {
            purpose,
            padding_px: ae::Vec2::ZERO,
            geometry: OccluderGeometry::Anchored {
                anchor,
                offset_px,
                size_px,
            },
        }
    }

    pub fn with_padding(mut self, padding_px: ae::Vec2) -> Self {
        self.padding_px = padding_px;
        self
    }

    /// Resolve the geometry this occluder owns itself. Returns `None` for
    /// [`OccluderGeometry::ComputedUi`], whose rectangle only the UI layout
    /// knows — the host supplies it via [`Self::from_rect`].
    pub fn self_resolved(self, display: ScreenRect) -> Option<ScreenOcclusion> {
        let rect = match self.geometry {
            OccluderGeometry::ComputedUi => return None,
            OccluderGeometry::Explicit(rect) => rect,
            OccluderGeometry::Anchored {
                anchor,
                offset_px,
                size_px,
            } => anchor.resolve_rect(display, offset_px, size_px),
        };
        Some(self.from_rect(rect))
    }

    /// Project a computed UI node into logical-pixel occupancy.
    ///
    /// `size_physical` and `transform` are in physical pixels; `inverse_scale`
    /// converts the result to logical pixels. The transform is affine, so all
    /// four local corners are transformed before taking the axis-aligned bounds.
    /// This is the shared projection authority for UI occlusion. Returns `None`
    /// for invalid scale or zero-area geometry.
    pub fn from_computed_ui(
        self,
        size_physical: ae::Vec2,
        transform: bevy::math::Affine2,
        inverse_scale: f32,
    ) -> Option<ScreenOcclusion> {
        if !inverse_scale.is_finite() || inverse_scale <= 0.0 {
            return None;
        }
        let half = size_physical * 0.5;
        if half.x <= 0.0 || half.y <= 0.0 {
            return None;
        }

        let mut min = ae::Vec2::splat(f32::INFINITY);
        let mut max = ae::Vec2::splat(f32::NEG_INFINITY);
        for corner in [
            ae::Vec2::new(-half.x, -half.y),
            ae::Vec2::new(half.x, -half.y),
            ae::Vec2::new(-half.x, half.y),
            ae::Vec2::new(half.x, half.y),
        ] {
            let point = transform.transform_point2(corner) * inverse_scale;
            min = min.min(point);
            max = max.max(point);
        }
        if !min.is_finite() || !max.is_finite() {
            return None;
        }

        let rect = ScreenRect { min, max };
        // A degenerate transform (zero scale, say) collapses the box; nothing
        // with no area occludes anything.
        if rect.is_empty() {
            return None;
        }
        Some(self.from_rect(rect))
    }

    /// Apply this occluder's purpose and padding to an already-known rect.
    pub fn from_rect(self, rect: ScreenRect) -> ScreenOcclusion {
        ScreenOcclusion {
            purpose: self.purpose,
            rect: ScreenRect {
                min: rect.min - self.padding_px,
                max: rect.max + self.padding_px,
            },
        }
    }
}

/// A resolved occupied region — the plain data the pure resolver consumes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenOcclusion {
    pub purpose: ScreenOcclusionPurpose,
    pub rect: ScreenRect,
}

// ---------------------------------------------------------------------------
// Axis 4 — activation
// ---------------------------------------------------------------------------

/// The stable presentation environment a profile is selected for.
///
/// Stable is the point. This must not follow the most recent input device: glyphs may
/// change the instant a gamepad is touched, but the gameplay viewport and camera framing hold
/// for the session (or until the participant changes the preference explicitly).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentationEnvironment {
    #[default]
    Desktop,
    /// Touch is the primary way this session is played: virtual controls
    /// occupy the display for its duration.
    TouchPrimary,
    /// Physically-attached controls on a small display (handhelds, Steam Deck).
    Handheld,
}

// ---------------------------------------------------------------------------
// Surround + HUD
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurroundPolicy {
    /// There is no surround (full-bleed), or the game wants none drawn.
    #[default]
    None,
    /// Plain bars.
    Solid,
    /// The game draws its own surround presentation.
    GameAuthored,
    /// Non-mechanical world continues into the surround. The gameplay
    /// rectangle stays the authoritative view.
    DecorativeWorldExtension,
}

/// Where HUD elements prefer to live.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudLayoutPolicy {
    #[default]
    OverGameplay,
    /// Use the surround when the viewport policy leaves any; fall back to
    /// overlaying gameplay when it does not.
    PreferSurround,
}

/// A named region of the display outside the gameplay rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundRegion {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NamedScreenRect {
    pub region: SurroundRegion,
    pub rect: ScreenRect,
}

// ---------------------------------------------------------------------------
// Profiles
// ---------------------------------------------------------------------------

/// One complete presentation policy: all four axes resolved for a single
/// environment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameplayPresentationProfile {
    pub viewport: GameplayViewportPolicy,
    pub framing: SubjectFramingPolicy,
    pub surround: SurroundPolicy,
    pub hud: HudLayoutPolicy,
    /// Whether on-screen controls should be kept out of the gameplay
    /// rectangle. Separate from [`Self::hud`] because a game may well want its
    /// score in the surround while its controls still overlay, or the reverse.
    pub controls: ControlPlacementPolicy,
}

/// The colour of the side of a portal's line that is away from the room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub enum PortalLineLook {
    /// The line has one colour. Its partner's is seen through the portal.
    #[default]
    Own,
    /// The colour of the partner portal: for a game with no windows, or one
    /// that wants each line to say where it leads.
    Partners,
}

/// sRGB and alpha, each from 0 to 1.
pub type Ink = [f32; 4];

/// A colour as an author writes it: `"#rrggbb"` or `"#rrggbbaa"`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hex(pub Ink);

impl Hex {
    /// The colour that `text` writes, or `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').filter(|digits| digits.is_ascii())?;
        let part = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok().map(|part| f32::from(part) / 255.0);
        match digits.len() {
            6 => Some(Self([part(0)?, part(2)?, part(4)?, 1.0])),
            8 => Some(Self([part(0)?, part(2)?, part(4)?, part(6)?])),
            _ => None,
        }
    }
}

impl<'de> serde::Deserialize<'de> for Hex {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(from)?;
        Self::parse(&text).ok_or_else(|| {
            serde::de::Error::custom(format!("{text:?} is not a colour; write \"#rrggbb\" or \"#rrggbbaa\""))
        })
    }
}

/// The colour that one game gives to each named portal, in place of the
/// engine's. A portal whose colour is absent keeps the engine's.
///
/// The field names are the names of the portal channels
/// (`PortalChannel::name`): `blue` and `orange` are the ends of the first
/// portal gun, and the others are the pairs that a room authors.
///
/// A portal that is joined to its partner by a link has a number and not a
/// name. Those pairs take the colours of `pairs` in turn.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortalColors {
    /// The colours of the two ends of each pair with a number: the first pair
    /// of a room has the first row, and after the last row the first again.
    pub pairs: Vec<(Hex, Hex)>,
    #[serde(deserialize_with = "stated_colour")]
    pub blue: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub orange: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub purple: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub yellow: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub teal: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub red: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub green: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub magenta: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub cyan: Option<Hex>,
    #[serde(deserialize_with = "stated_colour")]
    pub rose: Option<Hex>,
}

/// A colour that the file states, as itself and not in a `Some`.
fn stated_colour<'de, D: serde::Deserializer<'de>>(field: D) -> Result<Option<Hex>, D::Error> {
    <Hex as serde::Deserialize>::deserialize(field).map(Some)
}

/// High-level mode for portal view windows.
#[derive(Clone, Copy, Debug, bevy::reflect::Reflect, PartialEq, Eq, serde::Deserialize)]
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
/// declared rule (`game_look.portal_view`); Sanic and Smash do. A default is
/// read by every game that composes this crate, so a choice for one game
/// made here changed Ambition's cones too.
impl Default for PortalViewConeMode {
    fn default() -> Self {
        Self::Dynamic
    }
}

/// How the host camera behaves around a portal transit.
#[derive(Clone, Copy, Debug, bevy::reflect::Reflect, PartialEq, Eq, serde::Deserialize)]
pub enum PortalCameraTransitMode {
    /// The host camera behaves normally. If its focus teleports, the camera
    /// pops/snaps/lerps exactly as the host camera system normally would.
    Pop,
    /// Any roll is immediate and clears as soon as normal camera policy resumes.
    Continuous,
}

impl PortalCameraTransitMode {
    /// Every mode in debug-menu cycle order. `Pop` stays first for a stable UI
    /// order, even while the live resource default is temporarily Continuous.
    pub const ALL: &'static [Self] = &[Self::Pop, Self::Continuous];

    /// Display label for dev menus / logs.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pop => "Pop",
            Self::Continuous => "Continuous",
        }
    }
}

impl From<Option<PortalLineLook>> for PortalLineLook {
    fn from(stated: Option<PortalLineLook>) -> Self {
        stated.unwrap_or_default()
    }
}

impl GameplayPresentationProfile {
    pub fn full_bleed() -> Self {
        Self::default()
    }

    pub fn fixed_aspect(width: f32, height: f32) -> Self {
        Self {
            viewport: GameplayViewportPolicy::FixedAspect {
                aspect: AspectRatio::new(width, height),
                fit: FixedAspectFit::Center,
            },
            ..Self::default()
        }
    }

    pub fn with_fit(mut self, fit: FixedAspectFit) -> Self {
        if let GameplayViewportPolicy::FixedAspect { fit: slot, .. } = &mut self.viewport {
            *slot = fit;
        }
        self
    }

    pub fn with_soft_framing(mut self, profile: SoftFramingProfile) -> Self {
        self.framing = SubjectFramingPolicy::SoftSafeRegion(profile);
        self
    }

    pub fn with_occlusion_aware_framing(mut self, profile: SoftFramingProfile) -> Self {
        self.framing = SubjectFramingPolicy::OcclusionAware(profile);
        self
    }

    pub fn with_surround(mut self, surround: SurroundPolicy) -> Self {
        self.surround = surround;
        self
    }

    /// Reserve the surround for HUD and controls.
    ///
    /// "Reserve" is a PREFERENCE, not a promise: whether the controls actually
    /// fit is a property of the display, resolved into
    /// [`ResolvedControlRegions::placement`] every frame.
    pub fn with_reserved_surround(mut self) -> Self {
        self.surround = SurroundPolicy::Solid;
        self.hud = HudLayoutPolicy::PreferSurround;
        self.controls = ControlPlacementPolicy::PreferSurround;
        self
    }

    pub fn with_control_placement(mut self, controls: ControlPlacementPolicy) -> Self {
        self.controls = controls;
        self
    }

    /// This profile in the view shape the player chose, or unchanged for
    /// `None`. A game that declares a fixed aspect keeps its fit and its
    /// surround. A full-bleed game gets what a game that declares the shape
    /// gets: centred, or pinned to the top on touch so the slack collects
    /// under the thumbs, with solid bars that take the HUD and the controls.
    pub fn with_player_aspect(self, aspect: Option<AspectRatio>, environment: PresentationEnvironment) -> Self {
        let Some(aspect) = aspect else {
            return self;
        };
        let (fit, declared) = match self.viewport {
            GameplayViewportPolicy::FixedAspect { fit, .. } => (fit, true),
            GameplayViewportPolicy::FullBleed => match environment {
                PresentationEnvironment::TouchPrimary => (FixedAspectFit::Top, false),
                PresentationEnvironment::Desktop | PresentationEnvironment::Handheld => (FixedAspectFit::Center, false),
            },
        };
        let shaped = Self { viewport: GameplayViewportPolicy::FixedAspect { aspect, fit }, ..self };
        if declared || shaped.surround != SurroundPolicy::None {
            shaped
        } else {
            shaped.with_reserved_surround()
        }
    }
}

/// A game's declared presentation, per stable environment.
///
/// `default` always applies; the optional entries override it. A game that
/// declares nothing gets full-bleed normal framing — today's behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameplayPresentationProfiles {
    pub default: GameplayPresentationProfile,
    pub touch_primary: Option<GameplayPresentationProfile>,
    pub handheld: Option<GameplayPresentationProfile>,
}

impl GameplayPresentationProfiles {
    pub fn uniform(profile: GameplayPresentationProfile) -> Self {
        Self {
            default: profile,
            touch_primary: None,
            handheld: None,
        }
    }

    pub fn builder() -> GameplayPresentationProfilesBuilder {
        GameplayPresentationProfilesBuilder::default()
    }

    pub fn for_environment(
        &self,
        environment: PresentationEnvironment,
    ) -> &GameplayPresentationProfile {
        match environment {
            PresentationEnvironment::Desktop => &self.default,
            PresentationEnvironment::TouchPrimary => {
                self.touch_primary.as_ref().unwrap_or(&self.default)
            }
            PresentationEnvironment::Handheld => self.handheld.as_ref().unwrap_or(&self.default),
        }
    }
}

#[derive(Default)]
pub struct GameplayPresentationProfilesBuilder {
    profiles: GameplayPresentationProfiles,
}

impl GameplayPresentationProfilesBuilder {
    pub fn default_profile(mut self, profile: GameplayPresentationProfile) -> Self {
        self.profiles.default = profile;
        self
    }

    pub fn touch_primary(mut self, profile: GameplayPresentationProfile) -> Self {
        self.profiles.touch_primary = Some(profile);
        self
    }

    pub fn handheld(mut self, profile: GameplayPresentationProfile) -> Self {
        self.profiles.handheld = Some(profile);
        self
    }

    pub fn build(self) -> GameplayPresentationProfiles {
        self.profiles
    }
}

/// App-local map from shell route id to the profiles that route declared.
///
/// Providers register into this at authoring time; exactly one selection
/// system (in the provider crate, which is the only layer that knows about
/// routes) copies the active entry into
/// [`ActiveGameplayPresentationProfiles`]. The host reads only the active
/// resource, so it never learns a route, an experience, or a game name.
#[derive(Resource, Default)]
pub struct GameplayPresentationProfileCatalog {
    by_route: std::collections::BTreeMap<String, GameplayPresentationProfiles>,
}

impl GameplayPresentationProfileCatalog {
    pub fn insert(&mut self, route_id: impl Into<String>, profiles: GameplayPresentationProfiles) {
        self.by_route.insert(route_id.into(), profiles);
    }

    pub fn get(&self, route_id: &str) -> Option<&GameplayPresentationProfiles> {
        self.by_route.get(route_id)
    }

    pub fn is_empty(&self) -> bool {
        self.by_route.is_empty()
    }

    pub fn routes(&self) -> impl Iterator<Item = &str> {
        self.by_route.keys().map(String::as_str)
    }
}

/// Ordering handle for the host's resolve-and-publish cluster.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct GameplayPresentationSet;

/// The profiles in force right now.
///
/// Defaults to full-bleed normal framing — which is exactly today's behavior,
/// and what a route with no declaration (the launcher, a menu, a provider that
/// declared nothing) correctly gets.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ActiveGameplayPresentationProfiles(pub GameplayPresentationProfiles);

// ---------------------------------------------------------------------------
// Resolved product
// ---------------------------------------------------------------------------

/// The size in pixels of what a composition with no window draws to: a capture,
/// an offscreen render, a headless acceptance run. A window wins over it. With
/// neither, no layout is resolved, and each view keeps its default size.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct HeadlessDisplaySurface(pub ae::Vec2);

/// THE resolved presentation layout, shared by every consumer.
///
/// No camera, HUD, touch, pointer, or transition system should independently
/// recalculate margins — they read this.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct ResolvedGameplayPresentation {
    /// The viewport policy this layout was resolved from.
    ///
    /// Retained because the resolved product should be able to describe
    /// itself: a device diagnostic that has to say WHICH policy produced a
    /// rectangle would otherwise have to reach back into
    /// [`ActiveGameplayPresentationProfiles`] and re-select by environment, and
    /// a diagnostic that re-derives its own subject is one that can disagree
    /// with it.
    pub viewport: GameplayViewportPolicy,
    /// The full physical display.
    pub display_rect: ScreenRect,
    /// The display minus platform safe-area insets.
    pub display_safe_rect: ScreenRect,
    /// Where the gameplay camera renders.
    pub gameplay_rect: ScreenRect,
    /// Where the controlled subject should preferably stay, in pixels.
    pub subject_safe_rect: ScreenRect,
    /// The same region normalized WITHIN [`Self::gameplay_rect`] — the form
    /// the camera resolver consumes.
    pub subject_safe_region: NormalizedScreenRegion,
    /// Soft-framing tuning when framing is active; `None` for normal framing.
    pub soft_framing: Option<SoftFramingProfile>,
    pub surround: SurroundPolicy,
    pub hud: HudLayoutPolicy,
    /// Display regions outside the gameplay rectangle, if any.
    pub surround_rects: Vec<NamedScreenRect>,
    /// Where the on-screen controls and HUD actually go, and which rung of the
    /// fallback ladder that placement took.
    pub controls: ResolvedControlRegions,
    /// The occupancy this layout was composed against, resolved to pixels.
    pub occlusions: Vec<ScreenOcclusion>,
}

impl Default for ResolvedGameplayPresentation {
    fn default() -> Self {
        let rect = ScreenRect::from_min_size(
            ae::Vec2::ZERO,
            ae::Vec2::new(ae::config::WINDOW_W as f32, ae::config::WINDOW_H as f32),
        );
        Self {
            viewport: GameplayViewportPolicy::FullBleed,
            display_rect: rect,
            display_safe_rect: rect,
            gameplay_rect: rect,
            subject_safe_rect: rect,
            subject_safe_region: NormalizedScreenRegion::FULL,
            soft_framing: None,
            surround: SurroundPolicy::None,
            hud: HudLayoutPolicy::OverGameplay,
            surround_rects: Vec::new(),
            controls: ResolvedControlRegions::default(),
            occlusions: Vec::new(),
        }
    }
}

impl ResolvedGameplayPresentation {
    /// Whether the gameplay rectangle is smaller than the safe display, i.e.
    /// whether any surround exists to draw or lay HUD into.
    pub fn has_surround(&self) -> bool {
        !self.surround_rects.is_empty()
    }

    /// Where a block of text belongs: the safe display, carved back from
    /// everything a reader must not sit behind.
    ///
    /// the floor is load-bearing. A small screen with a full control
    /// overlay can be carved down to nothing, and a dialogue that resolves to a
    /// zero-height box is a game that cannot be played at all — strictly worse
    /// than one that overlaps. [`Self::READING_MIN_FRACTION`] is where the carve
    /// stops conceding, after which the panel overlaps knowingly.
    pub fn reading_rect(&self) -> ScreenRect {
        let floor = self.display_safe_rect.size() * Self::READING_MIN_FRACTION;
        let mut reading = resolve::carve_occlusions(
            self.display_safe_rect,
            &self.occlusions,
            floor,
            ScreenOcclusionPurpose::reserves_reading_space,
        );
        // A short landscape screen can have too little space between the
        // two thumb regions. Share the overlap across their inner margins.
        // Otherwise the first region wins and the opposite buttons cover text.
        if let (Some(stick), Some(actions)) = (self.controls.movement, self.controls.primary_actions) {
            let safe = self.display_safe_rect;
            if safe.width() > safe.height()
                && stick.rect.max.x <= actions.rect.min.x
                && (reading.overlaps(stick.rect) || reading.overlaps(actions.rect))
            {
                let inset = (safe.width() - floor.x) * 0.5;
                reading.min.x = stick.rect.max.x.min(safe.min.x + inset);
                reading.max.x = actions.rect.min.x.max(safe.max.x - inset);
            }
        }
        // Text under a button cannot be read, and a box with no height shows
        // none. Then the art of the thumb controls counts, and not the whole
        // region that they keep.
        let reserved = |occlusion: &&ScreenOcclusion| occlusion.purpose.reserves_reading_space();
        let good = reading.size().cmpge(Self::READING_GOOD_SIZE).all()
            && !self.occlusions.iter().filter(reserved).any(|occlusion| occlusion.rect.overlaps(reading));
        if good {
            return reading;
        }
        let art: Vec<ScreenRect> = self
            .occlusions
            .iter()
            .filter(reserved)
            .filter(|occlusion| !matches!(occlusion.purpose,
                ScreenOcclusionPurpose::VirtualMovementStick | ScreenOcclusionPurpose::VirtualActionCluster))
            .map(|occlusion| occlusion.rect)
            .chain(self.controls.drawn.iter().copied())
            .collect();
        resolve::widest_free_rect(self.display_safe_rect, &art, Self::READING_GOOD_SIZE).unwrap_or(reading)
    }

    /// A box of this size (px) fits a speaker, some lines of text and a choice.
    /// [`Self::reading_rect`] looks for more room when it has less.
    pub const READING_GOOD_SIZE: ae::Vec2 = ae::Vec2::new(200.0, 200.0);

    /// The fraction of the safe display [`Self::reading_rect`] will never carve
    /// below. Wide rather than tall: a dialogue can scroll, and a line of text
    /// that has to wrap every three words cannot be read at all.
    pub const READING_MIN_FRACTION: ae::Vec2 = ae::Vec2::new(0.5, 0.25);

    pub fn surround_rect(&self, region: SurroundRegion) -> Option<ScreenRect> {
        self.surround_rects
            .iter()
            .find(|named| named.region == region)
            .map(|named| named.rect)
    }

    /// The largest surround rectangle, when HUD prefers the surround.
    /// Every part of the PHYSICAL display the gameplay camera does not draw.
    ///
    /// Distinct from [`Self::surround_rects`], which is safe-area-relative and answers "where
    /// may HUD live". This answers "what must be painted": a Bevy camera with a viewport never
    /// clears outside it, so whatever these rectangles cover is undefined until something fills
    /// it.
    pub fn letterbox_rects(&self) -> Vec<NamedScreenRect> {
        let display = self.display_rect;
        let gameplay = self.gameplay_rect;
        let mut out = Vec::new();
        let mut push = |region, rect: ScreenRect| {
            if rect.width() > 0.5 && rect.height() > 0.5 {
                out.push(NamedScreenRect { region, rect });
            }
        };
        push(
            SurroundRegion::Left,
            ScreenRect::from_corners(display.min, ae::Vec2::new(gameplay.min.x, display.max.y)),
        );
        push(
            SurroundRegion::Right,
            ScreenRect::from_corners(ae::Vec2::new(gameplay.max.x, display.min.y), display.max),
        );
        push(
            SurroundRegion::Top,
            ScreenRect::from_corners(
                ae::Vec2::new(gameplay.min.x, display.min.y),
                ae::Vec2::new(gameplay.max.x, gameplay.min.y),
            ),
        );
        push(
            SurroundRegion::Bottom,
            ScreenRect::from_corners(
                ae::Vec2::new(gameplay.min.x, gameplay.max.y),
                ae::Vec2::new(gameplay.max.x, display.max.y),
            ),
        );
        out
    }

    /// The surround area left for HUD in a named region, once controls have
    /// taken theirs.
    ///
    /// The author API for a HUD surface that wants to live in the surround:
    /// ask for the region you want, get `None` when this profile and display
    /// leave none, and fall back to overlaying gameplay yourself. Deliberately
    /// not a layout engine — a HUD knows its own size and anchor, and only
    /// needs to be told what rectangle is available.
    pub fn hud_region(&self, region: SurroundRegion) -> Option<ScreenRect> {
        self.controls
            .hud
            .iter()
            .find(|named| named.region == region)
            .map(|named| named.rect)
    }

    /// Whether the active profile asked for HUD in the surround at all.
    pub fn prefers_surround_hud(&self) -> bool {
        self.hud == HudLayoutPolicy::PreferSurround
    }

    pub fn largest_surround_rect(&self) -> Option<ScreenRect> {
        self.surround_rects
            .iter()
            .map(|named| named.rect)
            .max_by(|a, b| a.area().total_cmp(&b.area()))
    }
}
