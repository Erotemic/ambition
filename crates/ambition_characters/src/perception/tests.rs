use super::*;

fn self_view_at(pos: ae::Vec2, faction: ActorFaction) -> SelfView {
    SelfView {
        pos,
        vel: ae::Vec2::ZERO,
        facing: 1.0,
        half_extent: ae::Vec2::new(10.0, 16.0),
        gravity_down: ae::Vec2::new(0.0, 1.0),
        on_ground: true,
        alive: true,
        faction,
        can_fire: true,
        can_blink: false,
        burst: ambition_platformer2d_core::BurstManeuver::None,
        can_shield: false,
        ..Default::default()
    }
}

fn perceived(id: &str, pos: ae::Vec2, faction: ActorFaction, hostile: bool) -> PerceivedActor {
    PerceivedActor {
        id: id.to_string(),
        pos,
        vel: ae::Vec2::ZERO,
        facing: 1.0,
        half_extent: ae::Vec2::new(10.0, 16.0),
        faction,
        hostile_to_self: hostile,
        alive: true,
        on_ground: true,
        shield_raised: false,
        ..Default::default()
    }
}

fn wall(center: ae::Vec2, half: ae::Vec2) -> PerceivedSolid {
    PerceivedSolid {
        aabb: ae::Aabb::new(center, half),
        kind: SolidKind::Solid,
        open_for_self: false,
    }
}

#[test]
fn viewport_contains_is_axis_aligned() {
    let v = Viewport::around(ae::Vec2::new(100.0, 100.0), ae::Vec2::new(50.0, 30.0));
    assert!(v.contains(ae::Vec2::new(140.0, 120.0)));
    assert!(!v.contains(ae::Vec2::new(160.0, 100.0))); // outside x
    assert!(!v.contains(ae::Vec2::new(100.0, 140.0))); // outside y
}

#[test]
fn nearest_hostile_picks_closest_alive_foe() {
    let view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(500.0)),
        actors: vec![
            perceived("far", ae::Vec2::new(300.0, 0.0), ActorFaction::Boss, true),
            perceived("near", ae::Vec2::new(80.0, 0.0), ActorFaction::Boss, true),
            perceived("ally", ae::Vec2::new(20.0, 0.0), ActorFaction::Enemy, false),
        ],
        projectiles: vec![],
        terrain: vec![],
        portals: vec![],
        sim_time: 0.0,
        ..Default::default()
    };
    assert_eq!(view.nearest_hostile().map(|a| a.id.as_str()), Some("near"));
    // The closer-but-non-hostile ally is ignored.
    assert_eq!(view.hostiles().count(), 2);
}

#[test]
fn line_of_fire_blocked_by_wall_clear_otherwise() {
    // Self at origin, target straight right at (200, 0). A wall at x=100 blocks.
    let view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(500.0)),
        actors: vec![],
        projectiles: vec![],
        terrain: vec![wall(ae::Vec2::new(100.0, 0.0), ae::Vec2::new(8.0, 40.0))],
        portals: vec![],
        sim_time: 0.0,
        ..Default::default()
    };
    assert!(
        !view.line_of_fire(ae::Vec2::new(200.0, 0.0)),
        "a wall between self and target blocks the shot"
    );
    // A target above the wall (clear sky) is in line of fire.
    assert!(
        view.line_of_fire(ae::Vec2::new(200.0, -200.0)),
        "a path that misses the wall is clear"
    );
}

#[test]
fn incoming_threats_only_hostile_and_closing() {
    let me = ae::Vec2::ZERO;
    let view = WorldView {
        self_view: self_view_at(me, ActorFaction::Enemy),
        viewport: Viewport::around(me, ae::Vec2::splat(500.0)),
        actors: vec![],
        projectiles: vec![
            // hostile, closing (to the left, toward me from the right)
            PerceivedProjectile {
                pos: ae::Vec2::new(100.0, 0.0),
                vel: ae::Vec2::new(-200.0, 0.0),
                damage: 1,
                hostile_to_self: true,
            },
            // hostile, receding
            PerceivedProjectile {
                pos: ae::Vec2::new(100.0, 0.0),
                vel: ae::Vec2::new(200.0, 0.0),
                damage: 1,
                hostile_to_self: true,
            },
            // closing but friendly
            PerceivedProjectile {
                pos: ae::Vec2::new(-100.0, 0.0),
                vel: ae::Vec2::new(200.0, 0.0),
                damage: 1,
                hostile_to_self: false,
            },
        ],
        terrain: vec![],
        portals: vec![],
        sim_time: 0.0,
        ..Default::default()
    };
    assert_eq!(view.incoming_threats().count(), 1);
}

#[test]
fn linked_portal_finds_the_paired_exit() {
    let blue_a = PerceivedPortal {
        pos: ae::Vec2::new(50.0, 0.0),
        normal: ae::Vec2::new(-1.0, 0.0),
        half_extent: ae::Vec2::new(4.0, 24.0),
        channel_key: 7,
    };
    let blue_b = PerceivedPortal {
        pos: ae::Vec2::new(300.0, 0.0),
        normal: ae::Vec2::new(1.0, 0.0),
        half_extent: ae::Vec2::new(4.0, 24.0),
        channel_key: 7,
    };
    let orange = PerceivedPortal {
        pos: ae::Vec2::new(150.0, 0.0),
        normal: ae::Vec2::new(0.0, -1.0),
        half_extent: ae::Vec2::new(24.0, 4.0),
        channel_key: 9,
    };
    let view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(500.0)),
        actors: vec![],
        projectiles: vec![],
        terrain: vec![],
        portals: vec![blue_a, blue_b, orange],
        sim_time: 0.0,
        ..Default::default()
    };
    // Entering blue_a emerges at blue_b (same channel, other aperture).
    assert_eq!(view.linked_portal(&blue_a).map(|p| p.pos), Some(blue_b.pos));
    // The orange aperture has no pair in view → no linked exit.
    assert!(view.linked_portal(&orange).is_none());
}

#[test]
fn memory_retains_target_after_it_leaves_view() {
    // Tick 1: a hostile is in view → memorized at full confidence.
    let mut mem = WorldMemory::default();
    let in_view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(300.0)),
        actors: vec![perceived(
            "boss",
            ae::Vec2::new(100.0, 0.0),
            ActorFaction::Boss,
            true,
        )],
        projectiles: vec![],
        terrain: vec![],
        portals: vec![],
        sim_time: 0.0,
        ..Default::default()
    };
    mem.update(&in_view, 0, 1.0 / 60.0);
    assert_eq!(mem.get("boss").map(|m| m.confidence), Some(1.0));

    // Now it leaves view: empty actor list, several ticks pass. The target is
    // still remembered (decaying), so a brain can pursue its last-known spot.
    let mut empty = in_view.clone();
    empty.actors.clear();
    for i in 0..30 {
        empty.sim_time = (i as f32 + 1.0) / 60.0;
        mem.update(&empty, 0, 1.0 / 60.0);
    }
    let remembered = mem
        .last_known_hostile()
        .expect("the hostile that left view is still pursued");
    assert!(
        remembered.confidence < 1.0 && remembered.confidence > WorldMemory::FORGET_BELOW,
        "confidence decays but the target is not yet forgotten: {}",
        remembered.confidence
    );
    assert_eq!(remembered.faction, ActorFaction::Boss);
}

/// ⛔⛔ **NOTHING ASSERTED THAT A VISIBLE ACTOR'S MEMORY IS REFRESHED.** The suite
/// covered "retained after it leaves view" and "forgotten after long absence" —
/// both about actors that are GONE. An actor still standing there had no test at
/// all, and `WorldMemory::update`'s refresh loop could be turned into a no-op
/// with all 395 tests green.
///
/// Found by poisoning it while changing that exact loop, which is the only
/// reason the change was not made on an untested contract.
///
/// What it costs when it breaks: a remembered actor keeps its FIRST-SEEN position
/// for as long as it stays visible, and confidence never returns to 1.0 after a
/// dip. A pursuing brain walks to where its target used to be while the target is
/// in plain sight — and nothing panics.
#[test]
fn memory_refreshes_an_actor_that_is_still_in_view() {
    let mut mem = WorldMemory::default();
    let mut view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(300.0)),
        actors: vec![perceived(
            "boss",
            ae::Vec2::new(100.0, 0.0),
            ActorFaction::Boss,
            true,
        )],
        projectiles: vec![],
        terrain: vec![],
        portals: vec![],
        sim_time: 0.0,
        ..Default::default()
    };
    mem.update(&view, 0, 1.0 / 60.0);
    assert_eq!(
        mem.get("boss").map(|m| m.pos),
        Some(ae::Vec2::new(100.0, 0.0))
    );

    // It walks, staying in view the whole time.
    view.actors[0].pos = ae::Vec2::new(160.0, 20.0);
    view.sim_time = 1.0 / 60.0;
    mem.update(&view, 0, 1.0 / 60.0);

    let remembered = mem.get("boss").expect("still remembered");
    assert_eq!(
        remembered.pos,
        ae::Vec2::new(160.0, 20.0),
        "a visible actor's remembered position must follow it; a stale position \
         sends a pursuing brain to where it used to be"
    );
    assert_eq!(
        remembered.confidence, 1.0,
        "and seeing it holds confidence at full"
    );
}

/// The other half: re-seeing an actor must RESTORE confidence, not leave it decayed.
///
/// Premise guard for the arm above — that one would pass on a refresh that
/// updated position and forgot confidence, which is the half a pursuing brain
/// ranks its targets by.
#[test]
fn re_seeing_a_faded_actor_restores_its_confidence() {
    let mut mem = WorldMemory::default();
    let mut view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(300.0)),
        actors: vec![perceived(
            "boss",
            ae::Vec2::new(100.0, 0.0),
            ActorFaction::Boss,
            true,
        )],
        projectiles: vec![],
        terrain: vec![],
        portals: vec![],
        sim_time: 0.0,
        ..Default::default()
    };
    mem.update(&view, 0, 1.0 / 60.0);

    // Out of sight long enough to fade, but not to be forgotten.
    let mut gone = view.clone();
    gone.actors.clear();
    for i in 0..30 {
        gone.sim_time = (i as f32 + 1.0) / 60.0;
        mem.update(&gone, 0, 1.0 / 60.0);
    }
    let faded = mem.get("boss").expect("not forgotten yet").confidence;
    assert!(
        faded < 1.0,
        "the premise: it has to have FADED for restoring to mean anything ({faded})"
    );

    view.sim_time = 1.0;
    mem.update(&view, 0, 1.0 / 60.0);
    assert_eq!(
        mem.get("boss").map(|m| m.confidence),
        Some(1.0),
        "seeing it again restores full confidence"
    );
}

#[test]
fn memory_forgets_after_long_absence() {
    let mut mem = WorldMemory::default();
    let mut view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(300.0)),
        actors: vec![perceived(
            "ghost",
            ae::Vec2::new(50.0, 0.0),
            ActorFaction::Boss,
            true,
        )],
        projectiles: vec![],
        terrain: vec![],
        portals: vec![],
        sim_time: 0.0,
        ..Default::default()
    };
    mem.update(&view, 0, 1.0 / 60.0);
    view.actors.clear();
    // ~20s of absence at the 3s half-life takes confidence well below the floor.
    for _ in 0..40 {
        mem.update(&view, 0, 0.5);
    }
    assert!(
        mem.is_empty(),
        "a target unseen for many half-lives is forgotten"
    );
}

// ── FB1: the perception delay buffer (the no-cheat contract's §1.3) ──

fn view_at_time(t: f32) -> WorldView {
    WorldView {
        sim_time: t,
        ..Default::default()
    }
}

#[test]
fn a_zero_delay_buffer_shows_the_live_view() {
    let mut d = DelayedPerception::new(0);
    d.observe(view_at_time(1.0));
    assert_eq!(d.perceive().map(|v| v.sim_time), Some(1.0));
    d.observe(view_at_time(2.0));
    assert_eq!(d.perceive().map(|v| v.sim_time), Some(2.0));
    assert!(d.warm());
}

/// The whole point: at level 9 the brain sees the world 9 ticks ago.
#[test]
fn a_warm_buffer_shows_the_world_exactly_delay_ticks_late() {
    let mut d = DelayedPerception::new(3);
    for t in 0..10 {
        d.observe(view_at_time(t as f32));
    }
    assert!(d.warm());
    assert_eq!(
        d.perceive().map(|v| v.sim_time),
        Some(6.0),
        "tick 9 observed; the brain must be looking at tick 9-3"
    );
    assert_eq!(d.buffered(), 4);
}

/// A slower reaction cannot undo the sighting of an attack.
#[test]
fn a_reaction_moves_the_view_by_at_most_the_spread() {
    let mut d = DelayedPerception::new(18);
    assert_eq!(d.spread_ticks(), 3);
    for t in 0..40 {
        d.observe(view_at_time(t as f32));
    }
    let seen = |d: &DelayedPerception| d.perceive().map(|v| v.sim_time);
    assert_eq!(seen(&d), Some(21.0), "before the first reaction, the mean delay");
    d.react(-1.0);
    assert_eq!(seen(&d), Some(24.0), "the quickest reaction");
    d.react(1.0);
    for t in 40..=45 {
        assert_eq!(seen(&d), Some(24.0));
        d.observe(view_at_time(t as f32));
    }
    assert!(d.warm());
    d.observe(view_at_time(46.0));
    assert_eq!(seen(&d), Some(25.0), "the slowest reaction");
    d.react(0.0);
    assert_eq!(seen(&d), Some(28.0));
    d.react(7.0);
    assert_eq!(d.age_ticks(), 21, "a sample out of range is clamped");
}

/// ⭐ Q167: THE BODY IS SEEN NOW, AS ONE SNAPSHOT; THE WORLD IS SEEN LATE.
/// Whatever reaction the brain draws, the view it reads carries this tick's
/// whole `SelfView` (position and ground contact from the same tick, never a
/// live position beside a stale contact) and the foe and `sim_time` of the
/// delayed tick.
#[test]
fn the_body_is_seen_now_and_the_world_late() {
    let mut d = DelayedPerception::new(6);
    d.react(1.0);
    for t in 0..20 {
        let mut view = view_at_time(t as f32);
        view.self_view.pos = ae::Vec2::new(t as f32, 0.0);
        view.self_view.on_ground = t % 2 == 0;
        view.self_view.phase_remaining = t as f32;
        view.actors.push(PerceivedActor {
            pos: ae::Vec2::new(100.0 + t as f32, 0.0),
            ..Default::default()
        });
        d.observe(view);
    }
    for sample in [1.0, 0.0, -1.0] {
        d.react(sample);
        let seen = d.perceive().expect("warm");
        let age = d.age_ticks() as f32;
        assert_eq!(seen.sim_time, 19.0 - age, "the world is `age` ticks late");
        assert_eq!(seen.actors[0].pos.x, 119.0 - age, "and so is the foe");
        assert_eq!(seen.self_view.pos.x, 19.0, "the body is this tick's");
        assert!(!seen.self_view.on_ground, "its contact is the same tick's as its position");
        assert_eq!(seen.self_view.phase_remaining, 19.0, "and so is its move clock");
        assert_eq!(seen.staleness_s(), age, "staleness is the world's age");
    }
}

/// A brain spawned mid-fight reacts more slowly than its profile for a few ticks — it never gets a
/// same-tick perceive→act cheat at the exact moment a fight begins, which is the moment FB4's
/// humanity check is watching.
#[test]
fn warming_up_is_stale_never_fresh() {
    let mut d = DelayedPerception::new(5);
    assert!(d.perceive().is_none(), "blind before the first observe");
    for t in 0..5 {
        d.observe(view_at_time(t as f32));
        assert!(!d.warm());
        let seen = d.perceive().expect("something buffered").sim_time;
        let age = t as f32 - seen;
        assert!(
            age <= d.delay_ticks() as f32,
            "never fresher than the profile"
        );
        assert_eq!(seen, 0.0, "the oldest held view, not the newest");
    }
}

#[test]
fn reaction_ms_converts_at_the_sim_rate() {
    // The doc's ladder endpoints, at 60 Hz.
    assert_eq!(
        DelayedPerception::from_reaction_ms(150.0, 60.0).delay_ticks(),
        9
    );
    assert_eq!(
        DelayedPerception::from_reaction_ms(500.0, 60.0).delay_ticks(),
        30
    );
    assert_eq!(
        DelayedPerception::from_reaction_ms(0.0, 60.0).delay_ticks(),
        0
    );
}

/// A respawn or room change invalidates every buffered view. The brain goes
/// blind for a tick rather than acting on a picture of the old room.
#[test]
fn clearing_blinds_the_brain_rather_than_stranding_a_stale_room() {
    let mut d = DelayedPerception::new(2);
    for t in 0..5 {
        d.observe(view_at_time(t as f32));
    }
    d.clear();
    assert!(d.perceive().is_none());
    d.observe(view_at_time(100.0));
    assert_eq!(d.perceive().map(|v| v.sim_time), Some(100.0));
}

// ── FB1: stage geometry, the L1 classifier's missing input ──

fn stage_400() -> StageView {
    StageView {
        bounds: ae::Aabb::new(ae::Vec2::new(200.0, 200.0), ae::Vec2::new(200.0, 200.0)),
    }
}

#[test]
fn offstage_is_outside_the_rooms_envelope() {
    let s = stage_400();
    assert!(!s.offstage(ae::Vec2::new(200.0, 200.0)));
    assert!(
        !s.offstage(ae::Vec2::new(0.0, 0.0)),
        "the corner is on-stage"
    );
    assert!(s.offstage(ae::Vec2::new(-1.0, 200.0)), "past the left edge");
    assert!(
        s.offstage(ae::Vec2::new(200.0, 401.0)),
        "under the blastzone"
    );
}

#[test]
fn distance_to_edge_is_zero_offstage_and_measures_corner_pressure_on_it() {
    let s = stage_400();
    assert_eq!(s.distance_to_edge(ae::Vec2::new(-50.0, 200.0)), 0.0);
    assert_eq!(s.distance_to_edge(ae::Vec2::new(200.0, 200.0)), 200.0);
    assert_eq!(
        s.distance_to_edge(ae::Vec2::new(10.0, 200.0)),
        10.0,
        "cornered: 10px from the left wall"
    );
}

/// The two L1 predicates the stage exists to serve: `Recovery` (self offstage)
/// and `EdgeGuard` (the opponent is).
#[test]
fn the_view_answers_recovery_and_edgeguard() {
    let mut view = WorldView {
        self_view: self_view_at(ae::Vec2::new(-40.0, 200.0), ActorFaction::Enemy),
        stage: stage_400(),
        actors: vec![perceived(
            "foe",
            ae::Vec2::new(200.0, 200.0),
            ActorFaction::Player,
            true,
        )],
        ..Default::default()
    };
    assert!(view.self_offstage(), "self is past the left blastzone");
    assert!(!view.actor_offstage(&view.actors[0]));

    view.self_view.pos = ae::Vec2::new(200.0, 200.0);
    view.actors[0].pos = ae::Vec2::new(200.0, 500.0);
    assert!(!view.self_offstage());
    assert!(view.actor_offstage(&view.actors[0]), "they are recovering");
}

/// A default view has an EMPTY stage, so every point is offstage. The first
/// draft used a zero-size box at the origin, which made the origin — and only
/// the origin — read as on-stage. That is exactly the kind of quiet lie the
/// view must not tell.
#[test]
fn a_stageless_view_reads_as_entirely_offstage() {
    assert!(WorldView::default().self_offstage());
    let s = StageView::default();
    assert!(s.offstage(ae::Vec2::ZERO));
    assert!(s.offstage(ae::Vec2::new(1e6, -1e6)));
    assert_eq!(s.distance_to_edge(ae::Vec2::ZERO), 0.0);
}

// ── FB1: the damage meter (CM1's smash-percent axis) ──

#[test]
fn damage_frac_normalizes_and_survives_an_unknown_max() {
    let mut a = perceived("foe", ae::Vec2::ZERO, ActorFaction::Player, true);
    a.health_max = 200;
    a.damage_taken = 50;
    assert_eq!(a.damage_frac(), 0.25);
    a.health_max = 0;
    assert_eq!(a.damage_frac(), 0.0, "unknown max reads as undamaged");
}

#[test]
fn phase_classification_names_the_punish_windows() {
    assert!(BodyPhase::AttackStartup.is_punishable());
    assert!(BodyPhase::AttackRecovery.is_punishable());
    assert!(BodyPhase::Hitstun.is_punishable());
    assert!(
        !BodyPhase::AttackActive.is_punishable(),
        "the hitbox is out — walking in is not a punish"
    );
    assert!(!BodyPhase::Neutral.is_punishable());
    assert!(BodyPhase::AttackActive.is_attacking());
    assert!(!BodyPhase::Shielding.is_attacking());
}

/// The tie has to break somewhere, and it has to break the same way twice.
///
/// Two hostiles in view are both at confidence `1.0`, so `last_known_hostile`'s
/// `max_by` is deciding by iteration order. Under a `std::collections::HashMap`
/// that order is `RandomState`, seeded per process: the enemy chased a different
/// player on every run of the same binary on the same inputs (ADR 0023).
///
/// A `BTreeMap` walks ids in order, and `max_by` keeps the LAST maximum, so the
/// greatest id wins. That is not a tiebreak anyone would choose. It is a tiebreak
/// that exists, which is the whole requirement.
#[test]
fn a_tie_between_two_remembered_hostiles_breaks_the_same_way_every_time() {
    let foe = |id: &str, x: f32| PerceivedActor {
        id: id.to_string(),
        pos: ae::Vec2::new(x, 0.0),
        faction: ActorFaction::Player,
        hostile_to_self: true,
        alive: true,
        ..Default::default()
    };
    // Insertion order is deliberately the reverse of id order, so a map that
    // remembered insertion would disagree with one that sorts.
    let view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        actors: vec![foe("zeta", 1.0), foe("alpha", 2.0), foe("mu", 3.0)],
        ..Default::default()
    };

    let mut first = WorldMemory::default();
    first.update(&view, 0, 0.016);
    let winner = first.last_known_hostile().expect("someone is remembered");
    assert_eq!(
        winner.pos.x, 1.0,
        "`zeta` — the greatest id, at equal confidence"
    );

    // Same inputs, a fresh map, many times: one answer.
    for _ in 0..64 {
        let mut again = WorldMemory::default();
        again.update(&view, 0, 0.016);
        assert_eq!(
            again.last_known_hostile().map(|m| m.pos.x),
            Some(winner.pos.x),
            "the tiebreak moved between two runs of the same binary"
        );
    }

    // And confidence still outranks the id: a decayed `zeta` loses to a fresh one.
    let seen_only_mu = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        actors: vec![foe("mu", 3.0)],
        ..Default::default()
    };
    first.update(&seen_only_mu, 0, 1.0);
    assert_eq!(
        first.last_known_hostile().map(|m| m.pos.x),
        Some(3.0),
        "the in-view foe beats the fading one, whatever their ids"
    );
}

/// A body standing ON the lip still sees the lip.
///
/// `supporting_floor` matched a solid against the body's CENTRE, so a fighter
/// whose centre had crossed the platform's edge — feet still on it, `on_ground`
/// still true — matched nothing and `floor_ahead` answered `None`, which every
/// ledge question in the brain reads as *"no ledge here"*.
///
/// Blind at the one position where the edge is the only thing that matters.
#[test]
fn a_body_on_the_lip_reports_the_edge_it_is_standing_on() {
    // A platform spanning x 110..530, top at y=300 — the smash stage's.
    let platform = wall(ae::Vec2::new(320.0, 316.0), ae::Vec2::new(210.0, 16.0));
    let view_at = |x: f32| WorldView {
        // Feet at y=300: `self_view_at`'s half extent is (10, 16), so a centre
        // at 284 puts the feet exactly on the platform's top face.
        self_view: self_view_at(ae::Vec2::new(x, 284.0), ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::new(x, 284.0), ae::Vec2::splat(500.0)),
        terrain: vec![platform],
        ..Default::default()
    };

    // Well inside: the right edge is 34 away, which this always answered.
    let inside = view_at(496.0);
    assert_eq!(inside.floor_ahead(1.0), Some(34.0));

    // ON the lip — centre 7px past the edge, feet still supported. The distance
    // is NEGATIVE, which is the honest answer: being past an edge is not the
    // absence of one.
    let on_the_lip = view_at(537.0);
    let ahead = on_the_lip
        .floor_ahead(1.0)
        .expect("a body whose feet are on the platform can see its edge");
    assert!(
        ahead < 0.0,
        "a body 7px past the right edge reported {ahead} of floor ahead"
    );
    assert!(
        on_the_lip
            .floor_edge_distance()
            .is_some_and(|distance| distance < 0.0),
        "the nearer edge is behind the body, so the distance to it is negative — \
         and `None` here is what made L1 answer 'not cornered' one step from a \
         self-KO"
    );

    // Genuinely off the end: no part of the body is over the platform any more,
    // and `None` is then correct — that is an AIRBORNE question, not a ledge one.
    assert_eq!(view_at(560.0).floor_ahead(1.0), None);
}

/// ⛔⛔ TWO FLOORS AT ONE HEIGHT, AND THE BODY — NOT THE LIST — DECIDES.
///
/// `supporting_floor` keeps every standable solid under the body's FOOTPRINT
/// (deliberately the footprint, so the test above still passes) and then takes
/// the nearest by height. Two platforms at the same height are exactly tied,
/// and `min_by` returns the FIRST minimum — so the answer was whatever order
/// the terrain list happened to be in, which is not a fact about the body and
/// is the same for every body in the room.
///
/// ⚠ THE POPULATION IS THE SMASH STAGE'S RESPAWN PLATFORMS: one per seat, one
/// height, 96px wide, 64px apart, so a body between them overlaps both. And it
/// was MEASURED, in the one configuration where every symmetry is exact by
/// construction — a zero-noise mirror bout of `smash_george_booul` against
/// itself. Seat 0 at `x=302` and seat 1 at `x=338`, mirror images about the 320
/// centre, **both reported `support_x=[240..336]`**: seat 1 was standing on its
/// opponent's floor. It then read `floor_edge=-3` (past the lip) against its
/// twin's `+35`, classified `Disadvantage` where its twin said `Neutral`, and
/// lost `Approach` from its offered verbs.
///
/// ⇒ The fixture below is those measured numbers.
#[test]
fn two_floors_at_one_height_are_told_apart_by_the_body_and_not_by_the_list() {
    // The two respawn platforms, as the smash stage places them: centres at
    // 320±32, 96 wide, top at y=300.
    let left = wall(ae::Vec2::new(288.0, 316.0), ae::Vec2::new(48.0, 16.0));
    let right = wall(ae::Vec2::new(352.0, 316.0), ae::Vec2::new(48.0, 16.0));
    // Feet on the top face, as the lip test derives it.
    let view_at = |x: f32, terrain: Vec<PerceivedSolid>| WorldView {
        self_view: self_view_at(ae::Vec2::new(x, 284.0), ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::new(x, 284.0), ae::Vec2::splat(500.0)),
        terrain,
        ..Default::default()
    };
    let span = |view: &WorldView| {
        let floor = view.supporting_floor().expect("a body over two platforms             is over at least one");
        (floor.min.x, floor.max.x)
    };

    // The premise: at 302 and 338 the footprint really does reach both, so the
    // tie is live. Without this the test passes on there being nothing to break.
    let both = vec![left, right];
    let reversed = vec![right, left];
    assert!(
        302.0 + 10.0 > 304.0 && 338.0 - 10.0 < 336.0,
        "the measured positions no longer straddle both platforms, so this          fixture has stopped reproducing the tie"
    );

    // Each body stands on the platform its own CENTRE is over.
    assert_eq!(span(&view_at(302.0, both.clone())), (240.0, 336.0));
    assert_eq!(span(&view_at(338.0, both.clone())), (304.0, 400.0));

    // And the answer does not depend on the order the terrain arrived in —
    // which is the whole defect, and the only thing that changed.
    assert_eq!(span(&view_at(302.0, reversed.clone())), (240.0, 336.0));
    assert_eq!(span(&view_at(338.0, reversed)), (304.0, 400.0));

    // ⇒ The consequence the brain actually reads: two mirror-image bodies now
    // report mirror-image distances to their floor's edge, where before they
    // reported +35 and -3.
    let (seat0, seat1) = (view_at(302.0, both.clone()), view_at(338.0, both));
    assert_eq!(
        seat0.floor_edge_distance(),
        seat1.floor_edge_distance(),
        "two bodies in mirror-image positions over mirror-image platforms          disagree about how much floor they have"
    );
    assert!(
        seat0.floor_edge_distance().is_some_and(|d| d > 0.0),
        "both should be ON their platform, not past its lip"
    );

    // ⭐ AND THE SIGN MATTERS: two floors the body is over BOTH are still a
    // tie under a zero-clamped gap, and would go back to the list. A body at
    // 320 is over both platforms; the answer must be the one it is furthest
    // from falling off, and there is exactly one of those.
    let wide = wall(ae::Vec2::new(320.0, 316.0), ae::Vec2::new(120.0, 16.0));
    let over_both = vec![left, wide];
    assert_eq!(
        span(&view_at(320.0, over_both.clone())),
        (200.0, 440.0),
        "standing over two floors, a body takes the one whose edge is furthest"
    );
    assert_eq!(
        span(&view_at(320.0, vec![wide, left])),
        (200.0, 440.0),
        "and not the one the terrain list happened to hold first"
    );

    // ⛔ `floor_below` HAS THE SAME TIE AND SHARES THE FIX, so it is asserted
    // here rather than left to the reader to assume. It answers a different
    // question — *what is under me, at any distance* — but it picks its answer
    // the same way, and a tie-break that only reached one of the two would be
    // the "three floor questions each spelled `Solid | OneWay` inline" defect
    // recorded on `is_standable`, one layer along.
    let below = |view: &WorldView| {
        let floor = view.floor_below().expect("a body over a platform has one below it");
        (floor.min.x, floor.max.x)
    };
    assert_eq!(below(&view_at(302.0, vec![left, right])), (240.0, 336.0));
    assert_eq!(below(&view_at(338.0, vec![left, right])), (304.0, 400.0));
    assert_eq!(below(&view_at(338.0, vec![right, left])), (304.0, 400.0));
}

/// ⭐ `PerceivedActor` IS BUILT ~1,900 TIMES PER TICK and its width is the
/// multiplier on that. Measured 2026-09-01 in `hall_of_characters` at 130
/// bodies: every actor builds one per perceived peer, ~14.4 of them, every tick.
/// At 88 bytes that is ~165 KB written and discarded per tick; a field added
/// carelessly is paid 1,900 times before anything reads it.
///
/// ⛔ A RATCHET, NOT A TARGET. Growing it is a decision, not an accident, and
/// this is where that decision gets made rather than in a `#[derive]` nobody
/// re-reads. Lowering the number is the improvement.
///
/// 88 since 2026-10-08 (REACH-VIEW): `attack_reach`, the reach of the move a
/// perceived foe plays, read from its hitbox. Without it the brain assumed
/// one reach for every swing (`assumed_foe_reach`).
///
/// 104 since 2026-10-13: `gravity_down`, the DOWN of the perceived body's own
/// frame. A swing's facing and reach are along that frame's side axis, and
/// without it a counter read a foe in other gravity on the defender's axes
/// (review 2026-10-12). 12 bytes, 16 with the struct's alignment; a bare
/// `Vec2` with zero for "none" would save 8 and be a sentinel. At 14.4 peers
/// a view is ~1.5 KB, which still fits L1.
///
/// 112 since 2026-10-30 (66537d545): `threat_reach`, how far the perceived
/// body's reach extends past its front, which the tactical intent's spacing
/// band is measured from. 8 bytes; it is `None` for a body with no attack, so
/// a zero would be a sentinel. At 14.4 peers a view is ~1.6 KB.
///
/// The optional hurt bounds add 24 bytes with alignment. At 14.4 peers
/// the view uses about 2 KB. Keep the bounds with the sighting so a
/// delayed fighter cannot read a new pose. A grab still needs the body box.
///
/// `RememberedActor` is 40 since OBS2 (2026-11-23): `alive`, the evidence
/// source and its `SimTick` cut (8 bytes, aligned). Without them a seen death
/// refreshed a living belief and a frozen sight was reported as fresh.
///
/// ⚠ It is also the number the "per-build cost rises with population" open
/// question is argued over — see the measurements journal. 88 bytes × 14.4 peers
/// was ~1.27 KB per actor's view (104 bytes: ~1.5 KB), which FITS L1, and that
/// is why crude "cache pressure" is not an accepted explanation there.
#[test]
fn the_perception_structs_do_not_silently_widen() {
    assert_eq!(
        std::mem::size_of::<PerceivedActor>(),
        136,
        "PerceivedActor changed width; it is constructed ~1,900 times per tick"
    );
    assert_eq!(std::mem::size_of::<PerceivedProjectile>(), 24);
    assert_eq!(std::mem::size_of::<PerceivedSolid>(), 20);
    assert_eq!(
        std::mem::size_of::<RememberedActor>(),
        40,
        "RememberedActor is stored per remembered peer per actor"
    );
}

/// ⛔⛔ THE PEER-FED FOLD AND THE VIEW-FED FOLD MUST PRODUCE IDENTICAL MEMORY.
///
/// `WorldMemory::update` is what makes a `TargetBelief` brain need a
/// `WorldView` at all: it collects every seen id to decay what is ABSENT, so a
/// cheap belief road that skipped it would let every remembered foe fade as
/// though it had left the viewport. Pursuit (invariant I6) would stop, a body
/// that can SEE its foe would still look correct, and only the one CHASING
/// would break — a defect shaped to survive the obvious test.
///
/// So the dependency is narrowed rather than the behaviour: `update_from_seen`
/// takes borrowed `SeenActor`s and `update` is a wrapper over it. This asserts
/// the two are the same fold, across the decay path as well as the refresh —
/// a memory that agreed only on the FIRST tick would still lose pursuit.
#[test]
fn folding_memory_from_peers_matches_folding_it_from_a_view() {
    let view = WorldView {
        self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(500.0)),
        actors: vec![
            perceived(
                "foe_far",
                ae::Vec2::new(300.0, 0.0),
                ActorFaction::Boss,
                true,
            ),
            perceived(
                "foe_near",
                ae::Vec2::new(80.0, 0.0),
                ActorFaction::Boss,
                true,
            ),
            perceived("ally", ae::Vec2::new(20.0, 0.0), ActorFaction::Enemy, false),
        ],
        sim_time: 1.0,
        ..Default::default()
    };
    let seen = || {
        view.actors.iter().map(|a| SeenActor {
            id: a.id.as_str(),
            pos: a.pos,
            vel: a.vel,
            faction: a.faction,
            hostile_to_self: a.hostile_to_self,
            alive: a.alive,
        })
    };

    let mut from_view = WorldMemory::default();
    let mut from_peers = WorldMemory::default();
    from_view.update(&view, 0, 0.016);
    from_peers.update_from_seen(view.sim_time, 0, 0.016, seen());
    assert_memories_agree(&from_view, &from_peers, "the first fold");

    // ⭐ NOW LOSE SIGHT OF EVERYTHING AND DECAY. This is the arm that matters:
    // the refresh path is easy to get right and the DECAY path is what a
    // skipped fold destroys.
    let empty = WorldView {
        sim_time: 4.0,
        ..WorldView::default()
    };
    for _ in 0..40 {
        from_view.update(&empty, 0, 0.05);
        from_peers.update_from_seen(empty.sim_time, 0, 0.05, std::iter::empty());
    }
    assert_memories_agree(&from_view, &from_peers, "after 40 ticks of not seeing");

    // ⛔ AND THE DECAY MUST HAVE ACTUALLY BITTEN, or the arm above compares two
    // memories that never changed and passes for the wrong reason.
    let confidence = from_view
        .get("foe_near")
        .map(|r| r.confidence)
        .expect("a remembered foe survives 2s of decay at a 3s half-life");
    assert!(
        confidence < 0.9,
        "premise: 2s of not-seeing must visibly decay confidence, got {confidence}"
    );
    assert_eq!(
        from_view.last_known_hostile().map(|r| r.pos),
        Some(ae::Vec2::new(80.0, 0.0)),
        "premise: pursuit still names the nearer foe's last known position"
    );
}

fn assert_memories_agree(a: &WorldMemory, b: &WorldMemory, when: &str) {
    // ⭐ THE WHOLE MAP, not a hand-listed set of ids: a divergence in a row this
    // test did not think to name is exactly the one worth catching. Reading the
    // private field is what a child module is for — no public accessor is added
    // to serve a test.
    let key = |m: &WorldMemory| {
        m.actors
            .iter()
            .map(|(id, r)| {
                (
                    id.clone(),
                    [r.pos.x, r.pos.y, r.confidence, r.last_seen],
                    r.hostile_to_self,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(key(a), key(b), "{when}: the two folds disagree");
}

/// Word of a foe fills a gap in what a body knows, never overrules what it
/// sees, and is not told on.
#[test]
fn a_heard_sighting_fills_a_gap_and_never_overrules_sight() {
    let seen = RememberedActor {
        pos: ae::Vec2::new(10.0, 20.0),
        vel: ae::Vec2::ZERO,
        faction: ActorFaction::Player,
        hostile_to_self: true,
        alive: true,
        last_seen: 1.0,
        confidence: 1.0,
        source: EvidenceSource::Sight,
        cut: 7,
    };
    let heard = RememberedActor {
        pos: ae::Vec2::new(99.0, 99.0),
        confidence: WorldMemory::HEARSAY_CONFIDENCE,
        source: EvidenceSource::Report,
        ..seen
    };

    let mut deaf = WorldMemory::default();
    deaf.hear("player", heard);
    assert_eq!(deaf.last_known_hostile().map(|m| m.pos), Some(heard.pos), "word of a foe is a belief");
    assert_eq!(deaf.direct_reports(7).count(), 0, "hearsay is not re-told");

    let mut sighted = WorldMemory::default();
    sighted.update_from_seen(
        1.0,
        7,
        1.0 / 60.0,
        [SeenActor { id: "player", pos: seen.pos, vel: seen.vel, faction: seen.faction, hostile_to_self: true, alive: true }]
            .into_iter(),
    );
    sighted.hear("player", heard);
    assert_eq!(sighted.last_known_hostile().map(|m| m.pos), Some(seen.pos), "what it sees wins");
    assert_eq!(sighted.direct_reports(7).count(), 1, "and what it sees it can call out");
    assert_eq!(sighted.direct_reports(8).count(), 0, "but only at the cut it saw it");
}

/// OBS2: an attributed hit keeps its hostile act even when the body holds a
/// better position estimate of the striker.
///
/// The body saw a non-hostile actor recently, then that actor struck it from
/// outside view. The hit's hostility survives; the more confident sighting
/// keeps its position. The control is a striker the body never saw: it is
/// remembered where the blow came from.
#[test]
fn an_attributed_hit_keeps_its_hostility_beside_a_better_sighting() {
    let dt = 1.0 / 60.0;
    let seen_at = ae::Vec2::new(40.0, 0.0);
    let struck_from = ae::Vec2::new(900.0, 0.0);
    let mut memory = WorldMemory::default();
    memory.update_from_seen(
        0.0,
        1,
        dt,
        [SeenActor {
            id: "neighbour",
            pos: seen_at,
            vel: ae::Vec2::ZERO,
            faction: ActorFaction::Npc,
            hostile_to_self: false,
            alive: true,
        }]
        .into_iter(),
    );
    memory.update_from_seen(dt, 2, dt, std::iter::empty());
    assert!(memory.last_known_hostile().is_none(), "premise: a neighbour is not a foe");
    let striker = RememberedActor {
        pos: struck_from,
        vel: ae::Vec2::ZERO,
        faction: ActorFaction::Npc,
        hostile_to_self: true,
        alive: true,
        last_seen: 2.0 * dt,
        confidence: 1.0,
        source: EvidenceSource::Hit,
        cut: 2,
    };
    memory.struck_by("neighbour", striker);
    let row = memory.get("neighbour").expect("the striker is remembered");
    assert!(row.hostile_to_self, "a position comparison discarded the hit's hostility");
    assert_eq!(row.pos, seen_at, "the hit replaced a better position estimate");
    assert_eq!(row.source, EvidenceSource::Sight);
    assert_eq!(memory.last_known_hostile().map(|m| m.pos), Some(seen_at));

    let mut unseen = WorldMemory::default();
    unseen.struck_by("neighbour", striker);
    let row = unseen.get("neighbour").expect("control: an unseen striker is remembered");
    assert_eq!((row.pos, row.confidence), (struck_from, WorldMemory::STRUCK_CONFIDENCE));
    assert!(row.hostile_to_self);
}

/// OBS2: an observed death is not undone by an older report of a living
/// target, and is no pursuit target. A newer report is admitted once the
/// death has faded below word of mouth.
#[test]
fn an_observed_death_rejects_an_older_living_report() {
    let dt = 1.0 / 60.0;
    let at = ae::Vec2::new(60.0, 0.0);
    let sight = |alive| SeenActor {
        id: "foe",
        pos: at,
        vel: ae::Vec2::ZERO,
        faction: ActorFaction::Player,
        hostile_to_self: true,
        alive,
    };
    let report = |cut| RememberedActor {
        pos: ae::Vec2::new(300.0, 0.0),
        vel: ae::Vec2::ZERO,
        faction: ActorFaction::Player,
        hostile_to_self: true,
        alive: true,
        last_seen: 0.0,
        confidence: WorldMemory::HEARSAY_CONFIDENCE,
        source: EvidenceSource::Report,
        cut,
    };
    let mut memory = WorldMemory::default();
    memory.update_from_seen(0.0, 9, dt, [sight(true)].into_iter());
    memory.update_from_seen(dt, 10, dt, [sight(false)].into_iter());
    assert!(memory.last_known_hostile().is_none(), "a seen corpse is still pursued");

    // Decay the death below hearsay so confidence alone would admit word.
    for step in 11..=20 {
        memory.update_from_seen(step as f32, step, 1.0, std::iter::empty());
    }
    assert!(memory.get("foe").expect("premise: still remembered").confidence < WorldMemory::HEARSAY_CONFIDENCE);
    memory.hear("foe", report(9));
    memory.hear("foe", report(10));
    assert!(
        memory.last_known_hostile().is_none(),
        "an older or simultaneous report of a living foe undid an observed death"
    );
    memory.hear("foe", report(21));
    assert_eq!(
        memory.last_known_hostile().map(|m| m.pos),
        Some(ae::Vec2::new(300.0, 0.0)),
        "control: a newer living report is admitted"
    );
}

/// A GATE OPEN FOR THIS BODY IS NOT GROUND AND STILL STOPS ITS SHOTS (Q54).
///
/// GATE-PER-ACTOR: a gate solid open for the body is passable for it, so its
/// floor queries do not stand on it, as its integration does not. Its
/// projectile meets the gate as solid, so its line of fire is still blocked.
/// The control is the same solid, not open for the body.
#[test]
fn a_gate_open_for_self_is_no_floor_and_still_blocks_the_line_of_fire() {
    let view_with = |open_for_self: bool| {
        let mut gate = wall(ae::Vec2::new(0.0, 40.0), ae::Vec2::new(60.0, 8.0));
        gate.open_for_self = open_for_self;
        let mut post = wall(ae::Vec2::new(100.0, 0.0), ae::Vec2::new(8.0, 60.0));
        post.open_for_self = open_for_self;
        WorldView {
            self_view: self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy),
            viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(500.0)),
            terrain: vec![gate, post],
            ..Default::default()
        }
    };
    // Movement: the gate under the feet is the only floor.
    let closed = view_with(false);
    assert!(
        closed.floor_below().is_some()
            && closed.supporting_floor().is_some()
            && closed.ground_below().is_some(),
        "control: a closed gate under the body is its floor"
    );
    let open = view_with(true);
    assert_eq!(
        (open.floor_below(), open.supporting_floor(), open.ground_below()),
        (None, None, None),
        "the body stands on a gate that is open for it"
    );
    // Sight: the post stands between the body and the target in both views.
    assert!(!closed.line_of_fire(ae::Vec2::new(200.0, 0.0)), "control: a closed post blocks");
    assert!(
        !open.line_of_fire(ae::Vec2::new(200.0, 0.0)),
        "the body fires through a gate its projectile meets as solid"
    );
}

/// The solids of the turned-room arms. The body is at the origin and its own
/// half is 10 on its side axis and 16 toward its DOWN.
///
/// `ahead_on_x` is 8 past the feet of a body whose DOWN is +x. `under_y` is
/// at the feet of a body whose DOWN is +y.
fn ahead_on_x() -> PerceivedSolid {
    wall(ae::Vec2::new(40.0, 0.0), ae::Vec2::new(16.0, 60.0))
}

fn under_y() -> PerceivedSolid {
    wall(ae::Vec2::new(0.0, 32.0), ae::Vec2::new(60.0, 16.0))
}

/// A brain at the origin whose DOWN is `down`, that perceives `terrain`.
///
/// No shipped room puts a brain that asks these questions under turned
/// gravity (the fighter brain is on Smash seats, and no Smash stage turns
/// gravity), so the view is built by hand.
fn brain_with_down(down: ae::Vec2, terrain: Vec<PerceivedSolid>) -> WorldView {
    let mut self_view = self_view_at(ae::Vec2::ZERO, ActorFaction::Enemy);
    self_view.gravity_down = down;
    WorldView {
        self_view,
        viewport: Viewport::around(ae::Vec2::ZERO, ae::Vec2::splat(500.0)),
        terrain,
        ..Default::default()
    }
}

const DOWN_X: ae::Vec2 = ae::Vec2::new(1.0, 0.0);
const DOWN_Y: ae::Vec2 = ae::Vec2::new(0.0, 1.0);

/// The control of the three arms below: in normal gravity the floor is the
/// solid under world +y, and the solid on +x is a wall beside the body.
#[test]
fn in_normal_gravity_the_floor_of_a_brain_is_under_world_y() {
    let view = brain_with_down(DOWN_Y, vec![ahead_on_x(), under_y()]);
    assert_eq!(view.floor_below(), Some(under_y().aabb));
    assert_eq!(view.supporting_floor(), Some(under_y().aabb));
    assert_eq!(view.ground_below(), Some(16.0));
    let wall_only = brain_with_down(DOWN_Y, vec![ahead_on_x()]);
    assert_eq!(
        (wall_only.floor_below(), wall_only.supporting_floor(), wall_only.ground_below()),
        (None, None, None),
        "a wall beside the body is not its floor"
    );
}

#[test]
fn in_turned_gravity_the_floor_below_a_brain_is_toward_its_own_down() {
    let view = brain_with_down(DOWN_X, vec![ahead_on_x(), under_y()]);
    assert_eq!(
        view.floor_below(),
        Some(ahead_on_x().aabb),
        "the solid toward the DOWN of the body is under it; the solid on world +y is a wall beside it"
    );
    assert!(brain_with_down(DOWN_X, vec![ahead_on_x()]).floor_below().is_some(), "with no other solid");
    assert_eq!(brain_with_down(DOWN_X, vec![under_y()]).floor_below(), None, "a wall beside the body is not its floor");
}

#[test]
fn in_turned_gravity_the_supporting_floor_of_a_brain_is_toward_its_own_down() {
    let view = brain_with_down(DOWN_X, vec![ahead_on_x(), under_y()]);
    assert_eq!(view.supporting_floor(), Some(ahead_on_x().aabb));
    assert!(brain_with_down(DOWN_X, vec![ahead_on_x()]).supporting_floor().is_some(), "with no other solid");
    assert_eq!(brain_with_down(DOWN_X, vec![under_y()]).supporting_floor(), None);
}

/// The answer is a coordinate on the DOWN axis of the body: the face of the
/// solid that a body falling toward its DOWN meets.
#[test]
fn in_turned_gravity_the_ground_below_a_brain_is_toward_its_own_down() {
    let view = brain_with_down(DOWN_X, vec![ahead_on_x(), under_y()]);
    assert_eq!(view.ground_below(), Some(24.0), "the face of the solid on +x is at x = 24");
    assert_eq!(brain_with_down(DOWN_X, vec![ahead_on_x()]).ground_below(), Some(24.0), "with no other solid");
    assert_eq!(brain_with_down(DOWN_X, vec![under_y()]).ground_below(), None);
}

/// The footprint of the body is on its side axis: 10 each way on world y
/// when its DOWN is +x.
#[test]
fn in_turned_gravity_the_footprint_of_a_brain_is_on_its_side_axis() {
    let beside = wall(ae::Vec2::new(40.0, 50.0), ae::Vec2::new(16.0, 30.0));
    let under = wall(ae::Vec2::new(40.0, 35.0), ae::Vec2::new(16.0, 30.0));
    assert!(beside.aabb.min.y > 10.0 && under.aabb.min.y < 10.0, "premise: 20 and 5 from the centre on y");
    let past = brain_with_down(DOWN_X, vec![beside]);
    assert_eq!((past.floor_below(), past.supporting_floor(), past.ground_below()), (None, None, None));
    let over = brain_with_down(DOWN_X, vec![under]);
    assert_eq!(
        (over.floor_below(), over.supporting_floor(), over.ground_below()),
        (Some(under.aabb), Some(under.aabb), Some(24.0))
    );
}
