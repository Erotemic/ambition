//! The committed world road between rollback islands: `post_world_signal`.
//!
//! A room that rewinds alone (SIMULATION-ISLANDS) can run a tick again with
//! other inputs, so what it sends to another room must wait until no replay
//! can take the sending tick back. A post is held with its room and tick
//! ([`RoomWrite`]). A rewind of the sending room drops the posts it made after
//! its save, and the replay posts them again. Once the confirmed-frame
//! boundary passes the sending tick, the next live tick admits the post to
//! every method subscribed to the sender's signal on its topic, wherever each
//! subscriber is then, and logs the admission. A replay of a recipient's room
//! that runs the admission tick queues the row again into the mailbox its
//! rewind restored, so each timeline holds the post exactly once.
//!
//! Without islands (one rollback authority: local play, GGRS) sender and
//! subscribers share one timeline, and a post is delivered at once.
//! The contract is `docs/planning/engine/addressed-behavior-inbox.md`,
//! "Committed world boundary between islands".

use ambition_extension_sdk::{ObjectRef, Port};
use ambition_platformer2d_core::ConfirmedFrameBoundary;
use ambition_platformer2d_shared_tangle::lifecycle::*;
use ambition_world_port::behavior::*;
use bevy::{ecs::world::DeferredWorld, prelude::*};

/// How many posts one room may have in flight: held, or decided on a tick
/// its replay can still run. A post takes a credit when it is made and gives
/// it back at its decision's tick. The balance is counted from the room's own
/// posts, so a replay of the room meets the admissions it met before,
/// whatever another room has posted since.
pub const WORLD_POST_CREDITS_PER_ROOM: usize = 16;

type Reply = ambition_platformer2d_shared_tangle::action_results::ActionReply;

/// The outcomes of `post_world_signal`, as its sender hears them.
pub mod outcomes {
    use ambition_extension_sdk::action::ActionStage;
    use ambition_platformer2d_shared_tangle::action_results::ActionOutcome;
    pub const HELD: ActionOutcome = ActionOutcome { code: "world_signal_held", stage: ActionStage::Admitted, terminal: false,
        subjects: &[], meaning: "held until the sending room's tick is confirmed; the world's decision follows under the same ticket" };
    pub const DELIVERED: ActionOutcome = ActionOutcome { code: "world_signal_delivered", stage: ActionStage::Applied, terminal: true,
        subjects: &["recipient"], meaning: "a row was queued for every subscriber (none when there are none); no handler has run yet" };
    /// `world.post_signal`.
    pub const POST: &[ActionOutcome] = &[HELD, DELIVERED,
        ActionOutcome::refusal("invalid_signal_topic", "the topic is not 1 to 48 of a-z, 0-9, _, . and -"),
        ActionOutcome::refusal("emitter_without_identity", "the sender has no object identity"),
        ActionOutcome::refusal("emitter_without_authority", "the sender belongs to no rollback authority"),
        ActionOutcome::refusal("signal_data_bound", "the data is larger than a recipient's mailbox takes"),
        ActionOutcome::refusal("signals_not_installed", "this composition installs no signals"),
        ActionOutcome::refusal("world_post_credits_spent", "the sending room already has 16 posts in flight"),
        ActionOutcome::refusal("signal_recipient_bound", "more than 16 subscriptions would hear it"),
        ActionOutcome::refusal("signal_queue_full", "a recipient mailbox cannot take all its rows; none was queued"),
        ActionOutcome::refusal("signal_recipient_unavailable", "a subscriber keeps no mailbox"),
    ];
    /// The declared case for `code`.
    pub(crate) fn of(code: &str) -> &'static ActionOutcome {
        POST.iter().find(|outcome| outcome.code == code)
            .unwrap_or_else(|| panic!("world.post_signal published an undeclared outcome: {code}"))
    }
}
type Outcome = &'static ambition_platformer2d_shared_tangle::action_results::ActionOutcome;

/// A post held for confirmation, with the reply its sender waits on: the
/// sender was told only that it was admitted.
#[derive(Clone, Debug)]
struct Held { write: RoomWrite, source: ObjectRef, event: String, bytes: Vec<u8>, reply: Option<Reply> }

/// One row the world road queued: replayed when its recipient's room runs
/// `tick` again.
#[derive(Clone, Debug)]
struct Admitted { tick: u64, recipient: ObjectRef, key: String, source: ObjectRef, event: String, bytes: Vec<u8> }

/// The world's decision on one held post, made on the live tick `tick`: its
/// sender's room gets the credit back there, and a replay of that room that
/// runs `tick` tells the sender again.
#[derive(Clone, Debug)]
struct Decided {
    tick: u64,
    write: RoomWrite,
    reply: Option<Reply>,
    outcome: Outcome,
    heard: Vec<ObjectRef>,
}

/// The world road's posts: held until confirmed, the world's decisions on
/// them, and the rows they admitted, by tick.
#[derive(Resource, Default)]
pub struct WorldPosts { held: Vec<Held>, decided: Vec<Decided>, admitted: Vec<Admitted> }

impl WorldPosts {
    /// Posts waiting for their sending tick to be confirmed.
    pub fn held(&self) -> usize { self.held.len() }
    /// Rows queued by the road that a room replay can still run again.
    pub fn admitted(&self) -> usize { self.admitted.len() }
    /// Decisions a replay of a sender's room can still tell again.
    pub fn decided(&self) -> usize { self.decided.len() }
    /// The credits `room` has left at `tick`: its posts made by then that
    /// were not yet decided by then.
    fn credits(&self, room: LiveRoomInstance, tick: u64) -> usize {
        let made_by = |write: &RoomWrite| write.room == room && write.tick <= tick;
        let waiting = self.held.iter().filter(|post| made_by(&post.write)).count();
        let deciding = self.decided.iter().filter(|row| made_by(&row.write) && row.tick > tick).count();
        WORLD_POST_CREDITS_PER_ROOM.saturating_sub(waiting + deciding)
    }
}

/// Tell `reply` the world's decision on a post: delivered, naming each
/// recipient object, or the refusal.
fn tell(world: &mut World, reply: Option<&Reply>, outcome: Outcome, heard: &[ObjectRef]) {
    use ambition_extension_sdk::action::ActionSubject;
    let subjects = heard.iter().map(|object| ActionSubject {key: "recipient".into(), object: Some(*object)}).collect();
    ambition_platformer2d_shared_tangle::action_results::publish_outcome(world, reply, outcome, subjects);
}

/// Hold or deliver each post, and answer its sender. The sender is the object
/// its script runs for; a script cannot name another. A held post is
/// `Admitted`, not terminal: the sender hears the world's decision under the
/// same ticket when its tick is confirmed ([`admit_confirmed_posts`]).
fn post_world_signals<L: ambition_extension_host::LowersIn>(world: &mut World) {
    use ambition_platformer2d_shared_tangle::action_results::{begin_action_request, publish_outcome};
    enum Posted { Delivered(Vec<ObjectRef>), Held }
    let requests = world.resource_mut::<ambition_extension_host::ExtensionOutbox>().drain::<PostWorldSignalPort>(&L::PHASE);
    for submitted in requests {
        let request = submitted.value;
        let dispatch = begin_action_request::<PostWorldSignalPort>(world, submitted.state_scope, &submitted.entry, &request);
        if !dispatch.execute { continue; }
        let result = (|| -> Result<Posted, &'static str> {
            if !valid_signal_topic(&request.topic) { return Err("invalid_signal_topic"); }
            ensure_object_occurrence(world, submitted.scope).ok_or("emitter_without_identity")?;
            let from = object_reference(world, submitted.scope).ok_or("emitter_without_identity")?;
            let authority = simulation_island(world, submitted.scope).ok_or("emitter_without_authority")?;
            let bound = crate::object_behaviors::limits(world, submitted.scope).max_data_bytes;
            let data = crate::object_behaviors::checked_data(&request.data, bound).ok_or("signal_data_bound")?;
            let event = crate::behavior_events::signal_event(world, &request.topic).ok_or("signals_not_installed")?;
            let mut bytes = Vec::new();
            ObjectSignalPort::encode(&ObjectSignal {from, topic: request.topic.clone(), data}, &mut bytes);
            let SimulationIsland::Room(_, room) = authority else {
                // One timeline: every subscriber hears it now, or none does.
                // Its own view: `ensure_object_occurrence` above can add an occurrence.
                return admit(world, &mut Default::default(), from, &event, &bytes, None).map(Posted::Delivered);
            };
            let tick = world.resource::<ambition_time::SimTick>().0;
            if world.resource::<WorldPosts>().credits(room, tick) == 0 { return Err("world_post_credits_spent"); }
            world.resource_mut::<WorldPosts>().held.push(Held {write: RoomWrite {room, tick}, source: from, event, bytes,
                reply: dispatch.reply.clone()});
            Ok(Posted::Held)
        })();
        match result {
            Ok(Posted::Held) => { publish_outcome(world, dispatch.reply.as_ref(), &outcomes::HELD, Vec::new()); }
            Ok(Posted::Delivered(heard)) => tell(world, dispatch.reply.as_ref(), &outcomes::DELIVERED, &heard),
            Err(code) => tell(world, dispatch.reply.as_ref(), outcomes::of(code), &[]),
        }
    }
}

/// Admit `bytes` from `source` to every method subscribed to `event`, where
/// each is now, or to none: the whole fanout is checked against each
/// mailbox's combined demand before any row is queued. With `log`, record
/// each row against this tick. Returns the recipients' objects.
fn admit(world: &mut World, objects: &mut crate::behavior_events::OccurrenceView, source: ObjectRef, event: &str,
    bytes: &[u8], mut log: Option<&mut Vec<Admitted>>) -> Result<Vec<ObjectRef>, &'static str> {
    let mut deferred = DeferredWorld::from(&mut *world);
    let recipients = crate::behavior_events::recipients(&deferred, objects, source, event);
    if recipients.len() > crate::behavior_events::MAX_SIGNAL_RECIPIENTS { return Err("signal_recipient_bound"); }
    crate::behavior_events::fanout_fits(&deferred, &recipients, bytes.len())?;
    let heard = crate::behavior_events::heard_objects(&deferred, &recipients);
    let tick = deferred.resource::<ambition_time::SimTick>().0;
    for (recipient, entity, key) in recipients {
        let queued = crate::behavior_events::queue_row(&mut deferred, entity, source, event, key.clone(), bytes);
        debug_assert!(queued, "admission checked every mailbox's combined demand");
        if let Some(log) = log.as_deref_mut() {
            log.push(Admitted {tick, recipient, key, source, event: event.to_owned(), bytes: bytes.to_vec()});
        }
    }
    Ok(heard)
}

/// On a live tick: decide every held post whose sending tick is confirmed,
/// and tell each sender the decision: delivered to its whole fanout, or
/// refused with no row queued.
fn admit_confirmed_posts(world: &mut World) {
    let boundary = world.get_resource::<ConfirmedFrameBoundary>().copied();
    let now = world.resource::<ambition_time::SimTick>().0;
    let mut posts = world.remove_resource::<WorldPosts>().unwrap_or_default();
    posts.admitted.retain(|row| row.tick.saturating_add(ROOM_REWIND_HORIZON_TICKS) >= now);
    posts.decided.retain(|row| row.tick.saturating_add(ROOM_REWIND_HORIZON_TICKS) >= now);
    let (ready, waiting): (Vec<Held>, Vec<Held>) = std::mem::take(&mut posts.held).into_iter()
        .partition(|post| boundary.is_none_or(|boundary| boundary.is_confirmed(post.write.tick as i32)));
    posts.held = waiting;
    let mut objects = crate::behavior_events::OccurrenceView::default();
    let mut told = Vec::new();
    for post in ready {
        let (outcome, heard) = match admit(world, &mut objects, post.source, &post.event, &post.bytes, Some(&mut posts.admitted)) {
            Ok(heard) => (&outcomes::DELIVERED, heard),
            Err(code) => (outcomes::of(code), Vec::new()),
        };
        posts.decided.push(Decided {tick: now, write: post.write, reply: post.reply, outcome, heard});
        told.push(posts.decided.len() - 1);
    }
    let tell_now: Vec<Decided> = told.iter().map(|index| posts.decided[*index].clone()).collect();
    world.insert_resource(posts);
    for row in tell_now {
        tell(world, row.reply.as_ref(), row.outcome, &row.heard);
    }
}

/// While a room replays: tell each sender in it again the decision it heard
/// on the tick now running, and queue again each row the road admitted to
/// that room on that tick. The rewind restored its mailboxes from before it.
fn readmit_in_replay(world: &mut World) {
    let Some(replay) = world.get_resource::<RoomReplay>().copied() else { return; };
    let now = world.resource::<ambition_time::SimTick>().0;
    // Each sender in the replayed room hears again the decision it heard on
    // this tick, into the mailbox its rewind restored; admission is not run
    // again against today's mailboxes.
    let decided: Vec<Decided> = world.resource::<WorldPosts>().decided.iter().filter(|row| row.tick == now).cloned().collect();
    for row in decided {
        let Some(reply) = row.reply.as_ref() else { continue; };
        let Some(entity) = reply.recipient.resolve(world) else { continue; };
        if !replay.allows(object_scope_room(world, entity)) { continue; }
        tell(world, Some(reply), row.outcome, &row.heard);
    }
    let rows: Vec<Admitted> = world.resource::<WorldPosts>().admitted.iter().filter(|row| row.tick == now).cloned().collect();
    if rows.is_empty() { return; }
    let objects = ObjectIndex::capture(world);
    let mut deferred = DeferredWorld::from(&mut *world);
    for row in rows {
        let Ok(entity) = objects.resolve(SessionScopeId(row.recipient.session), row.recipient) else { continue; };
        if !replay.allows(object_scope_room(&deferred, entity)) { continue; }
        crate::behavior_events::queue_row(&mut deferred, entity, row.source, &row.event, row.key, &row.bytes);
    }
}

/// A rewind of `room` to `saved_at` takes back the posts it made after it.
fn retract_held_posts(world: &mut World, room: LiveRoomInstance, saved_at: u64) {
    if let Some(mut posts) = world.get_resource_mut::<WorldPosts>() {
        posts.held.retain(|post| !post.write.retracted_by(room, saved_at));
    }
}

fn forget_posts(mut posts: ResMut<WorldPosts>) {
    *posts = WorldPosts::default();
}

pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::{SimScheduleExt, Platformer2dSimulationPhase};
    app.init_resource::<WorldPosts>();
    ambition_platformer2d_shared_tangle::action_results::declare_action_domain(app, "world.post_signal",
        ambition_platformer2d_shared_tangle::action_results::ActionCancellationPolicy::Unsupported, outcomes::POST);
    // A body entry of any phase may post (a status tick, a contact, a hit).
    ambition_extension_host::install_submitted_request_in_body_phases!(app, PostWorldSignalPort,
        "ambition_platformer2d_runtime", post_world_signals);
    register_room_write_retractor(app, "resource.world_posts", retract_held_posts);
    // A new session counts its rooms and ticks from the start again.
    app.add_message::<SessionScopeActivated>();
    app.add_systems(Update, forget_posts.in_set(SessionScopeSet::Activate).run_if(on_message::<SessionScopeActivated>));
    let schedule = app.sim_schedule();
    app.add_systems(schedule, (
        admit_confirmed_posts.run_if(not(resource_exists::<RoomReplay>)),
        readmit_in_replay.run_if(resource_exists::<RoomReplay>),
    ).in_set(Platformer2dSimulationPhase::GameplayEffects));
}
