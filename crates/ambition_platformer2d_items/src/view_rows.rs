//! The pickups', chests' and world items' rows in the core's feature read
//! models: the feature view index, the dynamic feature facts and the world
//! items view. The read models are the core's (`ambition_sim_view`); this
//! domain lowers pickups and chests and depends on the world items, and it
//! states their rows in the core's set for them, `DomainFeatureRows`.

use ambition_combat::components::{BossRewardChest, CenteredAabb, EncounterRewardChest, FeatureId, FeatureName};
use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::{
    DefenseCueCauses, DomainFeatureRows, DynamicFeatureFact, DynamicFeatureViews, FeatureSheet, FeatureView,
    StatedFeatureViews, WorldItemFact, WorldItemsView,
};
use ambition_sprite_sheet::game_assets;
use ambition_world_items::containers::{ChestFeature, Opened};
use ambition_world_items::world_item::{WorldItem, WorldItemPayload};
use bevy::prelude::*;

use crate::pickups::{Collected, PickupArt, PickupFeature};

pub(crate) fn install(app: &mut App) {
    // Each read model is installed by its own core plugin; a composition
    // without one has no reader of these rows.
    app.add_systems(
        Update,
        (
            state_pickup_and_chest_views.run_if(resource_exists::<StatedFeatureViews>),
            add_dropped_pickups_and_reward_chests.run_if(resource_exists::<DynamicFeatureViews>),
            rebuild_world_items_view.run_if(world_items_or_rows),
        )
            .in_set(DomainFeatureRows),
    );
}

/// The world items' view is rebuilt while a world item exists or the view
/// still holds rows, so a room with none runs nothing for it.
fn world_items_or_rows(items: Query<(), With<WorldItem>>, view: Option<Res<WorldItemsView>>) -> bool {
    view.is_some_and(|view| !items.is_empty() || !view.0.is_empty())
}

/// Rebuild [`WorldItemsView`]: each walk-into world item, with the row it
/// grants and whether it is still rising.
fn rebuild_world_items_view(
    mut view: ResMut<WorldItemsView>,
    live: LiveRooms,
    items: Query<(Entity, &WorldItem, Option<&ambition_world_items::item_motion::ItemMotion>)>,
) {
    view.0.clear();
    view.0.extend(items.iter().map(|(entity, item, motion)| WorldItemFact {
        pos: item.pos,
        half_extent: item.half_extent,
        row_id: match &item.payload {
            WorldItemPayload::Equip(row) => row.id.clone(),
        },
        sprite: item.sprite.clone(),
        // An item with no motion is not rising: a dropped or authored item
        // sits where it is, in front of the world like any other pickup.
        emerging: motion.is_some_and(|motion| motion.emerging()),
        room: live.of(entity),
    }));
}

/// A pickup's or a chest's row: a feature with no body state.
fn feature_view(kind: FeatureVisualKind, aabb: &CenteredAabb, visible: bool, opened: bool) -> FeatureView {
    FeatureView {
        pos: aabb.center,
        size: aabb.size(),
        kind,
        visible,
        submerged: false,
        wire_anchor: None,
        grab_reach: None,
        capture_roll: 0.0,
        line_anchor: None,
        limb_host: None,
        depth_plane: Default::default(),
        flash: opened,
        breakable_state: None,
        chest_opened: opened,
        fighting: false,
        switch_on: false,
        material: Default::default(),
        alive: true,
        hit_flash_secs: 0.0,
        parry_flash_secs: 0.0,
        hp_current: 0,
        hp_max: 0,
        crack_origin: None,
        training_dummy: false,
        armored: false,
        hit_strength: 0.0,
        unhittable: false,
        defense_cues: DefenseCueCauses::NONE,
        sprite_offset: None,
        room: None,
        order: Default::default(),
    }
}

/// State each pickup's and each chest's row for this frame's feature view
/// index, the pickups first: on a colliding id the pickup wins, as it did
/// when the index read both families itself.
pub fn state_pickup_and_chest_views(
    mut stated: ResMut<StatedFeatureViews>,
    live: LiveRooms,
    pickups: Query<(Entity, &CenteredAabb, Has<Collected>), (With<PickupFeature>, With<FeatureId>)>,
    chests: Query<(Entity, &CenteredAabb, Has<Opened>), (With<ChestFeature>, With<FeatureId>)>,
) {
    for (entity, aabb, collected) in &pickups {
        stated.state(
            entity,
            FeatureView { room: live.of(entity), ..feature_view(FeatureVisualKind::Pickup, aabb, !collected, false) },
        );
    }
    for (entity, aabb, opened) in &chests {
        stated.state(
            entity,
            FeatureView { room: live.of(entity), ..feature_view(FeatureVisualKind::Chest, aabb, true, opened) },
        );
    }
}

/// Add this frame's reward chests and minted pickups to the dynamic feature
/// facts.
///
/// A minted pickup is loot the running simulation made: Sanic's scattered
/// rings, and every drop. It is selected by its construction provenance
/// (`SpawnOrigin::Dynamic`), not by a marker of one game. A pickup that is
/// not in the room spec is one the room's visual pass could not have seen,
/// so it is the set that this feed must name. An authored pickup already has
/// its visual.
#[allow(clippy::type_complexity)]
fn add_dropped_pickups_and_reward_chests(
    mut view: ResMut<DynamicFeatureViews>,
    live: LiveRooms,
    reward_chests: Query<
        (Entity, &FeatureId, &CenteredAabb, &ChestFeature),
        Or<(With<EncounterRewardChest>, With<BossRewardChest>)>,
    >,
    dropped_pickups: Query<
        (Entity, &FeatureId, &FeatureName, &CenteredAabb, &PickupFeature, &SpawnOrigin, Option<&PickupArt>),
        Without<Collected>,
    >,
) {
    for (entity, id, aabb, chest) in &reward_chests {
        view.0.push(DynamicFeatureFact {
            object: None,
            fracture_progress: Default::default(),
            fracture_style: None,
            id: id.as_str().to_string(),
            label: id.as_str().to_string(),
            family: "Reward chest",
            pos: aabb.center,
            size: aabb.size(),
            visual_kind: FeatureVisualKind::Chest,
            fighting: false,
            sprite_key: game_assets::entity_sprite_for_runtime_chest(&chest.chest),
            sheet: None,
            entrance: None,
            room: live.of(entity),
        });
    }
    for (entity, id, name, aabb, pickup, origin, art) in &dropped_pickups {
        if !matches!(origin, SpawnOrigin::Dynamic { .. }) {
            continue;
        }
        view.0.push(DynamicFeatureFact {
            object: None,
            fracture_progress: Default::default(),
            fracture_style: None,
            id: id.as_str().to_string(),
            label: name.0.clone(),
            family: "Dropped pickup",
            pos: aabb.center,
            size: aabb.size(),
            visual_kind: FeatureVisualKind::Pickup,
            fighting: false,
            // The static fallback for the kind. It is used only when the drop
            // names no animated sheet, or that sheet has not loaded.
            sprite_key: game_assets::entity_sprite_for_runtime_pickup(pickup.kind()),
            sheet: art.map(|art| FeatureSheet::Animated(art.0.clone())),
            entrance: None,
            room: live.of(entity),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
    use ambition_sim_view::{rebuild_feature_view_index, FeatureViewIndex};

    fn index_app() -> App {
        let mut app = App::new();
        app.init_resource::<FeatureViewIndex>()
            .init_resource::<StatedFeatureViews>()
            .init_resource::<ambition_persistence::save::AmbitionGameSave>()
            .add_systems(Update, (state_pickup_and_chest_views, rebuild_feature_view_index).chain());
        app
    }

    fn pickup(id: &str, center: ae::Vec2) -> impl Bundle {
        (
            FeatureSimEntity,
            FeatureId::new(id),
            FeatureName::new("Health"),
            CenteredAabb::from_center_size(center, ae::Vec2::new(12.0, 12.0)),
            PickupFeature::new(ambition_interaction::Pickup::new(
                id,
                ambition_interaction::PickupKind::Health { amount: 1 },
            )),
        )
    }

    /// A pickup collected this frame is hidden in this frame's index, not a
    /// frame later.
    #[test]
    fn a_pickup_collected_this_frame_is_hidden_in_this_frames_index() {
        let mut app = index_app();
        let pickup = app.world_mut().spawn(pickup("hp_pickup", ae::Vec2::new(64.0, 64.0))).id();
        app.update();
        let visible = |app: &App| app.world().resource::<FeatureViewIndex>().get("hp_pickup").map(|view| view.visible);
        assert_eq!(visible(&app), Some(true), "an uncollected pickup is visible");
        app.world_mut().entity_mut(pickup).insert(Collected);
        app.update();
        assert_eq!(visible(&app), Some(false), "a collected pickup is hidden in the frame it is collected");
    }

    /// A pickup and a chest with one id: the pickup's row is the one kept,
    /// as when the index read both families itself.
    #[test]
    fn a_pickup_keeps_its_row_over_a_chest_with_its_id() {
        let mut app = index_app();
        app.world_mut().spawn(pickup("dup_id", ae::Vec2::ZERO));
        app.world_mut().spawn((
            FeatureSimEntity,
            FeatureId::new("dup_id"),
            FeatureName::new("Chest"),
            CenteredAabb::from_center_size(ae::Vec2::ZERO, ae::Vec2::new(16.0, 16.0)),
            ChestFeature::new(ambition_interaction::Chest::new("dup_id", None)),
        ));
        app.update();
        let view = app.world().resource::<FeatureViewIndex>().get("dup_id").copied().expect("one row for the id");
        assert_eq!(view.kind, FeatureVisualKind::Pickup);
    }
}
