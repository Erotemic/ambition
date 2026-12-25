//! The `item_wells` schema: the props that take what a hand lets go into
//! them, as data in a game's pack.
//!
//! A row is keyed by the prop's kind, so each prop of that kind is a well. It
//! names the part of the prop's box that takes a thing, and what each held
//! item leaves behind.

use ambition_content_pack::{rules_schema, SchemaRegistration};

use crate::wells::{ItemWellRows, WellTakes};

/// The authored FILE kind.
pub const ITEM_WELLS_SCHEMA: &str = "item_wells";

/// Each row the simulation cannot use, named by its kind and field.
fn problems(rows: &ItemWellRows) -> Vec<String> {
    let mut problems = Vec::new();
    for (kind, well) in rows {
        let (left, top, right, bottom) = well.mouth;
        let inside = [left, top, right, bottom].iter().all(|side| (0.0..=1.0).contains(side));
        if !(inside && left < right && top < bottom) {
            problems.push(format!("`{kind}`: `mouth` is {:?}; it is (left, top, right, bottom), each from 0 to 1", well.mouth));
        }
        if well.takes.is_empty() {
            problems.push(format!("`{kind}`: `takes` is empty; the well does nothing"));
        }
        if well.fact.trim().is_empty() {
            problems.push(format!("`{kind}`: the `fact` is empty"));
        }
        for (item, takes) in &well.takes {
            let left = match takes {
                WellTakes::Whole => None,
                WellTakes::AllBut(left) => Some(left),
            };
            for id in std::iter::once(item).chain(left) {
                if ambition_characters::brain::held_item_by_id(id).is_none() {
                    problems.push(format!("`{kind}`: `takes` names `{id}`, which is not a held item"));
                }
            }
        }
    }
    problems
}

/// The schema.
pub fn item_wells_schema() -> SchemaRegistration {
    rules_schema::<ItemWellRows>(
        ITEM_WELLS_SCHEMA,
        1,
        super::ITEMS_CAPABILITY,
        "The kinds of prop that take what a hand lets go into them, and what \
         each held item leaves behind.",
        problems,
    )
}
