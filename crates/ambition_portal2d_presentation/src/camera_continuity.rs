//! Optional portal camera continuity: presentation-only viewpoint mapping for
//! the camera while a controlled body straddles a portal.
//!
//! [`PortalCameraContinuitySelection`] is the host's choice of mode, and
//! [`PortalCameraTransitRule`] is what the active room's game says over it.
//! Read the live mode through [`PortalCameraTransit`], which folds the two.
//! Hosts may surface the selection in a debug menu, but should not mirror the
//! default into a second `DeveloperTools` or settings field. Ambition currently defaults the
//! feature to `Continuous` because it is under active portal-lab debugging; flip
//! only this resource default when promoting/demoting the feature.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// How the host camera behaves around a portal transit.
#[derive(Clone, Copy, Debug, Reflect, PartialEq, Eq)]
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

/// Single source of truth for portal camera continuity.
#[derive(Resource, Clone, Copy, Debug, Reflect, PartialEq, Eq)]
#[reflect(Resource)]
pub struct PortalCameraContinuitySelection {
    pub mode: PortalCameraTransitMode,
}

impl Default for PortalCameraContinuitySelection {
    fn default() -> Self {
        Self {
            mode: PortalCameraTransitMode::Continuous,
        }
    }
}

/// What the active room's game says about camera transit, over the host's own
/// [`PortalCameraContinuitySelection`]. `None` means the host's selection
/// stands.
///
/// The host projects it every frame from the rule the active room's game
/// declared, so a game states its transit for its own rooms without writing
/// the host's selection, which a developer may have changed. Nothing else
/// writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortalCameraTransitRule(pub Option<PortalCameraTransitMode>);

impl From<Option<PortalCameraTransitMode>> for PortalCameraTransitRule {
    fn from(mode: Option<PortalCameraTransitMode>) -> Self {
        Self(mode)
    }
}

impl PortalCameraTransitRule {
    /// The transit mode in force: the rule's, else the host's selection.
    pub fn over(self, selection: PortalCameraContinuitySelection) -> PortalCameraTransitMode {
        self.0.unwrap_or(selection.mode)
    }
}

/// The camera transit mode in force: a room's rule over the host's
/// selection. Every reader of the live mode reads it here, so two systems
/// cannot disagree about the mode in the same frame.
#[derive(SystemParam)]
pub struct PortalCameraTransit<'w> {
    selection: Option<Res<'w, PortalCameraContinuitySelection>>,
    rule: Option<Res<'w, PortalCameraTransitRule>>,
    rooms: Option<Res<'w, ambition_platformer2d_shared_tangle::lifecycle::LiveRoomRules<PortalCameraTransitRule>>>,
}

impl PortalCameraTransit<'_> {
    /// The active room's mode. `None` when the host has no selection, so the
    /// feature is off.
    pub fn mode(&self) -> Option<PortalCameraTransitMode> {
        let selection = *self.selection.as_deref()?;
        Some(self.rule.as_deref().map_or(selection.mode, |rule| rule.over(selection)))
    }

    /// The mode for a view whose followed body is in `room`: that room's
    /// rule, so two views of two live rooms each take their own (portal
    /// R6/PV1). A room with no row reads the active room's, as [`Self::mode`].
    pub fn mode_in(
        &self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Option<PortalCameraTransitMode> {
        let selection = *self.selection.as_deref()?;
        match self.rooms.as_deref().and_then(|rooms| rooms.of(room)) {
            Some(rule) => Some(rule.over(selection)),
            None => self.mode(),
        }
    }
}

impl PortalCameraContinuitySelection {
    /// Advance to the next/previous camera transit mode (`dir < 0` => previous).
    pub fn cycle(&mut self, dir: i32) {
        let all = PortalCameraTransitMode::ALL;
        let i = all.iter().position(|m| *m == self.mode).unwrap_or(0) as i32;
        let n = all.len() as i32;
        let next = if dir < 0 {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        };
        self.mode = all[next as usize];
    }
}

/// Tunables for the optional continuity presentation pass.
///
/// This does not contain an `enabled` flag. The live/default mode belongs to
/// [`PortalCameraContinuitySelection`].
#[derive(Resource, Clone, Copy, Debug, Reflect, PartialEq)]
#[reflect(Resource)]
pub struct PortalCameraContinuityConfig {
    /// Ignore camera roll below this threshold. Straight-through wall<->wall and
    /// floor<->ceiling transitions land here and should not visibly perturb the
    /// camera.
    pub roll_epsilon_radians: f32,
    /// Maximum absolute screen offset (world units from camera center) for the
    /// ENTRY aperture to be considered the visible seam that the continuity pass
    /// should preserve.
    ///
    /// The continuity effect is only meaningful when the entry aperture is on
    /// or near the current view; offscreen re-triggers fall back to the host
    /// camera.
    pub max_entry_screen_offset: Vec2,
    /// Emit one-line transition diagnostics on each focus transit. This is
    /// intentionally low volume: it logs start/skip decisions, not every frame.
    pub debug_log: bool,
    /// Emit a constraint diagnostic when the portal-continuous camera center
    /// disagrees with the host camera center by more than this many world units
    /// on either axis, or when the desired center needs room-bound padding.
    pub camera_constraint_warn_pixels: f32,
    /// Treat a new transfer as overlapping a previous continuity effect when
    /// the previous effect still has at least this much active weight.
    pub overlap_warn_weight: f32,
}

impl Default for PortalCameraContinuityConfig {
    fn default() -> Self {
        Self {
            roll_epsilon_radians: 0.01,
            max_entry_screen_offset: Vec2::new(520.0, 360.0),
            debug_log: true,
            camera_constraint_warn_pixels: 16.0,
            overlap_warn_weight: 0.20,
        }
    }
}

/// Host camera sample produced by the ordinary camera-follow pass.
///
/// `current_center_world` is the last actually-rendered gameplay camera center,
/// after portal continuity has been consumed by the host camera policy. That is
/// the correct entry-side anchor for the next portal crossing: the body and the
/// camera must be mapped from the same visible frame. `ordinary_center_world`
/// keeps the host camera's normal follow/clamp answer for diagnostics and
/// recovery comparisons.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PortalCameraContinuityHostView {
    /// Has the host written at least one camera sample?
    pub initialized: bool,
    /// Monotonic count of host camera samples. Useful in logs to verify the
    /// continuity system is reading a fresh host camera value each frame.
    pub sample_index: u64,
    pub previous_center_world: Vec2,
    /// Current rendered gameplay camera center in world coordinates. This is
    /// the entry-side anchor for a transfer.
    pub current_center_world: Vec2,
    /// Host camera center after ordinary follow/clamp, before portal continuity
    /// screen anchoring is applied.
    pub ordinary_center_world: Vec2,
    /// Host camera target before clamp/smoothing, for diagnostics.
    pub target_world: Vec2,
    /// Host visible view size, for diagnostics and future on-screen tests.
    pub visible_view: Vec2,
    /// The view's roll, in radians, as the camera is turned in the render
    /// frame (y up): what it shows is `visible_view` turned by it about the
    /// centre. See [`Self::view_axis`].
    pub roll_radians: f32,
    /// Number of camera zones the host camera follow saw this frame.
    pub active_camera_zones: usize,
    /// The selected host camera-zone id, if any. This is diagnostic-only: the
    /// portal crate does not interpret host zone names.
    pub active_camera_zone: Option<String>,
}

impl PortalCameraContinuityHostView {
    /// Record the latest gameplay camera sample. Call once per frame from the
    /// host camera policy after ordinary follow/clamp and portal continuity
    /// screen anchoring have both been resolved.
    pub fn capture(
        &mut self,
        center_world: Vec2,
        ordinary_center_world: Vec2,
        target_world: Vec2,
        visible_view: Vec2,
        roll_radians: f32,
        active_camera_zones: usize,
        active_camera_zone: Option<String>,
    ) {
        if self.initialized {
            self.previous_center_world = self.current_center_world;
        } else {
            self.previous_center_world = center_world;
            self.initialized = true;
        }
        self.current_center_world = center_world;
        self.ordinary_center_world = ordinary_center_world;
        self.target_world = target_world;
        self.visible_view = visible_view;
        self.roll_radians = roll_radians;
        self.active_camera_zones = active_camera_zones;
        self.active_camera_zone = active_camera_zone;
        self.sample_index = self.sample_index.wrapping_add(1);
    }

    /// The view's `+x` in the world (y down), unit. A camera rolled by `r`
    /// in the render frame shows the world turned by `-r`, so its `+x` there
    /// is `(cos r, -sin r)`; unrolled it is `+x`.
    pub fn view_axis(&self) -> Vec2 {
        let (sin, cos) = self.roll_radians.sin_cos();
        Vec2::new(cos, -sin)
    }
}

/// The host camera sample of each observer, by the observer's entity.
///
/// [`PortalCameraContinuityHostView`] is one resource, so with two cameras
/// the last writer wins. That is right for the one screen anchor of the
/// continuity. It is wrong for a through-portal window: a window is clipped
/// to the camera that draws it, and is captured for that camera. So the host
/// records the same sample here for each observer, at the same time, and a
/// viewpoint names its observer (`PortalViewer::observer`).
#[derive(Resource, Clone, Debug, Default)]
pub struct PortalObserverViews {
    views: Vec<(Entity, PortalCameraContinuityHostView)>,
    windows: Vec<(Entity, PortalWindowView)>,
}

/// A rectangle that contains the play plane shown by an observer's outputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortalWindowView {
    pub center_world: Vec2,
    pub visible_view: Vec2,
    /// The rectangle's horizontal unit vector in world coordinates.
    pub axis: Vec2,
    /// The highest pixel density of the outputs along each rectangle axis.
    pub texels_per_world: Vec2,
}

impl PortalObserverViews {
    /// The sample of `observer`, to record into
    /// ([`PortalCameraContinuityHostView::capture`]).
    pub fn of_mut(&mut self, observer: Entity) -> &mut PortalCameraContinuityHostView {
        let index = match self.views.iter().position(|(held, _)| *held == observer) {
            Some(index) => index,
            None => {
                self.views.push((observer, PortalCameraContinuityHostView::default()));
                self.views.len() - 1
            }
        };
        &mut self.views[index].1
    }

    /// The sample of `observer`, when the host has recorded one.
    pub fn of(&self, observer: Option<Entity>) -> Option<&PortalCameraContinuityHostView> {
        let observer = observer?;
        self.views.iter().find(|(held, _)| *held == observer).map(|(_, view)| view)
    }

    /// Publish the output coverage for this frame.
    pub fn set_windows(&mut self, windows: impl IntoIterator<Item = (Entity, PortalWindowView)>) {
        self.windows.clear();
        self.windows.extend(windows);
    }

    pub(crate) fn window_of(&self, observer: Option<Entity>) -> Option<PortalWindowView> {
        let observer = observer?;
        self.windows.iter().find(|(held, _)| *held == observer).map(|(_, window)| *window)
    }

    /// Drop the sample of each observer for which `live` is false.
    pub fn retain(&mut self, mut live: impl FnMut(Entity) -> bool) {
        self.views.retain(|(observer, _)| live(*observer));
    }
}

/// The portal screen-anchor of one local view: on the view, so two views
/// whose bodies cross at once are each carried by their own.
#[derive(Component, Clone, Copy, Debug, Reflect, PartialEq)]
#[reflect(Component)]
pub struct PortalCameraContinuityState {
    /// Immediate render-space camera roll, in radians, while the focus remains
    /// in the portal aperture. The final camera orientation is always identity.
    pub roll_radians: f32,
    /// Fallback last host camera center, in portal/world coordinates, used only
    /// when the host has not installed [`PortalCameraContinuityHostView`].
    /// Hosts with a real camera-view resource should prefer that resource so
    /// this state cannot be contaminated by continuity presentation offsets.
    pub last_host_camera_world: Option<Vec2>,
    /// Current absolute camera center for the exact-continuity phase.
    /// Updated every frame from [`Self::body_screen_offset_world`] while a
    /// screen-anchor is active.
    pub target_camera_world: Option<Vec2>,
    /// The controlled body center's screen-space offset from the gameplay
    /// camera center at the portal handoff. While active, the host camera
    /// follows `body_center - body_screen_offset_world`, so the sprite does not
    /// pause while the room-clamped camera target catches up.
    pub body_screen_offset_world: Option<Vec2>,
    /// Portal-authored camera clamp padding point.
    ///
    /// This is not a hold/ease lease: when the body leaves the aperture, the
    /// screen anchor clears immediately and ordinary camera follow resumes.
    /// The host camera may keep this point legal in its clamp rectangle until
    /// its normal smoothed target has returned inside ordinary camera bounds,
    /// preventing room clamps from snapping the freshly mapped chart back to the
    /// old room edge.
    pub clamp_padding_center_world: Option<Vec2>,
    /// The body whose crossing began the screen anchor. The offset above is
    /// that body's: a view rebound to another body drops the anchor rather
    /// than frame the new body by it.
    pub anchored_body: Option<Entity>,
}

impl Default for PortalCameraContinuityState {
    fn default() -> Self {
        Self {
            roll_radians: 0.0,
            last_host_camera_world: None,
            target_camera_world: None,
            body_screen_offset_world: None,
            clamp_padding_center_world: None,
            anchored_body: None,
        }
    }
}

impl PortalCameraContinuityState {
    pub fn clear_effect(&mut self) {
        self.target_camera_world = None;
        self.body_screen_offset_world = None;
        self.roll_radians = 0.0;
        self.anchored_body = None;
    }

    pub fn clear_clamp_padding(&mut self) {
        self.clamp_padding_center_world = None;
    }

    pub fn clear(&mut self) {
        self.clear_effect();
        self.clear_clamp_padding();
    }

    pub fn start_screen_anchor(
        &mut self,
        body: Entity,
        target_camera_world: Vec2,
        body_screen_offset_world: Vec2,
        roll_radians: f32,
    ) {
        self.target_camera_world = Some(target_camera_world);
        self.body_screen_offset_world = Some(body_screen_offset_world);
        self.clamp_padding_center_world = Some(target_camera_world);
        self.roll_radians = roll_radians;
        self.anchored_body = Some(body);
    }

    pub fn active_weight(&self) -> f32 {
        if self.body_screen_offset_world.is_some() {
            1.0
        } else {
            0.0
        }
    }
}

/// Camera roll to use for a portal-continuity crossing.
///
/// This deliberately follows the same somersault roll policy as the transiting
/// actor presentation. In the straight-through pairs that should feel like
/// ordinary translation (floor<->ceiling, right-wall<->left-wall), the returned
/// roll is zero; for a 90-degree floor<->wall pair it is the temporary camera
/// roll that makes the visible portal chart line up during the seam.
pub fn camera_roll_for_portal_transit(
    n_in: Vec2,
    n_out: Vec2,
    gravity_dir: Vec2,
    convention: ambition_portal2d::pieces::MapConvention,
) -> f32 {
    let down = gravity_dir.normalize_or_zero();
    let walls = n_in.normalize_or_zero().dot(down).abs() < 0.5
        && n_out.normalize_or_zero().dot(down).abs() < 0.5;
    if convention == ambition_portal2d::pieces::MapConvention::Reflection && walls { return 0.0; }
    let incoming = Vec2::new(-n_in.x, n_in.y);
    let outgoing = Vec2::new(n_out.x, -n_out.y);
    incoming.perp_dot(outgoing).atan2(incoming.dot(outgoing))
}

/// Host-applied marker for the camera/viewpoint that should receive the optional
/// continuity pass. The presentation crate defines the seam; hosts decide which
/// camera entity receives it.
#[derive(Component, Default)]
pub struct PortalCameraContinuityCamera;

/// Host-applied marker for the body/focus whose portal transits should start
/// camera continuity. The marker is intentionally not named after a player.
#[derive(Component, Default)]
pub struct PortalCameraContinuityFocus;

#[cfg(test)]
mod tests {
    use super::*;

    /// The room's rule decides the live mode when it states one, and the host's
    /// selection decides it otherwise. The selection itself is never written,
    /// so a developer's choice returns when the room's game has no rule.
    #[test]
    fn a_rooms_transit_rule_overrides_the_host_selection_without_writing_it() {
        use bevy::ecs::system::RunSystemOnce as _;

        fn live(world: &mut World) -> Option<PortalCameraTransitMode> {
            world
                .run_system_once(|transit: PortalCameraTransit| transit.mode())
                .expect("the reader runs")
        }

        let mut world = World::new();
        assert_eq!(live(&mut world), None, "no selection means the feature is off");

        world.insert_resource(PortalCameraContinuitySelection {
            mode: PortalCameraTransitMode::Continuous,
        });
        world.insert_resource(PortalCameraTransitRule(None));
        assert_eq!(live(&mut world), Some(PortalCameraTransitMode::Continuous));

        world.insert_resource(PortalCameraTransitRule(Some(PortalCameraTransitMode::Pop)));
        assert_eq!(
            live(&mut world),
            Some(PortalCameraTransitMode::Pop),
            "the room's game stated `Pop` and the camera still transits seamlessly"
        );
        assert_eq!(
            world.resource::<PortalCameraContinuitySelection>().mode,
            PortalCameraTransitMode::Continuous,
            "reading the rule wrote the host's selection"
        );
    }

    #[test]
    fn camera_mode_cycle_returns_to_default() {
        let mut selection = PortalCameraContinuitySelection::default();
        assert_eq!(selection.mode, PortalCameraTransitMode::Continuous);
        selection.cycle(1);
        assert_eq!(selection.mode, PortalCameraTransitMode::Pop);
        selection.cycle(1);
        assert_eq!(selection.mode, PortalCameraTransitMode::Continuous);
        selection.cycle(-1);
        assert_eq!(selection.mode, PortalCameraTransitMode::Pop);
    }

    #[test]
    fn straight_through_portal_pairs_have_no_camera_roll() {
        let gravity_down = Vec2::Y;
        let eps = 1.0e-5;

        let ceiling_to_floor = camera_roll_for_portal_transit(
            Vec2::Y,
            -Vec2::Y,
            gravity_down,
            ambition_portal2d::pieces::MapConvention::Reflection,
        );
        assert!(
            ceiling_to_floor.abs() < eps,
            "ceiling->floor roll = {ceiling_to_floor}"
        );

        let floor_to_ceiling = camera_roll_for_portal_transit(
            -Vec2::Y,
            Vec2::Y,
            gravity_down,
            ambition_portal2d::pieces::MapConvention::Reflection,
        );
        assert!(
            floor_to_ceiling.abs() < eps,
            "floor->ceiling roll = {floor_to_ceiling}"
        );

        let right_wall_to_left_wall = camera_roll_for_portal_transit(
            -Vec2::X,
            Vec2::X,
            gravity_down,
            ambition_portal2d::pieces::MapConvention::Reflection,
        );
        assert!(
            right_wall_to_left_wall.abs() < eps,
            "right-wall->left-wall roll = {right_wall_to_left_wall}"
        );

        let left_wall_to_right_wall = camera_roll_for_portal_transit(
            Vec2::X,
            -Vec2::X,
            gravity_down,
            ambition_portal2d::pieces::MapConvention::Reflection,
        );
        assert!(
            left_wall_to_right_wall.abs() < eps,
            "left-wall->right-wall roll = {left_wall_to_right_wall}"
        );
    }

    #[test]
    fn quarter_turn_portal_pair_has_camera_roll() {
        let gravity_down = Vec2::Y;
        let roll = camera_roll_for_portal_transit(
            Vec2::Y,
            Vec2::X,
            gravity_down,
            ambition_portal2d::pieces::MapConvention::Reflection,
        );
        assert!(
            roll.abs() > std::f32::consts::FRAC_PI_4,
            "quarter-turn roll = {roll}"
        );
    }
}

/// How far portals have carried the camera that the foreground has not yet
/// followed.
///
/// The foreground is between the eye and the play, so no window shows it: it
/// is drawn over everything from the camera's place in the room. A crossing
/// moves the camera through the pair's map (256 px on a door 256 px wide),
/// and a foreground placed from where the camera is would move with it at
/// once: a lamp that jumped on the crossing frame (Jon, 2026-10-16). The
/// camera continuity adds each crossing's move here, the foreground is placed
/// from the camera less this carry, and the carry eases to nothing as the
/// camera travels away from where the crossing put it. A camera that stands
/// still keeps its foreground still: the foreground's place is a function of
/// the camera's place alone, never of the clock.
///
/// Everything here is in the camera's render space (y up, centred on the
/// room), the space the foreground is placed in.
///
/// Each view has its own (review of 15d0cf99c, finding C): a crossing moves
/// the camera of the view that follows the body that crossed, and no other
/// view's foreground. `None` is the view of a host with no view entities.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PortalParallaxCarry {
    /// Each view's carry when it was last added to, and where its camera
    /// stood just after that crossing, in view order.
    views: Vec<(Option<Entity>, Vec2, Vec2)>,
}

impl PortalParallaxCarry {
    /// Camera travel over which the remaining carry falls by a factor of e:
    /// the foreground has caught up after about three of these.
    pub const EASE_DISTANCE: f32 = 128.0;

    /// The carry of `view` with its camera at `camera`: what was carried,
    /// eased by how far the camera now stands from where the crossing put it.
    pub fn at(&self, view: Option<Entity>, camera: Vec2) -> Vec2 {
        self.views.iter().find(|(v, ..)| *v == view).map_or(Vec2::ZERO, |(_, carried, anchor)| {
            *carried * (-(camera - *anchor).length() / Self::EASE_DISTANCE).exp()
        })
    }

    /// The camera of `view` was moved from `before` to `after` through a pair.
    pub fn carry(&mut self, view: Option<Entity>, before: Vec2, after: Vec2) {
        let carried = self.at(view, before) + (after - before);
        match self.views.iter_mut().find(|(v, ..)| *v == view) {
            Some(row) => *row = (view, carried, after),
            None => {
                self.views.push((view, carried, after));
                self.views.sort_by_key(|(v, ..)| *v);
            }
        }
    }
}

#[cfg(test)]
mod parallax_carry_tests {
    use super::PortalParallaxCarry;
    use bevy::math::Vec2;
    use bevy::prelude::Entity;

    /// On the crossing frame the foreground is carried the whole way (it does
    /// not move on screen); while the camera stands still it stays carried,
    /// whatever the clock does; it eases as the camera travels, and two
    /// crossings in a row add up.
    #[test]
    fn the_foreground_is_carried_through_a_crossing_and_eases_with_the_camera() {
        let mut carry = PortalParallaxCarry::default();
        let (before, after) = (Vec2::new(0.0, 0.0), Vec2::new(256.0, 0.0));
        carry.carry(None, before, after);
        assert_eq!(carry.at(None, after), Vec2::new(256.0, 0.0), "all of it where the crossing put the camera");
        let travelled = carry.at(None, after + Vec2::new(0.0, 64.0));
        assert!(travelled.x < 256.0 && travelled.x > 100.0, "easing with travel in any direction: {travelled:?}");
        assert!(carry.at(None, after + Vec2::new(600.0, 0.0)).x < 3.0, "caught up after a long walk");
        let again = after + Vec2::new(0.0, 64.0);
        carry.carry(None, again, again + Vec2::new(-256.0, 0.0));
        assert!((carry.at(None, again + Vec2::new(-256.0, 0.0)).x - (travelled.x - 256.0)).abs() < 1e-3, "crossings add");
    }

    /// A crossing carries the foreground of the view that crossed, and no
    /// other view's (review of 15d0cf99c, finding C).
    #[test]
    fn a_crossing_in_one_view_carries_no_other_views_foreground() {
        let (left, right) = (Entity::from_raw_u32(7).unwrap(), Entity::from_raw_u32(9).unwrap());
        let mut carry = PortalParallaxCarry::default();
        carry.carry(Some(left), Vec2::ZERO, Vec2::new(256.0, 0.0));
        assert_eq!(carry.at(Some(left), Vec2::new(256.0, 0.0)), Vec2::new(256.0, 0.0));
        assert_eq!(carry.at(Some(right), Vec2::new(256.0, 0.0)), Vec2::ZERO);
    }
}
