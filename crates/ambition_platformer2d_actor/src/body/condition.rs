//! A persistent character's condition, kept by its occurrence.
//!
//! A body of a persistent character (an authored placement whose death stays,
//! `DeadStaysDead`) can leave the world while it is hurt: its room retires,
//! or it walks into a room nobody holds. When a room builds it again, it
//! must not come back whole. [`OccurrenceConditions`] keeps what each such
//! occurrence has taken while it is less than whole, and nothing for one that
//! is whole: absence means as authored, as in `AuthoredOccurrences`.
//!
//! The condition belongs to the occurrence, not to what the character is
//! doing. A journey, a visit or a life does not keep it, so starting or
//! ending one does not heal the character. A death is not a condition: the
//! death record of the occurrence's fate keeps it, and a dead occurrence is
//! not built again.
//!
//! Rollback state, and a durable section.

use std::collections::BTreeMap;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::{Added, Changed, Query, ResMut, Resource, With};

/// What a body has taken: its health pool and its damage meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Condition {
    pub health: i32,
    pub damage_taken: i32,
}

/// The condition of each persistent occurrence that is less than whole, by
/// occurrence id.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OccurrenceConditions {
    pub by_occurrence: BTreeMap<SimId, Condition>,
}

impl OccurrenceConditions {
    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let mut bytes = Vec::new();
        for (id, condition) in &self.by_occurrence {
            ae::snapshot::put_str(&mut bytes, id.as_str());
            bytes.extend(condition.health.to_le_bytes());
            bytes.extend(condition.damage_taken.to_le_bytes());
        }
        ae::snapshot::checksum_bytes(&bytes)
    }
}

/// Whether a body keeps its condition across its room: an authored body whose
/// death stays.
fn persistent(
    config: &ambition_combat::actor_tuning::ActorConfig,
    origin: Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
) -> bool {
    config.tuning.respawn == ambition_entity_catalog::placements::RespawnPolicy::DeadStaysDead
        && matches!(origin, Some(ambition_platformer2d_shared_tangle::construction::SpawnOrigin::Authored { .. }))
}

/// Give each persistent body that a room just built the condition its
/// occurrence has. The pool is spent (a cost, not a new injury: no
/// invulnerability starts and no death is reported), then the meter is set.
/// Before [`keep_occurrence_conditions`], which would otherwise read the
/// whole new body as the occurrence's condition.
#[allow(clippy::type_complexity)]
pub fn apply_occurrence_conditions(
    conditions: bevy::prelude::Res<OccurrenceConditions>,
    mut bodies: Query<(&SimId, &mut ambition_characters::actor::BodyHealth), (Added<ambition_characters::actor::BodyHealth>, With<ae::BodyKinematics>)>,
) {
    if conditions.by_occurrence.is_empty() {
        return;
    }
    for (id, mut health) in &mut bodies {
        let Some(condition) = conditions.by_occurrence.get(id) else { continue };
        let lost = health.current() - condition.health;
        if lost > 0 {
            health.spend(lost, 1);
        }
        if health.damage_taken() != condition.damage_taken {
            health.set_damage_taken(condition.damage_taken);
        }
    }
}

/// Keep the condition of each persistent body whose health changed: its row
/// while it is less than whole and alive, no row when it is whole or dead.
#[allow(clippy::type_complexity)]
pub fn keep_occurrence_conditions(
    mut conditions: ResMut<OccurrenceConditions>,
    bodies: Query<
        (
            &SimId,
            &ambition_characters::actor::BodyHealth,
            &ambition_combat::actor_tuning::ActorConfig,
            Option<&ambition_platformer2d_shared_tangle::construction::SpawnOrigin>,
        ),
        (Changed<ambition_characters::actor::BodyHealth>, With<ae::BodyKinematics>),
    >,
) {
    for (id, health, config, origin) in &bodies {
        if !persistent(config, origin) {
            continue;
        }
        let whole = health.current() >= health.max() && health.damage_taken() == 0;
        if whole || !health.alive() {
            if conditions.by_occurrence.contains_key(id) {
                conditions.by_occurrence.remove(id);
            }
            continue;
        }
        let condition = Condition { health: health.current(), damage_taken: health.damage_taken() };
        if conditions.by_occurrence.get(id) != Some(&condition) {
            conditions.by_occurrence.insert(id.clone(), condition);
        }
    }
}

/// The conditions in the durable save: a session started from the save keeps
/// each character's hurts.
pub struct ConditionsSection;

/// One occurrence's condition as the save keeps it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedCondition {
    pub occurrence: String,
    pub health: i32,
    pub damage_taken: i32,
}
ambition_persistence::canonical_encoding!(SavedCondition { occurrence, health, damage_taken });

impl ambition_persistence::save_data::DurableSection for ConditionsSection {
    const KEY: &'static str = "actor.conditions";
    type Value = Vec<SavedCondition>;
}

fn saved_conditions(conditions: &OccurrenceConditions) -> Vec<SavedCondition> {
    conditions
        .by_occurrence
        .iter()
        .map(|(id, condition)| SavedCondition {
            occurrence: id.as_str().to_owned(),
            health: condition.health,
            damage_taken: condition.damage_taken,
        })
        .collect()
}

/// The conditions to keep in the save, when they differ from what it keeps.
/// (sim, the durable mirror of [`ConditionsSection`])
pub fn mirror_conditions(
    bevy::prelude::In(saved): bevy::prelude::In<Option<Vec<SavedCondition>>>,
    conditions: bevy::prelude::Res<OccurrenceConditions>,
) -> Option<Vec<SavedCondition>> {
    if saved.is_none() && conditions.by_occurrence.is_empty() {
        return None;
    }
    let now = saved_conditions(&conditions);
    (saved.as_ref() != Some(&now)).then_some(now)
}

/// Put the saved conditions back on the tick the loaded save is applied.
/// (sim, the durable restore of [`ConditionsSection`])
pub fn restore_conditions(
    bevy::prelude::In(saved): bevy::prelude::In<ambition_persistence::save_data::SectionRead<Vec<SavedCondition>>>,
    mut conditions: ResMut<OccurrenceConditions>,
) {
    let ambition_persistence::save_data::SectionRead::Read(saved) = saved else { return };
    let by_occurrence: BTreeMap<SimId, Condition> = saved
        .into_iter()
        .map(|row| (SimId::from_snapshot(row.occurrence), Condition { health: row.health, damage_taken: row.damage_taken }))
        .collect();
    if conditions.by_occurrence != by_occurrence {
        conditions.by_occurrence = by_occurrence;
    }
}

/// A New Game starts with every character whole. (fresh-run reducer)
pub fn start_conditions_fresh(
    fresh: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>>,
    mut conditions: ResMut<OccurrenceConditions>,
) {
    if fresh.is_some() && !conditions.by_occurrence.is_empty() {
        conditions.by_occurrence.clear();
    }
}
