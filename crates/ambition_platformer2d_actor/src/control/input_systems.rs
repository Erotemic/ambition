//! Seat input, interaction, gesture windows, and room cooldowns.
//! Runtime orders these systems around input publication and control acceptance.

use ambition_platformer2d_core::ControlButton;
#[cfg(test)]
use ambition_platformer2d_core::ControlButtons;
use ambition_platformer2d_core as ae;
use bevy::prelude::*;

/// The set this tick's input timers advance in.
///
/// A reset that must be seen by the timers (the app's player-reset input) lands
/// before it.
///
/// Nested inside `PlayerInputSet::Device`. The parent also holds the slot
/// publish and the frame commit, both of which the reset must NOT precede — it
/// needs to beat the timer decrement, not the whole device phase.
///
/// ⭐ THE SET IS THE DEPENDENCY, not any one system in it. It held one member
/// for a while, and the sandbox reset's `.before(..)` was written against that
/// member's NAME. Depending on the set instead is what let that member become
/// three without touching the reset.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InputTimersAdvanced;

/// Run condition of [`tick_room_transition_cooldown`]: a seat's cooldown still
/// counts down. A spent cooldown is left unwritten.
pub fn a_room_cooldown_runs(
    cooldown: Option<
        ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<
            ambition_platformer2d_shared_tangle::safe_position::RoomTransitionCooldown,
        >,
    >,
) -> bool {
    cooldown.is_some_and(|cooldown| cooldown.runs())
}

/// Decay the cooldown that keeps a body from re-entering the door it just used.
///
/// One countdown per seat, on the unscaled simulation step.
pub fn tick_room_transition_cooldown(
    world_time: Res<ambition_time::WorldTime>,
    mut sim_state: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldMut<
        ambition_platformer2d_shared_tangle::safe_position::RoomTransitionCooldown,
    >,
) {
    sim_state.tick(world_time.wall_dt());
}

/// Derive direction gestures from each seat's current input.
/// Resolve up and down in the frame of the body's driving seat.
/// Gesture windows use the unscaled simulation step.
/// Store accepted edges in the seat's input and interaction state.
pub fn derive_slot_direction_gestures(
    // ⭐ the UNSCALED SIM step, by its name. These windows are a promise to the
    // player in real seconds, and `WorldTime::wall_dt` is exactly that value —
    // the same number `Res<Time>` gave here, with the authority stated. Ordered
    // `.after(refresh_world_time)` where it is scheduled; a snapshot resource
    // has an ordering dependency that Bevy's `Time` does not.
    world_time: Res<ambition_time::WorldTime>,
    feels: ambition_combat::feel::Feels,
    // WHO IS DRIVING WHAT, so each seat's gesture resolves against the
    // gravity of the body that seat is actually steering.
    drivers: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    frames: Query<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    primary_q: Query<Entity, ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
    // ⛔⛤ THE SEAT'S RESOLVED POLICY, not `Res<UserSettings>`. This ran in the
    // simulation schedule reading a persisted, menu-mutable, App-local resource,
    // so a rollback resimulation of a confirmed frame could interpret its stick
    // input under a mode the player changed AFTER that frame was first
    // simulated. The policy is resolved once at input capture; see
    //  the SLOT TABLE, not the global frame. The derivation refines the
    // frame each body is about to read, and every body reads its own slot.
    mut slots: ResMut<ambition_characters::control::SlotControls>,
    // ⛔⛔ **WRITE to BOTH, because the global `ControlFrame` used to be both.**
    // The derived flag reached the body this tick (the frame→slot copy read that
    // resource after this system ran) AND the encoded rollback input (the latch
    // folded the same resource). Writing only the slot loses the second; writing
    // only the raw row loses the first on a latch host, where the drain has
    // already happened by the time this runs.
    mut raw: ResMut<ambition_characters::control::SeatRawFrames>,
    // Which of those two is THIS TICK's input depends on the clock — see
    // `seat_frame_this_tick`.
    latches: Option<Res<ambition_characters::control::SlotControlLatches>>,
    rollback: Option<Res<ambition_platformer2d_shared_tangle::schedule::SimulationReplayState>>,
    mut slot_gestures: ResMut<ambition_characters::control::SlotInteractionState>,
) {
    let frame_dt = world_time.wall_dt();
    // ⛔⛔ **EVERY SEAT, AND IT USED TO BE `slot_gestures.primary_mut()`.** The
    // table, the accessor and the consumer were all per-slot already — body mode
    // reads `get_mut(slot).double_tap_down_pending` keyed by the acting body's
    // seat — and the PRODUCER filled row zero. So `fast_fall_pressed` was
    // hardcoded `false` for every other seat and **player two could not
    // fast-fall** (D175). The participant that never joined: nothing was
    // missing but the loop.
    for index in 0..ambition_characters::control::SlotControls::MAX_SLOTS {
        let slot = ambition_characters::control::PlayerSlot(index as u8);
        let Some(interaction) = slot_gestures.get_mut(slot) else {
            continue;
        };
        let frame = crate::control::seat_frame_this_tick(
            latches.as_deref(),
            rollback.as_deref(),
            &slots,
            &raw,
            slot,
        );
        // ⭐ ASKED PER SEAT, like the gravity below. The frame mode is the human
        // in that chair's comfort preference, not a property of the match — and
        // it rides the FRAME, so a resimulation reads the mode that frame was
        // captured with rather than whatever the settings UI holds now.
        let movement_mode = frame.control_frame_modes.movement;
        // Fast-fall = double-tap local-down for the body driving THIS seat. Raw
        // cardinal edges are resolved through the same input mapping policy as
        // locomotion, so ScreenDirected sideways gravity can map raw-right /
        // raw-left into local down/up without bespoke cases here.
        //
        //  whose down, asked per seat. A double-tap means *down* relative
        // to the body the person is steering; resolving every seat against the
        // primary's gravity would hand player two player one's idea of down the
        // moment either of them stands on a wall.
        let primary = (slot == ambition_characters::control::PlayerSlot::PRIMARY)
            .then(|| primary_q.single().ok())
            .flatten();
        let gravity_dir = crate::control::seat_frame_down(&drivers, slot, &frames, primary);
        let feel = feels.in_the_room_of(crate::control::body_driving_seat(&drivers, slot).or(primary));
        let resolved = ae::AccelerationFrame::new(gravity_dir).resolve_control(
            movement_mode,
            ae::ScreenAxes::new(frame.axis_x, frame.axis_y),
        );
        let raw_edges = frame.raw_direction_edges();
        let descend_pressed = resolved.local_down_pressed(raw_edges);
        let ascend_pressed = resolved.local_up_pressed(raw_edges);
        let double_tap_down =
            interaction.register_down_tap(descend_pressed, frame_dt, feel.down_double_tap_window);
        crate::control::shape_seat_frame(
            latches.as_deref(),
            rollback.as_deref(),
            &mut slots,
            &mut raw,
            slot,
            |frame| frame.fast_fall_pressed = double_tap_down,
        );
        if double_tap_down {
            interaction.double_tap_down_pending = true;
        }
        let door_double_tap_up =
            interaction.register_up_tap(ascend_pressed, frame_dt, feel.up_double_tap_window);
        if door_double_tap_up {
            interaction.double_tap_up_pending = true;
        }
    }
}

/// Ordering point after interaction gestures are buffered and before portal input
/// warping and `PrimarySlotInputCommit`.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InteractionInputBuffered;

/// Fold explicit Interact, double-tap Up, and held Up into each controller slot's
/// buffered interaction, gated by gameplay state and the driven body's hit stun.
/// Fold explicit Interact, double-tap Up, and held Up into each controller slot's
/// buffered interaction, gated by gameplay state and the driven body's hit stun.
pub fn interaction_input_system(
    // Unscaled sim step — see `derive_slot_direction_gestures`.
    world_time: Res<ambition_time::WorldTime>,
    feels: ambition_combat::feel::Feels,
    // Proposal-side input for this frame; confirmed simulation input is in `slots`.
    raw: Res<ambition_characters::control::SeatRawFrames>,
    slots: Res<ambition_characters::control::SlotControls>,
    latches: Option<Res<ambition_characters::control::SlotControlLatches>>,
    rollback: Option<Res<ambition_platformer2d_shared_tangle::schedule::SimulationReplayState>>,
    drivers: Query<(Entity, &ambition_characters::control::DrivingParticipant)>,
    frames: Query<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    // The seat's resolved frame policy — see `derive_slot_direction_gestures`.
    mut slot_gestures: ResMut<ambition_characters::control::SlotInteractionState>,
    // Hit-stun gate reads the DRIVEN body's reaction state — the body actually
    // being driven by this seat, home avatar or possessed actor.
    combat_q: Query<&ambition_characters::actor::BodyCombat>,
    // Whether Up moves the body, and so is not a gesture: it flies, swims, or
    // climbs a ladder or a wall.
    up_moves: Query<(Option<&ae::BodyFlightState>, Option<&ae::BodyMotionFacts>, Option<&ae::BodyModeState>)>,
    primary_q: Query<
        Entity,
        (
            With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
            With<ambition_platformer2d_shared_tangle::markers::PrimaryPlayer>,
        ),
    >,
) {
    let frame_dt = world_time.wall_dt();
    //  EVERY SEAT, and this was `slot_gestures.primary_mut` too. The interact buffer is
    // what doors and dialogue read, keyed by the acting body's slot — so a second player
    // standing at a door pressed a button that was buffered for nobody.
    for index in 0..ambition_characters::control::SlotControls::MAX_SLOTS {
        let slot = ambition_characters::control::PlayerSlot(index as u8);
        let body = crate::control::body_driving_seat(&drivers, slot).or_else(|| {
            (slot == ambition_characters::control::PlayerSlot::PRIMARY)
                .then(|| primary_q.single().ok())
                .flatten()
        });
        let feel = feels.in_the_room_of(body);
        let hitstun = body
            .and_then(|body| combat_q.get(body).ok())
            .map_or(0.0, |combat| combat.hitstun_timer);
        let frame = crate::control::seat_frame_this_tick(
            latches.as_deref(),
            rollback.as_deref(),
            &slots,
            &raw,
            slot,
        );
        let Some(interaction) = slot_gestures.get_mut(slot) else {
            continue;
        };
        // This seat's own frame policy, off the replayed frame — see
        // `derive_slot_direction_gestures`.
        let movement_mode = frame.control_frame_modes.movement;
        let direction_is_claimed = frame.pressed(ControlButton::JUMP) || frame.held(ControlButton::JUMP)
            || frame.pressed(ControlButton::ATTACK) || frame.held(ControlButton::ATTACK)
            || frame.pressed(ControlButton::SPECIAL) || frame.held(ControlButton::SPECIAL)
            || frame.pressed(ControlButton::BURST) || frame.pressed(ControlButton::GRAB) || frame.held(ControlButton::SHIELD)
            || frame.pressed(ControlButton::PROJECTILE) || frame.held(ControlButton::PROJECTILE)
            || frame.pressed(ControlButton::BLINK) || frame.held(ControlButton::BLINK);
        // Flying, swimming or climbing, Up is the way up, so it is neither a held-Up interact (that
        // would talk to whoever the body flies past) nor a double-tap door
        // request.
        let up_moves_the_body = body
            .and_then(|body| up_moves.get(body).ok())
            .is_some_and(|(flight, motion, mode)| {
                flight.is_some_and(|flight| flight.fly_enabled)
                    || motion.is_some_and(|motion| motion.wall_climbing || motion.swimming)
                    || mode.is_some_and(|mode| mode.body_mode == ae::BodyMode::Climbing)
            });
        if direction_is_claimed || up_moves_the_body {
            interaction.cancel_up_interact(feel.interaction_hold_time);
        }
        let door_double_tap_up = std::mem::take(&mut interaction.double_tap_up_pending);
        // Down + Interact is the possession gesture
        // (`control::possession`), so a held-Down interact is
        // CLAIMED by possession and must NOT also trigger a normal interaction
        // (open a door / start an NPC dialog) — otherwise the press that begins
        // a possession hold also opens whatever's adjacent. Suppress the interact
        // EDGE while Down is held, using the SAME gravity-resolved "down" the
        // possession trigger uses so they agree under any gravity. The
        // double-tap-UP door request is an Up gesture, so it is never suppressed.
        let gravity_dir = crate::control::seat_frame_down(&drivers, slot, &frames, body);
        let down_held = crate::control::possession::holding_descend(
            frame.axis_x,
            frame.axis_y,
            gravity_dir,
            movement_mode,
        );
        // Holding Up is a third way in, beside the press and the double-tap:
        // the same gravity-resolved axis, past the same deflection, held for
        // as long as a possession takes.
        let up_held = crate::control::possession::holding_ascend(
            frame.axis_x,
            frame.axis_y,
            gravity_dir,
            movement_mode,
        );
        let held_up_interact =
            interaction.held_up_interact(up_held, frame_dt, feel.interaction_hold_time);
        let raw_interact_pressed = if hitstun > 0.0 {
            false
        } else {
            (frame.pressed(ControlButton::INTERACT) && !down_held) || door_double_tap_up || held_up_interact
        };
        let _live = interaction.buffered_interact(
            raw_interact_pressed,
            frame_dt,
            feel.interaction_buffer_time,
        );
    }
}

/// Advance each body's blink presentation with unscaled wall time.
pub fn cleanup_timers_system(
    world_time: Res<ambition_time::WorldTime>,
    mut blinks: Query<&mut ambition_platformer2d_shared_tangle::camera_ease::PlayerBlinkCameraState>,
) {
    let frame_dt = world_time.wall_dt();
    for mut blink in &mut blinks {
        let blink_in = (blink.blink_in_timer - frame_dt).max(0.0);
        let camera_snap = (blink.camera_snap_timer - frame_dt).max(0.0);
        if blink.blink_in_timer != blink_in {
            blink.blink_in_timer = blink_in;
        }
        if blink.camera_snap_timer != camera_snap {
            blink.camera_snap_timer = camera_snap;
        }
    }
}

#[cfg(test)]
mod per_seat_gesture_tests {
    use super::*;
    use ambition_characters::control::DrivingParticipant;
    use ambition_characters::control::{
        PlayerSlot, SeatRawFrames, SlotControls, SlotInteractionState,
    };
    use ambition_combat::feel::FeelTuning;
    use ambition_platformer2d_core::ControlFrame;

    /// PLAYER TWO CAN FAST-FALL.
    ///
    ///  they could not, and one line proved it:
    /// `read_gameplay_control_frame_with_settings` hardcoded `fast_fall_pressed: false`, and
    /// the only system that ever set it read `slot_gestures.primary_mut()`. The table was
    /// per-slot, the accessor was per-slot, and body mode consumed it per-slot — the PRODUCER
    /// filled row zero.
    #[test]
    fn every_seat_derives_its_own_fast_fall_double_tap() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(FeelTuning::default());
        app.init_resource::<SlotInteractionState>();
        app.init_resource::<SlotControls>();
        // The seat's frame-mode policy, beside the seat table it interprets.
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        app.init_resource::<SeatRawFrames>();
        for slot in [0u8, 1] {
            app.world_mut().spawn(DrivingParticipant(PlayerSlot(slot)));
        }
        app.init_resource::<ambition_time::WorldTime>();
        app.add_systems(Update, derive_slot_direction_gestures);

        // A tap arms the window; the second tap inside it IS the double-tap. Both
        // seats press on the same two frames, which is the couch case.
        let tap = ControlFrame {
            down_pressed: true,
            axis_y: 1.0,
            ..Default::default()
        };
        let mut fired = [false; 2];
        for _ in 0..2 {
            {
                let mut raw = app.world_mut().resource_mut::<SeatRawFrames>();
                for slot in [0u8, 1] {
                    raw.set(PlayerSlot(slot), tap);
                }
            }
            app.update();
            // A latchless fixture: this tick's input is the raw row (IN1).
            let slots = app.world().resource::<SeatRawFrames>();
            for slot in [0u8, 1] {
                fired[slot as usize] |= slots.get(PlayerSlot(slot)).fast_fall_pressed;
            }
        }

        assert!(
            fired[0],
            "seat zero double-tapped down and never fast-fell, so the fixture is \
             not exercising the derivation at all and the seat-one claim below \
             proves nothing",
        );
        assert!(
            fired[1],
            "seat ONE double-tapped down on the same two frames as seat zero and \
             never fast-fell: the gesture derivation is still the primary's alone, \
             and a couch match has one player who can fast-fall and one who cannot",
        );
    }

    /// ⛔⛤ AND EACH SEAT'S GESTURE IS RESOLVED UNDER **ITS OWN** FRAME POLICY.
    ///
    /// THIS ARM WAS INEXPRESSIBLE BEFORE THE MIGRATION. The frame mode used to be
    /// read here as `user_settings.gameplay.resolved_movement_frame_mode()` — one
    /// machine-wide field, evaluated inside the simulation schedule — so "seat
    /// zero plays screen-directed while seat one plays body-relative" was not a
    /// state this fixture could even construct. It is the accessibility case: a
    /// frame mode is a preference belonging to the human in the chair.
    ///
    /// ⭐ **AND IT IS ALSO THE ROLLBACK FIX'S WITNESS.** The same read made a
    /// resimulation of a confirmed frame interpret that frame's stick under
    /// whatever the settings menu says NOW.
    ///
    /// ⛔⛤ **THE POLICY RIDES THE FRAME, NOT A TABLE — AND THIS FIXTURE SET THE
    /// TABLE UNTIL 2026-09-16.** It used to write per-seat modes into
    /// `SeatControlFrameModes` and drive both seats with one default-moded
    /// `ControlFrame`, which was right while simulation read the table. Once
    /// `ControlFrame` carried the policy, the table write configured a
    /// preference nothing in the derivation could see and both seats resolved
    /// `ScreenRelative` — seat one stopped fast-falling and this arm's own
    /// message said so: *"the per-seat table is not reaching the derivation at
    /// all"*. ⇒ Per-seat modes are now expressed the way `populate_seat_control_frames`
    /// expresses them, ON EACH SEAT'S FRAME, and the table is deliberately NOT
    /// written here: a derivation that still read it would get defaults and
    /// redden, which is the whole point of not leaving it behind.
    ///
    /// Both seats fall SIDEWAYS (`down` = world `+x`) and both press raw-DOWN
    /// twice. Body-relative-strict maps raw-down onto local down, so seat one
    /// fast-falls; screen-directed maps local down onto world `+x`, which is the
    /// raw RIGHT edge, so seat zero — pressing down — does not.
    #[test]
    fn each_seat_resolves_its_gesture_under_its_own_frame_mode() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(FeelTuning::default());
        app.init_resource::<SlotInteractionState>();
        app.init_resource::<SlotControls>();
        app.init_resource::<SeatRawFrames>();
        // Sideways gravity for BOTH seats, so the only thing that differs below is
        // the policy. A fixture where the frames differed too could not tell the
        // two apart.
        let mut sideways = ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
        sideways.publish_resolved_frame(ae::MotionFrame::from_direction(
            ae::Vec2::new(1.0, 0.0),
            1600.0,
        ));
        for slot in [0u8, 1] {
            app.world_mut()
                .spawn((DrivingParticipant(PlayerSlot(slot)), sideways));
        }
        app.init_resource::<ambition_time::WorldTime>();
        app.add_systems(Update, derive_slot_direction_gestures);

        // ONE tap, TWO policies — the only thing that differs between the seats.
        let tap_under = |mode: ae::InputFrameMode| ControlFrame {
            down_pressed: true,
            axis_y: 1.0,
            control_frame_modes: ae::ControlFrameModes {
                movement: mode,
                aim: mode,
            },
            ..Default::default()
        };
        let seat_modes = [
            ae::InputFrameMode::ScreenRelative,
            ae::InputFrameMode::BodyRelativeStrict,
        ];
        let mut fired = [false; 2];
        for _ in 0..2 {
            {
                let mut raw = app.world_mut().resource_mut::<SeatRawFrames>();
                for slot in [0u8, 1] {
                    raw.set(PlayerSlot(slot), tap_under(seat_modes[slot as usize]));
                }
            }
            app.update();
            // A latchless fixture: this tick's input is the raw row (IN1).
            let slots = app.world().resource::<SeatRawFrames>();
            for slot in [0u8, 1] {
                fired[slot as usize] |= slots.get(PlayerSlot(slot)).fast_fall_pressed;
            }
        }

        assert!(
            fired[1],
            "seat one plays BODY-RELATIVE-STRICT, double-tapped raw down under \
             sideways gravity, and did not fast-fall: the per-seat table is not \
             reaching the derivation at all, so the seat-zero claim below proves \
             nothing",
        );
        assert!(
            !fired[0],
            "seat zero plays SCREEN-DIRECTED under gravity toward world +x, where \
             local down is the raw RIGHT edge — it pressed DOWN and fast-fell \
             anyway. Both seats resolved under one mode, which is the machine-wide \
             `UserSettings` read this migration removed",
        );
    }

    /// AND ONE SEAT'S TAPS ARE NOT THE OTHER'S. The falsifier for a loop that
    /// derives per seat but shares the window state: two people alternating taps
    /// would each hand the other a double-tap they never pressed.
    #[test]
    fn one_seats_taps_do_not_arm_another_seats_double_tap() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(FeelTuning::default());
        app.init_resource::<SlotInteractionState>();
        app.init_resource::<SlotControls>();
        // The seat's frame-mode policy, beside the seat table it interprets.
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        app.init_resource::<SeatRawFrames>();
        for slot in [0u8, 1] {
            app.world_mut().spawn(DrivingParticipant(PlayerSlot(slot)));
        }
        app.init_resource::<ambition_time::WorldTime>();
        app.add_systems(Update, derive_slot_direction_gestures);

        let tap = ControlFrame {
            down_pressed: true,
            axis_y: 1.0,
            ..Default::default()
        };
        // Seat zero taps, then seat one taps. Neither has tapped twice.
        for slot in [0u8, 1] {
            {
                let mut raw = app.world_mut().resource_mut::<SeatRawFrames>();
                raw.set(PlayerSlot(0), ControlFrame::default());
                raw.set(PlayerSlot(1), ControlFrame::default());
                raw.set(PlayerSlot(slot), tap);
            }
            app.update();
            // A latchless fixture: this tick's input is the raw row (IN1).
            let slots = app.world().resource::<SeatRawFrames>();
            assert!(
                !slots.get(PlayerSlot(0)).fast_fall_pressed
                    && !slots.get(PlayerSlot(1)).fast_fall_pressed,
                "a single tap from seat {slot} produced a fast-fall somewhere: the \
                 double-tap window is shared between seats",
            );
        }
    }
}

#[cfg(test)]
mod interaction_suppression_tests {
    use super::*;
    use ambition_characters::actor::BodyCombat;
    use ambition_characters::control::SlotInteractionState;
    use ambition_combat::feel::FeelTuning;
    use ambition_platformer2d_core::ControlFrame;
    use ambition_platformer2d_shared_tangle::markers::{PlayerEntity, PrimaryPlayer};

    /// Build a minimal app with `interaction_input_system` and one primary
    /// player, set the control frame, run a frame, and report whether the
    /// primary controller's slot interaction buffer went live.
    fn buffered_after(interact: bool, axis_y: f32) -> bool {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(FeelTuning::default());
        app.init_resource::<SlotInteractionState>();
        // The seat's RAW row — the pre-publish device sample this system reads,
        // which used to be the global `ControlFrame` (D175).
        let mut raw = ambition_characters::control::SeatRawFrames::default();
        raw.set(
            ambition_characters::control::PlayerSlot::PRIMARY,
            ControlFrame {
                axis_y,
                buttons: ControlButtons::NONE.press_if(ControlButton::INTERACT, interact),
                ..Default::default()
            },
        );
        app.insert_resource(raw);
        //  no latch: this is a frame-stepped composition, so the RAW row above
        // is this tick's input and the slot table is the empty destination it
        // will be published into. Both exist in any real composition —
        // `BrainPlugin` installs the pair.
        app.init_resource::<ambition_characters::control::SlotControls>();
        // The seat's frame-mode policy, beside the seat table it interprets.
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        app.world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, BodyCombat::default()));
        app.init_resource::<ambition_time::WorldTime>();
        app.add_systems(Update, interaction_input_system);
        app.update();
        app.world()
            .resource::<SlotInteractionState>()
            .primary()
            .buffered()
    }

    #[test]
    fn up_held_during_jump_and_air_attacks_does_not_interact() {
        use ambition_characters::control::{PlayerSlot, SeatRawFrames, SlotControls};
        let mut app = App::new();
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.init_resource::<FeelTuning>();
        app.init_resource::<SlotInteractionState>();
        app.init_resource::<SeatRawFrames>();
        app.init_resource::<SlotControls>();
        app.add_systems(Update, (derive_slot_direction_gestures, interaction_input_system).chain());
        for tick in 0..240 {
            for slot in [PlayerSlot(0), PlayerSlot(1)] {
                app.world_mut().resource_mut::<SeatRawFrames>().set(slot, ControlFrame {
                    axis_y: -1.0,
                    up_pressed: tick == 0,
                    buttons: ControlButtons::NONE
                        .press_if(ControlButton::JUMP, tick == 1)
                        .hold_if(ControlButton::JUMP, (1..12).contains(&tick))
                        .press_if(ControlButton::ATTACK, tick == 15)
                        .hold_if(ControlButton::ATTACK, (15..30).contains(&tick)),
                    ..Default::default()
                });
            }
            app.update();
            for slot in [PlayerSlot(0), PlayerSlot(1)] {
                assert!(!app.world().resource::<SlotInteractionState>().get(slot).buffered(),
                    "slot {slot:?} interacted on tick {tick} while Up remained held after combat input");
            }
        }
        for slot in [PlayerSlot(0), PlayerSlot(1)] {
            app.world_mut().resource_mut::<SeatRawFrames>().set(slot, ControlFrame::default());
        }
        app.update();
        let mut fired = [false; 2];
        for tick in 0..180 {
            for slot in [PlayerSlot(0), PlayerSlot(1)] {
                app.world_mut().resource_mut::<SeatRawFrames>().set(slot, ControlFrame {
                    axis_y: -1.0, up_pressed: tick == 0, ..Default::default()
                });
            }
            app.update();
            for slot in [PlayerSlot(0), PlayerSlot(1)] {
                fired[slot.0 as usize] |= app.world().resource::<SlotInteractionState>().get(slot).buffered();
            }
        }
        assert_eq!(fired, [true, true], "releasing Up permits a new deliberate hold");
    }

    /// Up that climbs or swims is the way up, not a held interact.
    #[test]
    fn up_that_moves_the_body_does_not_interact() {
        use ambition_characters::control::{DrivingParticipant, PlayerSlot, SeatRawFrames, SlotControls};
        let interacts = |mode: ae::BodyMode, motion: ae::BodyMotionFacts| {
            let mut app = App::new();
            app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
            app.init_resource::<FeelTuning>();
            app.init_resource::<SlotInteractionState>();
            app.init_resource::<SeatRawFrames>();
            app.init_resource::<SlotControls>();
            app.add_systems(Update, (derive_slot_direction_gestures, interaction_input_system).chain());
            app.world_mut().spawn((PlayerEntity, PrimaryPlayer, DrivingParticipant(PlayerSlot::PRIMARY),
                BodyCombat::default(), motion, ae::BodyModeState { body_mode: mode, ..Default::default() }));
            (0..180).any(|tick| {
                app.world_mut().resource_mut::<SeatRawFrames>().set(PlayerSlot::PRIMARY, ControlFrame {
                    axis_y: -1.0, up_pressed: tick == 0, ..Default::default()
                });
                app.update();
                app.world().resource::<SlotInteractionState>().primary().buffered()
            })
        };
        let still = ae::BodyMotionFacts::default();
        assert!(interacts(ae::BodyMode::Standing, still), "control: a standing body's held Up interacts");
        assert!(!interacts(ae::BodyMode::Climbing, still));
        assert!(!interacts(ae::BodyMode::Standing, ae::BodyMotionFacts { swimming: true, ..still }));
        assert!(!interacts(ae::BodyMode::Standing, ae::BodyMotionFacts { wall_climbing: true, ..still }));
    }

    #[test]
    fn recorded_up_and_jump_sequence_does_not_interact() {
        use ambition_characters::control::{PlayerSlot, SeatRawFrames, SlotControls};
        let recorded: Vec<(u16, ControlFrame)> = serde_json::from_str(include_str!("fixtures/up_jump_door.json"))
            .expect("the recorded input runs decode");
        let mut app = App::new();
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.init_resource::<FeelTuning>();
        app.init_resource::<SlotInteractionState>();
        app.init_resource::<SeatRawFrames>();
        app.init_resource::<SlotControls>();
        app.add_systems(Update, (derive_slot_direction_gestures, interaction_input_system).chain());
        let mut tick = 255001;
        for (count, frame) in recorded {
            for _ in 0..count {
                for slot in [PlayerSlot(0), PlayerSlot(1)] {
                    app.world_mut().resource_mut::<SeatRawFrames>().set(slot, frame);
                }
                app.update();
                for slot in [PlayerSlot(0), PlayerSlot(1)] {
                    assert!(!app.world().resource::<SlotInteractionState>().get(slot).buffered(),
                        "slot {slot:?} interacted on recorded tick {tick}");
                }
                tick += 1;
            }
        }
    }

    /// A TAP THAT ONLY EVER EXISTED IN THE LATCH STILL REACHES THE BUFFER.
    ///
    /// On a LATCH host that is the wrong table: `ControlFrameLatch` OR-accumulates edges across
    /// every sub-tick sample, so a press that opens and closes between two ticks lives in the
    /// drained frame and in NO single raw sample — which is the entire reason the latch exists. The
    /// fixture puts the press only where the latch would have left it.
    #[test]
    fn a_sub_tick_press_survives_on_a_latching_host() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(FeelTuning::default());
        app.init_resource::<SlotInteractionState>();
        // The latch's presence is what says which clock this composition runs on.
        app.init_resource::<ambition_characters::control::SlotControlLatches>();
        // The raw row is NEUTRAL — the tap was never in one sample.
        app.init_resource::<ambition_characters::control::SeatRawFrames>();
        let mut slots = ambition_characters::control::SlotControls::default();
        slots.set(
            ambition_characters::control::PlayerSlot::PRIMARY,
            ControlFrame {
                buttons: ControlButtons::NONE.press(ControlButton::INTERACT),
                ..Default::default()
            },
        );
        app.insert_resource(slots);
        // The seat's frame-mode policy, beside the seat table it interprets.
        app.init_resource::<ambition_characters::control::SeatControlFrameModes>();
        app.world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, BodyCombat::default()));
        app.init_resource::<ambition_time::WorldTime>();
        app.add_systems(Update, interaction_input_system);
        app.update();

        assert!(
            app.world()
                .resource::<SlotInteractionState>()
                .primary()
                .buffered(),
            "the press was in the drained frame and not in any raw sample, and \
             the buffer never saw it — a sub-tick tap on a fixed-tick or rollback \
             host reaches the sim through the latch or not at all",
        );
    }

    /// A plain Interact (no Down) registers a normal interaction.
    #[test]
    fn plain_interact_registers() {
        assert!(
            buffered_after(true, 0.0),
            "Interact with no Down must trigger a normal interaction"
        );
    }

    /// The Down-held interact edge is suppressed.
    #[test]
    fn down_interact_is_claimed_by_possession_not_a_normal_interact() {
        assert!(
            !buffered_after(true, 1.0),
            "Down+Interact must be claimed by possession, not open a door/NPC"
        );
    }

    /// Sanity: no interact press → nothing buffered, with or without Down.
    #[test]
    fn no_press_buffers_nothing() {
        assert!(!buffered_after(false, 0.0));
        assert!(!buffered_after(false, 1.0));
    }
}

#[cfg(test)]
mod room_transition_cooldown_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        require_on_session_root, session_world_component, session_world_component_mut,
        CandidateSessionRoot, SessionRoot, SessionScopeId,
    };
    use ambition_platformer2d_shared_tangle::safe_position::RoomTransitionCooldown;

    /// ⭐ C03: TWO SESSION ROOTS HOLD TWO DOOR COUNTDOWNS. Session A's seat 0
    /// waits after a crossing, and the countdown runs on A's root. A candidate
    /// root B beside it holds none and changes none. After the swap the live
    /// countdown is B's, with every seat free. Before C03 the countdown was an
    /// App resource, and a reset at the session edge was what kept B from
    /// starting inside A's wait.
    #[test]
    fn two_session_roots_hold_two_door_countdowns() {
        let dt = 1.0 / 60.0;
        let mut app = App::new();
        app.insert_resource(ambition_time::WorldTime::new(dt, dt));
        require_on_session_root::<RoomTransitionCooldown>(&mut app);
        app.add_systems(Update, tick_room_transition_cooldown);
        let wait = |app: &App| {
            session_world_component::<RoomTransitionCooldown>(app.world()).map(|cooldown| cooldown.remaining(0))
        };

        let a = app.world_mut().spawn(SessionRoot(SessionScopeId(1))).id();
        session_world_component_mut::<RoomTransitionCooldown>(app.world_mut())
            .expect("A carries a countdown")
            .hold(0, 1.0);
        app.update();
        let after_one_tick = wait(&app).expect("A carries a countdown");
        assert!(
            after_one_tick > 0.0 && after_one_tick < 1.0,
            "precondition: A's seat 0 waits and its countdown runs, at {after_one_tick}"
        );

        let b = app.world_mut().spawn(CandidateSessionRoot(SessionScopeId(2))).id();
        app.update();
        assert!(
            app.world().get::<RoomTransitionCooldown>(b).is_none(),
            "a candidate root is not a session root, so it carries no countdown yet"
        );
        assert!(wait(&app).expect("A carries a countdown") < after_one_tick, "preparing a candidate stopped A's countdown");

        app.world_mut().despawn(a);
        app.world_mut().entity_mut(b).remove::<CandidateSessionRoot>();
        app.world_mut().entity_mut(b).insert(SessionRoot(SessionScopeId(2)));
        app.update();
        assert_eq!(
            wait(&app),
            Some(0.0),
            "B was born inside A's door countdown: seat 0 waits {:?}",
            wait(&app)
        );
    }
}
