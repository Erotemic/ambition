use crate::attack_moveset::{bind_possessed_verbs, boss_attack_moveset};
use crate::behavior::BossBehaviorProfileExt;
use ambition_characters::brain::boss_pattern::BossBeat;
use ambition_characters::brain::{BossAttackProfile, BossCapability};

fn bound(
    behavior: &crate::pattern::profile::BossBehaviorProfile,
    cap: &BossCapability,
) -> Vec<(String, String)> {
    let mut moveset = boss_attack_moveset(
        &BossBeat::of_capability(cap, &[]),
        behavior,
        ambition_platformer2d_core::Vec2::new(80.0, 80.0),
    )
    .expect("a boss with strikes has a moveset");
    bind_possessed_verbs(&mut moveset, behavior, cap);
    moveset.0.verbs.into_iter().collect()
}

/// The verbs a driver presses: the authored `possessed_verbs` where the boss
/// authors them, its primary strike and signature special (Up and Attack) where it does not,
/// and never a verb whose move the moveset lacks.
#[test]
fn possessed_verbs_bind_authored_moves_then_the_fixed_mapping() {
    let rider = crate::pattern::profile::BossBehaviorProfile::from_data(
        crate::test_boss_catalog(),
        "gnu_ton_rider",
    );
    let rider_cap = BossCapability {
        specials: ["demonstrate", "stomp", "apple_rain"]
            .map(|key| (BossAttackProfile::Special(key.to_string()), 1.0))
            .to_vec(),
    };
    // `attack_forward` names `pendulum`, which this repertoire does not hold.
    assert_eq!(
        bound(&rider, &rider_cap),
        [("attack", "demonstrate"), ("attack_down", "stomp"), ("attack_up", "apple_rain")]
            .map(|(verb, id)| (verb.to_string(), id.to_string()))
            .to_vec()
    );

    let warden = crate::pattern::profile::BossBehaviorProfile::clockwork_warden();
    assert!(warden.possessed_verbs.is_empty());
    let warden_cap = BossCapability {
        specials: vec![
            (BossAttackProfile::Strike("floor_slam".to_string()), 0.3),
            (BossAttackProfile::Special("overfit_volley".to_string()), 2.0),
        ],
    };
    assert_eq!(
        bound(&warden, &warden_cap),
        [("attack", "floor_slam"), ("attack_up", "overfit_volley")]
            .map(|(verb, id)| (verb.to_string(), id.to_string()))
            .to_vec()
    );
}
