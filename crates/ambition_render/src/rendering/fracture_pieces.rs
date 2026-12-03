//! Bind fractured sprite samples to the shared planar draw path.

#[cfg(test)]
mod tests;

use super::features::FractureSpriteOwner;
use super::fragment_source::SourcePatch;
use super::planar_mesh::PreparedPlanarMesh;
use super::primitives::{FeatureVisual, feature_z};
use ambition_platformer2d_core::config::{bevy_size_to_world, world_to_bevy};
use ambition_platformer2d_core::{AabbExt, RoomGeometry, a_message_waits};
use ambition_platformer2d_physics_debris::motion::{
    DebrisMotion, DebrisMotionSet, install_debris_motion,
};
use ambition_platformer2d_physics_debris::partition::partition_rect;
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomOf, RoomVisual, RoomWrite, SessionScopedEntity, SessionSpawnScope,
    SpawnSessionScopedExt, session_world_exists,
};
use ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings;
use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_platformer2d_world::rooms::PropDraw;
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator};
use ambition_vfx::fracture_material::FractureMaterials;
use ambition_sprite_sheet::game_assets::GameAssets;
use ambition_sprite_sheet::prop_sheets::PropSheets;
use ambition_vfx::vfx::{Fracture, FractureSource, FractureStyle, FractureVisual, VfxInRoom, VfxMessage};
use bevy::camera::primitives::MeshAabb;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::sprite_render::ColorMaterial;

const MAX_LIVE: usize = 60;
const MAX_NEW: usize = 24;
const PIECES_PER_BURST: usize = 6;

/// Install textured fracture for room visuals.
pub struct FracturePresentationPlugin;

impl Plugin for FracturePresentationPlugin {
    fn build(&self, app: &mut App) {
        install_debris_motion(app);
        app.init_resource::<PhysicsSandboxSettings>();
        app.add_systems(
            Update,
            spawn_pieces
                .after(DebrisMotionSet)
                .before(Platformer2dSimulationPhase::PresentationVisualSync)
                .run_if(a_message_waits::<VfxInRoom>)
                .run_if(session_world_exists),
        );
        app.add_systems(Update, sync_pieces.after(spawn_pieces).run_if(any_with_component::<PiecePaint>));
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct SourceImages<'w> {
    images: Res<'w, Assets<Image>>,
    layouts: Res<'w, Assets<TextureAtlasLayout>>,
    assets: Option<Res<'w, GameAssets>>,
    sheets: Option<Res<'w, PropSheets>>,
}

#[derive(bevy::ecs::system::SystemParam)]
struct MeshAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<ColorMaterial>>,
}

#[derive(Component)]
struct PiecePaint {
    depth: f32,
    color: Color,
}

type FeatureSprites<'w, 's> = Query<'w, 's, (
    Entity,
    &'static FeatureVisual,
    &'static FractureSpriteOwner,
    &'static Sprite,
    Option<&'static Anchor>,
    Option<&'static CharacterAnimator>,
    &'static GlobalTransform,
    &'static Visibility,
    Option<&'static SessionScopedEntity>,
)>;

fn spawn_pieces(
    mut commands: Commands,
    mut events: MessageReader<VfxInRoom>,
    live_rooms: LiveRoomOf<RoomGeometry>,
    settings: Res<PhysicsSandboxSettings>,
    profiles: RulesOf<FractureMaterials>,
    active: Option<Res<ActiveSessionScope>>,
    mut assets: MeshAssets,
    images: SourceImages,
    sprites: FeatureSprites,
    live_pieces: Query<(), With<DebrisMotion>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(active.as_deref()) else {
        events.clear();
        return;
    };
    if !settings.debris_enabled {
        events.clear();
        return;
    }
    let mut available = MAX_NEW.min(MAX_LIVE.saturating_sub(live_pieces.iter().count()));
    for event in events.read() {
        let VfxMessage::Fracture(fracture) = &event.vfx else { continue };
        if available == 0 || !fracture.breaks_apart() || fracture.style != FractureStyle::Automatic {
            continue;
        }
        let Some(room) = event.room else { continue };
        let Some(geometry) = live_rooms.in_room(room) else { continue };
        let room_scope = scope.in_room(Some(room));
        let patch = match &fracture.source {
            FractureSource::Breakable(source) if scope.id() == source.session => {
                sprites.iter().find_map(|(entity, visual, object, sprite, anchor, animator, transform, visible, owner)| {
                    if visual.id != source.feature || object.0 != source.object || *visible == Visibility::Hidden
                        || owner.map(|owner| owner.0) != source.session
                        || live_rooms.room_of(entity) != Some(room)
                    {
                        return None;
                    }
                    let patch = SourcePatch::from_sprite(sprite, anchor.copied().unwrap_or(Anchor::CENTER),
                        transform, &images.layouts, &images.images)?;
                    let idle_frame = animator.filter(|animator| animator.current == CharacterAnim::Idle)
                        .and_then(|animator| u16::try_from(animator.frame).ok());
                    Some((patch, idle_frame))
                })
            }
            FractureSource::Breakable(_) => continue,
            FractureSource::Synthetic => None,
        }.or_else(|| sample_fallback(fracture, geometry, &images));
        let Some((patch, idle_frame)) = patch else { continue };
        let pattern = profiles.in_live_room(Some(room))
            .and_then(|profiles| profiles.pattern_for_look(fracture.look.as_deref()));
        let (flip_x, flip_y) = patch.flips();
        let pieces = pattern.and_then(|pattern| pattern.pieces(flip_x, flip_y))
            .unwrap_or_else(|| partition_rect(patch.size(), PIECES_PER_BURST.min(available), fracture.pattern_seed));
        let coverage = pattern.and_then(|pattern| pattern.coverage(idle_frame?));
        let mut ranked: Vec<_> = pieces.into_iter()
            .filter_map(|piece| {
                let area = coverage.map_or(piece.area, |coverage| coverage.area(&piece, flip_x, flip_y));
                (area > 0.0).then_some((piece, area))
            })
            .collect();
        ranked.sort_by(|(a, area_a), (b, area_b)| area_b.total_cmp(area_a).then(a.key.cmp(&b.key)));
        if ranked.is_empty() {
            continue;
        }
        let material = patch.material();
        let tint = material.color;
        let material = assets.materials.add(material);
        for (piece, _) in ranked.into_iter().take(available) {
            let origin = patch.point(piece.centroid);
            let pos = bevy_size_to_world(geometry.0.size, origin.truncate());
            let mesh = patch.mesh(&piece);
            let Some(bounds) = mesh.compute_aabb() else { continue };
            commands.spawn_session_scoped(room_scope, (
                PreparedPlanarMesh { mesh: assets.meshes.add(mesh), material: material.clone() },
                bounds,
                Transform::from_translation(origin),
                RoomVisual,
                PiecePaint { depth: origin.z, color: tint },
                DebrisMotion::from_fracture(fracture, piece.key, pos),
                FractureVisual(RoomWrite { room, tick: fracture.tick }),
            ));
            available -= 1;
        }
    }
}

fn sample_fallback(
    fracture: &Fracture, room: &RoomGeometry, images: &SourceImages,
) -> Option<(SourcePatch, Option<u16>)> {
    let mut pos = fracture.bounds.center();
    let mut size = fracture.bounds.half_size() * 2.0;
    let mut depth = feature_z(FeatureVisualKind::Breakable);
    let mut draw = PropDraw::Structure;
    let mut flip_y = false;
    let ordinary = match &fracture.source {
        FractureSource::Breakable(source) => source.appearance.as_ref(),
        FractureSource::Synthetic => None,
    };
    if let Some(ordinary) = ordinary {
        size = Vec2::from_array(ordinary.size);
        pos += Vec2::from_array(ordinary.center_offset);
        draw = ordinary.draw;
        flip_y = ordinary.flip_y;
        depth = super::world::prop_depth(&ordinary.look, draw, ordinary.order as usize, images.sheets.as_deref());
    }
    let placement = GlobalTransform::from(Transform::from_translation(world_to_bevy(&room.0, pos, depth)));
    let asset = fracture.look.as_deref().and_then(|look| images.assets.as_ref()?.characters.prop_asset_for_kind(look));
    let (sprite, anchor, idle_frame) = if let Some(asset) = asset {
        let (sprite, anchor, animator) = super::world::prop_sprite_bundle(draw, flip_y, asset, size);
        (sprite, anchor, u16::try_from(animator.frame).ok())
    } else if ordinary.is_some() {
        (super::world::prop_fallback(size), Anchor::CENTER, None)
    } else if matches!(fracture.source, FractureSource::Synthetic) && fracture.look.is_some() {
        return None;
    } else {
        let color = fracture.material.dust_color();
        (Sprite::from_color(Color::srgb(color[0], color[1], color[2]), size), Anchor::CENTER, None)
    };
    let patch = SourcePatch::from_sprite(&sprite, anchor, &placement, &images.layouts, &images.images)?;
    Some((patch, idle_frame))
}

fn sync_pieces(
    mut materials: ResMut<Assets<ColorMaterial>>,
    live_rooms: LiveRoomOf<RoomGeometry>,
    mut pieces: Query<(
        Entity, &DebrisMotion, &PiecePaint, &PreparedPlanarMesh<ColorMaterial>, &mut Transform,
    ), Changed<DebrisMotion>>,
) {
    use bevy::color::Alpha;
    for (entity, pose, paint, draw, mut transform) in &mut pieces {
        let Some(room) = live_rooms.of(entity) else { continue };
        transform.translation = world_to_bevy(&room.0, pose.pos, paint.depth);
        transform.rotation = Quat::from_rotation_z(-pose.angle);
        let color = paint.color.with_alpha(paint.color.alpha() * pose.opacity());
        if materials.get(&draw.material).is_some_and(|material| material.color != color) {
            if let Some(mut material) = materials.get_mut(&draw.material) {
                material.color = color;
            }
        }
    }
}
