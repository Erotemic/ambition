//! The `held_item_art` schema: how each held item is drawn on the ground and
//! in the hand, as data in a game's pack.
//!
//! A row is keyed by the held item's id (`axe`, `gun_sword`) and names the
//! picture, its size in the world and where the hand holds it. The render
//! layer resolves the rows into images at startup, so an edit here is drawn at
//! the next start with no Rust build.

use std::collections::BTreeMap;

use ambition_characters::held_items::content_schema::lowered_held_items;
use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use serde::Deserialize;

/// The authored FILE kind.
pub const HELD_ITEM_ART_SCHEMA: &str = "held_item_art";

/// The light of a lamp a hand holds: a beam out of the far end of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoredItemLight {
    /// How far the beam goes from the lens, in world units.
    pub reach: f32,
    /// Where the lens is along the picture, from 0 (its near end) to 1.
    pub lens: f32,
    /// sRGB, `0..=1`.
    pub color: [f32; 3],
}

/// One held item's picture.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthoredHeldItemArt {
    /// The image, as the asset server names it (`sprites/full/props/axe.png`).
    pub path: String,
    /// The size it is drawn at, in world units (width, height).
    pub size: (f32, f32),
    /// Where the hand holds it along its picture, from 0 (its near end) to 1
    /// (its far end). Absent: it is held by its middle. An item with a grip
    /// points out of the hand, and turns about the grip when it is swung.
    #[serde(default)]
    pub grip: Option<f32>,
    /// It points where its holder aims, as a ranged weapon does, though it
    /// grants no ranged verb (the portal gun). Absent: no.
    #[serde(default)]
    pub aims: bool,
    /// It is a lit lamp: it lights a dark room ahead of it, and its holder and
    /// who walks beside them see by it. Absent: it gives no light.
    #[serde(default)]
    pub light: Option<AuthoredItemLight>,
    /// The sRGB color of a trail of bubbles when the item strikes.
    #[serde(default)]
    pub bubble_trail: Option<[f32; 3]>,
    /// Maximum change in direction along the picture during a swing, in degrees.
    #[serde(default)]
    pub flex_degrees: f32,
}

/// A game's held item art, by held item id.
pub type HeldItemArtRows = BTreeMap<String, AuthoredHeldItemArt>;

/// Each row the renderer cannot draw, named by its id and field.
fn problems(rows: &HeldItemArtRows) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, art) in rows {
        if art.path.trim().is_empty() {
            problems.push(format!("`{id}`: the `path` is empty"));
        }
        let (width, height) = art.size;
        if !(width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0) {
            problems.push(format!("`{id}`: `size` is {:?}; each side is finite and more than 0", art.size));
        }
        if let Some(grip) = art.grip.filter(|grip| !(0.0..=1.0).contains(grip)) {
            problems.push(format!("`{id}`: `grip` is {grip}; it is a part of the picture's length, from 0 to 1"));
        }
        if !(0.0..=180.0).contains(&art.flex_degrees) {
            problems.push(format!("`{id}`: `flex_degrees` must be from 0 to 180"));
        }
        if art.bubble_trail.is_some_and(|rgb| rgb.iter().any(|c| !(0.0..=1.0).contains(c))) {
            problems.push(format!("`{id}`: each color channel of `bubble_trail` must be from 0 to 1"));
        }
        if let Some(light) = art.light {
            if !(light.reach.is_finite() && light.reach > 0.0) {
                problems.push(format!("`{id}`: the `reach` of its `light` is {}; it is finite and more than 0", light.reach));
            }
            if !(0.0..=1.0).contains(&light.lens) || !light.color.iter().all(|c| (0.0..=1.0).contains(c)) {
                problems.push(format!("`{id}`: the `lens` and each `color` of its `light` are from 0 to 1"));
            }
        }
    }
    problems
}

/// The schema.
pub fn held_item_art_schema() -> SchemaRegistration {
    rules_schema::<HeldItemArtRows>(
        HELD_ITEM_ART_SCHEMA,
        1,
        super::ITEMS_CAPABILITY,
        "How each held item is drawn on the ground and in the hand: the picture, \
         its size in the world and where the hand holds it.",
        problems,
    )
}

/// The ids of the pack's held items that have no row here. A row with no item
/// is right: a picture can be that of another state of an item, or of a prop.
pub fn held_items_without_art(pack: &PreparedContentPack) -> Vec<String> {
    let art = lowered_held_item_art(pack);
    lowered_held_items(pack)
        .into_iter()
        .flat_map(|rows| rows.iter())
        .filter(|(id, _)| art.is_none_or(|art| !art.contains_key(*id)))
        .map(|(id, _)| id.to_owned())
        .collect()
}

/// The rows the pack states, or `None` when it has no `held_item_art` source.
pub fn lowered_held_item_art(pack: &PreparedContentPack) -> Option<&HeldItemArtRows> {
    lowered_rules::<HeldItemArtRows>(pack, HELD_ITEM_ART_SCHEMA)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(size: (f32, f32), grip: Option<f32>) -> AuthoredHeldItemArt {
        AuthoredHeldItemArt { path: "sprites/full/props/axe.png".into(), size, grip, aims: false, light: None, bubble_trail: None, flex_degrees: 0.0 }
    }

    #[test]
    fn a_row_the_renderer_cannot_draw_is_named_by_its_id_and_field() {
        let good = HeldItemArtRows::from([("axe".to_string(), row((40.0, 18.0), Some(0.2)))]);
        assert!(problems(&good).is_empty(), "{:?}", problems(&good));
        let flat = HeldItemArtRows::from([("axe".to_string(), row((40.0, 0.0), None))]);
        assert!(problems(&flat).iter().any(|problem| problem.contains("`axe`: `size`")), "{:?}", problems(&flat));
        let past_the_end = HeldItemArtRows::from([("axe".to_string(), row((40.0, 18.0), Some(1.5)))]);
        assert!(problems(&past_the_end).iter().any(|problem| problem.contains("`axe`: `grip`")), "{:?}", problems(&past_the_end));
    }
}
