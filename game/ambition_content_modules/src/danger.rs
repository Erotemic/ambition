//! One picture of danger for Wolfenstein and for his head: what a move is
//! about to hit, drawn from the volumes it hits with.
//!
//! - An orange BOX: a blow lands in it. Its bar fills until it does.
//! - Two orange LINES: a body or a bolt sweeps the band between them.
//! - An orange RING: a circle round the body.
//!
//! Orange belongs to nothing else in the fight: their lightning is blue or
//! green, his room and its fire are red. The lines keep their colour at every
//! quality level and the box is plain colour, so no warning needs a shader.

use ambition_combat_port::{AttackMark, AttackMarkPort, Lightning, LightningPort, Spot};
use ambition_extension_sdk::{Fault, Invocation};
use bevy_math::Vec2;

const LINE: &str = "warning";
/// A line is asked again each tick for a little longer than a tick.
const HOLD_S: f32 = 0.06;
const RING_LINES: usize = 16;

/// A box, `(centre, half)` in the world, that is hit when `progress` is 1.
pub(crate) fn area(inv: &mut Invocation<'_>, slot: u32, (centre, half): (Vec2, Vec2), progress: f32) -> Result<(), Fault> {
    inv.submit::<AttackMarkPort>(AttackMark {
        slot,
        center: centre.into(),
        half_extent: half.into(),
        progress: progress.clamp(0.0, 1.0),
        active: false,
    })
}

/// The band a box of `half` sweeps with its middle on `points`, as the lines
/// along its two sides, over the `floor`.
pub(crate) fn path(inv: &mut Invocation<'_>, key: &str, points: &[Vec2], half: Vec2, floor: f32) -> Result<(), Fault> {
    for (n, side) in band(points, half).into_iter().enumerate() {
        let side: Vec<Vec2> = side.into_iter().map(|p| p.min(Vec2::new(f32::MAX, floor))).collect();
        for (k, ends) in side.windows(2).enumerate() {
            line(inv, format!("{key}_{n}_{k}"), Spot::World(ends[0].into()), Spot::World(ends[1].into()))?;
        }
    }
    Ok(())
}

/// The two sides of the band: as far off the path, across it, as the box
/// reaches that way.
fn band(points: &[Vec2], half: Vec2) -> [Vec<Vec2>; 2] {
    [1.0, -1.0].map(|sign| {
        (0..points.len())
            .map(|k| {
                let along = points[(k + 1).min(points.len() - 1)] - points[k.saturating_sub(1)];
                let across = along.normalize_or(Vec2::X).perp();
                points[k] + across * sign * (across.abs().dot(half))
            })
            .collect()
    })
}

/// A straight bolt `width` wide from `from` to `to`; `aimed` draws its middle
/// too, when its aim will not move any more.
pub(crate) fn beam(inv: &mut Invocation<'_>, key: &str, from: Vec2, to: Vec2, width: f32, aimed: bool) -> Result<(), Fault> {
    let across = (to - from).normalize_or(Vec2::X).perp() * width * 0.5;
    for (n, off) in [Some(across), Some(-across), aimed.then_some(Vec2::ZERO)].into_iter().enumerate() {
        if let Some(off) = off {
            line(inv, format!("{key}_{n}"), Spot::World((from + off).into()), Spot::World((to + off).into()))?;
        }
    }
    Ok(())
}

/// The circle of `radius` round `centre`, over the `floor`.
pub(crate) fn ring(inv: &mut Invocation<'_>, key: &str, centre: Vec2, radius: f32, floor: f32) -> Result<(), Fault> {
    let at = |k: usize| {
        let p = centre + Vec2::from_angle(std::f32::consts::TAU * k as f32 / RING_LINES as f32) * radius;
        Spot::World([p.x, p.y.min(floor)])
    };
    for k in 0..RING_LINES {
        line(inv, format!("{key}_{k}"), at(k), at(k + 1))?;
    }
    Ok(())
}

fn line(inv: &mut Invocation<'_>, key: String, from: Spot, to: Spot) -> Result<(), Fault> {
    inv.submit::<LightningPort>(Lightning { key, from, to, look: LINE.into(), glow: None, hold_s: HOLD_S })
}

/// The box that holds two boxes.
pub(crate) fn both((a, ah): (Vec2, Vec2), (b, bh): (Vec2, Vec2)) -> (Vec2, Vec2) {
    let (lo, hi) = ((a - ah).min(b - bh), (a + ah).max(b + bh));
    ((lo + hi) * 0.5, (hi - lo) * 0.5)
}

/// `area` as far as it is inside `lo..hi`: nobody stands in a wall or under
/// the floor.
pub(crate) fn within((centre, half): (Vec2, Vec2), lo: Vec2, hi: Vec2) -> (Vec2, Vec2) {
    let (a, b) = ((centre - half).max(lo), (centre + half).min(hi));
    ((a + b) * 0.5, ((b - a) * 0.5).max(Vec2::ONE))
}

/// A bolt's column, `width` wide at `x`, from `top` down to `floor`.
pub(crate) fn column(x: f32, width: f32, top: f32, floor: f32) -> (Vec2, Vec2) {
    (Vec2::new(x, (top + floor) * 0.5), Vec2::new(width, floor - top) * 0.5)
}
