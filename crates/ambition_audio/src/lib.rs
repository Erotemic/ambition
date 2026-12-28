//! Content-free audio data/runtime layer.
//!
//! [`spec`] defines authored cue schemas; with the `kira` feature, [`library`],
//! [`render`], [`music`], and [`web_unlock`] provide SFX/music loading, playback,
//! adaptive direction, and browser unlock support. Hosts decide which track to
//! request, where bank bytes come from, and how settings map into [`mix::MusicMix`].

pub mod mix;
pub mod output;
pub mod selection;
pub mod spec;
pub mod tuned;
pub mod variation;

/// The `music_registry` and `sfx_registry` authored-content schemas this
/// capability owns. Behind `content_pack`: a game that never validates its
/// content must not link a compiler.
#[cfg(feature = "content_pack")]
pub mod content_schema;

#[cfg(feature = "kira")]
pub mod bank_asset;
pub mod catalog;
pub mod cue_spec;
pub mod music_policy;
pub mod cue_program;
pub mod music_media;
#[cfg(feature = "kira")]
pub mod library;
#[cfg(feature = "kira")]
pub mod music;
#[cfg(feature = "kira")]
pub mod render;
#[cfg(feature = "kira")]
pub mod spatial;
#[cfg(feature = "kira")]
pub mod sfx_loops;
#[cfg(feature = "kira")]
pub mod tune;
#[cfg(feature = "kira")]
pub mod web_unlock;

pub use mix::{MusicMix, SfxMix};
pub use variation::SfxVariation;
#[cfg(feature = "kira")]
pub use output::{AmbitionAudioAppExt, AmbitionAudioBackendPlugin};
pub use output::{AudioBackendState, AudioOutputMode};

#[cfg(feature = "kira")]
pub use bank_asset::{
    a_cue_waits_or_was_played, audio_play_sfx_messages, SfxBankHandles, SfxSourceResolver, SfxBankAsset, SfxBankAssetAppExt,
    SfxBankAssetCatalog, SfxBankAssetPath, SfxBankAssetPlugin, SfxBankResource,
};
#[cfg(feature = "kira")]
pub use sfx_loops::{a_loop_request_waits_or_a_loop_is_held, audio_play_sfx_loops, SfxLoopPlayback};
#[cfg(feature = "kira")]
pub use render::{
    ProviderSfxHandleCache, SfxPlaybackRecord, SfxPlaybackState, SfxSourceIdentity, SfxSourceKind,
};
