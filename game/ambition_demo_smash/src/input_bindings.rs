//! Smash's controls. Shared menu conventions remain unchanged.
use ambition_platformer2d::input::verbs;
use ambition_platformer2d::input::{bind, GameControls, InputAction, InputProfile, OverrideControl};
use bevy::prelude::{GamepadButton as Pad, KeyCode};

/// The one game with a Special: its fighters have neutral and directional
/// special moves. The pad has a full layout of its own.
pub fn controls() -> GameControls {
    let gameplay = InputProfile::Gameplay;
    GameControls::speaking([
        verbs::JUMP, verbs::SHORT_HOP, verbs::ATTACK, verbs::STRONG_ATTACK, verbs::SPECIAL,
        verbs::BURST, verbs::SHIELD, verbs::GRAB, verbs::TAUNT,
        // A fighter in a hand's item fires it; a guest's kit keeps its own.
        verbs::PROJECTILE, verbs::INTERACT, verbs::MODIFIER, verbs::UTILITY,
    ]).with_changes([
        bind(gameplay, OverrideControl::Button(Pad::South),         verbs::ATTACK),
        bind(gameplay, OverrideControl::Button(Pad::East),          verbs::JUMP),
        bind(gameplay, OverrideControl::Button(Pad::West),          verbs::SPECIAL),
        bind(gameplay, OverrideControl::Button(Pad::North),         verbs::GRAB),
        bind(gameplay, OverrideControl::Button(Pad::DPadUp),        verbs::TAUNT),
        bind(gameplay, OverrideControl::Button(Pad::DPadDown),      verbs::TAUNT),
        bind(gameplay, OverrideControl::Button(Pad::LeftTrigger),   verbs::SHIELD),
        bind(gameplay, OverrideControl::Button(Pad::LeftTrigger2),  verbs::SHIELD),
        bind(gameplay, OverrideControl::Button(Pad::RightTrigger),  verbs::SHORT_HOP),
        bind(gameplay, OverrideControl::Button(Pad::RightThumb),    verbs::STRONG_ATTACK),
        // Held, the D-pad walks, as Shift does on the keys. Smash has no map to
        // open here.
        bind(gameplay, OverrideControl::Button(Pad::LeftThumb),     InputAction::ShiftLayer),
        bind(gameplay, OverrideControl::Key(KeyCode::KeyB),        verbs::STRONG_ATTACK),
    ])
}
