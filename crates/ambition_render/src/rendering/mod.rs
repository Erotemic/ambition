//! Bevy presentation systems that project simulation/view state into visuals.
//!
//! This module owns sprite/world synchronization, per-view projections, camera
//! presentation, labels, parallax, and debug visualization. Simulation authority
//! remains outside the render crate.

mod body_image;
pub use body_image::{BodyFrameGeometry, BodyImage, BodyImageReader, BodySurfaceOverlay, WithBodyImageSource};
#[cfg(feature = "fracture")]
#[cfg(test)]
mod fragment_source;
#[cfg(feature = "fracture")]
mod fracture_pieces;
#[cfg(feature = "fracture")]
mod fracture_damage;
#[cfg(feature = "fracture")]
pub use fracture_pieces::FracturePresentationPlugin;

/// All systems that can decide an actor sprite's handle, tint, or visibility.
///
/// Dev-tool sprite overrides run after this set. Any new sprite-authority pass
/// must join the set, including passes registered by another composing crate.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpriteVisualSync;

/// Every writer of a body-owned drawable's geometry this frame: the clock bar
/// above a marked fighter, the hit-flash silhouette, the morph ball, the wire,
/// the tether, the bubble. When this set is done, each of those is final for
/// the frame.
///
/// The folded meshes (`folded_mesh::FoldedMeshSync`) run after this set, so a
/// mesh that rides a body is folded where the body is drawn this frame. One
/// set edge, not an edge per overlay, so a new overlay cannot be forgotten.
///
/// A new body-owned drawable writer must join this set.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodyOwnedDrawableSync;

/// Each body's sprite is placed, sized and tinted for this frame. The fallback
/// bodies and the overlays come after it; [`SpriteVisualSync`] is wider.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodySpritesPlaced;

/// The sprites, blocks and props of a room that became live this frame exist.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomVisualsPresented;

/// The art that an entity names ([`EntityArt`]) is bound to its sprite.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntityArtApplied;

/// The glyphs of each gate ring are lit from its phase and its dial.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RingGlyphsLit;

/// The colour space the art was composited in: gamma (stored sRGB values).
///
/// The published frames are composited from stored sRGB values (the renderer's
/// PIL compositing), so an anti-aliased outline over another part, or a
/// translucent part over a body, has the colour gamma blending gives it. The
/// runtime does NOT draw in it ([`WORLD_COMPOSITING`], [`impostor_compositing`]);
/// it is the space of the legacy-art drift measurement, and of experiments on
/// targets a camera owns.
pub const ART_COMPOSITING: bevy::camera::CompositingSpace = bevy::camera::CompositingSpace::Srgb;

/// The colour space the world cameras blend in: Bevy's linear light. A
/// constant, not a setting.
///
/// ⛔ NOT GAMMA (2026-10-05). On a window, a gameplay camera in `Srgb` gets an
/// `Rgba8Unorm` main texture while the HUD and cube-menu cameras sharing the
/// window keep `Rgba8UnormSrgb`; Bevy keys main textures by (target, usages,
/// format, MSAA), so they stop sharing one, and the later cameras'
/// never-cleared texture was written over the world: a black stage under
/// ghosting menus on Jon's GPU host, in every game. `capture_scene` renders
/// into an image and did not show it. Gamma for the world would need every
/// camera on the window in one space, bevy_ui included; an offscreen
/// experiment may use [`ART_COMPOSITING`] on a target it owns.
pub const WORLD_COMPOSITING: bevy::camera::CompositingSpace = bevy::camera::CompositingSpace::Linear;

/// The colour space the impostor atlas composites a body in: the world's,
/// [`WORLD_COMPOSITING`], so a body looks the same drawn directly and
/// composited. MEASURED (`scripts/measure/measure_composition_switch.py`, robot, alice,
/// ninja_shadow_oni_leader, 623 frames, one texel a pixel, 2026-10-05): the
/// same frame on the two roads differed by more than 8 levels on a median 100
/// and up to 1,088 pixels (peaking at 68 levels) with the atlas in the art's
/// gamma space, an outline popping on every hit flash, and on none (peak 8)
/// with the atlas in linear light. The old baked art is a drift reference, not
/// the runtime's law. `AMBITION_IMPOSTOR_COMPOSITING=srgb` composites in
/// [`ART_COMPOSITING`] to measure it again (safe: the atlas cameras own their
/// targets).
pub fn impostor_compositing() -> bevy::camera::CompositingSpace {
    static SPACE: std::sync::OnceLock<bevy::camera::CompositingSpace> = std::sync::OnceLock::new();
    *SPACE.get_or_init(|| match std::env::var("AMBITION_IMPOSTOR_COMPOSITING").as_deref() {
        Ok("srgb") => ART_COMPOSITING,
        Ok("linear") | Err(_) => WORLD_COMPOSITING,
        Ok(other) => panic!("AMBITION_IMPOSTOR_COMPOSITING={other:?} is neither `srgb` nor `linear`"),
    })
}

/// Make every camera that draws the world blend in [`WORLD_COMPOSITING`]: a
/// required component of the gameplay cameras (`MainCamera`) and the portal
/// captures (`PortalViewRig`), so no spawn site states it.
pub fn require_world_compositing(app: &mut bevy::app::App) {
    app.register_required_components_with::<
        ambition_platformer2d_shared_tangle::camera_layers::MainCamera,
        bevy::camera::CompositingSpace,
    >(|| WORLD_COMPOSITING);
    #[cfg(feature = "portal_render")]
    app.register_required_components_with::<
        ambition_portal2d_presentation::PortalViewRig,
        bevy::camera::CompositingSpace,
    >(|| WORLD_COMPOSITING);
    // What a portal pair carries is drawn into its texture as the world draws it.
    #[cfg(feature = "portal_render")]
    app.register_required_components_with::<
        ambition_portal2d_presentation::PortalCarryCamera,
        bevy::camera::CompositingSpace,
    >(|| WORLD_COMPOSITING);
}

/// A light about an actor: one soft sprite for each glowing body.
pub mod actor_glow;
pub mod audio_listeners;
pub mod actors;
pub mod ambient_motes;
/// The light of the time of day over the world of a sunlit room.
pub mod darkness;
pub mod daylight;
pub mod view_haze;
pub mod rain;
pub mod lamps;
pub mod window_camera_stack;
pub mod body_clock;
pub mod boss_finish;
pub mod area_card;
pub mod boss_stage;
pub mod body_cues;
pub mod bubble_shield;
pub mod cast_bubble;
/// RV2: the optional orthographic 3D card view beside the 2D view.
#[cfg(feature = "card_view")]
pub mod card_view;
mod retained_entities;
mod camera;
pub(crate) mod far_art;
pub mod control_legend;
pub mod debug_viz;
pub mod observed_geometry;
pub mod retained_drawings;
pub mod deferred_write_safety;
pub mod dizzy_stars;
pub mod character_color_shift;
pub mod shifted_image;
#[cfg(feature = "portal_render")]
pub mod portal_body_demand;
mod actor_entrance;
mod features;
pub mod flyline;
pub mod tether;
pub mod limb_trail;
pub mod gate_portal_audio;
pub mod gate_portal_visuals;
pub mod door_lock_visuals;
pub mod set_pieces;
pub mod launched;
pub mod passage_visuals;
// Installed only with the portal build feature (see `build`).
#[cfg(feature = "portal_render")]
pub mod gravity_visuals;
#[cfg(not(target_os = "android"))]
mod looks;
pub mod ground_shadows;
mod health;
/// Public so the shipped schedule can be asked, by type, whether its writer
/// sits in `BodyOwnedDrawableSync`.
pub mod hit_flash;
mod ignition;
mod ignition_crop;
mod ignition_part;
mod ignition_projection;
pub use ignition::{IgnitionDraw, IgnitionSample};
pub use ignition_projection::{DesiredIgnition, IgnitionProjection};
mod item_visuals;
mod recent_asset;
pub mod label_layout;
pub(crate) mod speech_bubbles;
pub mod knockout;
mod star_fall;
pub mod launch_trail;
pub mod locomotion_dust;
pub mod dash_afterimage;
pub mod squash_visuals;
pub mod mark_beacon;
pub mod morph_ball;
pub mod body_visibility;
pub mod submerged;
pub mod engines;
pub mod moving_platforms;
pub mod covers;
mod vessel_order;
mod nameplates;
mod parallax;
pub mod spatial_scenery;
pub mod posed_hand;
pub mod presentation_settling;
pub mod presentation_coverage;
pub mod room_transition_cover;
mod primitives;
pub mod terrain_skin;
pub mod chain_skin;
pub mod projectile_visuals;
pub(crate) mod sheet_atlas;
pub(crate) mod sprite_frame;
pub mod shrine_visuals;
pub(crate) mod slash_visuals;
#[cfg(feature = "simulation_trails")]
mod emitted_trails;
mod train_times;
mod unauthored_volumes;
pub mod view_isolation;
/// Drawing placed against a view's camera, one entity for each view.
pub mod per_view;
pub mod view_lens;
pub use per_view::{
    install_view_sights, mirror_for_each_view, view_follower_problems, view_follower_reports, FollowEachViewAppExt, FollowsEachView,
    ViewCopy, ViewCopySet, ViewFollowerReport, ViewSight, ViewSightSet, ViewSights,
};
pub mod planar_mesh;
pub mod painted_tiles;
pub use sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};
mod wielded_item_visuals;
mod supported_carry;
pub mod worn_gear_visuals;
mod wind;
mod world;

pub use actors::{
    actor_sprite_path_owns, animate_bosses, animate_characters, animate_feature_sprites,
    animate_player, apply_hide_sprites_override, apply_placeholder_sprites_override,
    player_presentation_for_collision, refresh_player_sprites_for_resident_quality,
    sync_visuals, upgrade_actor_sprites, upgrade_boss_sprites, BossAnimation, CharacterAnimation,
    PlayerSpriteCharacter,
};
pub(crate) use actors::refresh_prop_sprites_on_game_assets_change;
// `BoundFeatureKind` lives with the foundation feature taxonomy;
// re-exported so render call sites resolve unchanged.
pub use ambition_platformer2d_shared_tangle::feature_kind::BoundFeatureKind;
pub use ambition_sim_view::camera_snapshot::{CameraSnapshot2d, SceneCaptureRequest};
#[cfg(feature = "portal_render")]
pub use camera::publish_portal_camera_clamp;
pub use camera::{
    apply_view_frames_to_2d_cameras, present_view_frames, view_camera_presentation,
    CameraViewState, PresentedViewFrame, PresentedViewFrames, ViewCameraSet,
};

#[cfg(feature = "card_view")]
pub(crate) type GameplayOutputCamera = bevy::prelude::Or<(
    bevy::prelude::With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>,
    bevy::prelude::With<card_view::CardViewCamera>,
)>;
#[cfg(not(feature = "card_view"))]
pub(crate) type GameplayOutputCamera =
    bevy::prelude::With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>;
/// The fallback stand-in's marker: a feature the sim published that no render
/// family has drawn for long enough to be a bug.
///
/// Diagnostic only. "Is this room presentable yet" is
/// [`UnclaimedFeatureViews`], which answers at once; this answers late.
// Test-only: lets a regression test run the pass that draws the stand-in.
// `#[cfg(test)]` keeps the shipped surface unchanged.
#[cfg(test)]
pub(crate) use features::draw_unclaimed_feature_views;
pub use features::UnclaimedBodyPlaceholder;
pub use features::UnclaimedFeatureViews;
pub use health::{health_bars_are_on_or_drawn, sync_boss_health_bar_overlay, sync_health_overlays};
pub use label_layout::{
    layout_world_labels,
    // The marker is part of the seam: a game that spawns its own static
    // world text uses it to ask for one copy per view. Without it, a
    // second view would share the single entity.
    StaticWorldLabel,
    WorldLabel,
    WorldLabelFamily,
    WorldLabelCopySet,
    WorldLabelLayoutPlugin,
    WorldLabelLayoutSet, WorldLabelPlacementSet,
    WorldLabelLayoutInstalled,
    WorldLabelOutline,
    WorldLabelStyle,
};
pub use nameplates::{
    sync_actor_nameplates, ActorNameplatePresentationPlugin, ActorNameplateSet,
    ActorNameplateVisual, DoorNameplateSource,
};
#[cfg(feature = "portal_render")]
pub use parallax::sync_portal_capture_parallax_layers;
pub(crate) use parallax::bind_parallax_sprites;
pub use parallax::{
    ensure_active_room_parallax_theme,
    BackdropSelectionSet,
    ParallaxLayerPlacementSet,
    ParallaxPresentationSet,
    present_live_room_parallax,
    sync_parallax_layers,
    // The marker, so a consumer can ask whether a backdrop exists.
    // `fixtures/external_consumer` uses it.
    ParallaxLayerVisual,
    ParallaxPanel,
    SceneryLayout,
    TiledParallax,
    // The z of the layer in front of the play. A portal window does not show
    // it: it is between the eye and the portal.
    FOREGROUND_PARALLAX_Z,
    // Each live room's parallax memo (V4c).
    PresentedRoomParallax,
};
pub use primitives::{
    EntityArt, BlockVisual, FeatureVisual, HudText, LoadingZoneVisual, PlayerSpriteBaseline,
    PlayerVisual, PortalSprite, PropClip, PropTint, PropVisual, QuestPanelText, RoomScopedEntity, RoomVisual,
    SpatialSceneryDepth, WorldSprite,
};
pub use primitives::WorldText;
// Game-supplied art map for walk-into world items: the renderer owns the
// seam, and each game fills it with its own pickup images.
pub use item_visuals::{sync_ground_item_visuals, GroundItemVisual, HeldItemAppearance, WorldItemArt};
pub use wielded_item_visuals::{
    WieldedItemVisualAppExt, WieldedItemVisualCatalog, WieldedItemVisualSpec,
};
pub(crate) use world::{build_room_grids, has_open_room_grid, prop_sprite_bundle};
pub use world::{
    added_prop_z, apply_entity_art, fit_tiled_block_tiles, flinch_struck_blocks, refresh_entity_sprite_handles_on_game_assets_change, TiledBlockTile,
    present_live_room_visuals, present_visiting_bodies, spawn_room_visuals, spawn_surface_chain_visuals,
    DOOR_SPRITE_ASPECT,
    a_room_has_removed_blocks, crumble_lock_wall_visuals, slide_lock_wall_visuals, sync_lock_wall_visuals, sync_removed_block_visuals,
    LockWallCrumble, LockWallSlide,
    PresentedRoomVisuals,
};

/// How far above a body's own depth the things drawn ON the body reach: an
/// overlay shader, a flash silhouette. An enclosure (a pipe a body goes
/// inside, `PropDraw::Enclosure`) is drawn at the top of this band, so all
/// that is in the band is hidden with the body.
///
/// ⛔ An overlay at or above the band is drawn over the pipe that hides its
/// body. The enclosure plane was `+1.0`, and Mary-O's quasar (`+1.0`) and the
/// hit flash (`+1.5`) were over it (Jon, 2026-10-08). Each overlay asserts its
/// bias against this constant where it states the bias.
pub const BODY_DEPTH_BAND: f32 = 1.75;

/// Schedule game-specific overlays after the character animators and the rig
/// driver. The systems run when the session is ready.
#[derive(bevy::prelude::SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActorOverlaySet;

/// The seam for content-owned overlays that draw over a boss's drawn cell
/// (`BossDrawnCell`), for example a companion sheet layer. The set runs after
/// [`BossAnimation`], which writes this frame's cell, so an overlay draws the
/// same cell as the boss. [`ActorOverlaySet`] runs before the boss animator
/// and cannot give this order. The set has the same session gate.
#[derive(bevy::prelude::SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BossOverlaySet;

/// Select the current ignition sources before choosing which bodies to compose.
#[derive(bevy::prelude::SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IgnitionProjectionSet;

/// Presentation systems below use session-created resources and entities.
/// During startup, loading, and the launcher there is no gameplay session, so
/// the per-frame presentation graph stays dormant.
///
/// Presentation must not demand more of a session than simulation does.
/// `simulation_authorized` asks for exactly one `SessionRoot` naming the
/// active scope. A stricter gate here would refuse to draw a session that the
/// engine simulates.
pub(crate) fn session_presentation_is_ready(
    gate: Option<
        bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::SessionGatedSimulation>,
    >,
    active: Option<
        bevy::prelude::Res<ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope>,
    >,
    roots: bevy::prelude::Query<&ambition_platformer2d_shared_tangle::lifecycle::SessionRoot>,
) -> bool {
    roots.single().is_ok_and(|root| {
        gate.is_none()
            || active.as_deref().and_then(
                ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope::current,
            ) == Some(root.0)
    })
}

/// Schedules player-bound visual systems (morph-ball sprite, bubble-shield
/// sprite, and related). Each builds its texture once at startup, spawns
/// lazily once the player exists, and syncs visibility and tint every frame
/// after `sync_visuals` mirrors the player transform. The modules own the
/// systems; the ordering is a presentation concern, so it lives here.
pub struct PlayerVisualSchedulePlugin;

impl bevy::prelude::Plugin for PlayerVisualSchedulePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use bevy::prelude::{IntoScheduleConfigs, Startup, Update};
        #[cfg(feature = "simulation_trails")]
        use bevy::prelude::IntoSystem;
        #[cfg(feature = "simulation_trails")]
        app.add_systems(
            Update,
            ambition_sim_view::snapshot_emitted_trails
                .pipe(emitted_trails::draw_emitted_trails)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(
                    ambition_platformer2d_shared_tangle::capability::Capability::Trails,
                ))
                .run_if(bevy::prelude::resource_exists::<bevy::asset::Assets<bevy::gizmos::GizmoAsset>>),
        );
        app.init_resource::<item_visuals::FailedItemArt>()
            .configure_sets(
                Update,
                posed_hand::HeldItemPresentationSet
                    .after(ambition_sim_view::FrameViewSync)
                    .run_if(posed_hand::items_are_held_or_were),
            )
            .add_systems(Startup, morph_ball::build_morph_ball_sprite)
            .add_systems(Startup, submerged::build_trapdoor_sprite)
            .add_systems(Startup, (flyline::build_flyline_sprite, tether::build_grab_sprite))
            .add_systems(Startup, limb_trail::build_limb_trail_sprite)
            .add_systems(
                Update,
                (
                    morph_ball::spawn_morph_ball_visual.run_if(morph_ball::a_ball_or_its_visual),
                    morph_ball::sync_morph_ball_visual
                        .run_if(morph_ball::a_ball_or_its_visual)
                        .in_set(SpriteVisualSync),
                    // The one writer of the body sprite's own visibility (the
                    // morph ball, the stage, out of the world). Before the rig
                    // pass, which follows the root's own `Visibility`.
                    body_visibility::sync_body_visibility
                        .in_set(SpriteVisualSync)
                        .before(actors::rigged::RiggedDriveSet),
                    // What the stage shows instead of the hidden body. After the
                    // hide, or a door and the body would both show.
                    submerged::sync_trapdoor_visuals.in_set(SpriteVisualSync),
                    // The wire. Not ordered against the door: a move uses one
                    // technique or the other, and a body on a rope is not under
                    // the stage. It is in this group only for the shared
                    // `after(sync_visuals)` and readiness gate.
                    flyline::sync_flyline_visuals.in_set(SpriteVisualSync),
                    // The tether line, beside the wire whose rope it borrows: same
                    // set, same lifecycle, same both-roads rule.
                    tether::sync_tether_visuals.in_set(SpriteVisualSync),
                    // A free limb's bond to its body (GNU-ton's fists): same
                    // set and lifecycle as the lines above.
                    limb_trail::sync_limb_trails.in_set(SpriteVisualSync),
                )
                    .chain()
                    // All body-owned drawables: the portal publisher waits for this
                    // set. See `BodyOwnedDrawableSync`.
                    .in_set(BodyOwnedDrawableSync)
                    .after(actors::sync_visuals)
                    .run_if(session_presentation_is_ready),
            )
            // Bubble shield visual: toggle and tint every frame from
            // `BodyShieldState::active` and `BodyShieldState::parrying()`.
            .add_systems(Startup, bubble_shield::build_bubble_shield_sprite)
            .add_systems(
                Update,
                (
                    bubble_shield::spawn_bubble_shield_visual
                        .run_if(bevy::prelude::not(bevy::prelude::any_with_component::<bubble_shield::BubbleShieldVisual>)),
                    bubble_shield::sync_bubble_shield_visual
                        .run_if(bubble_shield::a_shield_is_raised_or_shown)
                        .in_set(SpriteVisualSync),
                )
                    .chain()
                    .in_set(BodyOwnedDrawableSync)
                    .after(actors::sync_visuals)
                    .run_if(session_presentation_is_ready),
            )
            // Resolve each provider's held-item art (`HeldItemArtManifest`) into
            // loaded `HeldItemArt` handles. A content reload restates the
            // manifest, so the handles are resolved again when it changes.
            .add_systems(Update, item_visuals::resolve_held_item_art_when_the_manifest_changes())
            // Resolve each provider's walk-into pickup art
            // (`WorldItemArtManifest`) into loaded `WorldItemArt` handles. A
            // content reload restates the manifest, so the handles are
            // resolved again when it changes.
            .add_systems(Update, item_visuals::resolve_world_item_art_when_the_manifest_changes())
            // Not session-gated: an art file that failed to load is a fact about
            // the build, and should be reported without waiting for a session.
            .add_systems(Update, item_visuals::report_unloadable_item_art)
            // Worn gear on the anchor part of each wearer. After the driver,
            // which writes the part of the frame it draws; else the gear is
            // one frame behind the head.
            .add_systems(
                Update,
                worn_gear_visuals::sync_worn_gear_visuals
                    .after(ambition_sim_view::FrameViewSync)
                    .after(actors::sync_visuals)
                    .after(actors::rigged::RiggedDriveSet)
                    .run_if(worn_gear_visuals::gear_is_worn_or_was)
                    .run_if(session_presentation_is_ready),
            )
            .add_systems(
                Update,
                (
                    // It decides a sprite's visibility (a straddling item is
                    // drawn by its portal pieces), so it is a sprite authority.
                    // The row-view passes run while their view holds rows or a
                    // drawn entity remains to retire.
                    item_visuals::sync_ground_item_visuals
                        .run_if(ambition_sim_view::rows_or_drawn::<ambition_sim_view::GroundItemsView, item_visuals::GroundItemVisual>)
                        .after(actors::sync_visuals)
                        .in_set(SpriteVisualSync),
                    item_visuals::sync_world_item_visuals
                        .run_if(ambition_sim_view::rows_or_drawn::<ambition_sim_view::WorldItemsView, item_visuals::WorldItemVisual>)
                        .after(actors::sync_visuals),
                    // An item pickup draws as its item once the item's art is loaded.
                    item_visuals::draw_item_pickups_as_their_art
                        .run_if(bevy::ecs::schedule::common_conditions::any_with_component::<item_visuals::PickupItemArt>)
                        .after(actors::sync_visuals),
                    // Hide any authored block the collision overlay removes this
                    // frame (a broken brick, a gate-dropped wall): the render half of
                    // `removed_block_names`.
                    sync_removed_block_visuals.run_if(world::a_room_has_removed_blocks),
                    // A struck block flinches (presentation only; see `block_nudge`).
                    flinch_struck_blocks.run_if(world::a_block_is_struck_or_flinching),
                    // After the driver, which writes the hand of the frame it
                    // draws; else the item is one frame behind the hand.
                    item_visuals::sync_held_item_visual
                        .after(actors::sync_visuals)
                        .after(actors::rigged::RiggedDriveSet)
                        .in_set(posed_hand::HeldItemPresentationSet),
                    posed_hand::ask_holders_for_their_hands.in_set(posed_hand::HeldItemPresentationSet),
                    supported_carry::sync_strings
                        .after(actors::rigged::RiggedDriveSet)
                        .after(posed_hand::HeldItemPresentationSet)
                        .in_set(BodyOwnedDrawableSync),
                    shrine_visuals::sync_shrine_visual
                        .run_if(ambition_sim_view::rows_or_drawn::<ambition_sim_view::ShrinesView, shrine_visuals::ShrineVisualKey>)
                        .after(actors::sync_visuals),
                    shrine_visuals::animate_shrine_visuals
                        .run_if(bevy::prelude::any_with_component::<shrine_visuals::ShrineVisual>)
                        .after(actors::animate_props),
                    unauthored_volumes::draw_unauthored_attack_volumes
                        .after(ambition_sim_view::PresentedPoseSet)
                        .after(slash_visuals::spawn_slash_effects)
                        .after(slash_visuals::animate_slash)
                        .run_if(unauthored_volumes::a_strike_or_its_volume_stands),
                    // A swing's passes run only while a cue is unread or a
                    // swing is on screen.
                    slash_visuals::spawn_slash_effects
                        .after(ambition_sim_view::PresentedPoseSet)
                        .run_if(ambition_platformer2d_core::a_message_waits::<ambition_vfx::vfx::VfxInRoom>),
                    // After the spawn, so a swing born this frame is on its body
                    // when drawn.
                    slash_visuals::follow_slash_owner
                        .after(slash_visuals::spawn_slash_effects)
                        .run_if(bevy::prelude::any_with_component::<slash_visuals::SlashVisual>),
                    slash_visuals::animate_slash
                        .after(ambition_sim_view::PresentedPoseSet)
                        .after(slash_visuals::spawn_slash_effects)
                        .run_if(bevy::prelude::any_with_component::<slash_visuals::SlashVisual>),
                    mark_beacon::sync_mark_beacon_visual
                        .run_if(ambition_sim_view::rows_or_drawn::<ambition_sim_view::MarkBeaconsView, mark_beacon::MarkBeaconVisual>)
                        .after(actors::sync_visuals),
                    // A clock above a body that carries one (the delayed mark's
                    // telegraph). After `sync_visuals`, so it uses this frame's pose.
                    body_clock::sync_body_clock_visuals
                        .run_if(ambition_sim_view::rows_or_drawn::<ambition_sim_view::BodyClocksView, body_clock::BodyClockVisual>)
                        .in_set(BodyOwnedDrawableSync)
                        .after(actors::sync_visuals),
                    // Derived from `MovingPlatformSet`; never writes it. See
                    // `moving_platforms`.
                    moving_platforms::sync_moving_platform_visuals
                        .run_if(moving_platforms::platforms_or_their_visuals)
                        .after(ambition_sim_view::PresentedPoseSet),
                    // A body in the cart behind its near rail: after the
                    // bodies are placed, and before every drawable placed
                    // from a body's root (its parts, flash, held art), so
                    // they are placed from the seat this frame.
                    (
                        moving_platforms::seat_bodies_in_vessels
                            .run_if(moving_platforms::platforms_or_seated_bodies),
                        covers::sync_picture_covers.after(moving_platforms::sync_moving_platform_visuals),
                        covers::open_covers_for_players
                            .run_if(covers::covers_or_hidden_actors)
                            .after(moving_platforms::seat_bodies_in_vessels)
                            .after(covers::sync_picture_covers),
                    )
                        .after(actors::sync_visuals)
                        .before(BodyOwnedDrawableSync)
                        .before(posed_hand::HeldItemPresentationSet),
                )
                    .after(item_visuals::report_unloadable_item_art)
                    .after(ambition_sim_view::FrameViewSync)
                    .run_if(session_presentation_is_ready),
            );

        // The sprite-effect capability, installed unconditionally and outside
        // the portal cfg: `SpriteEffect` is an engine concept any sprite may
        // carry, not a portal feature.
        app.add_plugins(ambition_sprite_fx::SpriteFxPlugin);

        // The off-screen bubble of a cast member (`CastFramingTuning::bubble`).
        // Its camera requests sprite slots for the close-up.
        if app.get_sub_app(bevy::render::RenderApp).is_some() {
            app.init_resource::<cast_bubble::CastBubbles>().add_systems(
                bevy::prelude::Update,
                cast_bubble::present_cast_bubbles
                    .run_if(cast_bubble::bubbles_are_asked_for_or_drawn)
                    .after(ambition_sim_view::PresentedPoseSet)
                    .after(camera::ViewCameraSet)
                    .before(actors::rigged::RiggedDriveSet),
            );
        }

        // Portal-gun visuals (placed-portal quads, partial-transit pieces, the
        // disorientation and mode indicators) live in
        // `ambition_portal2d_presentation`. The sandbox adds its plugin, places
        // its set, and bridges host seams (see `ambition_portal2d::host_adapter`).
        // Gravity visuals and the F7 dev off-switch stay host-side.
        #[cfg(feature = "portal_render")]
        if ambition_portal2d_presentation::portals_are_simulated(app) {
            use ambition_portal2d_presentation::{PortalPresentationPlugin, PortalPresentationSet};
            // Measurement only (D-HEADLESS-DESPAWN): a view-cone capture rig
            // renders to an `Image`. With `backends: None` there is no RenderApp,
            // so the image never fills, and despawning its `Camera` runs a hook
            // that reads a resource only `SyncWorldPlugin` creates. The LDtk
            // runtime is gated on the same fact (Ambition's provider).
            let has_render_app = app.get_sub_app(bevy::render::RenderApp).is_some();
            app.add_plugins(PortalPresentationPlugin {
                view_cones: has_render_app,
                ..PortalPresentationPlugin::default()
            });
            // Portal body-copy visuals run after the player animator, not only
            // `sync_visuals`: trimmed sprites change `Sprite::custom_size` and
            // `Anchor` during animation, and the exit copy clones the final basis.
            app.configure_sets(
                Update,
                PortalPresentationSet
                    .after(actors::animate_player)
                    .after(camera::ViewCameraSet)
                    .after(ambition_portal2d_presentation::PortalObservationSet),
            );
            app.add_systems(
                Update,
                camera::publish_portal_window_views
                    .after(camera::ViewCameraSet)
                    .before(PortalPresentationSet),
            );
            // The time bodies are drawn at, so a moving opening is drawn at
            // it too (V3).
            app.add_systems(
                Update,
                publish_portal_presented_time
                    .after(ambition_sim_view::PresentedPoseStage::SamplePhase)
                    .before(PortalPresentationSet),
            );
            // Where each drawn limb is cut at a portal's line: the lines of
            // light on limbs are laid on it (`limb_seams`).
            app.add_systems(
                Update,
                actors::publish_limb_seams
                    .after(actors::animate_characters)
                    .after(actors::BossAnimation)
                    .before(PortalPresentationSet)
                    .run_if(session_presentation_is_ready),
            );
        }
        // Gravity zones are not portals; they shared the portal build feature.
        #[cfg(feature = "portal_render")]
        app.add_systems(
            Update,
            (
                gravity_visuals::sync_gravity_zone_visual
                    .run_if(gravity_visuals::a_zone_or_its_visual_stands)
                    .after(actors::sync_visuals),
            )
                .run_if(session_presentation_is_ready),
        );
    }
}

/// Schedules the per-frame visual animation chain into
/// [`ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync`].
///
/// Spawns dynamic feature visuals first (so `sync_visuals` finds them the same
/// frame), then mirrors transforms and atlas indices, upgrades enemy and boss
/// sprites, ticks the per-actor animators, and ends with provider-authored
/// wielded-item overlays.
///
/// Pinned `.after(map_menu::handle_map_menu_hotkeys)`: the map-menu input is
/// the last presentation-input system this set runs after.
pub struct PresentationVisualAnimationPlugin;

impl bevy::prelude::Plugin for PresentationVisualAnimationPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        vessel_order::install(app);
    app.init_resource::<ambition_sprite_sheet::SpriteContent>();
        app.init_resource::<ambition_sfx::SfxListeners>();
        app.add_systems(bevy::prelude::PostUpdate, audio_listeners::room_sounds
            .after(ambition_sfx::SfxPresentationSet::Listeners)
            .before(ambition_sfx::SfxPresentationSet::Playback));
        app.add_systems(bevy::prelude::PostUpdate, audio_listeners::publish_audio_listeners
            .in_set(ambition_sfx::SfxPresentationSet::Listeners));

        use bevy::prelude::{IntoScheduleConfigs, Update};
        // Every visual below draws from frame-clock presented poses, so the
        // resample must run first. Both sides are in `Update` for all three sim
        // hosts.
        app.configure_sets(
            Update,
            ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync
                .after(ambition_sim_view::PresentedPoseSet),
        );
        app.init_resource::<wielded_item_visuals::WieldedItemVisualCatalog>();
        app.init_resource::<slash_visuals::SlashSources>();
        // The fallback census ("which published views is nothing drawing") is
        // what the room-transition cover waits on. The chain below publishes it.
        // The dormant system clears it, because a `Resource` is not cleaned up
        // with its session, and a stale non-zero census blacks out the screen
        // until the cover deadline.
        app.init_resource::<features::UnclaimedFeatureViews>();
        app.add_systems(
            Update,
            features::forget_unclaimed_feature_views_while_dormant
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(bevy::ecs::schedule::common_conditions::not(
                    session_presentation_is_ready,
                )),
        );
        // Content-owned projectile art registry (empty until a game registers
        // looks). The renderer resolves each projectile's `ProjectileVisualId`
        // through it.
        app.init_resource::<ambition_projectiles::ProjectileVisualCatalog>();
        #[cfg(not(target_os = "android"))]
        if app.world().contains_resource::<bevy::asset::Assets<bevy::mesh::Mesh>>() {
            app.init_resource::<planar_mesh::PlanarUnitQuad>();
        }
        hit_flash::add_hit_flash_material_plugin(app);
        #[cfg(not(target_os = "android"))]
        rain::on_bodies::install(app);
        ignition::install(app);
        #[cfg(not(target_os = "android"))]
        looks::install(app);
        actor_glow::add_actor_glow_material_plugin(app);
        // The live layer of the bubble shield: a shader, on Android as the hit
        // flash is (not there).
        #[cfg(not(target_os = "android"))]
        app.add_plugins(crate::bubble_shield_fx::BubbleShieldFxPlugin);
        app.add_plugins(shifted_image::ShiftedImagePlugin);
        // The wormhole of a gate: a shader, at Ultra only.
        #[cfg(not(target_os = "android"))]
        app.add_plugins(crate::gate_portal_fx::GatePortalFxPlugin);
        // Every mesh built on the CPU is drawn through the portals by the one
        // writer; line effects (rays' looks, lightning decorations) are its
        // first producers.
        app.add_plugins((
            crate::folded_mesh::FoldedMeshPlugin,
            crate::lines::LinesPlugin,
            crate::attack_marks::AttackMarksPlugin,
        ));
        // The light of the time of day multiplies the world (its material).
        app.add_plugins(crate::rendering::daylight::DaylightPlugin);
        // The darkness of a dark room, summed per pixel at High and Ultra (its material).
        app.add_plugins(crate::rendering::darkness::DarknessPlugin);
        app.configure_sets(
            Update,
            ActorOverlaySet
                .after(actors::animate_characters)
                .after(actors::rigged::RiggedDriveSet)
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(session_presentation_is_ready),
        );
        app.configure_sets(
            Update,
            BossOverlaySet
                .after(BossAnimation)
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(session_presentation_is_ready),
        );
        // FrameViewSync publishes the actor animation index before visual sync.
        app.add_systems(
            Update,
            (
                // Spawn visuals for encounter-spawned enemies before `sync_visuals`
                // reads them, and remove ones whose sim feature is gone (an expired
                // drop), so a room does not collect invisible sprites.
                features::spawn_dynamic_feature_visuals,
                features::despawn_dead_dynamic_feature_visuals,
                // The selected-character binder: install or rebind the worn
                // character's sheet, animator, and anchor from `CharacterForm`.
                // Before the fallback, so a worn player never gets the neutral
                // rectangle. The app and every demo use this one path.
                actors::bind_worn_character_presentation,
                // Fallback for a bare `PlayerVisual` with no worn identity (a
                // minimal shell): prepare its frame before `sync_visuals` places it.
                actors::ensure_player_visual_sprite,
                actors::sync_visuals.in_set(SpriteVisualSync).in_set(BodySpritesPlaced),
                actors::upgrade_actor_sprites,
                // Grouped: player and prop quality refreshes touch disjoint entities,
                // so they need no order. Nesting also keeps this tuple within Bevy's
                // 20-system limit.
                (
                    actors::refresh_player_sprites_for_resident_quality,
                    actors::refresh_prop_sprites_on_game_assets_change,
                ),
                // The boss systems draw named bosses only: they sleep where no
                // live room's game has any (`Capability::BossEncounters`).
                actors::upgrade_boss_sprites.run_if(boss_stage::bosses_are_shown_or_were).in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters)),
                // Before the character animators and the rigged driver: a boss
                // drawn from parts (`BossSheetSpec::parts`) is posed from the
                // cell this draws, and the driver then replaces this baked frame
                // on the root. Drawn after the driver, the baked frame would
                // cover the parts.
                actors::animate_bosses.run_if(bevy::prelude::any_with_component::<ambition_sprite_sheet::boss::BossAnimator>).in_set(actors::BossAnimation).in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters)),
                actors::animate_player.in_set(actors::CharacterAnimation),
                ((actors::start_bark_poses, actors::speakers_of_the_bubbles_talk.run_if(bevy::prelude::resource_exists::<ambition_sim_view::talking::TalkingBodies>)), actors::animate_characters.in_set(actors::CharacterAnimation)).chain(),
                (actors::animate_props, world::show_props_by_their_flags, train_times::write_train_times),
                #[cfg(not(target_os = "android"))]
                hit_flash::sync_hit_flash_overlays
                    .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<
                        planar_mesh::PlanarUnitQuad,
                    >)
                    .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<
                        bevy::asset::Assets<hit_flash::HitFlashMaterial>,
                    >)
                    .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<
                        bevy::asset::Assets<bevy::image::TextureAtlasLayout>,
                    >)
                    .in_set(BodyOwnedDrawableSync),
                #[cfg(not(target_os = "android"))]
                hit_flash::cleanup_hit_flash_overlays,
                actors::animate_feature_sprites,
                // Provider-authored over-hand item sprites, from the wielded-item
                // read model and the app-local visual catalog.
                wielded_item_visuals::sync_wielded_item_visuals
                    .after(actors::rigged::RiggedDriveSet)
                    .in_set(posed_hand::HeldItemPresentationSet),
                // A body in a room that did not author it is drawn as its
                // home room draws it, before the fallback below looks.
                world::present_visiting_bodies,
                // The fallback runs last, after every family: a body the sim
                // published that no family claimed gets a marked rectangle. It must
                // be registered only once, here, under the session gate.
                features::draw_unclaimed_feature_views,
            )
                .chain()
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(session_presentation_is_ready),
        );

        // The light about each glowing actor, after the frame, the look and
        // the impostor of its body are chosen, so it is at the drawn place.
        app.add_systems(
            bevy::prelude::Startup,
            actor_glow::build_actor_glow_picture
                .run_if(bevy::ecs::schedule::common_conditions::resource_exists::<bevy::asset::Assets<bevy::image::Image>>),
        );
        app.add_systems(
            Update,
            (actor_glow::grant_player_glows, actor_glow::sync_actor_glows)
                .chain()
                .after(actors::sync_visuals)
                .after(actors::animate_player)
                .after(actors::animate_characters)
                .after(passage_visuals::apply_passage_looks)
                .after(actors::rigged::RiggedDriveSet)
                .in_set(BodyOwnedDrawableSync)
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(session_presentation_is_ready)
                .run_if(actor_glow::glows_are_wanted_or_drawn),
        );
        // A body in a passage through a door or a gate: its size, opacity and
        // shade, after the animator's frame and tint and before the part
        // driver reads them; and the door it goes through, opening.
        app.add_systems(
            Update,
            (
                passage_visuals::apply_passage_looks
                    .after(actors::animate_player)
                    .after(actors::animate_characters)
                    .before(actors::rigged::RiggedDriveSet),
                actor_entrance::present_actor_entrances
                    .after(passage_visuals::apply_passage_looks)
                    .before(actors::rigged::follow_limb_twins)
                    .before(actors::rigged::RiggedDriveSet),
                // A squashed body is drawn flat (crushing C6), on the scale
                // the body was placed at, before the part driver reads it.
                squash_visuals::present_squashed_bodies
                    .after(actors::sync_visuals)
                    .after(passage_visuals::apply_passage_looks)
                    .before(actors::rigged::RiggedDriveSet),
                // Do not pin this after room spawning or dressing. This set
                // runs before RoomTransitionCoverSet, while the room visuals
                // and their art are presented after that cover. An ordering
                // edge to dress_themed_doors creates an Update schedule cycle.
                // The next tick sees the resolved EntityArt/closed sprite;
                // sync_door_openings follows later art changes itself.
                passage_visuals::sync_door_openings.after(actors::sync_visuals),
                passage_visuals::open_door_props.run_if(passage_visuals::a_door_is_open),
            )
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(session_presentation_is_ready),
        );
        // The rigged-sprite trial (`actors::rigged`): bind after the sheet
        // binders have settled which sheet and tier a root wears, draw after
        // both animators have chosen this frame's row and frame. Both do
        // nothing unless the trial is admitted.
        require_world_compositing(app);
        // Every camera layered into a window shares its main texture, or the
        // window goes black under its HUD (`window_camera_stack`).
        app.add_systems(bevy::app::Last, window_camera_stack::report_incompatible_window_stacks);
        app.add_observer(actors::rigged::retire_rigged_presentation);
        app.init_resource::<actors::rigged::RiggedImpostorAtlas>();
        // Who reads a part-drawn body as one image this frame, declared before
        // the driver composites those bodies (`ComposedBodyDemand`).
        app.init_resource::<ambition_sprite_sheet::character::rigged::ComposedBodyDemand>();
        app.configure_sets(
            Update,
            ambition_sprite_sheet::character::rigged::ComposedBodyDemandSet
                .before(actors::rigged::RiggedDriveSet)
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                ),
        );
        app.add_systems(
            Update,
            (
                #[cfg(not(target_os = "android"))]
                hit_flash::sample_hit_flashes
                    .after(passage_visuals::apply_passage_looks)
                    .after(actors::sync_visuals),
                passage_visuals::declare_passage_fade_demand,
                // A look's authored colours, and the composited image they
                // are applied to (`character_color_shift`).
                character_color_shift::declare_color_shift_demand
                    .after(character_color_shift::wear_authored_color_shifts),
                character_color_shift::wear_authored_color_shifts,
                // A limb drawn by itself in a portal pair follows its body
                // after the body's frame and look are chosen.
                actors::rigged::follow_limb_twins
                    .after(moving_platforms::seat_bodies_in_vessels)
                    .after(passage_visuals::apply_passage_looks)
                    .after(actors::animate_characters)
                    .after(actors::BossAnimation)
                    .after(actors::pose_boss_part_animators),
            )
                .in_set(ambition_sprite_sheet::character::rigged::ComposedBodyDemandSet)
                .run_if(session_presentation_is_ready),
        );
        actors::rigged::add_rigged_impostor_material_plugin(app);
        actors::rigged::plane_raster::install(app);
        app.add_systems(
            Update,
            (
                actors::rigged::bind_rigged_presentations
                    .after(actors::upgrade_actor_sprites)
                    .after(actors::refresh_player_sprites_for_resident_quality)
                    .after(moving_platforms::sync_moving_platform_visuals)
                    .before(actors::animate_player),
                // A boss drawn from parts: demanded, bound once its sheet is
                // realized, and posed from the cell `animate_bosses` drew.
                actors::demand_boss_part_sheets.run_if(bevy::prelude::any_with_component::<ambition_sprite_sheet::boss::BossAnimator>).in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters)),
                actors::bind_boss_part_animators
                    .run_if(bevy::prelude::any_with_component::<ambition_sprite_sheet::boss::BossAnimator>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters))
                    .after(actors::upgrade_boss_sprites)
                    .before(actors::rigged::bind_rigged_presentations),
                actors::pose_boss_part_animators
                    .run_if(bevy::prelude::any_with_component::<ambition_sprite_sheet::boss::BossAnimator>)
                    .in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters))
                    .after(actors::BossAnimation)
                    .before(actors::rigged::RiggedDriveSet),
                (actors::rigged::advance_performed_body_warps, actors::rigged::start_body_dissolves).chain().before(actors::rigged::RiggedDriveSet),
                actors::rigged::rigged_presentation_drive()
                    .after(camera::ViewCameraSet)
                    .after(actors::rigged::bind_rigged_presentations)
                    .after(actors::animate_player)
                    .after(actors::animate_characters)
                    .after(actors::animate_props)
                    .after(actors::BossAnimation)
                    .before(hit_flash::sync_hit_flash_overlays)
                    .in_set(BodyOwnedDrawableSync),
            )
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(session_presentation_is_ready),
        );

        // The hard-launch trail and smash-charge cues read only a read model
        // and write only messages, so they need no edge against the sprite
        // chain. They share this set for the session gate, which
        // `schedule_tests` checks.
        app.add_systems(
            Update,
            (
                launch_trail::emit_launch_trails.run_if(launch_trail::a_body_is_launched),
                locomotion_dust::emit_locomotion_dust,
                (engines::run_the_engines, engines::light_the_line).run_if(engines::engines_are_authored),
                dash_afterimage::leave_dash_afterimages.after(actors::rigged::RiggedDriveSet),
                knockout::emit_knockout_beat
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_vfx::vfx::KnockoutBeatRequested>),
                // Before the drive, which samples no picture for a body
                // that is out of the world: this reads its last one.
                star_fall::start_star_falls
                    .before(actors::rigged::RiggedDriveSet)
                    .run_if(ambition_platformer2d_core::a_message_waits::<ambition_vfx::vfx::KnockoutBeatRequested>),
                body_cues::emit_smash_charge_cues,
                body_cues::emit_parry_cues,
                // Stars only over a shattered guard.
                dizzy_stars::emit_dizzy_stars
                    .run_if(|breaks: bevy::prelude::Res<ambition_sim_view::GuardBreaksView>| !breaks.0.is_empty()),
            )
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                )
                .run_if(session_presentation_is_ready),
        );
        // What the systems above left behind, until it is gone.
        bevy_system_sleep::sleep_until(app, &[], bevy_system_sleep::any::<bevy::prelude::With<dash_afterimage::DashAfterimage>>(), |app| {
            app.add_systems(
                Update,
                dash_afterimage::fade_dash_afterimages
                    .before(dash_afterimage::leave_dash_afterimages)
                    .in_set(
                        ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                    )
                    .run_if(session_presentation_is_ready),
            );
        });
        bevy_system_sleep::sleep_until(app, &[], bevy_system_sleep::any::<bevy::prelude::With<star_fall::StarFall>>(), |app| {
            app.add_systems(
                Update,
                star_fall::fall_away
                    .after(star_fall::start_star_falls)
                    .in_set(
                        ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync,
                    )
                    .run_if(session_presentation_is_ready),
            );
        });

        // A live room's static visuals and parallax are not respawned here:
        // `present_live_room_visuals` and `present_live_room_parallax`
        // (`SessionRoomVisualsPlugin`) give each live room its own.
    }
}

#[cfg(test)]
mod schedule_tests {
    use super::*;

    /// A boss overlay reads the cell the boss animator chose THIS frame.
    ///
    /// The probe in [`BossAnimation`] writes the frame number as the cell; the
    /// probe in [`BossOverlaySet`] records the frame and the cell it reads. An overlay that ran
    /// before the animator would read the frame before.
    #[test]
    fn a_boss_overlay_reads_the_cell_chosen_this_frame() {
        use bevy::prelude::{App, IntoScheduleConfigs, Res, ResMut, Resource, Update};

        #[derive(Resource, Default)]
        struct Frame(u32);
        #[derive(Resource, Default)]
        struct DrawnCell(u32);
        #[derive(Resource, Default)]
        struct OverlayCell(Vec<(u32, u32)>);

        let mut app = App::new();
        app.add_plugins((bevy::MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.add_plugins(PresentationVisualAnimationPlugin);
        // The chain's own systems need a session's resources, which this app
        // has none of. They are skipped; the two probes are what this reads.
        app.set_error_handler(bevy::ecs::error::ignore);
        app.init_resource::<Frame>()
            .init_resource::<DrawnCell>()
            .init_resource::<OverlayCell>();
        app.world_mut()
            .spawn(ambition_platformer2d_shared_tangle::lifecycle::SessionRoot(
                ambition_platformer2d_shared_tangle::lifecycle::SessionScopeId(1),
            ));
        app.add_systems(bevy::prelude::First, |mut frame: ResMut<Frame>| frame.0 += 1);
        app.add_systems(
            Update,
            (|frame: Res<Frame>, mut cell: ResMut<DrawnCell>| cell.0 = frame.0).in_set(BossAnimation),
        );
        app.add_systems(
            Update,
            (|frame: Res<Frame>, cell: Res<DrawnCell>, mut seen: ResMut<OverlayCell>| {
                seen.0.push((frame.0, cell.0));
            })
            .in_set(BossOverlaySet),
        );
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(
            app.world().resource::<OverlayCell>().0,
            [(1, 1), (2, 2), (3, 3)],
            "the overlay read a cell the boss animator had not chosen this frame"
        );
    }

    /// The room's visuals must be spawned inside the ordered visual chain, not
    /// unordered in `Update`.
    ///
    /// `Platformer2dSimulationPhase::PresentationVisualSync` sounds like a
    /// sim phase, but its members and the respawn are all registered in `Update`,
    /// so an ordinary edge works. Without it, a room transition leaves every
    /// authored feature with a stand-in.
    #[test]
    fn the_room_visual_respawn_is_inside_the_presentation_chain() {
        use bevy::ecs::schedule::{Schedules, SystemSet};
        use bevy::prelude::{App, Update};

        // The plugin installs a `Material2dPlugin`, so a bare `App` panics in
        // `bevy_asset`. Minimal plus asset plugins are enough to build the
        // schedule.
        let mut app = App::new();
        app.add_plugins((bevy::MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.add_plugins(PresentationVisualAnimationPlugin);

        // Systems cannot be matched by name: without Bevy's `debug` feature,
        // every name is a placeholder. So the assertion is a count: every
        // system this plugin puts in `Update` must be inside the ordered set.
        let total = {
            let schedules = app.world().resource::<Schedules>();
            schedules
                .get(Update)
                .expect("Update exists")
                .graph()
                .systems
                .len()
        };
        // `systems_in_set` works only on a built graph; an unbuilt one reports
        // `Uninitialized`, not an empty set. Build it without running anything.
        app.world_mut()
            .resource_scope(|world, mut schedules: bevy::prelude::Mut<Schedules>| {
                schedules
                    .get_mut(Update)
                    .expect("the plugin registers systems in Update")
                    .initialize(world)
                    .expect("the Update schedule builds");
            });
        let schedules = app.world().resource::<Schedules>();
        let ordered = schedules
            .get(Update)
            .expect("Update exists")
            .graph()
            .systems_in_set(
                ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync
                    .intern(),
            )
            .expect("the chain registers that set in Update")
            .len();
        assert!(total > 0, "the plugin registers systems in Update at all");
        assert_eq!(
            ordered, total,
            "{} of this plugin's {total} `Update` systems are inside \
             PresentationVisualSync. The stragglers have no ordering and no \
             flush point against `draw_unclaimed_feature_views`, so whatever \
             they spawn may not be visible when the floor asks what is undrawn \
             — which draws a stand-in for every authored feature and holds the \
             room-transition cover black for its full deadline. \
             `respawn_room_visuals_on_request` was the straggler.",
            ordered
        );
    }
}

pub mod presented_bodies;
pub mod attached_visuals;

/// When in the tick bodies are drawn, for the portal visuals (V3): a phase
/// ahead of the newest pose by default (`PresentedPose` extrapolates), or a
/// phase into the last tick when the game interpolates.
#[cfg(feature = "portal_render")]
fn publish_portal_presented_time(
    phase: Option<bevy::prelude::Res<ambition_sim_view::PresentationPhase>>,
    framing: Option<bevy::prelude::Res<ambition_platformer2d_shared_tangle::markers::CastFramingTuning>>,
    mut time: bevy::prelude::ResMut<ambition_portal2d_presentation::PortalPresentedTime>,
) {
    let phase = phase.map_or(0.0, |phase| phase.get());
    let interpolate = framing.is_some_and(|framing| framing.interpolate_poses);
    let at = ambition_portal2d_presentation::PortalPresentedTime(if interpolate { phase } else { 1.0 + phase });
    if *time != at {
        *time = at;
    }
}
