//! Generic platformer room presentation.
//!
//! [`PlatformerPresentationPlugin`] installs the gameplay camera, room/parallax
//! visuals, sprite animation, and player-visual scheduling. Session room visuals
//! can also be installed independently by hosts with their own camera stack.
//! HUD, menus, audio, dev overlays, and game-specific presentation remain host
//! responsibilities. Missing art falls back to the renderer's ordinary block
//! representation.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
use ambition_platformer2d_shared_tangle::lifecycle::SessionScopeSet;
use ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings;

use crate::rendering::{FollowEachViewAppExt as _, PlayerVisualSchedulePlugin, PresentationVisualAnimationPlugin};

/// System set for this plugin's one-shot host-resident `Startup` work, so a game
/// can order its own presentation setup against it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlatformerPresentationSetupSet;

/// Per-session room presentation, independent of the provider. Each live room
/// gets its static visuals and its parallax, stamped with that room
/// (`present_live_room_visuals`, `present_live_room_parallax`).
///
/// `PlatformerPresentationPlugin` includes it. A host with its own camera and
/// presentation stack (the Ambition shell host) adds only this plugin.
pub struct SessionRoomVisualsPlugin;

impl Plugin for SessionRoomVisualsPlugin {
    fn build(&self, app: &mut App) {
        ambition_sprite_fx::install_mesh_fragment_shader(app);
        // Room visuals include world labels, so this composition also installs their layout pass.
        // `WorldLabelLayoutPlugin` is idempotent.
        app.add_plugins(crate::rendering::WorldLabelLayoutPlugin);
        crate::rendering::planar_mesh::install_planar_mesh_2d::<bevy::sprite_render::ColorMaterial>(app);
        // Room/parallax passes consume the resolved quality budget; install its idempotent owner.
        app.add_plugins(crate::quality::VisualQualityPlugin);
        if !app.is_plugin_added::<crate::render_executors::RenderExecutorsPlugin>() {
            app.add_plugins(crate::render_executors::RenderExecutorsPlugin);
        }
        if !app.is_plugin_added::<crate::late_mesh_specialization::LateMeshSpecializationPlugin>() {
            app.add_plugins(crate::late_mesh_specialization::LateMeshSpecializationPlugin);
        }
        app.init_resource::<PhysicsSandboxSettings>();
        app.add_plugins((
            RoomObjectsPlugin,
            RoomTerrainPlugin,
            RoomBackdropPlugin,
            RoomLightPlugin,
            RoomAirPlugin,
            BossStagePlugin,
            AreaCardPlugin,
        ));
    }
}

/// The blocks of a room, its doors, gates, lock walls and set pieces, and the
/// shadows on its ground.
pub struct RoomObjectsPlugin;

impl Plugin for RoomObjectsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            crate::rendering::present_live_room_visuals
                .in_set(SessionScopeSet::Presentation)
                .in_set(crate::rendering::RoomVisualsPresented),
        );
        app.add_systems(
            Update,
            crate::rendering::build_room_grids
                .after(crate::rendering::present_live_room_visuals)
                .run_if(crate::rendering::has_open_room_grid),
        );
        // A door lock's default look, drawn from its phase.
        app.add_systems(
            Update,
            crate::rendering::door_lock_visuals::sync_door_lock_visuals
                .after(crate::rendering::present_live_room_visuals),
        );
        // Phase projection follows the room sprites and the current body poses.
        bevy_system_sleep::sleep_until(app, &[], crate::rendering::gate_portal_visuals::gates_are_authored, |app| {
            app.add_systems(
                Update,
                (
                    crate::rendering::gate_portal_visuals::sync_portal_sprite_visibility,
                    crate::rendering::gate_portal_visuals::sync_portal_sprite_animation,
                    crate::rendering::gate_portal_visuals::sync_portal_ring_animation,
                    crate::rendering::gate_portal_visuals::sync_ring_lit_glyphs
                        .in_set(crate::rendering::RingGlyphsLit)
                        .after(crate::rendering::gate_portal_visuals::sync_portal_ring_animation),
                    crate::rendering::gate_portal_visuals::sync_wormhole_destination_hue,
                )
                    .after(crate::rendering::present_live_room_visuals)
                    .after(crate::rendering::sync_visuals)
                    // A tier landing rebinds the membrane and ring: draw them from
                    // the rebound animator this tick, not the bundle's idle frame.
                    .after(crate::rendering::refresh_prop_sprites_on_game_assets_change)
                    .run_if(crate::rendering::session_presentation_is_ready)
                    .run_if(resource_exists::<ambition_platformer2d_world::rooms::GatePortalRegistry>)
                    .run_if(resource_exists::<ambition_platformer2d_world::rooms::GatePortalPhases>),
            );
        });
        // A knocked-out body spins as it flies.
        app.add_systems(
            Update,
            crate::rendering::launched::spin_launched_visuals
                .after(crate::rendering::sync_visuals)
                .run_if(any_with_component::<ambition_platformer2d_shared_tangle::body::Launched>),
        );
        // A scene's set pieces: a stage panel raised, a bulb blinking.
        app.add_systems(
            Update,
            crate::rendering::set_pieces::pose_set_pieces
                .after(crate::rendering::present_live_room_visuals)
                .run_if(any_with_component::<ambition_platformer2d_world::rooms::RoomSetPieces>)
                .run_if(crate::rendering::session_presentation_is_ready),
        );
        app.add_systems(
            Update,
            (
                crate::rendering::sync_lock_wall_visuals,
                crate::rendering::slide_lock_wall_visuals
                    .run_if(any_with_component::<crate::rendering::LockWallSlide>),
                crate::rendering::crumble_lock_wall_visuals
                    .run_if(any_with_component::<crate::rendering::LockWallCrumble>),
            )
                .chain()
                .after(crate::rendering::present_live_room_visuals)
                .run_if(crate::rendering::session_presentation_is_ready),
        );
        #[cfg(feature = "portal_render")]
        app.add_systems(
            Update,
            crate::rendering::portal_body_demand::declare_portal_body_demand
                .after(crate::rendering::actors::rigged::follow_limb_twins)
                .after(ambition_portal2d_presentation::PortalObservationSet)
                .in_set(ambition_sprite_sheet::character::rigged::ComposedBodyDemandSet)
                .run_if(bevy::prelude::any_with_component::<
                    ambition_portal2d_presentation::PlacedPortal,
                >),
        );
        app.add_systems(Update, ambition_platformer2d_world::game_look::report_looks_of_no_room);
        // The shadow of each body on the ground under it, at the place the body is drawn this
        // frame. Only in the rooms of a game whose look has them.
        app.add_systems(
            Update,
            crate::rendering::ground_shadows::sync_ground_shadows
                .run_if(crate::rendering::ground_shadows::shadows_are_asked_for_or_drawn)
                .after(ambition_sim_view::PresentedPoseSet),
        );
    }
}

/// The art of the room's theme on its blocks, fixtures and surface chains.
pub struct RoomTerrainPlugin;

impl Plugin for RoomTerrainPlugin {
    fn build(&self, app: &mut App) {
        // The composition that spawns blocks also applies authored per-block art overrides.
        app.add_systems(Update, crate::rendering::apply_entity_art.in_set(crate::rendering::EntityArtApplied));
        // After it, so a tile a game names is sized in the frame it is bound.
        app.add_systems(
            Update,
            crate::rendering::fit_tiled_block_tiles.after(crate::rendering::apply_entity_art),
        );
        app.init_resource::<crate::rendering::terrain_skin::TerrainDecorDensity>();
        app.register_type::<crate::rendering::terrain_skin::TerrainDecorDensity>();
        app.add_plugins(crate::rendering::painted_tiles::PaintedTilesPlugin);
        // The skin of the room's theme goes on its blocks, after a block with art of its own has
        // said so.
        app.add_systems(
            Update,
            (
                crate::rendering::terrain_skin::lay_room_terrain,
                // Each while one of its rows is not dressed yet.
                crate::rendering::terrain_skin::dress_themed_doors.run_if(
                    |open: Query<
                        (),
                        (
                            With<crate::rendering::terrain_skin::ThemedDoor>,
                            Without<crate::rendering::terrain_skin::TerrainSkinned>,
                            Without<crate::rendering::EntityArt>,
                        ),
                    >| !open.is_empty(),
                ),
                crate::rendering::terrain_skin::dress_themed_fixtures.run_if(
                    |open: Query<
                        (),
                        (
                            With<crate::rendering::terrain_skin::ThemedFixture>,
                            Without<crate::rendering::terrain_skin::TerrainSkinned>,
                        ),
                    >| !open.is_empty(),
                ),
            )
                .after(crate::rendering::apply_entity_art),
        );
        app.add_systems(
            Update,
            crate::rendering::terrain_skin::animate_liquid_fixtures
                .after(crate::rendering::terrain_skin::dress_themed_fixtures)
                .run_if(any_with_component::<crate::rendering::terrain_skin::LiquidFixtureMotion>),
        );
        // The earth under a surface chain and the cap on each of its segments.
        app.add_systems(
            Update,
            (
                crate::rendering::chain_skin::build_chain_earth_meshes
                    .run_if(crate::rendering::chain_skin::an_earth_is_unsettled),
                crate::rendering::chain_skin::dress_chain_turf.run_if(crate::rendering::chain_skin::a_turf_is_undressed),
            ),
        );
    }
}

/// The painted background of a room, for each view.
pub struct RoomBackdropPlugin;

impl Plugin for RoomBackdropPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            crate::rendering::ensure_active_room_parallax_theme
                .after(crate::quality::VisualQualitySet)
                .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists),
        );
        app.add_systems(
            Update,
            crate::rendering::present_live_room_parallax
                .in_set(SessionScopeSet::Presentation)
                .in_set(crate::rendering::BackdropSelectionSet)
                .after(crate::rendering::ensure_active_room_parallax_theme),
        );
        // Each view that frames a room draws its own parallax panels, because
        // a panel is placed against its view's camera (`rendering::per_view`).
        // The copies are made after the backdrop is selected, and the panels
        // are placed after the copies, so a new copy is placed on the frame it
        // appears. No session-world guard is needed; these systems operate
        // only on the view/layer entities that exist.
        app.follow_each_view::<crate::rendering::ParallaxLayerVisual>().configure_sets(
            Update,
            crate::rendering::ViewCopySet.after(crate::rendering::present_live_room_parallax),
        );
        app.add_systems(
            Update,
            crate::rendering::sync_parallax_layers
                .in_set(crate::rendering::ParallaxPresentationSet)
                .in_set(crate::rendering::ParallaxLayerPlacementSet)
                .after(crate::rendering::ViewCopySet)
                .after(crate::rendering::present_live_room_parallax),
        );
        // A room's spatial scenery: the 2D view's head-on projection of each
        // card, placed with the parallax panels against the same sights.
        crate::rendering::far_art::install(app);
        crate::rendering::spatial_scenery::install_plane_view(app);
        app.add_systems(
            PostUpdate,
            crate::rendering::bind_parallax_sprites
                .after(bevy::camera::CameraUpdateSystems)
                .after(crate::rendering::view_isolation::isolate_per_view_projections)
                .before(bevy::camera::visibility::VisibilitySystems::CalculateBounds),
        );
    }
}

/// The light of the hour, the weather and the darkness of a room.
pub struct RoomLightPlugin;

impl Plugin for RoomLightPlugin {
    fn build(&self, app: &mut App) {
        // The light of the time of day, over the camera's view (a game that
        // states no `daylight` for its rooms has none).
        app.add_systems(
            Update,
            crate::rendering::daylight::light_the_world
                .run_if(crate::rendering::daylight::daylight_is_stated
                    .or_else(any_with_component::<crate::rendering::daylight::DaylightVeil>))
                .after(crate::rendering::ViewCameraSet),
        );
        crate::rendering::rain::install(app);
        // Each view gets the darkness and ambient color of its room.
        app.add_systems(
            Update,
            crate::rendering::darkness::darken_the_room
                .after(crate::rendering::ViewCameraSet)
                .after(ambition_sim_view::PresentedPoseSet),
        );
    }
}

/// The haze and the motes in the air of a room.
pub struct RoomAirPlugin;

impl Plugin for RoomAirPlugin {
    fn build(&self, app: &mut App) {
        // The cloud that a game puts behind the actors of a view.
        app.add_systems(
            Update,
            (crate::rendering::view_haze::hang_the_haze, crate::rendering::view_haze::sink_behind_the_haze)
                .after(crate::rendering::ParallaxLayerPlacementSet)
                .after(crate::rendering::label_layout::WorldLabelLayoutSet)
                .run_if(any_with_component::<crate::rendering::view_haze::ViewHaze>
                    .or_else(any_with_component::<crate::rendering::view_haze::HazeSheet>))
                .after(crate::rendering::ViewCameraSet),
        );
        // The motes of each live room's air, one field for each view, and
        // their motion.
        app.follow_each_view::<crate::rendering::ambient_motes::AmbientMote>()
            .configure_sets(Update, crate::rendering::ViewCopySet.after(crate::rendering::ambient_motes::present_room_motes));
        app.add_systems(
            Update,
            (
                crate::rendering::ambient_motes::present_room_motes.in_set(SessionScopeSet::Presentation),
                crate::rendering::ambient_motes::drift_room_motes
                    .run_if(any_with_component::<crate::rendering::ambient_motes::AmbientMote>)
                    .after(crate::rendering::ViewCopySet),
            ),
        );
    }
}

/// What a boss's fight does to the picture: its light, its name card and the
/// slow end.
pub struct BossStagePlugin;

impl Plugin for BossStagePlugin {
    fn build(&self, app: &mut App) {
        // The light a boss asks for in its room (`ambition.boss.stage`).
        // Both sleep where no live room's game has named bosses, after the
        // frame that puts the light and the card away.
        app.add_systems(
            Update,
            crate::rendering::boss_stage::light_the_boss_stage
                .run_if(crate::rendering::boss_stage::bosses_are_shown_or_were)
                .after(crate::rendering::ViewCameraSet)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters)),
        );
        // And its name card, while the conductor asks for it.
        app.add_systems(
            Update,
            crate::rendering::boss_stage::show_boss_name_card
                .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists)
                .run_if(crate::rendering::boss_stage::bosses_are_shown_or_were)
                .after(crate::rendering::ViewCameraSet)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilityPresentationSet(ambition_platformer2d_shared_tangle::capability::Capability::BossEncounters)),
        );
        // A boss's slow-motion finish: the picture drained but the boss, and
        // cinema bars (`ambition_boss_encounter::finish`).
        crate::rendering::boss_finish::install(app);
    }
}

/// The card of an area.
pub struct AreaCardPlugin;

impl Plugin for AreaCardPlugin {
    fn build(&self, app: &mut App) {
        // The card of the area a view's subject has just entered.
        app.add_systems(
            Update,
            crate::rendering::area_card::show_area_card
                .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists)
                .run_if(resource_exists::<ambition_platformer2d_world::scoped_rules::DeclaredRules<ambition_platformer2d_world::area_cards::AreaCards>>),
        );
    }
}

/// See the module docs. The generic platformer presentation: a camera, the room's
/// static visuals, and the sprite/animation chain.
pub struct PlatformerPresentationPlugin;

impl Plugin for PlatformerPresentationPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::quality::VisualQualityPlugin);
        // Without it, text that names the product family draws nothing.
        crate::ui_fonts::UiFontsPlugin::ensure_installed(app);
        app.add_systems(
            Startup,
            spawn_main_camera.in_set(PlatformerPresentationSetupSet),
        );
        app.add_plugins(SessionRoomVisualsPlugin);
        // A hosted game may have installed the same camera capability already.
        if !app.is_plugin_added::<SplitViewRigsPlugin>() {
            app.add_plugins(SplitViewRigsPlugin);
        }
        // Room-transition requests rebuild parallax through the presentation animation plugin.
        app.add_plugins((
            PresentationVisualAnimationPlugin,
            PlayerVisualSchedulePlugin,
            crate::cutscene::CutsceneUiPlugin,
        ));
    }
}

/// Keep one gameplay camera for every view created by an adaptive split.
///
/// The host owns its primary camera. This capability owns only the extra rigs
/// and works in both the generic presentation and a game with a custom host.
pub struct SplitViewRigsPlugin;

impl Plugin for SplitViewRigsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            present_split_view_rigs
                .after(ambition_sim_view::camera_snapshot::CameraObservationSet)
                .before(crate::rendering::ViewCameraSet),
        );
    }
}

/// Layers that every gameplay camera draws before room and view isolation.
///
/// The main camera and each adaptive-split camera must use the same base.
/// Room and view bands are added by the isolation passes, not here.
pub fn gameplay_camera_layers() -> bevy::camera::visibility::RenderLayers {
    let layers = bevy::camera::visibility::RenderLayers::layer(0)
        .with(ambition_platformer2d_shared_tangle::camera_layers::PARALLAX_BACKGROUND_LAYER);
    #[cfg(feature = "portal_render")]
    let layers = layers.with(
        ambition_platformer2d_shared_tangle::camera_layers::PORTAL_WINDOW_RENDER_LAYER,
    );
    layers
}

/// The layer of a thing that the gameplay cameras draw and a portal's capture
/// does not.
pub fn main_view_layer() -> bevy::camera::visibility::RenderLayers {
    #[cfg(feature = "portal_render")]
    return bevy::camera::visibility::RenderLayers::layer(
        ambition_platformer2d_shared_tangle::camera_layers::PORTAL_WINDOW_RENDER_LAYER,
    );
    #[cfg(not(feature = "portal_render"))]
    return bevy::camera::visibility::RenderLayers::layer(0);
}

/// The camera the live-room split gave one of its views (V5).
#[derive(Component, Clone, Copy, Debug)]
pub struct SplitViewCamera;

/// Give each view the live-room split opened ([`ambition_sim_view::SplitForLiveRoom`])
/// one camera, and retire the camera when its view closes.
///
/// The camera is the gameplay rig the single-view host spawns: the world and
/// parallax layers. Its own room band (V3) and view band are added by the
/// isolation passes. Its order is above the host's gameplay rig (0) and below
/// the front HUD (9), one per view id, so two rigs never share an order.
pub fn present_split_view_rigs(
    mut commands: Commands,
    views: Query<(Entity, &ambition_sim_view::LocalViewId), With<ambition_sim_view::SplitForLiveRoom>>,
    rigs: Query<(Entity, &ambition_sim_view::PresentsView), With<SplitViewCamera>>,
) {
    for (rig, presents) in &rigs {
        if !views.contains(presents.0) {
            commands.entity(rig).try_despawn();
        }
    }
    for (view, id) in &views {
        if rigs.iter().any(|(_, presents)| presents.0 == view) {
            continue;
        }
        commands.spawn((
            Camera2d,
            Camera {
                order: 1 + isize::from(id.0.min(7)),
                // The first gameplay camera clears the shared target.
                clear_color: bevy::camera::ClearColorConfig::None,
                ..default()
            },
            MainCamera,
            gameplay_camera_layers(),
            crate::screen_effects::ScreenEffectCamera,
            ambition_sim_view::PresentsView(view),
            SplitViewCamera,
            Name::new(format!("Split view camera {}", id.0)),
        ));
    }
}

/// Spawn the single-view gameplay camera and full-screen front-UI camera.
///
/// Gameplay may occupy a viewport, while UI targets the full display. Multi-view compositions own
/// their gameplay rigs and use this path only for the unambiguous full-screen UI camera.
fn spawn_main_camera(
    mut commands: Commands,
    // Bind camera→view at spawn so view ownership is composition state, not a per-frame guess.
    views: Query<Entity, With<ambition_sim_view::LocalView>>,
) {
    let layers = gameplay_camera_layers();
    // This plugin owns exactly one gameplay rig. Spawn it only when `ViewsOnHand` can identify one
    // view; multi-view callers use `ambition_sim_view::compose_local_views` and must not receive an
    // extra unbound full-screen gameplay camera.
    let on_hand = ambition_sim_view::ViewsOnHand::survey(views.iter());
    match on_hand.presented_by(None) {
        Some(view) => {
            let camera = commands
                .spawn((
                    Camera2d,
                    MainCamera,
                    layers,
                    crate::screen_effects::ScreenEffectCamera,
                    ambition_sim_view::PresentsView(view),
                    Name::new("Main Camera"),
                ))
                .id();
            // The shared publisher rejects a second main-camera record rather than choosing a winner.
            ambition_platformer2d_shared_tangle::camera_layers::publish_main_camera(
                &mut commands,
                camera,
            );
        }
        None => bevy::log::info_once!(
            "several local views exist, so the shared presentation plugin spawned no              gameplay camera: the composition that asked for those views owns their rigs              (`ambition_sim_view::compose_local_views`)."
        ),
    }

    commands.spawn((
        Camera2d,
        Camera {
            order: 9,
            clear_color: bevy::camera::ClearColorConfig::None,
            ..default()
        },
        ambition_platformer2d_shared_tangle::camera_layers::FrontHudCamera,
        bevy::ui::IsDefaultUiCamera,
        bevy::camera::visibility::RenderLayers::layer(
            ambition_platformer2d_shared_tangle::camera_layers::FRONT_HUD_LAYER,
        ),
        Name::new("Front HUD Camera"),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{ActiveSessionScope, SessionScopeId};
    use ambition_platformer2d_shared_tangle::lifecycle::SessionRoot;
    use ambition_platformer2d_world::rooms::RoomSet;

    /// One room that asks for a parallax theme that no `GameAssets` provides.
    /// This is the state on the activation frame, before
    /// `ensure_active_room_parallax_theme` loads the theme.
    fn room_set_wanting_a_theme() -> RoomSet {
        let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
            "late_theme_room",
            ambition_platformer2d_core::World::new(
                "late_theme_room",
                ambition_platformer2d_core::Vec2::new(640.0, 480.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        room.metadata.visual_profile.parallax_theme = Some("a_theme_nobody_loaded".to_string());
        RoomSet::from_parts_or_panic("late_theme_room", vec![room], Vec::new())
    }

    /// How many room visuals this session has on screen.
    ///
    /// The regression tests count entities, because a drawn room is the
    /// property under test. A memo assertion would pass against a build that
    /// remembers a room it never drew.
    fn room_visuals(app: &mut App) -> usize {
        let mut query = app.world_mut().query_filtered::<(), (
            With<ambition_platformer2d_shared_tangle::lifecycle::RoomVisual>,
            With<ambition_platformer2d_shared_tangle::lifecycle::SessionScopedEntity>,
        )>();
        query.iter(app.world()).count()
    }

    /// How many live rooms have settled parallax (`PresentedRoomParallax`).
    fn parallax_settled(app: &mut App) -> usize {
        let mut query = app
            .world_mut()
            .query_filtered::<(), With<crate::rendering::PresentedRoomParallax>>();
        query.iter(app.world()).count()
    }

    fn request_missing_backdrop(app: &mut App, quality: Option<&crate::quality::ResolvedVisualQuality>) {
        use ambition_asset_manager::{AmbitionAssetCatalog, AssetProfile, platformer_assets::Platformer2dAssetCatalog};
        use ambition_sprite_sheet::game_assets::{GameAssets, ParallaxTheme};

        app.add_plugins(bevy::asset::AssetPlugin::default());
        let catalog = Platformer2dAssetCatalog::new(
            AmbitionAssetCatalog::new(Default::default()),
            AssetProfile::BundledStatic,
        );
        let theme = ParallaxTheme::backdrop_of_room(&room_set_wanting_a_theme().activation_spec().metadata);
        let mut assets = GameAssets::default();
        assert_eq!(assets.parallax_layers.ensure_theme_loaded(&catalog, app.world().resource::<AssetServer>(), theme, quality.map(|q| &q.budget)), 0);
        app.insert_resource(assets);
    }

    fn app_with_an_active_session() -> (App, SessionScopeId) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<PhysicsSandboxSettings>();
        app.add_systems(
            Update,
            (crate::rendering::present_live_room_visuals, crate::rendering::present_live_room_parallax),
        );

        let mut active = ActiveSessionScope::default();
        let scope = active.begin();
        app.insert_resource(active);
        let rooms = room_set_wanting_a_theme();
        // The live room root names which room of the set it is (OW1 cut 5e).
        let definition = rooms.activation_definition();
        app.world_mut().spawn((SessionRoot(scope), rooms));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(scope),
            definition,
        ));
        (app, scope)
    }

    /// A late backdrop must not withhold the room.
    ///
    /// At every tier above Potato the budget wants parallax, so a room whose
    /// theme has not arrived must still present its static visuals and authored
    /// entities. Potato disables parallax, so it cannot show this failure.
    /// The room presents on the first frame it can; only parallax retries.
    #[test]
    fn the_room_presents_even_though_its_parallax_theme_has_not_arrived() {
        let (mut app, _) = app_with_an_active_session();
        // No `GameAssets`, so no theme can load. A new session starts this way.
        app.update();

        assert_eq!(
            parallax_settled(&mut app),
            0,
            "and parallax must stay unsettled so a later theme is still retried",
        );
        assert!(
            room_visuals(&mut app) > 0,
            "the room must have actually DRAWN — the memo above is the system's \
             note to itself, and asserting only the memo would pass against a \
             build with the `spawn_room_visuals` call deleted",
        );
    }

    /// A room whose only content is one authored NPC, plus the geometry the
    /// stand-in needs to place a rectangle in.
    fn room_set_with_one_npc(npc_id: &str) -> RoomSet {
        use ambition_entity_catalog::placements::{
            InteractableSpec, InteractionKindSpec, PlacementSchema,
        };
        let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
            "npc_room",
            ambition_platformer2d_core::World::new(
                "npc_room",
                ambition_platformer2d_core::Vec2::new(640.0, 480.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        // The parallax theme is missing, which is the condition under test.
        room.metadata.visual_profile.parallax_theme = Some("a_theme_nobody_loaded".to_string());
        room.placements
            .push(ambition_platformer2d_world::placements::PlacementRecord::new(
                npc_id,
                PlacementSchema::Interactable(InteractableSpec::new(
                    "Talk",
                    InteractionKindSpec::Npc {
                        character_id: None,
                        dialogue_id: None,
                        patrol_radius: 0.0,
                        patrol_path_id: None,
                        brain_override: None,
                    },
                )),
                ambition_platformer2d_core::Aabb::new(
                    ambition_platformer2d_core::Vec2::new(64.0, 64.0),
                    ambition_platformer2d_core::Vec2::new(8.0, 16.0),
                ),
            ));
        RoomSet::from_parts_or_panic("npc_room", vec![room], Vec::new())
    }

    fn a_view() -> ambition_sim_view::FeatureView {
        ambition_sim_view::FeatureView {
            pos: ambition_platformer2d_core::Vec2::new(64.0, 64.0),
            size: ambition_platformer2d_core::Vec2::new(16.0, 32.0),
            kind: ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind::Actor,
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
            fighting: false,
            switch_on: false,
            material: Default::default(),
            alive: true,
            hit_flash_secs: 0.0,
            parry_flash_secs: 0.0,
            hp_current: 10,
            hp_max: 10,
            crack_origin: None,
            training_dummy: false,
            armored: false,
            hit_strength: 0.0,
            unhittable: false,
            defense_cues: ambition_sim_view::DefenseCueCauses::NONE,
            sprite_offset: None,
            // The fixture's one live room, as the index builder names it.
            room: Some(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION),
            order: Default::default(),
        }
    }

    fn placeholders(app: &mut App) -> Vec<String> {
        let mut query = app
            .world_mut()
            .query_filtered::<&crate::rendering::FeatureVisual, With<
                crate::rendering::UnclaimedBodyPlaceholder,
            >>();
        query
            .iter(app.world())
            .map(|visual| visual.id.clone())
            .collect()
    }

    /// An authored room NPC must never wear the unclaimed-body placeholder.
    ///
    /// `draw_unclaimed_feature_views` draws a magenta stand-in for any
    /// `FeatureViewIndex` row that nothing claims for
    /// `UNCLAIMED_STAND_IN_GRACE_FRAMES` (5) frames. If the room's visuals
    /// waited behind a missing parallax theme, every NPC would get the
    /// stand-in.
    ///
    /// The control arm is required. `a_body_the_room_never_authored` has a view
    /// row and no placement, so it must get a stand-in. That proves the grace
    /// clock ran and the draw path was live; without it, a build that never draws
    /// stand-ins would also pass.
    #[test]
    fn an_authored_room_npc_never_wears_the_unclaimed_placeholder() {
        const NPC: &str = "npc_room_greeter";
        const NOBODYS: &str = "a_body_the_room_never_authored";

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<PhysicsSandboxSettings>();
        app.init_resource::<crate::rendering::UnclaimedFeatureViews>();
        app.insert_resource(ambition_sim_view::FeatureViewIndex::from_rows([
            (NPC.to_string(), a_view()),
            (NOBODYS.to_string(), a_view()),
        ]));
        app.add_systems(
            Update,
            (
                crate::rendering::present_live_room_visuals,
                crate::rendering::present_live_room_parallax,
                crate::rendering::draw_unclaimed_feature_views,
            )
                .chain(),
        );

        let mut active = ActiveSessionScope::default();
        let scope = active.begin();
        app.insert_resource(active);
        let room_set = room_set_with_one_npc(NPC);
        let geometry =
            ambition_platformer2d_core::RoomGeometry(room_set.activation_spec().world.clone());
        let definition = room_set.activation_definition();
        app.world_mut().spawn((SessionRoot(scope), room_set));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(scope),
            geometry,
            definition,
        ));

        // Two frames past the grace period, so a late placeholder is still caught.
        for _ in 0..(5 + 2) {
            app.update();
        }

        let standing = placeholders(&mut app);
        assert!(
            standing.contains(&NOBODYS.to_string()),
            "the CONTROL failed: a view row nothing draws must get a stand-in, or \
             this test proves nothing about the NPC. Got {standing:?}"
        );
        assert!(
            !standing.contains(&NPC.to_string()),
            "an authored room NPC wore the placeholder — the room spawner did not \
             claim it within {} frames. Got {standing:?}",
            5
        );
    }

    /// Parallax stays unsettled on every frame while the theme is missing.
    #[test]
    fn parallax_keeps_retrying_while_the_theme_is_missing() {
        let (mut app, _) = app_with_an_active_session();
        app.update();
        app.update();
        app.update();

        assert!(room_visuals(&mut app) > 0, "the room is drawn");
        assert_eq!(
            parallax_settled(&mut app),
            0,
            "a missing theme must never settle the parallax memo",
        );
    }

    /// A theme that the loader tried and found empty is settled, not retried.
    ///
    /// This happens in shipped profiles: `WebStatic` / `BundledStatic` attempt an
    /// optional image only when it has an authored embedded candidate. The
    /// generated parallax manifest has entries without one, so the load yields
    /// zero handles and the loader closes the theme.
    ///
    /// Compare with `parallax_keeps_retrying_while_the_theme_is_missing`: the same
    /// missing theme gives the opposite answer, decided by whether anything is
    /// still coming. A system that settled unconditionally would pass one test and
    /// fail the other.
    #[test]
    fn a_theme_the_loader_resolved_to_nothing_settles_instead_of_retrying() {
        let (mut app, _) = app_with_an_active_session();
        request_missing_backdrop(&mut app, None);

        app.update();
        app.update();

        assert!(room_visuals(&mut app) > 0, "the room still presents");
        assert_eq!(
            parallax_settled(&mut app),
            1,
            "nothing is coming, so parallax is settled rather than re-asked every \
             frame for the life of the session",
        );
    }

    /// View half, cut V4a: each live room gets its own static visuals, stamped
    /// with that room. Two live rooms: each has visuals, and one presentation
    /// marker. A second frame adds nothing. When one room's visuals are taken
    /// (as its retirement takes them), that room alone is drawn again. The
    /// control: one live room is drawn once.
    #[test]
    fn each_live_room_gets_its_own_room_visuals() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
        let room = |id: &str, width: f32| {
            let mut spec = ambition_platformer2d_world::rooms::RoomSpec::new(
                id,
                ambition_platformer2d_core::World::new(
                    id,
                    ambition_platformer2d_core::Vec2::new(width, 480.0),
                    ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                    Vec::new(),
                ),
            );
            spec.metadata.visual_profile.parallax_theme = Some("a_theme_nobody_loaded".to_string());
            spec
        };
        let set = || RoomSet::from_parts_or_panic("left", vec![room("left", 640.0), room("right", 320.0)], Vec::new());
        let build = |rooms: usize| {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins);
                app.init_resource::<PhysicsSandboxSettings>();
            app.add_systems(
                Update,
                (crate::rendering::present_live_room_visuals, crate::rendering::present_live_room_parallax),
            );
            let mut active = ActiveSessionScope::default();
            let scope = active.begin();
            app.insert_resource(active);
            let set = set();
            let definitions = [set.activation_definition(), set.definition_by_id("right").expect("right")];
            app.world_mut().spawn((SessionRoot(scope), set));
            let mut live = LiveRoomInstance::ACTIVATION;
            for definition in definitions.into_iter().take(rooms) {
                app.world_mut()
                    .spawn(ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(scope))
                    .insert((live, definition));
                live = live.next();
            }
            app
        };
        // Per live room: the visuals stamped with it, and its markers.
        let drawn = |app: &mut App| {
            let mut visuals = app.world_mut().query_filtered::<(&InRoomInstance, Has<crate::rendering::PresentedRoomVisuals>), With<
                ambition_platformer2d_shared_tangle::lifecycle::RoomVisual,
            >>();
            let mut per_room = std::collections::BTreeMap::<LiveRoomInstance, (usize, usize)>::new();
            for (room, marker) in visuals.iter(app.world()) {
                let entry = per_room.entry(room.0).or_default();
                if marker {
                    entry.1 += 1;
                } else {
                    entry.0 += 1;
                }
            }
            per_room
        };

        let mut app = build(1);
        app.update();
        app.update();
        let one = drawn(&mut app);
        assert!(
            matches!(one.get(&LiveRoomInstance::ACTIVATION), Some((visuals, 1)) if *visuals > 0) && one.len() == 1,
            "control: one live room is not drawn once: {one:?}"
        );

        let mut app = build(2);
        app.update();
        app.update();
        let two = drawn(&mut app);
        let other = LiveRoomInstance::ACTIVATION.next();
        assert!(
            two.len() == 2 && two.values().all(|(visuals, markers)| *visuals > 0 && *markers == 1),
            "each live room is not drawn once: {two:?}"
        );
        // The right room retires its visuals; it alone is drawn again.
        let taken: Vec<Entity> = {
            let mut stamped = app.world_mut().query::<(Entity, &InRoomInstance)>();
            stamped.iter(app.world()).filter(|(_, room)| room.0 == other).map(|(entity, _)| entity).collect()
        };
        for entity in taken {
            app.world_mut().despawn(entity);
        }
        app.update();
        assert_eq!(drawn(&mut app), two, "a room whose visuals were taken was not drawn again, or another room was drawn twice");
    }

    /// Non-vacuity check for the tests above: a tier that wants no parallax,
    /// in a theme whose flat backdrop was tried and has no art, settles both
    /// memos on frame one. If the room memo could never settle, the first test
    /// would pass for the wrong reason. (A tier with no parallax draws the flat
    /// backdrop, so it waits for it as another tier waits for its layers.)
    #[test]
    fn a_tier_that_wants_no_parallax_settles_both_memos_at_once() {
        let (mut app, _) = app_with_an_active_session();
        let mut quality = crate::quality::ResolvedVisualQuality::default();
        quality.budget.parallax.enabled = false;
        request_missing_backdrop(&mut app, Some(&quality));
        app.insert_resource(quality);
        app.update();

        assert!(room_visuals(&mut app) > 0, "the room is drawn");
        assert_eq!(
            parallax_settled(&mut app),
            1,
            "nothing is coming, so parallax is finished rather than retried every frame",
        );
    }

    /// View half, cut V5: each view the live-room split opened gets one
    /// camera, which presents it and goes when it closes. The host's own view
    /// gets none from this pass; its rig is the host's.
    #[test]
    fn each_view_the_split_opened_gets_one_camera_until_it_closes() {
        use bevy::ecs::system::RunSystemOnce as _;
        let mut world = World::new();
        world.spawn((ambition_sim_view::LocalView, ambition_sim_view::LocalViewId(0)));
        let opened = world
            .spawn((
                ambition_sim_view::LocalView,
                ambition_sim_view::LocalViewId(1),
                ambition_sim_view::SplitForLiveRoom,
            ))
            .id();
        let rigs = |world: &mut World| {
            world
                .query_filtered::<&ambition_sim_view::PresentsView, With<SplitViewCamera>>()
                .iter(world)
                .map(|presents| presents.0)
                .collect::<Vec<_>>()
        };
        world.run_system_once(present_split_view_rigs).expect("the pass runs");
        world.run_system_once(present_split_view_rigs).expect("the pass runs");
        assert_eq!(rigs(&mut world), vec![opened], "the opened view has not exactly one camera");
        world.entity_mut(opened).despawn();
        world.run_system_once(present_split_view_rigs).expect("the pass runs");
        assert_eq!(rigs(&mut world), Vec::new(), "a camera outlived the view it presented");
    }
}
