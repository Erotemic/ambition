//! Named world values: state the durable save keeps and every room reads.
//!
//! A script writes one with `set_world_value` or `add_world_count`. The
//! world domain applies a write on a tick no room can simulate again, the
//! rule `world_posts` keeps for signals: under one rollback authority (local
//! play, GGRS) that is the writing tick itself; a room that rewinds alone
//! (SIMULATION-ISLANDS) has its write held until the confirmed boundary
//! passes the writing tick, and a rewind of that room takes back what it
//! wrote after its save. A held write's writer hears `Admitted`, which is not
//! terminal, then the world's decision under the same ticket: `Applied`, or
//! the refusal the write meets then (a compare-and-set whose revision another
//! write changed). A replay of the writer's room tells it that decision again
//! on the tick it was first told. So a value is never written by a tick that is later
//! simulated differently, and the save, which a room replay does not rewind,
//! is its store.
//!
//! Each applied write is queued in the session's change mailbox, a rollback
//! component of the session root, and the next actor read cut invokes the
//! entries whose `world_value_changed` selector is the key, at the session.
//!
//! A held write is read from the tick after it applies, by every reader and in
//! every history. A room that rewinds alone and replays a tick up to it reads
//! the value it read live (CW3): the world keeps what each applied write
//! replaced for as long as a room can rewind, and a read asks for the value as
//! of its tick ([`value_as_read`]). So a replay meets the original sequence,
//! not the latest value another room has since made.

use ambition_extension_sdk::{action::ActionStage, phases::ACTOR_THINK, script::ScriptValue};
use ambition_platformer2d_core::snapshot::{Reader, SnapshotState, put_bytes};
use ambition_platformer2d_shared_tangle::action_results::{begin_action_request, declare_action_domain,
    publish_outcome, ActionCancellationPolicy, ActionOutcome};
use ambition_platformer2d_shared_tangle::lifecycle::*;
use ambition_world_port::behavior::*;
use bevy::prelude::*;

/// The most world values the save keeps.
pub const MAX_WORLD_VALUES: usize = 256;
/// The most writes held for confirmation at once.
pub const MAX_HELD_WORLD_WRITES: usize = 64;
/// The largest encoded world value.
pub const MAX_WORLD_VALUE_BYTES: u32 = 1024;
/// The most changes one session's mailbox holds between two read cuts.
pub const MAX_PENDING_WORLD_CHANGES: usize = 64;

#[derive(Clone, Debug)]
enum Write { Set { value: ScriptValue, expect: Option<u32> }, Add(i32) }

/// The outcomes of a world-value write, as its writer hears them.
pub mod outcomes {
    use super::{ActionOutcome, ActionStage};
    pub const SET: ActionOutcome = ActionOutcome { code: "world_value_set", stage: ActionStage::Applied, terminal: true,
        subjects: &[], meaning: "the world applied the value" };
    pub const ADDED: ActionOutcome = ActionOutcome { code: "world_count_added", stage: ActionStage::Applied, terminal: true,
        subjects: &[], meaning: "the world added to the count" };
    pub const HELD: ActionOutcome = ActionOutcome { code: "world_value_held", stage: ActionStage::Admitted, terminal: false,
        subjects: &[], meaning: "held until the writing room's tick is confirmed; the world's decision follows under the same ticket" };
    pub const INVALID_KEY: ActionOutcome = ActionOutcome::refusal("invalid_world_key", "the key is not 1 to 48 of a-z, 0-9, _, . and -");
    pub const VALUE_BOUND: ActionOutcome = ActionOutcome::refusal("world_value_bound", "the encoded value is larger than 1024 bytes");
    pub const QUEUE_FULL: ActionOutcome = ActionOutcome::refusal("world_write_queue_full", "64 writes already wait for confirmation");
    pub const NO_AUTHORITY: ActionOutcome = ActionOutcome::refusal("writer_without_authority", "the writer belongs to no rollback authority");
    pub const NO_SAVE: ActionOutcome = ActionOutcome::refusal("no_world_save", "no save layer is installed");
    pub const STORE_FULL: ActionOutcome = ActionOutcome::refusal("world_value_store_full", "the save already keeps 256 world values");
    pub const REVISION_CHANGED: ActionOutcome = ActionOutcome::refusal("revision_changed", "another write changed the revision the write expected");
    pub const OVERFLOW: ActionOutcome = ActionOutcome::refusal("world_count_overflow", "the count would overflow");
    pub const NOT_A_COUNT: ActionOutcome = ActionOutcome::refusal("not_a_count", "the value is not a whole number");
    pub const NO_SESSION: ActionOutcome = ActionOutcome::refusal("no_session", "no session is live");
    pub const CHANGES_FULL: ActionOutcome = ActionOutcome::refusal("world_change_queue_full", "64 changes already wait to be heard");
    /// `world.set_value`.
    pub const SET_VALUE: &[ActionOutcome] = &[SET, HELD, INVALID_KEY, VALUE_BOUND, QUEUE_FULL, NO_AUTHORITY, NO_SAVE,
        STORE_FULL, REVISION_CHANGED, NO_SESSION, CHANGES_FULL];
    /// `world.add_count`.
    pub const ADD_COUNT: &[ActionOutcome] = &[ADDED, HELD, INVALID_KEY, QUEUE_FULL, NO_AUTHORITY, NO_SAVE,
        STORE_FULL, OVERFLOW, NOT_A_COUNT, NO_SESSION, CHANGES_FULL];
}
type Outcome = &'static ActionOutcome;

/// A write held for confirmation, with the reply its writer waits on: the
/// writer was told only that it was admitted, and hears the world's decision
/// (applied, or the refusal it meets then) under the same ticket.
#[derive(Clone, Debug)]
struct Held {
    write: RoomWrite,
    key: String,
    op: Write,
    reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
}

/// One decision the world told a held write's writer, by the live tick it
/// was told on: a replay of the writer's room that runs that tick tells it
/// again, into the mailbox its rewind restored.
#[derive(Clone, Debug)]
struct Decided {
    tick: u64,
    reply: ambition_platformer2d_shared_tangle::action_results::ActionReply,
    outcome: Outcome,
}

/// What one applied held write replaced, by the live tick it applied on.
#[derive(Clone, Debug)]
struct Replaced {
    tick: u64,
    key: String,
    /// The row before the write: its encoded value and revision, or none.
    before: Option<(Vec<u8>, u64)>,
}

/// Writes from rooms that rewind alone, waiting for their tick to be
/// confirmed, the decisions told to their writers, and what each applied
/// write replaced, which a replay of an earlier tick reads.
#[derive(Resource, Default)]
pub struct HeldWorldWrites { held: Vec<Held>, decided: Vec<Decided>, replaced: Vec<Replaced> }

impl HeldWorldWrites {
    /// Writes waiting for their tick to be confirmed.
    pub fn len(&self) -> usize { self.held.len() }
    pub fn is_empty(&self) -> bool { self.held.is_empty() }
    /// Decisions a replay of a writer's room can still tell again.
    pub fn decided(&self) -> usize { self.decided.len() }

    /// The decisions told on ticks after `tick`, named as another App that
    /// ran the same writer knows them (HP1): by the writer's identity, the
    /// entry and its request number. Its tickets' occurrences and rooms are
    /// this App's own.
    pub fn decided_after(&self, tick: u64) -> impl Iterator<Item = (u64, WorldWriteDecision)> + '_ {
        self.decided.iter().filter(move |row| row.tick > tick).filter_map(|row| {
            Some((row.tick, WorldWriteDecision {
                writer: row.reply.recipient.subject.clone()?,
                entry: row.reply.ticket.entry.clone(),
                request: row.reply.ticket.request,
                code: row.outcome.code.to_owned(),
            }))
        })
    }
}

/// The world's decision on one held write, as the App that settles it tells
/// an App that only ran the writer (HP1): the writer's stable identity, the
/// entry and request number of its ticket, and the outcome's code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldWriteDecision {
    pub writer: String,
    pub entry: String,
    pub request: u32,
    pub code: String,
}

/// Decisions another App settled, waiting for this App's settle step, where
/// a world that does not commit (`WorldCommitAuthority::Remote`) tells each
/// to the held write it names. A link layer fills it.
#[derive(Resource, Default)]
pub struct ImportedWorldWriteDecisions(pub Vec<WorldWriteDecision>);

/// The outcome a decision's code names, among those a world-value write can meet.
fn outcome_of(code: &str) -> Option<Outcome> {
    outcomes::SET_VALUE.iter().chain(outcomes::ADD_COUNT).find(|outcome| outcome.code == code && outcome.terminal)
}

/// The applied writes the session's entries have not heard yet.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct WorldValueChanges { rows: Vec<WorldValue> }
ambition_extension_sdk::port_record! { WorldValueChanges { rows: Vec<WorldValue> } }
impl SnapshotState for WorldValueChanges {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut bytes = Vec::new(); ambition_extension_sdk::structure::put(self, &mut bytes); put_bytes(out, &bytes);
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        ambition_extension_sdk::wire::decode_all(reader.bytes()?, ambition_extension_sdk::structure::read).ok()
    }
}

/// A world value key: 1 to 48 bytes of `a-z`, `0-9`, `_`, `.` and `-`.
pub fn valid_world_key(key: &str) -> bool { valid_signal_topic(key) }

/// A script reads a revision as a whole number; past `u32::MAX` it stays there.
fn script_revision(saved: u64) -> u32 { u32::try_from(saved).unwrap_or(u32::MAX) }

fn encode(value: &ScriptValue) -> Vec<u8> {
    let mut bytes = Vec::new(); ambition_extension_sdk::structure::put(value, &mut bytes); bytes
}
fn decode(bytes: &[u8]) -> ScriptValue {
    ambition_extension_sdk::wire::decode_all(bytes, ambition_extension_sdk::structure::read).unwrap_or(ScriptValue::Unit)
}

/// The stored row of `key` as this tick reads it: the save's, or the row the
/// first held write applied on this tick or later replaced. A held write
/// applies in `GameplayEffects` and is read from the next tick, so a tick reads
/// one value from its first phase to its last, live and in a replay alike.
fn row_as_read(world: &World, key: &str) -> Option<(Vec<u8>, u64)> {
    let save = world.get_resource::<ambition_persistence::save::AmbitionGameSave>()?;
    let current = || save.data().world_value(key).map(|row| (row.value.clone(), row.revision));
    let Some(now) = world.get_resource::<ambition_time::SimTick>().map(|tick| tick.0) else { return current(); };
    match world.get_resource::<HeldWorldWrites>()
        .and_then(|store| store.replaced.iter().find(|row| row.tick >= now && row.key == key))
    {
        Some(row) => row.before.clone(),
        None => current(),
    }
}

/// The value and revision of `key` as this tick reads it (`row_as_read`).
pub fn value_as_read(world: &World, key: &str) -> Option<(ScriptValue, u32)> {
    row_as_read(world, key).map(|(value, revision)| (decode(&value), script_revision(revision)))
}

/// Every world value this tick reads, in key order.
pub fn world_values(world: &World) -> WorldValues {
    let Some(save) = world.get_resource::<ambition_persistence::save::AmbitionGameSave>() else { return WorldValues::default(); };
    let mut keys: std::collections::BTreeSet<String> = save.data().world_values().iter().map(|row| row.key.clone()).collect();
    if let Some(store) = world.get_resource::<HeldWorldWrites>() {
        keys.extend(store.replaced.iter().map(|row| row.key.clone()));
    }
    WorldValues {values: keys.into_iter()
        .filter_map(|key| value_as_read(world, &key).map(|(value, revision)| WorldValue {key, value, revision})).collect()}
}

/// Keep space for each open sale until the buyer's room confirms its wallet.
fn prepare_write(world: &World, key: &str, op: &Write, sale: bool) -> Result<(Entity, ScriptValue), Outcome> {
    let mut reserved = 0;
    let mut missing = std::collections::BTreeSet::new();
    let mut same = 0;
    let (current, revision) = {
        let save = world.get_resource::<ambition_persistence::save::AmbitionGameSave>().ok_or(&outcomes::NO_SAVE)?;
        if let Some(bag) = world.get_resource::<ambition_platformer2d_items::committed_bag::HeldBagOperations>() {
            for other in bag.reserved_stock() {
                reserved += 1;
                if other == key {
                    same += 1;
                } else if save.data().world_value(other).is_none() {
                    missing.insert(other);
                }
            }
        }
        if same > 0 && !sale {
            return Err(&outcomes::QUEUE_FULL);
        }
        if save.data().world_value(key).is_none() && save.data().world_values().len() + missing.len() >= MAX_WORLD_VALUES {
            return Err(&outcomes::STORE_FULL);
        }
        save.data().world_value(key).map_or((ScriptValue::Unit, 0), |row| (decode(&row.value), script_revision(row.revision)))
    };
    let value = match op {
        Write::Set { expect: Some(expect), .. } if *expect != revision => return Err(&outcomes::REVISION_CHANGED),
        Write::Set { value, .. } => value.clone(),
        Write::Add(delta) => match current {
            ScriptValue::Unit => ScriptValue::Int(i64::from(*delta)),
            ScriptValue::Int(count) => ScriptValue::Int(count.checked_add(i64::from(*delta)).ok_or(&outcomes::OVERFLOW)?),
            _ => return Err(&outcomes::NOT_A_COUNT),
        },
    };
    let Some(home) = session_world_entity(world) else { return Err(&outcomes::NO_SESSION); };
    if world.get::<WorldValueChanges>(home).map_or(0, |changes| changes.rows.len()) + reserved >= MAX_PENDING_WORLD_CHANGES {
        return Err(&outcomes::CHANGES_FULL);
    }
    Ok((home, value))
}

fn put(world: &mut World, key: &str, (home, value): (Entity, ScriptValue)) {
    let written = world.resource_mut::<ambition_persistence::save::AmbitionGameSave>().data_mut()
        .put_world_value(key, encode(&value));
    world.entity_mut(home).entry::<WorldValueChanges>().or_default().into_mut()
        .rows.push(WorldValue {key: key.to_owned(), value, revision: script_revision(written)});
}

/// Apply one write to the save and queue its change.
fn apply(world: &mut World, key: &str, op: &Write, confirmed: bool) -> Result<Outcome, Outcome> {
    let prepared = prepare_write(world, key, op, false)?;
    if confirmed { note_replaced(world, key); }
    put(world, key, prepared);
    Ok(match op { Write::Set { .. } => &outcomes::SET, Write::Add(_) => &outcomes::ADDED })
}

/// Check the committed count, including earlier purchases on this tick.
/// The view of a replay still reads the count from the start of its tick.
pub(crate) fn prepare_stock(world: &World, key: &str, limit: u32) -> Result<StockWrite, &'static str> {
    if !valid_world_key(key) { return Err(outcomes::INVALID_KEY.code); }
    let (home, next) = prepare_write(world, key, &Write::Add(1), true).map_err(|why| why.code)?;
    let reserved = world.get_resource::<ambition_platformer2d_items::committed_bag::HeldBagOperations>()
        .map_or(0, |bag| bag.reserved_stock().filter(|other| *other == key).count());
    if matches!(next, ScriptValue::Int(n) if n >= 1 && n <= i64::from(limit) - reserved as i64) {
        Ok(StockWrite { home, next })
    } else {
        Err("sold_out")
    }
}

pub(crate) struct StockWrite {
    home: Entity,
    next: ScriptValue,
}

impl StockWrite {
    pub fn commit(self, world: &mut World, key: &str) {
        put(world, key, (self.home, self.next));
    }
}

fn note_replaced(world: &mut World, key: &str) {
    let before = world.resource::<ambition_persistence::save::AmbitionGameSave>()
        .data().world_value(key).map(|row| (row.value.clone(), row.revision));
    let tick = world.resource::<ambition_time::SimTick>().0;
    world.resource_mut::<HeldWorldWrites>().replaced.push(Replaced {tick, key: key.to_owned(), before});
}

pub(crate) fn commit_stock(world: &mut World, key: &str) {
    let prepared = prepare_write(world, key, &Write::Add(1), true).expect("the sale reserved its stock write");
    note_replaced(world, key);
    put(world, key, prepared);
}

/// Add `delta` to the count `key` for `scope`, as `add_world_count` does. The
/// error is the code of its refusal.
pub fn add_count(world: &mut World, scope: Entity, key: &str, delta: i32) -> Result<(), &'static str> {
    admit(world, scope, key, Write::Add(delta), None).map(|_| ()).map_err(|refused| refused.code)
}

/// Check a write, then apply it now, or hold it when its room rewinds alone.
fn admit(world: &mut World, scope: Entity, key: &str, op: Write,
    reply: Option<&ambition_platformer2d_shared_tangle::action_results::ActionReply>) -> Result<Outcome, Outcome> {
    if !valid_world_key(key) { return Err(&outcomes::INVALID_KEY); }
    if let Write::Set { value, .. } = &op {
        let checked = crate::object_behaviors::checked_data(value, MAX_WORLD_VALUE_BYTES).ok_or(&outcomes::VALUE_BOUND)?;
        if checked != *value { return Err(&outcomes::VALUE_BOUND); }
    }
    match simulation_island(world, scope) {
        Some(SimulationIsland::Room(_, room)) => {
            // Of this room: a replay of the room retracts its own writes and no
            // others, so it must not meet a count that other rooms moved.
            if world.resource::<HeldWorldWrites>().held.iter().filter(|held| held.write.room == room).count() >= MAX_HELD_WORLD_WRITES { return Err(&outcomes::QUEUE_FULL); }
            let tick = world.resource::<ambition_time::SimTick>().0;
            world.resource_mut::<HeldWorldWrites>().held.push(Held {write: RoomWrite {room, tick}, key: key.to_owned(), op,
                reply: reply.cloned()});
            Ok(&outcomes::HELD)
        }
        Some(SimulationIsland::Session(_)) => apply(world, key, &op, false),
        None => Err(&outcomes::NO_AUTHORITY),
    }
}

fn lower_sets<L: ambition_extension_host::LowersIn>(world: &mut World) {
    let requests = world.resource_mut::<ambition_extension_host::ExtensionOutbox>().drain::<SetWorldValuePort>(&L::PHASE);
    for submitted in requests {
        let request = submitted.value;
        let dispatch = begin_action_request::<SetWorldValuePort>(world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute { continue; }
        let result = admit(world, submitted.scope, &request.key,
            Write::Set {value: request.value.clone(), expect: request.expect}, dispatch.reply.as_ref());
        answer(world, dispatch.reply.as_ref(), result);
    }
}

fn lower_adds<L: ambition_extension_host::LowersIn>(world: &mut World) {
    let requests = world.resource_mut::<ambition_extension_host::ExtensionOutbox>().drain::<AddWorldCountPort>(&L::PHASE);
    for submitted in requests {
        let request = submitted.value;
        let dispatch = begin_action_request::<AddWorldCountPort>(world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute { continue; }
        let result = admit(world, submitted.scope, &request.key, Write::Add(request.delta), dispatch.reply.as_ref());
        answer(world, dispatch.reply.as_ref(), result);
    }
}

/// A held write is `Admitted` and not terminal: the writer hears its real
/// outcome when the world decides it ([`apply_confirmed_writes`]).
fn answer(world: &mut World, reply: Option<&ambition_platformer2d_shared_tangle::action_results::ActionReply>, result: Result<Outcome, Outcome>) {
    let (Ok(outcome) | Err(outcome)) = result;
    publish_outcome(world, reply, outcome, Vec::new());
}

/// On a live tick: apply every held write whose tick is confirmed in its
/// own room's history ([`RoomWrite::is_confirmed`]), in the order they were
/// written (between rooms, the order their histories settle), and tell each writer the world's decision: the
/// write applied, or the refusal it met now (a changed revision, a full
/// store). Its writer was told only that it was admitted.
///
/// Where another App commits (`WorldCommitAuthority::Remote`), nothing is
/// applied: the absent confirmed boundary is not this App's word, and the
/// host settles the write from the input it executes. A held write is kept
/// while a correction of its room can take it back, then forgotten, with its
/// writer still admitted.
fn apply_confirmed_writes(world: &mut World) {
    let now = world.resource::<ambition_time::SimTick>().0;
    let remote = world.get_resource::<WorldCommitAuthority>() == Some(&WorldCommitAuthority::Remote);
    let mut store = world.resource_mut::<HeldWorldWrites>();
    store.decided.retain(|row| row.tick.saturating_add(ROOM_REWIND_HORIZON_TICKS) >= now);
    if remote {
        store.held.retain(|write| write.write.tick.saturating_add(ROOM_REWIND_HORIZON_TICKS) >= now);
        import_decisions(world, now);
        return;
    }
    let held = std::mem::take(&mut store.held);
    let (ready, waiting): (Vec<Held>, Vec<Held>) = held.into_iter().partition(|write| write.write.is_confirmed(world));
    world.resource_mut::<HeldWorldWrites>().held = waiting;
    world.resource_mut::<HeldWorldWrites>().replaced.retain(|row| row.tick.saturating_add(ROOM_REWIND_HORIZON_TICKS) >= now);
    for write in ready {
        let applied = apply(world, &write.key, &write.op, true);
        let (Ok(outcome) | Err(outcome)) = applied;
        let Some(reply) = write.reply else { continue; };
        publish_outcome(world, Some(&reply), outcome, Vec::new());
        world.resource_mut::<HeldWorldWrites>().decided.push(Decided {tick: now, reply, outcome});
    }
}

/// Where another App settles: tell each held write the decision that App made
/// on it, matched by its writer, entry and request number, and remember it so
/// a replay of the writer's room tells it again on this tick. A decision for
/// no held write (one a correction took back, or one past the horizon) is
/// dropped: this App has no writer waiting on it.
fn import_decisions(world: &mut World, now: u64) {
    let Some(mut imported) = world.get_resource_mut::<ImportedWorldWriteDecisions>() else { return; };
    if imported.0.is_empty() { return; }
    let decisions = std::mem::take(&mut imported.0);
    for decision in decisions {
        let Some(outcome) = outcome_of(&decision.code) else { continue; };
        let mut store = world.resource_mut::<HeldWorldWrites>();
        let Some(index) = store.held.iter().position(|write| write.reply.as_ref().is_some_and(|reply| {
            reply.recipient.subject.as_deref() == Some(decision.writer.as_str())
                && reply.ticket.entry == decision.entry
                && reply.ticket.request == decision.request
        })) else { continue; };
        let held = store.held.remove(index);
        let Some(reply) = held.reply else { continue; };
        store.decided.push(Decided {tick: now, reply: reply.clone(), outcome});
        publish_outcome(world, Some(&reply), outcome, Vec::new());
    }
}

/// While a room replays: tell each writer in it again the decision it was
/// told on the tick now running. The rewind restored its mailbox from before.
fn retell_in_replay(world: &mut World) {
    let Some(replay) = world.get_resource::<RoomReplay>().copied() else { return; };
    let now = world.resource::<ambition_time::SimTick>().0;
    let rows: Vec<Decided> = world.resource::<HeldWorldWrites>().decided.iter().filter(|row| row.tick == now).cloned().collect();
    for row in rows {
        let Some(entity) = row.reply.recipient.resolve(world) else { continue; };
        if !replay.allows(object_scope_room(world, entity)) { continue; }
        publish_outcome(world, Some(&row.reply), row.outcome, Vec::new());
    }
}

/// A rewind of `room` to `saved_at` takes back the writes it made after it.
fn retract_held_writes(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    if let Some(mut held) = world.get_resource_mut::<HeldWorldWrites>() {
        held.held.retain(|write| !write.write.retracted_by(room, saved_at));
    }
}

fn forget_held_writes(mut held: ResMut<HeldWorldWrites>) { *held = HeldWorldWrites::default(); }

/// Invoke the entries listening to each change, at the session, and empty the mailbox.
fn queue_changes(world: &mut World) {
    let Some(home) = session_world_entity(world) else { return; };
    let Some(mut changes) = world.get_mut::<WorldValueChanges>(home) else { return; };
    if changes.rows.is_empty() { return; }
    let rows = std::mem::take(&mut changes.rows);
    let mut invocations = world.resource_mut::<ambition_extension_host::ExtensionInvocations>();
    for row in rows {
        invocations.trigger::<WorldValueChangedPort>(&ACTOR_THINK, row.key.clone(), home, None, false, row);
    }
}

/// The gated walls of the live room `scope` is in, and which of them stand:
/// a wall stands while the gate's own writer puts its solid in that room.
pub fn lock_walls(world: &World, scope: Entity) -> LockWalls {
    use ambition_platformer2d_world::gated_lock_walls::{authored_gated_lock_walls, GATED_LOCK_BLOCK_PREFIX};
    let room = world.get::<LiveRoomInstance>(scope).filter(|_| world.get::<RoomInstanceRoot>(scope).is_some()).copied()
        .or_else(|| object_scope_room(world, scope));
    let Some(room) = room else { return LockWalls::default(); };
    let Some(mut roots) = world.try_query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>() else {
        return LockWalls::default();
    };
    let Some(root) = roots.iter(world).find(|(_, live)| **live == room).map(|(root, _)| root) else {
        return LockWalls::default();
    };
    let Some(spec) = ambition_platformer2d_world::rooms::live_room_spec_of(world, root) else { return LockWalls::default(); };
    let solids = world.get::<ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay>(root)
        .map(|overlay| overlay.gate_solids.clone()).unwrap_or_default();
    LockWalls {walls: authored_gated_lock_walls(spec).into_iter().map(|wall| {
        let name = format!("{GATED_LOCK_BLOCK_PREFIX}{}", wall.id);
        LockWallState {standing: solids.iter().any(|block| block.name == name), id: wall.id, gated_by: wall.gated_by}
    }).collect()}
}

const KEY: ambition_authored_logic::ParamSpec = ambition_authored_logic::ParamSpec {
    name: "key", kind: ambition_authored_logic::ParamKind::Name,
    summary: "the world value's key, as `set_world_value` writes it",
};

/// Store one day number per activity. A day change requires no scan or reset.
pub(crate) fn publish_dates(app: &mut App) {
    use ambition_authored_logic::{
        CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId, ConditionOutcome,
        Deferred, DeferredCancel, PublishCommand, PublishCondition, WhyNot,
    };
    use ambition_platformer2d_shared_tangle::action_results::ActionCancellationRefusal;
    use ambition_time::DayClock;
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("world", "marked_today"),
            summary: "true if the saved day for this activity is today",
            params: &[KEY],
        },
        |world, args| {
            let (Some(key), Some(clock)) = (args[0].as_name(), world.get_resource::<DayClock>()) else {
                return ConditionOutcome::unanswerable("world.marked_today needs a key and the day clock");
            };
            let today = value_as_read(world, key)
                .is_some_and(|(value, _)| value == ScriptValue::Int(i64::from(clock.day)));
            ConditionOutcome::from_bool(today, || WhyNot::new("world.marked_today", key, "this activity has no mark for today"))
        },
    );
    app.publish_deferred_command(
        CommandDescriptor {
            id: CommandId::new("world", "mark_today"),
            summary: "save the current day under this activity key",
            params: &[KEY],
        },
        |world, args, context| {
            let (Some(key), Some(clock)) = (args[0].as_name(), world.get_resource::<DayClock>()) else {
                return CommandOutcome::refused("world.mark_today needs a key and the day clock");
            };
            let value = ScriptValue::Int(i64::from(clock.day));
            let scope = match context.room {
                Some(room) => world.query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>()
                    .iter(world).find_map(|(root, live)| (*live == room).then_some(root)),
                None => session_world_entity(world),
            };
            let Some(scope) = scope else {
                return CommandOutcome::refused("the world or room for this activity is no longer live");
            };
            let result = admit(world, scope, key, Write::Set { value, expect: None }, context.reply.as_ref());
            answer(world, context.reply.as_ref(), result);
            CommandOutcome::Queued
        },
        Deferred {
            outcomes: outcomes::SET_VALUE,
            cancel: DeferredCancel::Owner(|_, _| Err(ActionCancellationRefusal::Unsupported)),
        },
    );
}

/// `world.value_is(key, value)`: the world value `key` is `value`.
pub fn value_is_descriptor() -> ambition_authored_logic::ConditionDescriptor {
    use ambition_authored_logic::*;
    ConditionDescriptor {
        id: ConditionId::new("world", "value_is"),
        summary: "true while the named world value is the given text, whole number or truth",
        params: &[KEY, ParamSpec {name: "value", kind: ParamKind::Name,
            summary: "the value, written as text: `lowered`, `3`, `true`"}],
    }
}

/// `world.value_is`: an absent value is no value, so not satisfied.
pub fn value_is(world: &World, args: &[ambition_authored_logic::AuthoredArg])
    -> ambition_authored_logic::ConditionOutcome {
    use ambition_authored_logic::{ConditionOutcome, WhyNot};
    let (Some(key), Some(wanted)) = (args[0].as_name(), args[1].as_name()) else {
        return ConditionOutcome::unanswerable("`key` and `value` must be names");
    };
    if !world.contains_resource::<ambition_persistence::save::AmbitionGameSave>() {
        return ConditionOutcome::unanswerable("no save layer is installed, so no world values exist");
    }
    let holds = value_as_read(world, key).is_some_and(|(value, _)| match value {
        ScriptValue::Text(text) => text == wanted,
        ScriptValue::Int(number) => wanted.parse::<i64>() == Ok(number),
        ScriptValue::Bool(truth) => wanted.parse::<bool>() == Ok(truth),
        _ => false,
    });
    ConditionOutcome::from_bool(holds, || WhyNot::new("world.value_is", key, "the world value is not that"))
}

/// `world.count_at_least(key, at_least)`: the world count `key` has reached `at_least`.
pub fn count_at_least_descriptor() -> ambition_authored_logic::ConditionDescriptor {
    use ambition_authored_logic::*;
    ConditionDescriptor {
        id: ConditionId::new("world", "count_at_least"),
        summary: "true once the named world count is at least the given number (an absent count is 0)",
        params: &[KEY, ParamSpec {name: "at_least", kind: ParamKind::Number, summary: "the threshold"}],
    }
}

/// `world.count_at_least`: a value that is not a count never reaches it.
pub fn count_at_least(world: &World, args: &[ambition_authored_logic::AuthoredArg])
    -> ambition_authored_logic::ConditionOutcome {
    use ambition_authored_logic::{ConditionOutcome, WhyNot};
    let (Some(key), Some(threshold)) = (args[0].as_name(), args[1].as_number()) else {
        return ConditionOutcome::unanswerable("`key` must be a name and `at_least` a number");
    };
    if !world.contains_resource::<ambition_persistence::save::AmbitionGameSave>() {
        return ConditionOutcome::unanswerable("no save layer is installed, so no world values exist");
    }
    let count = value_as_read(world, key).map_or(Some(0), |(value, _)| match value {
        ScriptValue::Int(count) => Some(count),
        _ => None,
    });
    ConditionOutcome::from_bool(count.is_some_and(|count| count as f64 >= threshold),
        || WhyNot::new("world.count_at_least", key, "the world count is lower"))
}

pub(crate) fn register_rollback_state(registrar: &mut impl ambition_platformer2d_core::snapshot::RollbackRegistrar) {
    registrar.rollback_component_canonical::<WorldValueChanges>("ambition_platformer2d_runtime", "script.world_value_changes");
}

pub(crate) fn install(app: &mut App) {
    use ambition_extension_host::ExtensionAppExt;
    use ambition_platformer2d_shared_tangle::schedule::{SimScheduleExt, Platformer2dSimulationPhase};
    app.init_resource::<HeldWorldWrites>();
    require_on_session_root::<WorldValueChanges>(app);
    declare_action_domain(app, "world.set_value", ActionCancellationPolicy::Unsupported, outcomes::SET_VALUE);
    declare_action_domain(app, "world.add_count", ActionCancellationPolicy::Unsupported, outcomes::ADD_COUNT);
    // Any body entry may write (a status tick, a contact, a hit), as it may post.
    ambition_extension_host::install_submitted_request_in_body_phases!(app, SetWorldValuePort,
        "ambition_platformer2d_runtime", lower_sets);
    ambition_extension_host::install_submitted_request_in_body_phases!(app, AddWorldCountPort,
        "ambition_platformer2d_runtime", lower_adds);
    app.install_extension_observation::<WorldValuesPort>(ACTOR_THINK, "ambition_platformer2d_runtime",
        |world, _| Some(world_values(world)));
    app.install_extension_observation::<LockWallsPort>(ACTOR_THINK, "ambition_platformer2d_runtime",
        |world, scope| Some(lock_walls(world, scope)));
    app.install_extension_trigger::<WorldValueChangedPort, _>(ACTOR_THINK, "ambition_platformer2d_runtime", queue_changes);
    register_room_write_retractor(app, "resource.held_world_writes", retract_held_writes);
    app.add_message::<SessionScopeActivated>();
    app.add_systems(Update, forget_held_writes.in_set(SessionScopeSet::Activate).run_if(on_message::<SessionScopeActivated>));
    let schedule = app.sim_schedule();
    app.add_systems(schedule, (
        apply_confirmed_writes.run_if(not(resource_exists::<RoomReplay>)),
        retell_in_replay.run_if(resource_exists::<RoomReplay>),
    ).in_set(Platformer2dSimulationPhase::GameplayEffects));
}
