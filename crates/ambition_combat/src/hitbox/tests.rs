//! Unit tests for hitbox AABB resolution and the despawn/overlap lifecycle.

use super::*;
use bevy::prelude::*;

/// A FRESH ATTACKER'S RAGE FACTOR. Every resolver test in this file is about
/// the PERCENT curve; pinning rage to its baseline keeps the two mechanics
/// from multiplying into each other's readings. Rage's own arms live beside
/// the rule they exercise, in `rage_tests` and `rage_and_throws`.
const NO_RAGE: f32 = 1.0;

fn dummy_entity() -> Entity {
    Entity::from_raw_u32(42).expect("nonzero raw entity index")
}

/// One resolved launch under one curve, so the tests below compare ROADS
/// rather than restating the call five times.
#[cfg(test)]
fn launch_under(base: f32, growth: Option<f32>, curve: crate::rules::GrowthBaseCurve) -> f32 {
    match resolved_hitbox_knockback_magnitude(
        HitboxKnockback::LaunchSpeed { base, growth },
        100,
        1.0,
        0.02,
        1.25,
        curve,
        1.0,
        NO_RAGE,
    ) {
        HitKnockbackMagnitude::LaunchSpeed(speed) => speed,
        other => panic!("a launch volume resolved as {other:?}"),
    }
}

/// A DECLARED KILL CURVE REACHES BOTH AUTHORING ROADS, AND LEAVES A JAB ALONE.
///
/// ⛔ THE RATIO IS THE ASSERTION, not the absolute speed. A law that steepened
/// only the explicitly-authored road — the drift the production comment beside
/// this warns about — would still make every number here bigger, and only
/// comparing each road's PERCENT TERM against the curve's own factor catches
/// it. Measured 2026-09-13: the roster is genuinely split, 38 of 40 volumes
/// authoring their own growth and the rest falling back to the ruleset.
#[test]
fn the_kill_curve_reaches_both_authoring_roads_and_leaves_a_jab_alone() {
    let curve = crate::rules::GrowthBaseCurve {
        pivot: 48.0,
        exponent: 0.25,
        ceiling: 1.40,
    };
    let identity = crate::rules::GrowthBaseCurve::IDENTITY;

    for (growth, road) in [(Some(3.10), "authored"), (None, "ruleset fallback")] {
        let curved = launch_under(160.0, growth, curve);
        let flat = launch_under(160.0, growth, identity);
        assert!(
            flat > 160.0,
            "the {road} road has no percent term to steepen, so this \
             comparison would prove nothing"
        );
        let ratio = (curved - 160.0) / (flat - 160.0);
        assert!(
            (ratio - 1.3512).abs() < 0.001,
            "the {road} road took factor {ratio}, not the curve's 1.3512"
        );
    }

    // A JAB-SIZED BASE IS UNTOUCHED, which is what makes this a kill-move knob
    // rather than a roster-wide knockback raise.
    assert_eq!(
        launch_under(48.0, Some(1.05), curve),
        launch_under(48.0, Some(1.05), identity),
        "a pivot-sized jab was steepened"
    );
}

/// THE CURVE TOUCHES NEITHER OTHER KNOCKBACK UNIT.
///
/// A feel scale has no `base + growth * percent` to decompose, and an authored
/// `Some(0.0)` is the documented way to say "this launch ignores percent".
/// Checked at 300%, where a resurrected growth term could not hide.
#[test]
fn the_kill_curve_leaves_feel_scales_and_fixed_knockback_exactly_alone() {
    let curve = crate::rules::GrowthBaseCurve {
        pivot: 48.0,
        exponent: 0.25,
        ceiling: 1.40,
    };
    assert_eq!(
        resolved_hitbox_knockback_magnitude(
            HitboxKnockback::FeelScale(1.6),
            300,
            1.0,
            0.02,
            1.25,
            curve,
            1.0,
            NO_RAGE,
        ),
        HitKnockbackMagnitude::FeelScale(1.6),
        "a declared kill curve reached a PvE feel scale, which has no percent \
         term for it to act on"
    );
    match resolved_hitbox_knockback_magnitude(
        HitboxKnockback::LaunchSpeed {
            base: 160.0,
            growth: Some(0.0),
        },
        300,
        1.0,
        0.02,
        1.25,
        curve,
        1.0,
        NO_RAGE,
    ) {
        HitKnockbackMagnitude::LaunchSpeed(speed) => assert_eq!(
            speed, 160.0,
            "authored fixed knockback grew a percent term at 300%: the one \
             value the law documents as un-scalable"
        ),
        other => panic!("a fixed-knockback volume resolved as {other:?}"),
    }
}

/// RAGE RIDES A GROWING LAUNCH AND STOPS AT A SET ONE.
///
/// ⭐ RAGE IS RESOLVED HERE RATHER THAN AT THE CALLER, and this is why: the
/// caller holds a `HitboxKnockback` whose growth may be authored or may be the
/// ruleset fallback, and only after that collapse can anything tell a set
/// launch from a weak one. The old caller multiplied every `LaunchSpeed` by
/// rage, so `Some(0.0)` — the documented way to author a launch that ignores
/// percent — grew a percent dependence through the ATTACKER'S meter instead of
/// the victim's.
///
/// ⛔ BOTH ARMS READ OFF THE SAME CALL. A set arm alone would pass against a
/// resolver that had simply stopped raging anything.
#[test]
fn rage_rides_a_growing_launch_and_stops_at_a_set_one() {
    let resolve = |growth: Option<f32>, rage: f32| {
        match resolved_hitbox_knockback_magnitude(
            HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth,
            },
            100,
            1.0,
            0.02,
            1.0,
            crate::rules::GrowthBaseCurve::IDENTITY,
            1.0,
            rage,
        ) {
            HitKnockbackMagnitude::LaunchSpeed(speed) => speed,
            other => panic!("a launch volume resolved as {other:?}"),
        }
    };

    assert_eq!(resolve(Some(2.0), NO_RAGE), 320.0);
    assert_eq!(
        resolve(Some(2.0), 1.5),
        480.0,
        "a raging attacker's growing launch took no multiplier"
    );

    assert_eq!(resolve(Some(0.0), NO_RAGE), 120.0);
    assert_eq!(
        resolve(Some(0.0), 1.5),
        120.0,
        "rage moved a SET launch — the one the author wrote `Some(0.0)` to make \
         the same at every percent"
    );
}

#[test]
fn hitbox_knockback_units_remain_distinct() {
    assert_eq!(
        resolved_hitbox_knockback_magnitude(
            HitboxKnockback::FeelScale(1.6),
            80,
            2.0,
            0.0,
            1.0,
            crate::rules::GrowthBaseCurve::IDENTITY,
            1.0,
            NO_RAGE,
        ),
        HitKnockbackMagnitude::FeelScale(1.6),
        "world damage-box feel scales do not become engine-unit speeds"
    );
    assert_eq!(
        resolved_hitbox_knockback_magnitude(
            HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth: Some(2.0),
            },
            30,
            2.0,
            0.0,
            1.0,
            crate::rules::GrowthBaseCurve::IDENTITY,
            1.0,
            NO_RAGE,
        ),
        HitKnockbackMagnitude::LaunchSpeed(150.0),
        "melee launch speed growth resolves in engine units"
    );
}

/// FollowOwner anchor re-resolves position each tick: moving
/// the owner moves the hitbox without per-frame component update.
#[test]
fn follow_owner_hitbox_aabb_tracks_owner_position() {
    let hitbox = Hitbox { status: None,
        properties: Default::default(),
        strike_sfx: None,
        owner: dummy_entity(),
        source: HitSide::Enemy,
        anchor: HitboxAnchor::FollowOwner {
            local_offset: ae::Vec2::new(-20.0, 0.0),
        },
        half_extent: ae::Vec2::new(10.0, 10.0),
        shape: None,
        facing: 1.0,
        damage: 1,
        knockback: crate::strike::HitboxKnockback::FeelScale(0.0),
        launch_dir: None,
        frame_down: ae::Vec2::new(0.0, 1.0),
        reaction: None,
        guard: Default::default(),
    };
    let aabb_a = hitbox.world_aabb(Some(&ambition_platformer2d_core::BodyKinematics { pos: ae::Vec2::new(100.0, 100.0), ..Default::default() })).unwrap();
    let aabb_b = hitbox.world_aabb(Some(&ambition_platformer2d_core::BodyKinematics { pos: ae::Vec2::new(200.0, 100.0), ..Default::default() })).unwrap();
    assert_eq!(aabb_a.center(), ae::Vec2::new(80.0, 100.0));
    assert_eq!(aabb_b.center(), ae::Vec2::new(180.0, 100.0));
    // Half-extent translates into a full-size AABB; the local
    // offset doesn't change shape.
    assert_eq!(aabb_a.half_size(), ae::Vec2::new(10.0, 10.0));
}

/// World anchor is a fixed world rectangle regardless of owner.
#[test]
fn world_anchor_hitbox_ignores_owner_position() {
    let hitbox = Hitbox { status: None,
        properties: Default::default(),
        strike_sfx: None,
        owner: dummy_entity(),
        source: HitSide::Boss,
        anchor: HitboxAnchor::World {
            center: ae::Vec2::new(500.0, 600.0),
        },
        half_extent: ae::Vec2::new(40.0, 40.0),
        shape: None,
        facing: 1.0,
        damage: 1,
        knockback: crate::strike::HitboxKnockback::FeelScale(0.0),
        launch_dir: None,
        frame_down: ae::Vec2::new(0.0, 1.0),
        reaction: None,
        guard: Default::default(),
    };
    let aabb_a = hitbox.world_aabb(Some(&ambition_platformer2d_core::BodyKinematics { pos: ae::Vec2::new(0.0, 0.0), ..Default::default() })).unwrap();
    let aabb_b = hitbox.world_aabb(Some(&ambition_platformer2d_core::BodyKinematics { pos: ae::Vec2::new(9999.0, 9999.0), ..Default::default() })).unwrap();
    assert_eq!(aabb_a.center(), ae::Vec2::new(500.0, 600.0));
    assert_eq!(aabb_b.center(), ae::Vec2::new(500.0, 600.0));
}

/// `tick_and_despawn_hitboxes` advances `remaining_s` by
/// `world_time.sim_dt()` and despawns when it hits zero. A
/// short-lifetime hitbox should not survive a single tick at
/// the default 1/60s sim dt.
fn make_app_with_sim_dt(sim_dt: f32) -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.init_resource::<WorldTime>();
    // WorldTime::default() leaves sim_dt = 0, which would
    // freeze every gameplay timer; bump it so the despawn
    // assertions actually advance the lifetime.
    let mut world_time = app.world_mut().resource_mut::<WorldTime>();
    world_time.set_sim_dt(sim_dt);
    world_time.set_wall_dt(sim_dt);
    app
}

#[test]
fn tick_and_despawn_drops_expired_hitboxes() {
    let mut app = make_app_with_sim_dt(0.05);
    app.add_systems(Update, tick_and_despawn_hitboxes);
    let hitbox = app
        .world_mut()
        .spawn((
            Hitbox { status: None,
                properties: Default::default(),
                strike_sfx: None,
                owner: dummy_entity(),
                source: HitSide::Enemy,
                anchor: HitboxAnchor::FollowOwner {
                    local_offset: ae::Vec2::ZERO,
                },
                half_extent: ae::Vec2::new(10.0, 10.0),
                shape: None,
                facing: 1.0,
                damage: 1,
                knockback: crate::strike::HitboxKnockback::FeelScale(0.0),
                launch_dir: None,
                frame_down: ae::Vec2::new(0.0, 1.0),
                reaction: None,
                guard: Default::default(),
            },
            HitboxLifetime { remaining_s: 0.01 },
            HitboxHits::default(),
        ))
        .id();
    // 50ms sim_dt burns through the 10ms lifetime in one tick.
    app.update();
    assert!(
        app.world().get_entity(hitbox).is_err(),
        "hitbox entity should be despawned after lifetime expired",
    );
}

/// A hitbox with `remaining_s` larger than one tick should
/// stay alive after a single update.
#[test]
fn tick_and_despawn_keeps_live_hitboxes() {
    let mut app = make_app_with_sim_dt(0.05);
    app.add_systems(Update, tick_and_despawn_hitboxes);
    let hitbox = app
        .world_mut()
        .spawn((
            Hitbox { status: None,
                properties: Default::default(),
                strike_sfx: None,
                owner: dummy_entity(),
                source: HitSide::Enemy,
                anchor: HitboxAnchor::FollowOwner {
                    local_offset: ae::Vec2::ZERO,
                },
                half_extent: ae::Vec2::new(10.0, 10.0),
                shape: None,
                facing: 1.0,
                damage: 1,
                knockback: crate::strike::HitboxKnockback::FeelScale(0.0),
                launch_dir: None,
                frame_down: ae::Vec2::new(0.0, 1.0),
                reaction: None,
                guard: Default::default(),
            },
            HitboxLifetime { remaining_s: 5.0 },
            HitboxHits::default(),
        ))
        .id();
    app.update();
    assert!(
        app.world().get_entity(hitbox).is_ok(),
        "hitbox with multi-second lifetime should survive a single tick",
    );
}

#[derive(Resource, Default)]
struct CapturedHits(Vec<HitEvent>);

impl CapturedHits {
    /// The hits that name a body. A body-owned strike publishes one of these per
    /// contact its shared resolver actually selected — and these are the only
    /// events any assertion about VICTIMS should count.
    fn body_hits(&self) -> Vec<&HitEvent> {
        self.0
            .iter()
            .filter(|e| matches!(e.target, HitTarget::Body(_)))
            .collect()
    }

    /// The unresolved half of the same strike: the geometry broadcast for the
    /// things a body resolver cannot name (a breakable, a boss encounter).
    fn unresolved_feature_hits(&self) -> Vec<&HitEvent> {
        self.0
            .iter()
            .filter(|e| matches!(e.target, HitTarget::UnresolvedFeatures))
            .collect()
    }


}

#[derive(Resource, Default)]
struct CapturedLandedHits(Vec<LandedBodyHit>);

fn capture_hits(mut reader: MessageReader<HitEvent>, mut cap: ResMut<CapturedHits>) {
    for e in reader.read() {
        cap.0.push(e.clone());
    }
}

fn capture_landed_hits(
    mut reader: MessageReader<LandedBodyHit>,
    mut cap: ResMut<CapturedLandedHits>,
) {
    cap.0.extend(reader.read().cloned());
}

#[derive(Resource, Default)]
struct CapturedParries(Vec<ParriedBodyHit>);

fn capture_parries(mut reader: MessageReader<ParriedBodyHit>, mut cap: ResMut<CapturedParries>) {
    cap.0.extend(reader.read().copied());
}

/// Structural tangibility gate: a dead body is an intangible corpse — a swing passes through it,
/// producing NO hit event. A live body in the exact same spot IS struck and emits one, so the
/// silence is the tangibility gate, not the geometry. Removing the `is_corpse` skip in
/// `apply_hitbox_damage` reintroduces the phantom hit (and, through it, the corpse flash).
#[test]
fn a_dead_victim_is_intangible_to_a_swing() {
    use ambition_characters::actor::{BodyHealth, Health};

    fn arena_with_victim_hp(current: i32) -> (App, Entity) {
        let mut relations = FactionRelations::default();
        relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
        let (mut app, victim) = arena_hitbox_app(relations, ActorFaction::Boss);
        app.world_mut()
            .entity_mut(victim)
            .insert(BodyHealth::new(Health {
                current,
                max: 3,
                invulnerable: Default::default(),
            }));
        app.update();
        (app, victim)
    }

    // Live control: HP 3 → the swing lands and emits exactly one hit event.
    let (live, _) = arena_with_victim_hp(3);
    assert_eq!(
        live.world().resource::<CapturedHits>().body_hits().len(),
        1,
        "a living body in the swing is struck"
    );

    // Corpse: HP 0 → intangible. No hit ON THE BODY, so nothing downstream
    // presents an impact at it. the swing itself still occurs and still
    // publishes its unresolved half — intangibility is a property of the corpse,
    // not a cancellation of the attack.
    let (dead, _) = arena_with_victim_hp(0);
    let captured = dead.world().resource::<CapturedHits>();
    assert!(
        captured.body_hits().is_empty(),
        "a corpse is not a hurtbox — the swing passes through, no hit lands"
    );
}

/// ⛔⛔ A BODY WAITING OUT ITS DEATH BEAT IS NOT A HURTBOX EITHER — AND IT IS
/// SPECIFICALLY NOT A CORPSE.
///
/// `OutOfPlay` promises the world's hands are off a body, and D201 made it
/// body-generic rather than player-only. The tangibility gate above could not
/// see it: `spend_fighter_stocks` calls `health.reset()` the instant the stock
/// is spent — a fighter comes back FRESH — so for the whole interlude the body
/// reads ALIVE while being explicitly out of the fight. It could be struck, it
/// could shield, the attacker got a connect, and the percent it accumulated came
/// back with it on its next stock.
///
/// ⭐ THE ARMS ARE THE SAME BODY, FULL HP, ONE COMPONENT APART. The live control
/// is what makes this the `OutOfPlay` gate rather than the geometry or the
/// health — both bodies are at HP 3 and both are in the swing.
#[test]
fn a_body_waiting_out_its_death_beat_is_intangible_though_it_is_at_full_health() {
    use ambition_characters::actor::{BodyHealth, Health};

    fn arena(out_of_play: bool) -> App {
        let mut relations = FactionRelations::default();
        relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
        let (mut app, victim) = arena_hitbox_app(relations, ActorFaction::Boss);
        app.world_mut()
            .entity_mut(victim)
            .insert(BodyHealth::new(Health {
                current: 3,
                max: 3,
                invulnerable: Default::default(),
            }));
        if out_of_play {
            app.world_mut()
                .entity_mut(victim)
                .insert(crate::death_rules::OutOfPlay);
        }
        app.update();
        app
    }

    assert_eq!(
        arena(false)
            .world()
            .resource::<CapturedHits>()
            .body_hits()
            .len(),
        1,
        "a living body in the swing is struck, so the silence below is the \
         `OutOfPlay` gate and not the geometry"
    );
    assert!(
        arena(true)
            .world()
            .resource::<CapturedHits>()
            .body_hits()
            .is_empty(),
        "a body waiting out its death beat was struck. It is at FULL HEALTH — \
         the stock spend resets the meter so the fighter returns fresh — so the \
         corpse gate could never have caught it, and the hit it took came back \
         with it as percent on the next stock"
    );
}

/// A detached strike resolves bodies and leaves feature routing to its consumer.
#[test]
fn a_detached_strike_resolves_bodies_before_publishing_its_feature_remainder() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    let owner = app
        .world_mut()
        .spawn(body_box(ae::CenteredAabb::new(
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(12.0, 16.0),
        )))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            anchor: HitboxAnchor::World {
                center: ae::Vec2::new(200.0, 80.0),
            },
            half_extent: ae::Vec2::new(60.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: 5,
            knockback: crate::strike::HitboxKnockback::FeelScale(1.0),
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    let victim = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(200.0, 80.0));
    app.update();
    let cap = app.world().resource::<CapturedHits>();
    assert_eq!(
        cap.body_hits().len(),
        1,
        "the body contact resolves once"
    );
    assert!(
        matches!(cap.0[0].source, HitSource::Melee),
        "carries an attacker-side player source so apply_feature_hit_events applies it"
    );
    assert!(cap.0[0].source.seeks_victims());
    assert!(
        cap.0.iter().any(|hit| hit.target == HitTarget::Body(victim))
            && cap.0.iter().any(|hit| hit.target == HitTarget::UnresolvedFeatures),
        "body damage and the feature remainder have distinct recipients"
    );
    assert_eq!(cap.0[0].damage, 5);
}

/// ⛔⛔ A WORLD-ANCHORED BOX WHOSE OWNER IS GONE STILL RESOLVES — and until
/// 2026-09-05 it did not, which made every thrown-item blast in the smash demo a
/// ghost.
///
/// The owner's position was resolved at the top of the loop and `continue`d on
/// failure, BEFORE any anchor was consulted. But `world_volume` reads
/// `HitboxAnchor::World { center }` and ignores the owner's position entirely,
/// so the requirement was never real for this anchor. ⇒ A bomb or a mine names
/// the exploding `GroundItem` as its owner and that item despawns as it emits
/// the effect, so the blast it had just spawned was skipped on the very next
/// tick — every time, silently.
///
/// ⭐ THE SECOND ASSERTION IS THE ONE THAT KEEPS THE FIX HONEST: a `FollowOwner`
/// box genuinely cannot be placed without an owner and must STILL be skipped.
/// "Resolve everything" would pass the first assertion and is the wrong fix.
#[test]
fn a_world_anchored_box_outlives_its_owner_but_a_following_one_does_not() {
    let run = |anchor: HitboxAnchor| -> usize {
        let mut app = App::new();
        app.add_message::<HitEvent>();
        app.add_message::<LandedBodyHit>();
        app.add_message::<ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<VfxInRoom>();
        app.init_resource::<CapturedHits>();
        app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
        // An owner that carries NO position at all — the state a despawned
        // `GroundItem` leaves behind for the tick its blast resolves on.
        let owner = app.world_mut().spawn_empty().id();
        app.world_mut().spawn((
            Hitbox { status: None,
                properties: Default::default(),
                strike_sfx: None,
                owner,
                source: HitSide::Player,
                anchor,
                half_extent: ae::Vec2::new(60.0, 30.0),
                shape: None,
                facing: 1.0,
                damage: 5,
                knockback: crate::strike::HitboxKnockback::FeelScale(1.0),
                launch_dir: None,
                frame_down: ae::Vec2::new(0.0, 1.0),
                reaction: None,
                guard: Default::default(),
            },
            HitboxLifetime { remaining_s: 0.2 },
            HitboxHits::default(),
        ));
        app.update();
        app.world().resource::<CapturedHits>().0.len()
    };

    assert_eq!(
        run(HitboxAnchor::World {
            center: ae::Vec2::new(200.0, 80.0),
        }),
        1,
        "a world-anchored blast was skipped because the object that spawned it \
         had already despawned — it carries its own centre and needs no owner"
    );
    assert_eq!(
        run(HitboxAnchor::FollowOwner {
            local_offset: ae::Vec2::new(20.0, 0.0),
        }),
        0,
        "a FOLLOWING box resolved without an owner to follow, so the fix was \
         'resolve everything' rather than 'a world anchor carries its own centre'"
    );
}

/// Spawn a body that `apply_hitbox_damage` will consider as a victim, at `at`.
fn hazard_victim(app: &mut App, faction: ActorFaction, at: ae::Vec2) -> Entity {
    app.world_mut()
        .spawn((
            body_box(ae::CenteredAabb::new(at, ae::Vec2::new(14.0, 20.0))),
            faction,
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id()
}

/// ⛔⛔ A HAZARD DAMAGES EVERY BODY IT REACHES — INCLUDING THE ONE THAT OWNS IT.
///
/// The bomb, the mine and the steered bolt all authored `HitSide::Neutral` with
/// comments saying Neutral hurts everybody. The resolver says the opposite:
/// `melee_source` excludes Neutral from the body path and its terminal arm is
/// empty. ⇒ **All three damaged nobody**, and every test stopped at "a
/// `DamageBox` request exists" so nothing ever asked.
///
/// ⭐ THE OWNER ASSERTION IS THE ONE THAT ENCODES JON'S FOURTH QUESTION.
/// `hitbox.owner` answers *who is credited*; it must not also answer *who is
/// immune*, because your own bomb hurts you and you still placed it. A hazard
/// consults no self-exclusion, which is what lets attribution stay honest.
#[test]
fn a_hazard_hits_bystander_and_owner_alike_where_a_neutral_box_hits_neither() {
    let hits_for = |source: HitSide| -> (usize, usize) {
        let mut app = App::new();
        app.add_message::<HitEvent>();
        app.add_message::<LandedBodyHit>();
        app.add_message::<ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<VfxInRoom>();
        app.init_resource::<CapturedHits>();
        app.init_resource::<crate::targeting::FriendlyFire>();
        app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
        let at = ae::Vec2::new(200.0, 80.0);
        // The OWNER stands in its own blast, and a bystander stands beside it.
        let owner = hazard_victim(&mut app, ActorFaction::Player, at);
        let _bystander = hazard_victim(&mut app, ActorFaction::Enemy, at);
        app.world_mut().spawn((
            Hitbox { status: None,
                properties: Default::default(),
                strike_sfx: None,
                owner,
                source,
                anchor: HitboxAnchor::World { center: at },
                half_extent: ae::Vec2::new(60.0, 30.0),
                shape: None,
                facing: 1.0,
                damage: 5,
                knockback: crate::strike::HitboxKnockback::FeelScale(1.0),
                launch_dir: None,
                frame_down: ae::Vec2::new(0.0, 1.0),
                reaction: None,
                guard: Default::default(),
            },
            HitboxLifetime { remaining_s: 0.2 },
            HitboxHits::default(),
        ));
        app.update();
        let cap = app.world().resource::<CapturedHits>();
        let bodies: Vec<&HitEvent> = cap
            .0
            .iter()
            .filter(|e| matches!(e.target, HitTarget::Body(_)))
            .collect();
        let on_owner = bodies
            .iter()
            .filter(|e| matches!(e.target, HitTarget::Body(b) if b == owner))
            .count();
        (bodies.len(), on_owner)
    };

    // ⛔ THE CONTROL, and it is what the three shipped moves were doing.
    assert_eq!(
        hits_for(HitSide::Neutral),
        (0, 0),
        "poison: a Neutral box damaged somebody, so this test cannot tell the \
         broken vocabulary from the fixed one"
    );

    let (total, on_owner) = hits_for(HitSide::Environment);
    assert_eq!(
        total, 2,
        "a hazard reached {total} bodies of the two standing in it"
    );
    assert_eq!(
        on_owner, 1,
        "the blast spared the body that OWNS it — self-exclusion is answering \
         'who is immune' with the field that means 'who is credited', and your \
         own bomb is supposed to hurt you"
    );
}

/// A blast uses its center unless it authors a direction.
/// The credit body's position does not select that direction.
#[test]
fn a_world_blast_uses_its_position_unless_a_direction_is_authored() {
    for (knockback, direction) in [
        (HitboxKnockback::FeelScale(1.0), None),
        (HitboxKnockback::DirectedFeelScale { scale: 1.0, dir: -1.0 }, Some(-1.0)),
        (HitboxKnockback::DirectedFeelScale { scale: 1.0, dir: 1.0 }, Some(1.0)),
    ] {
        let blast = ae::Vec2::new(200.0, 80.0);
        // The owner stands far to one side — the caster of a bolt that curved.
        let owner_at = ae::Vec2::new(-400.0, 80.0);

        let mut app = App::new();
        app.add_message::<HitEvent>();
        app.add_message::<LandedBodyHit>();
        app.add_message::<ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<VfxInRoom>();
        app.init_resource::<CapturedHits>();
        app.init_resource::<crate::targeting::FriendlyFire>();
        app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());

        let owner = hazard_victim(&mut app, ActorFaction::Player, owner_at);
        let left = hazard_victim(&mut app, ActorFaction::Enemy, blast - ae::Vec2::new(24.0, 0.0));
        let right = hazard_victim(&mut app, ActorFaction::Enemy, blast + ae::Vec2::new(24.0, 0.0));
        app.world_mut().spawn((
            Hitbox { status: None,
                properties: Default::default(),
                strike_sfx: None,
                owner,
                source: HitSide::Environment,
                anchor: HitboxAnchor::World { center: blast },
                half_extent: ae::Vec2::new(60.0, 30.0),
                shape: None,
                facing: 1.0,
                damage: 5,
                knockback,
                launch_dir: None,
                frame_down: ae::Vec2::new(0.0, 1.0),
                reaction: None,
                guard: Default::default(),
            },
            HitboxLifetime { remaining_s: 0.2 },
            HitboxHits::default(),
        ));
        app.update();

        let cap = app.world().resource::<CapturedHits>();
        let side_for = |who: Entity| -> Option<f32> {
            cap.0
                .iter()
                .find(|e| matches!(e.target, HitTarget::Body(b) if b == who))
                .and_then(|e| e.knockback.as_ref())
                .map(|k| k.dir)
        };
        let (l, r) = (side_for(left), side_for(right));
        assert!(
            l.is_some() && r.is_some(),
            "the blast did not reach both bodies standing in it (left={l:?}, right={r:?})"
        );
        if let Some(direction) = direction {
            assert_eq!((l, r), (Some(direction), Some(direction)));
        } else {
            assert_eq!((l, r), (Some(-1.0), Some(1.0)));
        }
    }
}

/// ⛔⛔ AND A FOLLOWING BOX STILL MEASURES FROM ITS OWNER, NOT FROM ITS OWN
/// VOLUME — the control the world-blast test above cannot supply.
///
/// ⭐ FOUND BY A POISON THAT DID NOT FIRE. Making `spatial_source` the volume
/// centre for BOTH anchors left the whole crate green, which means nothing
/// asserted the `FollowOwner` half at all. ⇒ The world arm alone would have let
/// somebody "simplify" the split away in one line.
///
/// ⛔ THE PROPERTY IS THE ATTACKER, NOT THE SWORD TIP. A reaching strike's volume
/// sits well in front of the body; a victim standing BETWEEN the two must still
/// be thrown away from the attacker. Measuring from the volume centre would
/// throw them backwards THROUGH the fighter who hit them.
#[test]
fn a_following_box_throws_away_from_the_owner_not_from_its_own_volume() {
    let owner_at = ae::Vec2::new(200.0, 80.0);
    // The volume reaches far to the right of the body.
    let reach = ae::Vec2::new(90.0, 0.0);
    // The victim stands BETWEEN the owner and the volume's centre, so the two
    // candidate sources disagree about which way to throw them.
    let between = owner_at + ae::Vec2::new(40.0, 0.0);

    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.init_resource::<crate::targeting::FriendlyFire>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());

    let owner = hazard_victim(&mut app, ActorFaction::Player, owner_at);
    let victim = hazard_victim(&mut app, ActorFaction::Enemy, between);
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            // ⛔ THE OWNER'S OWN SIDE. `HitSide::Enemy` here would make the
            // source faction match the victim's, and a same-faction hit is
            // blocked with friendly fire off — the strike would simply not land
            // and the test would fail for a reason unrelated to direction.
            source: HitSide::Player,
            anchor: HitboxAnchor::FollowOwner {
                local_offset: reach,
            },
            half_extent: ae::Vec2::new(70.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: 5,
            knockback: crate::strike::HitboxKnockback::FeelScale(1.0),
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    app.update();

    let cap = app.world().resource::<CapturedHits>();
    let dir = cap
        .0
        .iter()
        .find(|e| matches!(e.target, HitTarget::Body(b) if b == victim))
        .and_then(|e| e.knockback.as_ref())
        .map(|k| k.dir)
        .expect("the reaching strike did not land on the body inside it");
    assert!(
        dir > 0.0,
        "the victim was thrown BACK toward the fighter who hit them ({dir}) — the \
         direction is being measured from the volume's centre, which is out at \
         the end of the reach, rather than from the attacker"
    );
}

// ── S3e: relational actor-vs-actor melee ────────────────────────────────────

use crate::targeting::FactionRelations;

/// Spawn an Enemy-source hitbox at `center` (World anchor) dealing `damage`, plus
/// an actor victim of `victim_faction` overlapping it. Returns (app, victim).
fn arena_hitbox_app(relations: FactionRelations, victim_faction: ActorFaction) -> (App, Entity) {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.insert_resource(relations);
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    let owner = app
        .world_mut()
        .spawn(body_box(ae::CenteredAabb::new(
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(12.0, 16.0),
        )))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Enemy,
            anchor: HitboxAnchor::World {
                center: ae::Vec2::new(100.0, 100.0),
            },
            half_extent: ae::Vec2::new(30.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: 4,
            knockback: crate::strike::HitboxKnockback::FeelScale(0.0),
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    let victim = app
        .world_mut()
        .spawn((
            body_box(ae::CenteredAabb::new(ae::Vec2::new(100.0, 100.0), ae::Vec2::new(14.0, 20.0))),
            victim_faction,
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    (app, victim)
}

/// OW1 cut 4: a swing reaches only the bodies of its own live room.
///
/// Live rooms #0 and #1 are both live, and they share one local frame: the
/// victim stands in the swing in both arms. The control stamps the victim
/// #0, the swinger's room, and it is struck. The subject stamps it #1, and
/// it is not.
#[test]
fn a_swing_does_not_reach_a_body_in_another_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::{
        InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
    };
    let struck = |victim_room: LiveRoomInstance| {
        let mut relations = FactionRelations::default();
        relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
        let (mut app, victim) = arena_hitbox_app(relations, ActorFaction::Boss);
        let world = app.world_mut();
        for room in [LiveRoomInstance::ACTIVATION, LiveRoomInstance::ACTIVATION.next()] {
            world.spawn((RoomInstanceRoot, room));
        }
        let owner = world.query::<&Hitbox>().single(world).expect("one swing").owner;
        world.entity_mut(owner).insert(InRoomInstance(LiveRoomInstance::ACTIVATION));
        world.entity_mut(victim).insert(InRoomInstance(victim_room));
        app.update();
        app.world().resource::<CapturedHits>().body_hits().len()
    };
    assert_eq!(struck(LiveRoomInstance::ACTIVATION), 1, "control: a body in the swinger's room is struck");
    assert_eq!(
        struck(LiveRoomInstance::ACTIVATION.next()),
        0,
        "a swing reached a body in another live room"
    );
}

/// An Enemy swing damages a Boss-faction body when the relations matrix marks
/// them mutually hostile (a spectator arena). The hit is PRE-RESOLVED to that
/// exact body via `HitTarget::Body`, so the actor-damage consumer lands it
/// without the bipartite player/enemy assumption.
#[test]
fn enemy_hitbox_damages_a_relationally_hostile_actor() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let (mut app, victim) = arena_hitbox_app(relations, ActorFaction::Boss);
    app.update();
    // Victims only: a body-owned melee also publishes its unresolved half, which
    // names no body and is not a hit on one.
    let captured = app.world().resource::<CapturedHits>();
    let cap = captured.body_hits();
    assert_eq!(cap.len(), 1, "one relational actor-vs-actor hit");
    assert_eq!(
        cap[0].target,
        HitTarget::Body(victim),
        "pre-resolved to the hostile body"
    );
    assert!(matches!(cap[0].source, HitSource::Melee));
    assert_eq!(cap[0].damage, 4);
}

/// Same-faction actors don't fight: an Enemy swing does not hit another Enemy
/// even with the arena relation set (it only adds Enemy ↔ Boss).
#[test]
fn enemy_hitbox_ignores_a_same_faction_actor() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let (mut app, _victim) = arena_hitbox_app(relations, ActorFaction::Enemy);
    app.update();
    let captured = app.world().resource::<CapturedHits>();
    assert!(
        captured.body_hits().is_empty(),
        "no friendly fire — an Enemy is not hostile to another Enemy"
    );
    assert_eq!(
        captured.unresolved_feature_hits().len(),
        1,
        "a spared victim does not cancel the strike's reach to non-bodies"
    );
}

/// Damage is PHYSICAL, not relational: an Enemy swing damages a DIFFERENT-faction
/// (Boss) body even with default relations — no targeting hostility required.
/// Targeting (who a brain aims at) is relational; a hit that LANDS deals damage to
/// any non-ally. (Friendly fire is off by default, so a SAME-faction body is spared
/// — see `enemy_hitbox_ignores_a_same_faction_actor`.)
#[test]
fn actor_vs_actor_damage_is_physical_for_different_factions() {
    let (mut app, victim) = arena_hitbox_app(FactionRelations::default(), ActorFaction::Boss);
    app.update();
    // Victims only: a body-owned melee also publishes its unresolved half, which
    // names no body and is not a hit on one.
    let captured = app.world().resource::<CapturedHits>();
    let cap = captured.body_hits();
    assert_eq!(
        cap.len(),
        1,
        "a different-faction body is hit regardless of relations (physical damage)"
    );
    assert_eq!(cap[0].target, HitTarget::Body(victim));
}

/// Spawn an Enemy-source hitbox over a vulnerable player; relations decide
/// whether the player is hit. Returns (app, player).
fn enemy_hitbox_over_player_app(relations: FactionRelations) -> (App, Entity) {
    enemy_hitbox_over_player_app_dealing(relations, 3)
}

/// The same fixture with the volume's AUTHORED damage under the caller's control,
/// so a WINDBOX (`damage: 0`) can be built from the production path rather than
/// from a hand-shaped `HitEvent`.
fn enemy_hitbox_over_player_app_dealing(
    relations: FactionRelations,
    authored_damage: i32,
) -> (App, Entity) {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.insert_resource(relations);
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    let owner = app
        .world_mut()
        .spawn(body_box(ae::CenteredAabb::new(
            ae::Vec2::new(100.0, 100.0),
            ae::Vec2::new(12.0, 16.0),
        )))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Enemy,
            anchor: HitboxAnchor::World {
                center: ae::Vec2::new(100.0, 100.0),
            },
            half_extent: ae::Vec2::new(30.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: authored_damage,
            knockback: crate::strike::HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth: None,
            },
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    let player = app
        .world_mut()
        .spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ActorFaction::Player,
            ambition_platformer2d_core::BodyKinematics {
                pos: ae::Vec2::new(100.0, 100.0),
                canonical_size: ae::Vec2::new(28.0, 46.0),
                facing: 1.0,
                ..Default::default()
            },
            // The published combat footprint every body carries (§A6).
            ae::CenteredAabb::from_center_size(
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(28.0, 46.0),
            ),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    (app, player)
}

/// A live volume must not consult/resolve this body again once its hit
/// ledger has consumed the contact. The resolver now checks that ledger
/// before preparing the victim's hurt/guard broad-phase geometry, but the
/// authored strike still publishes its unresolved feature half.
#[test]
fn a_previously_hit_body_is_skipped_without_suppressing_the_feature_strike() {
    let (mut app, player) = enemy_hitbox_over_player_app(FactionRelations::default());
    let hitbox = {
        let mut boxes = app.world_mut().query_filtered::<Entity, With<Hitbox>>();
        boxes.single(app.world()).expect("one strike")
    };
    app.world_mut()
        .get_mut::<HitboxHits>(hitbox)
        .expect("strike ledger")
        .hit
        .insert(player);

    app.update();
    let captured = app.world().resource::<CapturedHits>();
    assert!(captured.body_hits().is_empty(), "a spent contact must not hit again");
    assert_eq!(
        captured.unresolved_feature_hits().len(),
        1,
        "the strike still reaches features even when every body was already hit"
    );
}

/// Default (combat-baseline) relations keep Enemy hostile to Player, so an enemy
/// swing over the player lands — ordinary play is unchanged.
#[test]
fn enemy_hitbox_hits_the_player_by_default() {
    let (mut app, player) = enemy_hitbox_over_player_app(FactionRelations::default());
    app.update();
    // Victims only: a body-owned melee also publishes its unresolved half, which
    // names no body and is not a hit on one.
    let captured = app.world().resource::<CapturedHits>();
    let cap = captured.body_hits();
    assert_eq!(cap.len(), 1, "the player takes the hit by default");
    assert_eq!(cap[0].target, HitTarget::Body(player));
    assert!(matches!(cap[0].source, HitSource::Melee));
    assert_eq!(
        cap[0].knockback.as_ref().map(|k| k.magnitude),
        Some(crate::events::HitKnockbackMagnitude::LaunchSpeed(120.0)),
        "authored melee knockback crosses the hitbox seam as an absolute launch speed"
    );
}

/// Damage is physical, so an Enemy swing that OVERLAPS the player hits them even
/// when the Enemy is NOT hostile to Player (a duel combatant whose stray catches
/// the observer). Sparing the observer is a TARGETING property (the duelist won't
/// AIM at them), NOT a damage one — clearing hostility no longer makes the player
/// damage-immune. The player is only spared by friendly fire (same faction) or by
/// being out of range.
#[test]
fn enemy_hitbox_hits_a_non_targeted_player_strays_are_physical() {
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Player, false);
    let (mut app, player) = enemy_hitbox_over_player_app(relations);
    app.update();
    // Victims only: a body-owned melee also publishes its unresolved half, which
    // names no body and is not a hit on one.
    let captured = app.world().resource::<CapturedHits>();
    let cap = captured.body_hits();
    assert_eq!(
        cap.len(),
        1,
        "a cross-faction swing over the player lands even with no targeting hostility"
    );
    assert_eq!(cap[0].target, HitTarget::Body(player));
}

/// A detached strike cannot hit the same body twice in its active window.
#[test]
fn a_detached_strike_hits_each_body_only_once() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    let owner = app
        .world_mut()
        .spawn(body_box(ae::CenteredAabb::new(ae::Vec2::ZERO, ae::Vec2::splat(8.0))))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            anchor: HitboxAnchor::World {
                center: ae::Vec2::ZERO,
            },
            half_extent: ae::Vec2::splat(40.0),
            shape: None,
            facing: 1.0,
            damage: 3,
            knockback: crate::strike::HitboxKnockback::FeelScale(0.0),
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 1.0 },
        HitboxHits::default(),
    ));
    hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::ZERO);
    app.update();
    app.update();
    app.update();
    assert_eq!(
        app.world().resource::<CapturedHits>().body_hits().len(),
        1,
        "the area hits the body once across multiple live ticks"
    );
    assert_eq!(
        app.world().resource::<CapturedHits>().0.iter()
            .filter(|hit| hit.target == HitTarget::UnresolvedFeatures).count(),
        1,
        "one fixed area cannot damage a feature on every live tick"
    );

}

#[test]
fn player_melee_never_targets_its_owner() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.init_resource::<CapturedLandedHits>();
    app.insert_resource(crate::rules::ResolvedCombatTuning {
        friendly_fire: true,
        ..Default::default()
    });
    app.add_systems(
        Update,
        (apply_hitbox_damage, capture_hits, capture_landed_hits).chain(),
    );

    let owner = app
        .world_mut()
        .spawn((
            ActorFaction::Player,
            ae::CenteredAabb::from_center_size(
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            ),
            ambition_platformer2d_core::BodyKinematics {
                pos: ae::Vec2::new(100.0, 100.0),
                canonical_size: ae::Vec2::new(20.0, 40.0),
                ..Default::default()
            },
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            anchor: HitboxAnchor::FollowOwner {
                local_offset: ae::Vec2::ZERO,
            },
            half_extent: ae::Vec2::new(40.0, 40.0),
            shape: None,
            facing: 1.0,
            damage: 4,
            knockback: crate::strike::HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth: Some(2.0),
            },
            launch_dir: Some(crate::strike::HitboxLaunch::OwnerLocal(ae::Vec2::new(0.6, -0.8))),
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));

    app.update();
    let cap = app.world().resource::<CapturedHits>();
    assert!(
        cap.body_hits().is_empty(),
        "a body-owned melee strike must never emit a hit targeting its own owner"
    );
    // The strike still publishes its unresolved half — a swing that overlaps only
    // itself can still smash a crate — but that half is barred from scanning
    // bodies, which is the route by which it used to come back around to its
    // owner. Both facts, or the regression re-enters through the other door.
    assert!(
        app.world().resource::<CapturedLandedHits>().0.is_empty(),
        "self-exclusion must happen before the authoritative landed-hit fact is published"
    );
}

#[test]
fn player_melee_resolves_a_targeted_victim_with_authored_knockback() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());

    let owner = app
        .world_mut()
        .spawn((
            ActorFaction::Player,
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
        ))
        .id();
    let victim = app
        .world_mut()
        .spawn((
            ActorFaction::Enemy,
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(130.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
            ambition_characters::actor::BodyHealth::restored(
                ambition_characters::actor::Health::new(100),
                30,
                Default::default(),
            ),
            crate::CombatTuning {
                weight: 2.0,
                ..Default::default()
            },
        ))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            anchor: HitboxAnchor::FollowOwner {
                local_offset: ae::Vec2::new(20.0, 0.0),
            },
            half_extent: ae::Vec2::new(30.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: 4,
            knockback: crate::strike::HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth: Some(2.0),
            },
            launch_dir: Some(crate::strike::HitboxLaunch::OwnerLocal(ae::Vec2::new(0.6, -0.8))),
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));

    app.update();
    let cap = app.world().resource::<CapturedHits>();
    let body_hits = cap.body_hits();
    assert_eq!(body_hits.len(), 1, "the strike resolves exactly one victim");
    let hit = body_hits[0];
    assert!(matches!(hit.source, HitSource::Melee));
    assert_eq!(hit.target, HitTarget::Body(victim));
    assert_eq!(hit.attacker, Some(owner));
    assert_eq!(hit.damage, 4);
    let knockback = hit
        .knockback
        .as_ref()
        .expect("a landed moveset melee strike preserves authored knockback");
    assert_eq!(
        knockback.magnitude,
        HitKnockbackMagnitude::LaunchSpeed(150.0),
        "30 accumulated damage at weight 2.0 applies the authored growth"
    );
    assert_eq!(
        knockback.launch_dir.map(ae::hit_response::WorldLaunchDir::world),
        Some(ae::Vec2::new(0.6, -0.8)),
        "an owner that faces +x under normal gravity: the world direction is the authored vector"
    );
}

/// One volume of `owner_facing` and `owner_down` at `owner_at` strikes a body
/// at `victim_at` whose own gravity is `victim_down`. Returns the launch of
/// the landed hit, and the velocity the victim's reaction gives it.
fn landed_launch(
    launch: crate::strike::HitboxLaunch,
    owner_at: ae::Vec2,
    owner_facing: f32,
    owner_down: ae::Vec2,
    victim_at: ae::Vec2,
    victim_down: ae::Vec2,
) -> (ae::Vec2, ae::Vec2) {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    let framed = |down: ae::Vec2| {
        let mut frame = ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
        frame.publish_resolved_frame(ae::MotionFrame::from_direction(down, 900.0));
        frame
    };
    let owner = app
        .world_mut()
        .spawn((
            ActorFaction::Player,
            body_box(ae::CenteredAabb::from_center_size(owner_at, ae::Vec2::new(20.0, 20.0))),
            framed(owner_down),
        ))
        .id();
    app.world_mut().get_mut::<ae::BodyKinematics>(owner).unwrap().material =
        ae::frame::BodyMaterial::new(1.0, bevy::math::Mat2::from_cols(
            ae::Vec2::new(owner_down.y, -owner_down.x), owner_down,
        )).unwrap();
    app.world_mut().spawn((
        ActorFaction::Enemy,
        body_box(ae::CenteredAabb::from_center_size(victim_at, ae::Vec2::new(20.0, 20.0))),
        ambition_platformer2d_core::BodyMotionFacts::default(),
        ambition_platformer2d_core::BodyShieldState::default(),
        ambition_characters::actor::BodyCombat::default(),
        ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health::new(100)),
        framed(victim_down),
    ));
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            // A volume on the owner that reaches each side of it.
            anchor: HitboxAnchor::FollowOwner {
                local_offset: ae::Vec2::ZERO,
            },
            half_extent: ae::Vec2::new(60.0, 60.0),
            shape: None,
            facing: owner_facing,
            damage: 4,
            knockback: crate::strike::HitboxKnockback::LaunchSpeed {
                base: 200.0,
                growth: Some(0.0),
            },
            launch_dir: Some(launch),
            frame_down: owner_down,
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    app.update();
    let cap = app.world().resource::<CapturedHits>();
    let body_hits = cap.body_hits();
    assert_eq!(body_hits.len(), 1, "the fixture landed no hit, so it measured nothing");
    let knockback = body_hits[0].knockback.as_ref().expect("a landed strike has knockback");
    let world = knockback
        .launch_dir
        .map(ae::hit_response::WorldLaunchDir::world)
        .expect("an authored launch reaches the hit");
    let vel = ae::hit_response::knockback_velocity(
        victim_at,
        1.0,
        victim_down,
        Some(knockback),
        ae::Vec2::ZERO,
        false,
        &crate::hit_reaction::hit_response_tuning(&Default::default(), false),
    );
    (world, vel)
}

const LAUNCH_CARDINALS: [ae::Vec2; 4] = [
    ae::Vec2::new(0.0, 1.0),
    ae::Vec2::new(1.0, 0.0),
    ae::Vec2::new(0.0, -1.0),
    ae::Vec2::new(-1.0, 0.0),
];

#[test]
fn a_world_launch_keeps_its_direction_after_the_attacker_passes_the_victim() {
    let owner_at = ae::Vec2::new(100.0, 100.0);
    let forward = ae::Vec2::new(-0.8, -0.6);
    for down in LAUNCH_CARDINALS {
        for facing in [-1.0, 1.0] {
            for side in [-1.0, 1.0] {
                let (world, velocity) = landed_launch(
                    crate::strike::HitboxLaunch::World(forward),
                    owner_at, facing, down,
                    owner_at + ae::Vec2::new(side * 30.0, 0.0), down,
                );
                assert!((world - forward).length() < 1e-4);
                assert!((velocity - forward * 200.0).length() < 1e-2);
            }
        }
    }
}

/// AN AUTHORED LAUNCH IS ON THE AXES OF THE BODY THAT STRIKES.
///
/// `HitVolume::launch_dir` is owner-local: +x the way the owner faces, +y
/// toward the owner's feet. The resolver lowers it with the owner's facing
/// and frame, and the victim's reaction does not read it again on the
/// victim's axes. Each of the 16 pairs of frames is an arm. In the 12 pairs
/// that differ, the law that read the vector in the victim's frame fails.
#[test]
fn a_volume_launches_on_the_axes_of_its_owner_whatever_the_frame_of_the_victim() {
    let authored = ae::Vec2::new(0.6, -0.8);
    let owner_at = ae::Vec2::new(100.0, 100.0);
    for owner_down in LAUNCH_CARDINALS {
        let owner_frame = ae::AccelerationFrame::new(owner_down);
        let expected = owner_frame.side * authored.x + owner_frame.down * authored.y;
        // The victim is ahead of the owner, on the owner's own floor.
        let victim_at = owner_at + owner_frame.side * 30.0;
        for victim_down in LAUNCH_CARDINALS {
            let (world, vel) = landed_launch(
                crate::strike::HitboxLaunch::OwnerLocal(authored),
                owner_at,
                1.0,
                owner_down,
                victim_at,
                victim_down,
            );
            assert!(
                (world - expected).length() < 1e-4,
                "owner down {owner_down:?}, victim down {victim_down:?}: the hit carries {world:?}, the owner's axes give {expected:?}"
            );
            assert!(
                (vel - expected * 200.0).length() < 1e-2,
                "owner down {owner_down:?}, victim down {victim_down:?}: the victim left at {vel:?}, the owner's axes give {:?}",
                expected * 200.0
            );
        }
    }
}

/// `+x` IS THE WAY THE OWNER FACES, ALSO FOR A BODY BEHIND IT.
///
/// A volume that catches a body behind its owner launches it the way the
/// owner faces: through the owner, not away from it. The law that mirrored
/// local `x` by the side the victim is on fails the first two arms. The last
/// arms are the other authorings: a move's strike (`OwnerOutward`) and
/// `AwayFromSource` push out from the owner on the side the victim is on.
#[test]
fn a_volume_that_strikes_behind_its_owner_launches_the_way_the_owner_faces() {
    let down = ae::Vec2::new(0.0, 1.0);
    let owner_at = ae::Vec2::new(100.0, 100.0);
    let forward = ae::Vec2::new(1.0, 0.0);
    let behind = |facing: f32| owner_at - ae::Vec2::new(30.0 * facing, 0.0);
    for facing in [1.0, -1.0] {
        let (world, vel) = landed_launch(
            crate::strike::HitboxLaunch::OwnerLocal(forward),
            owner_at,
            facing,
            down,
            behind(facing),
            down,
        );
        assert!(
            world.x * facing > 0.99 && vel.x * facing > 0.0,
            "an owner that faces {facing} launched a body behind it away from itself: {world:?}, {vel:?}"
        );
    }
    for owner_down in LAUNCH_CARDINALS {
        let side = ae::AccelerationFrame::new(owner_down).side;
        for (facing, stands) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let (world, _) = landed_launch(
                crate::strike::HitboxLaunch::OwnerOutward(forward),
                owner_at,
                facing,
                owner_down,
                owner_at + side * (30.0 * stands),
                owner_down,
            );
            assert!(world.dot(side) * stands > 0.99, "down {owner_down:?}, facing {facing}, side {stands}: {world:?}");
        }
    }
    let (world, _) = landed_launch(
        crate::strike::HitboxLaunch::AwayFromSource(forward),
        owner_at,
        1.0,
        down,
        behind(1.0),
        down,
    );
    assert!(
        world.x < -0.99,
        "the away-from-source authoring did not push the body behind its source away from it: {world:?}"
    );
}

/// The contact resolver stamps the already-selected player-marked victim explicitly so downstream
/// routing never falls back to a broadcast scan.
#[test]
fn player_melee_targets_a_player_marked_opponent_on_another_match_team() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.init_resource::<CapturedLandedHits>();
    app.init_resource::<CapturedParries>();
    app.add_systems(
        Update,
        (
            apply_hitbox_damage,
            capture_hits,
            capture_landed_hits,
            capture_parries,
        )
            .chain(),
    );

    let owner = app
        .world_mut()
        .spawn((
            ActorFaction::Player,
            crate::targeting::MatchTeam::new("seat-0"),
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
        ))
        .id();
    let victim = app
        .world_mut()
        .spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ActorFaction::Player,
            crate::targeting::MatchTeam::new("seat-1"),
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(130.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    let hitbox = Hitbox { status: None,
        properties: Default::default(),
        strike_sfx: None,
        owner,
        source: HitSide::Player,
        anchor: HitboxAnchor::FollowOwner {
            local_offset: ae::Vec2::new(20.0, 0.0),
        },
        half_extent: ae::Vec2::new(30.0, 30.0),
        shape: None,
        facing: 1.0,
        damage: 4,
        knockback: crate::strike::HitboxKnockback::LaunchSpeed {
            base: 120.0,
            growth: None,
        },
        launch_dir: None,
        frame_down: ae::Vec2::new(0.0, 1.0),
        reaction: None,
        guard: Default::default(),
    };
    let owner_body = app.world().get::<ae::CenteredAabb>(owner).unwrap().aabb();
    let victim_body = app.world().get::<ae::CenteredAabb>(victim).unwrap().aabb();
    assert!(
        !owner_body.strict_intersects(victim_body),
        "the regression requires separated fighter bodies"
    );
    assert!(
        hitbox
            .world_volume(app.world().get::<ae::BodyKinematics>(owner)).unwrap()
            .intersects_aabb(victim_body),
        "the authored strike, not body contact, must be what reaches the victim"
    );
    let hitbox_entity = app
        .world_mut()
        .spawn((
            hitbox,
            HitboxLifetime { remaining_s: 0.2 },
            HitboxHits::default(),
        ))
        .id();

    app.update();
    let cap = app.world().resource::<CapturedHits>();
    let body_hits = cap.body_hits();
    assert_eq!(body_hits.len(), 1, "the other match team is a legal victim");
    assert_eq!(body_hits[0].target, HitTarget::Body(victim));
    assert!(body_hits[0].knockback.is_some());

    let landed = app.world().resource::<CapturedLandedHits>();
    assert_eq!(
        landed.0.len(),
        1,
        "one selected body contact publishes one landed fact"
    );
    assert_eq!(landed.0[0].hitbox, hitbox_entity);
    assert_eq!(landed.0[0].attacker, owner);
    assert_eq!(landed.0[0].victim, victim);
    assert_eq!(landed.0[0].volume, body_hits[0].volume);
}

/// A live body-owned strike is authoritative gameplay state. The `BodyMelee`
/// projection exists for animation/HUD/telemetry and must not be a hidden
/// prerequisite for damage. This pins the exact failure mode where F1 showed the
/// correct red strike but the volume was inert because a secondary read-model was
/// absent.
#[test]
fn player_followowner_strike_does_not_require_a_body_melee_projection() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());

    let owner_center = ae::Vec2::new(100.0, 100.0);
    let victim_center = ae::Vec2::new(145.0, 100.0);
    let owner = app
        .world_mut()
        .spawn((
            ActorFaction::Player,
            body_box(ae::CenteredAabb::new(owner_center, ae::Vec2::new(10.0, 20.0))),
        ))
        .id();
    let victim = app
        .world_mut()
        .spawn((
            ActorFaction::Enemy,
            body_box(ae::CenteredAabb::new(victim_center, ae::Vec2::new(10.0, 20.0))),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    let hitbox = Hitbox { status: None,
        properties: Default::default(),
        strike_sfx: None,
        owner,
        source: HitSide::Player,
        anchor: HitboxAnchor::FollowOwner {
            local_offset: ae::Vec2::new(32.0, 0.0),
        },
        half_extent: ae::Vec2::new(18.0, 18.0),
        shape: None,
        facing: 1.0,
        damage: 4,
        knockback: crate::strike::HitboxKnockback::LaunchSpeed {
            base: 120.0,
            growth: None,
        },
        launch_dir: None,
        frame_down: ae::Vec2::new(0.0, 1.0),
        reaction: None,
        guard: Default::default(),
    };
    let owner_body = app.world().get::<ae::CenteredAabb>(owner).unwrap().aabb();
    let victim_body = app.world().get::<ae::CenteredAabb>(victim).unwrap().aabb();
    assert!(
        !owner_body.strict_intersects(victim_body),
        "the bodies must not touch in this regression"
    );
    assert!(
        hitbox
            .world_volume(app.world().get::<ae::BodyKinematics>(owner)).unwrap()
            .intersects_aabb(victim_body),
        "the strike polygon/box must reach the separated victim"
    );

    app.world_mut().spawn((
        hitbox,
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    app.update();

    let cap = app.world().resource::<CapturedHits>();
    let body_hits = cap.body_hits();
    assert_eq!(
        body_hits.len(),
        1,
        "the live strike itself is sufficient authority"
    );
    assert_eq!(body_hits[0].target, HitTarget::Body(victim));
}

/// A boss keeps its HP and phase on an encounter and a breakable is a feature; neither matches
/// `StrikeVictim`, so neither can be resolved by identity, and when the strike stopped broadcasting
/// they stopped being hittable.
///
/// The strike publishes its unresolved half as [`HitTarget::UnresolvedFeatures`], and this pins
/// BOTH halves plus the poison: the resolved body hit still names its victim, the unresolved
/// half is still published for the things that have no name, and neither is a body-scanning
/// `Volume` broadcast that would damage the victim twice.
#[test]
fn a_body_owned_strike_publishes_its_unresolved_half_beside_the_resolved_body_hit() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());

    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    let emission = LiveRoomInstance::ACTIVATION.next();
    let remote = emission.next();
    app.world_mut().spawn((RoomInstanceRoot, emission));
    app.world_mut().spawn((RoomInstanceRoot, remote));
    let owner = app
        .world_mut()
        .spawn((
            ActorFaction::Player,
            InRoomInstance(remote),
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
            // The move's own authoritative per-strike accumulator.
            {
                let mut playback = crate::moveset::MovePlayback::new(
                    crate::moveset::simple_melee(&crate::moveset::SimpleMeleeParams::default()),
                    1.0,
                );
                playback.hit_targets.push("breakable:crate-7".to_string());
                playback
            },
        ))
        .id();
    let victim = app
        .world_mut()
        .spawn((
            ActorFaction::Enemy,
            InRoomInstance(emission),
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(130.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
        ))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            anchor: HitboxAnchor::World { center: ae::Vec2::new(120.0, 100.0) },
            half_extent: ae::Vec2::new(30.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: 4,
            knockback: crate::strike::HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth: None,
            },
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
        InRoomInstance(emission),
    ));

    app.update();
    let cap = app.world().resource::<CapturedHits>();

    let body_hits = cap.body_hits();
    assert_eq!(body_hits.len(), 1, "the body is still resolved by identity");
    assert_eq!(body_hits[0].target, HitTarget::Body(victim));
    assert_eq!(body_hits[0].room, Some(emission));

    let unresolved = cap.unresolved_feature_hits();
    assert_eq!(
        unresolved.len(),
        1,
        "the same strike must still reach a boss or a breakable, which no body \
         resolver can name — this is the reach whose loss broke three app tests"
    );
    assert_eq!(unresolved[0].attacker, Some(owner));
    assert_eq!(unresolved[0].room, Some(emission));
    assert_eq!(unresolved[0].volume, body_hits[0].volume);
    assert_eq!(
        unresolved[0].ignored_targets,
        vec!["breakable:crate-7".to_string()],
        "per-strike dedup rides the move's authoritative accumulator, so a \
         multi-tick active window smashes each crate once"
    );

}

/// CM8: an authored strike sound on a hitbox rides the overlap onto the emitted
/// `HitEvent`, so the ONE victim-side reaction can play the ATTACK's sound (a
/// sword vs a claw) instead of the victim's default. This is the middle link of
/// the authoring chain volume → hitbox → event → reaction.
#[test]
fn the_authored_strike_sound_rides_the_overlap_onto_the_hit_event() {
    let sword = ambition_sfx::SfxId::new("weapon.sword");
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    let owner = app
        .world_mut()
        .spawn(body_box(ae::CenteredAabb::new(
            ae::Vec2::new(200.0, 0.0),
            ae::Vec2::new(12.0, 16.0),
        )))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: Some(sword),
            owner,
            source: HitSide::Enemy,
            anchor: HitboxAnchor::World {
                center: ae::Vec2::new(0.0, 0.0),
            },
            half_extent: ae::Vec2::new(30.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: 4,
            knockback: crate::strike::HitboxKnockback::FeelScale(0.0),
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    // A player victim overlapping the enemy strike (different faction → lands).
    app.world_mut().spawn((
        body_box(ae::CenteredAabb::new(ae::Vec2::new(0.0, 0.0), ae::Vec2::new(14.0, 20.0))),
        ActorFaction::Player,
        ambition_platformer2d_core::BodyMotionFacts::default(),
        ambition_platformer2d_core::BodyShieldState::default(),
        ambition_characters::actor::BodyCombat::default(),
        ambition_platformer2d_shared_tangle::markers::PlayerEntity,
    ));
    app.update();
    let cap = app.world().resource::<CapturedHits>();
    let body_hits = cap.body_hits();
    assert_eq!(body_hits.len(), 1, "the enemy strike lands on the player");
    assert_eq!(
        body_hits[0].strike_sfx,
        Some(sword),
        "the authored strike sound rides onto the HitEvent for the victim reaction"
    );
    assert!(matches!(body_hits[0].target, HitTarget::Body(_)));
}

/// Every basic swing in the game is derived from the `simple_melee` prefab, and a prefab swing
/// authors NO growth, so the ruleset speaks for it.
mod ruleset_knockback_growth {
    use super::*;

    fn launch(growth: Option<f32>, ruleset_growth: f32, victim_damage: i32) -> f32 {
        launch_at_scale(growth, ruleset_growth, victim_damage, 1.0)
    }

    fn launch_at_scale(
        growth: Option<f32>,
        ruleset_growth: f32,
        victim_damage: i32,
        percent_scale: f32,
    ) -> f32 {
        match resolved_hitbox_knockback_magnitude(
            crate::strike::HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth,
            },
            victim_damage,
            1.0,
            ruleset_growth,
            percent_scale,
            crate::rules::GrowthBaseCurve::IDENTITY,
            1.0,
            NO_RAGE,
        ) {
            HitKnockbackMagnitude::LaunchSpeed(speed) => speed,
            other => panic!("a launch speed must resolve to one: {other:?}"),
        }
    }

    /// PARITY FIRST. An undeclared world is every Ambition room, and
    /// nothing there may start launching further because this seam exists.
    #[test]
    fn a_world_that_declares_no_growth_is_still_flat() {
        assert_eq!(launch(None, 0.0, 0), 120.0);
        assert_eq!(
            launch(None, 0.0, 200),
            120.0,
            "with no growth declared, a badly damaged body must launch exactly \
             as far as a fresh one — that is Ambition's PvE answer"
        );
    }

    /// The mechanic itself: `0.01` doubles the launch at 100 damage, because the
    /// ruleset term is a fraction of THIS move's base rather than an absolute
    /// px/s — which is what makes one number scale a jab and a smash correctly.
    #[test]
    fn a_declared_growth_makes_a_worn_opponent_fly() {
        assert_eq!(launch(None, 0.01, 0), 120.0, "a fresh opponent is unmoved");
        assert_eq!(launch(None, 0.01, 100), 240.0);
        assert_eq!(launch(None, 0.01, 200), 360.0);
    }

    /// an authored move still wins. The ruleset speaks for the swings that
    /// author nothing; a move with its own growth is a deliberate statement and
    /// must not be scaled twice.
    #[test]
    fn an_authored_move_growth_outranks_the_ruleset() {
        // Authored 2.0/point against a ruleset that would have given 1.2.
        assert_eq!(launch(Some(2.0), 0.01, 100), 120.0 + 200.0);
    }

    /// ⭐⭐ RAGE MOVES A 0% VICTIM. THE PERCENT SCALE AND STALING CANNOT.
    ///
    /// This is the whole shape of the split this seam introduced, and it is the
    /// one property no other test pins: `rage` multiplies the RESOLVED launch —
    /// `base + growth` together — while `victim_percent_knockback_scale` and
    /// `knockback_stale_scale` are folded into the growth term alone, where a
    /// fresh victim's zero already annihilates them.
    ///
    /// ⛔ IT IS ASSERTED AT 0% ON PURPOSE. At any other percent all three
    /// multipliers move the number in the same direction and a test cannot tell
    /// which one it is reading. Zero is the only place the question has a
    /// distinct answer: whatever still moves the launch there is touching the
    /// base, and nothing that rides the percent term is allowed to.
    #[test]
    fn rage_rides_the_whole_launch_where_percent_and_staling_ride_only_its_growth() {
        // A fresh victim under a ruleset that DOES declare growth: the term is
        // zero because the victim's percent is, not because nothing is declared.
        assert_eq!(launch_at_scale(None, 0.01, 0, 1.0), 120.0);

        // ⇒ No percent scale can move it. If one ever does, it is scaling the
        // base and every poke in the game becomes lethal.
        for scale in [0.0, 0.5, 4.0, 100.0] {
            assert_eq!(
                launch_at_scale(None, 0.01, 0, scale),
                120.0,
                "a percent scale of {scale} moved a 0% launch"
            );
        }

        // ⇒ Nor can staling, which reaches the launch through that same term.
        let stale = crate::rules::ResolvedCombatTuning {
            stale_knockback_influence: 0.30,
            ..Default::default()
        };
        let stale_growth_scale = stale.knockback_stale_scale(0.55);
        assert!(
            (stale_growth_scale - 0.865).abs() < 1e-6,
            "the worked example in `knockback_stale_scale` moved: {stale_growth_scale}"
        );
        assert_eq!(
            launch_at_scale(None, 0.01, 0, stale_growth_scale),
            120.0,
            "a fully stale move lost base launch against a FRESH victim — that is \
             the bug this split exists to fix, reappearing"
        );

        // ⛔ AND RAGE IS THE EXCEPTION, DELIBERATELY. A hurt attacker hits harder
        // with the base as well; the mechanic was never a percent decomposition.
        let raging = crate::rules::ResolvedCombatTuning {
            rage_per_damage: 0.01,
            rage_max_scale: 2.0,
            ..Default::default()
        };
        let rage = raging.rage_scale(50);
        assert_eq!(rage, 1.5, "the rage fixture itself drifted");
        match HitKnockbackMagnitude::LaunchSpeed(launch_at_scale(None, 0.01, 0, 1.0))
            .scaled(rage)
        {
            HitKnockbackMagnitude::LaunchSpeed(speed) => assert_eq!(
                speed, 180.0,
                "rage did not reach the BASE of a 0% launch — if it is folded into \
                 the percent term it silently stops existing against fresh victims"
            ),
            other => panic!("a launch speed must resolve to one: {other:?}"),
        }
    }

    /// weight still divides, and it must keep doing so through the new path —
    /// a heavy body is the reason growth is per-victim rather than per-hit.
    #[test]
    fn a_heavy_body_still_resists_a_grown_launch() {
        let heavy = match resolved_hitbox_knockback_magnitude(
            crate::strike::HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth: None,
            },
            100,
            2.0,
            0.01,
            1.0,
            crate::rules::GrowthBaseCurve::IDENTITY,
            1.0,
            NO_RAGE,
        ) {
            HitKnockbackMagnitude::LaunchSpeed(speed) => speed,
            other => panic!("a launch speed must resolve to one: {other:?}"),
        };
        assert_eq!(heavy, 180.0, "twice the weight takes half the growth");
    }

    /// THE PERCENT SCALE REACHES BOTH ROADS, and that is not a formality —
    /// the roster is genuinely split between them.
    ///
    /// ⛔ Measured 2026-09-12 over the smash demo: 40 authored knockback
    /// volumes, 38 with a POSITIVE authored growth that never consults the
    /// ruleset, while every fighter's prefab-derived swings author `None` and
    /// are governed only by the fallback. A scale wired into one road would
    /// have moved half of every fighter's kit and left the other half flat,
    /// which is a worse bug than the one it set out to fix because it is
    /// invisible in a single move's numbers.
    #[test]
    fn the_percent_scale_reaches_the_authored_road_and_the_fallback_alike() {
        // The FALLBACK road: a ruleset growth of 0.01 on a 120 base is
        // 1.2/point, so 100 damage doubles the launch — and the scale acts on
        // that term alone.
        assert_eq!(launch_at_scale(None, 0.01, 100, 1.0), 240.0);
        assert_eq!(launch_at_scale(None, 0.01, 100, 2.0), 360.0);
        // The AUTHORED road: 2.0/point stated by the volume itself, which
        // outranks the ruleset's growth and must still take the scale.
        assert_eq!(launch_at_scale(Some(2.0), 0.01, 100, 1.0), 320.0);
        assert_eq!(launch_at_scale(Some(2.0), 0.01, 100, 2.0), 520.0);
        // ⛔ AND NEITHER ROAD MOVES AT 0%, at any scale. This is acceptance
        // item (A) at the resolver, and it is what distinguishes a percent
        // curve from a global launch buff.
        for scale in [0.0, 1.0, 1.5, 2.0, 2.5] {
            assert_eq!(
                launch_at_scale(None, 0.01, 0, scale),
                120.0,
                "the fallback road moved a 0% hit at scale {scale}"
            );
            assert_eq!(
                launch_at_scale(Some(2.0), 0.01, 0, scale),
                120.0,
                "the authored road moved a 0% hit at scale {scale}"
            );
        }
    }

    /// FIXED knockback: a stated zero is a statement, not a silence.
    ///
    /// ⭐ the whole point of widening the field. `Some(0.0)` and `None` were one
    /// value, and the resolver read that value as "unspecified" — so the flat
    /// launch the doc comment promised was the one behaviour a volume could not
    /// author under a stage that declares growth. Every fixed-knockback move in
    /// the genre (a set-knockback multi-hit, a pull-in, a meteor with a constant
    /// spike) needs this.
    #[test]
    fn an_authored_zero_is_fixed_knockback_under_a_growing_ruleset() {
        // The same stage that carries a fresh body 120 and a worn one 240.
        assert_eq!(launch(None, 0.01, 0), 120.0);
        assert_eq!(launch(None, 0.01, 200), 360.0);
        // The move that says zero launches the same at both.
        assert_eq!(launch(Some(0.0), 0.01, 0), 120.0);
        assert_eq!(
            launch(Some(0.0), 0.01, 200),
            120.0,
            "a stated zero must hold the launch flat at any damage — this is \
             what `None` cannot express"
        );
    }
}

/// THE WINDBOX — a volume that moves a body without hurting it.
///
/// ⭐ a category the vocabulary already had a field for and the runtime could
/// not express. `HitVolume::damage` is an `i32` an author may write `0` into,
/// but the strike seam floored every published damage at one, so the runtime
/// dealt a point regardless. A gust, a suction pulse, a stage wind, a
/// pull-in — every move whose whole design is "displace, do not hurt" — came
/// out as a one-damage poke.
mod strike_rank {
    //! ⭐⭐ THE SWEETSPOT ARBITRATION, WHICH HAD NO TEST ANYWHERE — measured
    //! 2026-09-06: `StrikeRank`, `outranked`, `sourspot` and `sweetspot` appeared
    //! in ZERO tests across the workspace, while the seam's own comment records
    //! the bug it exists to fix (*"one swing landed twice, for two different
    //! damages and two knockbacks, until this"*).
    //!
    //! ⛔ TWO VERBS SHIPPED ON TOP OF IT THE SAME DAY. `tipper` inserts its tip at
    //! rank 0 so the far volume wins wherever both reach; `wake` APPENDS its
    //! windbox so the hit stays ahead of the shove. Both are statements about this
    //! arbitration and neither could be checked here.
    //!
    //! ⭐ POISONED, AND THE TWO POISONS FAIL DIFFERENT ASSERTIONS — which is why
    //! both the COUNT and the DAMAGE are asserted rather than either alone.
    //! Removing the stand-down (`if outranked { continue }`) makes one swing land
    //! TWICE and fails the count; reversing the comparison (`sibling_rank <` to
    //! `>`) makes the LAST-authored volume win and fails the damage. Each poison
    //! reddens only the two "body in both" cases and leaves the single-volume
    //! ones green, so the tests discriminate the rule rather than the fixture.
    use super::*;
    use crate::moveset::StrikeRank;

    /// Two volumes of ONE move, ranked, over a body at `victim_x`.
    ///
    /// The geometry is a real tipper's: a wide base that contains a small far
    /// tip, so a body at the tip is reached by BOTH and a body up close is
    /// reached only by the base. That overlap is the whole point — volumes that
    /// cannot both reach never exercise the rule.
    fn two_ranked_volumes(victim_x: f32, second_damage: i32, second_is_wind: bool) -> App {
        two_ranked_volumes_guarded(victim_x, second_damage, second_is_wind, None, 160.0)
    }

    /// [`two_ranked_volumes`], with the body publishing `published` as the
    /// one volume it can be hit in.
    fn two_ranked_volumes_published(victim_x: f32, published: ae::Aabb) -> App {
        two_ranked_volumes_with(victim_x, 7, false, None, 160.0, Some(published))
    }

    fn two_ranked_volumes_guarded(
        victim_x: f32,
        second_damage: i32,
        second_is_wind: bool,
        guard: Option<ae::Aabb>,
        tip_x: f32,
    ) -> App {
        two_ranked_volumes_with(victim_x, second_damage, second_is_wind, guard, tip_x, None)
    }

    /// [`two_ranked_volumes`], with a guard that covers every side at `guard`,
    /// the tip centred at `tip_x`, and the volume the body publishes.
    fn two_ranked_volumes_with(
        victim_x: f32,
        second_damage: i32,
        second_is_wind: bool,
        guard: Option<ae::Aabb>,
        tip_x: f32,
        published: Option<ae::Aabb>,
    ) -> App {
        let mut app = App::new();
        app.add_message::<HitEvent>();
        app.add_message::<LandedBodyHit>();
        app.add_message::<ParriedBodyHit>();
        app.add_message::<crate::guard::DeflectedBodyHit>();
        app.add_message::<VfxInRoom>();
        app.init_resource::<CapturedHits>();
        app.insert_resource(FactionRelations::default());
        app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
        let owner = app
            .world_mut()
            .spawn(body_box(ae::CenteredAabb::new(
                ae::Vec2::new(0.0, 100.0),
                ae::Vec2::new(12.0, 16.0),
            )))
            .id();
        let mut volume = |center: ae::Vec2, half: ae::Vec2, damage: i32, volume_rank: u16, wind: bool| {
            app.world_mut().spawn((
                Hitbox { status: None,
                    properties: Default::default(),
                    strike_sfx: None,
                    owner,
                    source: HitSide::Enemy,
                    anchor: HitboxAnchor::World { center },
                    half_extent: half,
                    shape: None,
                    facing: 1.0,
                    damage,
                    knockback: crate::strike::HitboxKnockback::LaunchSpeed {
                        base: 120.0,
                        growth: None,
                    },
                    launch_dir: None,
                    frame_down: ae::Vec2::new(0.0, 1.0),
                    reaction: wind.then(|| {
                        ambition_entity_catalog::VolumeReaction::Windbox(
                            ambition_entity_catalog::WindboxVolume { repeating: false },
                        )
                    }),
                    guard: Default::default(),
                },
                HitboxLifetime { remaining_s: 0.2 },
                HitboxHits::default(),
                StrikeRank { window: 0, volume: volume_rank },
            ));
        };
        // Rank 0 — the TIP: small, far, and contained by the base below.
        volume(ae::Vec2::new(tip_x, 100.0), ae::Vec2::new(8.0, 8.0), 14, 0, false);
        // Rank 1 — the BASE (or, for `wake`, the wind): wide, near, spans 85..175.
        volume(
            ae::Vec2::new(130.0, 100.0),
            ae::Vec2::new(45.0, 25.0),
            second_damage,
            1,
            second_is_wind,
        );
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ActorFaction::Player,
            ambition_platformer2d_core::BodyKinematics {
                pos: ae::Vec2::new(victim_x, 100.0),
                canonical_size: ae::Vec2::new(28.0, 46.0),
                facing: 1.0,
                ..Default::default()
            },
            ae::CenteredAabb::from_center_size(
                ae::Vec2::new(victim_x, 100.0),
                ae::Vec2::new(28.0, 46.0),
            ),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
            crate::guard::GuardVolumes {
                pieces: guard
                    .into_iter()
                    .map(|volume| crate::guard::GuardPiece {
                        guard: 0,
                        material: Ok(ae::frame::Sim2::IDENTITY),
                        domain: volume,
                        faces: ambition_characters::actor::GuardFaces::Around,
                        facing: 1.0,
                        open_above: false,
                    })
                    .collect(),
            },
        ));
        if let Some(published) = published {
            let mut bodies = app.world_mut().query_filtered::<Entity, With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>>();
            let body = bodies.single(app.world()).expect("one body");
            app.world_mut().entity_mut(body).insert(crate::components::DamageableVolumes::world_box(published));
        }
        app.update();
        app
    }

    #[test]
    fn an_excluded_sweetspot_cannot_suppress_an_allowed_sibling() {
        let mut app = two_ranked_volumes(160.0, 7, false);
        assert_eq!(hits(&app).iter().map(|hit| hit.damage).collect::<Vec<_>>(), vec![14]);
        let mut bodies = app.world_mut().query_filtered::<Entity,
            With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>>();
        let victim = bodies.single(app.world()).unwrap();
        let mut volumes = app.world_mut().query::<(Entity, &StrikeRank)>();
        let tip = volumes.iter(app.world()).find(|(_, rank)| rank.volume == 0).unwrap().0;
        app.world_mut().entity_mut(tip).insert(crate::strike::HitboxExclusions {
            bodies: [victim].into_iter().collect(),
        });
        // Start a new contact window with the same geometry.
        let mut history = app.world_mut().query::<&mut HitboxHits>();
        for mut history in history.iter_mut(app.world_mut()) { history.hit.clear(); }
        app.world_mut().resource_mut::<CapturedHits>().0.clear();
        app.update();
        assert_eq!(hits(&app).iter().map(|hit| hit.damage).collect::<Vec<_>>(), vec![7]);
    }

    /// Review finding #10 (2026-10-19): the broad phase asks where a body
    /// can be hit, not where its box is. The body stands clear of the swing,
    /// and the volume it publishes (a long reach) is under the tip: the tip
    /// lands. Poison: the broad phase reads the body's box.
    #[test]
    fn a_body_is_hit_in_the_volume_it_publishes_outside_its_box() {
        // The body's box spans 286..314, clear of the base (85..175); the
        // volume it publishes spans 150..170, under the tip (152..168).
        let published = ae::Aabb::new(ae::Vec2::new(160.0, 100.0), ae::Vec2::new(10.0, 20.0));
        let app = two_ranked_volumes_published(300.0, published);
        assert_eq!(hits(&app).iter().map(|hit| hit.damage).collect::<Vec<_>>(), vec![14]);
    }

    /// The damage of each strike a guard turned aside.
    fn deflected(app: &App) -> Vec<i32> {
        app.world()
            .resource::<bevy::ecs::message::Messages<crate::guard::DeflectedBodyHit>>()
            .iter_current_update_messages()
            .map(|deflect| deflect.damage)
            .collect()
    }

    fn hits(app: &App) -> Vec<crate::events::HitEvent> {
        app.world()
            .resource::<CapturedHits>()
            .body_hits()
            .into_iter()
            .cloned()
            .collect()
    }

    /// ⭐ A BODY REACHED BY BOTH IS HIT ONCE, BY THE FIRST-AUTHORED VOLUME.
    ///
    /// ⛔ THE COUNT IS HALF THE ASSERTION. Without it this passes against a seam
    /// that lands BOTH volumes and happens to report the tip first — which is
    /// precisely the defect the rule was added for.
    #[test]
    fn a_body_in_both_volumes_takes_the_first_authored_one_and_no_other() {
        let app = two_ranked_volumes(160.0, 7, false);
        let landed = hits(&app);
        assert_eq!(landed.len(), 1, "one swing must land once: {landed:?}");
        assert_eq!(landed[0].damage, 14, "the FIRST-authored volume is the tip");
    }

    /// Review finding #2 (2026-10-19): ONE SWING, ONE CONTACT, ALSO AT A
    /// GUARD. The tip reaches the body; the base reaches only a guard in front
    /// of it. The tip lands and the base stands down. Measured before: the
    /// guard was asked before the rank rule, so the base was deflected and the
    /// tip landed, one swing both turned aside and landed. Poison: ask the
    /// guard before the rank rule again.
    #[test]
    fn a_swing_whose_base_meets_a_guard_and_tip_meets_the_body_lands_once() {
        // The guard spans 112..124: inside the base (85..175), clear of the
        // tip (152..168) and of the body (146..174).
        let guard = ae::Aabb::new(ae::Vec2::new(118.0, 100.0), ae::Vec2::new(6.0, 20.0));
        let app = two_ranked_volumes_guarded(160.0, 7, false, Some(guard), 160.0);
        let (landed, turned) = (hits(&app), deflected(&app));
        assert_eq!(
            (landed.iter().map(|hit| hit.damage).collect::<Vec<_>>(), turned),
            (vec![14], vec![]),
            "the tip lands and the base, outranked, is not turned aside"
        );
    }

    /// The other way round: the guard covers the tip, and the base reaches the
    /// body and the guard. The tip is turned aside, and the base stands down.
    /// Measured before: both volumes were turned aside, two deflections.
    #[test]
    fn a_swing_whose_tip_meets_a_guard_is_turned_aside_once() {
        let guard = ae::Aabb::new(ae::Vec2::new(160.0, 100.0), ae::Vec2::new(10.0, 24.0));
        let app = two_ranked_volumes_guarded(160.0, 7, false, Some(guard), 160.0);
        let (landed, turned) = (hits(&app), deflected(&app));
        assert_eq!(
            (landed.len(), turned),
            (0, vec![14]),
            "the tip is turned aside, and nothing else of the swing connects"
        );
    }

    /// A tip apart from the base (a swing whose far hand and near elbow are
    /// two volumes): the tip meets only a guard, the base reaches only the
    /// body. The tip is turned aside and the base stands down. Without the
    /// guard in the rank rule, the base landed beside the deflection.
    #[test]
    fn a_tip_turned_aside_by_a_guard_outranks_a_base_on_the_body() {
        // The tip spans 212..228 and the guard 210..230, clear of the base
        // (85..175). The body at 100 is reached by the base only.
        let guard = ae::Aabb::new(ae::Vec2::new(220.0, 100.0), ae::Vec2::new(10.0, 24.0));
        let app = two_ranked_volumes_guarded(100.0, 7, false, Some(guard), 220.0);
        let (landed, turned) = (hits(&app), deflected(&app));
        assert_eq!(
            (landed.iter().map(|hit| hit.damage).collect::<Vec<_>>(), turned),
            (vec![], vec![14]),
            "the tip is turned aside and the base lands nothing beside it"
        );
    }

    /// Control: a guard the tip does not reach leaves the base free. The body
    /// stands up close, where only the base reaches; the base meets the guard
    /// and is turned aside.
    #[test]
    fn a_base_that_alone_meets_a_guard_is_turned_aside() {
        let guard = ae::Aabb::new(ae::Vec2::new(118.0, 100.0), ae::Vec2::new(6.0, 20.0));
        let app = two_ranked_volumes_guarded(100.0, 7, false, Some(guard), 160.0);
        assert_eq!((hits(&app).len(), deflected(&app)), (0, vec![7]));
    }

    /// The sourspot is not disabled — it is outranked only where the tip reaches.
    #[test]
    fn a_body_the_tip_misses_still_takes_the_base() {
        let app = two_ranked_volumes(100.0, 7, false);
        let landed = hits(&app);
        assert_eq!(landed.len(), 1, "the base alone reaches: {landed:?}");
        assert_eq!(landed[0].damage, 7, "and it lands for its own damage");
    }

    /// ⭐⭐ `wake`'S CLAIM AT THE SEAM: the hit stays ahead of the shove.
    ///
    /// A wake is a rank-1 windbox behind a rank-0 hit. A body standing in both
    /// was KICKED, and being shoved instead is what happens to a body the hit
    /// missed — so the windbox must stand down here rather than adding a push to
    /// a landed hit.
    #[test]
    fn a_body_in_both_the_hit_and_its_wake_is_hit_and_not_pushed() {
        let app = two_ranked_volumes(160.0, 0, true);
        let landed = hits(&app);
        assert_eq!(landed.len(), 1, "the wake must not add a second contact: {landed:?}");
        assert_eq!(landed[0].damage, 14, "the boot landed, not the dust");
    }

    /// And the other half of the same move: what the hit misses IS shoved.
    #[test]
    fn a_body_only_in_the_wake_is_pushed_for_no_damage() {
        let app = two_ranked_volumes(100.0, 0, true);
        let landed = hits(&app);
        assert_eq!(landed.len(), 1, "the wake reaches alone: {landed:?}");
        assert_eq!(landed[0].damage, 0, "dirt does not wound");
    }
}

mod windbox {
    use super::*;

    fn published(authored_damage: i32) -> crate::events::HitEvent {
        let (mut app, player) =
            enemy_hitbox_over_player_app_dealing(FactionRelations::default(), authored_damage);
        app.update();
        let captured = app.world().resource::<CapturedHits>();
        let cap = captured.body_hits();
        assert_eq!(cap.len(), 1, "the volume overlaps the body, so it connects");
        assert_eq!(cap[0].target, HitTarget::Body(player));
        cap[0].clone()
    }

    /// The AUTHORED zero survives to the victim, and it still LAUNCHES.
    ///
    /// Both halves matter: damage 0 is the point of the category, and a windbox
    /// that published no knockback would be a no-op rather than a push.
    #[test]
    fn a_damageless_volume_pushes_without_hurting() {
        let hit = published(0);
        assert_eq!(hit.damage, 0, "a windbox authors no damage and deals none");
        assert_eq!(
            hit.knockback.as_ref().map(|k| k.magnitude),
            Some(crate::events::HitKnockbackMagnitude::LaunchSpeed(120.0)),
            "the push is the whole move — a windbox that did not launch would be nothing"
        );
    }

    /// THE OTHER SIDE OF THE FLOOR, and the reason it cannot simply be deleted.
    ///
    /// A volume that DOES author damage must never be worn to zero by staling
    /// or difficulty scaling. One authored point stays one point.
    #[test]
    fn a_volume_that_authors_damage_still_keeps_a_point() {
        assert_eq!(published(1).damage, 1);
        assert_eq!(
            damage_floor(1),
            1,
            "an authored hit floors at one however far it is scaled down"
        );
        assert_eq!(damage_floor(0), 0, "a windbox floors at nothing");
    }

    /// How many times this volume connects with the body over `ticks`.
    fn connections(repeating: Option<bool>, ticks: usize) -> usize {
        let (mut app, _) = enemy_hitbox_over_player_app_dealing(FactionRelations::default(), 0);
        if let Some(repeating) = repeating {
            let world = app.world_mut();
            let mut q = world.query::<&mut Hitbox>();
            for mut hitbox in q.iter_mut(world) {
                hitbox.reaction = Some(ambition_entity_catalog::VolumeReaction::Windbox(
                    ambition_entity_catalog::WindboxVolume { repeating },
                ));
            }
        }
        for _ in 0..ticks {
            app.update();
        }
        app.world().resource::<CapturedHits>().body_hits().len()
    }

    /// ⭐⭐ A GUST PUSHES FOR AS LONG AS YOU STAND IN IT.
    ///
    /// The hit-once set exists so a long active window cannot re-hit a
    /// stationary target every frame — exactly right for a strike, and exactly
    /// wrong for a wind. ⛔ BOTH ARMS ARE ASSERTED: a change that made every
    /// volume repeat would satisfy the windbox half and quietly turn every
    /// lingering sword into a multihit.
    #[test]
    fn only_a_repeating_windbox_connects_more_than_once() {
        assert_eq!(
            connections(None, 4),
            1,
            "an ordinary volume connected more than once — the hit-once set is \
             not holding, and every lingering strike is now a multihit"
        );
        assert_eq!(
            connections(Some(false), 4),
            1,
            "a windbox that did NOT ask to repeat still repeated: a one-shot \
             shove is a windbox too, and it wants the ordinary rule"
        );
        assert!(
            connections(Some(true), 4) > 1,
            "a repeating gust connected only once, so it pushes on the frame you \
             enter it and never again — which is a shove, not a wind"
        );
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The perfect shield.
//
// A parry is a NEGATION resolved at the strike seam, and the fact it publishes
// is about a CATCH, not about a window standing open. Both halves are pinned:
// a raised guard that catches nothing must stay cold.
// ─────────────────────────────────────────────────────────────────────────────

/// Attacker + victim + one strike volume between them, with the victim's guard
/// in whatever state the caller wants to test.
fn parry_fixture(shield: ae::BodyShieldState) -> (App, Entity) {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.init_resource::<CapturedLandedHits>();
    app.init_resource::<CapturedParries>();
    app.add_systems(
        Update,
        (
            apply_hitbox_damage,
            capture_hits,
            capture_landed_hits,
            capture_parries,
        )
            .chain(),
    );
    let owner = app
        .world_mut()
        .spawn((
            ActorFaction::Player,
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(100.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
        ))
        .id();
    let victim = app
        .world_mut()
        .spawn((
            ActorFaction::Enemy,
            body_box(ae::CenteredAabb::from_center_size(
                ae::Vec2::new(130.0, 100.0),
                ae::Vec2::new(20.0, 40.0),
            )),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            shield,
            ambition_characters::actor::BodyCombat::default(),
            ambition_characters::actor::BodyHealth::restored(
                ambition_characters::actor::Health::new(100),
                0,
                Default::default(),
            ),
        ))
        .id();
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            anchor: HitboxAnchor::FollowOwner {
                local_offset: ae::Vec2::new(20.0, 0.0),
            },
            half_extent: ae::Vec2::new(30.0, 30.0),
            shape: None,
            facing: 1.0,
            damage: 4,
            knockback: crate::strike::HitboxKnockback::LaunchSpeed {
                base: 120.0,
                growth: Some(2.0),
            },
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
    (app, victim)
}

/// The same fixture, but the volume is a WINDBOX.
fn windbox_parry_fixture(shield: ae::BodyShieldState) -> (App, Entity) {
    let (mut app, victim) = parry_fixture(shield);
    let mut boxes = app.world_mut().query::<&mut Hitbox>();
    for mut hitbox in boxes.iter_mut(app.world_mut()) {
        hitbox.damage = 0;
        hitbox.reaction = Some(ambition_entity_catalog::VolumeReaction::Windbox(
            ambition_entity_catalog::WindboxVolume { repeating: false },
        ));
    }
    (app, victim)
}

/// A WINDBOX CANNOT BE PARRIED.
///
/// ⛔⛔ ITS AUTHORED CONTRACT IS "PUSHES, AND NOTHING ELSE" — no damage, no
/// hitstun, NO SHIELD — and the parry producer asked `shield.parrying()` for
/// every strike volume alike. Caught, a gust produced no push at all, so a
/// defender could parry the WIND.
///
/// ⚠ THE OTHER HALF IS STILL OPEN AND THIS TEST DOES NOT CLAIM IT: ordinary
/// guard resolution happens later in `resolve_body_hit`, which receives no fact
/// saying the contact is a windbox — so a gust can still be BLOCKED for shield
/// integrity, shieldstun and pushback.
#[test]
fn a_parry_window_does_not_catch_a_windbox() {
    let open = || ae::BodyShieldState {
        active: true,
        parry_window_timer: 0.05,
        ..Default::default()
    };

    // ⛔ THE CONTROL FIRST: the same window catches an ORDINARY strike, or this
    // fixture cannot tell a windbox from a parry that stopped working.
    let (mut app, victim) = parry_fixture(open());
    app.update();
    assert!(
        caught(&app, victim),
        "the parry window did not catch an ordinary strike, so the arm below \
         proves nothing"
    );

    let (mut app, victim) = windbox_parry_fixture(open());
    app.update();
    assert!(
        !caught(&app, victim),
        "a parry CAUGHT a windbox — a gust says it does not interact with a \
         shield, and a parry is the strongest form of exactly that"
    );
}

/// AN UNBLOCKABLE STRIKE IS NOT PARRIED (S0.3): a parry is a guard, and the
/// strike says no guard meets it. The control is the ordinary strike, caught
/// by the same window (`a_parry_window_does_not_catch_a_windbox` checks it).
#[test]
fn a_parry_window_does_not_catch_an_unblockable_strike() {
    let open = ae::BodyShieldState {
        active: true,
        parry_window_timer: 0.05,
        ..Default::default()
    };
    let (mut app, victim) = parry_fixture(open);
    let mut boxes = app.world_mut().query::<&mut Hitbox>();
    for mut hitbox in boxes.iter_mut(app.world_mut()) {
        hitbox.guard = ambition_entity_catalog::VolumeGuard::Unblockable;
    }
    app.update();
    assert!(!caught(&app, victim), "a parry caught an unblockable strike");
}

/// A successful parry NAMES ITS ATTACKER, which the defender's own state cannot.
///
/// ⭐⭐ THE DEFENDER ALREADY KNEW IT PARRIED — `BodyShieldState::parry_caught()`
/// has said so for as long as the cue has existed. What no reader could get is
/// WHO it parried, and that is the whole difference between a flash on the
/// shield and a counter. A retaliation has to face somebody; a Revenge gauge has
/// to credit somebody; a Witch-Time slow has to slow somebody. All three read
/// this one message rather than three defensive mechanics deriving it three
/// ways.
///
/// ⛔ AND IT CANNOT BE DERIVED FROM WHAT WAS ALREADY PUBLISHED. The parry arm
/// negates the strike and `continue`s BEFORE the damage road runs, so there is
/// no `LandedBodyHit` and no `ResolvedBodyHit` to correlate against — the
/// absence of both is exactly what a parry looks like from outside, and it is
/// also what a swing that reached nobody looks like. This is the same argument
/// `BlockedBodyHit` makes for existing: the resolver knows, so the resolver
/// says.
#[test]
fn a_parry_names_the_attacker_it_caught() {
    let guarding = ae::BodyShieldState {
        active: true,
        parry_window_timer: 0.05,
        ..Default::default()
    };
    let (mut app, victim) = parry_fixture(guarding);
    // The striker, so the assertion can name both sides rather than just count.
    let attacker = app
        .world_mut()
        .query_filtered::<Entity, With<ambition_characters::actor::ActorFaction>>()
        .iter(app.world())
        .find(|e| *e != victim)
        .expect("the fixture stands up an attacker beside the victim");
    app.update();

    let parries = &app.world().resource::<CapturedParries>().0;
    assert_eq!(
        parries.len(),
        1,
        "a caught parry published {} ParriedBodyHit(s). A counter has nothing \
         to fire on and nothing to face.",
        parries.len()
    );
    assert_eq!(
        parries[0].defender, victim,
        "the parry was credited to the wrong body"
    );
    assert_eq!(
        parries[0].attacker, attacker,
        "the parry did not name the body that swung, so a retaliation cannot \
         turn toward it and a Revenge gauge cannot credit it"
    );
}

fn caught(app: &App, victim: Entity) -> bool {
    app.world()
        .get::<ae::BodyShieldState>(victim)
        .expect("the victim carries a guard")
        .parry_caught()
}

/// A strike into an open parry window is turned away outright: no damage event
/// reaches the victim, the attacker's move never CONNECTED, and the fact the
/// cue reads is armed on the tick it happened.
#[test]
fn a_strike_into_an_open_parry_window_is_caught_and_announced() {
    let guarding = ae::BodyShieldState {
        active: true,
        parry_window_timer: 0.05,
        ..Default::default()
    };
    let (mut app, victim) = parry_fixture(guarding);
    app.update();

    let cap = app.world().resource::<CapturedHits>();
    assert!(
        cap.body_hits().is_empty(),
        "a parried strike still produced a damage event, so the parry is a \
         block rather than a negation"
    );
    assert!(
        app.world().resource::<CapturedLandedHits>().0.is_empty(),
        "a parried strike counted as a CONNECTION, so it would confirm an \
         on-hit cancel and wear itself out on the stale queue"
    );
    assert!(
        caught(&app, victim),
        "the parry caught a strike and published nothing, so a cue has no \
         moment to fire on"
    );
    let shield = app.world().get::<ae::BodyShieldState>(victim).unwrap();
    assert_eq!(
        (shield.depleted, shield.stun_timer),
        (0.0, 0.0),
        "the perfect shield paid integrity and shieldstun, which is what an \
         ordinary block costs — the whole reward for the timing is that it does not"
    );
}

/// ⭐ THE BUG THIS FACT EXISTS FOR. `parrying()` is true for a few ticks after
/// EVERY shield raise, so a cue driven off it fires whenever anybody guards. The
/// published fact must stay cold until something is actually caught.
#[test]
fn an_open_parry_window_that_catches_nothing_stays_cold() {
    let guarding = ae::BodyShieldState {
        active: true,
        parry_window_timer: 0.05,
        ..Default::default()
    };
    let (mut app, victim) = parry_fixture(guarding);
    // Move the victim out of the strike's reach: the window is wide open and
    // nothing arrives.
    app.world_mut()
        .get_mut::<ae::CenteredAabb>(victim)
        .unwrap()
        .center = ae::Vec2::new(600.0, 100.0);
    app.world_mut()
        .get_mut::<ae::BodyKinematics>(victim)
        .unwrap()
        .pos = ae::Vec2::new(600.0, 100.0);
    app.update();
    assert!(
        app.world()
            .get::<ae::BodyShieldState>(victim)
            .unwrap()
            .parrying(),
        "the fixture meant to leave the window OPEN"
    );
    assert!(
        !caught(&app, victim),
        "merely holding the window open announced a parry, which fires the cue \
         on every shield raise"
    );
}

/// A guard that is up but past its window is an ordinary block: the strike
/// resolves normally and the parry fact stays cold.
#[test]
fn a_guard_past_its_window_does_not_catch() {
    let late = ae::BodyShieldState {
        active: true,
        parry_window_timer: 0.0,
        ..Default::default()
    };
    let (mut app, victim) = parry_fixture(late);
    app.update();
    assert_eq!(
        app.world().resource::<CapturedHits>().body_hits().len(),
        1,
        "a late guard swallowed the strike at the parry seam, so blocking and \
         parrying have become the same thing"
    );
    assert!(!caught(&app, victim));
}

/// ⭐ AN AUTHORED AUTOLINK REACHES THE VICTIM'S PAYLOAD, AND CARRIES THE
/// ATTACKER'S OWN MOTION WITH IT.
///
/// The kernel's `autolink_velocity` is unit-tested, and a primitive nothing can
/// feed is worth nothing — this drives the real producer, so it is the test that
/// fails if the authored field stops reaching `HitKnockback`.
///
/// ⛔⛔ THE VELOCITY IS THE HALF THAT CAN ONLY BE SAMPLED HERE. The reaction
/// holds a victim and no attacker entity, so the producer is the only honest
/// place to answer "how fast was the attacker moving at this pulse" — and it is
/// what makes a RISING multi-hit work at all, since the correction term only
/// closes a gap. A wiring that carried the anchor and dropped the velocity would
/// pass every kernel test and drop its victim in play.
#[test]
fn an_authored_autolink_reaches_the_hit_payload_with_the_attackers_velocity() {
    const RISE: ae::Vec2 = ae::Vec2::new(0.0, -640.0);

    let arena = |autolink: Option<ambition_entity_catalog::AutolinkVolume>| {
        let mut relations = FactionRelations::default();
        relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
        let (mut app, _victim) = arena_hitbox_app(relations, ActorFaction::Boss);
        // Give the swing owner a real body that is MOVING, and author the link.
        let owner = app
            .world_mut()
            .query::<(bevy::prelude::Entity, &Hitbox)>()
            .iter(app.world())
            .map(|(_, h)| h.owner)
            .next()
            .expect("the arena spawns one hitbox");
        app.world_mut()
            .entity_mut(owner)
            .insert(ae::BodyKinematics {
                pos: ae::Vec2::new(100.0, 100.0),
                vel: RISE,
                ..Default::default()
            });
        let mut boxes = app.world_mut().query::<&mut Hitbox>();
        for mut hitbox in boxes.iter_mut(app.world_mut()) {
            hitbox.reaction = autolink.map(ambition_entity_catalog::VolumeReaction::Autolink);
        }
        app.update();
        let captured = app.world().resource::<CapturedHits>();
        captured
            .body_hits()
            .first()
            .and_then(|e| e.knockback.clone())
            .expect("the swing lands and carries a knockback")
    };

    // Poison: the same swing with nothing authored carries no follow at all, so
    // the assertion below cannot be satisfied by a field that is always set.
    assert!(
        arena(None).follow.is_none(),
        "an ordinary volume grew a follow it never authored"
    );

    let kb = arena(Some(ambition_entity_catalog::AutolinkVolume {
        anchor: (18.0, 4.0),
        carry: 1.0,
        pull: 20.0,
        max_speed: 900.0,
    }));
    let follow = kb
        .follow
        .expect("the authored autolink reached the payload");
    // ⭐ RESOLVED, not carried through. The arena's owner sits at (100,100)
    // facing +1 with gravity down, so an authored `(18, 4)` — 18 forward, 4
    // toward the attacker's feet — lands at (118, 104). Asserting the WORLD
    // point is what pins that the producer did the resolution, which is the
    // whole correction: the victim has neither the attacker's facing nor its
    // frame and must not be reconstructing this.
    assert_eq!(follow.anchor_world, ae::Vec2::new(118.0, 104.0));
    assert_eq!(follow.pull, 20.0);
    assert_eq!(
        follow.source_vel, RISE,
        "the producer did not sample the attacker's velocity, so a rising \
         multi-hit would leave its victim behind"
    );
}

/// ⭐ AN ORDINARY BLOCK IS AN OVERLAP AND NOT A CONNECTION, which is the whole
/// of D-CANCEL-ONBLOCK.
///
/// The parry arm above asserts the negation case — a CAUGHT parry writes no
/// `LandedBodyHit` — and read as if the guard question were settled. It was not:
/// a parry is a negation and an ordinary block is not, and this is the arm
/// nobody had written.
///
/// ⛔⛔ THIS ARM USED TO ASSERT THE DEFECT. Until 2026-08-31 it said *"an
/// ordinary block still counts as a connection, so a blocked move confirms an
/// `OnHit` cancel and wears itself out on the stale queue"*, and documented that
/// rather than forbidding it, because fixing it needed a channel that did not
/// exist. It exists now (`ResolvedBodyHit` carries its attacker; `BlockedBodyHit`
/// says the block by name), so the assertion inverts and the `⛔` above is the
/// receipt.
///
/// ⭐ AND THE `LandedBodyHit` IS STILL WRITTEN, deliberately. The overlap is
/// real, it is what STALES the move — a move that hits a shield has been used —
/// and it is what `OnWhiff` asks about. What changed is that the OVERLAP is no
/// longer mistaken for the VERDICT.
#[test]
fn a_blocked_strike_is_an_overlap_and_not_a_connection() {
    let guarding = ae::BodyShieldState {
        active: true,
        // No parry window: an ordinary held guard, which BLOCKS rather than
        // catching.
        parry_window_timer: 0.0,
        ..Default::default()
    };
    let (mut app, _victim) = parry_fixture(guarding);
    app.update();

    assert!(
        !app.world().resource::<CapturedLandedHits>().0.is_empty(),
        "a blocked strike stopped writing a `LandedBodyHit`. That is the OVERLAP \
         channel and the overlap really happened: it is what stales the move and \
         what `OnWhiff` asks about, so losing it hands a blocked attacker the \
         whiff escape"
    );
}

/// ⛔⛤ **THE BRAIN AND THE HIT RESOLVER GAVE DIFFERENT ANSWERS FOR
/// `knockback_growth: None`, AND MOVING THE LAW INTO ONE FUNCTION DID NOT FIX
/// IT BY ITSELF — REVIEWED 2026-09-20.**
///
/// The two authoring roads are `Some(g)` — a growth the volume states, where
/// `Some(0.0)` is FIXED knockback — and `None`, which means *"the ruleset
/// decides"* and resolves to `base * knockback_growth`. Both sides collapsed
/// them before calling the shared law, and they collapsed them DIFFERENTLY:
/// this road read `None` as the ruleset fallback and
/// `LaunchEnvelope::with_volume` read it as `0.0`.
///
/// ⭐ **THE DISAGREEMENT IS LIVE ON THE SHIPPED ROSTER AND IT IS NOT SMALL.**
/// `cellular_pulse` authors `knockback: 140.0, knockback_growth: None` and
/// `performer_trapdoor` authors `150.0 / None`; both fighters are selectable
/// in the composed smash host, which declares `knockback_growth: 0.02` and a
/// percent scale of `1.25`. At 100% against the reference body the resolver
/// throws the pulse **490px/s** and the brain scored it **140** — and called
/// it a set launch, so it declined its rage as well.
///
/// ⚠ **THE ARM COMPARES THE TWO ROADS RATHER THAN EITHER AGAINST A NUMBER.**
/// A test that pinned 490 would pass while both sides drifted together in the
/// wrong direction; what the shared-law commit CLAIMED is that the brain and
/// the resolver spend one law, and that claim is an equality between two call
/// sites in two crates.
#[test]
fn the_brain_and_the_resolver_agree_about_a_volume_that_authors_no_growth() {
    use ambition_entity_catalog::LaunchEnvelope;
    use ambition_entity_catalog::launch::{GrowthBaseCurve, LaunchConditions};

    /// The pulse's own authoring: the largest base on the roster that declines
    /// to state a growth.
    const PULSE_BASE: f32 = 140.0;
    const AT_PERCENT: i32 = 100;

    // The BRAIN's road: the catalog envelope a fighter's option layer scores.
    let brain = |growth: Option<f32>, ruleset_growth: f32, growth_scale: f32| {
        LaunchEnvelope::default()
            .with_volume(PULSE_BASE, growth, Default::default())
            .at(LaunchConditions {
                victim_damage: AT_PERCENT,
                victim_weight: 1.0,
                growth_scale,
                growth_base: GrowthBaseCurve::IDENTITY,
                ruleset_growth,
                rage: NO_RAGE,
                base_scale: 1.0,
            })
    };
    // The RESOLVER's road: what the stage actually throws.
    let resolver = |growth: Option<f32>, ruleset_growth: f32, growth_scale: f32| {
        match resolved_hitbox_knockback_magnitude(
            HitboxKnockback::LaunchSpeed {
                base: PULSE_BASE,
                growth,
            },
            AT_PERCENT,
            1.0,
            ruleset_growth,
            growth_scale,
            crate::rules::GrowthBaseCurve::IDENTITY,
            1.0,
            NO_RAGE,
        ) {
            HitKnockbackMagnitude::LaunchSpeed(speed) => speed,
            other => panic!("a launch volume resolved as {other:?}"),
        }
    };

    // ── 1. THE UNDECLARED WORLD: no fallback growth, so `None` IS a set
    // launch — which is what every Ambition room has always given it.
    assert_eq!(resolver(None, 0.0, 1.0), PULSE_BASE);
    assert_eq!(brain(None, 0.0, 1.0), resolver(None, 0.0, 1.0));

    // ── 2. THE SMASH STAGE: `knockback_growth: 0.02`, percent scale `1.25`.
    // `140 × 0.02 = 2.8` per point, `× 1.25 × 100` = 350 on top of the base.
    assert_eq!(resolver(None, 0.02, 1.25), 490.0);
    assert_eq!(
        brain(None, 0.02, 1.25),
        resolver(None, 0.02, 1.25),
        "the fighter brain prices `cellular_pulse` at {} where the stage \
         throws it {} — the same 350% gap the shared launch law was supposed \
         to close",
        brain(None, 0.02, 1.25),
        resolver(None, 0.02, 1.25),
    );

    // ── 3. `Some(0.0)` IS FIXED UNDER BOTH, which is the control: without it
    // the arm above passes for a law that simply ignores the `Option` and
    // always takes the ruleset's fallback, and the documented way to author a
    // launch that ignores percent would be gone.
    for (fallback, scale) in [(0.0, 1.0), (0.02, 1.25)] {
        assert_eq!(resolver(Some(0.0), fallback, scale), PULSE_BASE);
        assert_eq!(brain(Some(0.0), fallback, scale), PULSE_BASE);
    }

    // ⭐ AND "DOES THIS GROW" IS THE SAME QUESTION, WITH THE SAME TWO ANSWERS.
    // The brain decides whether a move is a finisher with it, and a set launch
    // declines rage — so a `None` volume read as set is wrong twice.
    let grows = |ruleset_growth: f32| {
        LaunchEnvelope::default()
            .with_volume(PULSE_BASE, None, Default::default())
            .grows_under(LaunchConditions {
                ruleset_growth,
                ..LaunchConditions::AGAINST_A_FRESH_REFERENCE_BODY
            })
    };
    assert!(!grows(0.0), "an undeclared world gives `None` no growth at all");
    assert!(
        grows(0.02),
        "on a stage that declares a fallback growth, a `None` volume is a \
         percent-scaling move and the brain must rank it as one"
    );
}

// ── A body in two places (docs/planning/engine/portals-a-body-in-two-places.md) ──

/// y is down. A floor portal at the origin, its front up, and its partner, a
/// ceiling portal at (500, -200), its front down: what goes down into the
/// floor comes down out of the ceiling.
fn floor_to_ceiling() -> ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry {
    use ae::frame::{PortalAperture, PortalFrame};
    let mut passages = ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::new();
    passages.add_pair(
        None,
        (
            PortalAperture { frame: PortalFrame::fixed(ae::Vec2::ZERO, ae::Vec2::new(0.0, -1.0)), half_length: 40.0 },
            PortalAperture { frame: PortalFrame::fixed(ae::Vec2::new(500.0, -200.0), ae::Vec2::new(0.0, 1.0)), half_length: 40.0 },
        ), ambition_platformer2d_core::frame::MapConvention::Reflection);
    passages
}

fn portal_strike_app(passages: Option<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>) -> App {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.init_resource::<crate::targeting::FriendlyFire>();
    if let Some(passages) = passages {
        app.insert_resource(passages);
    }
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    app
}

fn strike(app: &mut App, owner: Entity, anchor: HitboxAnchor, half_extent: ae::Vec2) {
    app.world_mut().spawn((
        Hitbox { status: None,
            properties: Default::default(),
            strike_sfx: None,
            owner,
            source: HitSide::Player,
            anchor,
            half_extent,
            shape: None,
            facing: 1.0,
            damage: 5,
            knockback: crate::strike::HitboxKnockback::FeelScale(1.0),
            launch_dir: None,
            frame_down: ae::Vec2::new(0.0, 1.0),
            reaction: None,
            guard: Default::default(),
        },
        HitboxLifetime { remaining_s: 0.2 },
        HitboxHits::default(),
    ));
}

fn struck(app: &App, victim: Entity) -> usize {
    app.world()
        .resource::<CapturedHits>()
        .body_hits()
        .iter()
        .filter(|e| matches!(e.target, HitTarget::Body(b) if b == victim))
        .count()
}

/// A blade thrust down into a floor portal hurts what is under its partner,
/// as deep as it went in, and not what is in the floor under the opening.
#[test]
fn a_strike_into_a_portal_hurts_at_its_partner() {
    for (passages, hurts) in [(Some(floor_to_ceiling()), true), (None, false)] {
        let mut app = portal_strike_app(passages);
        let owner = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(0.0, -60.0));
        // Its top 10 under the ceiling: the blade comes 15 out of it.
        let far = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(500.0, -170.0));
        // Its top 10 under the floor.
        let below = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(0.0, 30.0));
        // From the owner's middle, down to 15 under the floor.
        strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, 60.0) }, ae::Vec2::new(10.0, 15.0));
        app.update();
        assert_eq!(struck(&app, far), usize::from(hurts), "the far body (portals: {hurts})");
        assert_eq!(struck(&app, below), usize::from(!hurts), "the body under the opening (portals: {hurts})");
    }
}

/// A body half through a portal is hit at both ends, and once.
#[test]
fn a_body_half_through_a_portal_is_hit_at_its_far_end() {
    let mut passages = floor_to_ceiling();
    let (floor, ceiling) = { let link = passages.links_in(None)[0]; (link.enter, link.exit) };
    let mut app = portal_strike_app(None);
    let owner = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(500.0, -100.0));
    // Sunk 15 into the floor's opening: 15 of it is under the ceiling.
    let victim = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(0.0, -5.0));
    passages.add_straddler(victim, None, floor, ceiling, ambition_platformer2d_core::frame::MapConvention::Reflection);
    app.insert_resource(passages);
    // A box under the ceiling, in front of it, where the victim's feet are.
    strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, -90.0) }, ae::Vec2::splat(5.0));
    app.update();
    assert_eq!(struck(&app, victim), 1);
}

/// A feature (a boss, a breakable) is hit by the strike where it is: through
/// the pair, and not in the floor under the opening.
#[test]
fn a_strike_into_a_portal_reaches_a_feature_at_its_partner() {
    let mut app = portal_strike_app(Some(floor_to_ceiling()));
    let owner = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(0.0, -60.0));
    strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, 60.0) }, ae::Vec2::new(10.0, 15.0));
    app.update();
    let hits = app.world().resource::<CapturedHits>();
    let [feature] = hits.unresolved_feature_hits()[..] else { panic!("{:?}", hits.0) };
    let part = |at: ae::Vec2| ae::CombatVolume::aabb(ae::Aabb::new(at, ae::Vec2::splat(4.0)));
    assert!(feature.meets(&part(ae::Vec2::new(500.0, -200.0 + 10.0))), "under the ceiling");
    assert!(!feature.meets(&part(ae::Vec2::new(0.0, 10.0))), "in the floor under the opening");
    assert!(feature.meets_aabb(ae::Aabb::new(ae::Vec2::new(0.0, -10.0), ae::Vec2::splat(4.0))), "over the floor");
}

/// Two pairs one after another: down into the floor, out of a ceiling, down
/// into a second floor and out of a second ceiling. With one hop the second
/// opening is solid to the strike; where the room's rules compose them, the
/// strike hurts under the second ceiling.
#[test]
fn a_strike_through_two_chained_pairs_hurts_where_the_room_lets_it_reach() {
    use ae::frame::thread::PieceBudget;
    use ae::frame::{PortalAperture, PortalFrame};
    let ap = |x: f32, y: f32, ny: f32| PortalAperture {
        frame: PortalFrame::fixed(ae::Vec2::new(x, y), ae::Vec2::new(0.0, ny)),
        half_length: 40.0,
    };
    for (budget, hurts) in [(PieceBudget::SINGLE_HOP, false), (PieceBudget::COMPOSED, true)] {
        let mut passages = ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::new();
        passages.add_pair(None, (ap(0.0, 0.0, -1.0), ap(500.0, -200.0, 1.0)), ambition_platformer2d_core::frame::MapConvention::Reflection);
        passages.add_pair(None, (ap(500.0, -170.0, -1.0), ap(900.0, -200.0, 1.0)), ambition_platformer2d_core::frame::MapConvention::Reflection);
        passages.set_budget(None, budget);
        let mut app = portal_strike_app(Some(passages));
        let owner = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(0.0, -60.0));
        // Its top 10 under the second ceiling.
        let far = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(900.0, -170.0));
        // From the owner's middle down to 60 under the floor: out of the
        // first ceiling down past the second floor, 30 through that.
        strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, 70.0) }, ae::Vec2::new(10.0, 50.0));
        app.update();
        assert_eq!(struck(&app, far), usize::from(hurts), "{budget:?}");
    }
}

/// Two ranked volumes of one move, one carried by its owner and one placed
/// in the world, at the same place under a floor opening the owner is half
/// through. The carried one is cut by the owner's pair and reaches under the
/// ceiling; the placed one is whole in the floor. Each volume is placed by
/// its own anchor when the lower-ranked one asks whether the other reaches
/// the body too, whichever ranks first.
#[test]
fn a_ranked_sibling_is_placed_by_its_own_anchor() {
    use crate::moveset::StrikeRank;
    let carried = HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, 15.0) };
    let placed = HitboxAnchor::World { center: ae::Vec2::new(0.0, 10.0) };
    // (first-ranked, second-ranked, where the victim is, hits it takes)
    for (first, second, at, hits) in [
        // Under the ceiling only the carried volume reaches: it is second,
        // and the placed one, whole in the floor, does not stand it down.
        (placed, carried, ae::Vec2::new(500.0, -170.0), 1),
        // In the floor only the placed volume reaches: it is second, and
        // the carried one, cut away from the floor, does not stand it down.
        (carried, placed, ae::Vec2::new(0.0, 30.0), 1),
        // The control: a body both reach takes the first-ranked one only.
        (carried, carried, ae::Vec2::new(500.0, -170.0), 1),
    ] {
        let mut passages = floor_to_ceiling();
        let (floor, ceiling) = { let link = passages.links_in(None)[0]; (link.enter, link.exit) };
        let mut app = portal_strike_app(None);
        // Its bottom 15 under the floor's opening. An enemy's move: a
        // player's volume placed in the world hurts no body.
        let owner = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(0.0, -5.0));
        passages.add_straddler(owner, None, floor, ceiling, ambition_platformer2d_core::frame::MapConvention::Reflection);
        app.insert_resource(passages);
        let victim = hazard_victim(&mut app, ActorFaction::Player, at);
        for (volume, anchor) in [(0, first), (1, second)] {
            strike(&mut app, owner, anchor, ae::Vec2::splat(5.0));
            let mut boxes = app.world_mut().query_filtered::<Entity, (With<Hitbox>, Without<StrikeRank>)>();
            let made = boxes.iter(app.world()).next().expect("the volume");
            let mut made = app.world_mut().entity_mut(made);
            made.get_mut::<Hitbox>().expect("the volume").source = HitSide::Enemy;
            made.insert(StrikeRank { window: 0, volume });
        }
        app.update();
        assert_eq!(struck(&app, victim), hits, "{first:?} over {second:?}, the body at {at:?}");
    }
}

/// A refused body partition gives no false contact at the partner.
#[test]
fn a_refused_body_partition_is_not_hit_at_its_far_end() {
    let mut passages = floor_to_ceiling();
    let (floor, ceiling) = { let link = passages.links_in(None)[0]; (link.enter, link.exit) };
    let mut app = portal_strike_app(None);
    let owner = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(500.0, -100.0));
    let victim = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(0.0, -5.0));
    passages.add_straddler(victim, None, floor, ceiling, ambition_platformer2d_core::frame::MapConvention::Reflection);
    passages.set_body_budget(victim, ae::frame::thread::PieceBudget { max_hops: 0, ..ae::frame::thread::PieceBudget::COMPOSED });
    app.insert_resource(passages);
    strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, -90.0) }, ae::Vec2::splat(5.0));
    app.update();
    assert_eq!(struck(&app, victim), 0);
}

/// ⭐ A ray is one volume from where it starts: down into a floor portal, it
/// hurts what is under the partner ceiling, as far as it reaches, and not
/// what is in the floor under the opening. Its portal handling is every
/// world volume's: the resolver cuts it where it goes through.
#[test]
fn a_ray_down_into_a_portal_hurts_under_its_partner() {
    for (passages, hurts) in [(Some(floor_to_ceiling()), true), (None, false)] {
        let mut app = portal_strike_app(passages);
        let owner = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(-300.0, -300.0));
        let far = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(500.0, -170.0));
        let below = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(0.0, 30.0));
        // From 60 over the floor, straight down, 120 long: 60 of it through.
        let ray = crate::strike::RayStrike { dir: ae::Vec2::new(0.0, 1.0), length: 120.0, width: 20.0, look: "force".into() };
        app.world_mut().spawn((
            Hitbox { status: None,
                properties: Default::default(),
                strike_sfx: None,
                owner,
                source: HitSide::Boss,
                anchor: HitboxAnchor::World { center: ae::Vec2::new(0.0, -60.0) },
                half_extent: ae::Vec2::new(10.0, 120.0),
                shape: Some(ray.shape()),
                facing: 1.0,
                damage: 5,
                knockback: crate::strike::HitboxKnockback::FeelScale(1.0),
                launch_dir: None,
                frame_down: ae::Vec2::new(0.0, 1.0),
                reaction: None,
                guard: Default::default(),
            },
            HitboxLifetime { remaining_s: 0.2 },
            HitboxHits::default(),
            ray,
        ));
        app.update();
        assert_eq!(struck(&app, far), usize::from(hurts), "the far body (portals: {hurts})");
        assert_eq!(struck(&app, below), usize::from(!hurts), "the body under the opening (portals: {hurts})");
    }
}

/// A timing of the strike resolver, not a check: 24 strike volumes of 8
/// attackers against 24 guarded bodies spread over one room, each pair
/// resolved every tick. Run it in release with `--ignored --nocapture`.
/// `PA` sets the attackers, `PG=0` takes the guards away, and `PF` moves the
/// bodies that far away, so no strike reaches any.
#[test]
#[ignore]
fn profile_strike_resolution_with_guards() {
    let mut app = App::new();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
    app.add_message::<VfxInRoom>();
    app.init_resource::<CapturedHits>();
    app.insert_resource(FactionRelations::default());
    app.add_systems(Update, (apply_hitbox_damage, capture_hits).chain());
    // 8 attackers, 3 volumes each, spread over 2000 px; 24 guarded bodies
    // spread over the same span. Most pairs are far apart, as in a room.
    let attackers: usize = std::env::var("PA").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    let guards = std::env::var("PG").map_or(true, |v| v != "0");
    for a in 0..attackers {
        let x = a as f32 * 250.0;
        let owner = app.world_mut().spawn(body_box(ae::CenteredAabb::new(ae::Vec2::new(x, 100.0), ae::Vec2::new(12.0, 16.0)))).id();
        for v in 0..3u16 {
            let center = ae::Vec2::new(x + 30.0 + v as f32 * 20.0, 100.0);
            app.world_mut().spawn((
                Hitbox { status: None,
                    properties: Default::default(),
                    strike_sfx: None,
                    owner,
                    source: HitSide::Enemy,
                    anchor: HitboxAnchor::World { center },
                    half_extent: ae::Vec2::new(12.0, 12.0),
                    shape: None,
                    facing: 1.0,
                    damage: 1,
                    knockback: crate::strike::HitboxKnockback::LaunchSpeed { base: 120.0, growth: None },
                    launch_dir: None,
                    frame_down: ae::Vec2::new(0.0, 1.0),
                    reaction: None,
                    guard: Default::default(),
                },
                HitboxLifetime { remaining_s: 1000.0 },
                HitboxHits::default(),
                crate::moveset::StrikeRank { window: 0, volume: v },
            ));
        }
    }
    let far: f32 = std::env::var("PF").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    for b in 0..24 {
        let x = b as f32 * 83.0 + 400.0 + far;
        let piece = |dx: f32| crate::guard::GuardPiece {
            guard: 0,
            material: Ok(ae::frame::Sim2::IDENTITY),
            domain: ae::Aabb::new(ae::Vec2::new(x + dx, 100.0), ae::Vec2::new(4.0, 20.0)),
            faces: ambition_characters::actor::GuardFaces::Front,
            facing: -1.0,
            open_above: false,
        };
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ActorFaction::Player,
            ambition_platformer2d_core::BodyKinematics {
                pos: ae::Vec2::new(x, 100.0),
                canonical_size: ae::Vec2::new(28.0, 46.0),
                facing: -1.0,
                ..Default::default()
            },
            ae::CenteredAabb::from_center_size(ae::Vec2::new(x, 100.0), ae::Vec2::new(28.0, 46.0)),
            ambition_platformer2d_core::BodyMotionFacts::default(),
            ambition_platformer2d_core::BodyShieldState::default(),
            ambition_characters::actor::BodyCombat::default(),
            crate::guard::GuardVolumes { pieces: if guards { vec![piece(-18.0), piece(18.0)] } else { vec![] } },
        ));
    }
    app.update();
    let mut schedule_times = Vec::new();
    for _ in 0..5 {
        let start = std::time::Instant::now();
        for _ in 0..2000 {
            // Clear the dedupe so every tick resolves every pair again.
            let mut hits = app.world_mut().query::<&mut HitboxHits>();
            for mut h in hits.iter_mut(app.world_mut()) {
                *h = HitboxHits::default();
            }
            app.update();
        }
        schedule_times.push(start.elapsed().as_secs_f64() / 2000.0 * 1e6);
    }
    schedule_times.sort_by(f64::total_cmp);
    eprintln!("strike resolution: {:.2} us a tick (median of 5 runs of 2000): {:?}", schedule_times[2], schedule_times);
}

#[test]
fn a_world_strike_uses_its_authors_portal_budget_without_using_its_body_chart() {
    use ae::frame::thread::PieceBudget;
    use ae::frame::{PortalAperture, PortalFrame};
    let ap=|x,y,ny| PortalAperture {
        frame:PortalFrame::fixed(ae::Vec2::new(x,y),ae::Vec2::new(0.0,ny)),half_length:40.0,
    };
    for (budget,hits) in [(PieceBudget::SINGLE_HOP,0),(PieceBudget::COMPOSED,1)] {
        let mut passages=ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::new();
        passages.add_pair(None,(ap(0.0,0.0,-1.0),ap(500.0,-200.0,1.0)), ambition_platformer2d_core::frame::MapConvention::Reflection);
        passages.add_pair(None,(ap(500.0,-170.0,-1.0),ap(900.0,-200.0,1.0)), ambition_platformer2d_core::frame::MapConvention::Reflection);
        passages.set_budget(None,PieceBudget::SINGLE_HOP);
        let mut app=portal_strike_app(None);
        let owner=hazard_victim(&mut app,ActorFaction::Player,ae::Vec2::new(-300.0,-300.0));
        let far=hazard_victim(&mut app,ActorFaction::Enemy,ae::Vec2::new(900.0,-170.0));
        passages.set_body_budget(owner,budget);
        app.insert_resource(passages);
        strike(&mut app,owner,HitboxAnchor::World { center:ae::Vec2::new(0.0,-60.0) },ae::Vec2::new(10.0,160.0));
        app.update();
        assert_eq!(struck(&app,far),hits,"{budget:?}");
    }
}

fn body_box(aabb: ae::CenteredAabb) -> (ae::BodyKinematics, ae::CenteredAabb) {
    (ae::BodyKinematics { pos: aabb.center, canonical_size: aabb.half_size * 2.0, ..Default::default() }, aabb)
}

/// A strike follows physical scale, turn and parity while gravity stays fixed.
#[test]
fn a_strike_uses_current_material_and_keeps_its_canonical_source() {
    use ae::frame::{BodyMaterial, thread::RefusalReason};
    for reflected in [false, true] {
        for facing in [-1.0, 1.0] {
            let mut app = portal_strike_app(None);
            let at = ae::Vec2::new(800.0, 500.0);
            let rotation = bevy::math::Mat2::from_angle(0.61);
            let axes = rotation * bevy::math::Mat2::from_cols(
                if reflected { ae::Vec2::NEG_X } else { ae::Vec2::X }, ae::Vec2::Y,
            );
            let material = BodyMaterial::new(2.0, axes).unwrap();
            let owner = app.world_mut().spawn((
                ae::BodyKinematics { pos: at, material, facing, ..Default::default() },
                ActorFaction::Player,
            )).id();
            let offset = ae::Vec2::new(facing * 160.0, -60.0);
            let expected = at + axes * offset * 2.0;
            let target = hazard_victim(&mut app, ActorFaction::Enemy, expected);
            let gravity_only = hazard_victim(&mut app, ActorFaction::Enemy, at + offset);
            strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: offset }, ae::Vec2::new(3.0, 5.0));
            let mut query = app.world_mut().query::<&Hitbox>();
            let hitbox = query.single(app.world()).unwrap().clone();
            let body = *app.world().get::<ae::BodyKinematics>(owner).unwrap();
            assert!(matches!(hitbox.world_volume(None).unwrap_err().reason, RefusalReason::MissingMaterial));
            let world = hitbox.world_volume(Some(&body)).unwrap();
            assert!((world.center() - expected).length() < 0.001);
            let geometry = ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::default();
            let pieces = strike_pieces(Some(&geometry), &hitbox, Some(&body), None).unwrap();
            assert_eq!(pieces.len(), 1);
            assert_eq!(pieces[0].source(), &hitbox.source_volume());
            assert_eq!(pieces[0].world_volume(), &world);
            app.update();
            assert_eq!(struck(&app, target), 1);
            assert_eq!(struck(&app, gravity_only), 0);
        }
    }
}

/// Canonical source coordinates survive a large room translation without a world round trip.
#[test]
fn a_strike_partition_preserves_source_coordinates_at_large_translation() {
    let mut app = portal_strike_app(None);
    let owner = app.world_mut().spawn(ae::BodyKinematics {
        pos: ae::Vec2::splat(1_000_000.0),
        material: ae::frame::BodyMaterial::new(1.3, bevy::math::Mat2::from_angle(0.37)).unwrap(),
        ..Default::default()
    }).id();
    strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(1.0/3.0, 2.0/7.0) }, ae::Vec2::splat(3.7));
    let mut query = app.world_mut().query::<&Hitbox>();
    let hitbox = query.single(app.world()).unwrap();
    let body = app.world().get::<ae::BodyKinematics>(owner).unwrap();
    let geometry = ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::default();
    let pieces = strike_pieces(Some(&geometry), hitbox, Some(body), None).unwrap();
    assert_eq!(pieces[0].source(), &hitbox.source_volume());
}

/// Root reflection and aperture reflection compose once for geometry and launch.
#[test]
fn a_scaled_reflected_strike_carries_its_launch_through_an_unequal_native_pair() {
    use ae::frame::{BodyMaterial, PortalAperture, PortalFrame};
    let enter = PortalAperture { frame: PortalFrame::fixed(ae::Vec2::ZERO, ae::Vec2::NEG_Y), half_length: 40.0 };
    let exit = PortalAperture { frame: PortalFrame::fixed(ae::Vec2::new(500.0, -200.0), ae::Vec2::Y), half_length: 80.0 };
    let mut geometry = ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::new();
    geometry.add_pair(None, (enter, exit), ambition_platformer2d_core::frame::MapConvention::Reflection);
    let mut app = portal_strike_app(Some(geometry));
    let owner = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(10.0, -60.0));
    app.world_mut().get_mut::<ae::BodyKinematics>(owner).unwrap().material =
        BodyMaterial::new(0.5, bevy::math::Mat2::from_cols(ae::Vec2::NEG_X, ae::Vec2::Y)).unwrap();
    let far = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(480.0, -180.0));
    let below = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(10.0, 10.0));
    strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, 140.0) }, ae::Vec2::new(4.0, 8.0));
    let mut boxes = app.world_mut().query::<&mut Hitbox>();
    boxes.single_mut(app.world_mut()).unwrap().launch_dir = Some(crate::strike::HitboxLaunch::OwnerLocal(ae::Vec2::new(0.6, -0.8)));
    app.update();
    assert_eq!(struck(&app, far), 1);
    assert_eq!(struck(&app, below), 0);
    let hits = app.world().resource::<CapturedHits>().body_hits();
    let hit = hits.iter().find(|hit| hit.target == HitTarget::Body(far)).unwrap();
    let launch = hit.knockback.as_ref().unwrap().launch_dir.unwrap().world().normalize_or_zero();
    assert!((launch - ae::Vec2::new(0.6, -0.8)).length() < 0.00001, "launch {launch:?}");
}

/// Authored circles use physical placement and retain their empty bounding corners.
#[test]
fn physical_hurt_material_reaches_beyond_the_coarse_box_without_filling_corners() {
    for reflected in [false, true] {
        let axes = bevy::math::Mat2::from_angle(0.61)
            * bevy::math::Mat2::from_cols(
                if reflected {
                    ae::Vec2::NEG_X
                } else {
                    ae::Vec2::X
                },
                ae::Vec2::Y,
            );
        let root = ae::Vec2::new(300.0, 400.0);
        let local = ae::Vec2::new(30.0, -10.0);
        let center = root + axes * local * 2.0;
        for (at, hits) in [
            (center, 1),
            (root + local, 0),
            (center + ae::Vec2::splat(6.5), 0),
        ] {
            let mut app = portal_strike_app(Some(Default::default()));
            let victim = hazard_victim(&mut app, ActorFaction::Enemy, root);
            app.world_mut()
                .get_mut::<ae::BodyKinematics>(victim)
                .unwrap()
                .material = ae::frame::BodyMaterial::new(2.0, axes).unwrap();
            let mut hurt = crate::components::DamageableVolumes::default();
            hurt.publish_body(vec![ae::CombatVolume::Circle {
                center: local,
                radius: 4.0,
            }]);
            app.world_mut().entity_mut(victim).insert(hurt);
            strike(
                &mut app,
                Entity::PLACEHOLDER,
                HitboxAnchor::World { center: at },
                ae::Vec2::splat(0.25),
            );
            app.update();
            assert_eq!(
                struck(&app, victim),
                hits,
                "reflection {reflected}, point {at:?}"
            );
        }
    }
}

/// A scaled circular hurt region retains its source and its aperture clip.
#[test]
fn a_circular_hurt_region_is_hit_only_inside_its_native_far_side_cap() {
    use ae::frame::{PortalAperture, PortalFrame};
    for (at, hits) in [
        (ae::Vec2::new(500.0, -195.0), 1),
        (ae::Vec2::new(515.0, -195.0), 0),
        (ae::Vec2::new(500.0, -215.0), 0),
    ] {
        let mut geometry = ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::new();
        geometry.add_pair(
            None,
            (
                PortalAperture {
                    frame: PortalFrame::fixed(ae::Vec2::ZERO, ae::Vec2::NEG_Y),
                    half_length: 40.0,
                },
                PortalAperture {
                    frame: PortalFrame::fixed(ae::Vec2::new(500.0, -200.0), ae::Vec2::Y),
                    half_length: 80.0,
                },
            ), ambition_platformer2d_core::frame::MapConvention::Reflection);
        let mut app = portal_strike_app(Some(geometry));
        let victim = hazard_victim(&mut app, ActorFaction::Enemy, ae::Vec2::new(0.0, -5.0));
        app.world_mut()
            .get_mut::<ae::BodyKinematics>(victim)
            .unwrap()
            .material = ae::frame::BodyMaterial::new(
            0.5,
            bevy::math::Mat2::from_cols(ae::Vec2::NEG_X, ae::Vec2::Y),
        )
        .unwrap();
        let mut hurt = crate::components::DamageableVolumes::default();
        hurt.publish_body(vec![ae::CombatVolume::Circle {
            center: ae::Vec2::ZERO,
            radius: 20.0,
        }]);
        app.world_mut().entity_mut(victim).insert(hurt);
        strike(
            &mut app,
            Entity::PLACEHOLDER,
            HitboxAnchor::World { center: at },
            ae::Vec2::splat(0.25),
        );
        app.update();
        assert_eq!(struck(&app, victim), hits, "point {at:?}");
    }
}

#[test]
fn a_chained_half_scale_strike_keeps_its_launch_after_the_source_rebases() {
    use ae::frame::{BodyMaterial, MapConvention, PortalAperture, PortalFrame};
    use ae::frame::thread::PieceBudget;
    use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
    let ap = |x, y, normal, half_length| PortalAperture {
        frame: PortalFrame::fixed(ae::Vec2::new(x, y), normal), half_length,
    };
    let pairs = [
        (ap(0.0, 0.0, -ae::Vec2::Y, 40.0), ap(500.0, -200.0, ae::Vec2::Y, 20.0)),
        (ap(500.0, -190.0, -ae::Vec2::Y, 20.0), ap(900.0, -200.0, ae::Vec2::Y, 20.0)),
        (ap(900.0, -190.0, -ae::Vec2::Y, 20.0), ap(1300.0, -200.0, ae::Vec2::Y, 20.0)),
    ];
    let at = ae::Vec2::new(0.0, -60.0);
    let mut through = ae::frame::Sim2::IDENTITY;
    let mut geometry = BodyGeometry::new().with_default_budget(PieceBudget::COMPOSED);
    for (enter, exit) in pairs {
        geometry.add_pair(None, (enter, exit), ambition_platformer2d_core::frame::MapConvention::Reflection);
        through = through.then(ae::frame::Sim2::through(&enter, &exit, MapConvention::Reflection).unwrap()).unwrap();
    }
    for authored in [
        crate::strike::HitboxKnockback::LaunchSpeed { base: 200.0, growth: Some(0.0) },
        crate::strike::HitboxKnockback::FeelScale(1.0),
    ] {
        let mut velocities = Vec::new();
        for rebased in [false, true] {
            let mut app = portal_strike_app(if rebased { None } else { Some(geometry.clone()) });
            let owner = hazard_victim(&mut app, ActorFaction::Player, if rebased { through.point(at).unwrap() } else { at });
            if rebased {
                app.world_mut().get_mut::<ae::BodyKinematics>(owner).unwrap().material =
                    BodyMaterial::new(through.scale(), through.orthogonal()).unwrap();
            }
            let victim_at = ae::Vec2::new(1300.0, -195.0);
            let victim = hazard_victim(&mut app, ActorFaction::Enemy, victim_at);
            strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, 70.0) }, ae::Vec2::new(10.0, 50.0));
            {
                let world = app.world_mut();
                let mut hitbox = world.query::<&mut Hitbox>().single_mut(world).unwrap();
                hitbox.knockback = authored.clone();
                hitbox.launch_dir = Some(crate::strike::HitboxLaunch::OwnerLocal(ae::Vec2::new(0.6, -0.8)));
            }
            app.update();
            app.update();
            assert_eq!(struck(&app, victim), 1, "one logical strike hits once, rebased={rebased}");
            let hits = app.world().resource::<CapturedHits>();
            let hit = hits.body_hits().into_iter().find(|hit| hit.target == HitTarget::Body(victim)).unwrap();
            assert_eq!(hit.damage, 5);
            let knockback = hit.knockback.as_ref().unwrap();
            let velocity = ae::hit_response::knockback_velocity(victim_at, 1.0, ae::Vec2::Y,
                Some(knockback), ae::Vec2::ZERO, false,
                &crate::hit_reaction::hit_response_tuning(&Default::default(), false));
            let expected = through.vector(ae::Vec2::new(120.0, -160.0)).unwrap();
            match knockback.magnitude {
                ae::hit_response::HitKnockbackMagnitude::LaunchSpeed(_) =>
                    assert!(velocity.distance(expected) < 1e-4, "rebased={rebased}: {velocity:?}, expected {expected:?}"),
                ae::hit_response::HitKnockbackMagnitude::FeelScale(value) =>
                    assert_eq!(value, 1.0, "a dimensionless multiplier must survive the portal and root rebase"),
            }
            velocities.push(velocity);
        }
        assert_eq!(velocities[0], velocities[1]);
    }
}

#[test]
fn a_guard_keeps_its_exact_material_and_coverage_through_a_scaled_portal() {
    use ae::frame::{PortalFrame, PortalAperture, Sim2};
    use ae::frame::thread::VolumePiece;
    use ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry;
    let body = dummy_entity();
    for ratio in [0.5, 2.0] {
        for reflected in [false, true] {
            let turn = bevy::math::Mat2::from_angle(0.6);
            let axes = if reflected { turn * bevy::math::Mat2::from_cols(-ae::Vec2::X, ae::Vec2::Y) } else { turn };
            let material = Sim2::new(ratio, axes, ae::Vec2::new(100.0, 80.0)).unwrap();
            let guard = crate::guard::GuardPiece { guard: 0,
                domain: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(8.0, 30.0)),
                material: Ok(material), faces: ambition_characters::actor::GuardFaces::Front,
                facing: 1.0, open_above: true };
            let entry = PortalAperture { frame: PortalFrame::fixed(material.point(ae::Vec2::new(4.0, 0.0)).unwrap(),
                material.direction(-ae::Vec2::X)), half_length: if ratio == 0.5 { 80.0 } else { 40.0 } };
            let exit = PortalAperture { frame: PortalFrame::fixed(ae::Vec2::new(500.0, 80.0), ae::Vec2::X),
                half_length: if ratio == 0.5 { 40.0 } else { 80.0 } };
            let mut geometry = BodyGeometry::new();
            geometry.add_pair(None, (entry, exit), ambition_platformer2d_core::frame::MapConvention::Reflection);
            let pieces = guard.pieces(Some(&geometry), body, None).unwrap();
            let far = pieces.iter().find(|piece| !piece.path.is_empty()).expect("part of the guard crosses");
            let guard_pieces = [(guard, pieces.clone())];
            let point = material.point(ae::Vec2::new(6.0, 0.0)).unwrap();
            let carried = far.carry(point).unwrap();
            let strike = [VolumePiece::whole(ae::CombatVolume::Circle { center: carried, radius: 0.01 })];
            let source = far.carry(material.point(ae::Vec2::new(20.0, 0.0)).unwrap()).unwrap();
            assert!(turned_aside(&strike, source, &guard_pieces).unwrap().is_some());
            let behind = far.carry(material.point(ae::Vec2::new(-20.0, 0.0)).unwrap()).unwrap();
            assert!(turned_aside(&strike, behind, &guard_pieces).unwrap().is_none());
            let above = far.carry(material.point(ae::Vec2::new(20.0, -40.0)).unwrap()).unwrap();
            assert!(turned_aside(&strike, above, &guard_pieces).unwrap().is_none());

            let whole = guard.pieces(None, body, None).unwrap();
            let bounds = guard.world_volume().unwrap().bounds();
            let corner = ae::CombatVolume::Circle { center: bounds.min + ae::Vec2::splat(0.01), radius: 0.001 };
            assert!(!VolumePiece::whole(corner).meets(&whole[0]), "the bound's empty corner is not a guard");
            let invalid = crate::guard::GuardPiece { material: Err(ae::frame::NumericFault::Overflow), ..guard };
            assert!(matches!(invalid.pieces(None, body, None), Err(ae::frame::thread::Refusal {
                reason: ae::frame::thread::RefusalReason::Numeric(ae::frame::NumericFault::Overflow), .. })));
            assert!(invalid.covers(source).is_err());
        }
    }
}

#[test]
fn a_guard_rebounds_a_portal_strike_in_the_chart_where_they_meet() {
    use crate::guard::{GuardPiece, GuardState, GuardVolumes};
    use ambition_characters::actor::{BodyCombat, GuardFaces, GuardSpec, CharacterForm};
    use ambition_characters::prepared::PreparedCharacterRegistry;
    use ae::frame::{MapConvention, PortalAperture, PortalFrame, Sim2};
    for ratio in [0.5, 2.0] {
        for convention in [MapConvention::Reflection, MapConvention::Rotation] {
            let mut passages = ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry::new();
            passages.add_pair(None, (
                PortalAperture { frame: PortalFrame::fixed(ae::Vec2::ZERO, -ae::Vec2::Y), half_length: 80.0 },
                PortalAperture { frame: PortalFrame::fixed(ae::Vec2::new(500.0, -200.0), ae::Vec2::Y), half_length: 80.0 * ratio },
            ), convention);
            let contact_map = passages.links_in(None)[0].map().unwrap();
            let boost = ae::Vec2::new(70.0, -30.0);
            let mut app = portal_strike_app(Some(passages));
            app.add_message::<ambition_sfx::OwnedSfxMessage>();
            app.add_systems(Update, crate::guard::resolve_deflects.after(apply_hitbox_damage));
            let definition = ambition_characters::actor::definition::CharacterDefinition::new("npc_guard", "Guard", "test");
            let mut prepared = ambition_characters::prepared::prepare_and_finalize_for_test(definition,
                &ambition_characters::prepared::CharacterBindings::default()).prepared;
            let feel = ambition_characters::actor::Deflect { rebound_speed: 300.0, rebound_lift: 120.0,
                push: 40.0, ..Default::default() };
            prepared.guards = vec![GuardSpec { part: Some(ambition_characters::actor::PartBox::Shield),
                faces: GuardFaces::Around, open_above: false, lowered_in: Vec::new(), inset_px: 0.0,
                deflect: feel, breaks: None }];
            let mut registry = PreparedCharacterRegistry::default();
            registry.insert_prepared(prepared);
            app.insert_resource(registry);
            let owner = hazard_victim(&mut app, ActorFaction::Player, ae::Vec2::new(0.0, -60.0));
            let defender_at = ae::Vec2::new(500.0 - 20.0 * ratio, -200.0 + 30.0 * ratio);
            let defender = hazard_victim(&mut app, ActorFaction::Enemy, defender_at);
            app.world_mut().get_mut::<ae::BodyKinematics>(owner).unwrap().vel = contact_map.inverse().unwrap().vector(boost).unwrap();
            app.world_mut().get_mut::<ae::BodyKinematics>(defender).unwrap().vel = boost;
            app.world_mut().entity_mut(owner).insert(ae::BodyFlightState::default());
            app.world_mut().entity_mut(defender).insert((CharacterForm::new("npc_guard"), GuardState::default(),
                ae::BodyFlightState::default(), GuardVolumes { pieces: vec![GuardPiece { guard: 0,
                    domain: ae::Aabb::new(ae::Vec2::new(20.0, -20.0) * ratio, ae::Vec2::new(10.0, 20.0) * ratio),
                    material: Ok(Sim2::new(1.0, bevy::math::Mat2::IDENTITY, defender_at).unwrap()),
                    faces: GuardFaces::Around, facing: 1.0, open_above: false }] }));
            strike(&mut app, owner, HitboxAnchor::FollowOwner { local_offset: ae::Vec2::new(0.0, 60.0) }, ae::Vec2::new(10.0, 15.0));
            app.update();
            assert_eq!(struck(&app, defender), 0, "the guard stops damage");
            let attack = app.world().get::<ae::BodyFlightState>(owner).unwrap();
            let expected = contact_map.inverse().unwrap().vector(boost + ae::Vec2::new(feel.rebound_speed, -feel.rebound_lift)).unwrap();
            assert!((attack.pending_launch - expected).length() < 0.01,
                "the root launch maps to an outward contact rebound: {:?}, expected {expected:?}", attack.pending_launch);
            assert!((attack.carried_run - attack.pending_launch.x).abs() < 0.01);
            assert_eq!(app.world().get::<ae::BodyFlightState>(defender).unwrap().pending_launch,
                boost + ae::Vec2::new(-feel.push, 0.0));
            assert_eq!(app.world().get::<GuardState>(defender).unwrap().deflects, 1);
            assert_eq!(app.world().get::<BodyCombat>(owner).unwrap().recoil_lock_timer, feel.lockout_s);
            assert_eq!(app.world().get::<BodyCombat>(defender).unwrap().hitstop_timer, feel.hitstop_s);
            app.update();
            assert_eq!(app.world().get::<GuardState>(defender).unwrap().deflects, 1, "one strike is deflected once");
        }
    }
}

#[test]
fn same_frame_volumes_keep_separate_posture_policies() {
    use ambition_hit_spec::{HitProperties, HitTargets};
    for (grounded, prone, expected) in [(true, false, 4), (false, false, 8), (true, true, 12)] {
        let mut relations = FactionRelations::default();
        relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
        let (mut app, victim) = arena_hitbox_app(relations, ActorFaction::Boss);
        app.world_mut().entity_mut(victim).insert(ae::BodyGroundState { on_ground: grounded, ..Default::default() });
        app.world_mut().get_mut::<ae::BodyMotionFacts>(victim).unwrap().knocked_down = prone;
        let world = app.world_mut();
        let (entity, template) = world.query::<(Entity, &Hitbox)>().single(world).map(|(e,h)| (e,h.clone())).unwrap();
        world.entity_mut(entity).despawn();
        for (rank, (damage, targets)) in [
            (4, HitTargets { grounded: true, airborne: false, prone: false }),
            (8, HitTargets { grounded: false, airborne: true, prone: false }),
            (12, HitTargets { grounded: false, airborne: false, prone: true }),
        ].into_iter().enumerate() {
            world.spawn((Hitbox {damage, properties: HitProperties {targets, ..Default::default()}, ..template.clone()}, HitboxHits::default(), crate::moveset::StrikeRank { window: 0, volume: rank as u16 }));
        }
        app.update();
        let hits = app.world().resource::<CapturedHits>().body_hits();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].damage, expected);
    }
}

#[test]
fn a_refused_posture_does_not_spend_the_strike_contact() {
    use ambition_hit_spec::HitTargets;
    let mut relations = FactionRelations::default();
    relations.set_mutual_hostile(ActorFaction::Enemy, ActorFaction::Boss, true);
    let (mut app, victim) = arena_hitbox_app(relations, ActorFaction::Boss);
    app.world_mut().entity_mut(victim).insert(ae::BodyGroundState::default());
    let world = app.world_mut();
    world.query::<&mut Hitbox>().single_mut(world).unwrap().properties.targets = HitTargets { grounded: true, airborne: false, prone: false };
    app.update();
    assert!(app.world().resource::<CapturedHits>().body_hits().is_empty());
    app.world_mut().get_mut::<ae::BodyGroundState>(victim).unwrap().on_ground = true;
    app.update();
    assert_eq!(app.world().resource::<CapturedHits>().body_hits().len(), 1);
}
