//! Instrument activities use the body's furniture contacts and item custody.

mod calls;
pub use calls::{Call, Calls};
pub(crate) use calls::{minute, publish};
use crate::life::{Doing, Life, LifeBook, PLAY};
use ambition_platformer2d_actor::body::prop_contacts::PropContacts;
use ambition_platformer2d_actor::body::attention::Turning;
use crate::seating::{self, FurniturePlace, FurnitureUse, Posture};
use ambition_combat::hand::RepertoireQuery;
use ambition_held_items::{GroundItem, HeldMaterialBasis, ItemCustody, ItemReleaseWorld};
use ambition_platformer2d_core as ae;
use ae::AabbExt;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomSpec};
use ambition_characters::actor::CharacterForm;
use ambition_characters::control::DrivingParticipant;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::collections::BTreeSet;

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
        .then_some(FurniturePlace { floor, contact, focus: Some(focus), hands: prop.point("contact:hands"), turning: Turning::Fixed })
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
        if put_at_the_feet(&mut commands, &world, body, kin, &mut hand, (item, stored, &mut custody, basis)) {
            commands.entity(body).remove::<PlayingItem>();
        }
    }
}

/// Put the item in the hand of `body` on the floor below it.
fn put_at_the_feet(
    commands: &mut Commands, world: &ItemReleaseWorld, body: Entity, kin: &ae::BodyKinematics,
    hand: &mut <RepertoireQuery as bevy::ecs::query::QueryData>::Item<'_, '_>,
    (item, stored, custody, basis): (Entity, &ae::BodyKinematics, &mut ItemCustody, Option<&HeldMaterialBasis>),
) -> bool {
    let basis = basis.copied().unwrap_or_default();
    let pos = ae::Vec2::new(kin.pos.x, kin.aabb().max.y - stored.size().y * 0.5 - 1.0);
    let put_down = [pos, kin.pos].into_iter().any(|pos| {
        ambition_held_items::put_down(commands, item, stored, custody, basis, kin, world, pos).is_ok()
    });
    if put_down {
        ambition_held_items::empty_hand(commands, body, hand);
    }
    put_down
}

/// The instruments that a player can sit in at while a band plays in the
/// room, by the names of their slots. The owner of the stages' songs fills it.
#[derive(Resource, Clone, Debug, Default)]
pub struct SitInSlots(pub BTreeSet<String>);

/// A player's body has this instrument of a stage. The resident who had it
/// gives it up (`life::live_lives`). Two players can have one instrument: the
/// first of them has the seat or the item, and the other stands beside it.
///
/// The owner of the stage's song removes it.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct SittingIn {
    pub(crate) stage: Option<String>,
    pub(crate) room: LiveRoomInstance,
    pub(crate) slot: String,
}

impl SittingIn {
    /// Keep the residents on stage until the song releases this instrument.
    pub fn join_song(&mut self, stage: &str) {
        self.stage = Some(stage.into());
    }

    pub fn slot(&self) -> &str {
        &self.slot
    }

    pub(crate) fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }
}

/// The stage's item is in the hand of a player who sits in.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct BorrowedInstrument(pub(crate) SimId);

/// The floor point where a body plays the instrument.
pub(crate) fn floor_of(contacts: &PropContacts, book: &LifeBook, room: &RoomSpec, slot: &str, feet: ae::Vec2) -> Option<ae::Vec2> {
    match book.instruments.get(slot)? {
        Instrument::Seated { .. } => seated_place(contacts, room, slot).map(|place| place.floor),
        Instrument::Portable { .. } => ambition_platformer2d_actor::body::place::place_named(room, slot, feet),
    }
}

type Sitter = (
    Entity, &'static SimId, Option<&'static SittingIn>, &'static ae::BodyKinematics, &'static CharacterForm,
    Option<&'static mut FurnitureUse>, Option<&'static BorrowedInstrument>,
);

/// Give the player who sits in the seat or the item once the resident has
/// left it, and take it back when the player goes.
pub(crate) fn attend_sitters(
    mut commands: Commands,
    book: Res<LifeBook>,
    rooms: LiveRoomSpecs,
    contacts: PropContacts,
    landmarks: Option<ambition_combat::body_landmarks::BodyLandmarks>,
    mut instruments: PortableInstruments,
    world: ItemReleaseWorld,
    mut bodies: ParamSet<(
        Query<&FurnitureUse>,
        Query<Sitter, (With<DrivingParticipant>, Or<(With<SittingIn>, With<FurnitureUse>)>)>,
        Query<(Entity, &BorrowedInstrument, &ae::BodyKinematics), Without<SittingIn>>,
    )>,
) {
    for (body, BorrowedInstrument(id), kin) in &bodies.p2() {
        let held = instruments.items.iter_mut().find(|(_, key, _, _, custody, _)| *key == id && custody.held_by(body));
        let put_down = match (held, instruments.hands.get_mut(body)) {
            (Some((item, _, _, stored, mut custody, basis)), Ok(mut hand)) => {
                put_at_the_feet(&mut commands, &world, body, kin, &mut hand, (item, stored, &mut custody, basis))
            }
            (Some(_), Err(_)) => false,
            (None, _) => true,
        };
        if put_down {
            commands.entity(body).remove::<BorrowedInstrument>();
        }
    }
    let mut taken: BTreeSet<(LiveRoomInstance, String)> =
        bodies.p0().iter().map(|chair| (chair.room, chair.slot.clone())).collect();
    let mut sitters = bodies.p1();
    let mut order: Vec<_> = sitters.iter().map(|(body, id, ..)| (id.clone(), body)).collect();
    order.sort();
    for (_, body) in order {
        let Ok((_, _, sitting, kin, _, chair, borrowed)) = sitters.get_mut(body) else { continue };
        let Some(sitting) = sitting else {
            if let Some(mut chair) = chair.filter(|chair| book.instruments.contains_key(&chair.slot) && !chair.rises()) {
                chair.rise();
            }
            continue;
        };
        let (Some(room), true) = (rooms.spec_of(body), rooms.live().of(body) == Some(sitting.room)) else { continue };
        match book.instruments.get(&sitting.slot) {
            Some(Instrument::Seated { .. }) if chair.is_none() => {
                let supported = landmarks.as_ref()
                    .is_some_and(|landmarks| Posture::Chair.supported(landmarks, body, Posture::Chair.idle()));
                let key = (sitting.room, sitting.slot.clone());
                let place = seated_place(&contacts, room, &sitting.slot).filter(|_| supported && !taken.contains(&key));
                if let Some(place) = place {
                    seating::begin(&mut commands, body, sitting.room, &sitting.slot, Posture::Chair, place, seating::Holder::Player, None, None);
                    taken.insert(key);
                }
            }
            Some(Instrument::Portable { item, .. }) if borrowed.is_none() => {
                if let Some(item) = instruments.take(&mut commands, body, kin, sitting.room, item) {
                    commands.entity(body).insert(BorrowedInstrument(item));
                }
            }
            _ => {}
        }
    }
}
