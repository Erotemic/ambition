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
/// what the tick wrote) is not checked. Nothing is marked or dropped while a
/// replay holds the channel.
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
pub fn mark_in_tick_head<M: Message>(
    suspended: Option<Res<SuspendedMessages<M>>>,
    window: Option<ResMut<InTickWindow<M>>>,
) {
    if let (None, Some(mut window)) = (suspended, window) {
        window.tick += 1;
        window.in_tick = true;
        window.segments.clear();
    }
}

/// A phase boundary of a sim tick, `name`d, for a breach report of
/// [`InTickWindow`] (`AMBITION_STRICT_IN_TICK=report`).
pub fn mark_in_tick_segment<M: Message>(
    name: &'static str,
) -> impl FnMut(Option<Res<Messages<M>>>, Option<Res<SuspendedMessages<M>>>, Option<ResMut<InTickWindow<M>>>) {
    move |messages, suspended, window| {
        if let (Some(messages), None, Some(mut window)) = (messages, suspended, window) {
            let id = next_message_id(&messages);
            window.segments.push((name, id));
        }
    }
}

/// The tail of a sim tick, for [`InTickWindow`].
pub fn mark_in_tick_tail<M: Message>(
    messages: Option<Res<Messages<M>>>,
    suspended: Option<Res<SuspendedMessages<M>>>,
    window: Option<ResMut<InTickWindow<M>>>,
) {
    if let (Some(messages), None, Some(mut window)) = (messages, suspended, window) {
        window.previous.end = next_message_id(&messages);
        window.in_tick = false;
        window.previous_segments = std::mem::take(&mut window.segments);
    }
}

/// The live stream of a channel while a replay has its own.
#[derive(Resource)]
pub struct SuspendedMessages<M: Message> {
    original: Messages<M>,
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
    world.insert_resource(SuspendedMessages { original, sequence });
    world.insert_resource(Messages::<M>::default());
}

/// Restore the live stream, including its message ids and pending payloads.
pub fn restore_messages_after_replay<M: Message>(world: &mut World) {
    if let Some(suspended) = world.remove_resource::<SuspendedMessages<M>>() {
        world.insert_resource(suspended.original);
    }
}

struct Cursors<M: Message> {
    live: MessageCursor<M>,
    replay: MessageCursor<M>,
    sequence: Option<u64>,
    /// The live cursor's mark ([`InTickWindow::admit`]).
    mark: ReaderMark,
}

impl<M: Message> Default for Cursors<M> {
    fn default() -> Self {
        Self {
            live: Default::default(),
            replay: Default::default(),
            sequence: None,
            mark: ReaderMark::default(),
        }
    }
}

impl<M: Message> Cursors<M> {
    fn selected(&mut self, sequence: Option<u64>) -> &mut MessageCursor<M> {
        if sequence.is_some() {
            if self.sequence != sequence {
                self.replay = MessageCursor::default();
                self.sequence = sequence;
            }
            &mut self.replay
        } else {
            &mut self.live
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
        if let (None, Some(window)) = (sequence, self.window.as_deref()) {
            let next = next_message_id(&self.messages);
            let cursors = &mut *self.cursors;
            let stale = window.admit(&self.system.name(), next - cursors.live.len(&self.messages)..next, &mut cursors.mark);
            let mut dropped = cursors.live.read(&self.messages);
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
        let mut marks = SystemState::<(
            Option<Res<Messages<Notice>>>,
            Option<Res<SuspendedMessages<Notice>>>,
            Option<ResMut<InTickWindow<Notice>>>,
        )>::new(&mut world);
        let mut tick = |world: &mut World, before: Option<u8>, reads: bool, after: Option<u8>| -> Vec<u8> {
            let (_, s, w) = marks.get_mut(world).unwrap();
            mark_in_tick_head(s, w);
            if let Some(value) = before {
                world.write_message(Notice(value));
            }
            let read = if reads { reader.get_mut(world).unwrap().read().map(|n| n.0).collect() } else { Vec::new() };
            if let Some(value) = after {
                world.write_message(Notice(value));
            }
            let (m, s, w) = marks.get_mut(world).unwrap();
            mark_in_tick_tail(m, s, w);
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
}
