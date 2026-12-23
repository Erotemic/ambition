//! The picture of the sky trial ([`crate::sky_trial`]): the road's ground and
//! props, drawn on meshes that bend from flat to round as the body climbs,
//! and the day that thins to stars behind them.
//!
//! The same meshes draw the road and the planet, so no picture takes the
//! place of another on the way up. The simulation stays flat: this reads the
//! view's body and decides nothing.
//!
//! The far country keeps its parallax over the flat road. As the ground
//! bends it comes to stand on the rim, at its true size.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite::{Anchor, SpriteImageMode};

use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, InRoomInstance, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::rooms::LiveRoomSpecs;
use ambition_render::rendering::spatial_scenery::{SceneryPlanePiece, SpatialSceneryCard};
use ambition_render::rendering::{
    ParallaxPresentationSet, PreparedSpriteFrame, PropVisual, RoomVisual, ViewCameraSet, WorldSpriteRaster,
};
use ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot;

use crate::sky_trial::{height, nearest_turn, smoothstep, Bend, GROUND_Y, RADIUS, RING, WESTERN};

const STARS_FAR_ART: &str = "backgrounds/sky_parts/mockingbird_stars_far.png";
const STARS_NEAR_ART: &str = "backgrounds/sky_parts/mockingbird_stars_near.png";
const DAY_ART: &str = "backgrounds/parallax_layers/full/frontier_planet_sky_sky.png";
/// The world side of a star tile on a view of [`STAR_VIEW`] height.
const STAR_VIEW: f32 = 720.0;

/// Over the parallax (`-18.0..=-15.0`), under the room.
const DARK_Z: f32 = -14.4;
const DAY_Z: f32 = -0.4;
const AIR_Z: f32 = -14.15;
/// In front of the far country (`-14.0..=-10.5`), behind the props.
const GROUND_Z: f32 = -10.2;

/// The bands of the ground from the surface to the centre: depth and colour
/// (linear). The last is the centre of the planet.
const GROUND_BANDS: [(f32, [f32; 4]); 6] = [
    (0.0, [0.56, 0.30, 0.13, 1.0]),
    (26.0, [0.42, 0.20, 0.085, 1.0]),
    (128.0, [0.21, 0.085, 0.040, 1.0]),
    (420.0, [0.105, 0.040, 0.026, 1.0]),
    (900.0, [0.050, 0.018, 0.018, 1.0]),
    (RADIUS, [0.026, 0.010, 0.014, 1.0]),
];
/// The air over the ground, seen from space: height and colour (linear).
const AIR_BANDS: [(f32, [f32; 4]); 4] = [
    (0.0, [0.95, 0.52, 0.26, 0.75]),
    (90.0, [0.75, 0.42, 0.34, 0.42]),
    (300.0, [0.26, 0.28, 0.52, 0.16]),
    (760.0, [0.05, 0.08, 0.25, 0.0]),
];
/// How far the eye is from the road, about, when the view is on it: what
/// makes a far card small.
const FAR_EYE: f32 = 700.0;
/// How many pieces the ring's ground and air are cut into, and a prop.
const RING_PIECES: usize = 240;
const PROP_PIECES: usize = 24;

pub fn install(app: &mut App) {
    if app.world().get_resource::<Assets<Mesh>>().is_none() {
        return;
    }
    app.add_systems(
        Update,
        (hang_the_sky, take_the_props, bend_the_ground, pose_the_sky)
            .chain()
            .after(ViewCameraSet)
            .after(ParallaxPresentationSet)
            .run_if(resource_exists::<AssetServer>)
            .run_if(resource_exists::<Assets<ColorMaterial>>),
    );
}

/// A mesh of the flat room that is drawn bent. `rows` are heights above the
/// ground; the mesh has `columns.len() * rows.len()` corners, row by row.
#[derive(Component, Clone, Debug)]
struct Bent {
    columns: Vec<f32>,
    rows: Vec<f32>,
    drawn: Option<Bend>,
    /// The far card this is a piece of, which says where the view sees it.
    /// `columns` and `rows` are its true place.
    card: Option<Entity>,
    /// A thing of the ring comes round to the near side of the body. The
    /// ground and the air are the ring, and are cut anew at its far side.
    whole_ring: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum SkyPart {
    Day,
    Dark,
    StarsFar,
    StarsNear,
    Air,
}

/// A prop of the room whose picture a [`Bent`] mesh draws.
#[derive(Component)]
struct DrawnBent;

fn even(from: f32, to: f32, pieces: usize) -> Vec<f32> {
    (0..=pieces).map(|n| from + (to - from) * n as f32 / pieces as f32).collect()
}

fn sheet(columns: usize, rows: usize) -> Mesh {
    let mut indices = Vec::new();
    for row in 0..rows as u32 - 1 {
        for column in 0..columns as u32 - 1 {
            let (a, b) = (row * columns as u32 + column, (row + 1) * columns as u32 + column);
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; columns * rows])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0_f32; 2]; columns * rows])
        .with_inserted_indices(Indices::U32(indices))
}

/// The ring's own bands, coloured row by row.
fn banded(bands: &[(f32, [f32; 4])]) -> Mesh {
    let colors: Vec<[f32; 4]> =
        bands.iter().flat_map(|(_, color)| std::iter::repeat_n(*color, RING_PIECES + 1)).collect();
    sheet(RING_PIECES + 1, bands.len()).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// Give the trial room its ground, its air and its stars.
fn hang_the_sky(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    hung: Query<&InRoomInstance, With<SkyPart>>,
    asset_server: Res<AssetServer>,
    session: Option<Res<ActiveSessionScope>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else {
        return;
    };
    for (room, definition) in rooms.live_rooms() {
        if rooms.rooms().spec(definition).id != WESTERN || hung.iter().any(|stamp| stamp.0 == room) {
            continue;
        }
        let scope = scope.in_room(Some(room));
        let ring = |bands: &[(f32, [f32; 4])], sign: f32| Bent {
            columns: even(-RING * 0.5, RING * 0.5, RING_PIECES),
            rows: bands.iter().map(|(at, _)| at * sign).collect(),
            drawn: None,
            card: None,
            whole_ring: true,
        };
        commands.spawn_session_scoped(
            scope,
            (
                Name::new("Sky trial: ground"),
                Mesh2d(meshes.add(banded(&GROUND_BANDS))),
                MeshMaterial2d(materials.add(ColorMaterial::default())),
                Transform::from_xyz(0.0, 0.0, GROUND_Z),
                NoFrustumCulling,
                RoomVisual,
                ring(&GROUND_BANDS, -1.0),
            ),
        );
        commands.spawn_session_scoped(
            scope,
            (
                Name::new("Sky trial: air"),
                Mesh2d(meshes.add(banded(&AIR_BANDS))),
                MeshMaterial2d(materials.add(ColorMaterial {
                    color: Color::WHITE.with_alpha(0.0),
                    alpha_mode: bevy::sprite_render::AlphaMode2d::Blend,
                    ..default()
                })),
                Transform::from_xyz(0.0, 0.0, AIR_Z),
                NoFrustumCulling,
                RoomVisual,
                SkyPart::Air,
                ring(&AIR_BANDS, 1.0),
            ),
        );
        for (part, sprite) in [
            (SkyPart::Day, Sprite { image: asset_server.load(DAY_ART), custom_size: Some(Vec2::ONE), ..default() }),
            (SkyPart::Dark, Sprite::from_color(Color::NONE, Vec2::ONE)),
            (SkyPart::StarsFar, star_field(asset_server.load(STARS_FAR_ART))),
            (SkyPart::StarsNear, star_field(asset_server.load(STARS_NEAR_ART))),
        ] {
            commands.spawn_session_scoped(
                scope,
                (
                    Name::new(format!("Sky trial: {part:?}")),
                    PreparedSpriteFrame::centered(sprite).with_plane(),
                    Transform::default(),
                    RoomVisual,
                    part,
                ),
            );
        }
    }
}

fn star_field(image: Handle<Image>) -> Sprite {
    Sprite {
        image,
        color: Color::NONE,
        // Wide enough for a view of any shape at any turn.
        custom_size: Some(Vec2::splat(STAR_VIEW * 3.0)),
        image_mode: SpriteImageMode::Tiled { tile_x: true, tile_y: true, stretch_value: 1.0 },
        ..default()
    }
}

/// Put the picture of each of the room's props on a mesh that bends, when its
/// art is here, and stop drawing the flat one.
#[allow(clippy::type_complexity)]
fn take_the_props(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    mut props: Query<
        (Entity, &Sprite, Option<&Anchor>, &Transform, &mut Visibility, Has<DrawnBent>, Option<&ChildOf>),
        Or<(With<PropVisual>, With<SceneryPlanePiece>)>,
    >,
    cards: Query<&SpatialSceneryCard>,
    stamps: Query<&InRoomInstance>,
    images: Res<Assets<Image>>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    session: Option<Res<ActiveSessionScope>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else {
        return;
    };
    for (room, definition) in rooms.live_rooms() {
        let spec = rooms.rooms().spec(definition);
        if spec.id != WESTERN {
            continue;
        }
        for (entity, sprite, anchor, transform, mut visibility, taken, parent) in &mut props {
            let card = parent.map(ChildOf::parent).filter(|parent| cards.contains(*parent));
            if stamps.get(card.unwrap_or(entity)).ok().is_none_or(|stamp| stamp.0 != room) {
                continue;
            }
            if taken {
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            }
            let Some(image) = images.get(&sprite.image) else { continue };
            let page = image.size_f32();
            let frame = match &sprite.texture_atlas {
                Some(atlas) => match layouts.get(&atlas.layout).and_then(|layout| layout.textures.get(atlas.index)) {
                    Some(rect) => rect.as_rect(),
                    None => continue,
                },
                None => Rect::from_corners(Vec2::ZERO, page),
            };
            // A sprite's own rect is inside its atlas frame.
            let frame = sprite.rect.map_or(frame, |rect| Rect { min: frame.min + rect.min, max: frame.min + rect.max });
            let size = sprite.custom_size.unwrap_or(frame.size());
            let anchor = anchor.map_or(Vec2::ZERO, |anchor| anchor.0);
            // A piece of a card is placed in the card's own units.
            let (at, z) = match card.and_then(|card| cards.get(card).ok()) {
                Some(card) => {
                    let centre = card.render_point(0.5, 0.5);
                    let z = ambition_render::rendering::spatial_scenery::plane_z(centre.z);
                    // Pieces of one plane keep the cards' paint order.
                    (centre.truncate() + transform.translation.truncate(), z + card.spec.paint as f32 * 1.0e-4)
                }
                None => (transform.translation.truncate(), transform.translation.z),
            };
            let centre = at - anchor * size;
            // From the plane back to the room: x right, height above the ground.
            let x = centre.x + spec.world.size.x * 0.5;
            let up = centre.y - (spec.world.size.y * 0.5 - GROUND_Y);
            let (mut uv, columns) = (Rect { min: frame.min / page, max: frame.max / page }, PROP_PIECES + 1);
            if sprite.flip_x {
                std::mem::swap(&mut uv.min.x, &mut uv.max.x);
            }
            let uvs: Vec<[f32; 2]> = [uv.min.y, uv.max.y]
                .into_iter()
                .flat_map(|v| even(uv.min.x, uv.max.x, PROP_PIECES).into_iter().map(move |u| [u, v]))
                .collect();
            commands.spawn_session_scoped(
                scope.in_room(Some(room)),
                (
                    Name::new("Sky trial: prop"),
                    Mesh2d(meshes.add(sheet(columns, 2).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs))),
                    MeshMaterial2d(materials.add(ColorMaterial {
                        color: sprite.color,
                        texture: Some(sprite.image.clone()),
                        alpha_mode: bevy::sprite_render::AlphaMode2d::Blend,
                        ..default()
                    })),
                    Transform::from_xyz(0.0, 0.0, z),
                    NoFrustumCulling,
                    RoomVisual,
                    Bent {
                        columns: even(x - size.x * 0.5, x + size.x * 0.5, PROP_PIECES),
                        rows: vec![up + size.y * 0.5, up - size.y * 0.5],
                        drawn: None,
                        card,
                        whole_ring: false,
                    },
                ),
            );
            visibility.set_if_neq(Visibility::Hidden);
            commands.entity(entity).insert(DrawnBent);
        }
    }
}

/// The body the room's view follows: its place on the ring and its height
/// above the ground, and the view that frames it.
fn followed<'a>(
    views: &'a Query<&ResolvedCameraSnapshot>,
    room: InRoomInstance,
) -> Option<(f32, f32, &'a ambition_sim_view::camera_snapshot::ResolvedCameraFrame)> {
    views
        .iter()
        .filter_map(|view| view.frame())
        .find(|frame| frame.room == room.0)
        .map(|frame| (frame.follow_world.x, GROUND_Y - frame.follow_world.y, frame))
}

fn bend_the_ground(
    rooms: LiveRoomSpecs,
    views: Query<&ResolvedCameraSnapshot>,
    cards: Query<(&SpatialSceneryCard, &Transform)>,
    mut parts: Query<(&InRoomInstance, &Mesh2d, &MeshMaterial2d<ColorMaterial>, &mut Bent)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    for (stamp, mesh, material, mut part) in &mut parts {
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some((x, up, _)) = followed(&views, *stamp) else { continue };
        let bend = Bend::at(x, up);
        // A far card moves with the view as well as with the body.
        let card = part.card.and_then(|card| cards.get(card).ok());
        if part.drawn == Some(bend) && card.is_none() {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else { continue };
        let world = &definition.spec().world;
        let ground = world_to_bevy(world, ambition_platformer2d_core::Vec2::new(x, GROUND_Y), 0.0);
        let shift = if part.whole_ring {
            x
        } else {
            nearest_turn((part.columns[0] + part.columns[part.columns.len() - 1]) * 0.5, x)
        };
        // How much of the parallax is left. The view sees the card's plane at
        // `scale` about its own place of it.
        let parallax = 1.0 - bend.curvature * RADIUS;
        // A thing in front of the road has no place on the rim: it goes.
        if card.is_some_and(|(card, _)| card.spec.depth > 0.0) {
            if let Some(mut material) = materials.get_mut(&material.0) {
                material.color.set_alpha(parallax.powi(6));
            }
        }
        let seen = card.map(|(card, seen)| {
            let true_centre = card.render_point(0.5, 0.5).truncate();
            (true_centre, seen.translation.truncate(), seen.scale.x)
        });
        // On the rim a card stands at its own place round the ring, at the
        // size the road sees it: its true size is for a thing far behind.
        let far = card.map_or(1.0, |(card, _)| FAR_EYE / (FAR_EYE - card.spec.depth.min(0.0)));
        let half = Vec2::new(world.size.x * 0.5, world.size.y * 0.5 - GROUND_Y);
        let see = |column: f32, row: f32| {
            let Some((true_centre, seen_centre, scale)) = seen else { return (column, row) };
            let at = Vec2::new(column - half.x, row + half.y);
            let seen = seen_centre + (at - true_centre) * scale;
            let on_rim = Vec2::new(true_centre.x + shift + (at.x - true_centre.x - shift) * far, half.y + row * far);
            let at = on_rim.lerp(seen, parallax);
            (at.x + half.x, at.y - half.y)
        };
        let places: Vec<[f32; 3]> = part
            .rows
            .iter()
            .flat_map(|row| part.columns.iter().map(move |column| (*column, *row)))
            .map(|(column, row)| {
                let (column, row) = see(column + shift, row);
                // Nothing is below the centre: it would come out on the far side.
                let [right, above] = bend.place(column, row.max(-RADIUS));
                [ground.x + right, ground.y + above, 0.0]
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, places);
        part.drawn = Some(bend);
    }
}

fn pose_the_sky(
    rooms: LiveRoomSpecs,
    views: Query<&ResolvedCameraSnapshot>,
    mut fields: Query<(&SkyPart, &InRoomInstance, &mut Transform, WorldSpriteRaster)>,
    airs: Query<(&SkyPart, &InRoomInstance, &MeshMaterial2d<ColorMaterial>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    for (part, stamp, mut transform, mut raster) in &mut fields {
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some((x, up, frame)) = followed(&views, *stamp) else { continue };
        let view = frame.snapshot.visible_view;
        let centre = world_to_bevy(&definition.spec().world, frame.snapshot.center_world, DARK_Z);
        // The stars are at infinity: they keep their size on the screen, and
        // turn as the body goes round the planet.
        let scale = view.y / STAR_VIEW;
        let (depth, scale, turn, alpha) = match part {
            SkyPart::Day => (DAY_Z, view.x.max(view.y), 0.0, 1.0),
            SkyPart::Dark => (0.0, view.length() * 1.5, 0.0, smoothstep(height::DARK, up)),
            SkyPart::StarsFar => (0.1, scale, x / RADIUS, smoothstep(height::STARS, up)),
            SkyPart::StarsNear => (0.2, scale, x / RADIUS, smoothstep(height::STARS, up)),
            SkyPart::Air => continue,
        };
        // The day's picture is square: its top is the top of the view.
        let drop = if *part == SkyPart::Day { (scale - view.y) * 0.5 } else { 0.0 };
        transform.set_if_neq(
            Transform::from_translation(centre + Vec3::new(0.0, -drop, depth))
                .with_rotation(Quat::from_rotation_z(turn))
                .with_scale(Vec3::new(scale, scale, 1.0)),
        );
        let color = if *part == SkyPart::Dark { Color::srgb(0.012, 0.012, 0.035) } else { Color::WHITE };
        raster.edit(|sprite| {
            let color = color.with_alpha(alpha);
            if sprite.color != color {
                sprite.color = color;
            }
        });
    }
    for (part, stamp, material) in &airs {
        let Some((_, up, _)) = followed(&views, *stamp).filter(|_| *part == SkyPart::Air) else { continue };
        let alpha = smoothstep(height::DARK, up);
        if materials.get(&material.0).is_some_and(|material| material.color.alpha() != alpha) {
            if let Some(mut material) = materials.get_mut(&material.0) {
                material.color = Color::WHITE.with_alpha(alpha);
            }
        }
    }
}
