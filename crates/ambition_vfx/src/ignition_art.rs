//! The regions of a body's art that supply its fire.

use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub enum IgnitionRegions {
    #[default]
    Generic,
    AuthoredOnly,
    Mixed {
        generated_track: String,
        authored_tracks: Vec<String>,
    },
    /// Fire on places in the art, not on its outline: the grate of a hearth,
    /// the mouth of a kiln. Each bed is one fire.
    Beds(Vec<FireBed>),
}

pub const MAX_BEDS: usize = 8;

/// A level place in a picture where a fire stands. Its numbers are shares of
/// the drawn picture, so a prop placed larger or mirrored keeps its fire.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FireBed {
    /// The middle of the bed: across from the left, down from the top.
    pub at: [f32; 2],
    pub width: f32,
    /// The height of this fire against the others of its look.
    #[serde(default = "one")]
    pub size: f32,
}

fn one() -> f32 {
    1.0
}

/// What a fire is drawn in front of.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum FireDepth {
    /// All of its body, and what stands with it.
    Front,
    /// Its own art only. What the room draws over that art covers the fire.
    Own,
}

impl IgnitionRegions {
    pub(crate) fn problem(&self) -> Option<&'static str> {
        if let Self::Beds(beds) = self {
            let sound = |bed: &FireBed| {
                bed.at.iter().all(|share| (0.0..=1.0).contains(share))
                    && bed.width > 0.0
                    && bed.width <= 1.0
                    && (0.1..=4.0).contains(&bed.size)
            };
            if beds.is_empty() || beds.len() > MAX_BEDS || !beds.iter().all(sound) {
                return Some("Fire beds are one to eight places inside the picture, each of size 0.1 to 4.");
            }
            return None;
        }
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
