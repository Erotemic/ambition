//! A seat's possession, from the host's control owner to a guest's (HP5,
//! `docs/planning/engine/hosted-prediction-contract.md`).
//!
//! Possession moves a seat from its home body to another body: the host's
//! `PossessionState` records it and projects `DrivingParticipant`. A guest
//! that copied only the projected driver would hold a driver with no
//! possession behind it, and a spawn row that named the current driver built
//! a possessed actor as a home body. So the host sends the decision itself,
//! on the seat's home body ([`SeatPossessionRow`]), and the guest admits it
//! through its own control owner
//! (`ambition_platformer2d_actor::control::authority::admit_possession`). A
//! body's construction stays its spawn row's: a possessed actor is built as
//! the actor it is.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use ambition_characters::control::{DrivingParticipant, PlayerSlot, SlotControls};
use ambition_platformer2d_actor::control::possession::PossessionState;
use ambition_platformer2d_shared_tangle::markers::PlayerEntity;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy_replicon::prelude::*;

/// On a home body: the seat it is home to, the body that seat drives
/// instead (its `SimId`), or `None` while the seat drives its home, and the
/// host tick the assignment took effect on (its dated cut).
#[derive(Component, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatPossessionRow {
    pub seat: u8,
    pub possessed: Option<String>,
    pub since: u64,
}

/// The seat whose home `body` is: the seat that drives it, or the seat whose
/// possession keeps it as its home.
pub(crate) fn home_seat(states: &PossessionState, body: Entity, driver: Option<&DrivingParticipant>) -> Option<PlayerSlot> {
    (0..SlotControls::MAX_SLOTS)
        .map(|slot| PlayerSlot(slot as u8))
        .find(|slot| states.get(*slot).home == Some(body))
        .or(driver.map(|driver| driver.0))
}

/// On the host, before the send: put each home body's seat possession on it.
pub(crate) fn write_seat_possessions(
    mut commands: Commands,
    states: Res<PossessionState>,
    homes: Query<(Entity, Option<&DrivingParticipant>, Option<&SeatPossessionRow>), (With<PlayerEntity>, With<Replicated>)>,
    ids: Query<&SimId>,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let now = tick.map_or(0, |tick| tick.0);
    for (home, driver, written) in &homes {
        let Some(seat) = home_seat(&states, home, driver) else { continue };
        let record = states.get(seat);
        let possessed = record
            .possessed
            .filter(|_| record.home == Some(home))
            .and_then(|target| ids.get(target).ok())
            .map(|id| id.as_str().to_owned());
        // The assignment keeps the tick it took effect on until it changes.
        if written.is_some_and(|written| written.seat == seat.0 && written.possessed == possessed) {
            continue;
        }
        commands.entity(home).insert(SeatPossessionRow { seat: seat.0, possessed, since: now });
    }
}

/// On a guest, after the host's rows: admit each seat's possession through
/// the control owner. It runs each frame, not on a change of the row: a
/// guest's replay restores its seats' possession with its room, and the
/// row is what puts the host's decision back. A seat whose possessed body
/// has not reached this App yet waits for it.
///
/// A predicting guest's own seat is admitted the same way: the guest does
/// not predict a possession or a release
/// ([`ambition_platformer2d_actor::control::possession::PossessionDecidedElsewhere`],
/// [`decide_own_possession_on_the_host`]). Its prediction follows the body
/// the admitted possession gives its seat, from the host's continuation of
/// that body.
pub(crate) fn adopt_seat_possessions(world: &mut World) {
    adopt_seat_possessions_at(world, None);
}

/// [`adopt_seat_possessions`] at a correction's cut, the host tick `cut`. A
/// row whose assignment took effect after the cut is not the host's word
/// for it: the restored record of that tick stands, and the live admission
/// after the replay takes the newer row.
pub(crate) fn adopt_seat_possessions_at(world: &mut World, cut: Option<u64>) {
    let rows: Vec<(Entity, SeatPossessionRow)> = world
        .query_filtered::<(Entity, &SeatPossessionRow), With<Remote>>()
        .iter(world)
        .filter(|(_, row)| cut.is_none_or(|cut| row.since <= cut))
        .map(|(home, row)| (home, row.clone()))
        .collect();
    if rows.is_empty() {
        return;
    }
    let ids: Vec<(Entity, String)> =
        world.query::<(Entity, &SimId)>().iter(world).map(|(body, id)| (body, id.as_str().to_owned())).collect();
    for (home, row) in rows {
        let seat = PlayerSlot(row.seat);
        let possessed = match &row.possessed {
            Some(id) => match ids.iter().find(|(_, known)| known == id) {
                Some((body, _)) => Some(*body),
                None => continue,
            },
            None => None,
        };
        ambition_platformer2d_actor::control::authority::admit_possession(world, seat, home, possessed);
    }
}

/// On a predicting guest: its own seat's possession is the host's decision.
/// Predicting it gave the guest a possession the host did not yet hold: the
/// host's row of the former assignment put it back a frame later, and a
/// predicted release left a correction it could not replay.
pub(crate) fn decide_own_possession_on_the_host(
    mut commands: Commands,
    predicts: Option<Res<crate::PredictsOwnBody>>,
    seat: Option<Res<crate::LocalSeat>>,
    decided: Option<Res<ambition_platformer2d_actor::control::possession::PossessionDecidedElsewhere>>,
) {
    use ambition_platformer2d_actor::control::possession::PossessionDecidedElsewhere;
    let wanted = PossessionDecidedElsewhere(
        seat.filter(|_| predicts.is_some()).map(|seat| seat.0).into_iter().collect(),
    );
    if decided.as_deref() != Some(&wanted) {
        commands.insert_resource(wanted);
    }
}
