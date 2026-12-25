//! Live resolved visual-quality resource.
//!
//! Settings persist the user's profile/custom table in gameplay-core. The render
//! side mirrors that into one resource every visual subsystem can read.

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::view::Msaa;

use ambition_persistence::settings::{DetectedGpuClass, UserSettings, VisualQualityProfile};

pub use ambition_persistence::settings::ResolvedVisualQuality;

/// The tier a sprite sheet loads at on this device.
pub(crate) fn sheet_tier(
    quality: Option<&ResolvedVisualQuality>,
) -> ambition_persistence::settings::TextureResolutionScale {
    ambition_persistence::settings::VisualQualityBudget::sheet_tier(quality.map(|quality| &quality.budget))
}

/// The resource and the system that keeps it current, together.
///
/// `sync_resolved_visual_quality` is the only reader of `UserSettings` into
/// `ResolvedVisualQuality`, so it must be installed wherever the resource is.
///
/// Idempotent, so asset preparation and visual presentation can share it.
pub struct VisualQualityPlugin;

/// The set that holds `sync_resolved_visual_quality`. A system that reads
/// `ResolvedVisualQuality` in the same frame orders itself after this set.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VisualQualitySet;

/// Present once [`VisualQualityPlugin`] has built.
#[derive(Resource)]
struct VisualQualityInstalled;

impl Plugin for VisualQualityPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app.world().contains_resource::<VisualQualityInstalled>() {
            return;
        }
        app.insert_resource(VisualQualityInstalled);
        log_quality_profile_override();
        app.init_resource::<ResolvedVisualQuality>();
        // Once, in `PostStartup`, after the settings file loads.
        // `load_settings_at_startup` runs in `Startup` and replaces the whole
        // `UserSettings` resource with the file's contents. Seeding earlier would
        // be overwritten, and the file's `hardware_seeded: false` restored, so an
        // existing install would never be seeded. `PostStartup` still precedes the
        // first `Update`, so the pair below reads the seeded tier before frame
        // one.
        app.add_systems(PostStartup, seed_visual_quality_from_adapter);
        app.add_systems(
            Update,
            sync_resolved_visual_quality
                .in_set(VisualQualitySet)
                .run_if(
                    |settings: Option<Res<UserSettings>>, resolved: Res<ResolvedVisualQuality>| {
                        settings.is_some_and(|settings| settings.is_changed()) || resolved.is_changed()
                    },
                ),
        );
        // Update creates window cameras. Give each camera the shared sample
        // count before camera preparation and render extraction.
        app.add_systems(PostUpdate, sync_raster_budget.before(bevy::camera::CameraUpdateSystems));
        // The render half of an MSAA change: see the system.
        if let Some(render_app) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render_app.add_systems(
                bevy::render::Render,
                respecialize_views_after_an_msaa_change.in_set(bevy::render::RenderSystems::PrepareMeshes),
            );
        }
        // This bridge reads visual quality and writes portal presentation
        // quality, so register it only when the destination resource exists.
        #[cfg(feature = "portal_render")]
        app.add_systems(
            Update,
            sync_portal_quality_budget
                .run_if(resource_exists::<ambition_portal2d_presentation::PortalCaptureQualityBudget>)
                .run_if(
                    // `Option`: Bevy evaluates this even where the resource
                    // condition above is false.
                    |quality: Res<ResolvedVisualQuality>,
                     budget: Option<Res<ambition_portal2d_presentation::PortalCaptureQualityBudget>>| {
                        quality.is_changed() || budget.is_some_and(|budget| budget.is_changed())
                    },
                ),
        );
    }
}

/// Translate the graphics API's adapter class into the tier policy's own
/// vocabulary.
///
/// This function only translates. Which tier a hardware class starts on is
/// decided in `ambition_persistence`, beside the tiers, where it is testable
/// without a GPU. This is the only place that names `wgpu::DeviceType`.
fn detected_gpu_class(device_type: wgpu::DeviceType) -> DetectedGpuClass {
    match device_type {
        wgpu::DeviceType::DiscreteGpu => DetectedGpuClass::Discrete,
        wgpu::DeviceType::IntegratedGpu => DetectedGpuClass::Integrated,
        wgpu::DeviceType::VirtualGpu => DetectedGpuClass::Virtual,
        wgpu::DeviceType::Cpu => DetectedGpuClass::Cpu,
        wgpu::DeviceType::Other => DetectedGpuClass::Other,
    }
}

/// Seed the visual quality tier from the renderer's adapter, once, on a
/// profile the player has not changed.
///
/// A detected default is a first-run seed, never a per-boot override:
/// deciding every launch would undo the settings menu. Both guards are in
/// [`VisualQualitySettings::seed_from_hardware`] (a persisted
/// `hardware_seeded` flag, and the profile still at the default), so this
/// system only supplies the adapter class and reports the result.
///
/// Needed because `default_visual_quality_profile()` decides by target OS, so
/// every desktop starts at `High`, even on an integrated GPU (Intel HD 630
/// measured p50 51 ms at High).
///
/// Every parameter is optional. A headless composition has no
/// `RenderAdapterInfo` and a fixture may have no `UserSettings`; a `Res` that
/// matches nothing panics in parameter validation.
pub fn seed_visual_quality_from_adapter(
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    settings: Option<ResMut<UserSettings>>,
) {
    let (Some(adapter), Some(mut settings)) = (adapter, settings) else {
        return;
    };
    if settings.video.quality.hardware_seeded {
        return;
    }
    let class = detected_gpu_class(adapter.device_type);
    let name = adapter.name.clone();
    match settings.video.quality.seed_from_hardware(class) {
        Some(profile) => info!(
            "visual quality seeded to `{}` for a {:?} adapter ({name}); \
             this is a FIRST-RUN default and the settings menu owns it from here",
            profile.label(),
            class,
        ),
        None => debug!("visual quality left as-is for a {class:?} adapter ({name})"),
    }
}

/// Log once, at startup, that a forced profile is active. Also log when the
/// value is set but not understood, which would otherwise look like the
/// override working.
fn log_quality_profile_override() {
    let Ok(raw) = std::env::var(ambition_persistence::settings::QUALITY_PROFILE_ENV) else {
        return;
    };
    if raw.trim().is_empty() {
        return;
    }
    match VisualQualityProfile::from_label(&raw) {
        Some(profile) => info!(
            "visual quality forced to `{}` by {}; the settings menu cannot change it this run",
            profile.label(),
            ambition_persistence::settings::QUALITY_PROFILE_ENV,
        ),
        None => warn!(
            "{}={raw:?} is not a profile; using the saved setting instead. \
             Expected one of: potato, low, medium, high, ultra",
            ambition_persistence::settings::QUALITY_PROFILE_ENV,
        ),
    }
}

pub fn sync_resolved_visual_quality(
    settings: Option<Res<UserSettings>>,
    mut resolved: ResMut<ResolvedVisualQuality>,
) {
    let Some(settings) = settings else {
        return;
    };
    let next = ResolvedVisualQuality::from_settings(&settings);
    if *resolved != next {
        *resolved = next;
    }
}

#[cfg(feature = "portal_render")]
pub fn sync_portal_quality_budget(
    quality: Res<ResolvedVisualQuality>,
    mut portal_budget: ResMut<ambition_portal2d_presentation::PortalCaptureQualityBudget>,
) {
    let next = ambition_portal2d_presentation::PortalCaptureQualityBudget {
        max_active_captures: quality.budget.portal.max_active_captures,
    };
    if *portal_budget != next {
        *portal_budget = next;
    }
}

/// Whether the app decides how many pixels its window surface has.
///
/// The scale cap works by asking for a smaller surface at the same logical
/// size. A phone's surface is the screen: the request is refused, the surface
/// keeps its pixels, and the lower scale factor makes each logical pixel one
/// physical pixel. Nothing is saved, and the whole UI is drawn at a third of
/// its size (the touch stick was 140 px of a 1080 px screen). So the cap is
/// not asked for there.
const SURFACE_SIZE_IS_THE_APPS: bool = !cfg!(any(target_os = "android", target_os = "ios"));

/// Apply the [`RasterBudget`](ambition_persistence::settings::RasterBudget): the
/// DPI-scale cap on the window, and MSAA on every camera that draws to it.
///
/// These are the two costs that scale with screen area. Other budget knobs
/// trade scene detail; these trade fragments, and without a discrete GPU the
/// fragments are the frame. (Example: a 1600x900 window on a 2x Wayland
/// session rasterized at 3200x1800 on an Intel HD 630, at p50 ~50 ms.)
///
/// Capture cameras are not touched. `ambition_render::capture` sets
/// `Msaa::Off` on the image targets it adopts, and a blanket write would undo
/// it. Only window-target cameras are in scope.
///
/// The scale cap is a request. `set_scale_factor_override` asks winit for a
/// smaller buffer; whether the compositor upscales (wanted) or shrinks the
/// window depends on the platform. To check, read
/// `render/upscaling/fragment_shader_invocations` in a profiling bundle: it
/// equals the framebuffer's pixel count. If capping does not reduce it, the
/// cap did not apply, and the next step is an explicit reduced render target.
///
/// A phone is the platform where it cannot apply (`SURFACE_SIZE_IS_THE_APPS`).
pub fn sync_raster_budget(
    quality: Res<ResolvedVisualQuality>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    cameras: Query<(Entity, &RenderTarget, Option<&Msaa>), With<Camera>>,
    mut commands: Commands,
) {
    let raster = &quality.budget.raster;

    for mut window in &mut windows {
        // Read through `Deref` so an unchanged window is not marked changed;
        // only the assignment below uses `DerefMut`.
        let reported = window.resolution.base_scale_factor();
        let desired = if SURFACE_SIZE_IS_THE_APPS {
            raster.effective_scale_factor(reported)
        } else {
            None
        };
        if window.resolution.scale_factor_override() != desired {
            window.resolution.set_scale_factor_override(desired);
        }
    }

    let desired = match raster.sanitized_msaa_samples() {
        1 => Msaa::Off,
        2 => Msaa::Sample2,
        8 => Msaa::Sample8,
        _ => Msaa::Sample4,
    };
    for (entity, target, current) in &cameras {
        if !matches!(target, RenderTarget::Window(_)) {
            continue;
        }
        if current != Some(&desired) {
            commands.entity(entity).insert(desired);
        }
    }
}

/// Mark a view for re-specialization on the first frame it shows a 2D mesh
/// after its MSAA sample count changed.
///
/// Bevy 0.19.1 marks such a view itself, on the frame of the change, and each
/// `specialize_material2d_meshes` then discards the pipelines it kept for the
/// view. But that system leaves a view that shows no `Mesh2d` on that frame
/// BEFORE it discards, and the mark is cleared at the end of the frame. The
/// pipelines of the old sample count stay, and the next 2D mesh the view shows
/// is drawn with one of them into a pass of the new sample count. wgpu refuses
/// that ("Incompatible sample count"), and the game quits on a validation
/// error: a change of quality from Ultra to Medium, made in the pause menu,
/// did so (Jon, 2026-10-14).
///
/// The sample count changes when the player changes the quality
/// ([`sync_raster_budget`]). This system runs after the visible entities are
/// collected (`PrepareAssets`) and before the pipelines are specialized.
fn respecialize_views_after_an_msaa_change(
    views: Query<(
        &bevy::render::view::ExtractedView,
        &Msaa,
        &bevy::render::view::RenderVisibleEntities,
    )>,
    // The sample count each view had, and whether a change of it still waits
    // for a frame that shows a 2D mesh.
    mut seen: Local<bevy::platform::collections::HashMap<bevy::render::view::RetainedViewEntity, (u32, bool)>>,
    mut dirty: ResMut<bevy::render::camera::DirtySpecializations>,
) {
    let mut live: bevy::platform::collections::HashSet<bevy::render::view::RetainedViewEntity> = Default::default();
    for (view, msaa, visible) in &views {
        let key = view.retained_view_entity;
        live.insert(key);
        let samples = msaa.samples();
        let entry = seen.entry(key).or_insert((samples, false));
        if entry.0 != samples {
            *entry = (samples, true);
        }
        if entry.1 && visible.get::<Mesh2d>().is_some() {
            dirty.views.insert(key);
            entry.1 = false;
        }
    }
    seen.retain(|key, _| live.contains(key));
}

/// The hardware seed against the schedule that actually runs it.
///
#[cfg(test)]
mod raster_schedule_tests {
    use super::*;

    #[test]
    fn a_late_window_overlay_shares_the_quality_of_the_first_frame() {
        fn add_overlay(mut commands: Commands) {
            commands.spawn((Camera2d, Camera {
                order: 7, clear_color: bevy::camera::ClearColorConfig::None, ..default()
            }, Msaa::Sample4, Name::new("late overlay")));
        }
        let mut app = App::new();
        let mut settings = UserSettings::default();
        settings.video.quality.profile = VisualQualityProfile::Medium;
        app.insert_resource(settings);
        app.add_plugins(VisualQualityPlugin);
        app.world_mut().spawn((Camera2d, Msaa::Sample4, Name::new("world")));
        // The overlay is added after any Update budget pass.
        app.add_systems(Update, add_overlay.after(sync_raster_budget).run_if(run_once));
        app.update();
        let expected = app.world().resource::<ResolvedVisualQuality>().budget.raster.sanitized_msaa_samples();
        let cameras = crate::rendering::window_camera_stack::window_cameras(app.world_mut());
        assert_eq!(cameras.len(), 2);
        assert!(cameras.iter().all(|camera| camera.key.msaa == u32::from(expected)), "{cameras:#?}");
        let mismatches = crate::rendering::window_camera_stack::incompatible_window_stacks(cameras);
        assert!(mismatches.is_empty(), "{mismatches:#?}");
    }
}

/// The settings seed must reach the saved file through the real schedule.
#[cfg(test)]
mod seed_schedule_tests {
    use super::*;
    use ambition_persistence::settings::persistence::{save_settings, settings_path_under};
    use ambition_persistence::settings::seed_profile_for_gpu;
    use ambition_persistence::{PersistenceRoot, PersistenceSchedulePlugin};

    /// A `RenderAdapterInfo` for a machine that is not present. Every field but
    /// `device_type` is inert here; the seed reads the class and the name.
    fn adapter(
        device_type: wgpu::DeviceType,
        name: &str,
    ) -> bevy::render::renderer::RenderAdapterInfo {
        bevy::render::renderer::RenderAdapterInfo(bevy::render::renderer::WgpuWrapper::new(
            wgpu::AdapterInfo {
                name: name.to_string(),
                vendor: 0,
                device: 0,
                device_type,
                driver: String::new(),
                driver_info: String::new(),
                backend: wgpu::Backend::Noop,
                // wgpu 29 added these; `AdapterInfo` has no `Default`, so they are
                // written out. Inert: the seed reads only `device_type` and `name`.
                device_pci_bus_id: String::new(),
                subgroup_min_size: 0,
                subgroup_max_size: 0,
                transient_saves_memory: false,
            },
        ))
    }

    /// The app a player actually boots: settings load from disk, and the render
    /// seam seeds the tier.
    fn booted_app(root: PersistenceRoot, device_type: wgpu::DeviceType) -> App {
        let mut app = App::new();
        app.insert_resource(root);
        app.init_resource::<UserSettings>();
        // The schedule plugin installs the save systems too, and they need their
        // resource. The shipped composition inits both; doing so here keeps the
        // test on the real plugin.
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.add_plugins(PersistenceSchedulePlugin);
        app.add_plugins(VisualQualityPlugin);
        app.insert_resource(adapter(device_type, "a machine that is not here"));
        app
    }

    /// An install from before the seed has a settings file with no
    /// `hardware_seeded` key, so serde gives `false`, and that file loads in
    /// `Startup`. The seed must still apply after the load.
    #[test]
    fn an_existing_settings_file_still_receives_its_first_run_seed() {
        let root = PersistenceRoot::isolated();
        let path = settings_path_under(&root.0);
        let mut stored = UserSettings::default();
        // Proof the file was loaded; otherwise a pass could mean the load did
        // nothing.
        stored.audio.master_volume = 0.37;
        assert!(
            !stored.video.quality.hardware_seeded,
            "a file written before the seed existed has not been seeded; \
             the arm is meaningless if the fixture is already seeded"
        );
        save_settings(&path, &stored).expect("the fixture settings file is written");

        let mut app = booted_app(root, wgpu::DeviceType::Cpu);
        app.update();

        let settings = app.world().resource::<UserSettings>();
        assert_eq!(
            settings.audio.master_volume, 0.37,
            "the stored file was not loaded at all, so this test proves nothing"
        );
        assert_eq!(
            settings.video.quality.profile,
            seed_profile_for_gpu(ambition_persistence::settings::DetectedGpuClass::Cpu),
            "an existing install on a software rasteriser kept its OS-decided \
             default tier: the seed ran before the file that overwrote it"
        );
        assert!(
            settings.video.quality.hardware_seeded,
            "the seed did not record that it ran, so it would be re-examined \
             every boot forever"
        );
    }

    /// A player who already chose a tier keeps it.
    #[test]
    fn a_chosen_tier_in_an_existing_file_survives_the_seed() {
        let root = PersistenceRoot::isolated();
        let path = settings_path_under(&root.0);
        let mut stored = UserSettings::default();
        stored.video.quality.profile = VisualQualityProfile::Ultra;
        save_settings(&path, &stored).expect("the fixture settings file is written");

        let mut app = booted_app(root, wgpu::DeviceType::Cpu);
        app.update();

        let settings = app.world().resource::<UserSettings>();
        assert_eq!(
            settings.video.quality.profile,
            VisualQualityProfile::Ultra,
            "the seed overrode a tier the player had chosen"
        );
        assert!(
            settings.video.quality.hardware_seeded,
            "the attempt must be recorded even when it declines to move anything, \
             or this player is re-examined on every launch"
        );
    }

    /// A fresh install with no file must still seed.
    #[test]
    fn a_fresh_install_with_no_settings_file_is_seeded() {
        let root = PersistenceRoot::isolated();
        assert!(
            !settings_path_under(&root.0).exists(),
            "an isolated root must start with no settings file"
        );

        let mut app = booted_app(root, wgpu::DeviceType::IntegratedGpu);
        app.update();

        let settings = app.world().resource::<UserSettings>();
        assert_eq!(
            settings.video.quality.profile,
            seed_profile_for_gpu(ambition_persistence::settings::DetectedGpuClass::Integrated),
        );
    }

    /// The migration reaches disk. `hardware_seeded` stops the seed from
    /// re-examining a player every boot only if the settings writer commits it:
    /// the seed writes the resource, and the `Update` writer persists it.
    #[test]
    fn the_seed_is_persisted_so_it_is_not_re_examined_next_boot() {
        let root = PersistenceRoot::isolated();
        let path = settings_path_under(&root.0);
        save_settings(&path, &UserSettings::default()).expect("fixture written");
        assert!(
            !ambition_persistence::settings::persistence::load_settings(&path)
                .video
                .quality
                .hardware_seeded,
            "the fixture on disk must start un-seeded"
        );

        let mut app = booted_app(root, wgpu::DeviceType::Cpu);
        app.update();

        let on_disk = ambition_persistence::settings::persistence::load_settings(&path);
        assert!(
            on_disk.video.quality.hardware_seeded,
            "the seed moved the live resource but never reached the file, so the \
             next boot re-examines this player and the flag is decorative"
        );
    }

    /// The seed reaches the resource the renderer reads, not just the settings
    /// it was written into. `sync_resolved_visual_quality` runs in `Update`,
    /// after every startup schedule, so the first frame renders at the seeded
    /// tier.
    #[test]
    fn the_first_frame_resolves_the_seeded_tier() {
        // The forced-profile env var wins over settings by design, which would
        // make this arm read the override instead of the seed.
        if std::env::var(ambition_persistence::settings::QUALITY_PROFILE_ENV).is_ok() {
            return;
        }
        let root = PersistenceRoot::isolated();
        let path = settings_path_under(&root.0);
        save_settings(&path, &UserSettings::default()).expect("fixture written");

        let mut app = booted_app(root, wgpu::DeviceType::Cpu);
        app.update();

        assert_eq!(
            app.world().resource::<ResolvedVisualQuality>().profile,
            seed_profile_for_gpu(ambition_persistence::settings::DetectedGpuClass::Cpu),
            "the seed moved the setting but the first frame still resolved the \
             un-seeded tier"
        );
    }
}
