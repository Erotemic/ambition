//! The stage: the camera, the lights and the stadium behind the track.
//!
//! The pictures are those of the final boss's stadium (`boss_stage`), each
//! repeated to both sides so that a wide window is full.

use ambition_platformer2d::asset_manager::{platformer_assets::Platformer2dAssetCatalog, AssetId};
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_RENDER_LAYER, ACTIVITY_UNDER_HUD_CAMERA_ORDER};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::ClearColorConfig;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy_note_highway::{Highway, HighwayClock};

use crate::{RhythmOwned, Show};

/// A backdrop picture: its name, its distance, its width, the height of its
/// middle, and its depth bias. A picture with a bias is blended: the bias
/// draws it before the track, and the far one before the near one.
const BACKDROP: [(&str, f32, f32, f32, f32); 3] = [
    ("sky", 92.0, 120.0, 20.0, 0.0),
    ("far_backplate", 80.0, 44.0, 6.2, -30_000.0),
    ("near_background", 62.0, 32.0, 5.4, -20_000.0),
];
const FIELD_OF_VIEW: f32 = 56.0;
/// Copies of each picture to each side.
const COPIES: i32 = 2;
/// The stage's floor, under the track. It ends at the near picture, whose own
/// floor starts at this height.
const FLOOR: f32 = -1.2;

/// A coloured light behind the track, with its own colour.
#[derive(Component)]
pub(crate) struct Wash {
    color: Color,
    lumens: f32,
}

/// The sky, whose lights pulse on the beat.
#[derive(Component)]
pub(crate) struct Sky(Handle<StandardMaterial>);

/// A stage light's cone. It swings from its lamp.
#[derive(Component)]
pub(crate) struct Beam {
    material: Handle<StandardMaterial>,
    color: Color,
    lean: f32,
    phase: f64,
    /// Its pool on the floor, and the lamp's place to the side.
    pool: Entity,
    x: f32,
}

#[derive(Component)]
pub(crate) struct Pool;

#[derive(Component)]
pub(crate) struct StageCamera;

pub(crate) fn layer() -> RenderLayers {
    RenderLayers::layer(ACTIVITY_RENDER_LAYER)
}

/// The floor's own layer: the wash lights colour it, and the white light on
/// the track does not make it grey.
const FLOOR_LAYER: usize = ACTIVITY_RENDER_LAYER + 1;

/// The lamps: how far to the side, how far away, the lean, and pink or blue.
/// Each has a twin at the other side.
const LAMPS: [(f32, f32, f32, bool); 3] = [(7.5, 11.0, 0.10, true), (13.0, 21.0, 0.16, false), (20.0, 34.0, 0.20, true)];
const LAMP_HEIGHT: f32 = 13.0;

/// The round pool that a cone makes on the floor.
fn pool_mesh() -> Mesh {
    const RINGS: u32 = 8;
    const SIDES: u32 = 32;
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for ring in 0..=RINGS {
        let r = ring as f32 / RINGS as f32;
        for side in 0..=SIDES {
            let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            positions.push([angle.sin() * r, 0.0, angle.cos() * r]);
            let light = (1.0 - r * r).powi(2);
            colors.push([light, light, light, 1.0]);
            if ring < RINGS && side < SIDES {
                let a = ring * (SIDES + 1) + side;
                let b = a + SIDES + 1;
                indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
    }
    light_mesh(positions, colors, indices)
}

fn light_mesh(positions: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// A cone of light down from its lamp, soft at its sides and its lower end.
fn beam_mesh() -> Mesh {
    const ROWS: u32 = 12;
    const COLUMNS: u32 = 8;
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for row in 0..=ROWS {
        let down = row as f32 / ROWS as f32;
        for column in 0..=COLUMNS {
            let across = column as f32 / COLUMNS as f32 * 2.0 - 1.0;
            positions.push([across * (0.12 + 2.4 * down), -down * (LAMP_HEIGHT - FLOOR), 0.0]);
            let light = (1.0 - across * across).powi(2) * (1.0 - down);
            colors.push([light, light, light, 1.0]);
            if row < ROWS && column < COLUMNS {
                let a = row * (COLUMNS + 1) + column;
                let b = a + COLUMNS + 1;
                indices.extend([a, b, b + 1, a, b + 1, a + 1]);
            }
        }
    }
    light_mesh(positions, colors, indices)
}

fn camera_place() -> Transform {
    Transform::from_xyz(0.0, 4.7, 5.0).looking_at(Vec3::new(0.0, 0.0, -7.9), Vec3::Y)
}

/// Build the stage. A host that draws nothing gets the camera alone.
pub(crate) fn build(
    commands: &mut Commands,
    server: Option<&AssetServer>,
    catalog: Option<&Platformer2dAssetCatalog>,
    meshes: Option<&mut Assets<Mesh>>,
    materials: Option<&mut Assets<StandardMaterial>>,
) -> Entity {
    let camera = commands
        .spawn((
            RhythmOwned,
            StageCamera,
            Name::new("rhythm stage camera"),
            Camera3d::default(),
            Camera { order: ACTIVITY_UNDER_HUD_CAMERA_ORDER, clear_color: ClearColorConfig::Custom(Color::srgb(0.02, 0.01, 0.05)), ..default() },
            Projection::Perspective(PerspectiveProjection { fov: FIELD_OF_VIEW.to_radians(), near: 0.1, far: 400.0, ..default() }),
            // The backdrop is drawn art: it keeps its own colours.
            Tonemapping::None,
            AmbientLight { color: Color::srgb(0.75, 0.75, 1.0), brightness: 160.0, ..default() },
            camera_place(),
            layer().with(FLOOR_LAYER),
        ))
        .id();
    commands.spawn((
        RhythmOwned,
        DirectionalLight { illuminance: 5200.0, color: Color::srgb(1.0, 0.96, 0.9), ..default() },
        Transform::from_xyz(-3.0, 9.0, 6.0).looking_at(Vec3::new(0.0, 0.0, -4.0), Vec3::Y),
        layer(),
    ));
    // The stage's own colours: pools on the floor, and edges on the rails and
    // the gems.
    let (pink, blue) = (Color::srgb(1.0, 0.18, 0.75), Color::srgb(0.12, 0.65, 1.0));
    for (x, z, color, lumens) in [
        (-7.5, -6.0, pink, 1_000_000.0),
        (7.5, -6.0, blue, 1_000_000.0),
        (-12.0, -20.0, blue, 2_600_000.0),
        (12.0, -20.0, pink, 2_600_000.0),
        (-17.0, -40.0, pink, 5_000_000.0),
        (17.0, -40.0, blue, 5_000_000.0),
    ] {
        commands.spawn((
            RhythmOwned,
            Wash { color, lumens },
            PointLight { color, intensity: lumens, range: 34.0, ..default() },
            Transform::from_xyz(x, 3.5, z),
            layer().with(FLOOR_LAYER),
        ));
    }
    let (Some(server), Some(catalog), Some(meshes), Some(materials)) = (server, catalog, meshes, materials) else { return camera };
    commands.spawn((
        RhythmOwned,
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::new(90.0, 36.0)))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.13, 0.09, 0.17), perceptual_roughness: 0.95, reflectance: 0.0, ..default() })),
        Transform::from_xyz(0.0, FLOOR, -26.0),
        RenderLayers::layer(FLOOR_LAYER),
    ));
    let (cone, round) = (meshes.add(beam_mesh()), meshes.add(pool_mesh()));
    for (index, (x, away, lean, is_pink)) in LAMPS.into_iter().enumerate() {
        for side in [-1.0, 1.0] {
            let color = if is_pink == (side < 0.0) { pink } else { blue };
            let material = materials.add(StandardMaterial {
                base_color: Color::BLACK,
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                unlit: true,
                // After the backdrop and before the track.
                depth_bias: -10_000.0,
                ..default()
            });
            let pool = commands
                .spawn((
                    RhythmOwned,
                    Pool,
                    Mesh3d(round.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_xyz(side * x, FLOOR + 0.02, -away).with_scale(Vec3::new(3.6, 1.0, 3.0)),
                    layer(),
                ))
                .id();
            commands.spawn((
                RhythmOwned,
                Beam { material: material.clone(), color, lean: side * lean, phase: index as f64 * 1.7 + f64::from(side), pool, x: side * x },
                Mesh3d(cone.clone()),
                MeshMaterial3d(material),
                Transform::from_xyz(side * x, LAMP_HEIGHT, -away),
                layer(),
            ));
        }
    }
    for (name, distance, width, middle, depth_bias) in BACKDROP {
        let Some(path) = catalog.try_path_for_load(&AssetId::new(format!("background.parallax.boss_stage.{name}"))) else {
            warn!("rhythm: the backdrop {name} is not in the library");
            continue;
        };
        let alpha_mode = if depth_bias == 0.0 { AlphaMode::Opaque } else { AlphaMode::Blend };
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(server.load(path)),
            unlit: true,
            cull_mode: None,
            alpha_mode,
            depth_bias,
            ..default()
        });
        let quad = meshes.add(Rectangle::new(width, width));
        for side in -COPIES..=COPIES {
            let mut piece = commands.spawn((
                RhythmOwned,
                Mesh3d(quad.clone()),
                MeshMaterial3d(material.clone()),
                // Every other copy is mirrored, so that the edges meet.
                Transform::from_xyz(side as f32 * width, middle, -distance)
                    .with_rotation(Quat::from_rotation_y(if side % 2 == 0 { 0.0 } else { std::f32::consts::PI })),
                layer(),
            ));
            if name == "sky" && side == 0 {
                piece.insert(Sky(material.clone()));
            }
        }
    }
    camera
}

/// The lights come up on each beat, and with the crowd. A missed note nudges
/// the camera. The quasar power turns the lights to its colour, and pulls the
/// view back once, with no bounce.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow_the_song(
    time: Res<Time>,
    show: Res<Show>,
    highways: Query<(&Highway, &HighwayClock)>,
    skies: Query<&Sky>,
    mut cameras: Query<(&mut Transform, &mut Projection), (With<StageCamera>, Without<Beam>, Without<Pool>)>,
    mut washes: Query<(&Wash, &mut PointLight)>,
    mut beams: Query<(&Beam, &mut Transform), Without<Pool>>,
    mut pools: Query<&mut Transform, With<Pool>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    // Before the song, the lights swing with no beat.
    let (pulse, crowd, now) = highways.single().map_or((0.0, 0.5, time.elapsed_secs_f64()), |(highway, clock)| {
        ((1.0 - highway.run.chart().beat_phase(clock.0)).powi(3), highway.run.crowd(), clock.0)
    });
    let (surge, power) = (show.surge, show.power);
    let light = 0.55 + 0.35 * crowd + 0.35 * pulse + 0.6 * surge;
    let star = LinearRgba::rgb(0.05, 0.78, 1.0);
    for (beam, mut place) in &mut beams {
        let swing = (now + beam.phase).sin() as f32;
        let angle = beam.lean + (0.07 + 0.05 * power) * swing;
        place.rotation = Quat::from_rotation_z(angle);
        if let Ok(mut pool) = pools.get_mut(beam.pool) {
            pool.translation.x = beam.x + angle.tan() * (LAMP_HEIGHT - FLOOR);
        }
    }
    if let Some(mut materials) = materials {
        for sky in &skies {
            if let Some(mut material) = materials.get_mut(&sky.0) {
                let tint = LinearRgba::WHITE.mix(&LinearRgba::rgb(0.55, 1.25, 1.5), power);
                material.base_color = Color::from((tint * light).with_alpha(1.0));
            }
        }
        for (beam, _) in &beams {
            if let Some(mut material) = materials.get_mut(&beam.material) {
                let strong = 0.24 + 0.14 * pulse + power * (0.12 + 0.12 * pulse) + 0.35 * surge;
                material.base_color = Color::from((beam.color.to_linear().mix(&star, power) * strong).with_alpha(1.0));
            }
        }
    }
    for (wash, mut light) in &mut washes {
        light.color = wash.color.mix(&Color::srgb(0.25, 0.9, 1.0), power);
        light.intensity = wash.lumens * (1.0 + 0.5 * pulse + 0.9 * power + 1.6 * surge);
    }
    let shake = show.shake * show.shake;
    let sway = Vec3::new((show.shake * 31.0).sin(), (show.shake * 23.0).cos(), 0.0) * 0.045 * shake;
    // Out in a tenth of the time that it takes to come back.
    let along = 1.0 - surge;
    let pull = if surge > 0.0 { smooth(along / 0.12) * (1.0 - smooth((along - 0.12) / 0.88)) } else { 0.0 };
    for (mut camera, mut projection) in &mut cameras {
        let mut place = camera_place();
        // The view stays a little lower and nearer while the power lasts.
        place.translation += sway + Vec3::new(0.0, -0.30, -0.15) * power;
        *camera = place;
        if let Projection::Perspective(lens) = &mut *projection {
            lens.fov = (FIELD_OF_VIEW + 3.0 * pull).to_radians();
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
