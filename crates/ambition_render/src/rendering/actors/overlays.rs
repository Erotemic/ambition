//! Post-sync visual overlays / dev sprite overrides: hide-sprites & placeholder
//! art toggles.

use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;

use crate::rendering::primitives::{feature_color, FeatureVisual, PlayerVisual};
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_sim_view::FeatureViewIndex;

/// When `DeveloperTools::hide_sprites` is on, force every `Sprite` entity to
/// `Hidden` so only gizmo outlines show. This includes prepared sprites with
/// no plane binding. When it turns off, restore visibility once.
/// Writing `Inherited` every
/// frame would undo legitimate `Hidden` writes from other systems (collected
/// pickups, the morph ball, a morphed player) and make them flicker. UI uses
/// `Node`/`ImageNode`, not `Sprite`, so HUD and menus are unaffected.
pub fn apply_hide_sprites_override(
    developer_tools: Res<ambition_dev_tools::dev_tools::DeveloperTools>,
    mut prev_active: Local<bool>,
    mut sprites: Query<&mut Visibility, Or<(With<Sprite>, With<super::super::PreparedSpriteFrame>)>>,
) {
    let active = effective_hide_sprites(&developer_tools);
    if active {
        for mut vis in sprites.iter_mut() {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    } else if *prev_active {
        for mut vis in sprites.iter_mut() {
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
            }
        }
    }
    *prev_active = active;
}

/// Run condition of [`apply_hide_sprites_override`]: the override is on, or
/// was on last frame (the frame that shows the sprites again).
pub fn hide_sprites_is_on_or_was(
    developer_tools: Res<ambition_dev_tools::dev_tools::DeveloperTools>,
    mut was: Local<bool>,
) -> bool {
    let now = effective_hide_sprites(&developer_tools);
    let run = now || *was;
    *was = now;
    run
}

fn effective_hide_sprites(developer_tools: &ambition_dev_tools::dev_tools::DeveloperTools) -> bool {
    // Placeholder art is a visible debug-art mode. If a persisted or
    // inspector state has both flags on, keep placeholders visible.
    developer_tools.hide_sprites && !developer_tools.placeholder_sprites
}

/// Cached sprite state from before placeholder mode, so turning
/// `placeholder_sprites` off can restore the textured sprite. Stored the first
/// time a sprite becomes a coloured rectangle.
#[derive(Component, Clone)]
pub struct SpriteOriginalState {
    pub image: Handle<Image>,
    pub atlas: Option<bevy::image::TextureAtlas>,
    pub color: Color,
    pub custom_size: Option<BVec2>,
    pub image_mode: bevy::sprite::SpriteImageMode,
}

/// When `DeveloperTools::placeholder_sprites` is on, replace every textured
/// sprite with a coloured rectangle of the collision/debug size. When it
/// turns off, restore the original texture, atlas, tint, size, and image mode.
///
/// The colour comes from a per-entity marker (`FeatureVisual`, `PlayerVisual`,
/// boss, projectile) so similar entities group visually. Entities with no
/// known marker keep their sprite colour.
/// Run condition of [`apply_placeholder_sprites_override`]: placeholders are
/// on, or a sprite still keeps its original to be given back.
pub fn placeholders_are_on_or_kept(
    developer_tools: Res<ambition_dev_tools::dev_tools::DeveloperTools>,
    kept: Query<(), With<SpriteOriginalState>>,
) -> bool {
    developer_tools.placeholder_sprites || !kept.is_empty()
}

pub fn apply_placeholder_sprites_override(
    mut commands: Commands,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    developer_tools: Res<ambition_dev_tools::dev_tools::DeveloperTools>,
    feature_views: Res<FeatureViewIndex>,
    projectile_visuals: Res<ambition_projectiles::ProjectileVisualCatalog>,
    mut sprites: Query<(
        Entity,
        &mut Sprite,
        Option<&SpriteOriginalState>,
        Option<&FeatureVisual>,
        Option<&PlayerVisual>,
        Option<&ambition_sim_view::BodyPoseView>,
        Option<&ambition_projectiles::ProjectileVisualId>,
    )>,
) {
    if developer_tools.placeholder_sprites {
        for (entity, mut sprite, original, feature, player, player_pose, proj_id) in &mut sprites {
            // Record the original state once, to restore on toggle-off.
            if original.is_none() {
                // `try_insert`: `despawn_dead_dynamic_feature_visuals` can despawn
                // the target before this deferred write lands. Covered by
                // `deferred_write_safety::production_passes`.
                commands.entity(entity).try_insert(SpriteOriginalState {
                    image: sprite.image.clone(),
                    atlas: sprite.texture_atlas.clone(),
                    color: sprite.color,
                    custom_size: sprite.custom_size,
                    image_mode: sprite.image_mode.clone(),
                });
            }
            let feature_view = feature.and_then(|fv| feature_views.get_in(&fv.id, rooms.of(entity)));
            // Projectiles read their placeholder color from their visual id's
            // authored debug tint, resolved through the content-owned catalog.
            let proj_tint = proj_id.map(|id| projectile_visuals.debug_tint(id.as_str()));
            let placeholder_color = pick_placeholder_color(
                feature_view.map(|v| (v.kind, v.fighting)),
                player.is_some(),
                proj_tint,
            );
            // Drop the texture and atlas so the sprite is a flat rectangle. Size
            // feature placeholders to their gameplay AABB, not their render
            // bounds, so placeholder mode also shows collision size.
            if sprite.image != Handle::default() {
                sprite.image = Handle::default();
            }
            if sprite.texture_atlas.is_some() {
                sprite.texture_atlas = None;
            }
            sprite.image_mode = bevy::sprite::SpriteImageMode::Auto;
            if let Some(view) = feature_view {
                sprite.custom_size = Some(BVec2::new(view.size.x, view.size.y));
            } else if let Some(pose) = player_pose {
                sprite.custom_size = Some(BVec2::new(pose.size.x, pose.size.y));
            }
            sprite.color = placeholder_color;
        }
    } else {
        // Restore any cached originals.
        for (entity, mut sprite, original, _, _, _, _) in &mut sprites {
            if let Some(orig) = original {
                if sprite.image != orig.image {
                    sprite.image = orig.image.clone();
                }
                if sprite.texture_atlas != orig.atlas {
                    sprite.texture_atlas = orig.atlas.clone();
                }
                sprite.color = orig.color;
                sprite.custom_size = orig.custom_size;
                sprite.image_mode = orig.image_mode.clone();
                commands.entity(entity).try_remove::<SpriteOriginalState>();
            }
        }
    }
}

fn pick_placeholder_color(
    feature: Option<(FeatureVisualKind, bool)>,
    is_player: bool,
    proj_tint: Option<[f32; 4]>,
) -> Color {
    if is_player {
        return Color::srgba(0.55, 0.85, 1.00, 1.0);
    }
    // Projectiles use their visual id's authored debug tint (glider,
    // fireball, apple each distinct), not who fired them.
    if let Some([r, g, b, a]) = proj_tint {
        return Color::srgba(r, g, b, a);
    }
    match feature {
        Some((kind, fighting)) => feature_color(kind, fighting, false),
        None => Color::srgba(0.70, 0.70, 0.72, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::effective_hide_sprites;
    use ambition_dev_tools::dev_tools::{DebugArtMode, DeveloperTools};

    #[test]
    fn placeholder_art_wins_over_stale_hide_flag() {
        let mut tools = DeveloperTools::default();
        tools.apply_debug_art_mode(DebugArtMode::Hidden);
        assert!(effective_hide_sprites(&tools));

        tools.hide_sprites = true;
        tools.placeholder_sprites = true;
        assert!(!effective_hide_sprites(&tools));
    }
}
