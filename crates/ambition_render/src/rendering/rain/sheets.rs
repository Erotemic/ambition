//! The drops of one sheet of rain, as triangles.
//!
//! No drop is kept. A drop is a function of its number and of how far the
//! rain has come down, in a field that wraps round the view, as a mote is
//! ([`super::super::ambient_motes`]). So its splash, a moment later, needs no
//! memory: it is the same drop, a little under what it came down on.

use bevy::prelude::*;

use super::cover::{Cover, Lands};
use crate::folded_mesh::Tris;

/// How a sheet of rain looks, in a view 720 units high.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    /// Units a second.
    pub fall: f32,
    pub length: f32,
    pub width: f32,
    /// How opaque a drop is in the heaviest rain.
    pub alpha: f32,
    /// Its part of all the drops.
    pub share: f32,
    pub splashes: bool,
    /// Mixes its dice with those of no other sheet.
    pub salt: u32,
}

pub const FAR: Sheet = Sheet { fall: 800.0, length: 24.0, width: 1.1, alpha: 0.36, share: 0.40, splashes: false, salt: 1 };
pub const ROOF: Sheet = Sheet { fall: 1200.0, length: 38.0, width: 1.7, alpha: 0.55, share: 0.35, splashes: true, salt: 2 };
pub const STREET: Sheet = Sheet { fall: 1600.0, length: 66.0, width: 2.3, alpha: 0.50, share: 0.25, splashes: true, salt: 3 };

/// How long a splash is seen.
const SPLASH: f32 = 0.14;
/// The colour of water in the air.
pub const WATER: [f32; 3] = [0.66, 0.77, 0.92];

/// How far a sheet has come, kept for each view. A sum, and not a place made
/// from the time and the present wind: drops would jump when the wind turns.
#[derive(Clone, Copy, Debug, Default)]
pub struct Come {
    pub down: f64,
    pub across: f64,
}

impl Come {
    pub fn on(&mut self, sheet: &Sheet, k: f32, slant: f32, dt: f32) {
        let step = f64::from(sheet.fall * k * dt);
        self.down += step;
        self.across += step * f64::from(slant);
    }
}

pub(super) fn dice(n: u32, salt: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// The head of drop `n`.
fn drop_at(sheet: &Sheet, n: u32, field: Rect, come: Come) -> Vec2 {
    let roll = |salt| dice(n, sheet.salt * 16 + salt);
    let pace = f64::from(0.85 + 0.3 * roll(0));
    let size = field.size();
    let wrap = |home: f32, gone: f64, from: f32, size: f32| {
        from + (f64::from(home * size) + gone * pace - f64::from(from)).rem_euclid(f64::from(size)) as f32
    };
    Vec2::new(
        wrap(roll(1), come.across, field.min.x, size.x),
        wrap(roll(2), come.down, field.min.y, size.y),
    )
}

/// What the drops of one frame are drawn with.
#[derive(Clone, Copy, Debug)]
pub struct Fall {
    /// The part of the world that has rain, a little more than the view.
    pub field: Rect,
    pub drops: usize,
    pub alpha: f32,
    /// World units for each unit of a view 720 high.
    pub k: f32,
    pub slant: f32,
}

pub fn draw_drops(tris: &mut Tris, sheet: &Sheet, fall: &Fall, come: Come, cover: &Cover) {
    let Fall { field, drops, alpha, k, slant } = *fall;
    let back = -Vec2::new(slant, 1.0).normalize();
    let side = back.perp() * (sheet.width * k * 0.5);
    let water = |alpha: f32| [WATER[0], WATER[1], WATER[2], alpha];
    for n in 0..drops as u32 {
        let head = drop_at(sheet, n, field, come);
        let land = cover.under(head);
        // On a roof each drop has its own place down the tiles.
        let on = land.map(|land| land.y + land.face * dice(n, sheet.salt * 16 + 5));
        let under = on.map_or(-1.0, |y| head.y - y);
        let long = sheet.length * k * (0.7 + 0.6 * dice(n, sheet.salt * 16 + 3));
        if under < 0.0 {
            let shade = alpha * (0.6 + 0.4 * dice(n, sheet.salt * 16 + 4));
            let (tip, tail) = (water(shade), water(0.0));
            let end = head + back * long;
            let corners = [head + side, head - side, end];
            let first = tris.vertex(corners[0], tip);
            tris.vertex(corners[1], tip);
            tris.vertex(corners[2], tail);
            tris.indices.extend_from_slice(&[first, first + 1, first + 2]);
            continue;
        }
        let age = under / (sheet.fall * k * SPLASH);
        if !sheet.splashes || age >= 1.0 {
            continue;
        }
        let (Some(y), Some(what)) = (on, land.map(|land| land.what)) else { continue };
        let at = Vec2::new(head.x - slant * under, y);
        let shade = alpha * 2.0 * (1.0 - age);
        if what == Lands::Water {
            ring(tris, at, Vec2::new(14.0, 4.0) * (k * (0.25 + 0.75 * age)), k, water(shade.min(0.8)));
            continue;
        }
        let out = 7.5 * k * (0.35 + 0.65 * age);
        for way in [-1.0, 1.0] {
            let to = at + Vec2::new(way * out, -out * (1.0 - 0.5 * age));
            let first = tris.vertex(at, water(shade.min(0.9)));
            tris.vertex(to + Vec2::new(0.0, -k), water(shade.min(0.9)));
            tris.vertex(to + Vec2::new(way * k, k * 0.6), water(0.0));
            tris.indices.extend_from_slice(&[first, first + 1, first + 2]);
        }
    }
}

/// A flat ring on water, `half` in size.
pub(super) fn ring(tris: &mut Tris, at: Vec2, half: Vec2, k: f32, color: [f32; 4]) {
    const SIDES: u32 = 10;
    let first = tris.positions.len() as u32;
    for side in 0..SIDES {
        let out = Vec2::from_angle(side as f32 / SIDES as f32 * std::f32::consts::TAU);
        tris.vertex(at + out * half, color);
        tris.vertex(at + out * (half - Vec2::new(1.6, 0.9) * k).max(Vec2::ZERO), color);
    }
    for side in 0..SIDES {
        let [a, b] = [side * 2, (side + 1) % SIDES * 2].map(|corner| first + corner);
        tris.indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect { min: Vec2::new(100.0, 50.0), max: Vec2::new(1400.0, 800.0) };
    const RAIN: Fall = Fall { field: VIEW, drops: 400, alpha: 0.4, k: 1.0, slant: 0.2 };

    /// Every drop and every splash is over the ledge or beside its dry part.
    #[test]
    fn no_drop_is_drawn_under_a_ledge() {
        let mut cover = Cover::over(VIEW, 8.0, RAIN.slant);
        let (left, right, ledge) = (500.0, 900.0, 300.0);
        cover.add_line(Vec2::new(0.0, 780.0), Vec2::new(1600.0, 780.0), Lands::Ground);
        cover.add_line(Vec2::new(left, ledge), Vec2::new(right, ledge), Lands::Roof);
        cover.settle();
        let mut under = 0;
        for tick in 0..60 {
            let mut come = Come::default();
            come.on(&STREET, 1.0, RAIN.slant, tick as f32 / 60.0);
            let mut tris = Tris::default();
            draw_drops(&mut tris, &STREET, &RAIN, come, &cover);
            assert!(!tris.is_empty());
            for p in &tris.positions {
                let lee = RAIN.slant * (p.y - ledge);
                if p.y > ledge + 60.0 && p.y < 760.0 {
                    assert!(p.x < left + lee + 12.0 || p.x > right + lee - 12.0, "a drop at {p}");
                    under += 1;
                }
            }
        }
        assert!(under > 1000, "control: it rains beside the ledge");
    }

    /// A gust moves a drop by no more than its fall in that frame.
    #[test]
    fn a_change_of_wind_does_not_move_the_rain_that_is_there() {
        let mut come = Come::default();
        come.on(&STREET, 1.0, 0.1, 200.0);
        let before: Vec<Vec2> = (0..200).map(|n| drop_at(&STREET, n, VIEW, come)).collect();
        come.on(&STREET, 1.0, 0.4, 1.0 / 60.0);
        for (n, old) in before.into_iter().enumerate() {
            let step = (drop_at(&STREET, n as u32, VIEW, come) - old).abs();
            // Round the edge of the field it comes in at the other side.
            let step = step.min((VIEW.size() - step).abs());
            assert!(step.x < 13.0 && step.y < 32.0, "{step}");
        }
    }
}
