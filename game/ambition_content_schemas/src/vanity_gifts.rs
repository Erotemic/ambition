//! The `vanity_gifts` schema: what the robot hands the Director on Ambition's
//! startup card, as data in its pack (`assets/data/vanity_gifts.ron`).
//!
//! Each start shows one gift, picked by the activation. A gift is an image,
//! the size it is drawn at, and where each hand holds it.

use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use serde::Deserialize;

/// The authored FILE kind.
pub const VANITY_GIFTS_SCHEMA: &str = "vanity_gifts";

/// One gift. Grips are fractions of `size` from the image's center; positive
/// Y is down.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VanityGift {
    pub path: String,
    pub size: [f32; 2],
    pub offer_grip: [f32; 2],
    pub receive_grip: [f32; 2],
}

/// Each gift the card cannot draw, named by its index. `&Vec` because
/// `rules_schema` passes `&T` and the file is a list.
#[allow(clippy::ptr_arg)]
fn problems(gifts: &Vec<VanityGift>) -> Vec<String> {
    let mut problems = Vec::new();
    if gifts.is_empty() {
        problems.push("the card needs a gift".to_owned());
    }
    for (index, gift) in gifts.iter().enumerate() {
        if gift.path.trim().is_empty() {
            problems.push(format!("`[{index}]` names no image"));
        }
        if !gift.size.iter().all(|side| side.is_finite() && *side > 0.0) {
            problems.push(format!("`[{index}]` (`{}`) has size {:?}; each side is above 0", gift.path, gift.size));
        }
        for (field, grip) in [("offer_grip", gift.offer_grip), ("receive_grip", gift.receive_grip)] {
            if !grip.iter().all(|value| value.is_finite()) {
                problems.push(format!("`[{index}]` (`{}`) has a {field} that is not a number", gift.path));
            }
        }
    }
    problems
}

/// The schema, for Ambition's pack.
pub fn vanity_gifts_schema() -> SchemaRegistration {
    rules_schema::<Vec<VanityGift>>(
        VANITY_GIFTS_SCHEMA,
        1,
        crate::AMBITION_CAPABILITY,
        "Ambition's startup card: the gifts the robot hands the Director, and where each hand holds them.",
        problems,
    )
}

/// The gifts `pack` states, if it states any.
pub fn lowered_vanity_gifts(pack: &PreparedContentPack) -> Option<&Vec<VanityGift>> {
    lowered_rules::<Vec<VanityGift>>(pack, VANITY_GIFTS_SCHEMA)
}
