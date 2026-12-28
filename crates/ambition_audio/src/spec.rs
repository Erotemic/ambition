//! Audio data schema: the authored (RON) shapes for procedural SFX and
//! pre-rendered music. Kira-free: parse and validation only; playback is
//! behind this crate's `kira` feature.
//!
//! SFX and music use two registries ([`SfxRegistry`] from
//! `sfx_registry.ron`, [`MusicRegistry`] from `music_registry.ron`) because
//! their authorship differs. SFX specs are hand-tuned synthesis; the music
//! registry is generated from the rendered-OGG asset tree (see
//! `scripts/regen/regen_music_registry.py` and `scripts/regen/music.sh`). So the
//! generated list never churns hand-authored sound design, and neither lives
//! in `platformer_defaults.ron`.

use ambition_sfx::SfxId;
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

pub use crate::tuned::{MusicScore, SfxBeat, SfxTunedRule};

/// Procedural SFX-synthesis registry, authored in `sfx_registry.ron`.
///
/// Hand-tuned sound design: the synth `sample_rate` and one [`SfxSpec`] per
/// cue. Separate from [`MusicRegistry`].
#[derive(Clone, Debug, Deserialize, PartialEq, Resource)]
#[serde(deny_unknown_fields)]
pub struct SfxRegistry {
    pub sample_rate: u32,
    pub sfx: Vec<SfxSpec>,
    /// Ids this provider keeps quiet even where a bank it reads carries a
    /// clip for them: an emitter's request for one is refused, not heard. A
    /// cue is a game's sound design, and a shared bank is not that game's
    /// choice.
    #[serde(default)]
    pub silent: Vec<String>,
    /// How much this provider's one-shots vary from play to play. Absent, they
    /// do not vary.
    #[serde(default)]
    pub variation: SfxVariationPolicy,
}

/// Per-play pitch and loudness variation for a provider's one-shot cues.
///
/// A cue takes the amounts of the longest `rules` prefix its id starts with,
/// or `default`. Variation is presentation only: the player can switch it off,
/// and it never reaches the simulation.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SfxVariationPolicy {
    #[serde(default)]
    pub default: SfxJitter,
    #[serde(default)]
    pub rules: Vec<SfxVariationRule>,
    /// The cues that are notes: they keep to the music and do not vary.
    #[serde(default)]
    pub tuned: Vec<SfxTunedRule>,
}

/// How far one play of a cue may stray from its authored sound.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SfxJitter {
    /// Pitch lands within plus or minus this many semitones, clustered near
    /// the authored pitch. The clip's length scales with it.
    #[serde(default)]
    pub pitch_semitones: f32,
    /// Each play is up to this many dB quieter than authored. Never louder,
    /// so a clip normalised near full scale keeps its headroom.
    #[serde(default)]
    pub volume_db: f32,
}

impl SfxJitter {
    pub const NONE: Self = Self { pitch_semitones: 0.0, volume_db: 0.0 };

    pub fn is_none(self) -> bool {
        self.pitch_semitones <= 0.0 && self.volume_db <= 0.0
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SfxVariationRule {
    /// A leading part of a cue id, such as `"ui."` or `"player.footstep"`.
    pub prefix: String,
    #[serde(default)]
    pub pitch_semitones: f32,
    #[serde(default)]
    pub volume_db: f32,
}

impl SfxVariationPolicy {
    /// The amounts for the cue named `name`; `default` when the name is unknown.
    pub fn jitter_for(&self, name: Option<&str>) -> SfxJitter {
        let Some(name) = name else {
            return self.default;
        };
        self.rules
            .iter()
            .filter(|rule| name.starts_with(&rule.prefix))
            .max_by_key(|rule| rule.prefix.len())
            .map_or(self.default, |rule| SfxJitter {
                pitch_semitones: rule.pitch_semitones,
                volume_db: rule.volume_db,
            })
    }

    /// The longest tuned rule for the cue named `name`.
    pub fn tuned_for(&self, name: Option<&str>) -> Option<&SfxTunedRule> {
        let name = name?;
        self.tuned.iter().filter(|rule| name.starts_with(&rule.prefix)).max_by_key(|rule| rule.prefix.len())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.tuned.iter().try_for_each(SfxTunedRule::validate)?;
        let amounts = std::iter::once(("default", self.default))
            .chain(self.rules.iter().map(|rule| {
                (rule.prefix.as_str(), SfxJitter {
                    pitch_semitones: rule.pitch_semitones,
                    volume_db: rule.volume_db,
                })
            }));
        for (name, jitter) in amounts {
            if !(0.0..=12.0).contains(&jitter.pitch_semitones) {
                return Err(format!("SFX variation '{name}': pitch_semitones must be in 0..=12"));
            }
            if !(0.0..=24.0).contains(&jitter.volume_db) {
                return Err(format!("SFX variation '{name}': volume_db must be in 0..=24"));
            }
        }
        let mut prefixes = HashSet::new();
        for rule in &self.rules {
            if rule.prefix.is_empty() {
                return Err("an SFX variation rule needs a non-empty prefix".to_owned());
            }
            if !prefixes.insert(rule.prefix.as_str()) {
                return Err(format!("SFX variation prefix '{}' appears twice", rule.prefix));
            }
        }
        Ok(())
    }
}

impl SfxRegistry {
    pub fn validate(&self) -> Result<(), String> {
        if self.sample_rate < 8_000 {
            return Err(format!(
                "audio sample_rate must be at least 8000 Hz, got {}",
                self.sample_rate
            ));
        }
        let mut ids = BTreeSet::new();
        for spec in &self.sfx {
            let id = spec.sfx_id()?;
            spec.voice().map_err(|problem| match (&spec.id, spec.cue) {
                (Some(id), _) => format!("the sound `{id}`: {problem}"),
                (None, cue) => format!("the sound {cue:?}: {problem}"),
            })?;
            if !ids.insert(id) {
                return Err(format!("duplicate procedural SFX id {id}"));
            }
        }
        for silent in &self.silent {
            if silent.trim().is_empty() {
                return Err("a silent SFX id must not be empty".to_owned());
            }
            if ids.contains(&SfxId::new(silent)) {
                return Err(format!("SFX id {silent} is both authored and silent"));
            }
        }
        self.variation.validate()
    }

    /// The [`SfxId`]s this registry authorizes through its procedural cue
    /// specs (kira-free). A provider that authors a cue authorizes its id, so
    /// provider-relative playback can gate an [`ambition_sfx::SfxMessage`]
    /// without the synth handle table. No cues means no procedural ids.
    pub fn authorized_cue_ids(&self) -> BTreeSet<SfxId> {
        self.sfx
            .iter()
            .filter_map(|spec| spec.sfx_id().ok())
            .collect()
    }

    /// Add each cue of `standard` that this registry neither states nor keeps
    /// silent.
    pub fn add_missing(&mut self, standard: &Self) {
        let silent = self.silent_ids();
        for spec in &standard.sfx {
            if spec.sfx_id().is_ok_and(|id| !silent.contains(&id) && self.spec_for_id(id).is_none()) {
                self.sfx.push(spec.clone());
            }
        }
    }

    /// The ids this provider keeps silent ([`Self::silent`]).
    pub fn silent_ids(&self) -> BTreeSet<SfxId> {
        self.silent.iter().map(|id| SfxId::new(id)).collect()
    }

    /// Provider-authored procedural definition for `id`, if this registry owns
    /// it. Playback uses it directly, so a cue cannot render another
    /// provider's sound.
    pub fn spec_for_id(&self, id: SfxId) -> Option<&SfxSpec> {
        self.sfx.iter().find(|spec| spec.sfx_id().ok() == Some(id))
    }
}

impl SoundCueKey {
    /// The stable [`SfxId`] a procedural cue resolves to. Mirrors the
    /// consumer's `SoundCue::sfx_id` table, in the kira-free layer, so
    /// provider authority does not need the playback crate.
    pub fn sfx_id(self) -> SfxId {
        use ambition_sfx::ids;
        match self {
            Self::Jump => ids::PLAYER_JUMP,
            Self::DoubleJump => ids::PLAYER_DOUBLE_JUMP,
            Self::Dash => ids::PLAYER_DASH,
            Self::Blink => ids::PLAYER_BLINK,
            Self::PrecisionBlink => ids::PLAYER_PRECISION_BLINK,
            Self::Slash => ids::PLAYER_SLASH,
            Self::Hit => ids::PLAYER_HIT,
            Self::Pogo => ids::PLAYER_POGO,
            Self::Land => ids::PLAYER_LAND,
            Self::Reset => ids::PLAYER_RESET,
            Self::Death => ids::PLAYER_DEATH,
            Self::Respawn => ids::PLAYER_RESPAWN,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
pub enum SoundCueKey {
    Jump,
    DoubleJump,
    Dash,
    Blink,
    PrecisionBlink,
    Slash,
    Hit,
    Pogo,
    Land,
    Reset,
    Death,
    Respawn,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum WaveformSpec {
    Sine,
    Square,
    Triangle,
    Saw,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SfxSpec {
    /// Compatibility shorthand for the engine's common typed gameplay cues.
    /// Exactly one of `cue` or `id` must be authored.
    #[serde(default)]
    pub cue: Option<SoundCueKey>,
    /// Open provider-local identity for menu, shell, content, and future-game
    /// cues that do not belong in the engine's fixed convenience enum.
    #[serde(default)]
    pub id: Option<String>,
    /// The wave to synthesize. Exactly one of `waveform` or `sample` is
    /// authored.
    #[serde(default, deserialize_with = "stated")]
    pub waveform: Option<WaveformSpec>,
    /// A sound file (`.wav`, `.ogg`): `sfx/jump.wav` in the game's own assets
    /// folder, or a path with its source, `content://...`. Of the numbers
    /// below only `volume` is used, as a gain, and it is 1 when not stated.
    #[serde(default, deserialize_with = "stated")]
    pub sample: Option<String>,
    #[serde(default)]
    pub frequency: f32,
    #[serde(default)]
    pub frequency_end: f32,
    #[serde(default)]
    pub duration: f32,
    /// Loudness trim in `[0, 1]`: a fraction of the renderer's procedural
    /// reference level, in the RMS domain.
    ///
    /// Not a peak amplitude. Every [`WaveformSpec`] swings ±1, so a peak value
    /// would mean different loudness per waveform and make noisy cues
    /// quieter. As a loudness trim, `0.5` is half the reference level for any
    /// cue, and equal values are equally loud.
    ///
    /// The reference and normalization are in
    /// `crate::render::PROCEDURAL_CUE_REFERENCE_RMS_DBFS`.
    #[serde(default = "full_volume")]
    pub volume: f32,
    #[serde(default)]
    pub attack: f32,
    #[serde(default)]
    pub release: f32,
    #[serde(default)]
    pub noise: f32,
}

/// A field that is written as its value, with no `Some(..)`.
fn stated<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(value: D) -> Result<Option<T>, D::Error> {
    T::deserialize(value).map(Some)
}

fn full_volume() -> f32 {
    1.0
}

/// Where the sound of a cue comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum SfxVoice {
    Wave(WaveformSpec),
    /// The asset path of a file.
    Sample(String),
}

impl SfxSpec {
    /// `cue` is a sound file, at its own volume.
    pub fn file(cue: SoundCueKey, file: impl Into<String>) -> Self {
        Self {
            cue: Some(cue),
            id: None,
            waveform: None,
            sample: Some(file.into()),
            frequency: 0.0,
            frequency_end: 0.0,
            duration: 0.0,
            volume: full_volume(),
            attack: 0.0,
            release: 0.0,
            noise: 0.0,
        }
    }

    /// The one source of this cue, or why it has none.
    pub fn voice(&self) -> Result<SfxVoice, String> {
        match (self.waveform, self.sample.as_deref().map(str::trim)) {
            (Some(wave), None) if self.frequency > 0.0 && self.duration > 0.0 => Ok(SfxVoice::Wave(wave)),
            (Some(_), None) => Err("a waveform needs a `frequency` and a `duration` above 0".to_owned()),
            (None, Some(file)) if !file.is_empty() => {
                Ok(SfxVoice::Sample(if file.contains("://") { file.to_owned() } else { format!("game://{file}") }))
            }
            (None, _) => Err("it states no `waveform` and no `sample`".to_owned()),
            (Some(_), Some(_)) => Err("it states both a `waveform` and a `sample`".to_owned()),
        }
    }

    pub fn sfx_id(&self) -> Result<SfxId, String> {
        match (self.cue, self.id.as_deref()) {
            (Some(cue), None) => Ok(cue.sfx_id()),
            (None, Some(id)) if !id.trim().is_empty() => Ok(SfxId::new(id)),
            (None, Some(_)) => Err("procedural SFX id must not be empty".to_owned()),
            (None, None) => Err("procedural SFX must author either cue or id".to_owned()),
            (Some(_), Some(_)) => Err("procedural SFX must not author both cue and id".to_owned()),
        }
    }
}

/// Music-cue registry, authored in `music_registry.ron`.
///
/// Generated by `scripts/regen/regen_music_registry.py` from the rendered-OGG tree
/// (`audio/music/generated/*/full.ogg`), through `scripts/regen/music.sh`.
/// Hand edits are overwritten; change the generator's denylist or display-name
/// map instead. The format is only ids, so it can be generated: the OGG sets
/// the length, and the music director owns looping and crossfade.
#[derive(Clone, Debug, Deserialize, serde::Serialize, PartialEq, Resource)]
#[serde(deny_unknown_fields)]
pub struct MusicRegistry {
    /// Track id played at startup, or when no radio station is selected.
    pub default_track: String,
    pub tracks: Vec<MusicTrack>,
}

impl MusicRegistry {
    /// No music. [`Self::validate`] refuses it: a provider with no music
    /// states no registry. Only a host's library is made from it.
    pub fn none() -> Self {
        Self { default_track: String::new(), tracks: Vec::new() }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.tracks.is_empty() {
            return Err("music registry must contain at least one track".to_string());
        }
        let mut ids = HashSet::new();
        for track in &self.tracks {
            if track.id.trim().is_empty() {
                return Err("music track id must not be empty".to_string());
            }
            if track.display_name.trim().is_empty() {
                return Err(format!("music track '{}' display_name is empty", track.id));
            }
            if let Some(Err(error)) = track.score.as_ref().map(MusicScore::validate) {
                return Err(format!("music track '{}': {error}", track.id));
            }
            if !ids.insert(track.id.as_str()) {
                return Err(format!("duplicate music track id '{}'", track.id));
            }
        }
        if self.track(&self.default_track).is_none() {
            return Err(format!(
                "default_track '{}' does not match any registered track id",
                self.default_track
            ));
        }
        Ok(())
    }

    pub fn track(&self, id: &str) -> Option<&MusicTrack> {
        self.tracks.iter().find(|track| track.id == id)
    }
}

/// One playable music track: a pointer to a pre-rendered OGG.
///
/// `asset_path` is optional; the default is the conventional
/// `audio/music/generated/{id}/full.ogg`. Set it only for off-convention
/// assets (for example an adaptive cue's section mix).
#[derive(Clone, Debug, Deserialize, serde::Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MusicTrack {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub asset_path: Option<String>,
    /// Play once and stop, instead of looping.
    ///
    /// A sting (a death cue, a course-clear fanfare) is written to end, but
    /// the music channel loops by default. Marking the cue uses the length in
    /// the file, instead of each caller stopping it on a timer.
    ///
    /// The tier stays claimed after the sting ends, so silence follows, not
    /// the level theme.
    ///
    /// A sting also cuts in: when a situation claims it, the music it
    /// replaces stops at once instead of crossfading (the music intent's
    /// `STING_CUT_SECONDS`).
    #[serde(default)]
    pub one_shot: bool,
    /// The chords of the track, for the cues that play along with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<MusicScore>,
}

impl MusicTrack {
    /// Asset path the `AudioLibrary` should load: the explicit override if
    /// set, else the conventional generated path derived from `id`.
    pub fn resolved_asset_path(&self) -> String {
        self.asset_path
            .clone()
            .unwrap_or_else(|| format!("audio/music/generated/{}/full.ogg", self.id))
    }
}

#[cfg(test)]
mod open_sfx_id_tests {
    use super::*;

    fn open_spec(id: &str) -> SfxSpec {
        SfxSpec {
            cue: None,
            id: Some(id.to_owned()),
            waveform: Some(WaveformSpec::Triangle),
            sample: None,
            frequency: 440.0,
            frequency_end: 660.0,
            duration: 0.1,
            volume: 0.5,
            attack: 0.0,
            release: 0.02,
            noise: 0.0,
        }
    }

    #[test]
    fn providers_can_author_open_procedural_ids() {
        let registry = SfxRegistry {
            sample_rate: 44_100,
            sfx: vec![open_spec("ui.menu.move")],
            silent: Vec::new(),
            variation: Default::default(),
        };
        registry.validate().unwrap();
        let id = SfxId::new("ui.menu.move");
        assert!(registry.authorized_cue_ids().contains(&id));
        assert_eq!(registry.spec_for_id(id), registry.sfx.first());
    }

    #[test]
    fn identity_is_unambiguous_and_unique() {
        let both = SfxRegistry {
            sample_rate: 44_100,
            sfx: vec![SfxSpec {
                cue: Some(SoundCueKey::Jump),
                id: Some("also.jump".to_owned()),
                ..open_spec("ignored")
            }],
            silent: Vec::new(),
            variation: Default::default(),
        };
        assert!(both.validate().unwrap_err().contains("both cue and id"));

        let duplicate = SfxRegistry {
            sample_rate: 44_100,
            sfx: vec![open_spec("same"), open_spec("same")],
            silent: Vec::new(),
            variation: Default::default(),
        };
        assert!(duplicate.validate().unwrap_err().contains("duplicate"));
    }
}
