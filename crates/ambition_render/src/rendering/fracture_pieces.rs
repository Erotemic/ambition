//! Bind fractured sprite samples to the shared planar draw path.

#[cfg(test)]
mod tests;

use super::features::FractureSpriteOwner;
use super::fragment_source::{SourceFrame, SourcePatch};
use super::planar_mesh::PreparedPlanarMesh;
use super::primitives::{FeatureVisual, PropVisual, feature_z};
use std::sync::Arc;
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
const MAX_PATCHES: usize = 4;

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

struct PatchPaint {
    color: Color,
    material: Handle<ColorMaterial>,
}

#[derive(Component)]
struct PiecePaint {
    depth: f32,
    patches: Arc<[PatchPaint]>,
}

type SourceSprites<'w, 's> = Query<'w, 's, (
    Entity,
    Option<&'static FeatureVisual>,
    Option<&'static FractureSpriteOwner>,
    Option<&'static PropVisual>,
    &'static Sprite,
    Option<&'static Anchor>,
    Option<&'static CharacterAnimator>,
    &'static GlobalTransform,
    &'static Visibility,
    Option<&'static SessionScopedEntity>,
), Or<(With<FeatureVisual>, With<PropVisual>)>>;

fn spawn_pieces(
    mut commands: Commands,
    mut events: MessageReader<VfxInRoom>,
    live_rooms: LiveRoomOf<RoomGeometry>,
    settings: Res<PhysicsSandboxSettings>,
    profiles: RulesOf<FractureMaterials>,
    active: Option<Res<ActiveSessionScope>>,
    mut assets: MeshAssets,
    images: SourceImages,
    sprites: SourceSprites,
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
        if available == 0 || !fracture.breaks_apart()
            || !matches!(fracture.style, FractureStyle::Automatic | FractureStyle::AuthoredCuts)
        {
            continue;
        }
        let Some(room) = event.room else { continue };
        let Some(geometry) = live_rooms.in_room(room) else { continue };
        let room_scope = scope.in_room(Some(room));
        let mut patches = Vec::new();
        match &fracture.source {
            FractureSource::Breakable(source) if scope.id() != source.session => continue,
            FractureSource::Breakable(_) | FractureSource::Prop(_) => {
                for (entity, visual, object, prop, sprite, anchor, animator, transform, visible, owner) in &sprites {
                    let is_source = match &fracture.source {
                        FractureSource::Breakable(source) => visual.is_some_and(|visual| visual.id == source.feature)
                            && object.is_some_and(|object| object.0 == source.object),
                        FractureSource::Prop(id) => prop.is_some_and(|prop| prop.id == *id),
                        FractureSource::Synthetic => unreachable!(),
                    };
                    if !is_source || *visible == Visibility::Hidden
                        || owner.map(|owner| owner.0) != scope.id()
                        || live_rooms.room_of(entity) != Some(room)
                    {
                        continue;
                    }
                    let Some(patch) = SourcePatch::from_sprite(sprite, anchor.copied().unwrap_or(Anchor::CENTER),
                        transform, &images.layouts, &images.images) else { continue; };
                    let idle_frame = animator.filter(|animator| animator.current == CharacterAnim::Idle)
                        .and_then(|animator| u16::try_from(animator.frame).ok());
                    patches.push((patch, idle_frame));
                    if !matches!(fracture.source, FractureSource::Prop(_)) || patches.len() > MAX_PATCHES {
                        break;
                    }
                }
            }
            FractureSource::Synthetic => {}
        }
        if patches.len() > MAX_PATCHES {
            continue;
        }
        if patches.is_empty() && !matches!(fracture.source, FractureSource::Prop(_)) {
            patches.extend(sample_fallback(fracture, geometry, &images));
        }
        if patches.is_empty() {
            continue;
        }
        patches.sort_by(|(a, _), (b, _)| a.point(Vec2::ZERO).z.total_cmp(&b.point(Vec2::ZERO).z));
        let (first_patch, idle_frame) = &patches[0];
        let frame = SourceFrame::around(&patches);
        let pattern = profiles.in_live_room(Some(room))
            .and_then(|profiles| profiles.pattern_for_look(fracture.look.as_deref()));
        let (flip_x, flip_y) = first_patch.flips();
        let pieces = match fracture.style {
            FractureStyle::AuthoredCuts => pattern.and_then(|pattern| pattern.pieces(flip_x, flip_y)),
            _ => None,
        }.unwrap_or_else(|| partition_rect(frame.size(), PIECES_PER_BURST.min(available), fracture.pattern_seed));
        let coverage = (patches.len() == 1).then(|| {
            pattern.and_then(|pattern| pattern.coverage((*idle_frame)?))
        }).flatten();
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
        let paints: Arc<[PatchPaint]> = patches.iter().map(|(patch, _)| {
            let material = patch.material();
            PatchPaint { color: material.color, material: assets.materials.add(material) }
        }).collect();
        for (piece, area) in ranked.into_iter().take(available) {
            let origin = frame.point(piece.centroid);
            let pos = bevy_size_to_world(geometry.0.size, origin.truncate());
            let mut draws = Vec::new();
            for ((patch, _), paint) in patches.iter().zip(paints.iter()) {
                let mesh = if patches.len() == 1 {
                    Some(patch.mesh_at(&piece.boundary, origin))
                } else {
                    patch.clip_mesh(frame, &piece, origin)
                };
                let Some(mesh) = mesh else { continue; };
                let Some(bounds) = mesh.compute_aabb() else { continue; };
                draws.push((
                    PreparedPlanarMesh { mesh: assets.meshes.add(mesh), material: paint.material.clone() },
                    bounds,
                ));
            }
            if draws.is_empty() {
                continue;
            }
            let mut entity = commands.spawn_session_scoped(room_scope, (
                Transform::from_translation(origin),
                Visibility::Inherited,
                RoomVisual,
                PiecePaint { depth: origin.z, patches: paints.clone() },
                DebrisMotion::from_fracture(fracture, piece.key, pos,
                    (area * frame.size().element_product()).sqrt() * 0.29),
                FractureVisual(RoomWrite { room, tick: fracture.tick }),
            ));
            if draws.len() == 1 {
                entity.insert(draws.pop().unwrap());
            } else {
                let parent = entity.id();
                for (mesh, bounds) in draws {
                    commands.spawn_session_scoped(room_scope, (mesh, bounds, RoomVisual, ChildOf(parent)));
                }
            }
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
        FractureSource::Prop(_) | FractureSource::Synthetic => None,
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
        Entity, &DebrisMotion, &PiecePaint, &mut Transform,
    ), Changed<DebrisMotion>>,
) {
    use bevy::color::Alpha;
    for (entity, pose, paint, mut transform) in &mut pieces {
        let Some(room) = live_rooms.of(entity) else { continue };
        transform.translation = world_to_bevy(&room.0, pose.pos, paint.depth);
        transform.rotation = Quat::from_rotation_z(-pose.angle);
        for patch in paint.patches.iter() {
            let color = patch.color.with_alpha(patch.color.alpha() * pose.opacity());
            if materials.get(&patch.material).is_some_and(|material| material.color != color) {
                if let Some(mut material) = materials.get_mut(&patch.material) {
                    material.color = color;
                }
            }
        }
    }
}
