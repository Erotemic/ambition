//! The System menu's activity rows: what a card table or another activity
//! offers the menu's own player ([`PauseRows`]).

use ambition_platformer2d::game_shell::{PauseRow, PauseRows};
use ambition_platformer2d::inventory_ui::InventoryMenu;
use ambition_platformer2d::settings_menu::system::SystemMenuModel;
use bevy::prelude::*;

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct MenuActivityRows<'w, 's> {
    owners: Query<'w, 's, &'static InventoryMenu>,
    rows: Option<Res<'w, PauseRows>>,
}

impl MenuActivityRows<'_, '_> {
    pub(crate) fn state(&self, menu: Entity) -> Vec<PauseRow> {
        let (Ok(owner), Some(rows)) = (self.owners.get(menu), self.rows.as_ref()) else {
            return Vec::new();
        };
        rows.of(owner.owner).cloned().collect()
    }

    pub(crate) fn attach(&self, model: SystemMenuModel, menu: Entity) -> SystemMenuModel {
        with_rows(model, &self.state(menu))
    }
}

pub(crate) fn with_rows(model: SystemMenuModel, rows: &[PauseRow]) -> SystemMenuModel {
    model.with_activity_rows(rows.iter().map(|row| (row.id, row.label.clone(), row.detail.clone())))
}
