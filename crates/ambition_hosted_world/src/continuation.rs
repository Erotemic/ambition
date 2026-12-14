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
use ambition_platformer2d_runtime::rollback::room_snapshot::{Continuation, RoomSnapshotRows};

use crate::GuestSeat;

/// A guest-driven body's continuation at the end of a host tick.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyContinuation {
    /// The host tick it was taken at.
    pub tick: u64,
    /// Each row's key (`room_snapshot::row_key`) and canonical value.
    pub rows: Vec<(u64, Vec<u8>)>,
}

impl BodyContinuation {
    pub fn continuation(&self) -> Continuation {
        Continuation { rows: self.rows.clone() }
    }
}

/// On a host, after its ticks: put on each body a guest's seat drives its
/// continuation, dated with the tick.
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
    let Some(rows) = world.get_resource::<RoomSnapshotRows>() else { return };
    let written: Vec<(Entity, BodyContinuation)> = bodies
        .into_iter()
        .map(|body| (body, BodyContinuation { tick, rows: rows.continuation(world, body).rows }))
        .collect();
    for (body, continuation) in written {
        let mut body = world.entity_mut(body);
        match body.get_mut::<BodyContinuation>() {
            Some(mut kept) => {
                kept.set_if_neq(continuation);
            }
            None => {
                body.insert(continuation);
            }
        }
    }
}
