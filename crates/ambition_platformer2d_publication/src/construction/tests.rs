//! Tests for the ECS feature spawn paths: authored actors/bosses, dynamic
//! encounter mobs, and mounted-rider archetypes (ADR 0020).

use super::*;
use ambition_characters::actor::{BodyCombat, BodyHealth};
use ambition_characters::brain::{
    ActionSet, Brain, MeleeActionSpec, MoveStyleSpec, StateMachineCfg,
};
use ambition_characters::control::ActorControl;
use ambition_combat::actor_tuning::ActorConfig;
use ambition_combat::components::{
    ActorAggression, ActorDisposition, ActorIdentity, AggressionMode,
};
use ambition_platformer2d_actor_spawn::brain_builders::enemy_default_brain;
use ambition_boss_encounter::assembly::spawn_boss_with_overrides_into;
use ambition_platformer2d_core as ae;
use bevy::prelude::{App, Commands, Update};

/// A body whose CHARACTER declares `template` as its controller policy.
///
/// `make_enemy(brain_key)` stood here and built through an archetype row
/// resolved from the key, so a test named a creature-ish string and got whatever
/// the fixture roster said that creature was. The rows are deleted (AC6) and a
/// body's policy comes from the character that states it — which is what these
/// tests were always really asserting about.
/// Who the fixture body is; the brain builders key per-actor streams on it.
fn fixture_identity() -> ambition_combat::components::ActorIdentity {
    ambition_combat::components::ActorIdentity::new("test", "Fixture Body")
}

fn body_driven_by(sprite_content: &ambition_sprite_sheet::SpriteContent,
    template: ambition_characters::brain::CharacterBrainTemplate,
) -> (
    ActorConfig,
    ambition_characters::brain::BrainProfile,
    ambition_platformer2d_core::AbilitySet,
) {
    let mut definition = ambition_characters::actor::definition::CharacterDefinition::new(
        "fixture_body",
        "Fixture Body",
        "test",
    )
    .with_locomotion(ambition_characters::actor::CharacterLocomotion {
        run_speed: 155.0,
        move_style: MoveStyleSpec::Walk,
        ..Default::default()
    })
    .with_autonomous_profile(ambition_characters::brain::BrainProfile {
        template,
        aggro_radius: 460.0,
        attack_range: 150.0,
        patrol_effort: 0.6774,
        chase_effort: 1.0,
        ..Default::default()
    });
    definition.vitals.max_health = Some(4);
    let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
        definition,
        &ambition_characters::prepared::CharacterBindings::default(),
    );
    let seed = ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed::new_character_in(&sprite_content,
        &Default::default(),
        "test".to_string(),
        finalized
            .prepared
            .body_blueprint()
            .expect("the fixture character states everything a body needs"),
        ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
        ambition_entity_catalog::placements::CharacterBrain::Custom("fixture_body".to_string()),
        &[],
    );
    let abilities = seed.body.0.abilities.abilities;
    (seed.config, seed.policy.0, abilities)
}

/// The room-construction choke point lowers authored placements through EXACTLY
/// the registry it is handed — not a locally reconstructed one. This is the
/// invariant behind the setup/reset unification: setup, same-room reset, room
/// transition, and snapshot restore all call
/// `RoomFeatureConstructionPlan` with the ONE installed
/// `PlacementLoweringRegistry`. Here we hand it a registry whose Hazard
/// interpreter is a marker (not the built-in hazard spawn); a hazard placement
/// then yields the marker, which the deleted default-six helper never could.
#[test]
fn room_features_lower_through_the_caller_supplied_registry() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_entity_catalog::placements::{
        DamageKind, DamageTeam, HazardRespawn, HazardSpec, PlacementKind, PlacementSchema,
    };
    use ambition_platformer2d_construction::placements::{LoweringCtx, PlacementLoweringRegistry};
    use ambition_platformer2d_core::Vec2;
    use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
    use ambition_platformer2d_world::placements::PlacementRecord;

    #[derive(bevy::prelude::Component)]
    struct TestLoweredMarker;

    // A stand-in interpreter that leaves an observable trace only the passed
    // registry could produce.
    fn marker_hazard_lowering(_record: &PlacementRecord, ctx: &mut LoweringCtx<'_, '_, '_>) {
        // ⚠ ON THE ROW'S ROOT, not a fresh entity: a lowering's whole surface
        // is now `RootScope`, which cannot spawn. The assertion counts
        // `TestLoweredMarker` bodies and is still exactly one.
        ctx.scope.insert(TestLoweredMarker);
    }

    let mut registry = PlacementLoweringRegistry::default();
    registry
        .try_register(
            PlacementKind::Hazard,
            "test",
            "spawn_test",
            "hazard.v1",
            marker_hazard_lowering,
        )
        .unwrap();

    let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "test_room",
        ae::World::new("test_room", Vec2::splat(1000.0), Vec2::ZERO, Vec::new()),
    );
    room.placements.push(PlacementRecord::new(
        "haz_1",
        PlacementSchema::Hazard(HazardSpec {
            damage: 1,
            knockback: [0.0, 0.0],
            kind: DamageKind::Hazard,
            team: DamageTeam::Environment,
            hitstop_seconds: 0.0,
            respawn: HazardRespawn::Never,
            path_id: None,
            look: None,
            strike: None,
        }),
        ae::Aabb::new(Vec2::ZERO, Vec2::splat(4.0)),
    ));

    let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
    let boss_catalog = ambition_boss_encounter::test_boss_catalog();

    let plan = RoomFeatureConstructionPlan::prepare(
        &room,
        &registry,
        &Default::default(),
        Some(boss_catalog),
        crate::construction::ActorConstructionContext::new(&sprite_content,
            &ambition_platformer2d_construction::engine_construction_registry(),
            &catalog,
            &Default::default(),
            ambition_characters::held_items::test_held_items(),
            ambition_platformer2d_shared_tangle::construction::ContentBinding::content_unstated(
                Default::default(),
            ),
        ),
    )
    .expect("the caller-supplied registry should prepare the room");

    let mut app = App::new();
    app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
    app.add_systems(Update, move |mut commands: Commands| {
        // ⚠ THIS ARM IS ABOUT THE LOWERING REGISTRY, NOT THE TRANSACTION. The
        // marker it counts is found by an ORDINARY query, and this rig never
        // calls `register_inactive_candidate_filter`, so the `InactiveCandidate`
        // stamp is inert here and the query sees its subject.
        (&plan).spawn(&mut commands, SessionSpawnScope::UNSCOPED, &ambition_platformer2d_construction::PersistedFates::unrecorded());
    });
    app.update();

    let marker_count = app
        .world_mut()
        .query::<&TestLoweredMarker>()
        .iter(app.world())
        .count();
    assert_eq!(
        marker_count, 1,
        "the hazard placement must lower through the supplied registry's marker \
         interpreter — proving the room build uses the registry it is handed"
    );
}

/// ⭐ Q105: A CHEST AUTHORED OPEN IS BUILT AS A CHEST A BODY OPENED: its
/// `ChestSpec::opened` lowers into the `Opened` marker the runtime gates on,
/// so its reward cannot be granted. The control is the same chest authored
/// closed, in the same room.
#[test]
fn a_chest_authored_open_is_built_with_the_opened_marker() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_entity_catalog::PickupKind;
    use ambition_entity_catalog::placements::{ChestSpec, PlacementKind, PlacementSchema};
    use ambition_platformer2d_construction::placements::PlacementLoweringRegistry;
    use ambition_platformer2d_core::Vec2;
    use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
    use ambition_platformer2d_world::placements::PlacementRecord;

    let mut registry = PlacementLoweringRegistry::default();
    registry
        .try_register(
            PlacementKind::Chest,
            "test",
            "spawn_test",
            "chest.v1",
            ambition_platformer2d_items::construction::lower_chest_placement,
        )
        .unwrap();
    let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "test_room",
        ae::World::new("test_room", Vec2::splat(1000.0), Vec2::ZERO, Vec::new()),
    );
    for (id, opened, x) in [("chest_open", true, 0.0), ("chest_closed", false, 100.0)] {
        let mut chest = ChestSpec::new(Some(PickupKind::Health { amount: 1 }));
        chest.opened = opened;
        room.placements.push(PlacementRecord::new(
            id,
            PlacementSchema::Chest(chest),
            ae::Aabb::new(Vec2::new(x, 0.0), Vec2::splat(8.0)),
        ));
    }
    let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
    let boss_catalog = ambition_boss_encounter::test_boss_catalog();
    let plan = RoomFeatureConstructionPlan::prepare(
        &room,
        &registry,
        &Default::default(),
        Some(boss_catalog),
        crate::construction::ActorConstructionContext::new(&sprite_content,
            &ambition_platformer2d_construction::engine_construction_registry(),
            &catalog,
            &Default::default(),
            ambition_characters::held_items::test_held_items(),
            ambition_platformer2d_shared_tangle::construction::ContentBinding::content_unstated(
                Default::default(),
            ),
        ),
    )
    .expect("the room prepares");

    let mut app = App::new();
    app.add_message::<ambition_platformer2d_world::rooms::RoomLoaded>();
    app.add_systems(Update, move |mut commands: Commands| {
        (&plan).spawn(&mut commands, SessionSpawnScope::UNSCOPED, &ambition_platformer2d_construction::PersistedFates::unrecorded());
    });
    app.update();

    let mut built: Vec<(String, bool)> = app
        .world_mut()
        .query::<(
            &ambition_combat::components::FeatureId,
            Option<&ambition_world_items::containers::Opened>,
        )>()
        .iter(app.world())
        .map(|(id, opened)| (id.as_str().to_string(), opened.is_some()))
        .collect();
    built.sort();
    assert_eq!(
        built,
        vec![("chest_closed".to_string(), false), ("chest_open".to_string(), true)],
        "(id, opened) of each chest built; the closed one is the control"
    );
}

/// The row is deleted (AC6); the claim survives because it was never really about the row: a body's
/// driver is the profile SOMETHING published, and now the only thing that can publish one is a
/// character or a placement.
#[test]
fn encounter_mob_brain_comes_from_its_characters_profile() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_characters::brain::{Brain, StateMachineCfg};
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<ambition_sprite_sheet::character::sheets::AuthoredSheets>();
    app.add_systems(
        Update,
        { let sprite_content = sprite_content.clone(); move |mut commands: Commands| {
            let mob_root = commands.spawn_empty().id();
            ambition_platformer2d_actor_spawn::spawn_encounter_mob_into(&sprite_content,
                &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(&mut commands, ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::UNSCOPED, mob_root),
                &Default::default(),
                &smash_fixture_cast(),
                ambition_characters::held_items::test_held_items(),
                "test_encounter",
                ambition_platformer2d_actor_spawn::EncounterMobSeed {
                    id: "test_mob".to_string(),
                    character: Some("fixture_striker"),
                    brain: ambition_entity_catalog::placements::CharacterBrain::Custom(
                        "fixture_striker".into(),
                    ),
                    pos: ae::Vec2::new(100.0, 100.0),
                    size: ae::Vec2::new(20.0, 30.0),
                },
            );
        } },
    );
    app.update();
    let mut q = app.world_mut().query::<&Brain>();
    let brain = q.iter(app.world()).next().expect("encounter mob exists");
    assert!(
        matches!(brain, Brain::StateMachine(StateMachineCfg::Smash { .. })),
        "the character declares a Smash policy and its body is driven by \
         something else"
    );
}

/// A wave mob is not a placement: its id is minted per run, so a death flag
/// written under it is read by nothing and only grows the save.
#[test]
fn an_encounter_mob_persists_no_death() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<ambition_sprite_sheet::character::sheets::AuthoredSheets>();
    app.add_systems(
        Update,
        { let sprite_content = sprite_content.clone(); move |mut commands: Commands| {
            let mob_root = commands.spawn_empty().id();
            ambition_platformer2d_actor_spawn::spawn_encounter_mob_into(&sprite_content,
                &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(&mut commands, ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::UNSCOPED, mob_root),
                &Default::default(),
                &smash_fixture_cast(),
                ambition_characters::held_items::test_held_items(),
                "test_encounter",
                ambition_platformer2d_actor_spawn::EncounterMobSeed {
                    id: "encounter:test_encounter:w0:1".to_string(),
                    character: Some("fixture_striker"),
                    brain: ambition_entity_catalog::placements::CharacterBrain::Custom(
                        "fixture_striker".into(),
                    ),
                    pos: ae::Vec2::new(100.0, 100.0),
                    size: ae::Vec2::new(20.0, 30.0),
                },
            );
        } },
    );
    app.update();
    let mut q = app
        .world_mut()
        .query::<&ambition_combat::actor_tuning::ActorConfig>();
    let config = q.iter(app.world()).next().expect("encounter mob exists");
    assert_eq!(
        config.tuning.respawn.death_record(),
        None,
        "a wave mob's death writes a permanent save flag under a per-run id: {:?}",
        config.tuning.respawn
    );
}

/// A body-complete fixture character that declares a SMASH controller policy —
/// the shape the deleted `medium_striker` row carried.
fn smash_fixture_cast() -> ambition_characters::prepared::PreparedCharacterRegistry {
    let mut definition = ambition_characters::actor::definition::CharacterDefinition::new(
        "fixture_striker",
        "Fixture Striker",
        "test",
    )
    .with_locomotion(ambition_characters::actor::CharacterLocomotion {
        run_speed: 155.0,
        move_style: ambition_characters::brain::MoveStyleSpec::Walk,
        ..Default::default()
    })
    .with_autonomous_profile(ambition_characters::brain::BrainProfile {
        template: ambition_characters::brain::CharacterBrainTemplate::Smash,
        aggro_radius: 460.0,
        attack_range: 150.0,
        patrol_effort: 0.6774,
        chase_effort: 1.0,
        ..Default::default()
    });
    definition.vitals.max_health = Some(4);
    let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
        definition,
        &ambition_characters::prepared::CharacterBindings::default(),
    );
    let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
    registry.insert_prepared(finalized.prepared);
    registry
}

/// Pins the parallel-shape invariant. (Bosses are plan rows now, so the recipe calls this same
/// `_into` on an executor-allocated root.)
#[test]
fn boss_spawn_attaches_brain_components() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_characters::brain::{ActionSet, Brain, StateMachineCfg};
    let mut app = App::new();
    app.add_systems(Update, { let sprite_content = sprite_content.clone(); move |mut commands: Commands| {
        let authored = ambition_platformer2d_world::rooms::Authored::<ambition_platformer2d_world::rooms::BossSpawnSpec> {
            id: "test_boss".to_string(),
            name: "Test Warden".to_string(),
            aabb: ae::Aabb::new(ae::Vec2::new(200.0, 100.0), ae::Vec2::new(40.0, 50.0)),
            payload: ambition_entity_catalog::placements::BossBrain::Dormant.into(),
        };
        let root = commands.spawn_empty().id();
        spawn_boss_with_overrides_into(&sprite_content,
            &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                &mut commands,
                ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::UNSCOPED,
                root,
            ),
            &ambition_boss_encounter::test_boss_catalog().resolve(&authored.name, &authored.payload.brain),
            super::fixtures::fixture_cast(),
            ambition_characters::held_items::test_held_items(),
            &Default::default(),
            &authored,
            &ambition_boss_encounter::BossOverrides::default(),
            ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
            false,
        );
    } });
    app.update();
    let mut q = app
        .world_mut()
        .query::<(&Brain, &ActionSet, &ActorControl)>();
    let count = q.iter(app.world()).count();
    assert_eq!(
        count, 1,
        "boss should carry Brain + ActionSet + ActorControl"
    );
    let (brain, action_set, _) = q.iter(app.world()).next().expect("boss exists");
    // Brain is BossPattern with the real encounter id derived
    // from the boss name.
    match brain {
        Brain::StateMachine(StateMachineCfg::BossPattern { cfg, .. }) => {
            assert_eq!(cfg.encounter_id, "test_warden");
        }
        other => panic!("expected BossPattern brain, got {:?}", other),
    }
    // ActionSet carries an ordinary Bolt ranged baseline. Profile-driven boss
    // strikes use the separate per-profile ActorMoveset and BossAttackIntent,
    // so the generic one-slot special route stays empty and cannot double-fire.
    assert!(
        matches!(
            action_set.ranged,
            Some(ambition_characters::brain::RangedActionSpec {
                style: ambition_characters::brain::action_set::RangedStyle::Bolt,
                ..
            })
        ),
        "boss ActionSet should default to Bolt ranged",
    );
    assert!(
        action_set.special.is_none(),
        "boss ActionSet.special should be None — profile-driven boss attacks \
             route through BossAttackIntent and the shared moveset; got {:?}",
        action_set.special,
    );

    let mut shared_q = app.world_mut().query::<(
        &ActorIdentity,
        &ActorDisposition,
        &BodyHealth,
        &BodyCombat,
        &ambition_characters::brain::action_set::IdentityKit,
        &ActorAggression,
    )>();
    let (identity, disposition, health, combat, kit, aggression) = shared_q
        .iter(app.world())
        .next()
        .expect("boss shared components");
    assert_eq!(identity.id(), "test_boss");
    assert_eq!(*disposition, ActorDisposition::Hostile);
    assert!(health.alive());
    assert_eq!(
        combat.hit_flash, 0.0,
        "a freshly spawned boss is not blinking"
    );
    assert!(kit.action_set.ranged.is_some());
    assert_eq!(aggression.mode, AggressionMode::Hostile);
}

/// Pins the parallel-shape invariant so a future spawn-site refactor can't silently lose the brain.
#[test]
fn encounter_mob_spawns_with_brain_components() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let mut app = App::new();
    app.insert_resource(ambition_characters::actor::character_catalog::CharacterCatalog::empty());
    app.init_resource::<ambition_sprite_sheet::character::sheets::AuthoredSheets>();
    app.add_systems(
        Update,
        { let sprite_content = sprite_content.clone(); move |mut commands: Commands| {
            let mob_root = commands.spawn_empty().id();
            ambition_platformer2d_actor_spawn::spawn_encounter_mob_into(&sprite_content,
                &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(&mut commands, ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope::UNSCOPED, mob_root),
                &Default::default(),
                &ambition_characters::prepared_fixtures::fixture_cast(&["fixture_striker"]),
                ambition_characters::held_items::test_held_items(),
                "test_encounter",
                ambition_platformer2d_actor_spawn::EncounterMobSeed {
                    id: "test_mob".to_string(),
                    character: Some("fixture_striker"),
                    brain: ambition_entity_catalog::placements::CharacterBrain::Custom(
                        "fixture_striker".into(),
                    ),
                    pos: ae::Vec2::new(100.0, 100.0),
                    size: ae::Vec2::new(20.0, 30.0),
                },
            );
        } },
    );
    app.update();
    let mut q = app
        .world_mut()
        .query::<(&Brain, &ActionSet, &ActorControl)>();
    let count = q.iter(app.world()).count();
    assert_eq!(
        count, 1,
        "encounter mob should carry Brain + ActionSet + ActorControl"
    );
}

/// `enemy_default_brain` picks the brain FAMILY its controller policy names.
///
/// The mapping under test was never the creature's — it is `template → StateMachineCfg`, and a
/// character states the template.
#[test]
fn enemy_default_brain_picks_the_family_its_policy_names() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_characters::brain::CharacterBrainTemplate as Template;

    let (sandbag, sandbag_policy, abilities) = body_driven_by(&sprite_content, Template::StandStill);
    assert!(matches!(
        enemy_default_brain(&sandbag, &sandbag_policy, &fixture_identity(), abilities),
        Brain::StateMachine(StateMachineCfg::StandStill)
    ));

    let (diver, diver_policy, abilities) = body_driven_by(&sprite_content, Template::ChargeCrash);
    assert!(matches!(
        enemy_default_brain(&diver, &diver_policy, &fixture_identity(), abilities),
        Brain::StateMachine(StateMachineCfg::ChargeCrash { .. })
    ));

    let (brute, brute_policy, abilities) = body_driven_by(&sprite_content, Template::MeleeBrute);
    assert!(matches!(
        enemy_default_brain(&brute, &brute_policy, &fixture_identity(), abilities),
        Brain::StateMachine(StateMachineCfg::MeleeBrute { .. })
    ));

    let (striker, striker_policy, abilities) = body_driven_by(&sprite_content, Template::Smash);
    match enemy_default_brain(&striker, &striker_policy, &fixture_identity(), abilities) {
        Brain::StateMachine(StateMachineCfg::Smash { cfg, .. }) => {
            assert!(cfg.aggro_radius > 0.0);
            assert!((cfg.chase_speed - 155.0).abs() < 0.01);
        }
        other => panic!("expected Smash for a Smash policy, got {other:?}"),
    }
}

// Each swept `COMBAT_BRAIN_KEYS` or a `fixture_spec(..)` row and asserted that the table's rows
// produced sensible kits — a coverage lint over a table that no longer exists, and whose
// replacement is not another sweep: what a body fights with is authored on its character and
// reaches it through one persona writer, and a character that cannot state a body refuses to
// build one.

/// A body forced hostile must be able to SWING, not merely to approach — the
/// "walks toward you but never swings" state where only movement was made
/// hostile.
#[test]
fn a_body_forced_hostile_swings_when_its_kit_can() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    let (enemy, enemy_policy, abilities) =
        body_driven_by(&sprite_content, ambition_characters::brain::CharacterBrainTemplate::MeleeBrute);
    let mut brain = enemy_default_brain(&enemy, &enemy_policy, &fixture_identity(), abilities);
    match &mut brain {
        Brain::StateMachine(StateMachineCfg::MeleeBrute { cfg, .. }) => {
            cfg.aggressiveness = 1.0;
            cfg.aggro_radius = 500.0;
            cfg.attack_range = 160.0;
        }
        other => panic!("expected a MeleeBrute policy to build a MeleeBrute, got {other:?}"),
    }
    let actions = ActionSet {
        melee: Some(MeleeActionSpec::Lunge(
            ambition_characters::brain::action_set::LungeSpec::BRUTE_DEFAULT,
        )),
        ..ActionSet::peaceful()
    };

    let snapshot = ambition_characters::brain::BrainSnapshot {
        route: None,
        captured: false,
        captured_for: 0.0,
        captive: None,
        // A fixture body: unattributed facts are the honest answer here.
        subject: None,
        actor_pos: ae::Vec2::ZERO,
        actor_vel: ae::Vec2::ZERO,
        actor_facing: 1.0,
        actor_half_width: 0.0,
        control_down: ae::Vec2::new(0.0, 1.0),
        crawler_grip: None,
        overhead_attack: None,
        dive_strike: None,
        movement_frame_mode: ae::InputFrameMode::BodyRelativeAssist,
        aim_frame_mode: ae::InputFrameMode::ScreenRelative,
        actor_on_ground: true,
        side_contact_normal: None,
        turns_at_walls: false,
        swimming: false,
        bank_ahead: false,
        ground_ends_ahead: false,
        attack_kit: Vec::new(),
        melee_reach: None,
        melee_rise_reach_px: None,
        melee_drop_reach_px: 0.0,
        melee_gap_px: 0.0,
        running: false,
        actor_aerial: false,
        alive: true,
        target_pos: ae::Vec2::new(72.0, 0.0),
        target_alive: true,
        health_fraction: 1.0,
        guard: Default::default(),
        sim_time: 0.0,
        dt: 1.0 / 60.0,
        execution_withheld: false,
        max_run_speed: 120.0,
        // A fixture body on default tuning: `None` resolves to the engine's
        // canonical movement table.
        movement_tuning: None,
        motion_model: None,
        custom_motion: None,
        abilities: None,
        attack_cooldown_remaining: 0.0,
        attack_windup_remaining: 0.0,
        attack_active_remaining: 0.0,
        attack_recover_remaining: 0.0,
        stun_remaining: 0.0,
        pattern: None,
        player_input: None,
        own_move: None,
        crowding: None,
        terrain: None,
        navigation: Default::default(),
        air_jumps_remaining: 0,
    };
    let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
    ambition_platformer2d_actor::brain_tick::tick_brain_with_actions(&mut brain, &actions, &snapshot, None, &mut frame);
    assert!(
        frame.melee_pressed(),
        "a body forced hostile with a melee in its kit should commit a swing \
         when in range",
    );
}

/// The Hall pedestal label must be the character's `display_name`, not the
/// `character_id`: the prepared cast's, which for a catalog row with no
/// authored definition is its row's.
///
/// Every LDtk `NpcSpawn` shares the identifier "NpcSpawn", so `Authored.name`
/// is never the character's label — `ambition_platformer2d_ldtk` has no
/// character dependency and cannot resolve one. `spawn_interactable` is the first seam
/// that can, and everything downstream reads the result: nameplates
/// (`ActorIdentity.name` -> `NameplateFact.label`), the interaction banner,
/// the dialogue speaker fallback, speech-SFX keying, and the
/// `id_for_display_name` sprite-size lookup — which silently returns `None`
/// for every catalog character when the label is an id.
///
/// Poisoned deliberately: the authored name here is the literal LDtk
/// identifier and the character_id is a real catalog row, so BOTH degenerate
/// answers ("NpcSpawn" from passing the authored name straight through, and
/// "npc_architect" from substituting the id) fail this assertion.
#[test]
fn authored_npc_takes_its_label_from_the_prepared_display_name() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec};

    let mut app = App::new();
    app.insert_resource(crate::construction::fixtures::catalog());

    let authored = ambition_platformer2d_world::rooms::Authored::new(
        "NpcSpawn-107741",
        // What the LDtk converter actually produces for every NpcSpawn.
        "NpcSpawn",
        ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(32.0, 48.0)),
        InteractableSpec::new(
            "Inspect",
            InteractionKindSpec::Npc {
                character_id: Some("npc_architect".to_string()),
                dialogue_id: Some("hall_architect".to_string()),
                patrol_radius: 0.0,
                patrol_path_id: None,
                brain_override: Some("stand_still".to_string()),
            },
        ),
    );

    let spawn = move |mut commands: Commands,
                      catalog: bevy::prelude::Res<
        ambition_characters::actor::character_catalog::CharacterCatalog,
    >| {
        let root = commands.spawn_empty().id();
        ambition_platformer2d_actor_spawn::spawn_interactable_into(&sprite_content,
            &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                &mut commands,
                SessionSpawnScope::UNSCOPED,
                root,
            ),
            &catalog,
            &Default::default(),
            // The cast the barrier publishes for this catalog.
            &ambition_characters::prepared::prepare_cast_for_test(&catalog, []),
            ambition_characters::held_items::test_held_items(),
            // The fixture converts, exactly as the production caller does now.
            &crate::construction::static_features::interactable_from_authored(&authored),
            &authored.name,
            &[],
            &ambition_characters::brain::AuthoredBrainOverride::default(),
            ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
        );
    };
    app.add_systems(Update, spawn);
    app.update();

    let mut q = app.world_mut().query::<&ActorIdentity>();
    let identity = q
        .iter(app.world())
        .next()
        .expect("spawn_interactable should spawn an NPC actor");

    assert_eq!(
        identity.name(),
        "Architect NPC",
        "NPC label should resolve through the prepared character; got {:?} (an \
         id or the raw LDtk identifier here means the join was dropped)",
        identity.name(),
    );
}

/// A person the save says was killed is BUILT dead — zero HP from the batch that
/// creates the body, not a live body a later pass zeroes.
#[test]
fn an_npc_with_a_recorded_death_is_built_dead() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
    use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec};

    for (fate, expect_alive) in [
        (ambition_platformer2d_actor_spawn::RecordedFate::Dead, false),
        (ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored, true,
        ),
    ] {
        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "NpcSpawn-guide",
            "NpcSpawn",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(32.0, 48.0)),
            InteractableSpec::new(
                "Talk",
                InteractionKindSpec::Npc {
                    character_id: Some("npc_architect".to_string()),
                    dialogue_id: Some("hall_architect".to_string()),
                    patrol_radius: 0.0,
                    patrol_path_id: None,
                    brain_override: Some("stand_still".to_string()),
                },
            ),
        );
        let spawn = { let sprite_content = sprite_content.clone(); move |mut commands: Commands,
                          catalog: bevy::prelude::Res<
            ambition_characters::actor::character_catalog::CharacterCatalog,
        >| {
            let root = commands.spawn_empty().id();
            ambition_platformer2d_actor_spawn::spawn_interactable_into(&sprite_content,
                &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                    &mut commands,
                    SessionSpawnScope::UNSCOPED,
                    root,
                ),
                &catalog,
                &Default::default(),
                &Default::default(),
                ambition_characters::held_items::test_held_items(),
                &crate::construction::static_features::interactable_from_authored(&authored),
                &authored.name,
                &[],
                &ambition_characters::brain::AuthoredBrainOverride::default(),
                fate,
            );
        } };
        app.add_systems(Update, spawn);
        app.update();

        let mut q = app
            .world_mut()
            .query::<(&ActorIdentity, &ambition_characters::actor::BodyHealth)>();
        let (_, health) = q
            .iter(app.world())
            .next()
            .expect("spawn_interactable should spawn an NPC actor");
        assert_eq!(
            health.alive(),
            expect_alive,
            "{fate:?}: the NPC was built with {} HP",
            health.health.current
        );
    }
}

/// Guard against inferring gameplay identity from presentation identity.
mod authored_enemy_reads_its_character {
    use super::*;

    // It published two rows with deliberately different pools so "the character's HP won" could
    // be told apart from "the archetype's did" — the comparison this module was built to make.
    // There is no second authority to lose to: a body's pool is its character's, and a
    // placement naming no buildable character is refused rather than handed a generic body with
    // a plausible pool.

    /// `npc_busy_beaver` is a REAL catalog row with the real display name
    /// "Busy Beaver", authoring 9 HP as a character. Using a real row is what
    /// makes the name-fallback case in the second test reachable at all.
    /// A CATALOG-BACKED NPC WEARS ITS CHARACTER, which is what makes
    /// provocation able to ask what it becomes.
    ///
    /// the anonymous case is asserted too. A synthetic placement names no
    /// character, and inventing a worn id to satisfy a lookup would be worse
    /// than the absence.
    #[test]
    fn a_catalog_backed_npc_wears_the_character_its_placement_names() {
        let npc = |character_id: Option<&str>| ambition_interaction::Interactable {
            id: "cove_pirate".to_string(),
            prompt: String::new(),
            aabb: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            kind: ambition_interaction::InteractionKind::Npc {
                character_id: character_id.map(str::to_string),
                dialogue_id: None,
                brain_override: None,
                patrol_path_id: None,
                patrol_radius: 0.0,
            },
            requires_facing: false,
            prop: None,
        };
        let named = npc(Some("npc_pirate_quartermaster"));
        assert_eq!(
            ambition_platformer2d_actor_spawn::npc_character_id(&named),
            Some("npc_pirate_quartermaster"),
            "a placement that names a character produced no gameplay identity, so \
             provocation cannot ask that creature what it becomes when struck"
        );

        let anonymous = npc(None);
        assert_eq!(
            ambition_platformer2d_actor_spawn::npc_character_id(&anonymous),
            None,
            "a placement that names nobody was given an identity anyway"
        );
    }

    /// A CONSTRUCTED CHARACTER IS STAMPED AS APPLIED ON ITS OWN FRAME.
    ///
    /// Construction wrote only `ProjectedCharacterKit`, so a body built COMPLETE still had no
    /// baseline, `stale_cast` was true, and the character was applied a SECOND time on the next
    /// pass.
    ///
    /// this fixture cannot lie about it, which is why it lives here: the
    /// app it builds registers the spawn system and NOTHING ELSE.
    /// `apply_worn_character_gameplay` is not in it, so a `PersonaBaseline` on
    /// the body can only have come from construction.
    ///
    /// and `displaced` must be EMPTY — that is the Construction boundary's
    /// meaning. Nothing was taken from this body; it was built as this character.
    /// A stamp carrying displacements would claim a replacement had happened and
    /// hand a later re-wear something wrong to retract to.
    #[test]
    fn construction_stamps_the_applied_template_so_nothing_reapplies_it() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(
                "medium_striker".to_string(),
            ),
            "npc_busy_beaver",
        );
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "EnemySpawn-1",
            "Some Room Enemy",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            spec,
        );

        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(prepared_complete());
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    &Default::default(),
                    &authored,
                    &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            },
        );
        app.update();

        let generation = app
            .world()
            .resource::<ambition_characters::prepared::PreparedCharacterRegistry>()
            .generation();
        let world = app.world_mut();
        let mut q = world.query::<&ambition_platformer2d_actor_spawn::body_seed::PersonaBaseline>();
        let baseline = q
            .iter(world)
            .next()
            .expect(
                "a character-first body carries no applied-template stamp, so the \
                 persona derive will apply the character a SECOND time on its next \
                 pass — the body is not complete, whatever construction granted",
            )
            .clone();
        assert_eq!(baseline.id, "npc_busy_beaver");
        assert_eq!(
            baseline.generation, generation,
            "the stamp names a different cast than the one that built the body, so \
             a hot-reload check reads it as stale immediately"
        );
        assert_eq!(
            baseline.displaced,
            Default::default(),
            "construction recorded a DISPLACEMENT, which claims a replacement \
             happened: a later re-wear would retract to values this body never had"
        );
    }

    /// The NPC road is a character road too: a placement naming a PREPARED
    /// character is stamped current in its construction batch, like the enemy
    /// road above. It inserted `CharacterForm` alone, so the persona derive
    /// found no baseline and completed the body (name, kit, physical baseline)
    /// on its first tick. Same fixture: no derive runs here.
    #[test]
    fn a_prepared_npc_is_stamped_current_by_construction() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec};
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "NpcSpawn-beaver",
            "NpcSpawn",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            InteractableSpec::new(
                "Talk",
                InteractionKindSpec::Npc {
                    character_id: Some("npc_busy_beaver".to_string()),
                    dialogue_id: None,
                    patrol_radius: 0.0,
                    patrol_path_id: None,
                    brain_override: Some("stand_still".to_string()),
                },
            ),
        );
        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(prepared_complete());
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  catalog: bevy::prelude::Res<
                ambition_characters::actor::character_catalog::CharacterCatalog,
            >,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_interactable_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &catalog,
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    &crate::construction::static_features::interactable_from_authored(&authored),
                    &authored.name,
                    &[],
                    &ambition_characters::brain::AuthoredBrainOverride::default(),
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<(
            &ambition_characters::actor::CharacterForm,
            Option<&ambition_platformer2d_actor_spawn::body_seed::PersonaBaseline>,
        )>();
        let (worn, baseline) = q.iter(world).next().expect("the NPC was built");
        assert_eq!(worn.id(), "npc_busy_beaver");
        assert_eq!(
            baseline.map(|b| b.id.as_str()),
            Some("npc_busy_beaver"),
            "a worn NPC with no applied-template stamp is completed by the persona \
             derive on its first tick, not by its construction"
        );
    }

    /// A prepared character with NO body blueprint (it authored no locomotion)
    /// placed as an NPC is built whole: its body AND its persona at
    /// construction, stamped current so no derive completes it later. The Hall
    /// of Characters places four such characters (`mary_o`, `mary_o_tall`,
    /// `sanic`, `super_sanic`). Left to the projector, `mary_o` stood 32x48
    /// before 21.3x32; left to the persona derive, a replayed `sanic` stood at
    /// the unauthored 4 hit points with an empty kit for a tick, because a
    /// replay rebuilds the room after the derive has run.
    #[test]
    fn a_prepared_npc_without_a_blueprint_is_built_whole_by_its_construction() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec};
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "NpcSpawn-beaver",
            "NpcSpawn",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            InteractableSpec::new(
                "Talk",
                InteractionKindSpec::Npc {
                    character_id: Some("npc_busy_beaver".to_string()),
                    dialogue_id: None,
                    patrol_radius: 0.0,
                    patrol_path_id: None,
                    brain_override: Some("stand_still".to_string()),
                },
            ),
        );
        let definition = ambition_characters::actor::definition::CharacterDefinition::new(
            "npc_busy_beaver",
            "Busy Beaver",
            "test",
        );
        let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        );
        let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
        registry.insert_prepared(finalized.prepared);
        assert!(
            registry.get("npc_busy_beaver").unwrap().body_blueprint().is_err(),
            "the premise: this character cannot build a body on its own"
        );
        let generation = registry.generation();
        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(registry);
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  catalog: bevy::prelude::Res<
                ambition_characters::actor::character_catalog::CharacterCatalog,
            >,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_interactable_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &catalog,
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    &crate::construction::static_features::interactable_from_authored(&authored),
                    &authored.name,
                    &[],
                    &ambition_characters::brain::AuthoredBrainOverride::default(),
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<(
            &ambition_characters::actor::CharacterForm,
            Option<&ambition_platformer2d_actor_spawn::ProjectedCharacterKit>,
            Option<&ambition_platformer2d_actor_spawn::body_seed::PersonaBaseline>,
        )>();
        let (worn, kit, baseline) = q.iter(world).next().expect("the NPC was built");
        assert_eq!(worn.id(), "npc_busy_beaver");
        assert_eq!(
            kit.map(|kit| (kit.id.as_str(), kit.generation)),
            Some(("npc_busy_beaver", generation)),
            "the NPC's prepared body was not granted by its construction, so its \
             geometry is the seed's until the projector grants it a tick later"
        );
        assert_eq!(
            baseline.map(|baseline| (baseline.id.as_str(), baseline.generation)),
            Some(("npc_busy_beaver", generation)),
            "the NPC's persona was not applied by its construction, so the derive \
             completes its health, weight and kit on a later tick"
        );
    }

    /// The same no-blueprint road, for a character that AUTHORS its abilities
    /// (as the Hall's `mary_o`/`sanic` do): "no blueprint" means no locomotion,
    /// not "nobody described this body", so the live `AbilityBase` and
    /// `BodyAbilities` carry what it authored from the construction frame.
    #[test]
    fn a_prepared_npc_without_a_blueprint_spawns_with_its_authored_abilities() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec};
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "NpcSpawn-beaver",
            "NpcSpawn",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            InteractableSpec::new(
                "Talk",
                InteractionKindSpec::Npc {
                    character_id: Some("npc_busy_beaver".to_string()),
                    dialogue_id: None,
                    patrol_radius: 0.0,
                    patrol_path_id: None,
                    brain_override: Some("stand_still".to_string()),
                },
            ),
        );
        let run_jump = ae::AbilityGrant::RunJump.to_set();
        let definition = ambition_characters::actor::definition::CharacterDefinition::new(
            "npc_busy_beaver",
            "Busy Beaver",
            "test",
        )
        .with_abilities(run_jump);
        let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        );
        let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
        registry.insert_prepared(finalized.prepared);
        assert!(
            registry.get("npc_busy_beaver").unwrap().body_blueprint().is_err(),
            "the premise: this character cannot build a body on its own"
        );
        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(registry);
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  catalog: bevy::prelude::Res<
                ambition_characters::actor::character_catalog::CharacterCatalog,
            >,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_interactable_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &catalog,
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    &crate::construction::static_features::interactable_from_authored(&authored),
                    &authored.name,
                    &[],
                    &ambition_characters::brain::AuthoredBrainOverride::default(),
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<(
            &ambition_characters::actor::CharacterForm,
            &ae::AbilityBase,
            &ae::BodyAbilities,
        )>();
        let (worn, base, effective) = q.iter(world).next().expect("the NPC was built");
        assert_eq!(worn.id(), "npc_busy_beaver");
        assert_eq!(
            (base.abilities, effective.abilities),
            (run_jump, run_jump),
            "a prepared character with no body blueprint spawned without the \
             abilities it authored; possessed, it could not run or jump"
        );
    }

    /// Initial orientation is carried by the authored occurrence and lands on the authoritative
    /// body before its first controller tick.
    #[test]
    fn a_placement_sets_initial_body_facing_on_the_construction_frame() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(
                "medium_striker".to_string(),
            ),
            "npc_busy_beaver",
        );
        spec.facing = ambition_platformer2d_world::rooms::SpawnFacing::Left;
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "EnemySpawn-facing",
            "Left-facing beaver",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            spec,
        );

        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(prepared_complete());
        app.add_systems(
            Update,
            move |mut commands: Commands,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    &Default::default(),
                    &authored,
                    &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<&ambition_platformer2d_core::body_clusters::BodyKinematics>();
        let body = q
            .iter(world)
            .next()
            .expect("the authored enemy was not constructed");
        assert!(
            body.facing < 0.0,
            "Left placement facing did not reach BodyKinematics on construction: {}",
            body.facing
        );
    }

    /// THE SAME BODY, TWO PLACEMENTS, TWO DRIVERS.
    ///
    /// Two terms, both observed: the placement's policy REACHES the body's
    /// tuning, and a placement that names nothing keeps the character's own — so
    /// this cannot pass by both answers happening to agree.
    #[test]
    fn a_placement_may_name_the_policy_that_drives_this_body() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let profiles = policy_registry();
        let unplaced = spawn_with_placement_policy(&sprite_content, None, &profiles);
        let guarding = spawn_with_placement_policy(&sprite_content, Some("door_guard"), &profiles);
        assert!(
            (unplaced - 77.0 * 0.5).abs() < 0.01,
            "a placement that names no policy keeps the character's own, whose \
             patrol effort is the 0.5 default: {unplaced}"
        );
        assert!(
            (guarding - 77.0 * 0.1).abs() < 0.01,
            "the PLACEMENT's policy did not reach the body — it patrols at the \
             character's pace instead of the door guard's: {guarding}"
        );
    }

    /// A placement that names a policy nobody published is a REFUSAL.
    ///
    /// the same contract `CharacterDefinition::autonomous_policy`
    /// carries, one authority over: an explicit reference that misses must never
    /// read as silence, or the level says "guard this door" and the body
    /// patrols, with everything green.
    #[test]
    #[should_panic(expected = "is not published")]
    fn a_placement_naming_an_unpublished_policy_is_refused() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let profiles = policy_registry();
        let _ = spawn_with_placement_policy(&sprite_content, Some("no_such_policy"), &profiles);
    }

    /// One published policy: a door guard that barely ambles.
    fn policy_registry() -> ambition_characters::actor::character_catalog::BrainProfileRegistry {
        use ambition_characters::actor::character_catalog::CharacterCatalog;
        // NAMESPACED, because assembly namespaces every fragment key — a
        // fixture keying the bare local name models a catalog that cannot exist.
        const CATALOG: &str = r#"(
            autonomous_profiles: {
                "test::door_guard": (
                    template: MeleeBrute,
                    aggro_radius: 120.0,
                    attack_range: 40.0,
                    patrol_effort: 0.1,
                ),
            },
            brain_presets: {},
            action_set_presets: {},
            characters: {},
        )"#;
        ambition_characters::actor::character_catalog::BrainProfileRegistry::from_catalog_for_test(
            // The provider these fixtures' own characters name.
            "test",
            &CharacterCatalog::from_data(
                ambition_characters::actor::character_catalog::parse_catalog(CATALOG),
            ),
        )
    }

    /// Spawn the complete character with an optional placement-authored policy,
    /// and report the patrol speed its driver lowers to: the policy's effort
    /// against the body's top speed.
    fn spawn_with_placement_policy(sprite_content: &ambition_sprite_sheet::SpriteContent,
        policy: Option<&'static str>,
        profiles: &ambition_characters::actor::character_catalog::BrainProfileRegistry,
    ) -> f32 {
        let mut spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(
                "medium_striker".to_string(),
            ),
            "npc_busy_beaver",
        );
        spec.brain_profile = policy.map(ambition_entity_catalog::BrainProfileRef::new);
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "EnemySpawn-1",
            "Some Room Enemy",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            spec,
        );
        let profiles = profiles.clone();

        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(prepared_complete());
        app.add_systems(
            Update,
            { let sprite_content = sprite_content.clone(); move |mut commands: Commands,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    &profiles,
                    &authored,
                    &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            } },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<(&ActorConfig, &ambition_combat::actor_tuning::ActorPolicy)>();
        let (config, policy) = q.iter(world).next().expect("one enemy body");
        policy.0.patrol_speed(config.tuning.max_run_speed)
    }

    fn prepared() -> ambition_characters::prepared::PreparedCharacterRegistry {
        let mut definition = ambition_characters::actor::definition::CharacterDefinition::new(
            "npc_busy_beaver",
            "Busy Beaver",
            "test",
        );
        definition.vitals.max_health = Some(9);
        let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        );
        let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
        registry.insert_prepared(finalized.prepared);
        registry
    }

    /// A character COMPLETE enough to build a body from: it states how fast it
    /// runs, which is the discriminator `is_complete_body` uses.
    fn prepared_complete() -> ambition_characters::prepared::PreparedCharacterRegistry {
        let mut definition = ambition_characters::actor::definition::CharacterDefinition::new(
            "npc_busy_beaver",
            "Busy Beaver",
            "test",
        )
        .with_locomotion(ambition_characters::actor::CharacterLocomotion {
            run_speed: 77.0,
            move_style: ambition_characters::brain::MoveStyleSpec::Walk,
            ..Default::default()
        })
        .with_contact_damage(ambition_characters::actor::ContactDamage {
            strength: 0.25,
            amount: 3,
            ..Default::default()
        });
        definition.vitals.max_health = Some(9);
        let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        );
        let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
        registry.insert_prepared(finalized.prepared);
        registry
    }

    /// A CHARACTER-FIRST BODY CARRIES THE WEAPON ITS CHARACTER HOLDS.
    ///
    /// the spawn plan resolves a held item from `enemy.spec`, and a
    /// character-first seed's spec is INERT — so a migrated raider spawned
    /// empty-handed and dropped nothing when it died, which is most of what a
    /// raider is. This is the gap between `pirate_shark_rider` being authorable
    /// and being migratable (its row's `held_item: Some("gun_sword")`).
    ///
    /// the control is the same character with no weapon authored: a body that
    /// holds nothing must carry no `HeldItem` at all, or "authored nothing" and
    /// "authored a weapon" would be the same state.
    #[test]
    fn a_built_body_holds_the_weapon_its_character_authors() {
        assert_eq!(
            spawn_held_item(Some("gun_sword")).as_deref(),
            Some("gun_sword"),
            "the character's weapon did not reach the body"
        );
        assert_eq!(
            spawn_held_item(None),
            None,
            "a character that authors no weapon must hold nothing"
        );
    }

    /// A ROOM'S CHARGER CAN CHARGE. A character that fires through the charge
    /// path has derived moves that leave the ranged press to it, so a room body
    /// built with that kit and without the charge capability holds a ranged
    /// button that does nothing. The control authors no charge and gets none.
    #[test]
    fn a_built_charger_can_charge_and_a_verb_body_cannot() {
        let charges = |execution| {
            let mut app = spawn_raider(&ambition_sprite_sheet::test_support::shared_sprites(), |definition| definition.with_ranged_execution(execution));
            let world = app.world_mut();
            let mut q = world.query_filtered::<(
                bevy::prelude::Has<ambition_characters::brain::ChargesProjectiles>,
                bevy::prelude::Has<ambition_projectiles::PlayerProjectileState>,
            ), bevy::prelude::With<ambition_characters::actor::CharacterForm>>();
            q.single(world).expect("the placement built one body")
        };
        assert_eq!(
            charges(ambition_characters::brain::RangedExecution::ChargedProjectile),
            (true, true),
            "(ChargesProjectiles, PlayerProjectileState) on a charger"
        );
        assert_eq!(
            charges(ambition_characters::brain::RangedExecution::MovesetVerb),
            (false, false),
            "(ChargesProjectiles, PlayerProjectileState) on a verb body"
        );
    }

    /// The held-item id on the body a complete character builds, if any.
    fn spawn_held_item(item: Option<&'static str>) -> Option<String> {
        let mut app = spawn_raider(&ambition_sprite_sheet::test_support::shared_sprites(), |definition| match item {
            Some(item) => definition.with_held_item(item),
            None => definition,
        });
        let world = app.world_mut();
        let mut q = world.query::<&ambition_combat::held_items::HeldItem>();
        q.iter(world).next().map(|held| held.spec.id.clone())
    }

    /// Build one complete raider character from a room placement.
    fn spawn_raider(sprite_content: &ambition_sprite_sheet::SpriteContent,
        author: impl FnOnce(
            ambition_characters::actor::definition::CharacterDefinition,
        ) -> ambition_characters::actor::definition::CharacterDefinition,
    ) -> App {
        let definition = ambition_characters::actor::definition::CharacterDefinition::new(
            "npc_raider",
            "Cove Raider",
            "test",
        )
        .with_locomotion(ambition_characters::actor::CharacterLocomotion {
            run_speed: 230.0,
            move_style: ambition_characters::brain::MoveStyleSpec::Walk,
            ..Default::default()
        });
        let mut definition = author(definition);
        definition.vitals.max_health = Some(4);
        let finalized = ambition_characters::prepared::prepare_and_finalize_for_test(
            definition,
            &ambition_characters::prepared::CharacterBindings::default(),
        );
        let mut registry = ambition_characters::prepared::PreparedCharacterRegistry::default();
        registry.insert_prepared(finalized.prepared);

        let spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(
                "medium_striker".to_string(),
            ),
            "npc_raider",
        );
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "EnemySpawn-1",
            "Cove Raider",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            spec,
        );

        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(registry);
        app.add_systems(
            Update,
            { let sprite_content = sprite_content.clone(); move |mut commands: Commands,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    // These fixtures author no placement-side policy, so an
                    // empty registry is the state they model.
                    &Default::default(),
                    &authored,
                    &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            } },
        );
        app.update();
        app
    }

    /// A complete character is built from its definition rather than patched
    /// onto an archetype body. The assertions distinguish archetype-owned facts
    /// from values authored only by the character definition.
    #[test]
    fn a_complete_character_is_built_from_itself_rather_than_from_an_archetype() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let (max, speed, contact) = spawn_with(&sprite_content, prepared_complete(), "npc_busy_beaver");
        assert_eq!(max, 9, "the character's pool");
        assert_eq!(
            speed, 77.0,
            "the body runs at the archetype's speed, so it was built from the \
             archetype and the character was merely patched over it"
        );
        assert_eq!(
            contact, 3,
            "the character's contact damage did not reach the body"
        );

        // That road is the body-assist seam, which is gone: every registered character can
        // build its own body, so the state that control modelled cannot occur.
    }

    /// A SPAWN NOTHING CAN BUILD IS REFUSED, LOUDLY.
    ///
    /// authored `character_id = IronMary` must never silently produce a
    /// shark-rider body because Iron Mary was accidentally omitted from some
    /// registration list."*
    ///
    /// the condition WAS "nothing can build it", and is now simply "it cannot be built"
    /// (AC6). The distinction existed because a demo that BORROWS another provider's character
    /// could legitimately run without it, falling back to a roster row that still described the
    /// body — Mary-O's plane swarms were the case.
    ///
    /// What this keeps is the assertion that the enemy road itself does not quietly build something
    /// — a caller reaching it unplanned must still fail loudly.
    #[test]
    #[should_panic(expected = "which this composition has not registered")]
    fn a_spawn_naming_nothing_buildable_is_refused() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        // A character nobody registered: the body would be a generic
        // `combatant` wearing Iron Mary's name.
        //
        // the registry is NON-EMPTY here on purpose — an empty one is the
        // shape a host with no cast has, and this asserts the content rule
        // rather than that shape.
        spawn_with_prepared_and_brain(&sprite_content, prepared(), "iron_mary", "no_such_archetype");
    }
    // It asserted that a composition publishing no characters still built SOMETHING, because
    // refusing *"would take down the multi-game shell over a registry that publishes no
    // characters"*. Every composition in the repository publishes one now; a body with nothing
    // to build it from is a construction error in all of them, which is what makes the road
    // deletable rather than merely unused.

    /// A PLACEMENT DECIDES WHEN ITS BODY COMES BACK.
    ///
    /// ADR 0022's rule, finally authorable where it belongs. Respawn is the
    /// one fact in an enemy archetype row that is neither the character's nor
    /// the controller's — the same creature is a permanent casualty in a story
    /// room and a repopulating trash mob in a corridor — and it lived on the row
    /// only because a placement had no field for it.
    ///
    /// the reason it became urgent: a MIGRATED character has no row, so its
    /// respawn arrived through the `combatant` fallback. That worked by luck.
    #[test]
    fn a_placement_authors_its_own_respawn_and_outranks_the_default() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_entity_catalog::placements::RespawnPolicy;

        // the two answers must DIFFER, or neither assertion can tell "the
        // placement was read" from "the default stood". The unauthored answer
        // is `UNDESCRIBED_BODY_RESPAWN` — the engine's stated policy for a body
        // nobody described — so the placement asks for the opposite.
        let authored = spawn_respawn(&sprite_content, Some(RespawnPolicy::DeadStaysDead));
        assert_eq!(
            authored,
            RespawnPolicy::DeadStaysDead,
            "the placement's policy did not reach the body"
        );
        let unauthored = spawn_respawn(&sprite_content, None);
        assert_eq!(
            unauthored,
            ambition_platformer2d_actor_spawn::UNDESCRIBED_BODY_RESPAWN,
            "a placement that says nothing must take the engine's stated answer \
             for an undescribed body — it used to inherit whatever archetype row \
             its brain key happened to name (AC6)"
        );
    }

    /// Passive wildlife must seed the same peaceful standing that the
    /// placement authors, not just disable contact damage in its tuning.
    #[test]
    fn a_peaceful_placement_without_a_provoked_policy_starts_passive() {
        use ambition_combat::components::{ActorAggression, ActorDisposition};
        use ambition_entity_catalog::placements::SpawnDisposition;
        for (authored_disposition, standing, aggression) in [
            (SpawnDisposition::Peaceful, ActorDisposition::Peaceful, ActorAggression::passive()),
            (SpawnDisposition::Hostile, ActorDisposition::Hostile, ActorAggression::hostile()),
        ] {
            let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
            let mut spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                ambition_entity_catalog::placements::CharacterBrain::Custom("medium_striker".to_string()),
                "npc_busy_beaver",
            );
            spec.disposition = Some(authored_disposition);
            let authored = ambition_platformer2d_world::rooms::Authored::new(
                "EnemySpawn-standing", "Beaver",
                ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)), spec,
            );
            let mut app = App::new();
            app.insert_resource(crate::construction::fixtures::catalog());
            let prepared = prepared_complete();
            assert!(ambition_platformer2d_actor_spawn::brain_builders::authored_provoked_policy(&prepared, "npc_busy_beaver").is_none());
            app.insert_resource(prepared);
            app.add_systems(Update, move |mut commands: Commands,
                prepared: bevy::prelude::Res<ambition_characters::prepared::PreparedCharacterRegistry>| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands, SessionSpawnScope::UNSCOPED, root,
                    ),
                    &Default::default(), &prepared, ambition_characters::held_items::test_held_items(), &Default::default(), &authored, &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            });
            app.update();
            let world = app.world_mut();
            let mut q = world.query::<(&ActorDisposition, &ActorAggression, &ActorConfig)>();
            let (actual, policy, config) = q.single(world).expect("one constructed body");
            assert_eq!(*actual, standing);
            assert_eq!(*policy, aggression);
            assert_eq!(config.tuning.is_hostile, authored_disposition.is_hostile());
        }
    }

    /// A placement's `reward` is what its body leaves, and one that authors
    /// none carries no drops of its own.
    #[test]
    fn a_placed_enemy_carries_its_authored_reward() {
        use ambition_combat::components::DefeatDrops;
        use ambition_platformer2d_world::rooms::PickupKind;
        let drops = |reward: Option<PickupKind>| {
            let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
            let mut spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
                ambition_entity_catalog::placements::CharacterBrain::Custom("medium_striker".to_string()),
                "npc_busy_beaver",
            );
            spec.reward = reward;
            let authored = ambition_platformer2d_world::rooms::Authored::new(
                "EnemySpawn-rich", "Beaver",
                ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)), spec,
            );
            let mut app = App::new();
            app.insert_resource(crate::construction::fixtures::catalog());
            app.insert_resource(prepared_complete());
            app.add_systems(Update, move |mut commands: Commands,
                prepared: bevy::prelude::Res<ambition_characters::prepared::PreparedCharacterRegistry>| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands, SessionSpawnScope::UNSCOPED, root,
                    ),
                    &Default::default(), &prepared, ambition_characters::held_items::test_held_items(), &Default::default(), &authored, &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            });
            app.update();
            let world = app.world_mut();
            let mut q = world.query_filtered::<Option<&DefeatDrops>, bevy::prelude::With<ActorConfig>>();
            q.single(world).expect("one constructed body").cloned()
        };
        let base = || DefeatDrops { source: "EnemySpawn-rich".into(), ..Default::default() };
        assert_eq!(drops(None), None);
        assert_eq!(drops(Some(PickupKind::Item { item_id: "shuriken".into() })),
            Some(DefeatDrops { ability: Some("shuriken".into()), ..base() }));
        assert_eq!(drops(Some(PickupKind::Currency { amount: 50 })), Some(DefeatDrops { coins: 50, ..base() }));
        assert_eq!(drops(Some(PickupKind::Health { amount: 2 })), Some(DefeatDrops { heal: 2, ..base() }));
    }

    /// Spawn one enemy and report the respawn policy its body ended up with.
    fn spawn_respawn(sprite_content: &ambition_sprite_sheet::SpriteContent,
        respawn: Option<ambition_entity_catalog::placements::RespawnPolicy>,
    ) -> ambition_entity_catalog::placements::RespawnPolicy {
        let mut spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(
                "medium_striker".to_string(),
            ),
            "npc_busy_beaver",
        );
        spec.respawn = respawn;
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "EnemySpawn-1",
            "Some Room Enemy",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            spec,
        );

        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        // The character must be able to BUILD a body: respawn is a placement
        // fact, and reading it requires a body to write it onto.
        app.insert_resource(prepared_complete());
        app.add_systems(
            Update,
            { let sprite_content = sprite_content.clone(); move |mut commands: Commands,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    // These fixtures author no placement-side policy, so an
                    // empty registry is the state they model.
                    &Default::default(),
                    &authored,
                    &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            } },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<&ActorConfig>();
        q.iter(world).next().expect("one enemy body").tuning.respawn
    }

    /// The two roads, sharing one harness: `(max health, run speed, contact damage)`.
    fn spawn_with(sprite_content: &ambition_sprite_sheet::SpriteContent,
        prepared: ambition_characters::prepared::PreparedCharacterRegistry,
        character_id: &'static str,
    ) -> (i32, f32, i32) {
        spawn_with_prepared_and_brain(&sprite_content, prepared, character_id, "medium_striker")
    }

    fn spawn_with_prepared_and_brain(sprite_content: &ambition_sprite_sheet::SpriteContent,
        prepared: ambition_characters::prepared::PreparedCharacterRegistry,
        // was `Option`, and both callers always passed `Some`. The placement
        // type requires a character now, so the axis this could vary no longer
        // exists.
        character_id: &'static str,
        brain_key: &'static str,
    ) -> (i32, f32, i32) {
        let spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(brain_key.to_string()),
            character_id,
        );
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "EnemySpawn-1",
            "Some Room Enemy",
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            spec,
        );

        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(prepared);
        app.add_systems(
            Update,
            { let sprite_content = sprite_content.clone(); move |mut commands: Commands,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    // These fixtures author no placement-side policy, so an
                    // empty registry is the state they model.
                    &Default::default(),
                    &authored,
                    &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            } },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<(&BodyHealth, &ActorConfig)>();
        let (health, config) = q.iter(world).next().expect("one enemy body");
        (
            health.health.max,
            config.tuning.max_run_speed,
            config.tuning.damage_amount,
        )
    }

    fn spawn(sprite_content: &ambition_sprite_sheet::SpriteContent, name: &'static str, character_id: &'static str) -> (i32, Option<String>) {
        let spec = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(
            ambition_entity_catalog::placements::CharacterBrain::Custom(
                "medium_striker".to_string(),
            ),
            character_id,
        );
        let authored = ambition_platformer2d_world::rooms::Authored::new(
            "EnemySpawn-1",
            name,
            ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(20.0, 30.0)),
            spec,
        );

        let mut app = App::new();
        app.insert_resource(crate::construction::fixtures::catalog());
        app.insert_resource(prepared_complete());
        app.add_systems(
            Update,
            { let sprite_content = sprite_content.clone(); move |mut commands: Commands,
                  prepared: bevy::prelude::Res<
                ambition_characters::prepared::PreparedCharacterRegistry,
            >| {
                let root = commands.spawn_empty().id();
                ambition_platformer2d_actor_spawn::spawn_enemy_with_faction_into(&sprite_content,
                    &mut ambition_platformer2d_shared_tangle::construction::RootScope::new(
                        &mut commands,
                        SessionSpawnScope::UNSCOPED,
                        root,
                    ),
                    &Default::default(),
                    &prepared,
                    ambition_characters::held_items::test_held_items(),
                    // These fixtures author no placement-side policy, so an
                    // empty registry is the state they model.
                    &Default::default(),
                    &authored,
                    &[],
                    ambition_characters::actor::ActorFaction::Enemy,
                    ambition_platformer2d_actor_spawn::RecordedFate::AsAuthored,
                );
            } },
        );
        app.update();

        let world = app.world_mut();
        let mut q = world.query::<(
            &BodyHealth,
            Option<&ambition_characters::actor::CharacterForm>,
        )>();
        let (health, worn) = q.iter(world).next().expect("one enemy body");
        (health.health.max, worn.map(|worn| worn.id().to_string()))
    }

    #[test]
    fn a_spawn_that_names_a_registered_character_takes_its_health() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        // The display name is deliberately NOT the character's, so the only
        // route to 9 HP is the authored id.
        //
        // the fixture registers a body-COMPLETE character now (AC5): the
        // health arrives because the body is BUILT from the definition, not
        // because a patch corrected an archetype's. That is what production does
        // — every registered character can build its own body — and a fixture
        // modelling the vanished middle state would pin a road that no longer
        // exists.
        let (max, sprite) = spawn(&sprite_content, "Some Room Enemy", "npc_busy_beaver");
        assert_eq!(
            max, 9,
            "the character authored 9 and it must outrank the archetype's 3"
        );
        assert_eq!(sprite.as_deref(), Some("npc_busy_beaver"));
    }
    // It spawned a placement whose DISPLAY NAME matched a catalog character and asserted the
    // body kept the archetype's 3 HP rather than the character's 9, because gameplay identity
    // must not be inferred from presentation identity. A body is built from
    // `gameplay_character_id()` — the placement's `character_id` and nothing else — and a
    // placement that names none has no second road to be built on, so the display name cannot
    // supply one.
}

/// The developer population cap is spent at PLAN time — D33's third read,
/// inverted, and then moved one step earlier. A capped construction context
/// plans the first n NPC placements and no others: a refused NPC has no plan
/// row and no authoritative id (it used to get a root and an id and be refused
/// by its lowering). Furniture never counts. A second plan of the same room
/// starts with a full quota. Red with the cap not threaded (`for_room_
/// construction` dropping it: every plan carries all four).
#[test]
fn the_population_cap_is_spent_at_plan_time_and_each_plan_gets_its_own_quota() {
    use ambition_characters::actor::AuthoredPopulationCap;
    use ambition_entity_catalog::placements::{
        InteractableSpec, InteractionKindSpec, PlacementKind, PlacementSchema,
    };
    use ambition_platformer2d_construction::placements::{LoweringCtx, PlacementLoweringRegistry};
    use ambition_platformer2d_core::Vec2;
    use ambition_platformer2d_world::placements::PlacementRecord;

    // Planning needs an interpreter per kind; lowering never runs here.
    fn inert(_record: &PlacementRecord, _ctx: &mut LoweringCtx<'_, '_, '_>) {}
    let mut registry = PlacementLoweringRegistry::default();
    registry
        .try_register(PlacementKind::Interactable, "test", "spawn_test", "interactable.v1", inert,
        )
        .unwrap();
    let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "capped_room",
        ae::World::new("capped_room", Vec2::splat(1000.0), Vec2::ZERO, Vec::new()),
    );
    // A door first, so furniture is seen not to count against the cap.
    room.placements.push(PlacementRecord::new(
        "door",
        PlacementSchema::Interactable(InteractableSpec::new(
            "Door",
            InteractionKindSpec::Door { target: None },
        )),
        ae::Aabb::new(Vec2::new(-20.0, 0.0), Vec2::splat(4.0)),
    ));
    for index in 0..4 {
        room.placements.push(PlacementRecord::new(
            format!("npc_{index}"),
            PlacementSchema::Interactable(InteractableSpec::new(
                format!("NPC {index}"),
                InteractionKindSpec::Npc {
                    character_id: Some("goblin".into()),
                    dialogue_id: None,
                    patrol_radius: 0.0,
                    patrol_path_id: None,
                    brain_override: None,
                },
            )),
            ae::Aabb::new(Vec2::new(index as f32 * 10.0, 0.0), Vec2::splat(4.0)),
        ));
    }
    let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::empty();
    let boss_catalog = ambition_boss_encounter::test_boss_catalog();
    let recipes = ambition_platformer2d_construction::engine_construction_registry();

    // ⛔⛤ **THE CAP IS THE GENERATION'S, NOT A PARAMETER — CHANGED 2026-09-13.**
    // This fixture used to hand the room constructor a loose
    // `Option<&AuthoredPopulationCap>`, which is exactly the shape the review
    // found in production: an identity fingerprinted over one value and a
    // construction reading another. Building the generation that OWNS the cap is
    // the same experiment through the road production now takes.
    let planned_under = |cap: AuthoredPopulationCap| -> Vec<String> {
        let generation = ambition_platformer2d_construction::mechanics::SessionMechanics {
            population_cap: cap,
            ..Default::default()
        };
        let plan = RoomFeatureConstructionPlan::prepare(
            &room,
            &registry,
            &Default::default(),
            Some(boss_catalog),
            crate::construction::ActorConstructionContext::for_live_room_construction(
                &recipes,
                &catalog,
                &ambition_platformer2d_construction::mechanics::GenerationMechanics::of(
                    &generation,
                    &ambition_characters::prepared::ActiveSessionCast(None),
                    None,
                ),
                // This fixture activates no content, so `content_unstated` is
                // its honest answer for the one binding an ordinary road states.
                ambition_platformer2d_shared_tangle::construction::ContentBinding::content_unstated(
                    Default::default(),
                ),
                None,
                None,
            ),
        )
        .expect("the room prepares");
        // A door plans no row (inert furniture), so the id set is the NPCs
        // alone — which is also why a door ahead of them proves it did not
        // spend the quota.
        plan.expected_authoritative_ids()
            .iter()
            .filter(|id| id.starts_with("placement:npc_"))
            .cloned()
            .collect()
    };

    assert_eq!(
        planned_under(AuthoredPopulationCap::UNCAPPED),
        vec![
            "placement:npc_0",
            "placement:npc_1",
            "placement:npc_2",
            "placement:npc_3"
        ],
        "an UNCAPPED generation plans every NPC"
    );
    let two = AuthoredPopulationCap::capped_at(2);
    assert_eq!(
        planned_under(two),
        vec!["placement:npc_0", "placement:npc_1"],
        "a cap of two plans the FIRST two NPCs (the door ahead of them did not count); the \
         refused two have no row and no authoritative id"
    );
    assert_eq!(
        planned_under(two),
        vec!["placement:npc_0", "placement:npc_1"],
        "a SECOND plan of the same room under the same cap starts with a full quota"
    );
}
