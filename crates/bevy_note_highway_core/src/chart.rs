//! Charts: the notes of a song, in seconds from its start.

use serde::{Deserialize, Serialize};

/// The most lanes a chart can have.
pub const MAX_LANES: usize = 6;

/// How a note is played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteKind {
    #[default]
    Strum,
    /// Played without a strum, after the note before it.
    HammerOn,
}

/// One note, or a chord when more than one lane is set.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub time: f64,
    /// Bit `i` is lane `i`, from the left.
    pub lanes: u8,
    /// Seconds the note is held after `time`. Zero for a tap.
    #[serde(default)]
    pub sustain: f64,
    #[serde(default)]
    pub kind: NoteKind,
    /// Part of a star phrase. Consecutive star notes are one phrase.
    #[serde(default)]
    pub star: bool,
}

impl Note {
    pub fn lanes(&self) -> impl Iterator<Item = usize> + '_ {
        (0..MAX_LANES).filter(|lane| self.has(*lane))
    }

    pub fn has(&self, lane: usize) -> bool {
        self.lanes & (1 << lane) != 0
    }

    pub fn end(&self) -> f64 {
        self.time + self.sustain
    }
}

/// A line across the track.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    pub time: f64,
    /// The first beat of a bar.
    #[serde(default)]
    pub bar: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub time: f64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    pub title: String,
    pub lanes: usize,
    pub duration: f64,
    pub notes: Vec<Note>,
    pub beats: Vec<Beat>,
    #[serde(default)]
    pub sections: Vec<Section>,
}

/// Why a chart cannot be played.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartError {
    LaneCount(usize),
    /// The note at this index has no lane, or a lane the chart does not have.
    Lanes(usize),
    /// The note or beat at this index is out of order or not in the song.
    Time(usize),
}

impl std::fmt::Display for ChartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LaneCount(count) => write!(f, "a chart has 1 to {MAX_LANES} lanes, not {count}"),
            Self::Lanes(note) => write!(f, "note {note} names no lane, or a lane the chart does not have"),
            Self::Time(index) => write!(f, "item {index} is out of order or not in the song"),
        }
    }
}

impl std::error::Error for ChartError {}

impl Chart {
    /// Check what a [`crate::Run`] relies on.
    pub fn validate(&self) -> Result<(), ChartError> {
        if !(1..=MAX_LANES).contains(&self.lanes) {
            return Err(ChartError::LaneCount(self.lanes));
        }
        let mut last = f64::NEG_INFINITY;
        for (index, note) in self.notes.iter().enumerate() {
            if note.lanes == 0 || usize::from(note.lanes) >> self.lanes != 0 {
                return Err(ChartError::Lanes(index));
            }
            let in_song = note.time >= 0.0 && note.sustain >= 0.0 && note.end() <= self.duration;
            if !in_song || note.time <= last {
                return Err(ChartError::Time(index));
            }
            last = note.time;
        }
        if let Some(index) = self.beats.windows(2).position(|pair| pair[1].time.partial_cmp(&pair[0].time) != Some(std::cmp::Ordering::Greater)) {
            return Err(ChartError::Time(index + 1));
        }
        Ok(())
    }

    /// The indices of the notes that sound at some time from `from` to `to`.
    /// A long held note is found from anywhere along it.
    pub fn notes_between(&self, from: f64, to: f64) -> impl Iterator<Item = usize> + '_ {
        let end = self.notes.partition_point(|note| note.time <= to);
        (0..end).filter(move |index| self.notes[*index].end() >= from)
    }

    /// The indices of the beats from `from` to `to`.
    pub fn beats_between(&self, from: f64, to: f64) -> std::ops::Range<usize> {
        self.beats.partition_point(|beat| beat.time < from)..self.beats.partition_point(|beat| beat.time <= to)
    }

    /// How far through its beat `time` is, from 0 to 1.
    pub fn beat_phase(&self, time: f64) -> f32 {
        let next = self.beats.partition_point(|beat| beat.time <= time);
        let (Some(from), Some(to)) = (next.checked_sub(1).map(|i| self.beats[i].time), self.beats.get(next)) else {
            return 0.0;
        };
        ((time - from) / (to.time - from)) as f32
    }

    pub fn section_at(&self, time: f64) -> Option<&Section> {
        self.sections[..self.sections.partition_point(|section| section.time <= time)].last()
    }
}
