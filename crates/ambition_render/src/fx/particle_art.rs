//! What a particle looks like above the lowest quality tiers.
//!
//! One atlas, drawn here once and shared by every particle, so a crowd of
//! them stays one batch. A cell holds brightness and coverage only; the
//! particle's own colour tints it. [`ParticleDetail::Flat`] draws plain
//! squares and no atlas.

use ambition_persistence::settings::{ParticleDetail, ResolvedVisualQuality};
use bevy::ecs::system::SystemParam;
use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;

use crate::rendering::sprite_frame::WorldSpriteRasterItem;
use ambition_vfx::vfx::RingShape;

use super::{ParticleKind, ParticleVisual, STREAK_SECONDS};

const CELL: usize = 64;
const COLUMNS: usize = 6;
/// Puff variants. Each is a row, and its columns are the ages of the puff.
const PUFFS: usize = 3;
const ROWS: usize = PUFFS + 2;
/// After the puffs: shard shapes, the spark, the streak, then the coin.
const SHARDS: usize = 4;
pub(super) const SPARK: usize = PUFFS * COLUMNS + SHARDS;
const STREAK: usize = SPARK + 1;
const COIN: usize = STREAK + 1;
/// An expanding ring with a soft inner wash: a blow with no authored mark.
pub(super) const FLASH: usize = COIN + 1;

/// A splinter of light: a long faceted sliver along `x`, sharp at both ends.
pub(super) const SPLINTER: usize = FLASH + 1;
const STAR: usize = SPLINTER + 1;
/// A round mote of dust.
const MOTE: usize = STAR + 1;
/// How much longer than wide a mote is drawn, as the seconds of travel at its
/// speed: a slow one is round and a fast one is a dash.
const MOTE_STRETCH_SECONDS: f32 = 0.045;

/// A flat ring, seen across a floor, once for each [`RINGS`]. Its own image: it is drawn
/// far wider than high, and its line must stay thin.
const RING_WIDTH: usize = 256;
const RING_HEIGHT: usize = 72;
/// The outlines, in the order of the image's rows.
const RINGS: [RingShape; 3] = [RingShape::Round, RingShape::Triangle, RingShape::Hexagon];

/// The column of light, one row for each age of it.
const BLAST_LENGTH: usize = 256;
const BLAST_WIDTH: usize = 96;
const BLAST_AGES: usize = 8;

/// The spark's halo is drawn at this brightness and its tint is raised to
/// match, so the core saturates to white-hot and the halo keeps the colour.
const HALO: f32 = 0.5;

/// How many times as long as its square a drawn billow of smoke stays up.
pub(super) const SMOKE_LINGERS: f32 = 1.8;

#[derive(Resource)]
pub struct ParticleArt {
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    blast: Handle<Image>,
    blast_layout: Handle<TextureAtlasLayout>,
    ring: Handle<Image>,
    ring_layout: Handle<TextureAtlasLayout>,
}

/// The size, turn, colour and cell of one particle on one frame.
pub struct Dressing {
    pub size: BVec2,
    pub turn: f32,
    pub color: Color,
    pub cell: usize,
}

impl ParticleArt {
    fn new(images: &mut Assets<Image>, layouts: &mut Assets<TextureAtlasLayout>) -> Self {
        Self {
            image: images.add(atlas_image()),
            layout: layouts.add(TextureAtlasLayout::from_grid(
                UVec2::splat(CELL as u32),
                COLUMNS as u32,
                ROWS as u32,
                None,
                None,
            )),
            blast: images.add(blast_image()),
            blast_layout: layouts.add(TextureAtlasLayout::from_grid(
                UVec2::new(BLAST_LENGTH as u32, BLAST_WIDTH as u32),
                1,
                BLAST_AGES as u32,
                None,
                None,
            )),
            ring: images.add(ring_image()),
            ring_layout: layouts.add(TextureAtlasLayout::from_grid(
                UVec2::new(RING_WIDTH as u32, RING_HEIGHT as u32),
                1,
                RINGS.len() as u32,
                None,
                None,
            )),
        }
    }

    /// Draw a ring that lies on the floor.
    pub(super) fn draw_ring(&self, art: &mut WorldSpriteRasterItem, outline: RingShape, size: BVec2, color: Color) {
        draw_cell(art, &self.ring, &self.ring_layout, RINGS.iter().position(|ring| *ring == outline).unwrap_or(0), size, lit(color));
    }

    /// Draw a column of light at age fraction `t`, its base at `-x`.
    pub(super) fn draw_blast(&self, art: &mut WorldSpriteRasterItem, t: f32, size: BVec2, color: Color) {
        let age = ((t * BLAST_AGES as f32) as usize).min(BLAST_AGES - 1);
        draw_cell(art, &self.blast, &self.blast_layout, age, size, lit(color));
    }

    /// Draw one cell of the atlas as this sprite.
    pub fn draw(&self, art: &mut WorldSpriteRasterItem, cell: usize, size: BVec2, color: Color) {
        draw_cell(art, &self.image, &self.layout, cell, size, color);
    }
}

fn draw_cell(
    art: &mut WorldSpriteRasterItem,
    image: &Handle<Image>,
    layout: &Handle<TextureAtlasLayout>,
    cell: usize,
    size: BVec2,
    color: Color,
) {
    art.edit(|sprite| {
        if sprite.image != *image {
            sprite.image = image.clone();
            sprite.texture_atlas = Some(TextureAtlas { layout: layout.clone(), index: cell });
        } else if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = cell;
        }
        sprite.custom_size = Some(size);
        sprite.color = color;
    });
}

/// The drawn art, for a system that has a flat road as well.
#[derive(SystemParam)]
pub struct DrawnParticles<'w> {
    quality: Option<Res<'w, ResolvedVisualQuality>>,
    art: Option<Res<'w, ParticleArt>>,
}

impl DrawnParticles<'_> {
    /// `None` where this quality, or a host with no image store, draws flat.
    pub fn look(&self) -> Option<(&ParticleArt, ParticleDetail)> {
        let detail = self.quality.as_ref()?.budget.particles.detail;
        (detail != ParticleDetail::Flat).then_some(())?;
        Some((self.art.as_deref()?, detail))
    }
}

/// Draw the atlas the first time a quality asks for it.
pub(super) fn draw_particle_art(
    mut commands: Commands,
    quality: Option<Res<ResolvedVisualQuality>>,
    images: Option<ResMut<Assets<Image>>>,
    layouts: Option<ResMut<Assets<TextureAtlasLayout>>>,
) {
    let (Some(quality), Some(mut images), Some(mut layouts)) = (quality, images, layouts) else {
        return;
    };
    if quality.budget.particles.detail != ParticleDetail::Flat {
        commands.insert_resource(ParticleArt::new(&mut images, &mut layouts));
    }
}

/// The tint that gives a light its white-hot core and leaves its halo `color`.
pub(super) fn lit(color: Color) -> Color {
    let c = color.to_srgba();
    Color::srgba(c.red / HALO, c.green / HALO, c.blue / HALO, c.alpha)
}

/// Whether the drawn art covers this kind. A heart brings its own picture.
pub fn covers(kind: ParticleKind) -> bool {
    kind != ParticleKind::Heart
}

/// A stable number in `0..1` for one particle and one use of it.
fn vary(seed: u32, use_of: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9E37_79B9) ^ use_of.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h & 0xFFFF) as f32 / 65535.0
}

/// How `p` is drawn at this moment. `heading` is the angle of its velocity on
/// screen.
pub(super) fn dress(p: &ParticleVisual, seed: u32, heading: f32, detail: ParticleDetail) -> Dressing {
    let t = (p.age / p.lifetime).clamp(0.0, 1.0);
    let [r, g, b, a] = p.rgba;
    let side = if vary(seed, 1) < 0.5 { -1.0 } else { 1.0 };
    let speed = p.vel.length();
    match p.kind {
        ParticleKind::Smoke => {
            // Opens fast, then keeps swelling slowly while it thins and tears.
            let opened = 1.0 - (1.0 - t).powi(3);
            let full = if detail == ParticleDetail::Rich { 1.2 } else { 1.0 };
            let size = full * p.radius * (2.6 + 3.6 * opened) * (0.8 + 0.5 * vary(seed, 2));
            let variant = (vary(seed, 3) * PUFFS as f32) as usize % PUFFS;
            let stage = ((t * COLUMNS as f32) as usize).min(COLUMNS - 1);
            Dressing {
                size: BVec2::splat(size),
                turn: std::f32::consts::TAU * vary(seed, 4) * 0.12 * side + side * 0.7 * opened,
                color: Color::srgba(r, g, b, a * (1.0 - t).powf(0.6)),
                cell: variant * COLUMNS + stage,
            }
        }
        ParticleKind::Shard => Dressing {
            size: BVec2::splat(p.radius * 2.4 * (1.0 - 0.15 * t)),
            // It tumbles as it flies, each piece at its own rate.
            turn: side * (vary(seed, 4) * 6.0 + p.age * (6.0 + 12.0 * vary(seed, 5))),
            color: Color::srgba(r, g, b, a * (1.0 - t * t)),
            cell: PUFFS * COLUMNS + (vary(seed, 3) * SHARDS as f32) as usize % SHARDS,
        },
        ParticleKind::Coin => Dressing {
            // Spins about its upright axis.
            size: BVec2::new((p.age * 22.0).cos().abs().max(0.15), 1.0) * p.radius * 2.2,
            turn: 0.0,
            color: Color::srgba(r, g, b, a * (1.0 - t.powi(6))),
            cell: COIN,
        },
        ParticleKind::Spark | ParticleKind::Streak => {
            let streak = p.kind == ParticleKind::Streak;
            let width = if streak { p.radius * 2.2 * (1.0 - 0.6 * t) } else { p.radius * 2.6 * (1.0 - 0.6 * t) };
            let glow = if detail == ParticleDetail::Rich { 1.35 } else { 1.0 };
            let reach = if streak { STREAK_SECONDS * 1.6 } else { STREAK_SECONDS * 1.6 };
            // A twinkle, faster as the spark dies.
            let flicker = 0.82 + 0.18 * (p.age * 70.0 + vary(seed, 6) * 6.0).sin();
            Dressing {
                size: BVec2::new((speed * reach).max(width), width) * glow,
                turn: heading,
                color: lit(Color::srgba(r, g, b, a * (1.0 - t * t) * flicker)),
                cell: if streak { STREAK } else { SPARK },
            }
        }
        ParticleKind::Dust => {
            // It goes by shrinking, not by spreading: dust that grows as it
            // fades reads as smoke.
            let width = p.radius * 1.25 * (1.0 - t * t) + 0.3;
            Dressing {
                size: BVec2::new(width + speed * MOTE_STRETCH_SECONDS, width),
                turn: heading,
                color: Color::srgba(r, g, b, (a * 1.25).min(1.0) * (1.0 - t.powi(4))),
                cell: MOTE,
            }
        }
        ParticleKind::Star => Dressing {
            // Pops open, then tumbles.
            size: BVec2::splat(p.radius * 2.7 * (0.4 + p.age * 12.0).min(1.0) * (1.0 - 0.8 * t.powi(3))),
            turn: side * (vary(seed, 4) * 6.0 + p.age * 7.0),
            color: Color::srgba(r, g, b, a * (1.0 - t.powi(5))),
            cell: STAR,
        },
        ParticleKind::Heart => unreachable!("a heart is not dressed from the particle atlas"),
    }
}

/// How far drawn smoke has curled sideways and lifted since it opened. No
/// other particle has such a drift.
pub(super) fn curl(p: &ParticleVisual, seed: u32) -> BVec2 {
    if p.kind != ParticleKind::Smoke {
        return BVec2::ZERO;
    }
    let sway = (p.age * (5.0 + 4.0 * vary(seed, 7)) + vary(seed, 8) * 6.3).sin();
    BVec2::new(sway * 26.0 * p.age, 34.0 * p.age)
}

/// Smooth value noise, one octave, repeatable for one `seed`.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let at = |ix: f32, iy: f32| {
        vary((ix as i32 as u32).wrapping_mul(7919) ^ (iy as i32 as u32).wrapping_mul(104_729), seed)
    };
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |v: f32| v * v * (3.0 - 2.0 * v);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let top = at(ix, iy) + (at(ix + 1.0, iy) - at(ix, iy)) * fx;
    let low = at(ix, iy + 1.0) + (at(ix + 1.0, iy + 1.0) - at(ix, iy + 1.0)) * fx;
    top + (low - top) * fy
}

fn billow(x: f32, y: f32, seed: u32) -> f32 {
    noise(x, y, seed) * 0.55 + noise(x * 2.1, y * 2.1, seed + 1) * 0.3 + noise(x * 4.3, y * 4.3, seed + 2) * 0.15
}

fn smoothstep(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Brightness and coverage of a puff at `(x, y)` in `-1..1`, `y` up: billows
/// that run into each other, lit from above, and torn open as they age.
fn puff(x: f32, y: f32, variant: usize, age: f32) -> (f32, f32) {
    let seed = variant as u32 * 31 + 5;
    let height = |x: f32, y: f32| {
        // Bend the plane first, so no billow is a plain disc.
        let wx = x + (billow(x * 2.4 + 3.0, y * 2.4 + 7.0, seed + 90) - 0.5) * 0.42;
        let wy = y + (billow(x * 2.4 + 8.0, y * 2.4 + 1.0, seed + 97) - 0.5) * 0.42;
        let mut sum = 0.0;
        for lobe in 0..8u32 {
            let around = std::f32::consts::TAU * (lobe as f32 * 0.382 + 0.2 * vary(seed, lobe + 20));
            let out = 0.44 * ((lobe as f32 + vary(seed, lobe + 40)) / 8.0).sqrt();
            let size = 0.34 + 0.18 * vary(seed, lobe + 60);
            let (dx, dy) = (wx - around.cos() * out, wy - around.sin() * out);
            sum += (1.0 - (dx * dx + dy * dy) / (size * size)).max(0.0).powi(2);
        }
        (sum * 0.8).min(1.6).sqrt()
    };
    let here = height(x, y);
    // The slope toward the light, which is up and a little to the left.
    let slope = (here - height(x - 0.05, y + 0.10)) / 0.11;
    let grain = billow(x * 3.0 + 9.0, y * 3.0 + 4.0, seed);
    let body = smoothstep(0.08, 1.0, here);
    // The holes open from the thin rim inward.
    let eaten = smoothstep(age * 1.3 - 0.45, age * 1.3 + 0.15, grain * 0.75 + here * 0.40);
    let shade = 0.82 + 0.085 * slope.clamp(-1.8, 1.8) + 0.16 * (grain - 0.5);
    (shade.clamp(0.42, 1.0), body * eaten)
}

/// Four angular chips, each with one bright and one dark face.
fn shard(x: f32, y: f32, shape: usize) -> (f32, f32) {
    let corners: [&[(f32, f32)]; SHARDS] = [
        &[(-0.7, -0.4), (0.1, -0.75), (0.75, 0.2), (-0.1, 0.7)],
        &[(-0.6, -0.6), (0.7, -0.35), (0.05, 0.8)],
        &[(-0.8, 0.0), (-0.1, -0.55), (0.8, -0.15), (0.45, 0.5), (-0.35, 0.45)],
        &[(-0.35, -0.8), (0.4, -0.45), (0.3, 0.75), (-0.4, 0.35)],
    ];
    let ring = corners[shape];
    let mut inside = f32::MAX;
    for (i, &(ax, ay)) in ring.iter().enumerate() {
        let (bx, by) = ring[(i + 1) % ring.len()];
        let (ex, ey) = (bx - ax, by - ay);
        inside = inside.min((ex * (y - ay) - ey * (x - ax)) / ex.hypot(ey));
    }
    let ridge = y - x * 0.4 - 0.05;
    let shade = if ridge > 0.0 { 1.0 } else { 0.62 };
    let rim = 1.0 - 0.25 * (1.0 - smoothstep(0.04, 0.14, inside));
    (shade * rim, smoothstep(0.0, 0.05, inside))
}

/// A round coin: a bright rim, a darker field and a raised bar.
fn coin(x: f32, y: f32) -> (f32, f32) {
    let d = x.hypot(y);
    let bar = x.abs() < 0.13 && y.abs() < 0.42;
    let shade = if d > 0.76 || bar { 1.0 } else { 0.74 + 0.12 * y };
    (shade, 1.0 - smoothstep(0.88, 0.95, d))
}

fn flash(x: f32, y: f32) -> (f32, f32) {
    let d = x.hypot(y);
    let ring = (-((d - 0.78) / 0.09).powi(2)).exp();
    (1.0, (ring + 0.22 * d * (1.0 - smoothstep(0.7, 0.8, d))).min(1.0) * (1.0 - smoothstep(0.92, 1.0, d)))
}

/// A sliver with straight edges, widest a third of the way along, with one
/// face brighter than the other.
fn splinter(x: f32, y: f32) -> (f32, f32) {
    let half = if x < -0.35 { (x + 1.0) / 0.65 } else { (1.0 - x) / 1.35 };
    let edge = 0.85 * half.clamp(0.0, 1.0) - y.abs();
    let core = 1.0 - smoothstep(0.0, 0.7, y.abs() / (0.85 * half.max(0.05)));
    let face = if y > 0.0 { 1.0 } else { 0.72 };
    (HALO + (1.0 - HALO) * core * face, smoothstep(0.0, 0.10, edge))
}

/// Brightness and coverage of the ring at `(u, v)` in texels from its middle:
/// a thin bright line with a soft glow inside it, dimmer on the far side.
fn floor_ring(outline: RingShape, u: f32, v: f32) -> (f32, f32) {
    let (half_w, half_h) = (RING_WIDTH as f32 * 0.5 - 5.0, RING_HEIGHT as f32 * 0.5 - 5.0);
    // 1 on the line of the outline, laid flat, and 0 at its middle.
    let across = |u: f32, v: f32| {
        let (x, y) = ((u / half_w).abs(), v / half_h);
        match outline {
            RingShape::Round => x.hypot(y),
            RingShape::Triangle => (1.5 * x - y).max(2.0 * y),
            // A corner at each end.
            RingShape::Hexagon => (x + y.abs() * 0.5).max(y.abs()),
        }
    };
    let d = across(u, v);
    // How many texels off the line, whichever way the line runs there.
    let slope = (across(u + 0.5, v) - across(u - 0.5, v)).hypot(across(u, v + 0.5) - across(u, v - 0.5)).max(1e-4);
    let off = (d - 1.0) / slope;
    let line = (-(off / 1.7).powi(2)).exp();
    let glow = if off < 0.0 { 0.30 * (off / 11.0).exp() } else { 0.30 * (-off / 2.0).exp() };
    // `v` runs down the image, so the near side is the positive one.
    let near = 0.62 + 0.38 * smoothstep(-0.6, 0.6, v / half_h);
    (HALO + (1.0 - HALO) * line, ((line + glow) * near).min(1.0))
}

fn ring_image() -> Image {
    let mut data = Vec::with_capacity(RING_WIDTH * RING_HEIGHT * RINGS.len() * 4);
    for (outline, row) in RINGS.into_iter().flat_map(|outline| (0..RING_HEIGHT).map(move |row| (outline, row))) {
        for column in 0..RING_WIDTH {
            let (shade, cover) = floor_ring(outline, column as f32 + 0.5 - RING_WIDTH as f32 * 0.5, row as f32 + 0.5 - RING_HEIGHT as f32 * 0.5);
            let grey = (shade * 255.0) as u8;
            data.extend_from_slice(&[grey, grey, grey, (cover * 255.0) as u8]);
        }
    }
    white_art(RING_WIDTH, RING_HEIGHT * RINGS.len(), data)
}

/// A hot core in a coloured halo. A streak is the same light drawn out, with
/// its head at `+x`.
fn light(x: f32, y: f32, streak: bool) -> (f32, f32) {
    // How far out from the middle of the light, with 1 the last lit texel.
    let (d, body) = if streak {
        let along = ((x + 1.0) * 0.5).clamp(0.0, 1.0);
        (y.abs() / (0.16 + 0.70 * along), 1.5 * along.powf(0.9) * (1.0 - smoothstep(0.80, 1.0, along)))
    } else {
        (x.hypot(y), 1.0)
    };
    // One smooth fall from the core to nothing: a step between the two draws
    // a pill inside a ring once the light is stretched.
    let out = (1.0 - d).clamp(0.0, 1.0);
    let core = (-d * d * 9.0).exp() * body;
    (HALO + (1.0 - HALO) * core, ((core + 0.35 * out) * out * body).min(1.0))
}

/// A five-pointed star, one point up, with a darker rim.
fn star(x: f32, y: f32) -> (f32, f32) {
    const TIP: f32 = 0.95;
    const NOTCH: f32 = 0.50;
    let point = std::f32::consts::TAU / 5.0;
    // Fold every point onto one, then measure from its edge.
    let around = ((x.atan2(y) + point * 0.5).rem_euclid(point) - point * 0.5).abs();
    let (px, py) = (x.hypot(y) * around.cos(), x.hypot(y) * around.sin());
    let (ex, ey) = (NOTCH * (point * 0.5).cos() - TIP, NOTCH * (point * 0.5).sin());
    let inside = (py * ex - (px - TIP) * ey) / ex.hypot(ey);
    (0.62 + 0.38 * smoothstep(0.08, 0.17, inside), smoothstep(0.0, 0.06, inside))
}

/// A round mote with a slightly darker rim, so that it shows on a pale wall
/// and on a dark one.
fn mote(x: f32, y: f32) -> (f32, f32) {
    let inside = 0.95 - x.hypot(y);
    (0.80 + 0.20 * smoothstep(0.08, 0.40, inside), smoothstep(0.0, 0.12, inside))
}

fn atlas_image() -> Image {
    let (width, height) = (CELL * COLUMNS, CELL * ROWS);
    let mut data = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        for column in 0..width {
            let cell = (row / CELL) * COLUMNS + column / CELL;
            // Two samples each way, for an antialiased edge.
            let (mut shade, mut cover) = (0.0, 0.0);
            for (sx, sy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                // The cell's edge texels stay clear, so a neighbour never bleeds in.
                let x = (((column % CELL) as f32 + sx) / CELL as f32 * 2.0 - 1.0) * 1.05;
                let y = (1.0 - ((row % CELL) as f32 + sy) / CELL as f32 * 2.0) * 1.05;
                let (s, c) = if x.abs() > 1.0 || y.abs() > 1.0 {
                    (0.0, 0.0)
                } else if cell < PUFFS * COLUMNS {
                    puff(x, y, cell / COLUMNS, (cell % COLUMNS) as f32 / COLUMNS as f32)
                } else if cell < SPARK {
                    shard(x, y, cell - PUFFS * COLUMNS)
                } else if cell == SPARK || cell == STREAK {
                    light(x, y, cell == STREAK)
                } else if cell == COIN {
                    coin(x, y)
                } else if cell == FLASH {
                    flash(x, y)
                } else if cell == SPLINTER {
                    splinter(x, y)
                } else if cell == STAR {
                    star(x, y)
                } else if cell == MOTE {
                    mote(x, y)
                } else {
                    (0.0, 0.0)
                };
                shade += s * c;
                cover += c;
            }
            let shade = if cover > 0.0 { shade / cover } else { 1.0 };
            let grey = (shade * 255.0) as u8;
            data.extend_from_slice(&[grey, grey, grey, (cover * 0.25 * 255.0) as u8]);
        }
    }
    white_art(width, height, data)
}

/// A column of light that flares out of its base (`x = 0`) and ends in torn
/// tongues (`x = 1`). `y` is across it, in `-1..1`. The streaks run outward
/// as it ages, and it goes out by coming apart along them.
fn blast(x: f32, y: f32, age: f32) -> (f32, f32) {
    let flow = age * 3.2;
    let half = (0.34 + 0.58 * smoothstep(0.0, 0.30, x)) * (1.0 - x.powi(4)).max(0.0).sqrt()
        // A round root, for a blast that starts inside the frame.
        * (x / 0.08).min(1.0).sqrt();
    // Long streaks: slow along the column, quick across it.
    let streak = noise(x * 3.0 - flow + 40.0, y * 7.0 + 20.0, 3) * 0.6 + noise(x * 7.0 - 2.0 * flow + 60.0, y * 15.0 + 40.0, 4) * 0.4;
    let ragged = (streak - 0.5) * (0.35 + 1.1 * x + 0.5 * age);
    let across = y.abs() / half.max(0.02) + ragged * 0.75;
    let body = 1.0 - smoothstep(0.45, 1.0, across);
    let tip = 1.0 - smoothstep(0.62, 1.0, x + (streak - 0.5) * 0.7);
    let lasting = smoothstep(age * 1.25 - 0.55, age * 1.25 - 0.10, streak + 0.35 * (1.0 - y.abs()));
    let hot = (1.0 - smoothstep(0.0, 0.75, across)) * (1.0 - 0.45 * age) * (0.75 + 0.5 * streak);
    (HALO + (1.0 - HALO) * hot.clamp(0.0, 1.0), body * tip * lasting)
}

fn blast_image() -> Image {
    let (width, height) = (BLAST_LENGTH, BLAST_WIDTH * BLAST_AGES);
    let mut data = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let age = (row / BLAST_WIDTH) as f32 / (BLAST_AGES - 1) as f32;
        let y = ((row % BLAST_WIDTH) as f32 + 0.5) / BLAST_WIDTH as f32 * 2.0 - 1.0;
        for column in 0..width {
            let (shade, cover) = blast((column as f32 + 0.5) / width as f32, y * 1.04, age);
            let grey = (shade * 255.0) as u8;
            data.extend_from_slice(&[grey, grey, grey, (cover.clamp(0.0, 1.0) * 255.0) as u8]);
        }
    }
    white_art(width, height, data)
}

/// Art in shades of white, for a sprite's colour to tint.
fn white_art(width: usize, height: usize, data: Vec<u8>) -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mut image = Image::new(
        Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    // Smooth at any size, whatever the project's default for pixel art.
    image.sampler = bevy::image::ImageSampler::linear();
    image
}
