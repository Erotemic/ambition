//! The stage: the camera, the lights and the stadium behind the track.
//!
//! The pictures are those of the final boss's stadium (`boss_stage`), each
//! repeated to both sides so that a wide window is full.

use ambition_platformer2d::asset_manager::{platformer_assets::Platformer2dAssetCatalog, AssetId};
use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_RENDER_LAYER, ACTIVITY_UNDER_HUD_CAMERA_ORDER};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::ClearColorConfig;
use bevy::core_pipeline::tonemapping::Tonemapping;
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

#[derive(Component)]
pub(crate) struct StageCamera;

pub(crate) fn layer() -> RenderLayers {
    RenderLayers::layer(ACTIVITY_RENDER_LAYER)
}

/// The floor's own layer: the wash lights colour it, and the white light on
/// the track does not make it grey.
const FLOOR_LAYER: usize = ACTIVITY_RENDER_LAYER + 1;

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
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.13, 0.09, 0.17), perceptual_roughness: 0.5, reflectance: 0.25, ..default() })),
        Transform::from_xyz(0.0, FLOOR, -26.0),
        RenderLayers::layer(FLOOR_LAYER),
    ));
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

/// The sky's lights come up on each beat, and with the crowd. A missed note
/// shakes the camera.
pub(crate) fn follow_the_song(
    show: Res<Show>,
    highways: Query<(&Highway, &HighwayClock)>,
    skies: Query<&Sky>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<StageCamera>>,
    mut washes: Query<(&Wash, &mut PointLight)>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Ok((highway, clock)) = highways.single() else { return };
    let pulse = (1.0 - highway.run.chart().beat_phase(clock.0)).powi(3);
    let surge = show.surge;
    let light = 0.55 + 0.35 * highway.run.crowd() + 0.35 * pulse + 0.9 * surge;
    let star = highway.run.star_active();
    if let Some(mut materials) = materials {
        for sky in &skies {
            if let Some(mut material) = materials.get_mut(&sky.0) {
                material.base_color = if star { Color::linear_rgb(light * 0.55, light * 1.25, light * 1.5) } else { Color::linear_rgb(light, light, light) };
            }
        }
    }
    let shake = show.shake;
    let sway = Vec3::new((shake * 71.0).sin(), (shake * 53.0).cos(), 0.0) * 0.07 * shake;
    for (wash, mut light) in &mut washes {
        light.color = if star { Color::srgb(0.25, 0.9, 1.0) } else { wash.color };
        light.intensity = wash.lumens * (1.0 + 0.5 * pulse + if star { 1.2 } else { 0.0 } + 4.0 * surge);
    }
    // The start of the star power pulls the view back, and lets it return.
    let pull = surge * surge * (surge * 34.0).cos().mul_add(0.25, 0.75);
    for (mut camera, mut projection) in &mut cameras {
        let mut place = camera_place();
        place.translation += sway;
        *camera = place;
        if let Projection::Perspective(lens) = &mut *projection {
            lens.fov = (FIELD_OF_VIEW + 9.0 * pull).to_radians();
        }
    }
}
