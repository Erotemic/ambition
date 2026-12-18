//! The table's prompts in Ambition: the pictures of the player's own keys
//! and pad buttons.
//!
//! The table's bindings ([`PokerBindings`]) say which key and which pad
//! button press each control. This names them for the device that the
//! player holds now, as every other prompt in the game does: a key's
//! picture on a keyboard, the pad's own button on a pad (Circle on a
//! DualSense, the mirrored A on a Switch pad), and no hint on a touch
//! screen, where each button is its own prompt.

use ambition_platformer2d::input::{ActiveDevice, NamedControl, ParticipantId, PhysicalControl, SeatActiveDevices};
use ambition_platformer2d::render::control_glyphs::ControlGlyphImages;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy_poker::ui::Control;
use bevy_poker::{ControlPrompts, PokerBindings, PokerSession, Press, Prompt};

/// The seat that plays the table's human seat. The table has one, and the
/// primary seat opens it (from the launcher or a story).
const PLAYER: ParticipantId = ParticipantId::PRIMARY;

/// Each control's first key (or pad button, on a pad) as `device` names it,
/// and whether it is a hold. Empty for touch.
fn named(bindings: &PokerBindings, device: ActiveDevice) -> HashMap<Control, (NamedControl, bool)> {
    let mut named = HashMap::default();
    if device == ActiveDevice::Touch {
        return named;
    }
    let pad = !device.draws_keyboard_glyphs();
    for binding in &bindings.0 {
        let control = match binding.press {
            Press::Key(key) if !pad => PhysicalControl::Key(key),
            Press::Button(button) if pad => PhysicalControl::Button(button),
            _ => continue,
        };
        for each in &binding.controls {
            named.entry(*each).or_insert_with(|| (NamedControl::of(&control, device), binding.hold));
        }
    }
    named
}

/// Name the table's controls for the player's device, again when the
/// device, the bindings or the published pictures change.
pub(crate) fn name_the_controls(
    mut commands: Commands,
    session: Option<Res<PokerSession>>,
    bindings: Res<PokerBindings>,
    devices: Option<Res<SeatActiveDevices>>,
    images: ControlGlyphImages,
    prompts: Option<Res<ControlPrompts>>,
    mut named_for: Local<Option<ActiveDevice>>,
) {
    let Some(session) = session else {
        *named_for = None;
        return;
    };
    let device = devices.as_deref().map_or_else(ActiveDevice::default, |devices| devices.for_seat(PLAYER.slot()));
    if *named_for == Some(device) && !bindings.is_changed() && !images.is_changed() && !session.is_added() && prompts.is_some() {
        return;
    }
    *named_for = Some(device);
    debug!("poker: the controls are named for {device:?}");
    let next = ControlPrompts(
        named(&bindings, device)
            .into_iter()
            .map(|(control, (named, hold))| {
                let image = named.glyph.as_deref().and_then(|path| images.load(path));
                (control, Prompt { label: named.label, image, hold })
            })
            .collect(),
    );
    if prompts.as_deref() != Some(&next) {
        commands.insert_resource(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d::input::GamepadStyle;

    /// Each pad family names the table's buttons in its own words and
    /// pictures; a keyboard names its keys; touch names nothing.
    #[test]
    fn each_device_names_the_controls_in_its_own_words_and_pictures() {
        let bindings = PokerBindings::default();
        let of = |device, control| {
            let named = named(&bindings, device);
            named.get(&control).map(|(n, hold)| (n.label.clone(), n.glyph.clone().unwrap_or_default(), *hold))
        };
        let glyph = |name: &str| format!("sprites/full/input_glyphs/input_glyph_{name}.png");
        let pad = ActiveDevice::Gamepad;

        assert_eq!(of(ActiveDevice::Keyboard, Control::Fold), Some(("F".into(), glyph("key_f"), false)));
        assert_eq!(of(ActiveDevice::Mouse, Control::Close), Some(("Enter".into(), glyph("key_enter"), false)));
        assert_eq!(of(ActiveDevice::Keyboard, Control::AllIn), Some(("A".into(), glyph("key_a"), false)));

        assert_eq!(of(pad(GamepadStyle::XboxLike), Control::Fold), Some(("B".into(), glyph("xbox_east"), false)));
        assert_eq!(of(pad(GamepadStyle::XboxLike), Control::AllIn), Some(("X".into(), glyph("xbox_west"), true)));
        assert_eq!(of(pad(GamepadStyle::PlayStation), Control::Fold), Some(("Circle".into(), glyph("playstation_east"), false)));
        assert_eq!(of(pad(GamepadStyle::PlayStation), Control::CheckCall), Some(("Cross".into(), glyph("playstation_south"), false)));
        assert_eq!(of(pad(GamepadStyle::Switch), Control::Fold), Some(("A".into(), glyph("switch_east"), false)));
        assert_eq!(of(pad(GamepadStyle::Switch), Control::Raise), Some(("X".into(), glyph("switch_north"), false)));
        // An unclassified pad is drawn as an Xbox pad.
        assert_eq!(of(pad(GamepadStyle::Generic), Control::Face), Some(("R3".into(), glyph("xbox_right_thumb"), false)));

        assert_eq!(of(ActiveDevice::Touch, Control::Fold), None);
    }
}
