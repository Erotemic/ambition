//! AC3's native case: one hit-grab use that strikes two standing bodies.
//!
//! The goblin's `headlong_charge` authors `smash.hit_grab` on its active box
//! and has no one-victim limit, so both bodies standing in the box are struck
//! on one tick and both are proposed for the hold. Acquisition holds one, by
//! the deterministic capture priority, and replaces only that body's reaction.
//! The other keeps the launch, hitstun and recoil its hit earned. It runs
//! under the sync test, so every tick, the strike and the grant included, is
//! also rewound and resimulated, and must replay to the same world.

use ambition_app::AmbitionSim as _;
use ambition_platformer2d::characters::actor::{ActorFaction, BodyCombat, BodyHealth, Health};
use ambition_platformer2d::characters::brain::Brain;
use ambition_platformer2d::combat::capture::{CaptureAttemptRequested, CapturedBy};
use ambition_platformer2d::combat::components::{ActiveCombatant, FeatureId};
use ambition_platformer2d::combat::hitbox::ResolvedBodyHit;
use ambition_platformer2d::combat::moveset::{ActorMoveset, MovePlayback};
use ambition_platformer2d::engine_core::{BodyFlightState, BodyKinematics};
use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
use bevy::ecs::message::{MessageCursor, Messages};
use bevy::prelude::Entity;

use crate::common::{base, fixed_60hz_room_options};

/// The tackle's tick: the captor's charge strikes both bodies on one tick.
/// `captor_hitstun` is the captor's own hitstun when the charge starts;
/// `captor_holds` first has the captor hold a third body behind it.
struct Tackle {
    sim: ambition_app::Platformer2dSimHarness,
    captor: Entity,
    victims: [Entity; 2],
}

fn tackle(captor_hitstun: f32, captor_holds: bool) -> Tackle {
    let Tackle { mut sim, captor, victims } = charging(captor_hitstun, captor_holds);
    strike_both(&mut sim, captor, victims);
    Tackle { sim, captor, victims }
}

/// The setup up to the charge's first tick: the captor plays `headlong_charge`
/// at the two standing victims.
fn charging(captor_hitstun: f32, captor_holds: bool) -> Tackle {
    let mut sim = ambition_app::Platformer2dSimHarness::new_with_options(
        fixed_60hz_room_options("switch_lab").with_sync_test_rollback(),
    )
    .expect("the room boots");
    for _ in 0..10 {
        sim.step(base());
    }
    // Three goblins: the captor, and two bodies set on the other side so the
    // tackle may take them. The player stands well away.
    for (id, x) in [("ac3_captor", 560.0), ("ac3_first", 588.0), ("ac3_second", 600.0), ("ac3_held", 530.0)] {
        sim.spawn_enemy_character_at(id, id, (x, 300.0), (12.0, 16.0), CharacterBrain::Passive, "goblin");
    }
    sim.teleport_player((200.0, 300.0));
    for _ in 0..30 {
        sim.step(base());
    }
    let find = |sim: &mut ambition_app::Platformer2dSimHarness, id: &str| {
        let world = sim.world_mut();
        world.query::<(Entity, &FeatureId)>().iter(world).find(|(_, feature)| feature.0 == id).map(|(entity, _)| entity).expect(id)
    };
    let captor = find(&mut sim, "ac3_captor");
    let victims = [find(&mut sim, "ac3_first"), find(&mut sim, "ac3_second")];
    let held_first = find(&mut sim, "ac3_held");
    {
        // Both stand still inside the charge's active box (24 ahead, 22 wide
        // each way), and can take the hit without dying of it.
        let world = sim.world_mut();
        let x = world.get::<BodyKinematics>(captor).unwrap().pos.x;
        world.entity_mut(captor).insert((Brain::stand_still(), ActiveCombatant));
        for (body, dx) in victims.into_iter().zip([22.0, 34.0]) {
            world.entity_mut(body).insert((Brain::stand_still(), ActorFaction::Player, BodyHealth::new(Health::new(200))));
            let mut kin = world.get_mut::<BodyKinematics>(body).unwrap();
            kin.pos.x = x + dx;
            kin.vel = bevy::math::Vec2::ZERO;
        }
        world.entity_mut(held_first).insert((Brain::stand_still(), ActorFaction::Player, BodyHealth::new(Health::new(200))));
        if captor_holds {
            // A plain grab of the third body, held behind the captor so it
            // stays out of the charge's box.
            world.write_message(CaptureAttemptRequested {
                tether: false,
                captor,
                offset: bevy::math::Vec2::ZERO,
                half_extents: bevy::math::Vec2::splat(40.0),
                hold_offset: bevy::math::Vec2::new(-18.0, 0.0),
                move_instance: None,
                target: Some(held_first),
                replaces_reaction: false,
            });
        }
    }
    sim.rebase_rollback_history().expect("the setup rebases its rollback history");
    for _ in 0..10 {
        sim.step(base());
    }
    let world = sim.world_mut();
    assert_eq!(
        world.get::<CapturedBy>(held_first).map(|held| held.captor),
        captor_holds.then_some(captor),
        "the premise: the captor holds the third body only when asked to"
    );
    for body in victims {
        assert!(world.get::<ambition_platformer2d::engine_core::BodyGroundState>(body).unwrap().on_ground, "the premise: both victims stand");
        world.get_mut::<BodyCombat>(body).unwrap().damage_invuln_timer = 0.0;
    }
    world.get_mut::<BodyKinematics>(captor).unwrap().facing = 1.0;
    let charge = world.get::<ActorMoveset>(captor).unwrap().0.moves.iter().find(|spec| spec.id == "headlong_charge").unwrap().clone();
    world.entity_mut(captor).insert(MovePlayback::new(std::sync::Arc::new(charge), 1.0));
    world.get_mut::<BodyCombat>(captor).unwrap().hitstun_timer = captor_hitstun;
    sim.rebase_rollback_history().expect("the setup rebases its rollback history");
    Tackle { sim, captor, victims }
}

/// Step until the charge strikes; both bodies are struck on one tick and both
/// are proposed for the hold.
fn strike_both(sim: &mut ambition_app::Platformer2dSimHarness, captor: Entity, victims: [Entity; 2]) {
    let mut hits = MessageCursor::<ResolvedBodyHit>::default();
    let mut attempts = MessageCursor::<CaptureAttemptRequested>::default();
    let (mut struck, mut proposed) = (Vec::new(), Vec::new());
    let mut hit_tick = None;
    for tick in 0..30 {
        sim.step(base());
        let world = sim.world_mut();
        for hit in hits.read(world.resource::<Messages<ResolvedBodyHit>>()) {
            if hit.attacker == Some(captor) && victims.contains(&hit.victim) {
                struck.push((tick, hit.victim));
            }
        }
        for attempt in attempts.read(world.resource::<Messages<CaptureAttemptRequested>>()) {
            if attempt.replaces_reaction {
                proposed.extend(attempt.target);
            }
        }
        if !struck.is_empty() {
            hit_tick = Some(tick);
            break;
        }
    }
    let hit_tick = hit_tick.expect("the charge never struck either body");
    assert!(
        struck.len() == 2 && struck.iter().all(|(tick, _)| *tick == hit_tick),
        "the premise: one use strikes both bodies on one tick: {struck:?}"
    );
    proposed.sort();
    let mut both = victims.to_vec();
    both.sort();
    assert_eq!(proposed, both, "each struck body is proposed for the hold");
}

#[test]
fn a_tackle_that_strikes_two_bodies_holds_one_and_the_other_keeps_its_hit() {
    let Tackle { mut sim, captor, victims } = tackle(0.0, false);
    let world = sim.world();
    let held: Vec<Entity> = victims.into_iter().filter(|body| world.get::<CapturedBy>(*body).is_some_and(|held| held.captor == captor)).collect();
    assert_eq!(held.len(), 1, "the captor holds exactly one of the two");
    let other = victims.into_iter().find(|body| !held.contains(body)).unwrap();
    for body in victims {
        assert_eq!(world.get::<BodyHealth>(body).unwrap().damage_taken(), 8, "each body keeps its hit's damage");
    }
    let combat = |body| world.get::<BodyCombat>(body).unwrap();
    assert_eq!(
        (combat(held[0]).hitstun_timer, combat(held[0]).recoil_lock_timer),
        (0.0, 0.0),
        "the held body's reaction is replaced by the hold"
    );
    assert!(world.get::<BodyFlightState>(held[0]).unwrap().pending_launch_state().is_empty(), "the held body's launch is dropped");
    assert!(world.get::<CapturedBy>(other).is_none());
    assert!(
        combat(other).hitstun_timer > 0.0 && combat(other).recoil_lock_timer > 0.0,
        "the body not held keeps its hitstun and recoil"
    );
    assert!(!world.get::<BodyFlightState>(other).unwrap().pending_launch_state().is_empty(), "the body not held keeps its launch");
    for _ in 0..10 {
        sim.step(base());
    }
    sim.rollback_health().expect("the strike and the grant replay to the same world");
    assert!(sim.world().get::<CapturedBy>(held[0]).is_some(), "the hold stands through the replays");
}

/// A hit beats a grab at the captor too: a captor in hitstun holds neither
/// body, and both keep the launch, hitstun and recoil their hits earned.
#[test]
fn a_tackle_from_a_captor_in_hitstun_holds_neither_and_both_keep_their_hits() {
    let Tackle { mut sim, captor, victims } = tackle(1.0, false);
    let world = sim.world();
    assert!(world.get::<BodyCombat>(captor).unwrap().hitstun_timer > 0.0, "the premise: the captor is still in hitstun");
    for body in victims {
        assert!(world.get::<CapturedBy>(body).is_none(), "a captor in hitstun holds no one");
        let combat = world.get::<BodyCombat>(body).unwrap();
        assert!(combat.hitstun_timer > 0.0 && combat.recoil_lock_timer > 0.0, "each body keeps its hitstun and recoil");
        assert!(!world.get::<BodyFlightState>(body).unwrap().pending_launch_state().is_empty(), "each body keeps its launch");
    }
    for _ in 0..10 {
        sim.step(base());
    }
    sim.rollback_health().expect("the refused proposals replay to the same world");
}

/// An occupied endpoint refuses: a captor already holding a body holds
/// neither body its tackle strikes, and both keep their hits.
#[test]
fn a_tackle_from_a_captor_already_holding_holds_neither_and_both_keep_their_hits() {
    let Tackle { mut sim, victims, .. } = tackle(0.0, true);
    let world = sim.world();
    for body in victims {
        assert!(world.get::<CapturedBy>(body).is_none(), "a captor already holding takes no second body");
        let combat = world.get::<BodyCombat>(body).unwrap();
        assert!(combat.hitstun_timer > 0.0 && combat.recoil_lock_timer > 0.0, "each body keeps its hitstun and recoil");
        assert!(!world.get::<BodyFlightState>(body).unwrap().pending_launch_state().is_empty(), "each body keeps its launch");
    }
    for _ in 0..10 {
        sim.step(base());
    }
    sim.rollback_health().expect("the refused proposals replay to the same world");
}

/// A contact the receiver does not accept clears no reaction. Both bodies are
/// still reeling, in hitstun and invulnerable, from an earlier hit when the
/// charge overlaps them: the overlap still proposes each for the hold, but no
/// hit of the captor's is accepted, so neither is held and the earlier
/// hitstun stands.
#[test]
fn a_tackle_overlapping_invulnerable_reeling_bodies_holds_neither() {
    use ambition_platformer2d::combat::hitbox::LandedBodyHit;
    let Tackle { mut sim, captor, victims } = charging(0.0, false);
    {
        let world = sim.world_mut();
        for body in victims {
            let mut combat = world.get_mut::<BodyCombat>(body).unwrap();
            combat.hitstun_timer = 1.0;
            combat.damage_invuln_timer = 1.0;
        }
    }
    sim.rebase_rollback_history().expect("the setup rebases its rollback history");
    let mut contacts = MessageCursor::<LandedBodyHit>::default();
    let mut hits = MessageCursor::<ResolvedBodyHit>::default();
    let mut attempts = MessageCursor::<CaptureAttemptRequested>::default();
    let (mut overlapped, mut accepted, mut proposed) = (Vec::new(), 0, Vec::new());
    for _ in 0..30 {
        sim.step(base());
        let world = sim.world_mut();
        overlapped.extend(
            contacts.read(world.resource::<Messages<LandedBodyHit>>())
                .filter(|contact| contact.attacker == captor && victims.contains(&contact.victim))
                .map(|contact| contact.victim),
        );
        accepted += hits.read(world.resource::<Messages<ResolvedBodyHit>>()).filter(|hit| hit.attacker == Some(captor)).count();
        proposed.extend(
            attempts.read(world.resource::<Messages<CaptureAttemptRequested>>())
                .filter(|attempt| attempt.replaces_reaction)
                .filter_map(|attempt| attempt.target),
        );
        assert!(victims.iter().all(|body| world.get::<CapturedBy>(*body).is_none()), "a reeling body the captor never hit is held");
    }
    assert!(!overlapped.is_empty(), "the premise: the charge overlaps a reeling body");
    assert!(!proposed.is_empty(), "the premise: the overlap proposes it for the hold");
    assert_eq!(accepted, 0, "the premise: no hit of the captor's is accepted");
    for body in victims {
        assert!(sim.world().get::<BodyCombat>(body).unwrap().hitstun_timer > 0.0, "the earlier hitstun stands");
    }
    sim.rollback_health().expect("the refused proposals replay to the same world");
}
