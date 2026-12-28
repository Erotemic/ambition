//! The seat of a body at a table or a stage, which the engine keeps
//! (`ambition_platformer2d::runtime::activity_seat`), and the players of this
//! machine.

use ambition_platformer2d::characters::control::{PlayerSlot, SlotControls};

pub use ambition_platformer2d::runtime::activity_seat::*;

/// The players of this machine: the local player that has the devices and
/// the view, and the seat that drives its body. They differ only on a guest.
pub fn local_players<'a>(
    owners: Option<&'a ambition_platformer2d::rollback::LocalPlayers>,
    guest: Option<&'a GuestPlayer>,
) -> impl Iterator<Item = (PlayerSlot, PlayerSlot)> + 'a {
    let own = guest.is_none().then(|| local_slots(owners).map(|slot| (slot, slot)));
    own.into_iter().flatten().chain(guest.map(|guest| (guest.devices, guest.seat)))
}

/// The players whose view this machine draws: all of them, unless a peer
/// session gives some of them to another machine.
pub fn local_slots(owners: Option<&ambition_platformer2d::rollback::LocalPlayers>) -> impl Iterator<Item = PlayerSlot> + '_ {
    (0..SlotControls::MAX_SLOTS as u8).filter(move |slot| owners.is_none_or(|local| local.0.contains(&usize::from(*slot)))).map(PlayerSlot)
}
