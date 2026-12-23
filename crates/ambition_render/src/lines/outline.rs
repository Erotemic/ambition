//! How far a body drawn from parts reaches from its aura's middle, in each
//! direction, in the pose it is drawn in: what an aura's arcs crawl over in
//! place of the ellipse it was asked for with.

use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::FeatureViewIndex;
use bevy::{ecs::system::SystemParam, prelude::*};
use std::f32::consts::TAU;

use crate::rendering::actors::rigged::{RiggedLocalSample, RiggedPresentation, RiggedPresentedBy};
use crate::rendering::FeatureVisual;

const DIRECTIONS: usize = 40;
/// Of a part's quad, how much is the part: its art fills its middle, and not
/// its corners.
const FILL: f32 = 0.88;
/// A part fainter than this has no edge to crawl on.
const FAINT: f32 = 0.25;

/// The bodies drawn from parts. A player is its own picture; the picture of
/// an actor or a boss is an entity of its own.
#[derive(SystemParam)]
pub(super) struct DrawnBodies<'w, 's> {
    roots: Query<'w, 's, (Entity, &'static Transform, &'static RiggedPresentedBy, Option<&'static FeatureVisual>)>,
    rigs: Query<'w, 's, (&'static RiggedLocalSample, &'static RiggedPresentation)>,
    features: Option<Res<'w, FeatureViewIndex>>,
    rooms: LiveRooms<'w, 's>,
}

impl DrawnBodies<'_, '_> {
    /// Where the picture of `body` stands, and what draws its parts.
    fn of(&self, body: Entity) -> Option<(&Transform, &RiggedPresentedBy)> {
        if let Ok((_, root, by, _)) = self.roots.get(body) {
            return Some((root, by));
        }
        let features = self.features.as_ref()?;
        self.roots.iter().find_map(|(visual, root, by, feature)| {
            (features.source_in(&feature?.id, self.rooms.of(visual)) == Some(body)).then_some((root, by))
        })
    }
}

/// A body's reach round its aura's middle, in the line's space (+y down).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Reach([f32; DIRECTIONS]);

impl Reach {
    /// The reach of `owner` about `center` (an offset from where it is
    /// drawn). `None` for a body not drawn from parts: its ellipse stands.
    /// `loose`: as `LightningLook::loose`.
    pub fn of(owner: Entity, center: Vec2, loose: f32, bodies: &DrawnBodies) -> Option<Self> {
        let (root, by) = bodies.of(owner)?;
        let (sample, rig) = bodies.rigs.get(by.owner()).ok()?;
        let quads = rig.outline_quads(sample, root, FAINT)?.map(|quad| {
            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| {
                let at = quad.transform_point(Vec3::new(x * FILL, y * FILL, 0.0)) - root.translation;
                Vec2::new(at.x, -at.y) - center
            })
        });
        Self::round(quads, loose)
    }

    /// The farthest of `quads` in each direction from the origin. A gap
    /// between two parts takes the reach of its sides.
    fn round(quads: impl Iterator<Item = [Vec2; 4]>, loose: f32) -> Option<Self> {
        let mut corners = Vec::new();
        let mut reach = [0.0_f32; DIRECTIONS];
        for quad in quads {
            corners.extend(quad);
            for (k, reach) in reach.iter_mut().enumerate() {
                let along = Vec2::from_angle(k as f32 / DIRECTIONS as f32 * TAU);
                for side in 0..4 {
                    *reach = reach.max(crossing(along, quad[side], quad[(side + 1) % 4]));
                }
            }
        }
        let widest = reach.iter().copied().fold(0.0, f32::max);
        if widest <= 1.0 {
            return None;
        }
        // Straight across the dips: the nearest of the lines that touch the
        // outside of the whole body, in any direction they face.
        let faces: [(Vec2, f32); DIRECTIONS] = std::array::from_fn(|k| {
            let face = Vec2::from_angle(k as f32 / DIRECTIONS as f32 * TAU);
            (face, corners.iter().map(|corner| corner.dot(face)).fold(0.0, f32::max))
        });
        Some(Self(std::array::from_fn(|k| {
            let near = |by: usize| reach[(k + by) % DIRECTIONS];
            let tight = (0.5 * near(0) + 0.25 * (near(1) + near(DIRECTIONS - 1))).max(0.3 * widest);
            let along = faces[k].0;
            let across = faces.iter()
                .filter(|(face, _)| face.dot(along) > 0.05)
                .map(|(face, out)| out / face.dot(along))
                .fold(f32::INFINITY, f32::min);
            tight + (across.max(tight) - tight) * loose.clamp(0.0, 1.0)
        })))
    }

    /// Where the point `p` of an aura's unit circle is on this body: its
    /// edge at 1, off it past 1.
    pub fn place(&self, p: Vec2) -> Vec2 {
        let turn = p.y.atan2(p.x).rem_euclid(TAU) / TAU * DIRECTIONS as f32;
        let (k, t) = (turn.floor() as usize, turn.fract());
        let (a, b) = (self.0[k % DIRECTIONS], self.0[(k + 1) % DIRECTIONS]);
        p * (a + (b - a) * t)
    }

    /// Its height from middle to edge, the mean of up and down.
    pub fn half_height(&self) -> f32 {
        0.5 * (self.0[DIRECTIONS / 4] + self.0[3 * DIRECTIONS / 4])
    }
}

/// How far along the ray `along` (from the origin) the side `a`..`b` is, or 0
/// where the ray does not cross it.
fn crossing(along: Vec2, a: Vec2, b: Vec2) -> f32 {
    let side = b - a;
    let across = along.perp_dot(side);
    if across.abs() < 1e-6 {
        return 0.0;
    }
    let (far, on) = (a.perp_dot(side) / across, a.perp_dot(along) / across);
    if (0.0..=1.0).contains(&on) { far.max(0.0) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tall body with an arm out: the reach is the arm's on its side and the
    /// body's elsewhere.
    #[test]
    fn the_reach_follows_the_pose() {
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| [Vec2::new(x0, y0), Vec2::new(x1, y0), Vec2::new(x1, y1), Vec2::new(x0, y1)];
        let round = |loose| Reach::round([rect(-10.0, -40.0, 10.0, 40.0), rect(0.0, -9.0, 60.0, 9.0)].into_iter(), loose).unwrap();
        let reach = round(0.0);
        // Eased with its neighbours, so a little under the arm's end.
        assert!((55.0..=60.0).contains(&reach.place(Vec2::X).x), "{:?}", reach.place(Vec2::X));
        assert!(reach.place(Vec2::NEG_X).x > -20.0);
        assert!((reach.half_height() - 40.0).abs() < 1.0);
        // Between the arm and the head a tight aura dips and a loose one does not.
        let between = Vec2::from_angle(-0.7);
        assert!(round(1.0).place(between).length() > 1.8 * reach.place(between).length());
        assert_eq!(Reach::round(std::iter::empty(), 0.0), None);
    }
}
