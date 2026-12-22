//! A run: one performance of a chart, from its first note to its last.

use std::sync::Arc;

use crate::{Chart, Performer, MAX_LANES};

const POINTS_PER_LANE: f64 = 50.0;
const POINTS_PER_HELD_SECOND: f64 = 60.0;
const STREAK_PER_MULTIPLIER: u32 = 10;
const MAX_MULTIPLIER: u32 = 4;
const CROWD_PER_HIT: f32 = 0.012;
const CROWD_PER_MISS: f32 = 0.045;
/// A complete star phrase gives this much of the star meter.
const STAR_PER_PHRASE: f32 = 0.25;
/// The star meter must have this much before it can be used.
const STAR_TO_START: f32 = 0.5;
/// Seconds a full star meter lasts.
const STAR_SECONDS: f32 = 25.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoteState {
    /// Not reached yet.
    Ahead,
    /// Hit, and held now.
    Held,
    /// Hit, and complete.
    Hit,
    Missed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RunEvent {
    Hit { note: usize },
    /// A held note came to its end.
    HoldEnded { note: usize },
    /// `streak` is the length of the streak that it ended.
    Missed { note: usize, streak: u32 },
    StarPhrase,
    StarEnded,
    Finished,
}

#[derive(Clone, Debug)]
pub struct Run {
    chart: Arc<Chart>,
    states: Vec<NoteState>,
    /// The first note that is still ahead.
    next: usize,
    time: f64,
    streak: u32,
    best_streak: u32,
    hits: u32,
    misses: u32,
    score: f64,
    crowd: f32,
    star: f32,
    star_active: bool,
    finished: bool,
}

impl Run {
    pub fn new(chart: Arc<Chart>) -> Self {
        Self::starting_at(chart, 0.0)
    }

    /// A run that joins the song at `time`. The notes before it count for
    /// nothing.
    pub fn starting_at(chart: Arc<Chart>, time: f64) -> Self {
        let next = chart.notes.partition_point(|note| note.time < time);
        let mut states = vec![NoteState::Ahead; chart.notes.len()];
        states[..next].fill(NoteState::Hit);
        Self {
            chart,
            states,
            next,
            time,
            streak: 0,
            best_streak: 0,
            hits: 0,
            misses: 0,
            score: 0.0,
            crowd: 0.6,
            star: 0.0,
            star_active: false,
            finished: false,
        }
    }

    pub fn chart(&self) -> &Arc<Chart> {
        &self.chart
    }
    pub fn state(&self, note: usize) -> NoteState {
        self.states[note]
    }
    pub fn streak(&self) -> u32 {
        self.streak
    }
    pub fn best_streak(&self) -> u32 {
        self.best_streak
    }
    pub fn hits(&self) -> u32 {
        self.hits
    }
    pub fn misses(&self) -> u32 {
        self.misses
    }
    pub fn score(&self) -> u64 {
        self.score as u64
    }
    /// How much the crowd likes it, from 0 to 1.
    pub fn crowd(&self) -> f32 {
        self.crowd
    }
    /// The star meter, from 0 to 1.
    pub fn star(&self) -> f32 {
        self.star
    }
    pub fn star_active(&self) -> bool {
        self.star_active
    }
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// The multiplier the streak gives, without the star's.
    pub fn streak_multiplier(&self) -> u32 {
        (1 + self.streak / STREAK_PER_MULTIPLIER).min(MAX_MULTIPLIER)
    }

    pub fn multiplier(&self) -> u32 {
        self.streak_multiplier() * if self.star_active { 2 } else { 1 }
    }

    /// How far the streak is toward the next multiplier, from 0 to 1.
    pub fn multiplier_progress(&self) -> f32 {
        if self.streak_multiplier() == MAX_MULTIPLIER {
            1.0
        } else {
            (self.streak % STREAK_PER_MULTIPLIER) as f32 / STREAK_PER_MULTIPLIER as f32
        }
    }

    /// The performer goes on to song time `now`. A song that went backward
    /// (a scratch) changes nothing until it passes where it was.
    pub fn advance(&mut self, now: f64, performer: &Performer) -> Vec<RunEvent> {
        let mut events = Vec::new();
        if now <= self.time {
            return events;
        }
        let chart = Arc::clone(&self.chart);
        self.score_holds(&chart, now, &mut events);
        while let Some(note) = chart.notes.get(self.next).filter(|note| note.time <= now) {
            let index = self.next;
            self.next += 1;
            if performer.misses(note.time) {
                self.miss(index, &mut events);
            } else {
                self.hit(index, now, &mut events);
            }
            self.close_star_phrase(&chart, index, &mut events);
        }
        self.spend_star((now - self.time) as f32, &mut events);
        self.time = now;
        if !self.finished && now >= chart.duration {
            self.finished = true;
            events.push(RunEvent::Finished);
        }
        events
    }

    fn hit(&mut self, index: usize, now: f64, events: &mut Vec<RunEvent>) {
        let note = self.chart.notes[index];
        self.streak += 1;
        self.best_streak = self.best_streak.max(self.streak);
        self.hits += 1;
        self.crowd = (self.crowd + CROWD_PER_HIT).min(1.0);
        self.score += POINTS_PER_LANE * f64::from(note.lanes.count_ones()) * f64::from(self.multiplier());
        events.push(RunEvent::Hit { note: index });
        let held = now.min(note.end()) - note.time;
        self.score += held * POINTS_PER_HELD_SECOND * f64::from(self.multiplier());
        self.states[index] = if note.end() > now { NoteState::Held } else { NoteState::Hit };
        if note.sustain > 0.0 && note.end() <= now {
            events.push(RunEvent::HoldEnded { note: index });
        }
    }

    fn miss(&mut self, index: usize, events: &mut Vec<RunEvent>) {
        events.push(RunEvent::Missed { note: index, streak: self.streak });
        self.streak = 0;
        self.misses += 1;
        self.crowd = (self.crowd - CROWD_PER_MISS).max(0.0);
        self.states[index] = NoteState::Missed;
    }

    fn score_holds(&mut self, chart: &Chart, now: f64, events: &mut Vec<RunEvent>) {
        for index in chart.notes_between(self.time, now) {
            if self.states[index] != NoteState::Held {
                continue;
            }
            let end = chart.notes[index].end();
            self.score += (now.min(end) - self.time) * POINTS_PER_HELD_SECOND * f64::from(self.multiplier());
            if end <= now {
                self.states[index] = NoteState::Hit;
                events.push(RunEvent::HoldEnded { note: index });
            }
        }
    }

    /// The last note of a star phrase fills the meter when all of the
    /// phrase was hit.
    fn close_star_phrase(&mut self, chart: &Chart, index: usize, events: &mut Vec<RunEvent>) {
        let is_star = |i: usize| chart.notes.get(i).is_some_and(|note| note.star);
        if !is_star(index) || is_star(index + 1) {
            return;
        }
        let whole = (0..=index).rev().take_while(|i| is_star(*i)).all(|i| self.states[i] != NoteState::Missed);
        if whole {
            self.add_star(STAR_PER_PHRASE);
            events.push(RunEvent::StarPhrase);
        }
    }

    /// Add `share` of a full star meter.
    pub fn add_star(&mut self, share: f32) {
        self.star = (self.star + share).clamp(0.0, 1.0);
    }

    /// Use the star meter. False when there is not enough of it.
    pub fn start_star(&mut self) -> bool {
        let starts = !self.star_active && self.star >= STAR_TO_START;
        self.star_active |= starts;
        starts
    }

    fn spend_star(&mut self, seconds: f32, events: &mut Vec<RunEvent>) {
        if !self.star_active {
            return;
        }
        self.star -= seconds / STAR_SECONDS;
        if self.star <= 0.0 {
            self.star = 0.0;
            self.star_active = false;
            events.push(RunEvent::StarEnded);
        }
    }

    /// The lanes a finger is on at `now`: a held note's, and a note's for a
    /// moment about its time. A missed note has none.
    pub fn fingers(&self, now: f64) -> [bool; MAX_LANES] {
        const EARLY: f64 = 0.05;
        const LATE: f64 = 0.07;
        let mut down = [false; MAX_LANES];
        for index in self.chart.notes_between(now - LATE, now + EARLY) {
            if self.states[index] != NoteState::Missed {
                for lane in self.chart.notes[index].lanes() {
                    down[lane] = true;
                }
            }
        }
        down
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Beat, Note, NoteKind};

    fn note(time: f64) -> Note {
        Note { time, lanes: 1, sustain: 0.0, kind: NoteKind::Strum, star: false }
    }

    fn chart(notes: Vec<Note>) -> Arc<Chart> {
        let chart = Chart {
            title: "Test".into(),
            lanes: 5,
            duration: 100.0,
            notes,
            beats: (0..200).map(|i| Beat { time: f64::from(i) * 0.5, bar: i % 4 == 0 }).collect(),
            sections: vec![],
        };
        chart.validate().unwrap();
        Arc::new(chart)
    }

    #[test]
    fn a_flawless_run_builds_the_multiplier_and_a_miss_ends_it() {
        let notes: Vec<_> = (1..=41).map(|i| note(f64::from(i))).collect();
        let mut run = Run::new(chart(notes));
        let performer = Performer::with_mistakes([40.5..41.5]);
        run.advance(9.0, &performer);
        assert_eq!((run.streak(), run.multiplier()), (9, 1));
        run.advance(40.0, &performer);
        assert_eq!((run.streak(), run.multiplier()), (40, 4));
        assert_eq!(run.advance(41.0, &performer), [RunEvent::Missed { note: 40, streak: 40 }]);
        assert_eq!((run.streak(), run.multiplier(), run.best_streak()), (0, 1, 40));
    }

    /// The step size of the frames must not change what a performance earns.
    #[test]
    fn the_score_does_not_depend_on_the_frame_rate() {
        let held = |time, sustain| Note { sustain, ..note(time) };
        let song = chart(vec![held(1.0, 2.0), note(4.0), held(5.0, 0.7)]);
        let play = |step: f64| {
            let mut run = Run::new(song.clone());
            let mut now = 0.0;
            while now < 10.0 {
                now += step;
                run.advance(now, &Performer::flawless());
            }
            run.score()
        };
        assert_eq!(play(1.0 / 144.0), play(0.25));
        assert_eq!(play(1.0 / 30.0), 150 + (2.7 * 60.0) as u64);
    }

    #[test]
    fn a_scratch_backward_does_not_play_a_note_again() {
        let mut run = Run::new(chart(vec![note(1.0), note(2.0)]));
        let performer = Performer::flawless();
        assert_eq!(run.advance(1.1, &performer).len(), 1);
        assert!(run.advance(0.4, &performer).is_empty());
        assert!(run.advance(1.05, &performer).is_empty());
        assert_eq!(run.advance(2.0, &performer), [RunEvent::Hit { note: 1 }]);
        assert_eq!(run.hits(), 2);
    }

    #[test]
    fn only_a_whole_star_phrase_fills_the_meter() {
        let star = |time| Note { star: true, ..note(time) };
        let song = chart(vec![star(1.0), star(2.0), note(3.0), star(4.0), star(5.0), note(6.0), star(7.0)]);
        let mut run = Run::new(song);
        run.advance(8.0, &Performer::with_mistakes([4.5..5.5]));
        assert_eq!(run.star(), 0.5);
        assert!(run.start_star());
        assert!(!run.start_star());
        let events = run.advance(8.0 + 13.0, &Performer::flawless());
        assert_eq!(events, [RunEvent::StarEnded]);
    }
}
