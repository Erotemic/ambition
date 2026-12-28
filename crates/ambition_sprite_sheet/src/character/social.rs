//! How a sheet draws a body that speaks, in any posture.

use super::sheets::CharacterSheetSpec;

/// How a body holds itself while people talk. It decides how the body turns to
/// a partner and which row speaks; it never decides whether the body takes part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Posture {
    Standing,
    Seated,
    /// In bed, or on the ground, and awake.
    Lying,
    Asleep,
}

impl Posture {
    /// The posture that `row` draws at rest. `None`: the row is an action, and
    /// its owner keeps it.
    pub fn of_row(row: &str) -> Option<Self> {
        match row {
            "idle" | "item_idle" => Some(Self::Standing),
            "chair_sit_idle" => Some(Self::Seated),
            "lie_awake" => Some(Self::Lying),
            "sleep" => Some(Self::Asleep),
            _ => None,
        }
    }

    /// What the rows of this posture begin with (`chair_talk`). `None`: a
    /// sleeper has no row to speak in.
    fn prefix(self) -> Option<&'static str> {
        match self {
            Self::Standing => Some(""),
            Self::Seated => Some("chair_"),
            Self::Lying => Some("lie_"),
            Self::Asleep => None,
        }
    }
}

/// The gesture of a line that states no other.
pub const TALK: &str = "talk";

/// How a sheet draws a body that speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocialDraw {
    /// This row, made for the posture.
    Row(usize),
    /// The posture's own row, with the face of this one.
    FaceOf(usize),
    /// The posture's own row: the sheet has nothing that speaks.
    Rest,
}

/// How `spec` draws a body in `posture` that makes the gesture `act`: the row
/// of the gesture in that posture, then the posture's talk row, then the face
/// of the standing row on the row that the body has.
pub fn social_row(spec: &CharacterSheetSpec, posture: Posture, act: &str) -> SocialDraw {
    let Some(prefix) = posture.prefix() else { return SocialDraw::Rest };
    let named = |row: &str| spec.row_names().position(|name| name == row);
    named(&format!("{prefix}{act}"))
        .or_else(|| named(&format!("{prefix}{TALK}")))
        .map(SocialDraw::Row)
        .unwrap_or_else(|| face_row(spec, act))
}

/// The face of `act` on whatever row the body is drawn in.
pub fn face_row(spec: &CharacterSheetSpec, act: &str) -> SocialDraw {
    spec.row_names().position(|name| name == act)
        .or_else(|| spec.row_names().position(|name| name == TALK))
        .map_or(SocialDraw::Rest, SocialDraw::FaceOf)
}
