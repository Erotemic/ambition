//! The `InputAction` leafwing action enum. The binding
//! layer maps physical keys and sticks onto it, then folds it into the
//! device-agnostic `ControlFrame`/`MenuInputFrame`.

#[cfg(feature = "input")]
use super::*;

/// Logical player/sandbox inputs understood by the Bevy adapter layer.
///
/// `Move` is dual-axis so analog sticks and virtual D-pads can feed a single
/// movement vector. The cardinal `Move*` button actions intentionally duplicate
/// the directional bindings so systems can still detect edge-triggered gestures
/// such as double-tap-down fast fall and double-tap-up door activation.
///
/// Menu navigation has its own `MenuNavigate*` / `MenuSelect` / `MenuBack`
/// actions, so menu confirm does not need "Jump" and all menu keys flow
/// through one seam. The renderer reads `MenuAxisFrame`, not this enum.
///
/// The action IDs are available in menu models without device input.
#[cfg_attr(feature = "input", derive(Actionlike))]
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, bevy::prelude::Reflect)]
pub enum InputAction {
    #[cfg_attr(feature = "input", actionlike(DualAxis))]
    Move,
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    Jump,
    /// A jump that is a SHORT HOP however long it is held: a jump press with
    /// no hold, so a body whose jump squat decides the hop
    /// (`AxisJumpLaw::SquatDecided`) launches the short one. Ultimate added
    /// the same button because a release inside a 3-frame squat is hard.
    ShortHop,
    Attack,
    /// Device-side strong-attack hint. It is intentionally separate from the
    /// character action-slot vocabulary: the sim combines it with Attack and
    /// authoritative flick history to classify tilt versus smash.
    StrongAttack,
    /// The shared dodge/dash press (the burst channel). The controlled body's
    /// `BurstManeuver` decides what one press does.
    Burst,
    Blink,
    /// Player signature special. A dedicated slot, distinct from [`Self::Blink`].
    /// Default binding: a per-preset keyboard key. The gamepad has no binding
    /// yet because the face and shoulder buttons are all assigned.
    Special,
    /// The shield action. Old settings that name it `QuickAction` are
    /// migrated on load by `ControlSettings::clamp_all` (see `RENAMED_ACTIONS`).
    Shield,
    /// Grab: press to attempt a capture. It starts an authored grab move. If
    /// that move's active window acquires a body, the two enter a capture
    /// relationship that outlives the move.
    ///
    /// It is not a variant of [`Self::Attack`]: a grab beats a guard, and a
    /// shared button would make "may grab" and "may swing" one permission.
    Grab,
    /// Taunt: press to express, at the cost of standing still. It is not a
    /// modifier on Attack, because a taunt is not a swing.
    Taunt,
    Interact,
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
    /// It is its own action, not [`Self::Modifier`]: the modifier is a body's
    /// slot, which a technique may hold, and the shift layer is the device's
    /// own chord. `ControlSettings` migrates a saved remap of the old name,
    /// `Walk`.
    ShiftLayer,
    Modifier,
    Utility,
    Map,
    Inventory,
    Pogo,
    Reset,
    PartyReturn,
    Start,
    /// Player projectile / spell action. Default binding: `F` (keyboard) and
    /// the gamepad West face button (shared with Attack when no projectile is
    /// unlocked).
    Projectile,
    /// Toggle player trail emission.
    ///
    /// The physical binding lives in the keyboard preset. It is separate from
    /// projectile input: the trail is a persistent drawing mode, so a press
    /// edge starts or stops it.
    TrailToggle,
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
    MenuPageRight,
    #[cfg_attr(feature = "input", actionlike(DualAxis))]
    MenuStick,
    /// Analog right-trigger value (0..=1). Hysteresis thresholds derive the
    /// burst press edge, so a worn trigger held above the threshold does not
    /// retrigger the burst.
    #[cfg_attr(feature = "input", actionlike(Axis))]
    BurstAnalog,
    /// Analog right-stick aim. The aim deadzone applies here, before blink
    /// aim reads it, so a drifting stick does not move the blink target.
    #[cfg_attr(feature = "input", actionlike(DualAxis))]
    AimStick,
}

impl InputAction {
    /// Whether a game chooses to have this action ([`crate::GameControls`]):
    /// a verb of a body. Movement, the pause and menu buttons and the shift
    /// layer are of every game.
    ///
    /// The match is exhaustive so each new action must choose a side.
    pub fn is_game_verb(self) -> bool {
        match self {
            Self::Jump
            | Self::ShortHop
            | Self::Attack
            | Self::StrongAttack
            | Self::Burst
            | Self::BurstAnalog
            | Self::Blink
            | Self::Special
            | Self::Shield
            | Self::Grab
            | Self::Taunt
            | Self::Interact
            | Self::Modifier
            | Self::Utility
            | Self::Pogo
            | Self::Projectile
            | Self::TrailToggle => true,
            Self::Move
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
            | Self::MenuNavigateUp
            | Self::MenuNavigateDown
            | Self::MenuNavigateLeft
            | Self::MenuNavigateRight
            | Self::MenuSelect
            | Self::MenuBack
            | Self::MenuPageLeft
            | Self::MenuPageRight
            | Self::MenuStick
            | Self::AimStick => false,
        }
    }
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
            | Self::MenuPageRight
            | Self::MenuStick => true,
            Self::Move
            | Self::MoveLeft
            | Self::MoveRight
            | Self::MoveUp
            | Self::MoveDown
            | Self::Jump
            | Self::ShortHop
            | Self::Attack
            | Self::StrongAttack
            | Self::Burst
            | Self::Blink
            | Self::Special
            | Self::Shield
            | Self::Grab
            | Self::Taunt
            | Self::Interact
            | Self::ShiftLayer
            | Self::Modifier
            | Self::Utility
            | Self::Map
            | Self::Inventory
            | Self::Pogo
            | Self::Reset
            | Self::PartyReturn
            | Self::Start
            | Self::Projectile
            | Self::TrailToggle
            | Self::BurstAnalog
            | Self::AimStick => false,
        }
    }
}
