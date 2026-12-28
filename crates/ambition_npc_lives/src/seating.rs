//! Furniture use for a driven body or a body that follows a routine.

use crate::life::{Life, LifeBook};
use crate::performance::{PlayingItem, SitInSlots, SittingIn, floor_of};
use ambition_platformer2d_actor::body::attention::{Stance, Turning};
use ambition_platformer2d_actor::body::prop_contacts::{PlacedContacts, PropContacts, face_point, in_reach};
use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_characters::control::{ActingParticipant, DrivingParticipant};
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_interaction::{
    AwaitedTalks, InteractOperation, InteractSelected, InteractSelection, SeatChoice, SeatOffer, SeatOffers,
};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomSpec};
use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Posture {
    Chair,
    Bed,
}

impl Posture {
    fn start(self) -> (&'static str, f32) {
        match self {
            Self::Chair => ("chair_sit_down", 0.6),
            Self::Bed => ("sleep_start", 0.66),
        }
    }

    fn end(self) -> (&'static str, f32) {
        match self {
            Self::Chair => ("chair_stand_up", 0.6),
            Self::Bed => ("wake", 0.6),
        }
    }

    /// The row a body holds here. Its art is the fact: no list names who can sit.
    pub(crate) fn idle(self) -> &'static str {
        match self {
            Self::Chair => "chair_sit_idle",
            Self::Bed => "sleep",
        }
    }

    pub(crate) fn supported(
        self, landmarks: &ambition_combat::body_landmarks::BodyLandmarks, body: Entity, idle: &str,
    ) -> bool {
        self.contact(landmarks, body, idle).is_some()
            && (self == Self::Chair || [self.start().0, self.end().0].into_iter()
                .all(|row| self.contact(landmarks, body, row).is_some()))
    }

    pub(crate) fn contact(
        self, landmarks: &ambition_combat::body_landmarks::BodyLandmarks, body: Entity, row: &str,
    ) -> Option<ae::Vec2> {
        let landmark = match self {
            Self::Chair => ambition_characters::actor::Landmark::Seat,
            Self::Bed => ambition_characters::actor::Landmark::Head,
        };
        landmarks.in_rig_space(
            body, landmark,
            ambition_combat::body_landmarks::LandmarkPose::Row { chain: &[row], elapsed_s: 0.0, looping: true },
        )
    }
}

#[derive(QueryData)]
pub(crate) struct FurnitureBody {
    kin: &'static ae::BodyKinematics,
    ground: &'static ae::BodyGroundState,
    health: &'static BodyHealth,
    combat: Option<&'static BodyCombat>,
    disposition: Option<&'static ActorDisposition>,
    frame: Option<&'static ResolvedMotionFrame>,
    driven: Has<DrivingParticipant>,
}

impl FurnitureBodyItem<'_, '_> {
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

    /// Off the floor with nothing wrong: it lands, and then it is ready.
    pub(crate) fn falls(&self) -> bool {
        !self.driven && self.health.alive() && !self.ground.on_ground
    }

    pub(crate) fn routine_ready(&self) -> Option<(ae::Vec2, bool)> {
        if self.driven {
            return None;
        }
        Some((self.feet()?, self.still()))
    }
}

/// A body that occupies furniture. Keep the claim until it stands or leaves.
///
/// A seated body carries [`VoiceHeld`](ambition_platformer2d_actor::body::VoiceHeld) for the
/// scenes at its table (`gathering::hold_voices`).
#[derive(Component, Clone, Debug, PartialEq)]
#[require(ambition_platformer2d_actor::body::VoiceHeld)]
pub struct FurnitureUse {
    pub(crate) room: LiveRoomInstance,
    pub(crate) slot: String,
    pub(crate) posture: Posture,
    floor: ae::Vec2,
    contact: ae::Vec2,
    hands: Option<ae::Vec2>,
    turning: Turning,
    elapsed: f32,
    remaining: Option<f32>,
    routine: bool,
    gesture: Option<SeatedGesture>,
    pub(crate) performance_row: Option<String>,
    woken: Option<Woken>,
}

/// Why a sleeper gets up before its night is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Woken {
    /// The player in this seat pressed to talk. The talk opens when it is up.
    ToTalk(ambition_characters::control::PlayerSlot),
    /// It is up, and the talk was asked for this tick.
    Answered,
    /// The player who woke it was hit, or went into another talk.
    LeftAlone,
}

#[derive(Clone, Debug, PartialEq)]
struct SeatedGesture {
    row: String,
    elapsed: f32,
    length: f32,
}

impl FurnitureUse {
    pub(crate) fn complete(&self) -> bool {
        self.remaining.is_some_and(|left| left <= 0.0)
    }

    /// The body gets up from the seat from now, unless it does already. One
    /// that is halfway down gets up from there.
    pub(crate) fn rise(&mut self) {
        let start = self.posture.start().1;
        let left = self.posture.end().1 * (self.elapsed / start).min(1.0);
        self.elapsed = self.elapsed.max(start);
        self.remaining = Some(self.remaining.map_or(left, |already| already.min(left)));
    }

    /// How this body holds itself for those who talk to it. A body that sits down,
    /// gets up, plays or eats keeps its side.
    pub(crate) fn stance(&self) -> Stance {
        use ambition_sprite_sheet::character::Posture as Held;
        let still = self.settled_for().is_some() && self.performance_row.is_none() && self.gesture.is_none();
        Stance {
            posture: match self.posture {
                Posture::Chair => Held::Seated,
                Posture::Bed => Held::Asleep,
            },
            turning: if still { self.turning } else { Turning::Fixed },
        }
    }

    /// Whether a press woke it. [`wake_to_talk`] ends this use, not the life.
    pub(crate) fn woken(&self) -> bool {
        self.woken.is_some()
    }

    pub(crate) fn rises(&self) -> bool {
        self.remaining.is_some()
    }

    pub(crate) fn pose<'a>(&self, row: &'a str) -> (&'a str, f32, bool) {
        let (start, entry) = self.posture.start();
        let (end, exit) = self.posture.end();
        if self.elapsed < entry {
            (start, self.elapsed, false)
        } else if let Some(left) = self.remaining.filter(|left| *left <= exit) {
            (end, exit - left, false)
        } else {
            (row, self.elapsed - entry, true)
        }
    }

    pub(crate) fn settled_for(&self) -> Option<f32> {
        let entry = self.posture.start().1;
        let exit = self.posture.end().1;
        (self.elapsed >= entry && self.remaining.is_none_or(|left| left > exit)).then_some(self.elapsed - entry)
    }

    /// The instrument this body plays after it sits down.
    pub fn performance(&self) -> Option<(&str, f32)> {
        self.performance_row.as_ref()?;
        Some((&self.slot, self.settled_for()?))
    }

    pub(crate) fn gesture(&self) -> Option<(&str, f32)> {
        self.settled_for()?;
        let gesture = self.gesture.as_ref()?;
        Some((&gesture.row, gesture.elapsed))
    }

    pub(crate) fn start_gesture(&mut self, row: &str, length: f32) {
        self.gesture = Some(SeatedGesture { row: row.to_owned(), elapsed: 0.0, length });
    }

    /// How far along the seat the body sits so that its near hand reaches
    /// the furniture's hand contact in the playing row. The seat keeps its
    /// height, and the body stays on the bench.
    pub(crate) fn slide(
        &self, landmarks: &ambition_combat::body_landmarks::BodyLandmarks, body: Entity, kin: &ae::BodyKinematics,
    ) -> f32 {
        const BENCH_REACH: f32 = 14.0;
        let measured = || {
            let (hands, row) = (self.hands?, self.performance_row.as_deref()?);
            let hand = landmarks.in_rig_space(
                body, ambition_characters::actor::Landmark::HandNear,
                ambition_combat::body_landmarks::LandmarkPose::Row { chain: &[row], elapsed_s: 0.0, looping: true },
            )?;
            let hand = landmarks.place_rig_point(body, hand, kin).ok()?;
            let seat = landmarks.place_rig_point(body, self.posture.contact(landmarks, body, row)?, kin).ok()?;
            Some((hands.x - hand.x) - (self.contact.x - seat.x))
        };
        measured().unwrap_or(0.0).clamp(-BENCH_REACH, BENCH_REACH)
    }

    /// The offset that puts `body_contact` on the seat, `slide` along it.
    pub(crate) fn align(&self, body_contact: ae::Vec2, slide: f32) -> ae::Vec2 {
        let entry = (self.elapsed / self.posture.start().1).min(1.0);
        let exit = self.remaining.map_or(1.0, |left| (left / self.posture.end().1).min(1.0));
        let weight = entry.min(exit);
        (self.contact + ae::Vec2::new(slide, 0.0) - body_contact) * (weight * weight * (3.0 - 2.0 * weight))
    }

    pub(crate) fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }
}

pub(crate) struct FurniturePlace {
    pub(crate) floor: ae::Vec2,
    pub(crate) contact: ae::Vec2,
    /// What the body turns to. `None`: it keeps its facing.
    pub(crate) focus: Option<ae::Vec2>,
    /// Where the near hand works, if the furniture says.
    pub(crate) hands: Option<ae::Vec2>,
    /// Whether the body can turn on it: a stool, and not a chair with a back.
    pub(crate) turning: Turning,
}

/// The most places that one couch has.
const COUCH_SEATS: usize = 8;

/// What a claim of place `seat` of `prop` says: the first is the prop's name
/// ([`prop_slot`]), and the next ones add their number to it.
fn seat_slot(props: &[ambition_platformer2d_world::rooms::PropSpec], prop: &ambition_platformer2d_world::rooms::PropSpec, seat: usize) -> String {
    match seat {
        0 => prop_slot(props, prop).to_owned(),
        _ => format!("{}#{}", prop_slot(props, prop), seat + 1),
    }
}

pub(crate) fn seat_place(contacts: &PropContacts, book: &LifeBook, room: &RoomSpec, slot: &str) -> Option<FurniturePlace> {
    let (name, seat) = match slot.rsplit_once('#') {
        Some((name, number)) => (name, number.parse::<usize>().ok()?.checked_sub(1)?),
        None => (slot, 0),
    };
    let prop = room.props.iter().find(|prop| prop.name == name || prop.id == name)?;
    seat_points(contacts, book, room, prop, seat)
}

/// The table that the book gives this prop: a listed seat has one.
fn table_of<'a>(book: &'a LifeBook, room: &RoomSpec, prop: &ambition_platformer2d_world::rooms::PropSpec) -> Option<&'a String> {
    let slots = book.seats.get(&room.id)?;
    slots.get(&prop.name).or_else(|| slots.get(&prop.id))
}

/// A prop is a seat when its sheet has a seat point, and a couch when it has
/// `seat_2` and more. (An instrument has a point to play at too: it is a place in
/// a band, not a chair.) Its sitter looks at the table that the book gives it, or to
/// the `front` of the chair.
fn seat_points(
    contacts: &PropContacts, book: &LifeBook, room: &RoomSpec, prop: &ambition_platformer2d_world::rooms::PropSpec, seat: usize,
) -> Option<FurniturePlace> {
    // A chair that is put up on a table for the night is no seat.
    if prop.flip_y {
        return None;
    }
    let placed = contacts.placed(prop)?;
    let contact = match seat {
        0 => placed.point("contact:seat")?,
        1..COUCH_SEATS => placed.point(&format!("contact:seat_{}", seat + 1))?,
        _ => return None,
    };
    // A chair with no approach stands on the floor that its box stands on.
    let floor = placed.point("contact:approach").filter(|_| seat == 0)
        .unwrap_or(ae::Vec2::new(contact.x, prop.pos.y + prop.size.y * 0.5));
    if contact.y >= floor.y || placed.point("contact:play").is_some() {
        return None;
    }
    let focus = table_of(book, room, prop)
        .and_then(|table| ambition_platformer2d_actor::body::place::place_named(room, table, floor))
        .or_else(|| placed.point("contact:front"));
    let turning = if placed.point("contact:front").is_some() { Turning::Fixed } else { Turning::Whole };
    Some(FurniturePlace { floor, contact, focus, hands: None, turning })
}

/// How far along the floor from a seat a player can sit down.
const SEAT_REACH: f32 = 20.0;
/// How far a drawing goes down to an unlisted seat, so that no foot goes into the
/// floor, and how low a seat can be to be offered at all.
const SEAT_DROP: f32 = 4.0;
const SEAT_TOO_LOW: f32 = 10.0;

/// A player at `feet` reaches the seat: beside it, and between its height and the
/// floor (a chair can have a ledge on it).
fn seat_in_reach(feet: ae::Vec2, place: &FurniturePlace) -> bool {
    in_reach(feet, place.floor)
        || (feet.x - place.contact.x).abs() <= SEAT_REACH && feet.y >= place.contact.y && feet.y <= place.floor.y + 4.0
}

/// A prop is a bed when its sheet has a pillow, a foot and an approach.
pub(crate) fn bed_place(contacts: &PropContacts, room: &RoomSpec, slot: &str) -> Option<FurniturePlace> {
    bed_points(&contacts.named(room, slot)?)
}

/// What a claim of `bed` (or of a chair) says. A routine claims a bed by its name, and the first
/// prop of that name is its bed ([`PropContacts::named`]), so that bed has the
/// name whoever takes it. Another bed of the same name has its placement id.
fn prop_slot<'a>(props: &'a [ambition_platformer2d_world::rooms::PropSpec], bed: &'a ambition_platformer2d_world::rooms::PropSpec) -> &'a str {
    let named = props.iter().find(|prop| prop.name == bed.name || prop.id == bed.name);
    if named.is_some_and(|prop| prop.id == bed.id) { &bed.name } else { &bed.id }
}

fn bed_points(prop: &PlacedContacts) -> Option<FurniturePlace> {
    let floor = prop.point("contact:approach")?;
    let contact = prop.point("contact:pillow")?;
    let focus = prop.point("contact:foot")?;
    (contact.y < floor.y && (focus.x - floor.x).abs() > 1.0)
        .then_some(FurniturePlace { floor, contact, focus: Some(focus), hands: None, turning: Turning::Fixed })
}

pub(crate) fn begin(
    commands: &mut Commands, body: Entity, room: LiveRoomInstance, slot: &str,
    posture: Posture, FurniturePlace { floor, contact, focus, hands, turning }: FurniturePlace, duration: Option<f32>,
    performance_row: Option<String>,
) {
    let chair = FurnitureUse {
        room, slot: slot.to_owned(), posture, floor, contact, hands, turning, elapsed: 0.0,
        remaining: duration.map(|duration| duration.max(posture.start().1 + posture.end().1)),
        routine: duration.is_some(),
        gesture: None,
        performance_row,
        woken: None,
    };
    commands.entity(body).insert(chair);
    if let Some(focus) = focus {
        // A player sits down from beside the chair: the side is the seat's.
        let from = if posture == Posture::Chair { contact } else { floor };
        face_point(commands, body, from, focus);
    }
}

pub(crate) fn advance(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    rooms: LiveRooms,
    #[cfg(feature = "dialogue")] conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    mut bodies: Query<(Entity, Option<FurnitureBody>, Option<&Life>, &mut FurnitureUse)>,
) {
    #[cfg(feature = "dialogue")]
    let talks = |body| conversation.as_ref().is_some_and(|conversation| conversation.holds(body));
    #[cfg(not(feature = "dialogue"))]
    let talks = |_: Entity| false;
    let dt = time.sim_dt();
    for (entity, body, life, mut chair) in &mut bodies {
        let seated = body.is_some_and(|body| {
            body.still()
                && (!chair.routine || life.is_some_and(|life| life.doing == crate::life::Doing::Sitting))
                && body.driven != chair.routine
                && body.feet().is_some_and(|feet| in_reach(feet, chair.floor))
        });
        if !seated || rooms.of(entity) != Some(chair.room) {
            commands.entity(entity).remove::<FurnitureUse>();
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
        // A body does not get up in the middle of its talk.
        let exit = chair.posture.end().1;
        if let Some(left) = &mut chair.remaining {
            if *left <= exit || *left - dt > exit || !talks(entity) {
                *left = (*left - dt).max(0.0);
            }
        }
        if chair.complete() && !chair.routine {
            commands.entity(entity).remove::<FurnitureUse>();
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
/// Seat candidates for the same cut that selects the other Interact uses
/// (published as [`SeatOffers`] by `offer_seats`).
pub struct SeatOptions<'w, 's> {
    book: Option<Res<'w, LifeBook>>,
    /// `Option`: the selection that holds this param runs where no session
    /// is live too, and a missing session would skip it whole.
    rooms: Option<LiveRoomSpecs<'w, 's>>,
    bodies: Query<'w, 's, (FurnitureBody, &'static CharacterForm)>,
    chairs: Query<'w, 's, (Entity, &'static FurnitureUse)>,
    lives: Query<'w, 's, (Entity, &'static Life)>,
    contacts: PropContacts<'w>,
    landmarks: Option<ambition_combat::body_landmarks::BodyLandmarks<'w, 's>>,
    stages: Option<Res<'w, SitInSlots>>,
    playing: Query<'w, 's, &'static PlayingItem>,
    sitters: Query<'w, 's, &'static SittingIn>,
    posed: Query<'w, 's, (Entity, &'static ae::BodyKinematics), With<ambition_platformer2d_actor::body::direction::Posed>>,
    save: Option<Res<'w, ambition_persistence::save::AmbitionGameSave>>,
}

impl SeatOptions<'_, '_> {
    pub(crate) fn seated(&self, body: Entity) -> bool {
        self.chairs.contains(body)
    }

    pub(crate) fn selection(&self, body: Entity) -> Option<InteractSelected> {
        let (_, chair) = self.chairs.get(body).ok()?;
        (chair.elapsed >= chair.posture.start().1 && chair.remaining.is_none()).then_some(InteractSelected {
            operation: match chair.posture {
                Posture::Chair => InteractOperation::Stand,
                Posture::Bed => InteractOperation::GetUp,
            },
            target: None,
        })
    }

    fn on_offer(&self, body: Entity) -> Option<(&RoomSpec, LiveRoomInstance, ae::Vec2, &str)> {
        let rooms = self.rooms.as_ref()?;
        let room = rooms.spec_of(body)?;
        let (at, character) = self.bodies.get(body).ok()?;
        if !at.driven || !at.still() {
            return None;
        }
        Some((room, rooms.live().of(body)?, at.feet()?, character.id()))
    }

    /// The place that `Sit(index)` or `LieDown(index)` names: the claim and the
    /// points. A chair's index is its prop and its place on it, so each peer and
    /// each replay reads the same one.
    fn slot(&self, room: &RoomSpec, posture: Posture, index: usize) -> Option<(String, FurniturePlace)> {
        let (prop, seat) = match posture {
            Posture::Chair => (room.props.get(index / COUCH_SEATS)?, index % COUCH_SEATS),
            Posture::Bed => (room.props.get(index)?, 0),
        };
        // A prop that is not there now is no seat.
        let flag = |flag: &str| self.save.as_ref().is_some_and(|save| save.data().flag(flag));
        if prop.present_when.as_ref().is_some_and(|condition| !condition.holds(&flag)) {
            return None;
        }
        Some(match posture {
            Posture::Chair => (seat_slot(&room.props, prop, seat), seat_points(&self.contacts, self.book.as_deref()?, room, prop, seat)?),
            Posture::Bed => (prop_slot(&room.props, prop).to_owned(), bed_points(&self.contacts.placed(prop)?)?),
        })
    }

    /// A chair with a table in the book: a place that a routine and a scene own.
    fn listed(&self, room: &RoomSpec, index: usize) -> bool {
        self.book.as_deref().zip(room.props.get(index / COUCH_SEATS)).is_some_and(|(book, prop)| table_of(book, room, prop).is_some())
    }

    /// How far down this body's hips are from the seat where it stands: more than
    /// 0 is a seat that is too low. `None` if the seat is over its head.
    fn drop_to(&self, body: Entity, contact: ae::Vec2) -> Option<f32> {
        let landmarks = self.landmarks.as_ref()?;
        let (at, _) = self.bodies.get(body).ok()?;
        let hips = landmarks.place_rig_point(body, Posture::Chair.contact(landmarks, body, Posture::Chair.idle())?, at.kin).ok()?;
        (contact.y >= at.kin.aabb().min.y).then_some(contact.y - hips.y)
    }

    /// The instrument in reach on a stage where a band plays. A player can
    /// have one that another body has: a resident gives it up, and two
    /// players double it.
    fn instrument(&self, body: Entity) -> Option<InteractSelected> {
        let stages = self.stages.as_deref().filter(|stages| !stages.0.is_empty())?;
        let (room, live, feet, _) = self.on_offer(body)?;
        let book = self.book.as_deref()?;
        let a_band_plays = self.chairs.iter().any(|(_, chair)| chair.room == live && chair.performance_row.is_some())
            || self.playing.iter().any(|item| item.room == live)
            || self.sitters.iter().any(|sitter| sitter.room == live);
        if !a_band_plays {
            return None;
        }
        let index = book.instruments.keys().position(|slot| {
            stages.0.contains(slot)
                && floor_of(&self.contacts, book, room, slot, feet).is_some_and(|floor| in_reach(feet, floor))
        })?;
        Some(InteractSelected { operation: InteractOperation::Play(index), target: None })
    }

    pub(crate) fn nearest(&self, body: Entity) -> Option<SeatOffer> {
        let sit = |selected| SeatOffer::Sit(SeatChoice { selected, unlisted_at: None });
        self.instrument(body).map(sit).or_else(|| self.nearest_seat(body))
    }

    fn nearest_seat(&self, body: Entity) -> Option<SeatOffer> {
        let (room, live, feet, _) = self.on_offer(body)?;
        let landmarks = self.landmarks.as_ref()?;
        // Read the contacts of a prop only if its box is near the body.
        let near: Vec<usize> = room.props.iter().enumerate()
            .filter(|(_, prop)| prop.pos.distance(feet) <= prop.size.length() + SEAT_REACH)
            .map(|(index, _)| index).collect();
        let (posture, index, floor, _) = [Posture::Chair, Posture::Bed].into_iter()
            .filter(|posture| posture.supported(landmarks, body, posture.idle()))
            .flat_map(|posture| near.iter().flat_map(move |&prop| match posture {
                Posture::Chair => prop * COUCH_SEATS..(prop + 1) * COUCH_SEATS,
                Posture::Bed => prop..prop + 1,
            }).map(move |index| (posture, index)))
            .filter_map(|(posture, index)| {
                let (slot, points) = self.slot(room, posture, index)?;
                let fits = match posture {
                    Posture::Bed => in_reach(feet, points.floor),
                    Posture::Chair if self.listed(room, index) => in_reach(feet, points.floor),
                    Posture::Chair => seat_in_reach(feet, &points)
                        && self.drop_to(body, points.contact).is_some_and(|drop| drop <= SEAT_TOO_LOW)
                        && !self.posed_at(live, points.floor),
                };
                let from = if posture == Posture::Chair { points.contact.with_y(feet.y) } else { points.floor };
                (fits && !self.taken(live, &slot)).then_some((posture, index, points.floor, feet.distance_squared(from)))
            })
            .min_by(|a, b| a.3.total_cmp(&b.3))?;
        let operation = match posture {
            Posture::Chair => InteractOperation::Sit(index),
            Posture::Bed => InteractOperation::LieDown(index),
        };
        let unlisted = posture == Posture::Chair && !self.listed(room, index);
        Some(SeatOffer::Sit(SeatChoice {
            selected: InteractSelected { operation, target: None },
            unlisted_at: unlisted.then_some(floor),
        }))
    }

    /// A body that is drawn seated by a pose holds no claim.
    fn posed_at(&self, room: LiveRoomInstance, floor: ae::Vec2) -> bool {
        self.posed.iter().any(|(body, kin)| {
            (kin.pos.x - floor.x).abs() <= 14.0 && (kin.aabb().max.y - floor.y).abs() <= 14.0
                && self.rooms.as_ref().is_some_and(|rooms| rooms.live().of(body) == Some(room))
        })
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
    chairs: Query<Entity, With<FurnitureUse>>,
    driven: Query<Entity, With<DrivingParticipant>>,
    mut offers: ResMut<SeatOffers>,
) {
    let mut now: std::collections::HashMap<Entity, SeatOffer> =
        chairs.iter().map(|body| (body, SeatOffer::Seated(seats.selection(body)))).collect();
    for body in &driven {
        if !now.contains_key(&body) {
            if let Some(sit) = seats.nearest(body) {
                now.insert(body, sit);
            }
        }
    }
    if offers.0 != now {
        offers.0 = now;
    }
}

/// A press to talk to a sleeper wakes it: it gets up, and then the talk opens
/// with no second press ([`AwaitedTalks`]). It does not open when the player is
/// hit, goes out of reach or starts another talk first. Awake with no talk to
/// have, the sleeper plans again, and goes back to bed by its own routine.
///
/// A talk that a scene opens with a sleeper is no press, and leaves it asleep.
pub(crate) fn wake_to_talk(
    mut commands: Commands,
    selection: Option<Res<InteractSelection>>,
    mut awaited: ResMut<AwaitedTalks>,
    mut acting: ActingParticipant,
    #[cfg(feature = "dialogue")] conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    driven: Query<(Entity, &DrivingParticipant, Option<&BodyCombat>)>,
    mut sleepers: Query<(Entity, &mut FurnitureUse, Option<&mut Life>)>,
) {
    #[cfg(feature = "dialogue")]
    let talks = |body| conversation.as_ref().is_some_and(|conversation| conversation.of_body(body).is_some());
    #[cfg(not(feature = "dialogue"))]
    let talks = |_: Entity| false;
    if !awaited.0.is_empty() {
        awaited.0.clear();
    }
    for (sleeper, mut bed, life) in &mut sleepers {
        match bed.woken {
            Some(Woken::ToTalk(slot)) => {
                let talker = driven.iter().find(|(body, seat, combat)| {
                    seat.0 == slot && !combat.is_some_and(BodyCombat::is_knocked) && !talks(*body)
                });
                match talker {
                    None => bed.woken = Some(Woken::LeftAlone),
                    Some((body, ..)) if bed.complete() => {
                        awaited.0.insert(body, sleeper);
                        bed.woken = Some(Woken::Answered);
                    }
                    Some(_) => {}
                }
            }
            Some(Woken::Answered | Woken::LeftAlone) if bed.complete() && !talks(sleeper) => {
                if let Some(mut life) = life {
                    life.wake();
                }
                commands.entity(sleeper).remove::<FurnitureUse>();
            }
            _ => {}
        }
    }
    let Some(selection) = selection else { return };
    for (body, seat, _) in &driven {
        if !acting.buffered_interact(body) {
            continue;
        }
        let talk = selection.of(body).filter(|selected| selected.operation == InteractOperation::Talk).and_then(|selected| selected.target);
        let Some((_, mut bed, _)) = talk.and_then(|sleeper| sleepers.get_mut(sleeper).ok()) else { continue };
        if bed.posture != Posture::Bed || !bed.routine || bed.woken == Some(Woken::Answered) {
            continue;
        }
        bed.rise();
        if !matches!(bed.woken, Some(Woken::ToTalk(_))) {
            bed.woken = Some(Woken::ToTalk(seat.0));
        }
        acting.consume_interact(body);
    }
}

pub(crate) fn press(
    mut commands: Commands,
    selection: Option<Res<InteractSelection>>,
    mut acting: ActingParticipant,
    mut queries: ParamSet<(SeatOptions, Query<&mut FurnitureUse>)>,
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
            Some(InteractOperation::Stand | InteractOperation::GetUp) => {
                let mut chairs = queries.p1();
                let Ok(mut chair) = chairs.get_mut(body) else { continue };
                if chair.elapsed < chair.posture.start().1 || chair.remaining.is_some() {
                    continue;
                }
                chair.remaining = Some(chair.posture.end().1);
            }
            Some(operation @ (InteractOperation::Sit(index) | InteractOperation::LieDown(index))) => {
                let options = queries.p0();
                if options.seated(body) {
                    continue;
                }
                let posture = if matches!(operation, InteractOperation::Sit(_)) { Posture::Chair } else { Posture::Bed };
                let Some((room, live, feet, _)) = options.on_offer(body) else { continue };
                let Some((slot, mut points)) = options.slot(room, posture, index) else { continue };
                let unlisted = posture == Posture::Chair && !options.listed(room, index);
                let reached = in_reach(feet, points.floor) || unlisted && seat_in_reach(feet, &points);
                if !reached || options.taken(live, &slot) || !claimed.insert((live, slot.clone())) {
                    continue;
                }
                if unlisted {
                    // The body does not move: only its drawing goes to the seat.
                    points.floor = feet;
                    let drop = options.drop_to(body, points.contact).unwrap_or(0.0);
                    points.contact.y -= (drop - SEAT_DROP).max(0.0);
                }
                begin(&mut commands, body, live, &slot, posture, points, None, None);
            }
            Some(operation @ InteractOperation::Play(index)) => {
                let options = queries.p0();
                if options.seated(body) || options.sitters.contains(body) || options.instrument(body).map(|now| now.operation) != Some(operation) {
                    continue;
                }
                let Some((_, room, ..)) = options.on_offer(body) else { continue };
                let slot = options.book.as_deref().and_then(|book| book.instruments.keys().nth(index));
                let Some(slot) = slot.cloned() else { continue };
                commands.entity(body).insert(SittingIn { room, slot });
            }
            _ => continue,
        }
        acting.consume_interact(body);
    }
}

#[cfg(test)]
mod bed_tests {
    use super::*;

    /// Each place of a couch is a claim of its own, and its name says which.
    #[test]
    fn two_bodies_share_a_couch() {
        let couch = ambition_platformer2d_world::rooms::PropSpec {
            id: "a".into(), name: "sofa".into(), kind: "sofa".into(), pos: ae::Vec2::ZERO, rotation_radians: 0.0,
            size: ae::Vec2::splat(10.0), flip_x: false, flip_y: false, draw: Default::default(), draw_order: None,
            scenery_depth: None, present_when: None,
        };
        let props = [couch];
        assert_eq!([0, 1, 2].map(|seat| seat_slot(&props, &props[0], seat)), ["sofa", "sofa#2", "sofa#3"]);
    }

    /// A player beside a chair, or on the ledge over its cushion, reaches it. One
    /// a floor below does not.
    #[test]
    fn a_player_reaches_a_seat_from_beside_it() {
        let at = ae::Vec2::new;
        let place = FurniturePlace { floor: at(0.0, 100.0), contact: at(0.0, 80.0), focus: None, hands: None, turning: Turning::Whole };
        assert!(seat_in_reach(at(18.0, 100.0), &place) && seat_in_reach(at(-18.0, 82.0), &place));
        assert!(!seat_in_reach(at(30.0, 100.0), &place) && !seat_in_reach(at(0.0, 140.0), &place) && !seat_in_reach(at(0.0, 60.0), &place));
    }

    /// A resident claims a bed by its name, and lies in the first bed of that
    /// name. A player who takes the same bed makes the same claim, and one who
    /// takes the other makes another.
    #[test]
    fn a_player_claims_a_bed_as_a_resident_does() {
        let bed = |id: &str, name: &str| ambition_platformer2d_world::rooms::PropSpec {
            id: id.into(),
            name: name.into(),
            kind: "bed".into(),
            pos: ae::Vec2::ZERO,
            rotation_radians: 0.0,
            size: ae::Vec2::splat(10.0),
            flip_x: false,
            flip_y: false,
            draw: Default::default(),
            draw_order: None,
            scenery_depth: None,
            present_when: None,
        };
        let beds = [bed("a", "bunk"), bed("b", "bunk"), bed("c", "cot")];
        let claims: Vec<&str> = beds.iter().map(|one| prop_slot(&beds, one)).collect();
        assert_eq!(claims, ["bunk", "b", "cot"]);
    }
}
