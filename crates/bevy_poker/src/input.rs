//! Keys and pads. Each press becomes the [`Control`] the matching button
//! would, so every way of playing reaches the table by one road.
//!
//! All-in from a pad is a hold, not a press: one stray tap should not stake
//! the whole stack. A host with its own input mapping turns these defaults off
//! ([`PokerInputDefaults`]) and writes [`crate::PokerCommand`]s itself.

use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use crate::session::{PokerCommand, PokerSession};
use crate::ui::{control_order, BetSize, Control, Preset};
use crate::view::TableView;

/// Whether the plugin reads the keyboard, mouse wheel and pads itself.
#[derive(Resource, Clone, Copy, Debug)]
pub struct PokerInputDefaults(pub bool);

impl Default for PokerInputDefaults {
    fn default() -> Self {
        Self(true)
    }
}

const ALL_IN_HOLD: f32 = 0.6;

#[allow(clippy::too_many_arguments)]
pub(crate) fn read_input(
    defaults: Res<PokerInputDefaults>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut wheel: MessageReader<MouseWheel>,
    pads: Query<&Gamepad>,
    view: Res<TableView>,
    session: Option<Res<PokerSession>>,
    mut bet: ResMut<BetSize>,
    mut orders: MessageWriter<PokerCommand>,
    clock: Res<crate::motion::PresentationClock>,
    time: Res<Time<Real>>,
    mut held: Local<f32>,
    mut down_before: Local<Vec<KeyCode>>,
) {
    let Some(session) = session else {
        wheel.clear();
        return;
    };
    if !defaults.0 {
        wheel.clear();
        return;
    }
    let bb = session.spec.stakes.big_blind;
    let turn = view.hero_turn;
    let mut controls: Vec<Control> = Vec::new();
    // A key counts when it goes down: seen as `just_pressed`, as held now and
    // not before, or as let go without ever being seen held. Input written
    // straight into `ButtonInput` (a test driver, another system in Update)
    // can come and go between two of these reads.
    let before = std::mem::replace(&mut *down_before, keys.get_pressed().copied().collect());
    let key = |k: KeyCode| {
        keys.just_pressed(k) || (keys.pressed(k) && !before.contains(&k)) || (keys.just_released(k) && !before.contains(&k))
    };
    if key(KeyCode::KeyF) {
        controls.push(Control::Fold);
    }
    if key(KeyCode::KeyC) || key(KeyCode::Space) {
        controls.push(Control::CheckCall);
    }
    if key(KeyCode::KeyR) || (key(KeyCode::Enter) && turn.is_some()) {
        controls.push(Control::Raise);
    }
    if key(KeyCode::KeyA) {
        controls.push(Control::AllIn);
    }
    if key(KeyCode::ArrowUp) || key(KeyCode::ArrowRight) {
        controls.push(Control::More);
    }
    if key(KeyCode::ArrowDown) || key(KeyCode::ArrowLeft) {
        controls.push(Control::Less);
    }
    if key(KeyCode::Digit1) {
        controls.push(Control::Preset(Preset::Min));
    }
    if key(KeyCode::Digit2) {
        controls.push(Control::Preset(Preset::HalfPot));
    }
    if key(KeyCode::Digit3) {
        controls.push(Control::Preset(Preset::Pot));
    }
    if key(KeyCode::KeyS) || (key(KeyCode::Enter) && turn.is_none()) {
        controls.push(if view.session_over.is_some() { Control::Close } else { Control::Skip });
    }
    if key(KeyCode::Tab) {
        controls.push(Control::Speed);
    }
    if key(KeyCode::KeyL) {
        controls.push(Control::Leave);
    }
    if key(KeyCode::KeyV) {
        controls.push(Control::Face);
    }
    // With the middle button held, the wheel zooms the table in depth (an
    // orbit), not the bet.
    let orbiting = mouse.is_some_and(|mouse| mouse.pressed(MouseButton::Middle));
    for scroll in wheel.read() {
        if orbiting {
            continue;
        }
        if scroll.y > 0.0 {
            controls.push(Control::More);
        } else if scroll.y < 0.0 {
            controls.push(Control::Less);
        }
    }
    let mut holding_x = false;
    for pad in &pads {
        let press = |b: GamepadButton| pad.just_pressed(b);
        if press(GamepadButton::East) {
            controls.push(Control::Fold);
        }
        if press(GamepadButton::South) {
            controls.push(if view.session_over.is_some() {
                Control::Close
            } else if turn.is_some() {
                Control::CheckCall
            } else {
                Control::Skip
            });
        }
        if press(GamepadButton::North) {
            controls.push(Control::Raise);
        }
        if press(GamepadButton::DPadUp) || press(GamepadButton::DPadRight) {
            controls.push(Control::More);
        }
        if press(GamepadButton::DPadDown) || press(GamepadButton::DPadLeft) {
            controls.push(Control::Less);
        }
        if press(GamepadButton::LeftTrigger) {
            controls.push(Control::Preset(Preset::HalfPot));
        }
        if press(GamepadButton::RightTrigger) {
            controls.push(Control::Preset(Preset::Pot));
        }
        if press(GamepadButton::Select) {
            controls.push(Control::Leave);
        }
        if press(GamepadButton::Start) {
            controls.push(Control::Speed);
        }
        if press(GamepadButton::RightThumb) {
            controls.push(Control::Face);
        }
        holding_x |= pad.pressed(GamepadButton::West);
    }
    if holding_x && turn.is_some() {
        *held += time.delta_secs();
        if *held >= ALL_IN_HOLD {
            controls.push(Control::AllIn);
            *held = f32::NEG_INFINITY;
        }
    } else {
        *held = 0.0;
    }
    for control in controls {
        if let Some(order) = control_order(control, turn, &mut bet, bb, clock.speed) {
            orders.write(order);
        }
    }
}
