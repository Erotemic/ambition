//! The verbs of a platformer body, declared as any game declares its own.
//!
//! A verb is a name ([`Verb`]). The engine's [`InputAction`] holds the actions
//! of every game (movement, pause, menus) and knows no verb: Jump and Blink
//! are rows here, on the same terms as a verb a game declares in its own
//! crate with [`InputAction::verb`]. A game picks the ones it speaks
//! ([`crate::GameControls`]).
//!
//! The name is what a settings file stores for a remap, so a renamed verb
//! needs a row in `ControlSettings::migrate_renamed_actions`.

use crate::InputAction;

pub const JUMP: InputAction = InputAction::verb("Jump");
/// A jump that is a SHORT HOP however long it is held: a jump press with
/// no hold, so a body whose jump squat decides the hop
/// (`AxisJumpLaw::SquatDecided`) launches the short one. Ultimate added
/// the same button because a release inside a 3-frame squat is hard.
pub const SHORT_HOP: InputAction = InputAction::verb("ShortHop");
pub const ATTACK: InputAction = InputAction::verb("Attack");
/// Device-side strong-attack hint. It is intentionally separate from the
/// character action-slot vocabulary: the sim combines it with Attack and
/// authoritative flick history to classify tilt versus smash.
pub const STRONG_ATTACK: InputAction = InputAction::verb("StrongAttack");
/// The shared dodge/dash press (the burst channel). The controlled body's
/// `BurstManeuver` decides what one press does.
pub const BURST: InputAction = InputAction::verb("Burst");
/// Analog trigger value (0..=1) of the burst press. Hysteresis thresholds
/// derive the press edge, so a worn trigger held above the threshold does not
/// retrigger the burst. The catalog pairs it with [`BURST`]'s button.
pub const BURST_ANALOG: InputAction = InputAction::analog_verb("BurstAnalog");
pub const BLINK: InputAction = InputAction::verb("Blink");
/// A fighter's signature special, neutral or directional.
pub const SPECIAL: InputAction = InputAction::verb("Special");
/// Old settings that name it `QuickAction` are migrated on load by
/// `ControlSettings::clamp_all`.
pub const SHIELD: InputAction = InputAction::verb("Shield");
/// Grab: press to attempt a capture. It starts an authored grab move. If
/// that move's active window acquires a body, the two enter a capture
/// relationship that outlives the move.
///
/// It is not a variant of [`ATTACK`]: a grab beats a guard, and a shared
/// button would make "may grab" and "may swing" one permission.
pub const GRAB: InputAction = InputAction::verb("Grab");
/// Taunt: press to express, at the cost of standing still. It is not a
/// modifier on Attack, because a taunt is not a swing.
pub const TAUNT: InputAction = InputAction::verb("Taunt");
pub const INTERACT: InputAction = InputAction::verb("Interact");
/// A held slot a technique may use (a stance, a guard, a gait). It is not
/// [`InputAction::ShiftLayer`], which is the device's own chord.
pub const MODIFIER: InputAction = InputAction::verb("Modifier");
/// Fly toggle, form toggle and similar mode switches.
pub const UTILITY: InputAction = InputAction::verb("Utility");
pub const POGO: InputAction = InputAction::verb("Pogo");
/// Player projectile / spell action.
pub const PROJECTILE: InputAction = InputAction::verb("Projectile");
/// Toggle player trail emission: a persistent drawing mode, so a press edge
/// starts or stops it.
pub const TRAIL_TOGGLE: InputAction = InputAction::verb("TrailToggle");
