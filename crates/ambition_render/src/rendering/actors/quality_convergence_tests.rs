//! A live quality change must reach the bodies already on screen.
//!
//! `ambition_platformer2d_actor::character_runtime` guards the engine
//! side: retire a stale realization and re-materialize it at the applied tier.
//! This file guards what a participant sees: a body bound to the old
//! realization rebinds to the new one on the same entity, keeps its identity,
//! and the old image is freed.
//!
//! A rebind that works only on the frame `GameAssets` changed is not
//! convergence. The new pages load through `asset_server.load`, so they arrive
//! some frames later, after the one-frame `is_changed()` window.

use bevy::prelude::*;

use ambition_persistence::settings::{TextureResolutionScale, VisualQualityProfile};
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator, CharacterSpriteAsset, CharacterSpritePage};
use ambition_sprite_sheet::game_assets::GameAssets;

use super::{BoundSpriteQuality, PlayerSpriteCharacter};
use crate::quality::ResolvedVisualQuality;
use crate::rendering::primitives::{FeatureVisual, PlayerVisual};
use crate::rendering::PreparedSpriteFrame;

const ACTOR_ID: &str = "probe_actor";
const ACTOR_NAME: &str = "Probe Actor";
/// The character the probe actor wears: its sheet's one key.
const ACTOR_CHARACTER: &str = "probe_character";
const PLAYER_ID: &str = "player_robot_v3";

fn asset_app() -> App {
    let mut app = App::new();
    app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
    app.add_plugins(bevy::asset::AssetPlugin::default());
    app.init_asset::<Image>();
    app.init_asset::<bevy::image::TextureAtlasLayout>();
    app
}

fn quality(profile: VisualQualityProfile) -> ResolvedVisualQuality {
    ResolvedVisualQuality {
        profile,
        budget: ambition_persistence::settings::VisualQualityBudget::for_profile(profile),
    }
}

/// A realization at `tier` whose page-0 image is reserved but not present.
///
/// This is a fresh `asset_server.load` before decode finishes. The binders skip
/// a sheet whose texture is not present, so a fixture with the image already
/// present would test only the same-frame case.
fn a_pending_realization(app: &mut App, tier: TextureResolutionScale) -> CharacterSpriteAsset {
    app.init_resource::<ambition_sprite_sheet::SpriteContent>();
    let sprite_content = app.world().resource::<ambition_sprite_sheet::SpriteContent>().clone();
    use ambition_sprite_sheet::character::sheets::{try_load_spec_for_target, SheetTuning};

    let spec = try_load_spec_for_target(&sprite_content, "robot", &SheetTuning::new(1.0, 1))
        .expect("the baked `robot` sheet record is present");
    let texture = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .reserve_handle();
    let layout = app
        .world_mut()
        .resource_mut::<Assets<bevy::image::TextureAtlasLayout>>()
        .add(bevy::image::TextureAtlasLayout::new_empty(
            bevy::math::UVec2::splat(128),
        ));
    CharacterSpriteAsset {
        texture: texture.clone(),
        layout: layout.clone(),
        spec,
        pages: vec![CharacterSpritePage { texture, layout }],
        // The fixture gets the tier it asks for: these tests are about
        // convergence, not fallback.
        requested_tier: tier,
        resolved_tier: tier,
        rigged: None,
    }
}

/// The decode finishes.
fn the_image_lands(app: &mut App, asset: &CharacterSpriteAsset) {
    let id = asset.texture.id();
    let _ = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .insert(id, Image::default());
}

fn start_walk_clip(app: &mut App, body: Entity) -> usize {
    let mut animator = app.world_mut().get_mut::<CharacterAnimator>(body).unwrap();
    animator.request_loop(["walk"], CharacterAnim::Walk);
    let slot = animator.showing_clip().unwrap();
    let frames = animator.spec.frame_count_at(slot);
    assert!(frames > 1);
    let seconds_per_frame = animator.spec.duration_secs_at(slot) / frames as f32;
    animator.tick(seconds_per_frame * 1.25);
    assert_eq!(animator.frame, 1);
    slot
}

fn assert_walk_clip_continues(app: &App, body: Entity, slot: usize) {
    let animator = app.world().get::<CharacterAnimator>(body).unwrap();
    assert_eq!(animator.showing_clip(), Some(slot));
    assert_eq!(animator.frame, 1);
    assert!((animator.frame_phase() - 0.25).abs() < 0.0001);
    let frame = app.world().get::<PreparedSpriteFrame>(body).unwrap();
    assert_eq!(frame.raster.texture_atlas.as_ref().unwrap().index, animator.atlas_index());
    if let Some(sprite) = app.world().get::<Sprite>(body) {
        assert_eq!(sprite.texture_atlas, frame.raster.texture_atlas);
    }
}

fn a_feature_view() -> ambition_sim_view::FeatureView {
    ambition_sim_view::FeatureView {
        pos: ambition_platformer2d_core::Vec2::new(64.0, 64.0),
        size: ambition_platformer2d_core::Vec2::new(96.0, 128.0),
        kind: FeatureVisualKind::Actor,
        visible: true,
        submerged: false,
        wire_anchor: None,
        grab_reach: None,
        capture_roll: 0.0,
        line_anchor: None,
        limb_host: None,
        depth_plane: Default::default(),
        flash: false,
        breakable_state: None,
        chest_opened: false,
        fighting: true,
        switch_on: false,
        material: Default::default(),
        alive: true,
        hit_flash_secs: 0.0,
        parry_flash_secs: 0.0,
        hp_current: 40,
        hp_max: 40,
        crack_origin: None,
        training_dummy: false,
        armored: false,
        hit_strength: 0.0,
        unhittable: false,
        defense_cues: ambition_sim_view::DefenseCueCauses::NONE,
        sprite_offset: None,
        room: None,
        order: Default::default(),
    }
}

/// An actor that changes the character it wears, and keeps its size, is drawn
/// from the art of the new character.
///
/// Jeff Hinter and his armor are one body of one size (2026-10-13): the kind,
/// the footprint and the tier of the binding stayed the same, so the binder
/// had nothing to do and the Hall kept the man with no armor on the screen.
#[test]
fn an_actor_that_wears_another_character_of_its_size_is_bound_to_that_art() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    const OTHER_CHARACTER: &str = "probe_character_armored";
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::High));

    let own = a_pending_realization(&mut app, TextureResolutionScale::Full);
    the_image_lands(&mut app, &own);
    let own_image = own.texture.id();
    let other = a_pending_realization(&mut app, TextureResolutionScale::Full);
    the_image_lands(&mut app, &other);
    let other_image = other.texture.id();
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, ACTOR_CHARACTER, own);
    assets.characters.publish(&sprite_content, OTHER_CHARACTER, other);
    app.insert_resource(assets);

    app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
        ACTOR_ID.to_string(),
        a_feature_view(),
    )]));
    let wearing = |character: &str| {
        ambition_sim_view::ActorRenderIndex::from_rows([(
            ACTOR_ID.to_string(),
            ambition_sim_view::ActorRenderView {
                room: None,
                sprite_character_id: Some(character.to_string()),
                name: ACTOR_NAME.to_string(),
                is_sandbag: false,
                render_size: None,
                skin_fit: None,
                dream_seed: None,
                geometry: ambition_sim_view::PoseGeometry::Settled,
            },
        )])
    };
    app.insert_resource(wearing(ACTOR_CHARACTER));
    app.insert_resource(ambition_sim_view::BossRenderIndex::default());
    app.add_systems(Update, super::upgrade_actor_sprites);

    let body = app
        .world_mut()
        .spawn(FeatureVisual {
            id: ACTOR_ID.to_string(),
        })
        .id();
    app.update();
    assert_eq!(app.world().get::<Sprite>(body).map(|s| s.image.id()), Some(own_image));

    // The same body, the same footprint, the same tier: only the character.
    app.insert_resource(wearing(OTHER_CHARACTER));
    app.update();
    assert_eq!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(other_image),
        "the body wears another character and is still drawn from the art of the first"
    );
    assert_eq!(
        app.world().get::<super::BoundActorArt>(body),
        Some(&super::BoundActorArt(OTHER_CHARACTER.to_string())),
    );

    // And nothing is bound again while it wears the same character.
    let changed_before = app.world().entity(body).get_change_ticks::<Sprite>().map(|t| t.changed);
    app.update();
    assert_eq!(
        app.world().entity(body).get_change_ticks::<Sprite>().map(|t| t.changed),
        changed_before,
        "a body that wears the same character was bound again"
    );
}

/// An actor body converges to the realization the table now holds.
///
/// Medium (Half) to High (Full): the same entity, with the same feature and
/// actor identity, is drawn from the Full realization. The Half image is
/// removed from `Assets<Image>`.
#[test]
fn an_actor_body_converges_to_the_new_tier_and_the_old_image_dies() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Medium));
    #[cfg(feature = "card_view")]
    app.insert_resource(crate::rendering::card_view::CardViewSettings::for_game(
        crate::rendering::card_view::CardViewMode::SideOn,
    ));

    let half = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &half);
    let half_image = half.texture.id();
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, ACTOR_CHARACTER, half);
    app.insert_resource(assets);

    app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
        ACTOR_ID.to_string(),
        a_feature_view(),
    )]));
    app.insert_resource(ambition_sim_view::ActorRenderIndex::from_rows([(
        ACTOR_ID.to_string(),
        ambition_sim_view::ActorRenderView {
            room: None,
            sprite_character_id: Some(ACTOR_CHARACTER.to_string()),
            name: ACTOR_NAME.to_string(),
            is_sandbag: false,
            render_size: None,
            skin_fit: None,
            dream_seed: None,
            geometry: ambition_sim_view::PoseGeometry::Settled,
        },
    )]));
    app.insert_resource(ambition_sim_view::BossRenderIndex::default());
    app.add_systems(Update, super::upgrade_actor_sprites);

    let body = app
        .world_mut()
        .spawn(FeatureVisual {
            id: ACTOR_ID.to_string(),
        })
        .id();
    app.update();
    assert_eq!(
        app.world().get::<PreparedSpriteFrame>(body).map(|frame| frame.raster.image.id()),
        Some(half_image),
        "the fixture must START bound to the half realization"
    );
    let walk = start_walk_clip(&mut app, body);

    let full = a_pending_realization(&mut app, TextureResolutionScale::Full);
    let full_image = full.texture.id();
    app.insert_resource(quality(VisualQualityProfile::High));
    app.world_mut()
        .resource_mut::<GameAssets>()
        .characters
        .publish(&sprite_content, ACTOR_CHARACTER, full.clone());
    app.update();

    // `GameAssets` changed a frame ago; the decode finishes now. A binder
    // gated on `is_changed()` never looks again.
    the_image_lands(&mut app, &full);
    drop(full);
    app.update();

    assert_eq!(
        app.world().get::<PreparedSpriteFrame>(body).map(|frame| frame.raster.image.id()),
        Some(full_image),
        "a body must converge to the applied tier even when its image lands after \
         the frame the table changed on"
    );
    assert_eq!(
        app.world().get::<BoundSpriteQuality>(body).map(|q| q.scale),
        Some(TextureResolutionScale::Full),
    );
    assert_walk_clip_continues(&app, body, walk);
    #[cfg(feature = "card_view")]
    assert!(app.world().get::<Sprite>(body).is_none());
    // Same entity, same feature. Only the realization moved.
    assert_eq!(
        app.world().get::<FeatureVisual>(body).map(|v| v.id.clone()),
        Some(ACTOR_ID.to_string()),
    );

    // Nothing live references the old image. There is no evictor: the table
    // and the body dropped their handles, so Bevy frees the image.
    app.update();
    assert!(
        app.world()
            .resource::<Assets<Image>>()
            .get(half_image)
            .is_none(),
        "the half-tier image is still resident, so residency did not FALL — \
         something is holding a strong handle to the retired realization"
    );
}

/// The controlled body takes the same path, through its own binder.
#[test]
fn the_player_body_converges_to_the_new_tier_and_the_old_image_dies() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Medium));

    let half = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &half);
    let half_image = half.texture.id();
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, PLAYER_ID, half);
    app.insert_resource(assets);
    app.add_systems(Update, super::refresh_player_sprites_for_resident_quality);

    let body = app
        .world_mut()
        .spawn((
            PlayerVisual,
            ambition_sim_view::BodyPoseView::default(),
            PlayerSpriteCharacter {
                id: PLAYER_ID.to_string(),
            },
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(half_image),
        "the fixture must START bound to the half realization"
    );
    let walk = start_walk_clip(&mut app, body);

    let full = a_pending_realization(&mut app, TextureResolutionScale::Full);
    let full_image = full.texture.id();
    app.insert_resource(quality(VisualQualityProfile::High));
    app.world_mut()
        .resource_mut::<GameAssets>()
        .characters
        .publish(&sprite_content, PLAYER_ID, full.clone());
    app.update();

    the_image_lands(&mut app, &full);
    drop(full);
    app.update();

    assert_eq!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(full_image),
        "the controlled body must converge too, on a later frame than the change"
    );
    assert_walk_clip_continues(&app, body, walk);
    assert_eq!(
        app.world()
            .get::<PlayerSpriteCharacter>(body)
            .map(|c| c.id.clone()),
        Some(PLAYER_ID.to_string()),
        "the body still wears the same character: only its realization moved"
    );

    app.update();
    assert!(
        app.world()
            .resource::<Assets<Image>>()
            .get(half_image)
            .is_none(),
        "the half-tier image is still resident after the player rebound"
    );
}

/// The same pages with new frame rects: a sheet generation that moved a
/// sheet's rects realizes it again at the same tier, from the same page path
/// (so the same image handle), with its own atlas layout.
fn the_same_pages_with_new_rects(app: &mut App, was: &CharacterSpriteAsset) -> CharacterSpriteAsset {
    let layout = app
        .world_mut()
        .resource_mut::<Assets<bevy::image::TextureAtlasLayout>>()
        .add(bevy::image::TextureAtlasLayout::new_empty(bevy::math::UVec2::splat(256)));
    CharacterSpriteAsset {
        layout: layout.clone(),
        pages: vec![CharacterSpritePage { texture: was.texture.clone(), layout }],
        ..was.clone()
    }
}

fn atlas_layout(app: &App, body: Entity) -> Option<AssetId<bevy::image::TextureAtlasLayout>> {
    app.world().get::<Sprite>(body).and_then(|sprite| sprite.texture_atlas.as_ref()).map(|atlas| atlas.layout.id())
}

/// A body bound to a realization binds again to the next one at the same
/// tier: the actor binder and the controlled body's refresh both compare the
/// realization, not only its tier.
#[test]
fn a_body_binds_again_to_a_new_realization_at_the_same_tier() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Medium));
    let half = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &half);
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, ACTOR_CHARACTER, half.clone());
    assets.characters.publish(&sprite_content, PLAYER_ID, half.clone());
    app.insert_resource(assets);
    app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(ACTOR_ID.to_string(), a_feature_view())]));
    app.insert_resource(ambition_sim_view::ActorRenderIndex::from_rows([(
        ACTOR_ID.to_string(),
        ambition_sim_view::ActorRenderView {
            room: None,
            sprite_character_id: Some(ACTOR_CHARACTER.to_string()),
            name: ACTOR_NAME.to_string(),
            is_sandbag: false,
            render_size: None,
            skin_fit: None,
            dream_seed: None,
            geometry: ambition_sim_view::PoseGeometry::Settled,
        },
    )]));
    app.insert_resource(ambition_sim_view::BossRenderIndex::default());
    app.add_systems(Update, (super::upgrade_actor_sprites, super::refresh_player_sprites_for_resident_quality));
    let actor = app.world_mut().spawn(FeatureVisual { id: ACTOR_ID.to_string() }).id();
    let player = app
        .world_mut()
        .spawn((PlayerVisual, ambition_sim_view::BodyPoseView::default(), PlayerSpriteCharacter { id: PLAYER_ID.to_string() }))
        .id();
    app.update();
    let old = Some(half.layout.id());
    assert_eq!((atlas_layout(&app, actor), atlas_layout(&app, player)), (old, old), "the premise: both bodies are bound to the first realization");

    let moved = the_same_pages_with_new_rects(&mut app, &half);
    let mut assets = app.world_mut().resource_mut::<GameAssets>();
    assets.characters.publish(&sprite_content, ACTOR_CHARACTER, moved.clone());
    assets.characters.publish(&sprite_content, PLAYER_ID, moved.clone());
    app.update();
    let new = Some(moved.layout.id());
    assert_eq!(
        (atlas_layout(&app, actor), atlas_layout(&app, player)),
        (new, new),
        "a body keeps the frame rects of a realization of the same tier that was replaced"
    );
}

/// A profile change that keeps the tier must not rebind the sprite.
///
/// `Low` and `Medium` use the same `Half` pixels. A binder keyed on the
/// profile, or on "`GameAssets` changed", would rebuild the sprite and reset
/// the animation cursor for no reason.
#[test]
fn a_profile_change_that_keeps_the_tier_does_not_rebind() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Low));

    let half = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &half);
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, PLAYER_ID, half);
    app.insert_resource(assets);
    app.add_systems(Update, super::refresh_player_sprites_for_resident_quality);

    let body = app
        .world_mut()
        .spawn((
            PlayerVisual,
            ambition_sim_view::BodyPoseView::default(),
            PlayerSpriteCharacter {
                id: PLAYER_ID.to_string(),
            },
        ))
        .id();
    app.update();
    app.world_mut()
        .get_mut::<ambition_sprite_sheet::character::CharacterAnimator>(body)
        .expect("bound")
        .frame = 7;

    app.insert_resource(quality(VisualQualityProfile::Medium));
    // Touch the table, like an unrelated asset reload.
    app.world_mut().resource_mut::<GameAssets>();
    app.update();
    app.update();

    assert_eq!(
        app.world()
            .get::<ambition_sprite_sheet::character::CharacterAnimator>(body)
            .expect("still bound")
            .frame,
        7,
        "the resident realization did not move, so neither should the presentation"
    );
}

/// A spawn's art identity names its art.
///
/// Barks, hurt feedback, sprite-derived collision, and authored attack volumes
/// all resolve through `sprite_character_id`. The sheet must too, not the
/// display name. Otherwise `EnemySpawnSpec::character_id` cannot separate a
/// label from its art, and the spawn draws the placeholder.
#[test]
fn an_actor_binds_the_sheet_of_its_character_id_not_its_display_name() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Low));
    let mut assets = GameAssets::default();
    let art = a_pending_realization(&mut app, TextureResolutionScale::Full);
    the_image_lands(&mut app, &art);
    let art_image = art.texture.id();
    // Registered under the catalog id only. Nothing answers to the label.
    assets.characters.publish(&sprite_content, "catalog_identity", art);
    app.insert_resource(assets);

    app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
        ACTOR_ID.to_string(),
        a_feature_view(),
    )]));
    app.insert_resource(ambition_sim_view::ActorRenderIndex::from_rows([(
        ACTOR_ID.to_string(),
        ambition_sim_view::ActorRenderView {
            room: None,
            sprite_character_id: Some("catalog_identity".to_string()),
            // Not a registered sheet: a binder that preferred the label would
            // draw the placeholder.
            name: "A Label Nobody Registered".to_string(),
            is_sandbag: false,
            render_size: None,
            skin_fit: None,
            dream_seed: None,
            geometry: ambition_sim_view::PoseGeometry::Settled,
        },
    )]));
    app.insert_resource(ambition_sim_view::BossRenderIndex::default());
    app.add_systems(Update, super::upgrade_actor_sprites);

    let body = app
        .world_mut()
        .spawn(FeatureVisual {
            id: ACTOR_ID.to_string(),
        })
        .id();
    app.update();

    assert_eq!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(art_image),
        "the body must wear the art its character_id names"
    );
}

/// An actor with no `sprite_character_id` draws the placeholder, even when a
/// sheet is published under its display name. A display name is not a key
/// (D166): the binder asked it as a fallback, and over `app_it` and five
/// rendered rooms that fallback was never taken (2026-10-03).
#[test]
fn an_actor_without_a_character_id_does_not_bind_by_its_display_name() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Low));
    let mut assets = GameAssets::default();
    let art = a_pending_realization(&mut app, TextureResolutionScale::Full);
    the_image_lands(&mut app, &art);
    let art_image = art.texture.id();
    assets.characters.publish(&sprite_content, ACTOR_NAME, art);
    app.insert_resource(assets);

    app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
        ACTOR_ID.to_string(),
        a_feature_view(),
    )]));
    app.insert_resource(ambition_sim_view::ActorRenderIndex::from_rows([(
        ACTOR_ID.to_string(),
        ambition_sim_view::ActorRenderView {
            room: None,
            sprite_character_id: None,
            name: ACTOR_NAME.to_string(),
            is_sandbag: false,
            render_size: None,
            skin_fit: None,
            dream_seed: None,
            geometry: ambition_sim_view::PoseGeometry::Settled,
        },
    )]));
    app.insert_resource(ambition_sim_view::BossRenderIndex::default());
    app.add_systems(Update, super::upgrade_actor_sprites);

    let body = app
        .world_mut()
        .spawn(FeatureVisual {
            id: ACTOR_ID.to_string(),
        })
        .id();
    app.update();

    assert_ne!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(art_image),
        "an actor with no character_id was bound the sheet under its display name"
    );
}

#[test]
fn enabling_a_prop_keeps_its_intact_sheet_and_foreground_order() {
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
    use ambition_platformer2d_world::rooms::{PropDraw, PropSpec};
    use ambition_sim_view::{DynamicFeatureFact, DynamicFeatureViews, FeatureSheet};
    use bevy::sprite::Anchor;
    use crate::rendering::primitives::PropVisual;

    let mut app = asset_app();
    let art = a_pending_realization(&mut app, TextureResolutionScale::Full);
    let image = art.texture.id();
    the_image_lands(&mut app, &art);
    let mut assets = GameAssets::default();
    assets.characters.props.insert("fixture".into(), art);
    let room = ae::World::new("prop_probe", ae::Vec2::splat(400.0), ae::Vec2::ZERO, vec![]);
    let prop = PropSpec {
        id: "inert".into(), name: "Fixture".into(), kind: "fixture".into(),
        pos: ae::Vec2::new(120.0, 110.0), size: ae::Vec2::new(37.0, 52.0),
        rotation_radians: 0.0,
        flip_x: false, flip_y: true, draw: PropDraw::Enclosure, draw_order: Some(4), scenery_depth: None, present_when: None,
    };
    crate::rendering::world::spawn_room_prop(
        &mut app.world_mut().commands(), SessionSpawnScope::UNSCOPED, &room, &prop, 0, Some(&assets), None, Default::default(),
    );
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
    let live = LiveRoomInstance::ACTIVATION;
    app.world_mut().spawn((RoomInstanceRoot, live, ae::RoomGeometry(room)));
    let active = DynamicFeatureFact {
        object: None,
        fracture_progress: Default::default(),
        fracture_style: None,
        id: "enabled".into(), label: prop.name.clone(), family: "Breakable",
        pos: prop.pos, size: prop.size, visual_kind: FeatureVisualKind::Breakable,
        fighting: false, sprite_key: None, sheet: Some(FeatureSheet::Prop(prop.appearance(0))),
        entrance: None, room: Some(live),
    };
    let mut view = a_feature_view();
    view.pos = prop.pos;
    view.size = prop.size;
    view.kind = FeatureVisualKind::Breakable;
    view.room = Some(live);
    let make_index = |view| ambition_sim_view::FeatureViewIndex::from_rows([("enabled".into(), view)]);
    app.insert_resource(make_index(view.clone()));
    app.init_resource::<ambition_sim_view::PresentedFeaturePoses>();
    app.insert_resource(assets);
    app.insert_resource(DynamicFeatureViews(vec![active]));
    app.add_systems(Update, (crate::rendering::features::spawn_dynamic_feature_visuals, super::sync_visuals).chain());
    app.update();

    let world = app.world_mut();
    let mut props = world.query::<(Entity, &PropVisual, &Sprite, &Transform, &Anchor)>();
    let (_, _, sprite, transform, anchor) = props.iter(world).find(|row| row.1.id == "inert").unwrap();
    assert_eq!(sprite.image.id(), image);
    assert!(sprite.flip_y);
    assert!(transform.translation.z > ae::config::WORLD_Z_PLAYER);
    let (active_entity, _, active, placed, active_anchor) =
        props.iter(world).find(|row| row.1.id == "enabled").unwrap();
    assert_eq!(active.image, sprite.image);
    assert_eq!(active.texture_atlas, sprite.texture_atlas);
    assert_eq!(active.color, sprite.color);
    assert_eq!(active.rect, sprite.rect);
    assert_eq!(active.custom_size, sprite.custom_size);
    assert_eq!(active.flip_y, sprite.flip_y);
    assert_eq!(active_anchor.0, anchor.0);
    assert_eq!(placed, transform);
    assert_eq!(props.iter(world).count(), 2);

    view.visible = false;
    app.insert_resource(make_index(view));
    app.update();
    assert_eq!(app.world().get::<Visibility>(active_entity), Some(&Visibility::Hidden));
}

/// A registered prop waits for its image without drawing the unknown-kind marker.
#[test]
fn a_declared_prop_waits_for_its_sheet_then_binds_on_the_same_entity() {
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
    use ambition_platformer2d_world::rooms::{PropDraw, PropSpec};
    use ambition_sprite_sheet::prop_sheets::{PropSheetSource, PropSheets};
    use crate::rendering::primitives::PropVisual;

    let mut app = asset_app();
    app.add_systems(Update, super::refresh_prop_sprites_on_game_assets_change);
    let mut declarations = PropSheets::default();
    declarations.register("declared_gate", PropSheetSource {
        world_provider: None,
        target: "robot".into(),
        tuning: ambition_sprite_sheet::character::SheetTuning::new(1.0, 1),
        packed: false,
        resident: false, backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing,
        repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None,
    });
    let room = ae::World::new("prop_probe", ae::Vec2::new(640.0, 480.0), ae::Vec2::ZERO, vec![]);
    let spawn = |app: &mut App, kind: &str, assets: Option<&GameAssets>, declared: Option<&PropSheets>| {
        let prop = PropSpec {
            id: kind.into(), name: kind.into(), kind: kind.into(),
            pos: ae::Vec2::new(64.0, 64.0), size: ae::Vec2::new(32.0, 64.0),
            rotation_radians: 0.35,
            flip_x: false, flip_y: false, draw: PropDraw::default(), draw_order: None, scenery_depth: None, present_when: None,
        };
        crate::rendering::world::spawn_room_prop(
            &mut app.world_mut().commands(), SessionSpawnScope::UNSCOPED,
            &room, &prop, 0, assets, declared, Default::default(),
        );
        app.world_mut().flush();
        let world = app.world_mut();
        let mut props = world.query::<(Entity, &PropVisual)>();
        props.iter(world).find(|(_, visual)| visual.id == kind).unwrap().0
    };
    let waiting = spawn(&mut app, "declared_gate", None, Some(&declarations));
    let placement = *app.world().get::<Transform>(waiting).unwrap();
    assert_eq!(placement.rotation, Quat::from_rotation_z(-0.35));
    let unknown = spawn(&mut app, "unknown_gate", None, Some(&declarations));
    let undeclared = spawn(&mut app, "no_registry", None, None);
    assert!(app.world().get::<Sprite>(waiting).is_none());
    *app.world_mut().get_mut::<Visibility>(waiting).expect("a prop has visibility before its sprite arrives") = Visibility::Hidden;
    for entity in [unknown, undeclared] {
        assert!(app.world().get::<Sprite>(entity).is_some(), "unknown content lost its marker");
    }

    let pending = a_pending_realization(&mut app, TextureResolutionScale::Half);
    let image = pending.texture.id();
    let mut assets = GameAssets::default();
    assets.characters.props.insert("declared_gate".into(), pending.clone());
    app.insert_resource(assets.clone());
    app.update();
    assert!(app.world().get::<Sprite>(waiting).is_none(), "pending pixels became a marker");
    the_image_lands(&mut app, &pending);
    app.update();
    assert_eq!(app.world().get::<Sprite>(waiting).unwrap().image.id(), image);
    assert_eq!(*app.world().get::<Transform>(waiting).unwrap(), placement);
    assert_eq!(*app.world().get::<Visibility>(waiting).unwrap(), Visibility::Hidden);
    assert!(app.world().get::<BoundSpriteQuality>(waiting).is_some());
    assert!(app.world().get::<PropVisual>(waiting).is_some());

    assets.characters.props.insert("ready_gate".into(), pending);
    let ready = spawn(&mut app, "ready_gate", Some(&assets), Some(&declarations));
    assert_eq!(app.world().get::<Sprite>(ready).unwrap().image.id(), image);
    let world = app.world_mut();
    assert_eq!(world.query::<&PropVisual>().iter(world).count(), 4);
}

#[test]
fn adjacent_props_share_a_horizontal_repeat_at_each_quality() {
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
    use ambition_platformer2d_world::rooms::{PropDraw, PropSpec};
    use ambition_sprite_sheet::character::{CharacterAnim, SheetTuning, sheets::{try_load_spec_for_target, try_load_spec_for_target_scaled}};
    use ambition_sprite_sheet::prop_sheets::{PropSheetSource, PropSheets};
    use crate::rendering::primitives::PropVisual;

    let mut app = asset_app();
    app.add_systems(Update, super::refresh_prop_sprites_on_game_assets_change);
    let mut declarations = PropSheets::default();
    let tuning = SheetTuning::new(1.0, 1);
    declarations.register("paper", PropSheetSource {
        world_provider: None,
        target: "hylbert_wallpaper_panel".into(),
        tuning,
        packed: false,
        resident: false, backdrop: true, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing,
        repeat_width: Some(100.0), sways: 0.0, chalk: None, light: None, cover: None,
    });
    let room = ae::World::new("paper_probe", ae::Vec2::splat(400.0), ae::Vec2::ZERO, vec![]);
    for (index, (left, right)) in [(24.0, 80.0), (80.0, 124.0)].into_iter().enumerate() {
        let prop = PropSpec {
            id: index.to_string(), name: "paper".into(), kind: "paper".into(),
            pos: ae::Vec2::new((left + right) * 0.5, 90.0), size: ae::Vec2::new(right - left, 120.0),
            rotation_radians: 0.0,
            flip_x: false, flip_y: false, draw: PropDraw::Decoration, draw_order: None, scenery_depth: None, present_when: None,
        };
        crate::rendering::world::spawn_room_prop(
            &mut app.world_mut().commands(), SessionSpawnScope::UNSCOPED,
            &room, &prop, index, None, Some(&declarations), Default::default(),
        );
    }
    app.world_mut().flush();
    let mut assets = GameAssets::default();
    let mut previous_width = f32::INFINITY;
    for tier in [TextureResolutionScale::Full, TextureResolutionScale::Half] {
        let mut asset = a_pending_realization(&mut app, tier);
        let content = app.world().resource::<ambition_sprite_sheet::SpriteContent>();
        let target = "hylbert_wallpaper_panel";
        asset.spec = if tier == TextureResolutionScale::Full {
            try_load_spec_for_target(content, target, &tuning)
        } else {
            try_load_spec_for_target_scaled(
                content, target, &tuning, ambition_sprite_sheet::character::TextureResolutionScale::Half,
            )
        }.expect("the wallpaper has a sheet at this tier");
        let cell = asset.spec.frame_trim(CharacterAnim::Idle, 0).trimmed.as_vec2() - Vec2::splat(2.0);
        // Equal when the art has no more detail than the tier keeps.
        assert!(cell.x <= previous_width);
        previous_width = cell.x;
        the_image_lands(&mut app, &asset);
        assets.characters.props.insert("paper".into(), asset.clone());
        app.insert_resource(assets.clone());
        app.update();
        let world = app.world_mut();
        let mut query = world.query_filtered::<(&Transform, &Sprite), With<PropVisual>>();
        let mut pieces = query.iter(world).collect::<Vec<_>>();
        pieces.sort_by(|(a, _), (b, _)| a.translation.x.total_cmp(&b.translation.x));
        assert_eq!(pieces.len(), 3);
        for ((place, sprite), (left, right, start, end)) in pieces.into_iter().zip([
            (24.0, 80.0, 0.24, 0.80), (80.0, 100.0, 0.80, 1.0), (100.0, 124.0, 0.0, 0.24),
        ]) {
            assert_eq!(sprite.image.id(), asset.texture.id());
            assert_eq!(sprite.custom_size, Some(Vec2::new(right - left, 120.0)));
            assert_eq!(place.translation.x + room.size.x * 0.5, (left + right) * 0.5);
            let rect = sprite.rect.expect("the piece samples part of its atlas cell");
            assert!((rect.min - Vec2::new(start * cell.x, 0.0)).length() < 0.001);
            assert!((rect.max - Vec2::new(end * cell.x, cell.y)).length() < 0.001);
        }
    }
}

/// A prop's quality stamp is the tier of the asset it was built from, not the
/// requested tier.
///
/// Props have no rematerialization recipe, so the table keeps the old asset.
/// This test makes sure that staleness stays visible.
#[test]
fn a_prop_is_stamped_with_the_tier_it_was_actually_built_from() {
    use crate::rendering::primitives::PropVisual;
    use ambition_platformer2d_world::rooms::PropDraw;

    let mut app = asset_app();
    // The request is Full; the table holds only Half.
    app.insert_resource(quality(VisualQualityProfile::High));
    let half = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &half);
    let mut assets = GameAssets::default();
    assets
        .characters
        .props
        .insert("crate_kind".to_string(), half);
    app.insert_resource(assets);
    app.add_systems(Update, super::refresh_prop_sprites_on_game_assets_change);

    let prop = app
        .world_mut()
        .spawn(PropVisual {
            id: "prop_0".to_string(),
            kind: "crate_kind".to_string(),
            name: "A Crate".to_string(),
            size: Vec2::new(16.0, 16.0),
            draw: PropDraw::default(),
            flip_x: false, flip_y: false,
        })
        .id();
    app.update();

    assert_eq!(
        app.world().get::<BoundSpriteQuality>(prop).map(|q| q.scale),
        Some(TextureResolutionScale::Half),
        "⛔ the prop was built from Half pixels; stamping the REQUESTED Full \
         marks it current forever and nothing ever rebuilds it"
    );

    // The stamp settles: a second pass must not churn into a per-frame
    // rebuild.
    app.update();
    assert_eq!(
        app.world().get::<BoundSpriteQuality>(prop).map(|q| q.scale),
        Some(TextureResolutionScale::Half),
        "the comparison is self-limiting once stamped from the asset"
    );
}

/// The owner of the handle decides which readiness question is asked.
///
/// `texture_is_ready` separates "the asset loaded" from "a CPU copy is
/// resident". Both branches are tested, because each is wrong for the other
/// case:
///
/// * For a handle the asset server owns, ask the load state. This keeps
///   working if the main-world copy is evicted (Bevy's `RENDER_WORLD`-only
///   usage does this after upload).
/// * For a handle given straight to the main world (`reserve_handle`, `add`,
///   a procedural sprite), presence is readiness. The server would report
///   "never loaded" forever, and the sprite would never bind.
#[test]
fn texture_readiness_asks_the_owner_of_the_handle() {
    use super::texture_is_ready;

    // A separate app with the IO pool: `asset_server.load` panics without it.
    // The shared `asset_app()` fixture has no pool.
    let mut app = App::new();
    app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
    app.add_plugins(bevy::app::TaskPoolPlugin::default());
    app.add_plugins(bevy::asset::AssetPlugin::default());
    app.init_asset::<Image>();
    let asset_server = app.world().resource::<AssetServer>().clone();

    // Main-world-owned, not yet present: reserved but nothing inserted.
    let reserved = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .reserve_handle();
    assert!(
        !texture_is_ready(
            &asset_server,
            app.world().resource::<Assets<Image>>(),
            &reserved
        ),
        "a reserved handle with no image is not ready — this is the frame a body \
         must keep its current pixels"
    );

    // Main-world-owned and present: presence is readiness.
    let present = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::default());
    assert!(
        texture_is_ready(
            &asset_server,
            app.world().resource::<Assets<Image>>(),
            &present
        ),
        "a directly-added image is usable now; asking the asset server about it \
         would report 'never loaded' forever and a procedurally generated sprite \
         would never bind"
    );

    // Server-owned: ask the server. An unsettled load is not ready, whatever
    // the main world holds.
    let requested: Handle<Image> = asset_server.load("no_such_sheet_for_this_test.png");
    assert!(
        !texture_is_ready(
            &asset_server,
            app.world().resource::<Assets<Image>>(),
            &requested
        ),
        "an outstanding server load is not ready"
    );
    assert!(
        asset_server.get_load_state(requested.id()).is_some(),
        "the fixture must actually produce a SERVER-OWNED handle, or the branch \
         above is the main-world one wearing a disguise"
    );
}

/// A retired realization and one that never existed are both
/// `CharacterSheetState::Declared`. `retired_tier` tells them apart.
///
/// Retirement drops the token from `sheets` and keeps `declared`, because the
/// declaration is the recipe to rebuild it. The placeholder warning uses
/// `retired_tier` so it does not say "nothing demanded it" for a sheet that
/// was demanded and decoded.
#[test]
fn a_retired_realization_is_told_apart_from_one_that_never_existed() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_sprite_sheet::character::CharacterSheetState;

    let mut app = asset_app();
    let full = a_pending_realization(&mut app, TextureResolutionScale::Full);
    let mut assets = GameAssets::default();
    assets.characters.declare(ACTOR_ID);
    // A second declared character that is never published, so the test cannot
    // pass if everything reports a retirement.
    assets.characters.declare(PLAYER_ID);

    assets.characters.publish(&sprite_content, ACTOR_ID, full);
    assert!(
        assets.characters.sheet_state(ACTOR_ID).is_ready(),
        "premise: the realization is resident before anything retires it"
    );
    assert_eq!(
        assets.characters.retired_tier(ACTOR_ID),
        None,
        "a RESIDENT sheet has no retirement to report"
    );

    // The quality transition: the active tier drops to Quarter, so the Full
    // realization is above the ceiling and is retired.
    let retired = assets
        .characters
        .retire_realizations([ACTOR_ID.to_string()]);
    assert!(
        retired.contains(ACTOR_ID),
        "premise: the transition actually retired the fixture (retired {retired:?})"
    );

    // Both are now `Declared`.
    assert!(
        matches!(
            assets.characters.sheet_state(ACTOR_ID),
            CharacterSheetState::Declared { .. }
        ),
        "a retired realization returns to Declared"
    );
    assert!(
        matches!(
            assets.characters.sheet_state(PLAYER_ID),
            CharacterSheetState::Declared { .. }
        ),
        "and so does one that was never realized — the states are identical"
    );

    // The trace separates them.
    assert_eq!(
        assets.characters.retired_tier(ACTOR_ID),
        Some(TextureResolutionScale::Full),
        "the retired token names the tier whose pixels it actually held"
    );
    assert_eq!(
        assets.characters.retired_tier(PLAYER_ID),
        None,
        "a token nothing ever realized reports no retirement, so the warning \
         still says 'never materialized' for the case that deserves it"
    );
}

/// A character that comes back must not still report its old retirement.
///
/// Otherwise the trace accumulates, and a healthy re-realized sheet reads as
/// retired to any reader that does not check residency first.
#[test]
fn a_re_realized_character_no_longer_reports_a_retirement() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    let full = a_pending_realization(&mut app, TextureResolutionScale::Full);
    let quarter = a_pending_realization(&mut app, TextureResolutionScale::Quarter);
    let mut assets = GameAssets::default();
    assets.characters.declare(ACTOR_ID);

    assets.characters.publish(&sprite_content, ACTOR_ID, full);
    assets
        .characters
        .retire_realizations([ACTOR_ID.to_string()]);
    assert_eq!(
        assets.characters.retired_tier(ACTOR_ID),
        Some(TextureResolutionScale::Full),
        "premise: it is retired before it is re-published"
    );

    assets.characters.publish(&sprite_content, ACTOR_ID, quarter);
    assert!(assets.characters.sheet_state(ACTOR_ID).is_ready());
    assert_eq!(
        assets.characters.retired_tier(ACTOR_ID),
        None,
        "re-realizing clears the trace"
    );
}

/// An actor bind is one-shot, so its geometry must be complete before it.
///
/// `BoundFeatureKind` keys on kind and collision size only (`feature_kind.rs`).
/// A render size corrected after the bind does not reach the sprite. This is
/// deliberate: a wider key would make a settling body rebuild its sprite, and
/// the animator basis is chosen once.
///
/// So an actor must be geometry-complete at its first observable snapshot.
/// The Mary-O snake broke this rule: construction sized the body from the
/// catalog and `sync_sprite_posed_bodies` resized it from the sheet a tick
/// later. The fix gave construction the sheet's body authority; the key stays
/// narrow.
///
/// Control: the same sequence with the collision size also changing does
/// rebind. So the test is about the key contents, not a binder that never
/// re-runs.
#[test]
fn an_actor_bind_is_one_shot_so_its_geometry_must_be_complete_before_it() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    fn bind_then_correct(sprite_content: &ambition_sprite_sheet::SpriteContent, collision_changes: bool) -> (Option<Vec2>, Option<Vec2>) {
        let mut app = asset_app();
        app.insert_resource(quality(VisualQualityProfile::High));
        let art = a_pending_realization(&mut app, TextureResolutionScale::Full);
        the_image_lands(&mut app, &art);
        let mut assets = GameAssets::default();
        assets.characters.publish(&sprite_content, ACTOR_CHARACTER, art);
        app.insert_resource(assets);

        // The snake's numbers: collision already final, render still the
        // spawn/catalog size.
        let collision = ambition_platformer2d_core::Vec2::new(21.3, 9.5);
        let stale_render = ambition_platformer2d_core::Vec2::new(118.2, 118.2);
        let correct_render = ambition_platformer2d_core::Vec2::new(23.3, 23.3);

        let feature_view = |size| ambition_sim_view::FeatureView {
            size,
            ..a_feature_view()
        };
        let actor_view = |render_size| ambition_sim_view::ActorRenderView {
            room: None,
            sprite_character_id: Some(ACTOR_CHARACTER.to_string()),
            name: ACTOR_NAME.to_string(),
            is_sandbag: false,
            render_size: Some(render_size),
            skin_fit: None,
            dream_seed: None,
            geometry: ambition_sim_view::PoseGeometry::Settled,
        };

        app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
            ACTOR_ID.to_string(),
            feature_view(collision),
        )]));
        app.insert_resource(ambition_sim_view::ActorRenderIndex::from_rows([(
            ACTOR_ID.to_string(),
            actor_view(stale_render),
        )]));
        app.insert_resource(ambition_sim_view::BossRenderIndex::default());
        app.add_systems(Update, super::upgrade_actor_sprites);

        let body = app
            .world_mut()
            .spawn(FeatureVisual {
                id: ACTOR_ID.to_string(),
            })
            .id();
        app.update();
        // Read the basis, not `Sprite.custom_size`: the constructor applies
        // frame-zero trim, so the quad size measures trim, not the bind.
        let basis = |app: &App| {
            app.world()
                .get::<ambition_sprite_sheet::character::CharacterAnimator>(body)
                .and_then(|a| a.render_basis)
                .map(|b| b.render_size)
        };
        let bound_at = basis(&app);

        // The correction the posed-body pass makes on the next tick.
        let next_collision = if collision_changes {
            ambition_platformer2d_core::Vec2::new(12.0, 6.0)
        } else {
            collision
        };
        app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
            ACTOR_ID.to_string(),
            feature_view(next_collision),
        )]));
        app.insert_resource(ambition_sim_view::ActorRenderIndex::from_rows([(
            ACTOR_ID.to_string(),
            actor_view(correct_render),
        )]));
        app.update();
        let after = basis(&app);
        (bound_at, after)
    }

    let (bound_at, after) = bind_then_correct(&sprite_content, false);
    let (control_bound, control_after) = bind_then_correct(&sprite_content, true);
    println!(
        "[latch] collision UNCHANGED: bound={bound_at:?} after_correction={after:?}\n\
         [latch] collision CHANGED  : bound={control_bound:?} after_correction={control_after:?}"
    );
    // Non-vacuity: the fixture must bind the stale size, or the next arm
    // proves nothing.
    let bound_at = bound_at.expect("the fixture must bind an animator with a render basis");
    assert!(
        (bound_at.x - 118.2).abs() < 1.0,
        "the fixture did not bind the STALE render size ({bound_at:?}), so the \
         correction below has nothing to fail to reach"
    );

    let after = after.expect("the animator still exists after the correction");
    assert!(
        (after.x - 118.2).abs() < 1.0,
        "the corrected render size reached an already-bound sprite ({after:?}). \
         If the key was deliberately widened, this lock is what has to be \
         retired WITH that decision — the construction seam upstream is written \
         against a bind that takes one answer"
    );

    // Control: change the collision size too, and the same sequence rebinds.
    let control = control_after.expect("the control animator exists");
    assert!(
        (control.x - 23.3).abs() < 1.0,
        "the CONTROL failed: even with the collision size changing the quad did \
         not follow ({control:?}), so this fixture cannot tell a missing cache \
         key from a binder that never re-runs"
    );
}

/// The refresh rebinds the character that a sprite was bound from. A body
/// that no binder stamped has none, and must not get a default character's
/// sheet.
#[test]
fn the_refresh_binds_nothing_onto_a_body_no_binder_stamped() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Medium));
    let half = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &half);
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, PLAYER_ID, half);
    app.insert_resource(assets);
    app.add_systems(Update, super::refresh_player_sprites_for_resident_quality);

    let unmarked = app
        .world_mut()
        .spawn((PlayerVisual, ambition_sim_view::BodyPoseView::default()))
        .id();
    // Control: the same body, stamped, is bound. So the refusal comes from the
    // missing stamp.
    let marked = app
        .world_mut()
        .spawn((
            PlayerVisual,
            ambition_sim_view::BodyPoseView::default(),
            PlayerSpriteCharacter {
                id: PLAYER_ID.to_string(),
            },
        ))
        .id();
    app.update();
    assert!(
        app.world().get::<BoundSpriteQuality>(unmarked).is_none(),
        "an unstamped body was bound a sheet nobody chose for it"
    );
    assert!(
        app.world().get::<BoundSpriteQuality>(marked).is_some(),
        "the control: a stamped body is refreshed"
    );
}

/// A pose mid-swap carries the previous identity's geometry, so the refresh
/// must not finalize from it; it binds once the pose settles.
#[test]
fn the_refresh_waits_for_a_settled_pose() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Medium));
    let half = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &half);
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, PLAYER_ID, half);
    app.insert_resource(assets);
    app.add_systems(Update, super::refresh_player_sprites_for_resident_quality);

    let body = app
        .world_mut()
        .spawn((
            PlayerVisual,
            ambition_sim_view::BodyPoseView {
                geometry: ambition_sim_view::PoseGeometry::Pending,
                ..Default::default()
            },
            PlayerSpriteCharacter {
                id: PLAYER_ID.to_string(),
            },
        ))
        .id();
    app.update();
    assert!(
        app.world().get::<BoundSpriteQuality>(body).is_none(),
        "the refresh finalized a binding from a pending pose"
    );
    app.world_mut()
        .get_mut::<ambition_sim_view::BodyPoseView>(body)
        .unwrap()
        .geometry = ambition_sim_view::PoseGeometry::Settled;
    app.update();
    assert!(
        app.world().get::<BoundSpriteQuality>(body).is_some(),
        "the control: the same body binds once its pose settles"
    );
}

#[test]
fn both_live_rooms_bind_art_for_the_same_placement_id() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    use ambition_sim_view::{ActorRenderIndex, ActorRenderView, FeatureView, FeatureViewIndex, PoseGeometry};

    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    let mut assets = GameAssets::default();
    let characters = [ACTOR_CHARACTER, "probe_other_character"];
    let images = characters.map(|character| {
        let art = a_pending_realization(&mut app, TextureResolutionScale::Half);
        the_image_lands(&mut app, &art);
        let image = art.texture.id();
        assets.characters.publish(&sprite_content, character, art);
        image
    });
    app.insert_resource(assets)
        .init_resource::<ambition_sim_view::BossRenderIndex>()
        .add_systems(Update, super::upgrade_actor_sprites);

    let first = LiveRoomInstance::ACTIVATION;
    let rooms = [first, first.next()];
    let features = rooms.map(|room| {
        (ACTOR_ID.to_owned(), FeatureView { room: Some(room), ..a_feature_view() })
    });
    let actors = rooms.into_iter().zip(characters).map(|(room, character)| {
        (ACTOR_ID.to_owned(), ActorRenderView {
            room: Some(room),
            sprite_character_id: Some(character.to_owned()),
            name: ACTOR_NAME.to_owned(),
            is_sandbag: false,
            render_size: None,
            skin_fit: None,
            dream_seed: None,
            geometry: PoseGeometry::Settled,
        })
    });
    app.insert_resource(FeatureViewIndex::from_rows(features));
    app.insert_resource(ActorRenderIndex::from_rows(actors));
    let bodies = rooms.map(|room| {
        app.world_mut()
            .spawn((FeatureVisual { id: ACTOR_ID.to_owned() }, InRoomInstance(room)))
            .id()
    });

    app.update();
    for (body, image) in bodies.into_iter().zip(images) {
        assert_eq!(app.world().get::<Sprite>(body).map(|sprite| sprite.image.id()), Some(image));
    }
}

/// An actor whose own art is declared but not resident is not drawn with the
/// sheet its display name resolves. The actor binding keys on kind and
/// collision size, which the arriving art does not change, so a substitute
/// would stay. The actor keeps the placeholder, then binds its own art.
#[test]
fn an_actor_waits_for_its_declared_art_rather_than_binding_its_names() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    const OWN_ART: &str = "probe_actor_art";
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Medium));
    // The name resolves a resident sheet; the art identity is only declared.
    let by_name = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &by_name);
    let name_image = by_name.texture.id();
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, ACTOR_NAME, by_name);
    assets.characters.declare(OWN_ART);
    app.insert_resource(assets);
    app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
        ACTOR_ID.to_string(),
        a_feature_view(),
    )]));
    app.insert_resource(ambition_sim_view::ActorRenderIndex::from_rows([(
        ACTOR_ID.to_string(),
        ambition_sim_view::ActorRenderView {
            room: None,
            sprite_character_id: Some(OWN_ART.to_string()),
            name: ACTOR_NAME.to_string(),
            is_sandbag: false,
            render_size: None,
            skin_fit: None,
            dream_seed: None,
            geometry: ambition_sim_view::PoseGeometry::Settled,
        },
    )]));
    app.insert_resource(ambition_sim_view::BossRenderIndex::default());
    app.add_systems(Update, super::upgrade_actor_sprites);
    let body = app
        .world_mut()
        .spawn(FeatureVisual {
            id: ACTOR_ID.to_string(),
        })
        .id();
    app.update();
    assert_ne!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(name_image),
        "the actor was bound the sheet its NAME resolves while its own art was coming"
    );

    let own = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &own);
    let own_image = own.texture.id();
    app.world_mut()
        .resource_mut::<GameAssets>()
        .characters
        .publish(&sprite_content, OWN_ART, own);
    app.update();
    assert_eq!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(own_image),
        "the control: once its own art is resident the actor binds it"
    );
}

/// An actor is not bound its art while its body is incomplete. The Hall of
/// Characters builds `mary_o` at 32x48 on her first tick and 21.3x32 on the
/// second: the prepared body arrives a tick after the placement. A bind from
/// the first tick builds its render basis once from the seeded quad, so the
/// binder waits for `PoseGeometry::Settled`.
#[test]
fn an_actor_is_not_bound_its_art_from_a_body_whose_geometry_is_pending() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = asset_app();
    app.insert_resource(quality(VisualQualityProfile::Medium));
    let own = a_pending_realization(&mut app, TextureResolutionScale::Half);
    the_image_lands(&mut app, &own);
    let own_image = own.texture.id();
    let mut assets = GameAssets::default();
    assets.characters.publish(&sprite_content, ACTOR_CHARACTER, own);
    app.insert_resource(assets);
    app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([(
        ACTOR_ID.to_string(),
        a_feature_view(),
    )]));
    let row = |geometry| {
        ambition_sim_view::ActorRenderIndex::from_rows([(
            ACTOR_ID.to_string(),
            ambition_sim_view::ActorRenderView {
                room: None,
                sprite_character_id: Some(ACTOR_CHARACTER.to_string()),
                name: ACTOR_NAME.to_string(),
                is_sandbag: false,
                render_size: None,
                skin_fit: None,
                dream_seed: None,
                geometry,
            },
        )])
    };
    app.insert_resource(row(ambition_sim_view::PoseGeometry::Pending));
    app.insert_resource(ambition_sim_view::BossRenderIndex::default());
    app.add_systems(Update, super::upgrade_actor_sprites);
    let body = app
        .world_mut()
        .spawn(FeatureVisual {
            id: ACTOR_ID.to_string(),
        })
        .id();
    app.update();
    assert!(
        app.world().get::<BoundSpriteQuality>(body).is_none(),
        "the actor binder finalized a binding from a body whose geometry is pending"
    );

    app.insert_resource(row(ambition_sim_view::PoseGeometry::Settled));
    app.update();
    assert_eq!(
        app.world().get::<Sprite>(body).map(|s| s.image.id()),
        Some(own_image),
        "the control: the same actor binds its art once its geometry settles"
    );
}

#[cfg(feature = "fracture")]
#[test]
fn depletion_keeps_the_same_chunks_for_consecutive_hits_and_restore() {
    use ambition_entity_catalog::placements::FractureProgress;
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_physics_debris::motion::DebrisMotion;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        InRoomInstance, LiveRoomInstance, RoomInstanceRoot, SessionRoot, SessionScopeId, retract_room_writes,
    };
    use ambition_platformer2d_shared_tangle::sim_id::SimId;
    use ambition_sim_view::DynamicFeatureFact;
    use ambition_vfx::fracture_pattern::source_seed;
    use ambition_vfx::vfx::{
        BreakCause, BreakMotion, BreakableImpact, Fracture, FractureSource, ImpactBlow, VfxInRoom, VfxMessage,
    };
    use bevy::time::TimeUpdateStrategy;
    use crate::rendering::features::FractureSpriteOwner;
    use crate::rendering::fracture_damage::DamageAppearance;

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::transform::TransformPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::ZERO));
    app.init_resource::<ambition_time::ClockState>();
    app.init_resource::<Assets<Mesh>>();
    app.init_resource::<Assets<Image>>();
    app.init_resource::<Assets<TextureAtlasLayout>>();
    app.init_resource::<Assets<bevy::sprite_render::ColorMaterial>>();
    app.add_message::<VfxInRoom>();
    app.add_plugins(crate::rendering::FracturePresentationPlugin);
    app.init_resource::<ambition_sim_view::PresentedFeaturePoses>();
    app.add_systems(Update, super::sync_visuals
        .in_set(ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync));

    let live = LiveRoomInstance::ACTIVATION;
    let room = ae::World::new("room", Vec2::splat(320.0), Vec2::ZERO, Vec::new());
    let pos = Vec2::new(140.0, 110.0);
    let size = Vec2::new(45.0, 38.0);
    let placement = ae::config::world_to_bevy(&room, pos, 6.0);
    let object = SimId::placement("deposit");
    let fact = DynamicFeatureFact {
        object: Some(object.clone()), fracture_progress: FractureProgress::Depletion, fracture_style: None,
        id: "deposit".into(), family: "Breakable", label: "Deposit".into(), pos, size,
        visual_kind: FeatureVisualKind::Breakable, fighting: false, sprite_key: None,
        sheet: None, entrance: None, room: Some(live),
    };
    app.world_mut().spawn(SessionRoot(SessionScopeId(0)));
    app.world_mut().spawn((RoomInstanceRoot, live, ae::RoomGeometry(room)));
    let image = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
    let source = app.world_mut().spawn((
        FeatureVisual { id: fact.id.clone() }, FractureSpriteOwner(object.clone()), DamageAppearance::new(&fact),
        InRoomInstance(live), Transform::from_translation(placement),
        Sprite { image, custom_size: Some(size), ..Default::default() },
    )).id();
    let publish_health = |app: &mut App, hp| {
        let mut view = a_feature_view();
        view.pos = pos;
        view.size = size;
        view.kind = FeatureVisualKind::Breakable;
        view.hp_current = hp;
        view.hp_max = 3;
        view.visible = hp > 0;
        view.room = Some(live);
        app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([("deposit".into(), view)]));
    };
    let impact = |app: &mut App, old_hp, new_hp, tick| {
        let mut event = Fracture::synthetic(
            None, ae::Aabb::new(pos, size * 0.5), BreakMotion::Collapse, source_seed(&object, None), tick,
        );
        event.source = FractureSource::Breakable(BreakableImpact {
            feature: fact.id.clone(), object: object.clone(), session: None, appearance: None,
            progress: FractureProgress::Depletion, ordinal: tick, cause: BreakCause::Hit,
            old_hp, new_hp, max_hp: 3, blow: ImpactBlow::PLAIN, sever: None, standing: Default::default(),
        });
        app.world_mut().write_message(VfxInRoom { room: Some(live), vfx: VfxMessage::Fracture(event) });
    };
    let pieces = |app: &mut App| {
        let world = app.world_mut();
        world.query::<&DebrisMotion>().iter(world).count()
    };

    publish_health(&mut app, 3);
    app.update();
    assert!(app.world().get::<Children>(source).is_none());

    publish_health(&mut app, 2);
    impact(&mut app, 3, 2, 10);
    app.update();
    assert_eq!(pieces(&mut app), 2);
    assert_eq!(app.world().get::<Children>(source).unwrap().len(), 1);
    assert_eq!(app.world().get::<Visibility>(source), Some(&Visibility::Hidden));

    publish_health(&mut app, 0);
    impact(&mut app, 2, 1, 11);
    impact(&mut app, 1, 0, 11);
    app.update();
    assert_eq!(pieces(&mut app), 6);
    assert!(app.world().get::<Children>(source).is_none_or(|children| children.is_empty()));

    retract_room_writes(app.world_mut(), live, 9);
    publish_health(&mut app, 3);
    app.update();
    assert_eq!(pieces(&mut app), 0);
    assert_eq!(app.world().get::<Visibility>(source), Some(&Visibility::Visible));
    assert_eq!(app.world().resource::<Assets<Image>>().len(), 1);

    publish_health(&mut app, 0);
    impact(&mut app, 3, 0, 12);
    app.update();
    assert_eq!(pieces(&mut app), 6);
}
