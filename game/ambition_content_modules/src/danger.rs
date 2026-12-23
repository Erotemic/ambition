//! One picture of danger for Wolfenstein, for his head and for the techniques
//! bosses share: where a move is
//! about to hit, as the engine's attack light, from the volumes it hits with.
//! Light wells up where a blow lands, lies along what a body or a bolt sweeps,
//! and stands round a circle.

use ambition_combat_port::{AttackMark, AttackMarkPort, EMBER};
use ambition_extension_sdk::{Fault, Invocation};
use bevy_math::Vec2;

fn mark(inv: &mut Invocation<'_>, slot: u32, (centre, half): (Vec2, Vec2), progress: f32, shape: &str, angle: f32) -> Result<(), Fault> {
    inv.submit::<AttackMarkPort>(AttackMark {
        slot,
        center: centre.into(),
        half_extent: half.into(),
        progress: progress.clamp(0.0, 1.0),
        active: false,
        shape: shape.into(),
        angle,
        color: EMBER,
        hold_s: 0.0,
    })
}

/// The light of a boss technique that several bosses share.
pub(crate) const ROSE: [f32; 4] = [1.0, 0.2, 0.42, 1.1];

/// A mark of a shared technique. `live` is the hazard itself, which hurts now.
pub(crate) fn technique(slot: u32, (centre, half): (Vec2, Vec2), progress: f32, shape: &str, live: bool) -> AttackMark {
    AttackMark {
        slot,
        center: centre.into(),
        half_extent: half.into(),
        progress: progress.clamp(0.0, 1.0),
        active: live,
        shape: shape.into(),
        angle: 0.0,
        color: if live { [1.0, 0.12, 0.3, 1.6] } else { ROSE },
        hold_s: 0.0,
    }
}

/// A box, `(centre, half)` in the world, that is hit when `progress` is 1.
pub(crate) fn area(inv: &mut Invocation<'_>, slot: u32, area: (Vec2, Vec2), progress: f32) -> Result<(), Fault> {
    mark(inv, slot, area, progress, "ground", 0.0)
}

/// The floor from `x` to `end` that something `high` rolls along.
pub(crate) fn lane(inv: &mut Invocation<'_>, slot: u32, x: f32, end: f32, floor: f32, high: f32, progress: f32) -> Result<(), Fault> {
    let half = Vec2::new((end - x).abs() * 0.5, high * 0.5);
    if half.x < 1.0 {
        return Ok(());
    }
    area(inv, slot, (Vec2::new((x + end) * 0.5, floor - half.y), half), progress)
}

/// What sweeps straight from `from` to `to`, `width` wide.
pub(crate) fn beam(inv: &mut Invocation<'_>, slot: u32, from: Vec2, to: Vec2, width: f32, progress: f32) -> Result<(), Fault> {
    let way = to - from;
    if way.length() < 1.0 {
        return Ok(());
    }
    mark(inv, slot, ((from + to) * 0.5, Vec2::new(way.length(), width) * 0.5), progress, "band", way.to_angle())
}

/// The circle of `radius` round `centre`.
pub(crate) fn ring(inv: &mut Invocation<'_>, slot: u32, centre: Vec2, radius: f32, progress: f32) -> Result<(), Fault> {
    mark(inv, slot, (centre, Vec2::splat(radius)), progress, "round", 0.0)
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
