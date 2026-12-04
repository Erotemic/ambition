use super::*;
// The pattern types live in `ambition_characters::brain::boss_pattern`; the
// tick functions live in this crate, so `use super::*` does not reach them.
use ambition_characters::brain::boss_pattern::*;
// `ae` is this crate's local alias for the engine core, declared per file
// (see `attack_geometry/mod.rs`).
use ambition_platformer2d_core as ae;

fn scripted_two_step_phase1(strike_profile: BossAttackProfile) -> BossAttackPattern {
    let phase1 = BossPattern {
        steps: vec![
            BossPatternStep::Telegraph {
                profile: strike_profile.clone(),
                duration: 0.5,
                telegraph: None,
            },
            BossPatternStep::Strike {
                profile: strike_profile.clone(),
                duration: 0.4,
            },
            BossPatternStep::Rest { duration: 0.3 },
        ],
        ..Default::default()
    };
    BossAttackPattern::Scripted {
        phase1,
        phase2: BossPattern::default(),
        enrage: BossPattern::default(),
    }
}

fn ctx(phase: BossEncounterPhase, dt: f32) -> BossPatternContext {
    BossPatternContext {
        encounter_phase: phase,
        actor_pos: ae::Vec2::ZERO,
        target_pos: ae::Vec2::new(50.0, 0.0),
        // A point target: these cases reason about distances, not contact.
        target_body_size: ae::Vec2::ZERO,
        world_size: ae::Vec2::new(2_000.0, 2_000.0),
        front_wall_clearance: None,
        dt,
        // A healthy boss facing right. BD1's buckets and `OnHitTaken` read these;
        // the default `0/0` pool would make every "took damage" read as a heal.
        actor_facing: 1.0,
        actor_half_width: 0.0,
        hp_current: 100,
        hp_max: 100,
        live_attack: None,
    }
}

fn cfg_with(pattern: BossAttackPattern) -> BossPatternCfg {
    let mut c = BossPatternCfg::neutral_test();
    c.aggressiveness = 1.0;
    c.pattern = pattern;
    c
}

#[test]
fn boss_pattern_brain_emits_neutral_in_non_attacking_phase() {
    let mut cfg = cfg_with(scripted_two_step_phase1(BossAttackProfile::Strike(
        "floor_slam".to_string(),
    )));
    cfg.spawn = ae::Vec2::ZERO;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent {
        telegraph_profile: None,
        active_profile: Some(BossAttackProfile::Strike("stale".to_string())),
        ..Default::default()
    };
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();
    out.melee_pressed = true; // pre-poison
    out.special_pressed = true;

    tick_boss_pattern(
        &cfg,
        &mut state,
        &ctx(BossEncounterPhase::Dormant, 1.0 / 60.0),
        &mut out,
        &mut attack_intent,
    );

    assert!(!out.melee_pressed, "dormant phase must not emit melee");
    assert!(!out.special_pressed, "dormant phase must not emit special");
    assert!(attack_intent.active_profile.is_none());
    assert!(attack_intent.telegraph_profile.is_none());
}

#[test]
fn boss_pattern_resets_cursor_on_phase_change() {
    let mut cfg = cfg_with(scripted_two_step_phase1(BossAttackProfile::Strike(
        "floor_slam".to_string(),
    )));
    cfg.spawn = ae::Vec2::ZERO;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();

    // Tick a while in Phase1 to advance the cursor past step 0.
    for _ in 0..30 {
        tick_boss_pattern(
            &cfg,
            &mut state,
            &ctx(BossEncounterPhase::Phase1, 0.05),
            &mut out,
            &mut attack_intent,
        );
    }
    assert!(
        state.step_index > 0 || state.step_elapsed > 0.0,
        "cursor should have moved within phase1: index={} elapsed={}",
        state.step_index,
        state.step_elapsed,
    );

    // Phase transition → cursor resets.
    tick_boss_pattern(
        &cfg,
        &mut state,
        &ctx(BossEncounterPhase::Phase2, 0.05),
        &mut out,
        &mut attack_intent,
    );
    // After one tick of the new phase, the elapsed should be 0.05
    // and the index back at 0 (assuming step 0 is longer than dt).
    assert_eq!(state.step_index, 0);
    assert!(state.step_elapsed <= 0.05 + 1e-6);
}

/// A phase that begins while the previous phase's strike is committed still
/// shows its first telegraph and its rest for their authored lengths.
///
/// The strike runs to completion and the trigger starts no move while it plays,
/// so the pattern's clock must wait for it. Measured on GNU-ton before the fix:
/// Enrage's first `orbit` rested 0.017 s of its 0.6, and struck with no
/// telegraph when the old strike outlasted the telegraph.
#[test]
fn a_new_phase_waits_for_a_committed_strike_before_its_first_telegraph() {
    let old = BossAttackProfile::Strike("demonstrate".to_string());
    let new = BossAttackProfile::Strike("orbit".to_string());
    let phase2 = BossPattern {
        steps: vec![
            BossPatternStep::Telegraph {
                profile: new.clone(),
                duration: 0.8,
                telegraph: None,
            },
            BossPatternStep::Strike {
                profile: new.clone(),
                duration: 0.4,
            },
            BossPatternStep::Rest { duration: 0.6 },
        ],
        ..Default::default()
    };
    let BossAttackPattern::Scripted { phase1, enrage, .. } =
        scripted_two_step_phase1(old.clone())
    else {
        unreachable!()
    };
    let cfg = cfg_with(BossAttackPattern::Scripted {
        phase1,
        phase2,
        enrage,
    });
    let mut state = BossPatternState::default();
    let mut intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();
    let dt = 0.05;
    let mut tick = |phase, live: Option<LiveBossAttack>, state: &mut BossPatternState| {
        let mut context = ctx(phase, dt);
        context.live_attack = live;
        tick_boss_pattern(&cfg, state, &context, &mut out, &mut intent);
        intent.clone()
    };
    tick(BossEncounterPhase::Phase1, None, &mut state);

    // Phase 2 begins with the old strike committed for another second, longer
    // than the new telegraph.
    let committed = LiveBossAttack {
        profile: old,
        striking: true,
    };
    for _ in 0..20 {
        tick(BossEncounterPhase::Phase2, Some(committed.clone()), &mut state);
    }
    // Then the body is free: count what the pattern asks for, and for how long.
    let (mut telegraph, mut rest) = (0.0f32, 0.0f32);
    let mut struck = false;
    for _ in 0..60 {
        let asked = tick(BossEncounterPhase::Phase2, None, &mut state);
        if asked.telegraph_profile.as_ref() == Some(&new) && !struck {
            telegraph += dt;
        } else if asked.active_profile.as_ref() == Some(&new) {
            struck = true;
        } else if struck && asked.telegraph_profile.is_none() && asked.active_profile.is_none() {
            rest += dt;
        } else if struck {
            break;
        }
    }
    assert!(
        (telegraph - 0.8).abs() < dt + 1e-4,
        "the first telegraph showed for {telegraph} s of its authored 0.8"
    );
    assert!(
        (rest - 0.6).abs() < dt + 1e-4,
        "the rest after the first strike lasted {rest} s of its authored 0.6"
    );
}

#[test]
fn boss_pattern_telegraph_step_updates_telegraph_profile_state() {
    let mut cfg = cfg_with(scripted_two_step_phase1(BossAttackProfile::Strike(
        "floor_slam".to_string(),
    )));
    cfg.spawn = ae::Vec2::ZERO;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();

    // First tick — step 0 is Telegraph with 0.5s.
    tick_boss_pattern(
        &cfg,
        &mut state,
        &ctx(BossEncounterPhase::Phase1, 0.1),
        &mut out,
        &mut attack_intent,
    );

    assert_eq!(
        attack_intent.telegraph_profile,
        Some(BossAttackProfile::Strike("floor_slam".to_string()))
    );
    assert!(attack_intent.active_profile.is_none());
    assert!(!out.melee_pressed, "telegraph must not emit melee");
    assert!(!out.special_pressed, "telegraph must not emit special");
}

#[test]
fn boss_pattern_strike_step_emits_profile_intent_only() {
    let mut cfg = cfg_with(scripted_two_step_phase1(BossAttackProfile::Strike(
        "floor_slam".to_string(),
    )));
    cfg.spawn = ae::Vec2::ZERO;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();

    // Walk past the telegraph (0.5s) to land in the strike step.
    for _ in 0..6 {
        tick_boss_pattern(
            &cfg,
            &mut state,
            &ctx(BossEncounterPhase::Phase1, 0.1),
            &mut out,
            &mut attack_intent,
        );
    }

    assert_eq!(
        attack_intent.active_profile,
        Some(BossAttackProfile::Strike("floor_slam".to_string())),
        "should be in Strike step after walking past 0.5s telegraph",
    );
    assert!(
        !out.melee_pressed && !out.special_pressed,
        "boss attacks enter the moveset through BossAttackIntent, not generic button edges",
    );
}

#[test]
fn debris_rain_strike_emits_profile_intent_only() {
    let mut cfg = cfg_with(scripted_two_step_phase1(BossAttackProfile::Special(
        "apple_rain".into(),
    )));
    cfg.spawn = ae::Vec2::ZERO;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();

    // Walk past the telegraph.
    for _ in 0..6 {
        tick_boss_pattern(
            &cfg,
            &mut state,
            &ctx(BossEncounterPhase::Phase1, 0.1),
            &mut out,
            &mut attack_intent,
        );
    }

    assert_eq!(
        attack_intent.active_profile,
        Some(BossAttackProfile::Special("apple_rain".into())),
    );
    assert!(
        !out.melee_pressed && !out.special_pressed,
        "content-technique specials also enter through BossAttackIntent",
    );
}

/// Cycle mode is rest-then-request policy: the brain requests a telegraph edge
/// when rested, sustains the request while its own move winds up (a vanished
/// intent aborts the windup at the trigger), goes quiet once the move strikes
/// (committed), and rests for `cycle_attack_cooldown` after the move ends. The
/// move's own windows are the only windup/active timeline; the brain runs no
/// parallel clock.
#[test]
fn boss_pattern_cycle_requests_sustains_then_rests_off_the_observed_move() {
    let mut cfg = cfg_with(BossAttackPattern::Cycle);
    cfg.spawn = ae::Vec2::ZERO;
    cfg.cycle_attack_cooldown = 0.2;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();

    // Rested and idle (fresh state): request the rotation profile from its windup.
    tick_boss_pattern(
        &cfg,
        &mut state,
        &ctx(BossEncounterPhase::Phase1, 0.05),
        &mut out,
        &mut attack_intent,
    );
    let requested = attack_intent
        .telegraph_profile
        .clone()
        .expect("a rested cycle boss requests its next attack as a telegraph edge");
    assert!(attack_intent.active_profile.is_none());
    assert!(!out.melee_pressed);

    // The trigger started the move; the brain now observes it winding up and
    // sustains the request (so the trigger never reads abandonment).
    let mut winding = ctx(BossEncounterPhase::Phase1, 0.05);
    winding.live_attack = Some(LiveBossAttack {
        profile: requested.clone(),
        striking: false,
    });
    tick_boss_pattern(&cfg, &mut state, &winding, &mut out, &mut attack_intent);
    assert_eq!(attack_intent.telegraph_profile, Some(requested.clone()));
    assert!(attack_intent.active_profile.is_none());

    // The observed move reached its strike: committed — no further intent.
    let mut striking = ctx(BossEncounterPhase::Phase1, 0.05);
    striking.live_attack = Some(LiveBossAttack {
        profile: requested.clone(),
        striking: true,
    });
    tick_boss_pattern(&cfg, &mut state, &striking, &mut out, &mut attack_intent);
    assert!(attack_intent.telegraph_profile.is_none());
    assert!(attack_intent.active_profile.is_none());

    // The move ended: the rest clock (armed while the move played) drains
    // before the next request...
    tick_boss_pattern(
        &cfg,
        &mut state,
        &ctx(BossEncounterPhase::Phase1, 0.05),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        attack_intent.telegraph_profile.is_none() && attack_intent.active_profile.is_none(),
        "resting after the observed move ended",
    );
    // ...and once it elapses the next request fires.
    tick_boss_pattern(
        &cfg,
        &mut state,
        &ctx(BossEncounterPhase::Phase1, 0.25),
        &mut out,
        &mut attack_intent,
    );
    tick_boss_pattern(
        &cfg,
        &mut state,
        &ctx(BossEncounterPhase::Phase1, 0.05),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        attack_intent.telegraph_profile.is_some(),
        "rested again → next telegraph-edge request",
    );
}

#[test]
fn movement_for_phase_falls_back_to_default_when_overrides_unset() {
    let cfg = BossPatternCfg::neutral_test();
    for phase in [
        BossEncounterPhase::Phase1,
        BossEncounterPhase::Phase2,
        BossEncounterPhase::Transition,
        BossEncounterPhase::Enrage,
        BossEncounterPhase::Dormant,
    ] {
        assert_eq!(
            cfg.movement_for_phase(phase),
            &cfg.movement,
            "phase {phase:?} should fall back to default movement when override is None",
        );
    }
}

#[test]
fn movement_for_phase_picks_phase2_override_when_set() {
    let mut cfg = BossPatternCfg::neutral_test();
    let p2 = BossMovementProfile::AirSwoop {
        x_radius: 200.0,
        y_radius: 50.0,
        x_frequency: 1.0,
        y_frequency: 1.0,
        chase_scale: 0.2,
        chase_limit: 100.0,
        speed: 300.0,
    };
    cfg.movement_phase2 = Some(p2.clone());
    assert_eq!(
        cfg.movement_for_phase(BossEncounterPhase::Phase2),
        &p2,
        "Phase2 should use the phase2 override",
    );
    assert_eq!(
        cfg.movement_for_phase(BossEncounterPhase::Transition),
        &p2,
        "Transition routes through the phase2 override too — keeps motion continuous across the music swap",
    );
    // Phase1 still falls back to default.
    assert_eq!(
        cfg.movement_for_phase(BossEncounterPhase::Phase1),
        &cfg.movement,
    );
}

#[test]
fn movement_for_phase_picks_enrage_override_when_set() {
    let mut cfg = BossPatternCfg::neutral_test();
    let enrage = BossMovementProfile::AirSwoop {
        x_radius: 400.0,
        y_radius: 200.0,
        x_frequency: 1.5,
        y_frequency: 1.5,
        chase_scale: 0.6,
        chase_limit: 300.0,
        speed: 500.0,
    };
    cfg.movement_enrage = Some(enrage.clone());
    assert_eq!(cfg.movement_for_phase(BossEncounterPhase::Enrage), &enrage,);
    // Other phases unchanged.
    assert_eq!(
        cfg.movement_for_phase(BossEncounterPhase::Phase1),
        &cfg.movement,
    );
}

#[test]
fn movement_profile_exposes_world_arena_lateral_policy() {
    let lateral = BossMovementProfile::AnchorSway {
        x_radius: 120.0,
        y_bob: 0.0,
        x_frequency: 1.0,
        y_frequency: 0.0,
        chase_scale: 0.5,
        chase_limit: 64.0,
        speed: 200.0,
    };
    assert_eq!(
        lateral.frame_policy(),
        BossMovementFramePolicy::WorldArenaLateral
    );
    assert!(lateral.world_arena_lateral_only());

    let planar = BossMovementProfile::AirSwoop {
        x_radius: 120.0,
        y_radius: 40.0,
        x_frequency: 1.0,
        y_frequency: 1.0,
        chase_scale: 0.5,
        chase_limit: 64.0,
        speed: 200.0,
    };
    assert_eq!(
        planar.frame_policy(),
        BossMovementFramePolicy::WorldArenaPlanar
    );
    assert!(!planar.world_arena_lateral_only());
}

#[test]
fn world_arena_lateral_boss_preserves_world_y_during_approach() {
    let mut cfg = macro_cfg();
    cfg.macro_tuning.too_close_distance = 0.0;
    cfg.macro_tuning.engage_distance = 0.0;
    cfg.macro_tuning.approach_duration_s = 8.0;
    cfg.movement = BossMovementProfile::AnchorSway {
        x_radius: 100.0,
        y_bob: 0.0,
        x_frequency: 0.0,
        y_frequency: 0.0,
        chase_scale: 0.0,
        chase_limit: 0.0,
        speed: 200.0,
    };
    let mut state = BossPatternState::default();
    state.last_phase = Some(BossEncounterPhase::Phase1);
    state.macro_state = BossMacroState::Approach { remaining_s: 3.0 };
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    tick_boss_pattern(
        &cfg,
        &mut state,
        &macro_ctx(
            ae::Vec2::new(640.0, 500.0),
            ae::Vec2::new(900.0, 200.0),
            0.05,
        ),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        out.velocity_target.x > 0.0,
        "boss should still close along authored arena X"
    );
    assert_eq!(
        out.velocity_target.y, 0.0,
        "world-arena-lateral movement must not chase target world Y"
    );
}

// The strike-speed throttle is the move's authored motion lock
// (`MoveWindow::motion_scale` on the strike's Active window, asserted by the
// boss moveset bake tests), enforced body-side for every controller. It is not
// tested here.

// -----------------------------------------------------------
// Macro state machine tests: chase / engage / retreat
// -----------------------------------------------------------

fn macro_cfg() -> BossPatternCfg {
    let mut cfg = cfg_with(BossAttackPattern::Cycle);
    cfg.spawn = ae::Vec2::new(640.0, 400.0);
    cfg.movement = BossMovementProfile::AnchorSway {
        x_radius: 100.0,
        y_bob: 0.0,
        x_frequency: 0.0,
        y_frequency: 0.0,
        chase_scale: 0.0,
        chase_limit: 0.0,
        speed: 200.0,
    };
    cfg.macro_tuning = BossMacroTuning {
        too_close_distance: 100.0,
        too_far_distance: 400.0,
        engage_distance: 200.0,
        approach_duration_s: 3.0,
        retreat_duration_s: 2.0,
        engage_max_duration_s: 8.0,
        front_wall_standoff: 48.0,
        idle_attack_chance_per_second: 0.0,
        hold_position_while_engaged: false,
        approach_speed_scale: 1.5,
        retreat_speed_scale: 0.8,
        retreat_distance: 250.0,
        suppress_attacks_while_moving: false,
    };
    cfg
}

fn macro_ctx(actor_pos: ae::Vec2, target_pos: ae::Vec2, dt: f32) -> BossPatternContext {
    BossPatternContext {
        encounter_phase: BossEncounterPhase::Phase1,
        actor_pos,
        target_pos,
        world_size: ae::Vec2::new(1_280.0, 768.0),
        front_wall_clearance: None,
        dt,
        ..Default::default()
    }
}

/// Player far away → boss enters Approach state and moves
/// toward the player on the next tick.
#[test]
fn macro_state_transitions_to_approach_when_player_too_far() {
    let cfg = macro_cfg();
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    let actor_pos = ae::Vec2::new(640.0, 400.0);
    let target_pos = ae::Vec2::new(1_100.0, 400.0); // ~460 px away > too_far(400)
    tick_boss_pattern(
        &cfg,
        &mut state,
        &macro_ctx(actor_pos, target_pos, 0.05),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        matches!(state.macro_state, BossMacroState::Approach { .. }),
        "expected Approach with player far; got {:?}",
        state.macro_state,
    );
    // velocity_target should head toward the player (+x direction).
    assert!(
        out.velocity_target.x > 0.0,
        "Approach should chase toward player (positive x); got {:?}",
        out.velocity_target,
    );
}

/// Player very close → boss enters Retreat (anti-corner) and
/// moves away from the player on the next tick.
#[test]
fn macro_state_transitions_to_retreat_when_player_too_close() {
    let cfg = macro_cfg();
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    let actor_pos = ae::Vec2::new(640.0, 400.0);
    let target_pos = ae::Vec2::new(700.0, 400.0); // 60 px away < too_close(100)
    tick_boss_pattern(
        &cfg,
        &mut state,
        &macro_ctx(actor_pos, target_pos, 0.05),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        matches!(state.macro_state, BossMacroState::Retreat { .. }),
        "expected Retreat with player too close; got {:?}",
        state.macro_state,
    );
    // velocity_target should head away from the player (-x direction).
    assert!(
        out.velocity_target.x <= 0.0,
        "Retreat should move away from player (non-positive x); got {:?}",
        out.velocity_target,
    );
}

/// A boss in Engage for engage_max_duration_s transitions to Retreat: the
/// "preparing something" beat the player can read as "go chase the boss now".
#[test]
fn macro_state_periodically_retreats_after_engage_max_duration() {
    let cfg = macro_cfg();
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    // Mid-range distance — no too_close / too_far triggers.
    let actor_pos = ae::Vec2::new(640.0, 400.0);
    let target_pos = ae::Vec2::new(820.0, 400.0); // 180 px — within engage range
                                                  // Walk past engage_max_duration_s (8s) in 0.5s ticks.
    for _ in 0..18 {
        tick_boss_pattern(
            &cfg,
            &mut state,
            &macro_ctx(actor_pos, target_pos, 0.5),
            &mut out,
            &mut attack_intent,
        );
    }
    assert!(
        matches!(state.macro_state, BossMacroState::Retreat { .. }),
        "expected periodic Retreat after engage_max_duration_s; got {:?}",
        state.macro_state,
    );
}

/// Approach ends and returns to Engage when the boss closes to
/// within `engage_distance` of the player.
#[test]
fn macro_state_approach_returns_to_engage_at_engage_distance() {
    let cfg = macro_cfg();
    let mut state = BossPatternState::default();
    state.macro_state = BossMacroState::Approach { remaining_s: 3.0 };
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    let actor_pos = ae::Vec2::new(640.0, 400.0);
    let target_pos = ae::Vec2::new(740.0, 400.0); // 100 px < engage(200)
    tick_boss_pattern(
        &cfg,
        &mut state,
        &macro_ctx(actor_pos, target_pos, 0.05),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        matches!(state.macro_state, BossMacroState::Engage),
        "Approach should drop back to Engage once within engage_distance",
    );
}

#[test]
fn macro_state_can_approach_even_when_player_is_close_if_retreat_disabled() {
    let mut cfg = macro_cfg();
    cfg.macro_tuning.too_close_distance = 0.0;
    cfg.macro_tuning.too_far_distance = 0.0;
    cfg.macro_tuning.engage_distance = 0.0;
    cfg.macro_tuning.approach_duration_s = 8.0;
    cfg.macro_tuning.hold_position_while_engaged = true;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    let actor_pos = ae::Vec2::new(640.0, 400.0);
    let target_pos = ae::Vec2::new(700.0, 400.0); // close, but not yet overlapping
    tick_boss_pattern(
        &cfg,
        &mut state,
        &macro_ctx(actor_pos, target_pos, 0.05),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        matches!(state.macro_state, BossMacroState::Approach { .. }),
        "retreat-disabled contact boss should approach, not back away: {:?}",
        state.macro_state,
    );
    assert!(
        out.velocity_target.x > 0.0,
        "expected chase toward player; got {:?}",
        out.velocity_target
    );
}

#[test]
fn contact_chase_mode_does_not_need_too_far_trigger() {
    let mut cfg = macro_cfg();
    cfg.macro_tuning.too_close_distance = 0.0;
    cfg.macro_tuning.too_far_distance = 0.0;
    cfg.macro_tuning.engage_distance = 0.0;
    cfg.macro_tuning.approach_duration_s = 8.0;
    cfg.macro_tuning.hold_position_while_engaged = true;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    tick_boss_pattern(
        &cfg,
        &mut state,
        // Stand it clear of the body instead; the claim under test (no `too_far_distance` needed to
        // start the chase) is unchanged.
        &macro_ctx(
            ae::Vec2::new(640.0, 400.0),
            ae::Vec2::new(900.0, 400.0),
            0.05,
        ),
        &mut out,
        &mut attack_intent,
    );
    assert!(
        matches!(state.macro_state, BossMacroState::Approach { .. }),
        "contact chase should close any horizontal gap when unblocked: {:?}",
        state.macro_state,
    );
    assert!(
        out.velocity_target.x > 0.0,
        "expected positive chase velocity; got {:?}",
        out.velocity_target
    );
}

#[test]
fn macro_state_holds_when_front_wall_is_inside_standoff() {
    let mut cfg = macro_cfg();
    cfg.macro_tuning.too_close_distance = 0.0;
    cfg.macro_tuning.too_far_distance = 0.0;
    cfg.macro_tuning.engage_distance = 0.0;
    cfg.macro_tuning.approach_duration_s = 8.0;
    cfg.macro_tuning.front_wall_standoff = 48.0;
    cfg.macro_tuning.hold_position_while_engaged = true;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    let mut ctx = macro_ctx(
        ae::Vec2::new(640.0, 400.0),
        ae::Vec2::new(900.0, 400.0),
        0.05,
    );
    ctx.front_wall_clearance = Some(32.0);
    tick_boss_pattern(&cfg, &mut state, &ctx, &mut out, &mut attack_intent);
    assert_eq!(state.macro_state, BossMacroState::Engage);
    assert_eq!(out.velocity_target, ae::WorldVec2::ZERO);
}

#[test]
fn approach_clamps_to_front_wall_standoff_before_collision() {
    let mut cfg = macro_cfg();
    cfg.macro_tuning.front_wall_standoff = 48.0;
    let mut state = BossPatternState::default();
    state.macro_state = BossMacroState::Approach { remaining_s: 3.0 };
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    // Keep the player past `too_far_distance` (400) so the boss stays in
    // Approach and reaches the front-wall clamp. A nearer player switches to
    // Engage (the boss holds), which is a different path.
    let mut ctx = macro_ctx(
        ae::Vec2::new(640.0, 400.0),
        ae::Vec2::new(1_120.0, 400.0),
        0.10,
    );
    ctx.front_wall_clearance = Some(60.0);
    tick_boss_pattern(&cfg, &mut state, &ctx, &mut out, &mut attack_intent);
    assert!(
        matches!(state.macro_state, BossMacroState::Approach { .. }),
        "player past too_far should keep the boss approaching; got {:?}",
        state.macro_state,
    );
    assert!(
        out.velocity_target.x > 0.0,
        "should still close toward the player"
    );
    assert!(
        out.velocity_target.x <= 120.1,
        "60px clearance with 48px standoff allows only a 12px/0.1s step; got {:?}",
        out.velocity_target,
    );
}

#[test]
fn idle_attack_chance_can_gate_rest_into_eye_beam() {
    let phase1 = BossPattern {
        steps: vec![
            BossPatternStep::Rest { duration: 0.1 },
            BossPatternStep::Telegraph {
                profile: BossAttackProfile::Special("eye_beam".into()),
                duration: 0.5,
                telegraph: None,
            },
            BossPatternStep::Strike {
                profile: BossAttackProfile::Special("eye_beam".into()),
                duration: 0.25,
            },
        ],
        ..Default::default()
    };
    let mut cfg = cfg_with(BossAttackPattern::Scripted {
        phase1,
        phase2: BossPattern::default(),
        enrage: BossPattern::default(),
    });
    cfg.macro_tuning.idle_attack_chance_per_second = 100.0;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    tick_boss_pattern(
        &cfg,
        &mut state,
        &macro_ctx(
            ae::Vec2::new(640.0, 400.0),
            ae::Vec2::new(640.0, 400.0),
            0.11,
        ),
        &mut out,
        &mut attack_intent,
    );
    assert!(matches!(
        attack_intent.telegraph_profile,
        Some(BossAttackProfile::Special(ref k)) if k == "eye_beam"
    ));
}

/// Disabled macro tuning → boss permanently stays in Engage.
#[test]
fn macro_state_stays_engage_when_tuning_disabled() {
    let mut cfg = macro_cfg();
    cfg.macro_tuning = BossMacroTuning::disabled();
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    // Player very far — would normally trigger Approach.
    let actor_pos = ae::Vec2::new(0.0, 0.0);
    let target_pos = ae::Vec2::new(2_000.0, 0.0);
    for _ in 0..200 {
        tick_boss_pattern(
            &cfg,
            &mut state,
            &macro_ctx(actor_pos, target_pos, 0.1),
            &mut out,
            &mut attack_intent,
        );
    }
    assert_eq!(
        state.macro_state,
        BossMacroState::Engage,
        "disabled tuning must never transition out of Engage",
    );
}

#[test]
fn peaceful_brain_does_not_emit_attack_intent() {
    // A peaceful brain may advance its authored cursor, but the typed attack
    // request and the generic actor button edges must both stay neutral.
    let mut cfg = cfg_with(scripted_two_step_phase1(BossAttackProfile::Strike(
        "floor_slam".to_string(),
    )));
    cfg.aggressiveness = 0.0;
    cfg.spawn = ae::Vec2::ZERO;
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::default();
    for _ in 0..10 {
        tick_boss_pattern(
            &cfg,
            &mut state,
            &ctx(BossEncounterPhase::Phase1, 0.1),
            &mut out,
            &mut attack_intent,
        );
    }
    assert!(!out.melee_pressed);
    assert!(!out.special_pressed);
    assert_eq!(attack_intent, BossAttackIntent::default());
}

// ===== BossCapability / special_repertoire =====

/// A move authored ONLY inside a `Select` arm (or a stance) is still a move the
/// boss can play: its strike and telegraph windows are baked like any other.
/// Both scans walked the phase's top-level steps alone, so GNU-ton's buck/stomp
/// choice won its arm and then stood still for the arm's length.
#[test]
fn a_move_authored_only_inside_a_select_arm_or_a_stance_is_baked() {
    use ambition_characters::brain::boss_pattern::{SituationBucket, WeightedArm};
    let special = |key: &str| BossAttackProfile::Special(key.into());
    let beat = |key: &str, tel: f32, strike: f32| {
        vec![
            BossPatternStep::Telegraph { profile: special(key), duration: tel, telegraph: None },
            BossPatternStep::Strike { profile: special(key), duration: strike },
        ]
    };
    let phase1 = BossPattern {
        steps: vec![BossPatternStep::Select {
            table: vec![
                WeightedArm { weight: 1.0, when: Some(SituationBucket::PlayerNear), steps: beat("buck", 0.7, 0.5) },
                WeightedArm { weight: 1.0, when: Some(SituationBucket::PlayerFar), steps: beat("stomp", 0.8, 0.4) },
            ],
        }],
        stances: [("flourish".to_string(), beat("bow", 0.3, 0.2))].into_iter().collect(),
        ..Default::default()
    };
    let cfg = cfg_with(BossAttackPattern::Scripted {
        phase1,
        phase2: BossPattern::default(),
        enrage: BossPattern::default(),
    });
    let strikes: Vec<_> = cfg.special_repertoire();
    assert_eq!(
        strikes,
        vec![(special("buck"), 0.5), (special("stomp"), 0.4), (special("bow"), 0.2)],
        "every arm's and every stance's strikes are in the repertoire"
    );
    let telegraphs: Vec<_> = cfg.beats().into_iter().map(|b| (b.profile, b.telegraph_s)).collect();
    assert_eq!(telegraphs, vec![(special("buck"), 0.7), (special("stomp"), 0.8), (special("bow"), 0.3)]);
}

#[test]
fn scripted_repertoire_dedups_strike_profiles_in_first_seen_order() {
    // Two phases; phase1 strikes FloorSlam, phase2 strikes a Special then
    // FloorSlam again. The repertoire is the distinct Strike profiles across
    // all phases, in first-seen order; Telegraph steps and Rests add nothing.
    let phase1 = BossPattern {
        steps: vec![
            BossPatternStep::Telegraph {
                profile: BossAttackProfile::Strike("floor_slam".to_string()),
                duration: 0.5,
                telegraph: None,
            },
            BossPatternStep::Strike {
                profile: BossAttackProfile::Strike("floor_slam".to_string()),
                duration: 0.4,
            },
        ],
        ..Default::default()
    };
    let phase2 = BossPattern {
        steps: vec![
            BossPatternStep::Strike {
                profile: BossAttackProfile::Special("echo_fan".into()),
                duration: 0.3,
            },
            BossPatternStep::Strike {
                profile: BossAttackProfile::Strike("floor_slam".to_string()),
                duration: 0.4,
            },
        ],
        ..Default::default()
    };
    let mut cfg = cfg_with(BossAttackPattern::Scripted {
        phase1,
        phase2,
        enrage: BossPattern::default(),
    });
    cfg.spawn = ae::Vec2::ZERO;

    let cap = BossCapability::from_cfg(&cfg);
    assert_eq!(
        cap.specials
            .iter()
            .map(|(p, _)| p.clone())
            .collect::<Vec<_>>(),
        vec![
            BossAttackProfile::Strike("floor_slam".to_string()),
            BossAttackProfile::Special("echo_fan".into()),
        ],
        "distinct Strike profiles, first-seen; FloorSlam appears once"
    );
    // slot(0) is the primary strike; the signature special is the first content
    // Special regardless of its index.
    assert_eq!(
        cap.slot(0).unwrap().0,
        BossAttackProfile::Strike("floor_slam".to_string())
    );
    assert_eq!(
        cap.signature_special().unwrap().0,
        BossAttackProfile::Special("echo_fan".into())
    );
}

#[test]
fn cycle_repertoire_is_the_attack_list_with_the_active_window() {
    // A Cycle boss contributes its `cycle_attacks`, each with the flat
    // `cycle_attack_active` strike window.
    let mut cfg = cfg_with(BossAttackPattern::Cycle);
    cfg.cycle_attack_active = 0.28;
    cfg.cycle_attacks = vec![
        BossAttackProfile::Strike("wing_sweep".to_string()),
        BossAttackProfile::Strike("dive_lane".to_string()),
        BossAttackProfile::Special("echo_fan".into()),
    ];
    let cap = BossCapability::from_cfg(&cfg);
    assert_eq!(
        cap.slot(0).unwrap().0,
        BossAttackProfile::Strike("wing_sweep".to_string())
    );
    assert_eq!(
        cap.slot(0).unwrap().1,
        0.28,
        "strike window = cycle_attack_active"
    );
    assert_eq!(
        cap.signature_special().unwrap().0,
        BossAttackProfile::Special("echo_fan".into()),
        "special button reaches the signature special even at index 2"
    );
}

#[test]
fn empty_repertoire_maps_to_no_move() {
    // A boss with no authored strikes exposes no capability — possession maps to
    // a no-op, the body simply has nothing to command.
    let cfg = cfg_with(BossAttackPattern::Cycle); // cycle_attacks empty
    let cap = BossCapability::from_cfg(&cfg);
    assert!(cap.is_empty());
    assert!(cap.slot(0).is_none());
    assert!(cap.signature_special().is_none());
}

// ===== move_id <-> from_move_id round-trip =====

#[test]
fn move_id_round_trips() {
    // Every profile the boss can author must survive move_id -> from_move_id,
    // so a `BossAttackState` projection can recover which profile a live
    // `MovePlayback` represents.
    let profiles = [
        BossAttackProfile::Strike("floor_slam".to_string()),
        BossAttackProfile::Strike("side_sweep".to_string()),
        BossAttackProfile::Strike("full_body_pulse".to_string()),
        BossAttackProfile::Strike("wing_sweep".to_string()),
        BossAttackProfile::Strike("dive_lane".to_string()),
        BossAttackProfile::Strike("broadside".to_string()),
        BossAttackProfile::Strike("hand_slam".to_string()),
        BossAttackProfile::Strike("hand_sweep".to_string()),
        BossAttackProfile::Strike("head_descent".to_string()),
        BossAttackProfile::Strike("converging_shockwave".to_string()),
        BossAttackProfile::Strike("hazard_column".to_string()),
        BossAttackProfile::Special("apple_rain".into()),
        BossAttackProfile::Special("overfit_volley".into()),
    ];
    for profile in profiles {
        assert_eq!(
            BossAttackProfile::from_move_id(&profile.move_id()),
            profile,
            "{profile:?} must round-trip through its move id",
        );
    }
}

// ── The atoms, driven through the real ticker ───────────────────────────

fn bd1_strike(id: &str, duration: f32) -> BossPatternStep {
    BossPatternStep::Strike {
        profile: BossAttackProfile::Strike(id.to_string()),
        duration,
    }
}

fn bd1_active_key(attack_intent: &BossAttackIntent) -> Option<String> {
    attack_intent
        .active_profile
        .as_ref()
        .map(|p| p.move_id().to_string())
}

fn bd1_tick(
    cfg: &BossPatternCfg,
    state: &mut BossPatternState,
    c: &BossPatternContext,
) -> BossAttackIntent {
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    let mut attack_intent = core::mem::take(&mut state.attack_intent);
    tick_boss_pattern(cfg, state, c, &mut frame, &mut attack_intent);
    state.attack_intent = attack_intent.clone();
    attack_intent
}

fn bd1_pattern(phase1: BossPattern) -> BossAttackPattern {
    BossAttackPattern::Scripted {
        phase1,
        phase2: BossPattern::default(),
        enrage: BossPattern::default(),
    }
}

/// `Select`, through the ticker. The player is near, so only the near arm is eligible, and
/// the boss plays it — whatever the roll.
#[test]
fn bd1_a_select_plays_the_only_eligible_arm_and_the_cursor_never_sees_the_select() {
    let phase1 = BossPattern {
        steps: vec![BossPatternStep::Select {
            table: vec![
                WeightedArm {
                    weight: 1.0,
                    when: Some(SituationBucket::PlayerFar),
                    steps: vec![bd1_strike("rain", 1.0)],
                },
                WeightedArm {
                    weight: 1.0,
                    when: Some(SituationBucket::PlayerNear),
                    steps: vec![bd1_strike("sweep", 1.0)],
                },
            ],
        }],
        ..Default::default()
    };
    let cfg = cfg_with(bd1_pattern(phase1));
    let mut state = BossPatternState::default();
    let mut c = ctx(BossEncounterPhase::Phase1, 1.0 / 60.0);
    c.target_pos = ae::Vec2::new(50.0, 0.0); // inside PLAYER_NEAR_PX

    let attack = bd1_tick(&cfg, &mut state, &c);
    assert_eq!(bd1_active_key(&attack).as_deref(), Some("sweep"));
    assert!(
        !state
            .timeline
            .iter()
            .any(|s| matches!(s, BossPatternStep::Select { .. })),
        "the resolved timeline is beats only"
    );
}

/// The far arm is what a far player gets — the bucket, not the roll, decides.
#[test]
fn bd1_moving_the_player_out_of_range_changes_the_arm_on_the_next_pass() {
    let phase1 = BossPattern {
        steps: vec![BossPatternStep::Select {
            table: vec![
                WeightedArm {
                    weight: 1.0,
                    when: Some(SituationBucket::PlayerFar),
                    steps: vec![bd1_strike("rain", 0.2)],
                },
                WeightedArm {
                    weight: 1.0,
                    when: Some(SituationBucket::PlayerNear),
                    steps: vec![bd1_strike("sweep", 0.2)],
                },
            ],
        }],
        ..Default::default()
    };
    let cfg = cfg_with(bd1_pattern(phase1));
    let mut state = BossPatternState::default();
    let mut c = ctx(BossEncounterPhase::Phase1, 0.1);
    c.target_pos = ae::Vec2::new(50.0, 0.0);
    assert_eq!(
        bd1_active_key(&bd1_tick(&cfg, &mut state, &c)).as_deref(),
        Some("sweep")
    );

    // Walk away, then let the single-beat pass loop: the re-resolve re-rolls.
    c.target_pos = ae::Vec2::new(1_500.0, 0.0);
    let mut saw_rain = false;
    for _ in 0..10 {
        if bd1_active_key(&bd1_tick(&cfg, &mut state, &c)).as_deref() == Some("rain") {
            saw_rain = true;
            break;
        }
    }
    assert!(
        saw_rain,
        "the loop re-resolves, so a new situation opens a new arm"
    );
}

#[test]
fn a_select_uses_the_target_position_after_the_rest() {
    let phase1 = BossPattern {
        steps: vec![
            BossPatternStep::Rest { duration: 0.2 },
            BossPatternStep::Select { table: vec![
                WeightedArm { weight: 1.0, when: Some(SituationBucket::PlayerNear), steps: vec![bd1_strike("sweep", 1.0)] },
                WeightedArm { weight: 1.0, when: Some(SituationBucket::PlayerFar), steps: vec![bd1_strike("rain", 1.0)] },
            ] },
        ],
        ..Default::default()
    };
    let cfg = cfg_with(bd1_pattern(phase1));
    let mut state = BossPatternState::default();
    let mut c = ctx(BossEncounterPhase::Phase1, 0.1);
    c.target_pos = ae::Vec2::new(50.0, 0.0);
    assert_eq!(bd1_active_key(&bd1_tick(&cfg, &mut state, &c)), None);
    c.target_pos = ae::Vec2::new(1500.0, 0.0);
    assert_eq!(bd1_active_key(&bd1_tick(&cfg, &mut state, &c)).as_deref(), Some("rain"));
}

/// `Stance`, through the ticker. A zero-duration jump is consumed as control
/// flow, not passed by time, and the stance returns to the step after the
/// marker without replaying it.
#[test]
fn bd1_a_stance_step_jumps_and_returns_to_the_beat_after_it() {
    let mut stances = std::collections::BTreeMap::new();
    stances.insert("flourish".to_string(), vec![bd1_strike("flourish", 0.2)]);
    let phase1 = BossPattern {
        steps: vec![
            bd1_strike("opener", 0.2),
            BossPatternStep::Stance {
                id: "flourish".to_string(),
            },
            bd1_strike("closer", 0.2),
        ],
        stances,
        interrupts: Vec::new(),
    };
    let cfg = cfg_with(bd1_pattern(phase1));
    let mut state = BossPatternState::default();
    let c = ctx(BossEncounterPhase::Phase1, 0.1);

    let mut seen = Vec::new();
    for _ in 0..8 {
        if let Some(key) = bd1_active_key(&bd1_tick(&cfg, &mut state, &c)) {
            if seen.last() != Some(&key) {
                seen.push(key);
            }
        }
    }
    assert_eq!(
        &seen[..3],
        [
            "opener".to_string(),
            "flourish".to_string(),
            "closer".to_string()
        ],
        "the stance runs between the two beats, once, and control returns"
    );
    // ...and the phase timeline then loops. The stance is not
    // re-entered by the loop's re-resolution — it is entered by its marker, again.
    assert_eq!(seen[3], "opener");
}

/// An interrupt, through the ticker. Hitting the boss hard enough pulls it
/// into its panic stance mid-telegraph, and the telegraph resumes where it
/// was, so the punish window the player was reading survives.
#[test]
fn bd1_an_on_hit_interrupt_steals_the_beat_and_gives_it_back() {
    let mut stances = std::collections::BTreeMap::new();
    // Half a second of burst: several ticks at dt=0.1, so the stance is observable
    // rather than entered and popped inside one tick.
    stances.insert("panic".to_string(), vec![bd1_strike("panic_burst", 0.5)]);
    let phase1 = BossPattern {
        steps: vec![bd1_strike("slow_slam", 2.0)],
        stances,
        interrupts: vec![InterruptRule {
            on: InterruptTrigger::OnHitTaken { min_damage: 5 },
            cooldown_s: 10.0,
            enter: "panic".to_string(),
        }],
    };
    let cfg = cfg_with(bd1_pattern(phase1));
    let mut state = BossPatternState::default();
    let mut c = ctx(BossEncounterPhase::Phase1, 0.1);

    // Two undamaged ticks: the slam is running, 0.2s in.
    bd1_tick(&cfg, &mut state, &c);
    let attack = bd1_tick(&cfg, &mut state, &c);
    assert_eq!(bd1_active_key(&attack).as_deref(), Some("slow_slam"));
    let elapsed_before = state.step_elapsed;
    assert!(elapsed_before > 0.0);

    // Take 20 damage. `damage_taken` is the drop the brain remembers.
    c.hp_current = 80;
    let attack = bd1_tick(&cfg, &mut state, &c);
    assert_eq!(
        bd1_active_key(&attack).as_deref(),
        Some("panic_burst"),
        "the interrupt entered its stance on THIS tick, not the next"
    );
    assert_eq!(state.stance.as_deref(), Some("panic"));

    // Let the burst finish; the slam resumes where it was interrupted.
    for _ in 0..6 {
        bd1_tick(&cfg, &mut state, &c);
    }
    assert_eq!(state.stance, None, "the stance popped");
    assert_eq!(
        bd1_active_key(&state.attack_intent).as_deref(),
        Some("slow_slam")
    );
    assert!(
        state.step_elapsed >= elapsed_before,
        "the slam resumed at {}, not from zero (was {elapsed_before})",
        state.step_elapsed
    );
}

/// A phase change drops the resolved timeline, unwinds the stance stack, and
/// clears interrupt bookkeeping — a new phase is a new script.
#[test]
fn bd1_a_phase_change_unwinds_every_stance_and_resolves_afresh() {
    let mut stances = std::collections::BTreeMap::new();
    stances.insert("panic".to_string(), vec![bd1_strike("panic_burst", 5.0)]);
    let phase1 = BossPattern {
        steps: vec![bd1_strike("p1", 5.0)],
        stances,
        interrupts: vec![InterruptRule {
            on: InterruptTrigger::OnHitTaken { min_damage: 1 },
            cooldown_s: 0.0,
            enter: "panic".to_string(),
        }],
    };
    let phase2 = BossPattern {
        steps: vec![bd1_strike("p2", 5.0)],
        ..Default::default()
    };
    let cfg = cfg_with(BossAttackPattern::Scripted {
        phase1,
        phase2,
        enrage: BossPattern::default(),
    });
    let mut state = BossPatternState::default();
    let mut c = ctx(BossEncounterPhase::Phase1, 0.1);
    bd1_tick(&cfg, &mut state, &c);
    c.hp_current = 50;
    bd1_tick(&cfg, &mut state, &c);
    assert_eq!(state.stance.as_deref(), Some("panic"));

    c.encounter_phase = BossEncounterPhase::Phase2;
    let attack = bd1_tick(&cfg, &mut state, &c);
    assert_eq!(bd1_active_key(&attack).as_deref(), Some("p2"));
    assert!(state.stance.is_none());
    assert!(state.stance_stack.is_empty());
}

/// `stances` and `interrupts` are `#[serde(default)]`, so every existing row in
/// `boss_profiles.ron` parses and behaves unchanged. A vocabulary extension
/// must not force a content migration.
#[test]
fn bd1_a_pre_bd1_pattern_ron_still_parses_and_behaves_identically() {
    let before: BossPattern = ron::from_str(
        r#"(steps: [
            Telegraph(profile: Strike("floor_slam"), duration: 1.2),
            Strike(profile: Strike("floor_slam"), duration: 0.4),
            Rest(duration: 1.4),
        ])"#,
    )
    .expect("a pre-BD1 pattern parses with no `stances` and no `interrupts`");
    assert_eq!(before.steps.len(), 3);
    assert!(before.stances.is_empty());
    assert!(before.interrupts.is_empty());
    assert!((before.total_duration() - 3.0).abs() < 1e-5);
}

/// And the new atoms parse from RON, so an authoring agent can write them.
#[test]
fn bd1_the_new_atoms_parse_from_authored_ron() {
    let pattern: BossPattern = ron::from_str(
        r#"(
            steps: [
                Select(table: [
                    (weight: 3.0, when: Some(PlayerNear), steps: [Rest(duration: 0.5)]),
                    (weight: 1.0, steps: [Rest(duration: 0.2)]),
                ]),
                Stance(id: "flourish"),
            ],
            stances: { "flourish": [Rest(duration: 0.3)] },
            interrupts: [
                (on: OnHitTaken(min_damage: 12), cooldown_s: 6.0, enter: "flourish"),
                (on: OnPhaseEnter(phase: Enrage), cooldown_s: 0.0, enter: "flourish"),
                (on: OnTimer(every_s: 8.0), cooldown_s: 8.0, enter: "flourish"),
            ],
        )"#,
    )
    .expect("BD1's atoms parse");
    assert_eq!(pattern.steps.len(), 2);
    assert_eq!(pattern.stances.len(), 1);
    assert_eq!(pattern.interrupts.len(), 3);
    // `total_duration` budgets a `Select` at its heaviest arm, not its lightest.
    assert!((pattern.total_duration() - 0.5).abs() < 1e-5);
}

/// A contact-chase boss authored the way the Smirking Behemoth is: no standoff
/// ring, `engage_distance = 0`, hold position once engaged, and attacks
/// suppressed while closing. The only thing that ends its Approach is body
/// contact.
fn contact_chase_cfg() -> BossPatternCfg {
    let mut cfg = cfg_with(BossAttackPattern::Scripted {
        phase1: BossPattern {
            steps: vec![
                BossPatternStep::Rest { duration: 0.4 },
                BossPatternStep::Telegraph {
                    profile: BossAttackProfile::Special("eye_beam".to_string()),
                    duration: 0.3,
                    telegraph: None,
                },
                BossPatternStep::Strike {
                    profile: BossAttackProfile::Special("eye_beam".to_string()),
                    duration: 0.25,
                },
            ],
            ..Default::default()
        },
        phase2: BossPattern::default(),
        enrage: BossPattern::default(),
    });
    // A body the size of the Smirking Behemoth's authored collision box.
    cfg.combat_size = ae::Vec2::new(208.0, 266.0);
    cfg.movement = BossMovementProfile::AnchorSway {
        x_radius: 0.0,
        y_bob: 0.0,
        x_frequency: 0.0,
        y_frequency: 0.0,
        chase_scale: 0.0,
        chase_limit: 0.0,
        speed: 135.0,
    };
    cfg.macro_tuning = BossMacroTuning {
        too_close_distance: 0.0,
        too_far_distance: 0.0,
        engage_distance: 0.0,
        approach_duration_s: 8.0,
        retreat_duration_s: 0.0,
        engage_max_duration_s: 0.0,
        front_wall_standoff: 48.0,
        idle_attack_chance_per_second: 0.0,
        hold_position_while_engaged: true,
        approach_speed_scale: 1.05,
        retreat_speed_scale: 1.0,
        retreat_distance: 0.0,
        suppress_attacks_while_moving: true,
    };
    cfg
}

/// A wide body's contact is not its center's.
///
/// A center-to-center distance with a small epsilon can be met by a wide boss
/// only if its center is inside the target's, which body collision prevents.
/// The boss would stay in `Approach`, and with
/// `suppress_attacks_while_moving` it would almost never attack.
///
/// The semantic condition: a body standing against this boss's flank is in
/// contact, whatever the boss's size.
#[test]
fn a_wide_contact_chase_boss_engages_when_the_bodies_touch() {
    let cfg = contact_chase_cfg();
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();

    // An ordinary 32x64 body against the boss's left flank: 104 (boss
    // half-width) + 16 (target half-width) = 120px between the centers, which
    // is exactly touching surfaces.
    let actor_pos = ae::Vec2::new(640.0, 400.0);
    let target_pos = ae::Vec2::new(520.0, 400.0);

    let mut fired = false;
    // One second of ticks — comfortably more than the 0.95s script.
    for _ in 0..60 {
        let mut ctx = macro_ctx(actor_pos, target_pos, 1.0 / 60.0);
        ctx.target_body_size = ae::Vec2::new(32.0, 64.0);
        tick_boss_pattern(&cfg, &mut state, &ctx, &mut out, &mut attack_intent);
        fired |=
            attack_intent.active_profile.is_some() || attack_intent.telegraph_profile.is_some();
    }

    assert_eq!(
        state.macro_state,
        BossMacroState::Engage,
        "touching bodies must have closed the contact chase",
    );
    assert!(
        fired,
        "an engaged contact boss must reach its authored attack; it stayed silent",
    );
}

/// The poison for the test above: a target genuinely far away must still keep
/// the boss approaching and silent. Without this, "always closed" would pass.
#[test]
fn a_distant_target_keeps_the_contact_chase_open_and_silent() {
    let cfg = contact_chase_cfg();
    let mut state = BossPatternState::default();
    let mut attack_intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    let actor_pos = ae::Vec2::new(640.0, 400.0);
    let target_pos = ae::Vec2::new(200.0, 400.0); // ~320px of clear ground between the bodies

    for _ in 0..60 {
        let mut ctx = macro_ctx(actor_pos, target_pos, 1.0 / 60.0);
        ctx.target_body_size = ae::Vec2::new(32.0, 64.0);
        tick_boss_pattern(&cfg, &mut state, &ctx, &mut out, &mut attack_intent);
        assert!(
            attack_intent.active_profile.is_none() && attack_intent.telegraph_profile.is_none(),
            "a boss still closing distance must not attack",
        );
    }
    assert!(
        matches!(state.macro_state, BossMacroState::Approach { .. }),
        "a distant target must leave the contact chase open; got {:?}",
        state.macro_state,
    );
    assert!(
        out.velocity_target.x < 0.0,
        "and the boss must be closing toward it; got {:?}",
        out.velocity_target,
    );
}

// This test compares the state-machine-shaped entry with a direct
// `tick_boss_pattern` call. Both live in this crate.

#[test]
fn boss_pattern_via_state_machine_matches_the_direct_tick() {
    // The BossPattern brain ticks through the universal `tick_state_machine`
    // path. The boss tick fills the BossPattern fields
    // (`boss_encounter_phase` / `world_size` / `front_wall_clearance`) onto
    // the shared snapshot, so the universal path must produce exactly what a
    // direct `tick_boss_pattern` call does: same frame, same profile intent.
    use super::tick_boss_pattern;
    use ambition_characters::brain::boss_pattern::{BossAttackIntent, BossPatternContext};

    let cfg = ambition_characters::brain::BossPatternCfg::neutral_test();
    let phase = ambition_characters::brain::boss_pattern::BossEncounterPhase::Phase1; // an attacking phase
    let actor_pos = ambition_platformer2d_core::Vec2::new(100.0, 200.0);
    let target_pos = ambition_platformer2d_core::Vec2::new(260.0, 200.0);
    let world_size = ambition_platformer2d_core::Vec2::new(1000.0, 600.0);
    let dt = 1.0 / 60.0;

    // Direct path (the pre-fold call).
    let mut direct_state = ambition_characters::brain::BossPatternState::default();
    let mut direct_frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    let mut direct_attack = BossAttackIntent::default();
    let ctx = BossPatternContext {
        encounter_phase: phase,
        actor_pos,
        target_pos,
        world_size,
        front_wall_clearance: None,
        dt,
        ..Default::default()
    };
    tick_boss_pattern(
        &cfg,
        &mut direct_state,
        &ctx,
        &mut direct_frame,
        &mut direct_attack,
    );

    // Universal path: the same cfg/state, boss fields on the shared snapshot.
    let mut sm = ambition_characters::brain::StateMachineCfg::BossPattern {
        cfg: cfg.clone(),
        state: ambition_characters::brain::BossPatternState::default(),
    };
    let mut snap = ambition_characters::brain::snapshot::BrainSnapshot::idle();
    snap.actor_pos = actor_pos;
    snap.target_pos = target_pos;
    snap.dt = dt;
    snap.boss_encounter_phase = Some(phase);
    snap.world_size = world_size;
    snap.front_wall_clearance = None;
    let mut uni_frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    uni_frame.melee_pressed = true; // pre-poison — the tick starts from a neutral frame
    // `tick_simple_state_machine` declines the boss arm, so the parity here is
    // between the direct call and the state-machine-shaped entry,
    // `tick_boss_pattern_via_state_machine`.
    assert!(
        !ambition_characters::brain::state_machine::tick_simple_state_machine(
            &mut sm,
            &snap,
            &mut ambition_characters::actor::control::ActorControlFrame::neutral()
        ),
        "the simple dispatcher answered a BossPattern brain, so the split it is \
         supposed to make is not being made"
    );
    let ambition_characters::brain::StateMachineCfg::BossPattern {
        cfg: uni_cfg,
        state: uni_state_mut,
    } = &mut sm
    else {
        panic!("still a BossPattern brain");
    };
    super::tick_boss_pattern_via_state_machine(uni_cfg, uni_state_mut, &snap, &mut uni_frame);

    // Frame parity.
    assert_eq!(uni_frame.velocity_target, direct_frame.velocity_target);
    assert_eq!(uni_frame.locomotion, direct_frame.locomotion);
    assert_eq!(uni_frame.facing, direct_frame.facing);
    assert_eq!(uni_frame.melee_pressed, direct_frame.melee_pressed);
    assert_eq!(uni_frame.special_pressed, direct_frame.special_pressed);

    // Boss-specific intent parity — cached in the pattern state because the
    // universal `Brain::tick` output remains a boss-agnostic control frame.
    let ambition_characters::brain::StateMachineCfg::BossPattern {
        state: uni_state, ..
    } = &sm
    else {
        panic!("still a BossPattern brain");
    };
    assert_eq!(uni_state.attack_intent, direct_attack);
}

/// A SELF-DODGING GIANT STEPS ASIDE WHILE ITS OWN STRIKE IS LIVE, AND ONLY THEN.
///
/// `self_dodge` is authored boss data (GNU-ton: `(70.0, 1.6)`). The branch that
/// was meant to apply it computed its condition and moved nothing, so the
/// authored weave never happened. The dodge is gated on the live move's strike
/// window, not the whole fight, which is what "weaving out of its apple rain"
/// asks for.
#[test]
fn a_self_dodging_giant_steps_aside_only_while_its_strike_is_live() {
    let at = ae::Vec2::new(500.0, 500.0);
    let tick_x = |amp: f32, striking: Option<bool>| {
        let mut cfg = cfg_with(BossAttackPattern::Cycle);
        cfg.spawn = at;
        cfg.self_dodge_amp = amp;
        cfg.self_dodge_freq = 1.6;
        let mut state = BossPatternState {
            // Far enough into the oscillator that `sin` is not near zero.
            movement_timer: 1.0,
            ..Default::default()
        };
        let mut c = ctx(BossEncounterPhase::Phase1, 0.05);
        c.actor_pos = at;
        c.target_pos = at + ae::Vec2::new(50.0, 0.0);
        c.live_attack = striking.map(|striking| LiveBossAttack {
            profile: BossAttackProfile::Special("apple_rain".to_string()),
            striking,
        });
        let mut out = ambition_characters::actor::control::ActorControlFrame::default();
        let mut intent = BossAttackIntent::default();
        tick_boss_pattern(&cfg, &mut state, &c, &mut out, &mut intent);
        out.velocity_target.0.x
    };
    let dodging = tick_x(70.0, Some(true));
    assert!(
        dodging.abs() > 1.0,
        "the authored self-dodge moved nothing during a live strike ({dodging})"
    );
    assert_eq!(tick_x(0.0, Some(true)), 0.0, "control: a boss that holds its ground");
    assert_eq!(tick_x(70.0, Some(false)), 0.0, "a windup is not the strike window");
    assert_eq!(tick_x(70.0, None), 0.0, "and neither is rest");
}

/// One telegraph and strike pair of `profile`, then a rest.
fn beat_steps(profile: &BossAttackProfile, telegraph_s: f32, strike_s: f32) -> BossPattern {
    BossPattern {
        steps: vec![
            BossPatternStep::Telegraph {
                profile: profile.clone(),
                duration: telegraph_s,
                telegraph: None,
            },
            BossPatternStep::Strike {
                profile: profile.clone(),
                duration: strike_s,
            },
            BossPatternStep::Rest { duration: 0.5 },
        ],
        ..Default::default()
    }
}

/// A phase that winds a move up faster has its own beat, and its steps ask for
/// that beat. Before beats, a move kept the lengths of its first occurrence, so
/// a faster phase 2 played at phase 1's speed.
#[test]
fn a_phase_that_winds_up_faster_asks_for_its_own_beat() {
    let sweep = BossAttackProfile::Strike("side_sweep".to_string());
    let cfg = cfg_with(BossAttackPattern::Scripted {
        phase1: beat_steps(&sweep, 0.95, 0.4),
        phase2: beat_steps(&sweep, 0.6, 0.35),
        enrage: beat_steps(&sweep, 0.95, 0.4),
    });
    let beats: Vec<_> = cfg
        .beats()
        .into_iter()
        .map(|b| (b.move_id, b.telegraph_s, b.strike_s))
        .collect();
    assert_eq!(
        beats,
        vec![
            ("side_sweep".to_string(), 0.95, 0.4),
            ("side_sweep@600+350".to_string(), 0.6, 0.35),
        ],
        "the first beat has the plain id; a repeat of a beat is not a new beat"
    );

    let mut state = BossPatternState::default();
    let telegraph = bd1_tick(&cfg, &mut state, &ctx(BossEncounterPhase::Phase2, 0.05));
    assert_eq!(telegraph.telegraph_profile, Some(sweep.clone()));
    assert_eq!((telegraph.telegraph_s, telegraph.strike_s), (0.6, 0.35));
    for _ in 0..12 {
        bd1_tick(&cfg, &mut state, &ctx(BossEncounterPhase::Phase2, 0.05));
    }
    let strike = state.attack_intent.clone();
    assert_eq!(strike.active_profile, Some(sweep), "0.65 s in, the strike step runs");
    assert_eq!(
        (strike.telegraph_s, strike.strike_s),
        (0.6, 0.35),
        "the strike step names the beat its telegraph started"
    );
}

/// Every move of one profile resolves to that profile.
#[test]
fn a_beat_move_id_resolves_to_its_profile() {
    for profile in [
        BossAttackProfile::Strike("side_sweep".to_string()),
        BossAttackProfile::Special("wolf_rake".to_string()),
    ] {
        assert_eq!(BossAttackProfile::from_move_id(&beat_move_id(&profile, 0.6, 0.35)), profile);
    }
}

/// A boss runs no pattern in its intro or its transition: its encounter and
/// its conductor own those beats. So a profile that authors one is refused
/// when it is read, and is not kept as data that decides nothing.
#[test]
fn a_scripted_pattern_refuses_an_intro_or_a_transition() {
    let read = |fields: &str| ron::from_str::<BossAttackPattern>(&format!("Scripted({fields})"));
    let fight = "phase1: (steps: [Rest(duration: 1.0)]), phase2: (steps: []), enrage: (steps: [])";
    let pattern = read(fight).unwrap_or_else(|error| panic!("the premise: a fight reads ({error})"));
    for extra in ["intro: (steps: [Rest(duration: 1.0)])", "transition: (steps: [Rest(duration: 1.0)])"] {
        assert!(read(&format!("{extra}, {fight}")).is_err(), "`{extra}` was read and kept");
    }
    use BossEncounterPhase::*;
    for phase in [Phase1, Phase2, Enrage] {
        assert!(pattern.pattern_for(phase).is_some(), "{phase:?} has no pattern");
    }
    for phase in [Dormant, Intro, Transition, Stagger, Death] {
        assert!(pattern.pattern_for(phase).is_none(), "{phase:?} runs a pattern");
    }
}
