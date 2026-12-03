//! Trail geometry captured on the presentation clock.

#[cfg(feature = "simulation")]
use ambition_platformer2d_actor::avatar::trail::{PlayerTrail, TrailStatus};
#[cfg(feature = "simulation")]
use ambition_platformer2d_core as ae;
#[cfg(feature = "simulation")]
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf;
#[cfg(feature = "simulation")]
use ambition_platformer2d_shared_tangle::markers::PlayerEntity;
use bevy::prelude::*;

/// The state that selects a trail strip's appearance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailStripState {
    Emitting,
    Closed,
    Collapsing,
    CollapsingSelfLoop,
}

/// One continuous strip in Bevy world coordinates, in its live room.
#[derive(Clone, Debug, PartialEq)]
pub struct TrailStrip {
    pub room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    pub points: Vec<Vec2>,
    pub state: TrailStripState,
}

/// Plain drawing facts for the current presentation frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrailSnapshot(pub Vec<TrailStrip>);

/// Capture and drawing can form one system pipe. The capture owns simulation
/// reads; the drawing consumes this value without access to trail state.
#[cfg(feature = "simulation")]
pub fn snapshot_emitted_trails(
    rooms: LiveRoomOf<ae::RoomGeometry>,
    trails: Query<(Entity, &PlayerTrail), With<PlayerEntity>>,
) -> TrailSnapshot {
    let mut strips = Vec::new();
    for (entity, trail) in &trails {
        let Some(live) = rooms.room_of(entity) else { continue; };
        let Some(room) = rooms.of(entity) else {
            continue;
        };
        let to_bevy = |points: Vec<ae::Vec2>| {
            points
                .into_iter()
                .map(|point| {
                    ae::config::world_to_bevy(&room.0, point, ae::config::WORLD_Z_PLAYER - 0.1)
                        .truncate()
                })
                .collect()
        };
        let state = match trail.status {
            TrailStatus::Emitting => TrailStripState::Emitting,
            TrailStatus::Closed => TrailStripState::Closed,
            TrailStatus::Collapsing { .. } => TrailStripState::Collapsing,
        };
        for points in trail.render_polylines() {
            if points.len() >= 2 {
                strips.push(TrailStrip {
                    room: live,
                    points: to_bevy(points),
                    state,
                });
            }
        }
        for points in trail.collapsing_loop_polylines() {
            if points.len() >= 2 {
                strips.push(TrailStrip {
                    room: live,
                    points: to_bevy(points),
                    state: TrailStripState::CollapsingSelfLoop,
                });
            }
        }
    }
    TrailSnapshot(strips)
}

#[cfg(all(test, feature = "simulation"))]
mod tests;
