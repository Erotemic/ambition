//! The director: plays the table's events one beat at a time.
//!
//! The table produces events as fast as decisions are made. The director
//! holds them in a queue and presents each when the one before has had its
//! time on screen. Every beat has a length at speed 1; the speed divides it,
//! and a skip presents everything queued at once. The director stops at a
//! human seat's turn and waits for that seat's answer.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy_poker_core::{ActionKind, PokerEvent, Seat, Street};

use crate::motion::PresentationClock;
use crate::session::PokerSession;
use crate::view::{Beat, TableView};
use crate::viewer::TableViewer;

/// A beat as it is presented, for drawing, sound, reactions and the host.
#[derive(Message, Clone, Debug)]
pub struct Presented {
    /// The whole beat, every card in it: draw it for a viewer as the
    /// viewer's seat may see it ([`Beat::visible_to`]).
    pub beat: Beat,
    /// The beat's length at the current speed (0 when skipped): drawing fits
    /// its motions into it.
    pub seconds: f32,
    /// The beat was presented by a skip: draw its result, not its motion.
    pub skipped: bool,
}

#[derive(Resource, Default)]
pub struct Director {
    pub queue: VecDeque<Beat>,
    /// Presentation seconds until the next beat.
    pub wait: f32,
    /// Present everything up to the next human turn now.
    pub skipping: bool,
    /// The human seat whose turn has been presented: the presentation waits
    /// for its answer, and the table takes an action only from it.
    pub turn: Option<Seat>,
    /// Seconds of presentation still promised by the last beat (motions in
    /// flight); for the host's "is the table busy" question.
    pub busy: f32,
}

impl Director {
    /// No beat waits and none is playing.
    pub fn idle(&self) -> bool {
        self.queue.is_empty() && self.wait <= 0.0
    }

    pub fn push_events(&mut self, events: impl IntoIterator<Item = PokerEvent>) {
        self.queue.extend(events.into_iter().map(Beat::Event));
    }
}

/// How long a beat holds the stage at speed 1.
pub fn beat_seconds(beat: &Beat) -> f32 {
    match beat {
        Beat::Think { decision, .. } => 0.35 + 1.1 * decision.deliberation,
        Beat::Deal { order } => 0.09 * (order.len() * 2) as f32 + 0.45,
        Beat::Turn(_) => 0.0,
        Beat::Event(event) => match event {
            PokerEvent::HandStarted { .. } => 0.55,
            PokerEvent::BlindPosted { .. } => 0.28,
            PokerEvent::HoleCards { .. } => 0.2,
            PokerEvent::ToAct { .. } => 0.0,
            PokerEvent::Acted { kind: ActionKind::Fold, .. } => 0.45,
            PokerEvent::Acted { kind: ActionKind::Check, .. } => 0.4,
            PokerEvent::Acted { all_in: true, .. } => 0.8,
            PokerEvent::Acted { .. } => 0.55,
            PokerEvent::BetsGathered { .. } => 0.5,
            PokerEvent::StreetDealt { street: Street::Flop, .. } => 1.0,
            PokerEvent::StreetDealt { .. } => 0.75,
            PokerEvent::Returned { .. } => 0.4,
            PokerEvent::Revealed { .. } => 0.6,
            PokerEvent::PotAwarded { .. } => 1.3,
            PokerEvent::HandEnded { .. } => 1.6,
            PokerEvent::Eliminated { .. } => 1.2,
            PokerEvent::SessionEnded { .. } => 0.5,
        },
    }
}

/// The next beat to present. The hole cards that follow one another make
/// one sweep. A human seat's turn is a [`Beat::Turn`], unless the seat is
/// getting up: the table folds it without an answer. This is decided when
/// the turn is presented, not when the table reached it, because a seat can
/// ask to get up in between.
fn next_beat(queue: &mut VecDeque<Beat>, session: Option<&PokerSession>) -> Option<Beat> {
    let first = queue.pop_front()?;
    if let Beat::Event(PokerEvent::ToAct { legal }) = &first {
        let answers = |s: &PokerSession| s.players.is_human(legal.seat) && !s.table.leaving(legal.seat);
        if session.is_some_and(answers) {
            return Some(Beat::Turn(*legal));
        }
    }
    let Beat::Event(PokerEvent::HoleCards { seat, cards }) = first else {
        return Some(first);
    };
    let mut order = vec![(seat, cards)];
    while let Some(Beat::Event(PokerEvent::HoleCards { seat, cards })) = queue.front().cloned() {
        queue.pop_front();
        order.push((seat, cards));
    }
    Some(Beat::Deal { order })
}

pub(crate) fn direct(
    mut director: ResMut<Director>,
    mut views: Query<(&TableViewer, &mut TableView)>,
    session: Option<Res<PokerSession>>,
    mut clock: ResMut<PresentationClock>,
    mut presented: MessageWriter<Presented>,
) {
    let skipping = director.skipping;
    if skipping {
        clock.finish_all = true;
    }
    director.wait -= clock.delta;
    director.busy = (director.busy - clock.delta).max(0.0);
    // At most a hand's worth of beats in one frame, so a skip cannot spin.
    for _ in 0..512 {
        if director.turn.is_some() {
            director.skipping = false;
            break;
        }
        if director.wait > 0.0 && !skipping {
            break;
        }
        let Some(beat) = next_beat(&mut director.queue, session.as_deref()) else {
            director.skipping = false;
            break;
        };
        let length = beat_seconds(&beat);
        for (viewer, mut view) in &mut views {
            view.apply(&beat.visible_to(viewer.seat));
        }
        // A human's turn, now shown: wait for the answer.
        if let Beat::Turn(legal) = &beat {
            director.turn = Some(legal.seat);
        }
        let stops = director.turn.is_some();
        let seconds = if skipping { 0.0 } else { length };
        director.wait = if skipping { 0.0 } else { director.wait.max(0.0) + length };
        director.busy = director.busy.max(seconds);
        presented.write(Presented { beat, seconds, skipped: skipping });
        if stops {
            director.skipping = false;
            break;
        }
    }
}
