//! Cloud behind the actors of one view: a game hides the country in it while
//! a body goes from one scale of the world to another.
//!
//! One flat sheet covers the world, and two sheets of loose cloud go by over
//! it, one more slowly than the other. The actors, the effects outside and the
//! UI are over all three, and the light of the hour falls on them.

use bevy::platform::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::SpriteImageMode;

use ambition_sim_view::PresentedForView;

use super::camera::coverage::GameplayOutputs;
use super::sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};
use super::label_layout::{WorldLabel, WorldLabelFamily};
use super::parallax::ParallaxLayerVisual;
use super::spatial_scenery::SpatialSceneryCard;
use super::view_isolation::lighting_layers;

/// Over all of the room, its front pieces too (`moving_platforms::FRONT_LAYER_Z`),
/// and under the actors (`WORLD_Z_DUMMY + 5`).
const HAZE_Z: f32 = super::moving_platforms::FRONT_LAYER_Z + 0.1;
/// Over the other actors, and under the players' own bodies.
const HAZE_OVER_ACTORS_Z: f32 = ambition_platformer2d_core::config::WORLD_Z_PLAYER - 1.0;
/// How far a puff is from the colour of the cloud to white.
const PUFF: f32 = 0.45;
/// The side of the tile of cloud (px of the picture).
const TILE: u32 = 256;
/// The sheets of loose cloud: the side of a tile in the world (px), and how
/// much of [`ViewHaze::drift`] it goes.
const SHEETS: [(f32, f32); 2] = [(1500.0, 0.5), (900.0, 1.0)];
/// How much more than the view a sheet covers, so that a turned view has no
/// bare corner.
const PAST_THE_VIEW: f32 = 1.5;

/// The cloud asked of this view for now.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewHaze {
    pub colour: LinearRgba,
    /// From none (0) to nothing of the world to see (1).
    pub amount: f32,
    /// Whether the actors that no player drives are in the cloud. What a
    /// player rides is one of them.
    pub over_actors: bool,
    /// How far the cloud has gone by (world px, +y down).
    pub drift: Vec2,
}

/// One sheet of a view's cloud: the flat one, or one of [`SHEETS`].
#[derive(Component, Clone, Copy, Debug)]
pub struct HazeSheet(Option<usize>);

/// A tile of loose cloud: white, and clear between the puffs.
fn cloud_tile() -> Image {
    let lattice = |x: u32, y: u32, salt: u32| {
        let mut n = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0xC2B2_AE3D);
        n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
        n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
        (n ^ (n >> 15)) as f32 / u32::MAX as f32
    };
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let noise = |x: u32, y: u32, cells: u32| {
        let at = |v: u32| (v as f32 + 0.5) / TILE as f32 * cells as f32;
        let (u, v) = (at(x), at(y));
        let (left, top) = (u.floor() as u32, v.floor() as u32);
        let corner = |dx: u32, dy: u32| lattice((left + dx) % cells, (top + dy) % cells, cells);
        let (s, t) = (ease(u.fract()), ease(v.fract()));
        let row = |dy| corner(0, dy) + (corner(1, dy) - corner(0, dy)) * s;
        row(0) + (row(1) - row(0)) * t
    };
    let mut data = Vec::with_capacity((TILE * TILE * 4) as usize);
    for y in 0..TILE {
        for x in 0..TILE {
            let thick = 0.5 * noise(x, y, 4) + 0.3 * noise(x, y, 8) + 0.2 * noise(x, y, 16);
            let alpha = 0.35 * ease(((thick - 0.45) / 0.35).clamp(0.0, 1.0));
            data.extend([255, 255, 255, (alpha * 255.0).round() as u8]);
        }
    }
    Image::new(
        Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// What a view draws over its actors goes behind its cloud: the near scenery
/// and the names. Their owners put them back when the cloud is gone.
#[allow(clippy::type_complexity)]
pub fn sink_behind_the_haze(
    hazes: Query<(Entity, Option<&ViewHaze>), With<ambition_sim_view::LocalView>>,
    mut over: Query<
        (&mut Transform, Option<&PresentedForView>, Option<&WorldLabel>),
        Or<(With<ParallaxLayerVisual>, With<SpatialSceneryCard>, With<WorldLabel>)>,
    >,
) {
    let hazed = |view: Entity| hazes.get(view).is_ok_and(|(_, haze)| haze.is_some_and(|haze| haze.amount > 0.0));
    if !hazes.iter().any(|(view, _)| hazed(view)) {
        return;
    }
    // A thing with no view of its own is the only view's.
    let only = hazes.single().ok().map(|(view, _)| view);
    for (mut transform, view, label) in &mut over {
        let spoken = label.is_some_and(|label| label.family == WorldLabelFamily::Speech);
        if !spoken && transform.translation.z > HAZE_Z && view.map(|view| view.0).or(only).is_some_and(hazed) {
            transform.translation.z = HAZE_Z - 0.05;
        }
    }
}

/// Keep the sheets of each view that has a [`ViewHaze`].
pub fn hang_the_haze(
    mut commands: Commands,
    hazes: Query<&ViewHaze>,
    outputs: GameplayOutputs,
    images: Option<ResMut<Assets<Image>>>,
    mut sheets: Query<(&HazeSheet, &mut Transform, &mut Visibility, WorldSpriteRaster), Without<Camera2d>>,
    mut hung: Local<HashMap<Entity, Vec<Entity>>>,
    mut tile: Local<Option<Handle<Image>>>,
) {
    let views = outputs.view_bounds();
    let shown = |view: &Entity| hazes.get(*view).ok().filter(|haze| haze.amount > 0.0).zip(views.get(view));
    hung.retain(|view, parts| {
        let keep = views.contains_key(view) && hazes.contains(*view) && parts.iter().all(|part| sheets.contains(*part));
        if !keep {
            parts.iter().for_each(|part| commands.entity(*part).try_despawn());
        }
        keep
    });
    for (view, parts) in hung.iter() {
        let Some((haze, (frame, bounds))) = shown(view) else {
            for part in parts {
                if let Ok((_, _, mut visibility, _)) = sheets.get_mut(*part) {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
            continue;
        };
        let cover = Vec2::splat(bounds.size().max_element() * PAST_THE_VIEW);
        for part in parts {
            let Ok((sheet, mut transform, mut visibility, mut raster)) = sheets.get_mut(*part) else { continue };
            let (offset, size, colour) = match sheet.0 {
                None => (Vec2::ZERO, cover, haze.colour.with_alpha(haze.amount)),
                Some(nth) => {
                    let (side, share) = SHEETS[nth];
                    // One tile over is the same picture. The plane's up is -y.
                    let gone = (haze.drift * share * Vec2::new(1.0, -1.0)).rem_euclid(Vec2::splat(side));
                    // Whole tiles on each side of the middle, so that the
                    // cloud stays in its place when the view grows.
                    let half = (cover * 0.5 / side).ceil() + 1.0;
                    (gone, half * side * 2.0, haze.colour.mix(&LinearRgba::WHITE, PUFF).with_alpha(haze.amount))
                }
            };
            let z = if haze.over_actors { HAZE_OVER_ACTORS_Z } else { HAZE_Z } + sheet.0.map_or(0.0, |nth| 0.1 * (nth + 1) as f32);
            transform.set_if_neq(Transform::from_translation((frame.plane_center + offset).extend(z)));
            visibility.set_if_neq(Visibility::Inherited);
            raster.set_size_and_color(size, colour.into());
        }
    }
    let new: Vec<Entity> = views.keys().filter(|view| !hung.contains_key(*view) && shown(view).is_some()).copied().collect();
    let Some(mut images) = images.filter(|_| !new.is_empty()) else { return };
    let tile = tile.get_or_insert_with(|| images.add(cloud_tile())).clone();
    for view in new {
        let parts = std::iter::once(None).chain((0..SHEETS.len()).map(Some)).map(|nth| {
            let sprite = match nth {
                None => Sprite::from_color(Color::NONE, Vec2::ONE),
                Some(nth) => Sprite {
                    image: tile.clone(),
                    color: Color::NONE,
                    custom_size: Some(Vec2::ONE),
                    image_mode: SpriteImageMode::Tiled { tile_x: true, tile_y: true, stretch_value: SHEETS[nth].0 / TILE as f32 },
                    ..default()
                },
            };
            commands.spawn((
                HazeSheet(nth),
                super::WorldSprite,
                PresentedForView(view),
                lighting_layers(),
                PreparedSpriteFrame::centered(sprite).with_plane(),
                Transform::from_xyz(0.0, 0.0, HAZE_Z),
                Visibility::Hidden,
                Name::new("Cloud of a view"),
            )).id()
        }).collect();
        hung.insert(view, parts);
    }
}
