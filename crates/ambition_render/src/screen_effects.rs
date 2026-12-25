//! Whole-screen post-processing effects for presentation cameras.
//!
//! The pass runs after the camera draws the world, samples the
//! rendered view texture, and writes a filtered fullscreen result to Bevy's
//! post-process destination. So the filters can distort scene UVs, split
//! colour channels, add scanlines, and change luminance, which an overlay
//! cannot.

use bevy::{
    prelude::*,
    render::{extract_component::ExtractComponent, render_resource::ShaderType},
};

use ambition_persistence::settings::{video::ColorblindMode, ScreenShaderSettings, UserSettings};

use crate::screen_pass::{view_in_target, ScreenPass, ScreenPassPlugin, ScreenPassStage, WHOLE_TARGET};

/// Presentation plugin for camera-local screen filters.
pub struct ScreenEffectsPlugin;

impl Plugin for ScreenEffectsPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shaders/screen_effects.wgsl");
        app.add_plugins(ScreenPassPlugin::<ScreenEffectSettings>::default())
            .add_systems(
                PostUpdate,
                sync_screen_effect_settings_from_video_settings.after(bevy::camera::CameraUpdateSystems),
            );
    }
}

impl ScreenPass for ScreenEffectSettings {
    const SHADER: &'static str = "embedded://ambition_render/shaders/screen_effects.wgsl";
    const STAGE: ScreenPassStage = ScreenPassStage::Filter;
}

/// GPU-facing component attached to cameras that should receive the screen
/// filter. Vec4 packing keeps the uniform layout WebGL2-friendly while exposing
/// enough independent parameters for diagnosing shader ingredients.
#[derive(Component, Clone, Copy, ExtractComponent, ShaderType)]
pub struct ScreenEffectSettings {
    /// x = global strength, y = elapsed seconds modulo one hour,
    /// z = film-grain frame rate, w = film-grain pixel size.
    pub control: Vec4,
    /// x = CRT strength, y = film-grain strength, z = robot-death strength,
    /// w = underwater strength. These are already multiplied by the global
    /// strength on the CPU, so zero means disabled.
    pub strengths: Vec4,
    /// x = CRT scanlines, y = CRT mask, z = CRT curvature, w = CRT bloom.
    pub crt: Vec4,
    /// x = film-grain luma bias, y = vignette strength, z = CRT chroma split,
    /// w = reserved.
    pub grain_and_vignette: Vec4,
    /// x = robot static, y = robot tear, z = robot desaturation,
    /// w = robot scanlines.
    pub robot: Vec4,
    /// x = underwater distortion, y = full-screen deep-dream strength, z = display progress, w = direction (+1 on, -1 off).
    pub underwater: Vec4,
    /// x = the colour-vision filter (`vision_filter`), 0 for none.
    pub vision: Vec4,
    /// Origin and size of the viewport as fractions of the render target.
    pub view: Vec4,
}

impl Default for ScreenEffectSettings {
    fn default() -> Self {
        Self::for_shader_settings(&ScreenShaderSettings::default(), 0.0)
    }
}

/// Marks a camera that may receive the screen filter.
///
/// Eligibility (this marker) and enrolment ([`ScreenEffectSettings`]) are
/// separate. The post-process plugin uses the presence of
/// [`ScreenEffectSettings`] as the enable: without it there is no pipeline,
/// no bind group, no pass, and no `post_process_write` ping-pong.
/// [`sync_screen_effect_settings_from_video_settings`] adds and removes the settings component,
/// and uses this marker to know which cameras to add it back to.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ScreenEffectCamera;

/// Whether this configuration would draw anything at all.
///
/// One definition, two readers: the packing below zeroes every strength when
/// it is false, and [`sync_screen_effect_settings_from_video_settings`] does not enrol the camera.
fn draws_anything(shaders: &ScreenShaderSettings) -> bool {
    shaders.any_effect_enabled() && shaders.strength.clamp(0.0, 1.0) > 0.001
}

impl ScreenEffectSettings {
    pub fn for_shader_settings(shaders: &ScreenShaderSettings, elapsed_secs: f32) -> Self {
        let global = shaders.strength.clamp(0.0, 1.0);
        let enabled = draws_anything(shaders);
        let active = |value: f32| {
            if enabled {
                value.clamp(0.0, 1.0) * global
            } else {
                0.0
            }
        };

        Self {
            control: Vec4::new(
                global,
                elapsed_secs.rem_euclid(3600.0),
                shaders.film_grain_fps.clamp(1.0, 60.0),
                shaders.film_grain_size.clamp(1.0, 8.0),
            ),
            strengths: Vec4::new(
                active(shaders.crt_strength),
                active(shaders.film_grain_strength),
                active(shaders.robot_death_strength),
                active(shaders.underwater_strength),
            ),
            crt: Vec4::new(
                shaders.crt_scanlines.clamp(0.0, 1.0),
                shaders.crt_mask.clamp(0.0, 1.0),
                shaders.crt_curvature.clamp(0.0, 1.0),
                shaders.crt_bloom.clamp(0.0, 1.0),
            ),
            grain_and_vignette: Vec4::new(
                shaders.film_grain_luma_bias.clamp(0.0, 1.0),
                active(shaders.vignette_strength),
                shaders.crt_chroma.clamp(0.0, 1.0),
                // Whether the main texture stores sRGB-encoded values: set per
                // camera from its `CompositingSpace` (`stores_srgb`).
                0.0,
            ),
            robot: Vec4::new(
                shaders.robot_static.clamp(0.0, 1.0),
                shaders.robot_tear.clamp(0.0, 1.0),
                shaders.robot_desaturate.clamp(0.0, 1.0),
                shaders.robot_scanlines.clamp(0.0, 1.0),
            ),
            underwater: Vec4::new(
                shaders.underwater_distortion.clamp(0.0, 1.0),
                active(shaders.deep_dream_strength),
                0.0,
                0.0,
            ),
            vision: Vec4::ZERO,
            view: WHOLE_TARGET,
        }
    }
}

/// The filter that `screen_effects.wgsl` runs for a colour-vision setting.
/// It is an aid and not an effect, so neither the strength slider nor the
/// quality tier turns it down.
fn vision_filter(mode: ColorblindMode) -> f32 {
    match mode {
        ColorblindMode::Off => 0.0,
        ColorblindMode::Protanopia => 1.0,
        ColorblindMode::Deuteranopia => 2.0,
        ColorblindMode::Tritanopia => 3.0,
        ColorblindMode::HighContrast => 4.0,
    }
}

/// Enrol every eligible camera in the filter while it draws something, and
/// take them back out when it does not.
///
/// The default configuration has every effect off. Removing
/// [`ScreenEffectSettings`] is Bevy's way to say a camera does not need the
/// material, so no fullscreen pass (read and write of the whole view texture)
/// runs for a filter that would return the source pixel.
///
/// Eligibility stays on [`ScreenEffectCamera`] when the effect turns off.
fn sync_screen_effect_settings_from_video_settings(
    mut commands: Commands,
    settings: Res<UserSettings>,
    quality: Option<Res<crate::quality::ResolvedVisualQuality>>,
    time: Res<Time>,
    active: Option<Res<ambition_cutscene::ActiveCutscene>>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    drivers: Query<(&ambition_characters::control::DrivingParticipant, Entity)>,
    views: Query<Option<&ambition_sim_view::ViewParticipant>, With<ambition_sim_view::LocalView>>,
    mut cameras: Query<
        (Entity, Option<&mut ScreenEffectSettings>, Option<&bevy::camera::CompositingSpace>, Option<&Camera>, Option<&ambition_sim_view::PresentsView>),
        With<ScreenEffectCamera>,
    >,
) {
    let mut shaders = settings.video.shaders.clone();
    // Scene effects use the flash preference. The filter strength only
    // controls the continuous video filters.
    let display_enabled = settings.video.flashes.multiplier() >= 1.0
        && quality.as_ref().is_none_or(|quality| quality.budget.shaders.screen_shader_scale > 0.001);
    if let Some(quality) = quality {
        shaders.strength = shaders
            .strength
            .min(quality.budget.shaders.screen_shader_scale);
    }
    let vision = vision_filter(settings.video.colorblind);
    let filters = draws_anything(&shaders) || vision > 0.0;
    let mut next = ScreenEffectSettings::for_shader_settings(&shaders, time.elapsed_secs());
    next.vision.x = vision;
    for (camera, current, space, view, output) in &mut cameras {
        let power = active.as_ref().filter(|_| display_enabled).and_then(|scenes| {
            scenes.iter().find_map(|scene| {
                let power = scene.presentation.display_power?;
                if scene.room.is_some() && views.iter().len() > 1 {
                    let participant = views.get(output?.0).ok()??;
                    let seat = scene.answering_seat(
                        drivers.iter().map(|(driver, body)| (driver.0, rooms.of(body).map(|at| at.ordinal()))),
                        ambition_characters::control::PlayerSlot::PRIMARY,
                    );
                    if participant.0 != seat {
                        return None;
                    }
                }
                Some(power)
            })
        });
        if (!filters && power.is_none()) || view.is_some_and(|view| !view.is_active) {
            if current.is_some() {
                commands.entity(camera).remove::<ScreenEffectSettings>();
            }
            continue;
        }
        let mut next = next;
        if let Some((on, progress)) = power {
            next.underwater.z = progress;
            next.underwater.w = if on { 1.0 } else { -1.0 };
        }
        next.grain_and_vignette.w = stores_srgb(space);
        next.view = view.map_or(WHOLE_TARGET, view_in_target);
        match current {
            Some(mut current) => *current = next,
            None => {
                commands.entity(camera).insert(next);
            }
        }
    }
}

/// `1.0` when a camera blending in `space` stores sRGB-encoded values in its
/// main texture (Bevy: an LDR camera in `CompositingSpace::Srgb` renders into
/// `Rgba8Unorm`), so the filter decodes what it reads.
fn stores_srgb(space: Option<&bevy::camera::CompositingSpace>) -> f32 {
    if space == Some(&bevy::camera::CompositingSpace::Srgb) {
        1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_transition_uses_its_own_clock_and_releases_the_camera() {
        use ambition_cutscene::{ActiveCutscene, CutsceneBeat, CutsceneRuntime, CutsceneScript};

        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<UserSettings>()
            .add_systems(Update, sync_screen_effect_settings_from_video_settings);
        let camera = app.world_mut().spawn(ScreenEffectCamera).id();
        let mut scene = CutsceneRuntime::new(CutsceneScript::new("loss", vec![
            CutsceneBeat::DisplayPower { on: false, seconds: 1.0 },
            CutsceneBeat::Wait { seconds: 1.0 },
        ]));
        let _ = scene.tick(0.25, false);
        app.insert_resource(ActiveCutscene::playing(scene.clone(), None));
        app.update();
        let effect = app.world().get::<ScreenEffectSettings>(camera).unwrap();
        assert_eq!(effect.underwater.z, 0.25);
        assert_eq!(effect.underwater.w, -1.0);
        let _ = scene.tick(0.75, false);
        assert_eq!(scene.presentation().fade_alpha, 1.0);
        app.insert_resource(ActiveCutscene::playing(scene, None));
        app.update();
        assert!(app.world().get::<ScreenEffectSettings>(camera).is_none());
    }

    /// A camera is enrolled in the filter only while something is turned up.
    ///
    /// Both directions matter. Bevy reads the presence of
    /// [`ScreenEffectSettings`], so absence saves the pass, and a remove-only
    /// system would lose the filter for the rest of the run. So the arms are
    /// off, on, off: the last is the retraction, and the middle proves it is
    /// recoverable.
    #[test]
    fn a_camera_is_enrolled_only_while_an_effect_is_turned_up() {
        fn enrolled(app: &mut App, camera: Entity) -> bool {
            app.world()
                .entity(camera)
                .contains::<ScreenEffectSettings>()
        }

        let mut app = App::new();
        app.init_resource::<Time>();
        app.init_resource::<UserSettings>();
        app.add_systems(Update, sync_screen_effect_settings_from_video_settings);
        let camera = app.world_mut().spawn(ScreenEffectCamera).id();

        // Off is the shipped default: every strength is zero.
        app.update();
        assert!(
            !enrolled(&mut app, camera),
            "the default settings turn no effect up, so the camera must not carry \
             the material component that makes Bevy run a fullscreen pass for it"
        );

        // On. Both gates: `strength` is the master slider and defaults to 0.0,
        // so raising `crt_strength` alone still draws nothing.
        {
            let mut settings = app.world_mut().resource_mut::<UserSettings>();
            settings.video.shaders.strength = 1.0;
            settings.video.shaders.crt_strength = 1.0;
        }
        app.update();
        assert!(
            enrolled(&mut app, camera),
            "a camera eligible for the filter must be enrolled once an effect is \
             turned up"
        );

        // Off again: the retraction. A remove-only or insert-only
        // implementation fails one of these arms.
        app.world_mut()
            .resource_mut::<UserSettings>()
            .video
            .shaders
            .crt_strength = 0.0;
        app.update();
        assert!(
            !enrolled(&mut app, camera),
            "turning the last effect back down must take the camera out of the \
             filter again, not leave a no-op pass running for the rest of the run"
        );
    }

    /// The colorblind setting reaches the filter with every effect off and on
    /// the tier that turns effects off, and leaves with the setting.
    #[test]
    fn a_colorblind_mode_filters_the_view_at_each_tier() {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<UserSettings>()
            .add_systems(Update, sync_screen_effect_settings_from_video_settings);
        let mut potato = crate::quality::ResolvedVisualQuality::default();
        potato.budget.shaders.screen_shader_scale = 0.0;
        app.insert_resource(potato);
        let camera = app.world_mut().spawn(ScreenEffectCamera).id();
        let mut seen = Vec::new();
        for mode in ColorblindMode::ALL {
            app.world_mut().resource_mut::<UserSettings>().video.colorblind = mode;
            app.update();
            let filter = app.world().get::<ScreenEffectSettings>(camera).map(|effect| effect.vision.x);
            assert_eq!(filter.is_none(), mode == ColorblindMode::Off, "{mode:?}");
            assert!(!seen.contains(&filter), "{mode:?} has the filter of another mode");
            seen.push(filter);
        }
    }

    /// A camera without the marker is never enrolled, however loud the settings.
    ///
    /// Without this, the test above would pass for a system that enrols every
    /// camera (HUD, cube, portal captures), which is a much more expensive bug.
    #[test]
    fn an_unmarked_camera_is_never_enrolled() {
        let mut app = App::new();
        app.init_resource::<Time>();
        app.init_resource::<UserSettings>();
        app.add_systems(Update, sync_screen_effect_settings_from_video_settings);
        let other = app.world_mut().spawn_empty().id();
        {
            let mut settings = app.world_mut().resource_mut::<UserSettings>();
            settings.video.shaders.strength = 1.0;
            settings.video.shaders.crt_strength = 1.0;
        }
        // Premise guard: without it this checks an absence the settings alone
        // would cause, and passes for any implementation.
        let marked = app.world_mut().spawn(ScreenEffectCamera).id();
        app.update();
        assert!(
            app.world()
                .entity(marked)
                .contains::<ScreenEffectSettings>(),
            "premise: these settings must enrol a marked camera, or the assertion \
             below is about nothing"
        );
        assert!(
            !app.world().entity(other).contains::<ScreenEffectSettings>(),
            "only a `ScreenEffectCamera` may be enrolled"
        );
    }

    /// The quality budget is part of the question, not a later adjustment.
    ///
    /// The Potato tier scales screen shaders to zero, and a camera whose effects
    /// are all scaled away needs no pass. Reading the settings alone would run a
    /// no-op shader on the weakest hardware.
    #[test]
    fn a_tier_that_scales_shaders_away_leaves_the_camera_out() {
        let mut app = App::new();
        app.init_resource::<Time>();
        app.init_resource::<UserSettings>();
        app.add_systems(Update, sync_screen_effect_settings_from_video_settings);
        let camera = app.world_mut().spawn(ScreenEffectCamera).id();
        {
            let mut settings = app.world_mut().resource_mut::<UserSettings>();
            settings.video.shaders.strength = 1.0;
            settings.video.shaders.crt_strength = 1.0;
        }
        // Premise guard: `strength` defaults to 0.0, so without raising the
        // settings this would credit the settings' absence to the tier.
        app.update();
        assert!(
            app.world()
                .entity(camera)
                .contains::<ScreenEffectSettings>(),
            "premise: these settings must enrol the camera before a tier can be \
             shown to take it back out"
        );

        let mut potato = crate::quality::ResolvedVisualQuality::default();
        potato.budget.shaders.screen_shader_scale = 0.0;
        app.insert_resource(potato);
        app.update();
        assert!(
            !app.world()
                .entity(camera)
                .contains::<ScreenEffectSettings>(),
            "the tier scaled every effect to nothing, so the pass must not run"
        );
    }
}
