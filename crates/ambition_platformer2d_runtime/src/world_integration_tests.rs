//! ECS-feature behavior tests.
//!
//! Tests cover the world-overlay rebuild, interact buffer → chest/NPC
//! resolution, and the feature-view-index same-frame consistency
//! invariants. Extracted from `ecs/mod.rs` to keep the implementation
//! file focused on systems.

use ambition_platformer2d_actor::body::*;
use crate::world_overlay::rebuild_feature_ecs_world_overlay;
use ambition_vfx::vfx::VfxInRoom;
use ambition_platformer2d_items::chests::open_ecs_chests;
use ambition_platformer2d_core as ae;
use ambition_breakables::BreakableFeature;
use ambition_combat::components::{
    CenteredAabb, DamageableVolumes, FeatureId, FeatureName, PogoPolicy, PogoTargetContributor, PogoTargetVolumes,
};
use ambition_combat::events::{GameplayBanner, SetFlagsRequested};
use ambition_platformer2d_interaction::switches::SwitchActivated;
use ambition_persistence::quest::QuestAdvanceRequested;
use ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use ambition_world_items::containers::ChestFeature;
use ambition_world_items::containers::Opened;
use bevy::prelude::*;

/// Spawn the canonical player entity used by interaction system tests.
///
/// `player_pos` must overlap the feature AABB under test; the interact
/// buffer is pre-filled so the system sees it as buffered on the first
/// `app.update()` call.
fn spawn_interaction_player(app: &mut App, player_pos: ae::Vec2) {
    // The interaction system queries `BodyKinematics` +
    // `PlayerEntity` (and reads interact_buffer_timer);
    // `PlayerSimulationBundle` covers all of that.
    let mut scratch =
        ambition_platformer2d_core::BodyClusterScratch::new_with_abilities(player_pos, ae::AbilitySet::sandbox_all());
    scratch.ground.on_ground = true;
    let bundle = crate::test_body::home_body(
        scratch,
        ambition_characters::actor::Health::new(10),
    );
    // Production home avatars always wear a catalog character
    // (`simulation_world` attaches `CharacterForm`); dialogue speaks as the
    // worn identity, so the fixture mirrors that instead of leaning on a
    // process-global default speaker.
    let entity = app
        .world_mut()
        .spawn((
            bundle,
            ambition_characters::actor::CharacterForm::new("player_robot"),
        ))
        .id();
    // The interact buffer is SLOT state now; prime the primary controller slot and
    // point the controlled subject at this body.
    app.world_mut()
        .get_resource_or_insert_with(ambition_characters::control::SlotInteractionState::default)
        .primary_mut()
        .interact_buffer_timer = 0.15;
    app.world_mut().insert_resource(
        ambition_platformer2d_shared_tangle::markers::ControlledSubject(Some(entity)),
    );
}

#[test]
fn combat_body_pogo_geometry_stays_entity_side() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let center = ae::Vec2::new(120.0, 180.0);
    let size = ae::Vec2::new(32.0, 48.0);
    let aabb = ae::Aabb::new(center, size * 0.5);
    let interactable = ambition_interaction::Interactable::new(
        "guide",
        "Talk",
        aabb,
        ambition_interaction::InteractionKind::Npc {
            character_id: None,
            dialogue_id: Some("hub_guide".into()),
            patrol_radius: 0.0,
            patrol_path_id: None,
            brain_override: None,
        },
    );
    let seed = ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed::new_peaceful_npc(&sprite_content,
        "guide",
        "Guide",
        aabb,
        &interactable,
        &[],
    );

    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default(),
    );
    let body = app
        .world_mut()
        .spawn((
            FeatureSimEntity,
            FeatureId::new("guide"),
            FeatureName::new("Guide"),
            CenteredAabb::from_center_size(center, size),
            ambition_combat::components::ActorDisposition::Peaceful,
            seed.into_components(),
            DamageableVolumes::default(),
            PogoPolicy::FromDamageable,
        ))
        .id();
    app.add_systems(
        Update,
        (
            refresh_body_damageable_volumes,
            rebuild_feature_ecs_world_overlay,
        )
            .chain(),
    );
    app.update();

    let world = app.world();
    let damageable = world.get::<DamageableVolumes>(body).unwrap();
    assert_eq!(
        damageable.bounds(world.get::<ae::BodyKinematics>(body)).unwrap(),
        vec![aabb],
        "the body still has hurt geometry for entity contacts"
    );

    let overlay = ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<FeatureEcsWorldOverlay,
    >(app.world()).expect("the live room has a collision overlay");
    assert!(
        overlay
            .blocks
            .iter()
            .all(|block| !matches!(block.kind, ae::BlockKind::PogoOrb)),
        "ordinary combat bodies must retain entity identity instead of becoming anonymous world pogo blocks"
    );
}

#[test]
fn explicit_pogo_contributor_lowers_published_world_surface() {
    let coarse_body = ae::Aabb::new(ae::Vec2::new(500.0, 500.0), ae::Vec2::new(80.0, 120.0));
    let pogo_surface = ae::Aabb::new(ae::Vec2::new(440.0, 420.0), ae::Vec2::new(12.0, 16.0));

    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default(),
    );
    let surface = app.world_mut().spawn((
        FeatureSimEntity,
        FeatureId::new("moving_pogo_surface"),
        FeatureName::new("moving pogo surface"),
        CenteredAabb::from_aabb(coarse_body),
        PogoTargetContributor,
        PogoTargetVolumes {
            volumes: vec![pogo_surface],
        },
    )).id();
    app.add_systems(Update, rebuild_feature_ecs_world_overlay);
    app.update();
    let rebound_surfaces = |app: &App| {
        let overlay = ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<FeatureEcsWorldOverlay>(app.world()).unwrap();
        overlay.blocks.iter().filter(|block| matches!(block.kind, ae::BlockKind::PogoOrb))
            .map(|block| block.aabb).collect::<Vec<_>>()
    };
    assert_eq!(rebound_surfaces(&app), vec![pogo_surface]);

    let hurt_surface = ae::Aabb::new(ae::Vec2::new(460.0, 430.0), ae::Vec2::new(6.0, 7.0));
    app.world_mut().entity_mut(surface).insert((
        PogoPolicy::FromDamageable,
        DamageableVolumes::world_box(hurt_surface),
    ));
    app.update();
    assert_eq!(rebound_surfaces(&app), vec![hurt_surface]);
}

#[test]
fn explicit_pogo_contributor_without_published_surface_uses_its_envelope() {
    let coarse_surface = ae::Aabb::new(ae::Vec2::new(300.0, 260.0), ae::Vec2::new(24.0, 10.0));

    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default(),
    );
    app.world_mut().spawn((
        FeatureSimEntity,
        FeatureId::new("plain_rebound_surface"),
        FeatureName::new("plain rebound surface"),
        CenteredAabb::from_aabb(coarse_surface),
        PogoTargetContributor,
    ));
    app.add_systems(Update, rebuild_feature_ecs_world_overlay);
    app.update();

    let overlay = ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<FeatureEcsWorldOverlay,
    >(app.world()).expect("the live room has a collision overlay");
    let pogo_blocks: Vec<_> = overlay
        .blocks
        .iter()
        .filter(|block| matches!(block.kind, ae::BlockKind::PogoOrb))
        .collect();
    assert_eq!(
        pogo_blocks.len(),
        1,
        "one contributor lowers one fallback surface"
    );
    assert_eq!(pogo_blocks[0].aabb, coarse_surface);
}

#[test]
fn ecs_overlay_ignores_broken_breakables() {
    let mut breakable = ambition_interaction::Breakable::new("crate", 1);
    breakable.collision = ambition_interaction::BreakableCollision::Solid;
    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default(),
    );
    app.world_mut().spawn((
        FeatureSimEntity,
        FeatureId::new("crate"),
        FeatureName::new("crate"),
        CenteredAabb::from_center_size(ae::Vec2::ZERO, ae::Vec2::new(16.0, 16.0)),
        BreakableFeature::new(breakable),
    ));
    app.add_systems(Update, (rebuild_feature_ecs_world_overlay, ambition_breakables::contribute_breakable_blocks).chain());
    app.update();
    assert_eq!(
        ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<FeatureEcsWorldOverlay,
        >(app.world()).expect("the live room has a collision overlay")
            .blocks
            .len(),
        1
    );
}

/// A buffered interact with the player overlapping a closed chest inserts
/// the `Opened` marker on the chest entity and clears the buffer.
#[test]
fn interact_buffered_opens_adjacent_chest() {
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = App::new();

    app.insert_resource(GameplayBanner::default());
    app.add_message::<SetFlagsRequested>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<ambition_damage::healing::BodyHealRequested>();

    spawn_interaction_player(&mut app, center);

    let chest_entity = app
        .world_mut()
        .spawn((
            FeatureSimEntity,
            ChestFeature::new(ambition_interaction::Chest::new("test_chest", None)),
            FeatureId::new("test_chest"),
            FeatureName::new("test_chest"),
            CenteredAabb::from_center_size(center, ae::Vec2::new(24.0, 24.0)),
        ))
        .id();

    // The press opens what it is selected for: the selection runs first.
    app.init_resource::<ambition_platformer2d_interaction::InteractSelection>();
    app.add_systems(Update, (ambition_world_items::containers::offer_chests, ambition_platformer2d_actor::body::select_interactions, open_ecs_chests).chain());
    app.update();

    assert!(
        app.world().get::<Opened>(chest_entity).is_some(),
        "chest should have Opened marker after interact"
    );
    assert!(
        !app.world()
            .resource::<ambition_characters::control::SlotInteractionState>()
            .primary()
            .buffered(),
        "interact buffer should be cleared after opening chest"
    );
}

/// A chest that the player is not overlapping must not be opened even
/// when the interact buffer is filled.
#[test]
fn interact_buffered_does_not_open_distant_chest() {
    let player_pos = ae::Vec2::new(100.0, 100.0);
    let chest_pos = ae::Vec2::new(500.0, 500.0);
    let mut app = App::new();

    app.insert_resource(GameplayBanner::default());
    app.add_message::<SetFlagsRequested>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<ambition_damage::healing::BodyHealRequested>();

    spawn_interaction_player(&mut app, player_pos);

    let chest_entity = app
        .world_mut()
        .spawn((
            FeatureSimEntity,
            ChestFeature::new(ambition_interaction::Chest::new("far_chest", None)),
            FeatureId::new("far_chest"),
            FeatureName::new("far_chest"),
            CenteredAabb::from_center_size(chest_pos, ae::Vec2::new(24.0, 24.0)),
        ))
        .id();

    // The press opens what it is selected for: the selection runs first.
    app.init_resource::<ambition_platformer2d_interaction::InteractSelection>();
    app.add_systems(Update, (ambition_world_items::containers::offer_chests, ambition_platformer2d_actor::body::select_interactions, open_ecs_chests).chain());
    app.update();

    assert!(
        app.world().get::<Opened>(chest_entity).is_none(),
        "distant chest must not be opened"
    );
}

/// Already-opened chests are not re-opened by a second interact.
#[test]
fn interact_does_not_reopen_already_opened_chest() {
    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = App::new();

    app.insert_resource(GameplayBanner::default());
    app.add_message::<SetFlagsRequested>();
    app.add_message::<ambition_sfx::OwnedSfxMessage>();
    app.add_message::<VfxInRoom>();
    app.add_message::<ambition_damage::healing::BodyHealRequested>();

    spawn_interaction_player(&mut app, center);

    let chest_entity = app
        .world_mut()
        .spawn((
            FeatureSimEntity,
            ChestFeature::new(ambition_interaction::Chest::new("already_open", None)),
            FeatureId::new("already_open"),
            FeatureName::new("already_open"),
            CenteredAabb::from_center_size(center, ae::Vec2::new(24.0, 24.0)),
            Opened,
        ))
        .id();

    // The press opens what it is selected for: the selection runs first.
    app.init_resource::<ambition_platformer2d_interaction::InteractSelection>();
    app.add_systems(Update, (ambition_world_items::containers::offer_chests, ambition_platformer2d_actor::body::select_interactions, open_ecs_chests).chain());
    app.update();

    // The entity should still have Opened (idempotent) but we verify the
    // system didn't panic or try to re-insert the marker.
    assert!(app.world().get::<Opened>(chest_entity).is_some());
}

/// When a peaceful NPC's AABB overlaps the player and the interact buffer
/// is filled, `interact_ecs_actors_and_switches` starts a dialogue session.
#[test]
fn interact_buffered_starts_npc_dialogue() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use bevy::state::app::StatesPlugin;

    let center = ae::Vec2::new(100.0, 100.0);
    let mut app = App::new();
    app.add_plugins(StatesPlugin);
    // One room with no doors: the interaction asks the live room whether a
    // door is nearer than the body it would talk to.
    ambition_platformer2d_world::rooms::insert_room_set(
        app.world_mut(),
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            "room",
            vec![ambition_platformer2d_world::rooms::RoomSpec::new(
                "room",
                ae::World::new("room", ae::Vec2::new(640.0, 480.0), ae::Vec2::ZERO, Vec::new(),
                ),
            )],
            Vec::new(),
        ),
    );
    app.init_state::<ambition_platformer2d_shared_tangle::schedule::GameMode>();

    app.insert_resource(GameplayBanner::default());
    app.insert_resource(ambition_dialog::DialogState::default());
    // the AUTHORITY travels with the read-model. `interact_ecs_actors_and_
    // switches` opens a conversation in the simulation and shows it in the UI,
    // so a fixture with only the second half fails Bevy's param validation.
    // NOT solved by making the param `Option`: that waiver would answer "may
    // this be absent" when the question is who OWNS registering it, and in
    // production the feature plugin does.
    app.init_resource::<ambition_conversation::ActiveConversation>();
    app.init_resource::<ambition_conversation::PresentedConversation>();
    app.init_resource::<ambition_dialog::DialogueNodeIndex>();
    app.add_message::<SetFlagsRequested>();
    app.add_message::<QuestAdvanceRequested>();
    app.add_message::<SwitchActivated>();
    app.add_message::<ambition_platformer2d_interaction::ActivationCommitted>();
    app.add_message::<VfxInRoom>();

    spawn_interaction_player(&mut app, center);

    let npc_aabb = ae::Aabb::new(center, ae::Vec2::new(16.0, 24.0));
    let interactable = ambition_interaction::Interactable::new(
        "guide",
        "Talk",
        npc_aabb,
        ambition_interaction::InteractionKind::Npc {
            character_id: None,
            dialogue_id: Some("hub_guide".into()),
            patrol_radius: 0.0,
            patrol_path_id: None,
            brain_override: None,
        },
    );
    let seed = ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed::new_peaceful_npc(&sprite_content,
        "guide",
        "Guide",
        npc_aabb,
        &interactable,
        &[],
    );
    // Dialogue now keys off the shared `ActorInteraction` payload + a peaceful
    // `ActorDisposition`, not an `ActorRuntime::Npc` type tag.
    let interaction = ambition_combat::components::ActorInteraction {
        interactable };
    app.world_mut().spawn((
        FeatureSimEntity,
        CenteredAabb::from_center_size(center, ae::Vec2::new(32.0, 48.0)),
        seed.into_components(),
        interaction,
        ambition_combat::components::ActorDisposition::Peaceful,
    ));

    // No switches in this test — the switch query will be empty and the
    // system will handle the NPC branch.
    // the box is a PROJECTION now, so the projection has to run. The
    // interaction system decides that a conversation exists; the presentation
    // half opens the runner from that, outside the sim schedule. A fixture that
    // ran only the first would be asserting on a text box nothing was left to
    // open.
    app.init_resource::<ambition_conversation::PresentedConversation>();
    app.init_resource::<ambition_platformer2d_interaction::InteractSelection>();
    app.add_systems(
        Update,
        (
            ambition_platformer2d_actor::body::select_interactions,
            interact_ecs_actors_and_switches,
            ambition_conversation::project_the_dialog_ui_from_the_conversation,
        )
            .chain(),
    );
    app.update();

    let dialogue = app.world().resource::<ambition_dialog::DialogState>();
    assert!(
        dialogue.active(),
        "dialogue should be active after NPC interact"
    );
}

/// Regression for the presentation-reader ordering contract:
/// every system added to
/// [`ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PresentationVisualSync`] must run
/// after [`ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::FeatureViewSync`].
///
/// Structural check: inspect the actual Bevy schedule graph rather than depend on the
/// executor's behavior with two otherwise-unordered systems. `.after()` between sets becomes a
/// directed edge in `Schedule::graph().dependency()`, and the edge is materialized eagerly by
/// `configure_sets` — we don't have to run the schedule or rely on any declaration-order
/// fallback.
#[test]
fn presentation_visual_sync_runs_after_feature_view_sync() {
    use crate::schedule::configure_platformer2d_simulation_phases;
    use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
    use bevy::ecs::schedule::{NodeId, Schedules};
    use bevy::prelude::{IntoScheduleConfigs, Update};

    let mut app = App::new();
    configure_platformer2d_simulation_phases(&mut app);
    // Touch both sets with an empty system each so they're
    // actually registered as nodes (configure_sets alone is
    // enough to register the relationship, but a no-op .in_set
    // also makes the intent explicit).
    app.add_systems(
        Update,
        (
            (|| {}).in_set(Platformer2dSimulationPhase::FeatureViewSync),
            (|| {}).in_set(Platformer2dSimulationPhase::PresentationVisualSync),
        ),
    );

    let schedules = app.world().resource::<Schedules>();
    let schedule = schedules
        .get(Update)
        .expect("Update schedule must exist after configure_platformer2d_simulation_phases");
    let graph = schedule.graph();
    let fvs_key = graph
        .system_sets
        .get_key(Platformer2dSimulationPhase::FeatureViewSync.intern())
        .expect("FeatureViewSync must be a registered SystemSet");
    let pvs_key = graph
        .system_sets
        .get_key(Platformer2dSimulationPhase::PresentationVisualSync.intern())
        .expect("PresentationVisualSync must be a registered SystemSet");
    let edge_present = graph
        .dependency()
        .graph()
        .contains_edge(NodeId::Set(fvs_key), NodeId::Set(pvs_key));
    assert!(
        edge_present,
        "schedule dependency graph must carry an edge \
         FeatureViewSync -> PresentationVisualSync (set in \
         configure_platformer2d_simulation_phases). Without it, presentation \
         systems can read a stale FeatureViewIndex on any frame \
         that mutates feature state (pickups, switches, encounter \
         spawns, save sync, sandbox reset)."
    );
}


#[test]
fn a_contributed_block_carries_its_owning_occurrence_not_just_a_display_name() {
    //! ⛔⛔ THE IDENTITY WAS ONE COMPONENT AWAY AND THE OVERLAY USED THE LABEL.
    //!
    //! Every block this system published carried `GeoId::anon()` — the source
    //! `geo_id.rs` reserves for fixtures, *"the authoring pipeline NEVER emits
    //! this"* — and the only thing telling two breakables apart was
    //! `Block.name`, built from `FeatureName`, which documents itself as
    //! *"human-facing authored name for debug overlays / inspectors"*.
    //! `spawn_breakable_into` had inserted `FeatureId::new(authored.id)` on the
    //! same entity all along.
    //!
    //! ⭐ Q96 (2026-09-10) rules that contributor identity must be REAL identity
    //! — "not inferred from matching AABBs, and not from name strings such as
    //! `"ecs-breakable foo"`" — and the projectile contact protocol asks a
    //! contributed object collider to identify its OWNING OCCURRENCE. This is
    //! that, and it lands BEFORE the compound-solid row so the row's first
    //! consumer cannot reach for the name.
    let aabb = ae::Aabb::new(ae::Vec2::new(120.0, 80.0), ae::Vec2::new(24.0, 24.0));
    let mut breakable = ambition_interaction::Breakable::new("crate", 3);
    breakable.collision = ambition_interaction::BreakableCollision::Solid;

    let mut app = App::new();
    ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default(),
    );
    app.world_mut().spawn((
        FeatureSimEntity,
        FeatureId::new("placement-iid-7"),
        FeatureName::new("Wooden Crate"),
        CenteredAabb::from_aabb(aabb),
        BreakableFeature::new(breakable),
    ));
    app.add_systems(Update, (rebuild_feature_ecs_world_overlay, ambition_breakables::contribute_breakable_blocks).chain());
    app.update();

    let overlay = ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component::<FeatureEcsWorldOverlay,
    >(app.world()).expect("the live room has a collision overlay");
    let block = overlay
        .blocks
        .iter()
        .find(|block| block.aabb == aabb)
        .expect("a solid breakable publishes a collision block");

    assert_eq!(
        block.id,
        ae::GeoId::placement(ae::PlacementId::new("placement-iid-7"), 0),
        "the block must name the PLACEMENT that owns it. `GeoId::anon()` here \
         means two breakables are distinguishable only by a debug label, which \
         is the identity Q96 forbids"
    );
    assert_ne!(
        block.id,
        ae::GeoId::anon(),
        "anon is the fixture source; the authoring pipeline never emits it"
    );
    assert!(
        !block.name.contains("placement-iid-7"),
        "the display name is still the DISPLAY name — it carries the human \
         label, and identity lives in `id`. If these two ever agree by \
         coincidence, a consumer will key on the wrong one"
    );
}
