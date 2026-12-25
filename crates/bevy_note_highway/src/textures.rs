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
    add_smaller_copies(&mut image);
    let address = if repeats { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        // The track is seen at a low angle.
        anisotropy_clamp: 8,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Add each half-size copy, so that the far end of the track does not shimmer.
fn add_smaller_copies(image: &mut Image) {
    let (mut width, mut height) = (image.width() as usize, image.height() as usize);
    let Some(data) = image.data.as_mut() else { return };
    let mut last = data.clone();
    let mut levels = 1;
    while width > 1 || height > 1 {
        let (wide, high) = ((width / 2).max(1), (height / 2).max(1));
        let mut next = Vec::with_capacity(wide * high * 4);
        for y in 0..high {
            for x in 0..wide {
                let (right, below) = ((x * 2 + 1).min(width - 1), (y * 2 + 1).min(height - 1));
                for channel in 0..4 {
                    let at = |x: usize, y: usize| u32::from(last[(y * width + x) * 4 + channel]);
                    let sum = at(x * 2, y * 2) + at(right, y * 2) + at(x * 2, below) + at(right, below);
                    next.push((sum / 4) as u8);
                }
            }
        }
        data.extend_from_slice(&next);
        (width, height, last) = (wide, high, next);
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Noise that repeats at both edges: `cells` blobs across and along.
fn cloud(u: f32, v: f32, cells: u32, seed: u32) -> f32 {
    streaks(u, v, [cells, cells], seed)
}

/// The same noise with its own number of cells across and along.
fn streaks(u: f32, v: f32, cells: [u32; 2], seed: u32) -> f32 {
    let at = |x: u32, y: u32| {
        let mut h = (x % cells[0]).wrapping_mul(374_761_393) ^ (y % cells[1]).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65_535.0
    };
    let (x, y) = (u * cells[0] as f32, v * cells[1] as f32);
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

/// Dark glass over a lattice of triangles, with a few of them lit.
pub(crate) fn lattice() -> Image {
    image(512, 1024, true, |u, v| {
        // Triangles whose rows and columns fit the picture's edges.
        let (x, y) = (u * 5.0, v * 12.0);
        let lines = [y, x + y * 0.5, x - y * 0.5].map(|along| {
            let off = (along - along.round()).abs();
            1.0 - smooth(0.010, 0.030, off)
        });
        let line = lines[0].max(lines[1]).max(lines[2]);
        let cell = |along: f32| along.floor().rem_euclid(60.0);
        let pick = (cell(y) * 0.618 + cell(x + y * 0.5).rem_euclid(5.0) * 0.377 + cell(x - y * 0.5).rem_euclid(5.0) * 0.731).fract();
        let depth = cloud(u, v, 6, 3);
        let base = 0.045 + 0.03 * depth + 0.045 * smooth(0.72, 1.0, pick);
        let edge = 1.0 - 0.4 * smooth(0.34, 0.5, (u - 0.5).abs());
        let shade = base * edge;
        [shade * 0.75 + line * 0.055, shade * 0.95 + line * 0.075, shade * 1.75 + line * 0.15]
    })
}

/// A blade of light: bright at its foot and along its middle.
pub(crate) fn blade() -> Image {
    image(64, 192, false, |u, v| {
        let up = 1.0 - v;
        let across = (1.0 - (u - 0.5).abs() * 2.0 / (1.0 - 0.75 * up)).max(0.0);
        [across.powi(2) * (1.0 - up).powf(1.3) * 1.3 * smooth(0.0, 0.03, up); 3]
    })
}

/// Streaks of light that run along the track: the quasar power's current. They
/// are strong at the edges and weak in the middle, where the notes are.
pub(crate) fn current() -> Image {
    image(256, 512, true, |u, v| {
        let edge = ((u - 0.5).abs() * 2.0).powf(1.6);
        let fine = streaks(u, v, [56, 5], 7);
        let broad = streaks(u, v, [14, 3], 8);
        let streak = smooth(0.55, 1.0, fine * 0.65 + broad * 0.45);
        [streak * (0.30 + 0.70 * edge) + 0.10 * broad * edge; 3]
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
