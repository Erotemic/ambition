//! A knocked-out body spins as it flies ([`Launched`]).

use bevy::prelude::*;

use super::primitives::FeatureVisual;
use ambition_platformer2d_shared_tangle::body::Launched;
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// Turn the visual of each launched body by its flight. It runs after the
/// visuals are placed, which set the body's own turn first.
pub fn spin_launched_visuals(
    launched: Query<(&SimId, &Launched, Option<&InRoomInstance>)>,
    mut visuals: Query<(&FeatureVisual, Option<&InRoomInstance>, &mut Transform)>,
) {
    for (visual, room, mut transform) in &mut visuals {
        // A staged body's visual is named by its identity; an authored
        // one's by its placement id.
        let named = |id: &SimId| id.as_str() == visual.id || id.placement_key().as_deref() == Some(visual.id.as_str());
        let here = room.map(|at| at.0);
        let Some((_, flight, _)) =
            launched.iter().find(|(id, _, at)| at.map(|at| at.0) == here && named(id)) else {
            continue;
        };
        let turn = -flight.flown * flight.spin * std::f32::consts::TAU;
        transform.rotation *= Quat::from_rotation_z(turn);
    }
}
