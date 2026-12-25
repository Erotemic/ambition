//! Body recovery and freeze expiry through the real simulation schedule.

#![cfg(feature = "rl_sim")]

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::characters::actor::BodyCombat;
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::entity_catalog::placements::{BossBrain, CharacterBrain};
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::time::{ClockState, ProperTimeScale, WorldTime};
use bevy::prelude::Entity;

#[test]
fn a_driven_actors_freeze_expires_for_every_body_and_proper_recovery_resumes() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_fixed_tick(true)
            .with_required_start_room("switch_lab"),
    )
    .expect("the real simulation builds");
    let home = {
        let world = sim.world_mut();
        world
            .query_filtered::<Entity, PrimaryPlayerOnly>()
            .single(world)
            .unwrap()
    };
    let at = sim.world().get::<BodyKinematics>(home).unwrap().pos;
    sim.spawn_enemy_character_at(
        "reaction_actor",
        "Reaction Actor",
        (at.x + 120.0, at.y),
        (14.0, 23.0),
        CharacterBrain::Passive,
        "perfect_cellular_automaton",
    );
    let boss_at = at + Vec2::new(300.0, -150.0);
    sim.spawn_boss_at(
        "reaction_boss",
        "clockwork_warden",
        (boss_at.x, boss_at.y),
        (30.0, 30.0),
        BossBrain::PhaseScript {
            script_id: "clockwork_warden".into(),
        },
    );
    let [actor, boss] = {
        let world = sim.world_mut();
        let mut q = world.query::<(Entity, &FeatureId)>();
        ["reaction_actor", "reaction_boss"].map(|id| {
            q.iter(world)
                .find(|(_, feature)| feature.as_str() == id)
                .unwrap()
                .0
        })
    };
    let bodies = [(home, 0.5), (actor, 2.0), (boss, 0.25)];
    for (body, rate) in bodies {
        sim.world_mut()
            .entity_mut(body)
            .insert(ProperTimeScale(rate));
        let mut combat = sim.world_mut().get_mut::<BodyCombat>(body).unwrap();
        combat.hitstop_timer = 0.05;
        combat.hitstun_timer = 0.3;
        combat.damage_invuln_timer = 0.3;
    }
    // The participant drives the actor while its home body has no hitstop.
    sim.world_mut()
        .entity_mut(home)
        .remove::<ambition_platformer2d::characters::control::DrivingParticipant>();
    sim.world_mut().entity_mut(actor).insert(
        ambition_platformer2d::characters::control::DrivingParticipant(
            ambition_platformer2d::characters::control::PlayerSlot::PRIMARY,
        ),
    );
    sim.world_mut()
        .get_mut::<BodyCombat>(home)
        .unwrap()
        .hitstop_timer = 0.0;
    // Hold the world with the match's impact freeze. The driven body's own
    // hitlag no longer stops the shared clock (ACT2); the room's policy does.
    let now = sim.world().resource::<ambition_platformer2d::time::SimTick>().0;
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::combat::impact_hitstop::ImpactHitstop>()
        .until_tick = Some(now + 100);
    sim.world_mut().resource_mut::<ClockState>().time_scale = 0.0;
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::time::time_control::RequestedClockScale>()
        .sim_clock = 0.0;
    let mut frozen_steps = 0;
    for _ in 0..20 {
        if sim.world().get::<BodyCombat>(actor).unwrap().hitstop_timer == 0.0 {
            break;
        }
        sim.step(AgentAction::default());
        assert_eq!(sim.world().resource::<WorldTime>().sim_dt(), 0.0);
        frozen_steps += 1;
        let remaining = sim.world().get::<BodyCombat>(actor).unwrap().hitstop_timer;
        for (body, _) in bodies {
            let combat = sim.world().get::<BodyCombat>(body).unwrap();
            assert_eq!(combat.hitstun_timer, 0.3);
            assert_eq!(combat.damage_invuln_timer, 0.3);
            assert_eq!(
                combat.hitstop_timer,
                if body == home { 0.0 } else { remaining },
                "body {body:?} uses a different freeze clock"
            );
        }
    }
    assert!(frozen_steps > 0, "the fixture did not freeze the world");
    assert_eq!(
        sim.world().get::<BodyCombat>(actor).unwrap().hitstop_timer,
        0.0,
        "the global freeze stopped the body's hitstop expiry"
    );
    // The match hold ends; the world resumes and recovery spends proper time.
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::combat::impact_hitstop::ImpactHitstop>()
        .until_tick = None;
    // The step's time is sampled at its head, before the clock ladder reads
    // the released hold, so the world resumes within a few steps; recovery
    // spends exactly the proper time those steps carried.
    let mut dt = 0.0;
    for _ in 0..4 {
        sim.step(AgentAction::default());
        dt += sim.world().resource::<WorldTime>().sim_dt();
    }
    assert!(dt > 0.0, "the world did not resume after the hold ended");
    for (body, rate) in bodies {
        let combat = sim.world().get::<BodyCombat>(body).unwrap();
        assert!((combat.hitstun_timer - (0.3 - dt * rate)).abs() < 1e-5);
        assert!((combat.damage_invuln_timer - (0.3 - dt * rate)).abs() < 1e-5);
        assert_eq!(combat.hitstop_timer, 0.0);
    }
}

#[cfg(feature = "render")]
#[test]
#[ignore = "requires a live Smash round and the published Admiral sheet"]
fn the_admiral_draws_a_recoil_on_the_body_clock() {
    use ambition_platformer2d::characters::actor::BodyActionStep;
    use ambition_platformer2d::engine_core::{AabbExt, BodyGroundState, ControlFrame};
    use ambition_platformer2d::render::rendering::FeatureVisual;
    use ambition_platformer2d::sim_view::{ActorAnimIndex, ClipTime};
    use ambition_platformer2d::sprite_sheet::character::CharacterAnimator;

    let pack = ambition_demo_smash::smash_pack::PACK.prepared();
    let admiral = ambition_demo_smash::SMASH_SHARK_RIDER;
    let mut app = crate::common::smash::live_round(ambition_demo_smash::smash_roster(&pack, [admiral, admiral]));
    let attacker = crate::common::smash::seat(&mut app, 0);
    let victim = crate::common::smash::seat(&mut app, 1);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let id = app.world().get::<FeatureId>(victim).unwrap().0.clone();
    let stage = ambition_demo_smash::smash_stage(&pack);
    let floor = stage.world.blocks.iter().max_by(|a, b| a.aabb.width().total_cmp(&b.aabb.width())).unwrap().aabb;
    for (seat, across) in [(attacker, -22.0), (victim, 22.0)] {
        let mut body = app.world_mut().get_mut::<BodyKinematics>(seat).unwrap();
        body.pos = Vec2::new(floor.center().x + across, floor.min.y - body.size().y * 0.5);
        body.vel = Vec2::ZERO;
        body.facing = if across < 0.0 { 1.0 } else { -1.0 };
    }
    app.world_mut().entity_mut(victim).insert(ProperTimeScale(0.5));
    for _ in 0..12 {
        app.update();
    }
    assert!(app.world().get::<BodyGroundState>(attacker).unwrap().on_ground);
    assert!(app.world().get::<BodyGroundState>(victim).unwrap().on_ground);
    let before = app.world().get::<BodyCombat>(victim).unwrap().struck_occurrence;
    ambition_platformer2d::sim::drive_control_frame(app.world_mut(), ControlFrame {
        buttons: ControlButtons::NONE.press(ControlButton::ATTACK),
        ..Default::default()
    });

    let mut last = None;
    let mut held = false;
    let mut resumed = false;
    for _ in 0..60 {
        app.update();
        let world = app.world_mut();
        let combat = world.get::<BodyCombat>(victim).unwrap();
        if combat.struck_occurrence == before {
            continue;
        }
        let clock = world.get::<BodyActionStep>(victim).unwrap().released;
        let hitstop = combat.hitstop_timer;
        let id_of_hit = combat.struck_occurrence;
        let index = world.resource::<ActorAnimIndex>();
        let Some(request) = index.get(&id).and_then(|frame| frame.clip.as_ref()) else { continue; };
        assert!(request.clip().starts_with("hit_"), "a jab requested {request:?}");
        assert_eq!(request.head().occurrence, Some(id_of_hit));
        let Some(ClipTime::ActionSeconds(age)) = request.head().time else {
            panic!("recoil uses the clock of the body: {request:?}");
        };
        let mut visuals = world.query::<(&FeatureVisual, &CharacterAnimator)>();
        let (_, animator) = visuals.iter(world).find(|(visual, _)| visual.id == id)
            .expect("the published Admiral sheet is bound to the victim");
        assert_eq!(animator.action_clip_time(), Some((id_of_hit, age)));
        let drawn = (animator.frame, animator.frame_phase(), age);
        if let Some(previous) = last {
            if clock == 0.0 && hitstop > 0.0 {
                assert_eq!(drawn, previous);
                held = true;
            } else if age > previous.2 {
                resumed = true;
                break;
            }
        }
        last = Some(drawn);
    }
    assert!(held && resumed, "the jab must show both the local hold and the return to motion");
}

#[cfg(feature = "render")]
#[test]
#[ignore = "requires live Smash rounds and the published George and Admiral sheets"]
fn shipped_fighters_draw_a_shield_break_on_the_native_clock() {
    check_shield_break(ambition_demo_smash::SMASH_GEORGE_BOOUL, None);
    check_shield_break(ambition_demo_smash::SMASH_SHARK_RIDER, Some("dizzy"));
}

#[cfg(feature = "render")]
fn check_shield_break(fighter: &str, fallback: Option<&str>) {
    use ambition_platformer2d::engine_core::{BodyShieldState, ControlFrame, MotionModel};
    use ambition_platformer2d::render::rendering::FeatureVisual;
    use ambition_platformer2d::sim_view::{ActorAnimIndex, ClipTime};
    use ambition_platformer2d::sprite_sheet::character::CharacterAnimator;

    let pack = ambition_demo_smash::smash_pack::PACK.prepared();
    let roster = ambition_demo_smash::smash_roster(&pack, [fighter, fighter]);
    let mut app = crate::common::smash::live_round(roster);
    let body = crate::common::smash::seat(&mut app, 0);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let id = app.world().get::<FeatureId>(body).unwrap().0.clone();
    let tuning = app.world().get::<MotionModel>(body).unwrap().shield_tuning();
    assert!(tuning.is_resource() && tuning.drain_per_second > 0.0);
    for _ in 0..12 {
        app.update();
    }

    let expected = ["shield_break_launch", "shield_break_fall", "shield_break_collapse", "shield_break_recover"];
    for occurrence in 1..=2 {
        // Start near depletion. Hold the normal guard input to spend the rest.
        app.world_mut().get_mut::<BodyShieldState>(body).unwrap().depleted =
            tuning.max_health - tuning.drain_per_second * 0.05;
        let mut shown = Vec::new();
        let mut finished = false;
        for _ in 0..300 {
            ambition_platformer2d::sim::drive_control_frame(app.world_mut(), ControlFrame {
                buttons: ControlButtons::NONE.hold_if(ControlButton::SHIELD, shown.is_empty()),
                ..Default::default()
            });
            app.update();
            let world = app.world_mut();
            let shield = world.get::<BodyShieldState>(body).unwrap();
            let index = world.resource::<ActorAnimIndex>();
            let request = index.get(&id).and_then(|frame| frame.clip.as_ref());
            let Some(clock) = shield.break_clock() else {
                if !shown.is_empty() {
                    assert!(request.is_none_or(|clip| !clip.clip().starts_with("shield_break_")));
                    finished = true;
                    break;
                }
                continue;
            };
            assert!(!shield.active);
            assert_eq!(clock.occurrence, occurrence);
            let request = request.expect("the character view publishes the guard break");
            assert_eq!(request.head().occurrence, Some(occurrence));
            let Some(ClipTime::ActionSeconds(age)) = request.head().time else {
                panic!("the chosen row must sample the break clock: {request:?}");
            };
            let row = request.clip().to_owned();
            if shown.last() != Some(&row) {
                assert!(age < 0.05, "{row} entered at {age}s");
                shown.push(row.clone());
            }
            let mut visuals = world.query::<(&FeatureVisual, &CharacterAnimator)>();
            let (_, animator) = visuals.iter(world).find(|(visual, _)| visual.id == id)
                .expect("the published sheet is bound to the fighter");
            assert_eq!(animator.drawn_clip(), Some(fallback.unwrap_or(row.as_str())));
            let drawn_age = if fallback.is_some() { clock.elapsed_s } else { age };
            assert_eq!(animator.action_clip_time(), Some((occurrence, drawn_age)));
        }
        assert!(finished, "the guard must break and recover");
        assert_eq!(shown, expected);
    }
}
