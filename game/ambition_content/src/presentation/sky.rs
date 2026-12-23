//! The picture of a planet's sky ([`crate::sky`]): the country's ground, drawn
//! on a mesh that bends from nearly flat to round as the body climbs, the
//! country's largest things standing on it, and the day that thins to stars.
//!
//! The simulation stays flat: this reads the view's body and decides nothing.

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

use crate::sky::{height, nearest_turn, smoothstep, Bend, GROUND_Y, RADIUS, RING, WESTERN};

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
/// How many pieces the ring's ground and air are cut into.
const RING_PIECES: usize = 240;

pub fn install(app: &mut App) {
    if app.world().get_resource::<Assets<Mesh>>().is_none() {
        return;
    }
    app.add_systems(
        Update,
        (hang_the_sky, take_the_things, bend_the_ground, pose_the_sky)
            .chain()
            .after(ViewCameraSet)
            .after(ParallaxPresentationSet)
            .run_if(resource_exists::<AssetServer>)
            .run_if(resource_exists::<Assets<ColorMaterial>>),
    );
}

/// A mesh of the whole ring that is drawn bent, and cut anew at the far side
/// of the body. `rows` are heights above the ground; the mesh has
/// `(RING_PIECES + 1) * rows.len()` corners, row by row.
#[derive(Component, Clone, Debug)]
struct Bent {
    rows: Vec<f32>,
    drawn: Option<Bend>,
}

/// Where a thing of the country is on the ring: its place, its height above
/// the ground and its own turn.
#[derive(Component, Clone, Copy, Debug)]
struct Standing {
    x: f32,
    up: f32,
    turned: Quat,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum SkyPart {
    Day,
    Dark,
    StarsFar,
    StarsNear,
    Air,
}

/// A thing of the room whose picture a [`Standing`] copy draws.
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

/// Give a sky its ground, its air and its stars.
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
            rows: bands.iter().map(|(at, _)| at * sign).collect(),
            drawn: None,
        };
        commands.spawn_session_scoped(
            scope,
            (
                Name::new("Sky: ground"),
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
                Name::new("Sky: air"),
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
                    Name::new(format!("Sky: {part:?}")),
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

/// Put a copy of the picture of each of the room's things on the bent ground,
/// when its art is here, and stop drawing the flat one.
#[allow(clippy::type_complexity)]
fn take_the_things(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    mut things: Query<
        (Entity, &Sprite, Option<&Anchor>, &Transform, &mut Visibility, Has<DrawnBent>, Option<&ChildOf>),
        Or<(With<PropVisual>, With<SceneryPlanePiece>)>,
    >,
    cards: Query<&SpatialSceneryCard>,
    stamps: Query<&InRoomInstance>,
    images: Res<Assets<Image>>,
    session: Option<Res<ActiveSessionScope>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else {
        return;
    };
    for (room, definition) in rooms.live_rooms() {
        let spec = rooms.rooms().spec(definition);
        if spec.id != WESTERN {
            continue;
        }
        for (entity, sprite, anchor, transform, mut visibility, taken, parent) in &mut things {
            let card = parent.map(ChildOf::parent).filter(|parent| cards.contains(*parent));
            if stamps.get(card.unwrap_or(entity)).ok().is_none_or(|stamp| stamp.0 != room) {
                continue;
            }
            // A thing with no art of its own is a flat box: not seen from here.
            if taken || sprite.image == Handle::default() {
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            }
            if !images.contains(&sprite.image) {
                continue;
            }
            // A piece of a card is placed in the card's own units.
            let (at, z) = match card.and_then(|card| cards.get(card).ok()) {
                Some(card) => {
                    let centre = card.render_point(0.5, 0.5);
                    let z = ambition_render::rendering::spatial_scenery::plane_z(centre.z);
                    (centre.truncate() + transform.translation.truncate(), z)
                }
                None => (transform.translation.truncate(), transform.translation.z),
            };
            // From the plane back to the room: x right, height above the ground.
            let stands = Standing {
                x: at.x + spec.world.size.x * 0.5,
                up: at.y - (spec.world.size.y * 0.5 - GROUND_Y),
                turned: transform.rotation,
            };
            commands.spawn_session_scoped(
                scope.in_room(Some(room)),
                (
                    Name::new("Sky: a thing of the country"),
                    sprite.clone(),
                    anchor.copied().unwrap_or_default(),
                    Transform::from_translation(at.extend(z)).with_scale(transform.scale),
                    RoomVisual,
                    stands,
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
    mut parts: Query<(&InRoomInstance, &Mesh2d, &mut Bent)>,
    mut things: Query<(&InRoomInstance, &Standing, &mut Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let under = |stamp: &InRoomInstance| {
        let definition = rooms.definition_in(stamp.0)?;
        let (x, up, _) = followed(&views, *stamp)?;
        let ground = world_to_bevy(&definition.spec().world, ambition_platformer2d_core::Vec2::new(x, GROUND_Y), 0.0);
        Some((Bend::at(x, up), ground.truncate()))
    };
    for (stamp, mesh, mut part) in &mut parts {
        let Some((bend, ground)) = under(stamp) else { continue };
        if part.drawn == Some(bend) {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else { continue };
        let columns = even(-RING * 0.5, RING * 0.5, RING_PIECES);
        let places: Vec<[f32; 3]> = part
            .rows
            .iter()
            .flat_map(|row| columns.iter().map(move |column| bend.place(column + bend.anchor, *row)))
            .map(|[right, above]| [ground.x + right, ground.y + above, 0.0])
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, places);
        part.drawn = Some(bend);
    }
    // A thing is small beside the planet: it stands straight on its place.
    for (stamp, stands, mut transform) in &mut things {
        let Some((bend, ground)) = under(stamp) else { continue };
        let x = stands.x + nearest_turn(stands.x, bend.anchor);
        let [right, above] = bend.place(x, stands.up);
        let mut placed = *transform;
        placed.translation = (ground + Vec2::new(right, above)).extend(transform.translation.z);
        placed.rotation = Quat::from_rotation_z(-bend.tilt(x)) * stands.turned;
        transform.set_if_neq(placed);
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
