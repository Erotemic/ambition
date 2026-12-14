//! A guest that predicts its own body (NA-3), in production.
//!
//! With [`PredictsOwnBody`] a guest's simulation stays awake once it is
//! connected: its own seat moves on the frame its devices move it, instead
//! of a round trip later. Its own tick is the tick it stamps its input with:
//! each tick sends one [`GuestInput`] for that tick, so the host runs the
//! input on the tick the guest ran it. Each tick it saves its own room at the
//! start (`RoomSnapshotRows`, with the clock, as the host's room rollback
//! does) and notes where its own body ended the tick before.
//!
//! The host sends the guest's own body's continuation with each tick
//! ([`BodyContinuation`]): the canonical value of every row the body's next
//! steps read, dated with the host tick (HP2). When it differs from the
//! guest's own continuation of that tick (another body hit it, or an input
//! arrived late), the guest puts its room back to the save after that tick,
//! imports the continuation onto its own body, writes every other body it is
//! sent as the host had it, and replays its own inputs since: the replay is
//! the host's room rewind (`room_rollback::replay_room`) run on the guest.
//! The other bodies are the host's, written when their rows arrive and moved
//! by the guest's own simulation between. The host's body and life rows do
//! not write the guest's own body outside a correction.
//!
//! The guest's tick follows its estimate of the host tick plus its run-ahead
//! ([`crate::input_clock`]). Its first predicted tick starts from the host's
//! latest continuation of its body, at the host's tick, and runs on from
//! there. After it, a guest that falls behind runs the missing ticks
//! ([`catch_up_own_ticks`], HP3), at most [`CATCH_UP_BUDGET`] a frame, each
//! with the held levels of its last input and no new press. It does not
//! relabel its state with a tick that did not run. A guest whose lead
//! shrinks stays ahead: its inputs arrive earlier than they need to.
//!
//! The measurements are in
//! `docs/planning/engine/hosted-world-networking-experiment.md`.

use std::collections::BTreeMap;

use bevy::prelude::*;

use ambition_characters::control::{DrivingParticipant, PlayerSlot, SeatRawFrames, SlotControlLatches};
use ambition_platformer2d_core::{BodyKinematics, ControlFrame};
use ambition_platformer2d_runtime::rollback::room_snapshot::{Continuation, ContinuationUnit, RoomSnapshot, RoomSnapshotRows};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_time::SimTick;

use crate::room_rollback::{self, Clock, REWIND_HORIZON};

/// The most ticks a predicting guest runs in one frame to catch up with its
/// estimate, beyond the frame's own tick. A larger gap closes over several
/// frames.
pub const CATCH_UP_BUDGET: u64 = 8;
use crate::{BodyContinuation, BodyRow, GuestInput, HostTick, InputFromSeat, LifeRow, LocalSeat};

/// On a guest: predict its own body, and correct it by replaying its room
/// from the host's word (see the module docs). Without it a guest's
/// simulation sleeps once it is connected and it draws its own body where
/// the host's rows put it.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct PredictsOwnBody;

/// What a predicting guest did, for a caller to read.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct GuestPredictionStats {
    /// The host's continuations of the guest's own body compared with its
    /// prediction.
    pub compared: u32,
    /// Of those, the ones that differed and were corrected by a replay.
    pub corrected: u32,
    /// Ticks re-simulated by those replays.
    pub replayed: u32,
    /// Ones that differed and could not replay (no save of that tick, a
    /// crossing under way, a refusal such as a match, or a continuation this
    /// App cannot import).
    pub not_corrected: u32,
    /// The sum and the largest of the differences in the body's place (world
    /// units). A difference in another row counts zero here.
    pub correction_sum: f32,
    pub largest_correction: f32,
    /// Of the corrections, the ones where the body's place, velocity and
    /// facing agreed: only another row of its continuation differed.
    pub corrected_in_place: u32,
    /// The first differing row of the latest difference.
    pub last_difference: Option<&'static str>,
    /// Of the compared, the ones that revised a tick already compared (a
    /// host rewind with no fixed step after it, HP3).
    pub republished: u32,
    /// Times the guest's tick fell behind its estimate (after its first
    /// tick), and the ticks it ran to catch up.
    pub jumps: u32,
    pub caught_up: u32,
}

/// A predicting guest's record: its own inputs and its room's saves, by tick.
#[derive(Resource, Default)]
pub(crate) struct GuestPrediction {
    /// The seat this record is for; another seat starts a new record.
    seat: Option<PlayerSlot>,
    /// The room the saves hold; another room starts a new record.
    room: Option<LiveRoomInstance>,
    /// Each tick's own input, as sent.
    inputs: BTreeMap<u64, ControlFrame>,
    /// The own room at the start of each tick.
    saved: BTreeMap<u64, (RoomSnapshot, Clock)>,
    /// The own body at the end of each tick: its row, its continuation and
    /// its environment's.
    after: BTreeMap<u64, (BodyRow, Continuation, Continuation)>,
    /// While a correction replays: inputs come from the record.
    replaying: bool,
    /// Ticks this frame owes to catch up with the estimate, and the estimate
    /// their inputs are sampled against.
    owed: u64,
    owed_estimate: u64,
    /// While those ticks run: inputs are the held levels of the record.
    catching_up: bool,
    /// The newest publication compared (`BodyContinuation::revision`), and
    /// its tick.
    compared: Option<(u64, u64)>,
}

impl GuestPrediction {
    /// The guest predicts: its first tick has started from the host's word
    /// and it sends its own inputs, one a tick.
    pub(crate) fn started(&self) -> bool {
        !self.inputs.is_empty()
    }

    /// The input for `tick`: the one sent for it, or else the held controls
    /// of the latest before it (as the host predicts a tick with no input).
    fn input_for(&self, tick: u64) -> ControlFrame {
        crate::input_history::predicted_input(&self.inputs, tick)
    }

    fn forget_before(&mut self, tick: u64) {
        let keep = tick.saturating_sub(REWIND_HORIZON);
        crate::input_history::retain_input_from(&mut self.inputs, keep);
        self.saved.retain(|at, _| *at >= keep);
        self.after.retain(|at, _| *at >= keep);
    }
}

/// The body `seat` drives, and its room.
fn own_body(world: &mut World, seat: PlayerSlot) -> Option<(Entity, Option<LiveRoomInstance>)> {
    let mut drivers = world.query::<(Entity, &DrivingParticipant, Option<&InRoomInstance>)>();
    let mut found: Vec<(Entity, Option<LiveRoomInstance>)> = drivers
        .iter(world)
        .filter(|(_, driver, _)| driver.0 == seat)
        .map(|(entity, _, room)| (entity, room.map(|room| room.0)))
        .collect();
    found.sort_by_key(|(entity, _)| *entity);
    found.into_iter().next()
}

/// At the head of each tick of a predicting guest (before the clock): take
/// this tick's number from the input clock, drive the own seat with what the
/// devices gave (or, in a replay, with the record), send it stamped with the
/// tick, note where the own body ended the tick before, and save the room.
pub(crate) fn predict_own_tick(world: &mut World) {
    if !world.contains_resource::<PredictsOwnBody>() {
        return;
    }
    let Some(seat) = world.get_resource::<LocalSeat>().map(|seat| seat.0) else { return };
    let host = world.query::<&HostTick>().iter(world).next().map(|tick| tick.0);
    let Some(host) = host else { return };
    let mut prediction = world.remove_resource::<GuestPrediction>().unwrap_or_default();
    if prediction.seat != Some(seat) {
        prediction = GuestPrediction { seat: Some(seat), ..Default::default() };
    }
    let from = world.get_resource::<InputFromSeat>().map_or(seat, |from| from.0);
    let mut tick = world.resource::<SimTick>().0 + 1;
    if prediction.catching_up {
        // A tick the frame owes: the held levels of the last input, sent
        // stamped with this tick as the host will run it.
        let held = prediction.input_for(tick);
        ambition_platformer2d_runtime::input_drive::drive_slot_frame(world, seat, held);
        prediction.inputs.insert(tick, held);
        let estimate = prediction.owed_estimate;
        let sequence = world.resource_mut::<crate::input_clock::GuestInputClock>().sample_at(tick, estimate);
        world.write_message(GuestInput { sequence, tick, frame: held });
        world.resource_mut::<GuestPredictionStats>().caught_up += 1;
    } else if prediction.replaying {
        let recorded = prediction.input_for(tick);
        if let Some(mut latches) = world.get_resource_mut::<SlotControlLatches>() {
            latches.reset(seat);
            latches.reset(from);
        }
        if from != seat {
            if let Some(mut raw) = world.get_resource_mut::<SeatRawFrames>() {
                raw.set(from, ControlFrame::default());
            }
        }
        ambition_platformer2d_runtime::input_drive::drive_slot_frame(world, seat, recorded);
    } else {
        let elapsed = world.resource::<Time<Real>>().elapsed();
        let step = world.resource::<Time<Fixed>>().timestep();
        let (estimate, wanted) = world.resource_mut::<crate::input_clock::GuestInputClock>().wanted(host, elapsed, step);
        // The first predicted tick starts from the host's word: the own
        // body takes the continuation the host last published of it, at
        // that tick, and the guest runs on from there (HP3's start cut).
        // Until one has arrived the guest does not predict. After it the
        // guest only catches up: a stamp the host already holds would merge
        // into it, and a tick it did not run is run, not relabeled.
        if !prediction.started() {
            let Some(start) = adopt_the_hosts_start(world, seat) else {
                world.insert_resource(prediction);
                return;
            };
            prediction.compared = Some((start.revision, start.tick));
            world.resource_mut::<SimTick>().0 = start.tick;
            tick = start.tick + 1;
        }
        if tick < wanted {
            prediction.owed = (wanted - tick).min(CATCH_UP_BUDGET);
            prediction.owed_estimate = estimate;
            world.resource_mut::<GuestPredictionStats>().jumps += 1;
        }
        // The devices' seat drives the seat the host gave this guest, and
        // nothing drives the devices' own seat (on the host it is someone
        // else's).
        let given = match world.get_resource::<SlotControlLatches>() {
            Some(latches) => latches.peek(from),
            None => world.get_resource::<SeatRawFrames>().map(|raw| raw.get(from)).unwrap_or_default(),
        };
        if from != seat {
            if let Some(mut latches) = world.get_resource_mut::<SlotControlLatches>() {
                latches.reset(from);
            }
            if let Some(mut raw) = world.get_resource_mut::<SeatRawFrames>() {
                raw.set(from, ControlFrame::default());
            }
            ambition_platformer2d_runtime::input_drive::drive_slot_frame(world, seat, given);
        }
        prediction.inputs.insert(tick, given);
        let sequence = world.resource_mut::<crate::input_clock::GuestInputClock>().sample_at(tick, estimate);
        world.write_message(GuestInput { sequence, tick, frame: given });
    }
    if let Some((body, room)) = own_body(world, seat) {
        if let (Some(row), Some(rows)) =
            (world.get::<BodyKinematics>(body).map(BodyRow::of), world.remove_resource::<RoomSnapshotRows>())
        {
            let continuation = rows.continuation(world, body);
            let environment = crate::continuation::environment_of(world, &rows, body);
            world.insert_resource(rows);
            prediction.after.insert(tick - 1, (row, continuation, environment));
        }
        if prediction.room != room {
            prediction.saved.clear();
            prediction.after.clear();
            prediction.room = room;
        }
        // A crossing moves or rebuilds what a save holds (as on the host).
        if room_rollback::a_crossing_is_under_way(world) {
            prediction.saved.clear();
        } else if let (Some(room), Some(rows), Some(clock)) =
            (room, world.remove_resource::<RoomSnapshotRows>(), room_rollback::clock(world))
        {
            let entities = ambition_platformer2d_shared_tangle::lifecycle::room_scope_members(world, room);
            prediction.saved.insert(tick, (rows.save(world, &entities), clock));
            world.insert_resource(rows);
        }
    }
    prediction.forget_before(tick);
    world.insert_resource(prediction);
}

/// The host's latest continuation of the own body, imported onto it: the
/// start of a guest's prediction. `None` while none has arrived, or when
/// this App cannot import it.
fn adopt_the_hosts_start(world: &mut World, seat: PlayerSlot) -> Option<BodyContinuation> {
    let (body, room) = own_body(world, seat)?;
    let start = world.get::<BodyContinuation>(body)?.clone();
    let rows = world.remove_resource::<RoomSnapshotRows>()?;
    let adopted = import_body_and_environment(world, &rows, body, room, &start.continuation(), &start.environment());
    world.insert_resource(rows);
    adopted.then_some(start)
}

/// Whether this App can import a body's continuation and its environment.
fn admits_both(world: &World, rows: &RoomSnapshotRows, own: &Continuation, environment: &Continuation) -> bool {
    rows.admits(world, own).is_ok() && rows.admits_as(ContinuationUnit::Environment, world, environment).is_ok()
}

/// Put a body's continuation on `body` and its environment on the root of
/// its room. Nothing is written unless both are admitted.
fn import_body_and_environment(
    world: &mut World,
    rows: &RoomSnapshotRows,
    body: Entity,
    room: Option<LiveRoomInstance>,
    own: &Continuation,
    environment: &Continuation,
) -> bool {
    let root = room.and_then(|room| crate::continuation::room_root(world, room));
    if !admits_both(world, rows, own, environment) || (root.is_none() && !environment.rows.is_empty()) {
        return false;
    }
    let imported = rows.import_continuation(world, body, own).is_ok();
    match root {
        Some(root) => imported && rows.import_as(ContinuationUnit::Environment, world, root, environment).is_ok(),
        None => imported,
    }
}

/// After a predicting guest's tick: run the ticks it owes to catch up with
/// its estimate (`predict_own_tick` sets them), through the ordinary step.
/// The seats' controls are put back after, so the next frame's devices find
/// them as this frame left them.
pub(crate) fn catch_up_own_ticks(world: &mut World) {
    if !world.contains_resource::<PredictsOwnBody>() {
        return;
    }
    let Some(mut prediction) = world.get_resource_mut::<GuestPrediction>() else { return };
    let owed = std::mem::take(&mut prediction.owed);
    if owed == 0 || prediction.replaying {
        return;
    }
    prediction.catching_up = true;
    let latches = world.get_resource::<SlotControlLatches>().copied();
    let raw = world.get_resource::<SeatRawFrames>().copied();
    let slots = world.get_resource::<ambition_characters::control::SlotControls>().copied();
    for _ in 0..owed {
        room_rollback::run_one_tick(world);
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
    world.resource_mut::<GuestPrediction>().catching_up = false;
}

/// Whether two rows of one body agree, to the float noise of the wire.
fn agree(a: &BodyRow, b: &BodyRow) -> bool {
    const NOISE: f32 = 1e-4;
    (a.pos[0] - b.pos[0]).abs() <= NOISE
        && (a.pos[1] - b.pos[1]).abs() <= NOISE
        && (a.vel[0] - b.vel[0]).abs() <= NOISE
        && (a.vel[1] - b.vel[1]).abs() <= NOISE
        && a.facing == b.facing
}

/// After the host's rows are applied: compare the own body's continuation
/// with the prediction for the tick it was taken at, and on a difference put
/// the room back to the end of that tick, import the continuation onto the
/// own body, write every other body as the host has it and replay the own
/// inputs since.
pub(crate) fn reconcile_own_body(world: &mut World) {
    if !world.contains_resource::<PredictsOwnBody>() {
        return;
    }
    let Some(seat) = world.get_resource::<LocalSeat>().map(|seat| seat.0) else { return };
    let Some((body, Some(room))) = own_body(world, seat) else { return };
    let Some(sent) = world.get::<BodyContinuation>(body).cloned() else { return };
    let at = sent.tick;
    // The correction is held here, outside the population a restore can
    // replace, and is put on the body that stands for the own body after it.
    let (continuation, environment) = (sent.continuation(), sent.environment());
    let Some(mut prediction) = world.get_resource_mut::<GuestPrediction>() else { return };
    // Publication order is the revision: a tick can be published again.
    if prediction.compared.is_some_and(|(revision, _)| sent.revision <= revision) || prediction.room != Some(room) {
        return;
    }
    let Some((predicted_row, predicted, predicted_environment)) = prediction.after.get(&at).cloned() else { return };
    let republished = prediction.compared.is_some_and(|(_, tick)| tick == at);
    prediction.compared = Some((sent.revision, at));
    let agrees = continuation == predicted && environment == predicted_environment;
    let saved = if agrees {
        None
    } else {
        prediction.saved.remove(&(at + 1)).inspect(|_| {
            // The replay saves and notes each tick again as it runs it.
            prediction.saved.retain(|tick, _| *tick <= at);
            prediction.after.retain(|tick, _| *tick <= at);
        })
    };
    let mut stats = world.resource_mut::<GuestPredictionStats>();
    stats.compared += 1;
    stats.republished += u32::from(republished);
    if agrees {
        return;
    }
    let (difference, admitted) = match world.get_resource::<RoomSnapshotRows>() {
        Some(rows) => (
            rows.differing_row(&continuation, &predicted).or_else(|| rows.differing_row(&environment, &predicted_environment)),
            admits_both(world, rows, &continuation, &environment),
        ),
        None => (None, false),
    };
    world.resource_mut::<GuestPredictionStats>().last_difference = difference;
    let refused = !admitted
        || room_rollback::a_crossing_is_under_way(world)
        || ambition_platformer2d_shared_tangle::lifecycle::room_replay_refusal(world).is_some();
    let Some((mut snapshot, clock)) = saved.filter(|_| !refused) else {
        world.resource_mut::<GuestPredictionStats>().not_corrected += 1;
        return;
    };
    let host_row = world.get::<BodyRow>(body).copied().unwrap_or(predicted_row);
    let error = Vec2::from_array(host_row.pos).distance(Vec2::from_array(predicted_row.pos));
    let in_place = agree(&host_row, &predicted_row);
    let now = world.resource::<SimTick>().0;
    let replaying = |world: &mut World, on: bool| world.resource_mut::<GuestPrediction>().replaying = on;
    let ticks = room_rollback::replay_room(world, room, &mut snapshot, clock, at + 1, now, replaying, |world| {
        let own = own_body(world, seat).map(|(body, _)| body);
        // Every other body the host sends, as the host had it at `at`.
        let mut sent = world.query::<(Entity, &BodyRow, &mut BodyKinematics, Option<&LifeRow>, Option<&mut ambition_characters::actor::BodyHealth>)>();
        for (entity, row, mut kinematics, life, health) in sent.iter_mut(world) {
            if Some(entity) == own {
                continue;
            }
            row.write_into(&mut kinematics);
            if let (Some(life), Some(mut health)) = (life, health) {
                life.write_into(&mut health, None);
            }
        }
        if let Some(own) = own {
            world.resource_scope::<RoomSnapshotRows, _>(|world, rows| {
                let imported = import_body_and_environment(world, &rows, own, Some(room), &continuation, &environment);
                assert!(imported, "the continuation and its environment were admitted before the restore");
            });
        }
    });
    let mut stats = world.resource_mut::<GuestPredictionStats>();
    stats.corrected += 1;
    stats.replayed += ticks;
    stats.correction_sum += error;
    stats.largest_correction = stats.largest_correction.max(error);
    if in_place {
        stats.corrected_in_place += 1;
    }
}
