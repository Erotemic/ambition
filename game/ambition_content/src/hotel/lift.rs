//! The hotel's lift: one cabin that stops at any floor.
//!
//! The cabin is one authored room ([`authored::LIFT`]). [`HotelLift`] is the
//! simulation's authority on it: the floor it stands at, the journey it makes
//! (its doors closing, its motion, its arrival, its doors opening) and the
//! room a passenger asked to find. The doors' zones lead where it says
//! ([`ZoneRoutes`], stated each step): the cabin's doors to the landing of its
//! floor while they are open; a landing's doors into the cabin while it stands
//! there with its doors open. Presentation reads this state and decides none
//! of it.
//!
//! The policy, one cabin for every player:
//!
//! - The cabin is one room, and a journey moves nothing in it: it changes
//!   where its doors lead. So everything in the cabin rides: players, an
//!   unattended body, a companion, an object left on its floor or held in a
//!   hand. A body that goes out through its doors takes what it carries, as
//!   through any door; a party that travels together goes through together.
//! - The panel has one user at a time ([`HotelLift::holder`]): the body that
//!   pressed it while no other body held it. That body holds it until its
//!   keypad closes ([`LiftPanelReleased`]), it leaves the cabin or is out of
//!   play, or the journey it asked for ends. A press by another body while the
//!   panel is held opens nothing, and the players in the cabin see "The panel
//!   is in use."
//! - A journey is asked at the panel ([`LiftRequested`]) by the body that
//!   holds it. The receipt of a request is opened before the request has any
//!   effect, under the body and the request's ticket ([`HotelLift::answers`],
//!   a [`Receipts`] book): a request that gets no receipt (its ticket is in
//!   use, or the book is full) changes nothing. When the book is full, a
//!   body's new request first makes room from its own settled answers.
//! - A press on a landing's doors while the cabin stands elsewhere is a call
//!   ([`HotelLift::calls`], the landing's lamp). The cabin answers the oldest
//!   call when it stands still with its doors open, has stood
//!   [`DWELL_TICKS`], and no player is in it. A player in the cabin holds it:
//!   the call waits. An unattended body or an object does not hold it.
//! - The doors do not close while a body goes through a lift door (a door
//!   passage, or a crossing waiting to commit).
//! - Asking for the floor the cabin stands at is no journey.
//! - A journey has a bounded length that grows with the number of digits of
//!   the distance, to a cap; the floors between are not simulated.
//! - The save keeps the floor the cabin stands at or goes to. A session that
//!   starts from it finds the cabin there with its doors open. A new session
//!   finds it at floor 0.
//!
//! [`ZoneRoutes`]: ambition_platformer2d::world::rooms::ZoneRoutes
//! [`Receipts`]: ambition_platformer2d::engine_core::receipts::Receipts

use bevy::prelude::*;

use super::number::{FloorIndex, RoomNumber};
use super::source::{authored, landing, HotelAddress};
use ambition_platformer2d::world::rooms::{ZoneRoute, ZoneRouteRefused, ZoneRouteSet, ZoneRoutes};
use ambition_platformer2d_shared_tangle::lifecycle::LiveBodyId;

/// The owner name of the lift's zone routes and rollback rows.
pub const OWNER: &str = "ambition_content::hotel::lift";

/// Ticks of the fixed 60 Hz simulation step.
pub const CLOSING_TICKS: u32 = 30;
/// The slow-down to the stop, with the arrival chime at its start.
pub const ARRIVING_TICKS: u32 = 36;
pub const OPENING_TICKS: u32 = 30;
/// The motion: a base, and a little more for each digit of the distance,
/// to a cap. A journey of a thousand digits is as long as one of six.
pub const MOVING_BASE_TICKS: u32 = 60;
pub const MOVING_TICKS_PER_DIGIT: u32 = 15;
pub const MOVING_MAX_DIGITS: u32 = 6;
/// How long the cabin stands with its doors open before it answers a call.
pub const DWELL_TICKS: u32 = 90;
/// The most landings with a call at once.
pub const MAX_CALLS: usize = 8;
/// How long the panel's answers are kept after they settle (each is settled
/// when it is given).
pub const ANSWER_TICKS: u32 = 600;

/// The phase of a journey.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiftPhase {
    Closing,
    Moving,
    /// The cabin slows and stops at its new floor. Its stop is committed at
    /// the start of this phase.
    Arriving,
    Opening,
}

/// A journey from one floor to another.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LiftJourney {
    pub from: FloorIndex,
    pub to: FloorIndex,
    pub phase: LiftPhase,
    /// Ticks spent in the phase.
    pub ticks: u32,
    /// The length of the moving phase of this journey.
    pub moving_ticks: u32,
    /// Called from a landing (no passenger asked for it).
    pub called: bool,
}

impl LiftJourney {
    fn new(from: FloorIndex, to: FloorIndex, called: bool) -> Self {
        let distance = if to.value() > from.value() { to.value() - from.value() } else { from.value() - to.value() };
        let digits = distance.to_str_radix(10).len() as u32;
        let moving_ticks = MOVING_BASE_TICKS + MOVING_TICKS_PER_DIGIT * digits.min(MOVING_MAX_DIGITS);
        Self { from, to, phase: LiftPhase::Closing, ticks: 0, moving_ticks, called }
    }

    /// Whether the cabin goes up.
    pub fn going_up(&self) -> bool {
        self.to.value() > self.from.value()
    }

    /// The length of the current phase.
    pub fn phase_ticks(&self) -> u32 {
        match self.phase {
            LiftPhase::Closing => CLOSING_TICKS,
            LiftPhase::Moving => self.moving_ticks,
            LiftPhase::Arriving => ARRIVING_TICKS,
            LiftPhase::Opening => OPENING_TICKS,
        }
    }

    /// How far through the current phase, 0 to 1.
    pub fn progress(&self) -> f32 {
        (self.ticks as f32 / self.phase_ticks().max(1) as f32).clamp(0.0, 1.0)
    }
}

/// The answer to one request at the panel.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LiftAnswer {
    /// The doors close and the cabin goes to the floor.
    Departing { to: FloorIndex },
    /// The cabin stands at the floor asked for: no journey.
    AlreadyHere { floor: FloorIndex },
    /// A journey is under way; the request is refused.
    Moving,
    /// A body is going through a lift door; the doors do not close on it.
    DoorwayBusy,
    /// The body that asked is not in the cabin (it left, or died).
    NotInTheCabin,
    /// The request is being answered (the answer of a receipt just opened;
    /// the same step replaces it).
    Asked,
    /// The body that asked did not press the panel, or left the cabin after.
    NotAtThePanel,
}

impl LiftAnswer {
    /// The words the panel shows.
    pub fn words(&self) -> String {
        use super::number::abbreviate;
        match self {
            Self::Departing { to } if to.is_ground() => "Going down to the lobby.".to_string(),
            Self::Departing { to } => format!("Going to floor {}.", abbreviate(&to.digits(), 24)),
            Self::AlreadyHere { floor } if floor.is_ground() => "This is the lobby.".to_string(),
            Self::AlreadyHere { floor } => format!("This is floor {}.", abbreviate(&floor.digits(), 24)),
            Self::Moving => "The lift is moving. Wait for it to stop.".to_string(),
            Self::DoorwayBusy => "Someone is in the doorway.".to_string(),
            Self::NotInTheCabin => "Step into the lift first.".to_string(),
            Self::NotAtThePanel => "Press the panel first.".to_string(),
            Self::Asked => "\u{2026}".to_string(),
        }
    }

    /// Whether the request was taken (a journey, or nothing to do).
    pub fn accepted(&self) -> bool {
        matches!(self, Self::Departing { .. } | Self::AlreadyHere { .. })
    }
}

/// The key of a request at the panel: the body that asked and its ticket.
pub type PanelTicket = (LiveBodyId, u32);

/// Where the cabin is and what it does. Simulation state: rollback-registered,
/// saved (its floor only), and reset with each session.
#[derive(Resource, Clone, Debug, PartialEq, Eq, Hash)]
pub struct HotelLift {
    /// The floor the cabin stands at, or stood at last.
    pub stop: FloorIndex,
    pub journey: Option<LiftJourney>,
    /// How many journeys have arrived: the chime of each is once.
    pub arrivals: u32,
    /// The room a passenger asked to find, until another is asked.
    pub sought: Option<RoomNumber>,
    /// The answer to each request at the panel.
    pub answers: ambition_platformer2d::engine_core::receipts::Receipts<PanelTicket, LiftAnswer>,
    /// The landings that called the cabin, oldest first.
    pub calls: Vec<FloorIndex>,
    /// The body that holds the panel: the one that may ask for a journey.
    pub holder: Option<LiveBodyId>,
    /// Ticks the cabin has stood still with its doors open.
    pub still_ticks: u32,
}

impl Default for HotelLift {
    fn default() -> Self {
        Self {
            stop: FloorIndex::ground(),
            journey: None,
            arrivals: 0,
            sought: None,
            answers: ambition_platformer2d::engine_core::receipts::Receipts::new(16, ANSWER_TICKS),
            calls: Vec::new(),
            holder: None,
            still_ticks: 0,
        }
    }
}

/// What a landing's lamp and words say about a call there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallStatus {
    /// The cabin stands here with its doors open.
    Here,
    /// The cabin comes here now.
    Coming,
    /// Called; the cabin is moving elsewhere or a player is in it. It comes
    /// when it is free.
    Waiting,
    /// No call.
    NotCalled,
    /// No call, and the lift keeps no more: [`MAX_CALLS`] landings call.
    TooManyCalls,
}

impl CallStatus {
    /// The words for a body that pressed the landing's doors.
    pub fn words(self) -> &'static str {
        match self {
            Self::Here => "The lift is here.",
            Self::Coming => "Called. The lift is coming.",
            Self::Waiting => "Called. The lift comes when it is free.",
            Self::NotCalled => "Press to call the lift.",
            Self::TooManyCalls => "Many floors call the lift. Press again soon.",
        }
    }
}

impl HotelLift {
    /// Whether the doors are open: the cabin stands still with no journey.
    pub fn doors_open(&self) -> bool {
        self.journey.is_none()
    }

    /// How open the doors are, 0 (shut) to 1 (open), for presentation.
    pub fn door_openness(&self) -> f32 {
        match &self.journey {
            None => 1.0,
            Some(journey) => match journey.phase {
                LiftPhase::Closing => 1.0 - journey.progress(),
                LiftPhase::Moving | LiftPhase::Arriving => 0.0,
                LiftPhase::Opening => journey.progress(),
            },
        }
    }

    /// The floor the cabin stands at or goes to: what the save keeps.
    pub fn settled_floor(&self) -> &FloorIndex {
        self.journey.as_ref().map_or(&self.stop, |journey| &journey.to)
    }

    /// Start a journey to `to`; `None` when it is the floor the cabin stands
    /// at (no journey).
    fn depart(&mut self, to: FloorIndex, called: bool) -> bool {
        debug_assert!(self.journey.is_none());
        if to == self.stop {
            return false;
        }
        self.journey = Some(LiftJourney::new(self.stop.clone(), to, called));
        true
    }

    /// The state of a call at the landing of `floor`.
    pub fn call_status(&self, floor: &FloorIndex) -> CallStatus {
        match &self.journey {
            None if self.stop == *floor => CallStatus::Here,
            Some(journey) if journey.to == *floor => CallStatus::Coming,
            _ if self.calls.contains(floor) => CallStatus::Waiting,
            _ if self.calls.len() >= MAX_CALLS => CallStatus::TooManyCalls,
            _ => CallStatus::NotCalled,
        }
    }

    /// The answer to a request at the panel, if it is kept.
    pub fn answer_to(&self, body: &LiveBodyId, ticket: u32) -> Option<&LiftAnswer> {
        self.answers.answer_of(&(body.clone(), ticket))
    }

    /// A stable checksum for the rollback desync check.
    pub fn checksum(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
}

/// A body at the panel asks for a floor, and maybe a room on it to find. A
/// host intent: the panel writes it, and the simulation answers it.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct LiftRequested {
    pub body: LiveBodyId,
    pub to: FloorIndex,
    pub sought: Option<RoomNumber>,
    /// The panel's number for this request: the answer carries it back.
    pub ticket: u32,
}

/// A body lets go of the panel: its keypad closed. A host intent.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct LiftPanelReleased {
    pub body: LiveBodyId,
}

/// The floor of the landing at `(room, zone)`, if it is one.
pub fn landing_floor(room: &str, zone: &str) -> Option<FloorIndex> {
    if room == authored::LOBBY && zone == authored::LOBBY_LIFT {
        return Some(FloorIndex::ground());
    }
    match HotelAddress::parse(room) {
        Some(HotelAddress::Floor(floor)) if zone == authored::LIFT_LANDING && !floor.is_ground() => Some(floor),
        _ => None,
    }
}

/// Whether `(room, zone)` is one of the lift's doors: the cabin's, or a
/// landing's.
fn is_lift_door(room: &str, zone: &str) -> bool {
    (room == authored::LIFT && zone == authored::LIFT_DOOR) || landing_floor(room, zone).is_some()
}

/// State the routes of the lift's doors in the live rooms: the cabin's doors
/// lead to the landing of its stop while they are open; a landing's doors
/// lead into the cabin while it stands there with its doors open.
pub fn state_lift_routes(
    lift: Res<HotelLift>,
    roots: Query<
        &ambition_platformer2d::world::rooms::LiveRoomDefinition,
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    mut routes: ResMut<ZoneRoutes>,
) {
    let key = |room: &str, zone: &str| (room.to_string(), zone.to_string());
    let cabin = ZoneRoute::To { room: authored::LIFT.to_string(), zone: authored::LIFT_DOOR.to_string() };
    let mut stated = Vec::new();
    stated.push((
        key(authored::LIFT, authored::LIFT_DOOR),
        if lift.doors_open() {
            let (room, zone) = landing(&lift.stop);
            ZoneRoute::To { room, zone }
        } else {
            ZoneRoute::Closed
        },
    ));
    let open_at = |floor: &FloorIndex| lift.doors_open() && lift.stop == *floor;
    stated.push((
        key(authored::LOBBY, authored::LOBBY_LIFT),
        if open_at(&FloorIndex::ground()) { cabin.clone() } else { ZoneRoute::Calls },
    ));
    for definition in &roots {
        if let Some(floor) = landing_floor(definition.id(), authored::LIFT_LANDING) {
            stated.push((
                key(definition.id(), authored::LIFT_LANDING),
                if open_at(&floor) { cabin.clone() } else { ZoneRoute::Calls },
            ));
        }
    }
    if let Err(conflicts) = routes.restate(OWNER, stated) {
        for conflict in conflicts {
            error_once!(target: "ambition_content::hotel", "{conflict}");
        }
    }
}

/// Whether a body is going through one of the lift's doors now: in a door
/// passage there, or in a crossing from there waiting to commit.
fn doorway_busy(
    passages: &Query<(Entity, &ambition_platformer2d::session::rooms::passage::ZonePassage)>,
    rooms: &ambition_platformer2d::world::rooms::LiveRoomSpecs,
    pending: &ambition_platformer2d::session::lifecycle_commit::PendingLifecycleCommit,
) -> bool {
    use ambition_platformer2d::session::lifecycle_commit::LifecycleIntent;
    let in_passage = passages.iter().any(|(body, passage)| {
        rooms.definition_of(body).is_some_and(|definition| is_lift_door(definition.id(), &passage.zone))
    });
    let crossing = pending.peek().is_some_and(|intent| match &intent.kind {
        LifecycleIntent::Transition(crossing) => {
            crossing.target_room == authored::LIFT
                || crossing.source_zone.as_deref().is_some_and(|zone| {
                    zone == authored::LIFT_DOOR || zone == authored::LOBBY_LIFT || zone == authored::LIFT_LANDING
                })
        }
        _ => false,
    });
    in_passage || crossing
}

/// The driven bodies in the cabin.
fn passengers(
    drivers: &Query<Entity, With<ambition_platformer2d::characters::control::DrivingParticipant>>,
    rooms: &ambition_platformer2d::world::rooms::LiveRoomSpecs,
) -> usize {
    drivers
        .iter()
        .filter(|body| rooms.definition_of(*body).is_some_and(|definition| definition.id() == authored::LIFT))
        .count()
}

/// The sounds and the camera of a journey's steps.
#[derive(bevy::ecs::system::SystemParam)]
pub struct LiftCues<'w, 's> {
    sfx: ambition_sfx::SfxWriter<'w>,
    shakes: MessageWriter<'w, ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest>,
    roots: Query<
        'w,
        's,
        (
            &'static ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            &'static ambition_platformer2d::world::rooms::LiveRoomDefinition,
        ),
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    rooms: ambition_platformer2d::world::rooms::LiveRoomSpecs<'w, 's>,
}

/// The sound cues of the lift (`tools/ambition_sfx_renderer/sounds/active`).
pub mod cues {
    use ambition_sfx::SfxId;
    pub const DOORS_CLOSE: SfxId = SfxId::from_static("world.lift.doors_close");
    pub const DOORS_OPEN: SfxId = SfxId::from_static("world.lift.doors_open");
    pub const DEPART: SfxId = SfxId::from_static("world.lift.depart");
    pub const CHIME: SfxId = SfxId::from_static("world.lift.chime");
    /// The motor's hum while the cabin moves (a loop, held by presentation).
    pub const MOTOR: SfxId = SfxId::from_static("world.lift.motor");
}

impl LiftCues<'_, '_> {
    /// Where the cabin's doors are, for a cue's position.
    fn at_the_doors(&self) -> ambition_platformer2d::engine_core::Vec2 {
        use ambition_platformer2d::engine_core::AabbExt as _;
        self.rooms
            .rooms()
            .definition_by_id(authored::LIFT)
            .and_then(|cabin| {
                cabin.spec().loading_zones.iter().find(|zone| zone.id == authored::LIFT_DOOR).map(|zone| zone.aabb.center())
            })
            .unwrap_or_default()
    }

    fn play(&mut self, id: ambition_sfx::SfxId) {
        let emitter = self.at_the_doors().into();
        self.sfx.write(ambition_sfx::SfxMessage::Play { id, emitter });
    }

    /// The cabin's live room, when it is live.
    fn cabin(&self) -> Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance> {
        self.roots.iter().find(|(_, definition)| definition.id() == authored::LIFT).map(|(live, _)| *live)
    }

    /// A small shake of the cabin's views (the camera's own cap and decay
    /// apply), when the cabin is live.
    fn shake(&mut self, amplitude_px: f32) {
        if let Some(room) = self.cabin() {
            self.shakes.write(ambition_platformer2d_shared_tangle::camera_ease::CameraShakeRequest { amplitude_px, room: Some(room) });
        }
    }
}

/// Keep the panel's holder: let it go when it released the panel or is no
/// longer in play in the cabin, then give the panel to a body that pressed
/// it when no other body holds it. A press while another body holds it is
/// refused, and the cabin's players see why.
pub fn admit_panel_users(
    mut pressed: MessageReader<super::express::LiftPanelPressed>,
    mut released: ambition_platformer2d::engine_core::replay_messages::ReplayMessageReader<LiftPanelReleased>,
    identities: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    out_of_play: Query<(), With<ambition_platformer2d::combat::death_rules::OutOfPlay>>,
    mut banners: MessageWriter<ambition_combat::events::GameplayBannerRequested>,
    mut lift: ResMut<HotelLift>,
    cues: LiftCues,
) {
    let in_the_cabin = |body: &LiveBodyId| {
        identities.entity_of(body).is_some_and(|entity| {
            out_of_play.get(entity).is_err()
                && cues.rooms.definition_of(entity).is_some_and(|definition| definition.id() == authored::LIFT)
        })
    };
    for release in released.read() {
        if lift.holder.as_ref() == Some(&release.body) {
            lift.holder = None;
        }
    }
    if lift.holder.as_ref().is_some_and(|holder| !in_the_cabin(holder)) {
        lift.holder = None;
    }
    for press in pressed.read() {
        if !in_the_cabin(&press.body) {
            continue;
        }
        match &lift.holder {
            None => lift.holder = Some(press.body.clone()),
            Some(holder) if *holder == press.body => {}
            Some(_) => {
                banners.write(ambition_combat::events::GameplayBannerRequested::in_room(cues.cabin(), PANEL_IN_USE, 1.5));
            }
        }
    }
}

/// The words a press on a held panel shows.
pub const PANEL_IN_USE: &str = "The panel is in use.";

/// Answer each request at the panel: a body at the panel asks for a floor.
#[allow(clippy::too_many_arguments)]
pub fn answer_lift_requests(
    mut requests: ambition_platformer2d::engine_core::replay_messages::ReplayMessageReader<LiftRequested>,
    identities: ambition_platformer2d_shared_tangle::lifecycle::LiveBodies,
    out_of_play: Query<(), With<ambition_platformer2d::combat::death_rules::OutOfPlay>>,
    passages: Query<(Entity, &ambition_platformer2d::session::rooms::passage::ZonePassage)>,
    pending: Res<ambition_platformer2d::session::lifecycle_commit::PendingLifecycleCommit>,
    mut lift: ResMut<HotelLift>,
    mut cues: LiftCues,
) {
    for request in requests.read() {
        let key = (request.body.clone(), request.ticket);
        // The receipt first: a request that gets none has no effect.
        // A full book makes room from the asker's own settled answers.
        if lift.answers.is_full() {
            lift.answers.forget_settled(|other| other.0 == request.body && other.1 != request.ticket);
        }
        if let Err(refusal) = lift.answers.open(key.clone(), LiftAnswer::Asked, false) {
            warn!(target: "ambition_content::hotel", "lift panel: request {} of {:?} not taken: {refusal:?}", request.ticket, request.body);
            continue;
        }
        let in_the_cabin = identities.entity_of(&request.body).is_some_and(|body| {
            out_of_play.get(body).is_err()
                && passages.get(body).is_err()
                && cues.rooms.definition_of(body).is_some_and(|definition| definition.id() == authored::LIFT)
        });
        let answer = if !in_the_cabin {
            LiftAnswer::NotInTheCabin
        } else if lift.holder.as_ref() != Some(&request.body) {
            LiftAnswer::NotAtThePanel
        } else if lift.journey.is_some() {
            LiftAnswer::Moving
        } else if request.to == lift.stop {
            lift.sought = request.sought.clone();
            LiftAnswer::AlreadyHere { floor: request.to.clone() }
        } else if doorway_busy(&passages, &cues.rooms, &pending) {
            LiftAnswer::DoorwayBusy
        } else {
            lift.sought = request.sought.clone();
            lift.depart(request.to.clone(), false);
            cues.play(cues::DOORS_CLOSE);
            LiftAnswer::Departing { to: request.to.clone() }
        };
        lift.answers.answer(&key, answer, true);
    }
}

/// Note a press on a lift door whose route is closed: at a landing, a call
/// (its lamp lights) unless the cabin already comes there. A press on the
/// cabin's own doors while it moves does nothing (the panel says why).
pub fn answer_lift_calls(mut refused: MessageReader<ZoneRouteRefused>, mut lift: ResMut<HotelLift>) {
    for press in refused.read() {
        let Some(floor) = landing_floor(&press.room, &press.zone) else { continue };
        if matches!(lift.call_status(&floor), CallStatus::Here | CallStatus::Coming) || lift.calls.contains(&floor) {
            continue;
        }
        if lift.calls.len() >= MAX_CALLS {
            // The landing's words say so: [`CallStatus::TooManyCalls`].
            continue;
        }
        lift.calls.push(floor);
    }
}

/// Answer the oldest call when the cabin is free: still, its doors open for
/// [`DWELL_TICKS`], no player in it and no body in its doorway.
pub fn serve_lift_calls(
    drivers: Query<Entity, With<ambition_platformer2d::characters::control::DrivingParticipant>>,
    passages: Query<(Entity, &ambition_platformer2d::session::rooms::passage::ZonePassage)>,
    pending: Res<ambition_platformer2d::session::lifecycle_commit::PendingLifecycleCommit>,
    mut lift: ResMut<HotelLift>,
    mut cues: LiftCues,
) {
    if lift.journey.is_some() {
        lift.still_ticks = 0;
        return;
    }
    lift.still_ticks = lift.still_ticks.saturating_add(1);
    let stop = lift.stop.clone();
    lift.calls.retain(|floor| *floor != stop);
    if lift.calls.is_empty()
        || lift.still_ticks < DWELL_TICKS
        || passengers(&drivers, &cues.rooms) > 0
        || doorway_busy(&passages, &cues.rooms, &pending)
    {
        return;
    }
    let floor = lift.calls.remove(0);
    if lift.depart(floor, true) {
        lift.sought = None;
        cues.play(cues::DOORS_CLOSE);
    }
}

/// Advance the journey one step: the doors close, the cabin moves, arrives
/// (its stop is committed and the chime sounds once) and its doors open.
pub fn run_hotel_lift(mut lift: ResMut<HotelLift>, mut cues: LiftCues) {
    lift.answers.tick();
    let Some(journey) = lift.journey.as_mut() else { return };
    journey.ticks += 1;
    if journey.ticks < journey.phase_ticks() {
        return;
    }
    journey.ticks = 0;
    match journey.phase {
        LiftPhase::Closing => {
            journey.phase = LiftPhase::Moving;
            cues.play(cues::DEPART);
            cues.shake(2.0);
        }
        LiftPhase::Moving => {
            journey.phase = LiftPhase::Arriving;
            let to = journey.to.clone();
            lift.stop = to;
            lift.arrivals = lift.arrivals.wrapping_add(1);
            cues.play(cues::CHIME);
            cues.shake(3.0);
        }
        LiftPhase::Arriving => {
            journey.phase = LiftPhase::Opening;
            cues.play(cues::DOORS_OPEN);
        }
        LiftPhase::Opening => {
            // The journey a passenger asked for ends: the panel is free.
            if !journey.called {
                lift.holder = None;
            }
            lift.journey = None;
        }
    }
}

/// The lift's durable section: the floor the cabin stands at or goes to, as
/// canonical digits.
pub struct HotelLiftSection;

impl ambition_persistence::save_data::DurableSection for HotelLiftSection {
    const KEY: &'static str = "hotel.lift";
    type Value = String;
}

/// Keep the floor the cabin stands at or goes to in the save, when it changes.
pub fn persist_lift_to_save(
    restored: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SaveRestored>>,
    lift: Res<HotelLift>,
    save: Option<ResMut<ambition_persistence::save::AmbitionGameSave>>,
) {
    let (Some(restored), Some(mut save)) = (restored, save) else { return };
    if !restored.0 {
        return;
    }
    let floor = lift.settled_floor().digits();
    use ambition_persistence::save_data::SectionRead;
    match save.data().section::<HotelLiftSection>() {
        SectionRead::Read(saved) if saved == floor => return,
        // A section this build cannot read is kept, not written over.
        SectionRead::Unreadable(_) => return,
        SectionRead::Read(_) | SectionRead::Missing => {}
    }
    // `data_mut` only past the guard: it marks the save changed.
    if let Err(refusal) = save.data_mut().write_section::<HotelLiftSection>(&floor) {
        bevy::log::warn!("the save keeps no lift floor: {refusal:?}");
    }
}

/// Put the cabin at its saved floor, its doors open, on the tick a loaded
/// save is applied. A saved floor that is no floor now leaves floor 0.
pub fn restore_lift_from_save(
    restored: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::SaveRestored>>,
    ready: Query<(), ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    mut lift: ResMut<HotelLift>,
) {
    let (Some(restored), Some(save)) = (restored, save) else { return };
    if restored.0 || ready.single().is_err() {
        return;
    }
    let Some(saved) = save.data().section::<HotelLiftSection>().value() else { return };
    let stop = FloorIndex::parse_canonical(&saved).unwrap_or_else(FloorIndex::ground);
    let settled = HotelLift { stop, ..HotelLift::default() };
    if *lift != settled {
        *lift = settled;
    }
}

/// The hotel's part in the rewind and the session.
pub struct HotelLiftDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for HotelLiftDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        registrar
            .rollback_resource_clone_checksum::<HotelLift>(
                OWNER,
                "content.hotel_lift",
                "the cabin's stop, journey, arrivals, sought room, panel answers, calls and the panel's holder",
                HotelLift::checksum,
            )
            .clear_message_on_rollback::<LiftRequested>(OWNER, "message.hotel_lift_requested")
            .clear_message_on_rollback::<LiftPanelReleased>(OWNER, "message.hotel_lift_panel_released")
            .clear_message_on_rollback::<super::express::LiftPanelPressed>(OWNER, "message.hotel_lift_panel_pressed");
    }

    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<HotelLift>();
    }
}

pub(crate) fn register(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::{
        GameplayGated, Platformer2dSimulationPhase, RoomTransitionSet, SimScheduleExt as _,
    };
    app.init_resource::<HotelLift>();
    app.add_plugins(ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<LiftRequested>::default());
    app.add_plugins(ambition_platformer2d_shared_tangle::host_intents::HostIntentPlugin::<LiftPanelReleased>::default());
    ambition_platformer2d::engine::declare_domain_rows::<HotelLiftDomain>(app);
    ambition_platformer2d_shared_tangle::lifecycle::declare_session::<HotelLiftDomain>(app);
    let sim = app.sim_schedule();
    app.add_systems(
        sim,
        (
            (admit_panel_users, answer_lift_requests, answer_lift_calls, serve_lift_calls, run_hotel_lift)
                .chain()
                .in_set(GameplayGated)
                .in_set(Platformer2dSimulationPhase::RoomTransition)
                .after(RoomTransitionSet::Detect)
                .before(RoomTransitionSet::Apply),
            state_lift_routes.in_set(ZoneRouteSet::State),
        ),
    );
    app.add_systems(
        sim,
        persist_lift_to_save.in_set(ambition_platformer2d_shared_tangle::lifecycle::DurableHorizonSet::DomainMirror),
    );
    app.add_systems(
        sim,
        restore_lift_from_save.in_set(ambition_platformer2d_shared_tangle::lifecycle::DurableRestoreSet::Domains),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::source::floor_address;
    use num_traits::Zero as _;

    fn floor(n: u64) -> FloorIndex {
        FloorIndex::from_u64(n).unwrap()
    }

    fn run_to_the_end(lift: &mut HotelLift) -> Vec<LiftPhase> {
        let mut phases = Vec::new();
        let mut ticks = 0;
        while let Some(journey) = lift.journey.as_mut() {
            if phases.last() != Some(&journey.phase) {
                phases.push(journey.phase);
            }
            assert_eq!(lift.stop == journey.to, matches!(journey.phase, LiftPhase::Arriving | LiftPhase::Opening));
            journey.ticks += 1;
            if journey.ticks >= journey.phase_ticks() {
                journey.ticks = 0;
                journey.phase = match journey.phase {
                    LiftPhase::Closing => LiftPhase::Moving,
                    LiftPhase::Moving => {
                        lift.stop = journey.to.clone();
                        LiftPhase::Arriving
                    }
                    LiftPhase::Arriving => LiftPhase::Opening,
                    LiftPhase::Opening => {
                        lift.journey = None;
                        break;
                    }
                };
            }
            ticks += 1;
            assert!(ticks < 10_000);
        }
        phases
    }

    #[test]
    fn a_journey_closes_moves_arrives_and_opens_and_its_floor_is_the_stop() {
        let mut lift = HotelLift::default();
        assert!(lift.doors_open());
        assert!(!lift.depart(FloorIndex::ground(), false), "the floor it stands at is no journey");
        assert!(lift.depart(floor(5), false));
        assert!(!lift.doors_open());
        assert_eq!(lift.settled_floor(), &floor(5), "the save keeps the floor it goes to");
        let phases = run_to_the_end(&mut lift);
        assert_eq!(phases, [LiftPhase::Closing, LiftPhase::Moving, LiftPhase::Arriving, LiftPhase::Opening]);
        assert_eq!(lift.stop, floor(5));
        assert!(lift.doors_open());
    }

    #[test]
    fn a_journey_of_a_thousand_digits_is_as_long_as_one_of_six() {
        let far = FloorIndex::parse(&"7".repeat(1000)).unwrap();
        let long = LiftJourney::new(FloorIndex::ground(), far, false).moving_ticks;
        let six = LiftJourney::new(FloorIndex::ground(), floor(999_999), false).moving_ticks;
        let near = LiftJourney::new(floor(3), floor(4), false).moving_ticks;
        assert_eq!(long, six);
        assert!(near < six, "a near journey is shorter");
        assert!(long + CLOSING_TICKS + ARRIVING_TICKS + OPENING_TICKS <= 5 * 60, "under five seconds");
    }

    #[test]
    fn the_landings_are_the_lobby_and_each_floors_west_end() {
        assert_eq!(landing_floor(authored::LOBBY, authored::LOBBY_LIFT), Some(FloorIndex::ground()));
        assert_eq!(landing_floor(&floor_address(&floor(7)), authored::LIFT_LANDING), Some(floor(7)));
        assert_eq!(landing_floor(&floor_address(&FloorIndex::ground()), authored::LIFT_LANDING), None);
        assert_eq!(landing_floor(&floor_address(&floor(7)), "guest_door_0"), None);
        assert!(FloorIndex::ground().value().is_zero());
    }
}
