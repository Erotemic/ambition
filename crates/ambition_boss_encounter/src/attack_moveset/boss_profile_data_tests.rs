use super::*;
use crate::behavior::BossBehaviorProfileExt;
use ambition_characters::brain::boss_pattern::BossAttackPattern;

/// `assets/data/boss_profiles.ron` must have a row for every boss the
/// codebase has a constructor for; otherwise the `from_data` lookup panics at
/// that boss's first spawn.
#[test]
fn ron_carries_every_known_boss() {
    for id in [
        "clockwork_warden",
        "mockingbird",
        "gnu_ton_rider",
        "smirking_behemoth_boss",
    ] {
        // `from_data` panics with a clear message when the row is
        // missing (the registry static is private to behavior.rs).
        let _ = BossBehaviorProfile::from_data(crate::test_boss_catalog(), id);
    }
}

/// Spot-check the Clockwork Warden's macro tuning and attack damage, to catch
/// tuning drift on the row the player notices first.
#[test]
fn legacy_baseline_pins() {
    let warden = BossBehaviorProfile::clockwork_warden();
    assert_eq!(warden.id, "clockwork_warden");
    assert_eq!(warden.attack_damage, 2);
    assert_eq!(warden.body_damage, 1);
    assert!((warden.strike_speed_scale - 0.20).abs() < f32::EPSILON);
    assert!((warden.macro_tuning.too_close_distance - 60.0).abs() < f32::EPSILON);
    assert!((warden.macro_tuning.engage_max_duration_s - 9.0).abs() < f32::EPSILON);
    let gnu = BossBehaviorProfile::gnu_ton_rider();
    assert_eq!(gnu.body_damage, 0);
    // His fists are conducted by content: every move is a `Special`.
    assert!(gnu.attack_pattern.attacks().iter().all(|attack| attack.is_special()), "{:?}", gnu.attack_pattern.attacks());
    // The Mockingbird is a conducted air chase (2026-10-06): a scripted
    // pattern of `Special`s its module performs.
    let mocker = BossBehaviorProfile::mockingbird();
    assert!(matches!(mocker.attack_pattern, BossAttackPattern::Scripted { .. }));
    assert!(mocker.attack_pattern.attacks().iter().all(|attack| attack.is_special()), "{:?}", mocker.attack_pattern.attacks());
}

/// The authored profile is a contact chase: `engage_distance = 0`, no
/// standoff ring. A center-to-center contact test cannot be met by a
/// 208px-wide body, so it would approach and never arrive.
#[test]
fn a_contact_boss_standing_against_its_target_fires_its_authored_attack() {
    use ambition_characters::brain::{
        BossAttackIntent, BossAttackProfile, BossMacroState, BossPatternCfg, BossPatternContext,
        BossPatternState,
    };
    use ambition_platformer2d_core as ae;

    let behavior =
        BossBehaviorProfile::from_data(crate::test_boss_catalog(), "smirking_behemoth_boss");
    // The Behemoth's body: its character's standing height on its sheet.
    let combat_size = ae::Vec2::new(208.0, 266.0);
    assert!(
        behavior.macro_tuning.contact_chase_mode(),
        "this test is about a CONTACT chase; the profile stopped authoring one",
    );

    let mut cfg = BossPatternCfg::neutral_test();
    cfg.aggressiveness = 1.0;
    cfg.pattern = behavior.attack_pattern.clone();
    cfg.movement = behavior.movement.clone();
    cfg.combat_size = combat_size;
    cfg.macro_tuning = behavior.macro_tuning;
    // The encounter id seeds the boss's deterministic random stream, and this
    // profile's idle beat is probabilistic, so it must be the real id for the
    // draw under test to be the shipped draw.
    cfg.encounter_id = behavior.id.clone();
    cfg.spawn = ae::Vec2::new(640.0, 400.0);

    let actor_pos = cfg.spawn;
    // An ordinary body pressed against the boss's left flank — where a player
    // who has run at this boss ends up, because contact is what stops them.
    let target_body_size = ae::Vec2::new(32.0, 64.0);
    let target_pos = ae::Vec2::new(
        actor_pos.x - (combat_size.x + target_body_size.x) * 0.5,
        actor_pos.y,
    );

    let mut state = BossPatternState::default();
    let mut intent = BossAttackIntent::default();
    let mut out = ambition_characters::actor::control::ActorControlFrame::neutral();
    let mut fired_after_s: Option<f32> = None;
    let dt = 1.0 / 60.0;
    // Ten seconds. A boss whose contact chase never closes gets one attacking
    // tick per `approach_duration_s` (8s), so this three-beat script would take
    // minutes.
    for tick in 0..600 {
        let ctx = BossPatternContext {
            encounter_phase: crate::BossEncounterPhase::Phase1,
            actor_pos,
            target_pos,
            target_body_size,
            world_size: ae::Vec2::new(1_280.0, 768.0),
            front_wall_clearance: None,
            dt,
            actor_facing: -1.0,
            actor_half_width: 0.0,
            hp_current: 100,
            hp_max: 100,
            live_attack: None,
        };
        ambition_characters::brain::boss_pattern::tick_boss_pattern(&cfg, &mut state, &ctx, &mut out, &mut intent);
        let fired = intent
            .active_profile
            .as_ref()
            .or(intent.telegraph_profile.as_ref());
        if let (None, Some(profile)) = (fired_after_s, fired) {
            assert_eq!(
                *profile,
                BossAttackProfile::Special("eye_beam".to_string()),
                "the only attack this boss authors is the eye beam",
            );
            fired_after_s = Some(tick as f32 * dt);
        }
    }

    assert_eq!(
        state.macro_state,
        BossMacroState::Engage,
        "a target touching the boss has closed its contact chase",
    );
    let fired_after_s = fired_after_s.expect(
        "a contact boss standing against its target must reach its authored attack within 10s",
    );
    assert!(
        fired_after_s < 10.0,
        "the eye beam arrived at {fired_after_s}s",
    );
}
