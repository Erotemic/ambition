//! A boss that yields: beaten, it is not dead.
//!
//! A yielded boss stays in its encounter's `Death` phase, and its placement
//! stays cleared: for the boss domain it is beaten. But its body lives, as its
//! character: at peace, out of the fight, and a person to talk to with the
//! ordinary Interact (the talk road of every NPC, `ActorInteraction`).
//!
//! The content of the boss decides when it yields ([`yield_boss`]), because a
//! defeat can play a scene first (GNU-ton's finale). The boss domain then
//! keeps it so: the encounter driver does not take its health again, and no
//! conductor drives it.
//!
//! The yield is the pacify of `brain_command` applied to a boss: aggression
//! `Passive` and disposition `Peaceful` together. A boss is built hostile, so
//! a passive boss body is a yielded one ([`has_yielded`]).

use ambition_combat::components::{ActorAggression, ActorDisposition, ActorInteraction, AggressionMode};
use bevy::prelude::*;

/// Whether a boss body has yielded: its aggression is `Passive`.
pub fn has_yielded(aggression: Option<&ActorAggression>) -> bool {
    aggression.is_some_and(|aggression| matches!(aggression.mode, AggressionMode::Passive))
}

/// Make the beaten boss `boss` yield. Its body lives again at full health and
/// takes no blows. It strikes no more. It talks as the character
/// `character_id`, and Interact enters the Yarn node `dialogue_id`. Its
/// encounter phase and its cleared record do not change.
///
/// Call it for a boss whose encounter is in `Death`. A body that is not a boss
/// is not changed.
pub fn yield_boss(commands: &mut Commands, boss: Entity, character_id: &str, dialogue_id: &str) {
    use ambition_characters::actor::{ActorFaction, BodyHealth, Invulnerability};
    use ambition_characters::brain::BossAttackIntent;
    use ambition_combat::moveset::MovePlayback;
    let (character_id, dialogue_id) = (character_id.to_owned(), dialogue_id.to_owned());
    commands.queue(move |world: &mut World| {
        let Ok(mut body) = world.get_entity_mut(boss) else {
            return;
        };
        let (Some(config), Some(kin)) = (body.get::<crate::BossConfig>(), body.get::<ambition_platformer2d_core::BodyKinematics>()) else {
            return;
        };
        let talk = ambition_interaction::Interactable::new(
            config.id.clone(),
            "Talk",
            kin.aabb(),
            ambition_interaction::InteractionKind::Npc {
                character_id: Some(character_id),
                dialogue_id: Some(dialogue_id),
                patrol_radius: 0.0,
                patrol_path_id: None,
                brain_override: None,
            },
        );
        if let Some(mut health) = body.get_mut::<BodyHealth>() {
            health.health.current = health.max();
            // Out of the fight: a blow does not reach it.
            health.health.invulnerable.set(Invulnerability::SCRIPTED, true);
        }
        // Its strikes: the intent its brain fills, and a move it plays. The
        // fighter road of a boss (GNU-ton's duel) needs the intent too.
        body.remove::<(BossAttackIntent, MovePlayback)>();
        body.insert((
            ActorFaction::Npc,
            ActorDisposition::Peaceful,
            ActorAggression::passive(),
            ActorInteraction { interactable: talk },
        ));
    });
}
