//! The switch INDEX rebuild, which stayed behind when the switch types left.
//!
//! ⭐ THE TYPES MOVED TO `ambition_encounter` — they are built from that crate's
//! `SwitchActivation` and belong beside it. This system did not, because it
//! reads a switch's `FeatureId`, which is `ambition_combat` vocabulary that
//! `ambition_encounter` deliberately does not link. A move that took the system
//! too would have added a crate edge to carry one field read.

use ambition_platformer2d_interaction::switches::{EncounterSwitchIndex, EncounterSwitchLink, SwitchFeature};
use bevy::prelude::{Query, Res, ResMut};

/// Each switch with its live room and its value as that room reads it: a
/// room that greened an encounter's switches reads them green while the
/// greens are held (CW3, `HeldSaveView::read_in`), so its clear does not
/// re-arm the fight it completed.
pub fn rebuild_encounter_switch_index(
    mut index: ResMut<EncounterSwitchIndex>,
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    switches: Query<(bevy::prelude::Entity, &ambition_combat::components::FeatureId, &SwitchFeature)>,
    hold: ambition_platformer2d_shared_tangle::lifecycle::HeldSaveView,
    live: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    index.links.clear();
    for (entity, feature_id, switch) in &switches {
        let activation = &switch.activation;
        let switch_id = if activation.id.is_empty() {
            feature_id.as_str().to_string()
        } else {
            activation.id.clone()
        };
        let room = live.of(entity);
        // Keyed as the activation writes it.
        let bit = ambition_platformer2d_shared_tangle::lifecycle::SaveBit::Switch(activation.id.clone());
        index.links.push(EncounterSwitchLink {
            switch_id,
            target_encounter: activation.target_encounter.clone(),
            on: hold.read_in(room, &bit, save.data().switch(&activation.id)),
            room,
        });
    }
}
