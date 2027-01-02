use super::*;

fn special_key(key: &str) -> SpecialActionSpec {
    SpecialActionSpec::Special(key.to_string())
}

#[test]
fn special_action_spec_round_trips_through_ron() {
    // Validates the serde derive for content-technique action identifiers. The
    // boss moveset now carries those identifiers as ordinary move effects, while
    // other actors may still author the same generic SpecialActionSpec in RON.
    let spec = SpecialActionSpec::Special("eye_beam".to_string());
    let serialized = ron::to_string(&spec).expect("SpecialActionSpec should serialize to RON");
    let restored: SpecialActionSpec =
        ron::from_str(&serialized).expect("SpecialActionSpec should deserialize from RON");
    assert_eq!(spec, restored);
}

#[test]
fn use_behavior_decides_throw_on_plain_attack() {
    // Auto derives from the verbs: a verb-bearing weapon keeps; a verb-less
    // item throws (the legacy is_pure_throwable rule).
    let axe = HeldItemSpec {
        script: None,
        id: "axe".into(),
        melee: Some(MeleeActionSpec::Swipe(SwipeSpec {
            windup_s: 0.2,
            active_s: 0.1,
            recover_s: 0.3,
            damage: 3,
            reach_px: 60.0,
            half_height_px: crate::brain::action_set::SWING_HALF_HEIGHT_PX,
            armored: false,
        })),
        ranged: None,
        use_behavior: HeldUseBehavior::Auto,
        rebinds: Default::default(),
    };
    assert!(
        !axe.throws_on_plain_attack(),
        "a verb-bearing Auto item keeps on use"
    );

    let bare = HeldItemSpec {
        script: None,
        id: "rock".into(),
        melee: None,
        ranged: None,
        use_behavior: HeldUseBehavior::Auto,
        rebinds: Default::default(),
    };
    assert!(
        bare.throws_on_plain_attack(),
        "a verb-less Auto item throws on use"
    );

    // Explicit behaviors override the Auto derivation.
    let use_system = HeldItemSpec {
        use_behavior: HeldUseBehavior::UseSystem,
        ..bare.clone()
    };
    assert!(
        !use_system.throws_on_plain_attack(),
        "a UseSystem ability is not thrown by a plain Attack"
    );
    let throw = HeldItemSpec {
        use_behavior: HeldUseBehavior::ThrowOnUse,
        ..axe.clone()
    };
    assert!(
        throw.throws_on_plain_attack(),
        "ThrowOnUse throws even a verb-bearing item"
    );

    // The wired abilities are UseSystem (so a plain Attack drives them, not a throw).
    for id in [
        "grapple",
        "mark_recall",
        "shockwave",
        "volley",
        "puppy_slug_gun",
    ] {
        assert!(
            !crate::held_items::test_held_item(id).throws_on_plain_attack(),
            "{id} should be use-on-attack, not throw-on-attack"
        );
    }
    // The throwables / weapons are not use-system → throw vs keep per Auto.
    assert!(crate::held_items::test_held_item("bomb").throws_on_plain_attack());
    assert!(!crate::held_items::test_held_item("gun_sword")
        .throws_on_plain_attack());
}

#[test]
fn resolve_returns_predictable_request_count_per_intent_subset() {
    // Table-driven coverage: every combo of melee/fire/special bits → predictable request
    // count. Pins that the flat special arm is gone.
    let actions = ActionSet {
        melee: Some(MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT)),
        ranged: Some(RangedActionSpec::bolt(500.0, 1)),
        special: Some(special_key("bubble_shield")),
        ..Default::default()
    };
    let cases = [
        (false, false, false, 0),
        (true, false, false, 1),
        (false, true, false, 1),
        (false, false, true, 0), // special is moveset-resolved, not here
        (true, true, false, 2),
        (true, false, true, 1), // only the melee emits
        (false, true, true, 1), // only the fire emits
        (true, true, true, 2),  // melee + fire; special is the moveset's
    ];
    for (melee, fire, special, expected) in cases {
        let mut frame = crate::actor::control::ActorControlFrame::neutral();
        frame.set_melee_pressed(melee);
        frame.fire = if fire {
            Some(crate::actor::control::ActorFireRequest::world_space(
                ae::Vec2::new(1.0, 0.0),
            ))
        } else {
            None
        };
        frame.set_special_pressed(special);
        let reqs = resolve(&actions, &frame, &ae::BodyKinematics::default()).collect::<Vec<_>>();
        assert_eq!(
            reqs.len(),
            expected,
            "melee={} fire={} special={}",
            melee,
            fire,
            special,
        );
    }
}

#[test]
fn resolve_emits_a_melee_request_for_a_dedicated_pogo_press() {
    // Dropping this made the dedicated pogo button dead after the melee-unification
    // (gravity_symmetry's pogo test caught it end-to-end).
    let actions = ActionSet {
        melee: Some(MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT)),
        ..Default::default()
    };
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.set_pogo_pressed(true);
    assert!(
        frame.wants_any_action(),
        "a pogo-only frame genuinely wants an action"
    );
    let reqs = resolve(&actions, &frame, &ae::BodyKinematics::default()).collect::<Vec<_>>();
    assert_eq!(
        reqs.len(),
        1,
        "the dedicated pogo press emits one Melee request"
    );
    assert!(
        matches!(reqs[0], ActionRequest::Melee { .. }),
        "the pogo press resolves to a Melee swing (its AirDown intent is set downstream)"
    );

    // A body with NO melee capability emits nothing on a pogo press (can't pogo).
    let no_melee = ActionSet {
        melee: None,
        ..Default::default()
    };
    assert!(resolve(&no_melee, &frame, &ae::BodyKinematics::default()).next().is_none());
}

#[test]
fn resolve_with_only_ranged_capability_ignores_melee_intent() {
    // ActionSet with ranged-only capability + frame intent
    // melee_pressed+fire returns Ranged only. Pins the
    // capability gate so a brain that emits melee intent on
    // a ranged-only actor doesn't accidentally spawn a hitbox.
    let actions = ActionSet {
        ranged: Some(RangedActionSpec::bolt(500.0, 1)),
        ..Default::default()
    };
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.fire = Some(crate::actor::control::ActorFireRequest::world_space(
        ae::Vec2::new(1.0, 0.0),
    ));
    let reqs = resolve(&actions, &frame, &ae::BodyKinematics::default()).collect::<Vec<_>>();
    assert_eq!(reqs.len(), 1);
    assert!(matches!(reqs[0], ActionRequest::Ranged { .. }));
}

#[test]
fn resolve_passes_attack_axis_through_to_melee_request() {
    // Player tilt (up-tilt / down-air / back-air) carries
    // direction in frame.attack_axis; resolver threads it
    // through so the EFFECTS-stage spawn picks the right
    // hitbox shape.
    let actions = ActionSet {
        melee: Some(MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT)),
        ..Default::default()
    };
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.facing = 1.0;
    frame.attack_axis = ae::LocalAxes::new(0.0, -1.0); // up-tilt
    let reqs = resolve(&actions, &frame, &ae::BodyKinematics::default()).collect::<Vec<_>>();
    match reqs[0] {
        ActionRequest::Melee { attack_axis, .. } => {
            assert_eq!(attack_axis, ae::LocalAxes::new(0.0, -1.0));
        }
        _ => panic!("expected Melee"),
    }
}

#[test]
fn resolve_peaceful_action_set_emits_nothing_for_full_intent() {
    // ActionSet::peaceful() has no melee/ranged/special. Even
    // if the brain emits every intent verb, the resolver
    // returns an empty vec — peaceful actors stay peaceful
    // even under arbitrary brain input. Pins the "ActionSet
    // is the authority on capability" invariant.
    let actions = ActionSet::peaceful();
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.fire = Some(crate::actor::control::ActorFireRequest::world_space(
        ae::Vec2::new(1.0, 0.0),
    ));
    frame.set_special_pressed(true);
    let reqs = resolve(&actions, &frame, &ae::BodyKinematics::default()).collect::<Vec<_>>();
    assert!(
        reqs.is_empty(),
        "ActionSet::peaceful produces no requests regardless of intent"
    );
}

#[test]
fn resolve_melee_uses_the_accepted_pose_instead_of_requested_facing() {
    let actions = ActionSet {
        melee: Some(MeleeActionSpec::Swipe(SwipeSpec::STRIKER_DEFAULT)),
        ..Default::default()
    };
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.set_melee_pressed(true);
    frame.facing = 1.0;
    let body = ae::BodyKinematics { pos: ae::Vec2::new(10.0, 5.0), facing: -1.0, ..Default::default() };
    let reqs = resolve(&actions, &frame, &body).collect::<Vec<_>>();
    assert_eq!(reqs.len(), 1);
    match reqs[0] {
        ActionRequest::Melee {
            spec,
            origin,
            facing,
            ..
        } => {
            assert!(matches!(spec, MeleeActionSpec::Swipe(_)));
            assert_eq!(origin, ae::Vec2::new(10.0, 5.0));
            assert_eq!(facing, -1.0);
        }
        _ => panic!("expected Melee request"),
    }
}

#[test]
fn resolve_fire_pressed_emits_ranged_request() {
    let actions = ActionSet {
        ranged: Some(RangedActionSpec::rock(400.0, 1)),
        ..Default::default()
    };
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.fire = Some(crate::actor::control::ActorFireRequest::world_space(
        ae::Vec2::new(1.0, 0.0),
    ));
    let reqs = resolve(&actions, &frame, &ae::BodyKinematics::default()).collect::<Vec<_>>();
    assert_eq!(reqs.len(), 1);
    match &reqs[0] {
        ActionRequest::Ranged {
            spec,
            fire: crate::actor::control::ActorFireRequest { dir, dir_policy, .. },
            ..
        } => {
            assert_eq!(spec.speed(), 400.0);
            assert_eq!(*dir, ae::Vec2::new(1.0, 0.0));
            assert_eq!(*dir_policy, ae::GameplayFramePolicy::WorldSpace);
        }
        _ => panic!("expected Ranged"),
    }
}

#[test]
fn resolve_preserves_controlled_body_local_fire_policy() {
    let actions = ActionSet {
        ranged: Some(RangedActionSpec::bolt(500.0, 1)),
        ..Default::default()
    };
    let mut frame = crate::actor::control::ActorControlFrame::neutral();
    frame.fire = Some(
        crate::actor::control::ActorFireRequest::controlled_body_local(
            ae::Vec2::new(0.0, -1.0),
        ),
    );
    let reqs = resolve(&actions, &frame, &ae::BodyKinematics::default()).collect::<Vec<_>>();
    match &reqs[0] {
        ActionRequest::Ranged {
            fire: crate::actor::control::ActorFireRequest { dir, dir_policy, .. }, ..
        } => {
            assert_eq!(*dir, ae::Vec2::new(0.0, -1.0));
            assert_eq!(*dir_policy, ae::GameplayFramePolicy::ControlledBodyLocal);
        }
        _ => panic!("expected Ranged"),
    }
}

// ── A CHARGED SHOT IS A DIFFERENT SHOT ───────────────────────────────────────

fn charging_cannon() -> RangedActionSpec {
    RangedActionSpec::bolt(500.0, 4)
        .with_flight(ProjectileFlight::STRAIGHT)
        .with_charge(RangedCharge {
            damage_mult: 3.0,
            speed_mult: 1.5,
            size_mult: 2.0,
            launch_mult: 1.0,
            visuals: vec!["t1".into(), "t2".into(), "t3".into()],
        })
}

/// A tap is the shot the fighter always had; a full hold is the whole ladder.
#[test]
fn a_charge_scales_the_shot_it_releases() {
    let base = charging_cannon();
    let tap = base.at_charge(0.0);
    assert_eq!(tap.damage, base.damage, "a tap paid a charge it never held");
    assert_eq!(tap.speed, base.speed);
    assert_eq!(
        tap.flight.map(|f| f.half_extent),
        base.flight.map(|f| f.half_extent)
    );

    let full = base.at_charge(1.0);
    assert_eq!(full.damage, 12, "4 damage at a 3x hold");
    assert!((full.speed - 750.0).abs() < 1e-3, "{}", full.speed);
    let grown = full.flight.expect("the fixture authors flight").half_extent;
    let plain = base.flight.expect("the fixture authors flight").half_extent;
    assert!(
        (grown.x - plain.x * 2.0).abs() < 1e-3 && (grown.y - plain.y * 2.0).abs() < 1e-3,
        "the hit volume did not grow with the ball: {grown:?} vs {plain:?}"
    );

    // Halfway is halfway, not a step: damage is continuous even though the
    // LOOK is not.
    assert_eq!(base.at_charge(0.5).damage, 8);
}

/// ⛔ A SPEC WITH NO LADDER IS UNTOUCHED AT EVERY FRACTION. Every ranged action
/// that existed before charging did takes this path, and a change here is a
/// silent buff to the whole cast.
#[test]
fn a_shot_that_does_not_charge_is_the_same_shot_at_every_fraction() {
    let plain = RangedActionSpec::bolt(500.0, 4).with_flight(ProjectileFlight::STRAIGHT);
    assert!(
        plain.charge.is_none(),
        "the fixture opted in, so this proves nothing"
    );
    for fraction in [0.0, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(
            plain.at_charge(fraction),
            plain,
            "an uncharged shot changed at fraction {fraction}"
        );
    }
}

/// The LOOK steps, and the top of the ladder is reachable.
///
/// ⛔ THE POISON IS `1.0`. Indexing by `fraction * len` without the clamp runs
/// one past the end at a full charge, which is the tier a player only ever sees
/// after doing the thing the mechanic asks of them.
#[test]
fn the_visual_tier_steps_and_a_full_charge_reaches_the_last_rung() {
    let cannon = charging_cannon();
    let tier = |f: f32| cannon.at_charge(f).visual.expect("the ladder names a look");
    assert_eq!(tier(0.0), "t1");
    assert_eq!(tier(0.32), "t1");
    assert_eq!(tier(0.34), "t2");
    assert_eq!(tier(0.67), "t3");
    assert_eq!(
        tier(1.0),
        "t3",
        "a full charge fell off the end of the ladder"
    );

    // An empty ladder keeps whatever look the shot already had.
    let mut no_looks = charging_cannon();
    no_looks.visual = Some("plain".into());
    no_looks
        .charge
        .as_mut()
        .expect("authored above")
        .visuals
        .clear();
    assert_eq!(no_looks.at_charge(1.0).visual.as_deref(), Some("plain"));
}

/// ⭐⭐ THE PRODUCTION CONSTRUCTOR'S OWN NUMBERS, because the dynamics test
/// cannot reach them.
///
/// ⛔⛔ `a_boomerang_turns_around_and_returns_to_where_it_was_thrown` lives in
/// `ambition_projectiles`, which does not depend on this crate, so it hand-writes
/// `boomerang_return_s = OUT_S` and `max_lifetime = OUT_S * 2.0` and drives the
/// integrator with those. That proves the PHYSICS and pins nothing about what
/// content actually gets: restoring the old `+ 0.15` here would leave every
/// dynamics assertion green while the shipped ponytail expired 79px behind the
/// hand again.
///
/// ⭐ SO THIS ASSERTS THE RULE, NOT A NUMBER. The return acceleration is
/// `-v0 / out_s`, which puts the shot back at the throw point at exactly
/// `2 · out_s` — there is no tuning term that could be right. Across the range,
/// because a single sample cannot tell `2·out_s` from `out_s + 0.34`.
#[test]
fn the_boomerang_constructor_authors_exactly_the_round_trip() {
    for out_s in [0.25_f32, 0.34, 0.5, 1.0] {
        let flight = ProjectileFlight::boomerang(out_s);
        assert_eq!(
            flight.boomerang_return_s,
            Some(out_s),
            "the turnaround is not where the caller asked for it"
        );
        assert_eq!(
            flight.max_lifetime,
            out_s * 2.0,
            "`boomerang({out_s})` lives {} seconds where the round trip takes \
             {} — a tail that outlives its return flies on PAST the hand that \
             threw it, backwards and fast, which is what the old `+ 0.15` did",
            flight.max_lifetime,
            out_s * 2.0,
        );
    }
}
