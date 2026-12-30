//! Keys and pads. Each press becomes the [`Control`] the matching button
//! would, so every way of playing reaches the table by one road.
//!
//! Which key or button does what is data ([`TableBindings`]): the plugin's
//! own reader reads it, the hints on the buttons name it, and a host that
//! reads input itself names it in its prompts, so a prompt and a press
//! cannot disagree.
//!
//! All-in from a pad is a hold, not a press: one stray tap should not stake
//! the whole stack. The pad's Start and stick clicks stay free, because a
//! host commonly opens its menus with them.
//!
//! Each viewer with a seat has its own [`TableInputSource`]: which devices
//! the reader reads for that seat, and whether it reads now. A host narrows
//! it to one player's devices, and stops it while another surface (a pause
//! menu) has that player's input.

use bevy::input::gamepad::{Gamepad, GamepadButton};
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use crate::session::{TableCommand, CardSession};
use crate::ui::{LeaveAsked, BetSize, Control, Preset};
use crate::view::TableView;

/// What the plugin's reader reads for a viewer's seat, and whether it reads
/// now (on the viewer's entity). The default reads the keyboard, the mouse
/// wheel and every pad: one player at the computer. A host that reads input
/// itself uses [`Self::off`] and writes [`crate::TableCommand`]s.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct TableInputSource {
    pub reading: bool,
    /// The keyboard and the mouse wheel.
    pub keyboard: bool,
    /// The pads to read; `None` reads every pad.
    pub pads: Option<Vec<Entity>>,
}

impl Default for TableInputSource {
    fn default() -> Self {
        Self { reading: true, keyboard: true, pads: None }
    }
}

impl TableInputSource {
    pub fn off() -> Self {
        Self { reading: false, keyboard: false, pads: Some(Vec::new()) }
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
    pub fn control_now(&self, view: &TableView) -> Option<Control> {
        self.controls.iter().copied().find(|c| c.applies(view))
    }
}

/// The table's keys and pad buttons, in order: where two press one control,
/// the first is the one a hint names.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct TableBindings(pub Vec<Binding>);

impl Default for TableBindings {
    fn default() -> Self {
        use Control::*;
        use GamepadButton as B;
        use KeyCode as K;
        let key = |k: KeyCode, controls: &[Control]| Binding::new(Press::Key(k), controls);
        let pad = |b: GamepadButton, controls: &[Control]| Binding::new(Press::Button(b), controls);
        Self(vec![
            key(K::KeyF, &[Fold]),
            key(K::KeyC, &[CheckCall, TurnUp]),
            key(K::KeyD, &[DrawCard]),
            key(K::KeyT, &[TakeThrown, ThrowCard]),
            key(K::KeyK, &[LayDown]),
            key(K::Space, &[CheckCall, TurnUp, DrawCard, ThrowCard, GoOn]),
            key(K::KeyR, &[Raise]),
            key(K::Enter, &[Close, Raise, TurnUp, DrawCard, ThrowCard, GoOn, Skip]),
            key(K::KeyA, &[AllIn]),
            key(K::ArrowUp, &[More]),
            key(K::ArrowRight, &[More, MarkRight]),
            key(K::ArrowDown, &[Less]),
            key(K::ArrowLeft, &[Less, MarkLeft]),
            key(K::Digit1, &[Preset(self::Preset::Min)]),
            key(K::Digit2, &[Preset(self::Preset::HalfPot)]),
            key(K::Digit3, &[Preset(self::Preset::Pot)]),
            key(K::KeyS, &[Close, Skip]),
            key(K::Tab, &[Speed]),
            key(K::KeyL, &[Leave]),
            key(K::KeyV, &[Face]),
            key(K::KeyP, &[Peek]),
            pad(B::East, &[Fold]),
            pad(B::South, &[Close, CheckCall, TurnUp, DrawCard, ThrowCard, GoOn, Skip]),
            pad(B::North, &[Raise, TakeThrown, LayDown]),
            Binding { hold: true, ..pad(B::West, &[AllIn]) },
            pad(B::DPadUp, &[More]),
            pad(B::DPadRight, &[More, MarkRight]),
            pad(B::DPadDown, &[Less]),
            pad(B::DPadLeft, &[Less, MarkLeft]),
            pad(B::LeftTrigger, &[Preset(self::Preset::HalfPot)]),
            pad(B::RightTrigger, &[Preset(self::Preset::Pot)]),
            pad(B::Select, &[Leave]),
            pad(B::LeftTrigger2, &[Speed]),
            pad(B::LeftTrigger2, &[Peek]),
            pad(B::RightTrigger2, &[Face]),
        ])
    }
}

impl TableBindings {
    /// The first key (`pad` false) or pad button (`pad` true) that can press
    /// `control`.
    pub fn first(&self, control: Control, pad: bool) -> Option<&Binding> {
        self.0.iter().find(|b| matches!(b.press, Press::Button(_)) == pad && b.controls.contains(&control))
    }
}

/// The reader's memory between frames, for one viewer.
#[derive(Component, Default)]
pub(crate) struct ReaderMemory {
    /// The keys down last frame.
    down_before: Vec<KeyCode>,
    /// How long the hold binding has been held.
    held: f32,
    /// A hold counts only when it began while the reader was reading: a
    /// button held through a menu does not stake the stack when it closes.
    hold_armed: bool,
    /// The rules were open last frame: the press that closed them is not one
    /// at the table.
    rules_open: bool,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn read_input(
    mut viewers: Query<(&TableInputSource, &mut ReaderMemory, &TableView, &mut BetSize, &crate::rules::RulesView, Has<crate::peek::HoldToPeek>, &mut LeaveAsked)>,
    bindings: Res<TableBindings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut wheel: MessageReader<MouseWheel>,
    pads: Query<(Entity, &Gamepad)>,
    session: Option<Res<CardSession>>,
    mut orders: MessageWriter<TableCommand>,
    mut used: MessageWriter<crate::ControlUsed>,
    clock: Res<crate::motion::PresentationClock>,
    time: Res<Time<Real>>,
) {
    let scrolls: Vec<f32> = wheel.read().map(|scroll| scroll.y).collect();
    let Some(session) = session else { return };
    // With the middle button held, the wheel zooms the table in depth (an
    // orbit), not the bet.
    let orbiting = mouse.is_some_and(|mouse| mouse.pressed(MouseButton::Middle));
    for (source, mut memory, view, mut bet, rules, peeks, mut leave) in &mut viewers {
        let was_open = std::mem::replace(&mut memory.rules_open, rules.is_open());
        let reading = source.reading && !rules.is_open() && !was_open;
        read_viewer(&mut leave, peeks, reading, source, &mut memory, view, &mut bet, &bindings, &keys, &pads, if orbiting { &[] } else { &scrolls }, &session, &clock, &time, &mut orders, &mut used);
    }
}

/// One viewer's devices, for its seat.
#[allow(clippy::too_many_arguments)]
fn read_viewer(
    leave: &mut LeaveAsked,
    peeks: bool,
    reading: bool,
    source: &TableInputSource,
    memory: &mut ReaderMemory,
    view: &TableView,
    bet: &mut BetSize,
    bindings: &TableBindings,
    keys: &ButtonInput<KeyCode>,
    pads: &Query<(Entity, &Gamepad)>,
    scrolls: &[f32],
    session: &CardSession,
    clock: &crate::motion::PresentationClock,
    time: &Time<Real>,
    orders: &mut MessageWriter<TableCommand>,
    used: &mut MessageWriter<crate::ControlUsed>,
) {
    // Every frame, reading or not: a key held when reading starts (the key
    // that closed a menu) is not a press.
    let before = std::mem::replace(&mut memory.down_before, keys.get_pressed().copied().collect());
    if !reading {
        *leave = default();
        memory.held = 0.0;
        memory.hold_armed = false;
        return;
    }
    let mut controls: Vec<Control> = Vec::new();
    // A key counts when it goes down: seen as `just_pressed`, as held now and
    // not before, or as let go without ever being seen held. Input written
    // straight into `ButtonInput` (a test driver, another system in Update)
    // can come and go between two of these reads.
    let key = |k: KeyCode| {
        keys.just_pressed(k) || (keys.pressed(k) && !before.contains(&k)) || (keys.just_released(k) && !before.contains(&k))
    };
    let read_pads = || pads.iter().filter(|(entity, _)| source.pads.as_ref().is_none_or(|only| only.contains(entity))).map(|(_, pad)| pad);
    let mut holding = None;
    for binding in &bindings.0 {
        // The control that a player holds to look does nothing else.
        if peeks && bindings.0.iter().any(|other| other.press == binding.press && other.controls.contains(&Control::Peek)) {
            continue;
        }
        let Some(control) = binding.control_now(view) else { continue };
        let (down, pressed) = match binding.press {
            Press::Key(_) if !source.keyboard => continue,
            Press::Key(k) => (keys.pressed(k), key(k)),
            Press::Button(b) => (read_pads().any(|pad| pad.pressed(b)), read_pads().any(|pad| pad.just_pressed(b))),
        };
        if binding.hold {
            if down {
                holding.get_or_insert(control);
            }
        } else if pressed {
            controls.push(control);
        }
    }
    for &scroll in scrolls.iter().filter(|_| source.keyboard) {
        if scroll > 0.0 && Control::More.applies(view) {
            controls.push(Control::More);
        } else if scroll < 0.0 && Control::Less.applies(view) {
            controls.push(Control::Less);
        }
    }
    match holding {
        Some(control) if memory.hold_armed => {
            memory.held += time.delta_secs();
            if memory.held >= HOLD_SECONDS {
                controls.push(control);
                memory.held = f32::NEG_INFINITY;
            }
        }
        Some(_) => {}
        None => {
            memory.held = 0.0;
            memory.hold_armed = true;
        }
    }
    for control in controls {
        used.write(crate::ControlUsed(control));
        if let Some(order) = leave.press(control, view, bet, &session.spec, clock.speed, time.elapsed_secs_f64()) {
            orders.write(order);
        }
    }
}
