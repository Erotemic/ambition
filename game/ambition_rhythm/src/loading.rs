//! Reading a song's rendered layers onto a tape.
//!
//! A rendered song is one file for each layer of each section. Decoded, all
//! of them are about 580 MB, so only a few are in memory at a time.
//!
//! The library on a machine can have an older version of a song, with no
//! layers. Then the song's whole mix plays, and a miss does not stop a part.

use std::collections::VecDeque;

use ambition_platformer2d::asset_manager::{platformer_assets::Platformer2dAssetCatalog, AssetKind};
use bevy::asset::LoadState;
use bevy::prelude::*;
use bevy_kira_audio::AudioSource;

use crate::deck::{Tape, TAPE_RATE};
use crate::songs::Song;

const AT_A_TIME: usize = 3;

struct Reel {
    path: String,
    track: usize,
    at: f64,
}

pub struct SongLoad {
    waiting: VecDeque<Reel>,
    loading: Vec<(Reel, Handle<AudioSource>)>,
    tape: Tape,
    gain: f32,
    total: usize,
    missing: usize,
    /// The song's files are chosen.
    chosen: bool,
    /// The whole mix of each section, and of the song.
    mixes: Vec<Reel>,
    whole: Reel,
}

impl SongLoad {
    pub fn new(song: &Song, seconds: f64) -> Self {
        let mut waiting = VecDeque::new();
        for (section, at) in &song.sections {
            for (layer, is_part) in song.backing.iter().map(|layer| (layer, false)).chain(song.part.iter().map(|layer| (layer, true))) {
                let path = format!("audio/music/generated/{}/playback/{section}/{section}.{layer}.ogg", song.cue);
                waiting.push_back(Reel { path, track: Tape::track_of(is_part), at: *at });
            }
        }
        let root = format!("audio/music/generated/{}", song.cue);
        let mixes = song.sections.iter().map(|(section, at)| Reel { path: format!("{root}/playback/{section}/{section}.full.ogg"), track: Tape::track_of(false), at: *at });
        Self {
            total: waiting.len(),
            waiting,
            loading: Vec::new(),
            tape: Tape::blank(seconds),
            gain: song.gain,
            missing: 0,
            chosen: false,
            mixes: mixes.collect(),
            whole: Reel { path: format!("{root}/full.ogg"), track: Tape::track_of(false), at: 0.0 },
        }
    }

    /// One section of a song, with a track for each of its `layers`.
    pub fn of_layers(cue: &str, section: &str, layers: &[String], seconds: f64) -> Self {
        let root = format!("audio/music/generated/{cue}/playback/{section}/{section}");
        let waiting: VecDeque<_> =
            layers.iter().enumerate().map(|(track, layer)| Reel { path: format!("{root}.{layer}.ogg"), track, at: 0.0 }).collect();
        Self {
            total: waiting.len(),
            waiting,
            loading: Vec::new(),
            tape: Tape::with_tracks(layers.len(), seconds),
            gain: 1.0,
            missing: 0,
            chosen: true,
            mixes: Vec::new(),
            whole: Reel { path: String::new(), track: 0, at: 0.0 },
        }
    }

    pub fn progress(&self) -> f32 {
        1.0 - (self.waiting.len() + self.loading.len()) as f32 / self.total.max(1) as f32
    }

    pub fn is_done(&self) -> bool {
        self.waiting.is_empty() && self.loading.is_empty()
    }

    /// The tape, and whether every layer is on it.
    pub fn finish(self) -> (Tape, bool) {
        (self.tape, self.missing == 0)
    }

    /// Use the layers when the library has them all, else the mix of each
    /// section, else the mix of the song.
    fn choose(&mut self, has: impl Fn(&str) -> bool) {
        self.chosen = true;
        let Some(lost) = self.waiting.iter().find(|reel| !has(&reel.path)) else { return };
        let whole = if self.mixes.iter().all(|mix| has(&mix.path)) {
            std::mem::take(&mut self.mixes)
        } else if has(&self.whole.path) {
            vec![std::mem::replace(&mut self.whole, Reel { path: String::new(), track: Tape::track_of(false), at: 0.0 })]
        } else {
            return;
        };
        warn!("rhythm: the library has no {}: the song's whole mix plays. `scripts/regen/music.sh` publishes the layers.", lost.path);
        self.total = whole.len();
        self.waiting = whole.into();
    }

    /// Start files that wait, and record those that are ready: one in each
    /// call, so that the loading screen goes on.
    pub fn advance(&mut self, server: &AssetServer, catalog: Option<&Platformer2dAssetCatalog>, sources: &mut Assets<AudioSource>) {
        if !self.chosen {
            self.choose(|path| catalog.is_some_and(|catalog| catalog.try_library_path_for_load(path, AssetKind::AudioClip).is_some()));
        }
        while self.loading.len() < AT_A_TIME {
            let Some(reel) = self.waiting.pop_front() else { break };
            match catalog.and_then(|catalog| catalog.try_library_path_for_load(&reel.path, AssetKind::AudioClip)) {
                Some(path) => self.loading.push((reel, server.load(path))),
                None => self.lost(&reel.path, "the library does not have it"),
            }
        }
        let ready = self.loading.iter().position(|(_, handle)| {
            sources.contains(handle) || matches!(server.load_state(handle), LoadState::Failed(_))
        });
        let Some((reel, handle)) = ready.map(|index| self.loading.swap_remove(index)) else { return };
        match sources.remove(&handle).map(|source| source.sound) {
            Some(sound) if sound.sample_rate == TAPE_RATE => self.tape.record(reel.track, reel.at, self.gain, &sound.frames),
            Some(sound) => self.lost(&reel.path, &format!("its rate is {}, not {TAPE_RATE}", sound.sample_rate)),
            None => self.lost(&reel.path, "it did not load"),
        }
    }

    fn lost(&mut self, path: &str, why: &str) {
        self.missing += 1;
        warn!("rhythm: a layer of the song is silent: {path}: {why}. `scripts/regen/music.sh` publishes it.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::Songs;

    /// A song whose layers are not in the library plays its whole mix.
    #[test]
    fn a_song_without_its_layers_plays_its_mix() {
        for (song, chart) in &Songs::load().unwrap().0 {
            let chosen = |has: &dyn Fn(&str) -> bool| {
                let mut load = SongLoad::new(song, chart.duration.min(1.0));
                load.choose(has);
                load.waiting.iter().map(|reel| (reel.path.clone(), reel.at)).collect::<Vec<_>>()
            };
            let layers = song.sections.len() * (song.part.len() + song.backing.len());
            assert_eq!(chosen(&|_| true).len(), layers, "{}", song.cue);
            let part = format!(".{}.ogg", song.part[0]);
            let sections = chosen(&|path| !path.ends_with(&part));
            assert_eq!(sections.iter().map(|(_, at)| *at).collect::<Vec<_>>(), song.sections.iter().map(|(_, at)| *at).collect::<Vec<_>>());
            assert!(sections.iter().all(|(path, _)| path.ends_with(".full.ogg")));
            let whole = chosen(&|path| path.ends_with("/full.ogg"));
            assert_eq!(whole, [(format!("audio/music/generated/{}/full.ogg", song.cue), 0.0)]);
        }
    }
}
