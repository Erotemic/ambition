//! Tests for `game_assets`: CLI/`GameAssetConfig` arg parsing, stable
//! entity-sprite / parallax `AssetId` namespaces, sandbox image-manifest
//! contents, per-`AssetProfile` catalog path resolution, and the
//! `entity_sprite_for_kind` resolver.

use super::*;
use ambition_sprite_sheet::prop_sheets::PropSheetsAppExt;
use ambition_asset_manager::AssetProfile;
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_sprite_sheet::game_assets::{ParallaxLayerAsset, ParallaxTheme};

use ambition_sprite_sheet::game_assets::default_asset_profile;
use ambition_sprite_sheet::game_assets::entity_sprite_asset_id;
use ambition_sprite_sheet::game_assets::entity_sprite_for_kind;
use ambition_sprite_sheet::game_assets::parallax_layer_asset_id;


fn args(slice: &[&str]) -> Vec<String> {
    slice.iter().map(|s| s.to_string()).collect()
}

#[test]
fn default_config_loads_assets_from_sprites_folder() {
    let c = GameAssetConfig::default();
    assert!(!c.no_assets);
    assert_eq!(c.sprite_folder, "sprites");
}

#[test]
fn no_assets_flag_forces_placeholder_mode() {
    let c = GameAssetConfig::from_arg_slice(&args(&["--no-assets"]));
    assert!(c.no_assets);
    assert_eq!(c.sprite_folder, "sprites", "folder unaffected");
    // --no-assets must also flip the catalog profile so the resolver
    // returns Disabled for every entry. Otherwise a future call site
    // that consults the catalog (without the no_assets early-return)
    // would still get a Bevy path.
    assert_eq!(c.asset_profile, AssetProfile::NoAssets);
}

#[test]
fn default_config_uses_target_cfg_asset_profile() {
    // The default profile is cfg-driven (Desktop on dev hosts).
    // Tests run on the host architecture; assert against the same
    // expression to lock in the wiring.
    let c = GameAssetConfig::default();
    assert_eq!(c.asset_profile, default_asset_profile());
}

#[test]
fn sprite_folder_flag_overrides_default() {
    let c = GameAssetConfig::from_arg_slice(&args(&["--sprite-folder", "experimental"]));
    assert!(!c.no_assets);
    assert_eq!(c.sprite_folder, "experimental");
}

#[test]
fn unknown_flags_are_left_alone() {
    // Bevy may consume args itself; the parser ignores anything unknown.
    let c = GameAssetConfig::from_arg_slice(&args(&["--bevy-flag", "--no-assets"]));
    assert!(c.no_assets);
}

#[test]
fn sprite_folder_flag_without_value_is_a_noop() {
    // Trailing flag with no folder argument: keep the default.
    let c = GameAssetConfig::from_arg_slice(&args(&["--sprite-folder"]));
    assert_eq!(c.sprite_folder, "sprites");
}

/// Every `EntitySprite::ALL` variant has a stable, unique `AssetId`
/// in the `sprite.entity.*` namespace. Catches accidental id
/// collisions and namespace drift.
#[test]
fn every_entity_sprite_has_a_unique_asset_id_in_sprite_entity_namespace() {
    let mut seen = std::collections::HashSet::new();
    for &sprite in EntitySprite::ALL {
        let id = entity_sprite_asset_id(sprite);
        assert!(
            id.as_str().starts_with("sprite.entity."),
            "{sprite:?} id `{id}` not in sprite.entity.* namespace",
        );
        assert!(
            seen.insert(id.clone()),
            "duplicate asset id for {sprite:?}: `{id}`"
        );
    }
    // Lock the chest_closed variant by name so refactors that
    // change the snake_case scheme don't go unnoticed.
    assert_eq!(
        entity_sprite_asset_id(EntitySprite::ChestClosed).as_str(),
        "sprite.entity.chest_closed",
    );
}

/// Every parallax `(theme, layer)` pair has a stable, unique id in
/// the `background.parallax.<theme>.<layer>` namespace.
#[test]
fn every_parallax_layer_has_a_unique_asset_id() {
    let mut seen = std::collections::HashSet::new();
    for theme in ParallaxTheme::in_manifest(&ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap()) {
        for &layer in ParallaxLayerAsset::ALL {
            let id = parallax_layer_asset_id(theme, layer);
            assert!(
                id.as_str().starts_with("background.parallax."),
                "{:?}/{:?} id `{id}` not in background.parallax.* namespace",
                theme,
                layer,
            );
            assert!(seen.insert(id.clone()), "duplicate parallax id: `{id}`");
        }
    }
}

/// The full sandbox image manifest has exactly one entry per
/// `EntitySprite::ALL` variant + one per `(theme, layer)`, no
/// duplicates, and every entry has the `Image` kind.
#[test]
fn sandbox_image_manifest_registers_every_entity_and_parallax_entry() {
    let manifest = ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap();
    for &sprite in EntitySprite::ALL {
        let id = entity_sprite_asset_id(sprite);
        let entry = manifest
            .get(&id)
            .unwrap_or_else(|| panic!("manifest missing {sprite:?}"));
        assert!(matches!(
            entry.kind,
            ambition_asset_manager::AssetKind::Image
        ));
    }
    for theme in ParallaxTheme::in_manifest(&ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap()) {
        for &layer in ParallaxLayerAsset::ALL {
            let id = parallax_layer_asset_id(theme, layer);
            let entry = manifest
                .get(&id)
                .unwrap_or_else(|| panic!("manifest missing {theme:?}/{layer:?}"));
            assert!(matches!(
                entry.kind,
                ambition_asset_manager::AssetKind::Image
            ));
        }
    }
}



/// The reusable cards have independent bindings and no per-recipe flat image.
#[test]
fn composable_forest_sources_have_only_their_authored_slot() {
    let manifest = ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap();
    for (name, slot) in [
        ("forest_bamboo_culms", ParallaxLayerAsset::NearBackground),
        ("forest_broadleaf_trees", ParallaxLayerAsset::NearBackground),
        ("forest_ferns", ParallaxLayerAsset::Foreground),
    ] {
        let source = ParallaxTheme::new(name);
        for &layer in ParallaxLayerAsset::ALL {
            assert_eq!(manifest.get(&parallax_layer_asset_id(source, layer)).is_some(), layer == slot);
        }
    }
}

/// `NoAssets` profile reports every entry as Disabled, so
/// `path_for` returns `None` and the loaders insert no handles —
/// the same outcome the `--no-assets` early-return produces.
#[test]
fn no_assets_profile_disables_every_image_in_the_manifest() {
    let catalog = ambition_asset_manager::AmbitionAssetCatalog::new(ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap());
    for &sprite in EntitySprite::ALL {
        let id = entity_sprite_asset_id(sprite);
        assert!(
            catalog.path_for(&id, AssetProfile::NoAssets).is_none(),
            "{sprite:?} not disabled under NoAssets",
        );
    }
    for theme in ParallaxTheme::in_manifest(&ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap()) {
        for &layer in ParallaxLayerAsset::ALL {
            let id = parallax_layer_asset_id(theme, layer);
            assert!(
                catalog.path_for(&id, AssetProfile::NoAssets).is_none(),
                "{theme:?}/{layer:?} not disabled under NoAssets",
            );
        }
    }
}

#[test]
fn entity_sprite_for_kind_handles_all_visual_kinds() {
    // Sanity: every FeatureVisualKind variant returns something
    // (either Some(sprite) or an explicit None for animated/dynamic
    // visuals). Ensures a new variant doesn't silently reach the
    // pattern-match catch-all and break the visual layer.
    for kind in [
        FeatureVisualKind::Hazard,
        FeatureVisualKind::Breakable,
        FeatureVisualKind::Chest,
        FeatureVisualKind::Pickup,
    ] {
        assert!(
            entity_sprite_for_kind(kind).is_some(),
            "static sprite expected for {kind:?}"
        );
    }
    // Actors resolve their sprite via the name-first + state-keyed upgrade path
    // (`upgrade_actor_sprites`), not a static per-kind sprite; switches render as
    // colored blocks.
    assert!(entity_sprite_for_kind(FeatureVisualKind::Actor).is_none());
    assert!(entity_sprite_for_kind(FeatureVisualKind::Switch).is_none());
}

/// A registered prop kind is in the first `GameAssets`, so no game waits for
/// `GameAssets` and inserts its own sheets. The control is the same build with
/// no rows: the kind is absent, so its presence is the registration's.
#[test]
fn registered_prop_sheets_load_with_the_first_game_assets() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    const KIND: &str = "sanic_ring_prop";
    assert!(
        ambition_sprite_sheet::character::sheets::available_sheet_keys(&sprite_content).contains(&KIND),
        "fixture: the baked sheets must include `{KIND}`"
    );
    let mut app = App::new();
    app.insert_resource(sprite_content.clone());
    app.add_plugins(bevy::app::TaskPoolPlugin::default());
    app.add_plugins(bevy::asset::AssetPlugin::default());
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    app.register_prop_sheet(
        KIND,
        PropSheetSource {
            world_provider: None,
            target: KIND.to_string(),
            tuning: ambition_sprite_sheet::character::SheetTuning::new(1.0, 2),
            packed: false,
            resident: false, backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing,
            repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None,
        },
    );

    let config = GameAssetConfig::default();
    let characters = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
    let bosses = ambition_boss_encounter::BossCatalog::default();
    let catalog = ambition_platformer2d_assets::platformer_assets::build_platformer2d_asset_catalog(
        &ambition_sprite_sheet::test_support::shared_libraries().snapshot().unwrap(),
        &config,
        &characters,
        bosses.sprite_filenames(),
        &ambition_audio::spec::MusicRegistry {
            default_track: String::new(),
            tracks: Vec::new(),
        },
        &ambition_platformer2d_world::world_manifest::WorldManifest::default(),
    );
    let registered = app.world().resource::<PropSheets>().clone();
    let world = app.world_mut();
    let server = world.resource::<AssetServer>().clone();
    let mut layouts = world.resource_mut::<Assets<TextureAtlasLayout>>();
    let mut build = |sheets: &PropSheets| {
        load_game_assets(&sprite_content,
            &config,
            &characters,
            &Default::default(),
            &bosses,
            &catalog,
            &server,
            &mut layouts,
            None,
            None,
            sheets,
        )
    };
    assert!(
        !build(&PropSheets::default()).characters.props.contains_key(KIND),
        "control: with no rows the kind must be absent"
    );
    assert!(
        build(&registered).characters.props.contains_key(KIND),
        "a registered prop kind is missing from the first `GameAssets`"
    );
}

/// A prop row draws the record it names from that record's own page (the
/// creator lab's props are records of one sheet), and a `packed` row draws
/// from the shared sprite pack.
#[test]
fn a_prop_row_draws_its_records_page_or_the_pack() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = App::new();
    app.insert_resource(sprite_content.clone());
    app.add_plugins(bevy::app::TaskPoolPlugin::default());
    app.add_plugins(bevy::asset::AssetPlugin::default());
    app.init_asset::<Image>();
    app.init_asset::<TextureAtlasLayout>();
    let tuning = ambition_sprite_sheet::character::SheetTuning::new(1.0, 2);
    app.register_prop_sheet("lab_genesis_vat", PropSheetSource { world_provider: None, target: "genesis_vat".to_string(), tuning, packed: false, resident: false, backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None });
    app.register_prop_sheet("intro_cart", PropSheetSource { world_provider: None, target: "intro_cart".to_string(), tuning, packed: true, resident: false, backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None });
    app.register_prop_sheet("intro_cart_unpacked", PropSheetSource { world_provider: None, target: "intro_cart".to_string(), tuning, packed: false, resident: false, backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None });

    let config = GameAssetConfig::default();
    let characters = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
    let bosses = ambition_boss_encounter::BossCatalog::default();
    let catalog = ambition_platformer2d_assets::platformer_assets::build_platformer2d_asset_catalog(
        &ambition_sprite_sheet::test_support::shared_libraries().snapshot().unwrap(),
        &config,
        &characters,
        bosses.sprite_filenames(),
        &ambition_audio::spec::MusicRegistry { default_track: String::new(), tracks: Vec::new() },
        &ambition_platformer2d_world::world_manifest::WorldManifest::default(),
    );
    let registered = app.world().resource::<PropSheets>().clone();
    let world = app.world_mut();
    let server = world.resource::<AssetServer>().clone();
    let mut layouts = world.resource_mut::<Assets<TextureAtlasLayout>>();
    let assets = load_game_assets(&sprite_content,
        &config,
        &characters,
        &Default::default(),
        &bosses,
        &catalog,
        &server,
        &mut layouts,
        None,
        None,
        &registered,
    );
    let page = |kind: &str| {
        let asset = assets.characters.props.get(kind).unwrap_or_else(|| panic!("`{kind}` did not load"));
        server.get_path(asset.texture.id()).map(|path| path.to_string()).unwrap_or_default()
    };
    assert!(page("lab_genesis_vat").ends_with("/creator_lab_props_spritesheet.png"), "the vat is not drawn from its record's page: {}", page("lab_genesis_vat"));
    assert!(page("intro_cart_unpacked").ends_with("/intro_cart_spritesheet.png"), "control: an unpacked cart: {}", page("intro_cart_unpacked"));
    assert!(page("intro_cart").contains("sprite_packs/"), "the packed cart is not drawn from the pack: {}", page("intro_cart"));
}

#[test]
fn prop_sheets_follow_room_and_live_feature_demand() {
    use ambition_platformer2d_core as ae;
    use ambition_entity_catalog::placements::{PlacementSchema, PickupSpec};
    use ambition_platformer2d_world::placements::PlacementRecord;
    use ambition_platformer2d_world::rooms::{insert_room_set, PropSpec, RoomSet, RoomSpec};
    use ambition_sim_view::{DynamicFeatureFact, DynamicFeatureViews, FeatureSheet};
    use bevy::ecs::system::RunSystemOnce;
    let mut app = App::new();
    app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
    app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
    app.init_asset::<Image>().init_asset::<TextureAtlasLayout>();
    for kind in ["requested", "other_scenery", "foreign_scenery", "pickup_art", "unplaced_art", "thrown_art"] {
        let provider = match kind {
            "foreign_scenery" | "pickup_art" => "another_game",
            _ => "fixture",
        };
        app.register_prop_sheet(kind, PropSheetSource {
            world_provider: Some(provider.into()),
            target: "intro_cart".into(), tuning: Default::default(), packed: false, resident: kind == "thrown_art", backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None,
        });
    }
    let room = |id| RoomSpec::new(id, ae::World::new(id, ae::Vec2::new(640.0, 480.0), ae::Vec2::ZERO, vec![]));
    let mut here = room("here");
    here.world.size.x = 24000.0;
    let mut far = room("far");
    for kind in ["requested", "other_scenery"] {
        far.props.push(PropSpec {id: kind.into(), name: kind.into(), kind: kind.into(),
            pos: ae::Vec2::ZERO, size: ae::Vec2::new(32.0, 16.0), rotation_radians: 0.0, flip_x: false, flip_y: false, draw: Default::default(), draw_order: None, scenery_depth: None, present_when: None});
    }
    let mut distant = far.props[1].clone();
    distant.pos.x = 20000.0;
    here.props.push(distant);
    let session = insert_room_set(app.world_mut(), RoomSet::from_parts_or_panic("here", vec![here, far], vec![]));
    app.world_mut().entity_mut(session).insert(
        crate::runtime::PlatformerSessionCatalogs::provider("fixture"),
    );
    let config = GameAssetConfig::default();
    let catalog = ambition_platformer2d_assets::platformer_assets::build_platformer2d_asset_catalog(
        &ambition_sprite_sheet::test_support::shared_libraries().snapshot().unwrap(), &config,
        &ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
        [],
        &ambition_audio::spec::MusicRegistry {default_track: String::new(), tracks: vec![]},
        &Default::default());
    app.insert_resource(config).insert_resource(catalog).init_resource::<GameAssets>()
        .init_resource::<DynamicFeatureViews>().add_systems(Update, load_the_prop_sheets_in_reach);
    app.update();
    let loaded = |app: &App, kind| app.world().resource::<GameAssets>().characters.props.contains_key(kind);
    assert!(loaded(&app, "thrown_art"), "a resident sheet loads with the session");
    assert_eq!(app.world().resource::<GameAssets>().characters.props.len(), 1);

    let mut incoming = room("incoming");
    incoming.placements.push(PlacementRecord::new(
        "ring",
        PlacementSchema::Pickup(
            PickupSpec::new(ambition_entity_catalog::PickupKind::Currency { amount: 1 })
                .with_sprite("pickup_art"),
        ),
        ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::ONE),
    ));
    let manifest = app.world_mut().run_system_once(
        move |props: RoomPropSheets,
              sprites: Res<ambition_sprite_sheet::SpriteContent>,
              catalog: Res<ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog>,
              server: Res<AssetServer>,
              mut assets: ResMut<GameAssets>,
              mut layouts: ResMut<Assets<TextureAtlasLayout>>| {
            props.prepare(
                &incoming, &[], &sprites, &mut assets, &catalog, &server, &mut layouts,
                &Default::default(),
            );
            crate::world_flow::build_loaded_room_asset_manifest(&incoming, &[], &assets, None)
        },
    ).unwrap();
    assert!(manifest.len() > 0, "the incoming room has a pickup image to wait for");

    app.world_mut().resource_mut::<DynamicFeatureViews>().0.push(DynamicFeatureFact {
        object: None,
        fracture_progress: Default::default(),
        fracture_style: None,
        id: "created".into(), label: "created".into(), family: "Breakable",
        pos: ae::Vec2::ZERO, size: ae::Vec2::new(32.0, 16.0), visual_kind: FeatureVisualKind::Breakable,
        fighting: false, sprite_key: None, sheet: Some(FeatureSheet::Structure("requested".into())),
        entrance: None,
        room: Some(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance::ACTIVATION),
    });
    app.update();
    let props = &app.world().resource::<GameAssets>().characters.props;
    assert!(props.contains_key("requested"));
    assert!(!props.contains_key("other_scenery"));
    assert!(!props.contains_key("foreign_scenery"));
    assert!(props.contains_key("pickup_art"));

    assert!(!loaded(&app, "unplaced_art"), "no room and no reader wants it");
    assert!(app.world().resource::<GameAssets>().characters.prop_asset_for_kind("unplaced_art").is_none());
    app.update();
    assert!(loaded(&app, "unplaced_art"), "a reader asked for it");
    assert!(!loaded(&app, "other_scenery"));
    use ambition_platformer2d_shared_tangle::{camera_layers::Reach, lifecycle::LiveRoomInstance};
    app.insert_resource(WideRoomReach {
        views: vec![Reach { room: LiveRoomInstance::ACTIVATION, x: 8000.0, half: 3500.0 }],
        portal: false,
    });
    app.update();
    assert!(loaded(&app, "other_scenery"), "the camera reached the far end");
}

/// In a wide room, the art of the room behind a door waits until a player goes
/// to that door. The belt held the art of nine rooms, 46 MP of its 111 MP.
#[test]
fn a_door_that_a_player_only_passes_loads_no_prop_art() {
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_world::rooms::{insert_room_set, LoadingZone, LoadingZoneActivation, PropSpec, RoomLink, RoomSet, RoomSpec};
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    let loaded_from = |width: f32| {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), bevy::asset::AssetPlugin::default()));
        app.init_asset::<Image>().init_asset::<TextureAtlasLayout>();
        app.register_prop_sheet("town_art", PropSheetSource {
            world_provider: Some("fixture".into()),
            target: "intro_cart".into(), tuning: Default::default(), packed: false, resident: false, backdrop: false,
            sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None,
        });
        let empty = |id: &str, size: ae::Vec2| RoomSpec::new(id, ae::World::new(id, size, ae::Vec2::ZERO, vec![]));
        let mut belt = empty("belt", ae::Vec2::new(width, 600.0));
        belt.loading_zones.push(LoadingZone {
            presentation: Default::default(), id: "to_town".into(), name: "to_town".into(),
            activation: LoadingZoneActivation::Door,
            aabb: ae::Aabb::new(ae::Vec2::new(5000.0, 500.0), ae::Vec2::splat(32.0)),
        });
        let mut town = empty("town", ae::Vec2::splat(600.0));
        town.props.push(PropSpec {id: "p".into(), name: "p".into(), kind: "town_art".into(),
            pos: ae::Vec2::ZERO, size: ae::Vec2::splat(32.0), rotation_radians: 0.0, flip_x: false, flip_y: false, draw: Default::default(), draw_order: None, scenery_depth: None, present_when: None});
        let link = RoomLink {
            from_room: "belt".into(), from_zone: "to_town".into(),
            to_room: "town".into(), to_zone: "door".into(), bidirectional: false,
        };
        insert_room_set(app.world_mut(), RoomSet::from_parts_or_panic("belt", vec![belt, town], vec![link]));
        let config = GameAssetConfig::default();
        let catalog = ambition_platformer2d_assets::platformer_assets::build_platformer2d_asset_catalog(
            &ambition_sprite_sheet::test_support::shared_libraries().snapshot().unwrap(), &config,
            &ambition_characters::actor::character_catalog::CharacterCatalog::empty(),
            [],
            &ambition_audio::spec::MusicRegistry {default_track: String::new(), tracks: vec![]},
            &Default::default());
        app.insert_resource(config).insert_resource(catalog).init_resource::<GameAssets>()
            .init_resource::<ambition_sim_view::DynamicFeatureViews>().add_systems(Update, load_the_prop_sheets_in_reach);
        let player = app.world_mut().spawn((
            crate::actor::BodyKinematics { pos: ae::Vec2::new(500.0, 500.0), ..Default::default() },
            crate::characters::control::DrivingParticipant(crate::characters::control::PlayerSlot(0)),
            InRoomInstance(LiveRoomInstance::ACTIVATION),
        )).id();
        app.update();
        let loaded = |app: &App| app.world().resource::<GameAssets>().characters.props.contains_key("town_art");
        let far = loaded(&app);
        app.world_mut().get_mut::<crate::actor::BodyKinematics>(player).unwrap().pos.x = 4500.0;
        app.update();
        (far, loaded(&app))
    };
    assert_eq!(loaded_from(20_000.0), (false, true), "a wide room: only near the door");
    assert_eq!(loaded_from(6000.0), (true, true), "control: an ordinary room loads its neighbours at once");
}

/// A hazard's custom art must join the same room residency/reveal barrier as
/// chests and pickups; otherwise its art can be absent when the room appears.
#[test]
fn room_prop_kinds_includes_authored_hazard_looks() {
    use ambition_platformer2d_core as ae;
    use ambition_entity_catalog::placements::{DamageKind, DamageTeam, HazardRespawn, HazardSpec, PlacementSchema};
    use ambition_platformer2d_world::{placements::PlacementRecord, rooms::RoomSpec};
    let mut room = RoomSpec::new("hazards", ae::World::new("hazards", ae::Vec2::splat(128.0), ae::Vec2::ZERO, vec![]));
    for (id, look) in [("default", None), ("custom", Some("fixture_hazard"))] {
        room.placements.push(PlacementRecord::new(
            id,
            PlacementSchema::Hazard(HazardSpec {
                damage: 1, knockback: [0.0, 0.0], kind: DamageKind::Hazard,
                team: DamageTeam::Environment, hitstop_seconds: 0.0,
                respawn: HazardRespawn::Never, path_id: None,
                look: look.map(str::to_owned),
                strike: None,
            }),
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::ONE),
        ));
    }
    assert_eq!(room_prop_kinds(&room).collect::<Vec<_>>(), vec!["fixture_hazard"]);
}
