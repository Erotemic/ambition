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
/// Copies of each picture to each side.
const COPIES: i32 = 2;
/// The stage's floor, under the track. It ends at the near picture, whose own
/// floor starts at this height.
const FLOOR: f32 = -1.2;

/// The sky, whose lights pulse on the beat.
#[derive(Component)]
pub(crate) struct Sky(Handle<StandardMaterial>);

#[derive(Component)]
pub(crate) struct StageCamera;

pub(crate) fn layer() -> RenderLayers {
    RenderLayers::layer(ACTIVITY_RENDER_LAYER)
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
            Projection::Perspective(PerspectiveProjection { fov: 56f32.to_radians(), near: 0.1, far: 400.0, ..default() }),
            // The backdrop is drawn art: it keeps its own colours.
            Tonemapping::None,
            AmbientLight { color: Color::srgb(0.75, 0.75, 1.0), brightness: 320.0, ..default() },
            camera_place(),
            layer(),
        ))
        .id();
    commands.spawn((
        RhythmOwned,
        DirectionalLight { illuminance: 5200.0, color: Color::srgb(1.0, 0.96, 0.9), ..default() },
        Transform::from_xyz(-3.0, 9.0, 6.0).looking_at(Vec3::new(0.0, 0.0, -4.0), Vec3::Y),
        layer(),
    ));
    // The stage's own colours from behind, on the rails and the gems' edges.
    for (x, color) in [(-7.0, Color::srgb(1.0, 0.25, 0.8)), (7.0, Color::srgb(0.2, 0.8, 1.0))] {
        commands.spawn((
            RhythmOwned,
            PointLight { color, intensity: 900_000.0, range: 30.0, ..default() },
            Transform::from_xyz(x, 3.5, -7.0),
            layer(),
        ));
    }
    let (Some(server), Some(catalog), Some(meshes), Some(materials)) = (server, catalog, meshes, materials) else { return camera };
    commands.spawn((
        RhythmOwned,
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::new(90.0, 36.0)))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.035, 0.012, 0.05), perceptual_roughness: 0.5, reflectance: 0.2, ..default() })),
        Transform::from_xyz(0.0, FLOOR, -26.0),
        layer(),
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
    mut cameras: Query<&mut Transform, With<StageCamera>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Ok((highway, clock)) = highways.single() else { return };
    let pulse = (1.0 - highway.run.chart().beat_phase(clock.0)).powi(3);
    let light = 0.55 + 0.35 * highway.run.crowd() + 0.35 * pulse;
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
    for mut camera in &mut cameras {
        let mut place = camera_place();
        place.translation += sway;
        *camera = place;
    }
}
