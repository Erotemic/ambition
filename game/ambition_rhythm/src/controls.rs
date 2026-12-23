//! The verbs of the rhythm game: a lane for each finger, the quasar power, and
//! the fumble. The menus read the shared menu frame.

use ambition_platformer2d::input::{bind, GameControls, InputAction, InputProfile, OverrideControl, ParticipantId, VerbReader};
use bevy::input::keyboard::NativeKeyCode;
use bevy::prelude::*;

/// The lanes, from the left.
pub(crate) const LANES: [InputAction; 5] = [
    InputAction::device_verb("Lane1"),
    InputAction::device_verb("Lane2"),
    InputAction::device_verb("Lane3"),
    InputAction::device_verb("Lane4"),
    InputAction::device_verb("Lane5"),
];
pub(crate) const STAR: InputAction = InputAction::device_verb("QuasarPower");
/// Make the scripted player miss, as a blow to the final boss will.
pub(crate) const FUMBLE: InputAction = InputAction::device_verb("Fumble");

/// The one who plays.
pub(crate) const PLAYER: ParticipantId = ParticipantId::PRIMARY;

/// The keys of a lane are one for each finger, and a number. The first is the
/// one that the track names.
pub(crate) fn controls() -> GameControls {
    use GamepadButton as Pad;
    use KeyCode as Key;
    let key = |key, verb| bind(InputProfile::Gameplay, OverrideControl::Key(key), verb);
    let pad = |button, verb| bind(InputProfile::Gameplay, OverrideControl::Button(button), verb);
    let [one, two, three, four, five] = LANES;
    GameControls::speaking(LANES.into_iter().chain([STAR, FUMBLE])).with_changes([
        key(Key::KeyA, one),
        key(Key::KeyS, two),
        key(Key::KeyJ, three),
        key(Key::KeyK, four),
        key(Key::KeyL, five),
        key(Key::Digit1, one),
        key(Key::Digit2, two),
        key(Key::Digit3, three),
        key(Key::Digit4, four),
        key(Key::Digit5, five),
        key(Key::Space, STAR),
        key(Key::KeyM, FUMBLE),
        // Android's back button pauses a song.
        key(Key::Unidentified(NativeKeyCode::Android(4)), InputAction::Start),
        pad(Pad::LeftTrigger2, one),
        pad(Pad::LeftTrigger, two),
        pad(Pad::RightTrigger, three),
        pad(Pad::RightTrigger2, four),
        pad(Pad::South, five),
        pad(Pad::North, STAR),
        pad(Pad::West, FUMBLE),
    ])
}

/// The lanes whose buttons went down in this frame, and those that are down.
pub(crate) fn lanes(verbs: &VerbReader) -> (u8, u8) {
    let bits = |down: &dyn Fn(InputAction) -> bool| LANES.iter().enumerate().fold(0, |bits, (lane, verb)| bits | u8::from(down(*verb)) << lane);
    (bits(&|verb| verbs.just_pressed(PLAYER, verb)), bits(&|verb| verbs.pressed(PLAYER, verb)))
}
