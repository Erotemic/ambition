//! Door locks DL3: the answer to a press on a locked door
//! (`docs/planning/engine/door-locks.md`).
//!
//! The crossing (`detect_room_transition_system`) refuses a locked door and
//! reports the press ([`DoorLockPressed`]); this answers it. A key lock whose
//! key the player's bag holds spends one and sets the lock's flag, so the lock
//! opens (its phase follows the flag) and stays open in the save. Anything
//! else rattles.

use ambition_platformer2d_world::rooms::{key_lock_open_flag, DoorLockKind, DoorLockPressed, DoorLockRegistry};
use bevy::prelude::*;

/// Answer each press on a locked door: unlock it with a held key, or rattle.
pub fn answer_door_lock_presses(
    mut presses: ambition_platformer2d_core::replay_messages::ReplayMessageReader<DoorLockPressed>,
    locks: Res<DoorLockRegistry>,
    catalog: ambition_items::ItemCatalogRead,
    mut owned: Option<ResMut<ambition_items::OwnedItems>>,
    mut flags: Option<ResMut<Messages<ambition_combat::events::SetFlagsRequested>>>,
    mut sfx: ambition_sfx::SfxWriter,
    // Where rooms rewind alone, the unlock is its room's act on its tick: the
    // flag is held until that tick is confirmed, and a rewind gives the key
    // back.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    tick: Option<Res<ambition_time::SimTick>>,
    held: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::HeldSaveWrites>>,
    islands: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SimulationIslands>>,
    mut uses: Option<ResMut<ambition_platformer2d_items::narrative::BagUsesInRooms>>,
) {
    use ambition_platformer2d_shared_tangle::lifecycle::{RoomWrite, SaveBit};
    for press in presses.read() {
        let open_flag = SaveBit::Flag(key_lock_open_flag(&press.zone));
        if held.as_ref().is_some_and(|held| held.latest(&open_flag) == Some(true)) {
            // The key turned, and the lock opens when the world takes it.
            continue;
        }
        let written = rooms.of(press.body).zip(tick.as_deref()).map(|(room, tick)| RoomWrite { room, tick: tick.0 });
        let unlocked = match locks.lock(&press.zone) {
            Some(DoorLockKind::Key { key, .. }) => {
                let item = catalog.get().item_by_dialog_id(key);
                match (item, owned.as_deref_mut(), flags.as_deref_mut()) {
                    (Some(item), Some(owned), Some(flags)) if owned.count(item) > 0 => {
                        owned.take(item, 1);
                        if let (Some(written), Some(uses), Some(_)) = (written, uses.as_deref_mut(), islands.as_ref()) {
                            uses.record(written, item);
                        }
                        flags.write(ambition_combat::events::SetFlagsRequested {
                            reply: None,
                            changes: vec![(key_lock_open_flag(&press.zone), true)],
                            written,
                        });
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        sfx.write(ambition_sfx::SfxMessage::Play {
            id: if unlocked { ambition_sfx::ids::WORLD_LOCK_OPEN } else { ambition_sfx::ids::WORLD_DOOR_LOCKED_RATTLE },
            emitter: press.at.into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_items::OwnedItems;

    /// A press on a key lock spends one held key and sets the lock's flag; a
    /// second press, with no key left, only rattles.
    #[test]
    fn a_held_key_unlocks_a_key_lock_once() {
        let catalog = ambition_items::test_item_catalog().clone();
        let key = catalog.item_by_dialog_id("barrowwardkey").expect("the Bronze Ward Key is in the catalog");
        let mut app = App::new();
        let mut locks = DoorLockRegistry::default();
        let rows: ambition_platformer2d_world::rooms::DoorLockRows =
            [("barrow_door".to_string(), DoorLockKind::Key { key: "barrowwardkey".into(), also: vec![] })].into();
        locks.state("game", &rows).unwrap();
        let mut owned = OwnedItems::default();
        owned.grant(&catalog, key, 1);
        app.insert_resource(locks)
            .insert_resource(catalog)
            .insert_resource(owned)
            .add_message::<DoorLockPressed>()
            .add_message::<ambition_combat::events::SetFlagsRequested>()
            .add_message::<ambition_sfx::OwnedSfxMessage>()
            .add_systems(Update, answer_door_lock_presses);
        let press = || DoorLockPressed { zone: "barrow_door".into(), body: Entity::PLACEHOLDER, at: Vec2::ZERO };
        let sounds = |app: &App| -> Vec<ambition_sfx::SfxId> {
            let messages = app.world().resource::<Messages<ambition_sfx::OwnedSfxMessage>>();
            messages.iter_current_update_messages().map(|message| match message.request {
                ambition_sfx::SfxMessage::Play { id, .. } => id,
                _ => unreachable!("only plays are written"),
            }).collect()
        };

        app.world_mut().write_message(press());
        app.update();
        assert_eq!(app.world().resource::<OwnedItems>().count(key), 0, "the key is spent");
        let flags: Vec<_> = app.world().resource::<Messages<ambition_combat::events::SetFlagsRequested>>()
            .iter_current_update_messages().flat_map(|request| request.changes.clone()).collect();
        assert_eq!(flags, vec![(key_lock_open_flag("barrow_door"), true)]);
        assert_eq!(sounds(&app), vec![ambition_sfx::ids::WORLD_LOCK_OPEN]);

        app.world_mut().write_message(press());
        app.update();
        assert_eq!(sounds(&app), vec![ambition_sfx::ids::WORLD_DOOR_LOCKED_RATTLE], "no key left: the press rattles");
    }
}
