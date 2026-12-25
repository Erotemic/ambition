//! The host's admission of each guest seat's prediction subject (HP3,
//! `docs/planning/engine/hosted-prediction-contract.md`).
//!
//! A guest predicts the body its seat drives. Which body that is, and in
//! which room, is the host's decision: a possession, a body given to the
//! seat, a crossing. The host keeps one record per guest seat on its own
//! replicated entity, so the record outlives any body
//! ([`SeatAdmission`]). The segment rises at each break of the subject or
//! its room, and a break is kept (the number does not fall back) until a
//! later one. A guest whose segment changed, or whose own prediction of its
//! subject the host has since contradicted, admits the named subject through
//! its control owner and starts its prediction again from that body.

use bevy::prelude::*;
use bevy_replicon::prelude::*;
use serde::{Deserialize, Serialize};

use ambition_characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_platformer2d_shared_tangle::sim_id::SimId;

use crate::GuestSeat;

/// The host's record of one guest seat: the body it drives (its `SimId`),
/// that body's live room (its ordinal), the host's continuation profile
/// ([`continuation_profile`]: what its continuations mean), the segment
/// (rises at each change of any of these), and the host tick the segment
/// began on.
#[derive(Component, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatAdmission {
    pub seat: u8,
    pub subject: Option<String>,
    pub room: Option<u32>,
    pub profile: Option<u64>,
    pub segment: u64,
    pub since: u64,
}

/// On the host, before the send: keep each guest seat's record.
pub(crate) fn write_seat_admissions(world: &mut World) {
    let Some(tick) = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0) else { return };
    let profile = continuation_profile(world);
    let seats: Vec<PlayerSlot> = world.query::<&GuestSeat>().iter(world).map(|seat| seat.0).collect();
    for seat in seats {
        let mut driven: Vec<(Entity, Option<String>, Option<u32>)> = world
            .query::<(Entity, &DrivingParticipant, Option<&SimId>, Option<&InRoomInstance>)>()
            .iter(world)
            .filter(|(_, driver, ..)| driver.0 == seat)
            .map(|(body, _, id, room)| (body, id.map(|id| id.as_str().to_owned()), room.map(|room| room.0.ordinal())))
            .collect();
        driven.sort_by_key(|(body, ..)| *body);
        let (subject, room) = driven.into_iter().next().map_or((None, None), |(_, id, room)| (id, room));
        let kept = world
            .query::<(Entity, &SeatAdmission)>()
            .iter(world)
            .find(|(_, admission)| admission.seat == seat.0)
            .map(|(record, admission)| (record, admission.clone()));
        match kept {
            Some((record, admission)) => {
                if admission.subject != subject || admission.room != room || admission.profile != profile {
                    let segment = admission.segment + 1;
                    world.entity_mut(record).insert(SeatAdmission { seat: seat.0, subject, room, profile, segment, since: tick });
                }
            }
            None => {
                world.spawn((SeatAdmission { seat: seat.0, subject, room, profile, segment: 1, since: tick }, Replicated));
            }
        }
    }
}

/// What this App's continuations mean: its continuation rows
/// (`RoomSnapshotRows::profile`) and the content its session runs (the
/// prepared content's fingerprint and snapshot schema), which a module or
/// world reload changes. `None` before either is known.
pub(crate) fn continuation_profile(world: &World) -> Option<u64> {
    let rows = world.get_resource::<ambition_platformer2d_runtime::rollback::room_snapshot::RoomSnapshotRows>()?.profile();
    let content = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
        ambition_platformer2d_runtime::content_identity::PreparedContentIdentity,
    >(world)?;
    let mut bytes = rows.to_le_bytes().to_vec();
    bytes.extend_from_slice(content.fingerprint.as_bytes());
    bytes.extend_from_slice(content.snapshot_schema.as_bytes());
    Some(ambition_platformer2d_core::snapshot::checksum_bytes(&bytes))
}

/// On a guest: the host's record of `seat`.
pub(crate) fn admission_of(world: &mut World, seat: PlayerSlot) -> Option<SeatAdmission> {
    world.query::<&SeatAdmission>().iter(world).find(|admission| admission.seat == seat.0).cloned()
}

/// On a guest: make `subject` the body `seat` drives, through the control
/// owner. A possession the host sends for the seat explains it: the seat's
/// home drives the subject, or the subject is the home. Otherwise the seat
/// was given the subject outright.
pub(crate) fn admit_subject(world: &mut World, seat: PlayerSlot, subject: Entity) {
    let rows: Vec<(Entity, crate::SeatPossessionRow)> = world
        .query::<(Entity, &crate::SeatPossessionRow)>()
        .iter(world)
        .filter(|(_, row)| row.seat == seat.0)
        .map(|(home, row)| (home, row.clone()))
        .collect();
    let id = world.get::<SimId>(subject).map(|id| id.as_str().to_owned());
    for (home, row) in rows {
        if home == subject && row.possessed.is_none() {
            ambition_platformer2d_actor::control::authority::admit_possession(world, seat, home, None);
            return;
        }
        if row.possessed.is_some() && row.possessed == id {
            ambition_platformer2d_actor::control::authority::admit_possession(world, seat, home, Some(subject));
            return;
        }
    }
    ambition_platformer2d_actor::control::authority::admit_driver(world, seat, subject);
}

/// On a guest: the body whose `SimId` is `id`.
pub(crate) fn body_named(world: &mut World, id: &str) -> Option<Entity> {
    world.query::<(Entity, &SimId)>().iter(world).find(|(_, known)| known.as_str() == id).map(|(body, _)| body)
}
