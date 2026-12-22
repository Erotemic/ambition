//! Smash's controls. Shared menu conventions remain unchanged.
use ambition_platformer2d::input::{bind, GameControls, InputAction as Action, InputProfile, OverrideControl};
use bevy::prelude::{GamepadButton as Pad, KeyCode};

/// The one game with a Special: its fighters have neutral and directional
/// special moves. The pad has a full layout of its own.
pub fn controls() -> GameControls {
    let gameplay = InputProfile::Gameplay;
    GameControls::speaking([
        Action::Jump, Action::ShortHop, Action::Attack, Action::StrongAttack, Action::Special,
        Action::Burst, Action::Shield, Action::Grab, Action::Taunt,
        // A fighter in a hand's item fires it; a guest's kit keeps its own.
        Action::Projectile, Action::Interact, Action::Modifier, Action::Utility,
    ]).with_changes([
        bind(gameplay, OverrideControl::Button(Pad::South),         Action::Attack),
        bind(gameplay, OverrideControl::Button(Pad::East),          Action::Jump),
        bind(gameplay, OverrideControl::Button(Pad::West),          Action::Special),
        bind(gameplay, OverrideControl::Button(Pad::North),         Action::Grab),
        bind(gameplay, OverrideControl::Button(Pad::DPadUp),        Action::Taunt),
        bind(gameplay, OverrideControl::Button(Pad::DPadDown),      Action::Taunt),
        bind(gameplay, OverrideControl::Button(Pad::LeftTrigger),   Action::Shield),
        bind(gameplay, OverrideControl::Button(Pad::LeftTrigger2),  Action::Shield),
        bind(gameplay, OverrideControl::Button(Pad::RightTrigger),  Action::ShortHop),
        bind(gameplay, OverrideControl::Button(Pad::RightThumb),    Action::StrongAttack),
        bind(gameplay, OverrideControl::Key(KeyCode::KeyB),        Action::StrongAttack),
    ])
}
