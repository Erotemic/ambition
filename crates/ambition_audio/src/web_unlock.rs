//! The host reports the browser audio state. Native devices need no gesture.

use bevy::input::touch::Touches;
use bevy::input::ButtonInput;
use bevy::log::info;
use bevy::prelude::{App, KeyCode, MouseButton, Plugin, Res, ResMut, Resource, Startup, Update};

pub const AUDIO_LOG_TARGET: &str = "ambition_platformer2d::audio";

/// The browser supplies the device state and user choices in PreUpdate.
/// The first room reports pending assets during loading.
#[derive(Resource, Default)]
pub struct BrowserAudioStartup {
    pub running: bool,
    pub retry: bool,
    pub skip_music: bool,
    pub skip_effects: bool,
    pub waiting: bool,
    pub bank_pending: bool,
    pub music_pending: bool,
    pub failed: bool,
}

/// Playback can start when the device is ready.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct AudioUnlockState {
    pub unlocked: bool,
    /// Number of `Update` frames observed since startup. Lets the
    /// "we never saw a gesture" warning fire at a sensible moment
    /// without spamming.
    pub frames_since_startup: u64,
}

pub struct WebAudioUnlockPlugin;

impl Plugin for WebAudioUnlockPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AudioUnlockState>()
            .add_systems(Startup, (log_initial_lock_status, prime_unlock_for_native))
            .add_systems(Update, observe_unlock_gesture);
    }
}

fn log_initial_lock_status() {
    #[cfg(target_arch = "wasm32")]
    {
        info!(
            target: AUDIO_LOG_TARGET,
            "ambition audio: kira plugin installed; AudioContext is suspended until \
             first user gesture (click / key / touch). The JS shim in web/index.html \
             resumes the context on gesture and logs `[ambition-audio] resume() ...`."
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        info!(
            target: AUDIO_LOG_TARGET,
            "ambition audio: kira plugin installed (native backend; no gesture gate)."
        );
    }
}

/// Native backends require no gesture, so publish readiness during startup.
fn prime_unlock_for_native(
    // Written only by the native arm below; the wasm build waits for a real
    // gesture instead, so there the binding is read-only.
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))] mut state: ResMut<AudioUnlockState>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        state.unlocked = true;
    }
    #[cfg(target_arch = "wasm32")]
    {
        // Wasm path: stay locked until `observe_unlock_gesture` sees
        // a real input. `state` is intentionally untouched here.
        let _ = state;
    }
}

/// Hosts without a device report use the first input event.
fn observe_unlock_gesture(
    browser: Option<Res<BrowserAudioStartup>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut state: ResMut<AudioUnlockState>,
) {
    state.frames_since_startup = state.frames_since_startup.saturating_add(1);
    if let Some(browser) = browser {
        state.unlocked = browser.running;
        return;
    }
    if state.unlocked {
        return;
    }
    let gesture = keys.get_just_pressed().next().is_some()
        || mouse.get_just_pressed().next().is_some()
        || touches.iter_just_pressed().next().is_some();
    if gesture {
        info!(
            target: AUDIO_LOG_TARGET,
            "ambition audio: first user gesture observed; flagging AudioUnlockState. \
             Music + SFX startup will now fire."
        );
        state.unlocked = true;
    }
}
