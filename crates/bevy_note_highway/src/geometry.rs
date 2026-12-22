//! The track's shapes, in lane units. Colours are in the vertices, so one
//! material can draw a gem's base, body and cap.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Default)]
pub(crate) struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Shape {
    pub(crate) fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }

    fn vertex(&mut self, at: Vec3, normal: Vec3, uv: Vec2, color: Vec4) -> u32 {
        self.positions.push(at.to_array());
        self.normals.push(normal.normalize_or(Vec3::Y).to_array());
        self.uvs.push(uv.to_array());
        self.colors.push(color.to_array());
        self.positions.len() as u32 - 1
    }

    /// A strip along Z from `near` to `far`, between two edges of its cross
    /// section. It fades out over the far part, from `fade_from`.
    fn strip(&mut self, edges: [Vec2; 2], near: f32, far: f32, fade_from: f32, color: Vec4) {
        const ROWS: u32 = 24;
        let across = edges[1] - edges[0];
        let normal = Vec3::new(-across.y, across.x, 0.0);
        let mut last = None;
        for row in 0..=ROWS {
            let z = near + (far - near) * row as f32 / ROWS as f32;
            let alpha = if fade_from <= far { 1.0 } else { ((z - far) / (fade_from - far)).clamp(0.0, 1.0) };
            let color = color.with_w(color.w * alpha * alpha * (3.0 - 2.0 * alpha));
            let v = -z;
            let pair = [
                self.vertex(edges[0].extend(z), normal, Vec2::new(0.0, v), color),
                self.vertex(edges[1].extend(z), normal, Vec2::new(1.0, v), color),
            ];
            if let Some([a, b]) = last.replace(pair) {
                self.indices.extend([a, b, pair[1], a, pair[1], pair[0]]);
            }
        }
    }
}

pub(crate) fn linear(color: Color) -> Vec4 {
    color.to_linear().to_vec4()
}

/// The board. Its picture's V is the distance from the fret targets.
pub(crate) fn board(width: f32, near: f32, far: f32, fade_from: f32) -> Mesh {
    let mut shape = Shape::default();
    shape.strip([Vec2::new(-width * 0.5, 0.0), Vec2::new(width * 0.5, 0.0)], near, far, fade_from, Vec4::ONE);
    shape.mesh()
}

/// Flat lines between the lanes.
pub(crate) fn lane_lines(lanes: usize, near: f32, far: f32, fade_from: f32, color: Color) -> Mesh {
    let mut shape = Shape::default();
    for lane in 0..lanes {
        let x = lane_x(lane, lanes);
        shape.strip([Vec2::new(x - 0.018, 0.012), Vec2::new(x + 0.018, 0.012)], near, far, fade_from, linear(color));
    }
    shape.mesh()
}

/// The two raised rails at the edges.
pub(crate) fn rails(width: f32, near: f32, far: f32, fade_from: f32, color: Color) -> Mesh {
    const WIDE: f32 = 0.16;
    const HIGH: f32 = 0.2;
    let mut shape = Shape::default();
    let color = linear(color);
    for side in [-1.0, 1.0] {
        let inner = side * width * 0.5;
        let (left, right) = (inner.min(inner + side * WIDE), inner.max(inner + side * WIDE));
        let bevel = 0.045;
        let section = [
            Vec2::new(left, -0.15),
            Vec2::new(left, HIGH - bevel),
            Vec2::new(left + bevel, HIGH),
            Vec2::new(right - bevel, HIGH),
            Vec2::new(right, HIGH - bevel),
            Vec2::new(right, -0.15),
        ];
        for edge in section.windows(2) {
            shape.strip([edge[0], edge[1]], near, far, fade_from, color);
        }
        // The front end.
        let normal = Vec3::Z;
        let first = shape.positions.len() as u32;
        for corner in section {
            shape.vertex(corner.extend(near), normal, Vec2::ZERO, color * Vec4::new(0.6, 0.6, 0.6, 1.0));
        }
        for i in 1..section.len() as u32 - 1 {
            shape.indices.extend([first, first + i + 1, first + i]);
        }
    }
    shape.mesh()
}

/// The lit inner edges of the rails. Their material gives them their colour.
pub(crate) fn rail_lights(width: f32, near: f32, far: f32, fade_from: f32) -> Mesh {
    let mut shape = Shape::default();
    for side in [-1.0, 1.0] {
        let x = side * (width * 0.5 + 0.055);
        shape.strip([Vec2::new(x - 0.032, 0.208), Vec2::new(x + 0.032, 0.208)], near, far, fade_from, Vec4::ONE);
        // Its light on the board beside it.
        let edge = side * width * 0.5;
        let (left, right) = (edge.min(edge - side * 0.22), edge.max(edge - side * 0.22));
        shape.strip([Vec2::new(left, 0.014), Vec2::new(right, 0.014)], near, far, fade_from, Vec4::new(0.20, 0.20, 0.20, 1.0));
    }
    shape.mesh()
}

/// The light down a lane from its fret target.
pub(crate) fn lane_light(far: f32) -> Mesh {
    let mut shape = Shape::default();
    shape.strip([Vec2::new(-0.48, 0.016), Vec2::new(0.48, 0.016)], 0.0, far, 0.0, Vec4::new(0.8, 0.8, 0.8, 1.0));
    shape.strip([Vec2::new(-0.2, 0.018), Vec2::new(0.2, 0.018)], 0.0, far * 0.6, 0.0, Vec4::new(0.5, 0.5, 0.5, 1.0));
    shape.mesh()
}

/// A bolt of lightning along Z, upright and 1 wide at most. `form` picks one
/// of several.
pub(crate) fn bolt(far: f32, form: u32) -> Mesh {
    let mut shape = Shape::default();
    let mut chance = form.wrapping_mul(2_654_435_761) | 1;
    let mut next = || {
        chance ^= chance << 13;
        chance ^= chance >> 17;
        chance ^= chance << 5;
        (chance & 0xffff) as f32 / 65_535.0
    };
    let mut last: Option<(Vec3, f32)> = None;
    let mut z = 0.0;
    while z > far {
        let fade = 1.0 - (z / far).powi(2);
        let at = Vec3::new((next() - 0.5) * 0.34, 0.05 + next() * 0.62, z);
        let half = 0.02 + 0.035 * next();
        if let Some((from, before)) = last.replace((at, half)) {
            let color = Vec4::new(fade, fade, fade, 1.0);
            for lift in [Vec3::Y, Vec3::X] {
                let first = shape.positions.len() as u32;
                for (point, half) in [(from, before), (at, half)] {
                    shape.vertex(point - lift * half, Vec3::Z, Vec2::ZERO, color);
                    shape.vertex(point + lift * half, Vec3::Z, Vec2::ONE, color);
                }
                shape.indices.extend([first, first + 1, first + 3, first, first + 3, first + 2]);
            }
        }
        z -= 0.35 + 0.5 * next();
    }
    shape.mesh()
}

/// A tail behind a held note: 1 long, from Z = 0 to -1.
pub(crate) fn tail(half_width: f32, fades: bool, color: Color) -> Mesh {
    let mut shape = Shape::default();
    let fade_from = if fades { -0.45 } else { -1.0 };
    let color = linear(color);
    let edge = color * Vec4::new(0.35, 0.35, 0.35, 1.0);
    shape.strip([Vec2::new(-half_width, 0.02), Vec2::new(half_width, 0.02)], 0.0, -1.0, fade_from, edge);
    shape.strip([Vec2::new(-half_width * 0.62, 0.035), Vec2::new(half_width * 0.62, 0.035)], 0.0, -1.0, fade_from, color);
    shape.mesh()
}

/// A ring of a turned shape: its radius, its height and its colour.
type Ring = (f32, f32, Vec4);

/// Turn `rings` about Y, from the outside in. `outline` scales the radius at
/// an angle. A colour change between two rings at one place is a sharp edge.
fn turned(rings: &[Ring], stretch: Vec2, outline: impl Fn(f32) -> f32) -> Mesh {
    const SIDES: usize = 40;
    let mut shape = Shape::default();
    let at = |ring: &Ring, side: usize| {
        let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
        let r = ring.0 * outline(angle);
        Vec3::new(angle.sin() * r * stretch.x, ring.1, angle.cos() * r * stretch.y)
    };
    for pair in rings.windows(2) {
        let (outer, inner) = (&pair[0], &pair[1]);
        if outer.0 == inner.0 && outer.1 == inner.1 {
            continue;
        }
        let slope = Vec2::new(inner.1 - outer.1, outer.0 - inner.0);
        let first = shape.positions.len() as u32;
        for side in 0..=SIDES {
            let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            let normal = Vec3::new(angle.sin() * slope.x, slope.y, angle.cos() * slope.x);
            shape.vertex(at(outer, side), normal, Vec2::ZERO, outer.2);
            shape.vertex(at(inner, side), normal, Vec2::ZERO, inner.2);
        }
        for side in 0..SIDES as u32 {
            let a = first + side * 2;
            shape.indices.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
        }
    }
    shape.mesh()
}

fn round(_: f32) -> f32 {
    1.0
}

/// A five-pointed outline, with a point toward the player.
fn star(angle: f32) -> f32 {
    let fifth = std::f32::consts::TAU / 5.0;
    let from_point = ((angle + fifth * 0.5).rem_euclid(fifth) - fifth * 0.5).abs() / (fifth * 0.5);
    1.22 - 0.62 * from_point
}

const DARK: Vec4 = Vec4::new(0.012, 0.012, 0.016, 1.0);
const CHROME: Vec4 = Vec4::new(0.62, 0.64, 0.70, 1.0);
const WHITE: Vec4 = Vec4::new(1.0, 1.0, 1.0, 1.0);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum GemShape {
    Strum,
    HammerOn,
    Star,
}

pub(crate) fn gem(shape: GemShape, color: Color) -> Mesh {
    let color = linear(color);
    let deep = (color * 0.45).with_w(1.0);
    let bright = color.lerp(WHITE, 0.45);
    let stretch = Vec2::new(0.47, 0.36);
    match shape {
        // A dark base, a chrome band, the coloured body and a white cap.
        GemShape::Strum | GemShape::Star => {
            let rings = [
                (1.0, 0.0, DARK),
                (1.0, 0.07, DARK),
                (0.95, 0.10, DARK),
                (0.95, 0.10, CHROME),
                (0.88, 0.14, CHROME),
                (0.88, 0.14, deep),
                (0.80, 0.25, color),
                (0.56, 0.31, bright),
                (0.56, 0.31, DARK),
                (0.49, 0.32, DARK),
                (0.49, 0.32, CHROME),
                (0.42, 0.37, WHITE),
                (0.0, 0.39, WHITE),
            ];
            if shape == GemShape::Star {
                turned(&rings, Vec2::new(0.52, 0.44), star)
            } else {
                turned(&rings, stretch, round)
            }
        }
        // All light: a wide white top and no dark ring.
        GemShape::HammerOn => turned(
            &[
                (0.92, 0.0, deep),
                (0.90, 0.10, color),
                (0.74, 0.20, bright),
                (0.74, 0.20, WHITE),
                (0.60, 0.25, WHITE),
                (0.0, 0.27, WHITE),
            ],
            stretch,
            round,
        ),
    }
}

/// The ring that a fret target's button is in.
pub(crate) fn target_ring(color: Color) -> Mesh {
    let color = linear(color);
    turned(
        &[
            (1.08, 0.0, DARK),
            (1.05, 0.09, CHROME * Vec4::new(0.5, 0.5, 0.5, 1.0)),
            (1.0, 0.13, CHROME),
            (0.96, 0.13, CHROME),
            (0.96, 0.13, color),
            (0.84, 0.15, color),
            (0.80, 0.11, color),
            (0.80, 0.11, DARK),
            (0.78, 0.03, DARK),
            (0.0, 0.03, DARK),
        ],
        Vec2::new(0.47, 0.40),
        round,
    )
}

/// The button of a fret target. Its material gives it its colour.
pub(crate) fn target_button() -> Mesh {
    let grey = Vec4::new(0.5, 0.5, 0.5, 1.0);
    turned(
        &[(0.66, 0.0, grey), (0.64, 0.12, WHITE), (0.54, 0.17, WHITE), (0.44, 0.15, grey), (0.0, 0.13, grey)],
        Vec2::new(0.47, 0.40),
        round,
    )
}

/// The middle of a lane.
pub(crate) fn lane_x(lane: usize, lanes: usize) -> f32 {
    lane as f32 - (lanes as f32 - 1.0) * 0.5
}
