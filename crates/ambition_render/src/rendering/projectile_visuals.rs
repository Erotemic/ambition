//! Persistent Bevy sprites for every in-flight projectile (player and enemy),
//! plus the per-player charge indicator.
//!
//! There is one art-selection path. Each projectile entity carries an open
//! [`ProjectileVisualId`] (set at spawn), and the renderer resolves it through
//! the content-owned [`ProjectileVisualCatalog`] to a [`ProjectileArt`]
//! descriptor. The renderer matches only the descriptor's generic `source`,
//! `size`, and `rotation`, never a named identity or `owner_id`. So a new look
//! that reuses existing render capabilities needs no edit here.
//!
//! Animated sheet kinds (for example the PCA's glider) cycle frames from the
//! sheet manifest's row metadata with a per-projectile [`ProjectileFrameAnim`]
//! timer. Frame rects come from the [`SheetRegistry`].

use super::sprite_frame::PreparedSpriteFrame;
use bevy::ecs::{schedule::ScheduleConfigs, system::ScheduleSystem};
use bevy::math::{Rect, Vec2};
use bevy::prelude::*;
use bevy::sprite::Anchor;

use ambition_platformer2d_shared_tangle::gravity::gravity_upright_angle;
use ambition_platformer2d_shared_tangle::gravity::GravityCtx;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_projectiles::{
    ProjectileArt, ProjectileArtSource, ProjectileRenderSize, ProjectileRotation,
    ProjectileVisualCatalog, ProjectileVisualId,
};
use ambition_sim_view::ProjectileView;
use ambition_sprite_sheet::game_assets::{load_sheet_image, EntitySprite, GameAssets};
use ambition_sprite_sheet::SheetRegistry;

/// Select art for in-flight projectiles and for an active charge.
pub fn projectile_visual_systems() -> ScheduleConfigs<ScheduleSystem> {
    (
        sync_projectile_visuals
            .run_if(projectiles_or_their_visuals)
            .in_set(super::SpriteVisualSync),
        sync_projectile_charge_visuals.run_if(a_charge_or_its_visual),
    )
        .into_configs()
}

/// Marker on the persistent per-projectile sprite entity.
#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct ProjectileVisual;

#[derive(Component, Clone, Copy)]
pub struct VisualProjectile(pub Entity);

/// Forward link from a projectile entity to its spawned visual entity, so the
/// "spawn a visual for projectiles that don't have one yet" pass is idempotent
/// (a projectile is only matched while it lacks this component).
#[derive(Component, Clone, Copy)]
pub struct ProjectileVisualLink(#[allow(dead_code)] pub Entity);

/// The visual turns about the `"pommel"` anchor of its sheet frame, and keeps
/// that anchor for every frame of its row.
#[derive(Component)]
pub struct TurnsAboutPommel;

/// Per-projectile frame cycler for an animated spritesheet kind. Holds the row's
/// source rects (read once from the manifest at spawn) and steps them on the
/// row's authored cadence, scaled by `PresentationTime` so bullet-time slows the
/// animation with the sim.
///
/// The packer trims each frame to its own drawn box, so two frames of one row
/// can differ in size and in place (a saber that spins). Each frame is drawn
/// at its own size and at its own place in the row's logical frame
/// ([`PlacedFrame`]).
#[derive(Component)]
pub struct ProjectileFrameAnim {
    frames: Vec<PlacedFrame>,
    frame_dur: f32,
    elapsed: f32,
    index: usize,
}

impl ProjectileFrameAnim {
    fn advance(&mut self, dt: f32, raster: &mut Mut<PreparedSpriteFrame>, keep_anchor: bool) {
        if self.frames.is_empty() {
            return;
        }
        self.elapsed += dt;
        while self.elapsed >= self.frame_dur {
            self.elapsed -= self.frame_dur;
            self.index = (self.index + 1) % self.frames.len();
        }
        let frame = self.frames[self.index];
        if raster.raster.rect != Some(frame.rect) || raster.raster.custom_size != Some(frame.size) {
            raster.raster.rect = Some(frame.rect);
            raster.raster.custom_size = Some(frame.size);
        }
        if !keep_anchor {
            let flip_x = if raster.raster.flip_x { -1.0 } else { 1.0 };
            let flip_y = if raster.raster.flip_y { -1.0 } else { 1.0 };
            let anchor = Anchor(frame.anchor * Vec2::new(flip_x, flip_y));
            if raster.anchor != anchor {
                raster.anchor = anchor;
            }
        }
    }
}

/// One frame of an animated row: its source rect, the size it is drawn at,
/// and the anchor that puts it at its place in the logical frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedFrame {
    pub rect: Rect,
    pub size: Vec2,
    pub anchor: Vec2,
}

/// Place each frame of a row. `first_size` is the size the row's first frame
/// is drawn at: each frame is drawn at that scale. `cell` is the logical frame
/// the trim offsets are measured in. The centre of the logical frame is at
/// the sprite's origin, so a trimmed frame is drawn where the full frame had
/// it.
///
/// AMBITION_REVIEW(spatial): frame-local pixels (y down) to a normalized
/// sprite anchor (y up), so y is negated.
pub fn place_frames(rects: &[ambition_sprite_sheet::FrameRect], cell: Vec2, first_size: Vec2) -> Vec<PlacedFrame> {
    let Some(first) = rects.first() else {
        return Vec::new();
    };
    let scale = first_size / Vec2::new(first.w.max(1) as f32, first.h.max(1) as f32);
    rects
        .iter()
        .map(|r| {
            let trimmed = Vec2::new(r.w.max(1) as f32, r.h.max(1) as f32);
            // From the logical frame's centre to this frame's centre.
            let shift = Vec2::new(r.off.0 as f32, r.off.1 as f32) + trimmed * 0.5 - cell * 0.5;
            PlacedFrame {
                rect: frame_rect(r),
                size: trimmed * scale,
                anchor: Vec2::new(-shift.x / trimmed.x, shift.y / trimmed.y),
            }
        })
        .collect()
}

/// Projectile sprites render just in front of the player plane.
fn projectile_z() -> f32 {
    ambition_platformer2d_core::config::WORLD_Z_PLAYER + 2.0
}

/// One resolved, ready-to-spawn sprite for a projectile, plus the per-frame
/// behavior the refresh pass needs.
struct BuiltVisual {
    sprite: Sprite,
    anchor: Option<Anchor>,
    anim: Option<ProjectileFrameAnim>,
    /// See [`TurnsAboutPommel`].
    pommel: bool,
}

/// Bevy `Rect` for a manifest frame rect.
fn frame_rect(r: &ambition_sprite_sheet::FrameRect) -> Rect {
    Rect::from_corners(
        Vec2::new(r.x as f32, r.y as f32),
        Vec2::new((r.x + r.w) as f32, (r.y + r.h) as f32),
    )
}

/// Render size in px for the given descriptor + live body.
fn render_size(size: ProjectileRenderSize, body: Vec2, frame_aspect: f32) -> Vec2 {
    match size {
        ProjectileRenderSize::Body { min, scale } => {
            Vec2::new(body.x.max(min), body.y.max(min)) * scale
        }
        ProjectileRenderSize::FixedWidth(w) => Vec2::new(w, w / frame_aspect.max(0.0001)),
        ProjectileRenderSize::BodyWidth { scale } => {
            let w = body.x * scale;
            Vec2::new(w, w / frame_aspect.max(0.0001))
        }
    }
}

/// Pommel-anchor pivot (normalized, Bevy y-up) for a velocity-aligned blade, read
/// from the frame's `"pommel"` manifest anchor (frame-local px). Falls back to
/// center when absent.
///
/// AMBITION_REVIEW(spatial): frame-local pixel anchor → normalized sprite
/// anchor; y is negated because the sheet is y-down while Bevy anchors are y-up.
fn pommel_anchor(rect: &ambition_sprite_sheet::FrameRect) -> Anchor {
    let (fw, fh) = (rect.w as f32, rect.h as f32);
    match rect.anchors.get("pommel") {
        Some(p) if fw > 0.0 && fh > 0.0 => {
            Anchor(Vec2::new((p.x - fw * 0.5) / fw, -(p.y - fh * 0.5) / fh))
        }
        _ => Anchor::CENTER,
    }
}

/// Z-rotation that aligns a sprite's +X axis with `vel` (world, y-down).
///
/// AMBITION_REVIEW(spatial): Bevy +Y is up, sim +Y is down — flip Y before atan2.
fn velocity_aligned_angle(vel: ambition_platformer2d_core::Vec2) -> f32 {
    let (dx, dy) = (vel.x, -vel.y);
    if dx == 0.0 && dy == 0.0 {
        0.0
    } else {
        dy.atan2(dx)
    }
}

/// Build the sprite (and optional anchor / frame animator) for a freshly-spawned
/// projectile from its resolved art descriptor.
fn build_visual(sprite_content: &ambition_sprite_sheet::SpriteContent,
    view: &ProjectileView,
    art: &ProjectileArt,
    asset_server: &AssetServer,
    sheets: &SheetRegistry,
    tier: ambition_persistence::settings::TextureResolutionScale,
    energy: Option<&Handle<Image>>,
) -> Option<BuiltVisual> {
    let body = Vec2::new(view.size.x, view.size.y);
    let rgba = |c: [f32; 4]| Color::srgba(c[0], c[1], c[2], c[3]);

    Some(match &art.source {
        ProjectileArtSource::Line { .. } => return None,
        ProjectileArtSource::EnergyTinted { rgba: c } => {
            let size = render_size(art.size, body, 1.0);
            let mut sprite = match energy.cloned() {
                Some(image) => Sprite {
                    image,
                    color: rgba(*c),
                    custom_size: Some(size),
                    ..Default::default()
                },
                None => Sprite::from_color(rgba(*c), size),
            };
            sprite.flip_x = view.vel.x < 0.0;
            BuiltVisual {
                sprite,
                anchor: None,
                anim: None,
                pommel: false,
            }
        }
        ProjectileArtSource::SolidColor { rgba: c } => {
            let size = render_size(art.size, body, 1.0);
            let mut sprite = Sprite::from_color(rgba(*c), size);
            sprite.flip_x = view.vel.x < 0.0;
            BuiltVisual {
                sprite,
                anchor: None,
                anim: None,
                pommel: false,
            }
        }
        ProjectileArtSource::Image { path } => {
            let mut sprite = Sprite::from_image(load_sheet_image(Some(&sprite_content),
                asset_server,
                "projectile-art",
                path.clone(),
            ));
            sprite.custom_size = Some(render_size(art.size, body, 1.0));
            BuiltVisual {
                sprite,
                anchor: None,
                anim: None,
                pommel: false,
            }
        }
        ProjectileArtSource::Sheet {
            target,
            animation,
            animate,
        } => build_sheet_visual(&sprite_content,
            art.size,
            art.rotation,
            target,
            animation,
            *animate,
            Vec2::new(view.size.x, view.size.y),
            asset_server,
            sheets,
            tier,
        ),
    })
}

/// Build a spritesheet-backed visual: clip to the row's first frame (static) or
/// attach a [`ProjectileFrameAnim`] that cycles the row (animated). The image
/// path + frame rects come from the manifest, never hardcoded.
#[allow(clippy::too_many_arguments)]
fn build_sheet_visual(sprite_content: &ambition_sprite_sheet::SpriteContent,
    size: ProjectileRenderSize,
    rotation: ProjectileRotation,
    target: &str,
    animation: &str,
    animate: bool,
    // The body the art is sized against (a shot's box).
    body: Vec2,
    asset_server: &AssetServer,
    sheets: &SheetRegistry,
    tier: ambition_persistence::settings::TextureResolutionScale,
) -> BuiltVisual {
    // Resolve the sheet + the requested animation row from the manifest.
    let row_of = |record: Option<&'_ ambition_sprite_sheet::SheetRecord>| {
        record.and_then(|rec| Some((rec.clone(), rec.rows.iter().find(|r| r.animation == animation)?.clone())))
    };
    let (Some((record, row)), Some((_, full_row))) = (row_of(sheets.get_at_scale(target, tier.asset_id_suffix())), row_of(sheets.get(target))) else {
        // Missing sheet / row: fall back to a small magenta quad so the shot is
        // still visible (and the mistake obvious) rather than invisible.
        let size = render_size(size, body, 1.0);
        return BuiltVisual {
            sprite: Sprite::from_color(Color::srgb(1.0, 0.0, 1.0), size),
            anchor: None,
            anim: None,
            pommel: false,
        };
    };
    let frames: Vec<Rect> = row.rects.iter().map(frame_rect).collect();
    let first = frames.first().copied().unwrap_or(Rect::from_corners(
        Vec2::ZERO,
        Vec2::new(record.frame_width as f32, record.frame_height as f32),
    ));
    // The shape and the named anchors are the full-size record's: a tier rounds
    // its cells, and its anchors stay in full-size pixels.
    let shape = full_row.rects.first().map_or(first, frame_rect);
    let frame_aspect = (shape.width() / shape.height()).max(0.0001);
    let mut sprite = Sprite::from_image(load_sheet_image(Some(&sprite_content),
        asset_server,
        "projectile-art",
        ambition_asset_manager::platformer_assets::logical_asset_path("sprites", &record.image),
    ));
    sprite.custom_size = Some(render_size(size, body, frame_aspect));
    sprite.rect = Some(first);

    let anim = (animate && frames.len() > 1).then(|| ProjectileFrameAnim {
        frames: place_frames(
            &row.rects,
            Vec2::new(record.frame_width as f32, record.frame_height as f32),
            sprite.custom_size.unwrap_or(Vec2::ONE),
        ),
        frame_dur: row.duration_secs.max(1.0 / 1000.0),
        elapsed: 0.0,
        index: 0,
    });

    // A velocity-aligned blade whose sheet names a pommel turns about it. Any
    // other animated row has an anchor for each frame (the middle of the
    // logical frame), so it starts with its first frame's.
    let pommel = matches!(rotation, ProjectileRotation::VelocityAligned)
        && full_row.rects.first().is_some_and(|rect| rect.anchors.contains_key("pommel"));
    let anchor = if pommel {
        Some(pommel_anchor(&full_row.rects[0]))
    } else {
        anim.as_ref().and_then(|anim| anim.frames.first()).map(|frame| Anchor(frame.anchor))
    };

    BuiltVisual {
        sprite,
        anchor,
        anim,
        pommel,
    }
}

/// Spawn + maintain one persistent sprite for each in-flight projectile (player and enemy alike).
/// Runs after `step_projectiles`.
#[allow(clippy::too_many_arguments)]
/// Run condition of [`sync_projectile_visuals`]: a projectile's view exists
/// to draw, or a drawn visual exists to move or retire. With neither, both of
/// its loops are empty.
fn projectiles_or_their_visuals(
    views: Query<(), With<ProjectileView>>,
    visuals: Query<(), With<VisualProjectile>>,
) -> bool {
    !views.is_empty() || !visuals.is_empty()
}

pub(super) fn sync_projectile_visuals(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: Commands,
    // Each row is placed by the geometry of its own live room.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    presentation_time: ambition_time::PresentationTime,
    gravity: GravityCtx,
    asset_server: Res<AssetServer>,
    visual_catalog: Res<ProjectileVisualCatalog>,
    game_assets: Option<Res<GameAssets>>,
    active_session: Option<Res<ActiveSessionScope>>,
    // Projectiles that don't have a visual yet get one spawned.
    new_projectiles: Query<(Entity, &ProjectileView), Without<ProjectileVisualLink>>,
    // Live views for the per-frame transform refresh.
    bodies: Query<&ProjectileView>,
    mut visuals: Query<
        (
            Entity,
            &VisualProjectile,
            &ProjectileVisualId,
            Option<&mut ProjectileFrameAnim>,
            &mut PreparedSpriteFrame,
            Option<&mut Anchor>,
            &mut Transform,
            Option<&mut Sprite>,
            Has<TurnsAboutPommel>,
        ),
        With<ProjectileVisual>,
    >,
    quality: Option<Res<crate::quality::ResolvedVisualQuality>>,
) {
    let tier = crate::quality::sheet_tier(quality.as_deref());
    let sheets = ambition_sprite_sheet::baked_sheet_rons::current(&sprite_content).registry();
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    let energy = game_assets
        .as_deref()
        .and_then(|a| a.entities.get(EntitySprite::ProjectileEnergy));

    // Spawn one persistent visual per new projectile entity.
    for (proj_entity, view) in &new_projectiles {
        // The projectile is stamped with the room it was fired in. One whose
        // room cannot be told gets its visual when it can.
        let Some((room, world)) = rooms.room_of(proj_entity).and_then(|room| Some((room, rooms.in_room(room)?))) else {
            continue;
        };
        let art = visual_catalog.resolve(&view.visual_id);
        let Some(built) = build_visual(&sprite_content, view, &art, &asset_server, &sheets, tier, energy) else { continue; };
        let translation =
            ambition_platformer2d_core::config::world_to_bevy(&world.0, view.pos, projectile_z());
        let mut visual = commands.spawn_session_scoped(
            session_scope.in_room(Some(room)),
            (
                PreparedSpriteFrame { raster: built.sprite, anchor: built.anchor.unwrap_or(Anchor::CENTER) }.with_plane(),
                Transform::from_translation(translation),
                ProjectileVisual,
                ProjectileVisualId(view.visual_id.clone()),
                VisualProjectile(proj_entity),
                Name::new(format!("Projectile visual: {}", art.label)),
            ),
        );
        if let Some(anim) = built.anim {
            visual.insert(anim);
        }
        if built.pommel {
            visual.insert(TurnsAboutPommel);
        }
        let visual = visual.id();
        commands
            .entity(proj_entity)
            .insert(ProjectileVisualLink(visual));
    }

    // Refresh existing visuals from their live view; despawn orphans.
    let dt = presentation_time.scaled_dt();
    for (visual_entity, link, visual_id, anim, mut raster, anchor, mut transform, sprite, pommel) in &mut visuals {
        let Ok(view) = bodies.get(link.0) else {
            commands.entity(visual_entity).despawn();
            continue;
        };
        if matches!(visual_catalog.resolve(&view.visual_id).source, ProjectileArtSource::Line { .. }) {
            commands.entity(visual_entity).despawn();
            commands.entity(link.0).remove::<ProjectileVisualLink>();
            continue;
        }
        let Some(world) = rooms.of(link.0) else {
            continue;
        };
        transform.translation =
            ambition_platformer2d_core::config::world_to_bevy(&world.0, view.pos, projectile_z());

        let rotation = visual_catalog.rotation(visual_id.as_str());
        match rotation {
            ProjectileRotation::FlipToTravel => {
                let flipped = view.vel.x < 0.0;
                if raster.raster.flip_x != flipped {
                    raster.raster.flip_x = flipped;
                }
            }
            ProjectileRotation::GravityUpright => {
                transform.rotation =
                    Quat::from_rotation_z(gravity_upright_angle(
                        gravity.dir_at(rooms.room_of(link.0), view.pos),
                    ));
            }
            ProjectileRotation::VelocityAligned => {
                transform.rotation = Quat::from_rotation_z(velocity_aligned_angle(view.vel));
                // A shot that flies toward -x is turned past the vertical, so
                // its art is upside down. Mirrored top to bottom about its
                // own axis, its top is up again.
                let mirrored = view.vel.x < 0.0;
                if raster.raster.flip_y != mirrored {
                    raster.raster.flip_y = mirrored;
                    // The image is mirrored about the middle of the sprite;
                    // a pommel that is not on that middle goes with it.
                    if pommel {
                        raster.anchor.0.y = -raster.anchor.0.y;
                    }
                }
            }
        }

        if let Some(mut anim) = anim {
            anim.advance(dt, &mut raster, pommel);
        }
        PreparedSpriteFrame::bind_changes(&raster, sprite, anchor);
    }
}

/// The look of a body's charge at each tier (`projectile_visuals.ron`).
const CHARGE_LOOKS: [&str; 3] = ["robot_charge_0", "robot_charge_1", "robot_charge_2"];

/// One body's charge, drawn while its fire button is held: the row of its
/// tier, animated, at its hand. Kept from frame to frame (it animates), and
/// rebuilt when the tier changes.
#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct PlayerChargeVisual {
    owner: Entity,
    tier: u8,
}

/// Draw each player's charge while the fire button is held (before a
/// Hadouken motion commits): authored art, by tier (Jon, 2026-10-21: "when
/// you charge it up it is still a boring looking square"). Player-only: it is
/// not projectile art, though its looks live in the projectile catalog.
#[allow(clippy::too_many_arguments)]
/// Run condition of [`sync_projectile_charge_visuals`]: a player is charging
/// a shot, or a charge visual exists to move or retire.
fn a_charge_or_its_visual(
    players: Query<&ambition_sim_view::BodyPoseView, With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>>,
    visuals: Query<(), With<PlayerChargeVisual>>,
) -> bool {
    !visuals.is_empty() || players.iter().any(|pose| pose.charge_tier.is_some())
}

fn sync_projectile_charge_visuals(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: Commands,
    // Each row is placed by the geometry of its own live room.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    active_session: Option<Res<ActiveSessionScope>>,
    presentation_time: ambition_time::PresentationTime,
    asset_server: Res<AssetServer>,
    visual_catalog: Res<ProjectileVisualCatalog>,
    // Sim-built pose read model: charge tier and body geometry, with no live
    // cluster or projectile-state reads.
    player_q: Query<
        (
            Entity,
            &ambition_sim_view::BodyPoseView,
            Option<&ambition_sim_view::PresentedPose>,
        ),
        With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    >,
    mut existing: Query<(
        Entity, &PlayerChargeVisual, &mut Transform, &mut PreparedSpriteFrame,
        Option<&mut Sprite>, Option<&mut ProjectileFrameAnim>, Option<&mut Anchor>,
    )>,
    quality: Option<Res<crate::quality::ResolvedVisualQuality>>,
) {
    let texture_tier = crate::quality::sheet_tier(quality.as_deref());
    let sheets = ambition_sprite_sheet::baked_sheet_rons::current(&sprite_content).registry();
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    let dt = presentation_time.scaled_dt();
    // Who charges now, at which tier, and where its charge hangs.
    let mut charging: Vec<(Entity, u8, ambition_platformer2d_core::Vec2, bool)> = Vec::new();
    for (player, pose, presented) in &player_q {
        let (Some(tier), Some(offset)) = (pose.charge_tier, pose.charge_offset) else {
            continue;
        };
        // The charge hangs where its shot will be born (`charge_offset`), on
        // the presented body.
        let body_pos = ambition_sim_view::presented_pose::draw_pos(pose, presented);
        let facing = if pose.facing.abs() < f32::EPSILON { 1.0 } else { pose.facing.signum() };
        charging.push((player, tier.min(2), body_pos + offset, facing < 0.0));
    }
    // Keep, move and animate a charge that goes on; drop one that ended or
    // changed tier.
    for (entity, visual, mut transform, mut raster, sprite, anim, anchor) in &mut existing {
        let Some(&(_, tier, at, flip)) = charging.iter().find(|(owner, ..)| *owner == visual.owner) else {
            commands.entity(entity).despawn();
            continue;
        };
        if tier != visual.tier {
            commands.entity(entity).despawn();
            continue;
        }
        let Some(world) = rooms.of(visual.owner) else {
            continue;
        };
        transform.translation = ambition_platformer2d_core::config::world_to_bevy(
            &world.0,
            at,
            ambition_platformer2d_core::config::WORLD_Z_PLAYER + 1.5,
        );
        if raster.raster.flip_x != flip {
            raster.raster.flip_x = flip;
        }
        if let Some(mut anim) = anim {
            anim.advance(dt, &mut raster, false);
        }
        PreparedSpriteFrame::bind_changes(&raster, sprite, anchor);
    }
    // Start a charge's art the frame it begins (or changes tier).
    for (player, tier, at, flip) in charging {
        let kept = existing.iter().any(|(_, visual, ..)| visual.owner == player && visual.tier == tier);
        if kept {
            continue;
        }
        let Some((room, world)) = rooms.room_of(player).and_then(|room| Some((room, rooms.in_room(room)?))) else {
            continue;
        };
        let art = visual_catalog.resolve(CHARGE_LOOKS[tier as usize]);
        let ProjectileArtSource::Sheet { target, animation, animate } = &art.source else {
            continue;
        };
        let mut built =
            build_sheet_visual(&sprite_content, art.size, art.rotation, target, animation, *animate, Vec2::splat(16.0), &asset_server, &sheets, texture_tier);
        built.sprite.flip_x = flip;
        let mut visual = commands.spawn_session_scoped(
            session_scope.in_room(Some(room)),
            (
                PreparedSpriteFrame { raster: built.sprite, anchor: built.anchor.unwrap_or(Anchor::CENTER) }.with_plane(),
                Transform::from_translation(ambition_platformer2d_core::config::world_to_bevy(
                    &world.0,
                    at,
                    ambition_platformer2d_core::config::WORLD_Z_PLAYER + 1.5,
                )),
                PlayerChargeVisual { owner: player, tier },
                // Which body this draws for, in the shared spelling the portal
                // compositor reads: the charge is cut with its body's hand.
                ambition_platformer2d_shared_tangle::lifecycle::PresentationOf(player),
                Name::new("Player projectile charge"),
            ),
        );
        if let Some(anim) = built.anim {
            visual.insert(anim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trimmed(x: i32, w: i32, h: i32, off: (i32, i32)) -> ambition_sprite_sheet::FrameRect {
        ambition_sprite_sheet::FrameRect { x, y: 0, w, h, page: 0, off, anchors: Default::default() }
    }

    /// A saber that spins in a 100 px logical frame: flat in its first frame
    /// and upright in its second. Each is drawn at its own size and at one
    /// scale, and the logical frame's centre stays at the sprite's origin.
    #[test]
    fn each_trimmed_frame_is_drawn_at_its_own_size_and_place() {
        let rects = [trimmed(0, 80, 20, (10, 40)), trimmed(80, 20, 80, (50, 10))];
        let placed = place_frames(&rects, Vec2::splat(100.0), Vec2::new(160.0, 40.0));
        assert_eq!(placed[0].size, Vec2::new(160.0, 40.0));
        assert_eq!(placed[1].size, Vec2::new(40.0, 160.0), "the upright frame is drawn in the flat frame's box");
        // The first frame is centred in the logical frame: no shift.
        assert_eq!(placed[0].anchor, Vec2::ZERO);
        // The second frame's centre is 10 px right of the logical centre and
        // level with it: the sprite is shifted right by half its own width.
        assert_eq!(placed[1].anchor, Vec2::new(-0.5, 0.0));
    }

    #[test]
    fn an_animated_projectile_keeps_its_crop_and_pivot_without_a_plane_draw() {
        let rects = [trimmed(0, 80, 20, (10, 40)), trimmed(80, 20, 80, (65, 10))];
        let frames = place_frames(&rects, Vec2::splat(100.0), Vec2::new(160.0, 40.0));
        let expected = frames[1];
        let mut world = World::new();
        let projectile = world.spawn((
            PreparedSpriteFrame::centered(Sprite { flip_x: true, ..default() }),
            ProjectileFrameAnim { frames, frame_dur: 0.1, elapsed: 0.0, index: 0 },
        )).id();
        let mut frames = world.query::<(&mut PreparedSpriteFrame, &mut ProjectileFrameAnim)>();
        let (mut art, mut animate) = frames.get_mut(&mut world, projectile).unwrap();
        animate.advance(0.15, &mut art, false);
        assert_eq!(art.raster.rect, Some(expected.rect));
        assert_eq!(art.raster.custom_size, Some(expected.size));
        assert_eq!(art.anchor.0, expected.anchor * Vec2::new(-1.0, 1.0));
        assert!(world.get::<Sprite>(projectile).is_none());
    }

    /// A shot loads the page of the device's tier (the Android package has no
    /// full-size page of a sheet with smaller tiers), and is drawn at the same
    /// size and about the same pommel as at full size.
    #[test]
    fn a_shot_loads_the_page_of_the_devices_tier_and_keeps_its_size_and_pivot() {
        use ambition_persistence::settings::TextureResolutionScale as Tier;
        let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let sheets = ambition_sprite_sheet::baked_sheet_registry(&sprite_content);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        let shot = |tier| {
            let built = build_sheet_visual(
                &sprite_content, ProjectileRenderSize::FixedWidth(90.0), ProjectileRotation::VelocityAligned,
                "lasersword", "idle", false, Vec2::splat(16.0), &server, &sheets, tier,
            );
            let page = server.get_path(&built.sprite.image).expect("the page has a path").to_string();
            (page, built.sprite.rect.unwrap(), built.sprite.custom_size, built.anchor.unwrap().0, built.pommel)
        };
        let (full_page, full_rect, full_size, full_anchor, pommel) = shot(Tier::Full);
        assert!(pommel && full_page.contains("/full/"), "control: {full_page}");
        for (tier, folder) in [(Tier::Half, "/half/"), (Tier::Quarter, "/quarter/"), (Tier::Potato, "/potato/")] {
            let (page, rect, size, anchor, pommel) = shot(tier);
            assert!(page.contains(folder), "{tier:?} loads {page}");
            assert!(rect.width() < full_rect.width(), "{tier:?} crops the full-size cell");
            assert_eq!((size, anchor, pommel), (full_size, full_anchor, true), "{tier:?} moved the blade");
        }
    }

    /// An untrimmed row is drawn as before: each frame the first frame's size,
    /// with no shift.
    #[test]
    fn an_untrimmed_row_is_not_moved() {
        let rects = [trimmed(0, 64, 64, (0, 0)), trimmed(64, 64, 64, (0, 0))];
        for frame in place_frames(&rects, Vec2::splat(64.0), Vec2::splat(38.0)) {
            assert_eq!((frame.size, frame.anchor), (Vec2::splat(38.0), Vec2::ZERO));
        }
    }
}
