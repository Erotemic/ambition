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

/// The game's content: one tuning file for the pulse, stated in its pack.
static PULSE_PACK: ambition_platformer2d::content::EmbeddedPack =
    ambition_platformer2d::content::EmbeddedPack::new(
        r#"(id: "game_with_pulse", version: "1.0.0", namespace: "game_with_pulse", requires: [],
            sources: [(path: "pulse.ron", schema: "pulse_profile", version: 1)])"#,
        &[(
            "pulse.ron",
            r#"(profiles: [(name: "heavy", radius: 180.0, force: 800.0, cooldown_ticks: 60)])"#,
        )],
    );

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
            .content_pack(&PULSE_PACK)
            // behaviour, the verb it answers, the rows a rewind restores and
            // the schema its tuning is read under, all declared by the capability
            .content_domain(capability_demo::PulsePlugin::default());
    }
}

/// All FOUR contributions arrive from one module, and the composition
/// SUCCEEDS. The module names only the domain: its verb and its rollback rows come with it.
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

/// The content half: the game ships a tuning file and mounts the capability.
/// The composition admits the file under the capability's schema and the
/// capability runs the authored profile. The game registers no schema and
/// carries no lowered value.
#[test]
fn the_capability_runs_the_profile_the_game_authored() {
    let mut app = App::new();
    PlatformerApp::headless()
        .mount(GameWithPulse)
        .install_into(&mut app)
        .expect("a game whose pack states pulse profiles composes");

    let active = app
        .world()
        .resource::<capability_demo::PulseProfiles>()
        .active();
    assert_eq!(
        (active.name.as_str(), active.radius, active.force, active.cooldown_ticks),
        ("heavy", 180.0, 800.0, 60),
        "the pulse runs the authored profile, not the built-in default"
    );
}
