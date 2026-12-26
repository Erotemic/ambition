//! A host that keeps a guest's room correct by rollback (SIMULATION-ISLANDS).
//!
//! Each guest's input is stamped with the host tick it was meant for
//! ([`GuestInput::tick`]) and reaches the host after that tick ran. With
//! [`RewindsGuestRooms`], the host drives each guest seat on every tick with
//! the input it holds for that tick, or else the latest held controls
//! (its prediction), and saves each room only guests stand in before the
//! tick. When an input arrives for a tick already simulated and differs from
//! what was used, that room alone goes back to its save, the other rooms are
//! hidden (`Disabled`), and the simulation replays to now with the inputs as
//! known: the world records the room wrote are retracted first, so the replay
//! writes them again (ISL-2d).
//!
//! A host seat in a guest's room is replayed with what its devices handed
//! each tick: the head records the seat's latch (or, on a host without
//! latches, its raw row) for the tick, and a replay drives the seat with that
//! record. The input tables as they stood are put back after the replay, so
//! what the devices gave this frame still reaches the next tick. The impact
//! freeze is saved with the clock: while one room is live it stops the shared
//! clock, and a connect the replay takes back takes its freeze back too.
//! The measurements and witnesses are in
//! `docs/systems/hosted-multiplayer.md`.

#[cfg(test)]
use ambition_platformer2d_core::{ControlButton, ControlButtons};
use std::collections::BTreeMap;

use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::message::Message;
use bevy::prelude::*;

use ambition_combat::impact_hitstop::ImpactHitstop;
use ambition_characters::control::{DrivingParticipant, PlayerSlot, SlotInteractionState};
use ambition_platformer2d_core::{ConfirmedFrameBoundary, ControlFrame, RoomConfirmations};
use ambition_platformer2d_runtime::rollback::room_snapshot::{RoomSnapshot, RoomSnapshotRows};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_time::time_control::RequestedClockScale;
use ambition_time::{ClockState, DayClock, GameplayElapsed, SimTick, WorldTime};

use crate::GuestSeat;

/// The input age limit in ticks. Older network samples are rejected. An
/// admitted input without a saved tick applies from the next host tick.
pub const REWIND_HORIZON: u64 = 60;
// The room stores keep their decisions and writes for the shared horizon, so
// a replay that reached further could cross a retired row (CW2).
const _: () = assert!(REWIND_HORIZON <= ambition_platformer2d_shared_tangle::lifecycle::ROOM_REWIND_HORIZON_TICKS);

/// Predict guest controls on the host and correct them with room replay.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct RewindsGuestRooms;

/// What the room rollback host did, for a caller to read.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoomRollbackStats {
    /// Room rewinds for a late input that differed from the one used.
    pub rewinds: u32,
    /// Ticks re-simulated by those rewinds.
    pub replayed: u32,
    /// Admitted late inputs that could not rewind and apply on the next tick.
    pub not_rewound: u32,
    /// The tick the latest rewind replayed from.
    pub last_rewound_from: Option<u64>,
    /// Late inputs dropped because they name a tick before their seat's room
    /// changed: they belong to a history the crossing retired (also counted
    /// in `not_rewound`).
    pub before_the_cut: u32,
    /// Room crossings a corrected replay took back before they were decided.
    pub crossings_retracted: u32,
}

/// The shared clock at the start of a tick: the timeline, the frame's time,
/// the day, the scale, the session's elapsed seconds, the impact freeze, and
/// the scale the clock is easing toward, and the seats' gestures. A slowdown
/// is a target the clock holds until another request: a request the replay
/// takes back must take its target back with it, or the restored scale eases
/// toward it again. A gesture (an interact buffer, a double tap) is timed on
/// the clock too; `rewind_room` keeps the live gestures of the seats outside
/// the room, which the replay does not run.
/// The freeze is an expiry against the timeline that stops the shared clock
/// while one room is live: a connect the replay takes back must take its
/// freeze back with it. Possession is each seat's too (the body it drives, the
/// hold that takes another), and `rewind_room` keeps it live for the seats
/// outside the room, as it keeps their gestures. Last, the resources that keep
/// a value for each live room: a rewind puts back the value of its own room.
#[derive(Clone)]
pub(crate) struct Clock(
    SimTick,
    WorldTime,
    DayClock,
    ClockState,
    GameplayElapsed,
    ImpactHitstop,
    RequestedClockScale,
    SlotInteractionState,
    ambition_platformer2d_actor::control::possession::PossessionState,
    ambition_platformer2d_shared_tangle::lifecycle::SavedRoomStores,
);

pub(crate) fn clock(world: &World) -> Option<Clock> {
    Some(Clock(
        *world.get_resource::<SimTick>()?,
        *world.get_resource::<WorldTime>()?,
        *world.get_resource::<DayClock>()?,
        *world.get_resource::<ClockState>()?,
        *ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<GameplayElapsed>(world)?,
        world.get_resource::<ImpactHitstop>().copied().unwrap_or_default(),
        world.get_resource::<RequestedClockScale>().copied().unwrap_or_default(),
        world.get_resource::<SlotInteractionState>().copied().unwrap_or_default(),
        world.get_resource::<ambition_platformer2d_actor::control::possession::PossessionState>().cloned().unwrap_or_default(),
        ambition_platformer2d_shared_tangle::lifecycle::save_room_stores(world),
    ))
}

fn set_clock(world: &mut World, clock: Clock) {
    world.insert_resource(clock.0);
    world.insert_resource(clock.1);
    world.insert_resource(clock.2);
    world.insert_resource(clock.3);
    world.insert_resource(clock.5);
    if let Some(mut target) = world.get_resource_mut::<RequestedClockScale>() {
        *target = clock.6;
    }
    if let Some(mut gestures) = world.get_resource_mut::<SlotInteractionState>() {
        *gestures = clock.7;
    }
    if let Some(mut possession) = world.get_resource_mut::<ambition_platformer2d_actor::control::possession::PossessionState>() {
        *possession = clock.8;
    }
    if let Some(mut elapsed) =
        ambition_platformer2d_shared_tangle::lifecycle::session_world_component_mut::<GameplayElapsed>(world)
    {
        *elapsed = clock.4;
    }
}

/// What a rewind of `room` puts back and replays: its population, and the mode
/// owners when the first player is in it.
///
/// A mode owner (a level's clock, its lives) is in no room, and it is the first
/// player's run. Where that player's room replays, the owner goes back with it
/// and steps again. In a replay of another room it is hidden with the rooms
/// that do not step, so its clock does not run twice.
pub(crate) fn room_members(world: &mut World, room: LiveRoomInstance) -> Vec<Entity> {
    let mut members = ambition_platformer2d_shared_tangle::lifecycle::room_scope_members(world, room);
    let first_player_is_here = world
        .query_filtered::<&InRoomInstance, With<ambition_platformer2d_shared_tangle::markers::PrimaryPlayer>>()
        .iter(world)
        .any(|at| at.0 == room);
    if first_player_is_here {
        members.extend(mode_owners(world));
    }
    members
}

fn mode_owners(world: &mut World) -> Vec<Entity> {
    world.query_filtered::<Entity, With<ambition_platformer2d_shared_tangle::lifecycle::ModeVisit>>().iter(world).collect()
}

/// The host's record of each guest seat's inputs and each guest room's saves.
#[derive(Resource, Default)]
pub(crate) struct GuestInputs {
    last_sequence: BTreeMap<PlayerSlot, u64>,
    owned_since: BTreeMap<PlayerSlot, u64>,
    /// Each seat's arrived inputs, by the tick they name.
    arrived: BTreeMap<PlayerSlot, BTreeMap<u64, ControlFrame>>,
    /// The input each guest seat was driven with, by tick.
    used: BTreeMap<PlayerSlot, BTreeMap<u64, ControlFrame>>,
    /// What each host seat in a guest's room was handed, by tick.
    local: BTreeMap<PlayerSlot, BTreeMap<u64, ControlFrame>>,
    /// While a rewind replays: host seats take their records.
    replaying: bool,
    /// Each guest room's state at the start of a tick, by tick.
    saved: BTreeMap<LiveRoomInstance, BTreeMap<u64, (RoomSnapshot, Clock)>>,
    /// Each cohort a direct crossing brought into a guest room (XR4), as it
    /// stood at the start of the first tick whose save holds it, kept while
    /// the room holds an older save: a replay from before the arrival puts
    /// the cohort back on that tick.
    imports: BTreeMap<LiveRoomInstance, Vec<(u64, RoomSnapshot)>>,
    /// The live checkpoint commits read so far.
    commits: bevy::ecs::message::MessageCursor<ambition_platformer2d_shared_tangle::lifecycle::CheckpointCommitted>,
    /// The lifecycle operation under way (its recording frame) and the rooms
    /// it touches, taken on live ticks (ISL-3a).
    crossing: Option<(i32, ambition_platformer2d_session::room_preparation::TransferFootprint)>,
    /// Each guest seat's live room, the tick it was first driven there, and
    /// whether it came there from another room.
    member_since: BTreeMap<PlayerSlot, (LiveRoomInstance, u64, bool)>,
    /// Each guest seat's rooms in order, each from the first tick it was
    /// driven there, kept back to the rewind horizon (ISL-3b): the rooms its
    /// late input can still make the host replay. A seat's first room counts
    /// from the start, since its late samples there are not dropped.
    memberships: BTreeMap<PlayerSlot, Vec<(LiveRoomInstance, u64)>>,
}

impl GuestInputs {
    pub(crate) fn record(&mut self, seat: PlayerSlot, input: crate::GuestInput, now: u64) -> Option<(u64, ControlFrame)> {
        if input.tick > now.saturating_add(crate::input_clock::MAX_INPUT_LEAD + crate::input_clock::MAX_RUN_AHEAD)
            || now.saturating_sub(input.tick) > REWIND_HORIZON
            || self.last_sequence.get(&seat).is_some_and(|last| input.sequence <= *last)
        { return None; }
        self.last_sequence.insert(seat, input.sequence);
        // A stamp never goes back past the seat's latest: the confirmed-frame
        // boundary (`publish_live_boundary`) confirms each tick before it.
        let latest = self.arrived.get(&seat).and_then(|arrived| arrived.keys().next_back()).copied().unwrap_or(0);
        let tick = input.tick.max(self.owned_since.get(&seat).copied().unwrap_or(0)).max(latest);
        let frame = self.arrived.entry(seat).or_default().entry(tick).or_default();
        *frame = frame.merge_sample(input.frame);
        let frame = *frame;
        self.forget_before(now);
        Some((tick, frame))
    }

    /// The newest tick no late input can make the host replay, at the head of
    /// `tick`: for each guest seat, the tick before its latest stamped input
    /// (its stamps never go back), or before its ownership began when none
    /// has come; a tick past the rewind horizon is final whatever arrives.
    fn confirmed_through(&self, tick: u64) -> i64 {
        let now = tick as i64 - 1;
        let floor = now - REWIND_HORIZON as i64 - 1;
        self.owned_since
            .iter()
            .map(|(seat, since)| self.seat_confirmed(*seat, *since))
            .min()
            .map_or(tick as i64, |confirmed| confirmed.max(floor).min(tick as i64))
    }

    /// The newest tick of `seat` no late input of its own can reach: the tick
    /// before its latest stamp, or before its ownership began.
    fn seat_confirmed(&self, seat: PlayerSlot, since: u64) -> i64 {
        match self.arrived.get(&seat).and_then(|arrived| arrived.keys().next_back()) {
            Some(latest) => *latest as i64 - 1,
            None => since as i64 - 1,
        }
    }

    /// [`Self::confirmed_through`] for one room's history (ISL-3b/CW4): the
    /// least confirmed tick of the guest seats that drove a body in `room` at
    /// a tick they have not confirmed. A seat that has left still holds back
    /// the prefix it drove; a seat that never drove there holds back nothing.
    fn confirmed_in(&self, room: LiveRoomInstance, tick: u64) -> i64 {
        let now = tick as i64 - 1;
        let floor = now - REWIND_HORIZON as i64 - 1;
        self.owned_since
            .iter()
            .filter_map(|(seat, since)| {
                let confirmed = self.seat_confirmed(*seat, *since);
                let rooms = self.memberships.get(seat)?;
                let drove = rooms.iter().enumerate().any(|(at, (held, from))| {
                    let until = rooms.get(at + 1).map_or(i64::MAX, |(_, next)| *next as i64);
                    *held == room && *from as i64 <= tick as i64 && until > confirmed + 1
                });
                drove.then_some(confirmed)
            })
            .min()
            .map_or(tick as i64, |confirmed| confirmed.max(floor).min(tick as i64))
    }

    /// An import is kept while its room holds a save from before it: the
    /// only saves a replay could put the room back to without it.
    fn forget_settled_imports(&mut self) {
        let saved = &self.saved;
        self.imports.retain(|room, imports| {
            let oldest = saved.get(room).and_then(|saves| saves.keys().next()).copied();
            imports.retain(|(at, _)| oldest.is_some_and(|oldest| oldest < *at));
            !imports.is_empty()
        });
    }

    pub(crate) fn begin_ownership(&mut self, seat: PlayerSlot, tick: u64) {
        self.forget_seat(seat);
        self.owned_since.insert(seat, tick);
    }

    /// A session began: its ticks count from the start, so each record names
    /// a tick of the last one. The sequence numbers are the connections' and
    /// stay.
    pub(crate) fn begin_session(&mut self, seats: impl IntoIterator<Item = PlayerSlot>, tick: u64) {
        let last_sequence = std::mem::take(&mut self.last_sequence);
        let commits = std::mem::take(&mut self.commits);
        *self = Self { last_sequence, commits, ..Default::default() };
        self.owned_since.extend(seats.into_iter().map(|seat| (seat, tick)));
    }

    pub(crate) fn forget_seat(&mut self, seat: PlayerSlot) {
        self.arrived.remove(&seat);
        self.used.remove(&seat);
        self.local.remove(&seat);
        self.last_sequence.remove(&seat);
        self.owned_since.remove(&seat);
        self.member_since.remove(&seat);
        self.memberships.remove(&seat);
    }

    /// The input for `seat` on `tick`: the one it sent for that tick, or else
    /// its latest before it (the prediction).
    fn input_for(&self, seat: PlayerSlot, tick: u64) -> ControlFrame {
        self.arrived.get(&seat).map_or_else(ControlFrame::default, |history| {
            crate::input_history::predicted_input(history, tick)
        })
    }

    fn forget_before(&mut self, tick: u64) {
        let keep = tick.saturating_sub(REWIND_HORIZON);
        for history in self.local.values_mut() {
            history.retain(|at, _| *at >= keep);
        }
        for history in self.arrived.values_mut().chain(self.used.values_mut()) {
            crate::input_history::retain_input_from(history, keep);
        }
        for saves in self.saved.values_mut() {
            saves.retain(|at, _| *at >= keep);
        }
        self.forget_settled_imports();
        // A room the seat left before the horizon is past any replay.
        for rooms in self.memberships.values_mut() {
            while rooms.len() > 1 && rooms[1].1 <= keep {
                rooms.remove(0);
            }
        }
    }
}

/// Each guest seat's room, and the host seats standing in those rooms.
fn guest_rooms(world: &mut World) -> (BTreeMap<PlayerSlot, LiveRoomInstance>, Vec<PlayerSlot>) {
    let guests: Vec<PlayerSlot> = world.query::<&GuestSeat>().iter(world).map(|seat| seat.0).collect();
    let seated: Vec<(PlayerSlot, LiveRoomInstance)> = world
        .query::<(&DrivingParticipant, &InRoomInstance)>()
        .iter(world)
        .map(|(driver, room)| (driver.0, room.0))
        .collect();
    let rooms: BTreeMap<PlayerSlot, LiveRoomInstance> =
        seated.iter().filter(|(seat, _)| guests.contains(seat)).copied().collect();
    let local = seated
        .iter()
        .filter(|(seat, room)| !guests.contains(seat) && rooms.values().any(|at| at == room))
        .map(|(seat, _)| *seat)
        .collect();
    (rooms, local)
}

/// At the head of each live tick on a host that rewinds guest rooms: publish
/// the confirmed-frame boundary, so the irreversible observers (checkpoints,
/// deaths, passages, the conversation ledger, host intents, persistence) act
/// on a tick only once no late guest input can make the host replay it. A
/// replay keeps its own boundary (`rewind_room`).
pub(crate) fn publish_live_boundary(world: &mut World) {
    if !world.contains_resource::<RewindsGuestRooms>() {
        return;
    }
    let Some(inputs) = world.get_resource::<GuestInputs>() else { return };
    if inputs.replaying {
        return;
    }
    let tick = world.resource::<SimTick>().0 + 1;
    let confirmed = inputs.confirmed_through(tick);
    let session = ambition_platformer2d_shared_tangle::lifecycle::live_session_scope(world).map_or(0, |scope| scope.0);
    let boundary = ConfirmedFrameBoundary { current: tick as i32, confirmed: confirmed as i32, session };
    // Each live room's own history, for the operations that ask it
    // (ISL-3b/CW4); a room not named here answers by the boundary.
    let rooms: Vec<LiveRoomInstance> = world
        .query_filtered::<&LiveRoomInstance, With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>>()
        .iter(world)
        .copied()
        .collect();
    let inputs = world.resource::<GuestInputs>();
    let scoped = RoomConfirmations::new(
        tick as i32,
        rooms.into_iter().map(|room| (room.ordinal(), inputs.confirmed_in(room, tick) as i32)).collect(),
    );
    if world.get_resource::<ConfirmedFrameBoundary>() != Some(&boundary) {
        world.insert_resource(boundary);
    }
    if world.get_resource::<RoomConfirmations>() != Some(&scoped) {
        world.insert_resource(scoped);
    }
}

/// At the head of each tick (before the clock): drive every guest seat with
/// its input for this tick, and save each room only guests stand in.
pub(crate) fn drive_guests_and_save_rooms(world: &mut World) {
    if !world.contains_resource::<RewindsGuestRooms>() {
        return;
    }
    let tick = world.resource::<SimTick>().0 + 1;
    let (rooms, local) = guest_rooms(world);
    let mut inputs = world.remove_resource::<GuestInputs>().unwrap_or_default();
    if inputs.replaying {
        if let Some(mut boundary) = world.get_resource_mut::<ConfirmedFrameBoundary>() {
            boundary.current = tick as i32;
        }
    } else if let Some(commits) =
        world.get_resource::<bevy::ecs::message::Messages<ambition_platformer2d_shared_tangle::lifecycle::CheckpointCommitted>>()
    {
        // A checkpoint commit is the world's agreement on every room at once,
        // and every domain takes its baseline from it: a rewind to before it
        // would run the commit again with the other rooms hidden. A live
        // commit drops every room's history, so a late input for an earlier
        // tick drives its seat from the next one. A replay commits nothing:
        // the shrine and the authored checkpoint hold theirs for a live tick.
        if inputs.commits.read(commits).count() > 0 {
            inputs.saved.clear();
            inputs.imports.clear();
        }
    }
    // A lifecycle operation (a crossing, a room's reset, a return) moves or
    // rebuilds what the saves of the rooms it touches hold, and nothing else
    // (ISL-3a). Its publication waits for a live tick, never a replay, so the
    // other rooms keep recording and replaying while it is under way; at its
    // cut the history of each room it touched is retired.
    if !inputs.replaying {
        follow_the_live_cut(world, &mut inputs, &rooms, tick);
    }
    for seat in rooms.keys() {
        let frame = inputs.input_for(*seat, tick);
        inputs.used.entry(*seat).or_default().insert(tick, frame);
        ambition_platformer2d_runtime::input_drive::drive_slot_frame(world, *seat, frame);
    }
    // A host seat in a guest's room is given its admitted input again when
    // the tick is replayed. It was recorded at the admitted cut
    // (`record_local_seats_at_the_admitted_cut`), after every local producer
    // published, and a replay acquires no new external sample.
    if inputs.replaying {
        for seat in &local {
            let recorded = inputs.local.get(seat).and_then(|record| record.get(&tick)).copied().unwrap_or_default();
            if let Some(mut latches) = world.get_resource_mut::<ambition_characters::control::SlotControlLatches>() {
                latches.reset(*seat);
            }
            ambition_platformer2d_runtime::input_drive::drive_slot_frame(world, *seat, recorded);
        }
    }
    if let (Some(rows), Some(now)) = (world.remove_resource::<RoomSnapshotRows>(), clock(world)) {
        let mut guest_rooms: Vec<LiveRoomInstance> = rooms.values().copied().collect();
        guest_rooms.sort();
        guest_rooms.dedup();
        for room in guest_rooms {
            let entities = room_members(world, room);
            let snapshot = rows.save(world, &entities);
            inputs.saved.entry(room).or_default().insert(tick, (snapshot, now.clone()));
        }
        // Hidden rooms still have guests and rollback history during replay.
        if !inputs.replaying {
            inputs.saved.retain(|room, _| rooms.values().any(|at| at == room));
            inputs.forget_settled_imports();
        }
        world.insert_resource(rows);
    }
    inputs.forget_before(tick);
    world.insert_resource(inputs);
}

/// At the admitted cut (`AdmittedSeatInput`) of a live tick: record what each
/// host seat in a guest's room was admitted with, so a replay of that room
/// gives it the same frame. Taken here and not at the tick head because a
/// local producer (fixed autoplay) publishes inside `PlayerInput`; at the
/// head the seat still held the previous sample. A device host folds presses
/// into latches; a host without them (headless drivers) has the seat's raw
/// row.
pub(crate) fn record_local_seats_at_the_admitted_cut(world: &mut World) {
    use ambition_characters::control::{SeatRawFrames, SlotControlLatches};
    if !world.contains_resource::<RewindsGuestRooms>()
        || world.get_resource::<GuestInputs>().is_none_or(|inputs| inputs.replaying)
    {
        return;
    }
    let tick = world.resource::<SimTick>().0;
    let (_, local) = guest_rooms(world);
    let given: Vec<(PlayerSlot, ControlFrame)> = local
        .into_iter()
        .map(|seat| {
            let frame = match world.get_resource::<SlotControlLatches>() {
                Some(latches) => latches.peek(seat),
                None => world.get_resource::<SeatRawFrames>().map(|raw| raw.get(seat)).unwrap_or_default(),
            };
            (seat, frame)
        })
        .collect();
    let mut inputs = world.resource_mut::<GuestInputs>();
    for (seat, frame) in given {
        inputs.local.entry(seat).or_default().insert(tick, frame);
    }
}

/// On a live tick, before anything reads the histories: follow the lifecycle
/// operation under way and each guest seat's room. `next` is the first tick a
/// seat that changed rooms is driven in its new one. Both the arrival of late
/// inputs and the tick head ask this, because an operation publishes inside a
/// tick and the next arrivals are taken before the next tick's head.
fn follow_the_live_cut(
    world: &mut World,
    inputs: &mut GuestInputs,
    rooms: &BTreeMap<PlayerSlot, LiveRoomInstance>,
    next: u64,
) {
    track_the_lifecycle_operation(world, inputs);
    // A direct crossing (an NPC's own, XR4) is published at once. The room
    // it took a body from loses its history from before it: a replay there
    // would bring the body back. The room it brought the body into keeps its
    // history and records the import, so a replay from before the arrival
    // puts the cohort back on the tick it arrived.
    let cuts = world
        .get_resource_mut::<ambition_platformer2d_shared_tangle::lifecycle::DirectCrossingCuts>()
        .map(|mut cuts| std::mem::take(&mut *cuts))
        .unwrap_or_default();
    for room in &cuts.cut {
        inputs.saved.remove(room);
        inputs.imports.remove(room);
    }
    if let Some(rows) = world.get_resource::<RoomSnapshotRows>() {
        for (room, cohort) in cuts.imports {
            if cuts.cut.contains(&room) || !inputs.saved.contains_key(&room) {
                continue;
            }
            // A member gone or moved on since is not part of what arrived
            // here.
            let arrived: Vec<Entity> = cohort
                .into_iter()
                .filter(|member| world.get::<InRoomInstance>(*member).is_some_and(|at| at.0 == room))
                .collect();
            if !arrived.is_empty() {
                inputs.imports.entry(room).or_default().push((next, rows.save(world, &arrived)));
            }
        }
    }
    for (seat, room) in rooms {
        match inputs.member_since.get(seat) {
            Some((at, _, _)) if at == room => {}
            previous => {
                let moved = previous.is_some();
                inputs.member_since.insert(*seat, (*room, next, moved));
                inputs.memberships.entry(*seat).or_default().push((*room, if moved { next } else { 0 }));
            }
        }
    }
}

/// Follow the lifecycle operation under way on a live tick. While it is
/// pending its footprint is taken again each tick (a seat can walk into one
/// of its rooms). When it leaves the slot without a withdrawal, it was
/// published or refused: the cut. Each room it touched loses its history from
/// before the cut, which a replay could not reproduce (a member came or went,
/// or the room was rebuilt). A refused operation changed nothing, and its
/// rooms lose only their chance to correct a late input before the cut: those
/// inputs drive their seats from the next tick, the declared policy.
fn track_the_lifecycle_operation(world: &mut World, inputs: &mut GuestInputs) {
    use ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit;
    let (pending, withdrawn) = match world.get_resource::<PendingLifecycleCommit>() {
        Some(slot) => (slot.peek().map(|intent| intent.frame), slot.withdrawn.as_ref().map(|withdrawn| withdrawn.recorded_on)),
        None => (None, None),
    };
    if let Some((frame, footprint)) = inputs.crossing.take() {
        if pending == Some(frame) {
            // Still pending: widen with what it touches now.
            let mut footprint = footprint;
            if let Some(now) = ambition_platformer2d_session::room_preparation::pending_transfer_footprint(world) {
                footprint.sources.extend(now.sources);
                footprint.rooms.extend(now.rooms);
            }
            inputs.crossing = Some((frame, footprint));
            return;
        }
        if withdrawn != Some(frame) {
            for room in &footprint.rooms {
                inputs.saved.remove(room);
            }
        }
    }
    if let Some(frame) = pending {
        inputs.crossing = ambition_platformer2d_session::room_preparation::pending_transfer_footprint(world)
            .map(|footprint| (frame, footprint));
    }
}

/// A replay of `room` from `tick` decides again what that room decided since.
/// A pending operation it recorded then is not yet confirmed (no rewind
/// reopens a confirmed tick), so it is taken back, and the replay records it
/// again only if the corrected inputs still make it. Only the room that
/// decided it does this: replaying a room it merely joins or retires does not
/// run the tick that recorded it.
fn retract_an_undecided_operation(world: &mut World, room: LiveRoomInstance, tick: u64, now: u64) -> bool {
    use ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit;
    let decided_here = world
        .get_resource::<GuestInputs>()
        .and_then(|inputs| inputs.crossing.as_ref())
        .is_some_and(|(_, footprint)| footprint.sources.contains(&room));
    let Some(frame) = world
        .get_resource::<PendingLifecycleCommit>()
        .and_then(|slot| slot.peek())
        .map(|intent| intent.frame)
        .filter(|frame| decided_here && *frame >= tick as i32)
    else {
        return false;
    };
    world.resource_mut::<PendingLifecycleCommit>().retract_recorded_on(frame, now as i32)
}

/// Take each arrived input into the record, and rewind each guest room whose
/// past input arrived different from the one used. Each arrival carries the
/// tick's whole frame as recorded and the sample that just came: a replay
/// needs the whole tick, and an input that cannot replay delivers only the
/// sample, because the earlier samples of its tick have already run.
pub(crate) fn take_arrived_inputs(world: &mut World, arrived: Vec<(PlayerSlot, u64, ControlFrame, ControlFrame)>) {
    let now = world.resource::<SimTick>().0;
    let (rooms, _) = guest_rooms(world);
    let mut inputs = world.remove_resource::<GuestInputs>().unwrap_or_default();
    if !inputs.replaying && world.contains_resource::<RewindsGuestRooms>() {
        follow_the_live_cut(world, &mut inputs, &rooms, now + 1);
    }
    let mut stats = world.remove_resource::<RoomRollbackStats>().unwrap_or_default();
    let mut rewind: BTreeMap<LiveRoomInstance, u64> = BTreeMap::new();
    let mut unseated = BTreeMap::<PlayerSlot, ControlFrame>::new();
    let mut awaiting_replay: Vec<(LiveRoomInstance, PlayerSlot, u64, ControlFrame)> = Vec::new();
    for (seat, tick, frame, sample) in arrived {
        // A tick before the seat came into its room belongs to the history
        // its crossing retired: it must not run in the room the body is in
        // now. Dropped, the declared disposition.
        let before_the_cut = inputs
            .member_since
            .get(&seat)
            .is_some_and(|(room, since, moved)| *moved && rooms.get(&seat) == Some(room) && tick < *since);
        if before_the_cut {
            stats.before_the_cut += 1;
            stats.not_rewound += 1;
            continue;
        }
        if !rooms.contains_key(&seat) {
            let pending = unseated.entry(seat).or_default();
            *pending = pending.merge_sample(sample);
        }
        // A seat without a room, or a tick at the oldest boundary, has no
        // saved state to replay. Its input applies from the next tick.
        let rewindable = rooms.contains_key(&seat) && now.saturating_sub(tick) < REWIND_HORIZON;
        if !rewindable && tick <= now {
            stats.not_rewound += 1;
        }
        let tick = if rewindable { tick } else { tick.max(now + 1) };
        if !rewindable {
            let applied = inputs.arrived.entry(seat).or_default().entry(tick).or_default();
            *applied = applied.merge_sample(sample);
        }
        if tick > now {
            continue;
        }
        let used = inputs.used.get(&seat).and_then(|used| used.get(&tick)).copied();
        if used.is_none_or(|used| used == frame) {
            continue;
        }
        if let Some(room) = rooms.get(&seat) {
            let earliest = rewind.entry(*room).or_insert(tick);
            *earliest = (*earliest).min(tick);
            awaiting_replay.push((*room, seat, tick, sample));
        }
    }
    world.insert_resource(inputs);
    for (seat, frame) in unseated {
        ambition_platformer2d_runtime::input_drive::drive_slot_frame(world, seat, frame);
    }
    // A crossing spans rooms, and a replay hides every room but one; its
    // preparation and publication wait for the live tick after the replay
    // (ISL-3a), so a room replays whether or not one is under way. While a
    // registered refusal holds (a match), a late input drives the seat from
    // the next tick instead.
    let refused = ambition_platformer2d_shared_tangle::lifecycle::room_replay_refusal(world).is_some();
    for (room, tick) in rewind {
        if refused {
            stats.not_rewound += 1;
            deliver_on_the_next_tick(world, room, &awaiting_replay, now);
            continue;
        }
        if retract_an_undecided_operation(world, room, tick, now) {
            stats.crossings_retracted += 1;
        }
        let replayed = rewind_room(world, room, tick, now);
        match replayed {
            Some(ticks) => {
                stats.rewinds += 1;
                stats.replayed += ticks;
                stats.last_rewound_from = Some(tick);
            }
            None => {
                stats.not_rewound += 1;
                deliver_on_the_next_tick(world, room, &awaiting_replay, now);
            }
        }
    }
    world.insert_resource(stats);
}

/// The late inputs of a room that could not replay drive their seats from the
/// next tick. Each seat's past is put back to what ran, so a later replay
/// across that tick reproduces it rather than firing the late press twice,
/// and only the late samples move: the earlier samples of their tick already
/// ran. Their levels are the newest, and their edges fire once.
fn deliver_on_the_next_tick(
    world: &mut World,
    room: LiveRoomInstance,
    awaiting: &[(LiveRoomInstance, PlayerSlot, u64, ControlFrame)],
    now: u64,
) {
    let mut inputs = world.resource_mut::<GuestInputs>();
    for (_, seat, tick, sample) in awaiting.iter().filter(|(at, ..)| *at == room) {
        if let Some(ran) = inputs.used.get(seat).and_then(|used| used.get(tick)).copied() {
            inputs.arrived.entry(*seat).or_default().insert(*tick, ran);
        }
        let next = inputs.arrived.entry(*seat).or_default().entry(now + 1).or_default();
        *next = next.merge_sample(*sample);
    }
}

/// A room crossing recorded and not yet begun, or begun and not yet
/// committed.
pub(crate) fn a_crossing_is_under_way(world: &World) -> bool {
    world
        .get_resource::<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>()
        .is_some_and(|pending| pending.peek().is_some())
        || world
            .get_resource::<ambition_platformer2d_runtime::room_transition::RoomTransitionLoadState>()
            .is_some_and(|load| load.active.is_some())
}

/// Put `room` back to the start of `tick` and replay it to `now`, the other
/// rooms hidden. `None` when the room holds no save for `tick`.
/// What the host retains of each guest room's history (ISL-4): the room,
/// its saved ticks, and the entities and rows of its newest save.
pub fn retained_room_history(world: &World) -> Vec<(LiveRoomInstance, usize, usize, usize)> {
    let Some(inputs) = world.get_resource::<GuestInputs>() else { return Vec::new() };
    inputs
        .saved
        .iter()
        .map(|(room, saves)| {
            let newest = saves.values().next_back().map(|(snapshot, _)| (snapshot.entities().len(), snapshot.rows()));
            let (entities, rows) = newest.unwrap_or_default();
            (*room, saves.len(), entities, rows)
        })
        .collect()
}

fn rewind_room(world: &mut World, room: LiveRoomInstance, tick: u64, now: u64) -> Option<u32> {
    let (mut snapshot, at) = {
        let mut inputs = world.resource_mut::<GuestInputs>();
        let saves = inputs.saved.get_mut(&room)?;
        let saved = saves.remove(&tick)?;
        // The replay saves each tick again as it runs it.
        saves.retain(|at, _| *at < tick);
        saved
    };
    if !world.contains_resource::<RoomSnapshotRows>() {
        return None;
    }
    // The cohorts that arrived after the save: the replay puts each back on
    // its tick. Every import stays recorded for a later replay.
    let mut imports = world.resource_mut::<GuestInputs>().imports.remove(&room).unwrap_or_default();
    let replaying = |world: &mut World, on: bool| world.resource_mut::<GuestInputs>().replaying = on;
    let (later, earlier): (Vec<_>, Vec<_>) = std::mem::take(&mut imports).into_iter().partition(|(arrived, _)| *arrived > tick);
    let mut later = later;
    let ticks = replay_room(world, room, &mut snapshot, at, tick, now, replaying, &mut later, |_| {});
    imports.extend(earlier);
    imports.extend(later);
    imports.sort_by_key(|(arrived, _)| *arrived);
    if !imports.is_empty() {
        world.resource_mut::<GuestInputs>().imports.insert(room, imports);
    }
    Some(ticks)
}

/// Put `room` back to `snapshot` (its state at the start of `tick`, with the
/// clock `at`), let `correct` write what is known better than the save, and
/// replay the room alone to `now`: the other rooms hidden, its world writes
/// since the save retracted, the input tables as they stood put back after.
/// `replaying` marks the replay for the caller's own tick head. `imports` are
/// the cohorts that came into the room after the save, each with the first
/// tick whose start holds it (XR4): hidden until that tick, then put back as
/// they arrived. Returns the ticks replayed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn replay_room(
    world: &mut World,
    room: LiveRoomInstance,
    snapshot: &mut RoomSnapshot,
    at: Clock,
    tick: u64,
    now: u64,
    replaying: fn(&mut World, bool),
    imports: &mut [(u64, RoomSnapshot)],
    correct: impl FnOnce(&mut World),
) -> u32 {
    let rows = world.remove_resource::<RoomSnapshotRows>().expect("the caller checked the room rows");
    let members = room_members(world, room);
    // On a guest, a body built from the host's word after the save (its
    // spawn row or its recipe) is not in the guest's history, and no replayed
    // tick makes it again. The restore leaves it as it stands, and the
    // replay hides it with the other rooms: it stands at now after the
    // replay as it did before.
    let arrived: Vec<Entity> = members
        .iter()
        .copied()
        .filter(|body| {
            // A mode owner is of the session, not of the room: one the save
            // does not hold stands as it is.
            !snapshot.entities().contains(body)
                && (crate::built_from_the_hosts_word(world, *body)
                    || world.get::<ambition_platformer2d_shared_tangle::lifecycle::ModeVisit>(*body).is_some())
        })
        .collect();
    let imported: Vec<Entity> = imports.iter().flat_map(|(_, cohort)| cohort.entities().iter().copied()).collect();
    let entities: Vec<Entity> = members.into_iter().filter(|body| !arrived.contains(body) && !imported.contains(body)).collect();
    let restored = rows.restore(world, snapshot, &entities);
    world.insert_resource(rows);
    // A body built from the host's word that is gone since the save took its
    // transport with it: the host's word no longer holds it, and a stand-in
    // would live on with nothing to retire it.
    let retired: Vec<Entity> = world.get_resource::<crate::row_recipes::RetiredHostBodies>().map_or_else(Vec::new, |retired| {
        restored.recreated.iter().filter(|(saved, _)| retired.holds(*saved)).map(|(_, again)| *again).collect()
    });
    for stand_in in retired {
        world.despawn(stand_in);
    }
    ambition_platformer2d_shared_tangle::lifecycle::with_room_replay(world, room, |world| {
        replay_room_ticks(world, room, at, tick, now, replaying, correct, arrived, imports)
    })
}

/// `correct` runs once the room and its clock stand at the save, so it is
/// the last word at the cut: the clock restore puts back the seats'
/// possession of that tick, and a correction can admit a newer one.
/// `arrived` is hidden through the replay with the other rooms; each import
/// until its tick.
#[allow(clippy::too_many_arguments)]
fn replay_room_ticks(
    world: &mut World,
    room: LiveRoomInstance,
    at: Clock,
    tick: u64,
    now: u64,
    replaying: fn(&mut World, bool),
    correct: impl FnOnce(&mut World),
    arrived: Vec<Entity>,
    imports: &mut [(u64, RoomSnapshot)],
) -> u32 {
    let live_gestures = world.get_resource::<SlotInteractionState>().copied();
    let live_possession = world.get_resource::<ambition_platformer2d_actor::control::possession::PossessionState>().cloned();
    let saved_at = at.0 .0;
    ambition_platformer2d_shared_tangle::lifecycle::restore_room_stores(world, room, &at.9);
    set_clock(world, at);
    correct(world);
    ambition_platformer2d_shared_tangle::lifecycle::retract_room_writes(world, room, saved_at);
    let others: Vec<LiveRoomInstance> = world
        .query::<&LiveRoomInstance>()
        .iter(world)
        .copied()
        .filter(|other| *other != room)
        .collect();
    let mut hidden = arrived;
    for other in others {
        hidden.extend(ambition_platformer2d_shared_tangle::lifecycle::room_scope_members(world, other));
    }
    let members = room_members(world, room);
    hidden.extend(mode_owners(world).into_iter().filter(|owner| !members.contains(owner)));
    for entity in &hidden {
        world.entity_mut(*entity).insert(Disabled);
    }
    for entity in imports.iter().flat_map(|(_, cohort)| cohort.entities().iter().copied()) {
        if let Ok(mut entity) = world.get_entity_mut(entity) {
            entity.insert(Disabled);
        }
    }
    // The replay drives the host seats with their records; the frame being
    // run keeps what its devices gave it.
    let latches = world.get_resource::<ambition_characters::control::SlotControlLatches>().copied();
    let raw = world.get_resource::<ambition_characters::control::SeatRawFrames>().copied();
    let slots = world.get_resource::<ambition_characters::control::SlotControls>().copied();
    replaying(world, true);
    // The replayed ticks are not confirmed while they run: an irreversible
    // act the replay records (a crossing, which needs the rooms hidden here)
    // waits for the first live tick after it. Nor is anything the live
    // boundary had not confirmed: another guest's input can still be late.
    let session = ambition_platformer2d_shared_tangle::lifecycle::live_session_scope(world).map_or(0, |scope| scope.0);
    let live = world.remove_resource::<ConfirmedFrameBoundary>();
    // A replay asks no room's own history: every room answers by the
    // replay's boundary.
    let live_rooms = world.remove_resource::<RoomConfirmations>();
    let confirmed = live.map_or(tick as i32 - 1, |live| live.confirmed.min(tick as i32 - 1));
    world.insert_resource(ConfirmedFrameBoundary { current: tick as i32, confirmed, session });
    let mut ticks = 0;
    while world.resource::<SimTick>().0 < now {
        // The step about to run is the next tick: the shared stores a replay
        // reads present themselves as they stood when it ran live.
        let next = world.resource::<SimTick>().0 + 1;
        for (_, cohort) in imports.iter_mut().filter(|(arrived, _)| *arrived == next) {
            bring_the_import_back(world, cohort);
        }
        ambition_platformer2d_shared_tangle::lifecycle::present_room_replay_views(world, Some(next));
        run_one_tick(world);
        ticks += 1;
        if world.resource::<SimTick>().0 < next {
            // The step ran no simulation, so another one would not either.
            bevy::log::error!("a replay of room {room:?} stopped at tick {}, before {now}: the simulation did not step", next - 1);
            break;
        }
    }
    ambition_platformer2d_shared_tangle::lifecycle::present_room_replay_views(world, None);
    replaying(world, false);
    world.remove_resource::<ConfirmedFrameBoundary>();
    if let Some(live_rooms) = live_rooms {
        world.insert_resource(live_rooms);
    }
    match live {
        // The live boundary stands again; the next live tick publishes anew.
        Some(live) => world.insert_resource(live),
        // What the replay's verdicts were stamped with is settled now.
        None => {
            if let Some(log) = world.get_resource::<ambition_authored_logic::AuthoredVerdictLog>() {
                log.confirm_through(session, now as i32);
            }
        }
    }
    if let Some(latches) = latches {
        world.insert_resource(latches);
    }
    if let Some(raw) = raw {
        world.insert_resource(raw);
    }
    if let Some(slots) = slots {
        world.insert_resource(slots);
    }
    // The seats outside the room did not run the replayed ticks: their
    // gestures and possession are the live ones.
    let inside: Vec<PlayerSlot> = world
        .query::<(&DrivingParticipant, &InRoomInstance)>()
        .iter(world)
        .filter(|(_, at)| at.0 == room)
        .map(|(driver, _)| driver.0)
        .collect();
    if let (Some(live), Some(mut possession)) = (live_possession, world.get_resource_mut::<ambition_platformer2d_actor::control::possession::PossessionState>()) {
        for index in 0..ambition_characters::control::SlotControls::MAX_SLOTS {
            let seat = PlayerSlot(index as u8);
            if !inside.contains(&seat) && possession.get(seat) != live.get(seat) {
                *possession.get_mut(seat) = *live.get(seat);
            }
        }
    }
    if let Some(live) = live_gestures {
        if let Some(mut gestures) = world.get_resource_mut::<SlotInteractionState>() {
            for index in 0..ambition_characters::control::SlotControls::MAX_SLOTS {
                let seat = PlayerSlot(index as u8);
                if inside.contains(&seat) {
                    continue;
                }
                if let Some(row) = gestures.get_mut(seat) {
                    *row = live.get(seat);
                }
            }
        }
    }
    for entity in &hidden {
        if let Ok(mut entity) = world.get_entity_mut(*entity) {
            entity.remove::<Disabled>();
        }
    }
    ticks
}

/// Put a cohort back as it arrived, in view again: a member gone since is
/// made again, as a room restore makes a body gone since its save.
fn bring_the_import_back(world: &mut World, cohort: &mut RoomSnapshot) {
    let Some(rows) = world.remove_resource::<RoomSnapshotRows>() else { return };
    let now: Vec<Entity> = cohort.entities().iter().copied().filter(|member| world.get_entity(*member).is_ok()).collect();
    rows.restore(world, cohort, &now);
    world.insert_resource(rows);
    for member in cohort.entities() {
        if let Ok(mut member) = world.get_entity_mut(*member) {
            member.remove::<Disabled>();
        }
    }
}

/// Presentation output stays at the live boundary while a room replays.
pub(crate) fn register_presentation_replay_channels(app: &mut App) {
    struct Register;
    impl ambition_platformer2d_runtime::external_effects::PresentationEffectVisitor for Register {
        fn visit<M: Message>(&mut self, app: &mut App) {
            ambition_platformer2d_shared_tangle::lifecycle::register_room_replay_message::<M>(app);
        }
    }
    ambition_platformer2d_runtime::external_effects::for_each_presentation_effect(app, &mut Register);
}

/// Run one simulation step, as the host's own loop runs it.
pub(crate) fn run_one_tick(world: &mut World) {
    let label = world.resource::<ambition_platformer2d_shared_tangle::schedule::SimSchedule>().peek();
    if label == bevy::ecs::schedule::ScheduleLabel::intern(&FixedUpdate) {
        *world.resource_mut::<Time>() = world.resource::<Time<Fixed>>().as_generic();
        world.run_schedule(bevy::app::FixedMain);
        *world.resource_mut::<Time>() = world.resource::<Time<Virtual>>().as_generic();
    } else {
        world.run_schedule(label);
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;
    use crate::GuestInput;

    #[test]
    fn samples_share_a_tick_without_losing_edges_or_predicting_them_again() {
        let mut inputs = GuestInputs::default();
        let seat = PlayerSlot(1);
        inputs.record(seat, GuestInput { sequence: 1, tick: 100, frame: ControlFrame { axis_x: 1.0,
            buttons: ControlButtons::NONE.press(ControlButton::JUMP).hold(ControlButton::JUMP), ..Default::default()
        } }, 100).unwrap();
        inputs.record(seat, GuestInput { sequence: 2, tick: 100, frame: ControlFrame {
            buttons: ControlButtons::NONE.release(ControlButton::JUMP), ..Default::default()
        } }, 100).unwrap();
        let frame = inputs.input_for(seat, 100);
        assert!(frame.pressed(ControlButton::JUMP) && frame.released(ControlButton::JUMP));
        assert!(!frame.held(ControlButton::JUMP));
        assert_eq!(frame.axis_x, 0.0);
        assert!(!inputs.input_for(seat, 101).pressed(ControlButton::JUMP));
        assert!(!inputs.input_for(seat, 101).released(ControlButton::JUMP));
    }

    #[test]
    fn an_invalid_timestamp_cannot_allocate_input_history_or_overflow() {
        for now in [0, 100, u64::MAX - 2] {
            let mut inputs = GuestInputs::default();
            let sample = GuestInput { sequence: 1, tick: u64::MAX, frame: Default::default() };
            let accepted = inputs.record(PlayerSlot(1), sample, now).is_some();
            assert_eq!(accepted, now == u64::MAX - 2);
            assert_eq!(inputs.arrived.len(), usize::from(accepted));
        }
        let mut inputs = GuestInputs::default();
        assert!(inputs.record(PlayerSlot(1), GuestInput { sequence: 1, tick: 1, frame: Default::default() }, 100).is_none());
        assert!(inputs.arrived.is_empty() && inputs.last_sequence.is_empty());
    }

    #[test]
    fn seat_retirement_drops_prediction_and_accepts_the_new_owners_sequence() {
        let mut inputs = GuestInputs::default();
        let seat = PlayerSlot(1);
        inputs.record(seat, GuestInput { sequence: 200, tick: 100, frame: ControlFrame { axis_x: 1.0, ..Default::default() } }, 100).unwrap();
        inputs.forget_before(200);
        assert_eq!(inputs.input_for(seat, 201).axis_x, 1.0);
        inputs.begin_ownership(seat, 201);
        assert_eq!(inputs.input_for(seat, 201), ControlFrame::default());
        let (tick, _) = inputs.record(seat, GuestInput { sequence: 1, tick: 199, frame: Default::default() }, 200).unwrap();
        assert_eq!(tick, 201, "a new owner cannot rewind the previous owner's frames");
    }
}
