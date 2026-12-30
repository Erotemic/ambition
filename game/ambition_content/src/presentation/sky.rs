//! The picture of a planet's sky ([`crate::sky`]): the country's ground, drawn
//! on a mesh that bends from nearly flat to round as the body climbs, the
//! country's largest things standing on it, and the day that thins to stars.
//!
//! In space the same meshes and things are drawn round, each planet at its
//! place, and the view turns.
//!
//! The simulation stays as it is: this reads the view's body and decides
//! nothing.

mod strip;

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
use ambition_render::rendering::spatial_scenery::{SpatialSceneryCard, plane_z};
use ambition_render::rendering::planar_mesh::PreparedPlanarMesh;
use ambition_render::rendering::{
    ParallaxPresentationSet, PreparedSpriteFrame, PropVisual, RoomVisual, ViewCameraSet, WorldSprite, WorldSpriteRaster,
};
use ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot;

use crate::sky::{height, nearest_turn, smoothstep, Bend, Planet, CHART_WIDTH, COMET, GROUND_Y, PLANETS, planets_in, space_at};

const STARS_FAR_ART: &str = "backgrounds/sky_parts/mockingbird_stars_far.png";
/// The gas giant, in space.
const GIANT_ART: &str = "backgrounds/parallax_layers/full/space_ringed_giant_far_backplate.png";
const STARS_NEAR_ART: &str = "backgrounds/sky_parts/mockingbird_stars_near.png";
/// The world side of a star tile on a view of [`STAR_VIEW`] height.
const STAR_VIEW: f32 = 720.0;
/// How far the far and the near stars go, in the field's units, for each unit
/// the body goes in space, and the side of a tile of each.
const STAR_DRIFT: [f32; 2] = [0.008, 0.022];
const STAR_TILE: [f32; 2] = [512.0, 768.0];

/// Over the parallax (`-18.0..=-15.0`), under the room.
const DARK_Z: f32 = -14.4;
const DAY_Z: f32 = -0.4;
const GIANT_Z: f32 = -14.17;
const AIR_Z: f32 = -14.15;
/// In front of the far country (`-14.0..=-10.5`), behind the props.
const GROUND_Z: f32 = -10.2;

/// How a planet looks. The bands of its ground go from the surface to the
/// centre, by share of the radius; the bands of its air by height. Colours
/// are linear.
struct Look {
    day: &'static str,
    ground: [(f32, [f32; 4]); 6],
    air: [(f32, [f32; 4]); 4],
    /// Its cloud, which hides the country between the ground and the sky.
    cloud: [f32; 3],
}

/// The look of each of [`PLANETS`], in that order.
static LOOKS: [Look; 4] = [
    Look {
        day: "backgrounds/parallax_layers/full/frontier_planet_sky_sky.png",
        ground: [
            (0.0, [0.56, 0.30, 0.13, 1.0]),
            (0.02, [0.42, 0.20, 0.085, 1.0]),
            (0.10, [0.21, 0.085, 0.040, 1.0]),
            (0.32, [0.105, 0.040, 0.026, 1.0]),
            (0.69, [0.050, 0.018, 0.018, 1.0]),
            (1.0, [0.026, 0.010, 0.014, 1.0]),
        ],
        air: [
            (0.0, [0.95, 0.52, 0.26, 0.75]),
            (90.0, [0.75, 0.42, 0.34, 0.42]),
            (300.0, [0.26, 0.28, 0.52, 0.16]),
            (760.0, [0.05, 0.08, 0.25, 0.0]),
        ],
        cloud: [0.80, 0.52, 0.33],
    },
    Look {
        day: "backgrounds/parallax_layers/full/open_sky_sky.png",
        ground: [
            (0.0, [0.16, 0.30, 0.10, 1.0]),
            (0.04, [0.09, 0.17, 0.07, 1.0]),
            (0.14, [0.045, 0.085, 0.075, 1.0]),
            (0.36, [0.022, 0.045, 0.062, 1.0]),
            (0.69, [0.012, 0.022, 0.040, 1.0]),
            (1.0, [0.006, 0.010, 0.022, 1.0]),
        ],
        air: [
            (0.0, [0.62, 0.86, 1.0, 0.70]),
            (60.0, [0.34, 0.62, 0.95, 0.40]),
            (200.0, [0.12, 0.30, 0.72, 0.16]),
            (520.0, [0.03, 0.08, 0.35, 0.0]),
        ],
        cloud: [0.52, 0.66, 0.80],
    },
    Look {
        day: "backgrounds/parallax_layers/full/space_ringed_giant_sky_sky.png",
        ground: [
            (0.0, [0.34, 0.36, 0.34, 1.0]),
            (0.05, [0.20, 0.21, 0.22, 1.0]),
            (0.16, [0.10, 0.105, 0.12, 1.0]),
            (0.38, [0.050, 0.052, 0.066, 1.0]),
            (0.69, [0.026, 0.026, 0.038, 1.0]),
            (1.0, [0.014, 0.013, 0.022, 1.0]),
        ],
        // Hardly any air: a thin green line.
        air: [
            (0.0, [0.50, 1.0, 0.55, 0.50]),
            (24.0, [0.30, 0.85, 0.45, 0.24]),
            (80.0, [0.10, 0.40, 0.25, 0.08]),
            (190.0, [0.02, 0.10, 0.08, 0.0]),
        ],
        cloud: [0.055, 0.095, 0.065],
    },
    // Blue-grey ice, and the bright haze round a comet's head.
    Look {
        day: "backgrounds/parallax_layers/full/space_ringed_giant_sky_sky.png",
        ground: [
            (0.0, [0.12, 0.26, 0.10, 1.0]),
            (0.06, [0.30, 0.42, 0.50, 1.0]),
            (0.18, [0.16, 0.24, 0.32, 1.0]),
            (0.40, [0.075, 0.12, 0.18, 1.0]),
            (0.69, [0.035, 0.058, 0.10, 1.0]),
            (1.0, [0.016, 0.028, 0.055, 1.0]),
        ],
        air: [
            (0.0, [0.75, 0.95, 1.0, 0.60]),
            (60.0, [0.50, 0.80, 1.0, 0.34]),
            (240.0, [0.25, 0.55, 0.90, 0.14]),
            (700.0, [0.06, 0.20, 0.45, 0.0]),
        ],
        cloud: [0.72, 0.86, 0.92],
    },
];

/// The tail of the comet, in space: which way it points, how long it is and
/// how wide it ends.
const TAIL: (Vec2, f32, f32) = (Vec2::new(0.86, 0.51), 9000.0, 1500.0);

/// A tail from the origin along x: widest and clear at its end, and clear at
/// its two sides.
fn tail(near: f32, long: f32, far: f32) -> Mesh {
    const ROWS: usize = 16;
    let mut colors = Vec::with_capacity(ROWS * 3);
    let mut places = Vec::with_capacity(ROWS * 3);
    for row in 0..ROWS {
        let along = row as f32 / (ROWS - 1) as f32;
        let half = near + (far - near) * along;
        for side in [-1.0f32, 0.0, 1.0] {
            places.push([long * along, half * side, 0.0]);
            let light = (1.0 - along).powi(2) * (1.0 - side.abs());
            colors.push([0.45, 0.78, 1.0, 0.55 * light]);
        }
    }
    sheet(3, ROWS)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// The marks that find things too small or too far to see: a ring about the
/// body, and an arrow at the edge of the view toward each planet out of it.
/// Sizes are shares of the view's height.
const MARK_RING: f32 = 0.024;
pub(super) const MARK_ARROW: f32 = 0.35;
/// Over the cast.
const MARK_Z: f32 = 60.0;
/// How many pieces the ring's ground and air are cut into.
const AIR_PIECES: usize = 240;
use crate::sky::profile::{GROUND_PIECES, Profiles};

/// Between the ground, a sky and space the last picture is held, and no
/// cover comes over it: they are parts of one open place.
fn hold_the_picture_at_a_sky(app: &mut App) {
    use ambition_render::rendering::room_transition_cover::{RoomTransitionStyle, RoomTransitionStyles};
    use ambition_platformer2d_world::scoped_rules::{DeclareRulesExt as _, RulesScope};
    app.declare_rules(RulesScope::UntaggedRooms, RoomTransitionStyles::new(|change| {
        let planet = Planet::with_sky(change.source_room).or_else(|| Planet::with_sky(change.target_room))?;
        let [r, g, b] = LOOKS[planet.index()].cloud;
        Some(RoomTransitionStyle::hold(Color::linear_rgb(r, g, b), 120))
    }));
}

/// The cloud between the ground of `planet` and its sky (linear light).
pub(super) fn cloud_of(planet: &Planet) -> LinearRgba {
    let [r, g, b] = LOOKS[planet.index()].cloud;
    LinearRgba::rgb(r, g, b)
}

pub fn install(app: &mut App) {
    hold_the_picture_at_a_sky(app);
    if app.world().get_resource::<Assets<Mesh>>().is_none() {
        return;
    }
    bevy_system_sleep::sleep_until(app, &[], super::in_a_room(|room| drawn_in(&room.id).is_some()), |app| {
        app.add_systems(
            Update,
            (hang_the_sky, take_the_things, bend_the_ground, pose_the_sky)
                .chain()
                .after(ViewCameraSet)
                .after(ParallaxPresentationSet)
                .run_if(resource_exists::<AssetServer>)
                .run_if(resource_exists::<Assets<ColorMaterial>>),
        );
    });
}

/// A mesh of the whole ring that is drawn bent, and cut anew at the far side
/// of the body. `rows` are heights above the ground; the mesh has
/// Each row has one more corner than the number of pieces.
#[derive(Component, Clone, Debug)]
struct Bent {
    planet: usize,
    rows: Vec<f32>,
    pieces: usize,
    drawn: Option<Bend>,
}

/// Where a thing of the country is on the ring: its place, its height above
/// the ground and its own turn.
#[derive(Component, Clone, Copy, Debug)]
struct Standing {
    planet: usize,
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
    /// The ring about the body.
    Body,
    /// The arrow toward a planet.
    Toward(usize),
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
fn banded(pieces: usize, bands: &[(f32, [f32; 4])]) -> Mesh {
    let colors: Vec<[f32; 4]> =
        bands.iter().flat_map(|(_, color)| std::iter::repeat_n(*color, pieces + 1)).collect();
    sheet(pieces + 1, bands.len()).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// The planets that the room `address` draws, and whether it is space.
fn drawn_in(address: &str) -> Option<(Vec<usize>, bool)> {
    if space_at(address).is_some() {
        return Some((planets_in(address).map(Planet::index).collect(), true));
    }
    Planet::with_sky(address).map(|planet| (vec![planet.index()], false))
}

/// Give a sky, or space, its ground, its air and its stars.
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
        let Some((planets, in_space)) = drawn_in(&rooms.rooms().spec(definition).id) else { continue };
        if hung.iter().any(|stamp| stamp.0 == room) {
            continue;
        }
        let scope = scope.in_room(Some(room));
        for planet in planets.iter().copied() {
            let look = &LOOKS[planet];
            let radius = PLANETS[planet].radius();
            let ground = look.ground.map(|(share, color)| (-share * radius, color));
            let ring = |pieces, bands: &[(f32, [f32; 4])]| Bent {
                planet,
                pieces,
                rows: bands.iter().map(|(at, _)| *at).collect(),
                drawn: None,
            };
            commands.spawn_session_scoped(
                scope,
                (
                    Name::new("Sky: ground"),
                    PreparedPlanarMesh { mesh: meshes.add(banded(GROUND_PIECES, &ground)), material: materials.add(ColorMaterial::default()) },
                    Transform::from_xyz(0.0, 0.0, GROUND_Z),
                    NoFrustumCulling,
                    RoomVisual,
                    ring(GROUND_PIECES, &ground),
                ),
            );
            commands.spawn_session_scoped(
                scope,
                (
                    Name::new("Sky: air"),
                    PreparedPlanarMesh { mesh: meshes.add(banded(AIR_PIECES, &look.air)), material: materials.add(clear_material()) },
                    Transform::from_xyz(0.0, 0.0, AIR_Z),
                    NoFrustumCulling,
                    RoomVisual,
                    SkyPart::Air,
                    ring(AIR_PIECES, &look.air),
                ),
            );
        }
        if in_space {
            if let Some(comet) = Planet::with_sky(COMET).filter(|comet| planets.contains(&comet.index())) {
                let (way, long, far) = TAIL;
                commands.spawn_session_scoped(
                    scope,
                    (
                        Name::new("Sky: the comet's tail"),
                        PreparedPlanarMesh { mesh: meshes.add(tail(comet.radius() * 0.9, long, far)), material: materials.add(ColorMaterial { color: Color::WHITE, ..clear_material() }) },
                        Transform::from_translation(world_to_bevy(
                            &rooms.rooms().spec(definition).world,
                            comet.at(),
                            GIANT_Z + 0.01,
                        ))
                        .with_rotation(Quat::from_rotation_arc_2d(Vec2::X, way.normalize())),
                        NoFrustumCulling,
                        RoomVisual,
                    ),
                );
            }
            let spec = rooms.rooms().spec(definition);
            if let Some(giant) = space_at(&spec.id).and_then(|space| space.giant) {
                let picture = Sprite {
                    image: asset_server.load(GIANT_ART),
                    custom_size: Some(Vec2::splat(giant.side)),
                    ..default()
                };
                commands.spawn_session_scoped(
                    scope,
                    (
                        Name::new("Sky: the gas giant"),
                        WorldSprite,
                        PreparedSpriteFrame::centered(picture).with_plane(),
                        Transform::from_translation(world_to_bevy(
                            &rooms.rooms().spec(definition).world,
                            giant.at.into(),
                            GIANT_Z,
                        )),
                        RoomVisual,
                    ),
                );
            }
        }
        let marks = [(SkyPart::Body, Annulus::new(0.88, 1.0).mesh().resolution(48).build())].into_iter().chain(
            planets.iter().filter(|_| in_space).map(|planet| {
                let arrow = Triangle2d::new(Vec2::new(0.0, 1.0), Vec2::new(-0.6, -0.5), Vec2::new(0.6, -0.5));
                (SkyPart::Toward(*planet), arrow.mesh().build())
            }),
        );
        for (part, mesh) in marks {
            commands.spawn_session_scoped(
                scope,
                (
                    Name::new(format!("Sky: mark {part:?}")),
                    PreparedPlanarMesh { mesh: meshes.add(mesh), material: materials.add(clear_material()) },
                    Transform::from_xyz(0.0, 0.0, MARK_Z),
                    NoFrustumCulling,
                    RoomVisual,
                    part,
                ),
            );
        }
        for (part, sprite) in [
            (SkyPart::Day, Sprite { image: asset_server.load(LOOKS[planets[0]].day), custom_size: Some(Vec2::ONE), ..default() }),
            (SkyPart::Dark, Sprite::from_color(Color::NONE, Vec2::ONE)),
            (SkyPart::StarsFar, star_field(asset_server.load(STARS_FAR_ART))),
            (SkyPart::StarsNear, star_field(asset_server.load(STARS_NEAR_ART))),
        ] {
            commands.spawn_session_scoped(
                scope,
                (
                    Name::new(format!("Sky: {part:?}")),
                    WorldSprite,
                    PreparedSpriteFrame::centered(sprite).with_plane(),
                    Transform::default(),
                    RoomVisual,
                    part,
                ),
            );
        }
    }
}

/// How far a field of stars is moved for a body at `at` in the room `id`, in
/// the field's own units, from its place in space: a sky and space agree.
fn star_drift(id: &str, at: ambition_platformer2d_core::Vec2, share: f32, tile: f32) -> Vec2 {
    let place = Planet::with_sky(id).map_or(at, |planet| planet.to_space(at));
    // One tile over is the same picture. The plane's up is the room's -y.
    Vec2::new(-place.x * share % tile, place.y * share % tile)
}

fn clear_material() -> ColorMaterial {
    ColorMaterial {
        color: Color::WHITE.with_alpha(0.0),
        alpha_mode: bevy::sprite_render::AlphaMode2d::Blend,
        ..default()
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
        (
            Entity, &InRoomInstance, &Transform, &mut Visibility, Has<DrawnBent>,
            Option<&SpatialSceneryCard>, Option<&PreparedSpriteFrame>, Option<&Sprite>, Option<&Anchor>,
        ),
        Or<(With<PropVisual>, With<SpatialSceneryCard>)>,
    >,
    assets: Res<ambition_sprite_sheet::game_assets::GameAssets>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut inks: Local<strip::Inks>,
    images: Res<Assets<Image>>,
    session: Option<Res<ActiveSessionScope>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else {
        return;
    };
    for (room, definition) in rooms.live_rooms() {
        let spec = rooms.rooms().spec(definition);
        let Some((planets, in_space)) = drawn_in(&spec.id) else { continue };
        for (entity, stamp, transform, mut visibility, taken, card, frame, sprite, anchor) in &mut things {
            if stamp.0 != room {
                continue;
            }
            if taken {
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            }
            // Each planet has its own chart. Space objects stay on chart zero.
            let at = card.map_or(transform.translation, |card| card.render_point(0.5, 0.5));
            let x = at.x + spec.world.size.x * 0.5;
            let chart = if in_space { (x / CHART_WIDTH).floor().max(0.0) } else { 0.0 };
            let planet = if in_space { (chart as usize).checked_sub(1) } else { planets.first().copied() };
            // A thing of space itself is drawn where it is.
            let Some(planet) = planet.filter(|planet| planets.contains(planet)) else { continue };
            visibility.set_if_neq(Visibility::Hidden);
            let mut stand = |at: Vec3, frame: PreparedSpriteFrame| {
                let stands = Standing {
                    planet,
                    x: at.x + spec.world.size.x * 0.5 - chart * CHART_WIDTH,
                    up: at.y - (spec.world.size.y * 0.5 - GROUND_Y),
                    turned: transform.rotation,
                };
                let mut copy = commands.spawn_session_scoped(
                    scope.in_room(Some(room)),
                    (Name::new("Sky: a thing of the country"), RoomVisual),
                );
                let origin = Transform::from_translation(at);
                if let Some((strip, mesh)) = strip::Strip::new(&frame, transform, PLANETS[planet].radius(), &layouts, &images) {
                    let material = inks.material(&frame.raster, &mut materials);
                    copy.insert((
                        PreparedPlanarMesh { mesh: meshes.add(mesh), material },
                        NoFrustumCulling,
                        origin,
                        strip,
                        Standing { turned: Quat::IDENTITY, ..stands },
                    ));
                } else {
                    copy.insert((WorldSprite, frame.with_plane(), origin.with_scale(transform.scale), stands));
                }
            };
            if let Some(card) = card {
                let Some(pieces) = card.snapshot(&assets, &layouts, &images) else { continue };
                for (mut center, sprite) in pieces {
                    center.z = plane_z(center.z);
                    stand(center, PreparedSpriteFrame::centered(sprite));
                }
            } else {
                let Some((sprite, anchor)) = PreparedSpriteFrame::select(frame, sprite, anchor, false) else { continue };
                if sprite.image == Handle::default() || !images.contains(&sprite.image) {
                    continue;
                }
                stand(at, PreparedSpriteFrame { raster: sprite.clone(), anchor: anchor.copied().unwrap_or_default() });
            }
            commands.entity(entity).insert(DrawnBent);
        }
    }
}

/// The body the room's view follows, where it is, and the view that frames it.
fn followed<'a>(
    views: &'a Query<&ResolvedCameraSnapshot>,
    room: InRoomInstance,
) -> Option<(ambition_platformer2d_core::Vec2, &'a ambition_sim_view::camera_snapshot::ResolvedCameraFrame)> {
    views.iter().filter_map(|view| view.frame()).find(|frame| frame.room == room.0).map(|frame| (frame.follow_world, frame))
}

fn bend_the_ground(
    rooms: LiveRoomSpecs,
    views: Query<&ResolvedCameraSnapshot>,
    mut profiles: Local<Profiles>,
    mut parts: Query<(&InRoomInstance, &PreparedPlanarMesh<ColorMaterial>, &mut Bent)>,
    mut things: Query<(
        &InRoomInstance, &Standing, &mut Transform,
        Option<(&mut strip::Strip, &PreparedPlanarMesh<ColorMaterial>)>,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // How a planet's ground bends in a room, and where the top of the curve is
    // on the plane.
    let under = |stamp: &InRoomInstance, planet: usize| {
        let definition = rooms.definition_in(stamp.0)?;
        let planet = &PLANETS[planet];
        let world = &definition.spec().world;
        if space_at(definition.id()).is_some() {
            let top = planet.to_space(ambition_platformer2d_core::Vec2::new(planet.home_x(), GROUND_Y));
            return Some((planet, Bend::round(planet), world_to_bevy(world, top, 0.0).truncate()));
        }
        let (at, _) = followed(&views, *stamp)?;
        let ground = world_to_bevy(world, ambition_platformer2d_core::Vec2::new(at.x, GROUND_Y), 0.0);
        Some((planet, Bend::at(planet, at.x, GROUND_Y - at.y), ground.truncate()))
    };
    let changed = profiles.refresh(rooms.rooms().rooms());
    for (stamp, mesh, mut part) in &mut parts {
        let Some((planet, bend, ground)) = under(stamp, part.planet) else { continue };
        if !changed && part.drawn == Some(bend) {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.mesh) else { continue };
        let columns = even(-planet.ring * 0.5, planet.ring * 0.5, part.pieces);
        let mut places = vec![[0.0; 3]; columns.len() * part.rows.len()];
        for (i, column) in columns.iter().enumerate() {
            let x = bend.anchor + column;
            let height = if part.pieces == GROUND_PIECES { profiles.at(part.planet, x) } else { 0.0 };
            let mut above_row = f32::INFINITY;
            for (j, row) in part.rows.iter().enumerate() {
                let offset = match j { 0 => height, 1 => height * 0.5, _ => 0.0 };
                // Keep the bands in order in a deep valley on a small planet.
                let up = if part.pieces == AIR_PIECES { *row } else { (row + offset).min(above_row - 0.5) };
                let [right, above] = bend.place(x, up);
                places[j * columns.len() + i] = [ground.x + right, ground.y + above, 0.0];
                above_row = up;
            }
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, places);
        part.drawn = Some(bend);
    }
    for (stamp, stands, mut transform, strip) in &mut things {
        let Some((planet, bend, ground)) = under(stamp, stands.planet) else { continue };
        let up = stands.up + profiles.at(stands.planet, stands.x);
        if let Some((mut strip, mesh)) = strip {
            if changed { strip.invalidate(); }
            strip.bend(bend.curvature, up, &mesh.mesh, &mut meshes);
        }
        let x = stands.x + nearest_turn(planet.ring, stands.x, bend.anchor);
        let [right, above] = bend.place(x, up);
        let mut placed = *transform;
        placed.translation = (ground + Vec2::new(right, above)).extend(transform.translation.z);
        placed.rotation = Quat::from_rotation_z(-bend.tilt(x)) * stands.turned;
        transform.set_if_neq(placed);
    }
}

fn pose_the_sky(
    pilots: super::warp_signs::Pilots,
    rooms: LiveRoomSpecs,
    views: Query<&ResolvedCameraSnapshot>,
    mut fields: Query<
        (&SkyPart, &InRoomInstance, &mut Transform, WorldSpriteRaster),
        Without<PreparedPlanarMesh<ColorMaterial>>,
    >,
    mut meshes: Query<(&SkyPart, &InRoomInstance, &mut Transform, &PreparedPlanarMesh<ColorMaterial>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    // How high the body is, all the way up in space, and how far the stars
    // have turned with it.
    let climb = |id: &str, at: ambition_platformer2d_core::Vec2| {
        Planet::with_sky(id).map_or((f32::INFINITY, 0.0), |planet| (GROUND_Y - at.y, (at.x - planet.home_x()) / planet.radius()))
    };
    for (part, stamp, mut transform, mut raster) in &mut fields {
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some((at, frame)) = followed(&views, *stamp) else { continue };
        let (up, turn) = climb(definition.id(), at);
        let view = frame.snapshot.visible_view;
        let centre = world_to_bevy(&definition.spec().world, frame.snapshot.center_world, DARK_Z);
        // The stars are at infinity: they keep their size on the screen, and
        // turn as the body goes round the planet.
        let scale = view.y / STAR_VIEW;
        let (depth, scale, turn, alpha) = match part {
            SkyPart::Day => (DAY_Z, view.x.max(view.y), 0.0, 1.0),
            SkyPart::Dark => (0.0, view.length() * 1.5, 0.0, smoothstep(height::DARK, up)),
            SkyPart::StarsFar => (0.1, scale, turn, smoothstep(height::STARS, up)),
            SkyPart::StarsNear => (0.2, scale, turn, smoothstep(height::STARS, up)),
            SkyPart::Air | SkyPart::Body | SkyPart::Toward(_) => continue,
        };
        // The near stars go by as the body moves, the far ones more slowly.
        let drift = match part {
            SkyPart::StarsFar => star_drift(definition.id(), at, STAR_DRIFT[0], STAR_TILE[0]),
            SkyPart::StarsNear => star_drift(definition.id(), at, STAR_DRIFT[1], STAR_TILE[1]),
            _ => Vec2::ZERO,
        };
        let drift = Vec2::from_angle(turn).rotate(drift) * scale;
        // The day's picture is square: its top is the top of the view.
        let drop = if *part == SkyPart::Day { (scale - view.y) * 0.5 } else { 0.0 };
        transform.set_if_neq(
            Transform::from_translation(centre + Vec3::new(drift.x, drift.y - drop, depth))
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
    for (part, stamp, mut transform, material) in &mut meshes {
        let Some(definition) = rooms.definition_in(stamp.0) else { continue };
        let Some((at, frame)) = followed(&views, *stamp) else { continue };
        let (up, _) = climb(definition.id(), at);
        let world = &definition.spec().world;
        let view = frame.snapshot.visible_view;
        let color = match part {
            SkyPart::Air => Color::WHITE.with_alpha(smoothstep(height::DARK, up)),
            SkyPart::Body => {
                let scale = view.y * MARK_RING;
                transform.set_if_neq(
                    Transform::from_translation(world_to_bevy(world, at, MARK_Z)).with_scale(Vec3::new(scale, scale, 1.0)),
                );
                let small = if pilots.aboard(*stamp) { 0.0 } else { smoothstep([2200.0, 3400.0], view.y) };
                Color::srgba(0.86, 0.80, 1.0, 0.8 * small * smoothstep(height::STARS, up))
            }
            SkyPart::Toward(planet) => {
                let planet_look = &LOOKS[*planet];
                let planet = &PLANETS[*planet];
                let middle = world_to_bevy(world, frame.snapshot.center_world, MARK_Z);
                let away = world_to_bevy(world, planet.at(), MARK_Z) - middle;
                let far = away.truncate().length();
                let way = away.truncate().normalize_or(Vec2::Y);
                let scale = view.y * 0.02;
                transform.set_if_neq(
                    Transform::from_translation(middle + (way * view.y * MARK_ARROW).extend(0.0))
                        .with_rotation(Quat::from_rotation_arc_2d(Vec2::Y, way))
                        .with_scale(Vec3::new(scale, scale, 1.0)),
                );
                // It goes as the planet's own edge comes into the view.
                let hidden = smoothstep([0.0, view.y * 0.15], far - planet.radius() - view.y * MARK_ARROW);
                let [r, g, b, _] = planet_look.air[0].1;
                Color::linear_rgba(r, g, b, 0.9 * hidden)
            }
            _ => continue,
        };
        if materials.get(&material.material).is_some_and(|material| material.color != color) {
            if let Some(mut material) = materials.get_mut(&material.material) {
                material.color = color;
            }
        }
    }
}
