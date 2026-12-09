//! Ambition's pause-menu equipment page layout, as an App resource.
//!
//! The pack states it (`data/inventory_grid.ron`, schema `inventory_grid`);
//! the menu reads it. It is a presentation of the item catalog: it selects and
//! orders catalog ids, and the catalog does not depend on it.

pub use ambition_content_schemas::inventory_grid::InventoryGrid;

/// [`InventoryGrid`] as an App resource. Absent: a menu shows the catalog in
/// its own order.
#[derive(bevy::prelude::Resource, Clone, Debug, PartialEq, Eq)]
pub struct InventoryGridLayout(pub InventoryGrid);
