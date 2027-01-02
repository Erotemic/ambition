//! The colours of a look as data: what a catalog row authors and what the HUD
//! passes on. `ambition_sprite_sheet`'s `CharacterColorShift` is what is drawn.

use serde::{Deserialize, Serialize};

/// A colour shift as a catalog row authors it (`color_shift`): degrees around
/// the colour wheel, and the saturation and value multipliers (default 1).
/// `swaps` change one colour of the art each (a coat and not the skin). They
/// are made before the shift.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ColorShiftSpec {
    #[serde(default)]
    pub hue_degrees: f32,
    #[serde(default = "unit_scale")]
    pub saturation: f32,
    #[serde(default = "unit_scale")]
    pub value: f32,
    #[serde(default, deserialize_with = "few_swaps", skip_serializing_if = "Vec::is_empty")]
    pub swaps: Vec<ColorSwapSpec>,
}

/// The colour swaps that one look can have: the slots of the shader.
pub const MAX_COLOR_SWAPS: usize = 3;

/// One colour of the art becomes another, and its shading stays.
///
/// A pixel takes the swap when its hue is at most `reach` degrees from the
/// hue of `from`, and its saturation and value are in the two ranges. So the
/// ranges keep the outline, the skin and the hair out. An end of a range at 0 or
/// at 1 is no limit. A `reach` of 180 is each hue, for a grey.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ColorSwapSpec {
    pub from: HexColor,
    pub to: HexColor,
    pub reach: f32,
    #[serde(default = "whole_range")]
    pub saturation: (f32, f32),
    #[serde(default = "whole_range")]
    pub value: (f32, f32),
}

/// An sRGB colour, authored as `"#rrggbb"`. The channels are 0..1.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(try_from = "String", into = "String")]
pub struct HexColor(pub [f32; 3]);

impl TryFrom<String> for HexColor {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6)
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(|rgb| Self([16, 8, 0].map(|shift| ((rgb >> shift) & 0xff) as f32 / 255.0)))
            .ok_or_else(|| format!("{text:?} is not a colour: write \"#rrggbb\""))
    }
}

impl From<HexColor> for String {
    fn from(HexColor(rgb): HexColor) -> Self {
        let [r, g, b] = rgb.map(|channel| (channel * 255.0).round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

fn whole_range() -> (f32, f32) {
    (0.0, 1.0)
}

fn few_swaps<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<ColorSwapSpec>, D::Error> {
    let swaps = Vec::<ColorSwapSpec>::deserialize(from)?;
    if swaps.len() > MAX_COLOR_SWAPS {
        return Err(serde::de::Error::custom(format!("a look has at most {MAX_COLOR_SWAPS} colour swaps, not {}", swaps.len())));
    }
    Ok(swaps)
}

fn unit_scale() -> f32 {
    1.0
}
