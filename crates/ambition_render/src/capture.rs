//! Generic offscreen capture plumbing for composed apps. This module owns the
//! render target, camera adoption, readback, file write, and exit. The caller
//! owns scene-readiness policy and must not request capture before its required
//! presentation state exists.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::Msaa;

use ambition_platformer2d_shared_tangle::camera_layers::{FrontHudCamera, MainCamera};
use ambition_platformer2d_shared_tangle::gameplay_presentation::HeadlessDisplaySurface;

/// Use Medium for captures to give visual comparisons a common baseline.
pub const DEFAULT_CAPTURE_QUALITY_PROFILE: &str = "medium";

/// State the quality profile of this capture, and return its label.
///
/// The profile is the one `AMBITION_QUALITY_PROFILE` names, or
/// [`DEFAULT_CAPTURE_QUALITY_PROFILE`] when the variable is not set. Call it
/// first in the `main` of a capture tool: the profile is read while the app
/// starts, and textures are loaded for it.
pub fn name_capture_quality_profile() -> String {
    let variable = ambition_persistence::settings::QUALITY_PROFILE_ENV;
    match std::env::var(variable) {
        Ok(named) if !named.trim().is_empty() => named,
        _ => {
            std::env::set_var(variable, DEFAULT_CAPTURE_QUALITY_PROFILE);
            DEFAULT_CAPTURE_QUALITY_PROFILE.to_string()
        }
    }
}

/// Where the picture goes and how big it is. Everything a capture needs to know
/// that has nothing to do with which game is being captured.
#[derive(Resource, Clone, Debug)]
pub struct CaptureSettings {
    pub output: PathBuf,
    pub size: UVec2,
    /// Draw the HUD/UI camera into the shot as well as the world camera.
    pub include_ui: bool,
}

/// The render target the cameras were pointed at, once [`setup_capture_target`]
/// has built it. Absent until then, which is a caller's cue that there is
/// nothing to read back yet.
#[derive(Resource, Debug)]
pub struct CaptureTarget {
    pub image: Handle<Image>,
    /// How many cameras point at it. Zero means nothing draws into this
    /// texture; a capture then would write a transparent PNG.
    pub adopted: u32,
}

/// Capture cameras have adopted this frame's layout and image target.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CaptureCameraSet;

/// Install camera capture after the host publishes its view rectangles.
pub fn install_capture_cameras(app: &mut App) {
    app.configure_sets(Update, CaptureCameraSet
        .after(ambition_platformer2d_shared_tangle::gameplay_presentation::GameplayPresentationSet)
        .after(crate::platformer_presentation::present_split_view_rigs)
        .before(crate::rendering::ViewCameraSet));
    app.add_systems(Update, adopt_cameras_into_capture_target.in_set(CaptureCameraSet));
}

/// How far along the capture is. A caller owns the policy; this is the record.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CaptureProgress {
    /// No readback has been asked for.
    #[default]
    Idle,
    /// A readback has been asked for — do not ask twice.
    Requested,
    /// The file is on disk.
    Written,
    /// Something went wrong; no image was written, and the exit code says so.
    Failed,
}

impl CaptureProgress {
    /// The capture is over, with a file or without one.
    pub fn is_over(self) -> bool {
        matches!(self, Self::Written | Self::Failed)
    }
}

/// Build the offscreen texture, and tell the layout its size: a view that does
/// not know it is resolved for another screen, and shows another part of the
/// room. Camera adoption is a separate step and may happen after cameras are
/// created.
pub fn setup_capture_target(
    mut commands: Commands,
    settings: Res<CaptureSettings>,
    surface: Option<Res<HeadlessDisplaySurface>>,
    mut images: ResMut<Assets<Image>>,
) {
    if surface.is_none() {
        commands.insert_resource(HeadlessDisplaySurface(settings.size.max(UVec2::ONE).as_vec2()));
    }
    if let Some(parent) = settings
        .output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
    {
        if let Err(error) = std::fs::create_dir_all(parent) {
            eprintln!(
                "capture: failed to create output directory '{}': {error}",
                parent.display()
            );
            commands.write_message(AppExit::from_code(2));
            return;
        }
    }

    let mut capture_image = Image::new_uninit(
        Extent3d { width: settings.size.x.max(1), height: settings.size.y.max(1), depth_or_array_layers: 1 },
        TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, default(),
    );
    capture_image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING
        | TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
    let image = images.add(capture_image);
    commands.insert_resource(CaptureTarget { image, adopted: 0 });
}

/// Point every camera that exists at the capture target, every frame.
///
/// Without adoption the PNG is transparent and the tool still reports
/// success.
///
/// When a camera appears depends on the composition, so this runs every
/// frame and counts what it adopted. A caller captures only once
/// [`CaptureTarget::adopted`] is non-zero.
fn adopt_cameras_into_capture_target(
    mut commands: Commands,
    settings: Res<CaptureSettings>,
    target: Option<ResMut<CaptureTarget>>,
    presentation: Option<Res<ambition_platformer2d_shared_tangle::gameplay_presentation::ResolvedGameplayPresentation>>,
    views: Query<(Entity, &ambition_sim_view::camera_snapshot::CameraViewport), With<ambition_sim_view::LocalView>>,
    mut main_cameras: Query<
        (Entity, &mut Camera, &mut bevy::camera::RenderTarget, Option<&CaptureAdopted>, Option<&ambition_sim_view::PresentsView>),
        With<MainCamera>,
    >,
    mut hud_cameras: Query<
        (Entity, &mut Camera, &mut bevy::camera::RenderTarget),
        (
            With<FrontHudCamera>,
            Without<MainCamera>,
            Without<CaptureAdopted>,
        ),
    >,
) {
    let Some(mut target) = target else {
        return;
    };
    let render_target = bevy::camera::RenderTarget::Image(bevy::camera::ImageRenderTarget::from(
        target.image.clone(),
    ));
    let on_hand = ambition_sim_view::ViewsOnHand::survey(views.iter().map(|(view, _)| view));
    for (entity, mut camera, mut destination, adopted, link) in &mut main_cameras {
        if adopted.is_none() {
            camera.is_active = true;
            *destination = render_target.clone();
            commands.entity(entity).insert((Msaa::Off, CaptureAdopted));
            target.adopted += 1;
        }
        if let Some((presentation, (_, viewport))) = presentation.as_deref().zip(
            on_hand.presented_by(link.copied()).and_then(|view| views.get(view).ok()),
        ) {
            let desired = viewport.physical_rect(presentation.display_rect, settings.size);
            if camera.viewport.as_ref().map(|rect| (rect.physical_position, rect.physical_size)) != desired {
                camera.viewport = desired.map(|(position, size)| bevy::camera::Viewport {
                    physical_position: position, physical_size: size, ..default()
                });
            }
        }
    }
    // Point the HUD camera at the target only when UI is wanted; otherwise a
    // "world only" capture includes the HUD. It is marked either way, so an
    // unwanted HUD camera is not revisited every frame.
    for (entity, mut camera, mut destination) in &mut hud_cameras {
        camera.is_active = settings.include_ui;
        if settings.include_ui {
            *destination = render_target.clone();
            commands.entity(entity).insert(Msaa::Off);
        }
        commands.entity(entity).insert(CaptureAdopted);
    }
}

/// This camera has already been pointed at the capture target.
#[derive(Component)]
pub struct CaptureAdopted;

/// Ask for the readback that becomes the PNG. Idempotent: a second call while
/// one is in flight does nothing.
///
/// The caller decides when; see the module header.
pub fn request_capture(
    commands: &mut Commands,
    target: &CaptureTarget,
    progress: &mut CaptureProgress,
) {
    if *progress != CaptureProgress::Idle {
        return;
    }
    commands
        .spawn(Readback::texture(target.image.clone()))
        .observe(save_readback_to_disk);
    *progress = CaptureProgress::Requested;
}

/// Copy the GPU readback into a PNG on disk.
///
/// Row padding is required: wgpu pads every row to a 256-byte boundary, so
/// the buffer is wider than the image unless the width is a multiple of 64
/// pixels.
fn save_readback_to_disk(
    event: On<ReadbackComplete>,
    mut commands: Commands,
    settings: Res<CaptureSettings>,
    mut progress: ResMut<CaptureProgress>,
) {
    commands.entity(event.entity).despawn();
    let width = settings.size.x.max(1);
    let height = settings.size.y.max(1);
    let row_bytes = width as usize * 4;
    let padded_row_bytes = row_bytes.div_ceil(256) * 256;
    let expected = padded_row_bytes * height as usize;
    if event.data.len() < expected {
        eprintln!(
            "capture: readback returned {} bytes, expected at least {expected}",
            event.data.len()
        );
        *progress = CaptureProgress::Failed;
        commands.write_message(AppExit::from_code(1));
        return;
    }

    let mut pixels = vec![0u8; row_bytes * height as usize];
    for y in 0..height as usize {
        let src = y * padded_row_bytes;
        let dst = y * row_bytes;
        pixels[dst..dst + row_bytes].copy_from_slice(&event.data[src..src + row_bytes]);
    }

    let Some(image) = image::RgbaImage::from_raw(width, height, pixels) else {
        eprintln!("capture: failed to build PNG buffer");
        *progress = CaptureProgress::Failed;
        commands.write_message(AppExit::from_code(1));
        return;
    };
    if let Err(error) = image.save(&settings.output) {
        eprintln!(
            "capture: failed to save '{}': {error}",
            settings.output.display()
        );
        *progress = CaptureProgress::Failed;
        commands.write_message(AppExit::from_code(1));
        return;
    }
    *progress = CaptureProgress::Written;
}

/// Exit successfully once the file is on disk.
///
/// A failed capture must not take this branch. It already set a non-zero
/// exit; reporting success after it would describe a picture that does not
/// exist.
pub fn finish_after_capture(
    mut commands: Commands,
    settings: Res<CaptureSettings>,
    progress: Res<CaptureProgress>,
) {
    if *progress != CaptureProgress::Written {
        return;
    }
    println!(
        "capture: wrote {} ({}x{} px)",
        settings.output.display(),
        settings.size.x,
        settings.size.y,
    );
    commands.write_message(AppExit::Success);
}
