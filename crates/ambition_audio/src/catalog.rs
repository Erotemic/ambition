//! App-local authored-audio catalogs contributed by experience providers.
//!
//! Music and SFX remain separate authored concerns, while one provider id ties
//! them to the experience that owns their defaults. The registry is a Bevy
//! resource, so independent `App`s in one process may compose different games.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ambition_sfx::SfxId;
use bevy::prelude::{App, Component, Resource};

use crate::spec::{MusicRegistry, MusicTrack, SfxRegistry};

/// One provider's music definitions, frozen when a session is prepared.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct PreparedMusicCatalog {
    pub provider_id: String,
    pub music: Option<MusicRegistry>,
    pub cues: Option<crate::cue_program::PreparedMusicCues>,
}

/// One provider's immutable authored-audio definitions.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioCatalogFragment {
    provider_id: String,
    music: Option<MusicRegistry>,
    sfx: Option<SfxRegistry>,
    /// The provider borrows the host's resident packed bank.
    resident_sfx_bank: bool,
    /// The provider said that it makes no sound.
    silent: bool,
}

/// What a provider gets where it states nothing ([`AudioCatalogRegistry::set_defaults`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioDefaults {
    /// Added to the provider's own cues, each one that the provider neither
    /// states nor keeps silent. A provider that borrows the resident bank
    /// gets none: a stated cue wins over the clip of the bank.
    pub sfx: Option<SfxRegistry>,
    /// The music of a provider that states none. Never mixed with its own.
    pub music: Option<MusicRegistry>,
}

impl AudioCatalogFragment {
    /// The fragment of a provider that makes no sound. It takes no defaults.
    pub fn silent(provider_id: impl Into<String>) -> Result<Self, AudioCatalogError> {
        Self::new(provider_id, None, None).map(|fragment| Self { silent: true, ..fragment })
    }

    fn completed_with(mut self, defaults: &AudioDefaults) -> Self {
        if self.silent {
            return self;
        }
        if self.music.is_none() {
            self.music = defaults.music.clone();
        }
        if let (Some(standard), false) = (&defaults.sfx, self.resident_sfx_bank) {
            match &mut self.sfx {
                Some(own) => own.add_missing(standard),
                None => self.sfx = Some(standard.clone()),
            }
        }
        self
    }

    pub fn new(
        provider_id: impl Into<String>,
        music: Option<MusicRegistry>,
        sfx: Option<SfxRegistry>,
    ) -> Result<Self, AudioCatalogError> {
        let provider_id = provider_id.into();
        if provider_id.trim().is_empty() {
            return Err(AudioCatalogError::EmptyProviderId);
        }
        if let Some(music) = &music {
            music
                .validate()
                .map_err(|message| AudioCatalogError::InvalidMusic {
                    provider_id: provider_id.clone(),
                    message,
                })?;
        }
        if let Some(sfx) = &sfx {
            sfx.validate()
                .map_err(|message| AudioCatalogError::InvalidSfx {
                    provider_id: provider_id.clone(),
                    message,
                })?;
        }
        Ok(Self {
            provider_id,
            music,
            sfx,
            resident_sfx_bank: false,
            silent: false,
        })
    }

    /// Declare that this provider borrows the resident packed bank, which
    /// another provider packs.
    ///
    /// Every host that loads the resident bank gives it to each provider that
    /// declares this, so the provider sounds the same standalone and hosted.
    /// A borrowed bank does not replace the provider's own voice: a cue in the
    /// provider's procedural registry plays from that registry.
    pub fn with_resident_sfx_bank(mut self) -> Self {
        self.resident_sfx_bank = true;
        self
    }

    pub fn uses_resident_sfx_bank(&self) -> bool {
        self.resident_sfx_bank
    }

    pub fn provider_id(&self) -> &str {
        &self.provider_id
    }

    pub fn music(&self) -> Option<&MusicRegistry> {
        self.music.as_ref()
    }

    pub fn sfx(&self) -> Option<&SfxRegistry> {
        self.sfx.as_ref()
    }

    fn validate(&self) -> Result<(), AudioCatalogError> {
        if self.provider_id.trim().is_empty() {
            return Err(AudioCatalogError::EmptyProviderId);
        }
        if let Some(music) = &self.music {
            music
                .validate()
                .map_err(|message| AudioCatalogError::InvalidMusic {
                    provider_id: self.provider_id.clone(),
                    message,
                })?;
        }
        if let Some(sfx) = &self.sfx {
            sfx.validate()
                .map_err(|message| AudioCatalogError::InvalidSfx {
                    provider_id: self.provider_id.clone(),
                    message,
                })?;
        }
        Ok(())
    }
}

/// Provider-indexed authored audio for one Bevy `App`.
#[derive(Resource, Clone, Debug, Default)]
pub struct AudioCatalogRegistry {
    fragments: BTreeMap<String, AudioCatalogFragment>,
    defaults: AudioDefaults,
}

/// Publish `provider`'s new music and SFX, for a reload of that provider's
/// pack between sessions: the catalog, the active selection
/// ([`crate::selection::ActiveAudioSelection::revise_provider`]) and, where
/// the App plays audio, the provider's tracks in the library. Another
/// provider's audio, and the host's SFX registry copy, are not changed. On a
/// refusal (the music names a track id another provider owns) nothing
/// changes.
pub fn publish_provider_audio(
    world: &mut bevy::prelude::World,
    provider: &str,
    music: Option<MusicRegistry>,
    sfx: Option<SfxRegistry>,
) -> Result<(), AudioCatalogError> {
    let Some(registry) = world.get_resource::<AudioCatalogRegistry>() else {
        return Ok(());
    };
    let revised = registry.with_replaced(provider, music, sfx)?;
    publish_revised_audio(world, provider, revised);
    Ok(())
}

/// Publish `revised`, a catalog in which only `provider`'s fragment changed
/// ([`AudioCatalogRegistry::with_replaced`]): the active selection, the
/// provider's own tracks in the library, and the catalog.
pub fn publish_revised_audio(world: &mut bevy::prelude::World, provider: &str, revised: AudioCatalogRegistry) {
    #[cfg(feature = "kira")]
    let previous_music = world
        .get_resource::<AudioCatalogRegistry>()
        .and_then(|registry| registry.music_for(provider).cloned());
    let bank_ids = world
        .get_resource::<SfxBankRegistry>()
        .map(|banks| banks.ids_for(provider))
        .unwrap_or_default();
    if let Some(mut selection) = world.get_resource_mut::<crate::selection::ActiveAudioSelection>() {
        selection.revise_provider(provider, revised.music_for(provider), revised.sfx_for(provider), bank_ids);
    }
    #[cfg(feature = "kira")]
    if let Some(mut library) = world.get_resource_mut::<crate::library::AudioLibrary>() {
        library.revise_provider_tracks(previous_music.as_ref(), revised.music_for(provider));
    }
    world.insert_resource(revised);
}

impl AudioCatalogRegistry {
    /// Complete each provider from `defaults`, those that registered already
    /// and those to come. A reload of a provider's pack is completed too.
    pub fn set_defaults(&mut self, defaults: AudioDefaults) {
        for fragment in self.fragments.values_mut() {
            *fragment = fragment.clone().completed_with(&defaults);
        }
        self.defaults = defaults;
    }

    pub fn register(&mut self, fragment: AudioCatalogFragment) -> Result<(), AudioCatalogError> {
        let fragment = fragment.completed_with(&self.defaults);
        fragment.validate()?;
        if let Some(existing) = self.fragments.get(&fragment.provider_id) {
            if existing == &fragment {
                return Ok(());
            }
            return Err(AudioCatalogError::DuplicateProvider {
                provider_id: fragment.provider_id,
            });
        }
        self.fragments
            .insert(fragment.provider_id.clone(), fragment);
        Ok(())
    }

    pub fn providers(&self) -> impl Iterator<Item = &str> {
        self.fragments.keys().map(String::as_str)
    }

    /// This registry with `provider_id`'s music and SFX replaced, or the reason
    /// the result does not compose. For a content reload: the result is
    /// computed before anything is published, so a refusal changes nothing.
    ///
    /// The provider must already be registered, and it keeps its
    /// [`AudioCatalogFragment::with_resident_sfx_bank`] declaration: that is a
    /// fact about the host's banks, not about the authored registries.
    pub fn with_replaced(
        &self,
        provider_id: &str,
        music: Option<MusicRegistry>,
        sfx: Option<SfxRegistry>,
    ) -> Result<Self, AudioCatalogError> {
        let existing = self.fragments.get(provider_id).ok_or_else(|| {
            AudioCatalogError::MissingMusicProvider {
                provider_id: provider_id.to_string(),
            }
        })?;
        let mut fragment = AudioCatalogFragment::new(provider_id, music, sfx)?;
        fragment.resident_sfx_bank = existing.resident_sfx_bank;
        fragment.silent = existing.silent;
        let fragment = fragment.completed_with(&self.defaults);
        let mut revised = self.clone();
        revised.fragments.insert(provider_id.to_string(), fragment);
        revised.validate_global_music_ids()?;
        Ok(revised)
    }

    /// Whether `provider_id` declared [`AudioCatalogFragment::with_resident_sfx_bank`].
    pub fn borrows_resident_sfx_bank(&self, provider_id: &str) -> bool {
        self.fragments
            .get(provider_id)
            .is_some_and(AudioCatalogFragment::uses_resident_sfx_bank)
    }

    /// The providers that declared [`AudioCatalogFragment::with_resident_sfx_bank`].
    pub fn resident_sfx_bank_users(&self) -> impl Iterator<Item = &str> {
        self.fragments
            .values()
            .filter(|fragment| fragment.resident_sfx_bank)
            .map(|fragment| fragment.provider_id.as_str())
    }

    /// Whether `provider_id` registered an audio fragment (music, SFX, or an
    /// explicitly empty one). An empty fragment is how a silent provider
    /// declares intent; absence is a composition error, not silence.
    pub fn has_provider(&self, provider_id: &str) -> bool {
        self.fragments.contains_key(provider_id)
    }

    pub fn music_for(&self, provider_id: &str) -> Option<&MusicRegistry> {
        self.fragments.get(provider_id)?.music.as_ref()
    }

    pub fn sfx_for(&self, provider_id: &str) -> Option<&SfxRegistry> {
        self.fragments.get(provider_id)?.sfx.as_ref()
    }

    /// Build the App-visible music asset index while preserving a selected
    /// provider's default track. Track ids are global asset identities and must
    /// therefore be unique across linked providers.
    pub fn combined_music_registry(
        &self,
        default_provider: &str,
    ) -> Result<MusicRegistry, AudioCatalogError> {
        let default_track = self
            .music_for(default_provider)
            .ok_or_else(|| AudioCatalogError::MissingMusicProvider {
                provider_id: default_provider.to_string(),
            })?
            .default_track
            .clone();
        // id -> (first provider, its resolved asset path). Two providers
        // naming the same id for the same asset is a benign duplicate; the
        // same id for different assets is a conflict.
        let mut seen = BTreeMap::<String, (String, String)>::new();
        let mut tracks = Vec::<MusicTrack>::new();
        for (provider_id, fragment) in &self.fragments {
            let Some(music) = &fragment.music else {
                continue;
            };
            for track in &music.tracks {
                let resolved = track.resolved_asset_path();
                if let Some((first_provider, first_path)) = seen.get(&track.id) {
                    if first_path == &resolved {
                        continue;
                    }
                    return Err(AudioCatalogError::DuplicateMusicTrack {
                        track_id: track.id.clone(),
                        first_provider: first_provider.clone(),
                        second_provider: provider_id.clone(),
                    });
                }
                seen.insert(track.id.clone(), (provider_id.clone(), resolved));
                tracks.push(track.clone());
            }
        }
        tracks.sort_by(|a, b| a.id.cmp(&b.id));
        let combined = MusicRegistry {
            default_track,
            tracks,
        };
        combined
            .validate()
            .map_err(AudioCatalogError::InvalidCombinedMusic)?;
        Ok(combined)
    }

    /// The tracks of every provider, for the host's music library.
    ///
    /// The default track is `preferred`'s, or that of the first provider with
    /// music. When no provider has music the registry is empty, and the host
    /// plays none.
    pub fn host_music_registry(&self, preferred: &str) -> Result<MusicRegistry, AudioCatalogError> {
        std::iter::once(preferred)
            .chain(self.providers())
            .find(|provider| self.music_for(provider).is_some())
            .map_or_else(|| Ok(MusicRegistry::none()), |provider| self.combined_music_registry(provider))
    }

    /// A shared track (same id, same resolved path) may appear in several
    /// providers (a demo can point at the same files as Ambition). Only one
    /// id mapped to two different assets is an error.
    pub fn validate_global_music_ids(&self) -> Result<(), AudioCatalogError> {
        let mut seen = BTreeMap::<String, (String, String)>::new();
        for (provider_id, fragment) in &self.fragments {
            let Some(music) = &fragment.music else {
                continue;
            };
            for track in &music.tracks {
                let resolved = track.resolved_asset_path();
                if let Some((first_provider, first_path)) = seen.get(&track.id) {
                    if first_path == &resolved {
                        continue;
                    }
                    return Err(AudioCatalogError::DuplicateMusicTrack {
                        track_id: track.id.clone(),
                        first_provider: first_provider.clone(),
                        second_provider: provider_id.clone(),
                    });
                }
                seen.insert(track.id.clone(), (provider_id.clone(), resolved));
            }
        }
        Ok(())
    }

    pub fn all_music_track_ids(&self) -> BTreeSet<&str> {
        self.fragments
            .values()
            .filter_map(|fragment| fragment.music.as_ref())
            .flat_map(|music| music.tracks.iter().map(|track| track.id.as_str()))
            .collect()
    }
}

/// Provider-contributed SFX bank ids, App-local, indexed by provider.
///
/// A provider's procedural cues live in its [`SfxRegistry`]; the open
/// [`SfxId`]s of `SfxMessage::Play { id }` live in a packed bank. This records
/// which provider contributes each bank id (with a content fingerprint), so
/// the session bridge can build that provider's authorized set. Storage is
/// App-local; authority is provider-relative.
///
/// Combined indexing is deterministic (`BTreeMap` order). The same id with a
/// matching fingerprint from two providers is a benign duplicate; a different
/// fingerprint is a conflict, rejected transactionally.
#[derive(Resource, Clone, Debug, Default)]
pub struct SfxBankRegistry {
    /// provider id -> (bank id -> content fingerprint).
    fragments: BTreeMap<String, BTreeMap<SfxId, u64>>,
}

impl SfxBankRegistry {
    #[cfg(feature = "kira")]
    pub(crate) fn replace_banks(
        &mut self,
        replacements: BTreeMap<String, BTreeMap<SfxId, u64>>,
    ) -> Result<(), AudioCatalogError> {
        let mut next = self.clone();
        for provider in replacements.keys() {
            next.fragments.remove(provider);
        }
        for (provider, entries) in replacements {
            next.register(provider, entries)?;
        }
        *self = next;
        Ok(())
    }

    /// Record the bank ids `provider_id` contributes, each with a content
    /// fingerprint. Re-registering the same map is idempotent. A different
    /// map, or an id that collides with another provider's different
    /// fingerprint, is rejected and changes nothing.
    pub fn register(
        &mut self,
        provider_id: impl Into<String>,
        entries: BTreeMap<SfxId, u64>,
    ) -> Result<(), AudioCatalogError> {
        let provider_id = provider_id.into();
        if provider_id.trim().is_empty() {
            return Err(AudioCatalogError::EmptyProviderId);
        }
        if let Some(existing) = self.fragments.get(&provider_id) {
            if existing == &entries {
                return Ok(());
            }
            return Err(AudioCatalogError::DuplicateSfxBankProvider { provider_id });
        }
        // Transactional cross-provider conflict check BEFORE mutating.
        for (other_provider, other_entries) in &self.fragments {
            for (id, fingerprint) in &entries {
                if let Some(existing_fingerprint) = other_entries.get(id) {
                    if existing_fingerprint != fingerprint {
                        let (first_provider, second_provider) = if other_provider <= &provider_id {
                            (other_provider.clone(), provider_id)
                        } else {
                            (provider_id, other_provider.clone())
                        };
                        return Err(AudioCatalogError::ConflictingSfxEntry {
                            id: *id,
                            first_provider,
                            second_provider,
                        });
                    }
                }
            }
        }
        self.fragments.insert(provider_id, entries);
        Ok(())
    }

    /// The bank ids `provider_id` contributes (empty if it ships no bank).
    pub fn ids_for(&self, provider_id: &str) -> BTreeSet<SfxId> {
        self.fragments
            .get(provider_id)
            .map(|entries| entries.keys().copied().collect())
            .unwrap_or_default()
    }

    /// Whether `provider_id` contributed a non-empty bank. Cheaper than
    /// building `ids_for`'s `BTreeSet` in per-frame readiness polls.
    pub fn has_ids(&self, provider_id: &str) -> bool {
        self.fragments
            .get(provider_id)
            .is_some_and(|entries| !entries.is_empty())
    }

    pub fn providers(&self) -> impl Iterator<Item = &str> {
        self.fragments.keys().map(String::as_str)
    }

    /// The deduplicated union of every provider's bank ids (deterministic).
    /// Identical (id, fingerprint) entries collapse; a conflict cannot exist
    /// here because [`Self::register`] rejects one at insertion.
    pub fn combined(&self) -> BTreeMap<SfxId, u64> {
        let mut combined = BTreeMap::new();
        for entries in self.fragments.values() {
            for (id, fingerprint) in entries {
                combined.insert(*id, *fingerprint);
            }
        }
        combined
    }
}

pub trait SfxBankAppExt {
    fn try_register_sfx_bank_fragment(
        &mut self,
        provider_id: impl Into<String>,
        entries: BTreeMap<SfxId, u64>,
    ) -> Result<&mut Self, AudioCatalogError>;

    fn register_sfx_bank_fragment(
        &mut self,
        provider_id: impl Into<String>,
        entries: BTreeMap<SfxId, u64>,
    ) -> &mut Self {
        self.try_register_sfx_bank_fragment(provider_id, entries)
            .unwrap_or_else(|error| panic!("{error}"))
    }
}

impl SfxBankAppExt for App {
    fn try_register_sfx_bank_fragment(
        &mut self,
        provider_id: impl Into<String>,
        entries: BTreeMap<SfxId, u64>,
    ) -> Result<&mut Self, AudioCatalogError> {
        let registry = {
            let mut candidate = self
                .world()
                .get_resource::<SfxBankRegistry>()
                .cloned()
                .unwrap_or_default();
            candidate.register(provider_id, entries)?;
            candidate
        };
        self.insert_resource(registry);
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioCatalogError {
    EmptyProviderId,
    DuplicateProvider {
        provider_id: String,
    },
    InvalidMusic {
        provider_id: String,
        message: String,
    },
    InvalidSfx {
        provider_id: String,
        message: String,
    },
    MissingMusicProvider {
        provider_id: String,
    },
    DuplicateMusicTrack {
        track_id: String,
        first_provider: String,
        second_provider: String,
    },
    InvalidCombinedMusic(String),
    DuplicateSfxBankProvider {
        provider_id: String,
    },
    ConflictingSfxEntry {
        id: SfxId,
        first_provider: String,
        second_provider: String,
    },
}

impl fmt::Display for AudioCatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProviderId => write!(f, "audio catalog provider id must not be empty"),
            Self::DuplicateProvider { provider_id } => {
                write!(f, "audio catalog provider '{provider_id}' registered twice")
            }
            Self::InvalidMusic {
                provider_id,
                message,
            } => write!(f, "music catalog '{provider_id}' is invalid: {message}"),
            Self::InvalidSfx {
                provider_id,
                message,
            } => write!(f, "SFX catalog '{provider_id}' is invalid: {message}"),
            Self::MissingMusicProvider { provider_id } => {
                write!(f, "provider '{provider_id}' has no music catalog")
            }
            Self::DuplicateMusicTrack {
                track_id,
                first_provider,
                second_provider,
            } => write!(
                f,
                "music track id '{track_id}' is authored by both '{first_provider}' and '{second_provider}'"
            ),
            Self::InvalidCombinedMusic(message) => {
                write!(f, "combined music catalog is invalid: {message}")
            }
            Self::DuplicateSfxBankProvider { provider_id } => write!(
                f,
                "SFX bank provider '{provider_id}' contributed a different id set on re-registration"
            ),
            Self::ConflictingSfxEntry {
                id,
                first_provider,
                second_provider,
            } => write!(
                f,
                "SFX bank id {id} is contributed with different content by both \
                 '{first_provider}' and '{second_provider}'"
            ),
        }
    }
}

impl std::error::Error for AudioCatalogError {}

pub trait AudioCatalogAppExt {
    fn try_register_audio_catalog_fragment(
        &mut self,
        fragment: AudioCatalogFragment,
    ) -> Result<&mut Self, AudioCatalogError>;

    fn register_audio_catalog_fragment(&mut self, fragment: AudioCatalogFragment) -> &mut Self {
        self.try_register_audio_catalog_fragment(fragment)
            .unwrap_or_else(|error| panic!("{error}"))
    }
}

impl AudioCatalogAppExt for App {
    fn try_register_audio_catalog_fragment(
        &mut self,
        fragment: AudioCatalogFragment,
    ) -> Result<&mut Self, AudioCatalogError> {
        let registry = {
            let mut candidate = self
                .world()
                .get_resource::<AudioCatalogRegistry>()
                .cloned()
                .unwrap_or_default();
            candidate.register(fragment)?;
            candidate.validate_global_music_ids()?;
            candidate
        };
        self.insert_resource(registry);
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cues(frequency: f32, ids: &[&str], silent: &[&str]) -> SfxRegistry {
        SfxRegistry {
            sample_rate: 44_100,
            sfx: ids.iter().map(|id| crate::spec::SfxSpec {
                cue: None,
                id: Some((*id).to_string()),
                waveform: Some(crate::spec::WaveformSpec::Sine),
                sample: None,
                frequency,
                frequency_end: frequency,
                duration: 0.1,
                volume: 0.2,
                attack: 0.0,
                release: 0.0,
                noise: 0.0,
            }).collect(),
            silent: silent.iter().map(|id| (*id).to_string()).collect(),
            variation: Default::default(),
        }
    }

    #[test]
    fn a_game_gets_the_default_audio_only_where_it_states_none_also_after_a_reload() {
        let mut registry = AudioCatalogRegistry::default();
        registry.set_defaults(AudioDefaults {
            sfx: Some(cues(100.0, &["jump", "land", "door"], &[])),
            music: Some(music("standard")),
        });
        let own = || cues(900.0, &["jump"], &["door"]);
        registry.register(AudioCatalogFragment::new("own", Some(music("theme")), Some(own())).unwrap()).unwrap();
        registry.register(AudioCatalogFragment::new("none", None, None).unwrap()).unwrap();
        registry.register(AudioCatalogFragment::silent("silent").unwrap()).unwrap();
        registry.register(AudioCatalogFragment::new("bank", None, Some(own())).unwrap().with_resident_sfx_bank()).unwrap();

        let heard = |registry: &AudioCatalogRegistry, provider: &str| -> Vec<(String, f32)> {
            registry.sfx_for(provider).map_or_else(Vec::new, |sfx| {
                sfx.sfx.iter().map(|spec| (spec.id.clone().unwrap(), spec.frequency)).collect()
            })
        };
        let track = |provider: &str| registry.music_for(provider).map(|music| music.default_track.clone());
        let completed = vec![("jump".to_string(), 900.0), ("land".to_string(), 100.0)];
        assert_eq!(heard(&registry, "own"), completed);
        assert_eq!(heard(&registry, "none").len(), 3);
        assert_eq!(heard(&registry, "bank"), vec![("jump".to_string(), 900.0)]);
        assert_eq!(registry.sfx_for("silent"), None);
        assert_eq!(track("own").as_deref(), Some("theme"));
        assert_eq!(track("none").as_deref(), Some("standard"));
        assert_eq!(track("silent"), None);

        let reloaded = registry.with_replaced("own", None, Some(own())).unwrap();
        assert_eq!(heard(&reloaded, "own"), completed);
    }

    fn music(id: &str) -> MusicRegistry {
        MusicRegistry {
            default_track: id.to_string(),
            tracks: vec![MusicTrack {
                id: id.to_string(),
                display_name: id.to_string(),
                asset_path: None,
                one_shot: false,
                score: None,
            }],
        }
    }

    /// A track whose id collides with another provider's but points at a
    /// different asset: a real conflict.
    fn music_at(id: &str, asset_path: &str) -> MusicRegistry {
        MusicRegistry {
            default_track: id.to_string(),
            tracks: vec![MusicTrack {
                id: id.to_string(),
                display_name: id.to_string(),
                asset_path: Some(asset_path.to_string()),
                one_shot: false,
                score: None,
            }],
        }
    }

    #[test]
    fn registration_order_does_not_change_provider_or_track_order() {
        let a = AudioCatalogFragment::new("a", Some(music("alpha")), None).unwrap();
        let b = AudioCatalogFragment::new("b", Some(music("beta")), None).unwrap();
        let mut first = AudioCatalogRegistry::default();
        first.register(a.clone()).unwrap();
        first.register(b.clone()).unwrap();
        let mut second = AudioCatalogRegistry::default();
        second.register(b).unwrap();
        second.register(a).unwrap();

        assert_eq!(first.providers().collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(second.providers().collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(
            first
                .combined_music_registry("a")
                .unwrap()
                .tracks
                .iter()
                .map(|track| track.id.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "beta"]
        );
        assert_eq!(
            second
                .combined_music_registry("a")
                .unwrap()
                .tracks
                .iter()
                .map(|track| track.id.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "beta"]
        );
    }

    /// A reload's revision replaces one provider's registries, keeps its
    /// resident-bank declaration, and refuses a result that does not compose,
    /// leaving the live registry as it was.
    #[test]
    fn a_revision_replaces_one_provider_or_refuses_without_change() {
        let mut registry = AudioCatalogRegistry::default();
        registry
            .register(
                AudioCatalogFragment::new("a", Some(music_at("a_theme", "a/x.ogg")), None)
                    .unwrap()
                    .with_resident_sfx_bank(),
            )
            .unwrap();
        registry
            .register(AudioCatalogFragment::new("b", Some(music_at("b_theme", "b/y.ogg")), None).unwrap())
            .unwrap();

        let revised = registry
            .with_replaced("a", Some(music_at("a_new", "a/z.ogg")), None)
            .expect("a revision that composes");
        assert_eq!(revised.music_for("a").unwrap().tracks[0].id, "a_new");
        assert!(revised.borrows_resident_sfx_bank("a"), "the bank declaration is kept");
        assert_eq!(registry.music_for("a").unwrap().tracks[0].id, "a_theme", "the live registry is not changed");

        // `b_theme` at another file: the id is global, so this does not compose.
        assert!(matches!(
            registry.with_replaced("a", Some(music_at("b_theme", "a/z.ogg")), None),
            Err(AudioCatalogError::DuplicateMusicTrack { .. })
        ));
        assert!(registry.with_replaced("c", None, None).is_err(), "an unregistered provider is refused");
    }

    #[test]
    fn duplicate_music_ids_for_different_assets_report_both_providers() {
        let mut registry = AudioCatalogRegistry::default();
        registry
            .register(
                AudioCatalogFragment::new("a", Some(music_at("same", "a/x.ogg")), None).unwrap(),
            )
            .unwrap();
        // Same id, different asset: a real conflict.
        registry
            .register(
                AudioCatalogFragment::new("b", Some(music_at("same", "b/y.ogg")), None).unwrap(),
            )
            .unwrap();
        assert_eq!(
            registry.validate_global_music_ids().unwrap_err(),
            AudioCatalogError::DuplicateMusicTrack {
                track_id: "same".to_string(),
                first_provider: "a".to_string(),
                second_provider: "b".to_string(),
            }
        );
    }

    #[test]
    fn shared_track_across_providers_is_deduped_not_a_conflict() {
        // A demo pointing at the same asset as Ambition: same id and resolved
        // path is benign.
        let mut registry = AudioCatalogRegistry::default();
        registry
            .register(AudioCatalogFragment::new("ambition", Some(music("shared")), None).unwrap())
            .unwrap();
        registry
            .register(
                AudioCatalogFragment::new(
                    "sanic",
                    Some(music_at("shared", "audio/music/generated/shared/full.ogg")),
                    None,
                )
                .unwrap(),
            )
            .unwrap();
        // `music("shared")` resolves to `audio/music/generated/shared/full.ogg`,
        // the asset the demo names explicitly.
        registry.validate_global_music_ids().unwrap();
        let combined = registry.combined_music_registry("ambition").unwrap();
        assert_eq!(
            combined.tracks.iter().filter(|t| t.id == "shared").count(),
            1,
            "the shared track appears exactly once in the combined registry"
        );
    }

    #[test]
    fn failed_registration_leaves_the_previous_registry_intact() {
        let mut app = App::new();
        app.register_audio_catalog_fragment(
            AudioCatalogFragment::new("a", Some(music_at("same", "a/x.ogg")), None).unwrap(),
        );
        let error = app
            .try_register_audio_catalog_fragment(
                AudioCatalogFragment::new("b", Some(music_at("same", "b/y.ogg")), None).unwrap(),
            )
            .err()
            .expect("registration should fail");
        assert!(matches!(
            error,
            AudioCatalogError::DuplicateMusicTrack { .. }
        ));
        let registry = app.world().resource::<AudioCatalogRegistry>();
        assert_eq!(registry.providers().collect::<Vec<_>>(), vec!["a"]);
        assert!(registry.music_for("b").is_none());
    }

    fn id(s: &str) -> SfxId {
        SfxId::new(s)
    }

    #[test]
    fn sfx_bank_registry_indexes_ids_per_provider_deterministically() {
        // Ambition contributes the bank; its ids belong only to it until
        // another provider ships a bank.
        let mut a = SfxBankRegistry::default();
        a.register(
            "ambition",
            BTreeMap::from([(id("boss.shatter"), 1), (id("player.slash"), 2)]),
        )
        .unwrap();
        a.register("sanic", BTreeMap::from([(id("sanic.ring"), 3)]))
            .unwrap();
        // Reverse registration order yields the same combined index.
        let mut b = SfxBankRegistry::default();
        b.register("sanic", BTreeMap::from([(id("sanic.ring"), 3)]))
            .unwrap();
        b.register(
            "ambition",
            BTreeMap::from([(id("boss.shatter"), 1), (id("player.slash"), 2)]),
        )
        .unwrap();
        assert_eq!(a.combined(), b.combined());
        assert!(a.ids_for("ambition").contains(&id("boss.shatter")));
        assert!(!a.ids_for("sanic").contains(&id("boss.shatter")));
        assert!(a.ids_for("mary_o").is_empty());
    }

    #[test]
    fn shared_sfx_entry_across_providers_is_deduped_not_a_conflict() {
        // Same id and fingerprint: the same entry, benign.
        let mut registry = SfxBankRegistry::default();
        registry
            .register("ambition", BTreeMap::from([(id("shared.thud"), 42)]))
            .unwrap();
        registry
            .register("sanic", BTreeMap::from([(id("shared.thud"), 42)]))
            .unwrap();
        let combined = registry.combined();
        assert_eq!(combined.len(), 1, "the shared entry is deduplicated");
        assert_eq!(combined.get(&id("shared.thud")), Some(&42));
    }

    #[test]
    fn conflicting_sfx_entry_is_rejected_transactionally_in_both_orders() {
        // Same id, different fingerprint: an error, and the failed
        // registration leaves the registry unchanged.
        let mut forward = SfxBankRegistry::default();
        forward
            .register("a", BTreeMap::from([(id("clash"), 1)]))
            .unwrap();
        let err = forward
            .register("b", BTreeMap::from([(id("clash"), 2)]))
            .unwrap_err();
        assert!(matches!(err, AudioCatalogError::ConflictingSfxEntry { .. }));
        assert_eq!(forward.providers().collect::<Vec<_>>(), vec!["a"]);

        let mut reverse = SfxBankRegistry::default();
        reverse
            .register("b", BTreeMap::from([(id("clash"), 2)]))
            .unwrap();
        let reverse_err = reverse
            .register("a", BTreeMap::from([(id("clash"), 1)]))
            .unwrap_err();
        assert_eq!(
            err, reverse_err,
            "diagnostics are registration-order independent"
        );
        assert_eq!(err.to_string(), reverse_err.to_string());
        assert_eq!(reverse.providers().collect::<Vec<_>>(), vec!["b"]);
    }

    #[test]
    fn separate_apps_hold_independent_sfx_bank_registries() {
        let mut app_a = App::new();
        app_a.register_sfx_bank_fragment("a", BTreeMap::from([(id("a.one"), 1)]));
        let mut app_b = App::new();
        app_b.register_sfx_bank_fragment("b", BTreeMap::from([(id("b.one"), 9)]));
        assert!(app_a
            .world()
            .resource::<SfxBankRegistry>()
            .ids_for("a")
            .contains(&id("a.one")));
        assert!(app_a
            .world()
            .resource::<SfxBankRegistry>()
            .ids_for("b")
            .is_empty());
        assert!(app_b
            .world()
            .resource::<SfxBankRegistry>()
            .ids_for("b")
            .contains(&id("b.one")));
    }

    #[test]
    fn separate_apps_hold_independent_audio_catalogs() {
        let mut app_a = App::new();
        app_a.register_audio_catalog_fragment(
            AudioCatalogFragment::new("a", Some(music("alpha")), None).unwrap(),
        );
        let mut app_b = App::new();
        app_b.register_audio_catalog_fragment(
            AudioCatalogFragment::new("b", Some(music("beta")), None).unwrap(),
        );
        assert!(app_a
            .world()
            .resource::<AudioCatalogRegistry>()
            .music_for("a")
            .is_some());
        assert!(app_a
            .world()
            .resource::<AudioCatalogRegistry>()
            .music_for("b")
            .is_none());
        assert!(app_b
            .world()
            .resource::<AudioCatalogRegistry>()
            .music_for("b")
            .is_some());
    }
}
