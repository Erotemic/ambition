//! Shared settings-menu intermediate representation (IR).
//!
//! [`SettingsMenuModel`] is the single, renderer-agnostic description of the
//! settings UI: a list of categories (Video / Audio / Controls / Gameplay),
//! each holding a list of options with a *live* value label and a [`kind`]
//! that tells a renderer how to draw the control (toggle / cycle / slider /
//! action). It is built once from [`UserSettings`] via [`settings_menu_model`]
//! and mutated through [`apply_settings_option`].
//!
//! [`kind`]: SettingsOption::kind
//!
//! Every settings renderer reads this model, keeping option identity, values,
//! and behavior shared across presentation surfaces.
//!
//! ## Persistence
//!
//! [`apply_settings_option`] only mutates [`UserSettings`]; it never touches
//! disk. The existing `save_settings_on_change` system persists `settings.ron`
//! whenever the resource changes, so mutating it is the whole job. The mutate
//! helpers (`audio.nudge_*`, `CameraZoomPreset::next`/`prev`, the bool toggles)
//! are reused verbatim — this module adds no parallel persistence path.

use ambition_persistence::settings::audio::AudioSettings;

/// Stable identity of a settings category. `Copy` so it can ride inside a
/// renderer's selection cursor / dispatched action without allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsCategoryId {
    /// Display, camera, and effects settings. The renderers can place the
    /// shader controls on a separate page under Video.
    Video,
    Audio,
    Controls,
    Gameplay,
}

impl SettingsCategoryId {
    /// Every category, in display order.
    pub const ALL: [Self; 4] = [Self::Video, Self::Audio, Self::Controls, Self::Gameplay];

    /// Display name, matching `SettingsPage::title` in the pause menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Controls => "Controls",
            Self::Gameplay => "Gameplay",
        }
    }

    /// One-line category description (shown when a category row is focused).
    pub fn description(self) -> &'static str {
        match self {
            Self::Video => "Display mode, camera, flashes, colorblind, FPS, shaders.",
            Self::Audio => "Master / music / SFX volume and mute.",
            Self::Controls => "Sticks, triggers, burst, touch, and menu input.",
            Self::Gameplay => "Difficulty, assist, damage, and HUD overlays.",
        }
    }
}

/// Stable identity of a single settings option. `Copy` so it rides inside a
/// renderer's cursor / dispatched action. Each id maps to exactly one field
/// (or pair of fields) of [`UserSettings`], plus the [`SettingsOptionId::Close`]
/// pseudo-option that closes the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsOptionId {
    // Video.
    DisplayMode,
    CameraZoom,
    CameraAspect,
    CameraFraming,
    LocalViewLayout,
    ViewShape,
    Flashes,
    PortalWindows,
    Colorblind,
    ShowFps,
    FramePacing,
    Vsync,
    VisualQuality,
    RainOnCharacters,
    // Shaders (the whole `Video > Shaders` subpage from the pause menu).
    ShaderStrength,
    ShaderCrtStrength,
    ShaderCrtScanlines,
    ShaderCrtMask,
    ShaderCrtCurvature,
    ShaderCrtBloom,
    ShaderCrtChroma,
    ShaderFilmGrainStrength,
    ShaderFilmGrainSize,
    ShaderFilmGrainFps,
    ShaderFilmGrainLumaBias,
    ShaderRobotDeathStrength,
    ShaderRobotStatic,
    ShaderRobotTear,
    ShaderRobotDesaturate,
    ShaderRobotScanlines,
    ShaderUnderwaterStrength,
    ShaderUnderwaterDistortion,
    ShaderDeepDreamStrength,
    ShaderVignetteStrength,
    // Audio.
    MasterVolume,
    MusicVolume,
    SfxVolume,
    Mute,
    SfxVariation,
    // Controls.
    KeyboardPreset,
    ControllerProfile,
    LeftStickDeadzone,
    RightStickDeadzone,
    TriggerPress,
    TriggerRelease,
    DpadMenuNav,
    InvertAimY,
    TapJump,
    FlickSmash,
    BurstInputMode,
    RightStickMode,
    ControlHints,
    TouchControls,
    ToggleGamepadButton,
    TouchLeftScale,
    TouchRightScale,
    MenuTapMode,
    ResetControlFiltering,
    // Gameplay.
    Difficulty,
    Assist,
    PlayerDamage,
    DebugHud,
    QuestHud,
    TraceAutoDump,
    /// Suppress gameplay + menu input while the OS window is unfocused (opt-in
    /// guard against background input bleed). Default OFF.
    PauseInputUnfocused,
    /// Whether a second local player may join (Q153). Default OFF.
    AcceptLocalJoins,
    /// Damage between controlled allies in the next Ambition session.
    CoopFriendlyFire,
    /// A fallen co-op participant comes back beside a living partner in the
    /// next Ambition session.
    CoopRespawnBesidePartner,
    PartyTravel,
    PartyReturn,
    CoopPreset,
    /// How raw LOCOMOTION input maps onto the controlled body's local frame
    /// (`Hybrid` body-relative assist vs `Screen` screen-directed). Flows into
    /// `MovementTuning::movement_frame_mode`.
    MovementFrameMode,
    /// How raw PRECISION-AIM input (blink steer, ranged/held aim) maps onto the
    /// controlled body's local frame. Independent of [`Self::MovementFrameMode`];
    /// defaults to screen-directed.
    AimFrameMode,
    ///  it also decides what the sticks mean: a player-relative view collapses
    /// [`Self::MovementFrameMode`] and [`Self::AimFrameMode`] onto body-relative,
    /// which is why both read as inactive while it is on.
    CameraReferenceFrame,
    // Menu-level action (not under any category).
    Close,
}

impl SettingsOptionId {
    /// Every option id that exists.
    ///
    /// `apply.rs` matches this enum exhaustively, so each option must say what it
    /// does. `build.rs` pushes rows explicitly, so a wired option could appear on
    /// no screen; `every_settings_option_id_reaches_a_screen` walks this list to
    /// catch that.
    ///
    /// This array is hand-kept. `scripts/checks/check_enum_all_constants_are_complete.py`
    /// checks it against the enum.
    /// alone would go stale silently.
    pub const ALL: [Self; 75] = [
        Self::AcceptLocalJoins,
        Self::CoopFriendlyFire,
        Self::CoopRespawnBesidePartner,
        Self::PartyTravel,
        Self::PartyReturn,
        Self::CoopPreset,
        Self::AimFrameMode,
        Self::Assist,
        Self::BurstInputMode,
        Self::CameraAspect,
        Self::CameraFraming,
        Self::CameraReferenceFrame,
        Self::CameraZoom,
        Self::Close,
        Self::Colorblind,
        Self::ControllerProfile,
        Self::DebugHud,
        Self::Difficulty,
        Self::DisplayMode,
        Self::DpadMenuNav,
        Self::Flashes,
        Self::FlickSmash,
        Self::FramePacing,
        Self::InvertAimY,
        Self::TapJump,
        Self::KeyboardPreset,
        Self::LeftStickDeadzone,
        Self::LocalViewLayout,
        Self::MasterVolume,
        Self::MenuTapMode,
        Self::MovementFrameMode,
        Self::MusicVolume,
        Self::Mute,
        Self::PauseInputUnfocused,
        Self::PlayerDamage,
        Self::PortalWindows,
        Self::QuestHud,
        Self::ResetControlFiltering,
        Self::RightStickDeadzone,
        Self::RightStickMode,
        Self::SfxVariation,
        Self::SfxVolume,
        Self::ShaderCrtBloom,
        Self::ShaderCrtChroma,
        Self::ShaderCrtCurvature,
        Self::ShaderCrtMask,
        Self::ShaderCrtScanlines,
        Self::ShaderCrtStrength,
        Self::ShaderDeepDreamStrength,
        Self::ShaderFilmGrainFps,
        Self::ShaderFilmGrainLumaBias,
        Self::ShaderFilmGrainSize,
        Self::ShaderFilmGrainStrength,
        Self::ShaderRobotDeathStrength,
        Self::ShaderRobotDesaturate,
        Self::ShaderRobotScanlines,
        Self::ShaderRobotStatic,
        Self::ShaderRobotTear,
        Self::ShaderStrength,
        Self::ShaderUnderwaterDistortion,
        Self::ShaderUnderwaterStrength,
        Self::ShaderVignetteStrength,
        Self::ShowFps,
        Self::ToggleGamepadButton,
        Self::ControlHints,
        Self::TouchControls,
        Self::TouchLeftScale,
        Self::TouchRightScale,
        Self::TraceAutoDump,
        Self::TriggerPress,
        Self::TriggerRelease,
        Self::ViewShape,
        Self::VisualQuality,
        Self::RainOnCharacters,
        Self::Vsync,
    ];
}

/// How a renderer should draw an option's control and what a directional step
/// means for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingsOptionKind {
    /// A two-state on/off switch. The bool is the *current* state.
    Toggle(bool),
    /// A discrete enum cycled with prev/next. `index`/`count` describe the
    /// current position for a renderer that wants to draw a dot strip.
    Cycle { index: usize, count: usize },
    /// A continuous value normalised to `[min, max]` stepped by `step`.
    Slider {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
    },
    /// A momentary action (Close Menu / Back). No value.
    Action,
}

/// One option row in the IR: its identity, label, live value label, control
/// kind, and a one-line description.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsOption {
    pub id: SettingsOptionId,
    pub label: String,
    pub value_label: String,
    pub kind: SettingsOptionKind,
    pub description: String,
}

/// One category and its options.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsCategory {
    pub id: SettingsCategoryId,
    pub label: String,
    pub options: Vec<SettingsOption>,
}

/// The whole settings UI as data. Build it with [`settings_menu_model`].
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsMenuModel {
    pub categories: Vec<SettingsCategory>,
}

impl SettingsMenuModel {
    /// The category with the given id, if present.
    pub fn category(&self, id: SettingsCategoryId) -> Option<&SettingsCategory> {
        self.categories.iter().find(|c| c.id == id)
    }
}

pub(super) fn on_off(value: bool) -> &'static str {
    if value {
        "ON"
    } else {
        "OFF"
    }
}

pub(super) fn toggle(
    id: SettingsOptionId,
    label: &str,
    value: bool,
    description: &str,
) -> SettingsOption {
    SettingsOption {
        id,
        label: label.to_string(),
        value_label: on_off(value).to_string(),
        kind: SettingsOptionKind::Toggle(value),
        description: description.to_string(),
    }
}

pub(super) fn cycle(
    id: SettingsOptionId,
    label: &str,
    value_label: &str,
    index: usize,
    count: usize,
    description: &str,
) -> SettingsOption {
    SettingsOption {
        id,
        label: label.to_string(),
        value_label: value_label.to_string(),
        kind: SettingsOptionKind::Cycle { index, count },
        description: description.to_string(),
    }
}

pub(super) fn slider(
    id: SettingsOptionId,
    label: &str,
    value: f32,
    min: f32,
    max: f32,
    step: f32,
    value_label: String,
    description: &str,
) -> SettingsOption {
    SettingsOption {
        id,
        label: label.to_string(),
        value_label,
        kind: SettingsOptionKind::Slider {
            value,
            min,
            max,
            step,
        },
        description: description.to_string(),
    }
}

pub(super) fn percent_label(value: f32) -> String {
    format!("{}%", AudioSettings::percent(value))
}

/// `"NN%"` for a shader unit value, using the shader-specific percent rounding
/// (`ScreenShaderSettings::percent`, distinct from the audio one) so the IR's
/// value label is byte-identical to the pause menu's `format_shader_percent`.
pub(super) fn shader_percent_label(value: f32) -> String {
    format!(
        "{}%",
        ambition_persistence::settings::video::ScreenShaderSettings::percent(value)
    )
}

/// A 0..=1 shader-strength slider using the shared percent label and clamped step.
pub(super) fn shader_unit_slider(
    id: SettingsOptionId,
    label: &str,
    value: f32,
    step: f32,
    description: &str,
) -> SettingsOption {
    slider(
        id,
        label,
        value,
        0.0,
        1.0,
        step,
        shader_percent_label(value),
        description,
    )
}

/// Position of `value` within `all` (defaulting to 0 if missing), for the
/// `Cycle { index, count }` dot strip.
pub(super) fn enum_index<T: PartialEq + Copy>(all: &[T], value: T) -> (usize, usize) {
    (all.iter().position(|v| *v == value).unwrap_or(0), all.len())
}

mod apply;
mod build;
mod shader_rows;
mod video;

#[cfg(test)]
mod tests;

pub use apply::{apply_settings_option, close_menu_option};
pub use build::settings_menu_model;
pub use video::VideoMenuOption;

/// The shader options in the order defined by their controls.
pub(crate) fn shader_option_ids() -> impl Iterator<Item = SettingsOptionId> {
    shader_rows::SHADER_ROWS.iter().map(|row| row.id)
}
