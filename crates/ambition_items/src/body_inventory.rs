//! A body's own goods.
//!
//! [`OwnedItems`](crate::OwnedItems) is the participants' shared store. A body
//! that is not a participant's (a raider with a bomb in its pouch, a courier
//! with a key) carries its own goods in a [`BodyInventory`]. Possession does
//! not move goods: a seat that drives the raider controls its body, and the
//! raider's pouch stays the raider's.
//!
//! The component is optional and sparse. A body with no goods has none, and a
//! body with goods holds one entry for each item it has.

use bevy::prelude::Component;

use crate::{Item, ItemCatalog};

/// The goods one body carries for itself: `(item, count)` entries, sorted by
/// item, with no zero count.
///
/// Rollback state on the body. It is session state: a room's construction
/// gives an authored body its goods again (`CarriedGoods`), and the save
/// does not keep an NPC's pouch.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct BodyInventory {
    entries: Vec<(Item, u32)>,
}

impl BodyInventory {
    /// How many of `item` the body carries.
    pub fn count(&self, item: Item) -> u32 {
        self.entries.binary_search_by_key(&item, |(entry, _)| *entry).map_or(0, |at| self.entries[at].1)
    }

    pub fn has(&self, item: Item) -> bool {
        self.count(item) > 0
    }

    /// Every entry, sorted by item.
    pub fn entries(&self) -> &[(Item, u32)] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Add up to `n` of `item`, to its catalog stack. Returns how many were
    /// added. An item the catalog does not name adds nothing.
    pub fn grant(&mut self, catalog: &ItemCatalog, item: Item, n: u32) -> u32 {
        let Some(stack) = catalog.stack(item) else { return 0 };
        match self.entries.binary_search_by_key(&item, |(entry, _)| *entry) {
            Ok(at) => {
                let before = self.entries[at].1;
                let after = before.max(before.saturating_add(n).min(stack));
                self.entries[at].1 = after;
                after - before
            }
            Err(at) => {
                let added = n.min(stack);
                if added > 0 {
                    self.entries.insert(at, (item, added));
                }
                added
            }
        }
    }

    /// Can the body take one more of `item`?
    pub fn has_room_for(&self, catalog: &ItemCatalog, item: Item) -> bool {
        catalog.stack(item).is_some_and(|stack| self.count(item) < stack)
    }

    /// Remove up to `n`; returns how many were removed.
    pub fn take(&mut self, item: Item, n: u32) -> u32 {
        let Ok(at) = self.entries.binary_search_by_key(&item, |(entry, _)| *entry) else { return 0 };
        let removed = self.entries[at].1.min(n);
        self.entries[at].1 -= removed;
        if self.entries[at].1 == 0 {
            self.entries.remove(at);
        }
        removed
    }

    /// Remove exactly one, or nothing.
    pub fn spend_one(&mut self, item: Item) -> bool {
        self.take(item, 1) == 1
    }

    /// One number for the rollback probe.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u32, put_u64};
        let mut bytes = Vec::with_capacity(self.entries.len() * 12);
        for (item, count) in &self.entries {
            put_u64(&mut bytes, item.index() as u64);
            put_u32(&mut bytes, *count);
        }
        checksum_bytes(&bytes)
    }
}

/// The inventory `goods` (catalog ids and counts) are against `catalog`, and
/// the ids `catalog` does not name.
pub fn inventory_of(catalog: &ItemCatalog, goods: &[(String, u32)]) -> (BodyInventory, Vec<String>) {
    let mut inventory = BodyInventory::default();
    let mut unknown = Vec::new();
    for (id, count) in goods {
        match catalog.item(id) {
            Some(item) => {
                inventory.grant(catalog, item, *count);
            }
            None => unknown.push(id.clone()),
        }
    }
    (inventory, unknown)
}
