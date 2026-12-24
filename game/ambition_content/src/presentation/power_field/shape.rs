//! The geometry of a power field: from its look and its motion to triangles.
//! Points are in body heights, from the feet, +y up.

use ambition_content_schemas::rules::PowerFieldLook;
use ambition_render::{folded_mesh::Tris, lines::Detail};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// The unit of a line's width: a centimetre on a body 1.75 m tall.
const CM: f32 = 1.0 / 175.0;
/// The soft rim of a line, so its edge is not a staircase.
const RIM: f32 = 0.45 * CM;
const GOLDEN: f32 = 0.618_034;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Motion {
    pub seconds: f32,
    /// World units a second, +y up.
    pub speed: Vec2,
    /// How far the top of the field trails, in body heights.
    pub lean: Vec2,
    /// 0 at rest to 1 in a strike, and which way it goes.
    pub drive: f32,
    pub toward: Vec2,
}

struct Trace {
    /// The Lorenz trajectory, each axis about -1 to 1: across, up, deep.
    points: Vec<Vec3>,
    /// How far along the trace each point is, 0 to 1.
    along: Vec<f32>,
}

/// One deterministic Lorenz trajectory (RK4), for every field.
fn lorenz() -> &'static Trace {
    static TRACE: OnceLock<Trace> = OnceLock::new();
    TRACE.get_or_init(|| {
        let slope = |q: Vec3| Vec3::new(10.0 * (q.y - q.x), q.x * (28.0 - q.z) - q.y, q.x * q.y - 8.0 * q.z / 3.0);
        let (mut q, step) = (Vec3::new(0.13, 1.1, 12.5), 0.009);
        let mut points = Vec::new();
        for i in 0..2800 {
            let a = slope(q);
            let b = slope(q + step * a / 2.0);
            let c = slope(q + step * b / 2.0);
            let d = slope(q + step * c);
            q += step * (a + 2.0 * b + 2.0 * c + d) / 6.0;
            if i > 1600 && i % 2 == 0 {
                points.push(Vec3::new(q.x / 19.0, (q.z - 24.0) / 23.0, q.y / 26.0));
            }
        }
        let mut along = vec![0.0];
        for pair in points.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        let whole = along[along.len() - 1];
        along.iter_mut().for_each(|at| *at /= whole);
        Trace { points, along }
    })
}

struct Inks {
    shadow: [f32; 3],
    halo: [f32; 3],
    flame: [f32; 3],
    bright: [f32; 3],
    core: [f32; 3],
}

impl Inks {
    fn of(look: &PowerFieldLook) -> Self {
        let linear = |c: [f32; 3]| {
            let c = Color::srgb(c[0], c[1], c[2]).to_linear();
            [c.red, c.green, c.blue]
        };
        Self {
            shadow: linear(look.shadow), halo: linear(look.halo), flame: linear(look.flame),
            bright: linear(look.bright), core: linear(look.core),
        }
    }
}

/// A band of one colour along `points`: `shape(i)` is its half width and its
/// opacity at that point.
fn band(tris: &mut Tris, points: &[Vec2], ink: [f32; 3], shape: impl Fn(usize) -> (f32, f32)) {
    let n = points.len();
    if n < 2 {
        return;
    }
    let mut last: Option<[u32; 4]> = None;
    for i in 0..n {
        let ahead = points[(i + 1).min(n - 1)] - points[i.saturating_sub(1)];
        let across = ahead.perp().normalize_or(Vec2::Y);
        let (half, alpha) = shape(i);
        let solid = [ink[0], ink[1], ink[2], alpha.clamp(0.0, 1.0)];
        let clear = [ink[0], ink[1], ink[2], 0.0];
        let (inner, outer) = ((half - RIM * 0.5).max(0.0), half + RIM * 0.5);
        let row = [(-outer, clear), (-inner, solid), (inner, solid), (outer, clear)]
            .map(|(by, color)| tris.vertex(points[i] + across * by, color));
        if let Some(back) = last {
            for k in 0..3 {
                tris.indices.extend_from_slice(&[back[k], back[k + 1], row[k], back[k + 1], row[k + 1], row[k]]);
            }
        }
        last = Some(row);
    }
}

/// A line of light: a diffuse envelope, a saturated edge and a hot core.
fn filament(tris: &mut Tris, points: &[Vec2], inks: &Inks, width: f32, rich: bool, alpha: impl Fn(usize) -> f32) {
    let layers = [(inks.halo, 4.8, 0.16), (inks.flame, 2.35, 0.38), (inks.bright, 0.95, 0.85), (inks.core, 0.34, 0.9)];
    // The soft outer layers of a long line need half its points.
    let coarse: Vec<Vec2> = if points.len() > 200 { points.iter().copied().step_by(2).collect() } else { Vec::new() };
    for (k, (ink, wide, opacity)) in layers.iter().enumerate().skip(usize::from(!rich)) {
        let (run, step) = if k < 2 && !coarse.is_empty() { (&coarse[..], 2) } else { (points, 1) };
        band(tris, run, *ink, |i| (wide * width * 0.5 * CM, opacity * alpha(i * step)));
    }
}

/// A four-pointed glint.
fn glint(tris: &mut Tris, at: Vec2, size: Vec2, ink: [f32; 3], alpha: f32) {
    let color = [ink[0], ink[1], ink[2], alpha.clamp(0.0, 1.0)];
    let [a, b, c, d] = [Vec2::new(0.0, size.y), Vec2::new(size.x, 0.0), Vec2::new(0.0, -size.y), Vec2::new(-size.x, 0.0)]
        .map(|off| tris.vertex(at + off, color));
    tris.indices.extend_from_slice(&[a, b, c, a, c, d]);
}

/// A quick attack with a longer decay, and a small second beat.
fn beat(t: f32) -> f32 {
    let p = t.rem_euclid(1.0);
    (-((p - 0.125) / 0.09).powi(2)).exp().max(0.32 * (-((p - 0.32) / 0.085).powi(2)).exp())
}

/// `count` numbers from `a` to `b`, both ends included.
fn steps(a: f32, b: f32, count: usize) -> impl Iterator<Item = f32> {
    (0..count).map(move |i| a + (b - a) * i as f32 / (count - 1) as f32)
}

/// The field behind the body, and in front of it.
pub(super) fn lay_out(look: &PowerFieldLook, motion: &Motion, alpha: f32, detail: &Detail) -> [Tris; 2] {
    let (mut rear, mut front) = (Tris::default(), Tris::default());
    let inks = Inks::of(look);
    let phase = motion.seconds / look.beat_seconds;
    let pulse = beat(phase).max(motion.drive);
    let glow = alpha * look.strength * (0.72 + 0.28 * pulse);
    let some = |count: u8| (f32::from(count) * detail.forks).round() as usize;

    attractor(&mut rear, look, motion, &inks, phase, glow, detail);
    if look.lobes {
        lobes(&mut rear, motion, &inks, glow, detail.rich);
    }
    if look.crown_rays > 0 {
        crown(&mut rear, look, motion, &inks, glow, detail.rich);
    }
    for side in [-1.0, 1.0] {
        for j in 0..some(look.wisps_per_side).max(1) {
            wisp(&mut rear, look, motion, &inks, phase, side, j as f32, alpha, detail.rich);
        }
    }
    for ring in &look.rings {
        let sway = ring.tilt * (1.0 + 0.35 * (motion.seconds * 0.9 + ring.height * 9.0).sin());
        for (over, tris) in [(true, &mut front), (false, &mut rear)] {
            let angles: Vec<f32> = steps(0.0, PI, 40).map(|a| if over { a } else { a + PI }).collect();
            let points: Vec<Vec2> = angles.iter().map(|a| {
                let shake = 1.0 + 0.03 * look.turbulence * (5.0 * a - TAU * phase * 0.5).sin();
                Vec2::new(ring.radius * shake * a.cos(), ring.height - ring.radius * sway * a.cos() - 0.05 * a.sin())
            }).collect();
            // The light runs round the ring, with a tail behind it.
            let head = motion.seconds * ring.turns_per_second;
            filament(tris, &points, &inks, ring.width, detail.rich, |i| {
                let behind = ((head - angles[i] / TAU) * ring.turns_per_second.signum()).rem_euclid(1.0);
                glow * (0.30 + 0.70 * (1.0 - behind).powi(2))
            });
        }
    }
    wave(&mut rear, &mut front, look, &inks, phase, alpha, detail.rich);
    sparks(&mut rear, &mut front, look, &inks, phase, some(look.sparks), alpha);
    // A field trails behind a body that moves, most at its top, and swells
    // toward a strike.
    for tris in [&mut rear, &mut front] {
        for at in &mut tris.positions {
            let high = at.y.clamp(0.0, 1.4);
            *at += motion.lean * high.powf(1.5);
            let out = (*at - Vec2::new(0.0, 0.62)).dot(motion.toward).max(0.0);
            *at += motion.toward * motion.drive * (0.03 + 0.55 * out);
        }
    }
    [rear, front]
}

fn attractor(tris: &mut Tris, look: &PowerFieldLook, motion: &Motion, inks: &Inks, phase: f32, glow: f32, detail: &Detail) {
    let trace = lorenz();
    let (half, height) = (Vec2::from(look.attractor.half), look.attractor.height);
    // It turns a little about its upright axis: the trace is a real solid.
    let (sin, cos) = (0.5 * (motion.seconds * 0.55).sin()).sin_cos();
    let place = |q: Vec3| Vec2::new((q.x * cos + q.z * sin) * half.x, height + q.y * half.y);
    let points: Vec<Vec2> = trace.points.iter().map(|q| place(*q)).collect();
    filament(tris, &points, inks, 0.9, detail.rich, |i| {
        glow * (0.62 + 0.38 * (TAU * (trace.along[i] * 3.0 - phase * 0.5)).sin())
    });
    let packets = usize::from(look.attractor.packets);
    for j in 0..packets {
        let spread = j as f32 / packets as f32 + 0.04 * (j as f32 * 3.1).sin();
        let head = (phase * (0.42 + 0.25 * motion.drive.round()) + spread).rem_euclid(1.0);
        let tail = head - 0.05;
        let from = trace.along.partition_point(|at| *at < tail);
        let to = trace.along.partition_point(|at| *at <= head);
        // The trace does not close: a packet fades in and out at its ends.
        let strength = (head / 0.055).min((1.0 - head) / 0.025).clamp(0.0, 1.0);
        if to < from + 3 || strength <= 0.0 {
            continue;
        }
        let run = &points[from..to];
        let grow = |i: usize| 0.15 + 1.05 * (i as f32 / (run.len() - 1) as f32).powf(1.8);
        band(tris, run, inks.flame, |i| (grow(i) * 2.2 * CM, 0.30 * strength * glow));
        band(tris, run, inks.bright, |i| (grow(i) * CM, 0.85 * strength * glow));
        band(tris, run, inks.core, |i| (grow(i) * 0.4 * CM, 0.95 * strength * glow));
    }
}

/// Two loops on each side, from the waist to over the shoulder.
fn lobes(tris: &mut Tris, motion: &Motion, inks: &Inks, glow: f32, rich: bool) {
    for side in [-1.0_f32, 1.0] {
        for j in [0.0_f32, 1.0] {
            let breath = 1.0 + 0.05 * (motion.seconds * 1.7 + side + 2.0 * j).sin();
            let angles: Vec<f32> = steps(0.0, TAU, 72).collect();
            let points: Vec<Vec2> = angles.iter().map(|t| Vec2::new(
                side * (0.14 + 0.145 * t.cos()) * (1.0 - 0.07 * j) * breath,
                0.709 - 0.033 * j - (0.18 * t.sin() - 0.22 * t.cos()) * breath,
            )).collect();
            filament(tris, &points, inks, if j == 0.0 { 1.3 } else { 0.75 }, rich, |i| {
                let run = (angles[i] / TAU - motion.seconds * (0.30 + 0.12 * j)).rem_euclid(1.0);
                glow * (if j == 0.0 { 0.95 } else { 0.6 }) * (0.55 + 0.45 * run * run)
            });
        }
    }
}

/// A broken ring high behind the head, with long rays that breathe.
fn crown(tris: &mut Tris, look: &PowerFieldLook, motion: &Motion, inks: &Inks, glow: f32, rich: bool) {
    let middle = Vec2::new(0.0, 0.90);
    let on = |t: f32, r: f32| middle + Vec2::new(r * t.cos(), r * 0.81 * t.sin());
    for (a, b, r) in [(0.20, 2.92, 0.25), (-2.87, -0.16, 0.245)] {
        let points: Vec<Vec2> = steps(a, b, 48).map(|t| on(t, r)).collect();
        filament(tris, &points, inks, 0.9, rich, |_| 0.8 * glow);
    }
    let rays = usize::from(look.crown_rays);
    for j in 0..rays {
        let t = 0.26 + (PI - 0.52) * j as f32 / (rays - 1).max(1) as f32;
        let long = if j % 2 == 0 { 0.075 } else { 0.036 };
        let reach = long * (0.8 + 0.35 * (motion.seconds * 2.3 + j as f32 * 2.1).sin());
        let points: Vec<Vec2> = steps(0.0, 1.0, 5).map(|u| on(t, 0.258 + reach * u)).collect();
        for (ink, wide) in [(inks.flame, 1.1), (inks.core, 0.5)] {
            band(tris, &points, ink, |i| (wide * CM * (1.0 - i as f32 / 4.0), glow));
        }
    }
}

/// One flame that rises outside the silhouette and thins at both ends.
#[allow(clippy::too_many_arguments)]
fn wisp(tris: &mut Tris, look: &PowerFieldLook, motion: &Motion, inks: &Inks, phase: f32, side: f32, j: f32, alpha: f32, rich: bool) {
    let age = (phase * (0.62 + 0.07 * j) + 0.237 * j + if side < 0.0 { 0.123 } else { 0.0 }).rem_euclid(1.0);
    let fade = (PI * age).sin().powf(0.65) * alpha;
    let (root, length) = (0.045 + 0.69 * age, 0.27 + 0.10 * (2.17 * j + 1.0).sin().powi(2) + 0.08 * motion.drive);
    let shares: Vec<f32> = steps(0.0, 1.0, 28).collect();
    let points: Vec<Vec2> = shares.iter().map(|u| {
        let wave = (TAU * (u * (1.10 + 0.25 * j) - phase * (0.7 + 0.12 * j)) + side * 1.5 + j * 1.9).sin();
        let bend = (TAU * (u * 0.62 - phase * 0.5) + j * 2.4).sin();
        let out = 0.135 + (look.reach - 0.165) * (j % 4.0) / 3.0 + 0.032 * age + 0.018 * u;
        Vec2::new(side * out + (0.022 * bend + 0.026 * look.turbulence * wave) * (PI * u).sin(), root + length * u)
    }).collect();
    // Broad low down and drawn out to a tip, as a flame is.
    let wide = 0.0155 + 0.006 * (j % 2.0);
    let half = |i: usize| wide * (PI * shares[i].powf(0.6)).sin().max(0.0).powf(1.1);
    if rich {
        band(tris, &points, inks.halo, |i| (half(i) * 1.7, 0.26 * fade));
    }
    let layers = [
        (inks.flame, 1.0, 0.70), (inks.shadow, 0.68, look.wisp_shadow), (inks.flame, 0.40, 0.85),
        (inks.bright, 0.19, 0.90), (inks.core, 0.07, 0.90),
    ];
    for (ink, share, opacity) in layers {
        band(tris, &points, ink, |i| (half(i) * share, opacity * fade));
    }
}

/// A belt that swells and rises with each beat, split by its depth.
fn wave(rear: &mut Tris, front: &mut Tris, look: &PowerFieldLook, inks: &Inks, phase: f32, alpha: f32, rich: bool) {
    let age = (phase * 0.8 - 0.125).rem_euclid(1.0);
    let strength = (PI * age).sin().powf(0.7) * alpha;
    let radius = 0.13 + (look.reach - 0.13) * age;
    let height = 0.12 + 0.49 * age;
    let tilt = 0.23 * (TAU * phase * 0.31).cos();
    for (from, tris) in [(0.0, front), (PI, rear)] {
        let points: Vec<Vec2> = steps(from, from + PI, 40).map(|t| {
            let r = radius * (1.0 + 0.062 * look.turbulence * (5.0 * t - TAU * phase).sin());
            Vec2::new(r * t.cos(), height - radius * (0.19 * t.sin() + tilt * t.cos()))
        }).collect();
        filament(tris, &points, inks, 1.35, rich, |_| 0.8 * strength);
    }
}

fn sparks(rear: &mut Tris, front: &mut Tris, look: &PowerFieldLook, inks: &Inks, phase: f32, count: usize, alpha: f32) {
    for j in 0..count {
        let n = j as f32;
        let age = (phase * (0.55 + 0.1 * (n * 1.7).sin()) + n * GOLDEN).rem_euclid(1.0);
        let fade = (PI * age).sin().powf(1.3) * alpha;
        let side = if j % 2 == 1 { -1.0 } else { 1.0 };
        let at = Vec2::new(
            side * (0.15 + 0.13 * (0.5 + 0.5 * (n * 2.63).sin())) + 0.018 * (TAU * age + n).sin(),
            0.055 + 0.80 * age,
        );
        let r = CM * if j % 4 == 0 { 0.93 } else { 0.38 };
        // Never in front of the face.
        let tris = if j % 5 == 0 && at.y < 0.63 { &mut *front } else { &mut *rear };
        if look.wisp_shadow > 0.25 && j % 4 == 0 {
            glint(tris, at, Vec2::new(1.9, 2.7) * r, inks.flame, 0.9 * fade);
            glint(tris, at, Vec2::new(1.0, 1.4) * r, inks.shadow, fade);
        } else {
            glint(tris, at, Vec2::new(1.1, 3.0) * r, inks.bright, 0.95 * fade);
            glint(tris, at, Vec2::new(2.2, 0.6) * r, inks.core, 0.85 * fade);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Any power field the rules ship stays near its body, in both layers.
    #[test]
    fn the_shipped_fields_stay_near_their_bodies() {
        let tuning = crate::tuning::shipped();
        assert!(!tuning.power_fields.is_empty());
        for (name, look) in &tuning.power_fields {
            let detail = Detail { rich: true, forks: 1.0 };
            for k in 0..60 {
                let motion = Motion { seconds: k as f32 * 0.37, drive: (k % 2) as f32, toward: Vec2::X, ..default() };
                for tris in lay_out(look, &motion, 1.0, &detail) {
                    assert!(!tris.is_empty() && tris.positions.len() < 24_000, "{name}: {}", tris.positions.len());
                    let far = tris.positions.iter().map(|at| (*at - Vec2::Y * 0.5).length()).fold(0.0, f32::max);
                    assert!(far < 1.0, "{name} reaches {far}");
                }
            }
        }
    }
}
