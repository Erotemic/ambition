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

/// On a home body: the seat it is home to, and the body that seat drives
/// instead (its `SimId`), or `None` while the seat drives its home.
#[derive(Component, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatPossessionRow {
    pub seat: u8,
    pub possessed: Option<String>,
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
) {
    for (home, driver, written) in &homes {
        let Some(seat) = home_seat(&states, home, driver) else { continue };
        let record = states.get(seat);
        let possessed = record
            .possessed
            .filter(|_| record.home == Some(home))
            .and_then(|target| ids.get(target).ok())
            .map(|id| id.as_str().to_owned());
        let row = SeatPossessionRow { seat: seat.0, possessed };
        if written != Some(&row) {
            commands.entity(home).insert(row);
        }
    }
}

/// On a guest, after the host's rows: admit each seat's possession through
/// the control owner. It runs each frame, not on a change of the row: a
/// guest's replay restores its seats' possession with its room, and the
/// row is what puts the host's decision back. A seat whose possessed body
/// has not reached this App yet waits for it. A predicting guest's own seat
/// (while its prediction is available) is left to its own simulation: it predicts its own possession, and the
/// host's row is older than its prediction (an own-seat transition is not
/// yet admitted at a cut).
pub(crate) fn adopt_seat_possessions(world: &mut World) {
    let predicting = world.contains_resource::<crate::PredictsOwnBody>()
        && !world.get_resource::<crate::prediction::GuestPrediction>().is_some_and(|prediction| prediction.suspended());
    let own = predicting.then(|| world.get_resource::<crate::LocalSeat>().map(|seat| seat.0)).flatten();
    let rows: Vec<(Entity, SeatPossessionRow)> = world
        .query_filtered::<(Entity, &SeatPossessionRow), With<Remote>>()
        .iter(world)
        .map(|(home, row)| (home, row.clone()))
        .collect();
    if rows.is_empty() {
        return;
    }
    let ids: Vec<(Entity, String)> =
        world.query::<(Entity, &SimId)>().iter(world).map(|(body, id)| (body, id.as_str().to_owned())).collect();
    for (home, row) in rows {
        let seat = PlayerSlot(row.seat);
        if Some(seat) == own {
            continue;
        }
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
