//! Fit the legs to the surface that supports the body.

use super::{track_name, PartDraw};
use crate::rendering::primitives::FeatureVisual;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::ActorAnimIndex;
use bevy::prelude::*;

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Footing<'w, 's> {
    bodies: ambition_sim_view::FootSupports<'w, 's>,
    visuals: Query<'w, 's, &'static FeatureVisual>,
    actors: Option<Res<'w, ActorAnimIndex>>,
    rooms: LiveRooms<'w, 's>,
}

impl Footing<'_, '_> {
    pub(super) fn tilt(&self, root: Entity, row: Option<&str>, pixel: Vec2) -> Option<(f32, f32)> {
        if pixel.min_element() <= 0.0 || !matches!(row?.trim_end_matches("~mirror"), "walk" | "run" | "idle") {
            return None;
        }
        let support = self.bodies.get(root).or_else(|| {
            let visual = self.visuals.get(root).ok()?;
            let source = self
                .actors
                .as_ref()?
                .source_in(&visual.id, self.rooms.of(root))?;
            self.bodies.get(source)
        })?;
        let drop = support.drop / pixel.y;
        Some(((support.slope * pixel.x / pixel.y).atan(), drop))
    }
}

/// Put the center of the stance on the floor. Turn the legs together
/// about the pelvis. Move the pivot along the slope so that the pelvis
/// stays under the torso. Keep the size and clearance of both boots.
pub(super) fn plant(draws: &mut [PartDraw], tracks: &[String], angle: f32, drop: f32) {
    let part = |draw: &PartDraw| {
        let name = track_name(draw, tracks)?;
        name.strip_prefix("near_")
            .or_else(|| name.strip_prefix("far_"))
    };
    let mut hips = Vec2::ZERO;
    let mut legs = 0;
    let mut boots = 0;
    for draw in draws.iter() {
        match part(draw) {
            Some("thigh" | "leg_u") => {
                hips += draw.at;
                legs += 1;
            }
            Some("foot" | "boot") => boots += 1,
            _ => {}
        }
    }
    if legs != 2 || boots != 2 {
        return;
    }
    let pelvis = hips * 0.5;
    let turn = Vec2::from_angle(angle);
    let shift = turn * (pelvis.x - turn.rotate(pelvis).x) / turn.x;
    for draw in draws {
        if part(draw).is_some_and(|name| {
            matches!(
                name.strip_suffix("_ink").unwrap_or(name),
                "thigh" | "leg_u" | "shin" | "leg_l" | "foot" | "boot"
            )
        }) {
            draw.at = turn.rotate(draw.at) + shift;
            draw.rotation += angle;
        }
        draw.at.y += drop;
    }
}
