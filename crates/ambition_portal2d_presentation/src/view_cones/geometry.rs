//! Portal view-cone geometry pipeline: the rebuild key, aperture line-of-sight
//! + occlusion, the clipped cone polygon, and its UV/vertex computation.

use super::*;

/// What forces a full rig rebuild (vs. a cheap per-frame geometry update): the
/// world-space render transform (size) and the capture texture dims (derived
/// from world extent × density and the exit portal's surface axis).
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct RebuildKey {
    pub(crate) world_size: Vec2,
    pub(crate) tex: UVec2,
}

/// The capture texture dims for a rig: the LONG side covers the exit's
/// along-surface (lateral) axis at the configured density up to the cap; the
/// SHORT side covers the bounded window depth. A wall exit is tall-thin, a
/// floor/ceiling exit wide-short.
pub(crate) fn capture_dims(
    budget: &EffectivePortalCaptureBudget,
    config: &PortalViewConeConfig,
    world_size: Vec2,
    exit_normal: Vec2,
    capture_frame: Option<CaptureCameraFrame>,
    screen_scale: Vec2,
) -> UVec2 {
    if config.capture_camera_mode == PortalCaptureCameraMode::MappedCameraSnapshot {
        let source_size = capture_frame
            .map(|frame| frame.shown)
            .unwrap_or(Vec2::new(800.0, 450.0))
            .max(Vec2::splat(1.0));
        // `texels_per_world_px = 1.0` means "pixel-perfect": the main camera
        // renders each world pixel at `screen_scale` physical pixels on each
        // axis, and the capture is the view's rect, so its texels are the
        // view's pixels. A texture of another size is resampled into the
        // window, and the window reads blurrier than the world around it.
        // `max_resolution` caps the memory, with one scale for both axes.
        let density = budget.texels_per_world_px.max(0.05) * screen_scale;
        let max_side = budget.max_resolution.max(256);
        let size = (source_size * density).round().max(Vec2::ONE);
        let scale = (max_side as f32 / size.max_element()).min(1.0);
        return (size * scale).round().max(Vec2::ONE).as_uvec2();
    }
    let density = budget.texels_per_world_px.max(0.05);
    let long = ((world_size.x.max(world_size.y) * density) as u32)
        .clamp(256, budget.max_resolution.max(256));
    let max_depth = config
        .dynamic_depth_close
        .max(config.static_depth)
        .max(config.min_depth);
    let short = (((max_depth * 2.0 * density) as u32).next_power_of_two()).clamp(64, 512);
    if exit_normal.x.abs() > 0.5 {
        UVec2::new(short, long) // wall exit: lateral runs vertically
    } else {
        UVec2::new(long, short) // floor/ceiling exit: lateral runs horizontally
    }
}

/// Per-frame render data for the (world-clipped) window polygon: fan-mesh
/// positions + UVs + indices, the mesh world translation, and the capture
/// camera's frame.
pub(crate) struct ConeRender {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 2]>,
    pub(crate) indices: Vec<u32>,
    pub(crate) centroid: Vec3,
    /// Entry-side world polygon after clipping to the active portal view rect.
    pub(crate) entry_poly_world: Vec<Vec2>,
    /// Source-side world vertices after mapping `entry_poly_world` through the portal pair.
    pub(crate) mapped_source_vertices: Vec<Vec2>,
    /// The capture this frame wants: what the window's UVs are into, when
    /// the capture is taken this frame.
    pub(crate) capture: CaptureCameraFrame,
}

impl ConeRender {
    pub(crate) fn sample_capture(&mut self, frame: CaptureCameraFrame) {
        for (uv, point) in self.uvs.iter_mut().zip(&self.mapped_source_vertices) {
            *uv = frame.uv(*point);
        }
    }

    /// Keep the mapped view's texel grid. Include one texel for filtering at
    /// the edge. Use size classes and keep capacity while the rig is live.
    pub(crate) fn crop_capture(&mut self, full: UVec2, previous: UVec2) -> UVec2 {
        let projected = self.mapped_source_vertices.iter().map(|&point| {
            Vec2::from_array(self.capture.uv(point)) * full.as_vec2()
        });
        let (min, max) = projected.fold((full.as_vec2(), Vec2::ZERO), |(min, max), p| {
            (min.min(p), max.max(p))
        });
        let min = (min.floor() - Vec2::ONE).max(Vec2::ZERO).as_uvec2();
        let max = (max.ceil() + Vec2::ONE).min(full.as_vec2()).as_uvec2();
        let needed = (max - min).max(UVec2::ONE);
        let size = UVec2::new(needed.x.next_power_of_two(), needed.y.next_power_of_two())
            .max(previous)
            .min(full);
        let origin = min.min(full - size);
        let rect = size.as_vec2() / full.as_vec2();
        let shift = ((origin.as_vec2() + size.as_vec2() * 0.5) / full.as_vec2() - 0.5)
            * self.capture.size;
        self.capture.center += self.capture.axis * shift.x + self.capture.down() * shift.y;
        self.capture.size *= rect;
        self.capture.shown *= rect;
        self.sample_capture(self.capture);
        size
    }
}

/// Destination-side camera frame for a capture: the world rect it frames,
/// turned so its `+x` runs along `axis`. A capture of a pair the portal map
/// turns is turned with it, so it is the view's size at every angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CaptureCameraFrame {
    pub(crate) center: Vec2,
    pub(crate) size: Vec2,
    /// Its `+x` in the world (unit). Its `+y` (texture down) is
    /// [`Self::down`].
    pub(crate) axis: Vec2,
    /// The size its picture covers where it is shown. A scaling pair frames
    /// a rect its scale times the view's, and the texture is made for the
    /// view's size, so a magnified window is as sharp as the world around it.
    pub(crate) shown: Vec2,
}

impl CaptureCameraFrame {
    /// The axis-aligned rect from `min` to `max`.
    pub(crate) fn aligned(min: Vec2, max: Vec2) -> Self {
        Self { center: (min + max) * 0.5, size: max - min, axis: Vec2::X, shown: max - min }
    }

    /// Its `+y` in the world: texture down.
    pub(crate) fn down(&self) -> Vec2 {
        Vec2::new(-self.axis.y, self.axis.x)
    }

    /// The texture coordinate of world point `s`, flip-free: world y-down and
    /// texture v-down agree (the render y-flip cancels between camera and
    /// capture).
    pub(crate) fn uv(&self, s: Vec2) -> [f32; 2] {
        let d = s - self.center;
        let size = self.size.max(Vec2::splat(1e-6));
        [
            (d.dot(self.axis) / size.x + 0.5).clamp(0.0, 1.0),
            (d.dot(self.down()) / size.y + 0.5).clamp(0.0, 1.0),
        ]
    }

    pub(crate) fn visible_half(&self, origin: Vec2, inward: Vec2) -> Vec3 {
        let axis = Vec2::new(self.axis.dot(inward), self.down().dot(inward)) * self.size;
        let offset = (self.center - origin).dot(inward) - 0.5 * axis.element_sum();
        axis.extend(offset)
    }

    /// The width and height of the frame along the world axes.
    pub(super) fn world_extent(self) -> Vec2 {
        self.axis.abs() * self.size.x + self.down().abs() * self.size.y
    }

    /// The axis-aligned bounds of the rect it frames, as `(min, max)`.
    pub(crate) fn bounds(&self) -> (Vec2, Vec2) {
        let half = self.world_extent() * 0.5;
        (self.center - half, self.center + half)
    }

    /// The area it frames.
    pub(crate) fn area(&self) -> f32 {
        self.size.x * self.size.y
    }

    /// `poly` clipped to the rect it frames, in the rect's own axes (a
    /// convex polygon stays convex). An unturned rect clips by its bounds.
    pub(crate) fn clip(&self, poly: &[Vec2]) -> Vec<Vec2> {
        if self.axis == Vec2::X {
            let (min, max) = self.bounds();
            return clip_polygon_to_rect(poly, min, max);
        }
        let (axis, down) = (self.axis, self.down());
        let local: Vec<Vec2> = poly
            .iter()
            .map(|p| {
                let d = *p - self.center;
                Vec2::new(d.dot(axis), d.dot(down))
            })
            .collect();
        let half = self.size * 0.5;
        clip_polygon_to_rect(&local, -half, half)
            .into_iter()
            .map(|l| self.center + axis * l.x + down * l.y)
            .collect()
    }

    /// The camera's turn in the render frame (y up), where its `+x` runs
    /// along `axis`.
    pub(crate) fn render_rotation(&self) -> Quat {
        Quat::from_rotation_z(f32::atan2(-self.axis.y, self.axis.x))
    }
}

/// Sutherland–Hodgman clip of a convex polygon to an axis-aligned rect. The
/// wedge legitimately reaches the half-plane limit; the WORLD bounds are its
/// only honest clip (no arbitrary lateral clamp), and clipping before building
/// the mesh keeps the capture rect — and therefore the texel density — tight.
pub(crate) fn clip_polygon_to_rect(poly: &[Vec2], min: Vec2, max: Vec2) -> Vec<Vec2> {
    // (axis, bound, keep_less_than)
    let planes = [
        (0usize, min.x, false),
        (0usize, max.x, true),
        (1usize, min.y, false),
        (1usize, max.y, true),
    ];
    let mut current: Vec<Vec2> = poly.to_vec();
    for (axis, bound, keep_lt) in planes {
        if current.is_empty() {
            break;
        }
        let inside = |p: Vec2| {
            let c = if axis == 0 { p.x } else { p.y };
            if keep_lt {
                c <= bound
            } else {
                c >= bound
            }
        };
        let cross = |a: Vec2, b: Vec2| {
            let (ca, cb) = if axis == 0 { (a.x, b.x) } else { (a.y, b.y) };
            let t = (bound - ca) / (cb - ca);
            a + (b - a) * t
        };
        let mut next = Vec::with_capacity(current.len() + 2);
        for i in 0..current.len() {
            let a = current[i];
            let b = current[(i + 1) % current.len()];
            match (inside(a), inside(b)) {
                (true, true) => next.push(b),
                (true, false) => next.push(cross(a, b)),
                (false, true) => {
                    next.push(cross(a, b));
                    next.push(b);
                }
                (false, false) => {}
            }
        }
        current = next;
    }
    current
}

/// A `&[Aabb]` as a [`SolidWorldQuery`] so the LOS raycast can reuse
/// `raycast_solids` over the host-supplied occluder snapshot.
pub(crate) struct SliceSolids<'a>(&'a [ae::Aabb]);
impl SolidWorldQuery for SliceSolids<'_> {
    fn for_each_solid_aabb(&self, _include_one_way: bool, visit: &mut dyn FnMut(ae::Aabb)) {
        for a in self.0 {
            visit(*a);
        }
    }
}

/// Pull LOS sample points slightly inward from the body corners so a corner
/// that is flush against a wall does not sneak through as "clear" by exact
/// point geometry.
const LOS_SAMPLE_INSET: f32 = 2.0;
/// Lift LOS aperture samples away from the portal host face so rays do not land
/// exactly on the uncarved wall/floor geometry.
pub(super) const APERTURE_LOS_SURFACE_LIFT: f32 = 12.0;
const APERTURE_LOS_TARGET_BACKOFF: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ApertureLosRay {
    pub(crate) origin: Vec2,
    pub(crate) target: Vec2,
    pub(crate) hit: Option<Vec2>,
}

fn aperture_tangent(enter: &PortalAperture) -> Vec2 {
    let tangent = Vec2::new(-enter.frame.normal.y, enter.frame.normal.x);
    if tangent.length_squared() > f32::EPSILON {
        tangent.normalize()
    } else {
        Vec2::X
    }
}

fn aperture_half_width(enter: &PortalAperture) -> f32 {
    // Support radius of the axis-aligned portal AABB along the portal surface.
    // For the current cardinal portal frames this picks X for floors/ceilings
    // and Y for walls, while staying correct if a future frame stores a rotated
    // unit normal.
    enter.half_length
}

pub(crate) struct ApertureLosTargets {
    points: [Vec2; 3],
    len: usize,
}

impl ApertureLosTargets {
    pub(crate) fn as_slice(&self) -> &[Vec2] {
        &self.points[..self.len]
    }
}

pub(crate) fn aperture_los_targets(
    enter: &PortalAperture,
    quality: PortalApertureLosQuality,
) -> ApertureLosTargets {
    let center = enter.frame.origin + enter.frame.normal * APERTURE_LOS_SURFACE_LIFT;
    match quality {
        PortalApertureLosQuality::Low => ApertureLosTargets {
            points: [center, center, center],
            len: 1,
        },
        PortalApertureLosQuality::Medium => {
            let tangent = aperture_tangent(enter);
            let half_width = aperture_half_width(enter);
            ApertureLosTargets {
                points: [
                    center - tangent * half_width,
                    center,
                    center + tangent * half_width,
                ],
                len: 3,
            }
        }
    }
}

pub(crate) fn aperture_los_ray_to(
    eye: Vec2,
    target: Vec2,
    occluders: &[ae::Aabb],
) -> ApertureLosRay {
    let d = target - eye;
    let dist = d.length();
    if dist < 2.0 {
        return ApertureLosRay {
            origin: eye,
            target,
            hit: None,
        };
    }
    let hit = raycast_solids(
        &SliceSolids(occluders),
        eye,
        d,
        (dist - APERTURE_LOS_TARGET_BACKOFF).max(0.0),
        false,
    )
    .map(|(hit, _)| hit);
    ApertureLosRay {
        origin: eye,
        target,
        hit,
    }
}

/// Original low-quality LOS ray helper: one ray from `eye` to the lifted center
/// of the finite aperture. Kept for tests that pin the center-only behavior.
#[cfg(test)]
pub(crate) fn aperture_los_ray(
    eye: Vec2,
    enter: &PortalAperture,
    occluders: &[ae::Aabb],
) -> ApertureLosRay {
    let target = aperture_los_targets(enter, PortalApertureLosQuality::Low).as_slice()[0];
    aperture_los_ray_to(eye, target, occluders)
}

pub(crate) fn aperture_los_rays(
    eye: Vec2,
    enter: &PortalAperture,
    occluders: &[ae::Aabb],
    quality: PortalApertureLosQuality,
) -> Vec<ApertureLosRay> {
    aperture_los_targets(enter, quality)
        .as_slice()
        .iter()
        .copied()
        .map(|target| aperture_los_ray_to(eye, target, occluders))
        .collect()
}

pub(crate) fn aperture_visibility_fraction(
    eye: Vec2,
    enter: &PortalAperture,
    occluders: &[ae::Aabb],
    quality: PortalApertureLosQuality,
) -> f32 {
    let targets = aperture_los_targets(enter, quality);
    let samples = targets.as_slice();
    if samples.is_empty() {
        return 0.0;
    }
    let clear = samples
        .iter()
        .copied()
        .filter(|target| aperture_los_ray_to(eye, *target, occluders).hit.is_none())
        .count();
    clear as f32 / samples.len() as f32
}

pub(crate) fn inset_viewer_corners(eye: Vec2, half_size: Vec2) -> [Vec2; 4] {
    let inset = Vec2::splat(LOS_SAMPLE_INSET).min(half_size.max(Vec2::ZERO));
    let h = (half_size - inset).max(Vec2::ZERO);
    [
        eye + Vec2::new(-h.x, -h.y),
        eye + Vec2::new(h.x, -h.y),
        eye + Vec2::new(h.x, h.y),
        eye + Vec2::new(-h.x, h.y),
    ]
}

/// Is the line of sight from `eye` to the aperture blocked by a solid? The
/// target is lifted a little OFF the surface (along the normal) so the ray
/// never has to land exactly on the host face — a grazing ray along a shared
/// floor line would otherwise clip the (uncarved) host blocks themselves —
/// and the cast still stops short of the lifted point. Uses the original
/// low-quality center ray for compatibility with existing tests.
#[cfg(test)]
pub(crate) fn aperture_occluded(eye: Vec2, enter: &PortalAperture, occluders: &[ae::Aabb]) -> bool {
    aperture_visibility_fraction(eye, enter, occluders, PortalApertureLosQuality::Low) <= 0.0
}

/// One frame's window plan for a pair: the minimum cone, the visible wedge, and
/// the target blend between them. `target == 0` means no viewer sample has LOS
/// into either relevant aperture chart, so the renderer hides the capture
/// window outright. The minimum cone is only a visible lower bound once LOS has
/// admitted the window.
pub(crate) struct ConePlan {
    pub(crate) min: ViewCone,
    pub(crate) wedge: ViewCone,
    pub(crate) target: f32,
    /// The window has no ease: a window of a fixed size (`Static`).
    pub(crate) immediate: bool,
    /// The window is closed because the viewer's centre is not in front of
    /// its face. It goes at once: it would draw its image of the viewer's own
    /// side over that side.
    pub(crate) cut: bool,
    /// How far the drawn window goes on to the whole half-plane behind the
    /// face, 0.0 to 1.0 ([`flush_with_the_face`]): 1.0 when the viewer
    /// touches the opening.
    pub(crate) flush: f32,
    pub(crate) debug: ConePlanDebug,
}

/// How far (world px, body edge to the opening) a viewer pulls its window
/// flush with the face: the side rays turn the last way onto the plane, so
/// the picture behind the face is all the far side's.
const FLUSH_REACH: f32 = 24.0;

/// How far a viewer whose body edge is `edge_distance` from the opening
/// pulls its window flush with the face ([`ConePlan::flush`]). It goes with
/// where the viewer is, not with time: the windows of a pair are flush on
/// both sides of a crossing, and the crossing frame changes one whole
/// half-plane for the other. A window short of the half-plane left a sliver
/// beside the face past each end of the opening, and the sliver changed sides
/// at the crossing (Jon 2026-10-16).
pub(crate) fn flush_with_the_face(edge_distance: f32) -> f32 {
    smooth01(1.0 - edge_distance.max(0.0) / FLUSH_REACH)
}

/// Whether a viewer at `eye` has come through the pair to `partner`'s other
/// end: its centre is behind `partner`'s face. With a partner window that was
/// open the frame before, that is a crossing (a viewer in front of a face is
/// behind it one frame later only when the pair carried it), and the window
/// of this end takes the partner's blend.
///
/// The measure does not ask for a line of sight. At the door of a thin wall
/// two corners of the body are past the plane when the centre crosses, and a
/// rule that waited for the whole view opened the far window from nothing:
/// the picture was the bare world for some frames at each crossing.
/// Does the window of `portal` take its viewer over from `partner`'s? When
/// the viewer's body crossed into `portal` (the sim says so), or its eye is
/// behind `partner` (a crossing the eye shows: two ends that face each other
/// across open space leave the eye in front of both, so the eye alone cannot
/// tell).
pub(crate) fn takes_over(viewer: &PortalViewer, portal: ambition_portal2d::PortalChannel, partner: &PlacedPortal) -> bool {
    viewer.crossed_into == Some(portal) || came_through(viewer.eye, partner)
}

pub(crate) fn came_through(eye: Vec2, partner: &PlacedPortal) -> bool {
    (eye - partner.pos).dot(partner.normal) < 0.0
}

/// How far the viewer's body is into this opening, 0.0 to 1.0: 0.0 while all
/// of it is in front of the face, 1.0 when its centre is on the plane.
///
/// A window near its viewer covers most of the screen, and that is what makes
/// a crossing seamless. A portal that a body opens in the open air comes to
/// the viewer instead: a boss's blow opened one over the player's head, and
/// the whole screen was the far side while the blow landed. So the window of
/// a held portal is a funnel, and widens to the whole view by this. It goes
/// with where the viewer is, not with time or speed, so it is the same on
/// both sides of a crossing, and a body knocked at the face does not open it.
pub(crate) fn share_through(viewer: &PortalViewer, enter: &PortalAperture) -> f32 {
    let from = viewer.eye - enter.frame.origin;
    let (n, t) = (enter.frame.normal, enter.frame.tangent());
    let radius = viewer.half_size.dot(n.abs());
    if radius <= 0.0 || from.dot(t).abs() > enter.half_length {
        return 0.0;
    }
    let share = (radius - from.dot(n).abs()) / radius;
    smooth01(share.clamp(0.0, 1.0))
}

/// Below this blend a window that eases shut is shut.
const BLEND_SHUT: f32 = 0.01;

/// The blend a window goes on with this frame, from the blend it had
/// (`before`, 0.0 for a closed window) toward its plan's target. 0.0 is a
/// closed window.
///
/// A window opens and closes with an ease, each time: a snap reads as a
/// fault in the world. Two cases are not an ease from the window's own blend:
///
/// - A window that opens when its viewer has come through the pair took the
///   viewer from its partner. The two are one window seen from its two
///   sides, so it goes on from the partner's blend (`taken_over`), and the
///   picture does not change at the crossing. `taken_over` is 0.0 for a
///   window that took no viewer ([`came_through`]).
/// - A window that is `cut` goes at once.
///
/// `step` is the part of the way to the target that one frame goes.
/// The shape a window is drawn with, in its portal's own frame: how deep its
/// far edge is behind the face, and the turn of each side ray from straight
/// back (radians, toward `+tangent`). The near edge is the aperture.
///
/// A window eases in these, not in its corners: a far corner sits at a ray
/// clamp a hundred thousand pixels out, so a corner eased by a sixth in one
/// frame swept most of the screen (measured: a window at blend 0.17 already
/// covered 74% of the view). In depth and angles it opens out of its
/// aperture, turns and deepens a little each frame, and shuts back into it;
/// and it stays on its portal when the portal moves or turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowShape {
    pub(crate) depth: f32,
    pub(crate) lo: f32,
    pub(crate) hi: f32,
}

impl WindowShape {
    /// Shut: no depth, its rays straight back from the aperture's ends.
    pub(crate) const SHUT: Self = Self { depth: 0.0, lo: 0.0, hi: 0.0 };
    /// The steepest side ray a cone's shape has, short of parallel to the
    /// face.
    const MAX_TURN: f32 = 1.55;
    /// A side ray on the face: the window is flush with it ([`Self::flushed`]).
    /// Past [`Self::MAX_TURN`] the ray's near end goes out along the face too,
    /// so at this turn the window is the whole half-plane behind the face.
    const FLUSH_TURN: f32 = std::f32::consts::FRAC_PI_2 - 1.0e-3;

    /// Drawn with no area: a window with this shape is not drawn.
    pub(crate) fn is_shut(&self) -> bool {
        self.depth < 0.5
    }

    /// The shape of `cone`, its depth held to `reach`: a far edge past the
    /// view's diagonal is off the view, so a deeper one draws the same.
    pub(crate) fn of(cone: &ViewCone, enter: &PortalAperture, reach: f32) -> Self {
        let local = cone.entry_quad.map(|p| enter.frame.to_local(p));
        let h = enter.half_length;
        let depth = (-local[2].y).max(-local[3].y).max(0.0);
        let d = depth.max(1.0e-3);
        Self {
            depth: depth.min(reach),
            lo: ((local[3].x + h) / d).atan().clamp(-Self::MAX_TURN, Self::MAX_TURN),
            hi: ((local[2].x - h) / d).atan().clamp(-Self::MAX_TURN, Self::MAX_TURN),
        }
    }

    /// This shape cut to a short funnel behind the face, for a portal that a
    /// body holds in the open ([`share_through`]): as deep as the opening
    /// is long, its sides a little wider than straight back.
    pub(crate) fn funnelled(self, half_length: f32) -> Self {
        const TURN: f32 = 0.35;
        Self {
            depth: self.depth.min(half_length * 2.0),
            lo: self.lo.clamp(-TURN, TURN),
            hi: self.hi.clamp(-TURN, TURN),
        }
    }

    /// This shape `k` of the way to the whole half-plane behind the face,
    /// `reach` deep ([`ConePlan::flush`]). A shut window stays shut.
    pub(crate) fn flushed(self, k: f32, reach: f32) -> Self {
        if self.is_shut() || k <= 0.0 {
            return self;
        }
        self.eased_toward(Self { depth: reach, lo: -Self::FLUSH_TURN, hi: Self::FLUSH_TURN }, k)
    }

    /// `k` of the way from this shape to `to` (an exponential ease, by frame).
    pub(crate) fn eased_toward(self, to: Self, k: f32) -> Self {
        let k = k.clamp(0.0, 1.0);
        Self {
            depth: self.depth + (to.depth - self.depth) * k,
            lo: self.lo + (to.lo - self.lo) * k,
            hi: self.hi + (to.hi - self.hi) * k,
        }
    }

    /// The cone this shape draws through `enter` now.
    pub(crate) fn cone(
        &self,
        enter: &PortalAperture,
        exit: &PortalAperture,
        convention: ambition_portal2d::pieces::MapConvention,
    ) -> ViewCone {
        let (o, t, n, h) = (enter.frame.origin, enter.frame.tangent(), enter.frame.normal, enter.half_length);
        let far = |turn: f32, from: f32| {
            (from + turn.clamp(-Self::FLUSH_TURN, Self::FLUSH_TURN).tan() * self.depth)
                .clamp(-RAY_LATERAL_CLAMP, RAY_LATERAL_CLAMP)
        };
        // How far a side's near end goes out along the face past the
        // aperture's end: none up to `MAX_TURN`, the window's depth (the
        // view's diagonal at most) at `FLUSH_TURN`.
        let along = |outward: f32| {
            self.depth * smooth01((outward - Self::MAX_TURN) / (Self::FLUSH_TURN - Self::MAX_TURN))
        };
        ambition_portal2d::cone_from_entry_quad(
            [
                o - t * (h + along(-self.lo)),
                o + t * (h + along(self.hi)),
                o + t * far(self.hi, h) - n * self.depth,
                o + t * far(self.lo, -h) - n * self.depth,
            ],
            enter,
            exit,
            convention,
        )
    }
}

/// Is all of the opening behind the way `v` faces? An eye that faces no
/// way has nothing behind it.
pub(crate) fn behind_the_viewer(v: &PortalViewer, aperture: &PortalAperture) -> bool {
    if v.forward == Vec2::ZERO {
        return false;
    }
    let half = aperture.frame.tangent() * aperture.half_length;
    [aperture.frame.origin - half, aperture.frame.origin + half]
        .iter()
        .all(|end| (*end - v.eye).dot(v.forward) < 0.0)
}

pub(crate) fn eased_blend(before: f32, plan: &ConePlan, taken_over: f32, step: f32) -> f32 {
    if plan.cut {
        return 0.0;
    }
    if plan.immediate {
        return plan.target;
    }
    // A window that takes its viewer over from its partner is the picture of
    // where the viewer just was, which was drawn whole: it takes its place
    // whole on that frame, not easing in (Jon 2026-10-16).
    if before <= 0.0 && taken_over > 0.0 {
        return plan.target.max(taken_over);
    }
    let next = before + (plan.target - before) * step.clamp(0.0, 1.0);
    if plan.target <= 0.0 && next < BLEND_SHUT {
        0.0
    } else {
        next
    }
}

/// Derived per-frame geometry diagnostics for a [`ConePlan`]. These values are
/// mirrored into the F8/debug-dump text using the same field names so that UI,
/// dump, and code stay grep-compatible during portal tuning.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ConePlanDebug {
    pub(crate) edge_distance_to_aperture: Option<f32>,
    pub(crate) half_plane_preview_alpha: f32,
    pub(crate) finite_depth: Option<f32>,
    pub(crate) half_plane_depth: Option<f32>,
    pub(crate) finite_lateral_limit: Option<f32>,
    pub(crate) half_plane_lateral_limit: Option<f32>,
    pub(crate) finite_wedge_source_size: Option<Vec2>,
    pub(crate) half_plane_wedge_source_size: Option<Vec2>,
}

#[derive(Clone, Copy)]
struct VisibleEyeCandidate {
    wedge_eye: Vec2,
    los_origin: Vec2,
    los_frame: PortalAperture,
}

/// Per-portal, per-frame visibility-route evidence used by the debug dump.
/// Fractions are averaged over the same inset body corners that feed
/// [`compute_cone`]. They are diagnostics, not a second source of truth.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct VisibilityRouteSummary {
    pub(crate) face_los_fraction: f32,
    pub(crate) through_portal_los_fraction: f32,
    pub(crate) exit_side_los_fraction: f32,
    pub(crate) face_eye_count: usize,
    pub(crate) through_portal_eye_count: usize,
    pub(crate) exit_side_eye_count: usize,
}

impl VisibilityRouteSummary {
    pub(crate) fn admitted(self) -> bool {
        self.face_los_fraction > 0.0
            || self.through_portal_los_fraction > 0.0
            || self.exit_side_los_fraction > 0.0
    }
}

fn push_unique_eye(eyes: &mut Vec<Vec2>, eye: Vec2) {
    const EPS2: f32 = 1.0e-4;
    if !eyes.iter().any(|e| e.distance_squared(eye) <= EPS2) {
        eyes.push(eye);
    }
}

fn visible_candidate_fraction(
    candidate: VisibleEyeCandidate,
    enter: &PortalAperture,
    occluders: &[ae::Aabb],
    quality: PortalApertureLosQuality,
) -> Option<f32> {
    if (candidate.wedge_eye - enter.frame.origin).dot(enter.frame.normal) <= 0.0 {
        return None;
    }
    let fraction = aperture_visibility_fraction(
        candidate.los_origin,
        &candidate.los_frame,
        occluders,
        quality,
    );
    if fraction > 0.0 {
        Some(fraction)
    } else {
        None
    }
}

fn body_edge_distance_to_aperture(viewer: &PortalViewer, frame: &PortalAperture) -> f32 {
    let center_front = (viewer.eye - frame.frame.origin).dot(frame.frame.normal);
    let tangent = aperture_tangent(frame);
    let center_lateral = (viewer.eye - frame.frame.origin).dot(tangent).abs();
    let normal_radius = viewer.half_size.dot(Vec2::new(
        frame.frame.normal.x.abs(),
        frame.frame.normal.y.abs(),
    ));
    let lateral_radius = viewer
        .half_size
        .dot(Vec2::new(tangent.x.abs(), tangent.y.abs()));
    let front_gap = (center_front - normal_radius).max(0.0);
    let lateral_gap = (center_lateral - aperture_half_width(frame) - lateral_radius).max(0.0);
    Vec2::new(front_gap, lateral_gap).length()
}

fn preview_half_plane_alpha(edge_distance: f32, config: &PortalViewConeConfig) -> f32 {
    let full = config.half_plane_preview_full_distance.max(0.0);
    if full <= f32::EPSILON {
        return 0.0;
    }
    let blend = config.half_plane_preview_blend_distance.max(0.0);
    let raw = if edge_distance <= full {
        1.0
    } else if blend <= f32::EPSILON {
        0.0
    } else {
        ((full + blend - edge_distance) / blend).clamp(0.0, 1.0)
    };
    let eased = smooth01(raw);
    eased * eased
}

fn preview_proximity_alpha(edge_distance: f32, config: &PortalViewConeConfig) -> f32 {
    let full = config.half_plane_preview_full_distance.max(0.0);
    let blend = config.half_plane_preview_blend_distance.max(0.0);
    let start = full + blend;
    if start <= f32::EPSILON {
        return if edge_distance <= full { 1.0 } else { 0.0 };
    }
    let raw = if edge_distance <= full {
        1.0
    } else if blend <= f32::EPSILON {
        0.0
    } else {
        ((start - edge_distance) / blend).clamp(0.0, 1.0)
    };
    smooth01(raw)
}

/// How much solid host material sits behind `enter`'s face — delegated to the
/// shared core measurement ([`ambition_portal2d::measure_host_depth`]) so the
/// window depth clip, the transit rescue, and the carve all agree on where a
/// wall ends.
pub(crate) fn host_depth_limit(
    enter: &PortalAperture,
    occluders: &[ae::Aabb],
    probe_depth: f32,
) -> f32 {
    ambition_portal2d::measure_host_depth(occluders, &enter.frame, probe_depth)
}

/// Effectively-unclamped lateral bound for the wedge rays. The wedge's far
/// corners must stay ON the true sight rays through the aperture endpoints —
/// clamping them to a "reasonable" lateral limit bends the rays inward and
/// turns a near-half-plane view into an arbitrary ~45° trapezoid. The render
/// stage clips the polygon to the active viewport before building the mesh
/// and the capture rect, so the viewport is the only honest lateral bound;
/// this constant exists purely to keep f32 arithmetic comfortable.
const RAY_LATERAL_CLAMP: f32 = 1.0e5;

pub(crate) fn visibility_route_summary(
    portal: &PlacedPortal,
    partner: &PlacedPortal,
    config: &PortalViewConeConfig,
    viewer: Option<&PortalViewer>,
    convention: ambition_portal2d::pieces::MapConvention,
) -> VisibilityRouteSummary {
    let Some(v) = viewer.filter(|v| v.present) else {
        return VisibilityRouteSummary::default();
    };
    let enter = portal.aperture();
    let exit = partner.aperture();
    let corners = inset_viewer_corners(v.eye, v.half_size);
    let mut summary = VisibilityRouteSummary::default();
    for &corner in &corners {
        let direct_candidate = VisibleEyeCandidate {
            wedge_eye: corner,
            los_origin: corner,
            los_frame: enter,
        };
        let direct_fraction = visible_candidate_fraction(
            direct_candidate,
            &enter,
            &v.occluders,
            config.aperture_los_quality,
        )
        .unwrap_or(0.0);
        summary.face_los_fraction += direct_fraction;
        if direct_fraction > 0.0 {
            summary.face_eye_count += 1;
        }

        if let Some((resolved, via_partner)) = window_eye(&enter, &exit, corner, convention) {
            if config
                .visibility_mode
                .admit_through_portal(direct_fraction, via_partner)
            {
                let candidate = VisibleEyeCandidate {
                    wedge_eye: resolved,
                    los_origin: corner,
                    los_frame: if via_partner { exit } else { enter },
                };
                let fraction = visible_candidate_fraction(
                    candidate,
                    &enter,
                    &v.occluders,
                    config.aperture_los_quality,
                )
                .unwrap_or(0.0);
                summary.through_portal_los_fraction += fraction;
                if fraction > 0.0 {
                    summary.through_portal_eye_count += 1;
                }
            }
        }

        if config.visibility_mode.admit_exit_side(direct_fraction)
            && (corner - exit.frame.origin).dot(exit.frame.normal) < 0.0
        {
            let candidate = VisibleEyeCandidate {
                wedge_eye: ambition_portal2d::pieces::map_through(corner, &exit, &enter, convention),
                los_origin: corner,
                los_frame: exit,
            };
            let fraction = visible_candidate_fraction(
                candidate,
                &enter,
                &v.occluders,
                config.aperture_los_quality,
            )
            .unwrap_or(0.0);
            summary.exit_side_los_fraction += fraction;
            if fraction > 0.0 {
                summary.exit_side_eye_count += 1;
            }
        }
    }

    let denom = corners.len() as f32;
    summary.face_los_fraction /= denom;
    summary.through_portal_los_fraction /= denom;
    summary.exit_side_los_fraction /= denom;
    summary
}

/// The window plan for one portal pair this frame. LOS is the hard admission
/// gate in dynamic mode, but [`PortalViewConeVisibilityMode`] controls which
/// evidence routes can admit and shape the visible wedge. Static mode bypasses
/// viewer LOS and uses the authored static cone; off mode closes the window.
/// The optional half-plane preview is an art-directed assist layered on top of
/// visible LOS geometry; setting
/// [`PortalViewConeConfig::half_plane_preview_full_distance`] to `0.0` leaves
/// only exact LOS-derived geometry at the configured ray fidelity.
/// How far behind a face a viewer's centre can be, in world px, and still be
/// in front of it for its window (`compute_cone`).
const BEHIND_FACE_TOLERANCE: f32 = 2.0;

pub(crate) fn compute_cone(
    portal: &PlacedPortal,
    partner: &PlacedPortal,
    config: &PortalViewConeConfig,
    viewer: Option<&PortalViewer>,
    world_size: Vec2,
    convention: ambition_portal2d::pieces::MapConvention,
) -> ConePlan {
    compute_cone_in_view(portal, partner, config, viewer, world_size, convention, None)
}

pub(super) fn compute_cone_in_view(
    portal: &PlacedPortal,
    partner: &PlacedPortal,
    config: &PortalViewConeConfig,
    viewer: Option<&PortalViewer>,
    world_size: Vec2,
    convention: ambition_portal2d::pieces::MapConvention,
    sight: Option<&super::nested::Sight>,
) -> ConePlan {
    let enter = portal.aperture();
    let exit = partner.aperture();
    let closed = || {
        let min = view_cone(&enter, &exit, config.min_depth, config.min_spread, convention);
        ConePlan {
            min,
            wedge: min,
            target: 0.0,
            immediate: false,
            cut: false,
            flush: 0.0,
            debug: ConePlanDebug::default(),
        }
    };

    match config.mode {
        PortalViewConeMode::Off => return closed(),
        PortalViewConeMode::Static => {
            let c = view_cone(&enter, &exit, config.static_depth, config.static_spread, convention);
            return ConePlan {
                min: c,
                wedge: c,
                target: 1.0,
                immediate: true,
                cut: false,
                flush: 0.0,
                debug: ConePlanDebug::default(),
            };
        }
        PortalViewConeMode::Dynamic => {}
    }

    // Lower bound for an admitted window. If LOS admits nothing, the renderer
    // hides the window rather than showing this cone through blocked space.
    let min = view_cone(&enter, &exit, config.min_depth, config.min_spread, convention);
    let closed = |min: ViewCone| ConePlan {
        min,
        wedge: min,
        target: 0.0,
        immediate: false,
        cut: false,
        flush: 0.0,
        debug: ConePlanDebug::default(),
    };
    let Some(v) = viewer.filter(|v| v.present) else {
        return closed(min);
    };
    // On the back of this pair (it came at an opening from behind, as up
    // through a one-way platform): no window until it is wholly past the
    // plane (Jon 2026-10-16).
    if v.on_back_of.is_some_and(|c| c == portal.channel || c == portal.channel.partner()) {
        return closed(min);
    }
    // The picture is ONE chart: the chart of the side the viewer's centre is
    // on. A body that straddles a pair has corners on both sides, and each
    // such corner is an eye that can admit a window; but the window of the
    // side the centre is NOT on would draw its image of the viewer's own
    // side, moved by the pair's map, over that side. So a window opens only
    // for a viewer whose centre is in front of its face. The body changes
    // side when its centre crosses (the portal core's rule), and on that
    // frame the two windows change over: this one is `cut`, and its partner
    // goes on from this one's blend (`eased_blend`).
    //
    // "Behind" has a tolerance: a viewer a hair past a face (the frame its
    // centre crosses, before its position is the far one) still has that
    // face's window, or the picture would show one frame with no window.
    if (v.eye - enter.frame.origin).dot(enter.frame.normal) < -BEHIND_FACE_TOLERANCE {
        // Behind its face. Through the opening, that is a crossing: the
        // window changes over to its partner at once (the cut). Past the
        // face's plane beside the opening (a slope's plane extended, a plank
        // that swings by) nothing crossed, and the window eases shut.
        let along = (v.eye - enter.frame.origin).dot(enter.frame.tangent()).abs();
        let crossed = along <= enter.half_length + v.half_size.max_element();
        return ConePlan { cut: crossed, ..closed(min) };
    }
    // Apertures don't open to observers that turn away (Jon 2026-10-15): an
    // aperture ahead, above or below has a window, and one wholly behind the
    // observer's back has none. Turning round eases the windows behind shut
    // and the ones ahead open.
    //
    // Except very close on its front side (Jon 2026-10-16): a body that has
    // just come out of a portal faces away from it, and where it was must
    // ease out as it walks away, not vanish. Within `turned_away_reach` the
    // window stays, fading with the distance.
    let turned_away = if behind_the_viewer(v, &enter) {
        let reach = config.turned_away_reach;
        let gap = body_edge_distance_to_aperture(v, &enter);
        if reach <= 0.0 || gap >= reach {
            return closed(min);
        }
        smooth01(1.0 - gap.max(0.0) / reach)
    } else {
        1.0
    };
    let corners = inset_viewer_corners(v.eye, v.half_size);
    let mut eyes: Vec<Vec2> = Vec::with_capacity(corners.len() * 3);
    let mut coverage: f32 = 0.0;
    for &corner in &corners {
        let mut best: f32 = 0.0;
        let direct_candidate = VisibleEyeCandidate {
            wedge_eye: corner,
            los_origin: corner,
            los_frame: enter,
        };
        let direct_fraction = if let Some(sight) = sight {
            sight.fraction(corner, &enter, config.aperture_los_quality)
        } else {
            visible_candidate_fraction(
                direct_candidate,
                &enter,
                &v.occluders,
                config.aperture_los_quality,
            ).unwrap_or(0.0)
        };
        if direct_fraction > 0.0 {
            best = best.max(direct_fraction);
            push_unique_eye(&mut eyes, direct_candidate.wedge_eye);
        }

        if let Some((resolved, via_partner)) = sight.is_none().then(|| window_eye(&enter, &exit, corner, convention)).flatten() {
            if config
                .visibility_mode
                .admit_through_portal(direct_fraction, via_partner)
            {
                let candidate = VisibleEyeCandidate {
                    wedge_eye: resolved,
                    los_origin: corner,
                    los_frame: if via_partner { exit } else { enter },
                };
                if let Some(fraction) = visible_candidate_fraction(
                    candidate,
                    &enter,
                    &v.occluders,
                    config.aperture_los_quality,
                ) {
                    best = best.max(fraction);
                    push_unique_eye(&mut eyes, candidate.wedge_eye);
                }
            }
        }

        if sight.is_none() && config.visibility_mode.admit_exit_side(direct_fraction)
            && (corner - exit.frame.origin).dot(exit.frame.normal) < 0.0
        {
            let candidate = VisibleEyeCandidate {
                wedge_eye: ambition_portal2d::pieces::map_through(corner, &exit, &enter, convention),
                los_origin: corner,
                los_frame: exit,
            };
            if let Some(fraction) = visible_candidate_fraction(
                candidate,
                &enter,
                &v.occluders,
                config.aperture_los_quality,
            ) {
                best = best.max(fraction);
                push_unique_eye(&mut eyes, candidate.wedge_eye);
            }
        }

        coverage += best;
    }
    let los_target = coverage / corners.len() as f32;
    if los_target <= 0.0 || eyes.is_empty() {
        return closed(min);
    }

    // No pair is a special case here. A door through a thin wall (opposed
    // faces a wall's thickness apart) takes over the half-plane as each other
    // pair does. Its map is a translation by the wall's thickness, so a pane
    // held to the slab showed the far side moved by that thickness BESIDE the
    // far side itself: a body that crossed was drawn two times, once in the
    // slab and once past it. With the takeover the pane covers the far side
    // too, and the picture is the viewer's chart: the near side as it is, and
    // the far side joined to it at the one seam.
    let host_limit = host_depth_limit(
        &enter,
        sight.map_or(v.occluders.as_slice(), |sight| sight.occluders),
        config.dynamic_depth_close.max(config.min_depth).max(1.0),
    );
    let min = view_cone(
        &enter,
        &exit,
        config.min_depth.min(host_limit),
        config.min_spread,
        convention,
    );

    // Proximity-proportional depth and preview distance use the body-edge gap
    // to this window's own finite aperture, not its infinite host plane: being
    // close in Y while far away laterally still reads as a cone, not as the
    // doorway half-plane limit. Its own, not the nearer of the pair: a window
    // opens for an observer very close to it (Jon 2026-10-25), and standing
    // at one end of a pair opens no window at the other.
    let edge_distance = body_edge_distance_to_aperture(v, &enter);
    let proximity_alpha = preview_proximity_alpha(edge_distance, config);
    let target = los_target * proximity_alpha * turned_away;
    if target <= 0.0 {
        return closed(min);
    }
    let dt = ((edge_distance - config.dynamic_dist_close)
        / (config.dynamic_dist_far - config.dynamic_dist_close).max(1.0))
    .clamp(0.0, 1.0);
    let finite_depth = (config.dynamic_depth_close
        + (config.dynamic_depth_far - config.dynamic_depth_close) * smooth01(dt))
    .min(host_limit);
    // The half-plane preview is the aperture-limit view. It is ALWAYS the
    // aperture-anchored wedge — near edge pinned to the opening, far corners
    // on the true rays through the aperture endpoints — so approaching the
    // portal reads as a view CONE fanning open toward the half-plane, never a
    // laterally-growing strip whose near edge leaves the face. The viewport
    // clip in the render stage bounds it; explicit positive max-lateral
    // values keep the old bounded tuning path for diagnostics.
    let full_half_plane = config.half_plane_preview_max_lateral <= 0.0;
    let half_depth = if full_half_plane {
        world_size.x.max(world_size.y).max(finite_depth)
    } else {
        finite_depth
    };
    let half_plane_lateral_limit = if full_half_plane {
        RAY_LATERAL_CLAMP
    } else {
        config
            .half_plane_preview_max_lateral
            .max(aperture_half_width(&enter) + 1.0)
    };
    let finite_lateral_limit = RAY_LATERAL_CLAMP;
    let finite_wedge = aperture_wedge_multi(
        &enter,
        &exit,
        &eyes,
        finite_depth,
        finite_lateral_limit,
        convention,
    );
    let half_plane_alpha =
        preview_half_plane_alpha(edge_distance, config) * los_target.clamp(0.0, 1.0);
    let mut half_plane_eyes = eyes.clone();
    if half_plane_alpha > 0.0 {
        half_plane_eyes.push(enter.frame.origin + enter.frame.normal * 0.5);
    }
    let half_wedge = if half_plane_alpha > 0.0 {
        aperture_wedge_multi(
            &enter,
            &exit,
            &half_plane_eyes,
            half_depth,
            half_plane_lateral_limit,
            convention,
        )
    } else {
        None
    };
    let debug = ConePlanDebug {
        edge_distance_to_aperture: Some(edge_distance),
        half_plane_preview_alpha: half_plane_alpha,
        finite_depth: Some(finite_depth),
        half_plane_depth: Some(half_depth),
        finite_lateral_limit: Some(finite_lateral_limit),
        half_plane_lateral_limit: Some(half_plane_lateral_limit),
        finite_wedge_source_size: finite_wedge.map(|w| w.source.max - w.source.min),
        half_plane_wedge_source_size: half_wedge.map(|w| w.source.max - w.source.min),
    };
    let wedge = match (finite_wedge, half_wedge) {
        (Some(finite), Some(half)) => blend_cones(&finite, &half, half_plane_alpha, &enter, &exit, convention),
        (Some(finite), None) => finite,
        (None, Some(half)) => {
            if half_plane_alpha > 0.0 {
                blend_cones(&min, &half, half_plane_alpha, &enter, &exit, convention)
            } else {
                return closed(min);
            }
        }
        (None, None) => return closed(min),
    };
    ConePlan {
        min,
        wedge,
        target: target * config.viewer_blend.clamp(0.0, 1.0),
        immediate: false,
        cut: false,
        flush: flush_with_the_face(edge_distance),
        debug,
    }
}

/// Resolve a blended window cone into renderable data: clip the entry quad to
/// the `view` rect (turned with a rolled camera; the wedge's only honest
/// bound — it may legitimately reach the half-plane), map each clipped vertex through the body map, and frame
/// the capture on the clipped source's bounds — so the texture's density is
/// spent only on what the window can actually show. `None` when the clip
/// leaves nothing or the source degenerates.
pub(crate) fn cone_render(
    cone: &ViewCone,
    enter: &PortalAperture,
    exit: &PortalAperture,
    frame: &PortalWorldFrame,
    config: &PortalViewConeConfig,
    view: CaptureCameraFrame,
    z: f32,
    capture_frame: Option<CaptureCameraFrame>,
    convention: ambition_portal2d::pieces::MapConvention,
) -> Option<ConeRender> {
    let poly = match config.source_clip_policy {
        PortalViewConeSourceClipPolicy::AllowClip => cone.entry_quad.to_vec(),
        PortalViewConeSourceClipPolicy::ClampToFrame
        | PortalViewConeSourceClipPolicy::FitToFrame => {
            view.clip(&cone.entry_quad)
        }
    };
    project_window_polygon(poly, enter, exit, frame, z, capture_frame, convention)
}

pub(super) fn project_window_polygon(
    poly: Vec<Vec2>,
    enter: &PortalAperture,
    exit: &PortalAperture,
    frame: &PortalWorldFrame,
    z: f32,
    capture_frame: Option<CaptureCameraFrame>,
    convention: ambition_portal2d::pieces::MapConvention,
) -> Option<ConeRender> {
    if poly.len() < 3 {
        return None;
    }
    // Map the clipped vertices; their bounds are the capture rect.
    let mapped: Vec<Vec2> = poly
        .iter()
        .map(|p| ambition_portal2d::pieces::map_through(*p, enter, exit, convention))
        .collect();
    let capture = capture_frame.unwrap_or_else(|| {
        let (mut smin, mut smax) = (mapped[0], mapped[0]);
        for m in &mapped[1..] {
            smin = smin.min(*m);
            smax = smax.max(*m);
        }
        CaptureCameraFrame::aligned(smin, smax)
    });
    if capture.size.x < 1.0 || capture.size.y < 1.0 {
        return None;
    }
    let render_poly: Vec<Vec2> = poly
        .iter()
        .map(|p| frame.to_render(*p, 0.0).truncate())
        .collect();
    let centroid = render_poly.iter().copied().sum::<Vec2>() / render_poly.len() as f32;
    let positions: Vec<[f32; 3]> = render_poly
        .iter()
        .map(|p| [p.x - centroid.x, p.y - centroid.y, 0.0])
        .collect();
    let uvs: Vec<[f32; 2]> = mapped.iter().map(|m| capture.uv(*m)).collect();
    // Fan triangulation (the clipped polygon stays convex).
    let indices: Vec<u32> = (1..poly.len() as u32 - 1)
        .flat_map(|i| [0, i, i + 1])
        .collect();
    Some(ConeRender {
        positions,
        uvs,
        indices,
        centroid: centroid.extend(z),
        entry_poly_world: poly,
        mapped_source_vertices: mapped,
        capture,
    })
}

#[cfg(test)]
mod tests;
