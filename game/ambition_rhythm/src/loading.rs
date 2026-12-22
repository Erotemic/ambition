//! Reading a song's rendered layers onto a tape.
//!
//! A rendered song is one file for each layer of each section. Decoded, all
//! of them are about 580 MB, so only a few are in memory at a time.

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
    is_part: bool,
    at: f64,
}

pub struct SongLoad {
    waiting: VecDeque<Reel>,
    loading: Vec<(Reel, Handle<AudioSource>)>,
    tape: Tape,
    gain: f32,
    total: usize,
    missing: usize,
}

impl SongLoad {
    pub fn new(song: &Song, seconds: f64) -> Self {
        let mut waiting = VecDeque::new();
        for (section, at) in &song.sections {
            for (layer, is_part) in song.backing.iter().map(|layer| (layer, false)).chain(song.part.iter().map(|layer| (layer, true))) {
                let path = format!("audio/music/generated/{}/playback/{section}/{section}.{layer}.ogg", song.cue);
                waiting.push_back(Reel { path, is_part, at: *at });
            }
        }
        Self { total: waiting.len(), waiting, loading: Vec::new(), tape: Tape::blank(seconds), gain: song.gain, missing: 0 }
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

    /// Start files that wait, and record those that are ready: one in each
    /// call, so that the loading screen goes on.
    pub fn advance(&mut self, server: &AssetServer, catalog: Option<&Platformer2dAssetCatalog>, sources: &mut Assets<AudioSource>) {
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
            Some(sound) if sound.sample_rate == TAPE_RATE => self.tape.record(reel.is_part, reel.at, self.gain, &sound.frames),
            Some(sound) => self.lost(&reel.path, &format!("its rate is {}, not {TAPE_RATE}", sound.sample_rate)),
            None => self.lost(&reel.path, "it did not load"),
        }
    }

    fn lost(&mut self, path: &str, why: &str) {
        self.missing += 1;
        warn!("rhythm: a layer of the song is silent: {path}: {why}. `scripts/regen/music.sh` publishes it.");
    }
}
