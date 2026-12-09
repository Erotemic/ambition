//! A body's own goods: built from its character, read and changed by the
//! item operations a scene directs.

use bevy::prelude::*;

/// Give each body built to carry goods its [`ambition_items::BodyInventory`],
/// against the App's item catalog, and end the construction fact. An id the
/// catalog does not name is a mistake in the data: it is named and skipped.
/// (sim)
pub fn stock_built_bodies(
    mut commands: Commands,
    bodies: Query<(Entity, &ambition_characters::actor::CarriedGoods)>,
    items: ambition_items::ItemCatalogRead,
) {
    for (body, goods) in &bodies {
        let (inventory, unknown) = ambition_items::inventory_of(items.get(), &goods.0);
        if !unknown.is_empty() {
            warn!("a body is built to carry goods the item catalog does not name: {unknown:?}");
        }
        let mut entity = commands.entity(body);
        entity.remove::<ambition_characters::actor::CarriedGoods>();
        if !inventory.is_empty() {
            entity.insert(inventory);
        }
    }
}
