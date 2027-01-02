//! **WHO IS DRIVING, and what they pressed.** The per-seat control vocabulary:
//! seat identity, the tables keyed by it, and the component that says which body
//! a seat drives.
//!
//! ⭐ **this lived in `brain` and did not belong there.** A `Brain` is an AI
//! backend and nothing else — its own doc says so, right after the module said
//! "control authority flows THROUGH the brain", which stopped being true when
//! `Brain::Player` was deleted. Seat tables kept landing beside each other on
//! the honest local reasoning that the neighbours were already there, and the
//! neighbours were all in the wrong module too.
//!
//! The split is by QUESTION: this module answers *who is driving and what did
//! they press*; `brain` answers *what policy drives a body with nobody in it*.

use bevy::prelude::*;

/// Per-player slot identifier. Slot `0` is the local primary player;
/// future co-op / split-screen / network players will use slots
/// `1..=N`. Stored as a `u8` so it can fit comfortably in a HUD
/// label, a save key, or a debug overlay glyph.
///
/// `PlayerSlot` is the canonical "which player?" handle for new
/// player-bearing messages and resources. New player-domain message
/// types (heal, damage, respawn, cosmetic, …) SHOULD carry either an
/// `Entity` or a `PlayerSlot` so they don't silently assume the
/// primary player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerSlot(pub u8);

impl PlayerSlot {
    /// Slot reserved for the local primary player in single-player
    /// builds and for player 1 in future local-multiplayer modes.
    pub const PRIMARY: PlayerSlot = PlayerSlot(0);

    pub fn index(self) -> u8 {
        self.0
    }
}

/// The canonical slot-based controller input model: `PlayerSlot -> ControlFrame`.
///
/// This is the SINGLE source of player control. The body that consumes slot
/// `S`'s frame is whichever entity carries [`DrivingParticipant`]`(S)` — the home
/// avatar, a possessed NPC, or any future controlled body. Local
/// keyboard/gamepad input populates [`PlayerSlot::PRIMARY`]; co-op /
/// split-screen / netcode will fill higher slots via their own adapters.
///
/// Control authority flows THROUGH the brain: nothing reads "the primary
/// player's input" to decide who acts. The universal-brain path looks up this
/// resource by the ticking brain's slot, so possession is just brain transfer —
/// no input-copy component, no possession-specific override.
#[derive(bevy::ecs::resource::Resource, Clone, Copy, Debug, Default)]
pub struct SlotControls {
    slots: [ambition_platformer2d_core::ControlFrame; Self::MAX_SLOTS],
}

impl SlotControls {
    /// Supported controller slots. Bumped when local multiplayer lands.
    pub const MAX_SLOTS: usize = 4;

    /// This slot's current controller frame (neutral for an unfilled slot).
    pub fn get(&self, slot: PlayerSlot) -> ambition_platformer2d_core::ControlFrame {
        self.slots.get(slot.0 as usize).copied().unwrap_or_default()
    }

    /// Publish a slot's controller frame. Out-of-range slots are ignored.
    pub fn set(&mut self, slot: PlayerSlot, mut frame: ambition_platformer2d_core::ControlFrame) {
        frame.reset_pressed &= !frame.return_to_leader_pressed;
        if let Some(entry) = self.slots.get_mut(slot.0 as usize) {
            *entry = frame;
        }
    }
}

/// Per-seat device frames before proposal-side shaping and input latching.
///
/// Device- or wall-clock-derived stages use this table before
/// `PrimarySlotInputCommit`. Confirmed-input stages run in the simulation schedule.
/// [`SlotControls`] is the post-latch simulation input; the two tables are distinct.
#[derive(bevy::ecs::resource::Resource, Clone, Copy, Debug, Default)]
pub struct SeatRawFrames {
    slots: [ambition_platformer2d_core::ControlFrame; SlotControls::MAX_SLOTS],
}

impl SeatRawFrames {
    /// This seat's raw frame as it currently stands (neutral for a seat nobody
    /// is driving).
    pub fn get(&self, slot: PlayerSlot) -> ambition_platformer2d_core::ControlFrame {
        self.slots.get(slot.0 as usize).copied().unwrap_or_default()
    }

    /// Replace this seat's raw frame. Out-of-range slots are ignored.
    pub fn set(&mut self, slot: PlayerSlot, frame: ambition_platformer2d_core::ControlFrame) {
        if let Some(entry) = self.slots.get_mut(slot.0 as usize) {
            *entry = frame;
        }
    }

    /// Shape this seat's frame in place — the form every shaping stage wants,
    /// since each one adjusts a field rather than replacing the frame.
    pub fn shape(
        &mut self,
        slot: PlayerSlot,
        edit: impl FnOnce(&mut ambition_platformer2d_core::ControlFrame),
    ) {
        if let Some(entry) = self.slots.get_mut(slot.0 as usize) {
            edit(entry);
        }
    }

    /// Every seat's row, in slot order — what a shaping stage that genuinely
    /// applies to all of them iterates.
    pub fn seats(
        &self,
    ) -> impl Iterator<Item = (PlayerSlot, ambition_platformer2d_core::ControlFrame)> + '_ {
        self.slots
            .iter()
            .enumerate()
            .map(|(index, frame)| (PlayerSlot(index as u8), *frame))
    }
}

/// What each seat asks of the activity its body sits at, until the next device
/// frame takes it. The activity's own controls write it (a table's buttons, a
/// stage's strings); the frame's publisher is the only reader.
#[derive(bevy::ecs::resource::Resource, Clone, Copy, Debug, Default)]
pub struct SeatActivityPresses([ambition_platformer2d_core::ActivityPress; SlotControls::MAX_SLOTS]);

impl SeatActivityPresses {
    pub fn press(&mut self, slot: PlayerSlot, press: ambition_platformer2d_core::ActivityPress) {
        if let Some(entry) = self.0.get_mut(slot.0 as usize) {
            *entry = entry.merge_sample(press);
        }
    }

    /// Take this seat's press for its next frame.
    pub fn take(&mut self, slot: PlayerSlot) -> ambition_platformer2d_core::ActivityPress {
        self.0.get_mut(slot.0 as usize).map(std::mem::take).unwrap_or_default()
    }
}

/// Each seat's CONTROL-FRAME INTERPRETATION POLICY, resolved at input capture.
///
/// ⛔⛤ **THIS EXISTS SO DETERMINISTIC SIMULATION NEVER READS `UserSettings`.**
/// `movement_frame_mode` / `aim_frame_mode` / `camera_reference_frame` are
/// PERSISTED, APP-LOCAL and MENU-MUTABLE: the settings screen can change them
/// mid-match, and under the rollback host a resimulation of a confirmed frame
/// would then re-interpret that frame's stick input differently than when it was
/// first simulated. Three simulation systems read exactly one expression —
/// `settings.gameplay.resolved_movement_frame_mode()`, with
/// [`ambition_platformer2d_core::InputFrameMode::DEFAULT_MOVEMENT`] as the
/// absent-resource fallback — and this table is the ONE place that expression is
/// now evaluated.
///
/// ⭐ **IT IS PER SEAT BECAUSE THE FACT IS PER PARTICIPANT.** A frame mode is an
/// accessibility/comfort preference belonging to the human in that chair, not a
/// property of the match, so seat 1 playing body-relative must not impose that on
/// seat 0. That also states the shape the netcode fix takes: a remote seat's row
/// is filled from whatever travels with that peer's input, and no simulation call
/// site moves.
///
/// ⚠ **AN UNWRITTEN ROW IS [`ambition_platformer2d_core::ControlFrameModes`]'s
/// `Default`**, which is the same
/// answer the three readers gave when `UserSettings` was absent — so a headless
/// composition that installs no capture stage behaves exactly as before.
#[derive(bevy::ecs::resource::Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeatControlFrameModes {
    slots: [ambition_platformer2d_core::ControlFrameModes; SlotControls::MAX_SLOTS],
}

impl SeatControlFrameModes {
    /// How THIS seat's sticks are interpreted (defaults for an unwritten seat).
    pub fn get(&self, slot: PlayerSlot) -> ambition_platformer2d_core::ControlFrameModes {
        self.slots.get(slot.0 as usize).copied().unwrap_or_default()
    }

    /// This seat's locomotion frame mode — the field every current reader wants.
    pub fn movement(&self, slot: PlayerSlot) -> ambition_platformer2d_core::InputFrameMode {
        self.get(slot).movement
    }

    /// This seat's precision-aim frame mode.
    pub fn aim(&self, slot: PlayerSlot) -> ambition_platformer2d_core::InputFrameMode {
        self.get(slot).aim
    }

    /// Publish this seat's resolved policy. Out-of-range slots are ignored.
    pub fn set(&mut self, slot: PlayerSlot, modes: ambition_platformer2d_core::ControlFrameModes) {
        if let Some(entry) = self.slots.get_mut(slot.0 as usize) {
            *entry = modes;
        }
    }
}

// Controller-slot gesture state.

/// One controller slot's double-tap timers and interact buffer.
///
/// Controller-local state; possessed bodies read the gesture state of their driving slot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotGestures {
    /// Non-zero means a down-tap is live and a second one would be a double-tap.
    pub down_tap_timer: f32,
    /// Non-zero means an up-tap is live and a second one would be a double-tap.
    pub up_tap_timer: f32,
    /// Keeps `interact` live across frames, so the button need not be held for
    /// the whole activation animation.
    pub interact_buffer_timer: f32,
    /// A double-tap-down edge, awaiting its consumer.
    pub double_tap_down_pending: bool,
    /// A double-tap-up edge, awaiting its consumer.
    pub double_tap_up_pending: bool,
    /// How long Up has been held without interruption. Crossing the hold
    /// threshold is an alternative way to interact; releasing resets it.
    pub up_hold_timer: f32,
}

impl SlotGestures {
    /// Advance timers and detect a double-tap-down edge. Returns `true` when
    /// two taps arrive within `window` seconds.
    pub fn register_down_tap(&mut self, down_pressed: bool, frame_dt: f32, window: f32) -> bool {
        self.down_tap_timer = (self.down_tap_timer - frame_dt).max(0.0);
        if !down_pressed {
            return false;
        }
        if self.down_tap_timer > 0.0 {
            self.down_tap_timer = 0.0;
            true
        } else {
            self.down_tap_timer = window;
            false
        }
    }

    /// Advance timers and detect a double-tap-up edge. Returns `true` when
    /// two taps arrive within `window` seconds.
    pub fn register_up_tap(&mut self, up_pressed: bool, frame_dt: f32, window: f32) -> bool {
        self.up_tap_timer = (self.up_tap_timer - frame_dt).max(0.0);
        if !up_pressed {
            return false;
        }
        if self.up_tap_timer > 0.0 {
            self.up_tap_timer = 0.0;
            true
        } else {
            self.up_tap_timer = window;
            false
        }
    }

    /// Advance the Up hold and return `true` on the single frame it crosses
    /// `threshold` — an EDGE, so a player who keeps holding Up interacts once
    /// rather than every frame after the second.
    pub fn held_up_interact(&mut self, up_held: bool, frame_dt: f32, threshold: f32) -> bool {
        if !up_held {
            self.up_hold_timer = 0.0;
            return false;
        }
        let before = self.up_hold_timer;
        self.up_hold_timer += frame_dt;
        before < threshold && self.up_hold_timer >= threshold
    }

    /// Consume the current Up gesture until Up is released.
    pub fn cancel_up_interact(&mut self, hold_threshold: f32) {
        self.up_tap_timer = 0.0;
        self.double_tap_up_pending = false;
        self.up_hold_timer = self.up_hold_timer.max(hold_threshold);
    }

    /// Update the interact buffer and return whether the buffer is live.
    pub fn buffered_interact(&mut self, pressed: bool, frame_dt: f32, window: f32) -> bool {
        self.interact_buffer_timer = (self.interact_buffer_timer - frame_dt).max(0.0);
        if pressed {
            self.interact_buffer_timer = window;
        }
        self.interact_buffer_timer > 0.0
    }

    pub fn buffered(self) -> bool {
        self.interact_buffer_timer > 0.0
    }

    pub fn clear(&mut self) {
        self.interact_buffer_timer = 0.0;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Slot-keyed gestures — the authority for "which controller wants to interact,
/// morph or double-tap". Input publishes into a slot; consumers read the slot of
/// the body they act on.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct SlotInteractionState {
    slots: [SlotGestures; SlotControls::MAX_SLOTS],
}

impl SlotInteractionState {
    /// This slot's gestures (default for an out-of-range slot).
    pub fn get(&self, slot: PlayerSlot) -> SlotGestures {
        self.slots.get(slot.0 as usize).copied().unwrap_or_default()
    }

    /// Mutable access to a slot's gestures. Invalid slots return `None` rather
    /// than redirecting the write to another participant.
    pub fn get_mut(&mut self, slot: PlayerSlot) -> Option<&mut SlotGestures> {
        self.slots.get_mut(slot.0 as usize)
    }

    /// The local primary controller's gestures — the single-player default.
    pub fn primary(&self) -> SlotGestures {
        self.get(PlayerSlot::PRIMARY)
    }

    /// Mutable primary-controller gestures. The const assertion below guarantees
    /// that the primary slot is in bounds.
    pub fn primary_mut(&mut self) -> &mut SlotGestures {
        &mut self.slots[PlayerSlot::PRIMARY.0 as usize]
    }
}

/// Compile-time guard for `primary_mut`'s unconditional index.
const _: () = assert!((PlayerSlot::PRIMARY.0 as usize) < SlotControls::MAX_SLOTS);

/// Frame-to-tick input latches keyed by participant slot.
///
/// Device samples accumulate on the frame clock and are drained on simulation ticks,
/// preserving edges that begin and end between ticks.
#[derive(bevy::ecs::resource::Resource, Clone, Copy, Debug, Default)]
pub struct SlotControlLatches {
    slots: [ambition_platformer2d_core::ControlFrameLatch; SlotControls::MAX_SLOTS],
}

impl SlotControlLatches {
    /// **Does a device feed `slot` at all**, so its latch speaks for the frame?
    ///
    /// A consumer that would OVERWRITE another writer's frame must ask first: an
    /// untouched latch means *no device is wired to this seat*, not *the device
    /// said nothing*. Sticky by design — see `ControlFrameLatch::device_seen`.
    pub fn is_device_authority(&self, slot: PlayerSlot) -> bool {
        self.slots
            .get(slot.0 as usize)
            .is_some_and(ambition_platformer2d_core::ControlFrameLatch::is_device_authority)
    }

    /// Fold one device sample for `slot`. Levels overwrite; edges stick.
    pub fn accumulate(
        &mut self,
        slot: PlayerSlot,
        sample: ambition_platformer2d_core::ControlFrame,
    ) {
        if let Some(latch) = self.slots.get_mut(slot.0 as usize) {
            latch.accumulate(sample);
        }
    }

    /// Hand `slot`'s accumulated frame to a tick, retaining levels.
    pub fn take(&mut self, slot: PlayerSlot) -> ambition_platformer2d_core::ControlFrame {
        self.slots
            .get_mut(slot.0 as usize)
            .map(ambition_platformer2d_core::ControlFrameLatch::take)
            .unwrap_or_default()
    }

    /// Discard gameplay controls but retain menu edges until the next simulation tick.
    pub fn suppress_gameplay(&mut self, slot: PlayerSlot) {
        if let Some(latch) = self.slots.get_mut(slot.0 as usize) {
            latch.suppress_gameplay();
        }
    }

    /// Clear a slot when its input authority ends.
    ///
    /// Distinct from `take`, which RETAINS levels: a seat that has stopped being
    /// driven must not keep reporting a held direction, and the post-pause
    /// re-press has to start from a clean Released state (the rule the primary
    /// seat already follows).
    pub fn reset(&mut self, slot: PlayerSlot) {
        if let Some(latch) = self.slots.get_mut(slot.0 as usize) {
            *latch = ambition_platformer2d_core::ControlFrameLatch::default();
        }
    }

    /// What `slot`'s next tick would take. Test/debug only.
    pub fn peek(&self, slot: PlayerSlot) -> ambition_platformer2d_core::ControlFrame {
        self.slots
            .get(slot.0 as usize)
            .map(ambition_platformer2d_core::ControlFrameLatch::peek)
            .unwrap_or_default()
    }
}

/// Participant slot currently driving this body.
///
/// This is the authoritative driver identity; [`crate::brain::Brain`] remains
/// the actor's autonomous policy. Spawn/seat construction authors the initial
/// value and `control::project_driving_participant` is the sole runtime writer.
/// The component is rollback state because no upstream component can reconstruct
/// the seat assignment after rewind.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrivingParticipant(pub PlayerSlot);

/// Resolve the unique body carrying `DrivingParticipant(slot)`.
///
/// If two bodies share the seat, report the conflict and return no body.
pub fn body_driving_seat(
    drivers: &Query<(Entity, &DrivingParticipant)>,
    slot: PlayerSlot,
) -> Option<Entity> {
    let mut holders = drivers
        .iter()
        .filter(|(_, driver)| driver.0 == slot)
        .map(|(entity, _)| entity);
    let first = holders.next();
    let extra = holders.count();
    if extra > 0 {
        bevy::log::error!(
            "control invariant: {} entities hold DrivingParticipant({slot:?}); \
             refusing ambiguous authority, so this seat drives nothing until one \
             of them vacates",
            extra + 1,
        );
        return None;
    }
    first
}

/// The body's control frame for this tick — what it is being told to do.
///
/// Whatever drives the body writes this and the integration stage (collision,
/// cooldowns, effects) reads it. ⭐ it is a separate component rather than a
/// field on `Brain` precisely so a brain swap cannot disturb the frame
/// mid-tick, which is the same reason it does not live in `brain` at all: the
/// frame outlives whatever produced it.
///
/// ⛔⛔ **AND THAT LINE HAS A CONSEQUENCE NOBODY DREW UNTIL IT COST A DEFECT: A
/// FRAME THAT OUTLIVES ITS PRODUCER IS A LATCH, SO "DECLINE TO WRITE" AND
/// "WRITE NEUTRAL" ARE DIFFERENT REFUSALS AND ONLY ONE OF THEM REFUSES.** A
/// producer that skips a body leaves it holding LAST TICK'S FRAME, and under a
/// HELD input that is indistinguishable from being driven — the body keeps
/// moving with nothing writing to it.
///
/// MEASURED 2026-09-10, on the two-writer seat bug: gating `tick_controlled_brains`
/// on the resolved seat with `continue` left an ambiguously-claimed body
/// travelling its full 180px. Writing `ActorControlFrame::neutral()` was the fix.
///
/// ⚠ ⇒ **A GUARD THAT ASSERTS A REFUSAL BY CHECKING THE REFUSED THING DID NOT
/// MOVE IS VACUOUS UNDER A HELD INPUT** if the producer merely skipped. Assert
/// the FRAME, or assert across a release of the input.
///
/// ⭐ THE CODEBASE ALREADY KNEW, one seam over: `blank_scripted_control_frames`
/// exists solely to write `ActorControlFrame::neutral()` over scripted bodies,
/// and its doc says *"Device state is untouched, so held input resumes when
/// scripted control ends."* Its existence IS the proof of the latch — if an
/// unwritten frame were neutral, that system would have nothing to do. So this
/// is not a new hazard; it is one seam missing a rule another seam already
/// follows. Anything that decides not to drive a body owes it a neutral frame.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(
    crate::actor::attack_gesture::AttackGestureState,
    crate::actor::attack_gesture::AttackGestureTuning,
    crate::actor::attack_gesture::ResolvedAttackGesture,
    // Input leniency is a property of BEING CONTROLLED, not of being a player:
    // the combat verb buffer arrives with the gesture interpreter beside it so
    // every controlled body — human, brain, replay, policy — buffers its
    // presses through the one mechanic.
    ambition_platformer2d_core::BodyActionBuffer
)]
pub struct ActorControl(pub crate::actor::control::ActorControlFrame);

/// A script walks this body to a mark: while it is present, the body's
/// control is written toward `target` at `speed` px/s, and stops within
/// `arrive_tolerance`.
///
/// The walk is on ONE axis. A body that walks (a `walker` in [`Self::steer`])
/// walks on the side axis of its own frame: world x in normal gravity, and
/// the same floor under flipped gravity, where that axis points the other
/// way. A free mover has no frame here, and is walked on world x.
///
/// One mechanism for every body a script moves. An encounter lures a boss
/// under a hazard with it (`EncounterEffect::CommandMoveTo`), and a pet walks
/// the petter to the petted body's front. The script that attaches it removes
/// it. A held body is walked too: the writer runs after the hold blanks the
/// body's own control, so the script, and not the stick, moves it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CommandedMove {
    pub target: ambition_platformer2d_core::Vec2,
    pub speed: f32,
    pub arrive_tolerance: f32,
}

impl CommandedMove {
    /// Whether a body at `pos` stands on the mark, on world x: the answer for
    /// a body that is walked with no frame.
    pub fn arrived(&self, pos: ambition_platformer2d_core::Vec2) -> bool {
        self.arrived_on(pos, ambition_platformer2d_core::Vec2::X)
    }

    /// Whether a body at `pos` stands on the mark, on the walk's axis `side`.
    pub fn arrived_on(
        &self,
        pos: ambition_platformer2d_core::Vec2,
        side: ambition_platformer2d_core::Vec2,
    ) -> bool {
        (self.target - pos).dot(side).abs() <= self.arrive_tolerance
    }

    /// Write this walk into `control` for a body at `pos` facing `facing`.
    ///
    /// Each integrator reads its own field of the frame. A free mover reads
    /// `velocity_target`, which gets the command's world speed. A grounded
    /// body reads `locomotion`, a throttle in its own frame: `walker` gives
    /// that body's full-throttle speed and motion frame, and `None` leaves
    /// `locomotion` as the body's own control wrote it.
    pub fn steer(
        &self,
        pos: ambition_platformer2d_core::Vec2,
        facing: f32,
        walker: Option<(f32, ambition_platformer2d_core::MotionFrame)>,
        control: &mut crate::actor::control::ActorControlFrame,
    ) {
        // The axis of the walk: the side axis of a walker's own frame, and
        // world x for a body with no frame.
        let side = walker.map_or(ambition_platformer2d_core::Vec2::X, |(_, frame)| {
            frame.basis().side
        });
        let along = (self.target - pos).dot(side);
        // Turn toward the mark, and not again once there: an arrived body
        // that overshoots by a pixel does not spin round. `facing` is a sign
        // on the side axis of the body, as `along` is: a sign on world x made
        // a body under flipped gravity walk to its mark backward.
        control.facing = crate::brain::face_toward(facing, along, self.arrive_tolerance);
        let direction = if self.arrived_on(pos, side) { 0.0 } else { along.signum() };
        // `+ 0.0`: a product with a zero component of the axis can be -0.0,
        // and the control frame is compared bit for bit.
        let world = side * (direction * self.speed);
        control.velocity_target =
            ambition_platformer2d_core::WorldVec2::new(world.x + 0.0, world.y + 0.0);
        if let Some((top_speed, _)) = walker {
            let throttle = if top_speed > 1e-3 {
                (self.speed / top_speed).min(1.0)
            } else {
                0.0
            };
            // `direction` is on the side axis of the walker, which is the x of
            // its own frame.
            control.locomotion = ambition_platformer2d_core::LocalAxes::new(direction * throttle, 0.0);
        }
    }
}

/// A script holds this body's velocity: while it is present, the body's
/// control is written to move it at `velocity` (world units per second, +Y
/// down).
///
/// The same control road as [`CommandedMove`], for a script that drives a
/// body on both axes and changes its speed each tick (a car that charges,
/// brakes and jumps). A free mover reads `velocity_target`, and a free mover
/// with direct velocity (a boss) moves at it exactly, up to its flight
/// terminal. A grounded body reads `locomotion`: it gets the side part of the
/// velocity as a throttle of its own top speed, and its own gravity and jump
/// keep the vertical part. A drive with zero seconds lasts one step.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CommandedVelocity {
    pub left: f32,
    pub velocity: ambition_platformer2d_core::Vec2,
}

impl CommandedVelocity {
    /// Write this drive into `control`. `walker` is as in
    /// [`CommandedMove::steer`].
    pub fn steer(
        &self,
        facing: f32,
        walker: Option<(f32, ambition_platformer2d_core::MotionFrame)>,
        control: &mut crate::actor::control::ActorControlFrame,
    ) {
        let side = walker.map_or(ambition_platformer2d_core::Vec2::X, |(_, frame)| {
            frame.basis().side
        });
        let along = self.velocity.dot(side);
        // A drive at a crawl does not turn the body round.
        control.facing = crate::brain::face_toward(facing, along, 1.0);
        // `+ 0.0`: the control frame is compared bit for bit, and -0.0 is not 0.0.
        control.velocity_target =
            ambition_platformer2d_core::WorldVec2::new(self.velocity.x + 0.0, self.velocity.y + 0.0);
        if let Some((top_speed, _)) = walker {
            let throttle = if top_speed > 1e-3 { (along / top_speed).clamp(-1.0, 1.0) } else { 0.0 };
            control.locomotion = ambition_platformer2d_core::LocalAxes::new(throttle + 0.0, 0.0);
        }
    }
}

/// CPU struggle cadence, shared by every brain family so escape timing does not
/// depend on the AI template.
const STRUGGLE_PRESSES_PER_SECOND: f32 = 6.0;

/// Whether this tick crosses a struggle cadence boundary. Stateless so rollback
/// derives it entirely from capture duration.
pub fn struggling_this_tick(captured_for: f32, dt: f32) -> bool {
    if dt <= 0.0 {
        return false;
    }
    let beat = |t: f32| (t.max(0.0) * STRUGGLE_PRESSES_PER_SECOND) as u32;
    beat(captured_for) != beat(captured_for - dt)
}

/// Genre-neutral reason an authority is suppressing ordinary control.
///
/// Authorities that may overlap use distinct bits so releasing one hold cannot
/// release another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum ControlHold {
    /// A scripted level beat drives the body: a death fall, a flagpole slide, a
    /// goal brake, an act-clear.
    Sequence = 1 << 0,
    /// A conversation is holding its participants still.
    Conversation = 1 << 1,
    /// A temporary relationship owns the body — a capture, and later a carry.
    Relationship = 1 << 2,
    /// A ruleset's opening ceremony: the cast is on stage and nobody may act
    /// yet.
    Opening = 1 << 3,
    /// A ruleset's break in the action: a KO card, a round end, a results
    /// screen.
    Interlude = 1 << 4,
    /// A gesture two bodies share holds both still while it plays: a pet, and
    /// the dog being petted. Projected from the gesture timers on
    /// `BodyAnimFacts`, so it lets go when they run out.
    Gesture = 1 << 5,
    /// A scripted transit carries the body (a pipe ride): it can not steer,
    /// jump or fall out of it.
    Transit = 1 << 6,
    /// A cutscene plays for the body's room: nobody in the room acts while it
    /// talks, so a hostile does not strike a player the dialogue holds still.
    Cutscene = 1 << 7,
    /// One or more applications hold the body, each under its own key
    /// ([`HoldClaims`]): a behaviour attachment, or a native owner that
    /// names its application. Projected from the claims, so one issuer's
    /// release leaves another's claim holding.
    Claimed = 1 << 8,
    /// The body speaks or listens in a talk that people near it overhear, and
    /// stands still for it.
    Talk = 1 << 9,
    /// A script carries the body along a path.
    ScriptPath = 1 << 10,
}

/// Authorities currently suppressing ordinary control. Holds are claims on a
/// body, not controller policy, so they are not a `Brain`.
///
/// PRESENCE is the suppression fact: the component exists exactly while some
/// authority holds the body, so readers filter `With`/`Without<ControlHolds>`.
/// There is no `Default` so an empty set cannot be inserted; each subsystem
/// releases only its own bit, and releasing the last removes the component.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlHolds(u16);

impl ControlHolds {
    /// A body held by exactly one authority.
    pub fn only(hold: ControlHold) -> Self {
        Self(hold as u16)
    }

    /// Claim this hold. Idempotent: claiming twice is claiming once, because a
    /// claim is a fact about an authority and not a counter that can leak.
    pub fn claim(&mut self, hold: ControlHold) {
        self.0 |= hold as u16;
    }

    /// Release this hold, and ONLY this hold.
    pub fn release(&mut self, hold: ControlHold) {
        self.0 &= !(hold as u16);
    }

    pub fn holds(&self, hold: ControlHold) -> bool {
        self.0 & (hold as u16) != 0
    }

    /// Nobody is holding this body: ordinary control comes back.
    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }

    /// Claim bits for rollback checksum projection; authority identity is part of state.
    pub fn bits(&self) -> u16 {
        self.0
    }
}

/// **Claim a control hold, whatever else already holds this body.**
pub fn claim_control_hold(commands: &mut Commands, body: Entity, hold: ControlHold) {
    commands
        .entity(body)
        .entry::<ControlHolds>()
        .and_modify(move |mut holds| holds.claim(hold))
        .or_insert(ControlHolds::only(hold));
}

/// **Release a control hold, and ONLY that hold.**
///
/// Ordinary control comes back when the LAST authority lets go, so a body a
/// conversation and a capture both held stays held until both release.
pub fn release_control_hold(
    commands: &mut Commands,
    body: Entity,
    holds: Option<&mut ControlHolds>,
    hold: ControlHold,
) {
    let Some(holds) = holds else {
        return;
    };
    holds.release(hold);
    if holds.is_empty() {
        commands
            .entity(body)
            .try_remove::<ControlHolds>();
    }
}

/// The applications holding a body, one claim per application key. Present
/// exactly while some application holds it; its presence is projected into
/// [`ControlHold::Claimed`].
#[derive(Component, Clone, Debug, PartialEq)]
pub struct HoldClaims(pub ambition_platformer2d_core::applications::OwnedTerms<()>);

/// **`key` holds this body**, beside every other application and authority.
pub fn claim_hold_as(commands: &mut Commands, body: Entity, key: ambition_platformer2d_core::applications::ApplicationKey) {
    commands.entity(body).queue_silenced(move |mut entity: EntityWorldMut| {
        match entity.get_mut::<HoldClaims>() {
            Some(mut claims) => {
                claims.0.claim(key, ());
            }
            None => {
                let mut claims = ambition_platformer2d_core::applications::OwnedTerms::default();
                claims.claim(key, ());
                entity.insert(HoldClaims(claims));
            }
        }
        match entity.get_mut::<ControlHolds>() {
            Some(mut holds) => holds.claim(ControlHold::Claimed),
            None => {
                entity.insert(ControlHolds::only(ControlHold::Claimed));
            }
        }
    });
}

/// **`key` lets the body go, and only `key`.** Control comes back when the
/// last application and the last authority have let go.
pub fn release_hold_as(commands: &mut Commands, body: Entity, key: ambition_platformer2d_core::applications::ApplicationKey) {
    commands.entity(body).queue_silenced(move |mut entity: EntityWorldMut| {
        let Some(mut claims) = entity.get_mut::<HoldClaims>() else { return };
        if !claims.0.release(&key) || !claims.0.is_empty() {
            return;
        }
        entity.remove::<HoldClaims>();
        if let Some(mut holds) = entity.get_mut::<ControlHolds>() {
            holds.release(ControlHold::Claimed);
            if holds.is_empty() {
                entity.remove::<ControlHolds>();
            }
        }
    });
}

/// **Every hold on this body ends: it is back in play.**
///
/// ⛔ **for a RESET, never for a release.** A body that respawned or restarted
/// is a body no authority can still be mid-sequence on, so clearing the whole
/// set is the honest statement. Anything short of a restart releases its own
/// hold through [`release_control_hold`] instead.
pub fn clear_control_holds(commands: &mut Commands, body: Entity) {
    commands
        .entity(body)
        .try_remove::<(ControlHolds, HoldClaims)>();
}

mod acting;
pub use acting::{spend_seat_interact, ActingParticipant};

/// The publication boundary for local controller input.
/// Frame adapters run before this set. Readers of the accepted slot run after it.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PrimarySlotInputCommit;

pub mod brain_binding;

#[cfg(test)]
mod gesture_tests;

mod participants;
pub use participants::{PlayerNames, SessionParticipants};
