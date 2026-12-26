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
    Key { key: String },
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
            DoorLockKind::Key { key } if key.trim().is_empty() => {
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
        bypass || !self.locks.contains_key(zone_id) || phases.phase(zone_id).is_open()
    }
}

/// How far open one lock is. The elapsed time of a moving lock is rollback
/// state, so its animation is a pure function of the simulation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DoorLockPhase {
    /// Shut: the bars are down, or the chains are on.
    #[default]
    Locked,
    /// Opening: the bars rise, or the chains retract and the padlock falls.
    Opening { elapsed: f32 },
    /// Open: the door is used as if it had no lock.
    Open,
    /// Closing: the bars drop again (a key lock never closes).
    Closing { elapsed: f32 },
}

impl DoorLockPhase {
    pub fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }
}

/// Every lock's live phase, by zone. A lock with no entry is `Locked`.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct DoorLockPhases {
    pub phases: std::collections::BTreeMap<String, DoorLockPhase>,
}

impl DoorLockPhases {
    pub fn phase(&self, zone_id: &str) -> DoorLockPhase {
        self.phases.get(zone_id).copied().unwrap_or_default()
    }

    pub fn phase_mut(&mut self, zone_id: &str) -> &mut DoorLockPhase {
        self.phases.entry(zone_id.to_owned()).or_default()
    }
}

/// How long the bars take to rise, and to drop.
pub const BARS_RISE_SECS: f32 = 0.6;
pub const BARS_DROP_SECS: f32 = 0.35;
/// How long a key lock takes to open: the chains retract and the padlock falls.
pub const KEY_LOCK_OPEN_SECS: f32 = 0.9;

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

    fn opening_secs(&self) -> f32 {
        match self {
            Self::Bars { .. } => BARS_RISE_SECS,
            Self::Key { .. } => KEY_LOCK_OPEN_SECS,
        }
    }

    /// A lock closes again when its condition stops holding: bars drop, and
    /// a key lock whose flag a reset switch cleared puts its chains back.
    fn closes(&self) -> bool {
        true
    }
}

/// The world flag that records a key lock as opened.
pub fn key_lock_open_flag(zone_id: &str) -> String {
    format!("door_lock_open.{zone_id}")
}

/// Advance one lock's phase one tick toward `wants_open`. A lock that turns
/// round mid-way starts back from the same point of its animation.
pub fn tick_door_lock_phase(phase: &mut DoorLockPhase, kind: &DoorLockKind, wants_open: bool, dt: f32) {
    let (open_secs, close_secs) = (kind.opening_secs(), BARS_DROP_SECS);
    match phase {
        DoorLockPhase::Locked => {
            if wants_open {
                *phase = DoorLockPhase::Opening { elapsed: 0.0 };
            }
        }
        DoorLockPhase::Opening { elapsed } => {
            *elapsed += dt;
            if !wants_open && kind.closes() {
                let opened = (*elapsed / open_secs).clamp(0.0, 1.0);
                *phase = DoorLockPhase::Closing { elapsed: close_secs * (1.0 - opened) };
            } else if *elapsed >= open_secs {
                *phase = DoorLockPhase::Open;
            }
        }
        DoorLockPhase::Open => {
            if !wants_open && kind.closes() {
                *phase = DoorLockPhase::Closing { elapsed: 0.0 };
            }
        }
        DoorLockPhase::Closing { elapsed } => {
            *elapsed += dt;
            if wants_open {
                let closed = (*elapsed / close_secs).clamp(0.0, 1.0);
                *phase = DoorLockPhase::Opening { elapsed: open_secs * (1.0 - closed) };
            } else if *elapsed >= close_secs {
                *phase = DoorLockPhase::Locked;
            }
        }
    }
}

/// Whether each lock's condition holds this tick, by zone: asked by
/// [`ask_door_lock_conditions`] and read by the phase tick after it. Derived
/// each tick from rollback state (the save and the world), never restored.
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct DoorLockWants {
    pub by_zone: std::collections::BTreeMap<String, bool>,
}

/// Each lock's zone with its question prepared (`None` for one that cannot be
/// asked, which keeps the door shut). Derived from the registry and the
/// catalog, and made again when either changes, so it is not rollback state.
#[derive(Default)]
pub struct DoorLockQuestions {
    made_from: Option<(bevy_ecs::change_detection::Tick, bevy_ecs::change_detection::Tick)>,
    by_zone: Vec<(String, Option<ambition_authored_logic::PreparedCondition>)>,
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
                (zone.clone(), question)
            })
            .collect();
    }
    let answers: Vec<bool> = questions
        .by_zone
        .iter()
        .map(|(zone, question)| {
            question.as_ref().is_some_and(|question| {
                let outcome = catalog.ask(world, question, None, &AuthoredAsk::new("door_lock", zone.clone()));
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

/// The phase changes live rooms' locks made, each with the phase it replaced,
/// so a rewound room puts its locks back (ISL-2d), as
/// [`super::GatePortalPhasesInRooms`] does for portals.
#[derive(Resource, Clone, Debug, Default)]
pub struct DoorLockPhasesInRooms {
    writes: Vec<(ambition_platformer2d_shared_tangle::lifecycle::RoomWrite, String, Option<DoorLockPhase>)>,
}

impl DoorLockPhasesInRooms {
    /// `zone_id`'s phase changed from `replaced` (`None`: it had none) on
    /// `written`.
    pub fn record(
        &mut self,
        written: ambition_platformer2d_shared_tangle::lifecycle::RoomWrite,
        zone_id: &str,
        replaced: Option<DoorLockPhase>,
    ) {
        self.writes.retain(|(write, ..)| !write.beyond_the_horizon(written.tick));
        self.writes.push((written, zone_id.to_owned(), replaced));
    }

    /// Entity-free value projection, in write order.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64, put_u8};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.writes.len() as u64);
        for (written, zone_id, replaced) in &self.writes {
            put_u64(&mut bytes, u64::from(written.room.ordinal()));
            put_u64(&mut bytes, written.tick);
            put_str(&mut bytes, zone_id);
            match replaced {
                Some(phase) => put_phase(&mut bytes, phase),
                None => put_u8(&mut bytes, u8::MAX),
            }
        }
        checksum_bytes(&bytes)
    }
}

/// The room retractor: `room` rewinds to `saved_at`, so the phase changes its
/// locks made after that tick are undone, newest first.
pub fn retract_room_door_lock_phases(
    world: &mut bevy_ecs::world::World,
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    saved_at: u64,
) {
    let Some(log) = world.get_resource_mut::<DoorLockPhasesInRooms>() else { return };
    let taken = ambition_platformer2d_shared_tangle::lifecycle::take_rewound(
        log.map_unchanged(|log| &mut log.writes), room, saved_at, |(write, ..)| *write);
    if taken.is_empty() {
        return;
    }
    let Some(mut phases) = world.get_resource_mut::<DoorLockPhases>() else { return };
    for (_, zone_id, replaced) in taken {
        match replaced {
            Some(phase) => {
                phases.phases.insert(zone_id, phase);
            }
            None => {
                phases.phases.remove(&zone_id);
            }
        }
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

/// The value projection behind the `resource.door_lock_phases` rollback
/// registration, in key order.
pub fn door_lock_phases_checksum(phases: &DoorLockPhases) -> u64 {
    use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
    let mut bytes = Vec::new();
    put_u64(&mut bytes, phases.phases.len() as u64);
    for (zone_id, phase) in &phases.phases {
        put_str(&mut bytes, zone_id);
        put_phase(&mut bytes, phase);
    }
    checksum_bytes(&bytes)
}

fn put_phase(bytes: &mut Vec<u8>, phase: &DoorLockPhase) {
    use ambition_platformer2d_core::snapshot::{put_f32, put_u8};
    match phase {
        DoorLockPhase::Locked => put_u8(bytes, 0),
        DoorLockPhase::Opening { elapsed } => {
            put_u8(bytes, 1);
            put_f32(bytes, *elapsed);
        }
        DoorLockPhase::Open => put_u8(bytes, 2),
        DoorLockPhase::Closing { elapsed } => {
            put_u8(bytes, 3);
            put_f32(bytes, *elapsed);
        }
    }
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
        door_lock_phases_checksum,
    );
    registrar.rollback_resource_clone_checksum::<DoorLockPhasesInRooms>(
        "ambition_platformer2d_world",
        "resource.door_lock_phases_in_rooms",
        "room-write log of replaced lock phases, write-ordered checksum projection",
        DoorLockPhasesInRooms::checksum,
    );
    // A press is answered on its own tick; a press of an abandoned future is
    // not answered after a load (the replay presses again).
    registrar.clear_message_on_rollback::<DoorLockPressed>("ambition_platformer2d_world", "message.door_lock_pressed");
}

#[cfg(test)]
mod tests {
    use super::*;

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
        *phases.phase_mut("cellar_door") = DoorLockPhase::Opening { elapsed: 0.1 };
        assert!(!registry.lets_through(&phases, off, "cellar_door"));
        *phases.phase_mut("cellar_door") = DoorLockPhase::Open;
        assert!(registry.lets_through(&phases, off, "cellar_door"));
    }

    /// Bars rise while their condition holds and drop when it stops, from
    /// the point they had reached; a key lock stays open while its flag holds
    /// and closes when a reset clears it.
    #[test]
    fn bars_rise_and_drop_and_a_key_lock_closes_only_when_reset() {
        let bars = DoorLockKind::Bars { until: "lever_pulled".into() };
        let mut phase = DoorLockPhase::Locked;
        // The tick that leaves `Locked` starts the rise at zero.
        tick_door_lock_phase(&mut phase, &bars, true, 0.0);
        tick_door_lock_phase(&mut phase, &bars, true, BARS_RISE_SECS / 2.0);
        tick_door_lock_phase(&mut phase, &bars, false, 0.0);
        assert!(matches!(phase, DoorLockPhase::Closing { elapsed } if (elapsed - BARS_DROP_SECS / 2.0).abs() < 1e-4), "{phase:?}");
        tick_door_lock_phase(&mut phase, &bars, true, BARS_RISE_SECS);
        assert!(matches!(phase, DoorLockPhase::Opening { .. }), "{phase:?}");
        tick_door_lock_phase(&mut phase, &bars, true, BARS_RISE_SECS);
        assert_eq!(phase, DoorLockPhase::Open);

        let key = DoorLockKind::Key { key: "cellar_key".into() };
        let mut phase = DoorLockPhase::Locked;
        tick_door_lock_phase(&mut phase, &key, true, 0.0);
        tick_door_lock_phase(&mut phase, &key, true, KEY_LOCK_OPEN_SECS);
        assert_eq!(phase, DoorLockPhase::Open);
        tick_door_lock_phase(&mut phase, &key, true, 1.0);
        assert_eq!(phase, DoorLockPhase::Open, "it stays open while its flag holds");
        tick_door_lock_phase(&mut phase, &key, false, 0.0);
        tick_door_lock_phase(&mut phase, &key, false, BARS_DROP_SECS);
        assert_eq!(phase, DoorLockPhase::Locked, "a reset locks it again");
    }
}
