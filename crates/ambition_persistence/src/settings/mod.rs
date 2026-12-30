//! User-facing persisted settings data.
//!
//! This module owns typed, serializable settings. Menu/page/rendering IR lives
//! above this crate and mutates these shapes through explicit helpers.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub mod audio;
// The input-domain config (deadzones / trigger hysteresis / burst mode /
// controller + keyboard-preset vocabulary) lives in the `ambition_input` crate.
pub use ambition_input::settings as controls;
pub mod gameplay;
pub mod persistence;
pub mod platform_paths;
pub mod video;

pub use audio::AudioSettings;
pub use controls::{
    update_trigger_edge, BurstInputMode, ControlSettings, GameplayEdgeState, MenuPointerPress,
    MenuTapMode, RightStickMode, TriggerEdgeState,
};
pub use gameplay::{AssistMode, GameplaySettings};
pub use video::{
    FlashIntensity,
    profile_override_from_env, seed_profile_for_gpu, ActorGlowQuality, RainOnBodies, BackgroundTextureBudget, DarknessQuality, CameraAspectPolicy, GlowBudget,
    DetectedGpuClass, GameplayViewShape, ParallaxBudget, ParticleBudget, ParticleDetail, PortalCaptureBudget, RasterBudget,
    ResolvedVisualQuality, ScreenShaderSettings, ShaderBudget, SpriteTextureBudget,
    TextureResolutionScale, VideoSettings, VisualQualityBudget, VisualQualityProfile,
    VisualQualitySettings, MAX_SCALE_FACTOR_ENV, MSAA_ENV, QUALITY_PROFILE_ENV,
};

#[cfg(test)]
pub(crate) use gameplay::Difficulty;

/// Aggregate user settings resource.
#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct UserSettings {
    #[serde(default)]
    pub map_stars: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub video: VideoSettings,
    #[serde(default)]
    pub audio: AudioSettings,
    #[serde(default)]
    pub controls: ControlSettings,
    #[serde(default)]
    pub gameplay: GameplaySettings,
    /// What the player chose for each presentation item, by catalog ID. An
    /// item with no entry has its authored initial state.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    presentation_item_choices: BTreeMap<String, ToggleState>,
}

/// The state of a thing the player turns on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToggleState {
    On,
    Off,
}

impl ToggleState {
    pub fn is_on(self) -> bool {
        self == Self::On
    }

    /// The other state.
    pub fn flipped(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }
}

impl UserSettings {
    /// The state the player chose for a presentation item, if they chose one.
    /// The item catalog's `toggle_state` gives the state in effect.
    pub fn presentation_item_choice(&self, id: &str) -> Option<ToggleState> {
        self.presentation_item_choices.get(id).copied()
    }

    /// Record the state the player chose for a presentation item.
    pub fn choose_presentation_item(&mut self, id: &str, state: ToggleState) {
        self.presentation_item_choices.insert(id.to_owned(), state);
    }

    /// Re-clamp every value into its valid range. Useful right after
    /// loading from disk in case the file was hand-edited.
    pub fn clamp_all(&mut self) {
        self.video.clamp_all();
        self.audio.clamp_all();
        self.controls.clamp_all();
        self.gameplay.clamp_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_settings_serde_round_trip() {
        let mut s = UserSettings::default();
        let old_settings = serde_json::to_string(&s).expect("serialize");
        let defaults: UserSettings = serde_json::from_str(&old_settings).expect("deserialize");
        assert_eq!(defaults.presentation_item_choice("lantern"), None);

        s.choose_presentation_item("lantern", ToggleState::Off);
        s.choose_presentation_item("metaldetector", ToggleState::On);
        let serialized = serde_json::to_string(&s).expect("serialize");
        let restored: UserSettings = serde_json::from_str(&serialized).expect("deserialize");
        assert_eq!(s, restored);
        assert_eq!(restored.presentation_item_choice("lantern"), Some(ToggleState::Off));
        assert_eq!(restored.presentation_item_choice("metaldetector"), Some(ToggleState::On));
    }

    #[test]
    fn a_binding_override_survives_the_settings_file() {
        // A remap that does not persist is not a remap. This is the whole
        // reason `ambition_input` depends on `bevy_input` with its `serialize`
        // feature: `KeyCode` and `GamepadButton` go to disk as themselves,
        // rather than through a name table that could drift from the enum.
        use bevy::prelude::{GamepadButton, KeyCode};

        let mut s = UserSettings::default();
        s.controls
            .set_binding_override(ambition_input::BindingOverride::key("Jump", KeyCode::KeyJ));
        s.controls
            .set_binding_override(ambition_input::BindingOverride::button(
                "Special",
                GamepadButton::North,
            ));
        let restored: UserSettings =
            serde_json::from_str(&serde_json::to_string(&s).expect("serialize"))
                .expect("deserialize");
        assert_eq!(
            restored.controls.binding_overrides,
            s.controls.binding_overrides
        );
    }
    #[test]
    fn touch_sizes_persist_and_old_settings_keep_the_default_sizes() {
        let mut settings = UserSettings::default();
        settings.controls.touch_left_scale = 1.7;
        settings.controls.touch_right_scale = 2.3;
        let mut stored = serde_json::to_value(&settings).unwrap();
        assert_eq!(serde_json::from_value::<UserSettings>(stored.clone()).unwrap(), settings);
        let controls = stored["controls"].as_object_mut().unwrap();
        controls.remove("touch_left_scale");
        controls.remove("touch_right_scale");
        let restored: UserSettings = serde_json::from_value(stored).unwrap();
        assert_eq!(restored.controls.touch_left_scale, UserSettings::default().controls.touch_left_scale);
        assert_eq!(restored.controls.touch_right_scale, UserSettings::default().controls.touch_right_scale);
    }

}
