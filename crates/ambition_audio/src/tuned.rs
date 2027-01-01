//! Cues that play along with the music: in the chord of the bar, on the beat.
//!
//! A track can state its score ([`MusicScore`]), and a provider can name the
//! cues that are notes ([`SfxTunedRule`]). While such a track plays, a note
//! moves to the nearest pitch that fits the chord, and waits for the grid of
//! the beat. With no score a note plays as it was authored.
//!
//! All of it is presentation. The simulation does not read the music, so the
//! move that sounds the note keeps its own clock.

#[cfg(any(feature = "kira", test))]
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The harmony of a track on its own clock. The file starts on a downbeat.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MusicScore {
    pub bpm: f32,
    pub beats_per_bar: f32,
    /// The tones of each bar's chord, such as `"D F A C"`. The list repeats.
    pub bars: Vec<String>,
}

/// Names the cues that are notes. A tuned cue has no random pitch.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SfxTunedRule {
    /// A leading part of a cue id.
    pub prefix: String,
    /// The tones in the clip, such as `"D A"`. All of them must fit the chord.
    pub tones: String,
    #[serde(default)]
    pub beat: SfxBeat,
}

/// How a tuned cue keeps time.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum SfxBeat {
    /// It sounds when it is asked for.
    #[default]
    Free,
    /// It waits for the next sixteenth. The notes after it keep its wait, so
    /// a phrase moves as one.
    Leads,
    /// It keeps the wait of the last note that led.
    Follows,
}

/// The wait of the last note that led, and when it was asked for.
#[cfg(any(feature = "kira", test))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Phrase(Option<(Duration, f64)>);

/// A phrase is over when no note led for this long.
#[cfg(any(feature = "kira", test))]
const PHRASE_S: f64 = 1.0;
/// A note this late after a line of the grid is on it.
#[cfg(any(feature = "kira", test))]
const LATE_S: f64 = 0.02;

/// Tones as a set of pitch classes, C at bit 0.
fn tones(text: &str) -> Result<u16, String> {
    let mut set = 0;
    for tone in text.split_whitespace() {
        let (letter, accidental) = tone.split_at(tone.char_indices().nth(1).map_or(tone.len(), |(at, _)| at));
        let natural: i32 = match letter {
            "C" => 0,
            "D" => 2,
            "E" => 4,
            "F" => 5,
            "G" => 7,
            "A" => 9,
            "B" => 11,
            _ => return Err(format!("'{tone}' is not a tone")),
        };
        let shift = match accidental {
            "" => 0,
            "#" => 1,
            "b" => -1,
            _ => return Err(format!("'{tone}' is not a tone")),
        };
        set |= 1 << (natural + shift).rem_euclid(12);
    }
    if set == 0 { Err("a chord needs a tone".to_owned()) } else { Ok(set) }
}

#[cfg(any(feature = "kira", test))]
fn transposed(set: u16, semitones: i32) -> u16 {
    let up = semitones.rem_euclid(12);
    ((set << up) | (set >> (12 - up))) & 0xFFF
}

/// The smallest move, in semitones, that puts all of `note` in `chord`, and
/// down before up. A note that fits nowhere stays.
#[cfg(any(feature = "kira", test))]
fn fit(note: u16, chord: u16) -> i32 {
    (0..=6)
        .flat_map(|by| [-by, by])
        .find(|by| transposed(note, *by) & !chord == 0)
        .unwrap_or(0)
}

impl MusicScore {
    pub fn validate(&self) -> Result<(), String> {
        if !(self.bpm.is_finite() && self.bpm > 0.0 && self.beats_per_bar.is_finite() && self.beats_per_bar > 0.0) {
            return Err("a score needs a positive bpm and beats_per_bar".to_owned());
        }
        if self.bars.is_empty() {
            return Err("a score needs a bar".to_owned());
        }
        self.bars.iter().try_for_each(|bar| tones(bar).map(drop))
    }

    #[cfg(any(feature = "kira", test))]
    fn beat_s(&self) -> f64 {
        60.0 / f64::from(self.bpm)
    }

    #[cfg(any(feature = "kira", test))]
    fn chord_at(&self, seconds: f64) -> Option<u16> {
        let bar = (seconds / (self.beat_s() * f64::from(self.beats_per_bar)) + 1e-6).floor().max(0.0) as usize;
        tones(self.bars.get(bar % self.bars.len().max(1))?).ok()
    }
}

impl SfxTunedRule {
    pub fn validate(&self) -> Result<(), String> {
        if self.prefix.is_empty() {
            return Err("a tuned SFX rule needs a non-empty prefix".to_owned());
        }
        tones(&self.tones).map(drop).map_err(|error| format!("tuned SFX '{}': {error}", self.prefix))
    }

    /// How long this note waits, and its move in semitones, when it is asked
    /// for at `position` of a track with `score`.
    #[cfg(any(feature = "kira", test))]
    pub(crate) fn play(&self, score: &MusicScore, position: f64, now: Duration, phrase: &mut Phrase) -> (Duration, i32) {
        let grid = score.beat_s() / 4.0;
        let kept = phrase.0
            .filter(|(at, _)| now.saturating_sub(*at).as_secs_f64() < PHRASE_S)
            .map(|(_, wait)| wait);
        let line = match (self.beat, kept) {
            (SfxBeat::Free, _) | (SfxBeat::Follows, None) => position,
            (_, Some(wait)) => ((position + wait) / grid).round() * grid,
            (SfxBeat::Leads, None) => ((position - LATE_S) / grid).ceil() * grid,
        };
        let wait = line - position;
        if self.beat == SfxBeat::Leads {
            phrase.0 = Some((now, wait));
        }
        let semitones = match (tones(&self.tones), score.chord_at(line)) {
            (Ok(note), Some(chord)) => fit(note, chord),
            _ => 0,
        };
        (Duration::from_secs_f64(wait.max(0.0)), semitones)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score() -> MusicScore {
        // A bar is 2 s and a sixteenth is 0.125 s.
        MusicScore { bpm: 120.0, beats_per_bar: 4.0, bars: ["D F A C", "A C# E G", "Bb D F"].map(str::to_owned).into() }
    }

    fn rule(tones: &str, beat: SfxBeat) -> SfxTunedRule {
        SfxTunedRule { prefix: "note".into(), tones: tones.into(), beat }
    }

    #[test]
    fn a_note_moves_to_the_nearest_tone_of_the_bars_chord() {
        let at = |tones: &str, position| rule(tones, SfxBeat::Free).play(&score(), position, Duration::ZERO, &mut Phrase::default());
        assert_eq!(at("D", 0.3), (Duration::ZERO, 0));
        assert_eq!(at("D", 2.3), (Duration::ZERO, -1), "D goes to the C# of A7");
        assert_eq!(at("C", 2.3).1, 1, "C goes to the C# of A7");
        assert_eq!(at("D A", 2.3).1, -5, "a power chord moves whole, to A and E");
        assert_eq!(at("A", 4.3).1, 1, "A goes to the Bb");
        assert_eq!(at("D", 8.3).1, -1, "the bars repeat");
    }

    #[test]
    fn a_phrase_waits_as_one_and_lands_on_the_grid() {
        let (score, lead) = (score(), rule("D", SfxBeat::Leads));
        let grid = 0.125;
        // Each start in a sixteenth, with notes that the frames move a little.
        for start in 0..25 {
            let start = 1.0 + f64::from(start) * 0.005;
            let mut phrase = Phrase::default();
            let lines: Vec<f64> = [0.0, 0.258, 0.493, 1.006]
                .map(|note| {
                    let position = start + note;
                    let (wait, _) = lead.play(&score, position, Duration::from_secs_f64(position), &mut phrase);
                    assert!(wait.as_secs_f64() < grid + 0.01, "{wait:?}");
                    (position + wait.as_secs_f64()) / grid
                })
                .into();
            let first = lines[0].round();
            for (line, steps) in lines.iter().zip([0.0, 2.0, 4.0, 8.0]) {
                assert!((line - first - steps).abs() < 0.25, "start {start}: {lines:?}");
            }
        }
    }

    #[test]
    fn a_follower_is_free_until_a_note_leads() {
        let (score, follow) = (score(), rule("D", SfxBeat::Follows));
        let mut phrase = Phrase::default();
        assert_eq!(follow.play(&score, 1.05, Duration::ZERO, &mut phrase).0, Duration::ZERO);
        let (led, _) = rule("D", SfxBeat::Leads).play(&score, 1.05, Duration::ZERO, &mut phrase);
        assert_eq!(follow.play(&score, 1.05, Duration::ZERO, &mut phrase).0, led);
    }

    #[test]
    fn a_score_with_a_word_that_is_not_a_tone_is_refused() {
        assert!(score().validate().is_ok());
        assert!(MusicScore { bars: vec!["D H".into()], ..score() }.validate().is_err());
        assert!(rule("", SfxBeat::Free).validate().is_err());
    }
}
