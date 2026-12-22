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

/// How much of a chart a player gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    #[default]
    Easy,
    Medium,
    Hard,
    /// The whole chart.
    Expert,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::Easy, Self::Medium, Self::Hard, Self::Expert];

    pub fn name(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Medium => "Medium",
            Self::Hard => "Hard",
            Self::Expert => "Expert",
        }
    }
}

impl Chart {
    /// The chart for a level: the lower ones have fewer notes, in fewer lanes,
    /// with no chords. The notes on the beat stay before those between beats.
    pub fn at_level(&self, level: Level) -> Self {
        // The least time between notes, in beats, and the lanes in use.
        let (gap, lanes, chords) = match level {
            Level::Easy => (0.95, 3, false),
            Level::Medium => (0.72, 4, false),
            Level::Hard => (0.3, self.lanes, true),
            Level::Expert => return self.clone(),
        };
        let lanes = lanes.min(self.lanes);
        let beat = self.beats.windows(2).map(|pair| pair[1].time - pair[0].time).next().unwrap_or(0.5);
        let weight = |note: &Note| {
            let next = self.beats.partition_point(|line| line.time < note.time - 0.01);
            match self.beats.get(next) {
                Some(line) if (line.time - note.time).abs() <= 0.01 => 2 + u8::from(line.bar),
                _ => u8::from((self.beat_phase(note.time) - 0.5).abs() < 0.04),
            }
        };
        let mut notes: Vec<Note> = Vec::new();
        for note in &self.notes {
            let mut note = *note;
            if !chords {
                note.lanes = 1 << (note.lanes.trailing_zeros() as usize * lanes / self.lanes);
            }
            match notes.last_mut().filter(|last| note.time - last.time < gap * beat) {
                Some(last) if weight(&note) > weight(last) => *last = note,
                Some(_) => {}
                None => notes.push(note),
            }
        }
        // A note that took the place of one before it can meet a held tail.
        for index in 1..notes.len() {
            let free = notes[index].time - notes[index - 1].time - 0.1;
            if notes[index - 1].sustain > free {
                notes[index - 1].sustain = free.max(0.0);
            }
        }
        Self { notes, ..self.clone() }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lower_level_has_fewer_notes_and_keeps_the_beat() {
        let notes = (0..400).map(|i| Note { time: f64::from(i) * 0.1, lanes: 0b11 << (i % 4), sustain: 0.0, kind: NoteKind::Strum, star: false }).collect();
        let beats = (0..200).map(|i| Beat { time: f64::from(i) * 0.4, bar: i % 4 == 0 }).collect();
        let chart = Chart { title: "Test".into(), lanes: 5, duration: 60.0, notes, beats, sections: vec![] };
        let counts = Level::ALL.map(|level| {
            let eased = chart.at_level(level);
            eased.validate().unwrap();
            let least = eased.notes.windows(2).map(|pair| pair[1].time - pair[0].time).fold(f64::MAX, f64::min);
            (eased.notes.len(), (least / 0.1).round() as u32)
        });
        assert!(counts.windows(2).all(|pair| pair[0].0 <= pair[1].0), "{counts:?}");
        assert_eq!(counts.map(|(_, least)| least), [4, 3, 2, 1], "{counts:?}");
        assert_eq!((counts[0].0, counts[3].0), (100, 400));
        let easy = chart.at_level(Level::Easy);
        assert!(easy.notes.iter().all(|note| note.lanes.count_ones() == 1 && note.lanes < 0b1000));
        assert!(easy.notes.iter().all(|note| (note.time / 0.4 - (note.time / 0.4).round()).abs() < 1e-6));
    }
}
