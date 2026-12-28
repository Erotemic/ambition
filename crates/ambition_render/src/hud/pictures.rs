//! The pictures of the engine's HUD, drawn as text so that a game has them
//! with no file (`pictures/*.txt`): shapes in a square of 64, from the back to
//! the front, each in the last `color`. `circle x y r`, `ellipse x y rx ry`,
//! `poly x y x y ..`.

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use ambition_platformer2d_shared_tangle::gameplay_presentation::hex_color;

const PICTURES: [(&str, &str); 2] =
    [("engine.heart", include_str!("pictures/heart.txt")), ("engine.coin", include_str!("pictures/coin.txt"))];

/// The handles of the engine's pictures, by name.
#[derive(Resource, Default)]
pub struct EngineHudPictures(Vec<(&'static str, Handle<Image>)>);

impl EngineHudPictures {
    pub fn get(&self, name: &str) -> Option<Handle<Image>> {
        self.0.iter().find(|(known, _)| *known == name).map(|(_, image)| image.clone())
    }
}

pub(super) fn make_engine_pictures(images: Option<ResMut<Assets<Image>>>, mut made: ResMut<EngineHudPictures>) {
    let Some(mut images) = images else { return };
    made.0 = PICTURES.iter().map(|(name, text)| (*name, images.add(picture(text).expect("the engine's pictures are drawn")))).collect();
}

/// The side of a picture in its own measure, and in dots.
const SIDE: f32 = 64.0;
const DOTS: u32 = 96;
/// Looks in each direction for one dot, so that an edge is smooth.
const LOOKS: u32 = 4;

enum Shape {
    Ellipse { at: Vec2, radii: Vec2 },
    Polygon(Vec<Vec2>),
}

impl Shape {
    fn holds(&self, point: Vec2) -> bool {
        match self {
            Self::Ellipse { at, radii } => ((point - *at) / *radii).length_squared() <= 1.0,
            // A point is inside when a line from it crosses the edges an odd
            // number of times.
            Self::Polygon(corners) => (0..corners.len()).filter(|index| {
                let (a, b) = (corners[*index], corners[(index + 1) % corners.len()]);
                (a.y > point.y) != (b.y > point.y) && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x)
            }).count() % 2 == 1,
        }
    }
}

/// The shapes of a picture, from the back to the front.
fn shapes(text: &str) -> Option<Vec<(Shape, [f32; 4])>> {
    let mut color = None;
    let mut found = Vec::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        let (word, rest) = line.split_once(' ')?;
        if word == "color" {
            color = Some(hex_color(rest)?);
            continue;
        }
        let numbers: Vec<f32> = rest.split(' ').map(|number| number.parse().ok()).collect::<Option<_>>()?;
        let shape = match (word, numbers.as_slice()) {
            ("circle", [x, y, r]) => Shape::Ellipse { at: Vec2::new(*x, *y), radii: Vec2::splat(*r) },
            ("ellipse", [x, y, a, b]) => Shape::Ellipse { at: Vec2::new(*x, *y), radii: Vec2::new(*a, *b) },
            ("poly", corners) if corners.len() >= 6 && corners.len() % 2 == 0 => {
                Shape::Polygon(corners.chunks(2).map(|at| Vec2::new(at[0], at[1])).collect())
            }
            _ => return None,
        };
        found.push((shape, color?));
    }
    Some(found)
}

fn picture(text: &str) -> Option<Image> {
    let shapes = shapes(text)?;
    let mut data = Vec::with_capacity((DOTS * DOTS * 4) as usize);
    for dot in 0..DOTS * DOTS {
        let mut sum = Vec4::ZERO;
        for look in 0..LOOKS * LOOKS {
            let dot = Vec2::new((dot % DOTS) as f32, (dot / DOTS) as f32);
            let part = (Vec2::new((look % LOOKS) as f32, (look / LOOKS) as f32) + 0.5) / LOOKS as f32;
            let point = (dot + part) * SIDE / DOTS as f32;
            if let Some((_, [r, g, b, _])) = shapes.iter().rev().find(|(shape, _)| shape.holds(point)) {
                sum += Vec4::new(*r, *g, *b, 1.0);
            }
        }
        // The colour of the part that is drawn, and how much of the dot it is.
        let color = if sum.w > 0.0 { sum.truncate() / sum.w } else { Vec3::ZERO };
        let alpha = sum.w / (LOOKS * LOOKS) as f32;
        data.extend([color.x, color.y, color.z, alpha].map(|part| (part * 255.0).round() as u8));
    }
    let size = Extent3d { width: DOTS, height: DOTS, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::linear();
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::gameplay_presentation::ENGINE_PICTURES;

    #[test]
    fn each_engine_picture_is_drawn() {
        assert_eq!(PICTURES.map(|(name, _)| name), ENGINE_PICTURES);
        for (name, text) in PICTURES {
            let image = picture(text).unwrap_or_else(|| panic!("{name} has a line that is no shape"));
            let alpha = |x: u32, y: u32| image.data.as_ref().unwrap()[((y * DOTS + x) * 4 + 3) as usize];
            assert_eq!((alpha(0, 0), alpha(DOTS / 2, DOTS / 2)), (0, 255), "{name}");
        }
    }
}
