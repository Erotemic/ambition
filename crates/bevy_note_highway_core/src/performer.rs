//! Who plays the notes.

use std::ops::Range;

/// A script that plays each note on time, except where it is told to miss.
///
/// Mistakes are ranges of song time. A note that starts in one is missed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Performer {
    mistakes: Vec<Range<f64>>,
}

impl Performer {
    pub fn flawless() -> Self {
        Self::default()
    }

    pub fn with_mistakes(mistakes: impl IntoIterator<Item = Range<f64>>) -> Self {
        Self { mistakes: mistakes.into_iter().collect() }
    }

    /// Miss every note from `now` for `seconds` of the song.
    pub fn fumble(&mut self, now: f64, seconds: f64) {
        self.mistakes.push(now..now + seconds);
    }

    pub fn misses(&self, time: f64) -> bool {
        self.mistakes.iter().any(|range| range.contains(&time))
    }
}
