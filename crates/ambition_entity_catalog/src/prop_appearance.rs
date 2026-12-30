//! Appearance data shared by scenery and feature placements.

use serde::{Deserialize, Serialize};

/// Draw size and order policy for a prop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropDraw {
    /// Use the sheet size and anchor. Draw behind bodies.
    #[default]
    Decoration,
    /// Fill the placement box. Draw behind bodies.
    Structure,
    /// Fill the placement box. Draw in front of bodies.
    Enclosure,
}

impl PropDraw {
    pub fn fills_box(self) -> bool {
        matches!(self, Self::Structure | Self::Enclosure)
    }

    pub fn occludes_bodies(self) -> bool {
        self == Self::Enclosure
    }
}

/// The appearance of one prop at a native feature placement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropAppearance {
    pub look: String,
    pub size: [f32; 2],
    #[serde(default)]
    pub center_offset: [f32; 2],
    #[serde(default)]
    pub flip_x: bool,
    #[serde(default)]
    pub flip_y: bool,
    /// Clockwise radians in the picture. The collision box stays upright.
    #[serde(default)]
    pub turn: f32,
    #[serde(default)]
    pub draw: PropDraw,
    pub order: u32,
}

impl PropAppearance {
    pub fn is_valid(&self) -> bool {
        !self.look.trim().is_empty()
            && self.turn.is_finite()
            && self.size.into_iter().all(|size| size.is_finite() && size > 0.0)
            && self.center_offset.into_iter().all(f32::is_finite)
    }
}
