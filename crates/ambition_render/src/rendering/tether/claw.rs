//! Cable, ferrule and opposing jaws. Coordinates are in world pixels from the tip.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub(super) const WIDTH: u32 = 64;
pub(super) const HEIGHT: u32 = 384;
/// Distance from the tooth tips to the center of the closed jaws.
pub(super) const GRIP_DEPTH: f32 = 7.0;
const COLUMNS: u32 = 6;
type Ink = [u8; 4];
const EDGE: Ink = [9, 24, 43, 255];
const PLATE: Ink = [26, 132, 139, 255];
const JADE: Ink = [60, 232, 206, 255];
const LIGHT: Ink = [205, 255, 246, 255];
const GOLD: Ink = [255, 184, 53, 255];

fn pixel(column: u32, across: f32, back: f32) -> Ink {
    let x = across.abs();
    let caught = column >= 3;
    let spread = [7.5, 10.5, 3.5, 11.0, 8.5, 6.0][column as usize];
    let p = Vec2::new(x, back);
    let joint = Vec2::new(2.0, 14.0);
    let elbow = Vec2::new(spread, 8.0);
    let tip = Vec2::new((spread - 1.5) * if caught { 0.32 } else { 0.85 }, 1.0);
    let segment = |a: Vec2, b: Vec2| {
        let v = b - a;
        (p - a - v * ((p - a).dot(v) / v.length_squared()).clamp(0.0, 1.0)).length()
    };
    if back <= 20.0 {
        let hinge = p.distance(elbow);
        if hinge < 2.6 {
            return if hinge < 0.9 {
                LIGHT
            } else if hinge < 1.8 {
                PLATE
            } else {
                EDGE
            };
        }
        let inner = segment(joint, elbow);
        let outer = segment(elbow, tip);
        let tooth = 0.6 + 1.6 * ((back - 1.0) / 7.0).clamp(0.0, 1.0);
        if outer < tooth {
            return if caught {
                LIGHT
            } else if outer < tooth * 0.5 {
                [255, 233, 143, 255]
            } else {
                GOLD
            };
        }
        if inner < 2.0 {
            return if inner < 0.7 {
                LIGHT
            } else if x > spread * 0.65 {
                JADE
            } else {
                PLATE
            };
        }
        if inner < 3.0 || outer < tooth + 0.9 {
            return EDGE;
        }
        if (13.0..19.0).contains(&back) && x <= 4.5 {
            return if x > 3.6 || back > 18.0 {
                EDGE
            } else if (15.0..16.5).contains(&back) {
                GOLD
            } else {
                PLATE
            };
        }
        if caught && p.distance(Vec2::new(0.0, GRIP_DEPTH)) < 5.0 {
            return if column == 3 {
                [255, 237, 129, 220]
            } else {
                [38, 249, 234, 95]
            };
        }
    }
    if back >= 18.0 {
        let link = (back + across * 0.55).rem_euclid(8.0);
        if x < 0.6 {
            return if caught { GOLD } else { LIGHT };
        }
        if x < 1.9 {
            return if link < 2.0 || across < 0.0 {
                PLATE
            } else {
                JADE
            };
        }
        if x < 2.8 {
            return EDGE;
        }
        if x < 5.0 {
            return [24, 238, 219, 65];
        }
    }
    // The cast leaves a short streak on each side of the claw.
    if column == 0 && (x - 8.0).abs() < 0.7 && (10.0..34.0).contains(&back) {
        return [153, 255, 250, ((34.0 - back) * 8.0) as u8];
    }
    let distance = p.distance(Vec2::new(0.0, 8.0));
    [
        22,
        253,
        220,
        ((15.0 - distance) * if caught { 9.0 } else { 5.0 }) as u8,
    ]
}

pub(super) fn atlas() -> Image {
    let width = WIDTH * COLUMNS;
    let mut data = Vec::with_capacity((width * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..width {
            let across = ((x % WIDTH) as f32 + 0.5 - WIDTH as f32 * 0.5) * 0.5;
            let back = ((HEIGHT - y) as f32 - 0.5) * 0.5;
            data.extend(pixel(x / WIDTH, across, back));
        }
    }
    Image::new(
        Extent3d {
            width,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}
