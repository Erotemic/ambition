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

/// The authored rate of a sim tick, as each row that runs on the tick reads it.
const SIM_TICK_SECONDS: f32 = 1.0 / 60.0;

/// Keep the rest of each yielded boss alive: the looping rows its conductor
/// left on it, on the body it conducts and on that body's limbs run on
/// [`SimTick`](ambition_time::SimTick). Nothing conducts a yielded boss, so no
/// request moves those rows, and each of them would hold one frame.
///
/// ⛔ The time is a function of the tick, not a sum: a pin is not snapshot
/// state, so a sum would count the ticks of a rewind two times.
pub fn play_rest_of_yielded_bosses(
    tick: Option<Res<ambition_time::SimTick>>,
    bosses: Query<(Entity, &ActorAggression), With<crate::BossConfig>>,
    hosts: crate::conduct::ConductedHosts,
    rigs: Query<&ambition_characters::actor::LimbRig>,
    mut rows: Query<&mut ambition_sprite_sheet::character::PinnedRow>,
) {
    let Some(tick) = tick else { return; };
    let clock = tick.get() as f32 * SIM_TICK_SECONDS;
    for (boss, aggression) in &bosses {
        if !has_yielded(Some(aggression)) {
            continue;
        }
        let host = hosts.of(boss);
        let limbs = host.and_then(|host| rigs.get(host).ok()).into_iter().flat_map(|rig| rig.limbs.values().copied());
        for part in [Some(boss), host].into_iter().flatten().chain(limbs) {
            if let Ok(mut row) = rows.get_mut(part) {
                if row.is_pinned() && row.looping && !row.phase {
                    row.elapsed = clock;
                }
            }
        }
    }
}

/// The `ambition.boss.yield` requests of this tick, for [`yield_bosses`].
pub fn drain_boss_yields(
    mut outbox: ResMut<ambition_extension_host::ExtensionOutbox>,
) -> Vec<ambition_extension_host::Submitted<ambition_boss_special_port::BossYield>> {
    outbox.drain::<ambition_boss_special_port::BossYieldPort>(&ambition_extension_sdk::phases::BOSS_CONDUCT)
}

/// Lower `ambition.boss.yield`: a beaten boss whose defeat is recorded yields
/// ([`yield_boss`]). Until its placement reads cleared, in its room's held
/// save where rooms rewind alone or in the save, a request does nothing; a
/// yielded boss is left as it is.
#[allow(clippy::type_complexity)]
pub fn yield_bosses(
    In(requests): In<Vec<ambition_extension_host::Submitted<ambition_boss_special_port::BossYield>>>,
    mut commands: Commands,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    held_save: ambition_platformer2d_shared_tangle::lifecycle::HeldSaveView,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    bosses: Query<(
        &crate::BossConfig,
        &crate::BossEncounter,
        &ambition_characters::actor::BodyHealth,
        Option<&ActorAggression>,
    )>,
) {
    for submitted in requests {
        let Ok((config, encounter, health, aggression)) = bosses.get(submitted.scope) else {
            warn!("extension entry {} asked {:?} to yield, which is not a boss; refused", submitted.entry, submitted.scope);
            continue;
        };
        if has_yielded(aggression) {
            continue;
        }
        if health.alive() || encounter.encounter_phase() != crate::BossEncounterPhase::Death {
            warn!("extension entry {} asked boss `{}` to yield before its defeat; refused", submitted.entry, config.id);
            continue;
        }
        let cleared = save.as_ref().is_some_and(|save| {
            held_save.read_in(
                live.of(submitted.scope),
                &ambition_platformer2d_shared_tangle::lifecycle::SaveBit::BossCleared {
                    placement: config.id.clone(),
                    defeat_quest: None,
                },
                crate::placement_is_cleared(save.data(), &config.id),
            )
        });
        if cleared {
            yield_boss(&mut commands, submitted.scope, &submitted.value.character, &submitted.value.dialogue);
        }
    }
}
