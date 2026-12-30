//! The `InputAction` leafwing action enum. The binding
//! layer maps physical keys and sticks onto it, then folds it into the
//! device-agnostic `ControlFrame`/`MenuInputFrame`.

/// A verb of a game: something a body does when the player presses.
///
/// Open: a game mints its own with [`InputAction::verb`]. The platformer's are
/// [`crate::verbs`].
#[derive(Clone, Copy, Hash, PartialEq, Eq, bevy::prelude::Reflect)]
pub struct Verb {
    pub name: &'static str,
    /// The key must know its shape with no registry: leafwing's
    /// `input_control_kind` takes `&self`.
    pub kind: crate::ActionControlKind,
    /// The number of the button this verb is on a `ControlFrame`
    /// ([`crate::ControlButton`]). `None` for one that qualifies another verb's
    /// press or never reaches the simulation.
    pub button: Option<u8>,
}

impl std::fmt::Debug for Verb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

impl std::fmt::Display for InputAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Verb(verb) => f.write_str(verb.name),
            action => write!(f, "{action:?}"),
        }
    }
}

/// Logical inputs understood by the Bevy adapter layer: the actions of every
/// game, and the open [`Verb`]s a game declares.
///
/// `Move` is dual-axis so analog sticks and virtual D-pads can feed a single
/// movement vector. The cardinal `Move*` button actions intentionally duplicate
/// the directional bindings so systems can still detect edge-triggered gestures
/// such as double-tap-down fast fall and double-tap-up door activation.
///
/// Menu navigation has its own `MenuNavigate*` / `MenuSelect` / `MenuBack`
/// actions, so menu confirm does not need Jump and all menu keys flow
/// through one seam. The renderer reads `MenuAxisFrame`, not this enum.
///
/// The action IDs are available in menu models without device input.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, bevy::prelude::Reflect)]
pub enum InputAction {
    /// A verb the game declares. The engine gives no name here a meaning.
    Verb(Verb),
    Move,
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    /// The shift layer: while it is held, the adapter reads some other inputs
    /// with a second meaning. Either Shift key holds it, on every preset.
    ///
    /// Today it has one chord: Shift + Move is a walk. The simulation reads
    /// stick magnitude as the gait, and a digital source always gives 1.0, so
    /// without it a keyboard or D-pad body cannot walk. The adapter caps (not
    /// scales), so analog sticks are unaffected.
    ///
    /// A new chord (Shift + Interact, Shift + a combat button) is read here, in
    /// the adapter, as another value on the control frame. The simulation never
    /// asks whether Shift is down.
    ///
    /// It is its own action, not [`crate::verbs::MODIFIER`]: the modifier is a
    /// body's slot, which a technique may hold, and the shift layer is the
    /// device's own chord. `ControlSettings` migrates a saved remap of the old
    /// name, `Walk`.
    ShiftLayer,
    Map,
    Inventory,
    Reset,
    PartyReturn,
    Start,
    /// Menu navigation. Only the pause / settings menu reads these; gameplay
    /// never does. Bindings: arrows, WASD, D-pad, left stick; Enter / Space /
    /// South select; Escape / Backspace / East back.
    MenuNavigateUp,
    MenuNavigateDown,
    MenuNavigateLeft,
    MenuNavigateRight,
    MenuSelect,
    MenuBack,
    /// Paged-menu page turn left. Bound to the left bumper (L1 / LB =
    /// `GamepadButton::LeftTrigger`) and `Q`. Only paged menus read it.
    MenuPageLeft,
    /// Paged-menu page turn right. Bound to the right bumper (R1 / RB =
    /// `GamepadButton::RightTrigger`) and `E`.
    MenuMapZoomIn,
    MenuMapZoomOut,
    MenuMapHome,
    MenuMapPlaces,
    MenuMapSearch,
    MenuMapStar,
    MenuPageRight,
    MenuStick,
    /// Analog right-stick aim. The aim deadzone applies here, before blink
    /// aim reads it, so a drifting stick does not move the blink target.
    AimStick,
}

#[cfg(feature = "input")]
impl leafwing_input_manager::Actionlike for InputAction {
    fn input_control_kind(&self) -> leafwing_input_manager::InputControlKind {
        use crate::ActionControlKind as Kind;
        use leafwing_input_manager::InputControlKind;
        match self {
            Self::Move | Self::MenuStick | Self::AimStick => InputControlKind::DualAxis,
            Self::Verb(Verb { kind: Kind::Axis, .. }) => InputControlKind::Axis,
            Self::Verb(Verb { kind: Kind::DualAxis, .. }) => InputControlKind::DualAxis,
            _ => InputControlKind::Button,
        }
    }
}

impl InputAction {
    /// A verb of this name, on this button of the control frame. A game's own
    /// takes a number from [`crate::ControlButton::game`].
    pub const fn verb(name: &'static str, button: crate::ControlButton) -> Self {
        Self::Verb(Verb { name, kind: crate::ActionControlKind::Button, button: Some(button.number()) })
    }

    /// A button that is not one of the control frame's: the adapter folds it
    /// into another verb (a short hop is a jump), or no simulation reads it.
    pub const fn device_verb(name: &'static str) -> Self {
        Self::Verb(Verb { name, kind: crate::ActionControlKind::Button, button: None })
    }

    /// The one-axis form of [`Self::device_verb`] (a trigger).
    pub const fn analog_verb(name: &'static str) -> Self {
        Self::Verb(Verb { name, kind: crate::ActionControlKind::Axis, button: None })
    }

    /// The control frame's button this action is, if it is one.
    pub fn button(self) -> Option<crate::ControlButton> {
        match self {
            Self::Verb(verb) => verb.button.map(crate::ControlButton::numbered),
            _ => None,
        }
    }

    /// Whether a game chooses to have this action ([`crate::GameControls`]).
    /// Movement, the pause and menu buttons and the shift layer are of every
    /// game.
    pub fn is_game_verb(self) -> bool { matches!(self, Self::Verb(_)) }
}

#[cfg(feature = "input")]
impl InputAction {
    /// Returns true if only a menu surface reads this action.
    ///
    /// The pad shares buttons between gameplay and menus (`MenuSelect` on
    /// South with Jump, `MenuBack` on East with Blink, page turns on the
    /// bumpers). This is safe because a menu reads them only while open.
    /// A game's changes ([`crate::GameControls`]) rearrange gameplay along this line, so it
    /// can move Jump off South and keep confirm there.
    ///
    /// The match is exhaustive so each new action must choose a side.
    pub fn is_menu_only(self) -> bool {
        match self {
            Self::MenuNavigateUp
            | Self::MenuNavigateDown
            | Self::MenuNavigateLeft
            | Self::MenuNavigateRight
            | Self::MenuSelect
            | Self::MenuBack
            | Self::MenuPageLeft
            | Self::MenuMapZoomIn
            | Self::MenuMapZoomOut
            | Self::MenuMapHome
            | Self::MenuMapPlaces
            | Self::MenuMapSearch
            | Self::MenuMapStar
            | Self::MenuPageRight
            | Self::MenuStick => true,
            Self::Verb(_)
            | Self::Move
            | Self::MoveLeft
            | Self::MoveRight
            | Self::MoveUp
            | Self::MoveDown
            | Self::ShiftLayer
            | Self::Map
            | Self::Inventory
            | Self::Reset
            | Self::PartyReturn
            | Self::Start
            | Self::AimStick => false,
        }
    }
}
