//! The capability, mounted by a real composition through the public SDK.
//!
//! The unit tests prove each contribution in isolation: a schema the compiler
//! accepts, an action the registry holds, rollback rows the capability declares,
//! facts the log records. What none of them shows is the thing an author
//! actually does — write ONE module that mounts the capability and declares
//! what it brings, and have the composition install all of it.
//!
//! `ambition_platformer2d` is a DEV-dependency. A mechanic must not depend on the
//! facade that mounts it; the capability's real closure is still EIGHT
//! foundation crates. This file is the consumer, not the capability.

use ambition_platformer2d::app::{GameModule, ModuleDraft, ModuleManifest, PlatformerApp};
use ambition_platformer2d::participant::{InstalledActions, SemanticActionId, GAMEPLAY_CONTEXT};
use bevy::prelude::*;

/// One character, so the composition has somebody to start as.
///
/// a `playable(..)` whose starting character names nobody is refused with
/// *"the host would prepare NOTHING and wait forever"* — which is the assembly
/// check doing its job and is why this constant exists rather than an empty
/// roster and a hopeful string.
const ROSTER: &str = r#"(
    brain_presets: { "still": StandStill },
    action_set_presets: {
        "walk_only": (
            move_style: Walk,
            melee: None,
            ranged: None,
            special: None,
        ),
    },
    characters: {
        "pulse_walker": (
            display_name: "Walker",
            manifest: "minimal_walker_spritesheet.ron",
            tier: MainHall,
            body_kind: Standard,
            composition: None,
            default_brain: "still",
            default_action_set: "walk_only",
            tags: ["player"],
        ),
    },
)"#;

/// A room to stand in, so the module below is a GAME rather than a fragment.
fn a_room_to_stand_in() -> ambition_platformer2d::world::rooms::RoomSpec {
    use ambition_platformer2d::world::prelude::*;
    let size = Vec2::new(640.0, 360.0);
    let floor_top = 320.0;
    let world = AuthoredWorld::new(
        "Pulse Room",
        size,
        Vec2::new(64.0, floor_top - 64.0),
        // `Block::solid(name, MIN, size)` takes a MIN CORNER, not a centre —
        // the reference fixture shipped a centre here for months and its walker
        // fell through the floor forever while the host reported Running.
        vec![Block::solid(
            "floor",
            Vec2::new(0.0, floor_top),
            Vec2::new(size.x, 40.0),
        )],
    );
    RoomSpec::new("pulse_room", world)
}

/// A game that wants the pulse. This is the whole integration an author writes.
struct GameWithPulse;

impl GameModule for GameWithPulse {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::new("game_with_pulse")
    }

    fn define(&self, module: &mut ModuleDraft) {
        module
            .experience("game_with_pulse")
            .launcher_route("home")
            .gameplay_route("game_with_pulse/play")
            .characters(ROSTER)
            .no_audio()
            .playable(
                "Game With Pulse",
                "A room and a shockwave",
                "pulse_walker",
                "pulse_room",
                vec![a_room_to_stand_in()],
            );
        module
            // behaviour, and the rows a rewind restores, which the capability
            // declares
            .domain(capability_demo::PulsePlugin::default())
            // + the semantic action it contributes
            .actions(&[capability_demo::PULSE_ACTION]);
    }
}

/// All FOUR contributions arrive from one module, and the composition
/// SUCCEEDS. The module names no rollback row: the domain declares its own.
#[test]
fn one_module_mounts_the_capability_and_the_composition_installs_everything() {
    let mut app = App::new();
    let outcome = PlatformerApp::headless()
        .rollback(2)
        .mount(GameWithPulse)
        .install_into(&mut app);

    assert!(
        outcome.is_ok(),
        "a rollback-enabled game that mounts the capability as a domain must \
         compose: {outcome:?}"
    );

    // The ACTION reached the composition's vocabulary, beside the engine's.
    let actions = app
        .world()
        .get_resource::<InstalledActions>()
        .expect("the composition builds an action registry");
    assert_eq!(
        actions.get(SemanticActionId("pulse")).map(|d| d.capability),
        Some(capability_demo::PULSE_CAPABILITY),
        "the capability's action is in the game's vocabulary"
    );
    assert!(
        actions
            .for_context(GAMEPLAY_CONTEXT)
            .any(|d| d.id.0 == "jump"),
        "and the engine's own is there unasked, so one query answers both"
    );

    // The BEHAVIOUR is installed: the plugin's own resources exist.
    assert!(
        app.world()
            .get_resource::<capability_demo::PulseProfiles>()
            .is_some(),
        "the mechanic's tuning resource is present, so `capability(..)` ran"
    );

    // And the ROLLBACK rows are registered under the capability's owner.
    let registry = app
        .world()
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("a rollback composition builds a registry");
    let mut rows: Vec<&str> = registry
        .descriptors()
        .filter(|row| row.owner == capability_demo::PULSE_CAPABILITY)
        .map(|row| row.name.as_str())
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        [capability_demo::BODY_ROLLBACK_STATE, capability_demo::ROLLBACK_STATE],
        "a rewind restores the cooldown and the push"
    );
}

/// The content half, through the facade a game actually uses.
///
/// The capability offers a schema; the game adds it to the engine's registry and
/// validates its own authored file. No `ambition_content_pack` import here —
/// only `ambition_platformer2d::content`.
#[test]
fn a_game_validates_the_capabilitys_authored_content_through_the_facade() {
    use ambition_platformer2d::content::{
        compile, engine_schemas, AssetsUnchecked, ContentPackDraft, ContentPackManifest,
        ModuleNamespace, PackId, PackVersion, SchemaId, SchemaVersion, SourceDeclaration,
    };

    let root = std::env::temp_dir().join("capability_demo_sdk/pack");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("temp pack");
    std::fs::write(
        root.join("pulse.ron"),
        r#"(profiles: [(name: "heavy", radius: 180.0, force: 800.0, cooldown_ticks: 60)])"#,
    )
    .expect("write");

    let mut registry = engine_schemas();
    registry
        .register(capability_demo::pulse_schema())
        .expect("the capability's schema is new to the engine's registry");

    let draft = ContentPackDraft::read_manifest(
        root,
        ContentPackManifest {
            id: PackId("game_with_pulse".into()),
            version: PackVersion("1.0.0".into()),
            namespace: ModuleNamespace("game_with_pulse".into()),
            requires: Vec::new(),
            libraries: Vec::new(),
            sources: vec![SourceDeclaration {
                library: None,
                path: "pulse.ron".into(),
                schema: SchemaId::new(capability_demo::PULSE_SCHEMA),
                version: SchemaVersion(1),
            }],
        },
    )
    .expect("draft reads");

    let pack = compile(&draft, &registry, &AssetsUnchecked).expect("the game's tuning compiles");
    let profiles = pack
        .lowered::<Vec<capability_demo::PulseProfile>>(&SchemaId::new(
            capability_demo::PULSE_SCHEMA,
        ))
        .expect("a Runtime schema lowers what the game will run");
    assert_eq!(profiles[0].name, "heavy");
    assert_eq!(profiles[0].radius, 180.0);
}
