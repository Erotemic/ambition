//! The goods a body is built to carry.

use bevy::prelude::Component;

/// The goods a body is authored to carry: item ids of the game's item catalog
/// and counts, from its character row (`goods`).
///
/// Construction state, not a store: the item domain turns it into the body's
/// `ambition_items::BodyInventory` against the App's item catalog, once, and
/// removes it. It is not rollback state; the inventory it becomes is.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct CarriedGoods(pub Vec<(String, u32)>);
