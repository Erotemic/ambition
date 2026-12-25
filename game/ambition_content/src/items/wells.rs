//! Ambition's item wells (the pack's `data/item_wells.ron`, schema
//! `item_wells`): the props that take what a hand lets go into them.

use ambition_items::{content_schema::item_wells::ITEM_WELLS_SCHEMA, wells::ItemWellRows};
use bevy::prelude::App;

/// The wells a pack states.
pub(crate) fn lowered(pack: &ambition_content_pack::PreparedContentPack) -> ItemWellRows {
    ambition_content_pack::lowered_rules::<ItemWellRows>(pack, ITEM_WELLS_SCHEMA).cloned().unwrap_or_default()
}

/// Register every well the selected pack states.
pub(crate) fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    crate::reload::publish_item_wells(app.world_mut(), &pack);
}
