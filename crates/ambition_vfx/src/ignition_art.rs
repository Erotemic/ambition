//! The regions of a body's art that supply its fire.

use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum IgnitionRegions {
    #[default]
    Generic,
    AuthoredOnly,
    Mixed {
        generated_track: String,
        authored_tracks: Vec<String>,
    },
}

impl IgnitionRegions {
    pub(crate) fn problem(&self) -> Option<&'static str> {
        let Self::Mixed {
            generated_track,
            authored_tracks,
        } = self
        else {
            return None;
        };
        let valid_track = |track: &str| !track.trim().is_empty() && track.len() <= 64;
        if !valid_track(generated_track)
            || authored_tracks.is_empty()
            || authored_tracks.len() > 8
            || authored_tracks.iter().any(|track| !valid_track(track))
        {
            return Some(
                "Mixed ignition needs one generated track and one to eight authored tracks.",
            );
        }
        let unique: std::collections::BTreeSet<_> = authored_tracks.iter().collect();
        if unique.contains(generated_track) || unique.len() != authored_tracks.len() {
            return Some("Mixed ignition tracks must be distinct.");
        }
        None
    }
}
