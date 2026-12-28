//! Music as a text file of notes, played by the engine.
//!
//! A `*.tune.ron` file is the first music that needs no recording and no tool.
//! [`TuneLoader`] renders it to an ordinary audio source, so a music track
//! names it by path, as it names an `.ogg` file.
//!
//! In the notes of a voice, `C4` lasts one beat and `C4:2` lasts two, `-` is a
//! rest, `F#3` and `Bb3` are black keys, and `|` ends a bar. Every bar holds
//! exactly [`Tune::beats_per_bar`] beats, and every voice has the same number
//! of bars.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::prelude::TypePath;
use bevy_kira_audio::prelude::{
    AudioSource as KiraAudioSource, Frame, StaticSoundData, StaticSoundSettings,
};
use serde::Deserialize;
use std::f32::consts::TAU;
use std::sync::Arc;

use crate::render::oscillator;
use crate::spec::WaveformSpec;

/// The sample rate at which [`TuneLoader`] renders.
pub const TUNE_SAMPLE_RATE: u32 = 22_050;

const ATTACK_SECONDS: f32 = 0.02;
/// How long a note rings, as a multiple of its written length.
const RING: f32 = 1.5;
/// How far the beats of a bar may be from the right sum, for thirds of a beat.
const BEAT_TOLERANCE: f32 = 1e-3;

/// A short loop, written as notes.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tune {
    pub bpm: f32,
    pub beats_per_bar: u32,
    pub voices: Vec<TuneVoice>,
}

/// One line of notes with one sound.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TuneVoice {
    pub wave: WaveformSpec,
    /// Peak level of each note, from 0 to 1. Voices add up.
    pub volume: f32,
    pub notes: String,
}

/// A note with its place in the tune, in beats.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Note {
    start: f32,
    beats: f32,
    frequency: f32,
}

impl Tune {
    pub fn from_ron(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|error| error.to_string())
    }

    /// Render one pass of the loop. The end of a note that rings past the last
    /// bar is added at the start, so the loop has no gap and no click.
    pub fn render(&self, sample_rate: u32) -> Result<KiraAudioSource, String> {
        if !(20.0..=400.0).contains(&self.bpm) {
            return Err(format!("bpm is {}; it must be from 20 to 400", self.bpm));
        }
        if self.beats_per_bar == 0 {
            return Err("beats_per_bar is 0".to_string());
        }
        let mut bars = None;
        let mut voices = Vec::with_capacity(self.voices.len());
        for (index, voice) in self.voices.iter().enumerate() {
            let number = index + 1;
            if !(0.0..=1.0).contains(&voice.volume) {
                return Err(format!(
                    "voice {number}: volume is {}; it must be from 0 to 1",
                    voice.volume
                ));
            }
            let (count, notes) = self
                .parse(&voice.notes)
                .map_err(|error| format!("voice {number}, {error}"))?;
            let expected = *bars.get_or_insert(count);
            if count != expected {
                return Err(format!(
                    "voice {number} has {count} bars; voice 1 has {expected}"
                ));
            }
            voices.push((voice, notes));
        }
        let bars = bars.ok_or("a tune needs at least one voice")?;

        let rate = sample_rate as f32;
        let seconds_per_beat = 60.0 / self.bpm;
        let frame_count = (f64::from(bars) * f64::from(self.beats_per_bar) * 60.0
            / f64::from(self.bpm)
            * f64::from(sample_rate))
        .round() as usize;
        let mut mix = vec![0.0_f32; frame_count];
        for (voice, notes) in voices {
            for note in notes {
                let first = (note.start * seconds_per_beat * rate).round() as usize;
                let ring = note.beats * seconds_per_beat * RING;
                let mut phase = 0.0_f32;
                for offset in 0..(ring * rate) as usize {
                    let t = offset as f32 / rate;
                    let fall = 1.0 - t / ring;
                    let level = (t / ATTACK_SECONDS).min(1.0) * fall * fall;
                    mix[(first + offset) % frame_count] +=
                        oscillator(voice.wave, phase) * level * voice.volume;
                    phase = (phase + TAU * note.frequency / rate) % TAU;
                }
            }
        }
        let frames: Vec<Frame> = mix
            .into_iter()
            .map(|sample| sample.clamp(-1.0, 1.0))
            .map(|sample| Frame::new(sample, sample))
            .collect();
        Ok(KiraAudioSource {
            sound: StaticSoundData {
                sample_rate,
                frames: Arc::from(frames),
                settings: StaticSoundSettings::default(),
                slice: None,
            },
        })
    }

    /// The number of bars in a line of notes, and its notes.
    fn parse(&self, text: &str) -> Result<(u32, Vec<Note>), String> {
        let want = self.beats_per_bar as f32;
        let mut notes = Vec::new();
        let mut bar_count = 0;
        for bar in text.split('|') {
            let bar_start = bar_count as f32 * want;
            bar_count += 1;
            let mut beat = 0.0;
            for word in bar.split_whitespace() {
                let (name, beats) =
                    parse_word(word).map_err(|error| format!("bar {bar_count}: {error}"))?;
                if let Some(frequency) = name {
                    notes.push(Note { start: bar_start + beat, beats, frequency });
                }
                beat += beats;
            }
            if (beat - want).abs() > BEAT_TOLERANCE {
                return Err(format!("bar {bar_count}: it has {beat} beats, not {want}"));
            }
        }
        Ok((bar_count, notes))
    }
}

/// The frequency (none for a rest) and the beats of one word, such as `F#3:2`.
fn parse_word(word: &str) -> Result<(Option<f32>, f32), String> {
    let (name, beats) = match word.split_once(':') {
        Some((name, beats)) => (
            name,
            beats
                .parse::<f32>()
                .ok()
                .filter(|beats| beats.is_finite() && *beats > 0.0)
                .ok_or_else(|| format!("`{word}` has no length after `:`"))?,
        ),
        None => (word, 1.0),
    };
    if name == "-" {
        return Ok((None, beats));
    }
    let frequency = frequency_of(name)
        .ok_or_else(|| format!("`{word}` is not a note; write `C4`, `F#3:2`, `Bb3`, or `-`"))?;
    Ok((Some(frequency), beats))
}

/// The frequency of a note name in equal temperament, with `A4` = 440 Hz.
fn frequency_of(name: &str) -> Option<f32> {
    let mut rest = name.chars();
    let step = match rest.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = rest.as_str();
    let (shift, octave) = if let Some(octave) = rest.strip_prefix('#') {
        (1, octave)
    } else if let Some(octave) = rest.strip_prefix('b') {
        (-1, octave)
    } else {
        (0, rest)
    };
    let octave = octave.parse::<i32>().ok().filter(|octave| (0..=8).contains(octave))?;
    let from_a4 = (octave - 4) * 12 + step + shift - 9;
    Some(440.0 * 2.0_f32.powf(from_a4 as f32 / 12.0))
}

/// Loads a `*.tune.ron` file as an audio source.
#[derive(Default, TypePath)]
pub struct TuneLoader;

impl AssetLoader for TuneLoader {
    type Asset = KiraAudioSource;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _context: &mut LoadContext<'_>,
    ) -> Result<KiraAudioSource, std::io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        std::str::from_utf8(&bytes)
            .map_err(|error| error.to_string())
            .and_then(Tune::from_ron)
            .and_then(|tune| tune.render(TUNE_SAMPLE_RATE))
            .map_err(std::io::Error::other)
    }

    fn extensions(&self) -> &[&str] {
        &["tune.ron"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tune(notes: &[&str]) -> Tune {
        Tune {
            bpm: 90.0,
            beats_per_bar: 4,
            voices: notes
                .iter()
                .map(|notes| TuneVoice {
                    wave: WaveformSpec::Sine,
                    volume: 0.2,
                    notes: (*notes).to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn a_tune_of_two_bars_is_exactly_two_bars_long_and_its_last_note_rings_into_the_start() {
        let source = tune(&["- C4:3 | A4:2 F#3 Bb3"]).render(TUNE_SAMPLE_RATE).unwrap();
        // 8 beats at 90 beats a minute.
        assert_eq!(source.sound.frames.len(), 8 * 60 * 22_050 / 90);
        // The first beat is a rest, so what sounds there is the last note.
        assert!(source.sound.frames[..2_000].iter().any(|frame| frame.left.abs() > 0.001));
        assert!(source.sound.frames.iter().all(|frame| frame.left.abs() <= 0.5));
    }

    #[test]
    fn a_wrong_bar_or_note_is_refused_by_its_voice_and_bar() {
        let refusal = |notes: &[&str]| tune(notes).render(TUNE_SAMPLE_RATE).err().unwrap();
        assert_eq!(
            refusal(&["C4:4 | C4:4", "C4:4 | C4:3"]),
            "voice 2, bar 2: it has 3 beats, not 4"
        );
        assert!(refusal(&["C4:4 | H4:4"]).starts_with("voice 1, bar 2: `H4:4` is not a note"));
        assert_eq!(
            refusal(&["C4:4 | C4:4", "C4:4"]),
            "voice 2 has 1 bars; voice 1 has 2"
        );
    }

    #[test]
    fn note_names_give_the_usual_pitches() {
        assert_eq!(frequency_of("A4"), Some(440.0));
        assert!((frequency_of("C4").unwrap() - 261.63).abs() < 0.01);
        assert_eq!(frequency_of("A#3"), frequency_of("Bb3"));
    }
}
