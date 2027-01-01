//! Find visible cards whose paint order reverses their source order.

use super::engine::render::rendering::card_view::{CardViewCamera, source_paint};
use bevy::camera::{primitives::Aabb, visibility::VisibleEntities};
use bevy::prelude::*;
use serde_json::{Value, json};
use std::any::TypeId;

struct Draw {
    source: Entity,
    card: Entity,
    plane: f32,
    paint: f32,
    rect: Rect,
}

fn project(world: &World, camera: &Camera, pose: &GlobalTransform, card: Entity) -> Option<Draw> {
    let (source, paint) = source_paint(world.entity(card))?;
    let plane = world.get::<GlobalTransform>(source)?.translation().z;
    let bounds = world.get::<Aabb>(card)?;
    let transform = world.get::<GlobalTransform>(card)?;
    let mut rect = Rect::EMPTY;
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                let point = Vec3::from(bounds.center)
                    + Vec3::from(bounds.half_extents) * Vec3::new(x, y, z);
                let site = transform.transform_point(point);
                rect = rect.union_point(camera.world_to_viewport(pose, site).ok()?);
            }
        }
    }
    let rect = rect.intersect(camera.logical_viewport_rect()?);
    (!rect.is_empty()).then_some(Draw {
        source,
        card,
        plane,
        paint,
        rect,
    })
}

impl Draw {
    fn report(&self, world: &World) -> Value {
        json!({
            "source": format!("{:?}", self.source),
            "card": format!("{:?}", self.card),
            "name": world.get::<Name>(self.source).map(Name::as_str),
            "plane_z": self.plane,
            "paint": self.paint,
        })
    }
}

pub fn inspect(world: &World, view: EntityRef, camera: &Camera) -> Option<Value> {
    if !camera.is_active || !view.contains::<CardViewCamera>() {
        return None;
    }
    let pose = view.get::<GlobalTransform>()?;
    let visible = view.get::<VisibleEntities>()?;
    let mut draws: Vec<_> = visible
        .iter(TypeId::of::<Mesh3d>())
        .filter_map(|&card| project(world, camera, pose, card))
        .collect();
    draws.sort_by(|a, b| {
        a.rect
            .min
            .x
            .total_cmp(&b.rect.min.x)
            .then(a.card.cmp(&b.card))
    });
    let mut conflicts = Vec::new();
    for (i, a) in draws.iter().enumerate() {
        for b in &draws[i + 1..] {
            if b.rect.min.x >= a.rect.max.x {
                break;
            }
            if a.source == b.source || a.plane == b.plane {
                continue;
            }
            let (back, front) = if a.plane < b.plane { (a, b) } else { (b, a) };
            let overlap = a.rect.intersect(b.rect);
            if back.paint > front.paint && !overlap.is_empty() {
                conflicts.push(json!({
                    "behind_in_plane": back.report(world),
                    "ahead_in_plane": front.report(world),
                    "overlap_px": [overlap.min.to_array(), overlap.max.to_array()],
                }));
            }
        }
    }
    Some(
        json!({"camera": format!("{:?}", view.id()), "draws": draws.len(), "reversals": conflicts}),
    )
}
