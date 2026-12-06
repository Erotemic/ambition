//! Named supported engine profiles: capability contracts, not plugin lists.
//!
//! ⭐ **A PROFILE IS A PROMISE ABOUT WHAT IS ABSENT, AND IT IS ONLY WORTH ANYTHING
//! IF SOMETHING CHECKS IT.** The engine group installs every capability by
//! default. A composition that omits one (`PluginGroupBuilder::disable`) was
//! always possible; what was missing was (1) a NAME for the omission a consumer
//! may rely on, (2) a proof that the engine still steps a real subject without
//! it, and (3) a proof that the omitted capability is not installed by some
//! other road. The probe that produced this list found three couplings that
//! made a promised omission fail on its first tick (the durable-room ledger
//! installed by held-use, a kernel system nested in a set only held-use
//! configured, the conversation UI bridge added from inside another plugin's
//! `build`, where `disable` cannot see it); those are repaired, and the ones
//! that cannot be (`dev_tools_sim`, the bag resource) are NOT in this list.
//!
//! ⚠ **WHAT A PROFILE DOES NOT CLAIM.** It claims what is not INSTALLED
//! (plugins, and a resource each capability owns). It does not claim a crate is
//! absent from the build: the engine crates behind these capabilities are
//! unconditional dependencies of this crate (`Q106`), so only the facade's
//! feature-gated edges (the renderer, the menu, …) can be absent from a
//! dependency closure. `scripts/checks/check_engine_profiles.py` holds that half.
//!
//! The witnesses live in `ambition_platformer2d_host/tests/supported_profiles.rs`:
//! each profile is built, stepped over a real body, and checked against
//! [`Capability::is_installed`], with a control arm proving the probe can say yes.

use bevy::app::{App, PluginGroupBuilder};
use bevy::prelude::World;

pub use ambition_platformer2d_shared_tangle::capability::Capability;

/// What installs each [`Capability`]: the plugins a composition drops to omit
/// it, and the check that it is not installed by another road.
pub trait CapabilityComposition {
    /// Drop this capability's plugins from the engine group.
    fn omit(self, group: PluginGroupBuilder) -> PluginGroupBuilder;

    /// Whether this capability is installed in `app`: any of its plugins was
    /// added, or a resource only it installs exists. Only a
    /// [`Capability::REMOVABLE`] one is a unit of the engine group; for any
    /// other, this answers for the engine group, which never installs it.
    ///
    /// ⛔ Both halves, because a plugin check alone is satisfied by the road
    /// that was disabled and a resource check alone by a plugin that installs
    /// nothing observable.
    fn is_installed(self, app: &App) -> bool;
}

impl CapabilityComposition for Capability {
    fn omit(self, group: PluginGroupBuilder) -> PluginGroupBuilder {
        match self {
            Capability::Cutscenes => {
                group.disable::<crate::cutscene::CutsceneSchedulePlugin>()
            }
            #[cfg(feature = "dialogue")]
            Capability::Dialogue => group
                .disable::<ambition_dialog::DialogSimStatePlugin>()
                .disable::<ambition_conversation::ConversationPlugin>(),
            // Without the `dialogue` cargo feature the group has neither.
            #[cfg(not(feature = "dialogue"))]
            Capability::Dialogue => group,
            Capability::BossEncounters => group
                .disable::<ambition_boss_encounter::BossEncounterSimulationPlugin>()
                .disable::<ambition_boss_encounter::conditions::BossConditionsPlugin>(),
            Capability::HeldUse => group
                .disable::<ambition_held_items::HeldItemSimulationPlugin>()
                .disable::<ambition_abilities::AbilitySimulationPlugin>(),
            Capability::Inventory => group
                .disable::<ambition_platformer2d_items::pickup::ItemPickupSimulationPlugin>()
                .disable::<ambition_world_items::WorldItemSimulationPlugin>()
                .disable::<ambition_platformer2d_items::conditions::InventoryConditionsPlugin>(),
            // Not a unit of the engine group (not in `Capability::REMOVABLE`):
            // a game crate installs it, so the group has nothing to leave out.
            Capability::FighterSpecials => group,
            // A host of several games leaves portals out when none of its
            // games uses them. Not in `Capability::REMOVABLE`: without the
            // `portal` cargo feature the group has no portal plugin, so a
            // profile witness could not hold it installed.
            #[cfg(feature = "portal")]
            Capability::Portals => group.disable::<crate::portal_schedule::PortalSchedulePlugin>(),
            #[cfg(not(feature = "portal"))]
            Capability::Portals => group,
            // Not a unit either: the mount crate is in every engine group.
            Capability::Mounts => group,
            // Not a unit of this group: the wave encounter domain is selected
            // above it (the facade's engine group adds it under its feature).
            Capability::Encounters => group,
            // Not a unit either: three of the group's schedules register them.
            Capability::Captures => group,
            Capability::Trails => {
                group.disable::<ambition_platformer2d_actor::avatar::trail::PlayerTrailPlugin>()
            }
            // Not a unit either: the world-prep schedule registers the stock
            // systems with the rest of its combat settle.
            Capability::MatchStocks => group,
        }
    }

    fn is_installed(self, app: &App) -> bool {
        let world: &World = app.world();
        match self {
            Capability::Cutscenes => {
                app.is_plugin_added::<crate::cutscene::CutsceneSchedulePlugin>()
                    || world.contains_resource::<ambition_cutscene::ActiveCutscene>()
            }
            #[cfg(feature = "dialogue")]
            Capability::Dialogue => {
                app.is_plugin_added::<ambition_dialog::DialogSimStatePlugin>()
                    || app.is_plugin_added::<ambition_conversation::ConversationPlugin>()
                    || world.contains_resource::<ambition_dialog::DialogState>()
            }
            #[cfg(not(feature = "dialogue"))]
            Capability::Dialogue => false,
            Capability::BossEncounters => {
                app.is_plugin_added::<ambition_boss_encounter::BossEncounterSimulationPlugin>()
                    || app.is_plugin_added::<ambition_boss_encounter::conditions::BossConditionsPlugin>()
                    || world.contains_resource::<ambition_boss_encounter::BossEncounterRegistry>()
            }
            Capability::HeldUse => {
                app.is_plugin_added::<ambition_held_items::HeldItemSimulationPlugin>()
                    || app.is_plugin_added::<ambition_abilities::AbilitySimulationPlugin>()
            }
            Capability::Inventory => {
                app.is_plugin_added::<ambition_platformer2d_items::pickup::ItemPickupSimulationPlugin>()
                    || app.is_plugin_added::<ambition_world_items::WorldItemSimulationPlugin>()
                    || app.is_plugin_added::<ambition_platformer2d_items::conditions::InventoryConditionsPlugin>()
            }
            // The engine group never installs it (see `omit`).
            Capability::FighterSpecials => false,
            Capability::Portals => {
                #[cfg(feature = "portal")]
                return app.is_plugin_added::<crate::portal_schedule::PortalSchedulePlugin>();
                #[cfg(not(feature = "portal"))]
                return false;
            }
            Capability::Mounts => app.is_plugin_added::<ambition_mount::MountPlugin>(),
            // A selected domain, not a member of this group: its plugin
            // declares itself.
            Capability::Encounters => {
                ambition_platformer2d_shared_tangle::capability::InstalledCapabilities::in_app(app, self)
            }
            Capability::Captures => app.is_plugin_added::<crate::CombatSchedulePlugin>(),
            Capability::Trails => {
                app.is_plugin_added::<ambition_platformer2d_actor::avatar::trail::PlayerTrailPlugin>()
                    || world.contains_resource::<ambition_platformer2d_actor::avatar::trail::PlayerTrailEnabled>()
            }
            Capability::MatchStocks => {
                app.is_plugin_added::<crate::WorldPrepSchedulePlugin>()
            }
        }
    }
}

/// What a composition left out never runs, whatever its rooms declare. A
/// system another plugin put in an omitted capability's set (an extension
/// phase, an adapter) is part of what was left out: without this it ran
/// wherever a room declared nothing, with nobody owning its set.
pub struct OmittedCapabilitiesPlugin(pub Vec<Capability>);

impl bevy::app::Plugin for OmittedCapabilitiesPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_shared_tangle::capability::CapabilitySet;
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
        use bevy::ecs::schedule::{IntoScheduleConfigs as _, ScheduleLabel as _};
        let sim = app.sim_schedule();
        for schedule in [
            sim,
            bevy::app::PreUpdate.intern(),
            bevy::app::Update.intern(),
            bevy::app::PostUpdate.intern(),
        ] {
            for capability in &self.0 {
                app.configure_sets(schedule, CapabilitySet(*capability).run_if(|| false));
            }
        }
    }
}

/// Which face the host presents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostFace {
    /// No renderer: tests, tools, RL, trace replay.
    Headless,
    /// The drawing host (`ambition_platformer2d_host` with its `render` feature).
    Windowed,
}

/// A named, supported composition.
///
/// `profile-contract: <name>` markers below are what `scripts/checks/check_engine_profiles.py`
/// reads; a profile with no marker, or a marker with no profile, is red.
#[derive(Clone, Copy, Debug)]
pub struct EngineProfile {
    pub name: &'static str,
    pub summary: &'static str,
    pub face: HostFace,
    /// The capabilities this profile promises are NOT installed.
    pub omits: &'static [Capability],
}

impl EngineProfile {
    /// The content-pack capabilities this profile cannot interpret: pass them
    /// to `ambition_engine_schemas::engine_schemas_without` for the schemas
    /// this profile admits content with, so a pack that needs one is refused
    /// at admission (Q100).
    pub fn omitted_content_capabilities(&self) -> Vec<&'static str> {
        self.omits.iter().filter_map(|capability| capability.content_capability()).collect()
    }
}

// profile-contract: headless-body-world
// profile-contract: windowed-body-world
// profile-contract: combat-without-inventory-boss-dialogue
// profile-contract: collection-without-held-use
// profile-contract: encounters-without-named-bosses
// profile-contract: world-without-cutscenes
// profile-contract: minimal-platformer
// profile-contract: level-platformer
// profile-contract: stage-fighter

/// A body in a world with no renderer and nothing omitted.
pub const HEADLESS_BODY_WORLD: EngineProfile = EngineProfile {
    name: "headless-body-world",
    summary: "a body stepping in a room with no renderer",
    face: HostFace::Headless,
    omits: &[],
};

/// The same, behind the drawing host's wiring.
pub const WINDOWED_BODY_WORLD: EngineProfile = EngineProfile {
    name: "windowed-body-world",
    summary: "a body stepping in a room under the drawing host",
    face: HostFace::Windowed,
    omits: &[],
};

/// A fighting game: bodies, hits and rooms; no bag, no held use, no bosses, no talking.
pub const COMBAT_WITHOUT_INVENTORY_BOSS_DIALOGUE: EngineProfile = EngineProfile {
    name: "combat-without-inventory-boss-dialogue",
    summary: "combat with no collectibles, held items, named bosses or dialogue",
    face: HostFace::Headless,
    omits: &[
        Capability::Inventory,
        Capability::HeldUse,
        Capability::BossEncounters,
        Capability::Dialogue,
    ],
};

/// Pick things up and keep them, but never use one.
pub const COLLECTION_WITHOUT_HELD_USE: EngineProfile = EngineProfile {
    name: "collection-without-held-use",
    summary: "collectibles and the bag, with no held item or wielded ability",
    face: HostFace::Headless,
    omits: &[Capability::HeldUse],
};

/// Generic encounters (waves, gates) with no named boss encounter.
pub const ENCOUNTERS_WITHOUT_NAMED_BOSSES: EngineProfile = EngineProfile {
    name: "encounters-without-named-bosses",
    summary: "generic encounters with no named boss encounter",
    face: HostFace::Headless,
    omits: &[Capability::BossEncounters],
};

/// A world with its people, items and bosses, and no scripted cutscene.
pub const WORLD_WITHOUT_CUTSCENES: EngineProfile = EngineProfile {
    name: "world-without-cutscenes",
    summary: "rooms, people, items and bosses with no scripted cutscene",
    face: HostFace::Headless,
    omits: &[Capability::Cutscenes],
};

/// A body that runs and jumps through rooms, and nothing the engine group can
/// leave out: no cutscenes, dialogue, named bosses, held use or collection.
pub const MINIMAL_PLATFORMER: EngineProfile = EngineProfile {
    name: "minimal-platformer",
    summary: "running and jumping through rooms, with every removable capability left out",
    face: HostFace::Headless,
    omits: &Capability::REMOVABLE,
};

/// A level platformer: coins and power-ups, enemies and a castle's boss as an
/// ordinary body; no one to talk to, no named boss encounter, no held item.
/// Mary-O's and Sanic's hosts compose it.
pub const LEVEL_PLATFORMER: EngineProfile = EngineProfile {
    name: "level-platformer",
    summary: "levels with collectibles and enemies, and no dialogue, named bosses or held use",
    face: HostFace::Headless,
    omits: &[Capability::Dialogue, Capability::BossEncounters, Capability::HeldUse, Capability::Trails],
};

/// A stage fighter: fighters, match items and their grabs and specials; no
/// one to talk to and no named boss encounter. The Smash demo's host composes
/// it.
pub const STAGE_FIGHTER: EngineProfile = EngineProfile {
    name: "stage-fighter",
    summary: "fighters and match items on a stage, with no dialogue or named bosses",
    face: HostFace::Headless,
    omits: &[Capability::Dialogue, Capability::BossEncounters, Capability::Trails],
};

/// Every supported profile, in the order the witnesses run them.
pub const SUPPORTED_PROFILES: [EngineProfile; 9] = [
    HEADLESS_BODY_WORLD,
    WINDOWED_BODY_WORLD,
    COMBAT_WITHOUT_INVENTORY_BOSS_DIALOGUE,
    COLLECTION_WITHOUT_HELD_USE,
    ENCOUNTERS_WITHOUT_NAMED_BOSSES,
    WORLD_WITHOUT_CUTSCENES,
    MINIMAL_PLATFORMER,
    LEVEL_PLATFORMER,
    STAGE_FIGHTER,
];

/// Whether the session-edge parameter bundles validate in `world`.
///
/// ⭐ STEPPING A STEADY STATE PROVES NOTHING ABOUT THE EDGES. The session teardown
/// and the room-transition finalizer take capability-owned state as parameters,
/// and neither runs while a fixture merely ticks: the first probe of the
/// `Dialogue` omission stepped cleanly and would have failed parameter validation
/// at the first room transition and the first session end. Asking Bevy whether the
/// parameters validate is what a witness can do without staging either event.
pub fn session_edge_params_validate(world: &mut World) -> Result<(), String> {
    use bevy::ecs::system::SystemState;
    let mut teardown = SystemState::<ambition_platformer2d_session::teardown::SessionScopedResources>::new(world);
    teardown
        .get_mut(world)
        .map(|_| ())
        .map_err(|error| format!("the session teardown bundle: {error}"))?;
    let mut finalize = SystemState::<crate::room_transition::RoomTransitionFinalize>::new(world);
    finalize
        .get_mut(world)
        .map(|_| ())
        .map_err(|error| format!("the room-transition finalizer: {error}"))?;
    Ok(())
}
