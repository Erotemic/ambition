//! Straight portions of a grounded rectangle's path on static terrain.

use crate::collision_semantics::{Contact, ContactKind, is_support_surface};
use crate::world::{Boarding, MaterialCollider, World};
use crate::{Aabb, AabbExt, BodyKinematics, Vec2};

/// One affine portion of the support height under the moving footprint.
#[derive(Clone, Copy)]
struct Span<'w> {
    interval: [f32; 2],
    height_at_start: f32,
    grade: f32,
    edge: [Vec2; 2],
    normal: Vec2,
    source: MaterialCollider<'w>,
}

impl Span<'_> {
    fn height(self, x: f32) -> f32 {
        self.height_at_start + (x - self.interval[0]) * self.grade
    }

    fn meets(self, x: f32, other: Self, epsilon: f32) -> bool {
        other.interval[0] <= x && x <= other.interval[1]
            && (self.height(x) - other.height(x)).abs() <= epsilon
    }
}

/// Error from the f32 contact pose and edge interpolation. A coordinate far
/// from the room's corner has larger steps between its values. A leg shorter
/// than such a step rounds to no motion, and the body would stay at the end of
/// a grade.
fn contact_epsilon(feet: Vec2) -> f32 {
    (2.0 * f32::EPSILON * feet.abs().max_element()).max(0.001)
}

/// A planned line and the part for which the same support height law applies.
/// A change of grade ends this leg. The next step starts from that contact.
pub(super) struct GroundedPath<'w> {
    pub delta: Vec2,
    pub until: f64,
    span: Span<'w>,
    side: Vec2,
    half: f32,
}

impl GroundedPath<'_> {
    pub fn support(&self, at: Vec2) -> Contact {
        let [a, b] = self.span.edge;
        let da = (a - at).dot(self.side);
        let db = (b - at).dot(self.side);
        let along = if self.span.normal.dot(self.side) > 0.0 { -self.half } else { self.half };
        let u = ((along - da) / (db - da)).clamp(0.0, 1.0);
        Contact {
            kind: ContactKind::Support, point: a.lerp(b, u), normal: self.span.normal,
            toi: 0.0, impact_speed: 0.0, surface_velocity: Vec2::ZERO,
            involuntary: false, source: self.span.source.source(), met: None,
        }
    }
}

pub(super) fn propose<'w>(
    world: &'w World, body: &BodyKinematics, down: Vec2, across: Vec2,
    entry_line: Option<usize>, up_held: bool,
) -> Option<GroundedPath<'w>> {
    if world.chains.is_empty() || across == Vec2::ZERO {
        return None;
    }
    // These spans describe an upright rectangular footprint in the root chart.
    let material_down = body.material.orthogonal().y_axis;
    if material_down.dot(down).abs() < 1.0 - f32::EPSILON {
        return None;
    }
    let distance = across.length();
    let side = across / distance;
    let half_extent = body.half_extent();
    let half = half_extent.dot(side.abs());
    let feet = body.pos + down * half_extent.dot(down.abs());
    let epsilon = contact_epsilon(feet);
    let reach = crate::walkable_lines::walk_allowance(distance, epsilon);
    let region = Aabb::new(feet + across * 0.5,
        side.abs() * (half + distance * 0.5) + down.abs() * reach + Vec2::splat(epsilon));
    let mut spans = Vec::new();
    let mut has_grade = false;
    let mut add_edge = |mut edge: [Vec2; 2], normal: Vec2, source| {
        if !crate::walkable_lines::walkable_face(normal, down) {
            return false;
        }
        let project = |p: Vec2| Vec2::new((p - feet).dot(side), (p - feet).dot(down));
        let [mut a, mut b] = edge.map(project);
        if b.x < a.x {
            std::mem::swap(&mut a, &mut b);
            edge.swap(0, 1);
        }
        if b.x <= a.x || b.x + half < 0.0 || a.x - half > distance
            || a.y.min(b.y) > reach || a.y.max(b.y) < -reach {
            return false;
        }
        let grade = (b.y - a.y) / (b.x - a.x);
        let mut push = |interval, height_at_start, grade| spans.push(Span {
            interval, height_at_start, grade, edge, normal, source,
        });
        if grade < 0.0 {
            push([a.x - half, b.x - half], a.y, grade);
            push([b.x - half, b.x + half], b.y, 0.0);
        } else if grade > 0.0 {
            push([a.x - half, a.x + half], a.y, 0.0);
            push([a.x + half, b.x + half], a.y, grade);
        } else {
            push([a.x - half, b.x + half], a.y, 0.0);
        }
        grade != 0.0
    };
    for (index, chain) in world.chains.indexed_swept_near(region) {
        if chain.moves() {
            return None;
        }
        if chain.boarding == Boarding::Up && !up_held && Some(index) != entry_line {
            continue;
        }
        for (segment, (a, b)) in chain.segments().enumerate() {
            let edge = b - a;
            let normal = Vec2::new(edge.y, -edge.x).normalize_or_zero();
            has_grade |= add_edge([a, b], normal, MaterialCollider::Chain { chain, index, segment });
        }
    }
    // Flat rooms use the normal axis sweeps without collecting block spans.
    if !has_grade {
        return None;
    }
    for block in world.blocks.swept_near(region) {
        if !is_support_surface(block.kind) {
            continue;
        }
        if block.velocity != Vec2::ZERO || block.drag != Vec2::ZERO {
            return None;
        }
        let aabb = block.aabb;
        let top = aabb.center() - down * aabb.half_size().dot(down.abs());
        let half = side * aabb.half_size().dot(side.abs());
        add_edge([top - half, top + half], -down, MaterialCollider::Block(block));
    }

    // Continue from the current support height. A separate higher surface can
    // obstruct the cast, but cannot become a step-up target.
    let span = spans.iter().copied()
        .filter(|s| s.interval[0] <= epsilon && s.interval[1] > epsilon
            && s.height(0.0).abs() <= epsilon)
        .min_by(|a, b| a.grade.total_cmp(&b.grade).then_with(|| a.source.cmp_identity(b.source)))?;
    let mut end = distance.min(span.interval[1]);
    for other in spans {
        if other.grade >= span.grade || other.interval[1] <= epsilon {
            continue;
        }
        let intersection = (other.height(0.0) - span.height(0.0)) / (span.grade - other.grade);
        if intersection > epsilon && intersection < end && span.meets(intersection, other, epsilon) {
            end = intersection;
        }
    }
    let until = f64::from(end / distance);
    if span.grade == 0.0 && until == 1.0 {
        return None;
    }
    Some(GroundedPath { delta: across + down * (span.grade * distance), until, span, side, half })
}
