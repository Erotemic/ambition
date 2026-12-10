//! After his defeat GNU-ton yields, and the player can talk to him.
//!
//! His defeat is not his death. His finale (`choreography::finale`) puts him
//! back on the giant's shoulder at rest. When it has played to its end, he
//! yields ([`ambition_boss_encounter::yield_boss`]): his body lives, out of
//! the fight, as the scholar [`super::duel::FIGHTER`], and Interact enters
//! [`AT_REST_DIALOGUE`]. His encounter stays beaten and his placement stays
//! cleared, so the arena stays open.
//!
//! A room built with his placement cleared plays the finale again from his
//! seat, and he yields at its end the same way.

use bevy::prelude::*;

use ambition_boss_encounter::{BossConfig, BossEncounter, BossEncounterPhase};
use ambition_characters::actor::BodyHealth;
use ambition_combat::components::ActorAggression;
use ambition_content_modules::gnu_ton::{choreography::finale, conductor::Conductor};
use ambition_platformer2d_shared_tangle::lifecycle::SaveBit;

use super::GNU_TON_ID;

/// The Yarn node Interact enters when the player talks to him after his
/// defeat.
pub const AT_REST_DIALOGUE: &str = "gnu_ton_at_rest";

/// Make a beaten GNU-ton yield when his finale has played to its end and his
/// placement is recorded cleared. A yielded body is not changed again.
#[allow(clippy::type_complexity)]
pub fn yield_after_the_finale(
    mut commands: Commands,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    // His cleared row as his room reads it: its own held defeat where rooms
    // rewind alone (CW3), or the save's.
    held_save: ambition_platformer2d_shared_tangle::lifecycle::HeldSaveView,
    live: ambition_platformer2d::platformer::lifecycle::LiveRooms,
    scholars: Query<(
        Entity,
        &BossConfig,
        &BossEncounter,
        &BodyHealth,
        &ambition_extension_host::BodyRecords,
        Option<&ActorAggression>,
    )>,
) {
    let Some(save) = save else {
        return;
    };
    for (scholar, config, encounter, health, records, aggression) in &scholars {
        if config.behavior.id != GNU_TON_ID
            || health.alive()
            || encounter.encounter_phase() != BossEncounterPhase::Death
            || ambition_boss_encounter::has_yielded(aggression)
        {
            continue;
        }
        let rested = records
            .get(&Conductor::KEY)
            .and_then(|record| Conductor::from_record(record).ok())
            .and_then(|conductor| conductor.finale())
            .is_some_and(|t| t >= finale::LEN);
        let cleared = held_save.read_in(
            live.of(scholar),
            &SaveBit::BossCleared { placement: config.id.clone(), defeat_quest: None },
            ambition_boss_encounter::placement_is_cleared(save.data(), &config.id),
        );
        if rested && cleared {
            ambition_boss_encounter::yield_boss(&mut commands, scholar, super::duel::FIGHTER, AT_REST_DIALOGUE);
        }
    }
}

#[cfg(test)]
mod tests {
    /// Interact enters a node that exists: an unknown node opens no talk.
    #[test]
    fn his_talk_after_the_fight_has_a_yarn_node() {
        let known = crate::dialogue::yarn::known_dialogue_ids();
        assert!(known.iter().any(|id| id == super::AT_REST_DIALOGUE), "no `title: {}` in the game's Yarn", super::AT_REST_DIALOGUE);
    }
}
