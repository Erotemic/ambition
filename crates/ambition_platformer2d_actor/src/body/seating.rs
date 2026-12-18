//! Seat use for a driven body or a body that follows a routine.

use super::life::{Life, LifeBook, place_named};
use super::prop_contacts::{PropContacts, face_point, in_reach};
use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_characters::control::{ActingParticipant, DrivingParticipant};
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_interaction::{InteractOperation, InteractSelected, InteractSelection, SeatOffer, SeatOffers};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomSpec};
use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

const TRANSITION: f32 = 0.6;

#[derive(QueryData)]
pub(crate) struct SeatBody {
    kin: &'static ae::BodyKinematics,
    ground: &'static ae::BodyGroundState,
    health: &'static BodyHealth,
    combat: Option<&'static BodyCombat>,
    disposition: Option<&'static ActorDisposition>,
    frame: Option<&'static ResolvedMotionFrame>,
    driven: Has<DrivingParticipant>,
}

impl SeatBodyItem<'_, '_> {
    pub(crate) fn feet(&self) -> Option<ae::Vec2> {
        let down = self.frame.map_or(ae::Vec2::Y, ResolvedMotionFrame::down);
        // These slots have a horizontal seat and a floor point below it.
        (down.abs_diff_eq(ae::Vec2::Y, 0.001)
            && self.ground.on_ground && self.health.alive()
            && !self.combat.is_some_and(BodyCombat::is_knocked)
            && !self.disposition.is_some_and(|disposition| disposition.is_hostile()))
            .then(|| ae::Vec2::new(self.kin.pos.x, self.kin.aabb().max.y))
    }

    pub(crate) fn still(&self) -> bool {
        self.kin.vel.length_squared() <= 1.0
    }

    pub(crate) fn routine_ready(&self) -> Option<(ae::Vec2, bool)> {
        if self.driven {
            return None;
        }
        Some((self.feet()?, self.still()))
    }
}

/// A body that occupies a seat. Keep the claim until it stands or leaves.
///
/// A seated body carries [`VoiceHeld`](super::actors::VoiceHeld) for the
/// scenes at its table (`gathering::hold_voices`).
#[derive(Component, Clone, Debug, PartialEq)]
#[require(super::actors::VoiceHeld)]
pub struct ChairUse {
    pub(crate) room: LiveRoomInstance,
    pub(crate) slot: String,
    floor: ae::Vec2,
    contact: ae::Vec2,
    elapsed: f32,
    remaining: Option<f32>,
    routine: bool,
    gesture: Option<SeatedGesture>,
}

#[derive(Clone, Debug, PartialEq)]
struct SeatedGesture {
    row: String,
    elapsed: f32,
    length: f32,
}

impl ChairUse {
    pub(crate) fn complete(&self) -> bool {
        self.remaining.is_some_and(|left| left <= 0.0)
    }

    pub(crate) fn pose<'a>(&self, row: &'a str) -> (&'a str, f32, bool) {
        if self.elapsed < TRANSITION {
            ("chair_sit_down", self.elapsed, false)
        } else if let Some(left) = self.remaining.filter(|left| *left <= TRANSITION) {
            ("chair_stand_up", TRANSITION - left, false)
        } else {
            (row, self.elapsed - TRANSITION, true)
        }
    }

    pub(crate) fn settled_for(&self) -> Option<f32> {
        (self.elapsed >= TRANSITION && self.remaining.is_none_or(|left| left > TRANSITION))
            .then_some(self.elapsed - TRANSITION)
    }

    pub(crate) fn gesture(&self) -> Option<(&str, f32)> {
        self.settled_for()?;
        let gesture = self.gesture.as_ref()?;
        Some((&gesture.row, gesture.elapsed))
    }

    pub(crate) fn start_gesture(&mut self, row: &str, length: f32) {
        self.gesture = Some(SeatedGesture { row: row.to_owned(), elapsed: 0.0, length });
    }

    pub(crate) fn align(&self, body_contact: ae::Vec2) -> ae::Vec2 {
        let entry = (self.elapsed / TRANSITION).min(1.0);
        let exit = self.remaining.map_or(1.0, |left| (left / TRANSITION).min(1.0));
        let weight = entry.min(exit);
        (self.contact - body_contact) * (weight * weight * (3.0 - 2.0 * weight))
    }

    pub(crate) fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }
}

pub(crate) struct SeatPlace {
    pub(crate) floor: ae::Vec2,
    contact: ae::Vec2,
    focus: ae::Vec2,
}

pub(crate) fn seat_place(contacts: &PropContacts, room: &RoomSpec, slot: &str, focus: &str) -> Option<SeatPlace> {
    let prop = contacts.named(room, slot)?;
    let floor = prop.point("contact:approach")?;
    let contact = prop.point("contact:seat")?;
    (contact.y < floor.y).then_some(SeatPlace { floor, contact, focus: place_named(room, focus, floor)? })
}

pub(crate) fn begin(
    commands: &mut Commands, body: Entity, room: LiveRoomInstance, slot: &str,
    SeatPlace { floor, contact, focus }: SeatPlace, duration: Option<f32>,
) {
    let chair = ChairUse {
        room, slot: slot.to_owned(), floor, contact, elapsed: 0.0,
        remaining: duration.map(|duration| duration.max(2.0 * TRANSITION)),
        routine: duration.is_some(),
        gesture: None,
    };
    commands.entity(body).insert(chair);
    face_point(commands, body, floor, focus);
}

pub(crate) fn advance(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    rooms: LiveRooms,
    mut bodies: Query<(Entity, Option<SeatBody>, Option<&Life>, &mut ChairUse)>,
) {
    let dt = time.sim_dt();
    for (entity, body, life, mut chair) in &mut bodies {
        let seated = body.is_some_and(|body| {
            body.still()
                && (!chair.routine || life.is_some_and(|life| life.doing == super::life::Doing::Sitting))
                && body.driven != chair.routine
                && body.feet().is_some_and(|feet| in_reach(feet, chair.floor))
        });
        if !seated || rooms.of(entity) != Some(chair.room) {
            commands.entity(entity).remove::<ChairUse>();
            continue;
        }
        if dt <= 0.0 {
            continue;
        }
        chair.elapsed += dt;
        if let Some(gesture) = &mut chair.gesture {
            gesture.elapsed += dt;
            if gesture.elapsed >= gesture.length {
                chair.gesture = None;
            }
        }
        if let Some(left) = &mut chair.remaining {
            *left = (*left - dt).max(0.0);
        }
        if chair.complete() && !chair.routine {
            commands.entity(entity).remove::<ChairUse>();
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
/// Seat candidates for the same cut that selects the other Interact uses
/// (published as [`SeatOffers`] by [`offer_seats`]).
pub struct SeatOptions<'w, 's> {
    book: Option<Res<'w, LifeBook>>,
    /// `Option`: the selection that holds this param runs where no session
    /// is live too, and a missing session would skip it whole.
    rooms: Option<LiveRoomSpecs<'w, 's>>,
    bodies: Query<'w, 's, (SeatBody, &'static CharacterForm)>,
    chairs: Query<'w, 's, (Entity, &'static ChairUse)>,
    lives: Query<'w, 's, (Entity, &'static Life)>,
    contacts: PropContacts<'w>,
    landmarks: Option<ambition_combat::body_landmarks::BodyLandmarks<'w, 's>>,
}

impl SeatOptions<'_, '_> {
    pub(crate) fn seated(&self, body: Entity) -> bool {
        self.chairs.contains(body)
    }

    pub(crate) fn selection(&self, body: Entity) -> Option<InteractSelected> {
        let (_, chair) = self.chairs.get(body).ok()?;
        (chair.elapsed >= TRANSITION && chair.remaining.is_none()).then_some(InteractSelected {
            operation: InteractOperation::Stand,
            target: None,
        })
    }

    fn on_offer(&self, body: Entity) -> Option<(&BTreeMap<String, String>, &RoomSpec, LiveRoomInstance, ae::Vec2)> {
        let book = self.book.as_deref()?;
        let rooms = self.rooms.as_ref()?;
        let room = rooms.spec_of(body)?;
        let slots = book.seats.get(&room.id)?;
        let (at, character) = self.bodies.get(body).ok()?;
        if !at.driven || !at.still() {
            return None;
        }
        seat_contact(self.landmarks.as_ref()?, body, book.seated_rows.get(character.id())?)?;
        Some((slots, room, rooms.live().of(body)?, at.feet()?))
    }

    pub(crate) fn nearest(&self, body: Entity) -> Option<InteractSelected> {
        let (slots, room, live, feet) = self.on_offer(body)?;
        let (index, _) = slots.iter().enumerate()
            .filter_map(|(index, (slot, focus))| {
                let floor = seat_place(&self.contacts, room, slot, focus)?.floor;
                (in_reach(feet, floor) && !self.taken(live, slot))
                    .then_some((index, feet.distance_squared(floor)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some(InteractSelected { operation: InteractOperation::Sit(index), target: None })
    }

    fn taken(&self, room: LiveRoomInstance, slot: &str) -> bool {
        self.chairs.iter().any(|(_, chair)| chair.room == room && chair.slot == slot)
            || self.lives.iter().any(|(body, life)| {
                life.claim.as_deref() == Some(slot)
                    && self.rooms.as_ref().is_some_and(|rooms| rooms.live().of(body) == Some(room))
            })
    }
}

/// Offer each body what the seats have for it this tick ([`SeatOffers`]):
/// a seated body its stand, a driven body the nearest free seat in reach.
///
/// It runs in `PlayerInput` after the input commit and just before the
/// Interact selection reads it. The selection asks only for driven bodies and
/// the controlled subject, and a body that is neither seated nor driven is
/// offered no seat, so the offers it reads are the ones it computed itself
/// before.
pub(crate) fn offer_seats(
    seats: SeatOptions,
    chairs: Query<Entity, With<ChairUse>>,
    driven: Query<Entity, With<DrivingParticipant>>,
    mut offers: ResMut<SeatOffers>,
) {
    let mut now: std::collections::HashMap<Entity, SeatOffer> =
        chairs.iter().map(|body| (body, SeatOffer::Seated(seats.selection(body)))).collect();
    for body in &driven {
        if !now.contains_key(&body) {
            if let Some(sit) = seats.nearest(body) {
                now.insert(body, SeatOffer::Sit(sit));
            }
        }
    }
    if offers.0 != now {
        offers.0 = now;
    }
}

pub(crate) fn press(
    mut commands: Commands,
    selection: Option<Res<InteractSelection>>,
    mut acting: ActingParticipant,
    mut queries: ParamSet<(SeatOptions, Query<&mut ChairUse>)>,
    driven: Query<(Entity, &DrivingParticipant)>,
) {
    let Some(selection) = selection else { return };
    let mut order: Vec<_> = driven.iter().map(|(body, driver)| (driver.0.0, body)).collect();
    order.sort_unstable();
    let mut claimed = BTreeSet::new();
    for (_, body) in order {
        if !acting.buffered_interact(body) {
            continue;
        }
        match selection.of(body).map(|selected| selected.operation) {
            Some(InteractOperation::Stand) => {
                let mut chairs = queries.p1();
                let Ok(mut chair) = chairs.get_mut(body) else { continue };
                if chair.elapsed < TRANSITION || chair.remaining.is_some() {
                    continue;
                }
                chair.remaining = Some(TRANSITION);
            }
            Some(InteractOperation::Sit(index)) => {
                let options = queries.p0();
                if options.seated(body) {
                    continue;
                }
                let Some((slots, room, live, feet)) = options.on_offer(body) else { continue };
                let Some((slot, focus)) = slots.iter().nth(index) else { continue };
                let Some(points) = seat_place(&options.contacts, room, slot, focus) else { continue };
                if !in_reach(feet, points.floor) || options.taken(live, slot) || !claimed.insert((live, slot.clone())) {
                    continue;
                }
                begin(&mut commands, body, live, slot, points, None);
            }
            _ => continue,
        }
        acting.consume_interact(body);
    }
}

pub(crate) fn seat_contact(
    landmarks: &ambition_combat::body_landmarks::BodyLandmarks,
    body: Entity,
    row: &str,
) -> Option<ae::Vec2> {
    landmarks.in_rig_space(
        body,
        ambition_characters::actor::Landmark::Seat,
        ambition_combat::body_landmarks::LandmarkPose::Row { chain: &[row], elapsed_s: 0.0, looping: true },
    )
}
