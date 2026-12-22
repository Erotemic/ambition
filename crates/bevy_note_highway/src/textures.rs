//! Plain pictures for a host that supplies none.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

fn image(width: u32, height: u32, repeats: bool, texel: impl Fn(f32, f32) -> [f32; 3]) -> Image {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let [r, g, b] = texel((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
            data.extend([r, g, b, 1.0].map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8));
        }
    }
    let mut image = Image::new(
        Extent3d { width, height, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let address = if repeats { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Noise that repeats at both edges: `cells` blobs across and along.
fn cloud(u: f32, v: f32, cells: u32, seed: u32) -> f32 {
    let at = |x: u32, y: u32| {
        let mut h = (x % cells).wrapping_mul(374_761_393) ^ (y % cells).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65_535.0
    };
    let (x, y) = (u * cells as f32, v * cells as f32);
    let (i, j) = (x as u32, y as u32);
    let (s, t) = (smooth(0.0, 1.0, x.fract()), smooth(0.0, 1.0, y.fract()));
    let row = |j| at(i, j) * (1.0 - s) + at(i + 1, j) * s;
    row(j) * (1.0 - t) + row(j + 1) * t
}

/// Lacquered dark wood with a pale inlay: pairs of chevrons that point
/// up the track, and a diamond between them.
pub(crate) fn board() -> Image {
    image(512, 1024, true, |u, v| {
        let grain = cloud(u, v * 0.125, 64, 1) * 0.5 + cloud(u, v * 0.25, 32, 2) * 0.5;
        let depth = cloud(u, v, 6, 3);
        let base = 0.05 + 0.035 * grain + 0.03 * depth;
        let from_middle = (u - 0.5).abs();
        let chevron = |place: f32, thick: f32| {
            let off = (v - place + 0.42 * from_middle).abs();
            1.0 - smooth(thick, thick + 0.004, off)
        };
        let diamond = 1.0 - smooth(0.055, 0.060, from_middle * 0.9 + (v - 0.5).abs());
        let hole = 1.0 - smooth(0.034, 0.039, from_middle * 0.9 + (v - 0.5).abs());
        let inlay = (chevron(0.22, 0.013).max(chevron(0.26, 0.004)).max(chevron(0.86, 0.013)).max(chevron(0.90, 0.004))).max(diamond - hole);
        let edge = 1.0 - 0.45 * smooth(0.36, 0.5, from_middle);
        let shade = base * edge;
        [shade * 0.95 + inlay * 0.17, shade * 0.80 + inlay * 0.09, shade * 1.35 + inlay * 0.24]
    })
}

/// Bright threads that run along the track: the star power's current.
pub(crate) fn current() -> Image {
    image(256, 512, true, |u, v| {
        let mut light: f32 = 0.0;
        for thread in 0..5u32 {
            let home = (thread as f32 + 0.5) / 5.0;
            let turns = (1 + thread % 3) as f32;
            let sway = (v * std::f32::consts::TAU * turns + thread as f32 * 1.9).sin() * 0.055 + (cloud(home, v, 24, 7 + thread) - 0.5) * 0.09;
            let off = (u - home - sway).abs();
            let live = 0.35 + 0.65 * cloud(home, v, 8, 20 + thread);
            light += live * (0.0016 / (off * off + 0.0016)).powf(1.4) + live * 0.22 * (1.0 - off * 9.0).max(0.0);
        }
        [light; 3]
    })
}

/// A tongue of fire. `form` picks one of several shapes.
fn heat(u: f32, v: f32, form: u32) -> f32 {
    let up = 1.0 - v;
    let lean = cloud(0.3, (up * 0.5 + form as f32 * 0.21).fract(), 6, 40 + form) - 0.5;
    let sway = lean * 0.34 * up;
    let ragged = 0.75 + 0.5 * cloud((u * 0.5 + 0.1).fract(), (up * 0.6).fract(), 9, 60 + form);
    let width = 0.40 * smooth(0.0, 0.16, up) * (1.0 - up).max(0.0).powf(0.75) * ragged;
    let across = ((u - 0.5 - sway).abs() / width.max(0.001)).min(1.0);
    (1.0 - across * across) * (1.0 - up * 0.5)
}

/// White at its heart, then yellow, then red to black at its edge.
pub(crate) fn flame(form: u32) -> Image {
    image(96, 192, false, |u, v| {
        let heat = heat(u, v, form);
        [heat * 1.8, heat * heat * 1.55, heat.powi(4) * 1.2]
    })
}

/// The same fire with no colour, for a host's own colour.
pub(crate) fn pale_flame(form: u32) -> Image {
    image(96, 192, false, |u, v| [heat(u, v, form).powf(1.5) * 1.3; 3])
}

/// A thin circle of light.
pub(crate) fn ring() -> Image {
    image(128, 128, false, |u, v| {
        let r = Vec2::new(u - 0.5, v - 0.5).length() * 2.0;
        let line = (1.0 - ((r - 0.82).abs() * 9.0)).max(0.0);
        [line * line + 0.12 * smooth(0.3, 0.8, r) * (1.0 - smooth(0.8, 0.95, r)); 3]
    })
}

/// A wall of light with a sharp front: its far edge is at V = 0.
pub(crate) fn wave() -> Image {
    image(4, 128, false, |_, v| [smooth(0.0, 0.05, v) * (1.0 - v).powi(2); 3])
}

/// A soft round light.
pub(crate) fn glow() -> Image {
    image(64, 64, false, |u, v| {
        let r = Vec2::new(u - 0.5, v - 0.5).length() * 2.0;
        [(1.0 - r).max(0.0).powi(2); 3]
    })
}
