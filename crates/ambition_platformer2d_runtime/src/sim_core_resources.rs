//! The engine-generic simulation messages + resource defaults (E5 step 6).
//!
//! Everything here is `init_resource`/default semantics — a host overrides any of these by
//! `insert_resource` BEFORE adding the group (init never clobbers), which is the documented
//! host-override convention (`Platformer2dSimulationFoundationPlugin` docs).
//!
//! What the engine group deliberately does NOT provide (the game/fixture
//! must): the INSTALLED WORLD state (`RoomSet`, `RoomGeometry` — which world
//! is loaded is the game's choice), the
//! authored content catalogs/registries (character catalog, music/sfx
//! registries, item roster), and the app startup chain itself (the host's
//! `Startup` systems and its `SimulationSetupSet` slot).
//!
//! ⛔⛤ **AND THERE IS NO CHARACTER DEFAULT BELOW, THOUGH THIS SAID THERE WAS
//! UNTIL 2026-09-19.** The sentence described *"the content-free
//! `CharacterRoster` default below"* as *"an explicit authority resource for
//! Apps with no hostile provider"* that *"provider registration replaces
//! transactionally"*. `CharacterRoster` has no definition in the tree, this
//! module initialises no cast resource of any spelling, and the policy it
//! stated is the one the architecture REFUSED: `prepare_declared_cast`
//! (`ambition_platformer2d/src/app.rs`) records that it is deliberately *"not
//! `insert_resource(CharacterCatalog)`: that would be a second authority on
//! what the cast is, and fragments MERGE, which is what lets several
//! experiences coexist in one composition at all."*
//!
//! ⇒ Renaming the dead type here would have left a false sentence reading
//! true, which is the trap: the paragraph two lines above already lists the
//! character catalog among what this group does NOT provide, and the two
//! sentences contradicted each other in one comment. The cast arrives as
//! merging `CharacterCatalogFragment`s and has no default owner here.
//!
//! Ownership notes (anti-god rule 5): the dev-tools editables, `DialogState`/
//! `DialogueNodeIndex`, the encounter registries, and `MapMenuState` re-homed
//! to their domain plugins (`DevToolsSimPlugin`, `DialogSimStatePlugin`,
//! `EncounterRegistryPlugin`, `MapStatePlugin` — track 6, decision #9); this
//! bundle keeps only engine-owned sim vocabulary.

use bevy::prelude::*;

use ambition_combat::death_rules::ActorDiedMessage;
use ambition_platformer2d_assets as assets;
use ambition_vfx::vfx::DebrisBurstMessage;
use ambition_vfx::{FireworksRequest, FxRequest};
use ambition_vfx::VfxInRoom;

/// Registers the engine sim messages and resource defaults (module docs).
/// Part of [`crate::PlatformerEnginePlugins`], right after the sets plugin.
pub struct SimCoreResourcesPlugin;

impl Plugin for SimCoreResourcesPlugin {
    fn build(&self, app: &mut App) {
        crate::external_effects::end_presentation_effects_with_their_session(app);
        ambition_combat::projectile_spawn::install_emission(app);
        app.add_message::<ambition_sfx::OwnedSfxMessage>()
            .add_message::<VfxInRoom>()
            .add_message::<FxRequest>()
            .add_message::<FireworksRequest>()
            .add_message::<DebrisBurstMessage>()
            .add_message::<ambition_vfx::vfx::KnockoutBeatRequested>()
            .add_message::<ActorDiedMessage>()
            .add_message::<ambition_damage::WalletShieldSpent>()
            .add_message::<ambition_damage::BodyHitResolved>()
            .add_message::<ambition_combat::SetFlagsRequested>()
            .add_message::<ambition_persistence::quest::QuestAdvanceRequested>()
            .add_message::<ambition_platformer2d_interaction::switches::SwitchActivated>()
            .add_message::<ambition_combat::GameplaySfxRequested>()
            .add_message::<ambition_combat::HitEvent>()
            // ⭐⭐ AND THE HIT'S RESULT, beside the hit itself. `HitEvent` and
            // `LandedBodyHit` are geometry; this is what the resolver DECIDED,
            // and the match freeze reads it. ⛔ REGISTERED HERE and not in a
            // schedule plugin: its writers are on the PLAYER road and the ACTOR
            // road, which different compositions install separately — a message
            // registered beside one of them panics the other, which is a crash
            // this repository has already shipped once.
            .add_message::<ambition_combat::hitbox::ResolvedBodyHit>()
            .add_message::<ambition_combat::hitbox::BlockedBodyHit>()
            // …and the third answer the strike road can give. Registered beside
            // the other two because a parry is decided on the SAME seam, so a
            // composition that can hear "blocked" can hear "parried".
            .add_message::<ambition_combat::hitbox::ParriedBodyHit>()
            .add_message::<ambition_combat::guard::DeflectedBodyHit>()
            // S4: the stocks loop. A KO of a body whose death a RULESET owns,
            // and the count that was spent for it.
            .add_message::<ambition_combat::stocks::BodyKnockedOut>()
            .add_message::<ambition_combat::stocks::FighterStockSpent>()
            .add_message::<ambition_combat::stocks::StocksMatchDecided>()
            // …and the third way one ends: somebody stopped it. Registered
            // beside the other two so `decide_stocks_match`'s reader can exist
            // in every composition that installs the loop.
            // Two attacks met and both were refused. Written by the arbitration
            // that runs ahead of the damage sweep; read by whatever a ruleset
            // wants a clank to cost (the rebound is not built yet).
            .add_message::<ambition_combat::clank::AttacksClanked>()
            .add_message::<ambition_combat::events::ActorStimulus>()
            .add_message::<ambition_combat::RoomReplayAdmitted>()
            .add_message::<ambition_combat::GameplayBannerRequested>()
            .add_message::<ambition_damage::healing::BodyHealRequested>()
            // Staging fact: a room's contents finished spawning (JD4).
            .add_message::<ambition_platformer2d_world::rooms::RoomLoaded>()
            // ADR 0010 — time-control vocabulary. Gameplay code writes
            // time-control messages instead of mutating time_scale directly.
            .add_message::<ambition_time::time_control::ClockScaleRequest>()
            .add_message::<ambition_time::time_control::ClockResetRequest>()
            .init_resource::<ambition_time::time_control::RegimePolicy>()
            .init_resource::<ambition_time::time_control::RequestedClockScale>()
            .init_resource::<ambition_time::ClockState>()
            .register_type::<ambition_platformer2d_shared_tangle::schedule::GameMode>()
            .init_resource::<ambition_gameplay_trace::GameplayTraceBuffer>()
            // The session's movement-tuning authority. Engine-owned with a
            // neutral default so EVERY sim composition has one; content seeds
            // the authored values over it, and a developer build's inspector
            // edits reach it through `publish_editable_movement_tuning`. The
            // simulation never reads the dev-tools mirror.
            .init_resource::<ambition_platformer2d_core::ActiveMovementTuning>()
            // The room-content staging seam: providers/content register pure
            // stagers into it; an app with none stages rooms as authored.
            .init_resource::<ambition_platformer2d_publication::construction::RoomContentStagingRegistry>()
            // The closed actor construction table, plus a descriptor-only
            // catalog that fingerprints every independently typed construction
            // domain installed by the composition.
            .init_resource::<ambition_platformer2d_construction::ActorConstructionRegistry>()
            .init_resource::<ambition_platformer2d_shared_tangle::construction::ConstructionSchemaCatalog>()
            // App-local boss authority. Boss-free providers keep the explicit
            // empty resource; content plugins assemble provider fragments.
            .init_resource::<ambition_combat::GameplayBanner>()
            // A struck block flinches. Registered beside the world overlay because
            // it is the same kind of fact — something happened to authored
            // geometry — and because BOTH halves need the channel to exist: the
            // game emits it and the renderer consumes it, so a composition with
            // only one of them must still boot.
            .add_message::<ambition_platformer2d_shared_tangle::block_nudge::BlockStruck>()
            // Session data-spec RON loader (the engine's own asset format).
            .add_plugins(bevy_common_assets::ron::RonAssetPlugin::<
                assets::gameplay_defaults::Platformer2dGameplayDefaults,
            >::new(&["ron"]))
            // Every in-flight projectile is an ECS entity; one monotonic
            // spawn-id source orders the unified live-projectile population.
            .init_resource::<ambition_projectiles::ProjectileSeqCounter>()
            .init_resource::<ambition_platformer2d_interaction::switches::EncounterSwitchIndex>()
            // Victim-side hits staged in Combat, drained by the player resolver
            // NEXT frame — cross-frame combat truth, so a registered FIFO
            // rather than a message buffer (see `PendingPlayerHitEvents`).
            .init_resource::<ambition_combat::events::PendingPlayerHitEvents>()
            // Room and encounter music intent live as components on the exact
            // session-world root. Frontend routes therefore have no gameplay
            // music request authority to inherit or mutate.
            // Sandbox save (encounter defeat + switch state). Loaded from
            // disk by the presentation half only — headless/RL never touch
            // disk; mutated by encounter/switch systems.
            .init_resource::<ambition_persistence::save::AmbitionGameSave>()
            // World-clock dt mirror — `WorldTime::sim_dt` is the
            // bullet-time-respecting delta for gameplay timers.
            .init_resource::<ambition_time::WorldTime>()
            // The canonical timeline (N0.1): the index of the sim step now
            // running. Input streams and state hashes key on it.
            .init_resource::<ambition_time::SimTick>()
            // The per-tick input recorder (N0.2). Disarmed; a replay/RL/desync
            // driver arms it. Costs one resource read per tick while idle.
            .init_resource::<crate::InputStreamRecorder>()
            // Neutral runtime mirror of `WorldTime::sim_dt()`.
            .init_resource::<ambition_platformer2d_shared_tangle::time::SimDt>()
            // Portal registry — the AUTHORED per-portal configuration.
            .init_resource::<ambition_platformer2d_world::rooms::GatePortalRegistry>()
            // …and the live phase it drives, which is rollback state (registered
            // as `resource.gate_portal_phases`). Two resources because only one
            // of them rewinds.
            .init_resource::<ambition_platformer2d_world::rooms::GatePortalPhases>()
            // The gate network's live links and open terminal: rollback state
            // (`resource.gate_network_state`) that commands the dialed rings.
            .init_resource::<ambition_platformer2d_world::rooms::GateNetworkState>()
            // Door locks: the authored locks, their live phase (rollback state,
            // `resource.door_lock_phases`), and the developer bypass.
            .init_resource::<ambition_platformer2d_world::rooms::DoorLockRegistry>()
            .init_resource::<ambition_platformer2d_world::rooms::DoorLockPhases>()
            .init_resource::<ambition_platformer2d_world::rooms::DoorLockBypass>()
            .init_resource::<ambition_platformer2d_world::rooms::DoorLockWants>()
            // `CameraEaseState` is NOT here any more: it is per-VIEW state and
            // lives on the local view entity, spawned by `CameraObservationPlugin`.
            // The tuning below stays global — it is authored feel, one game-wide
            // answer, not something a second observer would disagree about.
            .init_resource::<ambition_platformer2d_shared_tangle::camera_ease::CameraEaseTuning>()
            .init_resource::<ambition_platformer2d_shared_tangle::camera_ease::CameraShakeTuning>()
            .init_resource::<ambition_platformer2d_shared_tangle::camera_ease::FinishZoomTuning>()
            // Track B: the rollback-registered slot a lifecycle op records into
            // under a rollback host, committed on a confirmed frame.
            .init_resource::<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>()
            // The always-available input seam (RL/headless writes it
            // programmatically; the windowed host's bridge fills it from
            // devices).
            .init_resource::<ambition_platformer2d_core::ControlFrame>()
            // Feel + physics tuning defaults; the game's assembly pre-inserts
            // its authored values (init never clobbers).
            .init_resource::<ambition_combat::feel::FeelTuning>()
            .init_resource::<ambition_platformer2d_shared_tangle::physics::PhysicsSandboxSettings>()
            // Engine-typed settings/inventory defaults; games pre-insert
            // their authored starters.
            .init_resource::<ambition_persistence::settings::UserSettings>()
            .init_resource::<ambition_items::OwnedItems>()
            // The quest registry is ENGINE vocabulary read by the
            // progression chain; content POPULATES it (never owns the init).
            .init_resource::<ambition_persistence::quest::QuestRegistry>();
        // The resources above that mirror ONE live session. Each returns to its
        // default when a session activates, before any provider builds its
        // world, so nothing the previous session left reaches it; and when the
        // live session retires, so a dead session's values do not sit in memory.
        //
        // ⛔ Several are peer-compared, and a session starts at the same values
        // on every peer whatever the App ran before it: the tick (`Q128`), the
        // clock's pace and step (a session that ended in a hitstop left them
        // below neutral — measured 2026-10-04, the next began at a pace of
        // 0.42 on that host only), the projectile id source (canonical, so
        // session B's first id must not depend on how many session A fired),
        // and the gate portal and door lock phases (a portal of a session that
        // followed another was `On` from tick 0 while a fresh host's was
        // `Opening` until tick 40).
        //
        // ⛔ `PendingLifecycleCommit` keeps the EARLIEST intent, so a retired
        // session's residue would refuse the next session's first one.
        // Quest progress is reloaded from the session's save.
        {
            use ambition_platformer2d_shared_tangle::lifecycle::reset_with_each_session;
            reset_with_each_session::<ambition_time::time_control::RequestedClockScale>(app);
            reset_with_each_session::<ambition_time::ClockState>(app);
            reset_with_each_session::<ambition_time::WorldTime>(app);
            reset_with_each_session::<ambition_time::SimTick>(app);
            reset_with_each_session::<ambition_projectiles::ProjectileSeqCounter>(app);
            reset_with_each_session::<ambition_platformer2d_world::rooms::GatePortalPhases>(app);
            reset_with_each_session::<ambition_platformer2d_world::rooms::GateNetworkState>(app);
            reset_with_each_session::<ambition_platformer2d_world::rooms::DoorLockPhases>(app);
            reset_with_each_session::<ambition_platformer2d_session::lifecycle_commit::PendingLifecycleCommit>(app);
            reset_with_each_session::<ambition_persistence::quest::QuestRegistry>(app);
        }
        // The boss catalog is not initialised here: `BossEncounterSimulationPlugin`
        // installs it, and a composition without that plugin has none. Room
        // construction reads it as optional and refuses a boss placement
        // without it (`ActorConstructionError::BossWithoutBossDomain`).

        // The room the quest producer last announced: a component of each session
        // root (C03), born empty with the root.
        ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root::<ambition_persistence::quest::LastQuestRoom>(app);
        // Each seat's door countdown: a component of each session root (C03),
        // born with every seat free.
        ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root::<
            ambition_platformer2d_shared_tangle::safe_position::RoomTransitionCooldown,
        >(app);
        // The zoom each live room's gameplay asks of the camera: a component
        // of each session root, born asking for nothing.
        ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root::<
            ambition_platformer2d_shared_tangle::camera_ease::RoomZoomRequests,
        >(app);
        // The switch presses waiting for the encounter drain: a component of
        // each session root (C03), born empty.
        ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root::<
            ambition_platformer2d_interaction::switches::SwitchActivationQueue,
        >(app);

        // ── The world-state log ───────────────────────────────────────────
        //
        // `[game-mode]` + `[sim-clock]`: the two globals a "frozen game" report
        // has to distinguish between, stamped with the FRAME they changed on so
        // a deferred `NextState` transition can be ordered against the systems
        // that read the mode. Registered here, in the engine group, rather than
        // app-side beside `[frame-census]` — an Android freeze and a headless
        // repro must produce the same log, and only the engine group is common
        // to both.
        ambition_platformer2d_shared_tangle::world_log::install(app);
        // ⇒ THE CRATE INSTALLS ITS OWN SYSTEM NOW. The reason above — engine
        // group, not windowed host, so an Android freeze and a headless repro
        // produce the same log — is a COMPOSITION decision and stays here; the
        // system's name and its schedule are the crate's and went with it.
        crate::sim_clock::time_control::install_sim_clock_reporting(app);

        // The presentation half of the camera shake and the finishing zoom
        // (P0.1). The simulation publishes requests; the camera crate's appliers
        // are the only thing that turns one into a screen the player sees, which
        // is what lets the confirmed-frame quarantine hold a predicted hit's
        // shake back until the host settles the frame that produced it.
        //
        // In the ENGINE group, not the windowed host: a headless run has no
        // camera to move, but it still asks for shakes and still has the
        // amplitude read off it. The settle half is the host's.
        if !app.is_plugin_added::<ambition_camera_presentation::CameraRequestsPlugin>() {
            app.add_plugins(ambition_camera_presentation::CameraRequestsPlugin);
        }
        // A composition with a direct session root begins with the bag it
        // was built with. On a shell host the adoption of each session gives
        // it the bag of its experience (`StartingBag::begin_the_session`).
        ambition_platformer2d_items::starting_bag::install_starting_bag(app);
        // A rewound room puts back the portal phases it changed after the
        // tick it was saved at (ISL-2d).
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<
            ambition_platformer2d_world::rooms::GatePortalPhasesInRooms,
        >(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.gate_portal_phases_in_rooms",
            ambition_platformer2d_world::rooms::retract_room_gate_portal_phases,
        );
        // …and the door-lock phases its locks changed.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_log::<
            ambition_platformer2d_world::rooms::DoorLockPhasesInRooms,
        >(app);
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.door_lock_phases_in_rooms",
            ambition_platformer2d_world::rooms::retract_room_door_lock_phases,
        );

        // The engine's closed actor construction recipes. `init_resource` above
        // does not clobber a pre-inserted fixture/host registry, and registration
        // is idempotent, so composing this plugin twice is harmless. Optional
        // capabilities do not extend this table: they own typed construction
        // domains/lanes and contribute descriptor-only schema dumps separately.
        let actor_construction_dump = {
            let mut recipes = app
                .world_mut()
                .resource_mut::<ambition_platformer2d_construction::ActorConstructionRegistry>();
            ambition_platformer2d_construction::install_actor_construction_recipes(
                &mut recipes,
            )
            .expect("the engine's own construction recipes cannot conflict with each other");
            recipes.deterministic_dump()
        };
        app.world_mut()
            .resource_mut::<ambition_platformer2d_shared_tangle::construction::ConstructionSchemaCatalog>()
            .try_contribute(
                ambition_platformer2d_construction::ACTOR_CONSTRUCTION_DOMAIN,
                actor_construction_dump,
            )
            .expect("the actor construction schema cannot conflict with itself");
    }
}
