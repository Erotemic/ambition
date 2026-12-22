//! The `inventory_grid` schema: how Ambition's pause menu lays out its
//! equipment page, as data in its pack (`assets/data/inventory_grid.ron`).
//!
//! The item catalog (`items.ron`) says what each item IS. This file says only
//! where the menu shows it: a number of columns and an ordered list of cells,
//! each an item id or an empty place. An item the grid does not list is still
//! an item: a body can carry it and a script can give it; the menu does not
//! show it on this page. The grid's size is a presentation choice and does not
//! limit the catalog.

use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The authored FILE kind.
pub const INVENTORY_GRID_SCHEMA: &str = "inventory_grid";

/// The equipment page's layout.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryGrid {
    /// Cells in a row of the landscape page.
    pub columns: usize,
    /// The cells, row by row: an item id, or `None` for an empty place the
    /// cursor can still pass. A cell can name a group of [`Self::groups`]
    /// instead of an item.
    pub cells: Vec<Option<String>>,
    /// Boxes that open into a page of their own, by id: items that the player
    /// chooses between (the costumes).
    #[serde(default)]
    pub groups: BTreeMap<String, InventoryGroup>,
}

/// One box of the grid that opens into a page of items.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InventoryGroup {
    pub title: String,
    pub description: String,
    /// The box's picture while none of its items is equipped.
    #[serde(default)]
    pub icon: Option<String>,
    /// The item ids it opens to, in order.
    pub items: Vec<String>,
}

impl InventoryGrid {
    /// The item id of cell `index`, if the cell shows one.
    pub fn cell(&self, index: usize) -> Option<&str> {
        self.cells.get(index)?.as_deref()
    }

    /// The cell that shows `id`, if one does.
    pub fn cell_of(&self, id: &str) -> Option<usize> {
        self.cells.iter().position(|cell| cell.as_deref() == Some(id))
    }
}

fn problems(grid: &InventoryGrid) -> Vec<String> {
    let mut problems = Vec::new();
    if grid.columns == 0 {
        problems.push("`columns` is 0; a grid has at least one column".to_string());
    }
    if grid.cells.is_empty() {
        problems.push("`cells` is empty; leave the file out to show the catalog in order".to_string());
    }
    for (index, cell) in grid.cells.iter().enumerate() {
        let Some(id) = cell else { continue };
        if id.trim().is_empty() {
            problems.push(format!("cell {index} names an empty id; write `None` for an empty place"));
        }
        if grid.cells[..index].iter().any(|earlier| earlier.as_deref() == Some(id.as_str())) {
            problems.push(format!("cell {index} shows `{id}` a second time"));
        }
    }
    for (id, group) in &grid.groups {
        if grid.cell_of(id).is_none() {
            problems.push(format!("no cell shows the group `{id}`"));
        }
        if group.title.trim().is_empty() || group.items.is_empty() {
            problems.push(format!("group `{id}` needs a `title` and one item or more"));
        }
        // One place of the page is the way back.
        if group.items.len() >= grid.cells.len() {
            problems.push(format!("group `{id}` has {} items; its page holds {}", group.items.len(), grid.cells.len().saturating_sub(1)));
        }
        for item in &group.items {
            if grid.cell_of(item).is_some() || grid.groups.contains_key(item) {
                problems.push(format!("group `{id}` holds `{item}`, which has a cell of its own"));
            }
        }
    }
    problems
}

/// The schema, for Ambition's pack.
pub fn inventory_grid_schema() -> SchemaRegistration {
    rules_schema::<InventoryGrid>(
        INVENTORY_GRID_SCHEMA,
        1,
        crate::AMBITION_CAPABILITY,
        "Ambition's pause-menu equipment page: its columns and which item each cell shows. \
         A presentation of the item catalog, not part of it.",
        problems,
    )
}

/// The grid `pack` states, if it states one.
pub fn lowered_inventory_grid(pack: &PreparedContentPack) -> Option<&InventoryGrid> {
    lowered_rules::<InventoryGrid>(pack, INVENTORY_GRID_SCHEMA)
}
