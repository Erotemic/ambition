//! The notes of a move that its player can press on ([`MoveSpec::beats`]).
//!
//! [`MoveSpec::beats`]: crate::MoveSpec::beats

use serde::{Deserialize, Serialize};

use crate::EffectRef;

/// A timed-press skill shot: a move that plays by itself and pays more for an
/// Attack or Special press on each of its beats.
///
/// A press inside a beat's window plays it, and its effect fires on that
/// tick. A press just before the window spoils the beat, so mashing does not
/// play a riff. From the first beat's guard to the last beat's end the press
/// belongs to the riff: it is not buffered as the next action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveBeats {
    /// How far from a beat a press may be, each way, in seconds of the move.
    pub window_s: f32,
    /// How far before a beat's window a press spoils it, in seconds.
    pub guard_s: f32,
    /// In time order, at most [`MoveBeats::MAX`].
    pub beats: Vec<MoveBeat>,
}

/// One beat of a [`MoveBeats`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveBeat {
    /// Seconds from the move's start.
    pub at_s: f32,
    /// The lane it is drawn in. Any press plays any lane.
    #[serde(default)]
    pub lane: u8,
    /// What a press on the beat does.
    pub on_time: EffectRef,
    /// The sound of a press on the beat.
    #[serde(default)]
    pub cue: Option<String>,
}

/// What a press did to a [`MoveBeats`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatPress {
    /// The press played this beat.
    Played(usize),
    /// The press came too early and this beat is lost.
    Spoiled(usize),
}

impl MoveBeats {
    /// The width of the bit set a playback keeps its beats in.
    pub const MAX: usize = 16;

    /// The first beat that can still be played at `t`, when the beats in
    /// `judged` are over.
    pub fn next(&self, t: f32, judged: u16) -> Option<(usize, &MoveBeat)> {
        self.beats
            .iter()
            .enumerate()
            .take(Self::MAX)
            .find(|(index, beat)| judged & (1 << index) == 0 && t <= beat.at_s + self.window_s)
    }

    /// What a press at `t` does, when the beats in `judged` are over.
    pub fn press(&self, t: f32, judged: u16) -> Option<BeatPress> {
        let (index, beat) = self.next(t, judged)?;
        let early = beat.at_s - self.window_s - t;
        if early <= 0.0 {
            Some(BeatPress::Played(index))
        } else if early <= self.guard_s {
            Some(BeatPress::Spoiled(index))
        } else {
            None
        }
    }

    /// Does a press at `t` belong to the riff?
    pub fn owns_press(&self, t: f32) -> bool {
        let (Some(first), Some(last)) = (self.beats.first(), self.beats.last()) else {
            return false;
        };
        t >= first.at_s - self.window_s - self.guard_s && t <= last.at_s + self.window_s
    }

    /// Everything wrong with these beats on a move of `duration_s`.
    pub fn problems(&self, duration_s: f32) -> Vec<String> {
        let mut problems = Vec::new();
        if self.beats.is_empty() || self.beats.len() > Self::MAX {
            problems.push(format!("a riff has 1 to {} beats, not {}", Self::MAX, self.beats.len()));
        }
        if !(self.window_s > 0.0) || !(self.guard_s >= 0.0) {
            problems.push("a beat's window must be positive and its guard not negative".to_string());
        }
        if let Some(last) = self.beats.last().filter(|beat| beat.at_s + self.window_s > duration_s) {
            problems.push(format!("the beat at {}s can not be played in a move of {duration_s}s", last.at_s));
        }
        if self.beats.windows(2).any(|pair| pair[1].at_s - pair[0].at_s < 2.0 * self.window_s) {
            problems.push("two beats are out of order, or so near that their windows meet".to_string());
        }
        problems
    }
}
