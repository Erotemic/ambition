//! Agent-facing action vocabulary and conversion into the engine-owned `ControlFrame`.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_platformer2d::sim::ControlFrame;

/// Action emitted by an RL agent / scripted driver every tick.
///
/// Fields mirror the engine-relevant subset of `ControlFrame` — held vs
/// pressed flags are kept because the sandbox uses both edges (a held
/// jump glides; a pressed jump kicks off the buffered jump path). The
/// `aim_x` / `aim_y` knobs feed precision-blink aim when blink is held.
///
/// Defaults are all-zero / all-false: a `do nothing` action. Constructed
/// fields can be set individually since most agent policies emit a
/// sparse per-frame intent (e.g. just `move_x = 1.0` for "walk right").
#[derive(Clone, Copy, Debug, Default)]
pub struct AgentAction {
    pub move_x: f32,
    pub move_y: f32,
    /// Edge-triggered "just pressed left this frame" in the raw input/screen
    /// frame. Most agents can leave this false; it exists for gesture tests
    /// under rotated control mappings.
    pub left_pressed: bool,
    /// Edge-triggered "just pressed right this frame" in the raw input/screen
    /// frame.
    pub right_pressed: bool,
    /// Edge-triggered "just pressed up this frame". The desktop
    /// input pipeline sets this from `actions.just_pressed(MoveUp)`;
    /// agents that want to fire an Up gesture (door tap, ladder
    /// entry) set this to true on a single frame and back to false
    /// on subsequent frames. The continuous `move_y` axis still
    /// drives gameplay reads that need held-state.
    pub up_pressed: bool,
    /// Edge-triggered "just pressed down this frame". Same shape as
    /// `up_pressed`; setting it true every frame would re-trigger
    /// the double-tap-down → MorphBall gesture incorrectly.
    pub down_pressed: bool,
    pub jump: bool,
    pub jump_held: bool,
    pub jump_released: bool,
    pub dash: bool,
    pub attack: bool,
    pub attack_held: bool,
    pub attack_released: bool,
    /// Device-independent attack STRENGTH, three-valued like the control frame's.
    ///
    /// ⛔⛔ IT WAS A BOOL, and the bool could not say `Tilt`. A right-stick tilt
    /// mode forces a tilt at full deflection — a real device setting since
    /// 2026-08-31 — and `trace_replay` translated every recorded `Tilt` through
    /// this field into `Auto`, where a full stick deflection resolves back to
    /// `Smash`. A replay that changes the move is not a behaviour-preserving
    /// replay.
    pub attack_strength: ambition_platformer2d::sim::AttackStrengthHint,
    /// Was this press aimed by the SECOND stick? With it, `attack_aim` points the
    /// attack; without it the movement axis does. A scripted action normally
    /// leaves this `false` and steers with the movement axis — trace replay is
    /// what needs to say otherwise.
    pub attack_from_aim_stick: bool,
    /// The C-stick direction that press was thrown in, screen axes. Meaningless
    /// unless `attack_from_aim_stick`.
    pub attack_aim: (f32, f32),
    /// Signature special (`ambition_input::verbs::SPECIAL`). A dedicated slot since the
    /// `special_pressed = blink_pressed` alias was retired: pressing `blink` no
    /// longer fires a body's special, so an agent/scripted driver sets THIS to
    /// command the special (the folded player bubble_shield, a boss's authored
    /// content special via `dispatch_boss_special`, …).
    pub special: bool,
    /// The special button STAYS DOWN this frame. The sustain beside
    /// [`Self::special`]'s edge, and the only way a scripted driver or a policy
    /// can charge a held neutral special: the edge starts the move and this is
    /// what keeps its timeline frozen.
    pub special_held: bool,
    pub blink: bool,
    pub blink_held: bool,
    pub blink_released: bool,
    pub pogo: bool,
    pub interact: bool,
    /// Interact button HELD this frame (sustain), distinct from the `interact`
    /// rising edge. Hold gestures (e.g. possession's ~2s Down+Interact) read the
    /// held state; a real held button reports both (edge on frame one, held
    /// throughout). RL/scripted agents that only tap leave this false.
    pub interact_held: bool,
    pub projectile: bool,
    pub projectile_held: bool,
    pub projectile_released: bool,
    pub fly_toggle: bool,
    pub reset: bool,
    pub return_to_leader: bool,
    pub party_preference: ambition_platformer2d::sim::PartyControlPreference,
    pub start: bool,
    /// A press at the activity the body sits at. See `ControlFrame::activity`.
    pub activity: ambition_platformer2d::sim::ActivityPress,
    /// Rising edge of the participant's confirm, which dismisses a cutscene's
    /// dialogue beat. See `ControlFrame::confirm_pressed`.
    pub confirm: bool,
    /// The participant's cancel held, which skips a cutscene once held long
    /// enough. See `ControlFrame::cancel_held`.
    pub cancel_held: bool,
    /// Rising edge of the modifier slot — the sustained-technique control slot.
    pub modifier: bool,
    /// Modifier slot held this frame. A body's own rules decide what sustaining
    /// it does, so a headless driver can exercise a hold-driven technique
    /// (a locomotion mode, a stance) exactly as a device would.
    pub modifier_held: bool,
    pub aim_x: f32,
    pub aim_y: f32,
}

impl AgentAction {
    /// Convenience constructor for tests / agent policies that only set
    /// the horizontal axis.
    pub fn move_x(value: f32) -> Self {
        Self {
            move_x: value,
            ..Self::default()
        }
    }

    /// Convenience: a pressed-this-frame jump with held kept on.
    pub fn jump() -> Self {
        Self {
            jump: true,
            jump_held: true,
            ..Self::default()
        }
    }

    /// Convenience: pressed-this-frame reset.
    pub fn reset() -> Self {
        Self {
            reset: true,
            ..Self::default()
        }
    }
}

impl From<AgentAction> for ControlFrame {
    fn from(a: AgentAction) -> Self {
        ControlFrame {
            // An RL/scripted action carries no settings, so this conversion has
            // no policy to state and leaves the default.
            //
            // ⛔⛤ **AND THE DEFAULT IS NOT THE ANSWER THE HARNESS SHOULD SHIP —
            // THIS COMMENT USED TO CLAIM IT WAS.** It said "the same answer
            // every harness got before this field existed, when the readers
            // asked a resource that a headless fixture never wrote", and that
            // was false: `Platformer2dSimHarness::set_movement_frame_mode`
            // writes `SeatControlFrameModes` for exactly that reason, so the
            // readers DID see a configured mode. Five `gravity_symmetry_room`
            // arms measured the difference. ⇒ `Platformer2dSimHarness::step`
            // stamps the seat's resolved policy over this default, because the
            // harness is the capture stage; a caller building a `ControlFrame`
            // from an `AgentAction` by hand and driving `step_frame` with it is
            // stating the default deliberately.
            control_frame_modes: Default::default(),
            axis_x: a.move_x,
            axis_y: a.move_y,
            // up_pressed / down_pressed are edge-triggered (just- pressed) on the desktop input
            // pipeline. Auto-deriving them from move_y > 0.5 every frame breaks gestures that
            // depend on the edge: register_down_tap reads down_pressed each tick and treats
            // every consecutive true as a fresh tap, which fires double-tap-down → MorphBall on
            // the second held frame.
            //
            // Fix: leave these fields neutral (false) by default in
            // the AgentAction → ControlFrame conversion. Agents that
            // genuinely want to fire an Up / Down edge can set the
            // explicit `up_pressed` / `down_pressed` fields on
            // AgentAction (added below) once-per-edge and the
            // converter forwards them. The continuous axis still
            // drives `axis_y` so gameplay reads (crouch, fast-fall,
            // ladder-climb) keep working.
            left_pressed: a.left_pressed,
            right_pressed: a.right_pressed,
            up_pressed: a.up_pressed,
            down_pressed: a.down_pressed,
            fast_fall_pressed: false,
            // ⭐ CARRIED, NOT TRANSLATED. This narrowed a three-valued hint
            // through a bool and back, so `Tilt` came out `Auto` — and `Auto` at
            // full deflection resolves to `Smash`, silently turning a replayed
            // tilt into a smash.
            attack_strength_hint: a.attack_strength,
            // A scripted action usually has no second stick and steers with the
            // movement axis; a REPLAY of a C-stick press does, and says so.
            attack_from_aim_stick: a.attack_from_aim_stick,
            attack_aim_x: a.attack_aim.0,
            attack_aim_y: a.attack_aim.1,
            reset_pressed: a.reset && !a.return_to_leader,
            return_to_leader_pressed: a.return_to_leader,
            party_preference: a.party_preference,
            start_pressed: a.start,
            aim_x: a.aim_x,
            aim_y: a.aim_y,
            confirm_pressed: a.confirm,
            cancel_held: a.cancel_held,
            // A scripted action is an eligible supply; it has no capture.
            input_interrupted: false,
            activity: a.activity,
            buttons: ControlButtons::NONE
                .press_if(ControlButton::JUMP, a.jump)
                .hold_if(ControlButton::JUMP, a.jump_held)
                .release_if(ControlButton::JUMP, a.jump_released)
                .press_if(ControlButton::BURST, a.dash)
                .press_if(ControlButton::BLINK, a.blink)
                .hold_if(ControlButton::BLINK, a.blink_held)
                .release_if(ControlButton::BLINK, a.blink_released)
                // Dedicated special slot (the alias `special_pressed = blink_pressed`
                // is retired): agents fire the special through `a.special`, not blink.
                .press_if(ControlButton::SPECIAL, a.special)
                .hold_if(ControlButton::SPECIAL, a.special_held)
                .press_if(ControlButton::ATTACK, a.attack)
                .hold_if(ControlButton::ATTACK, a.attack_held)
                .release_if(ControlButton::ATTACK, a.attack_released)
                .press_if(ControlButton::POGO, a.pogo)
                .press_if(ControlButton::UTILITY, a.fly_toggle)
                .press_if(ControlButton::INTERACT, a.interact)
                .hold_if(ControlButton::INTERACT, a.interact_held)
                .press_if(ControlButton::PROJECTILE, a.projectile)
                .hold_if(ControlButton::PROJECTILE, a.projectile_held)
                .release_if(ControlButton::PROJECTILE, a.projectile_released)
                // false like `shield_held` beside it, and for the same reason: the
                // RL action space does not carry this verb yet. Adding it means
                // widening `AgentAction` and retraining against a larger space, which
                // is a decision about the harness rather than a line in a converter.
                // Same reason as `grab_pressed` above, and one more: an agent has
                // nothing to gain from a taunt, which is what a taunt is.
                .hold_if(ControlButton::MODIFIER, a.modifier_held)
                .press_if(ControlButton::MODIFIER, a.modifier),
        }
    }
}

#[cfg(test)]
mod action_tests;
