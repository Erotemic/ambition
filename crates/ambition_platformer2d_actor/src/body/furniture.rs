//! A body on a chair, on a couch or in a bed.
//!
//! A prop is a seat when its sheet has a seat point, and a body can sit when its own
//! sheet has the rows and the landmark: no list names a chair or a person. A driven body
//! takes a free seat with Interact ([`offer_seats`], [`press`]). A routine seats its
//! body itself ([`begin`]) and tells what it keeps in [`ListedSeats`].

use super::attention::{Attention, Stance, Turning};
use super::direction::{pin_pose, PinnedPose, Posed, ACTIVITY_ROW_WRITER, SEAT_ROW_WRITER};
use super::prop_contacts::{PlacedContacts, PropContacts, face_point, in_reach};
use ambition_characters::actor::{BodyCombat, BodyHealth, CharacterForm};
use ambition_characters::control::{ActingParticipant, DrivingParticipant};
use ambition_combat::components::ActorDisposition;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_interaction::{
    InteractOperation, InteractSelected, InteractSelection, SeatChoice, SeatOffer, SeatOffers,
};
use ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomSpec};
use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use ambition_sprite_sheet::character::PinnedRow;
use std::collections::{BTreeMap, BTreeSet};

/// How furniture holds a body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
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
    pub fn idle(self) -> &'static str {
        match self {
            Self::Chair => "chair_sit_idle",
            Self::Bed => "sleep",
        }
    }

    pub fn supported(
        self, landmarks: &ambition_combat::body_landmarks::BodyLandmarks, body: Entity, idle: &str,
    ) -> bool {
        self.contact(landmarks, body, idle).is_some()
            && (self == Self::Chair || [self.start().0, self.end().0].into_iter()
                .all(|row| self.contact(landmarks, body, row).is_some()))
    }

    pub fn contact(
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
pub struct FurnitureBody {
    kin: &'static ae::BodyKinematics,
    ground: &'static ae::BodyGroundState,
    health: &'static BodyHealth,
    combat: Option<&'static BodyCombat>,
    disposition: Option<&'static ActorDisposition>,
    frame: Option<&'static ResolvedMotionFrame>,
    driven: Has<DrivingParticipant>,
}

impl FurnitureBodyItem<'_, '_> {
    pub fn feet(&self) -> Option<ae::Vec2> {
        let down = self.frame.map_or(ae::Vec2::Y, ResolvedMotionFrame::down);
        // These slots have a horizontal seat and a floor point below it.
        (down.abs_diff_eq(ae::Vec2::Y, 0.001)
            && self.ground.on_ground && self.health.alive()
            && !self.combat.is_some_and(BodyCombat::is_knocked)
            && !self.disposition.is_some_and(|disposition| disposition.is_hostile()))
            .then(|| ae::Vec2::new(self.kin.pos.x, self.kin.aabb().max.y))
    }

    pub fn still(&self) -> bool {
        self.kin.vel.length_squared() <= 1.0
    }

    /// Off the floor with nothing wrong: it lands, and then it is ready.
    pub fn falls(&self) -> bool {
        !self.driven && self.health.alive() && !self.ground.on_ground
    }

    pub fn routine_ready(&self) -> Option<(ae::Vec2, bool)> {
        if self.driven {
            return None;
        }
        Some((self.feet()?, self.still()))
    }
}

/// A body that occupies furniture. Keep the claim until it stands or leaves.
///
/// A seated body carries [`VoiceHeld`](super::VoiceHeld) for the
/// scenes at its table.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(super::VoiceHeld)]
pub struct FurnitureUse {
    pub room: LiveRoomInstance,
    pub slot: String,
    pub posture: Posture,
    floor: ae::Vec2,
    contact: ae::Vec2,
    hands: Option<ae::Vec2>,
    turning: Turning,
    elapsed: f32,
    remaining: Option<f32>,
    holder: Holder,
    gesture: Option<SeatedGesture>,
    pub performance_row: Option<String>,
    /// Why it gets up before its routine says. The routine writes it.
    pub woken: Option<Woken>,
}

/// Who ends the use of a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// The player who sits there.
    Player,
    /// The routine that seated the body. It takes [`FurnitureUse`] off.
    Routine,
    /// A scene ends the use with a direction or a release.
    Scene,
}

/// Why a sleeper gets up before its night is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woken {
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
    pub fn complete(&self) -> bool {
        self.remaining.is_some_and(|left| left <= 0.0)
    }

    /// The body gets up from the seat from now, unless it does already. One
    /// that is halfway down gets up from there.
    pub fn rise(&mut self) {
        let start = self.posture.start().1;
        let left = self.posture.end().1 * (self.elapsed / start).min(1.0);
        self.elapsed = self.elapsed.max(start);
        self.remaining = Some(self.remaining.map_or(left, |already| already.min(left)));
    }

    /// How this body holds itself for those who talk to it. A body that sits down,
    /// gets up, plays or eats keeps its side.
    pub fn stance(&self) -> Stance {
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

    pub fn holder(&self) -> Holder {
        self.holder
    }

    pub fn rises(&self) -> bool {
        self.remaining.is_some()
    }

    pub fn pose<'a>(&self, row: &'a str) -> (&'a str, f32, bool) {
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

    pub fn settled_for(&self) -> Option<f32> {
        let entry = self.posture.start().1;
        let exit = self.posture.end().1;
        (self.elapsed >= entry && self.remaining.is_none_or(|left| left > exit)).then_some(self.elapsed - entry)
    }

    /// The instrument this body plays after it sits down.
    pub fn performance(&self) -> Option<(&str, f32)> {
        self.performance_row.as_ref()?;
        Some((&self.slot, self.settled_for()?))
    }

    pub fn gesture(&self) -> Option<(&str, f32)> {
        self.settled_for()?;
        let gesture = self.gesture.as_ref()?;
        Some((&gesture.row, gesture.elapsed))
    }

    pub fn start_gesture(&mut self, row: &str, length: f32) {
        self.gesture = Some(SeatedGesture { row: row.to_owned(), elapsed: 0.0, length });
    }

    /// How far along the seat the body sits so that its near hand reaches
    /// the furniture's hand contact in the playing row. The seat keeps its
    /// height, and the body stays on the bench.
    pub fn slide(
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
    pub fn align(&self, body_contact: ae::Vec2, slide: f32) -> ae::Vec2 {
        let entry = (self.elapsed / self.posture.start().1).min(1.0);
        let exit = self.remaining.map_or(1.0, |left| (left / self.posture.end().1).min(1.0));
        let weight = entry.min(exit);
        (self.contact + ae::Vec2::new(slide, 0.0) - body_contact) * (weight * weight * (3.0 - 2.0 * weight))
    }

    pub fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(format!("{self:?}").as_bytes())
    }
}

pub struct FurniturePlace {
    pub floor: ae::Vec2,
    pub contact: ae::Vec2,
    /// What the body turns to. `None`: it keeps its facing.
    pub focus: Option<ae::Vec2>,
    /// Where the near hand works, if the furniture says.
    pub hands: Option<ae::Vec2>,
    /// Whether the body can turn on it: a stool, and not a chair with a back.
    pub turning: Turning,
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

/// The table that each listed seat looks at, by room and then by seat.
pub type SeatTables = BTreeMap<String, BTreeMap<String, String>>;

/// What the routines of a game say about its seats. A game without them has none.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ListedSeats {
    pub tables: SeatTables,
    /// The seats that a routine keeps for a body on its way. Derived in each tick
    /// before a seat is offered or taken.
    pub claimed: BTreeSet<(LiveRoomInstance, String)>,
}

pub fn seat_place(contacts: &PropContacts, tables: &SeatTables, room: &RoomSpec, slot: &str) -> Option<FurniturePlace> {
    let (name, seat) = match slot.rsplit_once('#') {
        Some((name, number)) => (name, number.parse::<usize>().ok()?.checked_sub(1)?),
        None => (slot, 0),
    };
    let prop = room.props.iter().find(|prop| prop.name == name || prop.id == name)?;
    seat_points(contacts, tables, room, prop, seat)
}

/// The table of this prop: a listed seat has one.
fn table_of<'a>(tables: &'a SeatTables, room: &RoomSpec, prop: &ambition_platformer2d_world::rooms::PropSpec) -> Option<&'a String> {
    let slots = tables.get(&room.id)?;
    slots.get(&prop.name).or_else(|| slots.get(&prop.id))
}

/// A prop is a seat when its sheet has a seat point, and a couch when it has
/// `seat_2` and more. (An instrument has a point to play at too: it is a place in
/// a band, not a chair.) Its sitter looks at the table of a listed seat, or to
/// the `front` of the chair.
fn seat_points(
    contacts: &PropContacts, tables: &SeatTables, room: &RoomSpec, prop: &ambition_platformer2d_world::rooms::PropSpec, seat: usize,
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
    let focus = table_of(tables, room, prop)
        .and_then(|table| super::place::place_named(room, table, floor))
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
pub fn bed_place(contacts: &PropContacts, room: &RoomSpec, slot: &str) -> Option<FurniturePlace> {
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

/// A scene reserves a stool while the actor walks to it.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct ApproachSeat {
    room: LiveRoomInstance,
    slot: String,
    floor: ae::Vec2,
}

pub(super) fn approach(world: &mut World, body: Entity, name: &str) -> Result<Option<ApproachSeat>, String> {
    let mut state = bevy::ecs::system::SystemState::<SeatOptions>::new(world);
    let options = state.get(world).map_err(|_| "The room has no seat data.")?;
    let rooms = options.rooms.as_ref().ok_or("No room is live.")?;
    let room = rooms.spec_of(body).ok_or("The actor has no room.")?;
    let live = rooms.live().of(body).ok_or("The room has no instance.")?;
    let index = room.props.iter().position(|prop| prop.name == name || prop.id == name)
        .ok_or_else(|| format!("No prop named {name} in {}.", room.id))?;
    let (slot, place) = options.slot(room, Posture::Chair, index * COUCH_SEATS)
        .ok_or_else(|| format!("The prop {name} has no seat."))?;
    let (at, form) = options.bodies.get(body).map_err(|_| "The actor has no body.")?;
    if at.driven {
        return Err("A driven body chooses its own seat.".into());
    }
    if !options.landmarks.as_ref().is_some_and(|landmarks|
        Posture::Chair.supported(landmarks, body, Posture::Chair.idle()))
    {
        warn!("{} has no chair pose. The body stays on its feet.", form.id());
        return Ok(None);
    }
    if options.taken(live, &slot) {
        return Err(format!("The seat {name} is taken."));
    }
    Ok(Some(ApproachSeat { room: live, slot, floor: place.floor }))
}

impl ApproachSeat {
    pub(super) fn walk(&self) -> ambition_characters::control::CommandedMove {
        ambition_characters::control::CommandedMove {
            target: self.floor, speed: 85.0, arrive_tolerance: 3.0,
        }
    }
}

pub(super) fn arrive(
    mut commands: Commands,
    options: SeatOptions,
) {
    for (body, seat) in &options.approaching {
        let finish = || {
            let rooms = options.rooms.as_ref()?;
            let room = rooms.spec_of(body)?;
            let (at, _) = options.bodies.get(body).ok()?;
            if rooms.live().of(body)? != seat.room || at.driven || !at.health.alive() || options.occupied(seat.room, &seat.slot) {
                return None;
            }
            let place = seat_place(&options.contacts, &options.listed.tables, room, &seat.slot)?;
            Some((at, place))
        };
        if let Some((at, place)) = finish() {
            if !at.still() || !at.feet().is_some_and(|feet| in_reach(feet, place.floor)) {
                continue;
            }
            begin(&mut commands, body, seat.room, &seat.slot, Posture::Chair, place, Holder::Scene, None, None);
        }
        commands.entity(body).remove::<(ApproachSeat, ambition_characters::control::CommandedMove)>();
    }
}

pub(super) fn stand(world: &mut World, body: Entity) {
    let mut entity = world.entity_mut(body);
    if entity.take::<ApproachSeat>().is_some() {
        entity.remove::<ambition_characters::control::CommandedMove>();
    }
    if let Some(mut chair) = entity.get_mut::<FurnitureUse>() {
        chair.rise();
    }
}

/// Put `body` on the furniture.
pub fn begin(
    commands: &mut Commands, body: Entity, room: LiveRoomInstance, slot: &str,
    posture: Posture, FurniturePlace { floor, contact, focus, hands, turning }: FurniturePlace, holder: Holder, duration: Option<f32>,
    performance_row: Option<String>,
) {
    let chair = FurnitureUse {
        room, slot: slot.to_owned(), posture, floor, contact, hands, turning, elapsed: 0.0,
        remaining: duration.map(|duration| duration.max(posture.start().1 + posture.end().1)),
        holder,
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

/// Run the clock of each body on furniture, and let go of one that moved, was hit or
/// changed its driver.
pub fn advance(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    rooms: LiveRooms,
    #[cfg(feature = "dialogue")] conversation: Option<Res<ambition_conversation::ActiveConversation>>,
    mut bodies: Query<(Entity, Option<FurnitureBody>, &mut FurnitureUse)>,
) {
    #[cfg(feature = "dialogue")]
    let talks = |body| conversation.as_ref().is_some_and(|conversation| conversation.holds(body));
    #[cfg(not(feature = "dialogue"))]
    let talks = |_: Entity| false;
    let dt = time.sim_dt();
    for (entity, body, mut chair) in &mut bodies {
        let seated = body.is_some_and(|body| {
            body.still()
                && body.driven == (chair.holder == Holder::Player)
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
        if chair.complete() && chair.holder != Holder::Routine {
            commands.entity(entity).remove::<FurnitureUse>();
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
/// Seat candidates for the same cut that selects the other Interact uses
/// (published as [`SeatOffers`] by `offer_seats`).
pub struct SeatOptions<'w, 's> {
    listed: Res<'w, ListedSeats>,
    /// `Option`: the selection that holds this param runs where no session
    /// is live too, and a missing session would skip it whole.
    rooms: Option<LiveRoomSpecs<'w, 's>>,
    bodies: Query<'w, 's, (FurnitureBody, &'static CharacterForm)>,
    approaching: Query<'w, 's, (Entity, &'static ApproachSeat)>,
    chairs: Query<'w, 's, (Entity, &'static FurnitureUse)>,
    contacts: PropContacts<'w>,
    landmarks: Option<ambition_combat::body_landmarks::BodyLandmarks<'w, 's>>,
    posed: Query<'w, 's, (Entity, &'static ae::BodyKinematics), With<Posed>>,
    save: Option<Res<'w, ambition_persistence::save::AmbitionGameSave>>,
}

impl SeatOptions<'_, '_> {
    pub fn seated(&self, body: Entity) -> bool {
        self.chairs.contains(body)
    }

    pub fn selection(&self, body: Entity) -> Option<InteractSelected> {
        let (_, chair) = self.chairs.get(body).ok()?;
        (chair.elapsed >= chair.posture.start().1 && chair.remaining.is_none()).then_some(InteractSelected {
            operation: match chair.posture {
                Posture::Chair => InteractOperation::Stand,
                Posture::Bed => InteractOperation::GetUp,
            },
            target: None,
        })
    }

    /// The room, the feet and the character of a driven body that stands still.
    pub fn on_offer(&self, body: Entity) -> Option<(&RoomSpec, LiveRoomInstance, ae::Vec2, &str)> {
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
            Posture::Chair => (seat_slot(&room.props, prop, seat), seat_points(&self.contacts, &self.listed.tables, room, prop, seat)?),
            Posture::Bed => (prop_slot(&room.props, prop).to_owned(), bed_points(&self.contacts.placed(prop)?)?),
        })
    }

    /// A chair with a table: a place that a routine and a scene own.
    fn listed(&self, room: &RoomSpec, index: usize) -> bool {
        room.props.get(index / COUCH_SEATS).is_some_and(|prop| table_of(&self.listed.tables, room, prop).is_some())
    }

    /// How far down this body's hips are from the seat where it stands: more than
    /// 0 is a seat that is too low. `None` if the seat is over its head.
    fn drop_to(&self, body: Entity, contact: ae::Vec2) -> Option<f32> {
        let landmarks = self.landmarks.as_ref()?;
        let (at, _) = self.bodies.get(body).ok()?;
        let hips = landmarks.place_rig_point(body, Posture::Chair.contact(landmarks, body, Posture::Chair.idle())?, at.kin).ok()?;
        (contact.y >= at.kin.aabb().min.y).then_some(contact.y - hips.y)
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
        self.occupied(room, slot)
            || self.approaching.iter().any(|(_, seat)| seat.room == room && seat.slot == slot)
    }

    fn occupied(&self, room: LiveRoomInstance, slot: &str) -> bool {
        self.chairs.iter().any(|(_, chair)| chair.room == room && chair.slot == slot)
            || self.listed.claimed.contains(&(room, slot.to_owned()))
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
pub fn offer_seats(
    seats: SeatOptions,
    chairs: Query<Entity, With<FurnitureUse>>,
    driven: Query<Entity, With<DrivingParticipant>>,
    mut offers: ResMut<SeatOffers>,
) {
    let mut offers_by_body: std::collections::HashMap<Entity, SeatOffer> =
        chairs.iter().map(|body| (body, SeatOffer::Seated(seats.selection(body)))).collect();
    for body in &driven {
        if !offers_by_body.contains_key(&body) {
            if let Some(sit) = seats.nearest_seat(body) {
                offers_by_body.insert(body, sit);
            }
        }
    }
    if offers.0 != offers_by_body {
        offers.0 = offers_by_body;
    }
}

/// A press on a seat that is offered, and on the seat that holds the body.
pub fn press(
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
                begin(&mut commands, body, live, &slot, posture, points, Holder::Player, None, None);
            }
            _ => continue,
        }
        acting.consume_interact(body);
    }
}

/// The stance that a task gives its body, on this tick: a routine adds it before
/// [`BodyStep::RestStated`](super::BodyStep::RestStated), which takes them all.
#[derive(Resource, Clone, Debug, Default)]
pub struct TaskStances(pub Vec<(Entity, Stance)>);

/// Say how each body on furniture or at a task holds itself ([`Stance`]), so that a talk
/// knows how it turns.
pub fn state_stances(
    mut commands: Commands,
    mut tasks: ResMut<TaskStances>,
    seats: Query<(Entity, &FurnitureUse)>,
    mut stances: Query<(Entity, &mut Stance)>,
) {
    let mut now: BTreeMap<Entity, Stance> = tasks.0.drain(..).collect();
    now.extend(seats.iter().map(|(body, seat)| (body, seat.stance())));
    for (body, mut stance) in &mut stances {
        match now.remove(&body) {
            Some(now) => {
                stance.set_if_neq(now);
            }
            None => {
                commands.entity(body).remove::<Stance>();
            }
        }
    }
    for (body, stance) in now {
        commands.entity(body).try_insert(stance);
    }
}

/// The row of a sitter who looks over the back of the chair. Optional art.
const LOOK_BACK: &str = "chair_look_back";
const SITS_FIXED: Stance = Stance { posture: ambition_sprite_sheet::character::Posture::Seated, turning: Turning::Fixed };

/// Draw each body on its seat. A scene's pose has priority.
#[allow(clippy::type_complexity)]
pub fn pin_seated(
    landmarks: Option<ambition_combat::body_landmarks::BodyLandmarks>,
    mut bodies: Query<
        (Entity, Option<(&FurnitureUse, &ae::BodyKinematics, Option<&Attention>)>, Option<&mut PinnedRow>),
        (Without<Posed>, Or<(With<FurnitureUse>, With<PinnedRow>)>),
    >,
    mut commands: Commands,
    // The seats whose sitter was reported to look away from its partner.
    mut noted: Local<BTreeSet<String>>,
) {
    for (body, chair, pinned) in &mut bodies {
        let pose = chair.and_then(|(chair, kin, attention)| {
            let row = chair.posture.idle();
            let landmarks = landmarks.as_ref()?;
            let slide = chair.slide(landmarks, body, kin);
            if let Some((gesture, elapsed)) = chair.gesture() {
                if let Some(contact) = chair.posture.contact(landmarks, body, gesture) {
                    let offset = chair.align(landmarks.place_rig_point(body, contact, kin).ok()?, slide);
                    return Some(PinnedPose { row: gesture, elapsed, looping: false, offset });
                }
            }
            // A chair with a back keeps its side: the head turns to a partner behind it.
            let behind = attention.is_some_and(|attention| {
                chair.stance() == SITS_FIXED && (attention.at.x - kin.pos.x) * kin.facing < 0.0
            });
            let can_look_back = behind && chair.posture.contact(landmarks, body, LOOK_BACK).is_some();
            if behind && !can_look_back && noted.insert(chair.slot.clone()) {
                warn!("a body on the seat `{}` sits with its back to the one it talks to: flip the chair, or add a `{LOOK_BACK}` row to its sheet", chair.slot);
            }
            let row = chair.performance_row.as_deref().filter(|_| chair.settled_for().is_some())
                .unwrap_or(if can_look_back { LOOK_BACK } else { row });
            let contact = chair.posture.contact(landmarks, body, row)?;
            let offset = chair.align(landmarks.place_rig_point(body, contact, kin).ok()?, slide);
            let (row, elapsed, looping) = chair.pose(row);
            Some(PinnedPose { row, elapsed, looping, offset })
        });
        pin_pose(&mut commands, body, pinned, SEAT_ROW_WRITER, &[ACTIVITY_ROW_WRITER], pose);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game with no routines: a body that a player drives sits, states how it sits, and
    /// stands up. One that is pushed off its seat has left it.
    #[test]
    fn a_player_sits_with_no_routine_in_the_game() {
        use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
        let mut app = App::new();
        app.init_resource::<TaskStances>()
            .insert_resource(ambition_time::WorldTime::new(0.1, 0.1))
            .add_systems(Update, (advance, state_stances).chain());
        let room = LiveRoomInstance::ACTIVATION;
        let place = || FurniturePlace {
            floor: ae::Vec2::new(0.0, 30.0), contact: ae::Vec2::new(0.0, 10.0), focus: None, hands: None, turning: Turning::Whole,
        };
        let mut sitter = || {
            let world = app.world_mut();
            let body = world.spawn((
                InRoomInstance(room),
                ae::BodyKinematics { canonical_size: ae::Vec2::new(30.0, 60.0), ..Default::default() },
                ae::BodyGroundState { on_ground: true, ..Default::default() },
                BodyHealth::new(ambition_characters::actor::Health::new(3)),
                DrivingParticipant(ambition_characters::control::PlayerSlot::PRIMARY),
            )).id();
            begin(&mut world.commands(), body, room, "chair", Posture::Chair, place(), Holder::Player, None, None);
            world.flush();
            body
        };
        let (sits, pushed) = (sitter(), sitter());
        for _ in 0..8 {
            app.update();
        }
        let stance = Stance { posture: ambition_sprite_sheet::character::Posture::Seated, turning: Turning::Whole };
        assert_eq!(app.world().get::<Stance>(sits), Some(&stance));
        app.world_mut().get_mut::<ae::BodyKinematics>(pushed).unwrap().vel.x = 90.0;
        app.world_mut().get_mut::<FurnitureUse>(sits).unwrap().rise();
        app.update();
        assert!(app.world().get::<FurnitureUse>(sits).is_some(), "it gets up first");
        assert!(app.world().get::<FurnitureUse>(pushed).is_none());
        for _ in 0..8 {
            app.update();
        }
        assert!(app.world().get::<FurnitureUse>(sits).is_none() && app.world().get::<Stance>(sits).is_none());
    }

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
