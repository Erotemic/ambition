//! The notes of a move while it plays: which one is next, and what a press
//! on it does.

use ambition_entity_catalog::{BeatPress, MoveBeats, MoveEventKind};

use super::MovePlayback;

/// Judge a press at `t`, and give what it fires: the note's effect and sound.
pub(super) fn press(beats: &MoveBeats, t: f32, played: &mut u16, judged: &mut u16) -> Option<(MoveEventKind, Option<MoveEventKind>)> {
    match beats.press(t, *judged)? {
        BeatPress::Played(index) => {
            *judged |= 1 << index;
            *played |= 1 << index;
            let beat = &beats.beats[index];
            Some((MoveEventKind::Effect(beat.on_time.clone()), beat.cue.clone().map(|cue| MoveEventKind::Sfx { cue })))
        }
        BeatPress::Spoiled(index) => {
            *judged |= 1 << index;
            None
        }
    }
}

impl MovePlayback {
    /// The strike that starts nearest to the clock.
    pub(crate) fn nearest_strike(&self) -> Option<&ambition_entity_catalog::HitVolume> {
        let off = |window: &ambition_entity_catalog::MoveWindow| (window.start_s - self.t).abs();
        self.spec
            .windows
            .iter()
            .filter(|window| !window.volumes.is_empty())
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .and_then(|window| window.volumes.first())
    }

    /// The next note of the riff that can still be played, and the seconds
    /// until it.
    pub fn next_note(&self) -> Option<(usize, f32)> {
        let (index, beat) = self.spec.beats.as_ref()?.next(self.t, self.beats_judged)?;
        Some((index, beat.at_s - self.t))
    }
}
