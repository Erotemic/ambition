//! Bind fractured sprite samples to the shared planar draw path.

#[cfg(test)]
mod tests;

use super::features::FractureSpriteOwner;
use super::fracture_damage::{DamageAppearance, progressive_plan, sync_damage_meshes};
use super::fragment_source::{SourceFrame, SourcePatch};
use super::planar_mesh::{PlanarUnitQuad, PreparedPlanarMesh};
use super::primitives::{FeatureVisual, PropVisual, feature_z};
use std::collections::{BTreeMap, VecDeque};
use ambition_platformer2d_core::config::{bevy_size_to_world, world_to_bevy};
use ambition_platformer2d_core::{AabbExt, RoomGeometry, a_message_waits};
use ambition_platformer2d_physics_debris::motion::{
    DebrisMotion, DebrisMotionSet, install_debris_motion,
};
use ambition_platformer2d_physics_debris::partition::partition_rect;
use ambition_platformer2d_physics_debris::recipe::debris_recipe;
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::gravity::GravityCtx;
use ambition_persistence::settings::ResolvedVisualQuality;
use ambition_entity_catalog::placements::FractureProgress;
use ambition_vfx::fracture_pattern::depleted_count;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, LiveRoomOf, RoomVisual, RoomWrite, SessionScopedEntity, SessionSpawnScope,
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
use ambition_vfx::vfx::{DebrisBurstMessage, Fracture, FractureSource, FractureStyle, FractureVisual, VfxInRoom, VfxMessage};
use bevy::camera::primitives::MeshAabb;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::sprite_render::{AlphaMode2d, ColorMaterial};

#[cfg(test)]
const PIECES_PER_BURST: usize = 6;
const MAX_PATCHES: usize = 4;

/// Install textured fracture for room visuals.
pub struct FracturePresentationPlugin;

impl Plugin for FracturePresentationPlugin {
    fn build(&self, app: &mut App) {
        install_debris_motion(app);
        app.init_resource::<PhysicsSandboxSettings>();
        app.init_resource::<PlanarUnitQuad>();
        app.add_message::<DebrisBurstMessage>();
        app.add_systems(
            Update,
            spawn_pieces
                .after(DebrisMotionSet)
                .after(ambition_sim_view::FrameViewSync)
                .before(Platformer2dSimulationPhase::PresentationVisualSync)
                .run_if(a_message_waits::<VfxInRoom>
                    .or_else(a_message_waits::<DebrisBurstMessage>)
                    .or_else(any_with_component::<DebrisMotion>))
                .run_if(session_world_exists),
        );
        app.add_systems(Update, sync_pieces.after(spawn_pieces).run_if(any_with_component::<PiecePaint>));
        app.add_systems(Update, sync_damage_meshes
            .after(Platformer2dSimulationPhase::PresentationVisualSync)
            .run_if(any_with_component::<DamageAppearance>));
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
    patches: Box<[PatchPaint]>,
}

type SourceSprites<'w, 's> = Query<'w, 's, (
    Entity,
    Option<&'static FeatureVisual>,
    Option<&'static FractureSpriteOwner>,
    Option<&'static PropVisual>,
    Option<&'static DamageAppearance>,
    &'static Sprite,
    Option<&'static Anchor>,
    Option<&'static CharacterAnimator>,
    &'static GlobalTransform,
    &'static Visibility,
    Option<&'static SessionScopedEntity>,
), Or<(With<FeatureVisual>, With<PropVisual>)>>;

struct DebrisBudget {
    living: usize,
    new: usize,
    burst: usize,
}

impl DebrisBudget {
    fn from_quality(quality: Option<&ResolvedVisualQuality>) -> Self {
        let cap = quality.map_or(256, |quality| quality.budget.particles.max_particles as usize);
        let scale = quality.map_or(0.75, |quality| quality.budget.particles.spawn_rate_scale);
        let living = ((scale * 84.0).round() as usize).clamp(12, 84).min(cap);
        let burst = ((scale * 8.0).round() as usize).clamp(2, 8).min(living);
        Self { living, new: (burst * 4).min(living), burst }
    }
}

enum DebrisRequest<'a> {
    Cut(&'a Fracture),
    Chips(&'a DebrisBurstMessage),
}

fn room_bursts<'a>(
    events: impl Iterator<Item = &'a VfxInRoom>,
    cues: impl Iterator<Item = &'a DebrisBurstMessage>,
    geometry: &LiveRoomOf<RoomGeometry>,
    max_new: usize,
) -> Vec<(LiveRoomInstance, DebrisRequest<'a>)> {
    let cuts = events.filter_map(|event| {
        let VfxMessage::Fracture(fracture) = &event.vfx else { return None; };
        let harvest = matches!(&fracture.source, FractureSource::Breakable(impact)
            if impact.progress == FractureProgress::Depletion);
        ((fracture.breaks_apart() || harvest)
            && fracture.style != FractureStyle::ParticlesOnly)
            .then_some((event.room?, DebrisRequest::Cut(fracture)))
    });
    let chips = cues.filter_map(|cue| Some((cue.room?, DebrisRequest::Chips(cue))));
    let mut rooms = BTreeMap::<_, VecDeque<_>>::new();
    for (room, request) in cuts.chain(chips) {
        if geometry.in_room(room).is_none() {
            continue;
        }
        let queue = rooms.entry(room).or_default();
        if queue.len() < max_new {
            queue.push_back(request);
        }
    }
    let mut ordered = Vec::with_capacity(max_new);
    while !rooms.is_empty() && ordered.len() < max_new {
        for (&room, queue) in &mut rooms {
            if let Some(request) = queue.pop_front() {
                ordered.push((room, request));
                if ordered.len() == max_new {
                    break;
                }
            }
        }
        rooms.retain(|_, queue| !queue.is_empty());
    }
    ordered
}

fn spawn_pieces(
    mut commands: Commands,
    mut events: MessageReader<VfxInRoom>,
    mut cues: MessageReader<DebrisBurstMessage>,
    live_rooms: LiveRoomOf<RoomGeometry>,
    settings: Res<PhysicsSandboxSettings>,
    profiles: RulesOf<FractureMaterials>,
    active: Option<Res<ActiveSessionScope>>,
    mut assets: MeshAssets,
    images: SourceImages,
    sprites: SourceSprites,
    live_pieces: Query<(Entity, &DebrisMotion)>,
    quality: Option<Res<ResolvedVisualQuality>>,
    gravity: GravityCtx,
    quad: Res<PlanarUnitQuad>,
    sources: Option<Res<ambition_sim_view::DynamicFeatureViews>>,
) {
    let Some(scope) = SessionSpawnScope::for_optional_active_session(active.as_deref()) else {
        events.clear();
        cues.clear();
        return;
    };
    if !settings.debris_enabled {
        events.clear();
        cues.clear();
        for (entity, _) in &live_pieces {
            commands.entity(entity).despawn();
        }
        return;
    }
    let budget = DebrisBudget::from_quality(quality.as_deref());
    let alive = live_pieces.iter().count();
    if alive > budget.living {
        let mut oldest: Vec<_> = live_pieces.iter().collect();
        oldest.sort_by(|(a, pa), (b, pb)| pa.remaining.total_cmp(&pb.remaining).then(a.cmp(b)));
        for (entity, _) in oldest.into_iter().take(alive - budget.living) {
            commands.entity(entity).despawn();
        }
    }
    let mut available = budget.new.min(budget.living.saturating_sub(alive));
    if available == 0 {
        events.clear();
        cues.clear();
        return;
    }
    for (room, request) in room_bursts(events.read(), cues.read(), &live_rooms, available) {
        let limit = available.min(budget.burst);
        if limit == 0 {
            break;
        }
        let Some(geometry) = live_rooms.in_room(room) else { continue };
        let room_scope = scope.in_room(Some(room));
        let fracture = match request {
            DebrisRequest::Cut(fracture) => fracture,
            DebrisRequest::Chips(cue) => {
                available -= spawn_generic_chips(
                    &mut commands, &mut assets, &quad, geometry, room, room_scope, cue,
                    gravity.dir_at(Some(room), cue.pos), limit, *settings,
                );
                continue;
            }
        };
        let mut patches = Vec::new();
        let mut retained_plan = None;
        match &fracture.source {
            FractureSource::Breakable(source) if scope.id() != source.session => continue,
            FractureSource::Breakable(_) | FractureSource::Prop(_) => {
                for (entity, visual, object, prop, damage, sprite, anchor, animator, transform, visible, owner) in &sprites {
                    let is_source = match &fracture.source {
                        FractureSource::Breakable(source) => visual.is_some_and(|visual| visual.id == source.feature)
                            && object.is_some_and(|object| object.0 == source.object),
                        FractureSource::Prop(id) => prop.is_some_and(|prop| prop.id == *id),
                        FractureSource::Synthetic => unreachable!(),
                    };
                    if !is_source || (*visible == Visibility::Hidden
                        && !damage.is_some_and(DamageAppearance::hides_intact_sprite))
                        || owner.map(|owner| owner.0) != scope.id()
                        || live_rooms.room_of(entity) != Some(room)
                    {
                        continue;
                    }
                    let Some(patch) = SourcePatch::from_sprite(sprite, anchor.copied().unwrap_or(Anchor::CENTER),
                        transform, &images.layouts, &images.images) else { continue; };
                    let idle_frame = animator.filter(|animator| animator.current == CharacterAnim::Idle)
                        .and_then(|animator| u16::try_from(animator.frame).ok());
                    retained_plan = damage.and_then(DamageAppearance::plan);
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
            let exists = match &fracture.source {
                FractureSource::Breakable(source) => sources.as_ref().is_some_and(|sources| {
                    sources.0.iter().any(|fact| fact.room == Some(room) && fact.id == source.feature
                        && fact.object.as_ref() == Some(&source.object))
                }),
                _ => true,
            };
            if exists {
                patches.extend(sample_fallback(fracture, geometry, &images));
            }
        }
        if patches.is_empty() {
            continue;
        }
        patches.sort_by(|(a, _), (b, _)| a.point(Vec2::ZERO).z.total_cmp(&b.point(Vec2::ZERO).z));
        let (first_patch, idle_frame) = &patches[0];
        let frame = SourceFrame::around(&patches);
        let (flip_x, flip_y) = first_patch.flips();
        if fracture.style == FractureStyle::AuthoredPresentation && fracture.breaks_apart() {
            let authored = spawn_authored_pieces(
                &mut commands, &mut assets, &images, geometry, room, room_scope,
                fracture, first_patch, (flip_x, flip_y), limit,
            );
            if authored > 0 {
                available -= authored;
                continue;
            }
        }
        let pattern = profiles.in_live_room(Some(room))
            .and_then(|profiles| profiles.pattern_for_look(fracture.look.as_deref()));
        let progressive = match &fracture.source {
            FractureSource::Breakable(source) if !source.progress.is_none() => Some(source),
            _ => None,
        };
        let pieces = if let Some(source) = progressive {
            let nominal = source.appearance.as_ref().map_or_else(
                || fracture.bounds.half_size() * 2.0,
                |appearance| Vec2::from_array(appearance.size),
            );
            let plan = retained_plan.map(|pieces| pieces.to_vec()).unwrap_or_else(|| {
                progressive_plan(pattern, fracture.style, nominal, fracture.pattern_seed, (flip_x, flip_y))
            });
            if source.progress == FractureProgress::Depletion {
                let old = depleted_count(plan.len(), source.old_hp, source.max_hp);
                let new = depleted_count(plan.len(), source.new_hp, source.max_hp);
                plan.into_iter().skip(old).take(new.saturating_sub(old)).collect()
            } else {
                plan
            }
        } else {
            match fracture.style {
                FractureStyle::AuthoredCuts => pattern.and_then(|pattern| pattern.pieces(flip_x, flip_y)),
                _ => None,
            }.unwrap_or_else(|| partition_rect(frame.size(), limit, fracture.pattern_seed))
        };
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
        for (piece, area) in ranked.into_iter().take(limit) {
            let origin = frame.point(piece.centroid);
            let pos = bevy_size_to_world(geometry.0.size, origin.truncate());
            let mut draws = Vec::new();
            let mut paints = Vec::new();
            for (patch, _) in &patches {
                let mesh = if patches.len() == 1 {
                    Some(patch.mesh_at(&piece.boundary, origin))
                } else {
                    patch.clip_mesh(frame, &piece, origin)
                };
                let Some(mesh) = mesh else { continue; };
                let Some(bounds) = mesh.compute_aabb() else { continue; };
                let material = patch.material();
                let paint = PatchPaint {
                    color: material.color,
                    material: assets.materials.add(material),
                };
                draws.push((
                    PreparedPlanarMesh { mesh: assets.meshes.add(mesh), material: paint.material.clone() },
                    bounds,
                ));
                paints.push(paint);
            }
            if draws.is_empty() {
                continue;
            }
            let mut entity = commands.spawn_session_scoped(room_scope, (
                Transform::from_translation(origin),
                Visibility::Inherited,
                RoomVisual,
                PiecePaint { depth: origin.z, patches: paints.into() },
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

fn spawn_authored_pieces(
    commands: &mut Commands, assets: &mut MeshAssets, images: &SourceImages,
    geometry: &RoomGeometry, room: LiveRoomInstance, scope: SessionSpawnScope,
    fracture: &Fracture, source: &SourcePatch, (flip_x, flip_y): (bool, bool), limit: usize,
) -> usize {
    let Some(asset) = fracture.look.as_deref()
        .and_then(|look| images.assets.as_ref()?.characters.prop_asset_for_kind(look))
    else { return 0; };
    let Some(row) = asset.spec.clip_slot(["fracture"]) else { return 0; };
    let depth = source.point(Vec2::splat(0.5)).z;
    let color = source.material().color;
    let mut drawn = 0;
    for index in 0..limit.min(asset.spec.frame_count_at(row)) {
        let Some(page) = asset.pages.get(asset.spec.page_of_at(row, index) as usize) else { continue; };
        let trim = asset.spec.frame_trim_at(row, index);
        let frame_size = trim.trimmed.as_vec2();
        let mut pivot = (trim.offset.as_vec2() + frame_size * 0.5) / trim.logical.as_vec2() - Vec2::splat(0.5);
        pivot *= Vec2::new(if flip_x { -1.0 } else { 1.0 }, if flip_y { -1.0 } else { 1.0 });
        let world_size = fracture.bounds.half_size() * 2.0;
        let size = frame_size / trim.logical.as_vec2() * world_size;
        let pos = fracture.bounds.center() + pivot * world_size;
        let origin = world_to_bevy(&geometry.0, pos, depth);
        let transform = Transform::from_translation(origin);
        let sprite = Sprite {
            image: page.texture.clone(),
            texture_atlas: Some(TextureAtlas {
                layout: page.layout.clone(),
                index: asset.spec.flat_index_at(row, index),
            }),
            color,
            custom_size: Some(size),
            flip_x,
            flip_y,
            ..Default::default()
        };
        let Some(patch) = SourcePatch::from_sprite(
            &sprite, Anchor::CENTER, &GlobalTransform::from(transform), &images.layouts, &images.images,
        ) else { continue; };
        let mesh = patch.mesh_at(&[Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y], origin);
        let Some(bounds) = mesh.compute_aabb() else { continue; };
        let material = assets.materials.add(patch.material());
        commands.spawn_session_scoped(scope, (
            PreparedPlanarMesh { mesh: assets.meshes.add(mesh), material: material.clone() },
            bounds,
            transform,
            Visibility::Inherited,
            RoomVisual,
            PiecePaint { depth, patches: [PatchPaint { color, material }].into() },
            DebrisMotion::from_fracture(fracture, index, pos, size.element_product().sqrt() * 0.29),
            FractureVisual(RoomWrite { room, tick: fracture.tick }),
        ));
        drawn += 1;
    }
    drawn
}

fn spawn_generic_chips(
    commands: &mut Commands, assets: &mut MeshAssets, quad: &PlanarUnitQuad,
    geometry: &RoomGeometry, room: LiveRoomInstance, scope: SessionSpawnScope,
    cue: &DebrisBurstMessage, down: Vec2, limit: usize, settings: PhysicsSandboxSettings,
) -> usize {
    if !cue.pos.is_finite() {
        return 0;
    }
    let recipe = debris_recipe(cue.cue);
    let count = recipe.count.min(limit);
    let depth = feature_z(FeatureVisualKind::Breakable) - 0.2;
    let position = world_to_bevy(&geometry.0, cue.pos, depth);
    for index in 0..count {
        let material = assets.materials.add(ColorMaterial {
            color: recipe.color, alpha_mode: AlphaMode2d::Blend, ..Default::default()
        });
        let chip = recipe.chip(index, count, cue.pos, down, settings.default_lifetime);
        commands.spawn_session_scoped(scope, (
            quad.prepare(material.clone()),
            Transform::from_translation(position).with_scale(chip.size.extend(1.0)),
            RoomVisual,
            PiecePaint { depth, patches: [PatchPaint { color: recipe.color, material }].into() },
            DebrisMotion::from_chip(cue.pos, &chip),
            FractureVisual(RoomWrite { room, tick: cue.tick }),
        ));
    }
    count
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
