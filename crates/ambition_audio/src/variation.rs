//! Play-to-play SFX variation: alternate takes, pitch and loudness.
//!
//! A cue with no clip of its own whose numbered takes (`<cue>.01`, `.02`, ...)
//! exist is a take set ([`SfxTakes`]); a request for it plays one take.
//! [`SfxVariation`] chooses that take, avoiding the ones it played last, and
//! draws each play's pitch and loudness from the provider's
//! [`SfxJitter`](crate::spec::SfxJitter).
//!
//! All of it is presentation: the generator is this resource's own, never the
//! simulation's, so variation cannot desynchronise a rollback session.
//! Switched off ([`SfxVariation::set_enabled`]), every play is the authored
//! sound and a take set cycles through its takes in order.

use std::collections::HashMap;

use ambition_sfx::SfxId;
use bevy::prelude::Resource;

use crate::spec::SfxJitter;

/// Takes are numbered contiguously from `.01`; the first gap ends the set.
pub const MAX_TAKES: u8 = 32;

/// Weight of the take played last, and of the one before it, against 1 for
/// every other take. Repeats stay possible, only rarer.
const LAST_TAKE_WEIGHT: f32 = 0.15;
const EARLIER_TAKE_WEIGHT: f32 = 0.5;

/// The clips one request may play: the cue itself, or its numbered takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SfxTakes {
    cue: SfxId,
    /// 0 when `cue` is itself a clip.
    takes: u8,
}

impl SfxTakes {
    pub fn exact(cue: SfxId) -> Self {
        Self { cue, takes: 0 }
    }

    /// The take set of `cue`: its takes counted while `has_clip` says yes.
    /// `None` when `cue` has neither a clip nor a first take.
    pub fn resolve(cue: SfxId, has_clip: impl Fn(SfxId) -> bool) -> Option<Self> {
        if has_clip(cue) {
            return Some(Self::exact(cue));
        }
        let takes = (1..=MAX_TAKES).take_while(|&n| has_clip(cue.take(n))).count() as u8;
        (takes > 0).then_some(Self { cue, takes })
    }

    /// The requested id: the clip itself, or the take set's name.
    pub fn cue(&self) -> SfxId {
        self.cue
    }

    pub fn len(&self) -> usize {
        usize::from(self.takes.max(1))
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn get(&self, index: usize) -> SfxId {
        if self.takes == 0 {
            self.cue
        } else {
            self.cue.take(index as u8 + 1)
        }
    }
}

/// One play's departure from the authored sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SfxVariationDraw {
    /// 1.0 is authored pitch and length.
    pub playback_rate: f64,
    /// Amplitude factor in `(0, 1]`.
    pub gain: f32,
}

impl SfxVariationDraw {
    pub const AUTHORED: Self = Self { playback_rate: 1.0, gain: 1.0 };
}

/// The runtime switch and state for SFX variation.
#[derive(Resource, Debug)]
pub struct SfxVariation {
    enabled: bool,
    rng: u64,
    /// The last two take indices played per take set, latest first.
    recent: HashMap<SfxId, [Option<u8>; 2]>,
}

impl Default for SfxVariation {
    fn default() -> Self {
        Self {
            enabled: true,
            rng: 0x5EED_5F0C_A11E_7A7E,
            recent: HashMap::new(),
        }
    }
}

impl SfxVariation {
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Takes effect from the next play; voices already sounding keep theirs.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Choose the clip to play from `takes` and remember it.
    pub fn pick(&mut self, takes: SfxTakes) -> SfxId {
        let count = takes.len();
        if count == 1 {
            return takes.get(0);
        }
        // Bounded: a take set is remembered until the table holds more sets
        // than any context authors.
        if self.recent.len() >= 512 && !self.recent.contains_key(&takes.cue) {
            self.recent.clear();
        }
        let recent = self.recent.entry(takes.cue).or_default();
        let history = *recent;
        let index = if self.enabled {
            let weight = |index: usize| match history {
                [Some(last), _] if usize::from(last) == index => LAST_TAKE_WEIGHT,
                [_, Some(earlier)] if count > 2 && usize::from(earlier) == index => EARLIER_TAKE_WEIGHT,
                _ => 1.0,
            };
            let total: f32 = (0..count).map(&weight).sum();
            let mut point = unit(&mut self.rng) * total;
            (0..count)
                .find(|&index| {
                    point -= weight(index);
                    point < 0.0
                })
                .unwrap_or(count - 1)
        } else {
            history[0].map_or(0, |last| (usize::from(last) + 1) % count)
        };
        *recent = [Some(index as u8), history[0]];
        takes.get(index)
    }

    /// Draw one play's pitch and loudness within `jitter`.
    pub fn draw(&mut self, jitter: SfxJitter) -> SfxVariationDraw {
        if !self.enabled || jitter.is_none() {
            return SfxVariationDraw::AUTHORED;
        }
        // Triangular: most plays land near the authored pitch.
        let spread = unit(&mut self.rng) + unit(&mut self.rng) - 1.0;
        let semitones = spread * jitter.pitch_semitones.max(0.0);
        let quieter_db = unit(&mut self.rng) * jitter.volume_db.max(0.0);
        SfxVariationDraw {
            playback_rate: 2f64.powf(f64::from(semitones) / 12.0),
            gain: 10f32.powf(-quieter_db / 20.0),
        }
    }
}

/// SplitMix64, scaled to `[0, 1)`.
fn unit(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(cue: &str, count: u8) -> SfxTakes {
        let cue = SfxId::new(cue);
        SfxTakes::resolve(cue, |id| (1..=count).any(|n| cue.take(n) == id)).unwrap()
    }

    #[test]
    fn a_cue_without_a_clip_names_its_contiguous_takes() {
        let cue = SfxId::new("world.glass.break");
        let present = [cue.take(1), cue.take(2), cue.take(4)];
        let takes = SfxTakes::resolve(cue, |id| present.contains(&id)).unwrap();
        assert_eq!(takes.len(), 2);
        assert_eq!(SfxTakes::resolve(cue, |id| id == cue), Some(SfxTakes::exact(cue)));
        assert_eq!(SfxTakes::resolve(cue, |_| false), None);
    }

    #[test]
    fn random_takes_rarely_repeat_and_reach_every_take() {
        let takes = set("player.footstep.grass", 3);
        let mut variation = SfxVariation::default();
        let picks: Vec<SfxId> = (0..3000).map(|_| variation.pick(takes)).collect();
        let repeats = picks.windows(2).filter(|pair| pair[0] == pair[1]).count();
        // Uniform choice repeats a third of the time; this is about 7%.
        assert!(repeats < 300, "{repeats} repeats in 3000 picks");
        for index in 0..3 {
            assert!(picks.contains(&takes.get(index)));
        }
    }

    #[test]
    fn switched_off_it_cycles_takes_and_plays_the_authored_sound() {
        let takes = set("world.ceramic.break", 3);
        let mut variation = SfxVariation::default();
        variation.set_enabled(false);
        let picks: Vec<SfxId> = (0..4).map(|_| variation.pick(takes)).collect();
        assert_eq!(picks, [takes.get(0), takes.get(1), takes.get(2), takes.get(0)]);
        let jitter = SfxJitter { pitch_semitones: 1.0, volume_db: 3.0 };
        assert_eq!(variation.draw(jitter), SfxVariationDraw::AUTHORED);
    }

    #[test]
    fn draws_stay_within_the_jitter() {
        let mut variation = SfxVariation::default();
        let jitter = SfxJitter { pitch_semitones: 1.0, volume_db: 3.0 };
        let (low, high) = (2f64.powf(-1.0 / 12.0), 2f64.powf(1.0 / 12.0));
        let quietest = 10f32.powf(-3.0 / 20.0);
        for _ in 0..1000 {
            let draw = variation.draw(jitter);
            assert!((low..=high).contains(&draw.playback_rate), "{draw:?}");
            assert!((quietest..=1.0).contains(&draw.gain), "{draw:?}");
        }
    }
}
