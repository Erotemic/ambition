use super::shader_rows::{ShaderRow, ShaderStep, SHADER_ROWS};
use super::*;
use ambition_persistence::settings::video::{CameraZoomPreset, ScreenShaderSettings};
use ambition_persistence::settings::UserSettings;

/// Step `row`'s field by `dir` (`+1`/`-1`/confirm-as-up), clamped the same way
/// `ScreenShaderSettings::nudge_unit`/`nudge_range` do.
fn apply_shader_row(row: &ShaderRow, dir: i32, shaders: &mut ScreenShaderSettings) {
    let s = if dir < 0 { -1.0 } else { 1.0 };
    let value = (row.get)(shaders);
    let stepped = match row.step {
        ShaderStep::Unit(step) => (value + s * step).clamp(0.0, 1.0),
        ShaderStep::Range { min, max, step, .. } => (value + s * step).clamp(min, max),
    };
    (row.set)(shaders, stepped);
    if row.starts_effect && stepped > value && shaders.strength <= 0.001 {
        shaders.strength = 1.0;
    }
}

pub fn close_menu_option() -> SettingsOption {
    SettingsOption {
        id: SettingsOptionId::Close,
        label: "Close Menu".to_string(),
        value_label: String::new(),
        kind: SettingsOptionKind::Action,
        description: "Close this menu and return to the game.".to_string(),
    }
}

/// Apply a directional step to the option identified by `id`. `dir` is the
/// signed step direction: `+1` = next/increment/toggle-on-press, `-1` =
/// prev/decrement, `0` = confirm/activate (toggles flip, cycles advance,
/// sliders step up). Only mutates [`UserSettings`]; persistence is automatic
/// via change detection. Returns `true` if the option was [`SettingsOptionId::Close`]
/// so the caller can fold the menu shut (the only outcome a renderer can't
/// express by re-reading the model).
pub fn apply_settings_option(id: SettingsOptionId, dir: i32, settings: &mut UserSettings) -> bool {
    use ambition_persistence::host::windowing::DisplayModeKind;
    use ambition_persistence::settings::controls::{
        BurstInputMode, ControllerProfileId, MenuTapMode, RightStickMode,
    };
    use ambition_persistence::settings::gameplay::Difficulty;
    use ambition_persistence::settings::video::{
        CameraAspectPolicy, CameraFramingPreset, ColorblindMode, FlashIntensity,
        LocalViewLayout, PortalWindowLook,
        SerializableDisplayMode, VisualQualityProfile,
    };

    // Cycle helper: dir<0 -> prev, otherwise next (confirm advances like next).
    macro_rules! cyc {
        ($field:expr, $ty:ty) => {{
            $field = if dir < 0 {
                <$ty>::prev($field)
            } else {
                <$ty>::next($field)
            };
        }};
    }
    // Toggle helper: any press/step flips the bool.
    macro_rules! tog {
        ($field:expr) => {{
            $field = !$field;
        }};
    }
    // Slider step magnitude with the option's own step; dir 0 nudges up.
    let s = if dir < 0 { -1.0 } else { 1.0 };

    match id {
        SettingsOptionId::DisplayMode => {
            let cur = DisplayModeKind::from(settings.video.display_mode);
            let next = if dir < 0 {
                ambition_persistence::host::windowing::prev_display_mode(cur)
            } else {
                ambition_persistence::host::windowing::next_display_mode(cur)
            };
            settings.video.display_mode = SerializableDisplayMode::from(next);
        }
        SettingsOptionId::CameraZoom => cyc!(settings.video.camera_zoom, CameraZoomPreset),
        SettingsOptionId::CameraAspect => cyc!(settings.video.camera_aspect, CameraAspectPolicy),
        SettingsOptionId::CameraFraming => {
            cyc!(settings.video.camera_framing, CameraFramingPreset)
        }
        SettingsOptionId::ViewShape => VideoMenuOption::ViewShape.adjust(&mut settings.video, dir),
        SettingsOptionId::LocalViewLayout => cyc!(settings.video.local_view_layout, LocalViewLayout),
        SettingsOptionId::Flashes => cyc!(settings.video.flashes, FlashIntensity),
        SettingsOptionId::PortalWindows => cyc!(settings.video.portal_windows, PortalWindowLook),
        SettingsOptionId::Colorblind => cyc!(settings.video.colorblind, ColorblindMode),
        SettingsOptionId::ShowFps => tog!(settings.video.show_fps),
        SettingsOptionId::FramePacing => VideoMenuOption::FramePacing.adjust(&mut settings.video, dir),
        SettingsOptionId::Vsync => VideoMenuOption::Vsync.adjust(&mut settings.video, dir),
        SettingsOptionId::RainOnCharacters => {
            use ambition_persistence::settings::RainOnBodies;
            let rain = &mut settings.video.quality.custom.rain_on_bodies;
            *rain = match rain {
                RainOnBodies::Off => RainOnBodies::Drawn,
                RainOnBodies::Drawn => RainOnBodies::Off,
            };
        }
        SettingsOptionId::VisualQuality => {
            cyc!(settings.video.quality.profile, VisualQualityProfile)
        }

        // Shaders: every row's (field, step, min/max) lives once in SHADER_ROWS,
        // read by both this dispatch and `build.rs`. This arm still names every
        // `SettingsOptionId::Shader*` variant explicitly, so a new variant not
        // added here is a non-exhaustive-match compile error.
        id @ (SettingsOptionId::ShaderStrength
        | SettingsOptionId::ShaderCrtStrength
        | SettingsOptionId::ShaderCrtScanlines
        | SettingsOptionId::ShaderCrtMask
        | SettingsOptionId::ShaderCrtCurvature
        | SettingsOptionId::ShaderCrtBloom
        | SettingsOptionId::ShaderCrtChroma
        | SettingsOptionId::ShaderFilmGrainStrength
        | SettingsOptionId::ShaderFilmGrainSize
        | SettingsOptionId::ShaderFilmGrainFps
        | SettingsOptionId::ShaderFilmGrainLumaBias
        | SettingsOptionId::ShaderRobotDeathStrength
        | SettingsOptionId::ShaderRobotStatic
        | SettingsOptionId::ShaderRobotTear
        | SettingsOptionId::ShaderRobotDesaturate
        | SettingsOptionId::ShaderRobotScanlines
        | SettingsOptionId::ShaderUnderwaterStrength
        | SettingsOptionId::ShaderUnderwaterDistortion
        | SettingsOptionId::ShaderDeepDreamStrength
        | SettingsOptionId::ShaderVignetteStrength) => {
            let row = SHADER_ROWS
                .iter()
                .find(|r| r.id == id)
                .unwrap_or_else(|| panic!("{id:?} missing from SHADER_ROWS"));
            apply_shader_row(row, dir, &mut settings.video.shaders);
        }

        SettingsOptionId::MasterVolume => {
            settings.audio.nudge_master(s * AudioSettings::VOLUME_STEP)
        }
        SettingsOptionId::MusicVolume => settings.audio.nudge_music(s * AudioSettings::VOLUME_STEP),
        SettingsOptionId::SfxVolume => settings.audio.nudge_sfx(s * AudioSettings::VOLUME_STEP),
        SettingsOptionId::Mute => settings.audio.toggle_mute(),
        SettingsOptionId::SfxVariation => tog!(settings.audio.sfx_variation),

        SettingsOptionId::KeyboardPreset => {
            // Cycle the preset index modulo the fixed preset count, matching the
            // pause menu's `keyboard_preset_count`-driven wrap (count is always
            // `KeyboardPreset::presets().len()`).
            let len = ambition_input::PresetId::ALL.len();
            if len != 0 {
                let cur = settings.controls.keyboard_preset_index;
                settings.controls.keyboard_preset_index = if dir < 0 {
                    (cur + len - 1) % len
                } else {
                    (cur + 1) % len
                };
            }
        }
        SettingsOptionId::ControllerProfile => {
            cyc!(settings.controls.controller_profile, ControllerProfileId)
        }
        SettingsOptionId::LeftStickDeadzone => {
            settings.controls.left_stick_deadzone =
                (settings.controls.left_stick_deadzone + s * 0.02).clamp(0.0, 0.6);
        }
        SettingsOptionId::RightStickDeadzone => {
            settings.controls.right_stick_deadzone =
                (settings.controls.right_stick_deadzone + s * 0.02).clamp(0.0, 0.6);
        }
        SettingsOptionId::TriggerPress => {
            settings.controls.trigger_press_threshold =
                (settings.controls.trigger_press_threshold + s * 0.05).clamp(0.05, 1.0);
            settings.controls.clamp_all();
        }
        SettingsOptionId::TriggerRelease => {
            settings.controls.trigger_release_threshold =
                (settings.controls.trigger_release_threshold + s * 0.05).clamp(0.0, 0.95);
            settings.controls.clamp_all();
        }
        SettingsOptionId::DpadMenuNav => tog!(settings.controls.dpad_menu_navigation),
        SettingsOptionId::InvertAimY => tog!(settings.controls.invert_aim_y),
        SettingsOptionId::TapJump => tog!(settings.controls.tap_jump),
        SettingsOptionId::FlickSmash => tog!(settings.controls.flick_smash),
        SettingsOptionId::BurstInputMode => {
            cyc!(settings.controls.burst_input_mode, BurstInputMode)
        }
        SettingsOptionId::RightStickMode => {
            cyc!(settings.controls.right_stick_mode, RightStickMode)
        }
        SettingsOptionId::ControlHints => tog!(settings.controls.control_hints),
        SettingsOptionId::TouchControls => tog!(settings.controls.touch_controls_visible),
        SettingsOptionId::ToggleGamepadButton => {
            cyc!(settings.controls.toggle_gamepad_button, ambition_persistence::settings::controls::ToggleGamepadButton)
        }
        SettingsOptionId::TouchLeftScale => {
            use ambition_persistence::settings::controls::{TOUCH_SCALE_MIN, TOUCH_SCALE_MAX, TOUCH_SCALE_STEP};
            settings.controls.touch_left_scale = (settings.controls.touch_left_scale + s * TOUCH_SCALE_STEP)
                .clamp(TOUCH_SCALE_MIN, TOUCH_SCALE_MAX);
        }
        SettingsOptionId::TouchRightScale => {
            use ambition_persistence::settings::controls::{TOUCH_SCALE_MIN, TOUCH_SCALE_MAX, TOUCH_SCALE_STEP};
            settings.controls.touch_right_scale = (settings.controls.touch_right_scale + s * TOUCH_SCALE_STEP)
                .clamp(TOUCH_SCALE_MIN, TOUCH_SCALE_MAX);
        }
        SettingsOptionId::MenuTapMode => cyc!(settings.controls.menu_tap_mode, MenuTapMode),
        SettingsOptionId::ResetControlFiltering => {
            // Confirm-only (dir 0): a stray prev/next nudge must NOT wipe the
            // user's filtering, matching the pause menu's Confirm-gated arm.
            if dir == 0 {
                settings.controls.reset_filtering_to_defaults();
            }
        }

        SettingsOptionId::Difficulty => cyc!(settings.gameplay.difficulty, Difficulty),
        SettingsOptionId::Assist => {
            settings.gameplay.assist = settings.gameplay.assist.toggle();
        }
        SettingsOptionId::PlayerDamage => settings.gameplay.nudge_player_damage(
            s * ambition_persistence::settings::gameplay::GameplaySettings::DAMAGE_STEP,
        ),
        SettingsOptionId::DebugHud => tog!(settings.gameplay.debug_hud_visible),
        SettingsOptionId::QuestHud => tog!(settings.gameplay.quest_hud_visible),
        SettingsOptionId::TraceAutoDump => tog!(settings.gameplay.trace_auto_dump),
        SettingsOptionId::PauseInputUnfocused => {
            tog!(settings.gameplay.pause_input_when_unfocused)
        }
        SettingsOptionId::AcceptLocalJoins => tog!(settings.gameplay.accept_local_joins),
        SettingsOptionId::CoopFriendlyFire => tog!(settings.gameplay.coop_friendly_fire),
        SettingsOptionId::CoopRespawnBesidePartner => tog!(settings.gameplay.coop_respawn_beside_partner),
        SettingsOptionId::PartyTravel => {
            use ambition_persistence::settings::gameplay::PartyTravelMode;
            cyc!(settings.gameplay.party_travel, PartyTravelMode)
        }
        SettingsOptionId::PartyReturn => tog!(settings.gameplay.party_return),
        SettingsOptionId::CoopPreset => {
            use ambition_persistence::settings::gameplay::PartyTravelMode;
            use ambition_persistence::settings::video::LocalViewLayout;
            let favored = settings.video.local_view_layout == LocalViewLayout::FollowLeader
                && settings.gameplay.party_travel == PartyTravelMode::Leader && settings.gameplay.party_return;
            settings.video.local_view_layout = if favored { LocalViewLayout::Adaptive } else { LocalViewLayout::FollowLeader };
            settings.gameplay.party_travel = if favored { PartyTravelMode::Independent } else { PartyTravelMode::Leader };
            settings.gameplay.party_return = !favored;
        }
        SettingsOptionId::MovementFrameMode => settings.gameplay.cycle_movement_frame_mode(dir),
        SettingsOptionId::AimFrameMode => settings.gameplay.cycle_aim_frame_mode(dir),
        SettingsOptionId::CameraReferenceFrame => {
            settings.gameplay.cycle_camera_reference_frame(dir)
        }

        SettingsOptionId::Close => return true,
    }
    false
}
