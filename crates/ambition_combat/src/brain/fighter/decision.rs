//! Fighter decision rig: cadence, held intent, APM limiting, and deterministic noise.
//!
//! Every `FighterState` field affects future decisions and is rollback state.
//! APM is enforced at action emission, and the deterministic RNG advances only
//! when a sample is consumed.

use ambition_platformer2d_core::{self as ae, Vec2};

use super::controlled_recovery::{self, RecoveryControl};
use super::recovery::{BodyKit, RecoveryLens};
use super::rollout::refine_by_rollout;
use ambition_characters::actor::control::ActorControlFrame;
use ambition_characters::brain::attack_kit::AttackCandidate;
use ambition_characters::brain::fighter::data::{
    FighterCfg, FighterEngagement, FighterState, FoeSample, OwnAttack, PendingAttack, RefusedAttack,
};
use ambition_characters::brain::fighter::habit::Choice;
use ambition_characters::brain::fighter::options::{
    capture_still_possible, dodge_direction, generate_options, MovementVerb, UtilityWeights,
};
use ambition_characters::brain::fighter::situation::{classify, Situation};
use ambition_characters::brain::snapshot::MIN_TURN_BAND;
use ambition_characters::brain::BrainSnapshot;
use ambition_characters::perception::WorldView;

/// SplitMix64. One step per CONSUMED sample, which is what makes the stream
/// reproducible under rollback: a tick that reads no noise leaves the seed
/// exactly where it was.
fn split_mix_next(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Quantize a jitter span, in ticks, into whole ticks — **probabilistically, so
/// a nonzero span is never a no-op.**
///
/// ⛔⛤ **THIS WAS `(sample * span).round()` INLINE, AND IT MADE THE HARDEST CPU
/// FRAME-PERFECT.** `round()` returns 0 for every possible sample whenever
/// `span < 0.5`, and the shipped ladder's rung 9 lands at `0.10 * 5 =
/// 0.4999999701976776` in f32 — **under the tie by 3e-8**. MEASURED: two seats on
/// DIFFERENT seeds pressed on IDENTICAL ticks across 600 ticks and 24 presses.
///
/// ⭐⭐ **EXTRACTED BECAUSE THE GUARD THAT CLAIMED TO PROTECT IT DID NOT CALL
/// IT.** The first repair left this inline and asserted `span > 0.0` over the
/// authored ladder — arithmetic about the ladder, not a test of the quantizer,
/// so a quantizer rewritten back to `round()` would have left it green. A
/// function has a name, and a named function can be swept.
///
/// `sample` and `dither` are independent draws in `[0, 1]`. The whole ticks are
/// taken always; the FRACTIONAL tick is taken with probability equal to that
/// fraction.
///
/// ⚠ **P(jitter >= 1) = span/2 HOLDS ONLY FOR `span <= 1`, and the comment this
/// replaces asserted it unconditionally.** For `span > 1` the whole part alone
/// already reaches 1 whenever `sample >= 1/span`, so the probability is
/// `1 - 1/(2*span)` — strictly larger, which is the right direction but not the
/// stated formula. **Expected jitter is `span/2` at every span**, and that is the
/// quantity the rung ordering is argued from.
fn jitter_ticks(sample: f32, dither: f32, span: f32) -> u32 {
    let ticks = sample * span;
    ticks.floor() as u32 + u32::from(dither < ticks.fract())
}

/// The next sample in `[-1, 1)`.
fn next_signed_unit(seed: &mut u64) -> f32 {
    let bits = split_mix_next(seed);
    // 53 bits into [0,1), then mapped — the same shape as an f64 uniform, at f32
    // precision, so the distribution is not lumpy at the ends.
    let unit = (bits >> 11) as f64 / (1u64 << 53) as f64;
    (unit * 2.0 - 1.0) as f32
}

/// Whether a fighter with an [`FighterEngagement`] fights this tick. It
/// notices a foe it knows inside its aggro radius, or the foe that hurts it
/// (a body struck knows its striker, seen or not). It stands and looks for the
/// notice beat (none when it was hurt), and then it fights until it loses the
/// foe. A dead body is not gated.
fn engages(engagement: FighterEngagement, state: &mut FighterState, snapshot: &BrainSnapshot) -> bool {
    if !snapshot.alive {
        return true;
    }
    if !state.noticed {
        let hurt = snapshot.stun_remaining > 0.0
            || state.idle_health.is_some_and(|before| snapshot.health_fraction < before);
        state.idle_health = Some(snapshot.health_fraction);
        let near = snapshot.target_delta_local().vec().length() <= engagement.aggro_radius;
        if !snapshot.target_alive || !(near || hurt) {
            return false;
        }
        state.noticed = true;
        state.noticing = if hurt { 0.0 } else { engagement.notice_s };
        state.idle_health = None;
    } else if !snapshot.target_alive {
        state.noticed = false;
        state.noticing = 0.0;
        state.idle_health = Some(snapshot.health_fraction);
        return false;
    }
    if state.is_noticing() {
        state.noticing = (state.noticing - snapshot.dt).max(0.0);
        return false;
    }
    true
}

/// One tick of the fighter brain.
///
/// Order matters and is the spec's: observe, emit the held intent, age the
/// clocks, mature a pending press, then — on a decision tick — think.
///
/// `view` is this tick's LIVE world. The existing borrowed entrypoint is
/// preserved for clients that need to retain it; only that entrypoint clones.
/// The normal actor update uses [`tick_fighter_owned`] to move the view into
/// the delay buffer, so its vectors and owned actor IDs are never copied.
pub fn tick_fighter(
    cfg: &FighterCfg,
    state: &mut FighterState,
    snapshot: &BrainSnapshot,
    view: Option<&WorldView>,
    out: &mut ActorControlFrame,
) {
    tick_fighter_owned(cfg, state, snapshot, view.cloned(), RecoveryControl::Absent, out);
}

/// Tick a fighter and consume the view produced for it by the actor update.
/// Ownership matters here: delayed perception retains multiple whole views.
pub fn tick_fighter_owned(
    cfg: &FighterCfg,
    state: &mut FighterState,
    snapshot: &BrainSnapshot,
    view: Option<WorldView>,
    recovery_control: RecoveryControl,
    out: &mut ActorControlFrame,
) {
    // The engaged-NPC pursuit rule uses one immediate visibility check. This
    // is deliberately taken from the live view before it moves into the
    // history buffer; tactical decisions still see only delayed observations.
    let no_visible_hostile = cfg.engagement.is_some()
        && view.as_ref().is_some_and(|view| view.nearest_hostile().is_none());
    if let Some(view) = view {
        state.perception.observe(view);
    }
    let ride_before = state.sustained_recovery;
    if let Some(frame) = controlled_recovery::recovery_input(state, snapshot, recovery_control) {
        trace_ride(state, snapshot, recovery_control, ride_before, &frame);
        state.apm.elapsed_ticks = state.apm.elapsed_ticks.saturating_add(1);
        watch_the_own_attack(state, snapshot);
        state.pending_press = None;
        state.charge_hold_ticks = 0;
        state.held = ActorControlFrame::neutral();
        state.ticks_until_decision = 0;
        *out = frame;
        return;
    }

    // A room's enemy fights only once it has noticed its foe. Until then, and
    // over the beat it stands and looks, it presses nothing and holds nothing:
    // a press decided before it noticed must not come out after.
    if let Some(engagement) = cfg.engagement {
        if !engages(engagement, state, snapshot) {
            state.pending_press = None;
            state.charge_hold_ticks = 0;
            state.held = ActorControlFrame::neutral();
            *out = ActorControlFrame::neutral();
            if state.is_noticing() {
                out.facing = snapshot.face_toward(snapshot.target_delta_local().x);
            }
            return;
        }
        // A foe it fights and cannot see (one that struck it from out of
        // sight, one that slipped out of view) is sought where it believes the
        // foe is. Its moves are chosen from what it sees, so out of sight it
        // only goes there, and stands when the place is inside its own width:
        // a stick that follows the sign alone shakes it about that point.
        if no_visible_hostile {
            let side = snapshot.target_delta_local().x;
            state.pending_press = None;
            state.charge_hold_ticks = 0;
            state.held = ActorControlFrame::neutral();
            *out = ActorControlFrame::neutral();
            out.facing = snapshot.face_toward(side);
            if side.abs() > snapshot.actor_half_width.max(MIN_TURN_BAND) {
                out.locomotion = ae::LocalAxes::new(side.signum() * engagement.pursuit_effort, 0.0);
            }
            return;
        }
    }

    // The APM window is wall time, not decision time: a brain that thinks slowly
    // and presses every thought is still pressing at that rate.
    state.apm.elapsed_ticks = state.apm.elapsed_ticks.saturating_add(1);

    // before the held frame is emitted and before the pending press matures:
    // a press decided while free is stale the moment a relationship exists, and
    // maturing it would spend an APM token on a button that cannot fire.
    if let Some(frame) = capture_context_frame(snapshot, state.perception.perceive()) {
        state.pending_press = None;
        state.held = frame.clone();
        *out = frame;
        return;
    }

    // Emit held intent, then clear every edge-triggered input before this tick's
    // decision. New press edges must be added to `clear_edges` or they will latch
    // across ticks.
    let mut frame = state.held.clone();
    frame.clear_edges();

    // THE HELD BUTTON IS DERIVED, NEVER LATCHED. `clear_edges` deliberately
    // leaves sustains alone, so a sustain written once would stay written;
    // spending the charge here means the only thing that can hold a button down
    // is a charge that has ticks left.
    //
    // ⛔ BOTH FIELDS, EVERY TICK. Writing only the one the current gesture wants
    // would leave the OTHER stuck down across a switch — a brain that charged a
    // smash and then chose a special would hold Attack forever.
    watch_the_own_attack(state, snapshot);
    state.charge_hold_ticks = state.charge_hold_ticks.saturating_sub(1);
    release_a_charge_the_foe_is_leaving(cfg, state, snapshot);
    hold_the_committed_button(state, &mut frame);

    if state.ticks_until_decision > 0 {
        state.ticks_until_decision -= 1;
    }

    // THE INPUT BUFFER. A press that matures while the body is in hitstun is
    // HELD, not spent: the gate would eat the edge, and the emission below is
    // open-loop — it charges an APM token and arms `OwnAttack` on the
    // assumption the press reached the body. See `reeling::still_reeling`.
    let reeling = state
        .perception
        .perceive()
        .is_some_and(super::reeling::still_reeling);

    let mut pressed_binding = None;
    match state.pending_press.as_mut() {
        Some(PendingAttack { ticks: 0, .. }) if reeling => {
            // Buffered. It comes out on the first tick the stun has run down,
            // or the next decision replaces it with what THAT tick wants.
        }
        Some(PendingAttack { ticks: 0, .. }) => {
            let PendingAttack { binding, move_id, hold_ticks: hold, move_ticks, .. } =
                state.pending_press.take().expect("a press is due");
            // The opening can close between the decision and the press.
            let lost_opening = snapshot.attack_kit.iter().any(|attack| {
                if attack.binding != binding || attack.move_id != move_id.as_ref() {
                    return false;
                }
                state.perception.perceive().is_some_and(|view| {
                    (attack.frames.captures && !capture_still_possible(&view, attack))
                        || (attack.frames.self_benefit.is_some() && !can_use_break(
                            &view, attack, snapshot.movement_tuning.as_ref()
                                .map_or(cfg.tuning.ground_speed, |t| t.max_run_speed),
                        ))
                })
            });
            // THE ONE EMISSION POINT. A press with no APM token is DROPPED
            // and the held movement stays, which is what makes the humanity
            // histogram a measurement of behaviour rather than of intent.
            if !lost_opening && state.apm.may_press(cfg.profile.apm_cap, cfg.tick_hz) {
                pressed_binding = Some(binding);
                state.apm.presses = state.apm.presses.saturating_add(1);
                let special = binding.verb == ambition_characters::brain::attack_kit::AttackVerb::Special;
                state.recent.press(special.then_some(move_id.as_ref()));
                // The charge starts on the frame the press does, because the
                // move freezes at its authored hold point and asks what the
                // button is doing — a hold armed a tick later has already
                // missed the question.
                state.charge_hold_ticks = hold;
                state.charge_hold_gesture = charge_gesture_of(binding.verb);
                hold_the_committed_button(state, &mut frame);
                if move_ticks > 0 {
                    state.own_attack = Some(OwnAttack {
                        binding,
                        move_id,
                        watch_ticks: move_ticks.saturating_add(state.perception.delay_ticks() as u32),
                        refuse_ticks: move_ticks,
                        before: snapshot.own_move.as_ref().map(|playing| playing.instance),
                        instance: None,
                        landed: false,
                    });
                }
            }
        }
        Some(pending) => pending.ticks -= 1,
        None => {}
    }

    let committed_steering = pressed_binding.map(|_| (frame.locomotion, frame.facing));
    if state.ticks_until_decision == 0 {
        state.ticks_until_decision = cfg.interval();
        // Each decision reacts in its own time (`REACTION_SPREAD`). The draw is
        // from the seat's own stream, so two seats of one character do not
        // vary together. A delay too short to spread draws nothing.
        if state.perception.spread_ticks() > 0 {
            let sample = next_signed_unit(&mut state.noise);
            state.perception.react(sample);
        }
        decide(cfg, state, snapshot, pressed_binding.is_some(), &mut frame);
    }

    state.held = frame.clone();

    // The emitted gesture owns its aim even if this tick prepares another attack.
    if let Some(binding) = pressed_binding {
        if let Some((locomotion, facing)) = committed_steering {
            frame.locomotion = locomotion;
            frame.facing = facing;
        }
        aim_the_stick(binding, snapshot.actor_facing, &mut frame);
        press_the_chosen_attack(binding, &mut frame);
    }

    play_the_riff(cfg, state, snapshot, &mut frame);

    // REELING IS A REFLEX, AND IT IS AN OVERLAY RATHER THAN AN INTENT.
    //
    // DI and the hitlag shift are read off the held stick on the frames a hit
    // resolves, which the decision cadence does not line up with: a brain that
    // thinks every five ticks would DI whatever it happened to be walking
    // toward. So the survival stick is recomputed every tick and written to the
    // emitted frame only.
    //
    // It is deliberately NOT stored in `state.held`. Held intent is what this
    // brain decided; a reflex is what its body is doing to it. Storing it would
    // leave the fighter drifting along the last launch for the rest of the
    // decision interval after hitstun ended.
    if let Some(view) = state.perception.perceive() {
        if let Some(stick) = super::reeling::survival_stick(view) {
            frame.locomotion = stick;
        } else if pressed_binding.is_none() && state.pending_press.is_none()
            && !frame.jump_pressed() && !frame.burst_pressed() && !frame.shield_held()
        {
            if let Some(aim) = guide_shot(snapshot, &view) {
                frame.locomotion = aim;
            }
        }
        // The tech is on the same reflex clock and for the same reason: the
        // window is twenty frames wide and the decision cadence is five, so a
        // read made only on decision ticks would miss most landings. It spends
        // no APM — a tech is a hand reacting, not a plan.
        if super::reeling::tech_press(view) {
            frame.set_burst_pressed(true);
        }
    }
    *out = frame;
}

/// Guide a shot only while the launch move owns the body. After that,
/// the same stick must be free for the next step or attack.
fn guide_shot(
    snapshot: &BrainSnapshot,
    view: &ambition_characters::perception::Perceived<'_>,
) -> Option<ae::LocalAxes> {
    use ambition_characters::brain::fighter::options::predicted_actor_offset;

    let (shot, age) = snapshot.own_move.as_ref()?.guided_shot?;
    if snapshot.execution_withheld || shot.speed <= 0.0 {
        return None;
    }

    // Estimate travel from the muzzle. Use the delayed target observation
    // and stop steering when the shot has passed the target.
    let target = view.fighter_target()?;
    let front = shot.offset.0 + age * shot.speed;
    let (x, _) = predicted_actor_offset(view, target, 0.0);
    let gap = x - front - shot.radius - target.half_extent.x;
    if gap <= 0.0 {
        return None;
    }
    let (x, y) = predicted_actor_offset(view, target, gap / shot.speed);
    let facing = if view.self_view.facing < 0.0 { -1.0 } else { 1.0 };
    Some(ae::LocalAxes::new(facing * (x - front).max(shot.radius), y - shot.offset.1).normalize_or_zero())
}

/// Learn whether this body's own last attack hit, and decline a binding that
/// whiffed for as long as its move plays (BRAIN road 1).
///
/// The outcome is the combat authority's record of the use of the move this
/// press started (`BrainSnapshot::own_move`). Match a new instance of the
/// selected move before reading its contact. This fact comes from the combat
/// authority without a perception delay. A different move ends the watch.
/// Every tick, not only on decision ticks: a strike can be shorter than the
/// decision interval.
fn watch_the_own_attack(state: &mut FighterState, snapshot: &BrainSnapshot) {
    if let Some(refused) = state.refused.as_mut() {
        refused.ticks = refused.ticks.saturating_sub(1);
        if refused.ticks == 0 {
            state.refused = None;
        }
    }
    let Some(own) = state.own_attack.as_mut() else {
        return;
    };
    let playing = snapshot.own_move.as_ref();
    let mut over = false;
    match (own.instance, playing) {
        (None, Some(now)) if Some(now.instance) != own.before => {
            if now.move_id() != own.move_id.as_ref() {
                state.own_attack = None;
                state.charge_hold_ticks = 0;
                return;
            }
            own.instance = Some(now.instance);
            own.landed |= now.contact.overlapped;
        }
        (Some(mine), Some(now)) if now.instance == mine => own.landed |= now.contact.overlapped,
        (Some(_), _) => over = true,
        (None, _) => {}
    }
    own.watch_ticks = own.watch_ticks.saturating_sub(1);
    if over || own.watch_ticks == 0 {
        let own = state.own_attack.take().expect("a watched move ended");
        if own.instance.is_some() && !own.landed {
            state.refused = Some(RefusedAttack {
                binding: own.binding,
                move_id: own.move_id,
                ticks: own.refuse_ticks,
            });
        }
    }
}

/// A fighter with a full kit does not press one special more than two times in five. A person
/// who is shot at again and again learns nothing and enjoys nothing. A rise that brings it home
/// is not an attack, and it is not asked here.
fn is_tired_of(state: &FighterState, kit: usize, binding: ambition_characters::brain::attack_kit::AttackBinding, move_id: &str) -> bool {
    use ambition_characters::brain::{attack_kit::AttackVerb, fighter::RecentPresses};
    kit >= RecentPresses::SMALL_KIT && binding.verb == AttackVerb::Special && state.recent.tired_of(move_id)
}

fn refuses(state: &FighterState, binding: ambition_characters::brain::attack_kit::AttackBinding, move_id: &str) -> bool {
    state.refused.as_ref().is_some_and(|refused| {
        refused.binding == binding && refused.move_id.as_ref() == move_id
    })
}

/// What a fighter inside a capture presses — `None` at neither end of one.
///
/// the same two fields a person's Attack button writes, and no capture API
/// at all. `trigger_moveset_moves` reads the RELATIONSHIP and turns a neutral
/// press into a pummel and a forward press into a throw; a brain that reached
/// for a capture-specific verb would be the CPU-only road this design exists
/// without.
///
/// the captive is not silent and the captor is not idle, which are the
/// two failures this replaces. A held body struggles — that is its whole agency
/// and the only thing it may ask for — and a holding body spends the hold rather
/// than standing in it until the clock runs out.
/// The percent past which a throw is thrown to KILL: toward the nearer blast
/// line, whichever way this body faces.
const KILL_THROW_FRAC: f32 = 0.6;
/// The percent past which a throw SETS UP: back-thrown off the stage when the
/// edge is behind, up-thrown into a juggle when it is not.
const SETUP_THROW_FRAC: f32 = 0.3;
/// Floor room on both sides past which a low-percent throw is a down throw: a
/// tech chase needs stage to chase on.
const TECH_CHASE_ROOM_PX: f32 = 2.0 * ambition_characters::brain::fighter::situation::CORNER_MARGIN_PX;

/// Use the hold to identify the captive. Read damage only from the delayed view.
fn throw_direction(
    view: ambition_characters::perception::Perceived<'_>,
    captive_id: &str,
) -> ambition_characters::actor::attack_gesture::AttackDir {
    use ambition_characters::actor::attack_gesture::AttackDir;
    let Some(foe) = view.actors.iter().find(|actor| actor.id == captive_id) else {
        return AttackDir::Forward;
    };
    let me = &view.self_view;
    let frame = me.acceleration_frame();
    let ahead = frame.side * if me.facing < 0.0 { -1.0 } else { 1.0 };
    let room_ahead = view.stage.exit_distance_along(me.pos, ahead);
    let room_behind = view.stage.exit_distance_along(me.pos, -ahead);
    let edge_ahead = room_ahead <= room_behind;
    let percent = foe.damage_frac();
    // Keep a possible ring out. In a health fight, damage alone does
    // not tell us that the throw can send the captive out of play.
    if foe.damage_to_defeat.is_none() && percent >= KILL_THROW_FRAC {
        return if edge_ahead { AttackDir::Forward } else { AttackDir::Back };
    }

    // Leave space for a nearby ally to escape the next ground attack.
    // With allies on both sides, send the captive above them.
    let reach = foe.threat_reach.unwrap_or(0.0).max(foe.attack_reach.unwrap_or(0.0));
    let mut front = false;
    let mut back = false;
    for ally in &view.actors {
        if !ally.alive || !ally.ally || ally.hostile_to_self || !ally.on_ground || ally.id == captive_id {
            continue;
        }
        // A partner can cross behind the captor during the reaction delay.
        let (side, down) = ambition_characters::brain::fighter::options::predicted_actor_offset(&view, ally, 0.0);
        let axes = ally.gravity_down.map_or(frame, ae::AccelerationFrame::new);
        let clearance = me.half_extent.x + axes.half_extent_along(ally.half_extent, ahead);
        if side.abs() > reach + clearance
            || down.abs() > me.half_extent.y + axes.half_extent_along(ally.half_extent, frame.down)
        {
            continue;
        }
        // A partner who overlaps the captor can cross during the throw.
        front |= side >= -clearance;
        back |= side <= clearance;
    }
    match (front, back) {
        (true, true) => return AttackDir::Up,
        (true, false) => return AttackDir::Back,
        (false, true) => return AttackDir::Forward,
        (false, false) => {}
    }

    if percent >= SETUP_THROW_FRAC {
        if edge_ahead {
            AttackDir::Up
        } else {
            AttackDir::Back
        }
    } else if room_ahead.min(room_behind) >= TECH_CHASE_ROOM_PX {
        AttackDir::Down
    } else {
        AttackDir::Up
    }
}

fn capture_context_frame(
    snapshot: &BrainSnapshot,
    view: Option<ambition_characters::perception::Perceived<'_>>,
) -> Option<ActorControlFrame> {
    if snapshot.captured {
        let mut frame = ActorControlFrame::neutral();
        // no APM token. Mashing out of a grab is the one thing a person
        // really does at machine speed, and spending the decision budget on it
        // would make a fighter's escape compete with its next attack.
        if ambition_characters::control::struggling_this_tick(snapshot.captured_for, snapshot.dt) {
            frame.set_melee_pressed(true);
        }
        return Some(frame);
    }
    let held = snapshot.captive.as_ref()?;
    let mut frame = ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    // A neutral press asks for the first pummel. Then use the throw stick.
    frame.attack_axis = if held.pummels_landed >= 1 {
        // MIRRORED: `attack_dir_from_axis` reads `axis.x * facing`, so a bare
        // `+x` is *forward* only for a right-facing body. See `aim_the_stick`.
        use ambition_characters::actor::attack_gesture::{AttackDir, TILT_DEFLECTION};
        let facing = if snapshot.actor_facing < 0.0 {
            -1.0
        } else {
            1.0
        };
        // Up reads as `-y`. Forward stays the answer when no view reached
        // this brain yet (the first tick), which is what it always threw.
        match view.zip(held.id.as_deref()).map_or(AttackDir::Forward, |(view, id)| throw_direction(view, id)) {
            AttackDir::Back => ae::LocalAxes::new(-TILT_DEFLECTION * facing, 0.0),
            AttackDir::Up => ae::LocalAxes::new(0.0, -TILT_DEFLECTION),
            AttackDir::Down => ae::LocalAxes::new(0.0, TILT_DEFLECTION),
            AttackDir::Forward | AttackDir::Neutral => {
                ae::LocalAxes::new(TILT_DEFLECTION * facing, 0.0)
            }
        }
    } else {
        ae::LocalAxes::ZERO
    };
    Some(frame)
}

/// Wait until every visible foe is outside striking distance for the
/// duration of the move. Allow for the distance each side can close.
fn can_use_break(
    view: &ambition_characters::perception::Perceived<'_>,
    candidate: &AttackCandidate,
    speed: f32,
) -> bool {
    let me = &view.self_view;
    use ambition_entity_catalog::SelfBenefit;
    let worthwhile = match candidate.frames.self_benefit {
        Some(SelfBenefit::Transform { min_damage }) => me.damage_taken.max(0) as u32 >= min_damage,
        Some(SelfBenefit::Restore { amount }) => me.damage_taken >= amount,
        None => false,
    };
    worthwhile
        && candidate.legality == ambition_characters::brain::attack_kit::ActionLegality::Now
        && me.on_ground
        && view.incoming_threats().next().is_none()
        && view.hostiles().all(|foe| {
            let range = foe.threat_reach.unwrap_or_default().max(foe.attack_reach.unwrap_or_default());
            let toward = (foe.pos - me.pos).normalize_or_zero();
            let closing = speed.max(-foe.vel.dot(toward));
            let coast = if me.vel.dot(toward) > 0.0 { me.stop_distance } else { 0.0 };
            let gap = me.pos.distance(foe.pos) - (me.half_extent + foe.half_extent).dot(toward.abs());
            gap > range + coast + closing * (candidate.frames.total_s + view.staleness_s())
        })
}

/// The decision tick: perceive, classify, generate, refine, translate.
fn decide(
    cfg: &FighterCfg,
    state: &mut FighterState,
    snapshot: &BrainSnapshot,
    press_due: bool,
    frame: &mut ActorControlFrame,
) {
    let Some(view) = state.perception.perceive() else {
        return;
    };
    let situation = classify(view);

    // A press is armed at one decision and matures several ticks later, and the
    // situation can change in between — which on a platform stage it does, in
    // the one direction that matters. The trace caught it exactly: an attack
    // armed while airborne OVER the lip (`floor_edge=Some(45)`, still `Neutral`)
    // matured two decisions later with the body past the edge and asking to
    // `Recover`, and every attack in this engine LUNGES. So the fighter's own
    // queued swing carried it out at 700 px/s while its emitted input said left.
    //
    // and it is a DROP, not a ban — the distinction matters now that L2 offers a recovering
    // body its lifting moves. The stale press dies here; `generate_options` runs below and re-arms
    // from the Recovery option set in this same tick, so a body whose kit contains a way home
    // presses that instead of nothing.
    //
    // It no longer does — refusing was right about attacking and wrong about the repertoire,
    // since a genre fighter's answer to being offstage IS a move.)
    //
    // ⭐ AND THE SAME DROP WHILE REELING, for the buffer's sake. `tick_fighter`
    // holds a matured press through hitstun; a decision made inside the stun
    // must be free to replace it, or the press that comes out on the first
    // actionable tick is the one decided BEFORE the hit — a jab aimed at a foe
    // who has since launched this body across the stage. The buffered press is
    // always the latest decision's, which is what a person's buffer holds too.
    if situation == Situation::Recovery || super::reeling::still_reeling(view) {
        state.pending_press = None;
    }

    // HABIT OBSERVATION IS PART OF THE DECISION TICK (§13.5). The foe's
    // observable choice since the last decision is fed to the model under the
    // situation that was live when it happened. This is FB5's missing writer —
    // until now the only thing that called `observe` was a test.
    let sample = foe_sample(view);
    if let (Some(previous), Some(current)) = (state.last_foe, sample) {
        state
            .habits
            .observe(situation, infer_choice(previous, current));
    }
    state.last_foe = sample;

    // THE KIT RIDES THE SNAPSHOT (§13.2). The brain cannot see the body's
    // moveset — `ambition_combat` depends on `ambition_characters` and not the
    // reverse — so the actors-side snapshot builder fills `attack_kit` from the
    // body's real `ActorMoveset`, exactly like `actor_aerial`. Body-derived truth
    // arriving through the world-in port.
    let mut options = generate_options(
        view,
        situation,
        &snapshot.attack_kit,
        &cfg.profile.utility_weights,
    );
    if !cfg.raises_guard {
        options.movement.retain(|option| option.verb != MovementVerb::Shield);
    }
    // THE TACTICAL INTENT (`tactics` profiles only): the objective held
    // across decisions narrows the lists the ranking below chooses from. It
    // never adds a move the scorer did not offer, save the plain approach a
    // punish closes with.
    if cfg.profile.tactics {
        state.intent = ambition_characters::brain::fighter::intent::select(
            state.intent.as_ref(),
            view,
            situation,
            &snapshot.attack_kit,
            cfg.tuning.ground_speed,
            cfg.tick_hz,
            cfg.interval(),
        );
        if let Some(intent) = state.intent.as_ref() {
            ambition_characters::brain::fighter::intent::constrain(intent, view, &mut options, cfg.tuning.ground_speed);
        }
        // THE INTENT'S OWN TRACE (`AMBITION_INTENT_TRACE=1`): what it held,
        // against what it saw, and what it left the ranking to choose from.
        static INTENT_TRACE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
            std::env::var("AMBITION_INTENT_TRACE").is_ok_and(|value| value != "0")
        });
        if *INTENT_TRACE {
            if let Some(foe) = view.fighter_target() {
                eprintln!(
                    "[intent] {:?} {:?} gap={:.0} foe={:?} left={:.2} commit={:.2} threat={:?} moves={:?} attacks={:?}",
                    snapshot.subject,
                    state.intent.as_ref().map(|i| i.kind),
                    ambition_characters::brain::fighter::options::side_gap(&view),
                    foe.phase,
                    foe.phase_remaining,
                    ambition_characters::brain::fighter::options::foe_commitment(&view, foe),
                    foe.threat_reach,
                    options.movement.iter().map(|m| m.verb).collect::<Vec<_>>(),
                    options.attacks.iter().map(|a| a.move_id.as_str()).collect::<Vec<_>>(),
                );
            }
        }
    }
    // THE RANKING'S OWN TRACE (`AMBITION_RANK_TRACE=1`): the top four admitted
    // attacks with the features behind their scores, one line each. The
    // decision trace says what was chosen; this says what it beat and by
    // what. `scripts`-side reader: `rank_hist.py` in the fighter-brain notes.
    static RANK_TRACE: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var("AMBITION_RANK_TRACE").is_ok_and(|value| value != "0")
    });
    if *RANK_TRACE {
        let foe_pct = view.fighter_target().map_or(0.0, |f| f.damage_frac());
        if let Some(foe) = view.fighter_target() {
            let a = &options.admission;
            eprintln!(
                "[admit] {:?} {:?} gap={:.0} candidates={} admitted={} off_axis={} miss={:.0} along={:.0} across={:.0} me_ground={} foe_ground={} foe_phase={:?} stale={:.2}",
                snapshot.subject, situation,
                ambition_characters::brain::fighter::options::side_gap(&view),
                a.candidates, a.admitted, a.off_axis, a.nearest_miss_px, a.miss_along, a.miss_across,
                view.self_view.on_ground, foe.on_ground, foe.phase, view.staleness_s()
            );
        }
        for (rank, a) in options.attacks.iter().take(4).enumerate() {
            let f = &a.features;
            eprintln!(
                "[rank] {:?} {:?} pct={:.2} #{rank} {} score={:.3} reach={:.2} fa={:.2} kill={:.2} risk={:.2} payoff={:.2} cap={:.2} disp={:.2}",
                snapshot.subject, situation, foe_pct, a.move_id, a.score, f.reach_fit, f.frame_advantage,
                f.kill_potential, f.stage_risk, f.expected_payoff, f.capture_value, f.displacement_value
            );
        }
    }

    // THE ROLLOUT PREDICTS THE BODY IT IS IN, not a default one. The
    // config's tuning carries the foe assumptions and the hit response; the
    // MOVEMENT half comes from the body's own authored `MovementTuning` when the
    // snapshot carries it. Without this a character that authors its own gravity
    // or run speed is predicted as somebody else — and the shadow's copied
    // constants were three-for-three wrong for weeks under exactly that shape.
    let tuning = match snapshot.movement_tuning.as_ref() {
        Some(movement) => cfg.tuning.clone().with_movement(movement),
        None => cfg.tuning.clone(),
    };

    // THE RECOVERY LENS — the one real-kernel seam in the decision.
    //
    // Built at most once per decision, on the first question that needs it
    // (`PreparedLens`), never per rolled line: the world lowering allocates a
    // block per perceived solid and does not change between the lines of one
    // decision. `None` — no kit on the snapshot, or a
    // view that names no stage — leaves L3 exactly as it was, which is what makes
    // this safe for every brain seat that is not a fighter on a stage.
    //
    // Both halves are body-derived truth from the world-in port, the same channel
    // `movement_tuning` and `attack_kit` arrive on. Nothing here interprets the
    // ability set; it is handed to the kernel, which owns what a body can do.
    //
    // THE ROUTES ARE PROPOSED, NOT CHOSEN. Every move in this body's kit that commands a
    // displacement becomes a candidate route, in `lifting_candidates`' deterministic order, and the
    // LENS decides which of them is useful from where the body actually is. Nothing here knows
    // whose body it is; the affordance is still derived from move geometry and never from an
    // identity.
    let route_moves =
        ambition_characters::brain::fighter::options::lifting_candidates(&snapshot.attack_kit);
    // ⭐ THE ROUTE ITSELF, not a lift reconstructed from three fields. A
    // reconstruction here could only ever describe a burst, which is how the
    // planner came to be blind to every other kind (D250).
    let routes: Vec<ambition_entity_catalog::RecoveryRoute> = route_moves
        .iter()
        .map(|c| c.frames.recovery_route)
        .collect();
    let prepared = super::recovery::PreparedLens::lazy(|| {
        snapshot
            .abilities
            .zip(snapshot.movement_tuning.as_ref())
            .and_then(|(abilities, movement)| {
                RecoveryLens::from_view(
                    &view,
                    BodyKit {
                        abilities,
                        movement: *movement,
                        model: snapshot.motion_model,
                    },
                    &routes,
                    1.0 / cfg.tick_hz.max(1.0),
                ).map(|mut lens| {
                    lens.custom_motion = snapshot.custom_motion.clone();
                    lens
                })
            })
    });
    let lens = || prepared.get();

    // ⛔ A FLIGHT THE FLOOR BELOW WILL NOT CATCH IS STEERED HOME. `classify`
    // asks whether there is ground straight down, and a body carried across
    // the stage at 500+ px/s always has some: it read Neutral and Advantage,
    // kept driving at its foe, and asked for its way home only past the
    // ledge, too fast to brake (measured 2026-11-29, Sanic at rung 5). So an
    // airborne body asks the lens, and one that does not get back by
    // drifting alone steers home now.
    //
    // ⚠ ONLY THE STEERING. Calling the whole tick `Recovery` also pressed the
    // way home from high over the stage, where the lens passed a rise by a
    // few pixels and the body left through the top line (1 → 6 stocks lost
    // in 3 × 60 s). The way home is still pressed from `Recovery` alone.
    if situation != Situation::Recovery && !view.self_view.on_ground {
        if let Some(lens) = lens() {
            let drifts_home = lens.drifts_home(super::recovery::RecoveryQuery {
                pos: view.self_view.pos,
                vel: view.self_view.vel,
                air_jumps_left: view.self_view.air_jumps_left,
            });
            if !drifts_home {
                options.movement = vec![ambition_characters::brain::fighter::options::MoveOption {
                    verb: ambition_characters::brain::fighter::options::MovementVerb::Recover,
                    score: 1.0,
                }];
            }
        }
    }

    // L3 refines L2's ranking when the profile pays for rollouts. `None` means
    // this profile does not, or there was nothing to refine.
    let refined = refine_by_rollout(
        view,
        situation,
        &options,
        &state.habits,
        &cfg.profile,
        &tuning,
        cfg.tick_hz,
        // How long this body is COMMITTED to whatever it decides: exactly until
        // it decides again.
        cfg.interval(),
        &prepared,
    );

    // MOVEMENT: the best verb the rollout did not veto.
    //
    // a verdict nothing consumes is not a verdict. L3 now rolls each
    // movement line and names the ones that end with this body out of the world;
    // if the rig still took `movement.first()`, that list would be a field in a
    // struct and the fighter would keep walking off the stage — which is the
    // exact defect class this codebase keeps rediscovering (a registration that
    // is inert, a seam that is unreachable, a refusal that cannot fire).
    //
    // L2 scores where the floor is NOW. The rollout is the only thing in the
    // brain that knows where the body will BE, so on this one question it
    // outranks the score rather than adjusting it.
    let vetoed = refined
        .as_ref()
        .map(|refined| refined.suicidal_movement.as_slice())
        .unwrap_or(&[]);
    // NO VERB HAS SPOKEN YET, SO THERE IS NO LATERAL INPUT YET. `frame`
    // arrives holding the last decision's answer; clearing here rather than
    // inside each verb makes "nothing was chosen" mean "nothing is pressed"
    // structurally, instead of depending on every branch below to remember.
    //
    // this replaced an explicit `halt()` on the empty case. An unreachable refusal reads as
    // protection while protecting nothing; `ladder_probe` confirmed it fires zero times across five
    // matches.
    frame.locomotion = ae::LocalAxes::ZERO;
    // ⛔⛔ AN UNMODELLED VERB IS NOT A SAFE ONE, AND THIS READ IT AS ONE.
    // `movement_intent` returns `None` for the verbs the shadow cannot
    // simulate — Dodge, Blink, Shield-as-motion — and says outright that
    // *"a rollout that reported every unknown as safe or as fatal would be
    // lying in one direction or the other"*. It reports neither: the option is
    // dropped from the rolled set, so it never appears in `vetoed`. A `find`
    // over "not vetoed" then promotes it above every verb the rollout DID judge,
    // and — worse — it stops `least_bad_movement` from ever firing, because that
    // fallback is gated on every OFFERED verb being vetoed and an unjudged one
    // never is.
    //
    // ⭐ MEASURED, seed 0 of `ladder_rig --sweep-below`, the two ticks before
    // level 6 dies at 0%:
    //
    // ```text
    // offered=[Approach, Dodge, Jump] vetoed=[Approach, Jump]
    //   unmodelled=[Dodge] chose=Some(Dodge) least_bad=Some(Approach)
    // ```
    //
    // The rollout had an answer for "everything I can judge is fatal" and it was
    // discarded for a verb nobody rolled. Two ticks later the body is off the
    // stage.
    //
    // ⭐ SO THE FALLBACK IS GATED ON THE JUDGED SET, not the offered one. Three
    // tiers, in the order the rollout's own contract implies:
    //
    // ```text
    // 1. judged and not vetoed   the rollout says this one lives
    // 2. least-bad               every judged line is fatal; this one dies latest
    // 3. unmodelled              nobody knows; better than a known death, and
    //                            worse than a measured survival
    // ```
    let unmodelled = refined
        .as_ref()
        .map(|refined| refined.unmodelled_movement.as_slice())
        .unwrap_or(&[]);
    // ⚠ UNCONDITIONAL, like the jitter's second draw: every decision spends
    // exactly one sample on the mix, so the stream is a function of the tick
    // count and not of what the draws were.
    let mix = next_signed_unit(&mut state.noise).abs();
    // The attack's own draw, taken here beside the movement's so both are
    // unconditional; the grab or dash attack beside the jab on an approach.
    let attack_mix = next_signed_unit(&mut state.noise).abs();
    let mix_margin = MIX_MARGIN_BASE + MIX_MARGIN_PER_NOISE * cfg.profile.execution_noise.max(0.0);
    // How long the foe cannot answer: what the ranking priced its advantage
    // against, and what a charge is bounded by.
    let commitment = view.fighter_target().map_or(0.0, |foe| {
        ambition_characters::brain::fighter::options::foe_commitment(&view, foe)
    });
    let chosen = pick_movement_mixed(
        &options.movement,
        vetoed,
        unmodelled,
        refined
            .as_ref()
            .and_then(|refined| refined.least_bad_movement),
        mix,
        mix_margin,
    ).filter(|&verb| !press_due || !reserves_attack_frame(verb));
    if let Some(verb) = chosen {
        apply_movement(verb, view, frame);
    }
    let movement_owns_press = chosen.is_some_and(reserves_attack_frame) || frame.shield_held();
    if movement_owns_press {
        state.pending_press = None;
    }

    // A chosen attack carries its exact move binding through execution noise.
    // During recovery, the movement kernel has final authority: an endorsed
    // route is pressed, an already-regained state presses nothing, and a bounded
    // search miss falls back to the ordinary attack ranking.
    let endorsed_recovery = if situation == Situation::Recovery {
        lens().map(|lens| {
            lens.best_route(super::recovery::RecoveryQuery {
                pos: view.self_view.pos,
                vel: view.self_view.vel,
                air_jumps_left: view.self_view.air_jumps_left,
            })
        })
    } else {
        None
    };
    // ⛔ A WAY HOME THROWN AS AN ATTACK MUST STILL GET THE BODY HOME. An up
    // special is priced as a swing outside Recovery, and its rise is not
    // costed there (a route home is not charged for moving the body). So the
    // lens, which flies the body under its own gravity, is asked whether
    // throwing it from here regains support. Measured 2026-10-30
    // (`ko_envelope selfko`, 23 fighters): three of five remaining self-KOs
    // were one fighter's up special pressed as an attack after a double jump,
    // rising through the top blast line at 0%.
    //
    // ⛔ AND A MOVE THAT THROWS ITS OWNER MUST LEAVE IT SOMEWHERE IT CAN GET
    // BACK FROM. A special that leaves its floor is authored to, so the move
    // will not stop at the ledge for him; the lens is asked from where the
    // throw lets go, at the speed it was thrown. Measured 2026-11-29, Sanic at
    // rung 5: `blue_streak` (860 px/s for 0.37 s) pressed with 180 px of floor
    // ahead let go 128 px past the edge at 810 px/s, and from there the lens
    // found no way home even with `spring_launch` in hand. A throw into the
    // floor is not asked: its end would sit inside the solid it hits.
    let throws_itself_away = |binding: ambition_characters::brain::attack_kit::AttackBinding, move_id: &str| {
        let Some(candidate) = snapshot.attack_kit.iter().find(|c| c.binding == binding && c.move_id == move_id) else {
            return false;
        };
        let me = &view.self_view;
        let here = super::recovery::RecoveryQuery {
            pos: me.pos,
            vel: me.vel,
            air_jumps_left: me.air_jumps_left,
        };
        let route = candidate.frames.recovery_route;
        if route.offers_a_way_home() {
            return lens().is_some_and(|lens| !lens.route_survives(here, route));
        }
        let Some(((side_speed, down_speed), distance)) =
            ambition_characters::brain::fighter::options::thrown_motion(&candidate.frames)
        else {
            return false;
        };
        if down_speed > side_speed.abs() {
            return false;
        }
        // The lens is built only for a throw it must judge.
        let Some(lens) = lens() else {
            return false;
        };
        let basis = me.acceleration_frame();
        let facing = if me.facing < 0.0 { -1.0 } else { 1.0 };
        let thrown = basis.side * (side_speed * facing) + basis.down * down_speed;
        !lens.regains_support(super::recovery::RecoveryQuery {
            pos: me.pos + thrown.normalize_or_zero() * distance,
            vel: thrown,
            air_jumps_left: me.air_jumps_left,
        })
    };
    // Keep the authored move id with the physical binding so traces can identify
    // the selected action even when multiple moves share a button/direction.
    let wants_attack: Option<(
        ambition_characters::brain::attack_kit::AttackBinding,
        String,
    )> = match endorsed_recovery {
        Some(verdict) if verdict.regained() => verdict
            .route
            .and_then(|index| route_moves.get(index))
            .map(|candidate| (candidate.binding, candidate.move_id.clone())),
        // A completed recovery search with no endorsed route is authoritative:
        // press no recovery attack. Movement steering continues and the next
        // decision re-evaluates from the new state.
        Some(_) => None,
        // A maneuver changes the stance used to build the attack kit.
        // Choose the attack from the next stance, after the maneuver starts.
        None if movement_owns_press => None,
        // Choose between pressure and a step into grab range. Keep a
        // step in progress while the opponent continues to guard.
        None if situation == Situation::Neutral
            && chosen == Some(MovementVerb::Approach)
            && state.habits.read(situation).is_some_and(|(choice, frequency)| {
                let me = &view.self_view;
                let closing = me.vel.dot(me.acceleration_frame().side) * frame.locomotion.x > 0.0;
                choice == Choice::Shield && (closing || attack_mix < 0.5 * frequency)
            })
            && options.can_close_on_guard(&view, &snapshot.attack_kit, tuning.ground_speed) => None,
        // A ranged shot can stay available for the entire break.
        // Use the opening to change form or restore health before firing.
        None => snapshot.attack_kit.iter()
            .find(|candidate| {
                candidate.frames.self_benefit.is_some()
                    && matches!(situation, Situation::Neutral | Situation::Disadvantage)
                    && can_use_break(&view, candidate, tuning.ground_speed)
                    && !refuses(state, candidate.binding, &candidate.move_id)
            })
            .map(|candidate| (candidate.binding, candidate.move_id.clone()))
            .or_else(|| refined.as_ref()
                .and_then(|refined| refined.binding.zip(refined.move_id.clone()))
                .filter(|(binding, move_id)| {
                    !refuses(state, *binding, move_id)
                        && !is_tired_of(state, snapshot.attack_kit.len(), *binding, move_id)
                        && !throws_itself_away(*binding, move_id)
                }))
            .or_else(|| {
                // The ranking's best, or its runner-up by the same draw the
                // movement uses: a grab beside a jab, a dash attack beside a
                // tilt, priced near-equal by the situation.
                let mut ranked = options
                    .attacks
                    .iter()
                    .filter(|attack| {
                        !refuses(state, attack.binding, &attack.move_id)
                            && !is_tired_of(state, snapshot.attack_kit.len(), attack.binding, &attack.move_id)
                            && !throws_itself_away(attack.binding, &attack.move_id)
                    });
                let best = ranked.next()?;
                // Across VERBS only: the grab or the special beside the basic.
                // Two basics a hair apart are the ranking's call, which the
                // refusal tests pin as an argmax.
                let runner_up = ranked
                    .next()
                    .filter(|attack| attack.binding.verb != best.binding.verb)
                    .map(|attack| (attack, attack.score));
                let picked = mixed_pick(best, best.score, runner_up, attack_mix, mix_margin);
                Some((picked.binding, picked.move_id.clone()))
            })
            // ⭐⭐ **AND WHEN NOTHING IN THE KIT CAN REACH THEM, A MOVE THAT
            // TRAVELS IS STILL AN ANSWER — but only because it TRAVELS THE
            // RIGHT WAY, which is a movement question and is asked as one.**
            //
            // ⛔⛤ The shape this replaces re-admitted a hitless self-launcher
            // to the ATTACK menu whenever that menu came out empty, reasoning
            // that the alternative was a body that could not act. It was not:
            // movement is chosen separately a few lines above and already
            // offers `Approach`, so an empty attack menu means walk at them.
            // `best_motion` withholds the press unless the displacement
            // actually carries this body toward the opponent
            // ([`MOTION_WORTH_PRESSING`]), which is what stops the medic
            // arming a vertical launch at a foe standing level with her.
            .or_else(|| {
                options
                    .best_motion()
                    .filter(|motion| !throws_itself_away(motion.binding, &motion.move_id))
                    .map(|motion| (motion.binding, motion.move_id.clone()))
            }),
    };
    // A HAND HOLDING A BUTTON IS NOT PRESSING SOMETHING ELSE.
    //
    // Measured in a real match: smashes were armed with a full charge and paid
    // out at zero, because the next decision five ticks later armed another
    // attack and the emission reset the hold to that press's own — nearly always
    // a tap's. Seventeen smashes shared 283 held ticks between them and not one
    // reached its move's hold point. The charge in flight is a commitment, so it
    // owns the button until it is spent.
    let charging = state.charge_hold_ticks > 0;
    if let (Some((binding, move_id)), None, false) =
        (wants_attack.as_ref(), state.pending_press.as_ref(), charging)
    {
        // ⛔⛤ **THIS WAS `(sample * noise * interval).round()`, AND IT MADE THE
        // HARDEST CPU FRAME-PERFECT.** `round()` returns 0 for every possible
        // sample whenever `noise * interval < 0.5`, and the shipped ladder's rung
        // 9 lands at `0.10 * 5 = 0.4999999701976776` in f32 — **under the tie by
        // 3e-8**. So the top rung pressed exactly on its decision ticks forever,
        // against a design that says level 9 is *"small numbers, never zero — a
        // frame-perfect CPU is not a hard opponent, it is a different game"*.
        // MEASURED, not inferred: two seats on DIFFERENT seeds pressed on
        // IDENTICAL ticks across 600 ticks and 24 presses.
        //
        // ⛔⛤ **AND IT SILENTLY VOIDED THE PER-SEAT COGNITION STREAM.** This site
        // was then that stream's ONLY consumer in the tree, so at rung 9 the per-seat
        // seed had no observable effect at all — the reflection
        // `two_participants_of_one_character_do_not_share_a_stream` exists to
        // prevent, unreachable at the shipped rung.
        //
        // ⭐⭐ **FIXED BY THE QUANTIZATION, NOT BY THE CONSTANT, AND THAT IS THE
        // WHOLE POINT.** Raising rung 9's noise until it clears the tie would be
        // a number tuned to `interval == 5`; `decision_interval_ticks` is an
        // AUTHORABLE field, so a character choosing 3 would put rung 9 — and
        // rungs 8 and 7 — back under the boundary with nothing to say so.
        // Probabilistic quantization takes the whole ticks always and the
        // FRACTION of a tick with probability equal to that fraction, so
        // `P(jitter >= 1) = span / 2` for any span: **a nonzero execution noise
        // can never be a no-op, at any interval, by construction.** The ladder
        // keeps every authored number it had.
        //
        // ⚠ EXPECTED JITTER IS `span / 2` EXACTLY, so the rungs stay ordered by
        // their authored noise — rung 9 remains the smallest, which is what
        // "small numbers, never zero" asks for.
        //
        // ⚠ THE SECOND DRAW IS UNCONDITIONAL, so stream consumption does not
        // depend on the value drawn. A conditional draw would make the sequence
        // a function of the samples themselves, which is harder to reason about
        // under rollback for no benefit.
        let jitter = if cfg.profile.execution_noise > 0.0 {
            let sample = next_signed_unit(&mut state.noise).abs();
            let dither = next_signed_unit(&mut state.noise).abs();
            jitter_ticks(
                sample,
                dither,
                cfg.profile.execution_noise * cfg.interval() as f32,
            )
        } else {
            0
        };
        // THE PRESS CANNOT OUTLIVE THE DECISION THAT MEANT IT. `cfg.interval()` is *"how
        // long this body is COMMITTED to whatever it decides: exactly until it decides again"*,
        // and the aimed stick above is held for exactly that long.
        let jitter = jitter.min(cfg.interval().saturating_sub(1));
        // ⛔ AN ENDORSED WAY HOME IS PRESSED WHEN THE FORECAST PRESSED IT. The
        // lens searched the burst from this decision plus its windup, and a body
        // off the stage keeps falling while the hand is late. Seen 2026-12-16,
        // Sanic against the pointed polygon at rung 5: a jittered `spring_launch`
        // lifted 5 ticks after the decision against a forecast of 3, met the
        // stage's lower corner and was deflected off. ⚠ NO MEASURED EFFECT ON
        // STOCKS: 48 fresh 60 s matches lost 10 stocks to self both with and
        // without this (an earlier 12-match "6 → 1" was noise). It stays because
        // it is the press the forecast evaluated (REC2). The rung's imprecision
        // stays in its reaction latency and in every other press, and the draws
        // above still run, so the stream does not depend on this.
        let presses_endorsed_route =
            endorsed_recovery.as_ref().is_some_and(|verdict| verdict.regained() && verdict.route.is_some());
        let jitter = if presses_endorsed_route { 0 } else { jitter };
        // A new press first runs on the next tick. Keep the selected
        // movement if the action limit will reject the press. A hit can
        // delay a buffered press, so check the limit again at emission.
        let mut at_press = state.apm;
        at_press.elapsed_ticks = at_press.elapsed_ticks.saturating_add(jitter.saturating_add(1));
        if at_press.may_press(cfg.profile.apm_cap, cfg.tick_hz) {
            aim_the_stick(*binding, snapshot.actor_facing, frame);
            // The strike forecast assumes ground braking or air drift
            // until the press. A recovery route keeps its steering.
            if situation != Situation::Recovery {
                frame.locomotion = ae::LocalAxes::ZERO;
            }
            keep_the_run(snapshot, *binding, move_id, view, frame);
        }
        state.pending_press = Some(PendingAttack {
            ticks: jitter,
            binding: *binding,
            move_id: move_id.as_str().into(),
            hold_ticks: match binding.verb {
                // ⛔ THE MOVE'S OWN HOLD POINT, and NO HOLD for a move with none.
                // The charge begins where the timeline FREEZES. Holding a move
                // that resolves no charge policy does nothing to the BODY, and
                // it was kept as "a no-op" through its startup plus a full
                // charge — but not to the BRAIN: a hold in flight owns the
                // button, so no other press can be armed until it runs out.
                // Measured 2026-11-29, Sanic at rung 5: after `blue_streak` (a
                // special with no charge) the hold had 62 ticks left as he flew
                // off the stage, and the endorsed `spring_launch` was chosen on
                // six decisions and never pressed.
                ambition_characters::brain::attack_kit::AttackVerb::Smash
                | ambition_characters::brain::attack_kit::AttackVerb::Special => options
                    .attacks
                    .iter()
                    .find(|attack| Some(&attack.move_id) == wants_attack.as_ref().map(|(_, id)| id))
                    .map_or(0, |attack| {
                        let frames = &attack.frames;
                        frames.charge_hold_at_s.map_or(0, |hold_at| {
                            super::charge::hold_ticks_within(
                                situation,
                                (commitment > 0.0).then(|| commitment - jitter as f32 / cfg.tick_hz.max(1.0)),
                                hold_at,
                                frames.threat_live_at_s.unwrap_or(frames.startup_s),
                                cfg.tick_hz,
                            )
                        })
                    }),
                // ⭐ A BASIC ATTACK HOLDS TOO, and for a different gesture: a
                // held Smash is a CHARGE, a held anything-else CONTINUES A
                // STRING. Both are the same button and the engine tells them
                // apart by the intent's strength, so the brain does not have to.
                //
                // ⛔ Why every basic and not only the ones with chains: a
                // continuation can reach nothing but a successor the playing
                // window already NAMES, so holding a move that authors no chain
                // is a no-op. Asking the brain which moves have chains would put
                // a second copy of the cancel table in the scorer.
                ambition_characters::brain::attack_kit::AttackVerb::Basic => {
                    super::charge::string_hold_ticks(
                        situation,
                        options
                            .attacks
                            .iter()
                            .find(|attack| {
                                Some(&attack.move_id) == wants_attack.as_ref().map(|(_, id)| id)
                            })
                            .map_or(0.0, |attack| attack.frames.startup_s),
                        cfg.tick_hz,
                    )
                }
                ambition_characters::brain::attack_kit::AttackVerb::Grab => 0,
            },
            move_ticks: options
                .attacks
                .iter()
                .find(|attack| Some(&attack.move_id) == wants_attack.as_ref().map(|(_, id)| id))
                .map_or(0, |attack| (attack.frames.total_s * cfg.tick_hz).ceil().max(0.0) as u32),
        });
        // ⛔ A CHARGE ONLY WHERE THE CHARGED STRIKE STILL MEETS THE FOE. The
        // move was admitted at its UNCHARGED timing; a hold puts its strike
        // `hold` later, so the hold is kept only if the foe, led to then, is
        // still in the region (the admission's own question,
        // [`strike_meets_foe`](ambition_characters::brain::fighter::options::strike_meets_foe)).
        // Otherwise the press is a tap. Measured 2026-10-30 (pugnacious mirror,
        // rung 5): 9 of 12 whiffed charged punches in a traced match sat at
        // their hold point while the foe moved on; refusing the move instead
        // took the smashes off the menu and other moves whiffed in their place.
        let chosen_frames = options
            .attacks
            .iter()
            .find(|attack| Some(&attack.move_id) == wants_attack.as_ref().map(|(_, id)| id))
            .map(|attack| &attack.frames);
        if let (Some(pending), Some(frames)) = (state.pending_press.as_mut(), chosen_frames) {
            if let (true, Some(hold_at)) = (
                matches!(
                    pending.binding.verb,
                    ambition_characters::brain::attack_kit::AttackVerb::Smash
                        | ambition_characters::brain::attack_kit::AttackVerb::Special
                ),
                frames.charge_hold_at_s,
            ) {
                let held_s = pending.hold_ticks as f32 / cfg.tick_hz.max(1.0);
                if held_s > hold_at {
                    let strikes_in =
                        held_s + frames.threat_live_at_s.unwrap_or(frames.startup_s) - hold_at;
                    let meets = ambition_characters::brain::fighter::options::strike_meets_foe(
                        &view, frames, strikes_in,
                        ambition_characters::brain::fighter::options::StrikeWindup::Pending(pending.binding.verb),
                    );
                    if meets == Some(false) {
                        pending.hold_ticks = 0;
                    }
                }
            }
        }
    }

    trace_decision(
        view,
        &options,
        frame,
        snapshot.subject.as_deref(),
        DecisionSummary {
            situation,
            vetoed,
            chosen,
            // ⭐ WHY `chose` IS ALSO IN `vetoed`, when it is. Without these two
            // fields "every option was fatal and this one dies latest" and "an
            // unmodelled verb outranked the modelled ones" render identically.
            least_bad: refined
                .as_ref()
                .and_then(|refined| refined.least_bad_movement),
            unmodelled: refined
                .as_ref()
                .map(|refined| refined.unmodelled_movement.as_slice())
                .unwrap_or(&[]),
            attack: wants_attack.as_ref().map(|(_, id)| id.as_str()),
            recovery: endorsed_recovery,
            recovery_move: endorsed_recovery
                .and_then(|verdict| verdict.route)
                .and_then(|index| route_moves.get(index))
                .map(|candidate| candidate.move_id.as_str()),
            // the PROPOSALS, in probe order — without them a reader cannot
            // tell "the search rejected the grapple" from "the grapple was never
            // proposed", and those want opposite fixes. A borrow, so an untraced
            // decision costs nothing: the ids are rendered behind the early
            // return inside `trace_decision`.
            proposed_routes: &route_moves,
        },
    );
}

fn reserves_attack_frame(verb: MovementVerb) -> bool {
    matches!(verb, MovementVerb::Jump | MovementVerb::ShortHop | MovementVerb::Dash
        | MovementVerb::Dodge | MovementVerb::Blink | MovementVerb::Shield)
}

/// Everything one decision produced, in the terms [`trace_decision`]
/// publishes.
///
/// a struct rather than six more parameters, and not for tidiness: the trace
/// is the only consumer, so a field added here is a field the fact carries and
/// a field the rendered line shows. Splitting them across an argument list is
/// how the stderr half and the fact half drifted the first time.
struct DecisionSummary<'a, 'k> {
    /// L1's answer for this tick — the thing every other field is conditional on.
    situation: Situation,
    /// Movement verbs L3 struck off.
    vetoed: &'a [MovementVerb],
    /// The movement verb that survived.
    chosen: Option<MovementVerb>,
    /// The LEAST-BAD line, when every offered verb was vetoed and the choice
    /// fell to it.
    ///
    /// ⛔⛔ IT NEVER LEFT `refine_by_rollout` BEFORE, and that is the fact a
    /// reader most needs when `chose` is also in `vetoed`: "every option was
    /// fatal and this one dies latest" and "the veto was ignored" render
    /// identically without it. `None` here with a non-empty `vetoed` means a
    /// verb survived the veto on its own.
    least_bad: Option<MovementVerb>,
    /// Verbs the shadow model does not simulate, so the rollout judged neither
    /// safe nor fatal.
    ///
    /// ⚠ THE CALLER READS SILENCE AS SAFETY. `movement_intent` returns `None`
    /// for these and the option is dropped from the rolled set entirely, so an
    /// unmodelled verb is absent from `vetoed` and therefore outranks every
    /// modelled verb the moment the modelled ones are struck off. Publishing it
    /// is what makes that visible in a trace instead of inferable from source.
    unmodelled: &'a [MovementVerb],
    /// The authored move this decision will press, by id. `None` = no swing.
    attack: Option<&'a str>,
    /// The recovery search's verdict, when the situation made one run.
    recovery: Option<super::recovery::RouteVerdict>,
    /// The move the search got home on. `None` with a positive verdict means
    /// *"getting back without throwing anything"* — a different fact from a
    /// search that found nothing, which is why both are published.
    recovery_move: Option<&'a str>,
    /// Every route the repertoire PROPOSED, in the order the lens probes
    /// them ([`ambition_characters::brain::fighter::options::lifting_candidates`]). this is what separates
    /// *"the search rejected the grapple"* from *"the grapple was never
    /// proposed"*, and those two want opposite fixes. Held as candidates rather
    /// than strings so a run that is not tracing allocates nothing.
    proposed_routes: &'a [&'k AttackCandidate],
}

// Moving it to the module that owns the tilt/smash distinction removes that edge without either
// brain naming the other.

/// Which movement verb this decision takes, given what the rollout judged.
///
/// ⛔⛔ AN UNMODELLED VERB IS NOT A SAFE ONE, AND THIS USED TO READ IT AS ONE.
/// `movement_intent` returns `None` for the verbs the shadow cannot simulate —
/// Dodge, Blink, Shield-as-motion — and says outright that *"a rollout that
/// reported every unknown as safe or as fatal would be lying in one direction or
/// the other"*. It reports neither: the option is dropped from the rolled set,
/// so it never appears in `vetoed`. A `find` over "not vetoed" therefore
/// promoted it above every verb the rollout DID judge — and, worse, stopped
/// `least_bad_movement` from ever firing, because that fallback was gated on
/// every OFFERED verb being vetoed and an unjudged one never is.
///
/// ⭐ MEASURED, seed 0 of `ladder_rig --sweep-below`, on the two ticks before
/// level 6 dies at 0% damage:
///
/// ```text
/// offered=[Approach, Dodge, Jump] vetoed=[Approach, Jump]
///   unmodelled=[Dodge] chose=Some(Dodge) least_bad=Some(Approach)
/// ```
///
/// The rollout had an answer for *"everything I can judge is fatal"* and it was
/// discarded for a verb nobody rolled. Two ticks later the body is off the stage.
///
/// ⭐ THREE TIERS, in the order the rollout's own contract implies:
///
/// ```text
/// 1. judged and not vetoed   the rollout modelled this line and it lives
/// 2. least-bad               every judged line is fatal; this one dies latest
/// 3. unmodelled              nobody knows — better than a known death, worse
///                            than a measured survival
/// ```
///
/// ⚠ TIER 3 IS ALSO THE NO-ROLLOUT PATH. With rollouts off nothing is judged and
/// nothing is vetoed, so L2's order comes straight through tier 3 unchanged.
/// How far under the top movement score an option still gets picked by the
/// mix draw, at zero execution noise. Rung 9's `0.05` noise widens it to
/// `0.055`; rung 1's `0.40` to `0.09`. The options that enter the mix are
/// the ones the situation priced as near-equals, 0.05 apart: the spot dodge
/// beside the shield, the short hop beside the walk-in at spacing.
///
/// ⛔ UNDER 0.1 AT EVERY RUNG. The authored movement scores step by 0.1
/// between options that are NOT a mix — Approach 0.5 over Retreat 0.4 in
/// neutral, Approach 0.8 over the roll at 0.7 in advantage. A first cut of
/// `0.08 + 0.3 × noise` was 0.14 at rung 5 and drew Retreat or the roll half
/// the time: measured 2026-10-29 (pointed vs pugnacious, 60 s), moves
/// started 23/26 → 7/8 and damage 51/24 → 9/0, with Neutral-Retreat
/// decisions 5 → 23-28 and Advantage-Dodge 2 → 12-15 in the 30 s trace.
const MIX_MARGIN_BASE: f32 = 0.05;
const MIX_MARGIN_PER_NOISE: f32 = 0.1;

/// The runner-up's share of the draw, from how far under the best it sits:
/// half the draws at a dead heat, none at the margin, a line between. A
/// uniform draw over everything inside the margin was measured to take the
/// 0.05-under short hop on every other decision at spacing (35 hops in 30 s,
/// the body airborne for most of its neutral); at `0.05` under a `0.07`
/// margin this gives it one decision in seven.
fn runner_up_share(gap: f32, margin: f32) -> f32 {
    if margin <= 0.0 || gap < 0.0 || gap > margin {
        return 0.0;
    }
    0.5 * (1.0 - gap / margin)
}

/// The best, or the runner-up when the draw falls inside its share.
fn mixed_pick<T: Copy>(
    best: T,
    best_score: f32,
    runner_up: Option<(T, f32)>,
    mix: f32,
    margin: f32,
) -> T {
    match runner_up {
        Some((second, score))
            if mix.clamp(0.0, 1.0) < runner_up_share(best_score - score, margin) =>
        {
            second
        }
        _ => best,
    }
}

/// THE MIX, and the one place it is drawn. `mix` is a unit sample from the
/// seat's own stream, taken unconditionally every decision so the stream's
/// consumption never depends on what it drew. Among the eligible options whose
/// score is within `margin` of the best, the draw picks one; a margin of zero
/// is the old argmax.
/// The argmax, which the cadence and APM tests pin; the decision draws through
/// [`pick_movement_mixed`].
#[cfg(test)]
fn pick_movement(
    movement: &[ambition_characters::brain::fighter::options::MoveOption],
    vetoed: &[MovementVerb],
    unmodelled: &[MovementVerb],
    least_bad: Option<MovementVerb>,
) -> Option<MovementVerb> {
    pick_movement_mixed(movement, vetoed, unmodelled, least_bad, 0.0, 0.0)
}

fn pick_movement_mixed(
    movement: &[ambition_characters::brain::fighter::options::MoveOption],
    vetoed: &[MovementVerb],
    unmodelled: &[MovementVerb],
    least_bad: Option<MovementVerb>,
    mix: f32,
    margin: f32,
) -> Option<MovementVerb> {
    let eligible: Vec<_> = movement
        .iter()
        .filter(|option| !vetoed.contains(&option.verb) && !unmodelled.contains(&option.verb))
        .collect();
    eligible
        .first()
        .map(|best| {
            let runner_up = eligible.get(1).map(|option| (option.verb, option.score));
            mixed_pick(best.verb, best.score, runner_up, mix, margin)
        })
        .or(least_bad)
        .or_else(|| {
            movement
                .iter()
                .find(|option| !vetoed.contains(&option.verb))
                .map(|option| option.verb)
        })
}

/// Aim the stick when a decision queues a move and when the press comes out.
///
/// the axis is in the body's gravity-local frame, the same frame
/// [`ActorControlFrame::locomotion`] is in and the same one a human's stick
/// arrives in — `attack_dir_from_axis` multiplies `axis.x` by the body's
/// `facing` to recover *forward*, so the CALLER owes it a facing-independent
/// vector. Up is NEGATIVE y, the screen convention `InputState` carries.
///
/// * the mirror. This wrote `Forward` as `+x` — a FACING-relative vector into
///   a gravity-local field — so the resolver multiplied by facing a second time
///   and every forward/back attack chosen while the body faced LEFT came out
///   reversed. George Booul's side special was selected 19–24 times per match
///   and performed zero times: `special_forward` mirrored to `Back`, no
///   `special_back` verb exists, and the chain fell back to `special` — which is
///   why the move ledger recorded two `bivalence` presses the decision log never
///   selected. That disagreement is the falsifier; nothing else produces it.
/// * the accidental smash. See
///   [`ambition_characters::actor::attack_gesture::TILT_DEFLECTION`].
///
/// a `Neutral` direction is a CENTRED stick, and centring it re-arms the
/// flick detector — which is correct: the next directional press is then a fresh
/// gesture rather than the tail of this one.
fn aim_the_stick(
    binding: ambition_characters::brain::attack_kit::AttackBinding,
    facing: f32,
    frame: &mut ActorControlFrame,
) {
    use ambition_characters::actor::attack_gesture::AttackDir;
    use ambition_characters::brain::attack_kit::AttackVerb;

    // A body whose facing has not been established yet still has to aim
    // somewhere; `+1` keeps `Forward` meaning `+x` rather than collapsing the
    // whole gesture to a centred stick.
    let facing = if facing < 0.0 { -1.0 } else { 1.0 };
    // A SMASH is the full shove that the body reads as a flick; everything else
    // is the partial deflection a tilt/aerial is made of.
    let push = match binding.verb {
        AttackVerb::Smash => 1.0,
        // A grab takes no stick at all: its only direction is Neutral, so this
        // multiplies a zero. Stated rather than folded into the arm below,
        // because "a grab is aimed like a tilt" would be a false sentence.
        AttackVerb::Grab => 0.0,
        // a SPECIAL has no tilt/smash distinction — `move_for_directional_verb`
        // only needs the direction to clear the deadzone — but it takes the same
        // partial deflection so that a special press can never leave a flick
        // armed behind it and turn the FOLLOWING tilt into a smash.
        AttackVerb::Basic | AttackVerb::Special => {
            ambition_characters::actor::attack_gesture::TILT_DEFLECTION
        }
    };
    frame.attack_axis = match binding.direction {
        AttackDir::Neutral => ae::LocalAxes::ZERO,
        AttackDir::Forward => ae::LocalAxes::new(push * facing, 0.0),
        AttackDir::Back => ae::LocalAxes::new(-push * facing, 0.0),
        AttackDir::Up => ae::LocalAxes::new(0.0, -push),
        AttackDir::Down => ae::LocalAxes::new(0.0, push),
    };
}

/// A row the kit resolved through the run stance
/// ([`AttackCandidate::run_stance`](ambition_characters::brain::attack_kit::AttackCandidate::run_stance))
/// is that move only while the body keeps steering along its run: the
/// kernel reads a press as an attack out of the run, and keeps the run a grab
/// press reads, only for a stick that still pushes the way the body travels
/// (`steers_in_run`). So the press holds the run steer, as a player keeps
/// forward held into a dash attack, whatever the movement verb chose.
fn keep_the_run(
    snapshot: &ambition_characters::brain::BrainSnapshot,
    binding: ambition_characters::brain::attack_kit::AttackBinding,
    move_id: &str,
    view: ambition_characters::perception::Perceived<'_>,
    frame: &mut ActorControlFrame,
) {
    if !snapshot
        .attack_kit
        .iter()
        .any(|candidate| candidate.binding == binding && candidate.move_id == move_id && candidate.run_stance)
    {
        return;
    }
    let travel = view.self_view.vel.dot(view.self_view.acceleration_frame().side);
    let along = crate::util::SignumOr::signum_or(travel, 0.0);
    if along != 0.0 {
        frame.locomotion = ae::LocalAxes::new(along, 0.0);
        frame.facing = along;
    }
}

/// Seconds that a hand is off a note at an execution noise of 1.
const RIFF_ERROR_S: f32 = 0.7;

/// Press on the notes of the riff that this body plays ([`MoveSpec::beats`]),
/// as far off each one as its execution noise. Other presses wait: they would
/// spoil the next note.
///
/// [`MoveSpec::beats`]: ambition_entity_catalog::MoveSpec::beats
fn play_the_riff(cfg: &FighterCfg, state: &mut FighterState, snapshot: &BrainSnapshot, frame: &mut ActorControlFrame) {
    let Some(playing) = snapshot.own_move.as_ref() else { return };
    let (Some((note, left)), Some(beats)) = (playing.next_note, playing.spec.beats.as_ref()) else { return };
    frame.set_melee_pressed(false);
    frame.set_special_pressed(false);
    // One draw for each note, the same on every tick that waits for it.
    let mut seed = u64::from(playing.instance) << 8 | note as u64;
    let off = next_signed_unit(&mut seed) * cfg.profile.execution_noise * RIFF_ERROR_S;
    // An earlier press than this is not the riff's.
    let off = off.max(-(beats.window_s + beats.guard_s) * 0.95);
    if left + off <= 0.0 && state.apm.may_press(cfg.profile.apm_cap, cfg.tick_hz) {
        state.apm.presses = state.apm.presses.saturating_add(1);
        frame.set_special_pressed(true);
    }
}

/// Write the button edge for the chosen binding. [`aim_the_stick`] writes its
/// direction on the same frame.
///
/// The verb picks the button and the held stick picks the variant, which is
/// exactly what `resolve_attack_gesture` reads and `move_for_directional_verb`
/// resolves — so a fighter reaches its up-tilt the same way a player does, and a
/// move with no binding was never in the kit to be chosen.
fn press_the_chosen_attack(
    binding: ambition_characters::brain::attack_kit::AttackBinding,
    frame: &mut ActorControlFrame,
) {
    use ambition_characters::brain::attack_kit::AttackVerb;

    match binding.verb {
        AttackVerb::Basic => {
            frame.set_melee_pressed(true);
            // ⛔ `Auto`, not `Tilt`: a CPU's basic attack asks the interpreter to
            // read its own stick as a person's would. Forcing `Tilt` here would
            // delete the fighter brain's ability to smash by flicking.
            frame.melee_strength_hint = ambition_platformer2d_core::AttackStrengthHint::Auto;
        }
        AttackVerb::Smash => {
            frame.set_melee_pressed(true);
            frame.melee_strength_hint = ambition_platformer2d_core::AttackStrengthHint::Smash;
        }
        AttackVerb::Special => {
            frame.set_special_pressed(true);
        }
        AttackVerb::Grab => {
            // The same edge a person's Grab button writes. Everything
            // downstream — the authored grab move, eligibility, arbitration,
            // the relationship — reads one answer.
            frame.set_grab_pressed(true);
        }
    }
}

/// Which button a chosen verb holds down while it charges.
fn charge_gesture_of(
    verb: ambition_characters::brain::attack_kit::AttackVerb,
) -> ambition_entity_catalog::ChargeGesture {
    match verb {
        // A held Special is a charge shot. Every other verb holds Attack — a
        // smash charges on it and a basic continues a string on it — or holds
        // nothing at all, in which case the counter is zero and neither field
        // goes down.
        ambition_characters::brain::attack_kit::AttackVerb::Special => {
            ambition_entity_catalog::ChargeGesture::Special
        }
        _ => ambition_entity_catalog::ChargeGesture::Smash,
    }
}

/// ⛔ A CHARGE IS LET GO WHILE THE FOE IS STILL IN IT. The hold is planned at
/// the press (`charge::hold_ticks_within`), but the move was admitted on its
/// UNCHARGED timing and the foe keeps moving through the hold. So each tick of
/// a hold asks the admission's question again
/// ([`strike_meets_foe`](ambition_characters::brain::fighter::options::strike_meets_foe))
/// for a strike released now, and releases when the foe meets it now but
/// would not one decision later: the last moment the charge still lands. A
/// foe that stays inside keeps the charge growing; one that never enters
/// changes nothing.
///
/// Measured 2026-10-30 (pugnacious mirror, rung 5, `--runs 3`): the charged
/// neutral special was thrown 55 times and whiffed 47, held a median 14 ticks
/// at its hold point in the traced match while its foe walked through it.
fn release_a_charge_the_foe_is_leaving(
    cfg: &FighterCfg,
    state: &mut FighterState,
    snapshot: &BrainSnapshot,
) {
    if state.charge_hold_ticks == 0 {
        return;
    }
    let Some(own) = state.own_attack.as_ref() else {
        return;
    };
    let Some(candidate) = snapshot.attack_kit.iter().find(|c| {
        c.binding == own.binding && c.move_id == own.move_id.as_ref()
    }) else {
        return;
    };
    let frames = &candidate.frames;
    let Some(hold_at) = frames.charge_hold_at_s else {
        return;
    };
    let Some(view) = state.perception.perceive() else {
        return;
    };
    let strikes_in = (frames.threat_live_at_s.unwrap_or(frames.startup_s) - hold_at).max(0.0);
    let next_decision = cfg.interval() as f32 / cfg.tick_hz.max(1.0);
    use ambition_characters::brain::fighter::options::{strike_meets_foe, StrikeWindup};
    let windup = if own.instance.is_some() { StrikeWindup::Committed } else { StrikeWindup::Pending(own.binding.verb) };
    let meets_now = strike_meets_foe(&view, frames, strikes_in, windup) == Some(true);
    let meets_later = strike_meets_foe(&view, frames, strikes_in + next_decision, windup) == Some(true);
    if meets_now && !meets_later {
        state.charge_hold_ticks = 0;
    }
}

/// Write BOTH sustains from the charge in flight. See the call site's note.
fn hold_the_committed_button(state: &FighterState, frame: &mut ActorControlFrame) {
    let holding = state.charge_hold_ticks > 0;
    let gesture = state.charge_hold_gesture;
    frame.set_melee_held(holding && gesture == ambition_entity_catalog::ChargeGesture::Smash);
    frame.set_special_held(holding && gesture == ambition_entity_catalog::ChargeGesture::Special);
}

/// The ride's own line under `AMBITION_FIGHTER_TRACE`: while a sustained
/// recovery owns the body, [`decide`] does not run, so the decision line is
/// silent for the whole ride. Printed on the decision cadence and on every
/// phase change.
fn trace_ride(
    state: &FighterState,
    snapshot: &BrainSnapshot,
    control: controlled_recovery::RecoveryControl,
    before: Option<ambition_characters::brain::fighter::data::SustainedRecovery>,
    frame: &ActorControlFrame,
) {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var("AMBITION_FIGHTER_TRACE").is_ok_and(|value| value != "0")
    });
    let phase = |ride: Option<ambition_characters::brain::fighter::data::SustainedRecovery>| {
        ride.map(|ride| ride.wire().0)
    };
    if !*ENABLED || (state.apm.elapsed_ticks % 5 != 0 && phase(before) == phase(state.sustained_recovery)) {
        return;
    }
    let Some(view) = state.perception.perceive() else {
        return;
    };
    let me = &view.self_view;
    let control = match control {
        controlled_recovery::RecoveryControl::Absent => "absent",
        controlled_recovery::RecoveryControl::Reserved => "reserved",
        controlled_recovery::RecoveryControl::AimTeleport { .. } => "aim-teleport",
        controlled_recovery::RecoveryControl::Drive { .. } => "drive",
        controlled_recovery::RecoveryControl::Flight(flight) if flight.steering_enabled => "flight",
        controlled_recovery::RecoveryControl::Flight(_) => "flight-masked",
    };
    eprintln!(
        "[fighter{}] ride={:?} control={control} x={:.0} y={:.0} vx={:.0} vy={:.0} emit_x={:.1} emit_y={:.1} jump={}",
        snapshot.subject.as_deref().map(|id| format!(" {id}")).unwrap_or_default(),
        state.sustained_recovery,
        me.pos.x,
        me.pos.y,
        me.vel.x,
        me.vel.y,
        frame.locomotion.x,
        frame.locomotion.y,
        frame.jump_pressed(),
    );
}

/// Publish the decision as a structured causal fact — and render one line of
/// it when `AMBITION_FIGHTER_TRACE=1`.
///
/// It is a FACT now, for three reasons the text line could not meet:
///
/// * it is queryable. `explanation.first("fighter_decision").get("chose")`
///   is a field lookup; the same thing over stderr is a regex over prose that
///   breaks when somebody improves the wording.
/// * it correlates. A fact carries a tick, a subject and a generation, so
///   the verb this brain chose can be joined to the movement it produced and
///   the damage that followed. Two unrelated `eprintln!`s cannot be joined at
///   all.
/// * it labels a repeat. The old docstring conceded it was *"not
///   rollback-safe and does not pretend to be"* — under a rollback host a
///   resimulated frame decided again and printed again, and two identical lines
///   are indistinguishable from one decision made twice. `Execution` says which.
///
/// one authority. The stderr line is RENDERED from the fact, so the two cannot drift.
///
/// the tick is stamped by the scope owner, not by this function. A brain
/// five hops below the ECS does not know the world's clock, and a decision
/// counter guessed here would be a second clock that no other domain could join
/// against. `CausalLog::set_tick` is the one place with the answer.
fn trace_decision(
    view: ambition_characters::perception::Perceived<'_>,
    options: &ambition_characters::brain::fighter::options::OptionSet,
    frame: &ActorControlFrame,
    // Which body this is, from the snapshot's world-in port. `None` publishes an
    // unattributed fact — honest for a fixture, and useless on a stage with two
    // fighters, which is why the integration layer fills it.
    subject: Option<&str>,
    summary: DecisionSummary<'_, '_>,
) {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var("AMBITION_FIGHTER_TRACE").is_ok_and(|value| value != "0")
    });

    #[cfg(feature = "causal")]
    let publishing = ambition_causal::recording();
    #[cfg(not(feature = "causal"))]
    let publishing = false;

    if !*ENABLED && !publishing {
        return;
    }

    let me = view.self_view;
    let offered: Vec<_> = options.movement.iter().map(|option| option.verb).collect();
    let DecisionSummary {
        situation,
        vetoed,
        chosen,
        least_bad,
        unmodelled,
        attack,
        recovery,
        recovery_move,
        proposed_routes,
    } = summary;
    // Built here rather than at the call site: the early return above means an
    // untraced decision never allocates it.
    let proposed: Vec<&str> = proposed_routes
        .iter()
        .map(|candidate| candidate.move_id.as_str())
        .collect();
    // What the recovery search DID, as three separate answers. A caller that
    // collapses them loses the interesting one: "already getting home, saved the
    // move" and "searched and found nothing" are both `recovery_move = none`, and
    // only the first is a fighter playing well.
    let recovery_searched = recovery.is_some();
    let recovery_regained = recovery.is_some_and(|verdict| verdict.regained());
    // a negative is a claim about the SEARCHER, so the search that produced
    // it is published beside it — reading `NoSupportFoundBy` as "cannot recover"
    // is the misreading `RecoveryLens`' own header spends four paragraphs on.
    let recovery_bounded_by = recovery
        .and_then(|verdict| verdict.outlook.bounded_by())
        .map(|probe| probe.policy.name);
    // the subject leads the line for the same reason the fact carries one: two
    // fighters on a stage produced two interleaved streams with nothing to tell
    // them apart, and this trace exists because reasoning about that failed.
    // ⭐⭐ WHICH BOX THE BODY THINKS IT IS STANDING ON, not merely whether it
    // found one. `floor_ahead` is mirror-symmetric GIVEN a support box — it is
    // `max.x - pos.x` one way and `pos.x - min.x` the other — so a `floor_edge`
    // that differs between two mirror-identical bodies can only mean they chose
    // DIFFERENT boxes, and `supported=true` on both says nothing about which.
    // ⚠ Found by needing it: a zero-noise mirror bout had one seat reading
    // `floor_edge=Some(35)` and its twin `Some(-3)` at mirrored positions, and
    // no field in this line could say why.
    let support = view
        .supporting_floor()
        .map(|floor| format!("[{:.0}..{:.0}]", floor.min.x, floor.max.x));
    let line = format!(
        "[fighter{}] situation={situation:?} x={:.0} y={:.0} vx={:.0} facing={:+.0} ground={} running={} phase={:?} stage={} [{:.0}..{:.0}]x[{:.0}..{:.0}] floor_edge={:?} terrain={} supported={} support_x={} offered={:?} vetoed={:?} unmodelled={:?} chose={:?} least_bad={:?} attack={} routes={:?} recovery={} bounded_by={} emit_x={:.1}",
        match subject {
            Some(id) => format!(" {id}"),
            None => String::new(),
        },
        me.pos.x,
        me.pos.y,
        me.vel.x,
        // ⭐⭐ THE FIELD THAT DECIDES FORWARD FROM BACK, and it was the one the
        // line did not carry. `attack_dir_from_axis` folds the stick into the
        // body's frame as `forward = axis.x * facing`, so two bodies with
        // mirrored positions and mirrored sticks throw the SAME relative aerial
        // only while their facings are mirrored too. A zero-noise mirror bout
        // has one seat throwing `air_forward` and its twin `air_back` from
        // states this line reported as identical — because the one quantity
        // that could explain it was absent.
        me.facing,
        me.on_ground,
        me.running,
        me.phase,
        view.stage.is_known(),
        view.stage.bounds.min.x,
        view.stage.bounds.max.x,
        view.stage.bounds.min.y,
        view.stage.bounds.max.y,
        view.floor_edge_distance().map(|d| d.round()),
        // ⭐ WHAT THE BODY CAN SEE UNDER ITSELF. `on_ground` is KERNEL truth and
        // `terrain` is viewport-limited PERCEPTION, so the two can contradict —
        // measured on the l1 recovery fixture, 6 of 6 grounded decisions had
        // `ground=true` with `floor_edge=None`. Without these two numbers a
        // reader cannot tell "no terrain reached me at all" from "terrain
        // reached me and none of it is under my feet", and those want opposite
        // fixes.
        view.terrain.len(),
        support.is_some(),
        support.as_deref().unwrap_or("none"),
        offered,
        vetoed,
        unmodelled,
        chosen,
        least_bad,
        attack.unwrap_or("none"),
        proposed,
        match (recovery_searched, recovery_regained, recovery_move) {
            (false, _, _) => "not-searched",
            (true, true, Some(id)) => id,
            (true, true, None) => "home-already",
            (true, false, _) => "no-route-found",
        },
        recovery_bounded_by.unwrap_or("-"),
        frame.locomotion.x,
    );

    #[cfg(feature = "causal")]
    if publishing {
        use ambition_causal::{domains, CausalFact, FactDetail, SubjectKey};
        // The summary is the same line a human reads; every value a TOOL would
        // want is a field beside it, so nothing has to be parsed back out.
        //
        // The SUBJECT comes from the snapshot, because the brain cannot know
        // which body it is and must not: an unattributed decision fact cannot
        // answer "why did THIS fighter do that" the moment a second fighter is
        // on the stage, which for a fighting game is every interesting tick.
        let mut fact = CausalFact::new(
            domains::BRAIN,
            0,
            FactDetail::new(
                "fighter_decision",
                match chosen {
                    Some(verb) => format!("chose {verb:?}"),
                    None => "chose nothing — every verb was vetoed".to_string(),
                },
            ),
        )
        .field("chose", format!("{chosen:?}"))
        .field("offered", format!("{offered:?}"))
        .field("vetoed", format!("{vetoed:?}"))
        .field("vetoed_count", vetoed.len() as i64)
        // ⭐ WHY `chose` IS ALSO IN `vetoed`, when it is: either the least-bad
        // fallback fired, or an UNMODELLED verb was promoted by the caller's
        // reading of silence as safety. Two different fixes, and without these
        // two fields the fact renders them identically.
        .field("least_bad", format!("{least_bad:?}"))
        .field("unmodelled", format!("{unmodelled:?}"))
        .field("unmodelled_count", unmodelled.len() as i64)
        // L1's answer, so every other field is readable as conditional on
        // it. `first("fighter_decision")` could say which verb a brain took
        // and never which QUESTION it was answering, so the histogram this
        // instrument exists for — `Situation::Recovery → the action selected` —
        // could not be grouped at all.
        .field("situation", format!("{situation:?}"))
        .field("running", me.running)
        // The authored move this decision presses, by id. `"none"` is a real
        // answer (no swing), distinct from a move named "none" existing.
        .field("attack", attack.unwrap_or("none").to_string())
        .field("recovery_searched", recovery_searched)
        .field("recovery_regained", recovery_regained)
        .field("recovery_move", recovery_move.unwrap_or("none").to_string())
        .field(
            "recovery_bounded_by",
            recovery_bounded_by.unwrap_or("-").to_string(),
        )
        // the PROPOSAL list, so a `recovery_move` of "none" is readable: an
        // empty list means the repertoire offered nothing, a non-empty one means
        // the kernel declined everything it was offered.
        .field("recovery_routes", format!("{proposed:?}"))
        .field("pos_x", me.pos.x)
        .field("pos_y", me.pos.y)
        .field("vel_x", me.vel.x)
        .field("vel_y", me.vel.y)
        .field("facing", me.facing)
        .field("on_ground", me.on_ground)
        .field("phase", format!("{:?}", me.phase))
        .field("stage_known", view.stage.is_known())
        .field(
            "floor_edge_distance",
            view.floor_edge_distance().unwrap_or(f32::INFINITY),
        )
        // Rendered from the same value as the line above, so the two cannot
        // drift — this file's standing rule for the pair.
        .field("support_x", support.clone().unwrap_or_else(|| "none".to_string()))
        .field("emit_locomotion_x", frame.locomotion.x);
        if let Some(subject) = subject {
            fact = fact.about(SubjectKey::Sim(subject.to_string()));
        }
        ambition_causal::record(fact);
    }

    if *ENABLED {
        eprintln!("{line}");
    }
}

/// What the foe looks like from across the stage, or `None` when there is no foe.
fn foe_sample(view: ambition_characters::perception::Perceived<'_>) -> Option<FoeSample> {
    let foe = view.fighter_target()?;
    let toward = foe.pos - view.self_view.pos;
    Some(FoeSample {
        attacking: matches!(
            foe.phase,
            ambition_characters::perception::BodyPhase::AttackStartup
                | ambition_characters::perception::BodyPhase::AttackActive
        ),
        on_ground: foe.on_ground,
        shielding: foe.shield_raised,
        // Positive when the foe's velocity points at me.
        closing: closing_speed(view.self_view.acceleration_frame(), toward, foe.vel),
    })
}

/// How fast a foe that is `toward` me closes on me with `vel`, along my own
/// side axis: the axis I walk on, whichever way gravity points.
fn closing_speed(frame: ae::AccelerationFrame, toward: Vec2, vel: Vec2) -> f32 {
    -(frame.to_local(vel).x * frame.to_local(toward).x.signum())
}

/// The foe's observable choice between two samples, in §13.5's order.
fn infer_choice(previous: FoeSample, current: FoeSample) -> Choice {
    if current.attacking && !previous.attacking {
        Choice::Attack
    } else if !current.on_ground && previous.on_ground {
        Choice::Jump
    } else if current.shielding {
        Choice::Shield
    } else if current.closing > 0.0 {
        Choice::Approach
    } else if current.closing < 0.0 {
        Choice::Retreat
    } else {
        Choice::Wait
    }
}

/// Translate a movement verb into control-frame fields.
///
/// the sign comes from the perceived foe, not from the actor's facing.
/// Facing is what the body currently shows and lags a decision; the direction
/// that makes `Approach` mean approach is the one toward the thing being
/// approached.
fn apply_movement(
    verb: MovementVerb,
    view: ambition_characters::perception::Perceived<'_>,
    frame: &mut ActorControlFrame,
) {
    // nothing caught it because the conversion is a REINTERPRETATION:
    // `LocalAxes::from_vec(self.locomotion)` copies the components and renames
    // the type, so the type asserts a transform nobody performed.
    //
    // and nothing SAW it because the two conventions agree in the only
    // configuration that gets played: under screen-down gravity `side` is world
    // `+x` and `to_local` is the identity, so this change is byte-identical
    // there. It diverges exactly where this brain already reasons correctly —
    // `fighter_from_self(view, gravity_down)` builds the shadow model in the
    // gravity frame, and `is_punishable(foe, me.gravity_down)` reads it. The
    // rollout was frame-aware and the emit was not.
    let frame_axes = view.self_view.acceleration_frame();
    // `f32::signum(0.0)` is `1.0`, not `0.0` — so a delta that lies exactly along the
    // body's gravity axis (nothing to the side at all) would come back as FULL THROTTLE
    // sideways. The deadzone is the crate's one (`util::SignumOr`), which the
    // shadow model asks too.
    let side_toward = |world_delta: Vec2| {
        crate::util::SignumOr::signum_or(frame_axes.to_local(world_delta).x, 0.0)
    };
    let toward = view
        .fighter_target()
        .map(|foe| side_toward(foe.pos - view.self_view.pos))
        .unwrap_or(0.0);
    frame.set_shield_held(false);
    // Behaviour is identical because nothing in this brain has ever written `.y` and `held` starts
    // at `neutral()`, so it was 0.0 for the frame's whole life; the point is that the rule and the
    // code now say the same thing. Facing is deliberately not cleared: which way a body looks
    // between decisions is the held intent doing its job.
    //
    // A held jump is a real input (it is what buys height), which is exactly why it has to be
    // re-stated by whichever verb is chosen rather than inherited by whichever verb is not.
    frame.set_jump_held(false);
    match verb {
        MovementVerb::Approach => {
            frame.locomotion = ae::LocalAxes::new(toward, 0.0);
            frame.facing = toward;
        }
        MovementVerb::Retreat => {
            frame.locomotion = ae::LocalAxes::new(-toward, 0.0);
            frame.facing = toward;
        }
        MovementVerb::Jump => {
            frame.set_jump_pressed(true);
            frame.set_jump_held(true);
            // A jump onto the foe's support drifts toward it.
            if ambition_characters::brain::fighter::options::foe_on_higher_support(&view) {
                frame.locomotion = ae::LocalAxes::new(toward, 0.0);
                frame.facing = toward;
            }
        }
        MovementVerb::ShortHop => {
            // Pressed and NOT held: the kernel's squat-decided jump law reads
            // the button at takeoff and cuts the rise. The drift is toward the
            // foe, which is where the aerial the next decision picks will be.
            frame.set_jump_pressed(true);
            frame.set_jump_held(false);
            frame.locomotion = ae::LocalAxes::new(toward, 0.0);
            frame.facing = toward;
        }
        MovementVerb::Dash => {
            frame.set_burst_pressed(true);
            frame.locomotion = ae::LocalAxes::new(toward, 0.0);
            frame.facing = toward;
        }
        MovementVerb::Dodge => {
            // THE SAME BUTTON AS `Dash`, AND THE BODY TURNS IT INTO A ROLL
            // (or an air dodge off the ground). The brain does not get to pick
            // which — `apply_dodge` claims the buffer first on any body that
            // owns the ability — so all this verb decides is the DIRECTION, and
            // the stick is what carries it: `apply_dodge` rolls along
            // `local_stick.x`, falling back to facing when the stick is neutral.
            //
            // away from a swing, into everything else, which is the whole
            // of what separates the genre's two uses of the roll. A roll is
            // i-frames plus travel: spent AWAY from an attack it is the evade,
            // spent TOWARD a standing opponent it is the approach that cannot be
            // poked out of. The read is perceivable — is anybody swinging at me
            // — so a human watching the same stage could make it too, which is
            // the no-cheat contract this brain is held to.
            let roll = dodge_direction(&view, toward);
            frame.set_burst_pressed(true);
            frame.locomotion = ae::LocalAxes::new(roll, 0.0);
            // facing tracks the FOE, not the roll. A body that rolls away
            // while turning its back would come out of the roll facing the
            // blastzone, and its next swing would point at nothing.
            frame.facing = toward;
        }
        MovementVerb::Shield => {
            frame.locomotion = ae::LocalAxes::ZERO;
            frame.set_shield_held(true);
        }
        MovementVerb::Blink => {
            frame.set_blink_pressed(true);
        }
        MovementVerb::Recover => {
            // Jump for height, and steer by the floor, not by the room. The
            // centre of the room is over the floor, so a body below the top
            // that steers to it goes under the floor, and the floor stops its
            // jumps. Below the top, go out from under the floor or hold the
            // side; beside its face, go in to the ledge; above the top, go in.
            // Holding the side beside the face left a body that had just
            // stepped off 48 px out, and its aimed recovery went straight up
            // past a ledge it could have taken.
            let (steer, home) = match view.recovery_ledge() {
                Some(ledge) => {
                    let home = crate::util::SignumOr::signum_or(ledge.toward, 0.0);
                    let steer = if ledge.under {
                        -home
                    } else if ledge.beside {
                        home
                    } else if ledge.below_top {
                        0.0
                    } else {
                        home
                    };
                    (steer, home)
                }
                None => {
                    // `side_toward` keeps only my side axis of the way there.
                    let centre = (view.stage.bounds.min + view.stage.bounds.max) * 0.5;
                    let home = side_toward(centre - view.self_view.pos);
                    (home, home)
                }
            };
            frame.locomotion = ae::LocalAxes::new(steer, 0.0);
            // Face the floor in all three cases: a recovery move goes the
            // way the body faces.
            frame.facing = home;
            frame.set_jump_pressed(true);
            frame.set_jump_held(true);
        }
    }
}

/// Which situation the brain last classified — read by the ladder rig and the
/// humanity checks, both of which need to know what the brain thought it was
/// doing rather than only what it emitted.
pub fn situation_of(state: &FighterState) -> Option<Situation> {
    state.perception.perceive().map(classify)
}

/// The kit an option generator needs, as the snapshot carries it.
pub type AttackKit = Vec<AttackCandidate>;

/// The utility weights a profile plays under, exposed so a fixture can assert
/// the rig uses the PROFILE's rather than a default.
pub fn weights_of(cfg: &FighterCfg) -> &UtilityWeights {
    &cfg.profile.utility_weights
}

// A CHILD of the decision module: its tests reach `FighterState`'s fields and
// the private clocks, which is the design rather than an accident.
#[cfg(test)]
#[path = "decision/tests.rs"]
mod tests;
