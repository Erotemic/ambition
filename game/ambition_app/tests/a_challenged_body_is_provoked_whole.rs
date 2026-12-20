#![cfg(feature = "rl_sim")]
//! A challenged body is provoked whole, or not at all.
//!
//! Whether a body can be provoked has one answer: its character's resolved
//! provoked policy (its own, else its provider's declaration). Measured in the
//! Hall of Characters on 2026-09-25, two roads disagreed with it:
//!
//! - 89 of the Hall's 129 bodies wore a character with a catalog row and no
//!   authored definition. Nothing prepared those rows, so their provider's
//!   declarations never reached them, and a challenge left all 89 running
//!   `stand_still`.
//! - The aggression flip happened before the mind was chosen, so those 89, and
//!   the six whose providers declare no provoked policy, turned Hostile in
//!   aggression and standing while keeping their peaceful mind.
//!
//! And the mind a provocation lowers is lowered from the policy it installs
//! (AP32). The builders read the chase speed and the engagement off the
//! construction record, which provocation does not rewrite: 88 provoked Smash
//! drivers chased at the peaceful road's stored 60 where their policy says 270,
//! and two MeleeBrute bodies turned Hostile with an aggressiveness of zero.
//!
//! And a crawler is paced by the policy it runs now. Construction baked the
//! peaceful patrol pace into its `MotionModel`, so a provoked Puppy Slug
//! (80 px/s top, peaceful effort 0.5, provoked 0.6774) crawled at 40 px/s under
//! a policy that asks for 54.

use crate::common::{base, fixed_60hz_room_sim};
use ambition_platformer2d::actor::{ActorConfig, ActorPolicy};
use ambition_platformer2d::characters::brain::{Brain, StateMachineCfg};
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm, Invulnerability};
use ambition_platformer2d::combat::components::ActorDisposition;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::*;

#[test]
fn every_hall_body_is_provoked_into_its_policy_or_stays_peaceful() {
    let mut probe = fixed_60hz_room_sim(&crate::common::hall_room_for("npc_puppy_slug"));
    probe.step_n(base(), 10);
    let registry = probe.world().resource::<ambition_platformer2d::character::PreparedCharacterRegistry>();
    let unprovokable = registry.iter()
        .find(|(id, prepared)| prepared.provoked_profile.is_none() && crate::common::hall_rooms().contains_key(*id))
        .map(|(id, _)| id.to_owned())
        .expect("the Hall seats a character without a provoked policy");
    drop(probe);
    let mut saw_provokable = false;
    let mut saw_unprovokable = false;
    for character in ["npc_puppy_slug", unprovokable.as_str()] {
        let mut sim = fixed_60hz_room_sim(&crate::common::hall_room_for(character));
        sim.step_n(base(), 90);

        let catalog_only: Vec<String> = {
            let world = sim.world();
            let registry = world.resource::<ambition_platformer2d::character::PreparedCharacterRegistry>();
            world
                .resource::<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>()
                .iter()
                .map(|(id, _)| id.clone())
                .filter(|id| registry.get(id).is_none())
                .collect()
        };
        assert!(
            catalog_only.is_empty(),
            "catalog rows with no prepared character: {catalog_only:?}. The barrier \
             prepares every row, so its provider's declarations reach it"
        );

        // (body, character, the provoked policy its character resolved)
        let bodies: Vec<(Entity, SimId, String, Option<ambition_platformer2d::characters::brain::BrainProfile>)> = {
            let world = sim.world_mut();
            let mut q = world.query::<(Entity, &SimId, &CharacterForm, &ActorDisposition)>();
            let peaceful: Vec<_> = q
                .iter(world)
                .filter(|(.., disposition)| **disposition == ActorDisposition::Peaceful)
                .map(|(entity, sim_id, worn, _)| (entity, sim_id.clone(), worn.id().to_string()))
                .collect();
            let registry = world.resource::<ambition_platformer2d::character::PreparedCharacterRegistry>();
            peaceful
                .into_iter()
                .map(|(entity, sim_id, worn)| {
                    let policy = registry.get(&worn).and_then(|prepared| prepared.provoked_profile);
                    (entity, sim_id, worn, policy)
                })
                .collect()
        };
        let provokable = bodies.iter().filter(|(.., policy)| policy.is_some()).count();
        saw_provokable |= provokable > 0;
        saw_unprovokable |= provokable < bodies.len();

        // The policy each body runs BEFORE the challenge, so the crawler arm below
        // can prove the provoked pace is not the peaceful one it replaced.
        let peaceful_policy: std::collections::HashMap<Entity, ambition_platformer2d::characters::brain::BrainProfile> = {
            let world = sim.world();
            bodies
                .iter()
                .filter_map(|(entity, ..)| world.get::<ActorPolicy>(*entity).map(|live| (*entity, live.0)))
                .collect()
        };

        let player = {
            let mut q = sim.world_mut().query_filtered::<Entity, PrimaryPlayerOnly>();
            let player = q.single(sim.world()).expect("one primary body");
            ambition_platformer2d::platformer::lifecycle::LiveBodyId::of_entity(sim.world(), player).expect("the primary body has a SimId")
        };
        for (entity, ..) in &bodies {
            // Keep every actor alive while the challenges change its policy.
            if let Some(mut health) = sim.world_mut().get_mut::<BodyHealth>(*entity) {
                health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
            }
            let target = ambition_platformer2d::platformer::lifecycle::LiveBodyId::of_entity(sim.world(), *entity).expect("a placed body has a SimId");
            sim.world_mut()
                .write_message(ambition_platformer2d::actors::body::ChallengeRequested {
                    target,
                    challenger: Some(player.clone()),
                });
        }
        // Past the challenge grace (2s), with room for the flip to land.
        sim.step_n(base(), 60 * 3);

        let mut crawlers_whose_effort_changed = 0;
        for (entity, _, worn, policy) in &bodies {
            let world = sim.world();
            let disposition = world.get::<ActorDisposition>(*entity).copied();
            match policy {
                Some(policy) => {
                    assert_eq!(
                        disposition,
                        Some(ActorDisposition::Hostile),
                        "`{worn}` resolves a provoked policy and a challenge did not provoke it"
                    );
                    assert_eq!(
                        world.get::<ActorPolicy>(*entity).map(|live| live.0),
                        Some(*policy),
                        "`{worn}` turned hostile without the provoked policy its character resolved"
                    );
                    let Some(Brain::StateMachine(mind)) = world.get::<Brain>(*entity) else {
                        panic!("`{worn}` was provoked into no state-machine mind");
                    };
                    assert!(
                        mind.is_hostile(),
                        "`{worn}` turned hostile with a peaceful mind: the builder read the \
                         construction record's engagement instead of the one provocation installs"
                    );
                    if let Some(ambition_platformer2d::actor::MotionModel::AdhesiveCrawler(crawler)) =
                        world.get::<ambition_platformer2d::actor::MotionModel>(*entity)
                    {
                        let top = world
                            .get::<ActorConfig>(*entity)
                            .expect("a provoked body is a built actor")
                            .tuning
                            .max_run_speed;
                        assert_eq!(
                            crawler.params.crawl_speed,
                            policy.patrol_speed(top),
                            "`{worn}` crawls at a pace its provoked policy did not choose"
                        );
                        if peaceful_policy
                            .get(entity)
                            .is_some_and(|peaceful| peaceful.patrol_effort != policy.patrol_effort)
                        {
                            crawlers_whose_effort_changed += 1;
                        }
                    }
                    if let StateMachineCfg::Smash { cfg, .. } = mind {
                        let top = world
                            .get::<ActorConfig>(*entity)
                            .expect("a provoked body is a built actor")
                            .tuning
                            .max_run_speed;
                        assert_eq!(
                            cfg.chase_speed,
                            policy.chase_speed(top),
                            "`{worn}` chases at a speed its provoked policy did not choose"
                        );
                    }
                }
                None => assert_eq!(
                    disposition,
                    Some(ActorDisposition::Peaceful),
                    "`{worn}` resolves no provoked policy, so nothing may provoke it; a \
                     hostile standing here runs its peaceful mind"
                ),
            }
        }
        if character == "npc_puppy_slug" {
            assert!(crawlers_whose_effort_changed > 0, "the crawler must change its effort");
        }
    }
    assert!(saw_provokable && saw_unprovokable, "both policy outcomes need a witness");
}

/// A provoked Kernel Guide can strike.
///
/// Its provoked mind swings only when its body has a melee slot, and shoots
/// only when its body has a ranged slot (`ambition_combat::brain::smash`).
/// With the `peaceful` action set it had before 2026-10-10 the guide turned
/// hostile and did nothing: Jon fought it and it had no attack.
#[test]
fn the_kernel_guide_has_the_two_attacks_its_provoked_mind_looks_for() {
    use ambition_platformer2d::characters::brain::ActionSet;

    let mut sim = fixed_60hz_room_sim("central_hub_complex");
    sim.step_n(base(), 30);
    let world = sim.world_mut();
    let mut q = world.query::<(&CharacterForm, &ActionSet)>();
    let (melee, ranged) = q
        .iter(world)
        .find(|(worn, _)| worn.0.to_string() == "npc_kernel_guide")
        .map(|(_, actions)| (actions.melee.is_some(), actions.ranged.is_some()))
        .expect("the hub authors the Kernel Guide");
    assert!(melee, "the guide has no melee slot: its provoked mind never swings");
    assert!(ranged, "the guide has no ranged slot: its provoked mind never shoots");
}

/// A provoked person can hit back.
///
/// The Smash mind a provocation installs swings only with a melee slot, and
/// the `peaceful` action set the Hall's townsfolk wore had none: Jon provoked
/// Neil onGras Turfson and he did nothing (2026-11-09). A person wears
/// `bare_hands` now, a swing their own peaceful mind never throws.
#[test]
fn every_person_in_the_hall_has_fists_to_be_provoked_with() {
    use ambition_platformer2d::characters::brain::ActionSet;
    // The preset as the catalog stores it: named in its provider's space.
    const BARE_HANDS: &str = "ambition::bare_hands";

    let mut sim = fixed_60hz_room_sim(&crate::common::hall_room_for("npc_neil_ongras_turfson"));
    sim.step_n(base(), 90);
    let world = sim.world_mut();
    let kits: Vec<(String, bool)> = {
        let mut q = world.query::<(&CharacterForm, &ActionSet)>();
        q.iter(world).map(|(worn, actions)| (worn.0.to_string(), actions.melee.is_some())).collect()
    };
    let catalog = world.resource::<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>();
    let people: Vec<&(String, bool)> = kits
        .iter()
        .filter(|(id, _)| catalog.get(id).is_some_and(|row| row.default_action_set == BARE_HANDS))
        .collect();
    assert!(
        catalog.get("npc_neil_ongras_turfson").is_some_and(|row| row.default_action_set == BARE_HANDS),
        "Neil onGras Turfson does not wear `bare_hands`: {:?}",
        catalog.get("npc_neil_ongras_turfson").map(|row| &row.default_action_set)
    );
    // The Hall realizes its cast as it can, so it is the people it has
    // realized that are read: enough of them that the check reads something.
    assert!(!people.is_empty(), "only {} people in the Hall wear `bare_hands`; the test reads nothing", people.len());
    let unarmed: Vec<&String> = people.iter().filter(|(_, melee)| !melee).map(|(id, _)| id).collect();
    assert!(unarmed.is_empty(), "people with no swing to be provoked with: {unarmed:?}");
}
