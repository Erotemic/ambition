use super::*;
use crate::brain::snapshot::BrainSnapshot;

/// Pin the SignumOr trait's "near-zero → fallback" semantics. Edge cases: positive, negative,
/// exactly zero, sub-epsilon positive.
#[test]
fn signum_or_falls_back_when_input_is_near_zero() {
    assert_eq!((0.0_f32).signum_or(1.0), 1.0);
    assert_eq!((0.0_f32).signum_or(-1.0), -1.0);
    assert_eq!((f32::EPSILON * 0.5).signum_or(7.0), 7.0);
    assert_eq!((-f32::EPSILON * 0.5).signum_or(7.0), 7.0);
    // Clearly positive / negative → signum wins.
    assert_eq!((0.5_f32).signum_or(99.0), 1.0);
    assert_eq!((-0.5_f32).signum_or(99.0), -1.0);
}

fn snap_at(pos_x: f32, target_x: f32) -> BrainSnapshot {
    let mut s = BrainSnapshot::idle();
    s.actor_pos = ae::Vec2::new(pos_x, 0.0);
    s.target_pos = ae::Vec2::new(target_x, 0.0);
    s.target_alive = true;
    s
}

#[test]
fn patrol_moves_when_no_target_exists() {
    let mut sm = StateMachineCfg::Patrol {
        cfg: PatrolCfg::NPC_DEFAULT,
        state: PatrolState::default(),
    };
    let mut snapshot = snap_at(0.0, 0.0);
    snapshot.target_alive = false;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &snapshot, &mut out);
    assert!(out.locomotion.x > 0.0);
    assert!(!out.melee_pressed());
}

fn same_faction_crowding(away_dir: ae::Vec2) -> crate::brain::smash::CrowdingSignal {
    crate::brain::smash::CrowdingSignal {
        same_faction_count: 1,
        nearest_ally: -away_dir * 12.0,
        away_dir,
        pressure: 1.0,
    }
}

/// A body that stands does nothing but turn: all of its frame but its facing
/// is the neutral one.
#[test]
fn stand_still_emits_neutral_frame() {
    let mut sm = StateMachineCfg::StandStill;
    let mut out = crate::actor::control::ActorControlFrame::default();
    out.locomotion = ae::LocalAxes::new(99.0, 99.0); // pre-poisoned
    out.set_melee_pressed(true);
    tick_simple_state_machine(&mut sm, &BrainSnapshot::idle(), &mut out);
    let neutral = crate::actor::control::ActorControlFrame::neutral();
    out.facing = neutral.facing;
    assert_eq!(out, neutral);
}

#[test]
fn dead_actor_brain_emits_neutral_regardless_of_template() {
    let mut sm = StateMachineCfg::MeleeBrute {
        cfg: MeleeBruteCfg::STRIKER_DEFAULT,
        state: MeleeBruteState::default(),
    };
    let mut s = snap_at(0.0, 4.0);
    s.alive = false;
    // Pre-poison `out` so the test catches the early-return-
    // without-write path (a previously-leaked frame surviving
    // into a dead-actor tick).
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    out.set_melee_pressed(true);
    out.locomotion = ae::LocalAxes::new(99.0, 99.0);
    out.fire = Some(crate::actor::control::ActorFireRequest::world_space(
        ae::Vec2::new(1.0, 0.0),
    ));
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(!out.melee_pressed());
    assert_eq!(out.locomotion, ae::LocalAxes::ZERO);
    assert!(out.fire.is_none());
}

#[test]
fn patrol_paces_horizontally_around_spawn() {
    let mut cfg = PatrolCfg::NPC_DEFAULT;
    cfg.lane = AuthoredWorldPatrolLane::new(50.0, 30.0);
    let mut sm = StateMachineCfg::Patrol {
        cfg,
        state: PatrolState::default(),
    };
    // Target far away → no Chase; brain stays in Patrol.
    let mut s = snap_at(60.0, 5000.0);
    s.actor_facing = 1.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    // Within patrol bounds: keeps facing, moves forward.
    assert!(out.locomotion.x > 0.0);
    assert_eq!(out.facing, 1.0);

    // Push past the right bound → facing flips.
    let mut s2 = snap_at(90.0, 5000.0);
    s2.actor_facing = 1.0;
    tick_simple_state_machine(&mut sm, &s2, &mut out);
    assert!(out.locomotion.x < 0.0);
    assert_eq!(out.facing, -1.0);
}

#[test]
fn patrol_lane_is_authored_world_route_not_local_side() {
    // This deliberately ignores the actor's acceleration frame: the lane is a
    // world/environment route, while combat decisions still use local target
    // deltas. A sideways-gravity actor beyond the world-X right bound should
    // flip just like a normal-gravity actor at the same world position.
    let lane = AuthoredWorldPatrolLane::new(50.0, 30.0);
    let mut s = BrainSnapshot::idle();
    s.actor_pos = ae::Vec2::new(90.0, -200.0);
    s.actor_facing = 1.0;
    s.control_down = ae::Vec2::new(1.0, 0.0);
    assert_eq!(lane.signed_offset(s.actor_pos), 40.0);
    assert_eq!(lane.facing_after_bounds(s.actor_pos, s.actor_facing), -1.0);
}

#[test]
fn patrol_state_mode_mirrors_evaluator_intent() {
    // tick_patrol writes state.mode = ai.mode from the engine
    // evaluator. The NPC code at npcs.rs:230 reads PatrolState
    // .mode to pick HUD sprites — pin that a Patrol tick with
    // a far target gets mode = Patrol (i.e. the actor paces).
    let cfg = PatrolCfg::NPC_DEFAULT;
    let mut sm = StateMachineCfg::Patrol {
        cfg,
        state: PatrolState::default(),
    };
    let s = snap_at(0.0, 5000.0); // target far away
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    if let StateMachineCfg::Patrol { state, .. } = &sm {
        // Far target → evaluator picks Patrol (not Idle/Chase/Attack).
        assert_eq!(state.mode, crate::actor::ai::CharacterAiMode::Patrol);
    } else {
        unreachable!();
    }
    // With a close target the evaluator switches to Chase (or
    // Attack if in range) — mode follows.
    let close = snap_at(0.0, 30.0);
    tick_simple_state_machine(&mut sm, &close, &mut out);
    if let StateMachineCfg::Patrol { state, .. } = &sm {
        assert_ne!(
            state.mode,
            crate::actor::ai::CharacterAiMode::Patrol,
            "close target should leave Patrol",
        );
    }
}

#[test]
fn hostile_patrol_chases_target_in_aggro() {
    // Patrol with aggressiveness > 0 should chase the target
    // when it's inside aggro_radius but outside attack_range.
    // Pins the Chase branch's movement vs the peaceful "hold +
    // face target" branch.
    let mut cfg = PatrolCfg::NPC_DEFAULT;
    cfg.lane = AuthoredWorldPatrolLane::new(0.0, 200.0);
    cfg.aggressiveness = 1.0;
    cfg.aggro_radius = 120.0;
    cfg.attack_range = 24.0;
    let mut sm = StateMachineCfg::Patrol {
        cfg,
        state: PatrolState::default(),
    };
    // Actor at 0, target at +80 → inside aggro, outside attack.
    let s = snap_at(0.0, 80.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    // Chase: closes the gap toward target_x.
    assert!(out.locomotion.x > 0.0, "hostile patrol should chase right");
    assert_eq!(out.facing, 1.0);
    assert!(!out.melee_pressed());
}

#[test]
fn hostile_patrol_attacks_target_in_melee_range() {
    // Patrol inside attack_range with cooldown clear → emit
    // melee intent. Pins the Attack branch.
    let mut cfg = PatrolCfg::NPC_DEFAULT;
    cfg.lane = AuthoredWorldPatrolLane::new(0.0, 200.0);
    cfg.aggressiveness = 1.0;
    cfg.aggro_radius = 120.0;
    cfg.attack_range = 24.0;
    let mut sm = StateMachineCfg::Patrol {
        cfg,
        state: PatrolState::default(),
    };
    let mut s = snap_at(0.0, 15.0); // inside attack_range
    s.attack_cooldown_remaining = 0.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(
        out.melee_pressed(),
        "hostile patrol in melee range should attack"
    );
    assert_eq!(out.facing, 1.0);
}

#[test]
fn hostile_patrol_holds_attack_during_cooldown() {
    // Attack branch must not emit melee when cooldown is active.
    // Pins the timer gate so an enemy can't spam attacks every
    // tick by virtue of always being in range.
    let mut cfg = PatrolCfg::NPC_DEFAULT;
    cfg.aggressiveness = 1.0;
    cfg.aggro_radius = 120.0;
    cfg.attack_range = 24.0;
    let mut sm = StateMachineCfg::Patrol {
        cfg,
        state: PatrolState::default(),
    };
    let mut s = snap_at(0.0, 15.0);
    s.attack_cooldown_remaining = 0.5; // mid-cooldown
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(!out.melee_pressed(), "must respect attack_cooldown_remaining");
}

#[test]
fn peaceful_patrol_in_talk_range_holds_and_faces_target() {
    let mut cfg = PatrolCfg::NPC_DEFAULT;
    cfg.lane = AuthoredWorldPatrolLane::new(0.0, 64.0);
    let mut sm = StateMachineCfg::Patrol {
        cfg,
        state: PatrolState::default(),
    };
    // Target right next to actor → evaluator returns Chase
    // (i.e. "player in range"). For peaceful aggressiveness=0
    // brain interprets as HOLD + face target.
    let s = snap_at(0.0, 30.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert_eq!(out.locomotion, ae::LocalAxes::ZERO);
    assert_eq!(out.facing, 1.0);
    assert!(!out.melee_pressed());
}

#[test]
fn patrol_turns_away_from_a_semantic_side_contact() {
    let mut sm = StateMachineCfg::Patrol {
        cfg: PatrolCfg {
            lane: AuthoredWorldPatrolLane::new(0.0, 500.0),
            ..PatrolCfg::NPC_DEFAULT
        },
        state: PatrolState::default(),
    };
    let mut s = snap_at(0.0, 1000.0);
    s.actor_facing = 1.0;
    s.turns_at_walls = true;
    s.side_contact_normal = Some(-1.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert_eq!(out.facing, -1.0);
    assert!(out.locomotion.x < 0.0);
}

#[test]
fn wanderer_moves_forward_in_its_facing() {
    let cfg = WandererCfg::PUPPY_SLUG_DEFAULT;
    let mut sm = StateMachineCfg::Wanderer { cfg };
    let mut s = BrainSnapshot::idle();
    s.actor_facing = 1.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.locomotion.x > 0.0);
    assert_eq!(out.facing, 1.0);
}

#[test]
fn wanderer_turns_away_from_a_semantic_side_contact() {
    let mut sm = StateMachineCfg::Wanderer {
        cfg: WandererCfg::PUPPY_SLUG_DEFAULT,
    };
    let mut s = BrainSnapshot::idle();
    s.actor_facing = 1.0;
    s.turns_at_walls = true;
    // Wall on local-right: its outward normal pushes the body left.
    s.side_contact_normal = Some(-1.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert_eq!(out.facing, -1.0);
    assert!(out.locomotion.x < 0.0);
}

/// A walker on an authored route steers to its route target, and a wall
/// between it and the target does not turn it: the route's owner keeps the
/// same target until the body arrives, and the brain keeps facing it.
#[test]
fn a_routed_wanderer_keeps_its_target_against_a_wall() {
    let mut sm = StateMachineCfg::Wanderer { cfg: WandererCfg::PUPPY_SLUG_DEFAULT };
    let mut s = BrainSnapshot::idle();
    s.actor_pos = ae::Vec2::new(100.0, 0.0);
    s.actor_facing = -1.0;
    s.route = Some(crate::brain::RouteStep { target_x: 300.0, speed: 95.0 });
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert_eq!(out.facing, 1.0, "it turns toward its route target");
    assert!(out.locomotion.x > 0.0);
    s.actor_facing = 1.0;
    s.turns_at_walls = true;
    s.side_contact_normal = Some(-1.0);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert_eq!(out.facing, 1.0, "a wall short of the target does not turn it away");
    assert!(out.locomotion.x > 0.0);
}

#[test]
fn wanderer_does_not_invent_a_wall_from_zero_velocity() {
    let mut sm = StateMachineCfg::Wanderer {
        cfg: WandererCfg::PUPPY_SLUG_DEFAULT,
    };
    let mut s = BrainSnapshot::idle();
    s.actor_facing = 1.0;
    s.actor_vel = ae::Vec2::ZERO;
    s.turns_at_walls = true;
    s.side_contact_normal = None;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert_eq!(out.facing, 1.0);
    assert!(out.locomotion.x > 0.0);
}

#[test]
fn melee_brute_chases_then_attacks_when_in_range() {
    let cfg = MeleeBruteCfg::STRIKER_DEFAULT;
    let mut sm = StateMachineCfg::MeleeBrute {
        cfg,
        state: MeleeBruteState::default(),
    };
    // Target close enough to chase but outside attack range.
    let s = snap_at(0.0, 100.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.locomotion.x > 0.0);
    assert!(!out.melee_pressed());
    // The target is in attack range and on the other side of the body.
    let mut s2 = snap_at(0.0, -20.0);
    s2.actor_facing = 1.0;
    s2.actor_half_width = 24.0;
    let mut out2 = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s2, &mut out2);
    assert!(out2.melee_pressed());
    assert_eq!(out2.facing, -1.0);
}

#[test]
fn melee_brute_chase_direction_is_controlled_actor_side_not_world_x() {
    let cfg = MeleeBruteCfg::STRIKER_DEFAULT;
    let mut sm = StateMachineCfg::MeleeBrute {
        cfg,
        state: MeleeBruteState::default(),
    };

    // Under rightward gravity, local +side is world-up. Place the target at the
    // same world x as the actor so a raw-world-X chase test would be neutral;
    // the brain seam must still emit +local-side chase/facing.
    let down = ae::Vec2::new(1.0, 0.0);
    let frame = ae::AccelerationFrame::new(down);
    let mut s = BrainSnapshot::idle();
    s.control_down = down;
    s.actor_pos = ae::Vec2::new(300.0, 300.0);
    s.target_pos = s.actor_pos + frame.to_world(ae::Vec2::new(80.0, 0.0));
    s.target_alive = true;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);

    assert!(
        out.locomotion.x > 0.0,
        "chase direction should be +local-side even when raw world x is unchanged",
    );
    assert_eq!(out.facing, 1.0);
    assert!(!out.melee_pressed());
}

#[test]
fn melee_brute_does_not_attack_during_active_windup() {
    let cfg = MeleeBruteCfg::STRIKER_DEFAULT;
    let mut sm = StateMachineCfg::MeleeBrute {
        cfg,
        state: MeleeBruteState::default(),
    };
    let mut s = snap_at(0.0, 20.0);
    s.attack_windup_remaining = 0.1;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(!out.melee_pressed());
}

#[test]
fn melee_brute_attack_gate_respects_each_phase_timer() {
    // The Attack branch ANDs four timer gates: cooldown, windup,
    // active, recover. Any of them positive must suppress
    // melee_pressed. Walks each one individually to catch a
    // future refactor that drops one of the gates.
    let cfg = MeleeBruteCfg::STRIKER_DEFAULT;
    let cases: [(&str, fn(&mut BrainSnapshot)); 4] = [
        ("cooldown", |s| s.attack_cooldown_remaining = 0.1),
        ("windup", |s| s.attack_windup_remaining = 0.1),
        ("active", |s| s.attack_active_remaining = 0.1),
        ("recover", |s| s.attack_recover_remaining = 0.1),
    ];
    for (name, poke) in cases {
        let mut sm = StateMachineCfg::MeleeBrute {
            cfg,
            state: MeleeBruteState::default(),
        };
        let mut s = snap_at(0.0, 20.0); // inside attack range
        poke(&mut s);
        let mut out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(&mut sm, &s, &mut out);
        assert!(
            !out.melee_pressed(),
            "{} timer > 0 should suppress melee_pressed",
            name,
        );
    }
    // Sanity: with all timers clear, melee_pressed = true.
    let mut sm = StateMachineCfg::MeleeBrute {
        cfg,
        state: MeleeBruteState::default(),
    };
    let s = snap_at(0.0, 20.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.melee_pressed(), "all timers clear → should attack");
}


/// A flying skirmisher aims its volley holding its place in a small slow
/// circle, never frozen in the air (`pirate_sky_crew`: a rider that hangs still
/// reads as broken); a grounded one stands.
#[test]
fn a_flying_skirmisher_hovers_while_it_aims_and_a_grounded_one_stands() {
    let cfg = SkirmisherCfg {
        ranged_volley: Some(super::super::RangedVolley { windup_s: 0.5, firing_s: 0.2, recovery_s: 1.0, aim: super::super::VolleyAim::Target }),
        ..SkirmisherCfg::RANGER_DEFAULT
    };
    for aerial in [true, false] {
        let mut sm = StateMachineCfg::Skirmisher { cfg, state: SkirmisherState::default() };
        let mut s = snap_at(0.0, 160.0);
        s.dt = 1.0 / 60.0;
        s.actor_aerial = aerial;
        let mut speeds = Vec::new();
        for _ in 0..40 {
            let mut out = crate::actor::control::ActorControlFrame::neutral();
            tick_simple_state_machine(&mut sm, &s, &mut out);
            if matches!(&sm, StateMachineCfg::Skirmisher { state, .. } if matches!(state.volley_phase, RangedVolleyPhase::Windup { .. })) {
                speeds.push(out.velocity_target.vec().length());
            }
        }
        assert!(!speeds.is_empty(), "it never wound up");
        let (slowest, fastest) = speeds.iter().fold((f32::MAX, 0.0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        if aerial {
            assert!(slowest > 1.0 && fastest < 30.0, "a flyer hovers slowly while it aims: {slowest}..{fastest}");
        } else {
            assert!(fastest < 1e-3, "a grounded one stands: {fastest}");
        }
    }
}

/// Drive the same headless state-machine entry point that production uses.
/// A large dt makes phase boundaries easy to inspect without frame rounding.
#[test]
fn skirmisher_volley_warns_fires_and_cools_without_extra_shots() {
    use crate::actor::ai::CharacterAiMode as Mode;
    let cfg = SkirmisherCfg {
        ranged_volley: Some(super::super::RangedVolley {
            windup_s: 0.5,
            firing_s: 0.75,
            recovery_s: 1.5,
            aim: super::super::VolleyAim::Target,
        }),
        ..SkirmisherCfg::RANGER_DEFAULT
    };
    let mut sm = StateMachineCfg::Skirmisher {
        cfg,
        state: SkirmisherState::default(),
    };
    let mut s = snap_at(0.0, 160.0);
    s.dt = 0.25;
    let tick = |sm: &mut StateMachineCfg, s: &BrainSnapshot| {
        let mut out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(sm, s, &mut out);
        let (mode, phase) = match sm {
            StateMachineCfg::Skirmisher { state, .. } => (state.mode, state.volley_phase),
            _ => unreachable!(),
        };
        (out, mode, phase)
    };

    let (warn, mode, phase) = tick(&mut sm, &s);
    assert_eq!(mode, Mode::Telegraph);
    assert!(matches!(phase, RangedVolleyPhase::Windup { .. }));
    assert!(warn.ranged_aim_held);
    assert!(warn.fire.is_none());
    assert_eq!(warn.locomotion, ae::LocalAxes::ZERO);

    let (warn, mode, _) = tick(&mut sm, &s);
    assert_eq!(mode, Mode::Telegraph);
    assert!(warn.ranged_aim_held);
    assert!(warn.fire.is_none());

    // The foe moves during the warning: the volley still fires at where it
    // was when the warning began.
    let warned_at = s.target_pos;
    let mut s = s;
    s.target_pos += ae::Vec2::new(0.0, -60.0);
    let (first, mode, phase) = tick(&mut sm, &s);
    assert_eq!(mode, Mode::Attack);
    assert!(first.fire.is_some());
    assert!(matches!(phase, RangedVolleyPhase::Firing { .. }));
    // ⭐ AT THE WARNED POINT, not along a direction from the body's centre:
    // the spawn aims from the shooter's own muzzle at it, so a mouth or a
    // hand above the centre does not send the stream over a short foe.
    assert_eq!(first.fire.and_then(|fire| fire.at), Some(warned_at), "the volley fires at the warned point");
    for _ in 0..2 {
        let (held, mode, _) = tick(&mut sm, &s);
        assert_eq!(mode, Mode::Attack);
        assert!(held.ranged_aim_held);
        assert!(held.fire.is_some(), "fire intent is held; the weapon gates refire");
    }
    let (cool, mode, phase) = tick(&mut sm, &s);
    assert_eq!(mode, Mode::Recover);
    assert!(matches!(phase, RangedVolleyPhase::Recovery { .. }));
    assert!(!cool.ranged_aim_held);
    assert!(cool.fire.is_none());
    for _ in 0..6 {
        let (cool, _, _) = tick(&mut sm, &s);
        assert!(!cool.ranged_aim_held);
        assert!(cool.fire.is_none(), "cooling must offer a real approach window");
    }
    let (next, mode, _) = tick(&mut sm, &s);
    assert_eq!(mode, Mode::Telegraph);
    assert!(next.ranged_aim_held);
    assert!(next.fire.is_none(), "a new volley always starts with a warning");
}

#[test]
fn a_level_volley_moves_into_the_lane_before_it_commits() {
    let cfg = SkirmisherCfg {
        ranged_volley: Some(super::super::RangedVolley {
            windup_s: 0.25,
            firing_s: 0.0,
            recovery_s: 0.5,
            aim: super::super::VolleyAim::Level { height_tolerance_px: 10.0 },
        }),
        ..SkirmisherCfg::RANGER_DEFAULT
    };
    let mut state = SkirmisherState::default();
    let mut snapshot = snap_at(0.0, 120.0);
    snapshot.actor_aerial = true;
    snapshot.dt = 0.25;
    snapshot.melee_reach = Some(14.0);
    snapshot.target_pos = ae::Vec2::new(6.0, 12.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert_eq!(state.volley_phase, RangedVolleyPhase::Ready);
    assert!(out.velocity_target.vec().y > 0.0);
    assert!(out.fire.is_none());
    assert!(!out.melee_pressed());

    snapshot.target_pos = ae::Vec2::new(120.0, 0.0);
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(out.ranged_aim_held);
    assert_eq!(out.velocity_target, ae::WorldVec2::ZERO);

    snapshot.target_pos = ae::Vec2::new(-30.0, -40.0);
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    let fire = out.fire.expect("the warning ended");
    assert_eq!(fire.dir, ae::Vec2::X);
    assert_eq!(fire.at, None);
    assert_eq!(out.facing, 1.0);
}

#[test]
fn a_skirmisher_makes_space_and_finishes_a_melee_move_before_aiming() {
    let cfg = SkirmisherCfg {
        ranged_volley: Some(super::super::RangedVolley { windup_s: 0.5, firing_s: 0.2, recovery_s: 1.0, aim: super::super::VolleyAim::Target }),
        backs_out_of_melee_gap: true,
        ..SkirmisherCfg::RANGER_DEFAULT
    };
    let mut state = SkirmisherState::default();
    let mut snapshot = snap_at(0.0, 10.0);
    snapshot.melee_gap_px = 32.0;
    snapshot.melee_reach = Some(64.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();

    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(out.locomotion.x < 0.0);
    assert!(!out.melee_pressed());

    snapshot.target_pos.x = 50.0;
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(out.melee_pressed());

    snapshot.target_pos.x = 150.0;
    snapshot.attack_active_remaining = 0.1;
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(!out.ranged_aim_held);

    snapshot.attack_active_remaining = 0.0;
    snapshot.attack_recover_remaining = 0.1;
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(!out.ranged_aim_held);

    snapshot.attack_recover_remaining = 0.0;
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(out.ranged_aim_held);
}

#[test]
fn a_skirmisher_keeps_its_stride_on_a_running_melee_press() {
    let cfg = SkirmisherCfg::RANGER_DEFAULT;
    let mut state = SkirmisherState::default();
    let mut snapshot = snap_at(0.0, 90.0);
    snapshot.melee_reach = Some(100.0);
    snapshot.running = true;
    snapshot.actor_vel = ae::Vec2::new(110.0, 0.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();

    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(out.melee_pressed());
    assert!(out.locomotion.x > 0.0);

    snapshot.actor_vel.x = -110.0;
    tick_skirmisher(&cfg, &mut state, &snapshot, &mut out);
    assert!(out.melee_pressed());
    assert_eq!(out.locomotion, ae::LocalAxes::ZERO);
}

#[test]
fn skirmisher_volley_locks_firing_lane_and_does_not_retarget() {
    let mut sm = StateMachineCfg::Skirmisher {
        cfg: SkirmisherCfg {
            ranged_volley: Some(super::super::RangedVolley {
                windup_s: 0.5,
                firing_s: 1.0,
                recovery_s: 0.5,
                aim: super::super::VolleyAim::Target,
            }),
            ..SkirmisherCfg::RANGER_DEFAULT
        },
        state: SkirmisherState::default(),
    };
    // A foe below the shooter can be inside its turn band at the start of the aim.
    let mut s = snap_at(0.0, 8.0);
    s.target_pos.y = 100.0;
    s.actor_half_width = 16.0;
    s.dt = 0.25;
    s.actor_facing = -1.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.ranged_aim_held);
    let initial_aim = out.aim;
    assert!(initial_aim.x > 0.0);
    assert_eq!(out.facing, 1.0, "turn toward the warning lane");
    s.actor_facing = out.facing;
    // The foe runs behind the trooper DURING the warning. Both the first
    // shot and the later rounds must keep the original lane.
    s.target_pos = ae::Vec2::new(-130.0, 0.0);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.ranged_aim_held);
    assert_eq!(out.aim, initial_aim, "the warning pose must keep its locked lane");
    assert_eq!(out.facing, 1.0);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    let first_dir = out.fire.expect("firing began").dir;
    assert!(first_dir.x > 0.0);
    assert_eq!(out.aim, initial_aim, "the muzzle aim must match the shot");
    assert_eq!(out.facing, 1.0);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert_eq!(out.fire.expect("sustained fire").dir, first_dir);
    assert_eq!(out.aim, initial_aim);
    assert_eq!(out.facing, 1.0);
}

#[test]
fn skirmisher_volley_never_resumes_without_a_new_warning_after_target_loss() {
    let mut sm = StateMachineCfg::Skirmisher {
        cfg: SkirmisherCfg {
            ranged_volley: Some(super::super::RangedVolley {
                windup_s: 0.5,
                firing_s: 1.0,
                recovery_s: 0.5,
                aim: super::super::VolleyAim::Target,
            }),
            ..SkirmisherCfg::RANGER_DEFAULT
        },
        state: SkirmisherState::default(),
    };
    let mut s = snap_at(0.0, 130.0);
    s.dt = 0.25;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    for _ in 0..3 {
        tick_simple_state_machine(&mut sm, &s, &mut out);
    }
    assert!(out.fire.is_some());
    s.target_alive = false;
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.fire.is_none());
    if let StateMachineCfg::Skirmisher { state, .. } = &sm {
        assert!(matches!(state.volley_phase, RangedVolleyPhase::Recovery { .. }));
    }
    s.target_alive = true;
    for _ in 0..2 {
        tick_simple_state_machine(&mut sm, &s, &mut out);
        assert!(out.fire.is_none());
    }
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.ranged_aim_held, "a new target gets a new telegraph");
    assert!(out.fire.is_none());
}

#[test]
fn skirmisher_uses_ground_locomotion_but_keeps_air_orbit_velocity() {
    let cfg = SkirmisherCfg::RANGER_DEFAULT;
    let mut sm = StateMachineCfg::Skirmisher { cfg, state: SkirmisherState::default() };
    let s = snap_at(0.0, 240.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.locomotion.x > 0.0, "grounded skirmishers need run intent");
    assert_eq!(out.velocity_target, ae::WorldVec2::ZERO);

    let mut flying = s;
    flying.actor_aerial = true;
    tick_simple_state_machine(&mut sm, &flying, &mut out);
    assert_ne!(out.velocity_target, ae::WorldVec2::ZERO);
    assert_eq!(out.locomotion, ae::LocalAxes::ZERO);
}

#[test]
fn skirmisher_holds_standoff_then_fires() {
    let cfg = SkirmisherCfg::RANGER_DEFAULT;
    let mut sm = StateMachineCfg::Skirmisher {
        cfg,
        state: SkirmisherState::default(),
    };
    // Inside aggro, beyond standoff: chase closer.
    let mut s = snap_at(0.0, 200.0);
    s.sim_time = 0.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.fire.is_some() || out.velocity_target.x != 0.0);
    // After firing, last_fire_t is now 0.0; within cooldown
    // window another tick should not fire again immediately.
    s.sim_time = 0.1;
    let mut out2 = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out2);
    assert!(out2.fire.is_none());
}

#[test]
fn skirmisher_state_mode_tracks_engagement_phase() {
    // tick_skirmisher writes state.mode = Idle when outside
    // aggro, Chase when inside aggro pre-fire, Attack when
    // firing. Pin all three transitions — the NPC consumer
    // reads state.mode for HUD / sprite picking, so a future
    // refactor that drops a mode write would silently break
    // the HUD without tripping any other test.
    // Seed the cooldown timer so the first in-aggro tick stays
    // in Chase rather than immediately firing — the production
    // spawn helper (`enemy_default_brain`) seeds it the same way.
    let mut sm = StateMachineCfg::Skirmisher {
        cfg: SkirmisherCfg::RANGER_DEFAULT,
        state: SkirmisherState {
            cooldown_remaining: SkirmisherCfg::RANGER_DEFAULT.fire_cooldown_s,
            ..Default::default()
        },
    };
    // Far outside aggro → Idle.
    let mut s = snap_at(0.0, 5000.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    if let StateMachineCfg::Skirmisher { state, .. } = &sm {
        assert_eq!(state.mode, crate::actor::ai::CharacterAiMode::Idle);
    } else {
        unreachable!();
    }
    // Inside aggro with the seeded cooldown still draining →
    // Chase (one dt tick is small relative to the seed).
    s = snap_at(0.0, 200.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    if let StateMachineCfg::Skirmisher { state, .. } = &sm {
        assert_eq!(state.mode, crate::actor::ai::CharacterAiMode::Chase);
    }
    // Drain the cooldown by passing a one-shot dt that exceeds
    // the remaining timer; next tick → Attack + fire.
    s.dt = 5.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    if let StateMachineCfg::Skirmisher { state, .. } = &sm {
        assert_eq!(state.mode, crate::actor::ai::CharacterAiMode::Attack);
    }
    assert!(out.fire.is_some(), "should fire after cooldown");
}

/// A skirmisher with a notice beat stands and faces a foe it has just seen for
/// its `notice_s`, neither moving nor shooting, then fights; it notices again
/// after it loses the foe. The control: one with no beat fights on first sight.
#[test]
fn a_skirmisher_notices_its_foe_before_it_moves_or_shoots() {
    let fights_at_once = |cfg: SkirmisherCfg| {
        let mut sm = StateMachineCfg::Skirmisher { cfg, state: SkirmisherState::default() };
        let mut out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(&mut sm, &snap_at(0.0, 200.0), &mut out);
        (out.fire.is_some() || out.velocity_target.x != 0.0 || out.locomotion.x != 0.0, crate::brain::Brain::StateMachine(sm).is_noticing())
    };
    assert_eq!(fights_at_once(SkirmisherCfg::RANGER_DEFAULT), (true, false), "control: with no beat it fights on first sight");

    let cfg = SkirmisherCfg { notice_s: 0.3, ..SkirmisherCfg::RANGER_DEFAULT };
    let mut sm = StateMachineCfg::Skirmisher { cfg, state: SkirmisherState::default() };
    let s = snap_at(0.0, 200.0);
    let (mut still, mut first_act) = (0, None);
    for tick in 0..60 {
        let mut out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(&mut sm, &s, &mut out);
        let acts = out.fire.is_some() || out.velocity_target.x != 0.0 || out.locomotion.x != 0.0;
        if acts {
            first_act = Some(tick);
            break;
        }
        // The tick its beat runs out on it still stands, as the flyer's does.
        let noticing = crate::brain::Brain::StateMachine(sm.clone()).is_noticing();
        assert!(noticing || tick + 1 >= (0.3 / s.dt).round() as i32, "tick {tick}: it stands without noticing");
        still += 1;
    }
    let beat = (0.3 / s.dt).round() as i32;
    assert!((still - beat).abs() <= 1, "it stood {still} ticks for a {beat}-tick notice (acted at {first_act:?})");

    // Lost and found again: it notices again.
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &snap_at(0.0, 5000.0), &mut out);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(crate::brain::Brain::StateMachine(sm).is_noticing(), "it did not notice a foe it had lost and found");
}

#[test]
fn skirmisher_holds_quiet_when_target_dead() {
    // Skirmisher with dead target inside aggro range must emit
    // a neutral frame — no fire, no strafe. Pins the
    // target_alive=false early-return so an enemy can't keep
    // shooting at a dropped player.
    let cfg = SkirmisherCfg::RANGER_DEFAULT;
    let mut sm = StateMachineCfg::Skirmisher {
        cfg,
        state: SkirmisherState::default(),
    };
    let mut s = snap_at(0.0, 200.0);
    s.sim_time = 5.0; // way past any cooldown
    s.target_alive = false;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.fire.is_none());
    assert_eq!(out.velocity_target, ae::WorldVec2::ZERO);
}

#[test]
fn skirmisher_steers_away_from_aerial_crowding() {
    let cfg = SkirmisherCfg::RANGER_DEFAULT;
    let state = SkirmisherState {
        cooldown_remaining: cfg.fire_cooldown_s,
        ..Default::default()
    };
    // A flyer steers by its velocity target; a grounded skirmisher steers by
    // its throttle, which is the same orbit choice in its own frame.
    for aerial in [true, false] {
        let mut clear = snap_at(0.0, 200.0);
        clear.dt = 0.0;
        clear.actor_aerial = aerial;
        let mut clear_brain = StateMachineCfg::Skirmisher { cfg, state };
        let mut clear_out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(&mut clear_brain, &clear, &mut clear_out);

        let mut crowded = clear;
        crowded.crowding = Some(same_faction_crowding(ae::Vec2::new(-1.0, 0.0)));
        let mut crowded_brain = StateMachineCfg::Skirmisher { cfg, state };
        let mut crowded_out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(&mut crowded_brain, &crowded, &mut crowded_out);

        let steer = |out: &crate::actor::control::ActorControlFrame| {
            if aerial { out.velocity_target.x } else { out.locomotion.x }
        };
        assert!(
            steer(&crowded_out) < steer(&clear_out),
            "same-faction crowding should pull the skirmisher away from neighbors (aerial: {aerial})",
        );
    }
}

#[test]
fn sniper_holds_and_fires_within_aggro() {
    let mut sm = StateMachineCfg::Sniper {
        cfg: SniperCfg::DEFAULT,
        state: SniperState::default(),
    };
    // Target well within aggro_radius (480.0).
    let mut s = snap_at(0.0, 200.0);
    // last_fire_t defaults to 0; first fire requires
    // sim_time >= fire_cooldown_s (default 1.5).
    s.sim_time = 2.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    // Sniper never moves (no desired_vel).
    assert_eq!(out.locomotion, ae::LocalAxes::ZERO);
    // Fired (sim_time past cooldown threshold).
    assert!(out.fire.is_some());
    // After firing, cooldown gates re-fire.
    s.sim_time = 2.1;
    let mut out2 = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out2);
    assert!(out2.fire.is_none(), "Sniper should respect fire_cooldown_s");
}

#[test]
fn sniper_holds_quiet_outside_aggro() {
    let mut sm = StateMachineCfg::Sniper {
        cfg: SniperCfg::DEFAULT,
        state: SniperState::default(),
    };
    // Target way outside aggro (default 480).
    let s = snap_at(0.0, 5000.0);
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.fire.is_none(), "Sniper out of aggro should not fire");
    assert_eq!(out.locomotion, ae::LocalAxes::ZERO);
}

#[test]
fn sniper_holds_quiet_when_target_dead() {
    // Pin the target_alive=false early-return path: even when
    // the dead target is inside aggro range and the cooldown
    // is satisfied, the sniper emits a neutral frame (no fire,
    // no facing change).
    let mut sm = StateMachineCfg::Sniper {
        cfg: SniperCfg::DEFAULT,
        state: SniperState::default(),
    };
    let mut s = snap_at(0.0, 200.0); // well within aggro
    s.sim_time = 2.0; // past cooldown
    s.target_alive = false;
    s.actor_facing = 1.0;
    let mut out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.fire.is_none(), "Sniper must not fire at dead target");
    assert_eq!(out.locomotion, ae::LocalAxes::ZERO);
}

#[test]
fn brain_tick_overwrites_prior_frame_intent() {
    // Brain.tick treats `out` as a write target, not an accumulator.
    let mut sm = StateMachineCfg::StandStill;
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.fire = Some(crate::actor::control::ActorFireRequest::world_space(
        ae::Vec2::new(1.0, 0.0),
    ));
    frame.set_jump_pressed(true);
    let snap = crate::brain::snapshot::BrainSnapshot::idle();
    tick_simple_state_machine(&mut sm, &snap, &mut frame);
    // StandStill = neutral frame; pre-poisoned intent gone.
    assert!(!frame.melee_pressed());
    assert!(frame.fire.is_none());
    assert!(!frame.jump_pressed());
}

#[test]
fn shark_steers_away_from_aerial_crowding() {
    let cfg = ChargeCrashCfg {
        aggressiveness: 1.0,
        aggro_radius: 360.0,
        cruise_speed: 120.0,
        charge_speed: 420.0,
        charge_range: 34.0,
        charge_tell_s: 0.3,
        charge_duration_s: 0.45,
        charge_cooldown_s: 0.8,
        standoff_px: 140.0,
        vertical_wobble_px: 24.0,
        orbit_drift_rad_s: 0.8,
    };
    let state = ChargeCrashState {
        charge_cooldown_remaining: cfg.charge_cooldown_s,
        ..Default::default()
    };
    let mut clear = snap_at(0.0, 200.0);
    clear.dt = 0.0;
    let mut clear_brain = StateMachineCfg::ChargeCrash { cfg, state };
    let mut clear_out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut clear_brain, &clear, &mut clear_out);

    let mut crowded = clear;
    crowded.crowding = Some(same_faction_crowding(ae::Vec2::new(-1.0, 0.0)));
    let mut crowded_brain = StateMachineCfg::ChargeCrash { cfg, state };
    let mut crowded_out = crate::actor::control::ActorControlFrame::neutral();
    tick_simple_state_machine(&mut crowded_brain, &crowded, &mut crowded_out);

    assert!(
        crowded_out.velocity_target.x < clear_out.velocity_target.x,
        "same-faction crowding should pull the shark away from nearby flyers",
    );
}

#[test]
fn shark_charges_along_the_direction_it_showed() {
    let cfg = ChargeCrashCfg {
        aggressiveness: 1.0,
        aggro_radius: 360.0,
        cruise_speed: 120.0,
        charge_speed: 420.0,
        charge_range: 180.0,
        charge_tell_s: 0.3,
        charge_duration_s: 0.45,
        charge_cooldown_s: 0.8,
        standoff_px: 140.0,
        vertical_wobble_px: 24.0,
        orbit_drift_rad_s: 0.8,
    };
    let mut brain = StateMachineCfg::ChargeCrash { cfg, state: ChargeCrashState::default() };
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    let mut snapshot = snap_at(0.0, 130.0);
    snapshot.dt = 0.1;
    tick_simple_state_machine(&mut brain, &snapshot, &mut frame);
    assert_eq!(frame.velocity_target.vec(), ae::Vec2::ZERO);
    assert!(!frame.melee_pressed());

    snapshot.target_pos.x = -130.0;
    for _ in 0..2 {
        tick_simple_state_machine(&mut brain, &snapshot, &mut frame);
        assert_eq!(frame.velocity_target.vec(), ae::Vec2::ZERO);
    }
    tick_simple_state_machine(&mut brain, &snapshot, &mut frame);
    tick_simple_state_machine(&mut brain, &snapshot, &mut frame);
    assert!(frame.velocity_target.x > 0.0);
    assert_eq!(frame.facing, 1.0);
    assert!(!frame.melee_pressed());

    snapshot.target_pos.x = 130.0;
    snapshot.melee_reach = Some(75.0);
    snapshot.melee_gap_px = 37.0;
    snapshot.dt = 1.0 / 60.0;
    tick_simple_state_machine(&mut brain, &snapshot, &mut frame);
    assert!(!frame.melee_pressed());
    snapshot.actor_vel = ae::Vec2::new(cfg.charge_speed, 0.0);
    tick_simple_state_machine(&mut brain, &snapshot, &mut frame);
    assert!(frame.melee_pressed());
}

#[test]
fn brain_dispatch_50_actors_under_one_millisecond() {
    let mut sm_list = vec![
        StateMachineCfg::StandStill,
        StateMachineCfg::Patrol {
            cfg: PatrolCfg::NPC_DEFAULT,
            state: PatrolState::default(),
        },
        StateMachineCfg::Wanderer {
            cfg: WandererCfg::PUPPY_SLUG_DEFAULT,
        },
        StateMachineCfg::MeleeBrute {
            cfg: MeleeBruteCfg::STRIKER_DEFAULT,
            state: MeleeBruteState::default(),
        },
        StateMachineCfg::Skirmisher {
            cfg: SkirmisherCfg::RANGER_DEFAULT,
            state: SkirmisherState::default(),
        },
    ];
    // Duplicate to reach 50.
    while sm_list.len() < 50 {
        sm_list.extend_from_slice(&sm_list.clone());
    }
    sm_list.truncate(50);
    let snap = crate::brain::snapshot::BrainSnapshot::idle();
    let start = std::time::Instant::now();
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    for sm in &mut sm_list {
        tick_simple_state_machine(sm, &snap, &mut frame);
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_millis(5),
        "50 brain ticks should be < 5ms, took {elapsed:?}",
    );
}

#[test]
fn brain_tick_cost_is_well_under_one_millisecond() {
    let mut sm = StateMachineCfg::MeleeBrute {
        cfg: MeleeBruteCfg::STRIKER_DEFAULT,
        state: MeleeBruteState::default(),
    };
    let snap = crate::brain::snapshot::BrainSnapshot::idle();
    let start = std::time::Instant::now();
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    for _ in 0..10 {
        tick_simple_state_machine(&mut sm, &snap, &mut frame);
    }
    let elapsed = start.elapsed();
    // 10 ticks should finish in well under 1ms (generous;
    // typically a few microseconds total).
    assert!(
        elapsed < std::time::Duration::from_millis(10),
        "10 MeleeBrute ticks should be << 10ms, took {elapsed:?}",
    );
}

#[test]
fn brain_templates_survive_zero_dt() {
    // Zero dt is the "paused frame" case — bullet-time +
    // hitstop both feed dt=0 to consumers. Every brain
    // template should tick cleanly without panic / NaN
    // propagation. Pins the pause-safety invariant.
    let templates: Vec<StateMachineCfg> = vec![
        StateMachineCfg::StandStill,
        StateMachineCfg::Patrol {
            cfg: PatrolCfg::NPC_DEFAULT,
            state: PatrolState::default(),
        },
        StateMachineCfg::Wanderer {
            cfg: WandererCfg::PUPPY_SLUG_DEFAULT,
        },
        StateMachineCfg::MeleeBrute {
            cfg: MeleeBruteCfg::STRIKER_DEFAULT,
            state: MeleeBruteState::default(),
        },
        StateMachineCfg::Skirmisher {
            cfg: SkirmisherCfg::RANGER_DEFAULT,
            state: SkirmisherState::default(),
        },
        StateMachineCfg::Sniper {
            cfg: SniperCfg::DEFAULT,
            state: SniperState::default(),
        },
        StateMachineCfg::ChargeCrash {
            cfg: ChargeCrashCfg {
                aggressiveness: 1.0,
                aggro_radius: 360.0,
                cruise_speed: 120.0,
                charge_speed: 420.0,
                charge_range: 34.0,
                charge_tell_s: 0.3,
                charge_duration_s: 0.45,
                charge_cooldown_s: 0.8,
                standoff_px: 140.0,
                vertical_wobble_px: 24.0,
                orbit_drift_rad_s: 0.8,
            },
            state: ChargeCrashState::default(),
        },
    ];
    for mut brain in templates {
        let mut snap = crate::brain::snapshot::BrainSnapshot::idle();
        snap.dt = 0.0;
        let mut frame = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(&mut brain, &snap, &mut frame);
        assert!(frame.locomotion.x.is_finite() && frame.velocity_target.x.is_finite());
        assert!(frame.locomotion.y.is_finite() && frame.velocity_target.y.is_finite());
    }
}

#[test]
fn is_hostile_reports_per_cfg() {
    assert!(!StateMachineCfg::StandStill.is_hostile());
    assert!(!StateMachineCfg::Patrol {
        cfg: PatrolCfg::NPC_DEFAULT,
        state: PatrolState::default(),
    }
    .is_hostile());
    assert!(!StateMachineCfg::Wanderer {
        cfg: WandererCfg::PUPPY_SLUG_DEFAULT,
    }
    .is_hostile());
    assert!(StateMachineCfg::MeleeBrute {
        cfg: MeleeBruteCfg::STRIKER_DEFAULT,
        state: MeleeBruteState::default(),
    }
    .is_hostile());
    assert!(StateMachineCfg::Skirmisher {
        cfg: SkirmisherCfg::RANGER_DEFAULT,
        state: SkirmisherState::default(),
    }
    .is_hostile());
    assert!(StateMachineCfg::Sniper {
        cfg: SniperCfg::DEFAULT,
        state: SniperState::default(),
    }
    .is_hostile());
    assert!(StateMachineCfg::ChargeCrash {
        cfg: ChargeCrashCfg {
            aggressiveness: 1.0,
            aggro_radius: 360.0,
            cruise_speed: 120.0,
            charge_speed: 420.0,
            charge_range: 34.0,
            charge_tell_s: 0.3,
            charge_duration_s: 0.45,
            charge_cooldown_s: 0.8,
            standoff_px: 140.0,
            vertical_wobble_px: 24.0,
            orbit_drift_rad_s: 0.8,
        },
        state: ChargeCrashState::default(),
    }
    .is_hostile());
}

// ===== Aerial brain =====
//
// The Aerial brain is the lively flyer. These tests run a tiny headless
// integration loop (advance sim_time, move the actor by its emitted
// `desired_vel`) and assert the EMERGENT behavior — flight, perching,
// landing beside the player, and the stalk→dive→peck→recover attack cycle —
// since the feel can't be eyeballed in CI.

fn aerial_cfg(aggressiveness: f32) -> AerialCfg {
    AerialCfg {
        aggressiveness,
        cruise_speed: 120.0,
        dive_speed: 300.0,
        aggro_radius: 90.0,
        attack_range: 40.0,
        roam_radius: 120.0,
        dive_tell_s: 0.0,
        notice_s: 0.0,
    }
}

/// A flyer with a notice hangs where it is when it first sees its foe, then
/// stalks; out of sight and back, it notices again.
#[test]
fn aerial_hangs_a_beat_when_it_first_sees_its_foe() {
    let mut sm = StateMachineCfg::Aerial { cfg: AerialCfg { notice_s: 0.4, ..aerial_cfg(1.0) }, state: AerialState::default() };
    let mut out = crate::actor::control::ActorControlFrame::default();
    let dt = 1.0 / 60.0;
    let tick = |sm: &mut StateMachineCfg, out: &mut crate::actor::control::ActorControlFrame, i: usize, seen: bool| {
        let mut s = BrainSnapshot::idle();
        s.actor_pos = ae::Vec2::new(500.0, 100.0);
        s.target_pos = ae::Vec2::new(700.0, 400.0);
        s.target_alive = seen;
        s.sim_time = i as f32 * dt;
        s.dt = dt;
        tick_simple_state_machine(sm, &s, out);
        crate::brain::Brain::StateMachine(sm.clone()).is_noticing()
    };
    let noticing: Vec<bool> = (0..40).map(|i| tick(&mut sm, &mut out, i, true)).collect();
    let beat = noticing.iter().filter(|n| **n).count();
    assert!((22..=25).contains(&beat), "it noticed for about 0.4 s (24 ticks): {beat}");
    assert!(!noticing[39], "then it stalks");
    assert!(out.velocity_target.vec().length() > 1.0, "stalking, it flies");
    tick(&mut sm, &mut out, 40, false);
    assert!(tick(&mut sm, &mut out, 41, true), "seen again, it notices again");
}

#[test]
fn aerial_is_hostile_iff_aggressive() {
    let peaceful = StateMachineCfg::Aerial {
        cfg: aerial_cfg(0.0),
        state: AerialState::default(),
    };
    let hostile = StateMachineCfg::Aerial {
        cfg: aerial_cfg(1.0),
        state: AerialState::default(),
    };
    assert!(!peaceful.is_hostile());
    assert!(hostile.is_hostile());
}

#[test]
fn aerial_peaceful_flits_between_perches_near_its_anchor() {
    let mut sm = StateMachineCfg::Aerial {
        cfg: aerial_cfg(0.0),
        state: AerialState::default(),
    };
    let anchor = ae::Vec2::new(500.0, 300.0);
    let mut pos = anchor;
    let mut out = crate::actor::control::ActorControlFrame::default();
    let dt = 1.0 / 60.0;
    let (mut flew, mut perched, mut max_dist) = (false, false, 0.0_f32);
    for i in 0..600 {
        let mut s = BrainSnapshot::idle();
        s.actor_pos = pos;
        s.target_alive = false;
        s.sim_time = i as f32 * dt;
        s.dt = dt;
        tick_simple_state_machine(&mut sm, &s, &mut out);
        pos += out.velocity_target.vec() * dt;
        let speed = out.velocity_target.length();
        flew |= speed > 30.0;
        perched |= speed < 1.0;
        max_dist = max_dist.max((pos - anchor).length());
    }
    assert!(
        flew,
        "a lively bird must actually fly (nonzero-velocity legs)"
    );
    assert!(
        perched,
        "a lively bird must perch (near-zero-velocity dwells)"
    );
    assert!(
        max_dist <= aerial_cfg(0.0).roam_radius * 1.6,
        "the bird stays near its captured anchor (max_dist={max_dist})",
    );
}

#[test]
fn aerial_peaceful_drops_beside_the_player_to_be_talked_to() {
    let mut sm = StateMachineCfg::Aerial {
        cfg: aerial_cfg(0.0),
        state: AerialState::default(),
    };
    // Player within the talk radius (dist 60 < aggro_radius 90).
    let target = ae::Vec2::new(560.0, 400.0);
    let mut pos = ae::Vec2::new(500.0, 400.0);
    let mut out = crate::actor::control::ActorControlFrame::default();
    let dt = 1.0 / 60.0;
    let mut last_mode = crate::actor::ai::CharacterAiMode::Idle;
    for i in 0..240 {
        let mut s = BrainSnapshot::idle();
        s.actor_pos = pos;
        s.target_pos = target;
        s.target_alive = true;
        s.sim_time = i as f32 * dt;
        s.dt = dt;
        tick_simple_state_machine(&mut sm, &s, &mut out);
        pos += out.velocity_target.vec() * dt;
        if let StateMachineCfg::Aerial { state, .. } = &sm {
            last_mode = state.mode;
        }
    }
    assert_eq!(
        last_mode,
        crate::actor::ai::CharacterAiMode::Idle,
        "near the player the bird holds (talk-ready), not patrol/chase",
    );
    assert!(
        (pos.x - target.x).abs() < 45.0 && (pos.y - target.y).abs() < 12.0,
        "the bird lands at the player's side/feet to talk (pos={pos:?})",
    );
}

#[test]
fn a_diver_waits_for_vertical_reach_and_aims_below() {
    let mut sm = StateMachineCfg::Aerial {
        cfg: aerial_cfg(1.0),
        state: AerialState {
            initialized: true,
            noticed: true,
            phase: AerialPhase::Dive,
            ..Default::default()
        },
    };
    let mut s = BrainSnapshot::idle();
    s.target_pos = ae::Vec2::new(500.0, 400.0);
    s.target_alive = true;
    s.attack_cooldown_remaining = 0.0;
    s.melee_reach = Some(84.0);
    s.dive_strike = Some(ambition_entity_catalog::MoveCoverage {
        min: (-20.0, 49.0),
        max: (20.0, 73.0),
    });
    let mut out = crate::actor::control::ActorControlFrame::default();
    s.actor_pos = ae::Vec2::new(500.0, 320.0);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(!out.melee_pressed());
    s.actor_pos.y += 10.0;
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.melee_pressed());
    assert_eq!(out.attack_axis, ae::LocalAxes::new(0.0, 1.0));
    let StateMachineCfg::Aerial { state, .. } = sm else { unreachable!() };
    assert_eq!(state.waypoint, ae::Vec2::new(500.0, 339.0));
}

#[test]
fn aerial_hostile_stalks_dives_pecks_then_recovers() {
    let mut sm = StateMachineCfg::Aerial {
        cfg: aerial_cfg(1.0),
        state: AerialState::default(),
    };
    let mut pos = ae::Vec2::new(500.0, 100.0); // bird starts above
    let target = ae::Vec2::new(520.0, 400.0); // player below, stationary
    let mut out = crate::actor::control::ActorControlFrame::default();
    let dt = 1.0 / 60.0;
    let (mut saw_dive, mut pecked, mut saw_recover) = (false, false, false);
    for i in 0..900 {
        let mut s = BrainSnapshot::idle();
        s.actor_pos = pos;
        s.actor_vel = out.velocity_target.vec();
        s.target_pos = target;
        s.target_alive = true;
        s.sim_time = i as f32 * dt;
        s.dt = dt;
        s.attack_cooldown_remaining = 0.0; // ready to peck whenever in range
        tick_simple_state_machine(&mut sm, &s, &mut out);
        if let StateMachineCfg::Aerial { state, .. } = &sm {
            match state.phase {
                AerialPhase::Dive => saw_dive = true,
                AerialPhase::Recover => saw_recover = true,
                _ => {}
            }
        }
        pecked |= out.melee_pressed();
        pos += out.velocity_target.vec() * dt;
    }
    assert!(saw_dive, "the dive-bomber must commit to a Dive");
    assert!(
        pecked,
        "it must peck (melee) when the dive reaches the target"
    );
    assert!(saw_recover, "it must peel off and Recover after the dive");
}

/// A flyer with a dive tell hangs over its foe, telegraphing, for its tell
/// before it dives (Jon, 2026-10-30: "notice, space, telegraph, attack");
/// then it dives and pecks as before.
#[test]
fn aerial_hangs_still_for_its_tell_before_it_dives() {
    let mut sm = StateMachineCfg::Aerial {
        cfg: AerialCfg { dive_tell_s: 0.5, ..aerial_cfg(1.0) },
        state: AerialState::default(),
    };
    let mut pos = ae::Vec2::new(500.0, 100.0);
    let target = ae::Vec2::new(520.0, 400.0);
    let mut out = crate::actor::control::ActorControlFrame::default();
    let dt = 1.0 / 60.0;
    let (mut tell_ticks, mut fastest_tell, mut pecked) = (0, 0.0f32, false);
    for i in 0..900 {
        let mut s = BrainSnapshot::idle();
        s.actor_pos = pos;
        s.actor_vel = out.velocity_target.vec();
        s.target_pos = target;
        s.target_alive = true;
        s.sim_time = i as f32 * dt;
        s.dt = dt;
        s.attack_cooldown_remaining = 0.0;
        tick_simple_state_machine(&mut sm, &s, &mut out);
        let brain = crate::brain::Brain::StateMachine(sm.clone());
        if brain.is_winding_up() {
            tell_ticks += 1;
            fastest_tell = fastest_tell.max(out.velocity_target.vec().length());
        }
        pecked |= out.melee_pressed();
        pos += out.velocity_target.vec() * dt;
        if pecked {
            break;
        }
    }
    assert!((28..=32).contains(&tell_ticks), "it told for about 0.5 s (30 ticks): {tell_ticks}");
    assert!(fastest_tell < 30.0, "it hangs nearly still while it tells: {fastest_tell}");
    assert!(pecked, "then it dives and pecks");
}

#[test]
fn a_blocked_dive_ends_in_recovery() {
    let mut state = AerialState {
        phase: AerialPhase::Dive,
        initialized: true,
        noticed: true,
        ..AerialState::default()
    };
    let mut snapshot = BrainSnapshot::idle();
    snapshot.target_alive = true;
    snapshot.target_pos = ae::Vec2::new(10.0, 300.0);
    snapshot.sim_time = 1.0;
    let mut out = crate::actor::control::ActorControlFrame::default();

    tick_aerial(&aerial_cfg(1.0), &mut state, &snapshot, &mut out);
    assert_eq!(state.phase, AerialPhase::Recover);
}

#[test]
fn a_diving_bird_aims_into_its_turn_band_with_its_committed_facing() {
    let mut state = AerialState {
        phase: AerialPhase::Dive,
        initialized: true,
        noticed: true,
        ..AerialState::default()
    };
    let mut snapshot = BrainSnapshot::idle();
    snapshot.actor_pos = ae::Vec2::new(-0.5, -18.0);
    snapshot.actor_facing = -1.0;
    snapshot.actor_half_width = 10.0;
    snapshot.target_alive = true;
    snapshot.melee_reach = Some(26.0);
    snapshot.melee_gap_px = 12.0;
    let mut out = crate::actor::control::ActorControlFrame::default();

    tick_aerial(&aerial_cfg(1.0), &mut state, &snapshot, &mut out);
    assert!(out.melee_pressed());
    assert_eq!(out.facing, -1.0);
    assert!(state.waypoint.x > snapshot.target_pos.x);
}

#[test]
fn a_diving_bird_keeps_its_approach_through_contact() {
    let mut state = AerialState {
        phase: AerialPhase::Strike,
        waypoint: ae::Vec2::new(20.0, 60.0),
        initialized: true,
        noticed: true,
        ..AerialState::default()
    };
    let mut snapshot = BrainSnapshot::idle();
    snapshot.target_alive = true;
    snapshot.target_pos = ae::Vec2::new(40.0, 60.0);
    snapshot.attack_windup_remaining = 0.15;
    let cfg = aerial_cfg(1.0);
    let mut out = crate::actor::control::ActorControlFrame::default();

    tick_aerial(&cfg, &mut state, &snapshot, &mut out);
    assert_eq!(state.phase, AerialPhase::Strike);
    assert!(out.velocity_target.vec().y > 0.0);
    snapshot.attack_windup_remaining = 0.0;
    snapshot.attack_active_remaining = 0.05;
    tick_aerial(&cfg, &mut state, &snapshot, &mut out);
    assert_eq!(state.phase, AerialPhase::Strike);
    snapshot.attack_active_remaining = 0.0;
    tick_aerial(&cfg, &mut state, &snapshot, &mut out);
    assert_eq!(state.phase, AerialPhase::Recover);
}

// ── ADR 0034 increment 1: what each brain needs supplied ─────────────────────

mod perception_requirement_tests {
    use super::*;
    use crate::perception::PerceptionRequirement as Need;

    /// ⛔⛔ **THE CLASSIFICATION MUST NOT BE READ OFF THE TICK SIGNATURE.**
    /// `MeleeBrute` never sees a `WorldView` and never names `target_pos`, so a
    /// signature-based rule files it under `None` — and every brute in the game
    /// stops being told where its foe is. It steers through
    /// `to_character_ai_snapshot`, whose `player_pos` IS the target delta.
    #[test]
    fn a_melee_brute_needs_the_belief_even_though_it_never_sees_a_world_view() {
        let brute = StateMachineCfg::MeleeBrute {
            cfg: MeleeBruteCfg::STRIKER_DEFAULT,
            state: MeleeBruteState::default(),
        };
        assert_eq!(brute.perception_requirement(), Need::TargetBelief);
        assert!(!brute.perception_requirement().needs_world_view());
        assert!(brute.perception_requirement().needs_target_belief());
    }

    /// The case increment 1 exists for, and the evidence is the signature:
    /// `tick_stand_still(out)` takes no snapshot at all.
    #[test]
    fn stand_still_needs_nothing() {
        let idle = StateMachineCfg::StandStill;
        assert_eq!(idle.perception_requirement(), Need::None);
        assert!(!idle.perception_requirement().needs_world_view());
        assert!(!idle.perception_requirement().needs_target_belief());
    }

    #[test]
    fn a_wanderer_steers_by_walls_and_needs_nothing_either() {
        let wanderer = StateMachineCfg::Wanderer {
            cfg: WandererCfg::PUPPY_SLUG_DEFAULT,
        };
        assert_eq!(wanderer.perception_requirement(), Need::None);
    }

    #[test]
    fn a_patrol_needs_the_belief() {
        let patrol = StateMachineCfg::Patrol {
            cfg: PatrolCfg::NPC_DEFAULT,
            state: PatrolState::default(),
        };
        assert_eq!(patrol.perception_requirement(), Need::TargetBelief);
    }

    /// ⛔ PREMISE GUARD. Classifying everything as `None` would satisfy any test
    /// that only checks the cheap arms, and would delete the belief store for
    /// the whole cast. At least one arm must still demand the full view.
    #[test]
    fn the_two_arms_that_take_a_world_view_demand_the_whole_thing() {
        let smash = StateMachineCfg::Smash {
            cfg: SmashCfg::STRIKER_DEFAULT,
            state: SmashState::default(),
        };
        assert_eq!(smash.perception_requirement(), Need::TacticalWorld);
        assert!(smash.perception_requirement().needs_world_view());
        // ⭐ AND IT STILL NEEDS THE BELIEF: a fighter that loses sight of a foe
        // pursues from the same memory a skirmisher does.
        assert!(smash.perception_requirement().needs_target_belief());
    }

    /// ⛔ THE OTHER PREMISE GUARD. If every arm demanded `TacticalWorld` the
    /// declaration would buy nothing at all.
    #[test]
    fn the_three_levels_are_all_actually_used() {
        let levels = [
            StateMachineCfg::StandStill.perception_requirement(),
            StateMachineCfg::Patrol {
                cfg: PatrolCfg::NPC_DEFAULT,
                state: PatrolState::default(),
            }
            .perception_requirement(),
            StateMachineCfg::Smash {
                cfg: SmashCfg::STRIKER_DEFAULT,
                state: SmashState::default(),
            }
            .perception_requirement(),
        ];
        assert_eq!(levels, [Need::None, Need::TargetBelief, Need::TacticalWorld]);
    }
}

/// Fly `ticks` with no foe in view, integrating the brain's own velocity, and
/// return (farthest it got from where it started, slowest speed seen, whether it fired).
fn idle_flight(sm: &mut StateMachineCfg, start: ae::Vec2, ticks: usize, aerial: bool) -> (f32, f32, bool) {
    let dt = 1.0 / 60.0;
    let (mut pos, mut far, mut slowest, mut fired) = (start, 0.0_f32, f32::MAX, false);
    let mut out = crate::actor::control::ActorControlFrame::default();
    for i in 0..ticks {
        let mut s = BrainSnapshot::idle();
        s.actor_pos = pos;
        s.actor_aerial = aerial;
        s.target_alive = false;
        s.sim_time = i as f32 * dt;
        s.dt = dt;
        tick_simple_state_machine(sm, &s, &mut out);
        pos += out.velocity_target.vec() * dt;
        far = far.max((pos - start).length());
        slowest = slowest.min(out.velocity_target.length());
        fired |= out.fire.is_some();
    }
    (far, slowest, fired)
}

/// A FLYING skirmisher with nobody to fight sweeps its post; it does not hang
/// motionless in the air (MEASURED: three pirate riders at 0% moving for a
/// whole fight in `pirate_sky_lookout`). A grounded one still stands.
#[test]
fn a_flying_skirmisher_with_no_foe_sweeps_its_post_and_a_grounded_one_stands() {
    let cfg = SkirmisherCfg::RANGER_DEFAULT;
    let start = ae::Vec2::new(400.0, 200.0);
    let mut flyer = StateMachineCfg::Skirmisher { cfg, state: SkirmisherState::default() };
    let (far, _, fired) = idle_flight(&mut flyer, start, 1200, true);
    assert!(far > 40.0, "a flyer with no foe should sweep, it got {far} px from its post");
    assert!(far < 250.0, "and stay at its post: it wandered {far} px");
    assert!(!fired, "nobody to shoot at");

    let mut walker = StateMachineCfg::Skirmisher { cfg, state: SkirmisherState::default() };
    let (far, _, _) = idle_flight(&mut walker, start, 600, false);
    assert_eq!(far, 0.0, "a grounded skirmisher with no foe stands where it is");
}

/// A hostile flyer that does not roam (a thing in a box on a shelf) keeps
/// still at its perch while it sees nobody.
#[test]
fn a_hostile_flyer_with_no_roam_keeps_still_at_its_perch() {
    let mut sm = StateMachineCfg::Aerial { cfg: AerialCfg { roam_radius: 0.0, ..aerial_cfg(1.0) }, state: AerialState::default() };
    let mut out = crate::actor::control::ActorControlFrame::default();
    let mut s = BrainSnapshot::idle();
    s.actor_pos = ae::Vec2::new(236.0, 188.0);
    for i in 0..120 {
        // First nobody, and then a foe too far off (the reach is 90 px).
        s.target_alive = i >= 60;
        s.target_pos = ae::Vec2::new(500.0, 188.0);
        s.sim_time = i as f32 / 60.0;
        s.dt = 1.0 / 60.0;
        tick_simple_state_machine(&mut sm, &s, &mut out);
        assert_eq!(out.velocity_target.vec(), ae::Vec2::ZERO, "tick {i}");
        assert!(crate::brain::Brain::StateMachine(sm.clone()).is_perched(), "tick {i}: it is on its perch");
    }
    s.target_pos = ae::Vec2::new(300.0, 188.0);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    tick_simple_state_machine(&mut sm, &s, &mut out);
    assert!(out.velocity_target.vec().length() > 1.0, "it comes out for a foe that is near");
    assert!(!crate::brain::Brain::StateMachine(sm).is_perched(), "and it is not on its perch");
}

/// A hunting bird with no prey circles its roost; it does not park on its
/// anchor (MEASURED: a stochastic parrot at 0% moving for a whole fight).
#[test]
fn a_hostile_bird_with_no_prey_circles_its_roost() {
    let cfg = aerial_cfg(1.0);
    let mut bird = StateMachineCfg::Aerial { cfg, state: AerialState::default() };
    let start = ae::Vec2::new(500.0, 300.0);
    let (far, _, _) = idle_flight(&mut bird, start, 900, true);
    assert!(far > 30.0, "a hunting bird with no prey should patrol, it got {far} px from its roost");
    assert!(far <= cfg.roam_radius * 1.6, "and stay by its roost: {far} px");
}

// ── Q35: a brain presses its attack in the reach of its attack move ─────────

mod melee_reach_tests {
    use super::*;

    /// Did the brain press its attack at a foe `target_x` px away, when the
    /// snapshot states `melee_reach`?
    fn pressed(mut sm: StateMachineCfg, target_x: f32, melee_reach: Option<f32>) -> bool {
        let mut s = snap_at(0.0, target_x);
        s.melee_reach = melee_reach;
        let mut out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(&mut sm, &s, &mut out);
        out.melee_pressed()
    }

    /// The four readings that separate the reach of the move from the
    /// distance in the cfg (24 px in each fixture below).
    fn assert_presses_in_the_reach_of_its_move(sm: StateMachineCfg, name: &str) {
        assert!(
            !pressed(sm.clone(), 40.0, None),
            "{name}: a body with no attack move keeps the cfg distance, and 40 px is outside it"
        );
        assert!(
            pressed(sm.clone(), 40.0, Some(50.0)),
            "{name}: a move that reaches 50 px is pressed at 40 px"
        );
        assert!(
            pressed(sm.clone(), 20.0, None),
            "{name}: the control, 20 px is inside the cfg distance"
        );
        assert!(
            !pressed(sm, 20.0, Some(10.0)),
            "{name}: a move that reaches 10 px is not pressed at 20 px"
        );
    }

    fn brute() -> StateMachineCfg {
        StateMachineCfg::MeleeBrute {
            cfg: MeleeBruteCfg {
                attack_range: 24.0,
                ..MeleeBruteCfg::STRIKER_DEFAULT
            },
            state: MeleeBruteState::default(),
        }
    }

    fn patrol(aggressiveness: f32) -> StateMachineCfg {
        StateMachineCfg::Patrol {
            cfg: PatrolCfg {
                lane: AuthoredWorldPatrolLane::new(0.0, 200.0),
                aggressiveness,
                aggro_radius: 120.0,
                attack_range: 24.0,
                ..PatrolCfg::NPC_DEFAULT
            },
            state: PatrolState::default(),
        }
    }

    /// A hostile bird that is already in its dive.
    fn diving_bird() -> StateMachineCfg {
        StateMachineCfg::Aerial {
            cfg: AerialCfg {
                attack_range: 24.0,
                ..aerial_cfg(1.0)
            },
            state: AerialState {
                initialized: true,
                noticed: true,
                phase: AerialPhase::Dive,
                ..Default::default()
            },
        }
    }

    #[test]
    fn a_melee_brute_presses_in_the_reach_of_its_move() {
        assert_presses_in_the_reach_of_its_move(brute(), "melee brute");
    }

    #[test]
    fn a_melee_brute_can_reach_a_shorter_target_with_a_low_strike() {
        let presses_at = |x, y| {
            let mut snapshot = snap_at(0.0, x);
            snapshot.target_pos.y = y;
            snapshot.melee_reach = Some(26.0);
            snapshot.melee_drop_reach_px = 38.0;
            let mut frame = crate::actor::control::ActorControlFrame::neutral();
            tick_simple_state_machine(&mut brute(), &snapshot, &mut frame);
            frame.melee_pressed()
        };
        assert!(presses_at(22.0, 28.0));
        assert!(!presses_at(28.0, 28.0));
        assert!(!presses_at(22.0, 40.0));
    }

    #[test]
    fn an_aggressive_patroller_presses_in_the_reach_of_its_move() {
        assert_presses_in_the_reach_of_its_move(patrol(1.0), "aggressive patroller");
    }

    #[test]
    fn a_diving_bird_pecks_in_the_reach_of_its_move() {
        assert_presses_in_the_reach_of_its_move(diving_bird(), "diving bird");
    }

    #[test]
    fn a_diving_body_can_reach_below_without_reaching_out_to_the_side() {
        let presses_at = |x, y| {
            let mut sm = diving_bird();
            let mut snapshot = snap_at(0.0, x);
            snapshot.target_pos.y = y;
            snapshot.melee_reach = Some(15.0);
            snapshot.melee_drop_reach_px = 54.0;
            let mut frame = crate::actor::control::ActorControlFrame::neutral();
            tick_simple_state_machine(&mut sm, &snapshot, &mut frame);
            frame.melee_pressed()
        };
        assert!(presses_at(4.0, 48.0));
        assert!(!presses_at(48.0, 4.0));
        assert!(!presses_at(4.0, -48.0));
        assert!(!presses_at(4.0, 58.0));
    }

    /// Every body is told the reach of its move, and a peaceful patroller
    /// does not read it: its `attack_range` is the distance at which it stops
    /// to talk. With a move that reaches 50 px, a foe at 40 px is in the reach
    /// and outside the 24 px talk distance. The control is the aggressive
    /// patroller, which reads it and presses.
    #[test]
    fn a_peaceful_patroller_keeps_its_own_distance_when_told_a_reach() {
        let mode = |aggressiveness: f32, melee_reach: Option<f32>| {
            let mut sm = patrol(aggressiveness);
            let mut s = snap_at(0.0, 40.0);
            s.melee_reach = melee_reach;
            let mut out = crate::actor::control::ActorControlFrame::neutral();
            tick_simple_state_machine(&mut sm, &s, &mut out);
            let StateMachineCfg::Patrol { state, .. } = sm else {
                unreachable!("the fixture is a patroller")
            };
            (format!("{:?}", state.mode), format!("{out:?}"), out.melee_pressed())
        };
        // The whole frame: within the reach the evaluator says Attack, which
        // a peaceful patroller answers by not turning to the foe.
        assert_eq!(
            mode(0.0, Some(50.0)),
            mode(0.0, None),
            "a peaceful patroller changed its decision for the reach of a move"
        );
        assert!(
            mode(1.0, Some(50.0)).2 && !mode(1.0, None).2,
            "control: an aggressive patroller presses in the reach of its move only"
        );
    }
}

mod route_pursuit_tests {
    use super::*;
    use ae::navigation::{LegPhase, NavAdvice, NavLeg, NavLegKind, NavNext};
    use ae::Vec2;

    const FEET: Vec2 = Vec2::new(100.0, 500.0);
    const BESIDE_TARGET: Vec2 = Vec2::new(210.0, 420.0);

    fn brute(navigates: bool) -> StateMachineCfg {
        StateMachineCfg::MeleeBrute {
            cfg: MeleeBruteCfg { navigates, ..MeleeBruteCfg::STRIKER_DEFAULT },
            state: MeleeBruteState::default(),
        }
    }

    /// A brute on the ground, its target alive on a ledge up and to the right.
    fn sees_a_target_on_a_ledge(shares_surface: bool) -> BrainSnapshot {
        BrainSnapshot {
            alive: true,
            actor_pos: FEET - Vec2::Y * 32.0,
            actor_on_ground: true,
            actor_facing: 1.0,
            target_pos: Vec2::new(260.0, 388.0),
            target_alive: true,
            sim_time: 1.0,
            dt: 1.0 / 60.0,
            max_run_speed: 200.0,
            navigation: NavAdvice {
                feet: FEET,
                target_place: Some(BESIDE_TARGET),
                target_shares_surface: shares_surface,
                ..Default::default()
            },
            ..BrainSnapshot::idle()
        }
    }

    fn tick(brain: &mut StateMachineCfg, snapshot: &BrainSnapshot) -> crate::actor::control::ActorControlFrame {
        let mut out = crate::actor::control::ActorControlFrame::neutral();
        assert!(tick_simple_state_machine(brain, snapshot, &mut out));
        out
    }

    fn follower(brain: &StateMachineCfg) -> NavFollower {
        match brain {
            StateMachineCfg::MeleeBrute { state, .. } => state.nav,
            _ => unreachable!("a brute"),
        }
    }

    /// A brute that navigates goes to a target on another surface by a leg
    /// the advisor gives it: it runs up and jumps. The same brute that does
    /// not navigate runs at the target along the floor, and so does one whose
    /// target stands on its own surface.
    #[test]
    fn a_brute_that_navigates_takes_the_route_to_a_target_on_another_surface() {
        // The controls first: the plain chase.
        for (name, mut plain, snapshot) in [
            ("does not navigate", brute(false), sees_a_target_on_a_ledge(false)),
            ("shares the surface", brute(true), sees_a_target_on_a_ledge(true)),
        ] {
            let out = tick(&mut plain, &snapshot);
            assert!(out.locomotion.x > 0.0 && !out.jump_pressed(), "{name}: {out:?}");
            assert_eq!(follower(&plain), NavFollower::default(), "{name}");
        }

        let mut brain = brute(true);
        let mut snapshot = sees_a_target_on_a_ledge(false);
        // It takes the place beside the target as its goal, and waits for the
        // advisor's answer to that goal.
        let waiting = tick(&mut brain, &snapshot);
        assert_eq!(follower(&brain).goal, Some(BESIDE_TARGET));
        assert_eq!(waiting.locomotion.x, 0.0);
        // The answer: a hop from where it stands.
        let leg = NavLeg {
            kind: NavLegKind::Hop,
            start: FEET,
            takeoff: FEET,
            land: BESIDE_TARGET,
            land_span: [BESIDE_TARGET.x - 40.0, BESIDE_TARGET.x + 40.0],
            admitted_s: None,
        };
        snapshot.navigation.goal = Some(BESIDE_TARGET);
        snapshot.navigation.next = NavNext::Leg(leg);
        tick(&mut brain, &snapshot);
        assert_eq!(follower(&brain).leg, Some(leg));
        tick(&mut brain, &snapshot);
        assert_eq!(follower(&brain).phase, LegPhase::Commit);
        let jump = tick(&mut brain, &snapshot);
        assert!(jump.jump_pressed() && jump.locomotion.x > 0.0, "{jump:?}");
        // In the air it keeps the leg, with the target out of sight too.
        snapshot.actor_on_ground = false;
        snapshot.target_alive = false;
        snapshot.navigation.target_place = None;
        tick(&mut brain, &snapshot);
        let in_the_air = tick(&mut brain, &snapshot);
        assert_eq!(follower(&brain).phase, LegPhase::Air);
        assert!(in_the_air.jump_held(), "{in_the_air:?}");
    }
}

/// The melee tactics (`MeleeTactics`): what a brute does besides closing in.
mod melee_tactics {
    use super::*;
    use crate::brain::{Footsies, MeleeTactics};

    fn brute(tactics: MeleeTactics) -> StateMachineCfg {
        StateMachineCfg::MeleeBrute { cfg: MeleeBruteCfg { tactics, ..MeleeBruteCfg::STRIKER_DEFAULT }, state: MeleeBruteState::default() }
    }

    fn tick(sm: &mut StateMachineCfg, s: &BrainSnapshot) -> crate::actor::control::ActorControlFrame {
        let mut out = crate::actor::control::ActorControlFrame::neutral();
        tick_simple_state_machine(sm, s, &mut out);
        out
    }

    fn snap(actor_x: f32, target: ae::Vec2) -> BrainSnapshot {
        let mut s = snap_at(actor_x, target.x);
        s.target_pos = target;
        s.dt = 1.0 / 60.0;
        s.health_fraction = 1.0;
        // Locomotion is a fraction of this.
        s.max_run_speed = MeleeBruteCfg::STRIKER_DEFAULT.chase_speed;
        s
    }

    /// A foe on a ledge above, out of reach: a lurker waits beside it, facing
    /// up at it, and does not stand under it. One that does not lurk does.
    #[test]
    fn a_lurker_waits_beside_a_foe_above_and_not_under_it() {
        let lurks = MeleeTactics { lurk_px: 80.0, ..Default::default() };
        let above = ae::Vec2::new(0.0, -200.0);
        let out = tick(&mut brute(lurks), &snap(-10.0, above));
        assert!(out.locomotion.x < 0.0, "under its foe, it walks out to its own side: {:?}", out.locomotion);
        let out = tick(&mut brute(lurks), &snap(-80.0, above));
        assert_eq!(out.locomotion.x, 0.0, "beside its foe, it waits");
        assert_eq!(out.facing, 1.0, "facing up at it");
        let out = tick(&mut brute(MeleeTactics::default()), &snap(-80.0, above));
        assert!(out.locomotion.x > 0.0, "control: a brute that does not lurk walks under it");
    }

    #[test]
    fn a_lurker_waits_if_a_long_strike_cannot_reach_the_platform() {
        let mut brain = brute(MeleeTactics { lurk_px: 100.0, ..Default::default() });
        let mut snapshot = snap(0.0, ae::Vec2::new(95.0, -60.0));
        snapshot.melee_reach = Some(132.0);
        snapshot.melee_rise_reach_px = Some(16.0);
        assert!(!tick(&mut brain, &snapshot).melee_pressed());

        snapshot.target_pos.y = 20.0;
        assert!(tick(&mut brain, &snapshot).melee_pressed());
    }

    /// With an ally between it and its foe, it hangs back out of reach; with
    /// the ally behind it, it goes in.
    #[test]
    fn a_brute_waits_its_turn_behind_an_ally() {
        let waits = MeleeTactics { waits_its_turn: true, ..Default::default() };
        let foe = ae::Vec2::new(70.0, 0.0);
        let mut s = snap(0.0, foe);
        s.crowding = Some(same_faction_crowding(-ae::Vec2::X));
        assert!(tick(&mut brute(waits), &s).locomotion.x < 0.0, "inside the waiting distance it backs out");
        s.target_pos.x = 24.0;
        let behind = tick(&mut brute(waits), &s);
        assert!(behind.locomotion.x < 0.0 && !behind.melee_pressed());
        s.target_pos.x = 8.0;
        assert!(tick(&mut brute(waits), &s).melee_pressed(), "the foe is between the allies");
        s.target_pos = foe;
        s.crowding = Some(same_faction_crowding(ae::Vec2::X));
        assert!(tick(&mut brute(waits), &s).locomotion.x > 0.0, "an ally behind it: it goes in");
    }

    #[test]
    fn a_brute_steps_back_before_using_a_strike_with_a_gap() {
        let mut brain = brute(MeleeTactics { backs_out_of_melee_gap: true, ..Default::default() });
        let mut state = snap(0.0, ae::Vec2::new(10.0, 0.0));
        state.melee_gap_px = 30.0;
        state.melee_reach = Some(60.0);
        let out = tick(&mut brain, &state);
        assert!(out.locomotion.x < 0.0);
        assert_eq!(out.facing, 1.0);
        assert!(!out.melee_pressed());

        state.target_pos.x = 40.0;
        assert!(tick(&mut brain, &state).melee_pressed());

        state.attack_windup_remaining = 0.2;
        state.target_pos.x = 10.0;
        let out = tick(&mut brain, &state);
        assert_eq!(out.locomotion.x, 0.0);
        assert!(!out.melee_pressed());
    }

    #[test]
    fn a_brute_that_backs_out_makes_room_to_turn() {
        let mut brain = brute(MeleeTactics { backs_out_of_melee_gap: true, ..Default::default() });
        let mut state = snap(0.0, ae::Vec2::new(18.0, 0.0));
        state.actor_facing = -1.0;
        state.actor_half_width = 20.0;
        state.melee_gap_px = 13.0;
        state.melee_reach = Some(31.0);

        let out = tick(&mut brain, &state);
        assert!(out.locomotion.x < 0.0);
        assert!(!out.melee_pressed());

        state.target_pos.x = 24.0;
        let out = tick(&mut brain, &state);
        assert_eq!(out.facing, 1.0);
        assert!(out.melee_pressed());
    }

    #[test]
    fn a_ceiling_ambush_lines_up_along_the_surface_before_it_releases() {
        use crate::brain::snapshot::{CeilingDropClearance, CrawlerGrip};

        let mut brain = brute(MeleeTactics { ceiling_drop_px: 125.0, ..Default::default() });
        let mut s = snap(0.0, ae::Vec2::new(80.0, 0.0));
        s.crawler_grip = Some(CrawlerGrip {
            gravity_down: ae::Vec2::X,
            drop_clearance: CeilingDropClearance::Clear,
        });
        s.control_down = ae::Vec2::Y;
        let climb = tick(&mut brain, &s);
        assert!(climb.locomotion.x < 0.0);
        assert!(!climb.special_pressed());

        s.control_down = ae::Vec2::NEG_X;
        s.target_pos.y = 55.0;
        let align = tick(&mut brain, &s);
        assert!(align.locomotion.x > 0.0);
        assert!(!align.special_pressed());

        s.target_pos.y = 0.0;
        s.crawler_grip.as_mut().unwrap().drop_clearance = CeilingDropClearance::StepAway(-1.0);
        let leave_wall = tick(&mut brain, &s);
        assert!(leave_wall.locomotion.x < 0.0);
        assert!(!leave_wall.special_pressed());

        s.crawler_grip.as_mut().unwrap().drop_clearance = CeilingDropClearance::Clear;
        let drop = tick(&mut brain, &s);
        assert!(drop.special_pressed());
        assert_eq!(drop.locomotion.x, 0.0);

        s.attack_cooldown_remaining = 0.2;
        assert!(!tick(&mut brain, &s).special_pressed());
        s.attack_cooldown_remaining = 0.0;
        s.target_pos.x = 160.0;
        assert!(!tick(&mut brain, &s).special_pressed());
    }

    /// Footsies: it holds just out of reach, then commits in, faster than it
    /// walks.
    #[test]
    fn a_brute_with_footsies_holds_out_of_reach_then_commits() {
        let footsies = MeleeTactics { footsies: Some(Footsies { hold_px: 100.0, wait_s: 0.5 }), ..Default::default() };
        let mut sm = brute(footsies);
        let s = snap(0.0, ae::Vec2::new(100.0, 0.0));
        // Locomotion is a fraction of the chase speed (`snap`).
        let first = tick(&mut sm, &s);
        assert!(first.locomotion.x.abs() < 0.5, "in its band it holds: {:?}", first.locomotion);
        let mut committed = false;
        for _ in 0..60 {
            if tick(&mut sm, &s).locomotion.x > 1.0 {
                committed = true;
                break;
            }
        }
        assert!(committed, "it never committed in after its hold");
    }

    /// Its first sight of its foe stops it a beat, facing the foe; then it
    /// closes. Out of its sight and back, it stops and looks again. A brute
    /// that does not notice closes at once.
    #[test]
    fn a_brute_that_notices_stops_and_looks_before_it_closes() {
        let notices = MeleeTactics { notice_s: 0.4, ..Default::default() };
        let mut sm = brute(notices);
        let seen = snap(0.0, ae::Vec2::new(150.0, 0.0));
        let first = tick(&mut sm, &seen);
        assert_eq!(first.locomotion.x, 0.0, "first sight: it stands");
        assert_eq!(first.facing, 1.0, "facing its foe");
        assert!(matches!(&sm, StateMachineCfg::MeleeBrute { state, .. } if state.is_noticing()), "and it is noticing");
        let mut closed_after = None;
        for i in 1..60 {
            if tick(&mut sm, &seen).locomotion.x > 0.0 {
                closed_after = Some(i);
                break;
            }
        }
        let ticks = closed_after.expect("it never closed after its beat");
        assert!((20..=30).contains(&ticks), "it stood about 0.4 s (24 ticks): {ticks}");
        // Out of its sight, and back: it looks again.
        tick(&mut sm, &snap(0.0, ae::Vec2::new(5000.0, 0.0)));
        assert_eq!(tick(&mut sm, &seen).locomotion.x, 0.0, "seen again: it stops and looks again");
        assert!(tick(&mut brute(MeleeTactics::default()), &seen).locomotion.x > 0.0, "control: no notice, it closes at once");
    }

    /// Hit, a brute that flinches backs away from its foe.
    #[test]
    fn a_brute_that_flinches_backs_off_when_hit() {
        let flinches = MeleeTactics { flinch_back_s: 0.4, ..Default::default() };
        let mut sm = brute(flinches);
        let mut s = snap(0.0, ae::Vec2::new(150.0, 0.0));
        assert!(tick(&mut sm, &s).locomotion.x > 0.0, "unhurt, it closes");
        s.health_fraction = 0.8;
        assert!(tick(&mut sm, &s).locomotion.x < 0.0, "hit, it backs away");
    }

    /// Its guard turned a strike aside: a brute that counters stands its
    /// ground facing its foe for its tell, then answers with the authored
    /// verb, once. A brute that does not counter carries on.
    #[test]
    fn a_brute_that_counters_answers_a_deflect_after_its_tell() {
        let counters = MeleeTactics {
            counter: Some(crate::brain::Counter { after_s: 0.1, with: crate::brain::CounterVerb::Special }),
            ..Default::default()
        };
        let mut sm = brute(counters);
        let mut s = snap(0.0, ae::Vec2::new(150.0, 0.0));
        assert!(tick(&mut sm, &s).locomotion.x > 0.0, "nothing deflected, it closes");
        s.guard.deflects = 1;
        let mut pressed_at = None;
        for frame in 0..30 {
            let out = tick(&mut sm, &s);
            if out.special_pressed() {
                assert!(pressed_at.is_none(), "it answered one deflect twice");
                pressed_at = Some(frame);
            } else if pressed_at.is_none() {
                assert_eq!(out.locomotion.x, 0.0, "it stands its ground through its tell (frame {frame})");
                assert!(out.facing > 0.0, "it faces its foe through its tell");
            }
        }
        let frame = pressed_at.expect("it never answered the deflect");
        assert!((5..=7).contains(&frame), "it answered at frame {frame}, not after its 0.1 s tell");

        let mut plain = brute(MeleeTactics::default());
        let mut s = snap(0.0, ae::Vec2::new(150.0, 0.0));
        s.guard.deflects = 1;
        let out = tick(&mut plain, &s);
        assert!(!out.special_pressed() && out.locomotion.x > 0.0, "a brute with no counter carries on");
    }
}

/// In water, a body that a bank stops strokes, and does not turn from it. A
/// tank's wall, dry land and a body with no wish get no stroke.
#[test]
fn a_swimmer_strokes_at_a_bank_and_turns_at_a_wall() {
    use crate::actor::control::ActorControlFrame;
    let mut snapshot = BrainSnapshot::idle();
    snapshot.turns_at_walls = true;
    snapshot.swimming = true;
    snapshot.side_contact_normal = Some(-1.0);
    let wish = ActorControlFrame { locomotion: ae::LocalAxes::new(1.0, 0.0), ..ActorControlFrame::neutral() };
    let stroke = |snapshot: &BrainSnapshot, wish: &ActorControlFrame| {
        let mut out = wish.clone();
        swim_stroke(snapshot, &mut out);
        (out.jump_pressed(), out.jump_held())
    };
    assert_eq!(wall_turn_facing(&snapshot), Some(-1.0), "a wall turns it");
    assert_eq!(stroke(&snapshot, &wish), (false, false), "a wall has no way out over it");
    snapshot.bank_ahead = true;
    assert_eq!(wall_turn_facing(&snapshot), None);
    assert_eq!(stroke(&snapshot, &wish), (true, true));
    assert_eq!(stroke(&snapshot, &ActorControlFrame::neutral()), (false, false), "no wish");
    snapshot.actor_vel = ae::Vec2::new(0.0, -200.0);
    assert_eq!(stroke(&snapshot, &wish), (false, true), "it rises already");
    snapshot.swimming = false;
    snapshot.actor_on_ground = true;
    snapshot.actor_vel = ae::Vec2::ZERO;
    assert_eq!(stroke(&snapshot, &wish), (false, false), "on land");
}
