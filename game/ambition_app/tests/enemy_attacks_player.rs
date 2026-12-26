//! Regression: a normal hostile enemy spawned next to the player must ATTACK it.
//!
//! that turn hostile — stopped attacking after a series of unifications: they just
//! stand there. Bosses are fine. This pins the melee chain for a plain
//! `ActorFaction::Enemy`, `hostile_to_player` actor: brain commits melee →
//! `emit_brain_action_messages` resolves the ActionSet → `ActorActionMessage::Melee`
//! → the body's `"attack"` moveset move (`trigger_moveset_moves` →
//! `advance_move_playback`) → the active window spawns a strike. We observe every
//! link so a failure says WHICH one is broken, not just "no attack".

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::characters::brain::ActionSet;
use ambition_platformer2d::characters::control::ActorControl;
use ambition_platformer2d::combat::components::FeatureId;
use ambition_platformer2d::combat::components::{ActorDisposition, ActorTarget};
use ambition_platformer2d::combat::moveset::MeleeSwingQuery;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::World;

const ENEMY_ID: &str = "test_aggressor";

fn player_pos(world: &mut World) -> ae::Vec2 {
    let mut q = world.query_filtered::<&BodyKinematics, PrimaryPlayerOnly>();
    q.single(world).expect("primary player").pos
}

#[test]
fn a_lethal_tether_pummel_releases_scout_and_credits_the_captor() {
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::combat::capture::CapturedBy;
    use ambition_platformer2d::combat::death_rules::ActorDiedMessage;
    use bevy::ecs::message::Messages;
    use bevy::prelude::Entity;

    let mut sim = crate::common::fixed_60hz_room_sim("magical_void_ledges");
    sim.step(AgentAction::default());
    sim.teleport_player((4200.0, 550.0));
    let world = sim.world_mut();
    let scout = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    // It opens with its shots, and closes to grab after them.
    let captor = (0..480).find_map(|_| {
        sim.step(AgentAction::default());
        sim.world().get::<CapturedBy>(scout).map(|hold| hold.captor)
    }).expect("the tether must catch Scout");

    let mut health = sim.world_mut().get_mut::<BodyHealth>(scout).unwrap();
    let cost = health.current() - 1;
    health.damage(cost);
    let mut deaths = sim.world().resource::<Messages<ActorDiedMessage>>().get_cursor_current();
    let mut killers = Vec::new();
    for _ in 0..120 {
        sim.step(AgentAction::default());
        let world = sim.world();
        for death in deaths.read(world.resource::<Messages<ActorDiedMessage>>()) {
            if death.victim == scout {
                killers.push(death.cause.attacker);
            }
        }
        let held = world.get::<CapturedBy>(scout).is_some();
        if killers.is_empty() {
            assert!(held, "the pummel must finish Scout before the throw");
            continue;
        }
        assert!(!held, "death must end the hold");
        if world.get::<BodyHealth>(scout).is_some_and(|h| h.alive()) {
            assert_eq!(killers, [Some(captor)]);
            return;
        }
    }
    panic!("Scout did not die and return after the pummel. Killers {killers:?}");
}

#[test]
fn a_void_brawler_can_catch_scout() {
    use ambition_platformer2d::characters::actor::CharacterForm;
    use ambition_platformer2d::combat::capture::CapturedBy;
    use ambition_platformer2d::combat::moveset::MovePlayback;
    use ambition_platformer2d::engine_core::{PoseHold, PoseOwnedExternally};
    use ambition_platformer2d::persistence::settings::{UserSettings, gameplay::Difficulty};
    use bevy::prelude::Entity;

    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("magical_void_coliseum"),
    )
    .expect("the Coliseum boots");
    sim.world_mut().resource_mut::<UserSettings>().gameplay.difficulty = Difficulty::Hard;
    sim.step(AgentAction::default());
    sim.teleport_player((1314.0, 1192.0));
    let world = sim.world_mut();
    let scout = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();

    let captor = (0..160)
        .find_map(|_| {
            sim.step(AgentAction::default());
            sim.world().get::<CapturedBy>(scout).map(|hold| hold.captor)
        })
        .expect("the brawler must catch standing Scout");
    let world = sim.world();
    assert_eq!(world.get::<CharacterForm>(captor).unwrap().id(), "void_pugnacious_polygon");
    assert_eq!(world.get::<MovePlayback>(captor).unwrap().spec.id, "void_pugnacious_polygon_collar");
    assert!(world.get::<PoseOwnedExternally>(scout).unwrap().holds(PoseHold::Capture));

    let released = (0..120).any(|_| {
        sim.step(AgentAction::default());
        sim.world().get::<CapturedBy>(scout).is_none()
    });
    assert!(released, "the brawler must release Scout after its throw");
    assert!(sim.world().get::<PoseOwnedExternally>(scout).is_none_or(|pose| !pose.holds(PoseHold::Capture)));
}

#[derive(Default, Debug)]
struct EnemyTally {
    present_frames: usize,
    hostile_frames: usize,
    target_some_frames: usize,
    action_set_has_melee: bool,
    melee_pressed_frames: usize,
    swinging_frames: usize,
    min_dist: f32,
}

fn observe(world: &mut World, player: ae::Vec2, t: &mut EnemyTally) {
    let mut q = world.query::<(
        &FeatureId,
        &BodyKinematics,
        &ActorControl,
        &ActorDisposition,
        &ActorTarget,
        &ActionSet,
        MeleeSwingQuery,
    )>();
    let Some((_, kin, control, disp, target, actions, melee)) =
        q.iter(world).find(|(f, ..)| f.as_str() == ENEMY_ID)
    else {
        return;
    };
    t.present_frames += 1;
    if disp.is_hostile() {
        t.hostile_frames += 1;
    }
    if target.entity.is_some() {
        t.target_some_frames += 1;
    }
    t.action_set_has_melee = actions.melee.is_some();
    if control.0.melee_pressed() {
        t.melee_pressed_frames += 1;
    }
    if melee.swing().is_some() {
        t.swinging_frames += 1;
    }
    let d = (kin.pos - player).length();
    if t.present_frames == 1 || d < t.min_dist {
        t.min_dist = d;
    }
}

#[test]
fn a_hostile_enemy_next_to_the_player_attacks_it() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");

    let p = player_pos(sim.world_mut());
    // ⛔ SPAWN BY CHARACTER, NOT BY ARCHETYPE. A `Custom(..)` row that no longer
    // exists falls back to a generic `combatant`, so the fixture keeps passing
    // while asserting on a body that is not the one it names.

    sim.spawn_enemy_character_at(
        ENEMY_ID,
        "Perfect Cellular Automaton",
        (p.x + 60.0, p.y),
        (14.0, 23.0),
        CharacterBrain::Custom("cellular_automaton_fighter".to_string()),
        "perfect_cellular_automaton",
    );

    let mut t = EnemyTally::default();
    // Stand still and let the enemy come to us; ~4s is plenty for an in-range
    // fighter to commit several swings.
    for _ in 0..240 {
        sim.step(AgentAction::default());
        let p = player_pos(sim.world_mut());
        observe(sim.world_mut(), p, &mut t);
    }

    println!("enemy attack tally: {t:#?}");
    assert!(t.present_frames > 100, "enemy should persist: {t:#?}");
    assert!(
        t.hostile_frames == t.present_frames,
        "a hostile_to_player enemy must STAY hostile (not stand down): {t:#?}"
    );
    assert!(
        t.target_some_frames > 0,
        "the enemy must acquire the player as a target: {t:#?}"
    );
    assert!(
        t.action_set_has_melee,
        "the enemy's ActionSet must carry a melee slot: {t:#?}"
    );
    assert!(
        t.melee_pressed_frames > 0,
        "the enemy brain must commit a melee press at least once: {t:#?}"
    );
    assert!(
        t.swinging_frames > 0,
        "the enemy must actually START a melee swing (the reported bug: it never does): {t:#?}"
    );
}

/// A brute presses its attack from the reach of its own move (Q35).
///
/// The brute chases at a run, so the move its press starts is its running
/// attack, and the brain reads that move's reach
/// (`ActorMoveset::forward_strike_reach` for a body running toward its foe).
/// A body with no attack move reads its profile's `attack_range` instead: a
/// brute that swings from there reads no move geometry.
///
/// This is the composed witness of `BrainSnapshot::melee_reach`. The real
/// brain tick builds the snapshot from the live `ActorMoveset` of the body.
#[test]
fn a_smash_enemy_swings_from_the_reach_of_its_own_move() {
    use ambition_platformer2d::characters::brain::{Brain, StateMachineCfg};
    use ambition_platformer2d::combat::moveset::{ActorMoveset, HeldMelee};

    const BRUTE: &str = "reach_view_brute";
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    let p = player_pos(sim.world_mut());
    sim.spawn_enemy_character_at(
        BRUTE,
        "Goblin Brute",
        (p.x + 140.0, p.y),
        (14.0, 23.0),
        CharacterBrain::Custom("goblin_brute".to_string()),
        "npc_goblin_brute",
    );

    // The brain decides on the positions at the start of a tick, which are
    // those seen after the step before. The press tick also moves the body, so
    // the distance after that step is not the distance the brain decided on.
    let mut decided_at: Option<f32> = None;
    let mut seen_before: Option<f32> = None;
    let mut reach = None;
    let mut fallback = None;
    for _ in 0..480 {
        sim.step(AgentAction::default());
        let world = sim.world_mut();
        let player = player_pos(world);
        let mut q = world.query::<(&FeatureId, &BodyKinematics, &ActorControl, &ActorMoveset, &Brain)>();
        let Some((_, kin, control, moveset, brain)) = q.iter(world).find(|(f, ..)| f.as_str() == BRUTE)
        else {
            continue;
        };
        // The reach the brain reads while it runs at its foe: the moveset's
        // own answer for that press, not the move's `frame_data().reach`.
        reach = moveset.forward_strike_reach(true, true, false, HeldMelee::Unarmed).map(|reach| reach.far_side);
        let Brain::StateMachine(StateMachineCfg::MeleeBrute { cfg, .. }) = brain else {
            panic!("the brute runs the melee brute policy");
        };
        fallback = Some(cfg.attack_range);
        if control.0.melee_pressed() {
            decided_at = seen_before;
            break;
        }
        seen_before = Some((kin.pos - player).length());
    }

    let reach = reach.expect("the brute carries a running attack move");
    let fallback = fallback.expect("the brute has a profile");
    let first_press = decided_at.expect("the brute runs, then presses its attack in 8 s");
    println!("brute running reach {reach}, profile range {fallback}, first press decided at {first_press}");
    assert!(
        fallback > reach + 0.5 || fallback < reach - 4.0,
        "the fixture needs a move whose reach is not the profile range of a body \
         with no attack move, or the two readings agree: reach {reach}, profile {fallback}"
    );
    assert!(
        first_press <= reach + 0.5,
        "the brute pressed at {first_press} px, outside the {reach} px reach of its move"
    );
    assert!(
        first_press > reach - 4.0,
        "the brute closed to {first_press} px before it pressed, and its move \
         reaches {reach} px: it read a range that is not the move geometry"
    );
}
