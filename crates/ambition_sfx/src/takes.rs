//! Takes: the interchangeable recordings of one cue.
//!
//! Gameplay names a cue (`world.glass.break`); it never names a take. A cue
//! with no clip of its own whose numbered takes `<cue>.01`, `<cue>.02`, ...
//! exist is a take set, and playback chooses the take. A cue that has its own
//! clip, or a numbered take named directly, is exactly that clip.
//!
//! This file is the one Rust statement of the convention. The editor's asset
//! index (`tools/ambition_editor/asset_index/breakable_sounds.py`) reads the
//! same shape.

use crate::{fnv1a_64_extend, SfxId};

/// Takes are numbered contiguously from `.01`; the first gap ends the set.
pub const MAX_TAKES: u8 = 32;

impl SfxId {
    /// Numbered take `n` of this cue: the id of `"<cue>.NN"`, two digits, so
    /// take 2 of `world.glass.break` is `world.glass.break.02`. Derived from
    /// the hash alone, so playback needs no names.
    pub const fn take(self, n: u8) -> Self {
        assert!(n >= 1 && n <= 99, "a take number is 1..=99");
        Self::from_hash(fnv1a_64_extend(self.hash(), &[b'.', b'0' + n / 10, b'0' + n % 10]))
    }
}

/// The clips one request for a cue may play: the cue itself, or its takes.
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

    /// What `cue` plays, given which clips exist: itself, or its takes counted
    /// while `has_clip` says yes. `None` when it has neither a clip nor a
    /// first take.
    pub fn resolve(cue: SfxId, has_clip: impl Fn(SfxId) -> bool) -> Option<Self> {
        if has_clip(cue) {
            return Some(Self::exact(cue));
        }
        let takes = (1..=MAX_TAKES).take_while(|&n| has_clip(cue.take(n))).count() as u8;
        (takes > 0).then_some(Self { cue, takes })
    }

    /// The requested cue.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_take_is_the_numbered_id() {
        let cue = SfxId::new("world.glass.break");
        assert_eq!(cue.take(2), SfxId::new("world.glass.break.02"));
        assert_eq!(cue.take(17), SfxId::new("world.glass.break.17"));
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
}
