//! Keys and pads. Each press becomes the [`Control`] the matching button
//! would, so every way of playing reaches the table by one road.
//!
//! Which key or button does what is data ([`PokerBindings`]): the plugin's
//! own reader reads it, the hints on the buttons name it, and a host that
//! reads input itself names it in its prompts, so a prompt and a press
//! cannot disagree.
//!
//! All-in from a pad is a hold, not a press: one stray tap should not stake
//! the whole stack. A host with its own input mapping turns the reader off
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

/// How long a hold binding is held before it presses.
pub const HOLD_SECONDS: f32 = 0.6;

/// A key or a pad button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    Key(KeyCode),
    Button(GamepadButton),
}

impl Press {
    /// The plugin's own name for it: the key's letter, the pad button's Xbox
    /// name. A host that knows the pad names it in the pad's own words.
    pub fn words(self) -> String {
        match self {
            Press::Key(key) => {
                let name = format!("{key:?}");
                name.strip_prefix("Key").or_else(|| name.strip_prefix("Digit")).unwrap_or(&name).to_owned()
            }
            Press::Button(button) => match button {
                GamepadButton::South => "A".into(),
                GamepadButton::East => "B".into(),
                GamepadButton::West => "X".into(),
                GamepadButton::North => "Y".into(),
                GamepadButton::LeftTrigger => "LB".into(),
                GamepadButton::RightTrigger => "RB".into(),
                GamepadButton::LeftTrigger2 => "LT".into(),
                GamepadButton::RightTrigger2 => "RT".into(),
                GamepadButton::LeftThumb => "L3".into(),
                GamepadButton::RightThumb => "R3".into(),
                GamepadButton::Select => "View".into(),
                GamepadButton::Start => "Menu".into(),
                other => format!("{other:?}"),
            },
        }
    }
}

/// One key or button and what it does: the first of its controls that the
/// moment allows. The pad's A calls at the player's turn, skips while the
/// table plays, and closes the table at the end.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub press: Press,
    pub controls: Vec<Control>,
    /// It acts when held for [`HOLD_SECONDS`], not when pressed.
    pub hold: bool,
}

impl Binding {
    fn new(press: Press, controls: &[Control]) -> Self {
        Self { press, controls: controls.to_vec(), hold: false }
    }

    /// The control this press gives now, if any.
    pub fn control_now(&self, my_turn: bool, over: bool) -> Option<Control> {
        self.controls.iter().copied().find(|c| c.applies(my_turn, over))
    }
}

/// The table's keys and pad buttons, in order: where two press one control,
/// the first is the one a hint names.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct PokerBindings(pub Vec<Binding>);

impl Default for PokerBindings {
    fn default() -> Self {
        use Control::*;
        use GamepadButton as B;
        use KeyCode as K;
        let key = |k: KeyCode, controls: &[Control]| Binding::new(Press::Key(k), controls);
        let pad = |b: GamepadButton, controls: &[Control]| Binding::new(Press::Button(b), controls);
        Self(vec![
            key(K::KeyF, &[Fold]),
            key(K::KeyC, &[CheckCall]),
            key(K::Space, &[CheckCall]),
            key(K::KeyR, &[Raise]),
            key(K::Enter, &[Close, Raise, Skip]),
            key(K::KeyA, &[AllIn]),
            key(K::ArrowUp, &[More]),
            key(K::ArrowRight, &[More]),
            key(K::ArrowDown, &[Less]),
            key(K::ArrowLeft, &[Less]),
            key(K::Digit1, &[Preset(self::Preset::Min)]),
            key(K::Digit2, &[Preset(self::Preset::HalfPot)]),
            key(K::Digit3, &[Preset(self::Preset::Pot)]),
            key(K::KeyS, &[Close, Skip]),
            key(K::Tab, &[Speed]),
            key(K::KeyL, &[Leave]),
            key(K::KeyV, &[Face]),
            pad(B::East, &[Fold]),
            pad(B::South, &[Close, CheckCall, Skip]),
            pad(B::North, &[Raise]),
            Binding { hold: true, ..pad(B::West, &[AllIn]) },
            pad(B::DPadUp, &[More]),
            pad(B::DPadRight, &[More]),
            pad(B::DPadDown, &[Less]),
            pad(B::DPadLeft, &[Less]),
            pad(B::LeftTrigger, &[Preset(self::Preset::HalfPot)]),
            pad(B::RightTrigger, &[Preset(self::Preset::Pot)]),
            pad(B::Select, &[Leave]),
            pad(B::Start, &[Speed]),
            pad(B::RightThumb, &[Face]),
        ])
    }
}

impl PokerBindings {
    /// The first key (`pad` false) or pad button (`pad` true) that can press
    /// `control`.
    pub fn first(&self, control: Control, pad: bool) -> Option<&Binding> {
        self.0.iter().find(|b| matches!(b.press, Press::Button(_)) == pad && b.controls.contains(&control))
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn read_input(
    defaults: Res<PokerInputDefaults>,
    bindings: Res<PokerBindings>,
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
    let (my_turn, over) = (turn.is_some(), view.session_over.is_some());
    let mut controls: Vec<Control> = Vec::new();
    // A key counts when it goes down: seen as `just_pressed`, as held now and
    // not before, or as let go without ever being seen held. Input written
    // straight into `ButtonInput` (a test driver, another system in Update)
    // can come and go between two of these reads.
    let before = std::mem::replace(&mut *down_before, keys.get_pressed().copied().collect());
    let key = |k: KeyCode| {
        keys.just_pressed(k) || (keys.pressed(k) && !before.contains(&k)) || (keys.just_released(k) && !before.contains(&k))
    };
    let mut holding = None;
    for binding in &bindings.0 {
        let Some(control) = binding.control_now(my_turn, over) else { continue };
        let (down, pressed) = match binding.press {
            Press::Key(k) => (keys.pressed(k), key(k)),
            Press::Button(b) => (pads.iter().any(|pad| pad.pressed(b)), pads.iter().any(|pad| pad.just_pressed(b))),
        };
        if binding.hold {
            if down {
                holding.get_or_insert(control);
            }
        } else if pressed {
            controls.push(control);
        }
    }
    // With the middle button held, the wheel zooms the table in depth (an
    // orbit), not the bet.
    let orbiting = mouse.is_some_and(|mouse| mouse.pressed(MouseButton::Middle));
    for scroll in wheel.read() {
        if orbiting {
            continue;
        }
        if scroll.y > 0.0 && Control::More.applies(my_turn, over) {
            controls.push(Control::More);
        } else if scroll.y < 0.0 && Control::Less.applies(my_turn, over) {
            controls.push(Control::Less);
        }
    }
    if let Some(control) = holding {
        *held += time.delta_secs();
        if *held >= HOLD_SECONDS {
            controls.push(control);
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
