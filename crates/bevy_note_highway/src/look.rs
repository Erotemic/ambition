//! What a host can change about a track's look.

use bevy::prelude::*;

/// The shapes of the notes, their targets and their fires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteStyle {
    /// Cut triangular crystals, which fit their targets and break when they are
    /// hit.
    #[default]
    Prism,
    /// Round buttons with a white cap, and flames.
    Classic,
}

/// The look of one track. Read when the track is built, except `speed`.
#[derive(Component, Clone, Debug)]
pub struct HighwayLook {
    pub style: NoteStyle,
    /// Lane colours, from the left.
    pub lanes: Vec<Color>,
    /// Lengths of a lane's width that the notes travel in a second.
    pub speed: f32,
    /// How far the track goes past the fret targets.
    pub length: f32,
    /// The colour of the notes and the track while the star meter is in use.
    pub star: Color,
    pub rail: Color,
    /// The picture on the track. It repeats along it every
    /// [`Self::board_repeat`]. `None` uses a plain board.
    pub board: Option<Handle<Image>>,
    pub board_repeat: f32,
    /// The rails' light for each multiplier, from 1.
    pub multipliers: [Color; 4],
    /// A light at each fret target that flashes when it is hit.
    pub hit_lights: bool,
    /// Draw the solid parts in the transparent pass too, for a host that
    /// sorts its whole scene there ([`crate::HighwayPart`]).
    pub blended: bool,
}

impl Default for HighwayLook {
    fn default() -> Self {
        Self {
            style: NoteStyle::Prism,
            // The order of a spectrum.
            lanes: vec![
                Color::srgb(1.00, 0.16, 0.45),
                Color::srgb(1.00, 0.60, 0.06),
                Color::srgb(0.60, 0.95, 0.12),
                Color::srgb(0.10, 0.42, 1.00),
                Color::srgb(0.66, 0.20, 1.00),
                Color::srgb(0.95, 0.95, 1.00),
            ],
            speed: 13.0,
            length: 34.0,
            star: Color::srgb(0.35, 0.95, 1.0),
            rail: Color::srgb(0.62, 0.65, 0.74),
            board: None,
            board_repeat: 10.4,
            multipliers: [Color::srgb(0.30, 0.32, 0.55), Color::srgb(1.0, 0.72, 0.1), Color::srgb(0.15, 0.95, 0.35), Color::srgb(0.85, 0.2, 1.0)],
            hit_lights: true,
            blended: false,
        }
    }
}

impl HighwayLook {
    pub fn classic() -> Self {
        Self {
            style: NoteStyle::Classic,
            lanes: vec![
                Color::srgb(0.10, 0.85, 0.25),
                Color::srgb(0.95, 0.13, 0.15),
                Color::srgb(1.00, 0.82, 0.08),
                Color::srgb(0.12, 0.45, 1.00),
                Color::srgb(1.00, 0.48, 0.05),
                Color::srgb(0.70, 0.25, 0.95),
            ],
            ..Self::default()
        }
    }
}
