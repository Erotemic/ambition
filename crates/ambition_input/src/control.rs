//! Device adapters that build the engine-owned `ControlFrame` resource.
//!
//! The brain-facing [`ControlFrame`] vocabulary lives in
//! `ambition_platformer2d_core`. This module translates Leafwing
//! `InputAction` actions, control settings, and trigger
//! hysteresis into that frame. Headless, replay, and netcode callers can build
//! `ControlFrame` directly without this crate.

use ambition_platformer2d_core::{ControlButton, ControlButtons};
#[cfg(feature = "input")]
use leafwing_input_manager::prelude::ActionState;

#[cfg(feature = "input")]
use ambition_platformer2d_core::ControlFrame;

#[cfg(feature = "input")]
use crate::verbs;
#[cfg(feature = "input")]
use crate::actions::InputAction;

/// The largest movement magnitude the walk modifier permits.
///
/// Keep this below `LocomotionTuning::run_commit_frac` (default
/// [`ambition_platformer2d_core::movement::tuning::RUN_COMMIT_FRAC`], 0.55).
/// The simulation compares the magnitude with that value to select walk or
/// run, so a cap at or above it gives a "walk" that runs. A body that authors
/// a lower `run_commit_frac` runs while walk is held.
// Gated like its only use site. Without the gate, a standalone build of this
// crate (no default features) warns; the workspace build does not.
#[cfg(feature = "input")]
pub const WALK_AXIS_CAP: f32 = 0.5;

/// The verbs whose press, hold and release come from a device rule of their
/// own (the tap jump, the trigger's hysteresis, the attack stick). The rule is
/// the only writer of their buttons: a press can be added to a frame and not
/// taken from it, so a second writer would press twice, or release while held.
#[cfg(feature = "input")]
const RULED_BY_THE_DEVICE: [ControlButton; 3] = [ControlButton::JUMP, ControlButton::BURST, ControlButton::ATTACK];

/// Every other verb's button, as the device has it. No verb is named here, so
/// a verb of a game's own reaches the frame as Blink does.
#[cfg(feature = "input")]
fn verb_buttons(actions: &ActionState<InputAction>) -> ControlButtons {
    actions.all_action_data().keys().fold(ControlButtons::NONE, |buttons, action| {
        let Some(button) = action.button().filter(|button| !RULED_BY_THE_DEVICE.contains(button)) else {
            return buttons;
        };
        buttons
            .press_if(button, actions.just_pressed(action))
            .hold_if(button, actions.pressed(action))
            .release_if(button, actions.just_released(action))
    })
}

/// Build a gameplay control frame, applying configurable deadzones,
/// trigger hysteresis, and the burst-input mode from
/// [`crate::settings::ControlSettings`].
///
/// `burst_state` is the persistent trigger edge tracker for the player; it must
/// outlive a single frame so the hysteretic press/release semantics work. The
/// function returns the next state so the caller can store it back into a Bevy
/// resource.
#[cfg(feature = "input")]

pub fn read_gameplay_control_frame_with_settings(
    actions: &ActionState<InputAction>,
    controls: crate::settings::ControlFilters,
    edges: crate::settings::GameplayEdgeState,
) -> (ControlFrame, crate::settings::GameplayEdgeState) {
    let raw_move = actions.clamped_axis_pair(&InputAction::Move);
    // Deadzone first. The simulation reads stick magnitude as the gait
    // (`run * max_run_speed`, cut by `run_commit_frac`), so drift here would
    // make a body walk by itself.
    let (deadzoned_x, deadzoned_y) = crate::settings::ControlSettings::apply_deadzone(
        raw_move.x,
        raw_move.y,
        controls.left_stick_deadzone,
    );
    let axis = bevy::math::Vec2::new(deadzoned_x, deadzoned_y);

    // The shift layer. Shift + Move is a walk: the simulation reads stick
    // magnitude as the gait, and a digital source always gives 1.0, so without
    // this cap a keyboard or D-pad body cannot walk. Cap the magnitude; do not
    // scale it, so an analog tilt that is already a walk stays the same. The
    // rule is the same for every source bound to `Move`.
    //
    // Read `ShiftLayer`, not `Modifier`: the modifier is a body slot that a
    // technique may hold.
    let shift_held = actions.pressed(&InputAction::ShiftLayer);
    let axis = if shift_held {
        let magnitude = axis.length();
        if magnitude > WALK_AXIS_CAP {
            axis * (WALK_AXIS_CAP / magnitude)
        } else {
            axis
        }
    } else {
        axis
    };
    let left_pressed = actions.just_pressed(&InputAction::MoveLeft);
    let right_pressed = actions.just_pressed(&InputAction::MoveRight);
    let up_pressed = actions.just_pressed(&InputAction::MoveUp);
    let down_pressed = actions.just_pressed(&InputAction::MoveDown);

    // Burst press level: the larger of the analog right trigger and the binary
    // Burst button. The press/release thresholds from settings collapse
    // trigger jitter into one edge.
    //
    // Stored remaps use the action's `Debug` name, so
    // `settings::ControlSettings::migrate_renamed_actions` maps `"Dash"` to
    // `"Burst"`. The persisted `dash_input_mode` key stays pinned with
    // `#[serde(rename)]`.
    let raw_trigger = actions
        .value(&verbs::BURST_ANALOG)
        .clamp(0.0, 1.0);
    let burst_button_value = if actions.pressed(&verbs::BURST) {
        1.0
    } else {
        0.0
    };
    let trigger_value = raw_trigger.max(burst_button_value);
    let (next_burst_state, trigger_edge_pressed) = crate::settings::update_trigger_edge(
        edges.burst,
        trigger_value,
        controls.trigger_release_threshold,
        controls.trigger_press_threshold,
    );
    // The trigger is bound to the analog value and to the button, and the two
    // cross on different frames of one pull. So one edge tracker reads the
    // larger of both, and one pull is one press.
    let (burst_pressed, burst_held) = match controls.burst_input_mode {
        crate::settings::BurstInputMode::Trigger | crate::settings::BurstInputMode::Both => (
            trigger_edge_pressed,
            next_burst_state == crate::settings::TriggerEdgeState::Pressed,
        ),
        // Button mode: ignore trigger hysteresis, only the configured Burst
        // button counts (e.g. RB on a 360 pad).
        crate::settings::BurstInputMode::Button => {
            (actions.just_pressed(&verbs::BURST), actions.pressed(&verbs::BURST))
        }
    };
    let burst_released = match controls.burst_input_mode {
        crate::settings::BurstInputMode::Button => actions.just_released(&verbs::BURST),
        _ => edges.burst == crate::settings::TriggerEdgeState::Pressed && !burst_held,
    };

    // Deadzone the aim stick so controller drift does not move the blink target.
    let raw_aim = actions.clamped_axis_pair(&InputAction::AimStick);
    let (aim_x_raw, aim_y_raw) = crate::settings::ControlSettings::apply_deadzone(
        raw_aim.x,
        raw_aim.y,
        controls.right_stick_deadzone,
    );
    let aim_y = if controls.invert_aim_y {
        -aim_y_raw
    } else {
        aim_y_raw
    };

    // In an attack mode, the right stick stays held until it crosses the release threshold.
    //
    // The direction uses its own pair (`attack_aim_x/y`), not `aim_x`/`aim_y`.
    // Aim values are levels (newest sample wins); the press and strength are
    // edges. A flick that recenters before the sim tick would otherwise give an
    // attack with zero aim, and `attack_axis` would fall back to the movement
    // axis and attack the wrong way.
    //
    // While Blink or Projectile is held the stick aims it, and does not attack.
    let (next_aim_stick_state, aim_stick_flicked) = crate::settings::update_trigger_edge(
        edges.aim_stick,
        bevy::math::Vec2::new(aim_x_raw, aim_y_raw).length(),
        controls.right_stick_deadzone,
        crate::settings::AIM_STICK_ATTACK_THRESHOLD,
    );
    let stick_strength = controls.right_stick_mode.attack_strength();
    let aiming = actions.pressed(&verbs::BLINK) || actions.pressed(&verbs::PROJECTILE);
    let stick_attack = stick_strength.filter(|_| aim_stick_flicked && !aiming);
    // Only a flick that attacked is held as an attack: a stick still pushed
    // when an aim ends is not a new attack.
    let stick_attack_held = (stick_attack.is_some() || edges.aim_stick_attacks)
        && next_aim_stick_state == crate::settings::TriggerEdgeState::Pressed;
    let stick_attack_released = edges.aim_stick_attacks
        && edges.aim_stick == crate::settings::TriggerEdgeState::Pressed
        && !stick_attack_held;
    // TAP JUMP: the stick's up flick is a jump press, and the stick held up is
    // the jump held. `axis` is the device's pair, where up is `+y`.
    let stick_up = if controls.tap_jump { axis.y.clamp(0.0, 1.0) } else { 0.0 };
    let (next_tap_jump_state, tap_jumped) = crate::settings::update_trigger_edge(
        edges.tap_jump,
        stick_up,
        crate::settings::TAP_JUMP_RELEASE_THRESHOLD,
        crate::settings::TAP_JUMP_PRESS_THRESHOLD,
    );
    let tap_jump_held = controls.tap_jump
        && matches!(next_tap_jump_state, crate::settings::TriggerEdgeState::Pressed);
    let jump_held = actions.pressed(&verbs::JUMP) || tap_jump_held;
    let strong_pressed = actions.just_pressed(&verbs::STRONG_ATTACK);
    let attack_held = actions.pressed(&verbs::ATTACK)
        || actions.pressed(&verbs::STRONG_ATTACK)
        || stick_attack_held;

    let frame = ControlFrame {
        // The device adapter does not know the seat's frame policy. That mode is
        // a settings fact that `populate_seat_control_frames` stamps on at
        // capture. The default here keeps a frame that skips that stage valid.
        control_frame_modes: ambition_platformer2d_core::ControlFrameModes::default(),
        axis_x: axis.x,
        // Ambition's simulation uses screen-space world coordinates: +Y is
        // downward. Leafwing's virtual D-pads use the usual +Y-up convention.
        axis_y: -axis.y,
        left_pressed,
        right_pressed,
        up_pressed,
        down_pressed,
        fast_fall_pressed: false,
        // `RightStickMode::TiltAttack`/`SmashAttack` make the right stick force
        // `Tilt` or `Smash`. The stick outranks the button on the same frame,
        // because its purpose is to force a strength. A `StrongAttack` press
        // without a flick means `Smash`. Otherwise `Auto`: the interpreter
        // reads the stick, as an ordinary attack button asks, unless the
        // player turned the flick off.
        attack_strength_hint: stick_attack.unwrap_or(
            if strong_pressed {
                ambition_platformer2d_core::AttackStrengthHint::Smash
            } else if !controls.flick_smash && actions.just_pressed(&verbs::ATTACK) {
                ambition_platformer2d_core::AttackStrengthHint::NoSmash
            } else {
                ambition_platformer2d_core::AttackStrengthHint::Auto
            },
        ),
        attack_from_aim_stick: stick_attack.is_some(),
        // The flick's own direction, latched with its edge. Zero when this frame
        // has no C-stick press.
        attack_aim_x: if stick_attack.is_some() {
            aim_x_raw
        } else {
            0.0
        },
        attack_aim_y: if stick_attack.is_some() { -aim_y } else { 0.0 },
        reset_pressed: actions.just_pressed(&InputAction::Reset),
        return_to_leader_pressed: actions.just_pressed(&InputAction::PartyReturn),
        party_preference: Default::default(),
        start_pressed: actions.just_pressed(&InputAction::Start),
        aim_x: aim_x_raw,
        // Match the sim's +Y-down convention.
        aim_y: -aim_y,
        // Carried in the gameplay frame too: a cutscene captures input one
        // frame after it starts, and a press on that frame must still count.
        confirm_pressed: confirm_pressed(actions),
        cancel_held: cancel_held(actions),
        // A device sample is never itself an interruption; the capture that
        // suppresses gameplay states it (IN5).
        input_interrupted: false,
        // An activity writes its presses itself (`SeatActivityPresses`).
        activity: Default::default(),
        // Each verb on its own button, then the three that a device rule
        // decides ([`RULED_BY_THE_DEVICE`]).
        buttons: verb_buttons(actions)
            // A short-hop press is a jump press with no hold: the squat sees the
            // button up at takeoff and launches the short hop.
            .press_if(
                ControlButton::JUMP,
                actions.just_pressed(&verbs::JUMP) || actions.just_pressed(&verbs::SHORT_HOP) || tap_jumped,
            )
            .hold_if(ControlButton::JUMP, jump_held)
            .release_if(
                ControlButton::JUMP,
                !jump_held
                    && (actions.just_released(&verbs::JUMP)
                        || (controls.tap_jump
                            && matches!(edges.tap_jump, crate::settings::TriggerEdgeState::Pressed))),
            )
            .press_if(ControlButton::BURST, burst_pressed)
            .hold_if(ControlButton::BURST, burst_held)
            .release_if(ControlButton::BURST, burst_released)
            .press_if(
                ControlButton::ATTACK,
                actions.just_pressed(&verbs::ATTACK) || strong_pressed || stick_attack.is_some(),
            )
            .hold_if(ControlButton::ATTACK, attack_held)
            .release_if(
                ControlButton::ATTACK,
                !attack_held
                    && (actions.just_released(&verbs::ATTACK)
                        || actions.just_released(&verbs::STRONG_ATTACK)
                        || stick_attack_released),
            ),
    };
    (
        frame,
        crate::settings::GameplayEdgeState {
            burst: next_burst_state,
            aim_stick: next_aim_stick_state,
            aim_stick_attacks: stick_attack_held,
            tap_jump: next_tap_jump_state,
        },
    )
}

/// Convenience for tests/headless-visible paths: gameplay frame with default
/// control settings and a fresh trigger state.
#[cfg(feature = "input")]
pub fn read_gameplay_control_frame(
    actions: &ActionState<InputAction>,
) -> ControlFrame {
    let defaults = crate::settings::ControlSettings::default();
    let (frame, _) = read_gameplay_control_frame_with_settings(
        actions,
        crate::settings::ControlFilters::from_settings(&defaults),
        crate::settings::GameplayEdgeState::default(),
    );
    frame
}

/// Read only the state that should still reach the simulation while a menu,
/// a pause or a cutscene owns the seat: `start_pressed` (the pause toggle) and
/// the confirm/cancel pair a playing cutscene reads. Every gameplay action is
/// suppressed.
#[cfg(feature = "input")]
pub fn read_menu_control_frame(
    actions: &ActionState<InputAction>,
) -> ControlFrame {
    ControlFrame {
        start_pressed: actions.just_pressed(&InputAction::Start),
        confirm_pressed: confirm_pressed(actions),
        cancel_held: cancel_held(actions),
        ..ControlFrame::default()
    }
}

/// The participant's confirm edge: the menu-select binding, which includes the
/// jump and interact keys, so a dialogue habit dismisses a cutscene beat.
#[cfg(feature = "input")]
fn confirm_pressed(actions: &ActionState<InputAction>) -> bool {
    actions.just_pressed(&InputAction::MenuSelect)
}

/// The participant's cancel level: the menu-back binding held.
#[cfg(feature = "input")]
fn cancel_held(actions: &ActionState<InputAction>) -> bool {
    actions.pressed(&InputAction::MenuBack)
}
