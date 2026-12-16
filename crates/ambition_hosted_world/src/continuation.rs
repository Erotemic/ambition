//! The continuation of a guest-driven body (HP2,
//! `docs/planning/engine/hosted-prediction-contract.md`).
//!
//! A guest that predicts its own body must agree with the host about more
//! than its place. An accepted hit that launches nothing still takes health,
//! arms the freeze and gives back a spent air dodge: the body's row (its
//! place, velocity and facing) stays the same while its next steps differ.
//! So the host sends, with each tick it publishes, the body's continuation:
//! the canonical value of every codec row the body carries, except the rows
//! that bind it to its occurrence and its App
//! (`room_snapshot::record_subject_binding`). The guest compares the whole
//! value with its own continuation of that tick, and a correction imports it
//! onto its own body through the rows' codecs.
//!
//! A cloned row is not in it: its value can hold `Entity` handles or
//! authored definitions, which are local to one App. Those rows are the
//! body's construction (its kit, its identity) or are rebuilt from the
//! continuation each tick (its motion facts); `RoomSnapshotRows::held_back`
//! names them for one body.

use bevy::prelude::*;
use bevy_replicon::prelude::Replicated;
use serde::{Deserialize, Serialize};

use ambition_characters::control::DrivingParticipant;
use ambition_platformer2d_runtime::rollback::room_snapshot::{Continuation, ContinuationUnit, RoomSnapshotRows};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot, RoomPace};

use crate::GuestSeat;

/// A guest-driven body's continuation at the end of a host tick.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyContinuation {
    /// The host tick it was taken at.
    pub tick: u64,
    /// Its place in the host's publications of this body (HP3): it rises
    /// with each publication that differs from the one before. A host that
    /// rewinds after a late input can publish a second continuation at a
    /// tick it already published, with no new tick between; the revision,
    /// not the tick, tells the guest that it is newer.
    pub revision: u64,
    /// Each row's key (`room_snapshot::row_key`) and canonical value.
    pub rows: Vec<(u64, Vec<u8>)>,
    /// The environment its motion reads, at the same cut: the rows of its
    /// room's root that their owners declare a body's environment
    /// (`declare_body_environment`), such as the moving platforms (HP4).
    pub environment: Vec<(u64, Vec<u8>)>,
    /// The pace of its room at the same cut, in the meaning that does not
    /// depend on how many rooms the host holds (HP4's clock law).
    pub pace: Option<RoomPaceRow>,
    /// Which cloned rows the body carries (`RoomSnapshotRows::construction`):
    /// a capability outside the rows, such as a marker the host's body gained.
    /// A guest whose own body differs here does not predict it (HP3).
    pub construction: u64,
}

impl BodyContinuation {
    pub fn continuation(&self) -> Continuation {
        Continuation { rows: self.rows.clone() }
    }

    pub fn environment(&self) -> Environment {
        Environment { rows: Continuation { rows: self.environment.clone() }, pace: self.pace }
    }
}

/// A room's pace on the wire
/// (`ambition_platformer2d_shared_tangle::lifecycle::effective_room_pace`):
/// the tick its hold ends on, and the bits of its clock scale and of the
/// scale it eases to (`effective_room_pace_target`), so a guest eases a ramp
/// as the host does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPaceRow {
    pub held_until: u64,
    pub clock_scale: u32,
    pub target: u32,
}

impl RoomPaceRow {
    fn of(pace: RoomPace, target: f32) -> Self {
        Self { held_until: pace.held_until, clock_scale: pace.clock_scale.to_bits(), target: target.to_bits() }
    }

    fn pace(self) -> RoomPace {
        RoomPace { held_until: self.held_until, clock_scale: f32::from_bits(self.clock_scale) }
    }

    fn target(self) -> f32 {
        f32::from_bits(self.target)
    }
}

/// What a body's motion reads from its room, at one cut: the root's rows
/// that their owners declare a body's environment, and the room's pace.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    pub rows: Continuation,
    pub pace: Option<RoomPaceRow>,
}

impl Environment {
    /// The first part that differs from `other`, by the row's name.
    pub(crate) fn differing_row(&self, rows: &RoomSnapshotRows, other: &Self) -> Option<&'static str> {
        rows.differing_row(&self.rows, &other.rows).or_else(|| (self.pace != other.pace).then_some("room.pace"))
    }

    /// Whether this App can import it.
    pub(crate) fn admits(&self, world: &World, rows: &RoomSnapshotRows) -> bool {
        rows.admits_as(ContinuationUnit::Environment, world, &self.rows).is_ok()
    }

    /// Put it on the room's root `root`: the rows through their codecs and
    /// the pace through the time owner. Call [`Self::admits`] first.
    pub(crate) fn import(&self, world: &mut World, rows: &RoomSnapshotRows, root: Entity) -> bool {
        let imported = rows.import_as(ContinuationUnit::Environment, world, root, &self.rows).is_ok();
        if let Some(pace) = self.pace {
            ambition_platformer2d_shared_tangle::lifecycle::admit_room_pace(world, root, pace.pace(), pace.target());
        }
        imported
    }
}

/// The root of the live room `room`.
pub(crate) fn room_root(world: &mut World, room: LiveRoomInstance) -> Option<Entity> {
    world
        .query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>()
        .iter(world)
        .find(|(_, at)| **at == room)
        .map(|(root, _)| root)
}

/// The environment of the room `body` is in (empty when it is in none).
pub(crate) fn environment_of(world: &mut World, rows: &RoomSnapshotRows, body: Entity) -> Environment {
    let root = world.get::<InRoomInstance>(body).map(|room| room.0).and_then(|room| room_root(world, room));
    let Some(root) = root else { return Environment::default() };
    Environment {
        rows: rows.continuation_of(ContinuationUnit::Environment, world, root),
        pace: Some(RoomPaceRow::of(
            ambition_platformer2d_shared_tangle::lifecycle::effective_room_pace(world, root),
            ambition_platformer2d_shared_tangle::lifecycle::effective_room_pace_target(world, root),
        )),
    }
}

/// On a host, after its ticks: put on each body a guest's seat drives its
/// continuation, dated with the tick and numbered as a publication. It runs
/// on every update, so a rewind in an update with no fixed step publishes
/// its revision too.
pub(crate) fn write_body_continuations(world: &mut World) {
    let Some(tick) = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0) else { return };
    let seats: Vec<_> = world.query::<&GuestSeat>().iter(world).map(|seat| seat.0).collect();
    if seats.is_empty() {
        return;
    }
    let bodies: Vec<Entity> = world
        .query_filtered::<(Entity, &DrivingParticipant), With<Replicated>>()
        .iter(world)
        .filter(|(_, driver)| seats.contains(&driver.0))
        .map(|(body, _)| body)
        .collect();
    let Some(rows) = world.remove_resource::<RoomSnapshotRows>() else { return };
    let written: Vec<(Entity, Continuation, Environment, u64)> = bodies
        .into_iter()
        .map(|body| (body, rows.continuation(world, body), environment_of(world, &rows, body), rows.construction(world, body)))
        .collect();
    world.insert_resource(rows);
    for (body, own, environment, construction) in written {
        let (rows, pace, environment) = (own.rows, environment.pace, environment.rows.rows);
        let mut body = world.entity_mut(body);
        match body.get_mut::<BodyContinuation>() {
            Some(mut kept) => {
                if kept.tick != tick || kept.rows != rows || kept.environment != environment || kept.pace != pace
                    || kept.construction != construction
                {
                    let revision = kept.revision + 1;
                    *kept = BodyContinuation { tick, revision, rows, environment, pace, construction };
                }
            }
            None => {
                body.insert(BodyContinuation { tick, revision: 1, rows, environment, pace, construction });
            }
        }
    }
}
