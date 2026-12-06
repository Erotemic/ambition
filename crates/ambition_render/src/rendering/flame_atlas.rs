//! Three flame silhouettes. Each sprite has an edge, a middle, and a core.

use bevy::{
    asset::RenderAssetUsages,
    prelude::Image,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

pub(super) const FRAMES: u32 = 12;
pub(super) const SHAPES: u32 = 3;
const WIDTH: u32 = 64;
const HEIGHT: u32 = 96;
type Point = [f32; 2];

struct Tongue {
    root: f32,
    tip: Point,
    shoulder: Point,
    width: f32,
}

const TALL: &[Tongue] = &[
    Tongue {
        root: 0.48,
        tip: [0.50, 0.06],
        shoulder: [0.23, 0.46],
        width: 0.41,
    },
    Tongue {
        root: 0.71,
        tip: [0.82, 0.40],
        shoulder: [0.61, 0.63],
        width: 0.20,
    },
];
const FORK: &[Tongue] = &[
    Tongue {
        root: 0.40,
        tip: [0.25, 0.18],
        shoulder: [0.44, 0.46],
        width: 0.39,
    },
    Tongue {
        root: 0.68,
        tip: [0.77, 0.29],
        shoulder: [0.71, 0.54],
        width: 0.27,
    },
];
const CURL: &[Tongue] = &[
    Tongue {
        root: 0.50,
        tip: [0.67, 0.12],
        shoulder: [0.39, 0.48],
        width: 0.46,
    },
    Tongue {
        root: 0.28,
        tip: [0.11, 0.45],
        shoulder: [0.23, 0.67],
        width: 0.16,
    },
];

fn draw_tongue(path: &mut PathBuilder, tongue: &Tongue, layer: usize, phase: f32, index: usize) {
    let [tip_x, tip_y] = tongue.tip;
    let [shoulder_x, shoulder_y] = tongue.shoulder;
    let root = tongue.root;
    let narrow = [1.0, 0.76, 0.36][layer];
    let short = [1.0, 0.82, 0.57][layer];
    let width = tongue.width;
    let sway = (phase + index as f32 * 1.7).sin() * 0.12;
    let pulse = 1.0 + (phase * 2.0 + index as f32).cos() * 0.095;
    let point = |x: f32, y: f32| {
        let height = 1.0 - y;
        let x = root + (x - root) * narrow + sway * height * height;
        (
            x * WIDTH as f32,
            (0.98 - height * short * pulse * 0.91) * HEIGHT as f32,
        )
    };
    let (x, y) = point(root - width * 0.50, 1.0);
    path.move_to(x, y);
    let mut curve = |a: Point, b: Point, end: Point| {
        let (ax, ay) = point(a[0], a[1]);
        let (bx, by) = point(b[0], b[1]);
        let (x, y) = point(end[0], end[1]);
        path.cubic_to(ax, ay, bx, by, x, y);
    };
    curve(
        [root - width, 0.81],
        [shoulder_x, shoulder_y],
        [tip_x, tip_y],
    );
    curve(
        [tip_x - width * 0.06, tip_y + 0.23],
        [root + width * 0.21, 0.54],
        [root + width * 0.37, 0.70],
    );
    curve(
        [root + width * 0.71, 0.83],
        [root + width * 0.67, 0.94],
        [root + width * 0.49, 1.0],
    );
    path.close();
}

pub(super) fn image() -> Image {
    let atlas_width = WIDTH * FRAMES;
    let atlas_height = HEIGHT * SHAPES;
    let mut atlas = vec![0; (atlas_width * atlas_height * 4) as usize];
    let paint = Paint::default();
    for (row, tongues) in [TALL, FORK, CURL].into_iter().enumerate() {
        for frame in 0..FRAMES {
            let phase = frame as f32 * std::f32::consts::TAU / FRAMES as f32;
            for channel in 0..3 {
                let mut layer = Pixmap::new(WIDTH, HEIGHT).expect("nonempty flame sprite");
                for (index, tongue) in tongues.iter().enumerate() {
                    let mut path = PathBuilder::new();
                    draw_tongue(&mut path, tongue, channel, phase, index);
                    let path = path.finish().expect("closed flame tongue");
                    layer.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
                for (index, pixel) in layer.pixels().iter().enumerate() {
                    let index = index as u32;
                    let x = frame * WIDTH + index % WIDTH;
                    let y = row as u32 * HEIGHT + index / WIDTH;
                    let offset = ((x + y * atlas_width) * 4) as usize;
                    atlas[offset + channel] = pixel.alpha();
                    atlas[offset + 3] = u8::MAX;
                }
            }
        }
    }
    Image::new(
        Extent3d {
            width: atlas_width,
            height: atlas_height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        atlas,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}
