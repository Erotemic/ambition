//! `CombatVolume` — a hit/hurt shape that can be an axis-aligned box, a rotated
//! box (OBB), or a general convex polygon.
//!
//! The common case is [`Aabb`]: box-vs-box overlap uses the strict
//! [`AabbExt::strict_intersects`] (separating-axis guard plus Parry;
//! edge-touching is a miss). Rotated and convex shapes use Parry's
//! `intersection_test`, so SAT/GJK math is reused. A conservative bounding
//! [`Aabb`] gives every variant an O(1) broad-phase reject before any Parry
//! shape is built.
//!
//! OBB and convex shapes lower to world-space corner points and a Parry
//! [`ConvexPolygon`] with an identity pose, so the rotation lives in the
//! corner positions.

use parry2d::{
    math::{Pose, Vector},
    query,
    shape::{Ball, ConvexPolygon, Cuboid, Shape},
};

use crate::{Aabb, AabbExt, AccelerationFrame, Vec2};

/// A selected source's answer for one geometry query.
///
/// `Empty` is an answer, not an absence: the selected sample was authored and
/// holds no shape, so nothing stands in for it. Only `Unauthored` (nothing
/// declared for the query) permits a consumer's own fallback.
#[derive(Clone, Debug, PartialEq)]
pub enum SampledVolume {
    Unauthored,
    Empty,
    Shape(CombatVolume),
}

impl SampledVolume {
    /// The shape, if the sample holds one.
    pub fn shape(self) -> Option<CombatVolume> {
        match self {
            Self::Shape(volume) => Some(volume),
            Self::Unauthored | Self::Empty => None,
        }
    }

    /// Apply `f` to a shape; the other answers pass through.
    pub fn map(self, f: impl FnOnce(CombatVolume) -> CombatVolume) -> Self {
        match self {
            Self::Shape(volume) => Self::Shape(f(volume)),
            other => other,
        }
    }
}

impl From<Option<CombatVolume>> for SampledVolume {
    /// A source that can only answer a shape or nothing: nothing is Unauthored.
    fn from(volume: Option<CombatVolume>) -> Self {
        volume.map_or(Self::Unauthored, Self::Shape)
    }
}

/// A combat hit/hurt volume. Construct via [`CombatVolume::aabb`],
/// [`CombatVolume::obb`], or [`CombatVolume::convex`]; test overlap with
/// [`CombatVolume::intersects`]. World-space.
#[derive(Clone, Debug, PartialEq)]
pub enum CombatVolume {
    /// Axis-aligned box: the common, cheapest case.
    Aabb(Aabb),
    /// Box rotated `rotation` radians about `center` (CCW, screen axes).
    Obb {
        center: Vec2,
        half: Vec2,
        rotation: f32,
    },
    /// Circle (Parry `Ball`): exact and cheap. The natural shape for
    /// explosions and radial AoE.
    Circle { center: Vec2, radius: f32 },
    /// Arbitrary convex polygon (world-space points). `bounds` is the cached
    /// broad-phase AABB.
    Convex { bounds: Aabb, points: Vec<Vec2> },
}

/// Surface points and the outward normal of the first volume, in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumeContact {
    pub point1: Vec2,
    pub point2: Vec2,
    pub normal1: Vec2,
    pub distance: f32,
}

impl From<Aabb> for CombatVolume {
    fn from(a: Aabb) -> Self {
        CombatVolume::Aabb(a)
    }
}

impl CombatVolume {
    pub fn aabb(a: Aabb) -> Self {
        CombatVolume::Aabb(a)
    }

    pub fn obb(center: Vec2, half: Vec2, rotation: f32) -> Self {
        CombatVolume::Obb {
            center,
            half,
            rotation,
        }
    }

    pub fn circle(center: Vec2, radius: f32) -> Self {
        CombatVolume::Circle {
            center,
            radius: radius.max(0.0),
        }
    }

    /// Place a BODY-LOCAL volume into the world.
    ///
    /// Body-local means what [`crate::volume_shape::VolumeShape::place_at`]
    /// means: origin at the body center, `+x` toward committed facing, `+y`
    /// toward the feet. This is for a volume that carries its own offset (an
    /// authored blade), where `place_at`'s shapes are centered on the origin.
    ///
    /// Mirror only here: the volume arrives with the art's handedness already
    /// resolved (see `SheetRecord::art_forward_x`), so `facing` is the only
    /// mirror left. A caller that mirrors first applies it twice.
    pub fn place_body_local(&self, origin: Vec2, facing: f32, frame_down: Vec2) -> Self {
        let frame = AccelerationFrame::new(frame_down);
        let face = if facing < 0.0 { -1.0 } else { 1.0 };
        let theta = frame.side.y.atan2(frame.side.x);
        let to_world = |local: Vec2| origin + frame.side * (local.x * face) + frame.down * local.y;
        match self {
            CombatVolume::Aabb(a) => {
                let (center, half) = (to_world(a.center()), a.half_size());
                if theta.abs() < 1.0e-5 {
                    CombatVolume::Aabb(Aabb::new(center, half))
                } else {
                    CombatVolume::obb(center, half, theta)
                }
            }
            CombatVolume::Obb {
                center,
                half,
                rotation,
            } => CombatVolume::obb(to_world(*center), *half, theta + rotation * face),
            CombatVolume::Circle { center, radius } => {
                CombatVolume::circle(to_world(*center), *radius)
            }
            CombatVolume::Convex { points, .. } => {
                CombatVolume::convex(points.iter().map(|p| to_world(*p)).collect())
            }
        }
    }

    /// The region an axis-aligned box covers while moving from `from` to
    /// `to`: the convex hull of the box at both ends.
    ///
    /// Exact. The union of the two end boxes is right only for axis-aligned
    /// travel; on a diagonal it covers corners the box never passed and
    /// reports false hits. The eight-corner hull costs the same to test.
    ///
    /// One straight leg only. The caller splits curved motion into segments;
    /// one hull over an arc would cover the inside of the curve.
    pub fn swept_aabb(from: Vec2, to: Vec2, half: Vec2) -> Self {
        let corners = |c: Vec2| {
            [
                Vec2::new(c.x - half.x, c.y - half.y),
                Vec2::new(c.x + half.x, c.y - half.y),
                Vec2::new(c.x + half.x, c.y + half.y),
                Vec2::new(c.x - half.x, c.y + half.y),
            ]
        };
        let mut points = Vec::with_capacity(8);
        points.extend_from_slice(&corners(from));
        points.extend_from_slice(&corners(to));
        Self::convex(convex_hull(&points))
    }

    /// Build a convex volume from world-space points. The points need not be
    /// ordered; the Parry shape is built from their convex hull.
    pub fn convex(points: Vec<Vec2>) -> Self {
        CombatVolume::Convex {
            bounds: combat_bounds(points.iter().copied()),
            points,
        }
    }

    /// Conservative axis-aligned bounds — the broad-phase box.
    pub fn bounds(&self) -> Aabb {
        match self {
            CombatVolume::Aabb(a) => *a,
            CombatVolume::Obb {
                center,
                half,
                rotation,
            } => combat_bounds(obb_corners(*center, *half, *rotation)),
            CombatVolume::Circle { center, radius } => Aabb::new(*center, Vec2::splat(*radius)),
            CombatVolume::Convex { bounds, .. } => *bounds,
        }
    }

    pub fn center(&self) -> Vec2 {
        match self {
            CombatVolume::Aabb(a) => a.center(),
            CombatVolume::Obb { center, .. } => *center,
            CombatVolume::Circle { center, .. } => *center,
            CombatVolume::Convex { bounds, .. } => bounds.center(),
        }
    }

    /// The volume grown about the centre of its bounds until those bounds are
    /// at least `min` across on each axis. An axis already that wide is left
    /// alone, so a volume is never made smaller and its shape is kept: a hull
    /// is stretched along the short axis only.
    /// The convex hull of this volume and the point `root`: the region a
    /// limb or weapon sweeps from the body it grows out of to its drawn tip.
    ///
    /// A circle contributes eight points on its rim, so the hull is a little
    /// inside the true circle there. The result is always [`Self::Convex`].
    pub fn reaching_back_to(&self, root: Vec2) -> Self {
        let mut points = match self {
            CombatVolume::Aabb(a) => obb_corners(a.center(), a.half_size(), 0.0),
            CombatVolume::Obb {
                center,
                half,
                rotation,
            } => obb_corners(*center, *half, *rotation),
            CombatVolume::Circle { center, radius } => (0..8)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    *center + Vec2::new(a.cos(), a.sin()) * *radius
                })
                .collect(),
            CombatVolume::Convex { points, .. } => points.clone(),
        };
        points.push(root);
        Self::convex(convex_hull(&points))
    }

    pub fn at_least(&self, min: Vec2) -> Self {
        let size = self.bounds().half_size() * 2.0;
        let scale = Vec2::new(
            if size.x > 1e-6 { (min.x / size.x).max(1.0) } else { 1.0 },
            if size.y > 1e-6 { (min.y / size.y).max(1.0) } else { 1.0 },
        );
        if scale == Vec2::ONE {
            return self.clone();
        }
        let c = self.center();
        match self {
            CombatVolume::Aabb(a) => CombatVolume::Aabb(Aabb::new(c, a.half_size() * scale)),
            CombatVolume::Obb { half, rotation, .. } => CombatVolume::Obb {
                center: c,
                half: half.max(min * 0.5),
                rotation: *rotation,
            },
            CombatVolume::Circle { radius, .. } => CombatVolume::Circle {
                center: c,
                radius: radius.max(min.max_element() * 0.5),
            },
            CombatVolume::Convex { points, .. } => {
                CombatVolume::convex(points.iter().map(|p| c + (*p - c) * scale).collect())
            }
        }
    }

    /// Reflect the volume across the vertical line `axis_x`, leaving its size
    /// unchanged.
    ///
    /// A mirrored sprite takes its hit and hurt geometry with it. For a box
    /// that is a center flip; for a hull every point moves, so it is done here
    /// once.
    pub fn mirrored_x(&self, axis_x: f32) -> Self {
        let flip = |x: f32| 2.0 * axis_x - x;
        match self {
            CombatVolume::Aabb(a) => {
                let (c, h) = (a.center(), a.half_size());
                CombatVolume::Aabb(Aabb::new(Vec2::new(flip(c.x), c.y), h))
            }
            CombatVolume::Obb {
                center,
                half,
                rotation,
            } => CombatVolume::Obb {
                center: Vec2::new(flip(center.x), center.y),
                half: *half,
                // Mirroring negates the sense of rotation, not its magnitude.
                rotation: -*rotation,
            },
            CombatVolume::Circle { center, radius } => CombatVolume::Circle {
                center: Vec2::new(flip(center.x), center.y),
                radius: *radius,
            },
            CombatVolume::Convex { points, .. } => {
                CombatVolume::convex(points.iter().map(|p| Vec2::new(flip(p.x), p.y)).collect())
            }
        }
    }

    /// The volume's outline as world points, counter-clockwise, for every
    /// shape that is a polygon. A circle is not one: `None`.
    pub fn polygon(&self) -> Option<Vec<Vec2>> {
        match self {
            CombatVolume::Aabb(a) => Some(vec![
                Vec2::new(a.min.x, a.min.y),
                Vec2::new(a.max.x, a.min.y),
                Vec2::new(a.max.x, a.max.y),
                Vec2::new(a.min.x, a.max.y),
            ]),
            CombatVolume::Obb { center, half, rotation } => Some(obb_corners(*center, *half, *rotation)),
            CombatVolume::Circle { .. } => None,
            CombatVolume::Convex { points, .. } => Some(convex_hull(points)),
        }
    }

    /// Translate the whole volume by `delta`.
    pub fn translated(&self, delta: Vec2) -> Self {
        match self {
            CombatVolume::Aabb(a) => CombatVolume::Aabb(a.translated(delta)),
            CombatVolume::Obb {
                center,
                half,
                rotation,
            } => CombatVolume::Obb {
                center: *center + delta,
                half: *half,
                rotation: *rotation,
            },
            CombatVolume::Circle { center, radius } => CombatVolume::Circle {
                center: *center + delta,
                radius: *radius,
            },
            CombatVolume::Convex { bounds, points } => CombatVolume::Convex {
                bounds: bounds.translated(delta),
                points: points.iter().map(|p| *p + delta).collect(),
            },
        }
    }

    /// True when this volume overlaps `other`. Box-vs-box keeps the strict
    /// platformer contract (edge-touching is not overlap); rotated or convex
    /// pairs go to Parry after a bounds reject.
    pub fn intersects(&self, other: &CombatVolume) -> bool {
        // Broad phase: the bounds must strictly overlap. Each volume is inside
        // its bounds, so a bounds miss is a true miss.
        if !self.bounds().strict_intersects(other.bounds()) {
            return false;
        }
        // Box vs box: exact existing semantics, no Parry polygon machinery.
        if let (CombatVolume::Aabb(a), CombatVolume::Aabb(b)) = (self, other) {
            return a.strict_intersects(*b);
        }
        // Narrow-phase via Parry for anything rotated/convex.
        let (lhs, lhs_pose) = self.parry_shape();
        let (rhs, rhs_pose) = other.parry_shape();
        query::intersection_test(&lhs_pose, lhs.as_shape(), &rhs_pose, rhs.as_shape())
            .unwrap_or(true)
    }

    /// Read the contact patch, including touching edges, within `prediction`.
    /// Invalid prediction distances and unsupported shape pairs return no contacts.
    pub fn surface_contacts(&self, other: &CombatVolume, prediction: f32) -> Vec<VolumeContact> {
        use query::PersistentQueryDispatcher;
        if !prediction.is_finite() || prediction < 0.0 { return Vec::new(); }
        let (a, b) = (self.bounds(), other.bounds());
        if a.min.x > b.max.x + prediction || b.min.x > a.max.x + prediction
            || a.min.y > b.max.y + prediction || b.min.y > a.max.y + prediction {
            return Vec::new();
        }
        let (lhs, lhs_pose) = self.parry_shape();
        let (rhs, rhs_pose) = other.parry_shape();
        let mut manifold = query::ContactManifold::<(), ()>::new();
        // Parry uses a strict distance limit for some shapes. Admit the next
        // float, then keep only points within the requested closed distance.
        if query::DefaultQueryDispatcher.contact_manifold_convex_convex(
            &lhs_pose.inv_mul(&rhs_pose), lhs.as_shape(), rhs.as_shape(), None, None,
            prediction.next_up(), &mut manifold,
        ).is_err() { return Vec::new(); }
        let normal = lhs_pose.rotation * manifold.local_n1;
        manifold.points.iter().filter(|point| point.dist <= prediction).map(|point| {
            let first = lhs_pose.transform_point(point.local_p1);
            let second = rhs_pose.transform_point(point.local_p2);
            VolumeContact {
                point1: Vec2::new(first.x, first.y),
                point2: Vec2::new(second.x, second.y),
                normal1: Vec2::new(normal.x, normal.y),
                distance: point.dist,
            }
        }).collect()
    }

    /// Overlap against a plain [`Aabb`] target (most hurtboxes are boxes).
    pub fn intersects_aabb(&self, other: Aabb) -> bool {
        match self {
            // Box-vs-box keeps the strict semantics with no allocation.
            CombatVolume::Aabb(a) => a.strict_intersects(other),
            _ => self.intersects(&CombatVolume::Aabb(other)),
        }
    }

    /// Lower to a Parry shape and pose. AABB gives a translated `Cuboid`;
    /// OBB/convex give a `ConvexPolygon` of world points with an identity pose.
    /// A degenerate hull falls back to the bounds box, so a test never drops.
    fn parry_shape(&self) -> (ParryShape, Pose) {
        match self {
            CombatVolume::Aabb(a) => {
                let h = a.half_size();
                let c = a.center();
                (
                    ParryShape::Cuboid(Cuboid::new(pv(h.x.max(0.0), h.y.max(0.0)))),
                    Pose::translation(c.x, c.y),
                )
            }
            CombatVolume::Obb {
                center,
                half,
                rotation,
            } => convex_shape(&obb_corners(*center, *half, *rotation), self.bounds()),
            CombatVolume::Circle { center, radius } => (
                ParryShape::Ball(Ball::new(radius.max(0.0))),
                Pose::translation(center.x, center.y),
            ),
            CombatVolume::Convex { points, bounds } => convex_shape(points, *bounds),
        }
    }
}

/// Owns a Parry shape so a borrow can be handed to `intersection_test`.
enum ParryShape {
    Cuboid(Cuboid),
    Ball(Ball),
    Convex(ConvexPolygon),
}

impl ParryShape {
    fn as_shape(&self) -> &dyn Shape {
        match self {
            ParryShape::Cuboid(c) => c,
            ParryShape::Ball(b) => b,
            ParryShape::Convex(p) => p,
        }
    }
}

/// Build a convex Parry shape from world points (identity pose). Falls back to a
/// `Cuboid` over `bounds` when the hull is degenerate (< 3 distinct points).
fn convex_shape(points: &[Vec2], bounds: Aabb) -> (ParryShape, Pose) {
    let parry_points: Vec<Vector> = points.iter().map(|p| pv(p.x, p.y)).collect();
    if let Some(poly) = ConvexPolygon::from_convex_hull(&parry_points) {
        (ParryShape::Convex(poly), Pose::translation(0.0, 0.0))
    } else {
        let h = bounds.half_size();
        let c = bounds.center();
        (
            ParryShape::Cuboid(Cuboid::new(pv(h.x.max(0.0), h.y.max(0.0)))),
            Pose::translation(c.x, c.y),
        )
    }
}

pub(crate) fn obb_corners(center: Vec2, half: Vec2, rotation: f32) -> Vec<Vec2> {
    let (sin, cos) = rotation.sin_cos();
    // Local corner offsets rotated into world space.
    [
        Vec2::new(-half.x, -half.y),
        Vec2::new(half.x, -half.y),
        Vec2::new(half.x, half.y),
        Vec2::new(-half.x, half.y),
    ]
    .iter()
    .map(|o| center + Vec2::new(o.x * cos - o.y * sin, o.x * sin + o.y * cos))
    .collect()
}

/// The convex hull of `points`, counter-clockwise, duplicates dropped.
///
/// Monotone chain. [`CombatVolume::convex`] stores its points as given, so a
/// caller that builds a shape from raw corners should hull them first; the
/// overlap tests assume convexity.
///
/// Fewer than three distinct points cannot bound an area, so they are
/// returned as they are.
pub fn convex_hull(points: &[Vec2]) -> Vec<Vec2> {
    let mut sorted: Vec<Vec2> = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    sorted.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    if sorted.len() < 3 {
        return sorted;
    }
    // > 0 is a left turn. Collinear points are dropped, which keeps the hull
    // minimal.
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut hull: Vec<Vec2> = Vec::with_capacity(sorted.len() * 2);
    for &p in sorted.iter() {
        while hull.len() >= 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    let lower = hull.len() + 1;
    for &p in sorted.iter().rev() {
        while hull.len() >= lower && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop();
    hull
}

fn combat_bounds(points: impl IntoIterator<Item = Vec2>) -> Aabb {
    match crate::geometry::point_bounds(points) {
        Ok(Some(bounds)) => bounds,
        Ok(None) => Aabb::new(Vec2::ZERO, Vec2::ZERO),
        Err(_) => Aabb { min: Vec2::splat(f32::NEG_INFINITY), max: Vec2::splat(f32::INFINITY) },
    }
}

fn pv(x: f32, y: f32) -> Vector {
    Vector::new(x, y)
}

#[cfg(test)]
mod tests {

    #[test]
    fn reaching_back_to_the_body_covers_the_gap_to_the_tip() {
        let tip = CombatVolume::Aabb(Aabb::new(Vec2::new(40.0, 0.0), Vec2::new(5.0, 5.0)));
        let reach = tip.reaching_back_to(Vec2::ZERO);
        let b = reach.bounds();
        assert_eq!((b.min, b.max), (Vec2::new(0.0, -5.0), Vec2::new(45.0, 5.0)));
        // A point between the body and the tip is now inside; one above the
        // gap, outside the wedge, is not.
        let probe = |p: Vec2| reach.intersects(&CombatVolume::Aabb(Aabb::new(p, Vec2::splat(0.1))));
        assert!(probe(Vec2::new(20.0, 0.0)));
        assert!(!probe(Vec2::new(10.0, -4.0)));
    }

    #[test]
    fn at_least_grows_a_sliver_on_its_short_axis_and_never_shrinks() {
        let sliver = CombatVolume::convex(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(30.0, 0.0),
            Vec2::new(30.0, 4.0),
            Vec2::new(0.0, 4.0),
        ]);
        let grown = sliver.at_least(Vec2::new(20.0, 20.0)).bounds();
        assert!((grown.half_size() * 2.0 - Vec2::new(30.0, 20.0)).length() < 1e-4);
        assert!((grown.center() - Vec2::new(15.0, 2.0)).length() < 1e-4);
        let big = CombatVolume::Aabb(Aabb::new(Vec2::ZERO, Vec2::new(40.0, 40.0)));
        assert_eq!(big.at_least(Vec2::new(20.0, 20.0)), big);
    }

    use super::*;

    fn aabb(cx: f32, cy: f32, hx: f32, hy: f32) -> Aabb {
        Aabb::new(Vec2::new(cx, cy), Vec2::new(hx, hy))
    }

    #[test]
    fn surface_contacts_include_resting_faces_and_keep_surface_witnesses() {
        let body = CombatVolume::from(aabb(0.0, 0.0, 2.0, 1.0));
        let touching = CombatVolume::from(aabb(4.0, 0.0, 2.0, 1.0));
        assert!(!body.intersects(&touching));
        let patch = body.surface_contacts(&touching, 0.0);
        assert_eq!(patch.len(), 2);
        let contact = patch[0];
        assert_eq!(contact.distance, 0.0);
        assert_eq!(contact.normal1, Vec2::X);
        assert_eq!(contact.point1, contact.point2);
        assert_eq!(contact.point1.x, 2.0);
        let reversed = touching.surface_contacts(&body, 0.0)[0];
        assert_eq!(reversed.normal1, -contact.normal1);
        let apart = touching.translated(Vec2::new(0.5, 0.0));
        assert!(body.surface_contacts(&apart, 0.0).is_empty());
        assert_eq!(body.surface_contacts(&apart, 0.5)[0].distance, 0.5);
        assert!(body.surface_contacts(&apart, -1.0).is_empty());
        assert!(body.surface_contacts(&apart, f32::NAN).is_empty());
    }

    #[test]
    fn surface_contacts_follow_shape_orientation_and_common_scale() {
        for scale in [0.5, 1.0, 3.0] {
            for angle in [0.0, std::f32::consts::FRAC_PI_4] {
                let turn = bevy_math::Mat2::from_angle(angle);
                let origin = Vec2::new(40.0, 80.0);
                let left = CombatVolume::obb(origin, Vec2::new(2.0, 1.0) * scale, angle);
                let right = CombatVolume::obb(origin + turn * Vec2::new(3.5, 0.0) * scale,
                    Vec2::new(2.0, 1.0) * scale, angle);
                let contacts = left.surface_contacts(&right, 0.0);
                assert!(!contacts.is_empty());
                let contact = contacts[0];
                assert!((contact.distance + 0.5 * scale).abs() < 0.0001);
                assert!((contact.normal1 - turn * Vec2::X).length() < 0.0001);
            }
        }
        let diagonal = CombatVolume::obb(Vec2::ZERO, Vec2::new(10.0, 1.0), std::f32::consts::FRAC_PI_4);
        let beside = CombatVolume::from(aabb(-6.0, 6.0, 0.5, 0.5));
        assert!(diagonal.bounds().strict_intersects(beside.bounds()));
        assert!(diagonal.surface_contacts(&beside, 0.0).is_empty());
        let circle = CombatVolume::circle(Vec2::ZERO, 2.0);
        assert!(!circle.surface_contacts(&CombatVolume::circle(Vec2::new(4.0, 0.0), 2.0), 0.0).is_empty());
    }

    #[test]
    fn box_vs_box_matches_strict_intersects() {
        let a = aabb(0.0, 0.0, 10.0, 10.0);
        let b = aabb(15.0, 0.0, 10.0, 10.0); // overlaps
        let c = aabb(30.0, 0.0, 5.0, 5.0); // disjoint
        assert!(CombatVolume::from(a).intersects(&b.into()));
        assert!(!CombatVolume::from(a).intersects(&c.into()));
        // Edge-touching is not an overlap (platformer contract).
        let touching = aabb(20.0, 0.0, 10.0, 10.0); // a.right()=10, touching.left()=10
        assert!(!CombatVolume::from(a).intersects(&touching.into()));
    }

    #[test]
    fn rotated_box_overlaps_a_corner_an_axis_box_misses() {
        // A 45°-rotated box whose corner reaches a point that only the
        // rotation covers, so the polygon path runs.
        let obb = CombatVolume::obb(
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 2.0),
            std::f32::consts::FRAC_PI_4,
        );
        // Box near the rotated box's far diagonal tip (~ (8.5, 8.5)).
        let near_tip = CombatVolume::from(aabb(8.0, 8.0, 1.5, 1.5));
        assert!(
            obb.intersects(&near_tip),
            "rotated box's diagonal should reach the tip box"
        );
        // The unrotated footprint (half 10x2) would not reach (8,8), so the
        // rotation caused the hit.
        let flat = CombatVolume::obb(Vec2::new(0.0, 0.0), Vec2::new(10.0, 2.0), 0.0);
        assert!(
            !flat.intersects(&near_tip),
            "flat box must not reach the tip"
        );
    }

    #[test]
    fn convex_triangle_overlap() {
        let tri = CombatVolume::convex(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(0.0, 20.0),
        ]);
        assert!(tri.intersects(&aabb(2.0, 2.0, 2.0, 2.0).into()));
        // Far corner of the bounding box that the triangle doesn't cover.
        assert!(!tri.intersects(&aabb(18.0, 18.0, 1.0, 1.0).into()));
    }

    #[test]
    fn circle_overlap_is_radial_not_boxy() {
        let circle = CombatVolume::circle(Vec2::new(0.0, 0.0), 10.0);
        // A box overlapping the disc near its edge along an axis: hit.
        assert!(circle.intersects(&aabb(9.0, 0.0, 1.0, 1.0).into()));
        // A box in the bounding-box corner the disc does not reach
        // (distance 12 > r 10): it is a disc, not its bbox.
        assert!(!circle.intersects(&aabb(8.5, 8.5, 0.2, 0.2).into()));
        // Circle vs circle.
        assert!(circle.intersects(&CombatVolume::circle(Vec2::new(18.0, 0.0), 10.0)));
        assert!(!circle.intersects(&CombatVolume::circle(Vec2::new(30.0, 0.0), 5.0)));
    }

    #[test]
    fn broad_phase_rejects_distant_shapes() {
        let obb = CombatVolume::obb(Vec2::new(0.0, 0.0), Vec2::new(5.0, 5.0), 0.6);
        let far = CombatVolume::from(aabb(1000.0, 1000.0, 5.0, 5.0));
        assert!(!obb.intersects(&far));
    }

    /// The hull of a square's own corners is the square — four points, no more.
    #[test]
    fn a_hull_of_a_square_is_the_square() {
        let pts = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        assert_eq!(super::convex_hull(&pts).len(), 4);
    }

    /// Interior and duplicate points are dropped; the hull is the boundary.
    #[test]
    fn a_hull_drops_interior_duplicate_and_collinear_points() {
        let pts = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(1.0, 1.0), // interior
            Vec2::new(2.0, 0.0), // duplicate
            Vec2::new(1.0, 0.0), // collinear on the bottom edge
        ];
        assert_eq!(super::convex_hull(&pts).len(), 4);
    }

    /// `swept_aabb` is exact on a diagonal, where the union of boxes is not. A
    /// box moving up-right never visits the union's bottom-right corner, so a
    /// body there must not be hit.
    #[test]
    fn a_diagonal_sweep_excludes_the_corner_the_union_would_include() {
        let half = Vec2::new(1.0, 1.0);
        let swept = CombatVolume::swept_aabb(Vec2::new(0.0, 0.0), Vec2::new(10.0, 10.0), half);
        // Well inside the union rectangle (x
        let off_path = CombatVolume::from(aabb(9.0, 1.0, 0.4, 0.4));
        assert!(
            !swept.intersects(&off_path),
            "a diagonal sweep must not cover the corner the union rectangle would"
        );
        // And it does cover the path itself.
        let on_path = CombatVolume::from(aabb(5.0, 5.0, 0.4, 0.4));
        assert!(
            swept.intersects(&on_path),
            "the sweep must cover its own path"
        );
    }

    /// Both ends belong to the swept region, not just the middle.
    #[test]
    fn a_sweep_covers_both_of_its_endpoints() {
        let half = Vec2::new(2.0, 2.0);
        let swept = CombatVolume::swept_aabb(Vec2::new(0.0, 0.0), Vec2::new(50.0, 0.0), half);
        assert!(swept.intersects(&CombatVolume::from(aabb(0.0, 0.0, 0.5, 0.5))));
        assert!(swept.intersects(&CombatVolume::from(aabb(50.0, 0.0, 0.5, 0.5))));
        assert!(!swept.intersects(&CombatVolume::from(aabb(60.0, 0.0, 0.5, 0.5))));
    }

    /// A zero-length sweep is just the box (a caller passes this when nothing
    /// moved).
    #[test]
    fn a_zero_length_sweep_is_the_box_itself() {
        let half = Vec2::new(3.0, 3.0);
        let swept = CombatVolume::swept_aabb(Vec2::new(7.0, 7.0), Vec2::new(7.0, 7.0), half);
        assert!(swept.intersects(&CombatVolume::from(aabb(7.0, 7.0, 0.5, 0.5))));
        assert!(!swept.intersects(&CombatVolume::from(aabb(20.0, 7.0, 0.5, 0.5))));
    }
}
