//! Door locks: a lock on a door zone, its live state, and whether it lets a
//! body through (`docs/planning/engine/door-locks.md`).
//!
//! The lock is authored per loading zone ([`DOOR_LOCKS_SCHEMA`]), like a gate
//! portal: what kind of lock it is lives in [`DoorLockRegistry`], and how far
//! open it is lives in [`DoorLockPhases`], which is rollback state. Every road
//! that crosses a zone asks [`DoorLockRegistry::lets_through`], the way it
//! asks the portal registry.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;
use bevy_ecs::prelude::Resource;

use super::shutter::ShutterTimes;

/// The authored FILE kind: a game's door locks, by the loading zone each one
/// holds.
pub const DOOR_LOCKS_SCHEMA: &str = "door_locks";

/// What kind of lock a door has, and what opens it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub enum DoorLockKind {
    /// Bars stand in the doorway while `until` is false and rise when it
    /// holds. `until` is a condition line in the grammar of a lock wall's
    /// `gated_by` (a bare word is a world flag).
    Bars { until: String },
    /// Two chains in an X with a padlock: a body holding the item `key`
    /// spends one to open it, and it stays open until a reset switch clears
    /// its flag.
    Key {
        key: String,
        /// These trips can pass without opening the lock when they have no
        /// guests and nobody sees them. In a live room they must open it.
        #[serde(default)]
        also: Vec<String>,
    },
}

/// A pack's door locks, by loading zone id.
pub type DoorLockRows = std::collections::BTreeMap<String, DoorLockKind>;

/// Each door-lock row the runtime cannot use, named by its zone and field.
pub fn door_lock_problems(rows: &DoorLockRows) -> Vec<String> {
    let mut problems = Vec::new();
    for (zone, lock) in rows {
        if zone.trim().is_empty() {
            problems.push("a door lock's zone id is empty".to_string());
        }
        match lock {
            DoorLockKind::Bars { until } if until.trim().is_empty() => {
                problems.push(format!("`{zone}.until` is empty: the bars would never rise"));
            }
            DoorLockKind::Key { key, .. } if key.trim().is_empty() => {
                problems.push(format!("`{zone}.key` is empty: no item opens the lock"));
            }
            _ => {}
        }
    }
    problems
}

/// The AUTHORED locks, by loading zone. Not rollback state: a rewind does not
/// change which doors have locks.
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct DoorLockRegistry {
    locks: std::collections::BTreeMap<String, DoorLockKind>,
    /// The zones each content provider stated ([`Self::state`]).
    stated: std::collections::BTreeMap<String, Vec<String>>,
}

impl DoorLockRegistry {
    /// State `provider`'s locks: they replace what it stated before, and a
    /// zone it no longer states loses its lock. The registry remembers which
    /// zones are `provider`'s. A zone another provider's lock holds is
    /// refused, and nothing changes.
    pub fn state(&mut self, provider: &str, rows: &DoorLockRows) -> Result<(), String> {
        let previous = self.stated.get(provider).cloned().unwrap_or_default();
        for zone in rows.keys() {
            if self.locks.contains_key(zone) && !previous.contains(zone) {
                return Err(format!("the door lock on `{zone}` is another provider's"));
            }
        }
        self.locks.retain(|zone, _| !previous.contains(zone));
        for (zone, lock) in rows {
            self.locks.insert(zone.clone(), lock.clone());
        }
        self.stated.insert(provider.to_string(), rows.keys().cloned().collect());
        Ok(())
    }

    /// The lock on `zone_id`, if it has one.
    pub fn lock(&self, zone_id: &str) -> Option<&DoorLockKind> {
        self.locks.get(zone_id)
    }

    /// Every lock, in zone order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &DoorLockKind)> {
        self.locks.iter()
    }

    /// Whether a body can cross `zone_id` now: a zone with no lock always
    /// lets a body through, a locked one only while its lock is fully open,
    /// and any while `bypass` (god mode's "Bypass Door Locks") is on.
    pub fn lets_through(&self, phases: &DoorLockPhases, bypass: bool, zone_id: &str) -> bool {
        bypass || !self.locks.contains_key(zone_id) || phases.is_open(zone_id)
    }
}

super::shutter::shutter_resources! {
    /// Every lock's live phase, by zone. A lock with no entry is shut.
    DoorLockPhases,
    /// The phase changes that live rooms' locks made.
    DoorLockPhasesInRooms
}

impl DoorLockKind {
    /// The condition line that opens this lock. A key lock's is the world
    /// flag its unlocking sets ([`key_lock_open_flag`]), so it stays open
    /// across a save and a load.
    pub fn opens_when(&self, zone_id: &str) -> String {
        match self {
            Self::Bars { until } => until.clone(),
            Self::Key { .. } => format!("world.flag_set {}", key_lock_open_flag(zone_id)),
        }
    }

    /// How long the lock takes: the bars rise and drop, or the chains retract
    /// and the padlock falls. A lock closes again when its condition stops
    /// holding: a key lock whose flag a reset switch cleared puts its chains
    /// back.
    pub const fn times(&self) -> ShutterTimes {
        match self {
            Self::Bars { .. } => ShutterTimes { open_s: 0.6, close_s: 0.35 },
            Self::Key { .. } => ShutterTimes { open_s: 0.9, close_s: 0.35 },
        }
    }
}

/// The world flag that records a key lock as opened.
pub fn key_lock_open_flag(zone_id: &str) -> String {
    format!("door_lock_open.{zone_id}")
}

/// Whether each lock's condition holds this tick, by zone: asked by
/// [`ask_door_lock_conditions`] and read by the phase tick after it. Derived
/// each tick from rollback state (the save and the world), never restored.
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct DoorLockWants {
    pub by_zone: std::collections::BTreeMap<String, bool>,
}

/// Each lock's zone with its question and who asks it (`None` for one that cannot
/// be asked, which keeps the door shut). Derived from the registry and the
/// catalog, and made again when either changes, so it is not rollback state.
#[derive(Default)]
pub struct DoorLockQuestions {
    made_from: Option<(bevy_ecs::change_detection::Tick, bevy_ecs::change_detection::Tick)>,
    by_zone: Vec<(String, Option<(ambition_authored_logic::PreparedCondition, ambition_authored_logic::AuthoredAsk)>)>,
}

/// Ask each lock's condition (the `gated_by` grammar of a lock wall) and
/// publish the answers in [`DoorLockWants`]. Exclusive because a condition is
/// answered from `&World`. A question that cannot be prepared or answered
/// keeps the lock shut, as it keeps a lock wall standing.
pub fn ask_door_lock_conditions(
    world: &mut bevy_ecs::world::World,
    mut questions: bevy_ecs::system::Local<DoorLockQuestions>,
) {
    use ambition_authored_logic::{AuthoredAsk, ConditionCatalog};
    use bevy_ecs::change_detection::DetectChanges as _;
    let Some(locks) = world.get_resource_ref::<DoorLockRegistry>() else { return };
    let Some(catalog) = world.get_resource_ref::<ConditionCatalog>() else { return };
    let made_from = Some((locks.last_changed(), catalog.last_changed()));
    if questions.made_from != made_from {
        questions.made_from = made_from;
        questions.by_zone = locks
            .iter()
            .map(|(zone, lock)| {
                let line = lock.opens_when(zone);
                let question = crate::gated_lock_walls::prepare_authored_gate(&catalog, &line)
                    .map_err(|error| bevy_log::error!("the lock on door `{zone}` cannot ask `{line}`: {error:?}"))
                    .ok();
                (zone.clone(), question.map(|question| (question, AuthoredAsk::new("door_lock", zone.as_str()))))
            })
            .collect();
    }
    let answers: Vec<bool> = questions
        .by_zone
        .iter()
        .map(|(_, question)| {
            question.as_ref().is_some_and(|(question, ask)| {
                let outcome = catalog.ask(world, question, None, ask);
                crate::gated_lock_walls::opens(&outcome)
            })
        })
        .collect();
    let mut wants = world.get_resource_or_insert_with(DoorLockWants::default);
    // Nearly every tick gives the answers of the last one: make no map for it.
    let same = wants.by_zone.len() == answers.len()
        && questions.by_zone.iter().zip(&answers).all(|((zone, _), open)| wants.by_zone.get(zone) == Some(open));
    if !same {
        wants.by_zone = questions.by_zone.iter().map(|(zone, _)| zone.clone()).zip(answers).collect();
    }
}

/// A player pressed Use on a locked door: the crossing refused it, and the
/// game answers (DL3: a held key unlocks a key lock; anything else rattles).
#[derive(bevy_ecs::message::Message, Clone, Debug, PartialEq)]
pub struct DoorLockPressed {
    /// The door's loading zone.
    pub zone: String,
    /// The body that pressed.
    pub body: bevy_ecs::entity::Entity,
    /// Where the press was, for the sound.
    pub at: ambition_platformer2d_core::Vec2,
}

/// Install the door locks' rollback state.
pub fn register_door_lock_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.rollback_resource_clone_checksum::<DoorLockPhases>(
        "ambition_platformer2d_world",
        "resource.door_lock_phases",
        "key-ordered lock phase/elapsed checksum projection",
        |phases| phases.checksum(),
    );
    registrar.rollback_resource_clone_checksum::<DoorLockPhasesInRooms>(
        "ambition_platformer2d_world",
        "resource.door_lock_phases_in_rooms",
        "room-write log of replaced lock phases, write-ordered checksum projection",
        |log| log.checksum(),
    );
    // A press is answered on its own tick; a press of an abandoned future is
    // not answered after a load (the replay presses again).
    registrar.clear_message_on_rollback::<DoorLockPressed>("ambition_platformer2d_world", "message.door_lock_pressed");
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::shutter::ShutterPhase;

    /// A locked door refuses, an open one and an unlocked zone pass, and the
    /// developer bypass passes any.
    #[test]
    fn a_locked_door_refuses_until_it_is_open_or_bypassed() {
        let mut registry = DoorLockRegistry::default();
        let rows: DoorLockRows = ron::from_str(r#"{"cellar_door": Key(key: "cellar_key")}"#).unwrap();
        registry.state("game", &rows).unwrap();
        let mut phases = DoorLockPhases::default();
        let off = false;
        assert!(!registry.lets_through(&phases, off, "cellar_door"));
        assert!(registry.lets_through(&phases, off, "front_door"));
        assert!(registry.lets_through(&phases, true, "cellar_door"));
        *phases.phase_mut("cellar_door") = ShutterPhase::Opening { elapsed: 0.1 };
        assert!(!registry.lets_through(&phases, off, "cellar_door"));
        *phases.phase_mut("cellar_door") = ShutterPhase::Open;
        assert!(registry.lets_through(&phases, off, "cellar_door"));
    }
}
