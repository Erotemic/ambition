//! Furniture use for a driven body or a body that follows a routine.

use crate::life::{Life, LifeBook};
use crate::performance::{PlayingItem, SitInSlots, SittingIn, floor_of};
use ambition_platformer2d_actor::body::prop_contacts::{PlacedContacts, PropContacts, face_point, in_reach};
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

    pub(crate) fn idle<'a>(self, book: &'a LifeBook, character: &str) -> Option<&'a str> {
        match self {
            Self::Chair => book.seated_rows.get(character).map(String::as_str),
            Self::Bed => Some("sleep"),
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
    elapsed: f32,
    remaining: Option<f32>,
    routine: bool,
    gesture: Option<SeatedGesture>,
    pub(crate) performance_row: Option<String>,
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

    /// The body gets up from the seat, which its player left.
    pub(crate) fn rise(&mut self) {
        self.elapsed = self.elapsed.max(self.posture.start().1);
        self.remaining = Some(self.posture.end().1);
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
    pub(crate) focus: ae::Vec2,
    /// Where the near hand works, if the furniture says.
    pub(crate) hands: Option<ae::Vec2>,
}

pub(crate) fn seat_place(contacts: &PropContacts, book: &LifeBook, room: &RoomSpec, slot: &str) -> Option<FurniturePlace> {
    let prop = room.props.iter().find(|prop| prop.name == slot || prop.id == slot)?;
    seat_points(contacts, book, room, prop)
}

/// How far in front of a chair with no table its sitter looks.
const SEAT_VIEW: f32 = 40.0;

/// A prop is a seat when its sheet has a seat and an approach. (An instrument
/// has a point to play at too: it is a place in a band, not a chair.) Its sitter
/// looks at the table that the book gives it, or to its front.
fn seat_points(contacts: &PropContacts, book: &LifeBook, room: &RoomSpec, prop: &ambition_platformer2d_world::rooms::PropSpec) -> Option<FurniturePlace> {
    let placed = contacts.placed(prop)?;
    let floor = placed.point("contact:approach")?;
    let contact = placed.point("contact:seat")?;
    if contact.y >= floor.y || placed.point("contact:play").is_some() {
        return None;
    }
    let table = book.seats.get(&room.id).and_then(|slots| slots.get(&prop.name).or_else(|| slots.get(&prop.id)));
    let focus = table.and_then(|table| ambition_platformer2d_actor::body::place::place_named(room, table, floor))
        .unwrap_or(floor + ae::Vec2::new(if prop.flip_x { -SEAT_VIEW } else { SEAT_VIEW }, 0.0));
    Some(FurniturePlace { floor, contact, focus, hands: None })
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
        .then_some(FurniturePlace { floor, contact, focus, hands: None })
}

pub(crate) fn begin(
    commands: &mut Commands, body: Entity, room: LiveRoomInstance, slot: &str,
    posture: Posture, FurniturePlace { floor, contact, focus, hands }: FurniturePlace, duration: Option<f32>,
    performance_row: Option<String>,
) {
    let chair = FurnitureUse {
        room, slot: slot.to_owned(), posture, floor, contact, hands, elapsed: 0.0,
        remaining: duration.map(|duration| duration.max(posture.start().1 + posture.end().1)),
        routine: duration.is_some(),
        gesture: None,
        performance_row,
    };
    commands.entity(body).insert(chair);
    face_point(commands, body, floor, focus);
}

pub(crate) fn advance(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    rooms: LiveRooms,
    mut bodies: Query<(Entity, Option<FurnitureBody>, Option<&Life>, &mut FurnitureUse)>,
) {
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
        if let Some(left) = &mut chair.remaining {
            *left = (*left - dt).max(0.0);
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

    fn slot<'a>(&'a self, room: &'a RoomSpec, posture: Posture, index: usize) -> Option<(&'a str, FurniturePlace)> {
        let prop = room.props.get(index)?;
        let points = match posture {
            Posture::Chair => seat_points(&self.contacts, self.book.as_deref()?, room, prop)?,
            Posture::Bed => bed_points(&self.contacts.placed(prop)?)?,
        };
        Some((prop_slot(&room.props, prop), points))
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

    pub(crate) fn nearest(&self, body: Entity) -> Option<InteractSelected> {
        self.instrument(body).or_else(|| self.nearest_seat(body))
    }

    fn nearest_seat(&self, body: Entity) -> Option<InteractSelected> {
        let (room, live, feet, character) = self.on_offer(body)?;
        let book = self.book.as_deref()?;
        let landmarks = self.landmarks.as_ref()?;
        let (posture, index, _) = [Posture::Chair, Posture::Bed].into_iter().filter(|posture| {
            posture.idle(book, character).is_some_and(|row| posture.supported(landmarks, body, row))
        }).flat_map(|posture| (0..room.props.len()).map(move |index| (posture, index)))
            // The approach of a bed is beside its box. This skips the contacts
            // of each prop that is far from the body.
            .filter(|&(_, index)| room.props.get(index).is_some_and(|prop| {
                prop.pos.distance(feet) <= prop.size.length() + 12.0
            }))
            .filter_map(|(posture, index)| {
                let (slot, points) = self.slot(room, posture, index)?;
                (in_reach(feet, points.floor) && !self.taken(live, slot))
                    .then_some((posture, index, feet.distance_squared(points.floor)))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        let operation = match posture {
            Posture::Chair => InteractOperation::Sit(index),
            Posture::Bed => InteractOperation::LieDown(index),
        };
        Some(InteractSelected { operation, target: None })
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
                let Some((slot, points)) = options.slot(room, posture, index) else { continue };
                if !in_reach(feet, points.floor) || options.taken(live, slot) || !claimed.insert((live, slot.to_owned())) {
                    continue;
                }
                begin(&mut commands, body, live, slot, posture, points, None, None);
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
