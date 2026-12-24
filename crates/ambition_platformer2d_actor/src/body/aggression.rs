//! Actor stimulus → aggression updates.
//!
//! Damage says "this actor was hit"; the actor's aggression policy decides
//! whether that means retaliation (flip hostile), escalation (already hostile),
//! or nothing (passive). Every actor is the SAME cluster now, so one system over
//! one query handles both the peaceful→hostile flip and the
//! already-hostile re-derive — in place, no cluster swap, no entity churn.

use bevy::prelude::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_combat::events::GameplayBanner;
use ambition_vfx::vfx::{ParticleKind, VfxMessage, VfxWriter};

use ambition_combat::components::{
    ActorAggression, ActorDisposition, ActorInteraction, AggressionMode, Grudge,
};
use ambition_combat::events::ActorStimulus;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;

/// Apply actor stimuli to aggression: a non-passive actor that crosses its
/// provocation threshold flips hostile IN PLACE (peaceful NPC → hostile
/// archetype), and an already-hostile actor re-derives its aggressive brain.
pub fn apply_actor_stimuli(
    mut commands: Commands,
    // The prepared cast, so a provoked body can take its own CHARACTER's
    // answer instead of one matched out of its display name.
    prepared: ambition_characters::prepared::SessionCast,
    mut stimuli: ReplayMessageReader<ActorStimulus>,
    mut banner: ResMut<GameplayBanner>,
    mut vfx: VfxWriter,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut actors: Query<
        (
            Entity,
            &mut ActorAggression,
            // The body's live repertoire, which is what the provoked brain
            // choice reads.
            Option<&ambition_characters::brain::ActionSet>,
            Option<&ActorInteraction>,
            &mut ActorDisposition,
            &ambition_platformer2d_core::BodyKinematics,
            &ambition_combat::components::ActorIdentity,
            &ambition_combat::actor_tuning::ActorConfig,
            &ambition_platformer2d_core::BodyAbilities,
            // WHICH CHARACTER THIS BODY IS — the gameplay identity, not
            // the sprite's. See `provoke_actor_in_place`.
            Option<&ambition_characters::actor::CharacterForm>,
        ),
        With<FeatureSimEntity>,
    >,
    // Whose side a striker is on: only the PLAYER's provocation is durable,
    // because that is the only grudge construction can rebuild.
    factions: Query<&ambition_characters::actor::ActorFaction>,
    mut provocations: MessageWriter<ambition_persistence::npc_provocation::NpcProvocationChanged>,
) {
    for stimulus in stimuli.read().copied() {
        // A `Challenged` stimulus is the player's explicit consent to fight, so
        // it provokes unconditionally; `DamagedBy` defers to the actor's
        // aggression policy (passive actors ignore it, retaliators need to cross
        // their strike threshold). Both funnel into the SAME in-place flip.
        let (actor, source, challenged) = match stimulus {
            ActorStimulus::DamagedBy { actor, source, .. } => (actor, source, false),
            ActorStimulus::Challenged { actor, challenger } => (actor, challenger, true),
        };
        let Ok((
            entity,
            mut aggression,
            repertoire,
            interaction,
            mut disposition,
            kin,
            identity,
            config,
            abilities,
            worn,
        )) = actors.get_mut(actor)
        else {
            continue;
        };

        // A defender expects hits from the opposing side. Count other
        // attackers even while the defender has a combat target.
        let defending = match (aggression.mode, aggression.grudge) {
            (AggressionMode::RetaliatesWhenHit { .. }, Some(Grudge::Faction(foe))) if !challenged => {
                let Some(side) = source.and_then(|body| factions.get(body).ok()) else { continue };
                if *side == foe { continue; }
                true
            }
            _ => false,
        };
        if !challenged && (defending || disposition.is_peaceful()) {
            aggression.strikes = aggression.strikes.saturating_add(1);
        }
        if defending && !aggression.provoked() {
            continue;
        }
        let provoked_policy = worn.zip(prepared.get()).and_then(|(worn, registry)| {
            ambition_platformer2d_actor_spawn::brain_builders::authored_provoked_policy(
                registry,
                worn.id(),
            )
        });
        if !challenged && disposition.is_peaceful() {
            if let Some(interaction) = interaction {
                let provokes = provoked_policy.is_some() && aggression.provoked();
                let text = if provokes {
                    crate::body::npcs::npc_hostile_bark_line(prepared.get(), &interaction.interactable)
                } else {
                    crate::body::npcs::npc_hit_bark_line(
                        prepared.get(), &interaction.interactable, aggression.strikes,
                    )
                };
                let room = rooms.of(entity);
                vfx.write_in(room, VfxMessage::SpeechBubble {
                    speaker: Some(entity),
                    pos: crate::body::movement::bark_anchor(kin),
                    text: text.to_string(),
                });
                if provokes {
                    vfx.write_in(room, VfxMessage::Burst {
                        pos: kin.pos,
                        count: 16,
                        speed: 230.0,
                        color: [0.84, 0.95, 1.0, 0.82],
                        kind: ParticleKind::Spark,
                    });
                    banner.show_in(room, format!("{} turns hostile", identity.name), 2.6);
                }
            } else if let Some(line) = worn.and_then(|form| {
                prepared.get()?.get(form.id())?.voice.authored_line(
                    ambition_characters::actor::character_catalog::BarkSituation::OnHit,
                    aggression.strikes.saturating_sub(1) as u32,
                )
            }) {
                // A peaceful body without a conversation can still react to
                // an accepted strike. Only its authored hit pool answers.
                vfx.write_in(rooms.of(entity), VfxMessage::SpeechBubble {
                    speaker: Some(entity),
                    pos: crate::body::movement::bark_anchor(kin),
                    text: line.to_string(),
                });
            }
        }
        if disposition.is_peaceful() && provoked_policy.is_none() {
            continue;
        }

        // The challenge bypasses the passivity / threshold gates entirely.
        if !challenged {
            if matches!(aggression.mode, AggressionMode::Passive) {
                continue;
            }
            aggression.target = source.or(aggression.target);

            let should_be_aggressive = match aggression.mode {
                AggressionMode::RetaliatesWhenHit { strike_threshold } => {
                    aggression.strikes >= i32::from(strike_threshold)
                }
                // With friendly-fire off, only a real foe's hit lands here, so this never
                // spuriously re-aggros on an ally.
                AggressionMode::Hostile => true,
                AggressionMode::Passive => false,
            };
            if !should_be_aggressive {
                continue;
            }
        } else {
            aggression.target = source.or(aggression.target);
        }
        aggression.mode = AggressionMode::Hostile;
        // Hold a grudge against the attacker (the entity that struck / challenged
        // it). Targeting hunts a grudge entity exactly like a relational faction-foe,
        // so a provoked NPC chases its attacker WITHOUT mutating its `ActorFaction`
        // identity (the old in-place flip to `Enemy`). `None` source (a test, or a
        // hazard with no attacker) leaves the grudge unset → it fights along faction
        // lines only.
        aggression.grudge = source
            .map(ambition_combat::components::Grudge::Body)
            .or(aggression.grudge);

        let was_peaceful = disposition.is_peaceful();
        // ⛔ THE DURABLE HALF OF THE SAME TRANSITION. Construction builds a
        // person from the save's provocation fact, so a live flip that did not
        // record it — a `<<challenge>>` did not — came back peaceful on the next
        // room replay. Announced here because both roads (a strike past the
        // threshold, a challenge) funnel into this flip.
        //
        // ⛔ A CHALLENGE IS THE PLAYER'S BY WHAT IT IS. `<<challenge>>` is a
        // player's choice, made through whichever body the player talks
        // through, and a possessed body wears its own faction. A hit is the
        // player's when its striker is on the player's side.
        let players_provocation = challenged
            || source.and_then(|source| factions.get(source).ok())
                == Some(&ambition_characters::actor::ActorFaction::Player);
        if was_peaceful && interaction.is_some() && players_provocation {
            provocations.write(ambition_persistence::npc_provocation::NpcProvocationChanged {
                id: identity.id.clone(),
                provoked: true,
                room: rooms.of(entity).map(|room| room.ordinal()),
            });
        }
        crate::body::actors::provoke_actor_in_place(
            &mut commands,
            entity,
            (config, identity, abilities.abilities),
            &mut disposition,
            repertoire,
            provoked_policy,
        );
    }
}

/// Grace period (seconds, gameplay time) between a dialog-gated `<<challenge>>`
/// closing and the actor actually flipping hostile. Lets the player step out of
/// the NPC's body before the fight starts.
pub const CHALLENGE_GRACE_S: f32 = 2.0;

/// An ARMED `<<challenge>>`: the player consented to fight this actor, but the hostile flip is
/// deferred until the dialog box has closed AND `grace` seconds of gameplay have elapsed.
/// Without the delay the actor turned hostile mid-dialog while the player was still reading the
/// box and overlapping its body — and because the victim-side damage system is gated off during
/// dialog, the player's post-hit i-frame never got set, so the actor's body-contact FX streamed
/// every frame with no separation. The grace gives the player a chance to move away. rollback
/// state, and it was not — `<<challenge>>` inserted it from `Update` while
/// [`tick_pending_challenges`] removes it in the sim schedule. It rewinds now, and the insert
/// is a simulation decision like every other.
#[derive(Component, Clone, Copy, Debug)]
pub struct PendingChallenge {
    pub challenger: Option<Entity>,
    pub grace: f32,
}

impl bevy::ecs::entity::MapEntities for PendingChallenge {
    fn map_entities<M: bevy::ecs::entity::EntityMapper>(&mut self, mapper: &mut M) {
        if let Some(challenger) = self.challenger.as_mut() {
            *challenger = mapper.get_mapped(*challenger);
        }
    }
}

/// A conversation asked for a fight, by live identity.
///
/// The routing is the one [`crate::body::BrainCommand`] already uses, and for the same
/// stated reason — *"so the runtime switch is deterministic and snapshot-safe"*. The identity is
/// the stable id in its live room, so a challenge in one instance of a room does not provoke the
/// same authored body in another.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct ChallengeRequested {
    /// The body being challenged.
    pub target: ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId,
    /// Who challenged it. `None` when nobody in the world did.
    pub challenger: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId>,
}

/// Arm a challenge the narrative asked for. (sim)
///
/// ARMS rather than flips: the player is still in the dialog box (and likely
/// overlapping the NPC) when `<<challenge>>` fires, so
/// [`tick_pending_challenges`] emits the actual stimulus only after the box
/// closes and the grace elapses. See [`PendingChallenge`].
pub fn arm_requested_challenges(
    mut requests: ReplayMessageReader<ChallengeRequested>,
    bodies: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    mut commands: Commands,
) {
    for request in requests.read() {
        let entity_of = |wanted: &ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId| {
            bodies.entity_of(wanted)
        };
        let Some(target) = entity_of(&request.target) else {
            warn!(
                target: "crate::body::aggression",
                "challenge for {} names no live body; ignoring", request.target,
            );
            continue;
        };
        commands.entity(target).insert(PendingChallenge {
            challenger: request.challenger.as_ref().and_then(entity_of),
            grace: CHALLENGE_GRACE_S,
        });
    }
}

/// Count down each armed [`PendingChallenge`] and, once its grace elapses, emit the
/// `Challenged` stimulus that `apply_actor_stimuli` turns into the hostile flip.
/// Gated on `gameplay_allowed`, so the grace only ticks in `Playing` — i.e. AFTER
/// the dialog box closes (dialog/cutscene/pause suspend gameplay), exactly matching
/// "flip hostile after the box closes and a few seconds pass".
pub fn tick_pending_challenges(
    world_time: Res<ambition_time::WorldTime>,
    mut commands: Commands,
    mut pending: Query<(Entity, &mut PendingChallenge)>,
    mut stimuli: MessageWriter<ActorStimulus>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let dt = world_time.sim_dt();
    for (entity, mut pc) in &mut pending {
        pc.grace -= dt * freeze.scale_of(entity);
        if pc.grace <= 0.0 {
            stimuli.write(ActorStimulus::Challenged {
                actor: entity,
                challenger: pc.challenger,
            });
            commands.entity(entity).remove::<PendingChallenge>();
        }
    }
}

#[cfg(test)]
mod tests;
