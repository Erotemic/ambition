//! Device-agnostic per-frame control vocabulary.
//!
//! `ControlFrame` is the brain-facing snapshot a controller, replay, netcode
//! peer, touch bridge, or scripted test emits for one actor-control slot. The
//! device adapters that *build* it live above this crate (`ambition_input`,
//! touch, replay, etc.); the body/brain contracts that *consume* it live here
//! and in `ambition_characters`. Keeping the struct at the engine foundation
//! prevents controller vocabulary from leaking upward into reusable character
//! brains.

use crate::ControlButton;
#[cfg(test)]
use crate::ControlButtons;
use bevy_ecs::prelude::Resource;

use crate::RawDirectionEdges;

/// What a device asks the attack interpreter to make of this press.
///
/// ⭐⭐ THREE-VALUED BECAUSE THE OLD BOOL WAS ONE-WAY. `attack_strong_hint` could
/// force a Smash and nothing could force a Tilt, so on a tilt-stick — a
/// right-stick mode whose whole purpose is throwing tilts at full deflection —
/// the deflection itself registered as a flick and the interpreter returned
/// Smash anyway. A full deflection could never be a tilt.
///
/// ⛔ THE ALTERNATIVE WAS SPOOFING STICK HISTORY, and it is the reason this is a
/// hint rather than a device trick: a right-stick adapter that wanted a tilt
/// would have had to feed the interpreter a deflection small enough not to arm
/// the flick, which throws away the direction the player actually pushed.
///
/// Device-independent. A C-stick adapter, a dedicated key, a replay, a remote
/// peer or an RL policy may set it; the multi-tick flick history stays sim-side
/// and is never streamed as resolved state.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum AttackStrengthHint {
    /// Let the interpreter decide from the stick's own flick history. What every
    /// ordinary attack button asks for.
    #[default]
    Auto,
    /// This press is a TILT however hard the stick is pushed.
    Tilt,
    /// This press is a SMASH even with no flick behind it.
    Smash,
    /// This press is never a smash. It is not a `Tilt`: from a run it is still
    /// a dash attack. An attack button asks for this when the player turned
    /// the flick off.
    NoSmash,
}

impl AttackStrengthHint {
    /// Which of two presses in one tick wins, by its hint.
    ///
    /// ⭐ AN EXPLICIT HINT BEATS `Auto`, and `Smash` beats `Tilt`. A tick that
    /// saw both sticks is a tick the player pressed both, and the stronger
    /// reading is the one that cannot be recovered by pressing again. The hint
    /// chooses a whole press; see `ControlFrame::qualified_press`.
    pub fn rank(self) -> u8 {
        match self {
            Self::Auto | Self::NoSmash => 0,
            Self::Tilt => 1,
            Self::Smash => 2,
        }
    }
}

/// Per-frame snapshot of semantic controller input feeding actor brains.
///
/// This is intentionally device-free: there are no keyboards, gamepads,
/// touch events, or Leafwing actions here. Visible builds populate it from
/// `ambition_input`; headless tests, replay, and future netcode can populate it
/// directly.
///
/// Local-primary adapter: the host still keeps one global `ControlFrame` resource at the
/// device edge for the local primary input, then publishes that finalized value into
/// `ambition_platformer2d::characters::control::SlotControls`. The type itself is slot-neutral; no copy is
/// stored on the controlled body.
#[derive(
    Resource, Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize,
)]
#[serde(default)]
pub struct ControlFrame {
    pub axis_x: f32,
    pub axis_y: f32,
    /// The verbs' buttons, by number. The frame does not know what one is for:
    /// see [`ControlButton`](crate::ControlButton) and [`Self::pressed`].
    pub buttons: crate::ControlButtons,
    /// Movement-left input was newly pressed this frame in the raw input/screen
    /// frame. Directional gameplay gestures resolve this through
    /// `AccelerationFrame` before treating it as local left/right/up/down.
    pub left_pressed: bool,
    /// Movement-right input was newly pressed this frame in the raw input/screen
    /// frame.
    pub right_pressed: bool,
    /// Movement-up input was newly pressed this frame in the raw input/screen
    /// frame. The sandbox resolves this with the current controlled-body frame
    /// before using it for local-up gestures.
    pub up_pressed: bool,
    /// Movement-down input was newly pressed this frame in the raw input/screen
    /// frame. The sandbox resolves this with the current controlled-body frame
    /// before using it for local-down gestures.
    pub down_pressed: bool,
    /// Double-tap-down recognized by the sandbox input gesture detector.
    pub fast_fall_pressed: bool,
    /// What this press asks the attack interpreter to make of it — see
    /// [`AttackStrengthHint`].
    pub attack_strength_hint: AttackStrengthHint,
    /// This attack's DIRECTION came from the aim stick, not the movement stick.
    ///
    /// ⭐ A C-STICK ATTACK POINTS WHERE THE RIGHT STICK WENT, and the left stick
    /// keeps meaning "walk". Without this the two roles collide: `attack_axis`
    /// is the movement axis, so a right-stick attack would come out in whatever
    /// direction the player happened to be running.
    ///
    /// ⛔ A BOOL BECAUSE THE QUESTION REALLY HAS TWO ANSWERS — which of the two
    /// sticks aimed this press. A third source would make it a three-state
    /// field, and the field would have to change shape rather than alias.
    ///
    /// ⚠ MEANINGLESS WITHOUT an attack press. It qualifies a press; a frame
    /// with no press carries `false` and says nothing.
    pub attack_from_aim_stick: bool,
    /// The direction the C-stick was flicked, in SCREEN axes — the press's own
    /// direction, carried WITH the press.
    ///
    /// ⛔⛔ NOT `aim_x`/`aim_y`, AND THAT IS THE WHOLE POINT. The aim pair is a
    /// LEVEL: `merge_sample` takes the newest sample, so a stick already back at
    /// rest by the next device frame zeroed it — while `attack_pressed`,
    /// `attack_strength_hint` and `attack_from_aim_stick` are EDGES and survived.
    /// The press arrived armed and pointing nowhere, and `attack_axis` then fell
    /// back to the MOVEMENT axis: a flick right while running left threw the
    /// attack LEFT. A direction that qualifies an edge has to be latched like
    /// one.
    ///
    /// ⚠ MEANINGLESS WITHOUT `attack_from_aim_stick`, which is what says a press
    /// took its direction from this pair rather than from the movement stick.
    pub attack_aim_x: f32,
    /// See [`Self::attack_aim_x`]. Screen axes, so +Y is DOWN like every other
    /// axis pair on this frame.
    pub attack_aim_y: f32,
    /// How this seat's sticks map onto the controlled body's local frame.
    ///
    /// ⛔⛤ **IT TRAVELS WITH THE INPUT BECAUSE IT IS PART OF WHAT THE INPUT
    /// MEANS.** It lived in `SeatControlFrameModes`, a resource written from
    /// `Update` and never rollback-registered, so a resimulation of frame N read
    /// whatever the settings UI held NOW — "projected" is not "admitted", and a
    /// projection narrows who reads a mutable value while leaving the timeline
    /// question untouched.
    ///
    /// ⚠ THE OTHER REPAIR WAS TO RESOLVE THE DIRECTION AT CAPTURE and let the
    /// simulation see no mode at all. It is still available after this change
    /// and was NOT chosen here, because it is not behaviour-preserving:
    /// `resolve_input` reads the CURRENT gravity basis for two of its three
    /// modes (`ScreenRelative` projects onto `side`/`down`, `BodyRelativeAssist`
    /// reads `down.y`), and both shipped defaults are `ScreenRelative` under a
    /// `WorldFixed` camera. Baking a direction at capture would resolve the
    /// default player's gestures against a stale basis at every gravity flip,
    /// against that mode's own contract — "the body moves the way the stick
    /// points ON SCREEN at any gravity". Carrying the MODE keeps the basis live
    /// and changes no behaviour; it only makes the mode deterministic.
    pub control_frame_modes: crate::ControlFrameModes,
    pub reset_pressed: bool,
    /// Return the driven body through the session travel rules. This edge suppresses Reset.
    pub return_to_leader_pressed: bool,
    /// The leader's captured preference. The game decides whether to accept it.
    pub party_preference: crate::party_controls::PartyControlPreference,
    pub start_pressed: bool,
    /// Right stick / aim vector after deadzone is applied. Blink aim and any
    /// future twin-stick aiming should consume this instead of reading raw axes.
    pub aim_x: f32,
    pub aim_y: f32,
    /// Rising edge of the participant's CONFIRM (the menu-select binding, which
    /// includes the jump and interact keys). A playing cutscene reads it to
    /// dismiss a dialogue beat.
    ///
    /// ⛔ IT RIDES THE FRAME BECAUSE A DISMISS IS A PLAYER ACTION THAT CHANGES
    /// THE SIMULATION. It was a host resource written from `Update` and taken
    /// inside the sim, so a rewind across the press restored the cutscene and
    /// lost the press. On the frame it is part of the input a replay and a peer
    /// receive.
    pub confirm_pressed: bool,
    /// The participant's CANCEL held (the menu-back or reset binding). A playing
    /// cutscene accumulates it, on the simulation clock, into a skip. A level,
    /// not an edge: the skip is a hold.
    pub cancel_held: bool,
    /// The seat's gameplay input was captured (a menu, a pause, lost focus)
    /// at some point since the previous tick took this frame (IN5). An EDGE:
    /// it ORs through every sample of the tick and clears when the tick takes
    /// it, so a capture that opens and closes between two ticks still
    /// reaches the next one. A neutral frame is not an interruption, which
    /// is why this is a fact of its own: a continuation that needs the
    /// supply (a pending charge) is withdrawn on it, and a held level that
    /// resumes after it is not mistaken for the hold that began the charge.
    ///
    pub input_interrupted: bool,
    /// What the seat asks of the activity its body sits at (a card table, a
    /// stage). An EDGE: one tick takes it. It is on the frame because the
    /// answer changes the simulation: a replay and a peer receive it as they
    /// receive a jump.
    ///
    /// The last field because bincode encodes positionally.
    pub activity: ActivityPress,
}

/// One press at an activity: a verb and an amount, in one fixed-width word.
/// The activity owns the meaning of its verbs. Zero is no press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct ActivityPress(u32);

impl ActivityPress {
    pub const NONE: Self = Self(0);
    /// The verb that every activity has: get up.
    pub const LEAVE: Self = Self(0xff << 24);
    /// The largest amount a press carries.
    pub const MAX_AMOUNT: u32 = (1 << 24) - 1;

    /// Press `verb` (1 to 254; 255 is [`Self::LEAVE`]) with `amount`, which
    /// stops at [`Self::MAX_AMOUNT`].
    pub const fn new(verb: u8, amount: u32) -> Self {
        let amount = if amount > Self::MAX_AMOUNT { Self::MAX_AMOUNT } else { amount };
        Self((verb as u32) << 24 | amount)
    }

    /// The verb pressed, or `None` for no press.
    pub const fn verb(self) -> Option<u8> {
        match (self.0 >> 24) as u8 {
            0 => None,
            verb => Some(verb),
        }
    }

    pub const fn amount(self) -> u32 {
        self.0 & Self::MAX_AMOUNT
    }

    /// Of two presses in one tick, the newer one, except that a press to get
    /// up is never lost.
    #[must_use]
    pub fn merge_sample(self, sample: Self) -> Self {
        if self == Self::LEAVE || sample.verb().is_none() { self } else { sample }
    }
}

impl ControlFrame {
    /// Keep menu controls and discard gameplay controls when a surface captures input.
    #[must_use]
    pub fn menu_only(self) -> Self {
        Self {
            start_pressed: self.start_pressed,
            confirm_pressed: self.confirm_pressed,
            cancel_held: self.cancel_held,
            control_frame_modes: self.control_frame_modes,
            party_preference: self.party_preference,
            input_interrupted: self.input_interrupted,
            activity: self.activity,
            ..Self::default()
        }
    }

    pub fn raw_direction_edges(self) -> RawDirectionEdges {
        RawDirectionEdges::new(
            self.left_pressed,
            self.right_pressed,
            self.up_pressed,
            self.down_pressed,
        )
    }

    /// The attack press this tick keeps, chosen WHOLE from one sample (IN3):
    /// its strength hint, whether the aim stick aimed it and that stick's
    /// flicked direction. A tick holds one attack opportunity, so of two
    /// presses the stronger hint wins (`Smash > Tilt > Auto`) and a tie goes
    /// to the newer one. Fields from different presses never mix: Smash-left
    /// then Tilt-right is Smash-left, not a Smash-right nobody pressed.
    ///
    /// Only a sample that carries the press qualifies one, so a later held
    /// modifier or a neutral sample cannot raise or erase an earlier press. A
    /// press without the aim stick keeps its policy of reading the movement
    /// level at interpretation; it carries no direction here.
    fn qualified_press(self, sample: ControlFrame) -> ControlFrame {
        match (self.pressed(ControlButton::ATTACK), sample.pressed(ControlButton::ATTACK)) {
            (true, true) if self.attack_strength_hint.rank() > sample.attack_strength_hint.rank() => self,
            (_, true) => sample,
            _ => self,
        }
    }

    /// Merge a newer device sample into `self`, the frame accumulated so far
    /// within one sim tick.
    ///
    /// Levels (axes, aim, each held button) take the LATEST sample: a stick
    /// released mid-tick is released. Edges (each
    /// press and release) OR together, so a tap that begins and ends between two sim
    /// ticks is never swallowed.
    #[must_use]
    pub fn merge_sample(self, sample: ControlFrame) -> ControlFrame {
        let press = self.qualified_press(sample);
        ControlFrame {
            // Levels — latest wins. The frame-mode policy is a level and not an
            // edge: it is the seat's standing preference, so two device samples
            // inside one tick cannot disagree about it in practice, and if they
            // ever did the later one is the one the human just chose.
            control_frame_modes: sample.control_frame_modes,
            party_preference: sample.party_preference,
            axis_x: sample.axis_x,
            axis_y: sample.axis_y,
            aim_x: sample.aim_x,
            aim_y: sample.aim_y,
            left_pressed: self.left_pressed | sample.left_pressed,
            right_pressed: self.right_pressed | sample.right_pressed,
            up_pressed: self.up_pressed | sample.up_pressed,
            down_pressed: self.down_pressed | sample.down_pressed,
            fast_fall_pressed: self.fast_fall_pressed | sample.fast_fall_pressed,
            // ⭐ ONE WINNING PRESS, WHOLE: its strength, which stick aimed it
            // and the direction that stick was flicked. See `qualified_press`.
            attack_strength_hint: press.attack_strength_hint,
            attack_from_aim_stick: press.attack_from_aim_stick,
            attack_aim_x: press.attack_aim_x,
            attack_aim_y: press.attack_aim_y,
            reset_pressed: (self.reset_pressed | sample.reset_pressed)
                && !(self.return_to_leader_pressed | sample.return_to_leader_pressed),
            return_to_leader_pressed: self.return_to_leader_pressed | sample.return_to_leader_pressed,
            start_pressed: self.start_pressed | sample.start_pressed,
            confirm_pressed: self.confirm_pressed | sample.confirm_pressed,
            cancel_held: sample.cancel_held,
            input_interrupted: self.input_interrupted | sample.input_interrupted,
            activity: self.activity.merge_sample(sample.activity),
            buttons: self.buttons.merge_sample(sample.buttons),
        }
    }

    /// The frame with every edge cleared and every level kept.
    ///
    /// What survives a tick's consumption of the latch: a held stick stays held
    /// into the next tick even if no new device sample arrived, while a press
    /// fires exactly once.
    #[must_use]
    pub fn levels_only(self) -> ControlFrame {
        ControlFrame {
            control_frame_modes: self.control_frame_modes,
            party_preference: self.party_preference,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            aim_x: self.aim_x,
            aim_y: self.aim_y,
            cancel_held: self.cancel_held,
            buttons: self.buttons.levels_only(),
            ..ControlFrame::default()
        }
    }
}

/// Latches frame-rate device samples until the next simulation tick.
///
/// Levels use the newest sample while edges accumulate. The first tick drains
/// accumulated edges; additional ticks before another device sample see levels
/// only, so sub-tick taps are neither lost nor repeated. Headless, replay, and
/// rollback paths author per-tick [`ControlFrame`] values directly and do not
/// use this latch.
///
/// This is one row of `ambition_platformer2d::characters::control::SlotControlLatches`, not a
/// standalone resource. Device publication and simulation consumption must stay
/// explicitly ordered.
#[derive(Clone, Copy, Debug, Default)]
pub struct ControlFrameLatch {
    accumulated: ControlFrame,
    /// Whether a DEVICE has ever fed this latch.
    ///
    /// STICKY, and that is the whole subtlety. The question is not "did a
    /// device speak this frame" — a tick that samples nothing must still hand
    /// over the retained levels, or a held direction sticks on forever. The
    /// question is "does this composition HAVE a device feeding this latch at
    /// all". Once one does, the latch speaks for the frame from then on.
    ///
    /// Silence is not a request (the same rule `drive_control_frame` learned the hard way about
    /// `PendingSeatInputs`).
    device_seen: bool,
}

impl ControlFrameLatch {
    /// Discard gameplay input without losing menu edges that await a simulation tick,
    /// and record that the supply was interrupted (IN5).
    pub fn suppress_gameplay(&mut self) {
        self.accumulated = self.accumulated.menu_only();
        self.accumulated.input_interrupted = true;
    }

    /// Fold one device sample in. Levels overwrite; edges stick.
    pub fn accumulate(&mut self, sample: ControlFrame) {
        self.accumulated = self.accumulated.merge_sample(sample);
        self.device_seen = true;
    }

    /// Whether a device feeds this latch at all, so it speaks for the frame.
    ///
    /// A consumer that would OVERWRITE another writer's frame must ask this
    /// first: an untouched latch means "no device is wired to this latch", not
    /// "the device said nothing". Sticky by design — see the field.
    pub fn is_device_authority(&self) -> bool {
        self.device_seen
    }

    /// Hand the accumulated frame to a tick, retaining levels for the next one.
    pub fn take(&mut self) -> ControlFrame {
        let frame = self.accumulated;
        self.accumulated = frame.levels_only();
        frame
    }

    /// The frame a tick would currently take. Test/debug only.
    pub fn peek(&self) -> ControlFrame {
        self.accumulated
    }
}

#[cfg(test)]
mod latch_tests {
    use crate::{ControlButton, ControlButtons};
    use super::{AttackStrengthHint, ControlFrame, ControlFrameLatch};

    #[test]
    fn a_menu_tap_survives_gameplay_suppression_until_one_tick_takes_it() {
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame {
            axis_x: 1.0,
            confirm_pressed: true,
            start_pressed: true,
            cancel_held: true,
            buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::ATTACK),
            ..ControlFrame::default()
        });
        latch.suppress_gameplay();
        latch.accumulate(ControlFrame::default());
        latch.suppress_gameplay();
        let tick = latch.take();
        assert!(tick.confirm_pressed && tick.start_pressed);
        assert!(!tick.pressed(ControlButton::ATTACK) && !tick.held(ControlButton::ATTACK) && !tick.cancel_held);
        assert_eq!(tick.axis_x, 0.0);
        assert!(latch.is_device_authority());
        let next = latch.take();
        assert!(!next.confirm_pressed && !next.start_pressed);
    }

    /// IN5: a capture that opens and closes between two ticks still reaches
    /// the next tick, once, beside the levels that resumed after it.
    #[test]
    fn a_capture_between_two_ticks_reaches_the_next_one_once() {
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame { buttons: ControlButtons::NONE.hold(ControlButton::PROJECTILE), ..ControlFrame::default() });
        assert!(!latch.take().input_interrupted, "an ordinary hold is no interruption");
        latch.suppress_gameplay();
        latch.accumulate(ControlFrame { buttons: ControlButtons::NONE.hold(ControlButton::PROJECTILE), ..ControlFrame::default() });
        let tick = latch.take();
        assert!(tick.input_interrupted && tick.held(ControlButton::PROJECTILE), "the resumed hold arrives with the interruption");
        assert!(!latch.take().input_interrupted, "the interruption is taken once");
    }

    /// A press at a table is made while the table has the seat's input, so
    /// the capture keeps it, and one tick takes it.
    #[test]
    fn an_activity_press_survives_the_capture_and_is_taken_once() {
        use super::ActivityPress;
        let raise = ActivityPress::new(4, 120);
        assert_eq!((raise.verb(), raise.amount()), (Some(4), 120));
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame { activity: raise, ..ControlFrame::default() });
        latch.suppress_gameplay();
        latch.accumulate(ControlFrame::default());
        assert_eq!(latch.take().activity, raise);
        assert_eq!(latch.take().activity, ActivityPress::NONE);
        assert_eq!(ActivityPress::LEAVE.merge_sample(raise), ActivityPress::LEAVE);
    }

    /// A tap that opens and closes between two ticks must still reach the sim.
    #[test]
    fn a_sub_tick_tap_survives_the_latch() {
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame {
            buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP),
            ..ControlFrame::default()
        });
        // ... and the button is already back up by the next rendered frame.
        latch.accumulate(ControlFrame::default());

        let tick = latch.take();
        assert!(tick.pressed(ControlButton::JUMP), "the press edge must survive the release");
        assert!(
            !tick.held(ControlButton::JUMP),
            "but the level must reflect the LATEST sample"
        );
    }

    #[test]
    fn a_sub_tick_attack_tap_preserves_both_edges_and_latest_level() {
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame {
            attack_strength_hint: AttackStrengthHint::Smash,
            buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::ATTACK),
            ..ControlFrame::default()
        });
        latch.accumulate(ControlFrame {
            buttons: ControlButtons::NONE.release(ControlButton::ATTACK),
            ..ControlFrame::default()
        });

        let tick = latch.take();
        assert!(tick.pressed(ControlButton::ATTACK));
        assert!(tick.released(ControlButton::ATTACK));
        assert_eq!(tick.attack_strength_hint, AttackStrengthHint::Smash);
        assert!(!tick.held(ControlButton::ATTACK));

        let next = latch.take();
        assert!(!next.pressed(ControlButton::ATTACK));
        assert!(!next.released(ControlButton::ATTACK));
        assert_eq!(next.attack_strength_hint, AttackStrengthHint::Auto);
        assert!(!next.held(ControlButton::ATTACK));
    }

    /// ⛔⛔ A C-STICK FLICK THAT RECENTERS BEFORE THE TICK KEEPS ITS PRESS AND
    /// MUST KEEP ITS DIRECTION.
    ///
    /// The press, the strength and `attack_from_aim_stick` are EDGES and survive
    /// the recenter. The direction rode `aim_x`/`aim_y`, which are LEVELS —
    /// latest sample wins — so a stick already back at rest by the next device
    /// sample delivered an armed C-stick attack pointing NOWHERE.
    ///
    /// ⭐ THE LEFT STICK IS HELD THE OTHER WAY ON PURPOSE. With the aim zeroed,
    /// `player::attack_axis` falls back to the movement axis, so the failure is
    /// not "an attack with no direction" — it is an attack thrown in the
    /// OPPOSITE direction to the one the player flicked. A fixture with a
    /// neutral left stick would have measured a much smaller bug.
    #[test]
    fn a_sub_tick_c_stick_flick_keeps_the_direction_it_was_flicked() {
        let mut latch = ControlFrameLatch::default();
        // Running left, flick the C-stick RIGHT.
        latch.accumulate(ControlFrame {
            axis_x: -1.0,
            aim_x: 1.0,
            attack_from_aim_stick: true,
            attack_aim_x: 1.0,
            attack_strength_hint: AttackStrengthHint::Tilt,
            buttons: ControlButtons::NONE.press(ControlButton::ATTACK),
            ..ControlFrame::default()
        });
        // The stick is already back at rest by the next device sample; the left
        // stick is still held left.
        latch.accumulate(ControlFrame {
            axis_x: -1.0,
            ..ControlFrame::default()
        });

        let tick = latch.take();
        assert!(tick.pressed(ControlButton::ATTACK), "the press edge survives");
        assert!(
            tick.attack_from_aim_stick,
            "and it is still a C-stick attack"
        );
        assert_eq!(tick.attack_strength_hint, AttackStrengthHint::Tilt);
        assert_eq!(
            (tick.attack_aim_x, tick.attack_aim_y),
            (1.0, 0.0),
            "the flick pointed RIGHT; a C-stick press must carry its own \
             direction, because the aim LEVEL is back at rest and the movement \
             axis points the other way"
        );
    }

    /// IN3: two qualified presses in one tick keep ONE of them whole. The
    /// stronger Smash-left wins over a later Tilt-right, and its direction
    /// comes with it; a later sample that carries no press (a held modifier's
    /// hint) cannot raise an earlier Tilt.
    #[test]
    fn two_qualified_presses_in_one_tick_keep_one_press_whole() {
        let c_stick = |x: f32, hint| ControlFrame {
            attack_from_aim_stick: true,
            attack_aim_x: x,
            attack_strength_hint: hint,
            buttons: ControlButtons::NONE.press(ControlButton::ATTACK),
            ..ControlFrame::default()
        };
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(c_stick(-1.0, AttackStrengthHint::Smash));
        latch.accumulate(c_stick(1.0, AttackStrengthHint::Tilt));
        let tick = latch.take();
        assert_eq!(
            (tick.attack_strength_hint, tick.attack_aim_x),
            (AttackStrengthHint::Smash, -1.0),
            "Smash-left then Tilt-right made a press nobody pressed"
        );

        latch.accumulate(c_stick(1.0, AttackStrengthHint::Tilt));
        latch.accumulate(ControlFrame {
            attack_strength_hint: AttackStrengthHint::Smash,
            buttons: ControlButtons::NONE.hold(ControlButton::MODIFIER),
            ..ControlFrame::default()
        });
        let tick = latch.take();
        assert_eq!(
            (tick.attack_strength_hint, tick.attack_aim_x),
            (AttackStrengthHint::Tilt, 1.0),
            "a sample without a press raised the earlier press's strength"
        );
    }

    /// Levels are the latest sample, never an OR.
    #[test]
    fn levels_take_the_latest_sample() {
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame {
            axis_x: 1.0,
            buttons: ControlButtons::NONE.hold(ControlButton::SHIELD),
            ..ControlFrame::default()
        });
        latch.accumulate(ControlFrame {
            axis_x: -0.5,
            ..ControlFrame::default()
        });

        let tick = latch.take();
        assert_eq!(tick.axis_x, -0.5);
        assert!(!tick.held(ControlButton::SHIELD));
    }

    /// When the sim runs several ticks inside one frame, one press fires once —
    /// but a held stick keeps holding.
    #[test]
    fn a_second_tick_in_the_same_frame_sees_levels_but_not_edges() {
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame {
            axis_x: 1.0,
            buttons: ControlButtons::NONE
                .press(ControlButton::ATTACK)
                .hold(ControlButton::ATTACK)
                .hold(ControlButton::JUMP),
            ..ControlFrame::default()
        });

        let first = latch.take();
        assert!(first.pressed(ControlButton::ATTACK));
        assert!(first.held(ControlButton::ATTACK));

        // No new device sample arrives before the catch-up tick.
        let second = latch.take();
        assert!(!second.pressed(ControlButton::ATTACK), "one press must not fire twice");
        assert!(second.held(ControlButton::ATTACK), "the attack level remains held");
        assert_eq!(second.axis_x, 1.0, "a held stick stays held");
        assert!(second.held(ControlButton::JUMP));
    }
}

#[cfg(test)]
mod latch_authority_tests {
    use super::*;

    /// An untouched latch is not a request for a neutral frame.
    ///
    /// The latch only becomes an authority over the tick's input once a device has fed it.
    #[test]
    fn a_latch_nobody_fed_is_not_an_authority() {
        let mut latch = ControlFrameLatch::default();
        assert!(
            !latch.is_device_authority(),
            "a fresh latch has heard from no device and must not claim the frame"
        );

        latch.accumulate(ControlFrame {
            buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP),
            ..ControlFrame::default()
        });
        assert!(
            latch.is_device_authority(),
            "a device sample makes it the authority"
        );

        let taken = latch.take();
        assert!(taken.pressed(ControlButton::JUMP), "the tick receives the accumulated edge");
        assert!(
            latch.is_device_authority(),
            "and it STAYS the authority: a tick that sampled nothing must still \
             receive the retained levels, or a held direction sticks on forever"
        );
    }

    /// A NEUTRAL sample still counts as a device speaking. "Nothing is pressed"
    /// is an answer, and a host that stops publishing it would leave the last
    /// held direction stuck on.
    #[test]
    fn a_neutral_sample_is_still_a_sample() {
        let mut latch = ControlFrameLatch::default();
        latch.accumulate(ControlFrame::default());
        assert!(
            latch.is_device_authority(),
            "a device that reports nothing pressed has still reported"
        );
    }
}

#[cfg(test)]
mod the_bytes_two_peers_exchange {
    //! Guard the bincode input bytes used by GGRS.
    //!
    //! The peer input format is positional and has no field names. A replay
    //! stream version does not establish peer input compatibility. These tests
    //! pin representative encoded values, including nonzero fields. The
    //! source-shape guard also checks field types and order because distinct
    //! Rust types can produce the same bincode bytes.
    //! GGRS expects the same encoded width for every input frame.

    use crate::{ControlButton, ControlButtons};
    use super::{AttackStrengthHint, ControlFrame};
    use crate::{ControlFrameModes, InputFrameMode};

    /// A frame chosen so the ENCODING is legible, because the default one is
    /// not.
    ///
    /// ⛔ `bincode::serialize(&ControlFrame::default())` is all ZERO
    /// bytes. Pinning that would catch a length change and nothing else: every
    /// falsy field is the same byte as every other, so a reordering among them,
    /// a changed enum discriminant and a swapped float would all leave it
    /// untouched. Every bool here alternates, the floats are distinct, and both
    /// enums take a NON-default variant — so field order, field width and each
    /// variant index are all visible in the hex below.
    fn a_frame_whose_encoding_is_legible() -> ControlFrame {
        ControlFrame {
            axis_x: -0.75,
            axis_y: 0.5,
            left_pressed: true,
            right_pressed: false,
            up_pressed: true,
            down_pressed: false,
            fast_fall_pressed: true,
            attack_strength_hint: AttackStrengthHint::Smash,
            attack_from_aim_stick: true,
            attack_aim_x: 0.25,
            attack_aim_y: -1.0,
            control_frame_modes: ControlFrameModes {
                movement: InputFrameMode::BodyRelativeStrict,
                aim: InputFrameMode::BodyRelativeAssist,
            },
            reset_pressed: true,
            return_to_leader_pressed: false,
            party_preference: crate::party_controls::PartyControlPreference::new(crate::party_controls::PartyTravelMode::AllMembers, true),
            start_pressed: false,
            aim_x: 0.125,
            aim_y: -0.375,
            confirm_pressed: true,
            cancel_held: false,
            input_interrupted: true,
            activity: super::ActivityPress::new(4, 120),
            buttons: ControlButtons::NONE
                .press(ControlButton::JUMP)
                .release(ControlButton::JUMP)
                .hold(ControlButton::BLINK)
                .press(ControlButton::SPECIAL)
                .press(ControlButton::ATTACK)
                .release(ControlButton::ATTACK)
                .press(ControlButton::POGO)
                .press(ControlButton::INTERACT)
                .press(ControlButton::PROJECTILE)
                .release(ControlButton::PROJECTILE)
                .press(ControlButton::GRAB)
                .hold(ControlButton::MODIFIER),
        }
    }

    /// The bytes a peer decodes for [`a_frame_whose_encoding_is_legible`].
    ///
    /// Readable as the struct: `000040bf` is `-0.75` little-endian, the three
    /// `u32`s after the axes are the buttons pressed, held and released, the runs
    /// of `0100`/`0001` are the alternating bools, `02000000` is
    /// `AttackStrengthHint::Smash` (bincode writes a unit variant as a `u32`
    /// index), and `01000000 02000000` are the two frame modes.
    const RECORDED: &str = "000040bf0000003f171900008002000003100000010001000102000000010000803e000080bf0100000002000000010008000000003e0000c0be01000178000004";

    /// One frame's bincode encoding, in bytes.
    ///
    /// ⛔ It is not `size_of::<ControlFrame>()`, which is 60. A previous version
    /// of this module pinned that number and described it as the wire.
    /// ⚠ Nor is it a stride `ggrs` stores anywhere: `InputBytes::zeroed` uses
    /// `serialized_size(&Default)` for placeholder buffers, and the decode side
    /// divides the received total by the player count. This constant is here so
    /// the width below is compared against a RECORDED number rather than against
    /// itself.
    // 65 since wire identity 12: one `u32`, `ControlFrame::activity`.
    const RECORDED_WIRE_BYTES: u64 = 65;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn the_bytes_a_peer_decodes_are_pinned() {
        let bytes = bincode::serialize(&a_frame_whose_encoding_is_legible())
            .expect("a ControlFrame serializes");
        assert_eq!(
            hex(&bytes),
            RECORDED,
            "\nTHE PEER INPUT PAYLOAD CHANGED SHAPE.\n\n\
             `ControlFrame` is `GgrsConfig::Input`, and `ggrs` puts it on the \
             wire with bincode -- these are the bytes the other host decodes. \
             Nothing versions them: `INPUT_STREAM_VERSION` deliberately exempts \
             added fields (see this type's own doc comment), the rollback dump \
             names the type without its fields, and the schema fingerprint \
             hashes that dump.\n\n\
             bincode is POSITIONAL, so what moves this is a field added, \
             removed or REORDERED, a field's width changing, or an enum gaining \
             a variant before an existing one. A `#[serde(rename)]` does not: \
             there are no field names in these bytes.\n\n\
             If the change is deliberate: re-record `RECORDED`, and say in the \
             commit message what a peer running the previous shape would decode \
             from the new payload. bincode has no field names to miss, so \
             `#[serde(default)]` supplies nothing here -- an inserted field \
             shifts the meaning of every byte after it. Whether the decode then \
             REFUSES or yields garbage is recorded as unestablished in \
             `docs/planning/queue.md`; either way it is not a refusal that names \
             the cause."
        );
    }

    /// ⭐⭐ **AMBITION'S OWN CONTRACT, NOT A `ggrs` GUARANTEE — AND THE
    /// DIFFERENCE MATTERS BECAUSE IT DECIDES WHO HAS TO HOLD IT.**
    ///
    /// `InputBytes::from_inputs` concatenates every local player's ACTUAL
    /// encoding into one payload and writes no per-player length.
    /// `to_player_inputs` therefore recovers the stride by dividing the received
    /// total by the player count. Its only validation is that the total IS
    /// divisible — so unequal widths are caught when the arithmetic happens not
    /// to work out, and are silent when it does.
    ///
    /// ⇒ Equal subdivision is only correct while every frame in a payload
    /// encodes to the SAME width, and nothing in `ggrs` enforces that: it is a
    /// property of `Config::Input`, which is this type. Give `ControlFrame` a
    /// `String`, a `Vec`, an `Option` or a data-carrying enum variant and one
    /// player's width starts depending on what they pressed — at which point
    /// player 2's slice begins mid-way through player 1's frame, with no checksum
    /// anywhere to notice.
    ///
    /// ⚠ A single-player payload is immune (the whole buffer is player zero's),
    /// which is exactly why this cannot wait for a witness: local multiplayer
    /// sharing one packet is where it would first appear.
    /// ⭐ The SOURCE half of the same contract is
    /// `check_absence_contracts.py::variants_carrying_data`, which refuses a
    /// data-carrying variant outright rather than recording it — a corpus-based
    /// byte test cannot construct a variant nobody has written yet.
    #[test]
    fn every_frame_encodes_to_the_same_width() {
        let default_size = bincode::serialized_size(&ControlFrame::default())
            .expect("a default ControlFrame has a serialized size");
        assert_eq!(
            default_size, RECORDED_WIRE_BYTES,
            "one frame's bincode width moved; every other frame is compared \
             against this one, so re-record it deliberately"
        );
        for (what, frame) in [
            ("default", ControlFrame::default()),
            ("legible", a_frame_whose_encoding_is_legible()),
            (
                "one float",
                ControlFrame {
                    axis_x: f32::MIN,
                    ..ControlFrame::default()
                },
            ),
            (
                "last enum variant",
                ControlFrame {
                    attack_strength_hint: AttackStrengthHint::Smash,
                    control_frame_modes: ControlFrameModes {
                        movement: InputFrameMode::BodyRelativeAssist,
                        aim: InputFrameMode::BodyRelativeAssist,
                    },
                    ..ControlFrame::default()
                },
            ),
        ] {
            assert_eq!(
                bincode::serialized_size(&frame).expect("serialized size"),
                default_size,
                "the `{what}` frame does not encode to the same width as the \
                 others, so a payload carrying more than one local player would \
                 be subdivided in the wrong places"
            );
        }
    }

    /// ⚠ THE MODULE'S OWN PREMISE: bincode is really what the transport uses. If
    /// the pinned `ggrs` ever changes serializer, or `ControlFrame` gains a
    /// hand-written `Serialize`, these bytes stop describing the wire.
    #[test]
    fn a_frame_survives_the_transports_own_round_trip() {
        let frame = a_frame_whose_encoding_is_legible();
        let bytes = bincode::serialize(&frame).expect("serialize");
        let back: ControlFrame = bincode::deserialize(&bytes).expect("deserialize");
        assert_eq!(
            back, frame,
            "a frame does not survive the round trip ggrs performs on it, so \
             the recorded bytes above are not what a peer would decode"
        );
    }

    /// The fact that kills the rename argument, asserted rather than asserted
    /// ABOUT: if a field name appeared in the encoding, a `#[serde(rename)]`
    /// would be a wire change and the old module would have been right.
    #[test]
    fn the_encoding_carries_no_field_names() {
        let bytes = bincode::serialize(&a_frame_whose_encoding_is_legible()).expect("serialize");
        for name in [
            &b"axis_x"[..],
            &b"dash_pressed"[..],
            &b"burst_pressed"[..],
            &b"attack_strength_hint"[..],
            &b"Smash"[..],
            &b"movement"[..],
        ] {
            assert!(
                !bytes.windows(name.len()).any(|window| window == name),
                "`{}` appears in the encoding, so it is name-based after all and \
                 a rename IS a wire change",
                String::from_utf8_lossy(name)
            );
        }
    }
    #[test]
    fn a_return_edge_dominates_reset_and_the_latch_keeps_the_party_preference() {
        let preference = crate::party_controls::PartyControlPreference::new(
            crate::party_controls::PartyTravelMode::Leader, true);
        let mut latch = super::ControlFrameLatch::default();
        latch.accumulate(ControlFrame { reset_pressed: true, ..Default::default() });
        latch.accumulate(ControlFrame { return_to_leader_pressed: true, party_preference: preference, ..Default::default() });
        let first = latch.take();
        assert!(first.return_to_leader_pressed);
        assert!(!first.reset_pressed);
        let next = latch.take();
        assert!(!next.return_to_leader_pressed && !next.reset_pressed);
        assert_eq!(next.party_preference, preference);
    }

}
