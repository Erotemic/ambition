//! Draw the damage shown by a source at its current health.

use ambition_sprite_fx::source_frame::SourcePatch;
use super::sprite_frame::PreparedSpriteFrame;
use super::planar_mesh::PreparedPlanarMesh;
use super::primitives::{FeatureVisual, GeneratedDamage};
use ambition_entity_catalog::placements::{FractureProgress, FractureStyle};
use ambition_platformer2d_physics_debris::partition::partition_rect;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRooms, RoomVisual, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::governing_rules::RulesOf;
use ambition_sim_view::{DynamicFeatureFact, FeatureViewIndex};
use ambition_vfx::fracture_material::FractureMaterials;
use ambition_vfx::fracture_pattern::{
    FracturePattern, PROGRESSIVE_PIECES, PiecePolygon, depleted_count, sort_by_height, source_seed,
};
use bevy::camera::primitives::MeshAabb;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::sprite_render::ColorMaterial;
use std::collections::BTreeMap;

#[derive(Component)]
#[require(GeneratedDamage)]
pub(super) struct DamageAppearance {
    progress: FractureProgress,
    style: Option<FractureStyle>,
    look: Option<String>,
    seed: u64,
    nominal: Vec2,
    plan: Option<Vec<PiecePolygon>>,
    drawn: Option<DrawnDamage>,
}

#[derive(PartialEq)]
struct DamageBinding {
    hp: i32,
    max_hp: i32,
    crack_origin: Option<Vec2>,
    image: AssetId<Image>,
    atlas: Option<(AssetId<TextureAtlasLayout>, usize)>,
    rect: Option<Rect>,
    size: Option<Vec2>,
    flip: (bool, bool),
    anchor: Vec2,
}

struct DrawnDamage {
    entity: Entity,
    binding: DamageBinding,
    material: Handle<ColorMaterial>,
}

impl DamageAppearance {
    pub(super) fn new(fact: &DynamicFeatureFact) -> Self {
        let look = fact.sheet.as_ref().map(|sheet| sheet.look().to_owned());
        let seed = fact.object.as_ref().map_or(0, |object| source_seed(object, look.as_deref()));
        let nominal = match &fact.sheet {
            Some(ambition_sim_view::FeatureSheet::Prop(appearance)) => Vec2::from_array(appearance.size),
            _ => fact.size,
        };
        Self {
            progress: fact.fracture_progress, style: fact.fracture_style, look, seed, nominal,
            plan: None, drawn: None,
        }
    }

    pub(super) fn plan(&self) -> Option<&[PiecePolygon]> {
        self.plan.as_deref()
    }

    pub(super) fn hides_intact_sprite(&self) -> bool {
        self.progress == FractureProgress::Depletion && self.drawn.is_some()
    }
}

pub(super) fn progressive_plan(
    pattern: Option<&FracturePattern>, style: FractureStyle, nominal: Vec2, seed: u64,
    (flip_x, flip_y): (bool, bool),
) -> Vec<PiecePolygon> {
    let authored = if style == FractureStyle::AuthoredCuts {
        pattern.and_then(|pattern| pattern.pieces(flip_x, flip_y))
    } else {
        None
    };
    let mut pieces = authored.unwrap_or_else(|| partition_rect(nominal, PROGRESSIVE_PIECES, seed));
    sort_by_height(&mut pieces);
    pieces
}

fn internal_edges(pieces: &[PiecePolygon]) -> impl Iterator<Item = (Vec2, Vec2)> {
    let mut edges = BTreeMap::new();
    for piece in pieces {
        for (&a, &b) in piece.boundary.iter().zip(piece.boundary.iter().cycle().skip(1)) {
            let outer = (a.x == b.x && (a.x == 0.0 || a.x == 1.0))
                || (a.y == b.y && (a.y == 0.0 || a.y == 1.0));
            if outer {
                continue;
            }
            let key = |point: Vec2| (point * 8192.0).round().as_ivec2().to_array();
            let (start, end) = (key(a), key(b));
            edges.entry((start.min(end), start.max(end))).or_insert((a, b));
        }
    }
    edges.into_values()
}

fn crack_strips(pieces: &[PiecePolygon], size: Vec2, hp: i32, max_hp: i32, contact: Vec2) -> Vec<[Vec2; 4]> {
    let mut seams: Vec<_> = internal_edges(pieces).collect();
    let mut ordered = Vec::with_capacity(seams.len());
    let mut tips = vec![contact * size];
    let mut connected = false;
    while !seams.is_empty() {
        let distance = |(a, b): (Vec2, Vec2)| {
            let (a, b) = (a * size, b * size);
            let segment = b - a;
            tips.iter().map(|&tip| {
                let t = ((tip - a).dot(segment) / segment.length_squared().max(1e-8)).clamp(0.0, 1.0);
                tip.distance_squared(a + segment * t)
            }).fold(f32::INFINITY, f32::min)
        };
        let index = seams.iter().enumerate().min_by(|(_, a), (_, b)| distance(**a).total_cmp(&distance(**b)))
            .map_or(0, |(index, _)| index);
        let (a, b) = seams.remove(index);
        if !connected {
            tips.clear();
            connected = true;
        }
        tips.extend([a * size, b * size]);
        ordered.push((a, b));
    }
    let damage = i64::from(max_hp - hp.clamp(0, max_hp));
    let visible = (ordered.len() as i64 * damage + i64::from(max_hp) - 1) / i64::from(max_hp);
    ordered.into_iter().take(visible as usize).map(|(a, b)| {
        let direction = ((b - a) * size).normalize_or_zero();
        let normal = Vec2::new(-direction.y, direction.x) * 0.65 / size;
        [a - normal, b - normal, b + normal, a + normal]
            .map(|point| point.clamp(Vec2::ZERO, Vec2::ONE))
    }).collect()
}

fn damage_color(progress: FractureProgress, tint: Color) -> Color {
    if progress == FractureProgress::Cracks {
        let rgba = tint.to_srgba();
        Color::srgba(rgba.red * 0.23, rgba.green * 0.20, rgba.blue * 0.19, rgba.alpha * 0.82)
    } else {
        tint
    }
}

pub(super) fn sync_damage_meshes(
    mut commands: Commands,
    scope: Option<Res<ActiveSessionScope>>,
    rooms: LiveRooms,
    geometry: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    profiles: RulesOf<FractureMaterials>,
    index: Option<Res<FeatureViewIndex>>,
    mut sources: Query<(
        Entity, &FeatureVisual,
        (Option<&PreparedSpriteFrame>, Option<&Sprite>, Option<&Anchor>, Has<super::actors::SpriteOriginalState>),
        &GlobalTransform, &mut Visibility, &mut DamageAppearance,
    ), Or<(With<PreparedSpriteFrame>, With<Sprite>)>>,
    images: Res<Assets<Image>>,
    atlases: Res<Assets<TextureAtlasLayout>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let (Some(scope), Some(index)) = (SessionSpawnScope::for_optional_active_session(scope.as_deref()), index) else {
        return;
    };
    for (entity, source, art, global, mut visibility, mut damage) in &mut sources {
        let room = rooms.of(entity);
        let Some(view) = index.get_in(&source.id, room) else { continue };
        if !view.visible || view.hp_max <= 0 || view.hp_current >= view.hp_max {
            if let Some(draw) = damage.drawn.take() {
                commands.entity(draw.entity).try_despawn();
            }
            damage.plan = None;
            continue;
        }
        let Some((sprite, anchor)) = PreparedSpriteFrame::select(art.0, art.1, art.2, art.3)
        else { continue; };
        let anchor = anchor.copied().unwrap_or(Anchor::CENTER);
        let binding = DamageBinding {
            hp: view.hp_current, max_hp: view.hp_max, crack_origin: view.crack_origin,
            image: sprite.image.id(), atlas: sprite.texture_atlas.as_ref().map(|atlas| (atlas.layout.id(), atlas.index)),
            rect: sprite.rect, size: sprite.custom_size, flip: (sprite.flip_x, sprite.flip_y), anchor: anchor.0,
        };
        if let Some(draw) = damage.drawn.as_ref().filter(|draw| draw.binding == binding) {
            let color = damage_color(damage.progress, sprite.color);
            if materials.get(&draw.material).is_some_and(|material| material.color != color) {
                if let Some(mut material) = materials.get_mut(&draw.material) {
                    material.color = color;
                }
            }
            if damage.hides_intact_sprite() {
                visibility.set_if_neq(Visibility::Hidden);
            }
            continue;
        }
        if let Some(draw) = damage.drawn.take() {
            commands.entity(draw.entity).try_despawn();
        }
        let Some(patch) = SourcePatch::from_sprite(sprite, anchor, &GlobalTransform::IDENTITY, &atlases, &images) else { continue };
        let catalog = profiles.in_live_room(room);
        let style = damage.style.or_else(|| catalog?.style_for_look(damage.look.as_deref())).unwrap_or_default();
        if damage.plan.is_none() {
            damage.plan = Some(progressive_plan(
                catalog.and_then(|catalog| catalog.pattern_for_look(damage.look.as_deref())),
                style, damage.nominal, damage.seed, patch.flips(),
            ));
        }
        let plan = damage.plan.as_deref().unwrap_or_default();
        let mesh = match damage.progress {
            FractureProgress::Cracks => {
                let contact = view.crack_origin.and_then(|point| {
                    let room = geometry.of(entity)?;
                    let at = ambition_platformer2d_core::config::world_to_bevy(&room.0, point, global.translation().z);
                    let local = global.affine().inverse().transform_point3(at);
                    local.is_finite().then(|| patch.frame.coordinates(local).clamp(Vec2::ZERO, Vec2::ONE))
                }).unwrap_or(Vec2::splat(0.5));
                let strips = crack_strips(plan, patch.frame.size(), view.hp_current, view.hp_max, contact);
                patch.mesh_of(strips.iter().map(|strip| strip.as_slice()), Vec3::ZERO)
            }
            FractureProgress::Depletion => {
                let removed = depleted_count(plan.len(), view.hp_current, view.hp_max);
                if removed == 0 {
                    continue;
                }
                patch.mesh_of(plan[removed..].iter().map(|piece| piece.boundary.as_slice()), Vec3::ZERO)
            }
            FractureProgress::None => continue,
        };
        let Some(bounds) = mesh.compute_aabb() else { continue };
        let mut material = patch.material();
        material.color = damage_color(damage.progress, material.color);
        let material = materials.add(material);
        let overlay = commands.spawn_session_scoped(scope.in_room(room), (
            Name::new("Prop damage"),
            ChildOf(entity),
            RoomVisual,
            Visibility::Visible,
            Transform::from_xyz(0.0, 0.0, 0.002),
            PreparedPlanarMesh { mesh: meshes.add(mesh), material: material.clone() },
            bounds,
        )).id();
        damage.drawn = Some(DrawnDamage { entity: overlay, binding, material });
        if damage.hides_intact_sprite() {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
