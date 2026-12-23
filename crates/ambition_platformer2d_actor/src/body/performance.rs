//! Instrument activities use the body's furniture contacts and item custody.

use super::life::{Doing, Life, PLAY};
use super::prop_contacts::PropContacts;
use super::seating::FurniturePlace;
use ambition_combat::hand::RepertoireQuery;
use ambition_held_items::{GroundItem, HeldMaterialBasis, ItemCustody, ItemReleaseWorld};
use ambition_platformer2d_core as ae;
use ae::AabbExt;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::rooms::RoomSpec;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

#[derive(Clone, Debug)]
pub enum Instrument {
    /// The prop supplies the seat, floor, and playing contacts. If it also
    /// supplies `contact:hands`, the player slides along the seat until the
    /// near hand is over that point.
    Seated { row: String, prop_row: Option<String> },
    /// The actor takes the item at its named station.
    Portable { item: String, row: String },
}

pub(crate) fn seated_place(contacts: &PropContacts, room: &RoomSpec, slot: &str) -> Option<FurniturePlace> {
    let prop = contacts.named(room, slot)?;
    let floor = prop.point("contact:approach")?;
    let contact = prop.point("contact:seat")?;
    let focus = prop.point("contact:play")?;
    (contact.y < floor.y && (focus.x - floor.x).abs() > 1.0)
        .then_some(FurniturePlace { floor, contact, focus, hands: prop.point("contact:hands") })
}

/// The occurrence in the actor's hand, and the station that owns its claim.
#[derive(Component, Clone, Debug)]
pub struct PlayingItem {
    pub(crate) item: SimId,
    pub(crate) room: LiveRoomInstance,
    pub(crate) slot: String,
    pub(crate) row: String,
    /// The clock when the song began. `None` while the actor carries the item
    /// to its station.
    pub(crate) started: Option<f64>,
}

type InstrumentItems = (
    Entity, &'static SimId, &'static GroundItem, &'static ae::BodyKinematics,
    &'static mut ItemCustody, Option<&'static HeldMaterialBasis>,
);

impl PlayingItem {
    /// The station this body plays at now. `None` while it carries the item
    /// there.
    pub fn playing_at(&self) -> Option<&str> {
        self.started.map(|_| self.slot.as_str())
    }
}

#[derive(SystemParam)]
pub(crate) struct PortableInstruments<'w, 's> {
    hands: Query<'w, 's, RepertoireQuery>,
    items: Query<'w, 's, InstrumentItems>,
    rooms: LiveRooms<'w, 's>,
}

impl PortableInstruments<'_, '_> {
    pub(crate) fn has(&self, body: Entity, item: &SimId) -> bool {
        self.items.iter().any(|(_, key, _, _, custody, _)| key == item && custody.held_by(body))
    }

    /// The floor under a free item in `room`, if `kin` must walk to reach it.
    pub(crate) fn lies_away(
        &self, kin: &ae::BodyKinematics, room: Option<LiveRoomInstance>, item_id: &str,
    ) -> Option<ae::Vec2> {
        let id = SimId::placement(item_id);
        let (_, _, _, item, _, _) = self.items.iter().find(|(item, key, _, _, custody, _)| {
            **key == id && custody.in_world() && self.rooms.of(*item) == room
        })?;
        let (item, body) = (item.aabb(), kin.aabb());
        (item.max.x <= body.min.x || body.max.x <= item.min.x)
            .then(|| ae::Vec2::new((item.min.x + item.max.x) * 0.5, item.max.y))
    }

    pub(crate) fn take(
        &mut self, commands: &mut Commands, body: Entity, kin: &ae::BodyKinematics,
        room: LiveRoomInstance, item_id: &str,
    ) -> Option<SimId> {
        let mut hand = self.hands.get_mut(body).ok()?;
        if hand.held.is_some() {
            return None;
        }
        let id = SimId::placement(item_id);
        let (item, _, ground, item_kin, mut custody, _) = self.items.iter_mut().find(
            |(item, key, _, item_kin, custody, _)| {
                **key == id && custody.in_world() && self.rooms.of(*item) == Some(room)
                    && kin.aabb().strict_intersects(item_kin.aabb())
            },
        )?;
        ambition_held_items::take_ground_item(commands, body, &mut hand, item, ground, item_kin, &mut custody, kin);
        Some(id)
    }
}

/// Put the same object down when an actor stops playing it.
pub(crate) fn release(
    mut commands: Commands,
    mut instruments: PortableInstruments,
    world: ItemReleaseWorld,
    playing: Query<(Entity, &PlayingItem, &ae::BodyKinematics, Option<&Life>)>,
) {
    for (body, playing, kin, life) in &playing {
        let Some((item, _, _, stored, mut custody, basis)) = instruments.items.iter_mut()
            .find(|(_, key, _, _, custody, _)| *key == &playing.item && custody.held_by(body))
        else {
            commands.entity(body).remove::<PlayingItem>();
            continue;
        };
        if instruments.rooms.of(body) == Some(playing.room)
            && life.is_some_and(|life| (matches!(life.doing, Doing::Holding { .. })
                || (playing.started.is_none() && life.doing != Doing::Idle))
                && life.uses_slot(PLAY, &playing.slot))
        {
            continue;
        }
        let Ok(mut hand) = instruments.hands.get_mut(body) else { continue };
        let basis = basis.copied().unwrap_or_default();
        let pos = ae::Vec2::new(kin.pos.x, kin.aabb().max.y - stored.size().y * 0.5 - 1.0);
        let put_down = [pos, kin.pos].into_iter().any(|pos| {
            ambition_held_items::put_down(&mut commands, item, stored, &mut custody, basis, kin, &world, pos).is_ok()
        });
        if put_down {
            ambition_held_items::empty_hand(&mut commands, body, &mut hand);
            commands.entity(body).remove::<PlayingItem>();
        }
    }
}
