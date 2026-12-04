//! Canonical occupancy and support features for an environmental body.

use crate::Vec2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnvironmentalProfile {
    #[default]
    Rectangle,
    Paired(PairedSupport),
}

/// The profile in the currently worn body definition.
#[derive(bevy_ecs::component::Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvironmentalProfileRequest(pub EnvironmentalProfile);

impl crate::snapshot::SnapshotState for EnvironmentalProfileRequest {
    fn encode(&self, out: &mut Vec<u8>) {
        crate::snapshot::put_u64(out, self.0.word());
    }

    fn decode(reader: &mut crate::snapshot::Reader<'_>) -> Option<Self> {
        Some(Self(EnvironmentalProfile::from_word(reader.u64()?)?))
    }
}

/// Two symmetric supports at the ends of the lower edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "PairedAuthoring")]
pub struct PairedSupport {
    foot_span_percent: u8,
    torso_bottom_percent: u8,
    max_pitch_degrees: u8,
}

#[derive(serde::Deserialize)]
struct PairedAuthoring {
    foot_span_percent: u8,
    torso_bottom_percent: u8,
    max_pitch_degrees: u8,
}

impl TryFrom<PairedAuthoring> for PairedSupport {
    type Error = &'static str;

    fn try_from(data: PairedAuthoring) -> Result<Self, Self::Error> {
        Self::new(data.foot_span_percent, data.torso_bottom_percent, data.max_pitch_degrees)
    }
}

impl PairedSupport {
    pub fn new(foot_span_percent: u8, torso_bottom_percent: u8, max_pitch_degrees: u8) -> Result<Self, &'static str> {
        if !(1..=99).contains(&foot_span_percent) {
            return Err("foot_span_percent must be between 1 and 99");
        }
        if max_pitch_degrees == 0 || f32::from(max_pitch_degrees) > crate::walkable_lines::WALK_SLOPE_LIMIT_DEG {
            return Err("max_pitch_degrees must be positive and within the walker slope limit");
        }
        if torso_bottom_percent >= 100 {
            return Err("torso_bottom_percent must be below 100");
        }
        Ok(Self { foot_span_percent, torso_bottom_percent, max_pitch_degrees })
    }

    pub fn max_pitch(self) -> f64 {
        f64::from(self.max_pitch_degrees).to_radians()
    }

    pub fn anchors(self, half: Vec2) -> [Vec2; 2] {
        let span = half.x * (f32::from(self.foot_span_percent) / 100.0);
        [Vec2::new(-span, half.y), Vec2::new(span, half.y)]
    }

    pub fn torso(self, half: Vec2) -> [Vec2; 4] {
        let bottom = half.y * (f32::from(self.torso_bottom_percent) / 100.0);
        [-half, Vec2::new(half.x, -half.y), Vec2::new(half.x, bottom), Vec2::new(-half.x, bottom)]
    }
}

impl EnvironmentalProfile {
    pub(super) fn word(self) -> u64 {
        match self {
            Self::Rectangle => 0,
            Self::Paired(config) => 1 | (u64::from(config.foot_span_percent) << 8)
                | (u64::from(config.max_pitch_degrees) << 16)
                | (u64::from(config.torso_bottom_percent) << 24),
        }
    }

    pub(super) fn from_word(word: u64) -> Option<Self> {
        match word {
            0 => Some(Self::Rectangle),
            word if word >> 32 == 0 && word & 0xff == 1 => {
                PairedSupport::new((word >> 8) as u8, (word >> 24) as u8, (word >> 16) as u8).ok().map(Self::Paired)
            }
            _ => None,
        }
    }
}
