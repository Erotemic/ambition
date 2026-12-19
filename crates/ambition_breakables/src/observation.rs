//! The breakables' geometry, for observation (GOBS-1,
//! `docs/planning/engine/geometry-observability-and-f1.md`): each breakable's
//! impact bounds, with the causes that can strike it, inactive when broken.

use std::borrow::Cow;

use ambition_geometry_observation::{
    GeometryObservation, GeometryObserverAppExt as _, ObservationQuery, ObservedShape, ObservedState, ObserverInfo,
};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use bevy::prelude::*;

use crate::{BreakableFeature, StrikeCause};

pub(crate) fn install(app: &mut App) {
    app.add_geometry_observer(
        ObserverInfo {
            name: "combat.breakables",
            description: "the impact bounds of breakable features",
            needs_subject: false,
        },
        breakable_bounds,
    );
}

fn breakable_bounds(
    query: In<ObservationQuery>,
    roots: Query<&LiveRoomInstance>,
    live: LiveRooms,
    features: Query<(Entity, &ambition_combat::components::FeatureId, &ae::CenteredAabb, &BreakableFeature)>,
) -> Vec<GeometryObservation> {
    // The room asked for, or the subject's room; with neither, every room.
    let room = match (query.room, query.subject) {
        (Some(root), _) => roots.get(root).ok().copied(),
        (None, Some(subject)) => live.of(subject),
        (None, None) => None,
    };
    features.iter().filter(|(entity, ..)| room.is_none() || live.of(*entity) == room)
        .map(|(_, id, bounds, feature)| {
            let mut roles = vec![Cow::Borrowed("breakable")];
            for (cause, role) in [(StrikeCause::Hit, "strike"), (StrikeCause::Pogo, "pogo"), (StrikeCause::Stand, "stand")] {
                if cause.applies_to(feature) {
                    roles.push(Cow::Borrowed(role));
                }
            }
            let bounds = bounds.aabb();
            GeometryObservation {
                key: id.as_str().to_owned(),
                roles,
                shape: ObservedShape::aabb(bounds.min.to_array(), bounds.max.to_array()),
                state: if feature.broken() {
                    ObservedState::Inactive { reason: Cow::Borrowed("broken") }
                } else {
                    ObservedState::Active
                },
            }
        }).collect()
}
