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
        self.shaded_strip(edges, near, far, fade_from, [color, color]);
    }

    /// A strip with a colour for each edge.
    fn shaded_strip(&mut self, edges: [Vec2; 2], near: f32, far: f32, fade_from: f32, colors: [Vec4; 2]) {
        const ROWS: u32 = 24;
        let across = edges[1] - edges[0];
        let normal = Vec3::new(-across.y, across.x, 0.0);
        let mut last = None;
        for row in 0..=ROWS {
            let z = near + (far - near) * row as f32 / ROWS as f32;
            let alpha = if fade_from <= far { 1.0 } else { ((z - far) / (fade_from - far)).clamp(0.0, 1.0) };
            let colors = colors.map(|color| color.with_w(color.w * alpha * alpha * (3.0 - 2.0 * alpha)));
            let v = -z;
            let pair = [
                self.vertex(edges[0].extend(z), normal, Vec2::new(0.0, v), colors[0]),
                self.vertex(edges[1].extend(z), normal, Vec2::new(1.0, v), colors[1]),
            ];
            if let Some([a, b]) = last.replace(pair) {
                self.indices.extend([a, b, pair[1], a, pair[1], pair[0]]);
            }
        }
    }
}

impl Shape {
    /// Light that is `strong` at one edge and out at the other.
    fn halo(&mut self, lit: Vec2, dark: Vec2, near: f32, far: f32, fade_from: f32, strong: f32) {
        // Three parts, for a curve and not a straight ramp.
        let level = |t: f32| Vec3::splat(strong * (1.0 - t) * (1.0 - t)).extend(1.0);
        for part in 0..3 {
            let (a, b) = (part as f32 / 3.0, (part + 1) as f32 / 3.0);
            let (mut edges, mut colors) = ([lit.lerp(dark, a), lit.lerp(dark, b)], [level(a), level(b)]);
            if edges[0].x > edges[1].x {
                edges.reverse();
                colors.reverse();
            }
            self.shaded_strip(edges, near, far, fade_from, colors);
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
        // Its light on the board beside it, and in the air outside it.
        let edge = side * width * 0.5;
        shape.halo(Vec2::new(edge, 0.014), Vec2::new(edge - side * 0.6, 0.014), near, far, fade_from, 0.26);
        let outside = side * (width * 0.5 + 0.16);
        shape.halo(Vec2::new(outside, 0.1), Vec2::new(outside + side * 0.9, -0.25), near, far, fade_from, 0.30);
    }
    shape.mesh()
}

/// The light down a lane from its fret target.
pub(crate) fn lane_light(far: f32) -> Mesh {
    let mut shape = Shape::default();
    for side in [-0.5, 0.5] {
        shape.halo(Vec2::new(0.0, 0.016), Vec2::new(side, 0.016), 0.0, far, 0.0, 1.5);
    }
    shape.mesh()
}

/// A bolt of lightning along Z: a white heart in a halo of `color`. `form`
/// picks one of several.
pub(crate) fn bolt(far: f32, form: u32, color: Color) -> Mesh {
    let mut shape = Shape::default();
    let mut chance = form.wrapping_mul(2_654_435_761) | 1;
    let mut next = || {
        chance ^= chance << 13;
        chance ^= chance >> 17;
        chance ^= chance << 5;
        (chance & 0xffff) as f32 / 65_535.0
    };
    let halo = linear(color) * 0.55;
    let mut arc = |from: Vec3, to_z: f32, strong: f32| {
        let mut last = from;
        while last.z > to_z {
            let at = Vec3::new((next() - 0.5) * 0.30, 0.05 + next() * 0.42, last.z - 0.22 - 0.42 * next());
            let level = |z: f32| strong * (1.0 - (z / far).powi(2)).max(0.0);
            for lift in [Vec3::Y, Vec3::X] {
                for (half, color) in [(0.20, halo), (0.028, Vec4::ONE)] {
                    let first = shape.positions.len() as u32;
                    for point in [last, at] {
                        let lit = (color * level(point.z)).with_w(1.0);
                        for (off, color) in [(-half, Vec4::W), (0.0, lit), (half, Vec4::W)] {
                            shape.vertex(point + lift * off, Vec3::Z, Vec2::ZERO, color);
                        }
                    }
                    for i in [0, 1] {
                        let a = first + i;
                        shape.indices.extend([a, a + 1, a + 4, a, a + 4, a + 3]);
                    }
                }
            }
            last = at;
        }
    };
    arc(Vec3::new(0.0, 0.1, 0.0), far, 1.0);
    // A second, weaker arc over a part of it.
    let from = far * (0.08 + 0.09 * form as f32);
    arc(Vec3::new(0.0, 0.1, from), from + far * 0.3, 0.6);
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

impl GemShape {
    pub(crate) const ALL: [Self; 3] = [Self::Strum, Self::HammerOn, Self::Star];
}

/// `band` is the ring round the body: chrome, or a lane's own colour.
pub(crate) fn gem(shape: GemShape, color: Color, band: Option<Color>) -> Mesh {
    let color = linear(color);
    let band_color = band.map_or(CHROME, linear);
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
                (0.95, 0.10, band_color),
                (0.86, 0.15, band_color),
                (0.86, 0.15, deep),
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
                (0.92, 0.0, band.map_or(deep, linear)),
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

/// The outline of a lane's crystal: a hexagon in the middle of the track,
/// triangles that point out at its edges, and diamonds between them. The
/// corners go round from the player's side toward +X.
fn crystal_outline(lane: usize, lanes: usize) -> Vec<Vec2> {
    let side = (2 * lane + 1).cmp(&lanes) as i32 as f32;
    let mut corners = if side == 0.0 {
        vec![Vec2::new(0.47, 0.0), Vec2::new(0.25, 0.40), Vec2::new(-0.25, 0.40), Vec2::new(-0.47, 0.0), Vec2::new(-0.25, -0.40), Vec2::new(0.25, -0.40)]
    } else if lane == 0 || lane + 1 == lanes {
        vec![Vec2::new(0.47 * side, 0.0), Vec2::new(-0.33 * side, 0.45), Vec2::new(-0.33 * side, -0.45)]
    } else {
        vec![Vec2::new(0.47, 0.0), Vec2::new(0.0, 0.45), Vec2::new(-0.47, 0.0), Vec2::new(0.0, -0.45)]
    };
    let turn = |at: &Vec2| at.x.atan2(at.y).rem_euclid(std::f32::consts::TAU);
    corners.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
    corners
}

/// Flat faces between copies of an outline, from the outside in. Each copy
/// has a scale, a height and a colour.
fn faceted(outline: &[Vec2], rings: &[Ring], uv: Vec2) -> Mesh {
    let mut shape = Shape::default();
    // The middle of the corners, so that a small copy stays inside.
    let middle = outline.iter().sum::<Vec2>() / outline.len() as f32;
    let at = |ring: &Ring, corner: usize| {
        let flat = middle + (outline[corner % outline.len()] - middle) * ring.0;
        Vec3::new(flat.x, ring.1, flat.y)
    };
    for pair in rings.windows(2) {
        let (outer, inner) = (&pair[0], &pair[1]);
        if outer.0 == inner.0 && outer.1 == inner.1 {
            continue;
        }
        for corner in 0..outline.len() {
            let points = [at(outer, corner), at(outer, corner + 1), at(inner, corner + 1), at(inner, corner)];
            let normal = (points[1] - points[0]).cross(points[2] - points[0]);
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| shape.vertex(points[i], normal, uv, if i < 2 { outer.2 } else { inner.2 }));
            shape.indices.extend([a, b, c, a, c, d]);
        }
    }
    shape.mesh()
}

/// A cut crystal in its lane's outline. `rim` is its lit edge.
pub(crate) fn crystal(shape: GemShape, lane: usize, lanes: usize, color: Color, rim: Color) -> Mesh {
    let outline = crystal_outline(lane, lanes);
    let color = linear(color);
    let rim = (linear(rim).lerp(WHITE, 0.12) * 1.7).with_w(1.0);
    let deep = (color * 0.30).with_w(1.0);
    let bright = (color.lerp(WHITE, 0.30) * 1.25).with_w(1.0);
    let mut rings = vec![(1.0, 0.0, DARK), (1.0, 0.05, DARK), (0.98, 0.05, rim), (0.96, 0.13, rim), (0.84, 0.15, rim)];
    match shape {
        // A steep crown to a small flat top.
        GemShape::Strum | GemShape::Star => {
            rings.extend([(0.84, 0.15, DARK), (0.76, 0.13, DARK), (0.76, 0.13, deep), (0.30, 0.46, color), (0.30, 0.46, bright), (0.0, 0.50, bright)]);
        }
        // An open frame round a low heart.
        GemShape::HammerOn => {
            rings.extend([(0.70, 0.08, rim), (0.70, 0.08, DARK), (0.40, 0.04, DARK), (0.40, 0.04, bright), (0.0, 0.22, bright)]);
        }
    }
    faceted(&outline, &rings, Vec2::ZERO)
}

/// The socket that a lane's crystal fits.
pub(crate) fn crystal_target(lane: usize, lanes: usize, color: Color) -> Mesh {
    let color = linear(color);
    let steel = Vec4::new(0.16, 0.17, 0.24, 1.0);
    let rings = [
        (1.10, 0.0, DARK),
        (1.08, 0.10, steel),
        (1.03, 0.14, steel),
        (1.03, 0.14, color * 1.3),
        (0.93, 0.14, color * 1.3),
        (0.90, 0.09, DARK),
        (0.86, 0.03, DARK),
        (0.0, 0.03, DARK),
    ];
    faceted(&crystal_outline(lane, lanes), &rings, Vec2::ZERO)
}

/// The plate in the socket. Its material gives it its colour.
pub(crate) fn crystal_button(lane: usize, lanes: usize) -> Mesh {
    let grey = Vec4::new(0.35, 0.35, 0.35, 1.0);
    let rings = [(0.80, 0.0, grey), (0.78, 0.11, WHITE), (0.68, 0.15, WHITE), (0.60, 0.12, grey), (0.0, 0.12, grey)];
    faceted(&crystal_outline(lane, lanes), &rings, Vec2::ZERO)
}

/// The middle of a light's picture, where it is brightest: a shape with this
/// UV is lit all over.
const LIT: Vec2 = Vec2::splat(0.5);

/// A line of light in a crystal's outline.
pub(crate) fn crystal_ring(lane: usize, lanes: usize) -> Mesh {
    faceted(&crystal_outline(lane, lanes), &[(1.0, 0.0, Vec4::W), (0.92, 0.0, WHITE), (0.86, 0.0, WHITE), (0.60, 0.0, Vec4::W)], LIT)
}

/// The disc and the two jets round a crystal that gives quasar power. The disc
/// is brighter on two sides, so that its turn is seen.
pub(crate) fn quasar() -> Mesh {
    const SIDES: u32 = 36;
    let mut shape = Shape::default();
    for step in 0..=SIDES {
        let angle = step as f32 / SIDES as f32 * std::f32::consts::TAU;
        let level = 0.25 + 0.75 * angle.cos().powi(2);
        for (radius, strong) in [(0.50, 0.0), (0.60, 1.0), (0.80, 0.0)] {
            shape.vertex(Vec3::new(angle.sin() * radius, 0.0, angle.cos() * radius), Vec3::Y, LIT, (WHITE * (level * strong)).with_w(1.0));
        }
        if step < SIDES {
            for i in [0, 1] {
                let a = step * 3 + i;
                shape.indices.extend([a, a + 1, a + 4, a, a + 4, a + 3]);
            }
        }
    }
    for side in [Vec3::X, Vec3::Z] {
        for up in [1.0, -1.0] {
            let [a, b, c, d] = [(-side * 0.07, Vec4::W), (Vec3::ZERO, WHITE), (side * 0.07, Vec4::W), (Vec3::Y * 1.25 * up, Vec4::W)]
                .map(|(at, color)| shape.vertex(at, Vec3::Y, LIT, color));
            shape.indices.extend([a, b, d, b, c, d]);
        }
    }
    shape.mesh()
}

/// A splinter of a crystal, about one unit long.
pub(crate) fn splinter(color: Color) -> Mesh {
    let color = linear(color);
    let outline = [Vec2::new(0.0, 0.5), Vec2::new(0.22, -0.2), Vec2::new(-0.16, -0.32)];
    let bright = (color.lerp(WHITE, 0.35) * 1.6).with_w(1.0);
    faceted(&outline, &[(0.0, -0.12, color), (1.0, 0.0, color), (0.0, 0.16, bright)], Vec2::ZERO)
}

/// The tail behind a held crystal: a beam between two bright lines. It is 1
/// long, from Z = 0 to -1.
pub(crate) fn beam_tail(fades: bool, color: Color) -> Mesh {
    let mut shape = Shape::default();
    let fade_from = if fades { -0.45 } else { -1.0 };
    let color = linear(color);
    let mut line = |from: f32, to: f32, y: f32, color: Vec4| shape.strip([Vec2::new(from, y), Vec2::new(to, y)], 0.0, -1.0, fade_from, color);
    line(-0.17, 0.17, 0.02, (color * 0.30).with_w(0.75));
    for side in [-1.0_f32, 1.0] {
        let (a, b) = (side * 0.13, side * 0.19);
        line(a.min(b), a.max(b), 0.035, color.lerp(WHITE, 0.15));
    }
    line(-0.025, 0.025, 0.035, color.lerp(WHITE, 0.5));
    shape.mesh()
}

/// The middle of a lane.
pub(crate) fn lane_x(lane: usize, lanes: usize) -> f32 {
    lane as f32 - (lanes as f32 - 1.0) * 0.5
}
