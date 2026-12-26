//! A replay uses separate message buffers and reader cursors. The host's
//! pending messages stay at the live boundary until the replay ends.
//!
//! ```
//! use ambition_replay_messages::{isolate_messages_for_replay, restore_messages_after_replay};
//! use bevy_ecs::{message::{Message, Messages}, world::World};
//!
//! #[derive(Message)]
//! struct Trigger;
//!
//! let mut world = World::new();
//! world.init_resource::<Messages<Trigger>>();
//! world.write_message(Trigger);
//! isolate_messages_for_replay::<Trigger>(&mut world);
//! assert!(world.resource::<Messages<Trigger>>().is_empty());
//! restore_messages_after_replay::<Trigger>(&mut world);
//! assert_eq!(world.resource::<Messages<Trigger>>().len(), 1);
//! ```

use bevy_ecs::message::{Message, MessageCursor, MessageIterator, MessageIteratorWithId, Messages};
use bevy_ecs::prelude::{Local, Res, ResMut, Resource, World};
use bevy_ecs::system::SystemParam;

#[derive(Resource, Default)]
struct ReplaySequence(u64);

/// The in-tick contract of a rollback-cleared channel, kept by its readers.
///
/// A channel that a rewind clears is not in the snapshot, so a message is
/// read in the tick that wrote it or never: a rewind to the next tick loses
/// it. The sim schedule marks the id of the channel's next message at the
/// head and at the tail of each tick ([`mark_in_tick_head`],
/// [`mark_in_tick_tail`]), and a sim-tick reader is never handed a message
/// written inside an earlier tick ([`Self::admit`]): it is dropped, as the
/// rewind would drop it, so a run and its resimulation read the same
/// messages. Such a message has two causes:
///
/// - the reader did not run in the tick that wrote it (it is gated, or new):
///   it was never this reader's to read, and is dropped quietly;
/// - the reader ran in that tick, before the writer: the schedule breaks the
///   contract, the message is counted ([`Self::late`]) and reported, under
///   `AMBITION_STRICT_IN_TICK=1` the read panics, and under
///   `AMBITION_STRICT_IN_TICK=report` each breach is printed
///   (`IN_TICK_BREACH <channel> <reader> <count>`).
///
/// A message written between ticks (outside the sim schedule: a test, an
/// injector) is handed over, and a read between ticks (presentation reading
/// what the tick wrote) is not checked. A replay keeps the same contract on
/// its private stream: [`isolate_messages_for_replay`] sets the live window
/// aside with the live stream and starts the replay on a window of its own,
/// and each reader keeps a mark for the replay beside its live one, so a
/// replayed tick drops what the live tick dropped and the live marks come
/// back untouched.
#[derive(Resource)]
pub struct InTickWindow<M: Message> {
    /// The ids written inside the last tick that ended.
    previous: std::ops::Range<usize>,
    /// Ticks begun, so a reader can say whether it ran in the previous one.
    tick: u64,
    /// Between a tick's head and its tail.
    in_tick: bool,
    /// The channel's drainer's mark ([`Self::admit_drained`]).
    drained: ReaderMark,
    /// Report mode only: the next id at each phase boundary of this tick and
    /// of the last one that ended, so a breach names where its writer runs.
    segments: Vec<(&'static str, usize)>,
    previous_segments: Vec<(&'static str, usize)>,
    late: std::sync::atomic::AtomicU64,
    _channel: std::marker::PhantomData<fn() -> M>,
}

impl<M: Message> Default for InTickWindow<M> {
    fn default() -> Self {
        Self { previous: 0..0, tick: 0, in_tick: false, drained: ReaderMark::default(), segments: Vec::new(), previous_segments: Vec::new(), late: Default::default(), _channel: std::marker::PhantomData }
    }
}

impl<M: Message> InTickWindow<M> {
    /// The head of a sim tick.
    pub fn begin_tick(&mut self) {
        self.tick += 1;
        self.in_tick = true;
        self.segments.clear();
    }

    /// The tail of a sim tick; the channel's next message takes the id `next`.
    pub fn end_tick(&mut self, next: usize) {
        self.previous.end = next;
        self.in_tick = false;
        self.previous_segments = std::mem::take(&mut self.segments);
    }

    /// How many messages readers that ran before their writer found a tick late.
    pub fn late(&self) -> u64 {
        self.late.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The system `reader` is about to take the messages `ids`, oldest first;
    /// `mark` is where and when it last read, which this updates. Returns how
    /// many of the oldest it must drop: those written inside an earlier tick.
    ///
    /// A reader that ran in the tick before knows a stale message was written
    /// after it. One that did not run (gated, or skipped by
    /// `a_message_waits` on an empty channel) cannot tell, and drops it
    /// quietly; under `AMBITION_STRICT_IN_TICK=report` the phase boundaries
    /// say where it runs, and a stale message written in its phase or a later
    /// one is reported however it was skipped.
    pub fn admit(&self, reader: &dyn std::fmt::Display, ids: std::ops::Range<usize>, mark: &mut ReaderMark) -> usize {
        if !self.in_tick {
            return 0;
        }
        let ran_last_tick = mark.read_in == Some(self.tick - 1);
        mark.read_in = Some(self.tick);
        let slot = mark.slot;
        // The phase boundaries this tick has passed: the reader's place.
        if !self.previous_segments.is_empty() || !self.segments.is_empty() {
            mark.slot = Some(self.segments.len());
        }
        let stale = ids.start..ids.end.min(self.previous.end);
        if stale.is_empty() {
            return 0;
        }
        // The phase the newest stale message was written in, as boundaries passed.
        let written_in = self.previous_segments.iter().filter(|(_, id)| *id <= stale.end - 1).count();
        let after_its_place = slot.is_some_and(|slot| written_in >= slot);
        if ran_last_tick {
            self.late.fetch_add(stale.len() as u64, std::sync::atomic::Ordering::Relaxed);
            tracing::error!(
                "{} message(s) of the rollback-cleared channel `{}` were written after its reader `{reader}` in \
                 the sim tick; they are dropped, as a rewind would drop them",
                stale.len(),
                std::any::type_name::<M>()
            );
        }
        match std::env::var("AMBITION_STRICT_IN_TICK").as_deref() {
            Ok("1") if ran_last_tick => panic!(
                "{} message(s) of the rollback-cleared channel `{}` were written after its reader `{reader}` in \
                 the sim tick",
                stale.len(),
                std::any::type_name::<M>()
            ),
            // A census of every breach, not only the first of each test.
            Ok("report") if ran_last_tick || after_its_place => {
                let after = written_in.checked_sub(1).map_or("the tick head", |at| self.previous_segments[at].0);
                eprintln!(
                    "IN_TICK_BREACH {} {reader} {} written-after={after} ran-last-tick={ran_last_tick} in={}",
                    std::any::type_name::<M>(),
                    stale.len(),
                    std::thread::current().name().unwrap_or("?")
                );
            }
            _ => {}
        }
        stale.len()
    }

    /// As [`Self::admit`], for the one reader that drains the channel.
    pub fn admit_drained(&mut self, reader: &dyn std::fmt::Display, ids: std::ops::Range<usize>) -> usize {
        let mut mark = self.drained;
        let stale = self.admit(reader, ids, &mut mark);
        self.drained = mark;
        stale
    }
}

/// Where and when a reader last read a channel, for [`InTickWindow::admit`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ReaderMark {
    /// The sim tick.
    read_in: Option<u64>,
    /// The phase boundaries passed when it read (report mode only).
    slot: Option<usize>,
}

/// The id the channel's next message takes.
pub fn next_message_id<M: Message>(messages: &Messages<M>) -> usize {
    messages.oldest_message_count() + messages.len()
}

/// The ids of the messages the channel holds, oldest first: those a reader
/// that drains it takes.
pub fn held_message_ids<M: Message>(messages: &Messages<M>) -> std::ops::Range<usize> {
    messages.oldest_message_count()..next_message_id(messages)
}

/// The head of a sim tick, for [`InTickWindow`].
pub fn mark_in_tick_head<M: Message>(window: Option<ResMut<InTickWindow<M>>>) {
    if let Some(mut window) = window {
        window.begin_tick();
    }
}

/// A phase boundary of a sim tick, `name`d, for a breach report of
/// [`InTickWindow`] (`AMBITION_STRICT_IN_TICK=report`).
pub fn mark_in_tick_segment<M: Message>(
    name: &'static str,
) -> impl FnMut(Option<Res<Messages<M>>>, Option<ResMut<InTickWindow<M>>>) {
    move |messages, window| {
        if let (Some(messages), Some(mut window)) = (messages, window) {
            let id = next_message_id(&messages);
            window.segments.push((name, id));
        }
    }
}

/// The tail of a sim tick, for [`InTickWindow`].
pub fn mark_in_tick_tail<M: Message>(messages: Option<Res<Messages<M>>>, window: Option<ResMut<InTickWindow<M>>>) {
    if let (Some(messages), Some(mut window)) = (messages, window) {
        window.end_tick(next_message_id(&messages));
    }
}

/// The live stream of a channel while a replay has its own.
#[derive(Resource)]
pub struct SuspendedMessages<M: Message> {
    original: Messages<M>,
    /// The live stream's in-tick window, when the channel keeps one.
    window: Option<InTickWindow<M>>,
    sequence: u64,
}

/// Start a private stream for a replay. If the channel is absent, do nothing.
/// Call this outside the schedules that read, write, or update the stream.
/// Use ReplayMessageReader for readers that also run in the replay.
pub fn isolate_messages_for_replay<M: Message>(world: &mut World) {
    assert!(
        !world.contains_resource::<SuspendedMessages<M>>(),
        "message replays cannot nest"
    );
    if !world.contains_resource::<Messages<M>>() {
        return;
    }
    let mut counter = world.get_resource_or_init::<ReplaySequence>();
    let sequence = counter
        .0
        .checked_add(1)
        .expect("message replay sequence exhausted");
    counter.0 = sequence;

    let original = world
        .remove_resource::<Messages<M>>()
        .expect("the channel exists");
    // The replay's ticks are not the live ticks: they get a window of their
    // own, and the live one resumes where it stopped.
    let window = world.remove_resource::<InTickWindow<M>>();
    if window.is_some() {
        world.insert_resource(InTickWindow::<M>::default());
    }
    world.insert_resource(SuspendedMessages { original, window, sequence });
    world.insert_resource(Messages::<M>::default());
}

/// Restore the live stream, including its message ids and pending payloads.
pub fn restore_messages_after_replay<M: Message>(world: &mut World) {
    if let Some(suspended) = world.remove_resource::<SuspendedMessages<M>>() {
        world.insert_resource(suspended.original);
        let replayed = world.remove_resource::<InTickWindow<M>>();
        if let Some(live) = suspended.window {
            // A breach found in the replay is a breach of the schedule.
            live.late.fetch_add(replayed.map_or(0, |window| window.late()), std::sync::atomic::Ordering::Relaxed);
            world.insert_resource(live);
        }
    }
}

struct Cursors<M: Message> {
    live: MessageCursor<M>,
    replay: MessageCursor<M>,
    sequence: Option<u64>,
    /// The live cursor's mark ([`InTickWindow::admit`]).
    mark: ReaderMark,
    /// The replay cursor's mark, begun with each replay.
    replay_mark: ReaderMark,
}

impl<M: Message> Default for Cursors<M> {
    fn default() -> Self {
        Self {
            live: Default::default(),
            replay: Default::default(),
            sequence: None,
            mark: ReaderMark::default(),
            replay_mark: ReaderMark::default(),
        }
    }
}

impl<M: Message> Cursors<M> {
    fn selected(&mut self, sequence: Option<u64>) -> &mut MessageCursor<M> {
        self.selected_with_mark(sequence).0
    }

    fn selected_with_mark(&mut self, sequence: Option<u64>) -> (&mut MessageCursor<M>, &mut ReaderMark) {
        if sequence.is_some() {
            if self.sequence != sequence {
                self.replay = MessageCursor::default();
                self.replay_mark = ReaderMark::default();
                self.sequence = sequence;
            }
            (&mut self.replay, &mut self.replay_mark)
        } else {
            (&mut self.live, &mut self.mark)
        }
    }

    fn current(&self, sequence: Option<u64>) -> Option<&MessageCursor<M>> {
        match sequence {
            None => Some(&self.live),
            Some(_) if sequence == self.sequence => Some(&self.replay),
            _ => None,
        }
    }
}

/// Read from the private cursor during a replay. Read from the live cursor
/// at all other times. Each replay starts with a new private cursor.
/// Keep ordinary Bevy message readers out of schedules that replay this channel.
#[derive(SystemParam)]
pub struct ReplayMessageReader<'w, 's, M: Message> {
    cursors: Local<'s, Cursors<M>>,
    messages: Res<'w, Messages<M>>,
    suspended: Option<Res<'w, SuspendedMessages<M>>>,
    window: Option<Res<'w, InTickWindow<M>>>,
    /// The reading system, named when it breaks the in-tick contract.
    system: bevy_ecs::system::SystemName,
}

impl<M: Message> ReplayMessageReader<'_, '_, M> {
    pub fn read(&mut self) -> MessageIterator<'_, M> {
        self.read_with_id().without_id()
    }

    pub fn read_with_id(&mut self) -> MessageIteratorWithId<'_, M> {
        let sequence = self.suspended.as_ref().map(|suspended| suspended.sequence);
        if let Some(window) = self.window.as_deref() {
            let next = next_message_id(&self.messages);
            let (cursor, mark) = self.cursors.selected_with_mark(sequence);
            let stale = window.admit(&self.system.name(), next - cursor.len(&self.messages)..next, mark);
            let mut dropped = cursor.read(&self.messages);
            for _ in 0..stale {
                dropped.next();
            }
        }
        self.cursors.selected(sequence).read_with_id(&self.messages)
    }

    pub fn len(&self) -> usize {
        let sequence = self.suspended.as_ref().map(|suspended| suspended.sequence);
        self.cursors
            .current(sequence)
            .map_or(self.messages.len(), |cursor| cursor.len(&self.messages))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&mut self) {
        let sequence = self.suspended.as_ref().map(|suspended| suspended.sequence);
        self.cursors.selected(sequence).clear(&self.messages);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_ecs::system::SystemState;

    #[derive(Message)]
    struct Notice(u8);

    #[test]
    fn a_replay_preserves_different_live_reader_positions_and_message_ids() {
        let mut world = World::new();
        world.init_resource::<Messages<Notice>>();
        let mut fast = SystemState::<ReplayMessageReader<Notice>>::new(&mut world);
        let mut slow = SystemState::<ReplayMessageReader<Notice>>::new(&mut world);
        world.write_message(Notice(0));
        assert_eq!(
            fast.get_mut(&mut world)
                .unwrap()
                .read()
                .map(|n| n.0)
                .collect::<Vec<_>>(),
            [0]
        );
        for value in [9, 10] {
            isolate_messages_for_replay::<Notice>(&mut world);
            world.write_message(Notice(value));
            assert_eq!(
                fast.get_mut(&mut world)
                    .unwrap()
                    .read_with_id()
                    .map(|(n, id)| (n.0, id.id))
                    .collect::<Vec<_>>(),
                [(value, 0)]
            );
            assert_eq!(
                slow.get_mut(&mut world)
                    .unwrap()
                    .read()
                    .map(|n| n.0)
                    .collect::<Vec<_>>(),
                [value]
            );
            restore_messages_after_replay::<Notice>(&mut world);
        }
        world.write_message(Notice(1));
        assert_eq!(
            fast.get_mut(&mut world)
                .unwrap()
                .read_with_id()
                .map(|(n, id)| (n.0, id.id))
                .collect::<Vec<_>>(),
            [(1, 1)]
        );
        assert_eq!(
            slow.get_mut(&mut world)
                .unwrap()
                .read()
                .map(|n| n.0)
                .collect::<Vec<_>>(),
            [0, 1]
        );
    }

    #[test]
    fn a_failed_start_leaves_the_current_stream_intact() {
        use std::panic::{catch_unwind, AssertUnwindSafe};

        let mut world = World::new();
        isolate_messages_for_replay::<Notice>(&mut world);
        restore_messages_after_replay::<Notice>(&mut world);
        assert!(!world.contains_resource::<Messages<Notice>>());

        world.init_resource::<Messages<Notice>>();
        world.write_message(Notice(0));
        isolate_messages_for_replay::<Notice>(&mut world);
        world.write_message(Notice(9));
        let start = |world: &mut World| {
            catch_unwind(AssertUnwindSafe(|| {
                isolate_messages_for_replay::<Notice>(world)
            }))
        };
        assert!(start(&mut world).is_err());
        assert_eq!(world.resource::<Messages<Notice>>().len(), 1);

        restore_messages_after_replay::<Notice>(&mut world);
        world.insert_resource(ReplaySequence(u64::MAX));
        assert!(start(&mut world).is_err());
        let mut reader = SystemState::<ReplayMessageReader<Notice>>::new(&mut world);
        assert_eq!(
            reader
                .get_mut(&mut world)
                .unwrap()
                .read()
                .map(|n| n.0)
                .collect::<Vec<_>>(),
            [0]
        );
    }

    /// A SIM-TICK READER IS NEVER HANDED A MESSAGE OF AN EARLIER TICK, as a
    /// rewind would never hand it one. A message written after the reader in
    /// its tick is dropped and counted; one written in a tick the reader did
    /// not run in is dropped quietly; one written between ticks is handed over.
    #[test]
    fn a_reader_takes_only_its_own_ticks_messages_and_counts_a_writer_after_it() {
        let mut world = World::new();
        world.init_resource::<Messages<Notice>>();
        world.init_resource::<InTickWindow<Notice>>();
        let mut reader = SystemState::<ReplayMessageReader<Notice>>::new(&mut world);
        let mut marks =
            SystemState::<(Option<Res<Messages<Notice>>>, Option<ResMut<InTickWindow<Notice>>>)>::new(&mut world);
        let mut tick = |world: &mut World, before: Option<u8>, reads: bool, after: Option<u8>| -> Vec<u8> {
            let (_, w) = marks.get_mut(world).unwrap();
            mark_in_tick_head(w);
            if let Some(value) = before {
                world.write_message(Notice(value));
            }
            let read = if reads { reader.get_mut(world).unwrap().read().map(|n| n.0).collect() } else { Vec::new() };
            if let Some(value) = after {
                world.write_message(Notice(value));
            }
            let (m, w) = marks.get_mut(world).unwrap();
            mark_in_tick_tail(m, w);
            read
        };
        let late = |world: &World| world.resource::<InTickWindow<Notice>>().late();
        assert_eq!(tick(&mut world, Some(1), true, None), [1]);
        world.write_message(Notice(2));
        assert_eq!(tick(&mut world, None, true, Some(3)), [2], "written between ticks: handed over");
        assert_eq!(late(&world), 0);
        assert_eq!(tick(&mut world, None, true, None), Vec::<u8>::new(), "written after its reader: dropped");
        assert_eq!(late(&world), 1, "and counted");
        assert_eq!(tick(&mut world, Some(4), false, None), Vec::<u8>::new());
        assert_eq!(tick(&mut world, Some(5), true, None), [5], "a tick it skipped: dropped");
        assert_eq!(late(&world), 1, "quietly");
    }

    #[derive(Message)]
    struct Order(u8);

    /// What the tick's systems saw, and the tick's number for its writers.
    #[derive(Resource, Default)]
    struct Seen {
        tick: u8,
        read: Vec<Vec<u8>>,
        drained: Vec<Vec<u8>>,
    }

    /// One sim tick: a writer before the reader and the drainer, and one
    /// after them, which breaks the contract every tick.
    fn sim_tick() -> bevy_ecs::schedule::Schedule {
        use bevy_ecs::prelude::{IntoScheduleConfigs, MessageWriter};
        fn early(mut seen: ResMut<Seen>, mut notices: MessageWriter<Notice>, mut orders: MessageWriter<Order>) {
            seen.tick += 1;
            notices.write(Notice(seen.tick * 10 + 1));
            orders.write(Order(seen.tick * 10 + 1));
        }
        fn read(mut reader: ReplayMessageReader<Notice>, mut seen: ResMut<Seen>) {
            let read = reader.read().map(|n| n.0).collect();
            seen.read.push(read);
        }
        fn drain(world: &mut World) {
            let ids = held_message_ids(world.resource::<Messages<Order>>());
            let stale = world.resource_mut::<InTickWindow<Order>>().admit_drained(&"drain", ids);
            let drained = world.resource_mut::<Messages<Order>>().drain().skip(stale).map(|o| o.0).collect();
            world.resource_mut::<Seen>().drained.push(drained);
        }
        fn late(seen: Res<Seen>, mut notices: MessageWriter<Notice>, mut orders: MessageWriter<Order>) {
            notices.write(Notice(seen.tick * 10 + 2));
            orders.write(Order(seen.tick * 10 + 2));
        }
        let mut schedule = bevy_ecs::schedule::Schedule::default();
        schedule.add_systems(
            (
                (mark_in_tick_head::<Notice>, mark_in_tick_head::<Order>),
                early,
                (read, drain),
                late,
                (mark_in_tick_tail::<Notice>, mark_in_tick_tail::<Order>),
            )
                .chain(),
        );
        schedule
    }

    fn sim_world() -> World {
        let mut world = World::new();
        world.init_resource::<Messages<Notice>>();
        world.init_resource::<Messages<Order>>();
        world.init_resource::<InTickWindow<Notice>>();
        world.init_resource::<InTickWindow<Order>>();
        world.init_resource::<Seen>();
        world
    }

    fn take_seen(world: &mut World, tick: u8) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
        let mut seen = world.resource_mut::<Seen>();
        seen.tick = tick;
        (std::mem::take(&mut seen.read), std::mem::take(&mut seen.drained))
    }

    /// A LIVE RUN, ITS RESIMULATION AFTER A WHOLE-SESSION REWIND, AND A PRIVATE
    /// REPLAY OF THE SAME TICKS READ THE SAME MESSAGES, with a writer after
    /// its readers every tick. The replay keeps its own window and marks: the
    /// live stream's message written between ticks, the live reader's place
    /// and the live window come back as they were.
    #[test]
    fn a_live_run_its_rewind_and_a_private_replay_read_the_same_messages() {
        let mut world = sim_world();
        let mut schedule = sim_tick();
        for _ in 0..4 {
            schedule.run(&mut world);
        }
        let live = take_seen(&mut world, 0);
        let own_tick = |t: u8| vec![t * 10 + 1];
        assert_eq!(live.0, (1..=4).map(own_tick).collect::<Vec<_>>(), "each tick reads its own message only");
        assert_eq!(live.1, live.0, "and so does the drainer");
        let late_live = world.resource::<InTickWindow<Notice>>().late();
        assert_eq!(late_live, 3, "the late writer is counted each tick its reader ran before");

        // A whole-session rewind clears the channels and runs the ticks again.
        world.resource_mut::<Messages<Notice>>().clear();
        world.resource_mut::<Messages<Order>>().clear();
        for _ in 0..4 {
            schedule.run(&mut world);
        }
        assert_eq!(take_seen(&mut world, 0), live, "the resimulation read what the run read");

        // A private replay of the ticks, with a live message waiting between ticks.
        world.write_message(Notice(99));
        isolate_messages_for_replay::<Notice>(&mut world);
        isolate_messages_for_replay::<Order>(&mut world);
        for _ in 0..4 {
            schedule.run(&mut world);
        }
        assert_eq!(take_seen(&mut world, 4), live, "the replay read what the run read");
        assert_eq!(world.resource::<InTickWindow<Notice>>().late(), 3, "the replay's own breaches");
        restore_messages_after_replay::<Notice>(&mut world);
        restore_messages_after_replay::<Order>(&mut world);
        let late_after = world.resource::<InTickWindow<Notice>>().late();
        assert_eq!(late_after, late_live + 3 + 3, "the live window keeps counting, with the replay's breaches");

        // The live stream resumes: its between-ticks message is handed over,
        // the late write of its last tick is dropped.
        schedule.run(&mut world);
        let (read, drained) = take_seen(&mut world, 0);
        assert_eq!(read, [vec![99, 51]]);
        assert_eq!(drained, [vec![51]]);
    }
}
