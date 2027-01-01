//! Per-frame actor sprite and animation presentation.

use ambition_platformer2d_core as ae;
use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::primitives::{
    feature_color, feature_z_in_plane, switch_on_color, FeatureVisual, PlayerSpriteBaseline, PlayerVisual,
    PropVisual,
};
use super::sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};
use ambition_asset_manager::image_stages::{AppGpuPreparedImages, RenderWorldPresent};
use ambition_persistence::settings::TextureResolutionScale;
use ambition_platformer2d_core::config::{world_to_bevy, WORLD_Z_PLAYER};
use ambition_platformer2d_shared_tangle::feature_kind::{BoundFeatureKind, FeatureVisualKind};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_platformer2d_shared_tangle::markers::{PlayerEntity, PrimaryPlayer};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sim_view::{FeatureViewIndex, OrderBlock};
use ambition_sprite_sheet::character::{
    build_character_presentation_with_render_size, feet_anchor_for_render_size,
    CharacterAnimator,
};
use ambition_sprite_sheet::game_assets::{self, EntitySprite, GameAssets};

/// The one answer to "what quad does this sheet draw with, and where is it anchored".
///
/// The actor road and the player road both use this rule. Both feed
/// `CharacterAnimator`, and `apply_character_frame` writes its basis back over
/// `custom_size` and `Anchor` every frame, so two different rules would fight.
///
/// Test the three cases in this order:
/// - An authored quad with an authored offset: the sheet publishes where its art goes
///   per pose. The quad is centred and the offset does the shift. A static feet anchor
///   on top would count the shift twice. That anchor also comes from the idle frame,
///   which is wrong for a body that changes silhouette.
/// - An authored quad with no offset: render at the stored quad, so the sprite does not
///   grow once collision equals the body. Keep the feet anchor.
/// - No authored quad: derive both from the collision box.
pub fn character_render_basis(
    spec: &ambition_sprite_sheet::character::CharacterSheetSpec,
    collision: BVec2,
    authored_render: Option<BVec2>,
    authored_offset: Option<BVec2>,
) -> (BVec2, Anchor) {
    let render = ambition_sprite_sheet::character::sheets::drawn_render_size(spec, collision, authored_render);
    if authored_render.is_some() && authored_offset.is_some() {
        (render, Anchor::CENTER)
    } else {
        (render, feet_anchor_for_render_size(spec, collision, render))
    }
}

/// Build a textured player's presentation from its collision box.
///
/// Returns the sprite and the `PlayerSpriteBaseline` measured from the same box.
/// `sync_visuals` scales the art by `base_size / standing_collision`, so a baseline
/// from a different box would scale every frame. The caller names the box once, so
/// the two cannot disagree.
pub fn player_presentation_for_collision(
    asset: &ambition_sprite_sheet::character::CharacterSpriteAsset,
    collision: BVec2,
    // An argument, not a lookup: each caller must state whether the body has a
    // sheet-authored quad. A clone with no pose yet passes `None`. The quad and
    // offset are both Some or both None (see `pose_view`'s `sheet_authored_body`).
    authored_render: Option<BVec2>,
    authored_offset: Option<BVec2>,
) -> (Sprite, Anchor, CharacterAnimator, PlayerSpriteBaseline) {
    let (render, anchor) =
        character_render_basis(&asset.spec, collision, authored_render, authored_offset);
    let (sprite, anchor, animator) =
        build_character_presentation_with_render_size(asset, render, anchor);
    (
        sprite,
        anchor,
        animator,
        PlayerSpriteBaseline {
            standing_render: render,
            standing_collision: collision,
        },
    )
}

/// Whether a texture finished loading in the main world.
///
/// Asset-server handles use load state so readiness is independent of CPU
/// residency. Directly inserted/procedural handles have no load state, so their
/// presence in `Assets<Image>` is the readiness signal.
pub(crate) fn texture_is_ready(
    asset_server: &AssetServer,
    images: &Assets<Image>,
    handle: &Handle<Image>,
) -> bool {
    match asset_server.get_load_state(handle.id()) {
        Some(_) => asset_server.is_loaded_with_dependencies(handle),
        None => images.contains(handle),
    }
}

/// Whether every image a body drawn from `asset` needs is ready: its part
/// pages when it is drawn from parts alone, else its baked page
/// (`CharacterSpriteAsset::presentation_images`).
fn realization_is_ready(
    asset_server: &AssetServer,
    images: &Assets<Image>,
    gpu: &GpuImageReadiness,
    asset: &ambition_sprite_sheet::character::CharacterSpriteAsset,
) -> bool {
    asset
        .presentation_images()
        .into_iter()
        .all(|handle| texture_is_ready(asset_server, images, handle) && texture_is_prepared(gpu, handle))
}

type GpuImageReadiness<'w> = (Option<Res<'w, RenderWorldPresent>>, Option<Res<'w, AppGpuPreparedImages>>);

fn texture_is_prepared(gpu: &GpuImageReadiness<'_>, image: &Handle<Image>) -> bool {
    let (render_world, prepared) = gpu;
    !RenderWorldPresent::from_option(render_world.as_deref()).is_present()
        || prepared.as_ref().is_some_and(|prepared| prepared.is_prepared(image.id().untyped()))
}

mod animation;
pub mod rigged;
mod boss;
mod sheet_frame;
pub use sheet_frame::{SheetBinding, SheetFramePublication};
#[cfg(feature = "card_view")]
pub(crate) use sheet_frame::SampledSheetFrame;
#[cfg(feature = "portal_render")]
mod limb_seams;
mod overlays;

pub use animation::*;
pub use boss::*;
#[cfg(feature = "portal_render")]
pub use limb_seams::{frame_seams, publish_limb_seams, seam_in_world};
pub use overlays::*;

/// Ensure every simulation-owned player visual has a renderable sprite.
///
/// A player that carries the canonical [`CharacterForm`] identity is owned by
/// [`bind_worn_character_presentation`] (it installs the sheet or a fallback
/// rectangle). Give a bare `PlayerVisual` a prepared rectangle. A bare player
/// has no worn identity.
pub fn ensure_player_visual_sprite(
    mut scene: SheetFramePublication,
    players: Query<
        (Entity, Has<PreparedSpriteFrame>),
        (
            With<PlayerVisual>,
            Without<Sprite>,
            Without<ambition_characters::actor::CharacterForm>,
        ),
    >,
) {
    for (entity, prepared) in &players {
        if prepared {
            scene.restore_plain_binding(entity);
        } else {
            scene.seed_frame(entity, PreparedSpriteFrame::colored(
                Color::srgba(0.18, 0.55, 1.0, 1.0),
                BVec2::ONE,
            ));
        }
    }
}

/// The reusable selected-character presentation binder.
///
/// Observes the canonical simulation-owned [`CharacterForm`] identity on each
/// player body, and the skin it wears over it (a costume), and installs the matching visual configuration — sprite sheet,
/// animation cursor ([`CharacterAnimator`]), feet [`Anchor`], the crouch-squash
/// [`PlayerSpriteBaseline`], and the [`PlayerSpriteCharacter`] marker recording
/// what is currently bound. It:
///
/// * binds when a player first appears (the marker is absent), and
/// * rebinds when the worn identity changes (marker id ≠ worn id), and replaces
///   the prior sheet-derived components instead of adding duplicates.
///
/// There is no per-character branch: every character resolves through the
/// `GameAssets` catalog. The shared animation plugin adds this system, so
/// `ambition_app` and standalone demos use the same path. With no `GameAssets` or
/// no sheet for the id, it installs the colored-rectangle fallback and still
/// marks the identity. [`ensure_player_visual_sprite`] only covers bare
/// `PlayerVisual`s with no identity.
pub fn bind_worn_character_presentation(
    mut commands: Commands,
    mut scene: SheetFramePublication,
    assets: Option<Res<GameAssets>>,
    players: Query<
        (
            Entity,
            &ambition_characters::actor::CharacterForm,
            Option<&ambition_characters::actor::WornSkin>,
            Option<&PlayerSpriteCharacter>,
            Has<CharacterAnimator>,
            Has<Sprite>,
            // This body's own standing size, from the read-model. See the seed
            // below.
            Option<&ambition_sim_view::BodyPoseView>,
        ),
        With<PlayerVisual>,
    >,
) {
    for (entity, form, skin, bound, has_sheet, has_plane, base_size) in &players {
        // Resolve the sheet. No `GameAssets` and no sheet for the id both fall
        // through to the rectangle, so a worn player is always drawn. A skin is
        // drawn once its sheet is there; until then the body keeps its
        // character's own.
        let sheet = |id: &str| assets.as_ref().and_then(|a| a.characters.sheet(id));
        let (look, asset) = match skin.and_then(|skin| Some((skin.id(), sheet(skin.id())?))) {
            Some((id, asset)) => (id, Some(asset)),
            None => (form.id(), sheet(form.id())),
        };
        // Skip only when already correctly bound: same id, and a real sheet is
        // installed or none is available. A body on the fallback (no animator)
        // is tried again when its sheet appears, so a late asset is not lost.
        let already_bound = bound.map(|b| b.id.as_str()) == Some(look);
        // The baseline goes stale after a form change, on purpose.
        // `sync_grown_form` swaps the identity in `FeatureInteraction` (9), and
        // `sync_sprite_posed_bodies` resizes the body in `WorldPrep` (2), so a
        // rebind on the swap frame records the old box. Re-seeding on a size
        // change does not help: every body that changes size with its form is
        // sheet-authored, and `sync_visuals` uses `authored_render` for it, not
        // the baseline. The bodies that read the baseline are the dev menu's
        // body-profile experiment, where a ratio other than one is the point.
        //
        // A sheet-backed presentation is final only when the pose exists.
        // `CharacterAnimator::render_basis` is set once, and the authored quad
        // and offset come from `BodyPoseView`. A bind before the pose would fix
        // the basis to a collision-derived guess, and nothing corrects it later,
        // because the worn identity does not change when the pose appears. So a
        // player with a sheet but no pose draws the provisional rectangle below.
        // It has no `CharacterAnimator`, so `has_sheet` is false and the next
        // pass binds for real.
        //
        // The pose geometry must also belong to the worn identity. On the tick a
        // form swap is decided, the pose names the new form but carries the old
        // box and offset (`ambition_sim_view::PoseGeometry`). A bound body keeps
        // its binding in that window; an unbound body draws the rectangle.
        let settled = base_size.filter(|pose| pose.geometry.is_settled());
        if base_size.is_some() && settled.is_none() && has_sheet {
            continue;
        }
        let sheet_bind = asset.zip(settled);
        if already_bound && (has_sheet || sheet_bind.is_none()) {
            if !has_sheet && !has_plane {
                scene.restore_plain_binding(entity);
            }
            continue;
        }
        if let Some((asset, pose)) = sheet_bind {
            // The baseline is the body's own standing size, not a constant.
            // `sync_visuals` scales the art by `base_size / standing_collision`
            // for the dev menu's body-profile experiment. A default-size seed
            // made that ratio differ from one for other bodies and stretched the
            // art. Each form has its own sheet, so growth swaps art and box size
            // and never scales the art. The dev experiment still works: it
            // changes `base_size` after the bind.
            let player_collision = pose.base_size;
            let (sprite, anchor, animator, baseline) = player_presentation_for_collision(
                asset,
                player_collision,
                pose.authored_render,
                pose.authored_offset,
            );
            let player_render = baseline.standing_render;
            // Log each bind: a visible resize has no other trace, and the line
            // names which bind site fired.
            eprintln!(
                "[sprite-bind] worn character '{}' collision={:.0}x{:.0} render={:.0}x{:.0} \
                 (seed: body baseline)",
                look,
                player_collision.x,
                player_collision.y,
                player_render.x,
                player_render.y,
            );
            // `try_insert`: the target is the player body, which session
            // teardown can despawn before these commands apply. Binding a sprite
            // to a body being destroyed has no meaning, so a silent failure is
            // correct. The alternative makes render own session lifecycle.
            scene.seed_frame(entity, PreparedSpriteFrame { raster: sprite, anchor });
            commands.entity(entity).try_insert((
                animator,
                baseline,
                PlayerSpriteCharacter {
                    id: look.to_string(),
                },
                // Without it the quality binder later in this same chain would see an unstamped
                // body and immediately rebuild what was just built.
                BoundSpriteQuality::of(asset),
            ));
        } else {
            // No sheet for this identity yet: draw the colored rectangle and
            // remove any sheet-derived components a prior identity installed.
            // This is also the provisional state of a body with a sheet but no
            // pose; the branch above upgrades it when the pose lands. With no
            // pose there is no measured size, so use the engine default.
            let player_collision = base_size.map(|pose| pose.base_size).unwrap_or(BVec2::new(
                ae::DEFAULT_PLAYER_BODY_WIDTH,
                ae::DEFAULT_PLAYER_BODY_HEIGHT,
            ));
            commands
                .entity(entity)
                // `try_*` for the same teardown reason as the bind above.
                .try_remove::<CharacterAnimator>()
                .try_remove::<PlayerSpriteBaseline>()
                .try_remove::<BoundSpriteQuality>()
                .try_insert(PlayerSpriteCharacter { id: look.to_string() });
            scene.seed_frame(entity, PreparedSpriteFrame::colored(
                Color::srgba(0.80, 0.95, 1.0, 1.0),
                player_collision,
            ));
        }
    }
}

/// Restore the standing-frame sprite center for a compact native pose while
/// keeping the body's feet planted along its actual gravity axis.
///
/// The simulation moves the compact AABB center *down* by `dy` along gravity.
/// A native compact animation still renders in the full standing frame, so
/// presentation reverses that displacement. This must be vector-based: rooms
/// may use horizontal or diagonal gravity, not only screen-down/up gravity.
fn native_compact_render_pos(pos: ae::Vec2, gravity_dir: ae::Vec2, dy: f32) -> ae::Vec2 {
    let down = gravity_dir.normalize_or(ae::Vec2::new(0.0, 1.0));
    pos - down * dy
}

fn publish_body_order(commands: &mut Commands, entity: Entity, current: Option<Mut<OrderBlock>>, order: OrderBlock) {
    if let Some(mut current) = current {
        current.set_if_neq(order);
    } else {
        commands.entity(entity).try_insert(order);
    }
}

pub fn sync_visuals(
    mut commands: Commands,
    // Each drawn body is placed by the geometry of its own live room. A
    // sole-room read did not run while two rooms were live.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    primary_player: Query<Entity, (With<PlayerEntity>, With<PrimaryPlayer>)>,
    assets: Option<Res<GameAssets>>,
    feature_views: Res<FeatureViewIndex>,
    // The sim-built pose read-model (E4): render never reads the live `Body*`
    // clusters. Positions use the frame clock, which the camera also uses, so a
    // moving body does not shudder against the world.
    presented_features: Res<ambition_sim_view::PresentedFeaturePoses>,
    // A cut source draws as its clipped copy (`fracture_pieces::sever`), so
    // its whole picture is hidden here, by the one writer of its visibility.
    sever_cuts: Option<Res<ambition_sim_view::SeverCutsView>>,
    mut player_query: Query<
        (
            Entity,
            &mut Transform,
            Option<&mut Sprite>,
            Option<&mut PreparedSpriteFrame>,
            Option<&PlayerSpriteBaseline>,
            Option<&CharacterAnimator>,
            &ambition_sim_view::BodyPoseView,
            Option<&ambition_sim_view::PresentedPose>,
            // Re-anchored per frame for a sheet-authored body: the anchor that
            // plants its feet depends on the current sheet.
            Option<&mut Anchor>,
            Option<&SimId>,
            Option<&mut OrderBlock>,
        ),
        With<PlayerVisual>,
    >,
    mut feature_query: Query<
        (
            Entity,
            &FeatureVisual,
            &mut Transform,
            WorldSpriteRaster,
            &mut Visibility,
            // A feature drawn by an authored prop sheet (a breakable's look):
            // the sheet is its picture, so no state sprite is swapped in, and
            // its tint is written here.
            Option<&mut super::primitives::PropTint>,
            Option<&super::world::FeaturePropPlacement>,
            Option<&super::primitives::PropClip>,
            Has<super::primitives::GeneratedDamage>,
            Option<&mut OrderBlock>,
        ),
        Without<PlayerVisual>,
    >,
    mut warned_unsized_player: Local<bool>,
    // `Option<Option<_>>`: the outer `None` means "never observed", which
    // differs from an observed `custom_size: None`. The first observation is
    // not a change.
    mut last_player_render_size: Local<Option<Option<BVec2>>>,
    // Entity `Transform::scale` and camera orthographic scale also multiply the
    // quad, and a transient in either looks like a sprite resize. Log them too.
    camera_views: Query<
        (&ambition_sim_view::CameraViewState, Option<&ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot>),
        With<ambition_sim_view::LocalView>,
    >,
    mut last_player_draw_scale: Local<Option<(BVec2, f32)>>,
) {
    for (entity, mut transform, sprite, mut prepared, baseline, animator, pose, presented, anchor, sim_id, order) in &mut player_query {
        let Some(world) = rooms.of(entity) else {
            continue;
        };
        let draw_pos = ambition_sim_view::presented_pose::draw_pos(pose, presented);
        let block = OrderBlock {
            captive: pose.captive,
            ..sim_id.map_or_else(OrderBlock::default, |id| OrderBlock::from_identity(id.as_str(), 0))
        };
        publish_body_order(&mut commands, entity, order, block);
        let player_z = WORLD_Z_PLAYER + super::primitives::order_block_tie(block);
        transform.translation = world_to_bevy(&world.0, draw_pos, player_z);
        // Aerial roll (portal somersault / future gravity-room orientation).
        // The material of the same sample as the position: a body drawn
        // before its crossing keeps the turn, scale and parity it had there.
        let material = presented.map_or(pose.material, |presented| presented.material(pose.material));
        transform.rotation = Quat::from_rotation_z(material.render_angle() + pose.capture_roll);
        let scale = material.scale();
        transform.scale = Vec3::new(if material.reflected() { -scale } else { scale }, scale, 1.0);
        let is_rectangle = |sprite: &Sprite| sprite.texture_atlas.is_none() && sprite.image == Handle::default();
        let pose_rectangle = |sprite: &mut Mut<Sprite>| {
            let size = Some(BVec2::new(pose.size.x, pose.size.y));
            let alpha = if pose.hit_flash_secs > 0.0 { 0.72 } else { 1.0 };
            let color = Color::srgba(0.80, 0.95, 1.0, alpha);
            if sprite.custom_size != size || sprite.color != color {
                sprite.custom_size = size;
                sprite.color = color;
            }
        };
        let has_plane = sprite.is_some();
        let mut sprite = sprite.or_else(|| {
            prepared.as_mut().map(|frame| frame.reborrow().map_unchanged(|frame| &mut frame.raster))
        });
        let mut next_anchor = None;
        if let Some(fallback) = sprite.as_mut().filter(|sprite| is_rectangle(sprite)) {
            // Colored-rectangle fallback only — stretch to the collision-box
            // size and tint by flash. Textured sprites (atlas OR plain image)
            // keep their authored size and are tinted in the animation system.
            pose_rectangle(fallback);
        } else if let Some(authored) = pose.authored_render {
            // The sheet authored this body's geometry: the quad is the frame
            // at the authored scale. The baseline branch below reconciles two
            // independent sizes by a ratio. Here box and quad come from one
            // number, so there is no ratio.
            if let Some(sprite) = &mut sprite {
                sprite.custom_size = Some(BVec2::new(authored.x, authored.y));
            }
            // Placement comes from the same publisher.
            // `place_sprite_posed_bodies` computes the offset that puts the art
            // on the box, and the actor path reads it too. With the offset the
            // anchor is CENTER. Bevy y runs up and sheet y runs down, so y is
            // negated.
            //
            // Two mechanisms own this placement. The offset is computed for
            // the logical frame. For a body with an animator, `animate_player`
            // runs later in this stage and replaces `custom_size` and `Anchor`
            // from the animator's basis, but keeps this translation. They agree
            // only if that basis comes from the same authored quad with CENTER,
            // which `character_render_basis` provides. Do not suppress the
            // offset for animated bodies: that routes them to the baseline
            // branch, which has its own anchor rule. The error shows most where
            // a sheet's body sits far from its frame centre (Mary-O; see
            // `scripts/measure/measure_sheet_body_offsets.py`).
            if let Some(offset) = pose.authored_offset {
                transform.translation.x += offset.x;
                transform.translation.y -= offset.y;
                next_anchor = Some(Anchor::CENTER);
            } else if let Some(animator) = animator {
                // No published offset (a sheet that authors no body): the
                // scale-invariant feet anchor is still the right answer.
                next_anchor = Some(feet_anchor_for_render_size(
                    &animator.spec,
                    BVec2::new(pose.size.x, pose.size.y),
                    BVec2::new(authored.x, authored.y),
                ));
            }
        } else if let Some(baseline) = baseline {
            // Body-profile experiment scale (live standing-profile swaps in
            // the development menu): render against the recorded startup
            // collision.
            let scale_x = pose.base_size.x / baseline.standing_collision.x.max(1.0);
            let scale_y = pose.base_size.y / baseline.standing_collision.y.max(1.0);
            if animator.is_some_and(|a| a.spec.maps(pose.anim)) {
                // The sim lowered `pos` to the compact AABB's center to keep the feet
                // planted — reverse exactly that shift so the standing-frame render puts
                // its feet back on the same ground line.
                if let Some(sprite) = &mut sprite {
                    sprite.custom_size = Some(BVec2::new(
                        baseline.standing_render.x * scale_x * pose.squash.x,
                        baseline.standing_render.y * scale_y * pose.squash.y,
                    ));
                }
                let dy = (pose.base_size.y - pose.size.y) * 0.5;
                if dy > f32::EPSILON {
                    // Feet sit on the +gravity face (world +y is down under
                    // normal gravity); the standing center is `dy` opposite
                    // gravity from the compact center.
                    let render_pos = native_compact_render_pos(draw_pos, pose.gravity_dir, dy);
                    transform.translation = world_to_bevy(&world.0, render_pos, player_z);
                }
            } else {
                // HACK(crouch-sprite-row): when the player crouches (or
                // morphs / crawls / slides) on a sheet WITHOUT a row for the
                // pose, the fallback shows standing art while the engine
                // shrinks the AABB and slides `pos.y` down to keep feet
                // planted. Re-scale the sprite's vertical extent by the same
                // ratio the collision shrunk; the normalized sprite anchor
                // preserves foot alignment automatically. Retires per-row as
                // generators emit real compact rows (the branch above) — see
                // PlayerSpriteBaseline doc.
                let base_y = pose.base_size.y.max(1.0);
                let stance_ratio_y = (pose.size.y / base_y).clamp(0.1, 1.0);
                if let Some(sprite) = &mut sprite {
                    sprite.custom_size = Some(BVec2::new(
                        baseline.standing_render.x * scale_x * pose.squash.x,
                        baseline.standing_render.y * scale_y * stance_ratio_y * pose.squash.y,
                    ));
                }
            }
        } else if sprite.is_some() && !*warned_unsized_player {
            // Every bind site inserts sprite and baseline together, so this
            // should not happen. Warn once instead of drawing the wrong size
            // silently.
            *warned_unsized_player = true;
            bevy::log::warn!(
                target: "ambition_platformer2d::sprites",
                "player sprite is textured but has no PlayerSpriteBaseline; \
                 custom_size is unset, so it renders at the atlas frame's native \
                 pixel size until a baseline arrives",
            );
        }

        let render_size = sprite.as_ref().and_then(|sprite| sprite.custom_size);
        if has_plane {
            if let Some(frame) = prepared.as_mut().filter(|frame| is_rectangle(&frame.raster)) {
                pose_rectangle(&mut frame.reborrow().map_unchanged(|frame| &mut frame.raster));
            }
        }
        if let Some(next) = next_anchor {
            if let Some(mut anchor) = anchor {
                anchor.set_if_neq(next);
            }
            if !has_plane {
                if let Some(mut prepared) = prepared {
                    if prepared.anchor != next {
                        prepared.anchor = next;
                    }
                }
            }
        }

        // The primary sprite's size diagnostics use one stable subject.
        // Position and pose above are resolved for every player body.
        if !primary_player.contains(entity) {
            continue;
        }

        // The bind sites log what they seeded; this logs what is drawn. A
        // size can change without a rebind, and a rebind can keep the size.
        // `None` means nothing set a size, so the quad draws at the atlas
        // frame's native pixel size.
        let describe = |size: Option<BVec2>| match size {
            Some(size) => format!("{:.0}x{:.0}", size.x, size.y),
            None => "NONE (draws at native frame size)".to_string(),
        };
        match *last_player_render_size {
            // First sighting: report the state, not a transition.
            None => {
                *last_player_render_size = Some(render_size);
                eprintln!(
                    "[sprite-size] player first observed at {}",
                    describe(render_size)
                );
            }
            Some(previous) => {
                // Sub-pixel drift is stance scaling doing its job, not a
                // resize worth a line; crouching would otherwise emit one
                // per frame.
                let changed = match (previous, render_size) {
                    (Some(before), Some(after)) => before.distance(after) > 0.5,
                    (before, after) => before.is_some() != after.is_some(),
                };
                if changed {
                    *last_player_render_size = Some(render_size);
                    eprintln!(
                        "[sprite-size] player render size {} -> {}",
                        describe(previous),
                        describe(render_size),
                    );
                }
            }
        }

        // The two factors `custom_size` does not capture. A smaller
        // orthographic scale draws every quad bigger, so a camera that eases
        // out looks like a sprite that shrinks.
        let entity_scale = BVec2::new(transform.scale.x, transform.scale.y);
        // The view nearest the player: in a split, the player's own view.
        let camera_scale = crate::rendering::per_view::nearest_view_framing(&camera_views, None, draw_pos)
            .map(|view| view.orthographic_scale)
            .unwrap_or(1.0);
        let moved = match *last_player_draw_scale {
            None => {
                eprintln!(
                    "[sprite-size] player draw scale first observed: \
                     entity={:.3}x{:.3} camera_ortho={camera_scale:.4}",
                    entity_scale.x, entity_scale.y,
                );
                false
            }
            Some((previous_entity, previous_camera)) => {
                // A tenth of the frame's scale: an easing camera is not news.
                previous_entity.distance(entity_scale) > 1.0e-3
                    || (previous_camera - camera_scale).abs() > 0.1 * previous_camera.abs()
            }
        };
        if moved {
            if let Some((previous_entity, previous_camera)) = *last_player_draw_scale {
                eprintln!(
                    "[sprite-size] player draw scale {:.3}x{:.3} @ortho \
                     {previous_camera:.4} -> {:.3}x{:.3} @ortho {camera_scale:.4}",
                    previous_entity.x, previous_entity.y, entity_scale.x, entity_scale.y,
                );
            }
        }
        if moved || last_player_draw_scale.is_none() {
            *last_player_draw_scale = Some((entity_scale, camera_scale));
        }
    }

    for (entity, visual, mut transform, mut raster, mut visibility, look_tint, prop, clip, generated_damage, order) in &mut feature_query {
        // Each write below is of a change only: a written component is marked
        // changed, and a changed `Transform` is propagated and extracted again.
        let Some(view) = feature_views.get_in(&visual.id, rooms.room_of(entity)) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        // The visual is stamped with its room (or is in the sole live room).
        // A visual whose room cannot be told keeps its last placement.
        let Some(world) = rooms.of(entity) else {
            continue;
        };
        if let Some(prop) = prop {
            if let Some(object) = view.breakable_state {
                use ambition_sim_view::{ClipRequest, ClipTime};
                use super::primitives::PropClip;
                if let Some((row, elapsed)) = object.reaction {
                    let time = ClipTime::Seconds { elapsed, looping: false };
                    if clip.is_none_or(|clip| clip.0.time_for_row(row) != Some(time)) {
                        commands.entity(entity).try_insert(PropClip(ClipRequest::only(row).timed(time)));
                    }
                } else if clip.is_some_and(|clip| ["hit", "slash"].iter().any(|row| clip.0.time_for_row(row).is_some())) {
                    commands.entity(entity).try_remove::<PropClip>();
                }
            }
            let pos = view.pos + BVec2::from_array(prop.appearance.center_offset);
            let translation = world_to_bevy(&world.0, pos, prop.depth);
            let rotation = Quat::from_rotation_z(view.capture_roll);
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
            if transform.translation != translation {
                transform.translation = translation;
            }
            let cut = sever_cuts.as_deref().is_some_and(|cuts| cuts.get_in(&visual.id, rooms.room_of(entity)).is_some());
            visibility.set_if_neq(if view.visible && !cut { Visibility::Visible } else { Visibility::Hidden });
            continue;
        }
        // Moving features use the frame clock, like the player. The quad centre
        // is the body centre plus the sheet's per-pose art offset, if any.
        let draw_pos = presented_features.presented(&visual.id, view.room, view.pos)
            + view.sprite_offset.unwrap_or(ae::Vec2::ZERO);
        let mut placed = *transform;
        let tie = if view.kind == FeatureVisualKind::Actor {
            let block = if view.order.body.is_some() {
                view.order
            } else {
                OrderBlock {
                    captive: view.order.captive,
                    ..OrderBlock::from_identity(&visual.id, view.order.seat)
                }
            };
            publish_body_order(&mut commands, entity, order, block);
            let corpse_depth = if view.hp_max > 0 && !view.alive {
                super::primitives::CORPSE_DEPTH
            } else {
                0.0
            };
            super::primitives::order_block_tie(block) + corpse_depth
        } else {
            if order.is_some() {
                commands.entity(entity).try_remove::<OrderBlock>();
            }
            0.0
        };
        placed.translation = world_to_bevy(&world.0, draw_pos, feature_z_in_plane(view.kind, view.depth_plane) + tie);
        // Surface-walking enemies (PuppySlug) rotate the sprite so
        // its authored "up" axis aligns with the surface normal —
        // the slug crawls along walls / ceilings with its body
        // visibly clinging to them. All other actors stay axis-
        // aligned (rotation_rad = 0).
        // The material of the drawn sample, as the position is (portal R6).
        let material = presented_features.material(&visual.id, view.room, view.material);
        placed.rotation = Quat::from_rotation_z(material.render_angle() + view.capture_roll);
        let scale = material.scale();
        placed.scale = Vec3::new(if material.reflected() { -scale } else { scale }, scale, 1.0);
        transform.set_if_neq(placed);

        // A look darkens as its breakable takes hits; its sheet is its picture.
        if view.kind == FeatureVisualKind::Chest && look_tint.is_some() {
            if let Some(request) = chest_lid(clip.map(|clip| &clip.0), view.chest_opened) {
                commands.entity(entity).try_insert(super::primitives::PropClip(request));
            }
        }
        let uses_state_image = look_tint.is_none() && !generated_damage;
        if let Some(mut tint) = look_tint {
            let color = if generated_damage { Color::WHITE } else { breakable_look_tint(view) };
            tint.set_if_neq(super::primitives::PropTint(color));
        }
        raster.edit(|sprite| {
            if uses_state_image {
                if let Some(handle) = assets.as_deref().and_then(|assets| {
                    assets.entities.get(state_aware_entity_sprite(view)?)
                }) {
                    if sprite.image != *handle {
                        sprite.image = handle.clone();
                    }
                }
            }
            if sprite.texture_atlas.is_some() {
                return;
            }
            let size = Some(BVec2::new(view.size.x, view.size.y));
            let color = if sprite.image == Handle::default() && view.kind == FeatureVisualKind::Switch && view.switch_on {
                switch_on_color()
            } else if sprite.image == Handle::default() {
                feature_color(view.kind, view.fighting, view.flash)
            } else if view.flash {
                Color::srgba(1.0, 0.55, 0.55, 1.0)
            } else {
                Color::WHITE
            };
            if sprite.custom_size != size || sprite.color != color {
                sprite.custom_size = size;
                sprite.color = color;
            }
        });
        visibility.set_if_neq(if view.visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
}

/// A saved open chest starts at the end of the row. Only a change from
/// closed to open plays the lid movement. A rest or a rewind closes it.
fn chest_lid(previous: Option<&ambition_sim_view::ClipRequest>, opened: bool)
    -> Option<ambition_sim_view::ClipRequest>
{
    use ambition_sim_view::{ClipRequest, ClipTime};
    let closed = previous.is_some_and(|clip| clip.time_for_row("opening") == Some(ClipTime::Phase(0.0)));
    match (previous, opened) {
        (None, true) => Some(ClipRequest::only("opening").timed(ClipTime::Phase(1.0))),
        (_, true) if closed => Some(ClipRequest::only("opening")),
        (_, false) if !closed => Some(ClipRequest::only("opening").timed(ClipTime::Phase(0.0))),
        _ => None,
    }
}

/// The tint of a breakable's look: white while whole, darker as its health
/// goes down, so each hit shows on the authored picture.
fn breakable_look_tint(view: &ambition_sim_view::FeatureView) -> Color {
    if view.hp_max <= 0 {
        return Color::WHITE;
    }
    let damage = 1.0 - (view.hp_current.max(0) as f32 / view.hp_max as f32).min(1.0);
    Color::srgb(1.0 - 0.35 * damage, 1.0 - 0.4 * damage, 1.0 - 0.45 * damage)
}

fn state_aware_entity_sprite(view: &ambition_sim_view::FeatureView) -> Option<EntitySprite> {
    match view.kind {
        FeatureVisualKind::Breakable => view
            .breakable_state
            .map(|object| game_assets::breakable_state_sprite(object.state)),
        FeatureVisualKind::Chest => Some(game_assets::chest_state_sprite(view.chest_opened)),
        // Switch shows its on/off button sprite (armed = on, disabled = off)
        // instead of a flat colored block (#57).
        FeatureVisualKind::Switch => Some(if view.switch_on {
            EntitySprite::SwitchArmed
        } else {
            EntitySprite::SwitchDisabled
        }),
        _ => None,
    }
}

/// Which realization the presentation on this entity was built from: its
/// quality tier and its atlas layout.
///
/// Spawned entities keep their cached image/atlas handles until a render system
/// overwrites them, so this is the only record of which art generation a body
/// shows. Binders compare it with the realization, not the setting: stamping
/// from the setting marks a body converged while it still draws old pixels.
/// Each realization adds its own layout, so a sheet generation that realizes
/// a sheet again at the same tier (new frame rects) binds the body again too.
///
/// It stores the resolved tier, not
/// [`requested_tier`](ambition_sprite_sheet::character::CharacterSpriteAsset::requested_tier).
/// A sheet with no baked variant answers `Half` with full-resolution bytes.
/// Keyed on the request, a rebind to identical pixels would look necessary. The
/// request belongs to the loader.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundSpriteQuality {
    pub scale: TextureResolutionScale,
    pub realization: bevy::asset::AssetId<TextureAtlasLayout>,
}

impl BoundSpriteQuality {
    /// The stamp of a presentation built from `asset`.
    pub fn of(asset: &ambition_sprite_sheet::character::CharacterSpriteAsset) -> Self {
        Self { scale: asset.resolved_tier, realization: asset.layout.id() }
    }

    /// A stamp of the tier alone, for a presentation built from no
    /// realization.
    pub fn of_tier(scale: TextureResolutionScale) -> Self {
        Self { scale, realization: bevy::asset::AssetId::default() }
    }
}

/// Which character's art an actor's sprite was bound from.
///
/// An actor can change the character it wears and keep its size (Jeff Hinter
/// and his armor), and the kind, the footprint and the quality tier of its
/// binding then stay the same. [`upgrade_actor_sprites`] compares this with
/// the art identity the read-model holds and binds again when they differ.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct BoundActorArt(pub String);

/// Render-owned record of which catalog character id the controlled-body sprite
/// was bound from at presentation startup. The app writes it while crossing the
/// sim/render seam; quality reloads then preserve the same sheet without render
/// depending on the actor-side starting-character resource.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct PlayerSpriteCharacter {
    pub id: String,
}

// Every binder here stamps the resident realization (`asset.resolved_tier`).
// This file has no way to read the requested setting, so a new binder cannot
// stamp it by mistake. The requested tier lives in settings and the loader.

/// Which sprite upgrader owns this body.
///
/// A boss is also an actor, so its id is in `ActorRenderIndex` and
/// `BossRenderIndex`. `upgrade_boss_sprites` filters `Without<CharacterAnimator>`,
/// so if the actor path binds first, the boss sheet is never bound. System order
/// cannot fix this, and a `Without<BossAnimator>` filter cannot either: the boss
/// upgrader can skip frames while its image loads. The boss index claims the id,
/// so the boss path owns it.
pub fn actor_sprite_path_owns(
    id: &str,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    boss_render: &ambition_sim_view::BossRenderIndex,
) -> bool {
    boss_render.get_in(id, room).is_none()
}

/// Bind an actor's visual to its character sheet when the asset is available,
/// and rebind when its collision footprint, its quality tier or the character
/// it wears changes. One system
/// serves every actor (enemy, NPC, sandbag). Resolution: the actor's art
/// identity (a fighting-flipped NPC keeps its own sheet), then its display
/// name, against the shared character registry. An actor with no sheet draws
/// the placeholder rectangle.
pub fn upgrade_actor_sprites(
    mut commands: Commands,
    mut scene: SheetFramePublication,
    assets: Option<Res<GameAssets>>,
    // Readiness, not residency — see `texture_is_ready`.
    asset_server: Res<AssetServer>,
    images: Res<Assets<Image>>,
    gpu: GpuImageReadiness,
    rooms: LiveRooms,
    feature_views: Res<FeatureViewIndex>,
    features: Query<(
        Entity,
        &FeatureVisual,
        Option<&BoundFeatureKind>,
        Option<&BoundSpriteQuality>,
        Option<&BoundActorArt>,
        Option<&CharacterAnimator>,
    )>,
    // Materialized actor identity read-model (name / sprite-override / sandbag /
    // authored render size) — the renderer binds a sprite from this snapshot
    // WITHOUT borrowing gameplay_core's live actor clusters. Built by
    // `rebuild_actor_render_index` in the sim's `FeatureViewSync` set.
    actor_render: Res<ambition_sim_view::ActorRenderIndex>,
    // A boss is also an actor. Read this index only to yield; see
    // `actor_sprite_path_owns`.
    boss_render: Res<ambition_sim_view::BossRenderIndex>,
    // Names we've already warned about resolving no sprite, so the warning fires
    // once per offending name instead of every frame the actor is unbound.
    mut warned_sprite_names: Local<bevy::platform::collections::HashSet<String>>,
) {
    let Some(assets) = assets else {
        return;
    };
    for (entity, visual, bound, bound_quality, bound_art, previous_animator) in &features {
        let room = rooms.of(entity);
        let Some(view) = feature_views.get_in(&visual.id, room) else {
            continue;
        };
        if !matches!(view.kind, FeatureVisualKind::Actor) {
            continue;
        }
        let collision = BVec2::new(view.size.x, view.size.y);
        // Bound to the correct kind and collision footprint. The size check
        // catches rare runtime size changes; shark riders keep one scale across
        // mount and dismount. This is only half of "nothing to do": the quality
        // half needs the realization, so it is checked below.
        let kind_bound = bound.is_some_and(|b| b.matches(view.kind, view.size));
        // Identity decides which upgrader owns a body, not system order.
        if !actor_sprite_path_owns(&visual.id, room, &boss_render) {
            continue;
        }
        // Absent: the read-model has not seen this actor yet. Skip a frame; the
        // next rebuild fills it in.
        let Some(actor) = actor_render.get_in(&visual.id, room) else {
            continue;
        };
        // Do not bind from a body that is not whole yet (the same rule as
        // `bind_worn_character_presentation`). Until its prepared body is
        // granted, the body has its seed box and quad, and the binding builds
        // its render basis once from that geometry.
        if !actor.geometry.is_settled() {
            continue;
        }
        // The actor's art identity is the one key: a sheet is declared and
        // published under its character id. Wait for a declared sheet; do not
        // substitute. Sheets load on demand, and the binding is keyed on kind
        // and size, which the late art does not change, so a substitute would
        // stay.
        let art_identity = actor.sprite_character_id.as_deref();
        let own = art_identity.map(|id| assets.characters.sheet_state(id));
        if own
            .as_ref()
            .is_some_and(|state| state.declared_character_id().is_some())
        {
            continue;
        }
        let Some(ambition_sprite_sheet::character::CharacterSheetState::Ready(character_asset)) = own
        else {
            // An actor with no resolvable sheet draws the marked placeholder,
            // and the warning names the id, so missing art stays visible.
            if kind_bound {
                continue;
            }
            let missed = art_identity.unwrap_or(actor.name.as_str());
            if warned_sprite_names.insert(missed.to_string()) {
                let diagnosis = match art_identity {
                    Some(_) => "no loaded content declares this character id — check for a \
                                typo, or publish its art",
                    None => "it wears no character, so it names no art",
                };
                bevy::log::warn!(
                    target: "ambition_platformer2d::sprites",
                    "actor '{}' ('{missed}') resolved no sprite and is drawing the placeholder \
                     rectangle: {diagnosis}",
                    actor.name,
                );
            }
            continue;
        };
        // The other half of "nothing to do": this body's presentation was built
        // from a realization at the tier the table still holds, and from the
        // art of the character it wears now. A body bound before
        // `BoundActorArt` existed has none, and is bound again one time.
        let art_bound = bound_art.map(|art| art.0.as_str()) == art_identity;
        if kind_bound && art_bound && bound_quality.is_some_and(|q| *q == BoundSpriteQuality::of(character_asset)) {
            continue;
        }
        // Android loads assets out of the APK asynchronously, and missing or
        // platform-rejected images still have a Handle. Do not replace the
        // colored fallback with an atlas sprite until the texture is actually
        // present in Assets<Image>; otherwise a failed or delayed load renders
        // the NPC/enemy invisible.
        if !realization_is_ready(&asset_server, &images, &gpu, character_asset) {
            // Diagnostic: log the asset path of each texture that blocks a bind.
            // Compare it with the handles the room barrier waited on. If they
            // differ, the barrier must wait on the textures the resident sheets
            // reference. Logged once per path, and only under
            // `AMBITION_PROFILE_CENSUS`, because this arm runs every frame for
            // every unbound body.
            //
            // Read the gate from the environment through a `OnceLock`, not from
            // the `RuntimeCensus` resource. A new system parameter makes a
            // missing resource a Bevy schedule panic in every composition that
            // does not provide it. An instrument must not change the signature
            // of the system it measures.
            {
                use std::collections::BTreeSet;
                use std::sync::{Mutex, OnceLock};
                static ON: OnceLock<bool> = OnceLock::new();
                static SEEN: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
                // Use the const, not a literal, so a rename in
                // `ambition_dev_tools` does not silently disable this.
                let on = *ON.get_or_init(|| {
                    std::env::var(ambition_dev_tools::runtime_census::CENSUS_ENV)
                        .map(|v| !v.is_empty() && v != "0")
                        .unwrap_or(false)
                });
                if on {
                    let path = asset_server
                        .get_path(character_asset.texture.id())
                        .map(|p| p.to_string())
                        .unwrap_or_else(|| "<no path: handle is not from a path>".to_owned());
                    let fresh = SEEN
                        .get_or_init(|| Mutex::new(BTreeSet::new()))
                        .lock()
                        .map(|mut seen| seen.insert(path.clone()))
                        .unwrap_or(false);
                    if fresh {
                        bevy::log::warn!(
                            target: "ambition_platformer2d::render",
                            "[texture-not-ready] {path} load_state={:?} — a body is \
                             unbound because THIS texture is not loaded with its \
                             dependencies, after the room barrier reported ready",
                            asset_server.get_load_state(character_asset.texture.id()),
                        );
                    }
                }
            }
            continue;
        }
        let spec = &character_asset.spec;
        let (render_size, anchor) = if let Some(base) = actor.skin_fit {
            // Fit the idle art once to the standing box. Keep the feet on
            // the lower edge of the current box during a crouch.
            let size = ambition_sprite_sheet::character::sheets::sprite_render_size(
                spec, BVec2::new(base.x, base.y),
            );
            (size, feet_anchor_for_render_size(spec, collision, size))
        } else {
            character_render_basis(
                spec,
                collision,
                actor.render_size.map(|r| BVec2::new(r.x, r.y)),
                view.sprite_offset.map(|o| BVec2::new(o.x, o.y)),
            )
        };
        let (mut sprite, mut anchor, animator) =
            build_character_presentation_with_render_size(character_asset, render_size, anchor);
        let animator = continue_sheet_binding(
            previous_animator.filter(|_| art_bound), animator, &mut sprite, &mut anchor,
        );
        // The feet anchor plants the sprite's authored feet on the gravity-side
        // edge of the collision box. It rotates with the sprite, so a
        // surface-walker on a wall plants its contact edge (see
        // `update_enemy_actors`). The constructor seeds the full render basis
        // and applies frame-zero trim before the entity is drawable.
        // `try_insert`: `despawn_dead_dynamic_feature_visuals` removes these
        // entities when a feature's view goes away, which can happen on the
        // frame its sheet finishes decoding.
        scene.seed_frame(entity, PreparedSpriteFrame { raster: sprite, anchor });
        commands.entity(entity).try_insert((
            animator,
            BoundFeatureKind::new(view.kind, collision),
            BoundSpriteQuality::of(character_asset),
            BoundActorArt(art_identity.unwrap_or_default().to_string()),
        ));
        // A boss that its encounter released is a character now. With its boss
        // animator on it, `animate_characters` leaves it to `animate_bosses`,
        // which has no row for it, and it holds one frame.
        commands
            .entity(entity)
            .try_remove::<(ambition_sprite_sheet::boss::BossAnimator, ambition_sprite_sheet::boss::BossDrawnCell)>();
    }
}

/// Keep the controlled body drawn from the realization the table holds.
///
/// A deferred sheet finishing its decode and a quality change that retires a
/// realization are the same event here: this body shows a sheet that is not
/// current. Only presentation components change; no room entities are
/// despawned. The replacement binds the current clip to its own frame
/// layout.
pub fn refresh_player_sprites_for_resident_quality(
    mut commands: Commands,
    mut scene: SheetFramePublication,
    assets: Option<Res<GameAssets>>,
    // Readiness, not residency — see `texture_is_ready`.
    asset_server: Res<AssetServer>,
    images: Res<Assets<Image>>,
    gpu: GpuImageReadiness,
    players: Query<
        (
            Entity,
            &ambition_sim_view::BodyPoseView,
            Option<&BoundSpriteQuality>,
            Option<&PlayerSpriteCharacter>,
            Option<&CharacterAnimator>,
        ),
        With<PlayerVisual>,
    >,
) {
    let Some(assets) = assets else {
        return;
    };
    for (entity, pose, bound_quality, character, previous_animator) in &players {
        // Rebind the sheet of whichever character the sprite was bound from. A
        // body no binder stamped has no sheet to refresh: naming one for it
        // (this once defaulted to `player_robot_v3`) invents an identity.
        let Some(start_id) = character.map(|c| c.id.as_str()) else {
            continue;
        };
        let Some(asset) = assets.characters.sheet(start_id) else {
            continue;
        };
        // A pose mid-swap carries the previous identity's geometry; the worn
        // binder rebinds once it settles, and this pass must not finalize first.
        if !pose.geometry.is_settled() {
            continue;
        }
        // Cheapest first: a body already built from this realization's tier is
        // current, and that is almost every body on almost every frame.
        if bound_quality.is_some_and(|q| *q == BoundSpriteQuality::of(asset)) {
            continue;
        }
        if !realization_is_ready(&asset_server, &images, &gpu, asset) {
            continue;
        }
        let collision = BVec2::new(pose.base_size.x, pose.base_size.y);
        let (mut sprite, mut anchor, animator, baseline) = player_presentation_for_collision(
            asset,
            collision,
            pose.authored_render,
            pose.authored_offset,
        );
        let animator = continue_sheet_binding(previous_animator, animator, &mut sprite, &mut anchor);
        let render = baseline.standing_render;
        // Counterpart of the log in `bind_worn_character_presentation`. This
        // one fires when the resident realization changes.
        eprintln!(
            "[sprite-bind] rebind character '{}' collision={:.0}x{:.0} render={:.0}x{:.0} \
             tier={:?} (seed: live pose, trigger: resident realization moved)",
            start_id, collision.x, collision.y, render.x, render.y, asset.resolved_tier,
        );
        // `try_insert`: a provider switch in the same frame as a quality change
        // can despawn this visual's session scope.
        scene.seed_frame(entity, PreparedSpriteFrame { raster: sprite, anchor });
        commands.entity(entity).try_insert((
            animator,
            baseline,
            BoundSpriteQuality::of(asset),
        ));
    }
}

fn continue_sheet_binding(
    previous: Option<&CharacterAnimator>,
    fresh: CharacterAnimator,
    sprite: &mut Sprite,
    anchor: &mut Anchor,
) -> CharacterAnimator {
    let Some(previous) = previous else {
        return fresh;
    };
    let mut animator = previous.continued_on(fresh);
    let flip = animator.mirrors_authored_facing() == Some(true) && !animator.draws_mirror_row();
    draw_held_frame(sprite, &mut animator, anchor, flip);
    animator
}

/// Rebind animated prop sprites in place after a quality-profile reload. Props
/// are room-scoped presentation entities, but they are not actor simulation
/// entities, so keeping this as a component overwrite avoids the v4-v6 class of
/// bugs where a visual refresh accidentally accumulated/despawned active room
/// content.
pub(crate) fn refresh_prop_sprites_on_game_assets_change(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    // Readiness, not residency — see `texture_is_ready`.
    asset_server: Res<AssetServer>,
    images: Res<Assets<Image>>,
    gpu: GpuImageReadiness,
    props: Query<(Entity, &PropVisual, Option<&BoundSpriteQuality>, Option<&CharacterAnimator>, Option<&super::world::PropTile>)>,
    // What gives a prop another sheet or another binding.
    moved: Query<(), (With<PropVisual>, Or<(Changed<PropVisual>, Changed<BoundSpriteQuality>)>)>,
    mut unbound: RemovedComponents<BoundSpriteQuality>,
    // A prop waits for its picture.
    mut waits: Local<bool>,
) {
    let Some(assets) = assets else {
        return;
    };
    let lost = unbound.read().count() > 0;
    if !*waits && !lost && !assets.is_changed() && moved.is_empty() {
        return;
    }
    *waits = false;
    // Stamp the resident realization's tier, not the requested setting, like
    // the actor path. The next frame then matches and the loop settles. Images
    // decode asynchronously, so the frame `GameAssets` changes is not the frame
    // the texture is ready: `waits` asks again until it is.
    for (entity, prop, bound_quality, bound_animator, tile) in &props {
        let Some(asset) = assets.characters.prop_asset_for_kind(&prop.kind) else {
            continue;
        };
        if bound_quality.is_some_and(|q| *q == BoundSpriteQuality::of(asset)) {
            continue;
        }
        if !realization_is_ready(&asset_server, &images, &gpu, asset) {
            *waits = true;
            continue;
        }
        let mut bundle =
            crate::rendering::world::prop_sprite_bundle(prop.draw, [prop.flip_x, prop.flip_y], asset, prop.size);
        if let Some(tile) = tile {
            tile.fit(&mut bundle, prop.size);
        }
        // A prop that was drawn at another tier goes on where it was: a gate's
        // stable loop or a turning wheel does not jump back to frame 0 when
        // the sharper pixels land. Its animator draws the frame this tick: the
        // generic prop animator is chained after this, the gate's systems
        // ordered after it.
        bundle.2 = continue_sheet_binding(bound_animator, bundle.2, &mut bundle.0, &mut bundle.1);
        let mut entity = commands.entity(entity);
        super::sprite_frame::withdraw_prepared_frame(&mut entity);
        entity.insert((
            bundle,
            BoundSpriteQuality::of(asset),
        ));
    }
}

#[cfg(test)]
mod quality_convergence_tests;
#[cfg(test)]
mod worn_binder_tests;
#[cfg(test)]
mod depth_plane_tests;
#[cfg(test)]
mod room_placement_tests;

#[cfg(test)]
mod compact_pose_tests {
    use super::native_compact_render_pos;
    use ambition_platformer2d_core as ae;

    fn assert_vec2_close(actual: ae::Vec2, expected: ae::Vec2) {
        assert!(
            (actual - expected).length() < 1.0e-5,
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn native_compact_pose_reverses_the_shift_along_gravity() {
        let pos = ae::Vec2::new(10.0, 20.0);
        let dy = 6.0;
        assert_vec2_close(
            native_compact_render_pos(pos, ae::Vec2::new(0.0, 1.0), dy),
            ae::Vec2::new(10.0, 14.0),
        );
        assert_vec2_close(
            native_compact_render_pos(pos, ae::Vec2::new(0.0, -1.0), dy),
            ae::Vec2::new(10.0, 26.0),
        );
        assert_vec2_close(
            native_compact_render_pos(pos, ae::Vec2::new(1.0, 0.0), dy),
            ae::Vec2::new(4.0, 20.0),
        );
        assert_vec2_close(
            native_compact_render_pos(pos, ae::Vec2::new(-1.0, 0.0), dy),
            ae::Vec2::new(16.0, 20.0),
        );
        let diagonal = ae::Vec2::new(1.0, 1.0).normalize();
        assert_vec2_close(
            native_compact_render_pos(pos, diagonal, dy),
            pos - diagonal * dy,
        );
    }

    #[test]
    fn native_compact_pose_uses_screen_down_for_a_zero_gravity_vector() {
        assert_vec2_close(
            native_compact_render_pos(ae::Vec2::new(3.0, 9.0), ae::Vec2::ZERO, 2.0),
            ae::Vec2::new(3.0, 7.0),
        );
    }
}

#[cfg(test)]
mod render_basis_tests {
    use super::{character_render_basis, feet_anchor_for_render_size};
    use ambition_sprite_sheet::character::sprite_render_size;
    use bevy::math::Vec2 as BVec2;
    use bevy::sprite::Anchor;

    fn spec(sprite_content: &ambition_sprite_sheet::SpriteContent) -> ambition_sprite_sheet::character::sheets::CharacterSheetSpec {
        ambition_sprite_sheet::character::sheets::try_load_spec_for_target(&sprite_content,
            "robot",
            &Default::default(),
        )
        .expect("the robot sheet record resolves a spec")
    }

    /// A sheet that publishes an authored quad and an authored offset draws at
    /// that quad with a CENTER anchor, because the offset moves the art onto
    /// the body.
    #[test]
    fn an_authored_quad_with_an_offset_is_centred() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let spec = spec(&sprite_content);
        let collision = BVec2::new(28.0, 40.0);
        let authored = BVec2::new(60.95238, 73.14286);
        let (render, anchor) = character_render_basis(
            &spec,
            collision,
            Some(authored),
            Some(BVec2::new(0.76, -19.81)),
        );
        assert_eq!(
            render, authored,
            "an authored quad is drawn at its authored size"
        );
        assert_eq!(
            anchor,
            Anchor::CENTER,
            "the offset carries the body, so the quad centres"
        );
    }

    /// The same authored quad without an offset keeps the feet anchor, so the
    /// offset selects the arm, not the quad. Both tests together catch a change
    /// that merges the arms.
    #[test]
    fn an_authored_quad_without_an_offset_keeps_its_feet_anchor() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let spec = spec(&sprite_content);
        let collision = BVec2::new(28.0, 40.0);
        let authored = BVec2::new(60.95238, 73.14286);
        let (render, anchor) = character_render_basis(&spec, collision, Some(authored), None);
        assert_eq!(render, authored);
        assert_eq!(
            anchor,
            feet_anchor_for_render_size(&spec, collision, authored)
        );
        assert_ne!(
            anchor,
            Anchor::CENTER,
            "this arm must NOT be the centred one"
        );
    }

    /// No authored quad: both numbers come from the collision box, which is what every
    /// sheet that authors no body has always done.
    #[test]
    fn no_authored_quad_derives_both_from_the_collision_box() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let spec = spec(&sprite_content);
        let collision = BVec2::new(28.0, 40.0);
        let (render, anchor) = character_render_basis(&spec, collision, None, None);
        let expected = sprite_render_size(&spec, collision);
        assert_eq!(render, expected);
        assert_eq!(
            anchor,
            feet_anchor_for_render_size(&spec, collision, expected)
        );
    }
}
