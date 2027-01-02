//! A character drawn in other colours, by the renderer: a variant, a buff,
//! a team.
//!
//! Jon, 2026-10-04: an HSV colour shift the engine applies at near zero cost
//! is how many games tell an enemy variant or a buffed enemy apart, so one
//! sheet serves every variant. The shift is applied where a part-drawn body
//! is drawn from its impostor cell (`ambition_render`'s
//! `impostor_unpremultiply.wgsl`): per body, after its parts are composited,
//! in the art's own (sRGB) space.
//!
//! A look authors one in the character catalog (`color_shift`); the renderer
//! puts it on the body that wears that look, and composites a part-drawn body
//! that carries one (`ambition_render`'s `character_color_shift`).
//!
//! A shift turns each colour of the character, its skin too. A SWAP changes one
//! colour of the art: a coat becomes red, and the skin and the outline stay. So
//! each fighter of Smash has its palettes with no art of their own, whatever
//! program draws it.
//!
//! ⚠ ONLY THE PART ROAD shifts colour today. A body drawn from its baked sheet
//! (a flipbook verdict of `Baked`, or rigged sprites not admitted) is drawn by
//! the stock sprite material, which can tint but not turn a hue: it keeps its
//! own colours.

use ambition_characters::actor::character_catalog::{ColorShiftSpec, ColorSwapSpec, MAX_COLOR_SWAPS};
use bevy::prelude::*;

/// Shift a character's colours: first each of `swaps`, then the hue turned by
/// `hue_degrees`, saturation and value scaled. [`CharacterColorShift::NONE`]
/// (the default) leaves it as drawn.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct CharacterColorShift {
    /// Degrees around the colour wheel, positive towards green from red.
    pub hue_degrees: f32,
    /// Saturation multiplier (0 is grey).
    pub saturation: f32,
    /// Value (brightness) multiplier.
    pub value: f32,
    /// The colours that become another colour.
    pub swaps: [Option<ColorSwapSpec>; MAX_COLOR_SWAPS],
}

/// The swaps of one character as the shader reads them, three rows for each:
/// (hue of `from`, reach, hue of `to`, 0), (saturation of `from`, of `to`,
/// least, most), (value of `from`, of `to`, least, most). Hues are in turns.
pub type ColorSwapRows = [Vec4; MAX_COLOR_SWAPS * 3];

impl CharacterColorShift {
    /// No shift.
    pub const NONE: Self = Self {
        hue_degrees: 0.0,
        saturation: 1.0,
        value: 1.0,
        swaps: [None; MAX_COLOR_SWAPS],
    };

    /// A hue turn alone.
    pub fn hue(degrees: f32) -> Self {
        Self {
            hue_degrees: degrees,
            ..Self::NONE
        }
    }

    /// The shift as the shader reads it: (hue in turns, saturation, value, the
    /// number of [`swap_rows`](Self::swap_rows) in use / 3).
    pub fn as_uniform(&self) -> Vec4 {
        Vec4::new(
            self.hue_degrees.rem_euclid(360.0) / 360.0,
            self.saturation.max(0.0),
            self.value.max(0.0),
            self.swaps.iter().flatten().count() as f32,
        )
    }

    /// See [`ColorSwapRows`].
    pub fn swap_rows(&self) -> ColorSwapRows {
        let mut rows = [Vec4::ZERO; MAX_COLOR_SWAPS * 3];
        for (rows, swap) in rows.chunks_exact_mut(3).zip(self.swaps.iter().flatten()) {
            let (from, to) = (hsv(swap.from.0), hsv(swap.to.0));
            rows[0] = Vec4::new(from.x, swap.reach / 360.0, to.x, 0.0);
            let (least, most) = open_ends(swap.saturation);
            rows[1] = Vec4::new(from.y, to.y, least, most);
            let (least, most) = open_ends(swap.value);
            rows[2] = Vec4::new(from.z, to.z, least, most);
        }
        rows
    }
}

/// The ends of a range are soft in the shader. An end at 0 or at 1 is no limit,
/// so a pure colour takes the whole swap.
fn open_ends((least, most): (f32, f32)) -> (f32, f32) {
    (if least <= 0.0 { -1.0 } else { least }, if most >= 1.0 { 2.0 } else { most })
}

/// Hue in turns, saturation, value.
fn hsv([r, g, b]: [f32; 3]) -> Vec3 {
    let hsva = Hsva::from(Srgba::rgb(r, g, b));
    Vec3::new(hsva.hue / 360.0, hsva.saturation, hsva.value)
}

impl From<&ColorShiftSpec> for CharacterColorShift {
    fn from(spec: &ColorShiftSpec) -> Self {
        Self {
            hue_degrees: spec.hue_degrees,
            saturation: spec.saturation,
            value: spec.value,
            swaps: std::array::from_fn(|at| spec.swaps.get(at).copied()),
        }
    }
}

impl Default for CharacterColorShift {
    fn default() -> Self {
        Self::NONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_authored_swap_reaches_the_rows_of_the_shader() {
        let spec: ColorShiftSpec = ron::from_str(
            r##"(swaps: [(from: "#ff0000", to: "#000080", reach: 18.0, saturation: (0.4, 1.0))])"##,
        )
        .unwrap();
        let shift = CharacterColorShift::from(&spec);
        assert_eq!(shift.as_uniform(), Vec4::new(0.0, 1.0, 1.0, 1.0), "no shift, one swap");
        let rows = shift.swap_rows();
        assert!(rows[0].abs_diff_eq(Vec4::new(0.0, 0.05, 2.0 / 3.0, 0.0), 1e-5), "{rows:?}");
        assert!(rows[1].abs_diff_eq(Vec4::new(1.0, 1.0, 0.4, 2.0), 1e-5), "{rows:?}");
        assert!(rows[2].abs_diff_eq(Vec4::new(1.0, 128.0 / 255.0, -1.0, 2.0), 1e-5), "{rows:?}");
        assert_eq!(rows[3..], [Vec4::ZERO; 6]);
    }

    #[test]
    fn a_bad_colour_and_a_swap_with_no_slot_are_refused() {
        assert!(ron::from_str::<ColorShiftSpec>(r##"(swaps: [(from: "red", to: "#000080", reach: 18.0)])"##).is_err());
        let one = r##"(from: "#ff0000", to: "#000080", reach: 18.0),"##;
        assert!(ron::from_str::<ColorShiftSpec>(&format!("(swaps: [{}])", one.repeat(MAX_COLOR_SWAPS))).is_ok());
        assert!(ron::from_str::<ColorShiftSpec>(&format!("(swaps: [{}])", one.repeat(MAX_COLOR_SWAPS + 1))).is_err());
    }
}
