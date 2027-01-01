//! The dash's afterimages: while a body dashes it leaves copies of the
//! picture it draws, tinted and fading where they were left, so the burst
//! reads as speed and not as a teleport.
//!
//! Each copy keeps the pose and room where the body left it. Read rigged
//! parts from the local pose sample. Its compositor can reuse the atlas cell
//! while the copy is still visible.
//!
//! Presentation only, and keyed to the sim tick like the locomotion dust: a
//! copy is left on a tick the body dashes, so the trail has the same spacing
//! at any refresh rate, and a rollback that replays the tick leaves nothing
//! twice (the tick is remembered).

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::transform::helper::TransformHelper;

use ambition_platformer2d_core::BodyMotionFacts;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, WorldSprite, LiveRooms, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_sim_view::ActorAnimIndex;
use ambition_sprite_sheet::character::NO_BAKED_IMAGE;
use ambition_time::SimTick;

use super::actors::rigged::painted::PartColours;
use super::actors::rigged::{
    part_color, part_local_transform, root_shows, RiggedLocalSample, RiggedPresentation,
    RiggedPresentedBy,
};
use super::primitives::FeatureVisual;
use super::sprite_frame::PreparedSpriteFrame;

/// The afterimage's tint: the dash's purple (the concept sheet's), multiplied
/// into the copy, so the white shell goes lavender and the outlines stay dark.
const AFTERIMAGE_TINT: (f32, f32, f32) = (0.74, 0.5, 1.0);
/// How opaque a copy is when it is left.
const AFTERIMAGE_ALPHA: f32 = 0.55;
/// How long a copy takes to fade out (seconds).
const AFTERIMAGE_LIFE: f32 = 0.22;
/// The picture of a body at the mark of its held aim: pale, and gone at once
/// when it is not left again, so it follows the mark with a short smear.
const MARK_ALPHA: f32 = 0.6;
const MARK_LIFE: f32 = 0.07;
/// Sim ticks between two copies of one body.
const AFTERIMAGE_EVERY: u64 = 2;
/// The width and separation of the part stack behind the body.
const AFTERIMAGE_DEPTH: f32 = 0.01;

/// One copy of a dashing body's picture, fading.
#[derive(Component, Debug)]
#[require(WorldSprite)]
pub struct DashAfterimage {
    age: f32,
    life: f32,
    alpha: f32,
}

/// The ticks each body last left a copy on.
#[derive(Default)]
pub struct AfterimageMemory {
    tick: Option<u64>,
    left: bevy::platform::collections::HashMap<Entity, u64>,
}

/// Leave a copy of each dashing body's picture.
pub(super) fn leave_dash_afterimages(
    tick: Res<SimTick>,
    mut memory: Local<AfterimageMemory>,
    mut commands: Commands,
    bodies: Query<(
        Entity, AnyOf<(&BodyMotionFacts, &FeatureVisual)>, Option<&PreparedSpriteFrame>, Option<&Sprite>, Option<&Anchor>,
        Option<&RiggedPresentedBy>, Has<super::actors::SpriteOriginalState>,
        Option<&Visibility>, Option<&InheritedVisibility>, Has<ChildOf>, Option<&RenderLayers>,
    ), Or<(With<PreparedSpriteFrame>, With<Sprite>, With<RiggedPresentedBy>)>>,
    // An actor is drawn by the visual with its feature id, not by its body.
    actors: Option<Res<ActorAnimIndex>>,
    aims: Option<Res<ambition_sim_view::BlinkPreviewFact>>,
    motions: Query<&BodyMotionFacts>,
    owners: Query<(&RiggedPresentation, &RiggedLocalSample)>,
    transforms: TransformHelper,
    rooms: LiveRooms,
    session: Option<Res<ActiveSessionScope>>,
) {
    if memory.tick == Some(tick.0) {
        return;
    }
    memory.tick = Some(tick.0);
    let now = tick.0;
    memory.left.retain(|_, at| now.saturating_sub(*at) < AFTERIMAGE_EVERY * 8);
    let Some(scope) = SessionSpawnScope::for_optional_active_session(session.as_deref()) else {
        return;
    };
    for (entity, (facts, visual), prepared, sprite, anchor, presented, placeholder, visibility, inherited, parented, layers) in &bodies {
        let body = match (facts, visual) {
            (None, Some(visual)) => actors.as_deref().and_then(|actors| actors.source_in(&visual.id, rooms.of(entity))),
            _ => Some(entity),
        };
        let facts = facts.or_else(|| motions.get(body?).ok());
        let mark = aims.as_deref().filter(|aims| !aims.reticles.is_empty()).and_then(|aims| {
            aims.reticles.iter().find(|reticle| Some(reticle.owner) == body)?.ghost
        });
        let dashing = facts.is_some_and(|facts| facts.dashing);
        if !(dashing || mark.is_some()) || !root_shows((visibility, inherited, parented)) {
            continue;
        }
        if mark.is_none() && memory.left.get(&entity).is_some_and(|at| now.saturating_sub(*at) < AFTERIMAGE_EVERY) {
            continue;
        }
        let Ok(root) = transforms.compute_global_transform(entity) else { continue };
        let scope = scope.in_room(rooms.of(entity));
        let whole = PreparedSpriteFrame::select(prepared, sprite, anchor, placeholder);
        let rigged = presented.and_then(|by| owners.get(by.owner()).ok());
        let mut copied = false;
        for (sprite, anchor, mut pose, colours) in picture_of(root, whole, rigged) {
            pose.translation.z -= AFTERIMAGE_DEPTH;
            let (alpha, life) = match mark {
                // The world of the simulation has +y down.
                Some(to) => {
                    pose.translation += Vec3::new(to.x, -to.y, 0.0);
                    (MARK_ALPHA, MARK_LIFE)
                }
                None => (AFTERIMAGE_ALPHA, AFTERIMAGE_LIFE),
            };
            copied |= leave_copy(&mut commands, scope, layers, (sprite, anchor, colours), pose, (alpha, life));
        }
        if copied {
            memory.left.insert(entity, now);
        }
    }
}

/// The picture a body at `root` draws, as sprites in the world, back to
/// front: the parts of its rig in its colours, or its one sprite. Empty when it draws none.
pub(super) fn picture_of(
    root: GlobalTransform,
    whole: Option<(&Sprite, Option<&Anchor>)>,
    rigged: Option<(&RiggedPresentation, &RiggedLocalSample)>,
) -> Vec<(Sprite, Anchor, Transform, Option<PartColours>)> {
    if let Some((rig, sample)) = rigged {
        if let (Some(parts), Some(feet)) = (sample.parts(), sample.feet) {
            let place = root.mul_transform(feet);
            let start = root.translation().z - AFTERIMAGE_DEPTH;
            let step = AFTERIMAGE_DEPTH / parts.len().max(1) as f32;
            let body_color = sample.direct_body_color();
            return parts
                .iter()
                .enumerate()
                .filter_map(|(index, draw)| {
                    let part = rig.part_image(draw)?;
                    let sprite = Sprite {
                        image: part.page.clone(),
                        rect: Some(part.rect),
                        custom_size: Some(part.size),
                        color: part_color(draw, body_color),
                        ..default()
                    };
                    let mut pose = place.mul_transform(part_local_transform(draw, 0.0)).compute_transform();
                    pose.translation.z = start + step * index as f32;
                    Some((sprite, Anchor(part.anchor), pose, part.paint))
                })
                .collect();
        }
        if sample.baked.is_none() {
            return Vec::new();
        }
    }
    whole
        .map(|(sprite, anchor)| (sprite.clone(), anchor.copied().unwrap_or_default(), root.compute_transform(), None))
        .into_iter()
        .collect()
}

/// Spawn a fading copy of one visible sprite. False when it is not drawn.
fn leave_copy(
    commands: &mut Commands,
    scope: SessionSpawnScope,
    layers: Option<&RenderLayers>,
    (mut sprite, anchor, colours): (Sprite, Anchor, Option<PartColours>),
    transform: Transform,
    (alpha, life): (f32, f32),
) -> bool {
    if sprite.image == Handle::default() || sprite.image == NO_BAKED_IMAGE || sprite.color.alpha() <= 0.0 {
        return false;
    }
    let (r, g, b) = AFTERIMAGE_TINT;
    let tint = Color::srgba(r, g, b, alpha).to_linear();
    let ink = sprite.color.to_linear();
    let alpha = tint.alpha * ink.alpha;
    sprite.color = Color::LinearRgba(LinearRgba::new(
        tint.red * ink.red, tint.green * ink.green, tint.blue * ink.blue, alpha,
    ));
    let mut spawned = commands.spawn_session_scoped(scope, (
        Name::new("dash afterimage"),
        PreparedSpriteFrame { raster: sprite, anchor },
        transform,
        DashAfterimage { age: 0.0, life, alpha },
    ));
    if let Some(layers) = layers {
        spawned.insert(layers.clone());
    }
    if let Some(colours) = colours {
        spawned.insert(colours);
    }
    true
}

/// Fade the copies out, and take them away once they have.
pub fn fade_dash_afterimages(
    time: Res<Time>,
    mut commands: Commands,
    mut ghosts: Query<(Entity, &mut DashAfterimage, &mut PreparedSpriteFrame)>,
) {
    let dt = time.delta_secs();
    for (entity, mut ghost, mut art) in &mut ghosts {
        ghost.age += dt;
        let left = 1.0 - ghost.age / ghost.life;
        if left <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        art.raster.color = art.raster.color.with_alpha(ghost.alpha * left * left);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    use std::time::Duration;

    #[test]
    fn an_afterimage_keeps_its_pose_and_room_when_the_body_moves() {
        let mut app = App::new();
        app.insert_resource(SimTick(1))
            .init_resource::<Time>()
            .add_systems(Update, (fade_dash_afterimages, leave_dash_afterimages).chain());
        let room = LiveRoomInstance::ACTIVATION;
        let image: Handle<Image> = bevy::asset::uuid_handle!("d1fbdea0-48a8-460e-bb77-2799d16a538b");
        let at = Vec3::new(70.0, 51.0, 20.25);
        let anchor = Anchor(Vec2::new(-0.2, 0.35));
        let body = app.world_mut().spawn((
            BodyMotionFacts { dashing: true, ..default() },
            InRoomInstance(room),
            PreparedSpriteFrame {
                raster: Sprite {
                    image: image.clone(),
                    flip_x: true,
                    color: Color::srgba(1.0, 1.0, 1.0, 0.5),
                    ..default()
                },
                anchor,
            },
            Transform::from_translation(at),
        )).id();

        app.update();
        app.world_mut().entity_mut(body).insert((
            BodyMotionFacts::default(),
            InRoomInstance(room.next()),
            Sprite::default(),
            Transform::from_xyz(300.0, 250.0, at.z),
        ));
        app.world_mut().insert_resource(SimTick(2));
        app.update();

        let world = app.world_mut();
        let mut copies = world.query_filtered::<(&PreparedSpriteFrame, &Transform, &InRoomInstance), With<DashAfterimage>>();
        let (frame, place, kept_room) = copies.single(world).unwrap();
        assert_eq!(kept_room.0, room);
        assert_eq!(place.translation, at - Vec3::Z * AFTERIMAGE_DEPTH);
        assert_eq!(frame.anchor, anchor);
        assert_eq!(frame.raster.image, image);
        assert!(frame.raster.flip_x);
        assert_eq!(frame.raster.color.alpha(), 0.5 * AFTERIMAGE_ALPHA);

        world.resource_mut::<Time>().advance_by(Duration::from_secs_f32(AFTERIMAGE_LIFE + 0.01));
        app.update();
        assert_eq!(copies.iter(app.world()).count(), 0);
    }
}
