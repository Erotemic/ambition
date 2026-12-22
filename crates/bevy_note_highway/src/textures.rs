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

/// Dark boards with a chevron that points at the player.
pub(crate) fn board() -> Image {
    image(256, 512, true, |u, v| {
        let grain = ((u * 91.0).sin() * 43.7 + (v * 3.0).sin() * 1.3).sin() * 0.012;
        let shade = 0.075 + grain;
        let fold = v - 0.5 + 0.32 * (u - 0.5).abs();
        let chevron = (1.0 - (fold.abs() * 26.0 - 1.0).max(0.0)).max(0.0) * 0.05;
        [shade + chevron, shade + chevron * 0.7, shade * 1.5 + chevron * 1.6]
    })
}

/// A tongue of fire: white, then yellow, then red to black at its edge.
pub(crate) fn flame() -> Image {
    image(64, 128, false, |u, v| {
        let up = 1.0 - v;
        let sway = (up * 9.0).sin() * 0.05 * up;
        let width = 0.42 * (up * 5.0).min(1.0).sqrt() * (1.0 - up).powf(0.8);
        let across = ((u - 0.5 - sway).abs() / width.max(0.001)).min(1.0);
        let heat = (1.0 - across * across) * (1.0 - up * 0.55);
        [heat * 1.7, heat * heat * 1.5, heat.powi(4) * 1.1]
    })
}

/// A soft round light.
pub(crate) fn glow() -> Image {
    image(64, 64, false, |u, v| {
        let r = Vec2::new(u - 0.5, v - 0.5).length() * 2.0;
        [(1.0 - r).max(0.0).powi(2); 3]
    })
}
