//! The breakables' rows in the core's feature read models: the feature view
//! index, the dynamic feature facts and the sever cuts. The read models are
//! the core's (`ambition_sim_view`); this domain states its own rows in the
//! core's set for them, `DomainFeatureRows`.

use ambition_combat::components::{CenteredAabb, FeatureId, FeatureName};
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::{FeatureSimEntity, LiveRooms};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sim_view::{
    DefenseCueCauses, DomainFeatureRows, DynamicFeatureFact, DynamicFeatureViews, FeatureSheet, FeatureView,
    SeverCutsView, StatedFeatureViews,
};
use ambition_sprite_sheet::game_assets;
use bevy::prelude::*;

use crate::BreakableFeature;

pub(crate) fn install(app: &mut App) {
    // Each read model is installed by its own core plugin; a composition
    // without one has no reader of these rows.
    app.add_systems(
        Update,
        (
            state_breakable_views.run_if(resource_exists::<StatedFeatureViews>),
            add_breakable_dynamic_facts.run_if(resource_exists::<DynamicFeatureViews>),
            rebuild_sever_cuts.run_if(resource_exists::<SeverCutsView>),
        )
            .in_set(DomainFeatureRows),
    );
}

/// State each breakable's row for this frame's feature view index.
fn state_breakable_views(
    mut stated: ResMut<StatedFeatureViews>,
    live: LiveRooms,
    breakables: Query<(Entity, &CenteredAabb, &BreakableFeature), With<FeatureId>>,
) {
    for (entity, aabb, breakable) in &breakables {
        let state = breakable.state();
        stated.state(
            entity,
            FeatureView {
                pos: aabb.center,
                size: aabb.size(),
                kind: FeatureVisualKind::Breakable,
                // A buried find is not drawn (`crate::BURIED_LOOK`).
                visible: !breakable.broken() && !breakable.is_buried_find(),
                submerged: false,
                wire_anchor: None,
                grab_reach: None,
                capture_roll: -breakable.spin.map_or_else(
                    || breakable.appearance().map_or(0.0, |art| art.turn), |spin| spin.angle),
                line_anchor: None,
                limb_host: None,
                depth_plane: Default::default(),
                flash: state.state == ambition_interaction::BreakableState::Cracking,
                breakable_state: Some(ambition_sim_view::BreakableView {
                    state: state.state,
                    reaction: breakable.counter_age.map(|age| {
                        let swing = age - crate::simulation::RECOIL;
                        if swing < 0.0 { ("hit", age) } else { ("slash", swing) }
                    }),
                }),
                chest_opened: false,
                fighting: false,
                switch_on: false,
                material: Default::default(),
                alive: !breakable.broken(),
                hit_flash_secs: 0.0,
                parry_flash_secs: 0.0,
                hp_current: state.health.current,
                hp_max: state.health.max,
                crack_origin: breakable.crack_origin(),
                training_dummy: false,
                armored: false,
                hit_strength: 0.0,
                unhittable: false,
                defense_cues: DefenseCueCauses::NONE,
                sprite_offset: None,
                room: live.of(entity),
                order: Default::default(),
            },
        );
    }
}

/// Add each breakable to this frame's dynamic feature facts: its art and its
/// fracture, for the visual the renderer keeps of it.
#[allow(clippy::type_complexity)]
fn add_breakable_dynamic_facts(
    mut view: ResMut<DynamicFeatureViews>,
    live: LiveRooms,
    breakables: Query<
        (Entity, &FeatureId, &FeatureName, &CenteredAabb, &BreakableFeature, Option<&SimId>),
        With<FeatureSimEntity>,
    >,
) {
    for (entity, id, name, aabb, feature, object) in &breakables {
        let sheet = feature
            .appearance()
            .cloned()
            .map(FeatureSheet::Prop)
            .or_else(|| feature.look().map(|look| FeatureSheet::Structure(look.into())));
        view.0.push(DynamicFeatureFact {
            object: Some(object.cloned().unwrap_or_else(|| SimId::placement(id.as_str()))),
            fracture_progress: feature.fracture_progress(),
            fracture_style: feature.fracture_style(),
            id: id.as_str().into(),
            label: name.0.clone(),
            family: "Breakable",
            pos: aabb.center,
            size: aabb.size(),
            visual_kind: FeatureVisualKind::Breakable,
            fighting: false,
            sprite_key: Some(if feature.fracture_progress().is_none() {
                game_assets::breakable_state_sprite(feature.state().state)
            } else {
                game_assets::EntitySprite::BreakableIntact
            }),
            sheet,
            entrance: None,
            room: live.of(entity),
        });
    }
}

/// Rebuild [`SeverCutsView`] from the standing breakables that carry cuts.
fn rebuild_sever_cuts(
    mut view: ResMut<SeverCutsView>,
    live: LiveRooms,
    breakables: Query<(Entity, &FeatureId, &BreakableFeature)>,
) {
    view.0.clear();
    for (entity, id, breakable) in &breakables {
        let cuts = breakable.sever_cuts();
        if breakable.broken() || cuts.is_empty() {
            continue;
        }
        view.0.insert(
            (live.of(entity), id.as_str().to_owned()),
            cuts.lines().map(|line| [line.point, line.keep]).collect(),
        );
    }
}
