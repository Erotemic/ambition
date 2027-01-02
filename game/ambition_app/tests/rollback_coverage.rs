//! Runtime census for rollback coverage.
//!
//! The test boots the real simulation and requires authoritative component and
//! resource state to be registered, explicitly derived, or narrowly waived.
//! Entity composition catches state inserted through `Commands` as well as
//! ordinary system writes. New simulation state should normally be registered;
//! derived state must be rebuilt before use after rewind.

#![cfg(feature = "rl_sim")]

use std::collections::{BTreeMap, BTreeSet};

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness, TimestepMode};
use bevy::prelude::*;

/// Type-name substrings that are NOT authoritative simulation state.
///
/// Each entry is a claim that rewinding the named state would be meaningless or
/// harmful, plus the reason. This list is the part of the test that can lie —
/// keep it short and justified.
const WAIVED: &[(&str, &str)] = &[
    // ⭐ MOVED HERE FROM `RESOURCE_WAIVED` (C03, 2026-10-07): the checkpoint
    // coordinator is components of the session root, and this one is the member
    // that is deliberately not rollback state.
    // ⛔⛔ THE HOST FACT THAT MAY NOT BE SNAPSHOTTED, and the reason the
    // checkpoint terminal road is split in two. "This host could not prepare the
    // destination" is decided by asset residency and construction preflight —
    // work that runs in `Update`, is not simulated, does not rewind, and is not
    // guaranteed to agree between two peers. Registering it would put a
    // non-deterministic value into the checksum; RESTORING it would resurrect an
    // operation the host has already given up on and re-publish its terminal
    // outcome.
    //
    // ⭐ AND THE WRITE IT ENABLES IS STILL REGISTERED. Nothing here excuses
    // spending `PendingLifecycleCommit` from `Update` — that was the defect
    // `check_rollback_mutators_run_in_sim` caught. Readiness leaves the key here;
    // the retraction happens at a commit boundary, which is where every other
    // write to the lifecycle slot happens. See the type's own doc.
    (
        "ambition_platformer2d_session::checkpoint::AbandonedCheckpointOperation",
        "a host-side note, on the session root, that a room preparation failed: asset residency and construction preflight are not simulated and two peers need not agree, so snapshotting it would checksum a non-deterministic value and restoring it would resurrect an abandoned operation",
    ),
    // ⛔⛤ THE SESSION'S CONTENT GENERATION, WHICH MOVED ONTO ITS ROOT ON
    // 2026-09-14 (A10.4) AND SO ENTERED THIS CENSUS. It was a process-global
    // `Resource`; it is a component on the session root now, because two
    // sessions — a live one and a candidate — must be able to hold two
    // generations at once.
    //
    // ⭐ ITS WRITERS ARE CONTENT AUTHORITIES IN `Update`, NEVER THE SIMULATION:
    // session activation inserts it, and the LDtk hot reload updates it behind
    // that room's verdict. A rewind therefore restores the value it already
    // holds. The one road that changes it mid-session is the hot reload, which
    // STOPS and restarts the local rollback session
    // (`local_ggrs_restart_policy`) and REFUSES outright on an external/P2P
    // session — so no rewind crosses a change to it.
    (
        "ambition_platformer2d_publication::transaction::ActiveContentBinding",
        "the session's content generation: written only by a content authority in `Update` (activation, hot reload), never by the simulation; the hot reload restarts the local session and refuses an external one, so no rewind crosses a change",
    ),
    (
        "ambition_npc_lives::life::LifeBook",
        "the authored NPC lives (domains, schedules, holds): prepared content, published at build and by a content reload's publication, which stops and rebases the local timeline, so no rewind crosses a change; the simulation only reads it",
    ),
    (
        "ambition_platformer2d_ldtk::index::LdtkRuntimeIndex",
        "the LDtk project's area table (levels and bounds per area): prepared content, written only by a content authority in `Update` (activation, hot reload) under the same restart as `ActiveContentBinding`, so no rewind crosses a change. The active area is `RoomSet`'s, which is registered",
    ),
    // Diagnostics beside a body, read by traces and the agent harness only.
    (
        "ambition_platformer2d_core::body_clusters::BodyLifeStats",
        "diagnostic counters: no sim system reads them, and a rewind that replays a restart counts it again",
    ),
    (
        "ambition_app::app::combo_trace::ComboTrace",
        "HUD readout fed from the movement step's published ops; no sim system reads it, and replayed ticks are skipped",
    ),
    // Presentation / observation: derived from sim facts, never authoritative.
    (
        "ambition_sim_view::",
        "read model, rebuilt from sim facts each frame",
    ),
    (
        "ambition_render::",
        "presentation: draws the sim, never authors it",
    ),
    (
        "ambition_sprite_fx::prepared_frame::PreparedSpriteFrame",
        "presentation: the raster and pivot both world renderers draw (moved here from `ambition_render`); the sim never reads it",
    ),
    (
        "ambition_sprite_fx::planar::Installed<",
        "presentation: one material's planar-binding install guard, inserted once at app build and never written again",
    ),
    // A drawn effect is in the population only because it carries the
    // live-room stamp (`InRoomInstance`) that the rollback vocabulary names.
    (
        "ambition_platformer2d_shared_tangle::lifecycle::markers::WorldSprite",
        "presentation: marks a sprite both world renderers draw; only the renderers read it",
    ),
    ("ambition_vfx::", "presentation effects"),
    ("ambition_sfx::", "presentation audio"),
    ("ambition_audio::", "presentation audio"),
    ("ambition_portal2d_presentation::", "presentation"),
    ("ambition_load_presentation::", "presentation"),
    (
        "ambition_camera_presentation::",
        "camera presentation: the eased view, shake and finishing zoom follow the presented pose",
    ),
    ("ambition_menu", "UI"),
    ("ambition_settings_menu::", "UI"),
    ("ambition_inventory_ui::", "UI"),
    ("ambition_ui_nav::", "UI"),
    ("ambition_dialog::", "narrative view state"),
    // A HUD node is in the population only because it carries a transform
    // that the rollback vocabulary names. The shipped host draws a HUD and the sandbox harness does not,
    // so only a hosted sweep meets this tag.
    (
        "ambition_platformer2d_shared_tangle::gameplay_presentation::ScreenOccluder",
        "screen occupancy on a UI node: the presentation layout reads it to keep \
         the framing clear of the HUD; no simulation system reads it",
    ),
    (
        "ambition_cutscene::",
        "scripted presentation sequence state. ⚠ the namespace waiver is NARROWER          than it reads: `ActiveCutscene` (`cutscene.playback`) is REGISTERED, because          playback decides whether the participant can act; the room memory that          decides whether an entry trigger fires is the room owner's          `RoomEntries` (`session.room_entries`). What this waives is the rest — the          library, the bindings table, the skip accumulator the HUD draws",
    ),
    ("ambition_game_shell::", "host shell/session chrome"),
    ("ambition_load::", "load coordination, not gameplay truth"),
    // Dev / host / infrastructure.
    ("ambition_dev_tools::", "developer tooling, not gameplay"),
    (
        "ambition_gameplay_trace::",
        "flight recorder; already replay-gated",
    ),
    ("ambition_asset_manager::", "asset plumbing"),
    (
        "ambition_input::",
        "device input; the GGRS input stream is the seam",
    ),
    ("ambition_touch_input::", "device input"),
    ("ambition_sprite_sheet::", "sprite metadata / asset binding"),
    // Authored, immutable-by-contract content bound by PreparedContentIdentity.
    (
        "ambition_entity_catalog::",
        "authored contract, immutable during a session",
    ),
    // ── The SESSION ROOT entity ──────────────────────────────────────────────
    //
    // Pulled into the population once it was derived from the rollback vocabulary:
    // the root carries `RoomSet`, which is a rollback anchor, so the root is an
    // entity the rollback participates in. What it carries besides `RoomSet` is
    // session ACTIVATION identity, decided before the first simulated frame and
    // never written again — rewinding it could only change which session the sim
    // thinks it is in.
    (
        "ambition_platformer2d_session::durable_horizon::BuiltFromSave",
        "Immutable session origin. Construction sets it before the first frame. It stays on the same root through a rewind.",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::session::SessionRoot",
        "session activation identity; assigned at activation, never mutated",
    ),
    (
        "ambition_platformer2d_runtime::content_identity::",
        "content identity; a change invalidates the session rather than moving inside it",
    ),
    (
        "ambition_platformer2d_runtime::session_world::PlatformerSessionCatalogs",
        "which providers this session composed; fixed at activation",
    ),
    //  arrived with K2b edit 2, and it belongs to the group above it.
    // The build-time root spawned four things — `SessionRoot`, the live world,
    // prepared content and its identity — and never stamped an epoch, because a
    // root that exists before tick 0 has no activation to be a generation OF.
    // A shell activation does stamp one, so deleting the build-time publisher
    // put it on the census.
    //
    //  measured, not assumed: it sits on the SESSION ROOT, in the same
    // archetype as `PreparedContent`, `PreparedContentIdentity` and
    // `PlatformerSessionCatalogs`, all waived here for this reason already. An
    // epoch changing mid-session does not mean "rewind it" — it means the
    // session is a different one, which invalidates the session rather than
    // moving inside it.
    (
        "ambition_platformer2d_core::content_epoch::ContentEpoch",
        "which committed activation this session IS; a change invalidates the \
         session rather than moving inside it",
    ),
    (
        "ambition_platformer2d_session::initial_body::StartingCharacter",
        "session activation input, resolved once at player spawn",
    ),
    (
        "ambition_platformer2d_session::initial_body::InitialBodyPolicy",
        "the same session activation input one level up: WHETHER this session \
         lowers a home avatar at all, and which one. Authored by the experience \
         definition, written onto the session world root when the session is \
         built, and read only by `simulation_world` at that moment. A rewind \
         cannot reach the frame that wrote it, and a session whose body policy \
         changed mid-flight would be a different session",
    ),
    (
        "ambition_platformer2d_session::initial_body::HomeBodyResources",
        "the same activation input for what the home body HOLDS: the prepared \
         bank the experience declared, on the session root beside \
         `InitialBodyPolicy`, read only by `simulation_world` when it builds the \
         body. The live bank it seeds (the body's ActorResources) is registered \
         component-canonical",
    ),
    (
        "ambition_platformer2d_actor::avatar::character_execution::HomeBodyAbilities",
        "the same activation input for what the experience GRANTS and PERMITS its \
         home body, read only by `simulation_world` when it builds the body. The \
         abilities it seeds (AbilityBase, BodyAbilities) are registered",
    ),
    // ── Authored geometry and identity on world props ────────────────────────
    //
    // Same population change surfaced these: a shrine, a moving platform's visual
    // index, and a portal's authored channel all sit on entities that carry
    // registered state, and none of the three is written after the room loads.
    (
        "ambition_platformer2d_world::rest_points::HealShrine",
        "authored shrine geometry; the heal reads it and never writes it",
    ),
    (
        "ambition_portal2d::link::PortalLink",
        "authored portal channel identity, hashed at spawn",
    ),
    // ── An EXTERNAL INPUT to the simulation ──────────────────────────────────
    //
    //  the one category on this list where rewinding would be actively
    // harmful rather than merely meaningless, and it is the same category as
    // the device input stream the `ambition_input::` waiver above already
    // covers: a rewind restores what the simulation DECIDED, never what it was
    // TOLD. Erasing an input is how the replay reaches a different decision.
    //
    //  the waiver names the LEDGER, not one payload: every narrative-input
    // family a game registers is the same category, and a waiver that had to be
    // re-typed per payload would go stale the first time content added one.
    (
        "ambition_conversation::ledger::NarrativeInputLedger",
        "an EXTERNAL INPUT, stamped with the tick it applies from — the same \
         category as the device input stream, and rewinding it would erase what \
         the simulation was told rather than what it decided",
    ),
    // The host's ingress of the same shape: a menu's intent, stamped with the
    // tick it applies on and the session it belongs to.
    (
        "ambition_platformer2d_shared_tangle::host_intents::HostIntentLedger",
        "an EXTERNAL INPUT from the host, stamped with the tick it applies on — \
         rewinding it would erase what the simulation was told rather than what \
         it decided",
    ),
];

fn waiver(type_name: &str) -> Option<&'static str> {
    WAIVED
        .iter()
        .find(|(needle, _)| type_name.contains(needle))
        .map(|(_, reason)| *reason)
}

/// Every type name the rollback vocabulary mentions at all — state, anchors, and
/// derived declarations alike.
fn rollback_vocabulary(world: &World) -> BTreeSet<String> {
    world
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("rollback registry is installed by the engine plugins")
        .descriptors()
        .map(|d| d.type_name.clone())
        .collect()
}

/// Entities whose state a rewind must reproduce: feature-sim entities, bodies
/// integrated by the simulation, and any entity carrying a type named by the
/// rollback vocabulary. The last group includes transient rollback state such as
/// strike volumes that carry neither of the broader entity markers.
fn simulated_population(sim: &mut Platformer2dSimHarness) -> Vec<Entity> {
    simulated_population_in(sim.world_mut())
}

/// [`simulated_population`] over any world, so a test that composes its own
/// app (a hosted match) can sweep the population it built.
fn simulated_population_in(world: &mut World) -> Vec<Entity> {
    let vocabulary = rollback_vocabulary(world);
    let mut found: BTreeSet<Entity> = BTreeSet::new();
    let mut tagged =
        world.query_filtered::<Entity, With<ambition_platformer2d::platformer::lifecycle::FeatureSimEntity>>();
    found.extend(tagged.iter(world));
    let mut bodies =
        world.query_filtered::<Entity, With<ambition_platformer2d::engine_core::BodyKinematics>>();
    let body_hits: Vec<Entity> = bodies.iter(world).collect();
    let body_count = body_hits.len();
    found.extend(body_hits);

    let all: Vec<Entity> = {
        let mut everything = world.query_filtered::<Entity, ()>();
        everything.iter(world).collect()
    };
    for entity in all {
        if found.contains(&entity) {
            continue;
        }
        let Ok(mut components) = world.inspect_entity(entity) else {
            continue;
        };
        if components.any(|info| vocabulary.contains(&info.name().to_string())) {
            found.insert(entity);
        }
    }
    //  ANTI-VACUITY, and it is load-bearing for NINETEEN tests. Every sweep
    // in this file runs `unaccounted_components` over this population and passes
    // when the result is empty — which is also what an EMPTY POPULATION produces.
    // A fixture that booted no bodies, or a filter that stopped matching after a
    // bundle changed, would turn the whole file green in one commit and read
    // exactly like an all-clear.
    //
    // what is asserted is what is TRUE OF EVERY FIXTURE: a body exists, and the union is non-empty.
    // It now serves ten rooms, and `portal_lab` authors no `FeatureSimEntity` at all. A room that
    // authors no feature entities is a legitimate room, not a broken fixture, so the assert the
    // review asked for would be a false alarm on real content. The granularity that was right for
    // the smoke is wrong for the sweep it became.
    assert!(
        body_count > 0,
        "no entity in this fixture carries `BodyKinematics`, so the rollback \
         coverage sweep is about to inspect a population with no bodies in it \
         and report a confident all-clear"
    );
    assert!(
        !found.is_empty(),
        "the rollback coverage population is EMPTY — every sweep in this file \
         would pass by having nothing to look at"
    );
    found.into_iter().collect()
}

/// The component sweep for one booted room: every `ambition_`-named component
/// on a simulated entity that is neither registered, declared derived, nor
/// waived. The population differs per room — enemies, switches, and breakables
/// only exist where a room authors them — so callers sweep representative
/// rooms, not just the boot default.
///
///  it walks the entities PRESENT in a booted room, so state that only exists
/// after an EVENT is structurally invisible to it. An item spat out by a
/// struck block, a projectile in flight, a pickup mid-arc: none of them are in a
/// world nobody has played yet, and no amount of sweeping more rooms reaches
/// them. This is a property of a one-shot census, not a gap to be waived, and it
/// is worth stating because the sweep's silence about a component reads exactly
/// like a pass.
pub(crate) fn unaccounted_components(sim: &mut Platformer2dSimHarness) -> BTreeMap<String, usize> {
    unaccounted_components_in(sim.world_mut())
}

/// [`unaccounted_components`] over any world.
pub(crate) fn unaccounted_components_in(world: &mut World) -> BTreeMap<String, usize> {
    // An ANCHOR is not coverage. `require_rollback` only installs the
    // `bevy_ggrs::Rollback` marker so the entity participates; it snapshots
    // nothing. Counting it as accounted is how `TransformBeat` shipped claiming
    // to be "registered snapshot state" while its `remaining` and its borrowed
    // invulnerability were never restored — this sweep said yes because a
    // descriptor existed, without asking what kind. Every other anchored type
    // also carries a canonical or clone registration, so ignoring the anchor
    // kind here costs nothing and closes that hole.
    let known: BTreeSet<String> = world
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("rollback registry is installed by the engine plugins")
        .descriptors()
        .filter(|d| d.kind != ambition_platformer2d::rollback::RollbackEntryKind::RequiredRollback)
        .map(|d| d.type_name.clone())
        .collect();

    let sim_entities = simulated_population_in(world);
    assert!(
        !sim_entities.is_empty(),
        "no simulated entities found — the fixture did not actually boot a world, \
         so a green result here would be vacuous"
    );

    let mut unaccounted: BTreeMap<String, usize> = BTreeMap::new();
    for entity in sim_entities {
        let Ok(components) = world.inspect_entity(entity) else {
            continue;
        };
        for info in components {
            let name = info.name().to_string();
            if !name.contains("ambition_") || known.contains(&name) || waiver(&name).is_some() {
                continue;
            }
            *unaccounted.entry(name).or_default() += 1;
        }
    }
    unaccounted
}

/// Every component on a simulated entity that is accounted ONLY by a waiver.
///
/// A9 found `BossAnimFrame` — a sim-owned animation cursor that boss hurtbox
/// geometry derives from — silently swallowed by the `ambition_sprite_sheet::`
/// prefix waiver, whose stated reason is "sprite metadata / asset binding". A
/// prefix waiver assumes a crate holds exactly one kind of thing, and crates grow.
///
/// This lists what each waiver is actually covering so the claim can be re-read
/// against reality instead of against the crate name.
pub(crate) fn waived_components(
    sim: &mut Platformer2dSimHarness,
) -> BTreeMap<String, &'static str> {
    let known: BTreeSet<String> = sim
        .world()
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("rollback registry is installed by the engine plugins")
        .descriptors()
        .map(|d| d.type_name.clone())
        .collect();
    let sim_entities = simulated_population(sim);
    let mut waived: BTreeMap<String, &'static str> = BTreeMap::new();
    let world = sim.world();
    for entity in sim_entities {
        let Ok(components) = world.inspect_entity(entity) else {
            continue;
        };
        for info in components {
            let name = info.name().to_string();
            if !name.contains("ambition_") || known.contains(&name) {
                continue;
            }
            if let Some(reason) = waiver(&name) {
                waived.insert(name, reason);
            }
        }
    }
    waived
}

/// Print the shipped composition's remaining unaccounted resources.
///
/// The sibling of the waiver listing below, for the other sweep. Not an
/// assertion — the ceiling test is the assertion; this is how you READ what the
/// ceiling is holding, which is the first thing anyone lowering it further needs.
///
/// these 25 are deliberately NOT covered by a category waiver. What remains is what no family could
/// honestly swallow: a mix of provider-lifecycle catalogs, session-scope markers, authored art
/// manifests and a few genuinely ambiguous ones.
///
///  read them one at a time and register or waive INDIVIDUALLY. Both bugs
/// this sweep has caught — `BrokenBricks` and `SpentMonitors` — were in a demo
/// provider's namespace, which is precisely where a broad new family waiver would
/// hide the next one.
#[test]
#[ignore = "audit listing: prints what the ceiling is holding; read it, do not assert on it"]
fn probe_what_the_shipped_ceiling_is_still_holding() {
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    for _ in 0..8 {
        app.update();
    }
    let unaccounted: Vec<String> = unaccounted_resources(app.world())
        .into_iter()
        .filter(|name| !name.contains("::Messages<"))
        .filter(|name| name.starts_with("ambition_"))
        .collect();
    eprintln!(
        "[shipped-sweep] {} unaccounted resources still on the ceiling:",
        unaccounted.len()
    );
    for name in &unaccounted {
        eprintln!("[shipped-sweep]   {name}");
    }
}

/// Print the concrete types covered by each rollback waiver.
///
/// Prefix waivers can grow to cover types their reason no longer describes, so this
/// audit listing is for comparing each current type against its waiver rationale.
#[test]
#[ignore = "audit listing: prints what each waiver covers; read it, do not assert on it"]
fn probe_what_every_waiver_actually_covers() {
    for room in ["combat_calibration_lab", "mockingbird_sky"] {
        let mut sim = Platformer2dSimHarness::new_with_options(
            crate::common::sandbox_options()
                .with_timestep(TimestepMode::fixed_60hz())
                .with_required_start_room(room),
        )
        .expect("sandbox sim builds");
        for _ in 0..8 {
            sim.step(AgentAction::default());
        }
        println!("\n=== {room} ===");
        for (name, reason) in waived_components(&mut sim) {
            println!("  {name}\n      waived as: {reason}");
        }
    }
}

fn assert_components_accounted(sim: &mut Platformer2dSimHarness, room: &str) {
    let unaccounted = unaccounted_components(sim);
    if !unaccounted.is_empty() {
        let mut report = format!(
            "Components live on simulated entities in `{room}` that GGRS will not\n\
             rewind. Each is a rollback desync waiting to happen. For each one:\n\
             register it in its domain's `DomainDeclaration::rollback_rows`, declare it derived,\n\
             or add a justified waiver to WAIVED in this file.\n\n",
        );
        for (type_name, count) in &unaccounted {
            report.push_str(&format!("  {type_name}  (on {count} sim entities)\n"));
        }
        panic!("{report}");
    }
}

#[test]
fn every_component_on_a_simulated_entity_is_registered_derived_or_waived() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    // Step a few frames so lazily-inserted runtime state (timers, resolved
    // frames, published hurtboxes) is actually present on the bodies.
    for _ in 0..8 {
        sim.step(AgentAction::default());
    }
    assert_components_accounted(&mut sim, "default boot room");
}

/// The same sweep over the combat-calibration population: enemies, a switch,
/// and a breakable, none of which exist in the default boot room. The exit
/// oracle (`rollback_exit_oracle.rs`) runs its sync-test here, so this room's
/// composition being fully accounted is what makes that checksum meaningful.
#[test]
fn every_component_in_the_combat_calibration_lab_is_registered_derived_or_waived() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room("combat_calibration_lab"),
    )
    .expect("sandbox sim builds in the calibration lab");
    for _ in 0..8 {
        sim.step(AgentAction::default());
    }
    assert_components_accounted(&mut sim, "combat_calibration_lab");
}

/// The same sweep over a BOSS population, which nothing swept before.
///
/// The two rooms above contain no boss, so every boss-only component — the
/// animation cursor, the pattern timer, the death animation, the encounter
/// authority — had never appeared in this sweep's population at all. That is the
/// same shape as the two holes this instrument has already had (it did not
/// inspect the player; it did not inspect transients): a confident empty result
/// produced by never looking.
///
/// It is not hypothetical. `BossAnimFrame` is a SIM-owned animation cursor —
/// `drive_boss_animators` advances it on `world_time.entity_dt`, and
/// `BossAnimationFrameSample` turns it into the boss's active hurtbox parts — and
/// it was not rollback state. A rewind left the cursor wherever an abandoned
/// future put it, so the boss's damageable geometry after a rollback was derived
/// from the wrong frame. Exactly the class that produced the equipment-oracle
/// divergence: registered-looking state feeding combat geometry, invisible to the
/// instrument because of population, not because of accounting.
#[test]
fn every_component_in_a_boss_arena_is_registered_derived_or_waived() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room("mockingbird_sky"),
    )
    .expect("sandbox sim builds in a boss arena");
    for _ in 0..8 {
        sim.step(AgentAction::default());
    }
    assert_components_accounted(&mut sim, "mockingbird_sky");
}

/// Populations no sweep had ever visited. (A19)
///
/// This instrument is POPULATION-driven: it can only report on components that
/// exist in the rooms it boots. It has now been confidently empty three times
/// about something it never looked at — the player (no `FeatureSimEntity`),
/// transients (sampled one instant), and every boss-only component (no swept room
/// had a boss). Adding rooms is therefore not padding; it is the only way this
/// test's silence means anything.
///
/// Each room here is chosen for what it AUTHORS that the others do not: portals,
/// NPCs and dialogue state, hazards and chests.
#[test]
fn every_component_in_unswept_populations_is_registered_derived_or_waived() {
    for room in [
        "portal_lab",
        "basement_npcs",
        "basement_hazards",
        // Encounter authority: waves, gates, and the mob bookkeeping that decides
        // whether a room is cleared.
        "goblin_encounter",
        // Kinematic movers and the bodies riding them — moving platforms carry
        // path state the sim advances every tick.
        "vertical_shaft",
        "combat_calibration_lab",
    ] {
        let mut sim = Platformer2dSimHarness::new_with_options(
            crate::common::sandbox_options()
                .with_timestep(TimestepMode::fixed_60hz())
                .with_required_start_room(room),
        )
        .unwrap_or_else(|error| panic!("sandbox sim builds in `{room}`: {error}"));
        for _ in 0..8 {
            sim.step(AgentAction::default());
        }
        assert_components_accounted(&mut sim, room);
    }
}

/// A body that crosses a portal holding a direction carries the held-input warp
/// (`PortalInputWarp`) until the hold releases: state that exists only after a
/// transit, so no sweep of a room at rest can see it. `portal_lab` authors a
/// ground-ground pair that holding right walks into; this sweeps on the tick
/// the warp is live and ASSERTS that it was.
#[test]
fn every_component_on_a_body_warped_through_a_portal_is_registered_derived_or_waived() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room("portal_lab"),
    )
    .expect("sandbox sim builds in `portal_lab`");
    let warped = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<(), With<ambition_platformer2d::portal::PortalInputWarp>>();
        q.iter(world).next().is_some()
    };
    let mut swept = false;
    for _ in 0..240 {
        sim.step(AgentAction {
            move_x: 1.0,
            ..AgentAction::default()
        });
        if warped(&mut sim) {
            assert_components_accounted(&mut sim, "portal_lab (warped through the pair)");
            swept = true;
            break;
        }
    }
    assert!(
        swept,
        "holding right never carried a body through `portal_lab`'s pair with its input \
         warped, so this sweep inspected nothing it is named for"
    );
}

/// A movement ability arms a cooldown on the body the first time it fires
/// (`try_use_ability` inserts `AbilityCooldown`), so the cooldown exists only
/// after a grapple or a recall and no sweep of a room at rest sees it. This
/// arms the grapple, fires it at the basement's left wall (152 px away, the
/// hit that arms the cooldown), and sweeps while the cooldown runs. It asserts
/// that the cooldown was seen.
#[test]
fn every_component_on_a_body_whose_movement_ability_cooled_is_registered_derived_or_waived() {
    use crate::common::{base, fixed_60hz_room_sim, SANDBOX_HUB};
    use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;

    let mut sim = fixed_60hz_room_sim(SANDBOX_HUB);
    {
        let world = sim.world_mut();
        let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).expect("primary player exists");
        let spec = ambition_platformer2d::characters::held_items::test_held_item("grapple");
        let mut body = world.entity_mut(player);
        body.insert(ambition_platformer2d::combat::held_items::HeldItem::own(spec));
        body.get_mut::<ambition_platformer2d::engine_core::BodyKinematics>().expect("a body").pos =
            ambition_platformer2d::engine_core::Vec2::new(200.0, 1920.0);
    }
    for _ in 0..30 {
        sim.step(base());
    }
    sim.step(AgentAction { attack: true, move_x: -1.0, ..base() });
    sim.step(base());

    let cooling = {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<(), With<ambition_platformer2d::abilities::ability_cooldown::AbilityCooldown>>();
        q.iter(world).count()
    };
    assert!(
        cooling > 0,
        "no body carries a movement-ability cooldown after firing the grapple \
         at a wall, so this sweep inspected nothing it is named for"
    );
    assert_components_accounted(&mut sim, "central_hub_complex (after one grapple)");
}

/// A defeated boss leaves a celebrant behind: `spawn_cut_rope_victory_npc`
/// spawns it in the simulation, and its markers decide whether another spawns
/// and what an attempt reset retires. It exists only after a victory, so no
/// sweep of the arena at rest sees it. The save road (the placement reads
/// cleared) is the one a player takes when they come back after winning.
#[test]
fn every_component_on_a_boss_victory_npc_is_registered_derived_or_waived() {
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::persistence::save_data::PersistedEncounterState;

    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room("you_have_to_cut_the_rope"),
    )
    .expect("the cut-rope room builds headlessly");
    let ids: Vec<String> = {
        let world = sim.world_mut();
        let mut q = world.query::<&ambition_platformer2d::boss_encounter::BossConfig>();
        q.iter(world).map(|config| config.id.clone()).collect()
    };
    assert!(!ids.is_empty(), "the cut-rope room published no boss placement");
    {
        let mut save = sim.world_mut().resource_mut::<AmbitionGameSave>();
        for id in &ids {
            save.data_mut()
                .set_boss(id.clone(), PersistedEncounterState::Cleared);
        }
    }
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    let celebrants = {
        let world = sim.world_mut();
        let mut q = world.query_filtered::<(), With<ambition_platformer2d::combat::components::PostBossNpc>>();
        q.iter(world).count()
    };
    assert!(
        celebrants > 0,
        "no victory NPC spawned for the cleared placements {ids:?}, so this sweep \
         inspected nothing it is named for"
    );
    assert_components_accounted(&mut sim, "you_have_to_cut_the_rope (after the victory)");
}

/// Every sweep above inspects a room at rest, and a moveset strike volume exists
/// only inside its authored active window — a handful of ticks. Those entities carry
/// `Hitbox`, `HitboxHits`, `StrikeVolume` and optionally `HitboxOnHit`, and NONE of
/// `FeatureSimEntity` or `BodyKinematics`. So for as long as the population was
/// those two tags plus more rooms, new state parked on a live strike volume was
/// outside this instrument no matter how thorough it looked: adding rooms cannot
/// reach a family that only exists for six frames.
///
/// Two changes make this test mean something. The population now includes
/// `bevy_ggrs::Rollback` — the mechanism's own answer to "what does the rollback
/// carry" — and this test holds the attack button down, sweeping on the tick the
/// volume is live and ASSERTING that it was. A transient sweep that silently missed
/// its transient would be the same false negative in a new costume.
#[test]
fn every_component_on_a_live_strike_volume_is_registered_derived_or_waived() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room("combat_calibration_lab"),
    )
    .expect("sandbox sim builds in the calibration lab");
    for _ in 0..8 {
        sim.step(AgentAction::default());
    }

    // Swing repeatedly and sweep on every tick a volume is live.
    let mut swept_with_a_live_volume = 0usize;
    let mut live_volume_peak = 0usize;
    for frame in 0..240 {
        let action = AgentAction {
            attack: frame % 24 == 0,
            attack_held: frame % 24 < 4,
            attack_released: frame % 24 == 4,
            ..AgentAction::default()
        };
        sim.step(action);
        let live: Vec<Entity> = {
            let world = sim.world_mut();
            let mut volumes =
                world.query_filtered::<Entity, With<ambition_platformer2d::combat::moveset::StrikeVolume>>();
            volumes.iter(world).collect()
        };
        if live.is_empty() {
            continue;
        }
        live_volume_peak = live_volume_peak.max(live.len());
        // The assertion that this test is FOR. A live transient existing is not the
        // same fact as the sweep looking at it, and conflating the two is how an
        // instrument reports coverage it does not have: the previous population
        // would have left every one of these entities uninspected while this loop
        // happily counted them.
        let population: BTreeSet<Entity> = simulated_population(&mut sim).into_iter().collect();
        for volume in &live {
            assert!(
                population.contains(volume),
                "a live strike volume ({volume}) is not in the swept population, so \
                 no amount of sweeping reaches the transient families — this is the \
                 hole `Rollback` was added to the population to close"
            );
        }
        let unidentified: Vec<Entity> = {
            let world = sim.world_mut();
            live.iter()
                .copied()
                .filter(|volume| {
                    world
                        .get::<ambition_platformer2d::platformer::sim_id::SimId>(*volume)
                        .is_none()
                })
                .collect()
        };
        assert!(
            unidentified.is_empty(),
            "{} live strike volume(s) carry no `SimId`, so the entity-reference \
             probes cannot tell them apart: {unidentified:?}",
            unidentified.len(),
        );
        swept_with_a_live_volume += 1;
        assert_components_accounted(&mut sim, "combat_calibration_lab (live strike volume)");
    }

    // The vacuity guard, and the whole reason this test is not just another room.
    assert!(
        swept_with_a_live_volume > 0,
        "no strike volume was ever alive during this sweep, so it inspected the \
         same at-rest population as every other test here and proves nothing about \
         transients. Either the attack never triggered or the window is shorter \
         than one sampled tick."
    );
    println!(
        "[transient sweep] {swept_with_a_live_volume} tick(s) with a live strike \
         volume, peak {live_volume_peak} concurrent"
    );
}

/// The MOUNT population, which authors no LDtk room. (A20)
///
/// ADR 0020's mount model is two linked actors with two HP pools, welded by
/// `RidingOn` / `Mounted` / `MountSlot`. No swept room authors a mounted pair, so
/// every component that only exists while a body is ridden — the brain cache the
/// weld parks, the mount's borrowed size, the rider's saddle link — had never been
/// in this sweep's population. Population, not accounting: exactly the hole that
/// hid `PogoTargetContributor` and `BossAnimFrame`.
///
/// Built in Rust rather than as a room, because a room id is not available and
/// waiting for one is how a population stays unswept.
#[test]
fn every_component_on_a_mounted_pair_is_registered_derived_or_waived() {
    use ambition_platformer2d::characters::brain::Brain;
    use ambition_platformer2d::mount::{MountSlot, Mounted, RidingOn};

    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    let home = {
        let world = sim.world_mut();
        let mut q = world
            .query_filtered::<Entity, ambition_platformer2d::platformer::markers::PrimaryPlayerOnly>();
        q.single(world).expect("one primary player")
    };
    let anchor = sim
        .world_mut()
        .get::<ambition_platformer2d::engine_core::BodyKinematics>(home)
        .expect("the player has a body")
        .pos;

    // Both said only a brain key, and both of those archetype rows were DELETED when the shark
    // and the raider became characters — so this rollback sweep had been walking a pair of
    // generic `combatant` bodies: not a mount, not a pilot, and none of the components it is
    // here to register.
    sim.spawn_enemy_character_at(
        "sweep_mount",
        "Burning Flying Shark",
        (anchor.x + 120.0, anchor.y),
        (63.0, 26.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom(
            "burning_flying_shark".to_string(),
        ),
        "npc_burning_flying_shark",
    );
    sim.spawn_enemy_character_at(
        "sweep_rider",
        "Pirate Raider",
        (anchor.x + 120.0, anchor.y - 66.0),
        (22.0, 39.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom(
            "pirate_raider".to_string(),
        ),
        "npc_pirate_raider",
    );
    let by_id = |sim: &mut Platformer2dSimHarness, id: &str| {
        let world = sim.world_mut();
        let mut q = world.query::<(
            Entity,
            &ambition_platformer2d::combat::components::FeatureId,
        )>();
        q.iter(world)
            .find(|(_, feature)| feature.as_str() == id)
            .map(|(entity, _)| entity)
            .unwrap_or_else(|| panic!("`{id}` spawned"))
    };
    let mount = by_id(&mut sim, "sweep_mount");
    let rider = by_id(&mut sim, "sweep_rider");
    // Neutral brains: this sweeps a WELD, not an approach.
    sim.world_mut()
        .entity_mut(mount)
        .insert(Brain::stand_still());
    sim.world_mut()
        .entity_mut(rider)
        .insert(Brain::stand_still());
    sim.world_mut().entity_mut(rider).insert((
        RidingOn { mount },
        Mounted,
        // ⭐⭐ THE COMPONENTS A SUMMONED, LEASED RIDE ADDS, and this population is
        // the reason to put them here rather than trust that somebody will. This
        // sweep's own note says it is about POPULATION, not accounting — the
        // hole that hid `PogoTargetContributor` was a body nobody swept, not a
        // rule nobody wrote. D207 added three components that only exist while a
        // body is ridden or waiting to be, and none of them had ever been in
        // this pair.
        //
        // `PoseOwnedExternally` is stamped by `mount::board`; `RideLease` is the
        // ride's clock; `MountReservedFor` is a mount held for a rider who has
        // not boarded yet, which is a state this pair never reaches naturally
        // and so is asserted onto the mount below.
        ambition_platformer2d::engine_core::PoseOwnedExternally::only(ambition_platformer2d::engine_core::PoseHold::Ride),
        ambition_platformer2d::mount::RideLease { remaining: 5.0 },
    ));
    sim.world_mut().entity_mut(mount).insert((
        MountSlot { rider: Some(rider) },
        ambition_platformer2d::mount::MountReservedFor {
            rider,
            lease_seconds: 5.0,
            board_within: 96.0,
            expires_in: 1.0,
            entry_speed: Some(2400.0),
        },
        // The course a dismissed mount holds (`ambition.body.hold_course`),
        // spelled out because only a module asks for it: a component this
        // sweep cannot see is a component whose rollback registration nothing
        // checks.
        ambition_platformer2d::abilities::ride::HeldCourse(ambition_platformer2d::engine_core::Vec2::new(-1400.0, 0.0)),
    ));

    // Sweep on every tick of the weld's life. The mount-only components are
    // inserted by systems that run after the weld, and some are transient.
    for _ in 0..30 {
        sim.step(AgentAction::default());
        // Vacuity guard: the pair must be IN the population, every tick. A mount
        // sweep that inspects everything except the mount is the shape this whole
        // instrument keeps failing in.
        let population: BTreeSet<Entity> = simulated_population(&mut sim).into_iter().collect();
        for (label, entity) in [("mount", mount), ("rider", rider)] {
            assert!(
                population.contains(&entity),
                "the {label} is not in the swept population, so this test inspects \
                 everything except the thing it is named for"
            );
        }
        assert_components_accounted(&mut sim, "a welded mount pair");
    }
    assert!(
        sim.world_mut().get::<Mounted>(rider).is_some(),
        "the weld must survive the sweep, or the mount-only components were never \
         present while it ran"
    );
}

/// Seat a two-CPU match through the PRODUCTION seating system and step until it activates.
///
/// Two CPU seats, so neither depends on the harness having a primary player
/// wearing the right character. A seat that silently fails to adopt is how a
/// match sweep ends up inspecting an empty roster and reporting success.
///
/// Use characters prepared by the plain simulation harness. `seat_character`
/// returns `None` for unprepared IDs, so the vacuity guard must prove seats were
/// actually created.
fn seat_a_two_cpu_match(sim: &mut Platformer2dSimHarness) -> usize {
    use ambition_platformer2d::versus_match::{
        ControllerBinding, MatchParticipant, MatchParticipantRoster,
    };

    let cpu = |character: &str, team: &str| {
        MatchParticipant::new(character)
            .driven_by(ControllerBinding::Cpu {
                brain_profile: Some("medium_striker".to_string()),
            })
            .on_team(team)
    };
    sim.world_mut().insert_resource(MatchParticipantRoster {
        participants: vec![
            cpu("player_robot_v3", "blue"),
            cpu("player_robot_v2", "red"),
        ],
        seating: ambition_platformer2d::actor::RosterSeating::activated_at(7),
        // A fixture's roster has no publisher: nothing else in this App claims
        // one, which is the case `None` is for.
        published_by: None,
        rules: ambition_platformer2d::versus_match::MatchRules {
            item_spawns: None,
            opens_suspended: true,
            // No ceremony in a rollback fixture: the stage that owns the opening
            // is not part of what these tests exercise.
            opening_countdown_ticks: 0,
            time_limit_ticks: 0,
            abilities: None,
            body: None,
            stocks: None,
            health_pool: None,
            ..Default::default()
        },
    });
    // A direct world mutation is setup, not gameplay: it becomes frame zero.
    sim.rebase_rollback_history()
        .expect("the roster insert becomes the rollback baseline");

    for tick in 0..90 {
        sim.step(AgentAction::default());
        if sim
            .world()
            .get_resource::<ambition_platformer2d::versus_match::ActiveMatch>()
            .is_some()
        {
            return tick;
        }
    }
    panic!(
        "no roster seat ever produced a live match in 90 ticks, so every sweep \
         built on this helper would inspect a world with no match in it and pass \
         for the wrong reason"
    );
}

/// A LIVE MATCH, which nothing swept. (AA2 / AC2)
///
/// What is worth recording is why neither this instrument nor any other caught it first: no swept
/// population contained a match. That is the exact shape A19 already hit —
/// `PogoTargetContributor`, `ChestFeature` and `PortalHostScanned` were not
/// unregistered-and-missed, they were never in the population — and the lesson evidently did not
/// generalise on its own. A sweep answers only the question its population asks.
///
/// This seats a real two-CPU roster through the production `seat_match_participants` and sweeps
/// every tick of the match's life, including the activation tick, which is the one the reviews
/// say a rewind crosses badly.
#[test]
fn every_component_in_a_live_match_is_registered_derived_or_waived() {
    use ambition_platformer2d::versus_match::MatchSeat;

    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    seat_a_two_cpu_match(&mut sim);
    // The activation tick itself is already behind us, and it is swept below on
    // the way through: seating publishes on the tick the last seat lands, and
    // the match then lives for the rest of this loop.
    let seat_count = |sim: &mut Platformer2dSimHarness| -> usize {
        let world = sim.world_mut();
        let mut q = world.query::<&MatchSeat>();
        q.iter(world).count()
    };
    assert_eq!(
        seat_count(&mut sim),
        2,
        "the match activated without two seated bodies, so this sweeps something \
         other than what it is named for"
    );
    for _ in 0..60 {
        sim.step(AgentAction::default());
        assert_components_accounted(&mut sim, "a live versus match");
    }
}

/// Resource type-name substrings that are NOT authoritative simulation state.
///
/// Same contract as [`WAIVED`]: each entry claims rewinding the named resource
/// would be meaningless or harmful, with the reason. Crate-prefix waivers from
/// [`WAIVED`] apply here too; this list holds the resource-specific remainder.
const RESOURCE_WAIVED: &[(&str, &str)] = &[
    (
        "ambition_npc_lives::social::SocialBook",
        "the authored NPC relationships (who knows, helps or protects whom, from `npc_lives.ron`): prepared content, published beside `LifeBook` at build and by a content reload's publication, which stops and rebases the local timeline, so no rewind crosses a change; the simulation only reads it.",
    ),
    (
        "ambition_npc_lives::property::PropertyBook",
        "whose the things of each room are and what they are worth (from `npc_lives.ron`): prepared content, published beside `SocialBook` at build and by a content reload's publication; the simulation only reads it, and what is owed is in `ResidentWitnesses`.",
    ),
    (
        "ambition_platformer2d_runtime::milestones::Milestones",
        "the authored milestones of the story: prepared content, published beside `SocialBook` at build and by a content reload's publication; the simulation only reads it, and records what it reached in the save's flags.",
    ),
    (
        "ambition_content::npc_lives::PerformanceScores",
        "the authored performance scores (which cue plays when which instruments sound, from `npc_lives.ron`): prepared content, published beside `SocialBook` at build and by a content reload's publication; only the `Update` music publication reads it, never the simulation.",
    ),
    // The tables of the world are simulation (`ambition_tables`), and their
    // state is registered. What `ambition_cards` holds is their picture.
    (
        "ambition_time::weather::Climates",
        "when it rains in each climate, from the pack's `day` (`data/ambition_rules.ron`), as `DayCycle` is: the weather is a function of the clock, which is registered.",
    ),
    (
        "ambition_tables::poker::PokerTables",
        "the authored poker tables (`assets/data/poker.ron`), loaded once at app build and never written.",
    ),
    (
        "ambition_tables::war::WarTables",
        "the authored War tables (`assets/data/war.ron`), loaded once at app build and never written.",
    ),
    (
        "ambition_tables::rummy::RummyTables",
        "the authored rummy tables (`assets/data/rummy.ron`), loaded once at app build and never written.",
    ),
    (
        "ambition_tables::band::Bands",
        "the authored stages and their songs (`assets/data/bands.ron`), loaded once at app build and never written.",
    ),
    (
        "ambition_npc_lives::performance::SitInSlots",
        "the instruments that a player can take, from the authored stages: written once at app build.",
    ),
    (
        "ambition_rhythm::tavern::TavernSound",
        "the recordings that this machine plays for a band's song: presentation, written in Update; the simulation never reads it.",
    ),
    (
        "ambition_characters::control::SeatActivityPresses",
        "what each seat asks of its table until the device frame takes it: host input that has not reached a tick, as the raw seat frames are. The simulation reads it from the seat's `ControlFrame`.",
    ),
    (
        "ambition_cards::in_world::WatchedTable",
        "which table the players of this machine are shown, and the next beat to show: presentation, written in Update; the simulation never reads it.",
    ),
    (
        "ambition_cards::RouteTable",
        "the shell activation a card route opened in, and the game at its table: Update bookkeeping of the shell router, which the simulation never reads.",
    ),
    (
        "ambition_cards::TableActivation",
        "the shell activation an open table belongs to, so the table closes when its route ends: Update bookkeeping that the simulation never reads.",
    ),
    (
        "ambition_cards::skin::PendingTable",
        "a table asked for before the saloon art is loaded: presentation, opened in Update when the art settles; the simulation never reads it.",
    ),
    (
        "ambition_cards::skin::SaloonArt",
        "the saloon's image, font and sheet handles and whether they are loaded: presentation.",
    ),
    (
        "ambition_cards::showcase::Showcase",
        "the poker showcase's clock and the character it shows: a developer view drawn in Update, which the simulation never reads.",
    ),
    // The rhythm game is a route with no session: no simulation runs under it.
    (
        "ambition_rhythm::songs::Songs",
        "the rhythm game's authored songs and charts, loaded once at app build and never written.",
    ),
    (
        "ambition_rhythm::Show",
        "the open show of the rhythm route: its loading, its pause and its effects. Update state of a route that has no simulation.",
    ),
    (
        "ambition_rhythm::menu::Choices",
        "the rhythm game's level and timing, which its menus change: a setting that no simulation reads.",
    ),
    (
        "ambition_rhythm::Recording",
        "the rhythm game's settings for a recording, from the environment: read in Update, never by a simulation.",
    ),
    (
        "ambition_rhythm::deck::Deck",
        "a song on the audio device and its position: presentation, which no simulation reads.",
    ),
    (
        "ambition_content::overheard::OverheardScenes",
        "the authored overheard conversations (`assets/data/overheard.ron`), loaded once at app build and never written.",
    ),
    (
        "ambition_platformer2d_actor::body::attention::AttentionClaims",
        "whom each talk wants each body to look at, on this tick: every source fills it and `turn_to_attention` empties it in the same `WorldPrep`, so it is empty at each snapshot.",
    ),
    (
        "ambition_sim_view::talking::TalkingBodies",
        "which bodies are drawn with their mouth moving, on this machine's clock: presentation, filled in Update from the text that types out. The simulation never reads it.",
    ),
    (
        "ambition_content::overheard::OverheardView",
        "the overheard line the dialogue box shows, derived in Update from `RoomTalks` (registered): presentation that takes no input and that the simulation never reads.",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::scene_presentation::ScenePresentation",
        "what the playing scenes ask the camera and the dialogue box to show, republished after each cutscene tick from `ActiveCutscene` (registered): derived presentation that nothing in the simulation reads.",
    ),
    (
        "ambition_content::hotel::express::HotelExpress",
        "the lift panel's keypad: one seat's local UI state (mode, digits typed, cursor, scroll, the ticket of its last request), written by its own input in Update. The simulation never reads it; GO sends a stamped `LiftRequested` host intent, which the ledger replays, and the answer is the lift's rollback state.",
    ),
    (
        "ambition_content::hotel::wing_stays::PendingWingStays",
        "the shifting wing's stays asked for in conversation (Update), each with its travel ticket: the simulation never reads it. The outcome it waits on is `TravelOutcomes` (rollback state); the flag it then writes is a narrative input the ledger replays.",
    ),
    (
        "ambition_content::hotel::express::ExpressPresses",
        "the keypad keys a mouse or finger clicked this frame, queued by the presentation and taken whole by the keypad's Update drive the same frame; host input, not simulation state.",
    ),
    (
        "ambition_content::hotel::express::ExpressDisplayLines",
        "how many lines the keypad's display shows, set by the presentation from the screen; read only by the keypad's local scrolling.",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::held_save_writes::HeldSaveWrites",
        "CW3: save flag and switch writes from rooms that rewind alone, held until their tick is confirmed. Installed with a single rollback authority too, where nothing is ever held; where rooms rewind alone a rewind drops a room's own held writes through its retractor, and what settles applies once, at a confirmed tick that no rewind reaches.",
    ),
    (
        "ambition_platformer2d_runtime::effect_bus::HeldQuestEvents",
        "CW3: quest events from acts in rooms that rewind alone, held until their tick is confirmed; empty under a single rollback authority. A room rewind drops its own through the retractor, and a settled event applies at a confirmed tick no rewind reaches.",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::room_writes::RoomReplayViews",
        "The registry of views a room replay presents (registered when the app is built); simulation ticks read it and never change it.",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::menu_pause::MenuPauseRoster",
        "The host's admitted pause roster, republished every frame in PreUpdate from the session's participants; the simulation never writes it, and a pause reaches the simulation only through the game mode it decides.",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::menu_pause::LocalMenuPauseVotes",
        "The local presentation's menu requests, written by the shell's pause menu each frame; host input to the pause vote, not simulation state.",
    ),
    (
        "ambition_conversation::ui_bridge::PresentedConversation",
        "Which live conversation the one text runner is running: presentation state, set by the dialog projection in Update. A rewind restores ActiveConversation; the projection then attaches the runner to what is live, as it does on any frame.",
    ),
    (
        "ambition_platformer2d_runtime::behavior_events::NativeSources",
        "Typed native event contracts installed when the app is built. Simulation ticks read this registry but do not change it. Rewind restores subscriber mailboxes, not the app composition.",
    ),
    (
        "ambition_combat::projectile_spawn::pending::CarriedProjectileEmissions",
        "Bounded source-room input history used to restore pending emissions on room rewind. The registered room-write retractor selects the saved room and tick; session activation clears the history. Rewinding this history with the simulation would remove the inputs needed for replay. PendingProjectileEmissions holds the canonical pending work.",
    ),
    (
        "ambition_platformer2d_items::committed_bag::HeldBagOperations",
        "Shared-bag proposals (cell grants and uses) from rooms that rewind alone, held until their tick is confirmed (room-stamped; the registered room-write retractor drops a rewound room's proposals, and session activation clears them), the cells allocated to bodies by cut, which a body's room replay spends again, and the bag's decisions. This is the bag road's input history, as WorldPosts is: rewinding it with the simulation would lose decisions a replay will not make again. With one rollback authority (GGRS) a grant or use applies at once and this store stays empty; the bag itself is registered.",
    ),
    (
        "ambition_platformer2d_runtime::world_values::HeldWorldWrites",
        "World value writes from rooms that rewind alone, held until their writing tick is confirmed (room-stamped; the registered room-write retractor drops a rewound room's writes, and session activation clears them), and the decisions told to their writers by tick, which a writer room's replay tells again into the mailbox it restored. This is the world road's input history, as WorldPosts is: rewinding it with the simulation would lose writes and decisions a replay will not make again. With one rollback authority (GGRS) a write applies at once and this store stays empty; the values live in the registered save and the changes in the registered session mailbox.",
    ),
    (
        "ambition_platformer2d_runtime::world_posts::WorldPosts",
        "The world road's input history between rollback islands: posts held until their sending tick is confirmed (room-stamped; the registered room-write retractor drops a rewound room's posts) and admissions by tick, which a recipient room's replay queues again into the mailbox it restored. Rewinding it with the simulation would lose the admissions a replay must repeat. With one rollback authority (GGRS) a post is delivered at once and this store stays empty; the mailboxes it fills are registered.",
    ),
    (
        "ambition_geometry_observation::GeometryObservers",
        "a registry of geometry observers (GOBS-1), filled when the app is built and only read afterwards (F1 and headless inspection run each observer on demand): composition, not simulation state, so there is nothing for a rewind to restore",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::room_writes::RoomWriteRetractors",
        "the room-write retractors (ISL-2d), registered when the app is built and only read when a room rewinds: composition, not simulation state; the records they retract are each registered with their own store",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::room_writes::RoomStores",
        "the per-room stores a room's replay saves and restores, registered when the app is built: a list of save and restore functions, not simulation state; each store it names is registered as its own row",
    ),
    (
        "ambition_platformer2d_construction::commit_facts::CommitFactSources",
        "the sources of a room commit's facts, registered when the app is built and only read when a room is committed: composition, not simulation state; each source reads state that its own store rewinds",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::room_writes::RoomReplayRefusals",
        "the states in which no room may replay alone, registered when the app is built and only read when a late input arrives: composition, not simulation state; each refusal reads state that its own store rewinds",
    ),
    (
        "ambition_demo_smash::autoplay::SmashAutoplayDriver",
        "host profiling controller: Update selects the roster, requests a shell route and checks the capture premise; replay uses the admitted session and committed inputs without this controller. Restoring its stage would repeat a host request",
    ),
    (
        "ambition_content::autoplay::Profiles",
        "authored routes for the local input generator, published outside simulation; replay consumes committed input and does not read these routes",
    ),
    (
        "ambition_content::autoplay::Itinerary",
        "the host input generator's cursor, advanced in Update; replay consumes committed input without rerunning this controller, so rewinding the cursor would repeat local input",
    ),
    // ⛔⛤ **THE HOST-SIDE HALF OF `Q120`'s ADMISSION PROTOCOL, AND THE WAIVER IS
    // JUSTIFIED BY A BOUNDARY RATHER THAN BY A CENSUS OF WRITERS.**
    //
    // These two exist so a developer's mechanical edit is a PROPOSAL until the
    // rollback timeline's owner admits it. Every system that touches either —
    // the proposer, `decide_mechanical_edit_admission`, and the publisher —
    // lives in `MechanicalEditSet::{Propose, Admit, Publish}`, which is a
    // `PreUpdate` chain the rollback host orders `.before(RunGgrsSystems)`. ⇒
    // **They are, by declaration, outside the rollback window**, and the
    // ordering that puts them there is itself guarded and poison-verified
    // (`mechanical_edit_ordering_tests`).
    //
    // ⚠ REWINDING THEM WOULD BE THE BUG, not merely pointless. Restoring
    // `PendingMechanicalEdit` to a historical frame's value would resurrect an
    // edit the developer had already published, or discard one still staged
    // behind a refusal; restoring `MechanicalEditAdmission` would hand the next
    // frame an answer about a timeline that no longer exists. Neither is a fact
    // a peer needs to agree about — what the peers must agree about is
    // `ActiveMovementTuning`, and the whole point of this protocol is that it
    // does not move inside the window.
    // ⛔⛤ **THE INSPECTOR'S MIRROR, NOT THE VALUE THE SIMULATION READS — `Q120`,
    // 2026-09-13.** `PortalTuning` stays exactly where it was and keeps whatever
    // rollback classification it had; this is the F-key panel's editable copy,
    // which is why it exists at all. Every system that touches it —
    // `propose_editable_portal_tuning`, `publish_editable_portal_tuning`, and the
    // egui pass — is outside the rollback window, and the publisher moves the
    // authoritative value only once the timeline's owner has admitted the edit.
    //
    // ⚠ REWINDING IT WOULD BE THE BUG, not merely pointless: restoring a
    // historical frame's mirror would silently undo what the developer typed
    // into a panel that is still showing the new number.
    (
        "ambition_portal2d::tuning::EditablePortalTuning",
        "developer inspector mirror: the F-key panel edits this, never the PortalTuning the simulation reads; published into it only through the PreUpdate MechanicalEditSet chain, declared before RunGgrsSystems",
    ),
    (
        "ambition_platformer2d_core::movement::tuning::PendingMechanicalEdits",
        "host-side edit proposals, one sticky key per domain: raised and drained in the PreUpdate MechanicalEditSet chain, declared before RunGgrsSystems, so it is outside the rollback window by construction; rewinding it would resurrect a published edit or discard a staged one",
    ),
    (
        "ambition_content::content_watch::yarn::YarnSourceWatch",
        "developer file watch over the running Yarn project's files: modification times on disk and a reload count, read and written only in Update by `watch_yarn_sources`, which runs no simulation; what it changes is the Yarn project's assets (dialogue text), which are not rollback state either",
    ),
    (
        "ambition_content::content_watch::ContentSourceWatch",
        "developer file watch: modification times of the content sources on disk and a reload request count, read and written only in Update by `watch_content_sources`, which runs no simulation; a reload it asks for goes through the content publication gate, which rebases the local timeline. Rewinding it would re-ask for a reload the shell already answered",
    ),
    (
        "ambition_platformer2d::content::live_reload::EmbeddedPackWatches",
        "developer file watch over each demo pack's sources: modification times on disk, the staged generation and the last refusal, read and written only in Update by `look_at_the_pack_sources` and `publish_the_staged_pack_between_sessions`, which run no simulation; a publication inside a session goes through `mechanical_mutation_boundary`, which rebases a local timeline and waits for any other. Rewinding it would stage a generation it already published",
    ),
    (
        "ambition_platformer2d::content::sprite_reload::SpriteSheetWatch",
        "developer file watch over the published sprite tree: modification times on disk, the parsed sheet table that waits and the last refusal, read and written only in Update by `take_what_the_watch_found` and `publish_the_staged_sheets_between_sessions`, which run no simulation; it publishes a sheet generation only where no session is live and no route prepares one. Rewinding it would stage a table it already published",
    ),
    (
        "ambition_platformer2d::content::sprite_reload::SpriteSheetWatchPolicy",
        "host file-watch configuration, read only when SpriteSheetReloadPlugin is built; it selects native I/O systems and is never read by simulation. Sheet publication still waits for the session boundary",
    ),
    (
        "ambition_platformer2d::content::sprite_reload::SheetDerivedRestaters",
        "a list of functions filled while the App is built and only read after: the restaters a sheet publication runs, in `publish_the_staged_sheets_between_sessions`, which runs in Update and only where no session is live. It holds no game state; rewinding it would change nothing",
    ),
    (
        "ambition_platformer2d::game_assets::sheets::PendingFxSheets",
        "presentation: the effect sheet pages waiting to load after a sheet reload or a visual quality change, read and written only in Update by `converge_effect_sheets`, which runs no simulation; a playing effect keeps its page. Rewinding it would re-request pages already swapped in",
    ),
    (
        "ambition_characters::action_scheme::NativeTechniqueRoutes",
        "the techniques a native plugin executes, declared while the App is built and only read after, by the technique link that admits a start or a reload. It holds no game state; rewinding it would change nothing",
    ),
    (
        "ambition_extension_host::reload::CandidateLinks",
        "a list of functions filled while the App is built and only read after: the links `stage_module_changes` runs over a module candidate before admitting it. It holds no game state; rewinding it would change nothing",
    ),
    (
        "ambition_extension_host::reload::SchemaArrivalAdopters",
        "a list of functions filled while the App is built and only read after: the adopters a module publication calls with the schema keys that arrived. It holds no game state; rewinding it would change nothing",
    ),
    (
        "ambition_platformer2d_shared_tangle::action_results::cancellation::ActionDomains",
        "each action domain's cancellation policy and declared outcomes, set during plugin installation and only read after; domain queues and mailboxes own all pending work and rollback state",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::session_mirror::SessionMirrors",
        "the types declared with `reset_with_each_session`, filled while the App is built so a resource with two installers is reset once. Nothing writes it after the build and no system reads it; it holds no game state",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::session_mirror::SessionDomains",
        "the domains whose session part is declared (`declare_session`), filled while the App is built so a domain with several installing plugins is declared once. Nothing writes it after the build and no system reads it; it holds no game state",
    ),
    (
        "ambition_platformer2d_shared_tangle::in_tick_messages::WatchedChannels",
        "a list of functions filled while the App is built: the head and tail marks of each watched channel. The two marker systems take it out, call each function and put it back in the same system run, so it is the same before and after. The windows that the marks write are their own resources. It holds no game state; rewinding it would change nothing",
    ),
    (
        "ambition_durable_sections::SectionWorkInstalled",
        "a unit marker inserted while the App is built, so the sets of the save sections are configured once. Nothing writes it after the build and no system reads it; it holds no game state",
    ),
    (
        "ambition_platformer2d_runtime::external_effects::ExternalEffectFamilies",
        "a list of functions filled while the App is built: one step per quarantined effect family and phase (open, journal, release, discard). Each pass takes a family's step out of the list, runs it on the world and puts it back in the same system run, so the list is the same before and after every pass. The journals the steps write are their own resources. It holds no game state; rewinding it would change nothing",
    ),
    (
        "ambition_platformer2d_shared_tangle::host_intents::HostIntentTypes",
        "a list of functions filled while the App is built: the release and prune step of each registered host-intent type. Each pass takes a step out, runs it and puts it back in the same system run, so the list is the same before and after every pass. The intents the steps act on are their own resources. It holds no game state; rewinding it would change nothing",
    ),
    (
        "ambition_app::app::movement_defaults_watch::MovementDefaultsWatch",
        "developer file watch: the modification time of the movement defaults on disk and a write count, read and written only in Update by `watch_movement_defaults`, which runs no simulation; the tuning it writes goes to `EditableMovementTuning` and reaches the simulation only through the admitted developer-edit proposal. Rewinding it would write a saved file again",
    ),
    (
        "ambition_platformer2d_core::movement::tuning::MechanicalEditAdmission",
        "host-side answer about the live timeline, decided in PreUpdate before RunGgrsSystems and consumed in the same chain; rewinding it would hand a frame an answer about a timeline that no longer exists",
    ),
    // ⭐ INSTALL-TIME DECLARATION, AND STRUCTURALLY SO. It is written once, in
    // `combat_schedule::install_technique`, by the statement that adds a
    // technique's handler system, and NOTHING in the simulation writes it — a
    // rewind restoring it would restore the same table it already holds. What it
    // records is which capabilities this build installed, which cannot change
    // while the build runs.
    // ⭐ PREPARATION OUTPUT, not simulation state. It records which authored
    // effects the barrier refused, is written once when the cast is folded, and
    // is never touched by a tick — a rewind restoring it would restore the same
    // list it already holds. It exists so the refusal is an inspectable fact
    // rather than only a log line.
    // ⭐ THE EXTENSION HOST (fast-iteration I4). Its one piece of simulation
    // state is `BodyRecords`, a rollback-registered component. Everything else
    // is either composition data fixed at admission or a queue that is filled
    // and drained inside one phase of one tick, so it is empty at every
    // snapshot boundary and a rewind has nothing to restore.
    (
        "ambition_extension_host::AdmittedExtensions",
        "composition data: the sealed admission, inserted at Plugin::finish or the first tick and replaced only by a developer reload's publication in the PreUpdate MechanicalEditSet chain (before RunGgrsSystems); never written by the simulation",
    ),
    (
        "ambition_extension_host::ExtensionGeneration",
        "generation metadata (D6): the declared modules as text, a section of the prepared content identity; written at declaration (Plugin::build) and at a reload's publication in the PreUpdate MechanicalEditSet chain, never by the simulation",
    ),
    (
        "ambition_extension_host::ExtensionSchedule",
        "composition data: the schedule label the host was added to; written at build only",
    ),
    (
        "ambition_extension_host::ExtensionComposition",
        "composition data: the offers and declared modules admission was made from, kept so a developer reload can re-admit; written at admission and at a reload's publication in the PreUpdate MechanicalEditSet chain, never by the simulation",
    ),
    (
        "ambition_extension_host::reload::StagedModuleReplacement",
        "host-side reload candidate: staged in PreUpdate MechanicalEditSet::Propose and spent in ::Publish, before RunGgrsSystems, so it is outside the rollback window by construction like PendingMechanicalEdits",
    ),
    (
        "ambition_extension_host::exec::InstalledPortCodecs",
        "composition data: the installed observation projections and request decoders, frozen at admission",
    ),
    (
        "ambition_extension_host::admission::PortNames",
        "composition data: the names authors write for the ports, read only for the text of a refusal; written at build only",
    ),
    (
        "ambition_platformer2d::title_screen::look::TitleLook",
        "content: how the title screen looks, stated at build or by a content reload; the simulation neither reads nor writes it",
    ),
    (
        "ambition_extension_host::tables::ScriptTables",
        "content: the rows that modules read, stated at build and again by a reload's publication in the PreUpdate MechanicalEditSet chain (before RunGgrsSystems); never written by the simulation",
    ),
    (
        "ambition_extension_host::ask::ConditionLines",
        "composition data: three functions that prepare and answer a condition line, installed at build only; each answer is read from the world on the tick that asks",
    ),
    (
        "ambition_extension_host::exec::ScopePace",
        "composition callback: each invocation reads canonical room pace and membership; the captured SystemState holds ECS access metadata",
    ),
    (
        "ambition_extension_host::exec::ExtensionInvocations",
        "intra-phase queue: trigger adapters fill it in ExtensionSet::Collect and run_phase drains every entry of that phase in ExtensionSet::Invoke of the same tick, so it is empty at every snapshot boundary",
    ),
    (
        "ambition_extension_host::exec::ExtensionOutbox",
        "intra-phase queue: run_phase fills it in ExtensionSet::Invoke and the request adapters drain it in ExtensionSet::Lower of the same tick, so it is empty at every snapshot boundary",
    ),
    (
        "ambition_extension_host::exec::ExtensionFaults",
        "diagnostic: counts faulted invocations for a developer; nothing in the simulation reads it",
    ),
    (
        "ambition_characters::prepared::AuthoredAdmissionRefusals",
        "preparation output: which authored effects the barrier refused; written once at the preparation barrier and never by the simulation",
    ),
    (
        "ambition_combat::technique::InstalledTechniques",
        "install-time declaration of which technique handlers this composition added; written once at plugin build and never by the simulation",
    ),
    (
        "ambition_sprite_sheet::prop_sheets::PropSheets",
        "install-time declaration of which prop sheets this composition's content registered; written at plugin build, read when `GameAssets` is built, and never by the simulation",
    ),
    // ⛔⛔ **CONTENT SELECTION, AND REWINDING IT WOULD UNDO A RELOAD.** This
    // names WHICH prepared pack the App answers from (fast-iteration I3 step 1).
    // It is inserted at composition and replaced only by a developer reload —
    // never by a tick — and a rewind restoring the previous selection would
    // silently put the old move tables back while the published cast stayed
    // revised: two authorities for "what content is running", which is the exact
    // thing App-scoped selection exists to collapse.
    //
    // ⚠ IT CAN CHANGE MID-SESSION, unlike the three above, and that is WHY the
    // waiver is the right classification rather than an accident of it. The
    // change is a session-level authoring operation that republishes the cast
    // under a NEW `CharacterCatalogGeneration`; rollback state is what a TICK
    // writes, and nothing here is.
    (
        "ambition_content::pack::SelectedContentPack",
        "content selection: which prepared pack this App answers from; replaced only by a developer reload at a session boundary, never by a tick, and rewinding it would restore old move tables under a revised cast",
    ),
    // ⭐ THE MARKER BESIDE THE SELECTION: "the first consumer has read the
    // selection". It is inserted by `pack::select` (build time) and never
    // removed, so `select_pack` of a different pack afterwards is refused and
    // the App cannot answer from two packs. A tick writes nothing here, and a
    // rewind that cleared it would re-open the late-selection split the seal
    // exists to close (installed families from one pack, the selection from
    // another).
    (
        "ambition_content::pack::SelectionSealed",
        "marker that the App's selected content pack has been read by its first consumer; inserted at composition and never changed by a tick, and rewinding it would re-open the late-selection split it closes",
    ),
    // ⭐ THE SAME KIND OF FACT AS THE TWO ABOVE, one step over: a composition
    // DECLARING that it closes the preparation barrier with an admission check,
    // so `CharacterPreparationPlugin`'s unchecked backstop stands down. Inserted
    // during `build`, read during `finish`, and never touched by a tick.
    (
        "ambition_characters::prepared::ChecksAuthoredEffectsAtTheBarrier",
        "install-time declaration that this composition closes the preparation barrier through the CHECKED road; inserted at plugin build, read at finish, never by the simulation",
    ),
    // ⛔⛔ A DIAGNOSTIC COUNTER, AND REWINDING IT WOULD BE THE BUG. It records
    // how many damageable bodies were observed and how many were still
    // unidentified a tick after becoming damageable — an observation about what
    // the simulation DID, not a fact the simulation reads. A rewind restoring it
    // would erase observations that genuinely happened, and re-simulation would
    // then re-count them; neither direction is a state a peer needs to agree
    // about, because nothing reads it back.
    //
    // ⚠ IT IS DELIBERATELY OUTSIDE THE ENVELOPE RATHER THAN ACCIDENTALLY SO. A
    // counter inside it would make two peers disagree about a NUMBER OF
    // OBSERVATIONS while agreeing about the world, which is a desync report
    // about the observer.
    (
        "ambition_platformer2d_runtime::sim_identity::BodyIdentityCensus",
        "diagnostic counter of damageable bodies still lacking identity; an observation ABOUT the simulation that nothing reads back, and rewinding it would erase observations that happened",
    ),
    // ⛔ THE SAME SHAPE AS THE CENSUS ABOVE, AND WAIVED FOR THE SAME REASON.
    // It counts bodies the identity SWEEPER declined to name — `ensure_sim_id`'s
    // `(None, None)` arm — over `BodyKinematics`, a wider population than the
    // damageable pair above. Both are observations about what the simulation
    // DID, and nothing reads either back.
    //
    // ⚠ IT IS A DIFFERENT SUBJECT, NOT A DUPLICATE. One asks whether each
    // construction ROAD produced identified bodies; this asks whether a body the
    // sweeper SKIPPED is nameable. A waiver that covered "the identity census"
    // as one thing would hide the day the second one starts counting.
    (
        "ambition_platformer2d_runtime::sim_identity::UnmintedBodyCensus",
        "diagnostic counter of body-OBSERVATIONS the identity sweeper declined to name — the sweeper re-judges every body every tick, so this is not a headcount; an observation ABOUT the simulation that nothing reads back, and rewinding it would erase observations that happened",
    ),
    // ⛔⛔ THE EAGER COMMIT'S DEBT TO THE DOMAINS, AND IT MUST NEVER SURVIVE A
    // FRAME. `commit_ready_room_transition_system` is an ordinary system and the
    // checkpoint domain restore is exclusive, so the commit names the intent it
    // just landed and an exclusive system CHAINED immediately after it takes the
    // value and applies it. One writer, one reader-and-clearer, one run of the
    // sim schedule between them.
    //
    // ⭐ REGISTERING IT WOULD BE THE BUG. A rewind restoring a set value would
    // re-apply a restore to a world that had moved on, and a rewind CLEARING one
    // could only do so between two chained systems, which cannot happen. What
    // makes this safe is the chain, not a snapshot — see the type's own doc.
    (
        "ambition_platformer2d_runtime::room_transition::commit::CommittedRoomTransitionRestore",
        "set and consumed inside one run of the sim schedule by two chained systems; a value that survived a frame here would be a restore waiting to be applied to a world that had moved on",
    ),
    // ⛔⛔ THE CROSSING THIS FRAME STAGED, WAITING ON ITS PUBLICATION'S VERDICT —
    // and it must never survive a frame either, for exactly the reason above.
    // The eager commit builds the candidate room and hands the staged crossing to
    // the exclusive finalizer CHAINED immediately after it, which asks the exact
    // publication whether it published and then either applies every effect that
    // means the crossing happened or cancels the transaction. One writer, one
    // reader-and-clearer, one run of the sim schedule between them.
    //
    // ⭐ REGISTERING IT WOULD BE THE BUG, in the same shape: a rewind restoring a
    // staged crossing would finalize it against a world that had moved on, and it
    // holds a `PublicationHandle`, which is host-local control-plane identity and
    // must never enter a checksum.
    (
        "ambition_platformer2d_runtime::room_transition::commit::PendingRoomTransitionFinalize",
        "set and consumed inside one run of the sim schedule by two chained systems; it carries a host-local PublicationHandle, which is control-plane identity and never canonical rollback state",
    ),
    // ⛔⛔ A10.5's CANDIDATE SESSION CONTROL PLANE, and neither is simulation
    // state. The SLOT holds the one session this provider has prepared and not
    // yet adopted — its ECS half lives under the candidate's own scope, hidden,
    // and is rollback-accounted there like any other entity; what is in the
    // resource is a host-local `Entity`, a `SessionScopeId`, a
    // `ShellActivationId` and a `PublicationHandle`, none of which may ever enter
    // a checksum. The EVALUATOR is a `SystemId` registered once at plugin build
    // and never written again.
    //
    // ⭐ A rewind restoring either would be meaningless: shell routing does not
    // rewind, so a restored candidate would describe an activation decision the
    // shell has already taken or abandoned.
    (
        "ambition_platformer2d_provider::lifecycle::CandidateSessionSlot",
        "the one prepared-and-unadopted candidate session: host-local control plane (an Entity, a scope id, an activation id, a PublicationHandle), written by shell routing which does not rewind",
    ),
    (
        "ambition_platformer2d_provider::lifecycle::CandidateSessionGateEvaluator",
        "a SystemId registered once at plugin build for the shell activation gate; never written again",
    ),
    // SOMEBODY ASKED TO STOP A MATCH, and this one is waived because rewinding
    // it would LOSE the request rather than preserve it.
    //
    // ⛔⛔ THE ASK IS MADE OUTSIDE THE SIMULATION — a shell menu — so a
    // resimulation cannot re-make it. ⛔ A `MatchAbandoned` message registered
    // with `clear_message_on_rollback` cannot carry it either: the backend
    // `.clear()`s the buffer, so an Exit Match consumed on a speculative frame is
    // GONE after a rewind. Snapshotting it fails the same way from the other
    // side.
    //
    // ⭐ WHAT SURVIVES BOTH is a latch that does not rewind and NAMES ITS MATCH:
    // a rewind leaves the ask standing so the resim reaches the same verdict,
    // and the next match ignores it because the instance differs. The scoping is
    // pinned by `stocks::a_stop_request_ends_the_match_it_names_and_no_other`.
    (
        "ambition_platformer2d_runtime::stocks_match::MatchAbandonRequest",
        "an ask made outside the sim cannot be re-made by a resim; it is scoped by MatchInstance instead of rewound",
    ),
    // The condition catalog: which questions the installed domains can
    // answer, and the function that answers each.
    //
    //  IMMUTABLE ONCE THE SIMULATION STARTS, AND STRUCTURALLY SO. `publish` is
    // private to its module; the only way in is `PublishCondition` on `App`, and
    // a tick holds a `World`, never an `App`. So a rewind restoring this would
    // restore a byte-identical value — there is no timeline in which the set of
    // questions the engine can answer differs.
    //
    //  this waiver is about the CATALOG, not about answers.
    (
        "ambition_authored_logic::ConditionCatalog",
        "published during plugin build only; `publish` is private and a tick has no `App`",
    ),
    // The command catalog: which verbs the installed domains can perform,
    // and the function that performs each.
    //
    //  THE SAME STRUCTURAL ARGUMENT, and this is the half where it had to be
    // made before anything was built. `publish` is private, the only way in is
    // `PublishCommand` on `App`, and a tick holds a `World`.  a command
    // registry a system could write to IS rollback state, and then every
    // authored verb in the game joins the snapshot.
    //
    //  and `run` is private too, which is a different claim from this waiver
    // but the reason the waiver is not merely true: nothing can perform a
    // command out of `AuthoredCommandSet`, so there is no timeline in which the
    // catalog and the world disagree about what happened.
    (
        "ambition_authored_logic::commands::CommandCatalog",
        "published during plugin build only; `publish` is private and a tick has no `App`",
    ),
    // Every game's rules for the rooms it governs (ADR 0033): its death rules
    // (how long a death holds, and the roster question that decides a level
    // reset) and its dormancy rule (how near an observer keeps a hostile
    // thinking) — one declaration per game and kind, keyed by its rooms.
    //
    // AUTHORED CONSTANTS, stated once when each game's plugin is built and never
    // written by any system. A rewind cannot change what a game's rules are —
    // rewinding them would be rewinding the ruleset itself, not the simulation
    // it governs. The state the rules PRODUCE (`DeathInterlude`, `OutOfPlay`)
    // is per-body and IS registered, in the combat domain.
    //
    // It would NOT survive a resolved-rules resource written each tick from the active room —
    // which is why the resolution is a `SystemParam` that stores nothing rather than a derived
    // global.
    (
        "ambition_platformer2d_world::scoped_rules::DeclaredRules<",
        "authored rules stated at plugin build; the state they produce is registered per body. \
         The one runtime writer is the content reload restating a pack's rules (the fighter \
         ladder), which the publication boundary refuses while a timeline is live, so no tick \
         a rewind can reach changed them",
    ),
    // The rollback localizer's own state: the probe table and its audit ledger.
    //
    // Diagnostic instrumentation ABOUT the rollback, not state the rollback
    // reproduces. The probe table is built once at plugin registration and never
    // mutated by gameplay; the audit is inert unless a diagnostic test enables it,
    // and rewinding a measurement of the rewind is meaningless — it would erase
    // the very record being compared.
    //
    // Waived rather than exempted: this sweep caught the localizer the moment it
    // was added, which is the sweep working correctly on its own author.
    (
        "ambition_platformer2d_rollback_ggrs::probes::",
        "rollback diagnostics: measures the rewind, is not reproduced by it",
    ),
    // Whether the twintrack spacetime MINIMAP is showing. A viewer's toggle
    // over a 3D diagram of worldlines the simulation already computed — the
    // diagram READS the experiment, and nothing in the experiment reads the
    // diagram.
    //
    // Rewinding it would rewind a UI preference: press M during a prediction
    // window and the minimap would blink back closed when the frame resimulated,
    // which is the panel fighting the person using it. The same argument the
    // sheet-decode waiver below makes — presentation state a checksum cannot see,
    // because no body's collision, health or moves depend on it.
    (
        "ambition_demo_twintrack::spacetime_3d::SpacetimeMinimapState",
        "presentation toggle for a read-only diagram; rewinding it would fight the viewer",
    ),
    //  The two relativity READ MODELS, and the reason is not "presentation"
    // but REPUBLICATION. Both are recomputed every frame in `Update` from
    // `SpacetimeCoordinateTime2d` and canonical `BodyKinematics` — no
    // accumulator, no entity, nothing carried between frames. A restored value
    // is overwritten before anything reads it, so rewinding them is not harmful,
    // it is a no-op with a cost.
    //
    //  waived rather than DECLARED DERIVED, deliberately. A derived
    // declaration's reason string is hashed into `schema_fingerprint`, so it
    // would put a demo's exhibit into the engine's wire format and owe a version
    // bump every time somebody reworded it. `RelativisticOpticalView2d` is
    // declared derived because it lives in an ENGINE crate and the simulation
    // reads it; these two live in a demo and only the two split-screen panes do.
    (
        "ambition_demo_twintrack::dual_observer::TwinTrackDualObserverView",
        "republished each frame from coordinate time and kinematics; a rewind cannot \
         change what the next frame recomputes",
    ),
    (
        "ambition_demo_twintrack::light_pulse::TwinTrackLightPulseView",
        "republished each frame from the emission event and the invariant speed; \
         holds no accumulated state a rewind could corrupt",
    ),
    // The engine character-art load pipeline (§7.1). Which SHEETS have been
    // decoded is presentation, not simulation: a body's collision, health, and
    // moves are identical whether its art arrived or it is drawing the marked
    // placeholder, so rewinding a decode would change nothing a checksum can see.
    //
    // Re-triggering is safe by construction rather than by luck. A rollback that
    // re-inserts `CharacterForm` marks it `Changed`, so the demand system asks
    // again; `request` is idempotent, decoding an already-decoded sheet is a
    // no-op, and demand order is a `BTreeSet`. If materialization ever gains a
    // gameplay consequence — art-derived hitboxes would be exactly that, and
    // §4.11 forbids it for this reason — this waiver becomes wrong.
    (
        "::materialization::CharacterLoadStates",
        "character art load bookkeeping; decoded-ness has no simulation consequence",
    ),
    (
        "::load_demand::CharacterLoadDemand",
        "which sheets have been ASKED for; idempotent, and a decode has no simulation consequence",
    ),
    (
        "::materialization::CharacterMaterializationService",
        "the art materializer seam itself; holds no per-frame simulation state",
    ),
    (
        // The resource and its reason are unchanged; only its address is.
        "::prepared::PreparedCharacterRegistry",
        "prepared authored definitions; immutable within a session and bound by PreparedContentIdentity",
    ),
    (
        //  ALSO REPATHED, and by the same crate move as the entry above — the
        // staging lifecycle followed the fold down to `ambition_characters` so
        // the fold could stop being public. The
        // resource and its reason are unchanged; only its address is.
        "::prepared::StagedCharacterOverrides",
        "preparation-private staging input, resolved before the session's first simulated frame",
    ),
    // The ROSTER, not the activation. It is authored by whoever entered the
    // route, before the match exists, and seating only reads it — so a rewind
    // inside a match cannot move it. `ActiveMatch`, which IS written from inside
    // the sim schedule, is registered rather than waived.
    (
        "ambition_match::staging::MatchParticipantRoster",
        "the match's authored request; written at route entry, read-only for the match's life",
    ),
    // The PLAN, and it is deliberately not rollback state — `prepared_match.rs`
    // argues this at length in its own header. Registering it would DELETE it on
    // a rewind to before it was decided and leave activation with nothing to
    // replay, which is the opposite of the invariant it exists to serve: the
    // receipt (`ActiveMatch`) and the bodies rewind, and the same immutable plan
    // rebuilds the same cast. A plan that changed would be a different match.
    (
        "ambition_platformer2d_shared_tangle::markers::FramedCast",
        "presentation projection: WHAT THE CAMERA LOOKS AT when nothing local is \
         driving a body. Rebuilt in `Update` from the live seats every frame it \
         changes, never read by simulation, and a rewind that restored an older \
         cast would aim the camera at bodies the restored frame does not have",
    ),
    (
        "ambition_match::prepared::PreparedMatch",
        "the resolved match DECISION, made once before the fighters exist and \
         never written from inside the sim. Rewinding it would remove what \
         activation replays FROM",
    ),
    (
        "ambition_match::prepared::MatchPreparationProblems",
        "the refusal that answers an unpreparable roster; published beside the \
         plan, on the same pre-session decision",
    ),
    // Under a rollback host `detect_room_transition_system` DEFERS the crossing to the
    // confirmed-frame boundary (`PendingLifecycleCommit`) precisely so this multi-tick load machine
    // never engages on a speculative frame — the policy predates the move and is why it was never
    // rollback state. If a transition ever starts on a predicted frame, this waiver is wrong and
    // the resource has to be registered, not re-justified.
    (
        "::room_transition::loading::RoomTransitionLoadState",
        "transition transactions are deferred to confirmed frames",
    ),
    // Monotonic identity for the CONTENT inputs a room plan assumes. Content is
    // immutable within a session and a change invalidates the session, so
    // resimulation cannot move this.
    (
        "::room_transition::loading::RoomTransitionContentEpoch",
        "content identity, not simulation state",
    ),
    // A cache of prepared, immutable artifacts keyed by that same identity. A
    // stale entry is refused by `promote`, so the only cost of getting it wrong
    // on a rewind is a miss and a rebuild.
    (
        "::room_transition::prefetch::RoomConstructionPlanPrefetch",
        "speculative cache of immutable plans; a miss is safe",
    ),
    // Authored, immutable-by-contract content bound by PreparedContentIdentity;
    // a changed generation invalidates the GGRS session before the next frame.
    // Which shell route Ambition's seating plan belongs to: set once when the
    // provider declares its seating, read by the host system that restates the
    // plan when the join setting changes (`Update`, outside the rollback
    // window). The plan it feeds reaches the simulation only as the decided
    // session seating, which a change rebuilds the local session from.
    ("ambition_boss_encounter::catalog::", "authored boss catalog"),
    // The pause menu's equipment page order, published from the pack by the
    // content reload; only the menu reads it.
    ("ambition_content::inventory_layout::InventoryGridLayout", "authored menu layout"),
    //  `CharacterRoster` and `CharacterRosterRegistry` WERE WAIVED HERE and
    // the types are DELETED (AC6.1). A waiver answers a checker's question
    // about something that exists; two entries naming nothing answered nothing,
    // and this list is exactly where that goes unnoticed.
    (
        "::actor::character_catalog::",
        "authored character catalog family",
    ),
    (
        "::authored_volumes::AuthoredAttackVolumeResolver",
        "authored attack volumes",
    ),
    (
        "ConstructionRegistry<",
        "recipe identity registry, frozen at content preparation",
    ),
    ("PlacementLoweringRegistry<", "authored lowering registry"),
    (
        "::content_staging::RoomContentStagingRegistry",
        "authored staging seam",
    ),
    (
        "::visual::ProjectileVisualCatalog",
        "authored projectile visuals",
    ),
    // So a sentence that was true about three `String`s was answering for an f32 timer nobody
    // rewound, and the string-keyed `HashMap` it lived in is invisible to the entity-scoped sweeps,
    // which is why no instrument said so.
    //
    // The phase now lives in `GatePortalPhases`, registered as
    // `resource.gate_portal_phases`. What is left here really is authored: it is
    // written once by the content plugin that authors a portal and never again.
    //  and it must NOT be registered — that plugin runs in `Update` behind a
    // one-shot `installed` flag that is itself waived, so a rewind past the
    // populate would restore an empty registry nothing ever refills.
    (
        "::gate_portal::GatePortalRegistry",
        "authored portal configuration — switch id and sprite names, written at \
         composition time from the pack's `gate_portals.ron` and restated only by \
         the reload transaction, at its publication boundary. The live phase it \
         used to carry is rollback state and moved to `GatePortalPhases`",
    ),
    (
        "::door_lock::DoorLockRegistry",
        "authored door locks, by loading zone (`door_locks` rows), written at \
         composition time and restated only by the reload transaction. How far \
         open each lock is lives in `DoorLockPhases` (`resource.door_lock_phases`)",
    ),
    (
        "::wells::ItemWellRegistry",
        "authored item wells, by prop kind (`item_wells` rows), written at \
         composition time and restated only by the reload transaction",
    ),
    (
        "::door_lock::DoorLockWants",
        "derived each tick: `ask_door_lock_conditions` asks every lock's condition \
         of the rollback state (the save, the world) and the phase tick reads the \
         answers in the same tick, so a restore never needs them",
    ),
    (
        "::gate_network::GateNetworkCatalog",
        "the authored gate network (`gate_network.ron`): addresses, facilities and \
         rings, written at composition time and restated only by the reload \
         transaction, at its publication boundary. The live links and the open \
         terminal are rollback state, in `GateNetworkState`",
    ),
    (
        "ambition_content::gate_network::GateWordsResource",
        "what a terminal shows of the dialed chevrons (`gate_network.ron`), written \
         at composition time beside `GateNetworkCatalog` and restated only by the \
         reload transaction, at its publication boundary",
    ),
    (
        "ambition_content::gate_network::GateDirectoryResource",
        "what Ambition's terminals list (`gate_directory.ron`), written at \
         composition time and restated only by the reload transaction, at its \
         publication boundary",
    ),
    (
        "ambition_content::start_profile::AppliedStartProfile",
        "the start profile the host applied (`start_profiles.ron`), written once \
         before the plugins build and never written again; the gate directory's \
         reload reads it",
    ),
    (
        "ambition_platformer2d_world::rooms::gate_network::GateAddressRule",
        "the game's address spelling, a function the game inserts at composition; \
         never written again",
    ),
    (
        "ambition_platformer2d_core::crush::CrushPolicy",
        "the game's authored crush policy, inserted at composition from its \
         gameplay defaults; never written while the game runs",
    ),
    ("::world_manifest::WorldManifest", "authored world manifest"),
    (
        "::day::DayCycle",
        "authored day cycle — a game's day length and where its phases begin, \
         inserted by the game's content plugin and restated only at a content \
         reload's publication boundary. The time of day itself is rollback \
         state: `resource.day_clock`",
    ),
    (
        "::project::ActiveLdtkProject",
        "authored LDtk project; hot reload restarts the session",
    ),
    (
        "ambition_platformer2d_assets::gameplay_defaults::Platformer2dGameplayDefaults",
        "authored data-spec value",
    ),
    (
        "::provider::AmbitionPreparedWorld",
        "prepared-content value handed to the provider lifecycle",
    ),
    (
        "::lifecycle::OpenPreparationRequests",
        "the shell's preparation requests that no provider has answered; load machinery, empty while a session runs",
    ),
    (
        "::world_preparation::AmbitionWorldBuild",
        "the background build of Ambition's world before its session exists; removed when the world is installed",
    ),
    (
        "::world_preparation::AmbitionWorldRequest",
        "the host's request to prepare Ambition's world when its route is selected; removed when the world is prepared",
    ),
    (
        "::hot_reload::WorldSourceHotReload",
        "dev hot-reload machinery; a commit restarts the GGRS session",
    ),
    (
        "ambition_platformer2d_provider::world_reload::WorldReloadSources",
        "each world provider's file list and reader function, declared while the App is built and only read after, by the developer reload in Update. It holds no game state; rewinding it would change nothing",
    ),
    // Settings and tuning: forward-only knobs, not per-frame simulation state.
    ("::settings::UserSettings", "user settings, forward-only"),
    // ⚠ **THE THIRD NARROWING OF THE WAIVER ABOVE, AND THE LAST ONE SIMULATION
    // READS.** `apply_player_hit_events`, `charge_projectile_input` and
    // `apply_feature_hit_events` each held `Res<UserSettings>` — the whole
    // persisted, menu-mutable resource — inside the simulation schedule. They now
    // read TWO f32s. With this and `SeatControlFrameModes`,
    // `scripts/measure/measure_user_settings_in_simulation.py` reports ZERO simulation
    // readers of `UserSettings`.
    //
    // The two f32s change only through the mechanical-edit chain (`Q120`): the
    // settings propose, and `publish_player_damage_policy` writes the policy
    // when the timeline admits it, before the advance. A local timeline is
    // rebased on the new policy and a foreign one refuses, so a resimulation of
    // frame N reads the policy frame N had. Whether the policy is match-wide or
    // per participant (`Q127`) changes the shape of this resource, not the road.
    // ⭐ THE EDITOR MIRROR, NOT THE AUTHORITY — and that is the whole point of it.
    // `FeelTuning` is waived below as forward-only feel
    // tuning; this resource is what the INSPECTOR writes, and it reaches that
    // authority only through `MechanicalEditSet::Publish` with the timeline's
    // admission. Simulation never reads it. Same status as every other editable
    // mirror: developer-tool state, not per-frame simulation state.
    (
        "::feel::EditableFeelTuning",
        "the developer-editable mirror of the feel tuning; the inspector writes \
         THIS and an admitted publisher copies it into the monolith, so it is \
         editor state that simulation does not read",
    ),
    (
        "::reload::PublicationGateEvaluator",
        "the SystemId of the content-publication activation gate, registered once \
         at plugin build and never written again. It is a handle to a system, not \
         a mechanical value -- the shell runs it to ASK whether this route may \
         activate, and rewinding a handle would be rewinding the question rather \
         than any answer",
    ),
    (
        "ambition_damage::PlayerDamagePolicy",
        "the two damage scalars from user settings. One admitted publisher \
         writes them, in `MechanicalEditSet::Publish` before the advance, so \
         a change stops and rebases a local timeline or waits behind a foreign \
         one (Q120), and no resimulated frame reads a policy its timeline did \
         not have",
    ),
    (
        "ambition_platformer2d_core::developer_powers::DeveloperPowers",
        "the developer's god-mode powers. One admitted publisher writes them, \
         in `MechanicalEditSet::Publish` before the advance, as for the damage \
         policy, so no resimulated frame reads powers its timeline did not have",
    ),
    (
        "ambition_platformer2d_core::developer_powers::ProposedDeveloperPowers",
        "the developer tools' proposal for the god-mode powers; the publisher \
         copies it into `DeveloperPowers` when the timeline admits it, so \
         simulation does not read it",
    ),
    (
        "ambition_damage::ProposedPlayerDamagePolicy",
        "the settings' proposal for the damage policy; the publisher copies it \
         into `PlayerDamagePolicy` when the timeline admits it, so simulation \
         does not read it",
    ),
    // ⚠ **THE SAME WAIVER, NARROWED ON PURPOSE — AND IT IS NOT YET THE FIX.**
    // Four simulation systems used to evaluate
    // `UserSettings.gameplay.resolved_movement_frame_mode()` themselves, which
    // put the whole 30-field persisted resource inside deterministic simulation
    // under the waiver directly above. That expression is now evaluated ONCE, at
    // input capture, into this four-row table — so what simulation reads is two
    // enum fields per seat from one writer instead of a menu-mutable settings
    // blob from four readers.
    //
    // ✔ **CLOSED 2026-09-16, AND THE WAIVER SURVIVES FOR A DIFFERENT REASON THAN
    // IT WAS WRITTEN FOR.** What was open: the table was read DURING simulation,
    // so a resimulation of frame N interpreted frame N's stick under whatever
    // policy held now. Four `Res<SeatControlFrameModes>` parameters are gone from
    // the simulation schedule; the seat's policy rides `ControlFrame`, which GGRS
    // replays per frame, so a resimulation reads the mode its frame was CAPTURED
    // with. `CONTROL_FRAME_WIRE_IDENTITY` moved 1 -> 2 for the new field and the
    // rollback schema did not move at all, because the dump records
    // `derived.control_frame`'s TYPE and not its fields.
    //
    // ⚠ THE OTHER REPAIR IS STILL AVAILABLE AND WAS NOT TAKEN. The 2026-09-13
    // review said capture should resolve the semantic DIRECTION so simulation
    // sees no mode. That is not behaviour-preserving: `resolve_input` reads the
    // CURRENT gravity basis for two of its three modes and both shipped defaults
    // are `ScreenRelative` under a `WorldFixed` camera, so baking a direction at
    // capture resolves the DEFAULT player's gestures against a stale basis at
    // every gravity flip. Carrying the mode keeps the basis live.
    //
    // ⛔ SO WHY IS THIS STILL WAIVED? Because this guard's population is every
    // mutable Ambition RESOURCE, not the types simulation reads — removing the
    // entry reddens `every_mutable_ambition_resource_is_registered_derived_or_waived`
    // (measured, not assumed). The table remains as the capture-side projection
    // that answers "what is this seat's policy NOW", and nothing in the rewinding
    // schedule reads it any more.
    (
        "::control::SeatControlFrameModes",
        "capture-side projection of the seat's frame policy; simulation no longer \
         reads it — the policy travels on `ControlFrame` and is replayed per \
         frame, so a rewind cannot see a newer value",
    ),
    (
        "::movement::tuning::ActiveMovementTuning",
        "movement tuning, forward-only",
    ),
    (
        // The WAIVER's reason is unchanged because the decision is unchanged — feel tuning is still
        // a forward-only knob, not per-frame state. Only its address moved.
        "::feel::FeelTuning",
        "feel tuning, forward-only",
    ),
    (
        "::physics::PhysicsSandboxSettings",
        "physics settings, forward-only",
    ),
    ("::tuning::PortalTuning", "portal tuning, forward-only"),
    // Presentation state living in otherwise-simulation crates.
    (
        "::camera_ease::",
        "camera presentation: ease/shake state and tuning follow the presented pose",
    ),
    (
        "::shrine::ShrineActivationPulse",
        "shrine presentation pulse",
    ),
    (
        "::events::GameplayBanner",
        "HUD banner read model (its request message is cleared on rollback)",
    ),
    (
        "::avatar::trail::PlayerTrailEnabled",
        "trail visuals toggle",
    ),
    // Host, lifecycle, and bookkeeping: never advanced inside a GGRS frame.
    (
        "::rollback::registry::RollbackRegistry",
        "the registration contract itself",
    ),
    (
        "::rollback::room_snapshot::RoomSnapshotRows",
        "each registered row's room save and restore: filled at App build, never advanced in a frame",
    ),
    (
        "::rollback::resource_snapshot::ResourceSnapshotRows",
        "save and restore functions, written only when a resource is declared as the app is built",
    ),
    (
        "::lifecycle::session_messages::SessionMessageChannels",
        "the list of channels a session activation empties: filled at App build, read at the session edge",
    ),
    (
        "ambition_platformer2d_runtime::SimulationHost",
        "host composition mode, fixed for the session",
    ),
    (
        "::content_identity::ContentEpochSequence",
        "epoch allocator; mutated only by hot reload, which restarts the session",
    ),
    ("ambition_sim_schedule::SimSchedule", "schedule handle"),
    (
        "ambition_platformer2d_publication::stage::LastRoomConstructionCommit",
        "construction receipt: lifecycle evidence, not frame state",
    ),
    (
        "ambition_platformer2d_publication::transaction::",
        "construction transaction bookkeeping (verification record, live binding)",
    ),
    // Install-once content latches: set exactly once when the intro content
    // plugin installs its fragments, never advanced inside a GGRS frame.
    (
        "ambition_cutscene::CutsceneTriggerQueue",
        "narrative trigger seam. ⛔ **this reason was WRONG until 2026-08-06** and          said only *\"seen-flags in the rollback-registered AmbitionGameSave dedup          re-fires\"* — which assumes the trigger re-fires. It could not: the room          memory driving it was a `Local<Option<String>>` on a SIM system, and Bevy          locals are not rewound, so a rewind past a room entry left the local          claiming that room and resimulation emitted NOTHING. A seen flag cannot          deduplicate a re-fire that never happens (GPT 5.6 through `32eb27a`).          The memory is the room owner's          `ambition_platformer2d_world::rooms::RoomEntries` now, registered as          `session.room_entries`, so the queue's contents ARE regenerated from          rollback state on the restored timeline — which is the condition under          which a transient queue is legitimately transient, and it is now met          rather than assumed",
    ),
    (
        "::developer_hotkeys::DeveloperAction",
        "developer hotkey message",
    ),
    // Deliberate rollback exclusions, each with an in-code guard.
    (
        "::cut_rope::arena::CutRopeBossArenaState",
        "presentation: the arena's effects state; the rope's gate fires on every hit \
         and the script (rollback state) decides what a gate does",
    ),
    // It is a latch that BRIDGES TICKS: the choice is made while the last line is on screen and the
    // reset fires whenever the player dismisses it. It is written and cleared by the simulation now
    // and gated on the conversation authority rather than on `DialogState`, so it is registered
    // rather than excused. ── The SHIPPED composition's categories ────────────────────
    //
    // The sandbox sweep never saw these: it boots `Platformer2dSimHarness`, and
    // these live in the app and in provider compositions. The shipped-composition
    // sweep beside it found 64 unaccounted, and the first pass through them found
    // two REAL bugs (`BrokenBricks`, `SpentMonitors`, both registered now). What
    // is left sorts into a small number of categories, and these are them.
    //
    //  each is a MODULE family, which is the widest form this file allows and
    // the one that most easily rots. The test is whether a sim-authoritative
    // resource could plausibly be added to that module later. For a menu, a
    // developer overlay or a file path, no — the module name IS the argument. Any
    // family where the answer is "maybe" is deliberately absent below and stays
    // on the ceiling.
    (
        "ambition_app::menu::",
        "frontend menu state: cursor, tab, scroll, cached pages. Outside the          session; a rewind cannot reach it and would have nothing to say",
    ),
    (
        "ambition_dev_ui::",
        "The host owns developer input, overlays, editor previews and staged reloads. They observe the session or request a change outside the simulation.",
    ),
    (
        "ambition_platformer2d_core::movement::kernel::extension::MotionKernels",
        "The character catalog installs this immutable table of motion functions at startup. Each body's motion model holds its own state.",
    ),
    // THE OPENING BELL OUTRAN THE ART, and this is the instrument that says so.
    //
    // ⭐ NOTHING IN THE SIMULATION READS IT — grep-checkable, and the property the
    // waiver rests on: the only non-test reference outside `audit.rs` is the
    // `init_resource` that installs it. It is a monotone report (a name set, two
    // frame counters) written by `report_late_match_critical_art`, and its own
    // doc states the rule that keeps it out of the sim: it REPORTS, it never
    // GATES, because the bell is deterministic and asset loading is not.
    //
    // ⚠ AND SAY THE COST RATHER THAN IMPLY IT IS FREE: it is written in the sim
    // schedule, so a resimulated frame counts again and `unready_frames` /
    // `live_frames` over-count under a live rollback session. That makes them a
    // RATE-shaped instrument, not a frame ledger — acceptable only because no
    // gameplay decision reads them. ⛔ If anything ever does, this waiver is void
    // and the counters become rollback state.
    (
        "ambition_platformer2d_assets::materialization::audit::LateMatchCriticalArt",
        "a loading-punctuality instrument: monotone counters plus a name set, read          by no simulation system, never fed back into gameplay",
    ),
    (
        "ambition_platformer2d::world_flow::room_transition_presentation::",
        "the transition's own curtain/telemetry: what the player is shown WHILE a          room swaps, not what the room becomes",
    ),
    (
        "ambition_platformer2d::world_flow::room_transition_assets::",
        "which assets are staged and how far the prefetch got — a readiness          question about loading, never about the simulated world",
    ),
    (
        "ambition_platformer2d::world_flow::music_preparation::RoomMusicPreparation",
        "the same readiness question asked of music: which rooms' tracks are          wanted and the decode handles that keep them warm before a room          activates. Presentation-side asset retention in `Update`; no          simulation system reads it, and the music director reads the sim,          not this",
    ),
    (
        "ambition_platformer2d::world_flow::first_room_art::FirstRoomArtJobs",
        "the same readiness question asked of a shell route's FIRST room, BEFORE          it activates: per published session, the manifest being waited on and          how many updates it took. Loading work that finishes before any session          simulates; nothing in a session reads it",
    ),
    (
        "ambition_platformer2d::world_flow::first_room_cover::FirstRoomCover",
        "the curtain over a shell route's FIRST room until it is drawn: a phase,          an update count and a settled latch. It reads the sim tick and the          presentation's settling; no simulation system reads it",
    ),
    (
        "ambition_platformer2d_provider::lifecycle::FirstRoomArtContributor",
        "a marker inserted by `init_resource` at plugin build: THIS host answers          `prepare-first-room-art` itself. Composition identity, written once,          never taken mutably",
    ),
    (
        "ambition_content::presentation::",
        "content-side presentation (dialog layout/portrait playback, the deep          dream settings): draws the sim, never authors it",
    ),
    (
        "ambition_platformer2d_shared_tangle::gameplay_presentation::",
        "the presentation PROFILE stack: HUD declarations and readouts, safe-area          insets, control footprints, the resolved profile. Every one is a          statement about the display, and the display is not rewound",
    ),
    (
        "ambition_platformer2d_shared_tangle::construction::schema_catalog::ConstructionSchemaCatalog",
        "descriptor-only construction metadata assembled during composition and bound into prepared-content identity. It records which typed construction schemas this App was built with; simulation ticks do not mutate it, and rewinding it would change composition identity rather than restore world state",
    ),
    (
        "ambition_persistence::",
        "where this App keeps its files and what it last wrote. Disk, not world",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::session::",
        "the ROLLBACK DRIVER's own state — pending inputs, session status,          execution stats. This is the machinery doing the rewinding, and it is          the one thing a rewind must not rewind",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::registration::GgrsInstalledRegistrations",
        "backend-install idempotence bookkeeping: populated while rollback declarations are installed into the App, never by the simulation. Rewinding it would mutate which snapshot plugins the process believes are installed rather than restore world state",
    ),
    (
        "ambition_platformer2d_runtime::RollbackHostReady",
        "composition marker installed once by the selected rollback backend before the simulation runs. It says which host machinery this App was assembled with; no simulation tick can change that fact",
    ),
    (
        "ambition_platformer2d_shared_tangle::capability::InstalledCapabilities",
        "composition record: each capability's plugin declares itself while the App is built, and a profile check reads it. No simulation tick writes it",
    ),
    (
        "ambition_platformer2d_runtime::EngineRollbackStateDeclared",
        "the SECOND composition marker, and the reason it is a second one is the whole point: `RollbackHostReady` says a backend is installed, this says that backend declared the ENGINE'S rollback state. `GgrsBackendPlugin` publishes the first and not the second, which is correct for a capability host that composes no engine domains and a silent desync for one that composes the engine group -- so the engine foundation asserts on this rather than on readiness. Composition state like its neighbour: written once at build, and no simulation tick can change which plugins this App was assembled from",
    ),
    (
        "ambition_platformer2d_runtime::rollback::authority::ActiveRollbackAuthority",
        "the live rollback timeline's contract, generation, health, and the SessionScopeId that owns it. Host authority ABOUT whether speculative work may be promoted, written by session lifecycle and mismatch handling outside the rewound world; rewinding the authority doing the rewind would be backwards. It replaced a bare RollbackConfirmationState resource whose ownerless health leaked from one gameplay session into the next",
    ),
    (
        "ambition_platformer2d_runtime::rollback::authority::RollbackDiagnosticHistory",
        "what went wrong on timelines this PROCESS has run, kept after the gameplay sessions that owned them ended. Deliberately outside every session lifetime and deliberately powerless: it gates nothing, so remembering a failure cannot become a way to inherit one. A rewind restoring it would delete a record of the divergence being diagnosed",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::first_run_witness::FirstRunWitness",
        "the checksum of the state that the FIRST run of the newest frame left, kept by the host of a sync test to compare with the first save of that frame. It is a record ABOUT one run of a frame, so a rewind must not take it back: restored with the frame, it would be the resimulation's own value and the compare would be between a state and itself. Written outside the timeline, after the advances of a host tick and in `SaveWorld`",
    ),
    (
        "ambition_platformer2d_audio::environment::AudioEnvironment",
        "⭐ the strongest argument on this list, and it is in the type's own doc:          `wetness` is smoothed \"using wall-clock dt, so the transition keeps          progressing while the world is paused or in bullet-time — audio buses          always run on the WALL CLOCK\". A rewind does not move wall time          backwards, so wall-clock state is not rollback state by construction          rather than by category",
    ),
    (
        "ambition_encounter::music::MusicStates",
        "The selected pack supplies these cue and state names at startup and reload.",
    ),
    (
        "ambition_encounter::music::NarrativeMusicRequest",
        "⛔ REGISTERING IT WOULD BE THE DEFECT. Its only writer is the `<<music>>` Yarn command, which runs in `Update` — outside the rollback schedule, never re-executed on resimulation — so a rewind that restored this would DELETE a claim the runner cannot make again. Its only reader is the music intent adapter. Nothing in the simulation branches on which track is playing",
    ),
    (
        "ambition_platformer2d_host::gameplay_presentation::ScreenOccupancy",
        "what the framing was composed against, \"resolved to logical display          pixels\" — a statement about the DISPLAY, kept as its own resource so a          debug overlay can show it. The display is not rewound",
    ),
    (
        "ambition_app::app::shell_host::AmbitionShellHosted",
        "a marker saying THIS APP is composed as the shell-routed multi-game host          — \"absent in direct-entry and headless harnesses\". Composition identity,          inserted before the first frame; a rewind cannot change which app this is",
    ),
    (
        "ambition_platformer2d_provider::catalogs::PlatformerAuthoredCatalogRegistry",
        "its own doc: \"app-local map from experience id to its authored catalog          fragments — the authority the shared preparation systems validate          against\". Authored content indexed at composition time; a rewind does not          re-author a catalog",
    ),
    (
        "ambition_platformer2d_runtime::mode_scope::ConfiguredScopeSets",
        "which (schedule, rule scope) sets have their run condition, written while \
         the App is built so each set gets its condition once. Composition \
         bookkeeping; nothing reads it after the build",
    ),
    (
        "ambition_platformer2d_runtime::mode_scope::ModeScopes",
        "each hosted mode's declared rule scope, written once when its plugin is \
         built. The mode sweep and the owner spawn read it; a rewind does not \
         rebuild a plugin",
    ),
    (
        "ambition_platformer2d_provider::session_contents::SessionContentsCatalog",
        "each experience's declared session-contents function, keyed by experience          id and written once when the experience is composed. Construction reads it;          a rewind does not re-compose an experience",
    ),
    (
        "ambition_platformer2d_provider::lifecycle::PlatformerStreamingReadiness",
        "which packed-SFX loads a provider is still waiting on. ASSET streaming          bookkeeping keyed by `LoadId` — it describes work the loader is doing,          and a rewind neither un-loads a file nor re-requests one",
    ),
    (
        "ambition_platformer2d_provider::lifecycle::PreparedPlatformerSessions",
        "the shared PREPARED-CONTENT store: immutable content plus the report from          the validation transaction that produced it. Preparation happens BEFORE a          session simulates, and the content is immutable by construction — the          rollback contract already fingerprints this content as part of session          identity, which is the stronger statement that it cannot drift",
    ),
    (
        "ambition_characters::control::SeatRawFrames",
        "the DEVICE side of the input boundary, one row per seat, holding what the          local device PROPOSED this frame before any shaping stage has run. It is          rewritten from scratch every frame by the producer and consumed by the          commit, so a rewind has nothing to put back — and restoring it would feed          a resimulation a stale proposal in place of the confirmed input it is          replaying. Same argument as `SlotControlLatches` below; the two are one          model, and D175 added this half so every seat has somewhere for a gesture,          a portal warp or a scripted substitution to happen",
    ),
    (
        "ambition_characters::control::SlotControlLatches",
        "the DEVICE side of the input boundary, for EVERY seat including zero: it          folds device samples between ticks and drains on the tick clock. A rollback resimulates from STORED          INPUTS and never by re-reading a latch, so this is input TO the rollback          rather than state inside it — restoring it would feed the resimulation a          second copy of what it is already replaying",
    ),
    (
        "ambition_platformer2d_construction::mechanics::SessionMechanics",
        "THE MECHANICAL REGISTRIES THE ACTIVE GENERATION IS MADE OF \u{2014} the prepared          cast, the authored sheets and the boss catalog, frozen when this          generation's identity was taken and promoted at activation so a room          transition, a death and a reset all rebuild from the SAME values the          session was prepared against. \u{26d4} IT IS MECHANICAL AND THAT IS WHY IT IS          HERE RATHER THAN UNLISTED: what it holds decides what a body's stats,          geometry and moveset are. \u{2b50} But it is written at exactly ONE moment \u{2014} the          activation boundary \u{2014} and by exactly one writer, and a resimulated frame          activates no session and reconstructs no world, so a rewind has nothing          to put back. It is the INPUT a generation was built from, and          `PreparedContentIdentity` already binds all three of its members: the          rollback timeline contract compares that identity to decide whether a          snapshot may be restored at all, so a session whose mechanics differ is          refused before any frame of it is replayed. Snapshotting a copy would be          a second authority for a value the contract already governs",
    ),
    (
        "ambition_characters::session_cast::ActiveSessionCast",
        "THE CAST THE ACTIVE GENERATION WAS FROZEN WITH, moved out of `SessionMechanics` (2026-10-01) so the crates below the actor monolith can read it. Same lifetime and the same reasoning as `SessionMechanics`: written at exactly one moment, the activation boundary, by one writer (and removed at teardown), and `PreparedContentIdentity` already binds it (`characters.definitions`), so the timeline contract refuses a snapshot whose session froze a different cast. A resimulated frame activates no session, so a rewind has nothing to put back, and a snapshotted copy would be a second authority",
    ),
    (
        "ambition_boss_encounter::session_bosses::ActiveSessionBosses",
        "THE BOSS CATALOG THE ACTIVE GENERATION WAS FROZEN WITH, moved out of `SessionMechanics` (2026-11-29) as the cast was, so the crates that read a boss catalog can name it. The cast's reasoning, row for row: written at the activation boundary by one writer and removed at teardown, and `PreparedContentIdentity` binds it (`boss.catalog`), so the timeline contract refuses a snapshot whose session froze a different catalog. A resimulated frame activates no session, so a rewind has nothing to put back, and a snapshotted copy would be a second authority",
    ),
    (
        "ambition_characters::brain::profile::AuthoredBrainOverride",
        "what a DEVELOPER forced every authored actor's brain to: published once at          plugin build from the environment, read by room lowering as a snapshot          value (D33's inversion of the dev-crate read), never written by a system.          A measurement knob that changes which cast is built, not state the cast          produces — a resimulated frame lowers no room",
    ),
    (
        "ambition_characters::actor::population_cap::AuthoredPopulationCap",
        "the developer's actor population cap, the same shape and the same          reason: env-parsed once at plugin build, read into the construction          plan's admission quota, never written by a system. ⛔ THE QUOTA IS SPENT          WHILE THE PLAN IS BUILT, not carried on it: `ActorAdmission` filters          `room.placements` as the record list is assembled (`spawn/mod.rs`), so a          refused placement never becomes a record and never gets an identity. The          older wording here said the quota `lives on the plan`, which described          the design before the cap moved to plan time and left a refused NPC          holding an authoritative root",
    ),
    (
        "ambition_characters::perception::PerceptionExtentOverride",
        "the developer's perception viewport override, the THIRD of the same shape: env-parsed once at plugin build by `ambition_dev_tools`, read by the brain tick (`SenseExtent`) whenever a sighted body decides, never written by a system. A measurement knob that changes how far a brain can SEE; a resimulated frame reads the same unchanged value, so the knob is an input to the decision and not state a rewind must restore. No body stores a copy of it",
    ),
    (
        "ambition_platformer2d_host::developer_keys::DeveloperHotkeyBindings",
        "which key toggles which developer overlay: the host's defaults with the          player's settings file over them, rewritten only when the settings change.          Configuration of a developer's keyboard, not present in any simulation decision",
    ),
    (
        "ambition_platformer2d_shared_tangle::developer_hotkeys::DeveloperActionLabels",
        "the label of each developer key for a prompt to show, written beside the          host's key deck and only when it changes. Presentation text, read by no          simulation system",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::session::SessionGatedSimulation",
        "a marker inserted by `init_resource` at plugin build, saying THIS APP          routes gameplay through a launcher. Composition identity, written once          before any frame; `simulation_authorized` reads it and nothing writes it",
    ),
    (
        "ambition_platformer2d_runtime::room_transition::loading::RoomTransitionAssetContributor",
        "which assets a transition wants STAGED. Nothing takes it mutably in          production, and what it describes is loading work rather than anything          the world did",
    ),
    (
        "ambition_platformer2d_runtime::room_transition::loading::RoomTransitionPresentationAvailable",
        "whether the transition's presentation half is installed in THIS          composition — a fact about the build, not about the run",
    ),
    (
        "ambition_demo_smash::SmashStageChoice",
        "WHICH STAGE the next match is played on. A pre-match decision, not \
         simulation state: the select screen writes it before a match exists, \
         `smash_prepared_session_world` reads it ONCE when preparation is \
         requested, and nothing inside a live match reads or writes it. GGRS \
         rewinds ticks WITHIN a match, and the stage cannot differ across that \
         window — restoring it would restore a value that never changed. \
         ⛔ Not `derived`: it is authored by a player pressing a button, not \
         computed from anything. If a rule ever lets a match change stage \
         mid-session, this waiver is wrong and the resource becomes real \
         rollback state.",
    ),
    (
        "ambition_demo_smash::SmashStockChoice",
        "HOW MANY STOCKS the next match is played with — the stage choice's \
         twin, waived on the same reading and re-derived for it rather than \
         waived by resemblance. Written only by `drive_select_screen` \
         (`select_screen.rs:943`), read once on the preparation road behind \
         its `on_select` guard (`lib.rs:3012`, whose own comment says the \
         guard exists because the system would otherwise re-fire DURING the \
         match), and read by the button's label. Nothing inside a live match \
         touches it, and GGRS rewinds ticks within a match. \
         ⛔ Not `derived`: a player presses a button. ⭐ And the count does not \
         stay here — `apply_smash_match_rules` takes it as an ARGUMENT, so the \
         value the match runs on is passed, not re-read. If a rule ever lets a \
         match change its stock count mid-session, this waiver is wrong.",
    ),
    (
        "ambition_demo_smash::SmashStageOffer",
        "WHAT THE STAGE BUTTON SAYS (a stage, or Random) — read to its readers: \
         written only by `drive_the_cursor` (the stage button), read by the \
         button's label and once by `start_the_battle_when_asked` behind its \
         `on_select` guard, which resolves it into `SmashStageChoice` (waived \
         above) from the agreed match seed. Nothing inside a live match reads \
         it. ⛔ Not `derived`: a player presses a button.",
    ),
    (
        "ambition_demo_smash::SmashClockChoice",
        "HOW LONG the next match's clock runs — the stocks choice's twin, read \
         to its readers: written only by `drive_the_cursor` (the clock button), \
         read once by `start_the_battle_when_asked` behind its `on_select` \
         guard, which copies it onto the published roster's \
         `rules.time_limit_ticks`, and read by the button's label. The match \
         runs on that roster's copy; nothing inside a live match touches this \
         resource. ⛔ Not `derived`: a player presses a button. If a rule ever \
         lets a match change its clock mid-session, this waiver is wrong.",
    ),
    (
        "ambition_demo_smash::select::SmashSelect",
        "the character-select screen's per-seat choices. All three readers are the          screen itself — present it, drive it, and hand off — and what the MATCH          reads is the `MatchParticipantRoster` it publishes, which is a different          resource with its own owner. Frontend state, decided before a session          exists. ⚠ read to its readers rather than waived by category: this repo          has been bitten repeatedly around rosters and seats, so \"it is only the          menu\" is a claim that has to be checked",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::lifecycle_commit::PeerRoomCommit",
        "confirmed presentation receipt: the simulation writes through the effect quarantine; the host retires only the matching loading presentation after confirmation",
    ),
    (
        "ambition_encounter::events::EncounterRelease",
        "presentation-only release facts; confirmation and room retraction belong to the effect journal, while simulation readers use EncounterEventMsg",
    ),
    (
        "ambition_platformer2d_runtime::external_effects::ExternalEffectJournal<ambition_encounter::events::EncounterRelease>",
        "host delivery state; rewinds retract pending source facts, but must not restore facts already delivered to presentation",
    ),
    (
        "ambition_platformer2d_runtime::external_effects::ExternalEffectJournal<ambition_platformer2d_rollback_ggrs::lifecycle_commit::PeerRoomCommit>",
        "host quarantine for room presentation receipts; rollback replaces pending frame batches, while confirmed receipts must not be delivered twice",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::room_promises::PromisedRoomPlans",
        "host-owned preparation plans retained for the rollback window; replay must keep the plans promised by the original inputs",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::peer_input::PeerVerdicts",
        "the newest CONFIRMED verdict that each handle of the peer session sent in \
         its input. A confirmed input does not change, so a rewind has nothing to \
         restore here; the frame-zero declaration of each session resets it. \
         Written by `record_confirmed_verdicts` in `GgrsSchedule` and read by \
         the exclusive commit in `PreUpdate`, outside every rewound frame",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::peer_input::ThisPeersVerdict",
        "what this machine says, in its next input, of the lifecycle operation it \
         waits on: a fact of this host (its room preparation in `Update`), \
         decided in `ReadInputs` before GGRS reads the local inputs. The input \
         that carries it is the rollback state; a rewind replays that input, not \
         this value",
    ),
    (
        "ambition_platformer2d_items::starting_bag::StartingBag",
        "the bag that the live session began with. The adoption of a candidate \
         session writes it (`StartingBag::begin_the_session`, with the bag that \
         the experience of the session declares), before the session world is \
         live; a composition with a direct session root records the bag it was \
         built with at `Startup`. Nothing writes it while a session plays (no \
         `ResMut` of it exists; a test stands in another with `StartingBag::of`). \
         Its reader in a session is the item domain's pin of a New Game \
         (`pin_item_restore_inputs`), which reads it to pin the bag. A \
         rewind cannot cross the adoption of its own session, so every frame of \
         the window holds the same value",
    ),
    (
        "ambition_platformer2d_items::starting_bag::InitialInventories",
        "the starting bag that each experience declares, by experience id: host \
         configuration. `PlatformerExperienceAuthoring::install` writes it when \
         the experience is registered, at App build, and nothing writes it after. \
         The builder of a candidate session reads it; the simulation does not",
    ),
    (
        "ambition_combat::exchange::ExchangeLog",
        "the training display's log of combos and frame advantage: an observer that \
         no simulation system reads. It runs after the simulation and ignores a \
         tick that a rollback plays again, so a restored copy would count that \
         tick twice",
    ),
    (
        "ambition_abilities::mana::flight::FlightFuel",
        "the game's flight cost, a copy of `ambition_rules.ron`'s `flight_fuel` \
         that `hold_flight_fuel` compares with `AmbitionTuning` on every tick. \
         The tuning changes only at the publication boundary of a content reload, \
         which rebases the local timeline, so every frame of a rewind window \
         holds the same value. The Mana that flight spends is registered",
    ),
    (
        "ambition_demo_sanic::select::Cursor",
        "the highlighted row of Sanic's runner select: written by `choose` in \
         `Update`, on a route that has no session, and read only by that screen",
    ),
    (
        "ambition_demo_sanic::select::SelectedRunner",
        "the runner that Sanic's select screen chose: written by `choose` in \
         `Update`, on a route that has no session. Its one other reader prepares \
         the session's source before the session is live; the simulation does not \
         read it",
    ),
    (
        "ambition_demo_smash::select::SmashRoster",
        "WHICH fighters the character-select grid can offer in this composition.          Assembled once in `Startup` from the catalog — the demo's own four plus          every row tagged `smash` — and never written again; the only mutable          reference in the workspace is that one assembler. Composition identity,          decided before any session exists, and the MATCH reads the          `MatchParticipantRoster` this eventually produces rather than this",
    ),
    (
        "ambition_demo_smash::select::SmashSkins",
        "each fighter's skins the select screen can offer: the catalog rows tagged \
         `smash_skin` that are looks of it. Assembled in `Startup` by the same \
         `assemble_the_smash_roster` that writes `SmashRoster` one row up, and never \
         written again. Read only by `start_the_battle_when_asked` on the select \
         route, which has no session; the match reads each seat's `WornSkin`, \
         which the hand-off writes, never this",
    ),
    (
        "ambition_demo_smash::select_screen::StartRequested",
        "whether somebody clicked START on the select screen. Written by          `drive_the_cursor` and cleared on arrival at the screen, both in `Update`          on a route that has no session; read once by the hand-off. ⚠ read to its          readers rather than waived as \"menu state\": a latch that says \"go\" is          exactly the shape that would matter if it ever survived into a match, and          the reason it cannot is that arriving at the screen resets it",
    ),
    (
        "ambition_demo_smash::select_screen::LeaveRequested",
        "whether somebody pressed BACK on the select screen. The same shape as          `StartRequested` one line up and waived on the same reading, not by          category: written by `drive_the_cursor` and SPENT by          `leave_the_select_screen_when_asked` on the very frame it is set — both          in `Update`, on a route that has no session — and reset again by this          experience's scope on the way out, so it cannot be true on any tick a          session simulates",
    ),
    (
        "ambition_demo_smash::select_screen::cursor::SelectCursors",
        "where each seat's select-screen pointer is and what is in its hand —          FOUR of them since 2026-08-21, one per seat, which changes the count and          not the reading. Written only by `drive_the_cursor`, which is gated on          the select ROUTE being active, so it cannot run while a session          simulates; a rewind of a pointer position would also be meaningless,          since the position is re-derived from the device on the next frame          either way",
    ),
    (
        "ambition_demo_smash::select_screen::SelectPage",
        "which page of the character grid is showing. A phone cannot fit the          roster at a hittable size, so the grid pages; this is which page. Same          reading as the cursor two lines up rather than the same category: it is          written only by `drive_the_cursor` on the select route, it is reset by          this experience's scope on the way out, and what it selects is which          RECTANGLES are drawn — nothing downstream of the hand-off can see it, so          a rewound page could not change a simulated tick",
    ),
    (
        "ambition_demo_smash::select_screen::SelectInteractionPolicy",
        "character-select interaction policy, currently whether one human hand          may manipulate another human's token. Waived as frontend configuration,          not as simulation state: the policy is initialized before play, read only          by `drive_the_cursor` on the select route, and the match consumes the          resulting `MatchParticipantRoster` rather than this resource",
    ),
    (
        "ambition_encounter::spec::EncounterWaveBook",
        "the authored encounter wave timelines, keyed by trigger id. ⚠ THIS ROW'S          REASON WAS RESTATED 2026-09-12 AND THE OLD ONE IS INSTRUCTIVE: it said          \"inserted ONCE at plugin build and never taken mutably anywhere in the          workspace\", a census of writers, and that census stopped being true the day          `encounter_waves` became the generation transaction's third participating          family. The exclusion survives on the BOUNDARY instead — `reload::admit_candidate`          refuses to publish while a rollback timeline is speculating, so the one          runtime writer cannot run inside a window a rewind can cross. A waiver          justified by counting writers rots when somebody adds one; a waiver          justified by a mechanism does not. ⚠ it appeared in this sweep the day it          stopped being a process-global `OnceLock` — which is the sweep working: a          value nobody owned was invisible to it, and an App resource is not",
    ),
    (
        "ambition_demo_mary_o::quasar_shader::QuasarShaderInstalled",
        "a marker inserted during PLUGIN BUILD to make the shader install          idempotent. Composition state, written once before any frame runs",
    ),
    (
        "ambition_demo_mary_o::shimmer_shader::ShimmerInstalled",
        "a marker inserted during PLUGIN BUILD to make the shimmer install \
         idempotent, as `QuasarShaderInstalled` above. Composition state, \
         written once before any frame runs",
    ),
    (
        "ambition_demo_mary_o::cosmic_aura::CosmicAuraInstalled",
        "a marker inserted during PLUGIN BUILD to make the cosmic light install \
         idempotent, as `QuasarShaderInstalled` above. Composition state, \
         written once before any frame runs",
    ),
    (
        "ambition_demo_mary_o::cosmic_barrier::CosmicBarrierInstalled",
        "a marker inserted during PLUGIN BUILD to make the cosmic barrier \
         install idempotent, as `QuasarShaderInstalled` above. Composition \
         state, written once before any frame runs",
    ),
    (
        "ambition_demo_mary_o::fire_shader::FireGlowInstalled",
        "a marker inserted during PLUGIN BUILD to make the fire glow install \
         idempotent, as `QuasarShaderInstalled` above. Composition state, \
         written once before any frame runs",
    ),
    (
        "ambition_demo_mary_o::quasar_shader::MaryOQuasarShaderSettings",
        "its own doc: \"runtime tuning for development and capture tooling\", and          the field that disables the overlay says it does so \"without changing          the authoritative invincible fact\". The invincibility IS rollback state          and is registered as such; how brightly it is DRAWN is not. ⚠ read          rather than assumed because both real defects this sweep has caught          were in a demo namespace",
    ),
    (
        "ambition_items::Dyes",
        "the dyes of the content pack. Written with the item catalog, at composition and by the content reload at its publication boundary, never by a tick. What a costume is dyed is stored with its owner",
    ),
    (
        "ambition_content::break_remains::Contents",
        "what each kind of prop leaves when it breaks: rows of the pack, written at composition and by the content reload, never by a tick",
    ),
    (
        "ambition_content::developer_triggers::DeveloperLines",
        "the developer's trigger lines of the pack, written at composition and by the content reload, never by a tick",
    ),
    (
        "ambition_npc_lives::law::LawBook",
        "the laws of the pack (`npc_lives`), written at composition and by the content reload; each system of the law reads it with `Res`. The cases are in `LawLedger`, which is a different resource",
    ),
    (
        "ambition_platformer2d_session::join::JoiningCharacters",
        "which character each joining seat gets: a field of the game's rules, written at composition and by the content reload, never by a tick",
    ),
    (
        "ambition_platformer2d_world::panels::PanelViews",
        "what a drawer shows of each open panel. `publish_panel_views` works it out in `Update` from `OpenPanel`, which is registered. No system of the simulation reads it",
    ),
    (
        "ambition_characters::held_items::HeldItemCatalog",
        "the held items the game's content pack states. Written at composition \
         time and by the content reload at its publication boundary, never by a \
         tick. Authored content: what a body HOLDS is its own component, which is \
         registered",
    ),
    (
        "ambition_platformer2d_shared_tangle::held_item_art::HeldItemArtManifest",
        "which SPRITE a held item id binds to. Written by app-builder          REGISTRATION (`&mut Self` on `App`, at composition time), never by a          system — so there is no tick on which it can differ between two          timelines. Authored art binding, not world state",
    ),
    (
        "ambition_platformer2d_shared_tangle::worn_gear::WornGearManifest",
        "which gear ids exist, and their slot, pictures and fits. Written by          app-builder REGISTRATION at composition time, and by the content reload at          its publication boundary, never by a tick. Authored content, as the held          item art. What a body WEARS is its `WornEquipment`, which is registered",
    ),
    (
        "ambition_platformer2d_shared_tangle::world_item_art::WorldItemArtManifest",
        "the same, for world items: an id → sprite table filled at composition          time by the provider. A pickup's POSITION and payload are rollback state          and are registered; what it LOOKS like is not",
    ),
    (
        "ambition_platformer2d_shared_tangle::camera_layers::WideRoomReach",
        "Presentation only. Live views select the art to keep. Simulation uses the full room.",
    ),
    (
        "ambition_platformer2d_shared_tangle::camera_layers::MainCameraEntity",
        "which entity is the camera. Written where the camera is SPAWNED by the          render composition; a rewind does not respawn the camera, and a          simulation that depended on which entity draws it would already be          wrong. Presentation identity",
    ),
    (
        "ambition_sim_schedule::SimulationReplayState",
        "the marker saying THIS PASS IS A REPLAY — its own doc calls it a          \"host-owned marker for a historical replay pass\", raised after loading          historical state and cleared when the host finishes the request batch.          It is the machinery doing the rewinding, so a rewind that restored it          would be restoring the thing doing the restoring. Same argument as          `PendingSeatInputs` and `RollbackExecutionStats`; it sits in a different          module only because the SCHEDULE vocabulary owns the marker while the          driver owns the writers",
    ),
    (
        "ambition_time::SteppedTicks",
        "the ticks this render frame stepped, cleared in `First`: host bookkeeping          ABOUT the simulation, read only by presentation (portal transfer receipts)          to tell a rewind's restated messages from new ones. A rewind that restored          it would erase the rewind it records. Same category as          `SimulationReplayState`",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::session::ActiveSessionScope",
        "the SESSION scope and its deterministic allocator — and unlike its          sibling `ActiveRoundScope`, which WAS a real desync, its sole writer          (`translate_shell_session_lifecycle`) is registered in literal `Update`.          A rewind cannot re-run it, so the allocator cannot mint differently on a          resimulated timeline. ⚠ this waiver goes stale the moment that system          moves into `app.sim_schedule()` — and the round scope is the proof that          such a move happens: somebody moved the score system into the sim and          the scope it wrote did not follow",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::session::SessionScopeRetired",
        "the announcement that a session scope ENDED — the same authority and the          same writer as `ActiveSessionScope` above (`translate_shell_session_lifecycle`,          registered in literal `Update`, verified 2026-08-06, re-verified 2026-09-16), so a rewind cannot          re-run it. It arrived on the census with K2b edit 2: a build-time root          never retired a scope because it never had an activation to retire.          ⚠ this waiver goes stale with its sibling's, and for the same reason — if          that system ever moves into `app.sim_schedule()`, BOTH arguments fail          together",
    ),
    (
        "ambition_platformer2d_shared_tangle::lifecycle::session::SessionScopeActivated",
        "the announcement that a session scope BEGAN, and the third member of the          family above: the same authority, the same sole writer          (`translate_shell_session_lifecycle`), the same literal `Update`          registration (re-verified 2026-09-16), so a rewind cannot re-run it.          ⚠ AND ITS BUFFER NEVER ENTERS THE REWIND WINDOW EITHER: it carries no          rollback-schema registration at all, so it is not `message-clear`, and          its sole reader `reset_session_scoped_resources_on_activation` is also          in literal `Update`. That is the question `ROLLBACK-MUTATOR-POPULATION`          asked of it and it owes nothing. It exists because retirement          alone could not make the session-scoped process globals safe — a          teardown that is delayed, misordered or skipped leaves them for the next          game, while a value re-established when a session BEGINS is one that          session wrote. ⚠ it goes stale with both siblings, and for one reason:          if that system moves into `app.sim_schedule()`, all three arguments fail          together",
    ),
    (
        "ambition_platformer2d_rollback_ggrs::local_session::",
        "WHO OWNS the local session and how deeply it verifies — the policy and          the ownership record. Same argument as the driver state above and the          same module family in spirit: this decides whether a session EXISTS,          so a rewind that restored it would be restoring the thing doing the          restoring. ⚠ it is also not per-tick state: the policy changes when a          developer asks for a proof pulse, and the ownership record when          gameplay starts or ends",
    ),
    // The struck-block flinch, which is presentation and is keyed to nothing the
    // sim reads.
    //
    // This sweep unwraps `Messages<T>` to `T` (see `unwrap_message_buffer`), so a
    // message channel arrives here as ordinary state and needs the same argument
    // its sibling instrument already carries. `BlockStruck` has exactly ONE
    // reader — `flinch_struck_blocks`, registered in `Update` in the RENDER
    // plugin — which writes only a `Transform` on a `BlockVisual` and a
    // `BlockFlinch` that nothing outside presentation reads, advancing on the
    // WALL clock. The block's geometry is authoritative and static BY DESIGN:
    // `block_nudge`'s module doc says moving the box would lift a body standing
    // on it and give a rollback an animation to rewind, which is exactly why the
    // nudge is a drawn offset. A rewound-or-not flinch changes no simulation
    // state a checksum can see.
    //
    //  the matching entry in `rollback_exit_oracle`'s `NOT_REWOUND` argues the
    // stale-CURSOR half (what a reader resumes from). This one argues the
    // stale-BUFFER half (what the resource holds). Same subject, two instruments,
    // and each states its own question rather than pointing at the other.
    (
        "ambition_platformer2d_shared_tangle::block_nudge::",
        "a struck block's flinch is a drawn offset: one render-plugin reader on          the wall clock, writing only presentation components, over geometry          that is authoritative and static by design",
    ),
    //  AUTHORED CONTENT. The game's fighter difficulty rungs, lowered from
    // the compiled content pack. What a rewind restores is the brains built from
    // it, and those are ordinary rollback state.
    //
    //  the question this answers is not "is it important" — it is very
    // important, and a fighter reads it on the frame it spawns. It is whether a
    // REWIND can observe it changing.
    //
    // ⛔⛤ **AND THE REASON THIS ROW USED TO GIVE IS NOW FALSE.** It said "the
    // only writer is `AmbitionContentPlugin`, before any frame runs", and that
    // stopped being true when `fighter_brain_ladder` became the generation
    // transaction's SECOND participating family: `reload::publish_participant_families`
    // writes this resource at runtime, at a route activation.
    //
    // ⇒ **THE EXCLUSION SURVIVES ON A DIFFERENT AND STRONGER REASON: THE
    // PUBLICATION BOUNDARY.** A reload is admitted through
    // `reload::admit_candidate`, which refuses while a rollback timeline is
    // speculating (`PublicationBoundary`). So the one writer that exists cannot
    // run inside a window a rewind can cross — not "nobody writes it", but "no
    // tick a rewind can reach is a tick it changed on". A row whose justification
    // is a census of writers rots the moment somebody adds one; a row whose
    // justification is a boundary does not.
    // The item catalog: what each grid slot is called and how it is used.
    (
        "ambition_items::ItemCatalog",
        "the authored item catalog, lowered from the content pack. It was a process-global          `OnceLock` until 2026-10-01, so this sweep could not see it. The one runtime          writer is the reload transaction, at the same boundary as the fighter ladder:          the publication boundary refuses a foreign timeline and rebases a local one,          so no tick a rewind can reach changed it",
    ),
    // Ambition's own pack facts. Each is written at composition time and
    // then only by the reload transaction, at the publication boundary above.
    (
        "ambition_content::tuning::AmbitionTuning",
        "Ambition's own tuning (`ambition_rules.ron`: boss idle bark, GNU-ton duel,          African swallow), lowered from the pack. Inserted at composition time; the          one runtime writer is the reload transaction, at the publication boundary,          so no tick a rewind can reach changed it",
    ),
    (
        "ambition_content::gate_terminal::TerminalUi",
        "the gate terminal panel's own state (its tab, the symbols entered, its \
         cursor): host presentation, written in `Update` by the panel and read by no \
         simulation system. A dial reaches the simulation only as a stamped host \
         intent (`GateTerminalIntent`)",
    ),
    (
        "ambition_content::intro::route_state::FlagChains",
        "Ambition's flag chains (`flag_chains.ron`), lowered from the pack. Inserted          at composition time; the one runtime writer is the reload transaction, at the          publication boundary, so no tick a rewind can reach changed it. The flags it          sets go through the save, which rolls back",
    ),
    // HOW FAST A DRIVEN BODY'S MANA REFILLS, as the composition's statement.
    //
    // ⭐ Inserted once at plugin build, never written by a system. A rewind
    // restoring it would restore the same number it already holds.
    //
    // ⛔ WHAT IS ROLLBACK STATE IS THE METER ITSELF (the Mana level in the
    // body's `ActorResources`, `component-canonical`), which is exactly the
    // split the entry below draws.
    (
        "ambition_abilities::mana::ManaRegen",
        "the composition's mana refill rate: a policy no system writes during play; the meter it fills (the Mana level in a body's ActorResources) is registered component-canonical",
    ),
    // The in-tick contract's checker on each rollback-cleared channel. It drops
    // a message written in an earlier tick, which is what a rewind does to it.
    // Its range is message ids, which a rewind's clear never reuses, so after a
    // rewind it names only messages the rewind already removed; its tick count
    // decides only whether a breach is reported, not what is dropped.
    (
        "ambition_replay_messages::InTickWindow<",
        "the in-tick contract's checker of a rollback-cleared channel: it drops only messages the rewind clears, so live and resimulated ticks read the same",
    ),
    // A durable section's owner token: inserted by the section's declaration
    // at build, never written after.
    (
        "ambition_durable_sections::OwnedSection<",
        "a durable section's owner token, inserted once by its declaration at build and never written",
    ),
    // Bevy wrapper resources around non-simulation machinery.
    ("bevy_asset::", "asset plumbing"),
    (
        "bevy_state::",
        "host session gating (GameMode); GGRS frames only advance in gameplay mode",
    ),
];

/// A bare substring `contains` let every type entry shadow its neighbors —
/// `::enemies::CharacterRoster` silently waived `CharacterRosterRegistry`,
/// and any NEW mutable resource whose path happened to contain a waived
/// fragment vanished from the sweep. Entry spelling now selects scope:
/// - ends with `::` — a deliberate MODULE-family waiver (`contains`);
/// - ends with `<`  — a generic type's prefix (`contains`);
/// - otherwise      — a full type-path SUFFIX (`ends_with`): one entry, one
///   type, and a new sibling type must earn its own waiver row.
fn resource_waived(name: &str) -> bool {
    RESOURCE_WAIVED.iter().any(|(needle, _)| {
        if needle.ends_with("::") || needle.ends_with('<') {
            name.contains(needle)
        } else {
            name.ends_with(needle)
        }
    })
}

/// Strip Bevy's message-buffer wrapper so a buffer is judged by its message
/// type: `clear_message_on_rollback` registrations record the MESSAGE type
/// name, while `iter_resources` reports the `Messages<T>` wrapper.
fn unwrap_message_buffer(name: &str) -> &str {
    name.strip_prefix("bevy_ecs::message::messages::Messages<")
        .and_then(|inner| inner.strip_suffix('>'))
        .unwrap_or(name)
}

/// The resource sweep shared by the forcing function and its poison test:
/// every `ambition_`-named resource in `world` that is neither registered,
/// declared derived, nor waived.
fn unaccounted_resources(world: &World) -> Vec<String> {
    let known: BTreeSet<String> = world
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("rollback registry is installed by the engine plugins")
        .descriptors()
        .map(|d| d.type_name.clone())
        .collect();

    let mut unaccounted: Vec<String> = Vec::new();
    let mut seen_any = false;
    for (info, _) in world.iter_resources() {
        let full_name = info.name().to_string();
        if !full_name.contains("ambition_") {
            continue;
        }
        seen_any = true;
        let name = unwrap_message_buffer(&full_name);
        if known.contains(name) || waiver(name).is_some() || resource_waived(name) {
            continue;
        }
        unaccounted.push(full_name);
    }
    assert!(
        seen_any,
        "no ambition resources found — the fixture did not actually boot a world, \
         so a green result here would be vacuous"
    );
    unaccounted.sort();
    unaccounted
}

/// Poison: an unregistered, unwaived resource whose type path contains
/// `ambition_` (via this module's name), so the sweep must flag it.
mod ambition_poison {
    #[derive(bevy::prelude::Resource, Default)]
    pub struct DeliberatelyUnregistered;
}

#[test]
fn the_resource_sweep_actually_catches_an_unregistered_resource() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    sim.world_mut()
        .insert_resource(ambition_poison::DeliberatelyUnregistered);
    let flagged = unaccounted_resources(sim.world());
    assert!(
        flagged
            .iter()
            .any(|name| name.contains("DeliberatelyUnregistered")),
        "the sweep failed to flag a deliberately unregistered resource — \
         every green result it has ever produced is suspect: {flagged:?}"
    );
}

/// Sweep the shipped multi-provider composition for mutable Ambition resources.
/// This fixture inspects composed state only; it does not advance a live rollback session,
/// so runtime-created resources require the simulation sweep below.
#[test]
fn every_mutable_ambition_resource_in_the_shipped_composition_is_accounted() {
    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    // A few frames so lazily-inserted runtime resources exist, exactly as the
    // sandbox sweep steps its harness first.
    for _ in 0..8 {
        app.update();
    }

    // Message channels have their own rollback oracle. Restrict this sweep to resources whose
    // type names start with `ambition_` so GGRS/render storage mentioning Ambition types is excluded.
    let unaccounted: Vec<String> = unaccounted_resources(app.world())
        .into_iter()
        .filter(|name| !name.contains("::Messages<"))
        .filter(|name| name.starts_with("ambition_"))
        .collect();

    // No simulation-mutated resource may remain unclassified. Register it,
    // declare it derived, or add a narrowly justified waiver.
    const UNACCOUNTED_CEILING: usize = 0;
    if unaccounted.len() > UNACCOUNTED_CEILING {
        let mut report = format!(
            "The SHIPPED composition gained an unaccounted resource: {} now, \
             ceiling {UNACCOUNTED_CEILING}.\n\
             Register it in its owning content plugin's rollback seam, declare it \
             derived, or waive it with a reason — then LOWER the ceiling.\n\n",
            unaccounted.len(),
        );
        for type_name in &unaccounted {
            report.push_str(&format!("  {type_name}\n"));
        }
        panic!("{report}");
    }
    // ⛔⛤ THE STALENESS CHECK IS GONE BECAUSE THE RATCHET IS AT ITS FLOOR, AND
    // IT HAD BECOME `len() >= 0` — ALWAYS TRUE FOR A `usize`. It read
    // `unaccounted.len() >= UNACCOUNTED_CEILING` and existed to refuse a ceiling
    // left slack above the real count; at a ceiling of ZERO nothing can be
    // slack, so it asserted a tautology while reading like a guard. The `if`
    // above is already exact at this ceiling.
    //
    // ⚠ IF UNACCOUNTED_CEILING EVER RISES ABOVE 0, PUT IT BACK — a non-zero
    // ceiling can go stale, and that is the only condition under which the
    // assertion says anything.
}

#[test]
fn every_mutable_ambition_resource_is_registered_derived_or_waived() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    // Step a few frames so lazily-inserted runtime resources exist.
    for _ in 0..8 {
        sim.step(AgentAction::default());
    }
    // Seat a match so resources that exist only during active matches are included.
    seat_a_two_cpu_match(&mut sim);

    let unaccounted = unaccounted_resources(sim.world());

    if !unaccounted.is_empty() {
        let mut report = String::from(
            "Resources live in the simulated world that GGRS will not rewind.\n\
             For each one: register it in its domain's `DomainDeclaration` (or the\n\
             owning content plugin's rollback seam), declare it derived, or add a\n\
             justified waiver to RESOURCE_WAIVED / WAIVED in this file.\n\n",
        );
        for type_name in &unaccounted {
            report.push_str(&format!("  {type_name}\n"));
        }
        panic!("{report}");
    }
}

/// Build a sim whose simulation lives in `FixedUpdate`, boot it, and then stop
/// the fixed clock so `Update` keeps running while the sim cannot.
fn sim_with_a_stopped_clock() -> Platformer2dSimHarness {
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_fixed_tick(true),
    )
    .expect("sandbox sim builds");
    for _ in 0..40 {
        sim.step(AgentAction::default());
    }
    sim.world_mut()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    // One frame to drain whatever the switch itself disturbed.
    sim.step(AgentAction::default());
    sim
}

/// Every RESTORED resource — not the derived ones — the registry knows about.
pub(crate) fn restored_resource_type_names(world: &World) -> BTreeSet<String> {
    use ambition_platformer2d::rollback::RollbackEntryKind;
    world
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("rollback registry is installed by the engine plugins")
        .descriptors()
        .filter(|descriptor| {
            matches!(
                descriptor.kind,
                RollbackEntryKind::ResourceCanonical
                    | RollbackEntryKind::ResourceCanonicalCustomChecksum
                    | RollbackEntryKind::ResourceClone
                    | RollbackEntryKind::ResourceCloneCursor
                    | RollbackEntryKind::ResourceCloneCustomChecksum
            )
        })
        .map(|descriptor| descriptor.type_name.clone())
        .collect()
}

/// Which of `watched` changed while the clock was stopped.
///
/// `between_frames` runs once per frame OUTSIDE any schedule, which is what the
/// poison test uses to stand in for a render-frame writer — and is a faithful
/// stand-in, because "not the sim schedule" is the whole of the claim.
fn changed_while_the_sim_could_not_run(
    sim: &mut Platformer2dSimHarness,
    watched: &BTreeSet<String>,
    mut between_frames: impl FnMut(&mut World),
) -> Vec<String> {
    let baseline = sim.world().read_change_tick();
    for _ in 0..4 {
        between_frames(sim.world_mut());
        sim.step(AgentAction::default());
    }
    let now = sim.world().read_change_tick();

    let world = sim.world();
    let mut written: Vec<String> = Vec::new();
    for (info, _) in world.iter_resources() {
        let name = unwrap_message_buffer(info.name().as_ref()).to_string();
        if !watched.contains(&name) {
            continue;
        }
        let Some(ticks) = world.get_resource_change_ticks_by_id(info.id()) else {
            continue;
        };
        if ticks.is_changed(baseline, now) {
            written.push(name);
        }
    }
    written.sort();
    written.dedup();
    written
}

/// Poison: a resource registered as RESTORED rollback state that something
/// outside the sim schedule writes. The sweep must flag it, or every green
/// result it produces is worthless.
mod render_frame_poison {
    #[derive(bevy::prelude::Resource, Default)]
    pub struct WrittenOffTheSimSchedule(pub u32);
}

#[test]
fn the_render_frame_sweep_actually_catches_a_write_from_outside_the_sim() {
    let mut sim = sim_with_a_stopped_clock();
    let type_name =
        std::any::type_name::<render_frame_poison::WrittenOffTheSimSchedule>().to_string();
    sim.world_mut()
        .insert_resource(render_frame_poison::WrittenOffTheSimSchedule::default());

    let watched: BTreeSet<String> = std::iter::once(type_name.clone()).collect();
    let flagged = changed_while_the_sim_could_not_run(&mut sim, &watched, |world| {
        world
            .resource_mut::<render_frame_poison::WrittenOffTheSimSchedule>()
            .0 += 1;
    });
    assert!(
        flagged.contains(&type_name),
        "the sweep did not notice a resource written from outside the sim \
         schedule, so it cannot have proved anything about the ones it passed: \
         {flagged:?}"
    );
}

/// Verify that rollback-restored resources are not written from render-only
/// frames. A frame where the simulation cannot run isolates writes outside the
/// sim schedule; any restored resource that changes is invalid. Derived
/// resources are excluded because republishing them outside rollback is their
/// contract.
#[test]
fn no_render_only_frame_writes_a_rollback_registered_resource() {
    let mut sim = sim_with_a_stopped_clock();
    let watched = restored_resource_type_names(sim.world());
    assert!(
        watched.len() > 10,
        "only {} restored resources found, so this would sweep an almost empty \
         set and pass for the wrong reason",
        watched.len()
    );

    eprintln!(
        "[render-frame sweep] {} restored resources watched over 4 render-only frames",
        watched.len()
    );
    let written = changed_while_the_sim_could_not_run(&mut sim, &watched, |_| {});
    assert!(
        written.is_empty(),
        "these rollback-registered resources changed during frames in which the \
         simulation did not run, so something outside the sim schedule is \
         writing simulation state:\n  {}\n\n\
         A resimulation replays sim steps, not render frames — so whatever the \
         render frame contributed is simply lost, and the restored value \
         disagrees with the one that was live. Move the writer into the sim \
         schedule, or (if the value genuinely is presentation) take it out of \
         the rollback registry.",
        written.join("\n  ")
    );
}

// A registered component is actually rewound only on entities carrying a GGRS rollback
// anchor. This runtime sweep checks that registered components co-occur with such an anchor.

/// ⛔⛔ AN AUTHORED COLUMN THAT MOVES IS DYNAMIC STATE, and the rule that let it
/// off said the opposite. `TemporaryZone`'s registration note reasoned that "an
/// authored column is room geometry a room load rebuilds", which is true of a
/// STATIC column and false of an oscillating one: `oscillate_gravity_zones` runs
/// every simulation tick, advances `phase`, and rewrites the zone's region from
/// it. Re-running the room constructor rebuilds phase ZERO, not the phase at
/// historical tick N, so a rewind through a moving column had nothing to restore
/// its position from — and every body riding it rode it to the wrong place.
///
/// ⭐ THE PREMISE IS MEASURED FIRST. The arm asserts the phase actually ADVANCES
/// before it asserts the anchor, because "this state is mutable" is the whole
/// reason the anchor is owed — a column that never moved would need no snapshot
/// and this test would be agreeing with nothing.
///
/// ⚠ The sandbox authors exactly one, in `gravity_lab`, amplitude 150.
#[test]
fn the_authored_oscillating_column_is_in_the_rollback_envelope() {
    use ambition_platformer2d::platformer::gravity::OscillatingZone;

    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room("gravity_lab"),
    )
    .expect("the sandbox boots into the gravity lab");

    let column = {
        let world = sim.world_mut();
        let mut columns = world.query_filtered::<Entity, With<OscillatingZone>>();
        let found: Vec<Entity> = columns.iter(world).collect();
        assert_eq!(
            found.len(),
            1,
            "gravity_lab authors exactly one sliding gravity column (amplitude \
             150); if that changed, this arm is measuring the wrong room"
        );
        found[0]
    };

    let before = sim
        .world()
        .get::<OscillatingZone>(column)
        .expect("the column carries its oscillator")
        .phase;
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    let after = sim
        .world()
        .get::<OscillatingZone>(column)
        .expect("the column still carries its oscillator")
        .phase;
    assert_ne!(
        before, after,
        "the authored column's phase did not advance over 30 ticks, so this arm \
         is not measuring mutable simulation state at all"
    );

    let anchors = rollback_anchors(&mut sim);
    let carried: BTreeSet<String> = sim
        .world()
        .inspect_entity(column)
        .expect("the column exists")
        .map(|info| info.name().to_string())
        .collect();
    assert!(
        carried.intersection(&anchors).next().is_some(),
        "the sliding gravity column carries NO rollback anchor, so its advancing \
         phase is never snapshotted and a rewind restores the column to wherever \
         the live timeline last left it. It carries: {carried:#?}"
    );
}

/// Unanchored archetypes whose registered components are immutable after construction.
/// A waiver stops applying as soon as the archetype gains simulation-mutated registered state.
const INERT_WAIVED: &[(&str, &str)] = &[
    (
        "ambition_platformer2d_shared_tangle::lifecycle::markers::RoomVisual",
        "presentation-only: a room visual carries a Transform the renderer reads \
         and the simulation never writes. It is rebuilt with its room, not \
         restored with the frame.",
    ),
];

/// Construction-provenance components are write-once, so an entity stranded only on this set
/// needs no snapshot restore; adding any mutable registered component makes it fail the sweep.
const PROVENANCE_ONLY: &[&str] = &[
    "ambition_platformer2d_shared_tangle::construction::SpawnOrigin",
    "ambition_platformer2d_shared_tangle::construction::TransactionId",
    "ambition_platformer2d_shared_tangle::sim_id::SimId",
    "ambition_platformer2d_shared_tangle::lifecycle::markers::RoomScopedEntity",
    "bevy_ecs::name::Name",
];

fn is_provenance_only(stranded: &BTreeSet<String>) -> bool {
    !stranded.is_empty()
        && stranded
            .iter()
            .all(|name| PROVENANCE_ONLY.contains(&name.as_str()))
}

fn inert_waiver(components: &BTreeSet<String>) -> Option<&'static str> {
    INERT_WAIVED
        .iter()
        .find(|(marker, _)| components.contains(*marker))
        .map(|(_, reason)| *reason)
}

/// Type names registered as SNAPSHOT state for a component (not resources, not
/// anchors, not derived declarations).
fn component_state_registrations(sim: &mut Platformer2dSimHarness) -> BTreeSet<String> {
    use ambition_platformer2d::rollback::RollbackEntryKind as K;
    sim.world()
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("rollback registry is installed by the engine plugins")
        .descriptors()
        .filter(|d| {
            matches!(
                d.kind,
                K::ComponentCanonical
                    | K::ComponentCloneCursor
                    | K::ComponentCloneResolved
                    | K::ComponentClone
                    | K::ComponentCloneCanonicalChecksum
                    | K::ComponentCloneCustomChecksum
            )
        })
        .map(|d| d.type_name.clone())
        .collect()
}

/// Type names whose PRESENCE puts an entity in the rollback envelope.
fn rollback_anchors(sim: &mut Platformer2dSimHarness) -> BTreeSet<String> {
    use ambition_platformer2d::rollback::RollbackEntryKind as K;
    sim.world()
        .get_resource::<ambition_platformer2d::rollback::RollbackRegistry>()
        .expect("rollback registry is installed by the engine plugins")
        .descriptors()
        .filter(|d| matches!(d.kind, K::RequiredRollback | K::DynamicAnchor))
        .map(|d| d.type_name.clone())
        .collect()
}

/// Every entity in `sim`'s swept population that carries snapshot-registered
/// components but NO anchor, with the registrations that are therefore inert on
/// it.
fn inert_registrations(sim: &mut Platformer2dSimHarness) -> BTreeMap<String, BTreeSet<String>> {
    let state = component_state_registrations(sim);
    let anchors = rollback_anchors(sim);
    let population = simulated_population(sim);
    let world = sim.world();
    let mut inert: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entity in population {
        let Ok(components) = world.inspect_entity(entity) else {
            continue;
        };
        let names: BTreeSet<String> = components.map(|info| info.name().to_string()).collect();
        if names.intersection(&anchors).next().is_some() {
            continue;
        }
        if inert_waiver(&names).is_some() {
            continue;
        }
        let stranded: BTreeSet<String> = names.intersection(&state).cloned().collect();
        if stranded.is_empty() || is_provenance_only(&stranded) {
            continue;
        }
        // Keyed by the stranded SET rather than by entity: the same archetype
        // strands the same way however many copies of it the room holds, and a
        // failure listing 40 entities is a failure nobody reads.
        let key = stranded.iter().cloned().collect::<Vec<_>>().join(" + ");
        // The failure named a shape and could never name a thing.
        //
        //  the entity's NAME is what an investigation actually needs, and
        // `tracks.md` says so in its own words: *"the next investigation should
        // probe inside `Platformer2dSimHarness` … and print the entity's `Name`,
        // rather than re-deriving that the shell is involved."* Putting it in the
        // instrument means that probe never has to be written.
        //
        // Still deduped, so 40 copies of one prop stay one line.
        let label = world
            .get::<bevy::prelude::Name>(entity)
            .map(|name| name.as_str().to_string())
            .unwrap_or_else(|| format!("<unnamed {entity}>"));
        inert.entry(key).or_default().insert(label);
    }
    inert
}

fn assert_no_inert_registrations(sim: &mut Platformer2dSimHarness, room: &str) {
    let inert = inert_registrations(sim);
    assert!(
        inert.is_empty(),
        "in {room}: these components are registered as rollback STATE but live on \
         entities carrying no rollback anchor, so their registration is INERT — \
         the registry lists them, the coverage sweep counts them as accounted, \
         and nothing restores them. Either give the archetype an anchor \
         (`require_rollback::<A>` for a component it already carries), or the \
         registration is a claim the engine does not honour:\n{inert:#?}"
    );
}

/// The boot world's snapshot registrations all actually apply.
#[test]
fn no_snapshot_registration_is_inert_in_the_boot_world() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options()).expect("sandbox sim boots");
    for _ in 0..8 {
        sim.step(AgentAction::default());
    }
    assert_no_inert_registrations(&mut sim, "the boot world");
}

#[test]
fn no_snapshot_registration_is_inert_in_a_live_match() {
    // Fixed-tick, like its sibling sweep: `seat_a_two_cpu_match` drives the
    // seating retry to completion and the default timestep does not reach it.
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    //  the helper returns the TICK the match activated, not a seat count — and
    // with the S2 transaction that tick is 0, because every seat now resolves
    // and commits together. Count the bodies, like the sibling sweep does.
    seat_a_two_cpu_match(&mut sim);
    let seated = {
        let world = sim.world_mut();
        let mut q = world.query::<&ambition_platformer2d::versus_match::MatchSeat>();
        q.iter(world).count()
    };
    assert_eq!(
        seated, 2,
        "the match fixture seated {seated} fighters, so this check swept a world \
         with no match in it"
    );
    assert_no_inert_registrations(&mut sim, "a live match");
}

/// The instrument itself goes red, which is the only reason to trust the two
/// tests above. Spawn a body-shaped entity carrying a snapshot-registered
/// component and NO anchor — exactly the mistake — and confirm it is named.
#[test]
fn the_inert_sweep_actually_catches_an_unanchored_registration() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options()).expect("sandbox sim boots");
    for _ in 0..4 {
        sim.step(AgentAction::default());
    }
    // `MatchSeat` is registered canonical and is normally worn by a body, which
    // carries the `BodyKinematics` anchor. On a bare entity it is stranded.
    sim.world_mut()
        .spawn(ambition_platformer2d::versus_match::MatchSeat(0));

    let inert = inert_registrations(&mut sim);
    assert!(
        inert.keys().any(|key| key.contains("MatchSeat")),
        "the sweep did not notice a snapshot-registered component on an \
         unanchored entity, so its green result above proves nothing: {inert:#?}"
    );
}

/// The shipped sweep, AS PLAYED — B9's blind spot, closed.
///
///  a DIFFERENCE ratchet, not a count. The absolute unaccounted number is
/// the other sweep's job and its ceiling; what only this fixture can see is the
/// set that appears *because the world played*. Two are known and read clean:
///
/// | `ConfirmedFrameBoundary` | *"published once per simulated frame by the rollback bridge, from the GGRS session's own frame counters"* — re-derived every frame, so a rewind has nothing to put back. The same category as `PendingSeatInputs` and `RollbackExecutionStats`, which the shipped ceiling already waives as the machinery doing the rewinding. |
/// | `bevy_ggrs::Session<…>` | the session itself. |
///
///  anything else appearing here is the interesting case and is why this is
/// an assertion rather than a print: it is a resource the simulation brought into
/// existence, which no other sweep in this file can reach.
#[test]
fn playing_the_shipped_composition_introduces_no_unaccounted_resource() {
    use ambition_platformer2d::game_shell::ShellCommand;

    let mut app =
        ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    for _ in 0..8 {
        app.update();
    }
    let composed: BTreeSet<String> = unaccounted_resources(app.world()).into_iter().collect();

    app.world_mut()
        .write_message(ShellCommand::GoTo("ambition_gameplay".into()));
    // One sim tick per update, so the session advances on this loop rather than
    // on how fast the machine happens to run it.
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_nanos(1_000_000_000u64 / 60),
    ));
    // Wait for the FACT (a player exists), not a frame count: the route
    // activates only after the first room's art is decoded (`prepare-first-
    // room-art`), and decode is wall time shared with every other test in this
    // process — 240 frames was enough alone and not beside the hall fixtures
    // once they decoded Full sheets (2026-09-02). The cap says the harness
    // gave up, not that the world is slow.
    let mut players = 0;
    let mut updates = 0;
    while players != 1 && updates < 6_000 {
        app.update();
        updates += 1;
        players = app
            .world_mut()
            .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .iter(app.world())
            .count();
    }
    // Then let it PLAY: the resources this fixture is about are the ones the
    // running simulation brings into existence.
    for _ in 0..240 {
        app.update();
    }
    assert_eq!(
        players, 1,
        "the gameplay route did not produce a player within {updates} updates, so nothing \
         below was measured against a world that played"
    );
    assert!(
        app.world()
            .get_resource::<ambition_platformer2d::rollback::AmbitionGgrsSession>()
            .is_some(),
        "no GGRS session after activating the gameplay route — the simulation did \
         not run, so this sweep is measuring the composed world twice"
    );

    let played: BTreeSet<String> = unaccounted_resources(app.world()).into_iter().collect();
    let fresh: Vec<&str> = played
        .difference(&composed)
        .map(String::as_str)
        .filter(|name| {
            !name.contains("ConfirmedFrameBoundary") && !name.starts_with("bevy_ggrs::Session")
        })
        .collect();

    assert!(
        fresh.is_empty(),
        "playing the shipped composition brought {} resource(s) into existence that \
         no rollback registration, derivation or waiver accounts for — and no other \
         sweep in this file can see them, because the others never run the \
         simulation: {fresh:#?}",
        fresh.len()
    );
}

/// ⛔⛔ THE POPULATION A ONE-SHOT CENSUS CANNOT REACH.
///
/// Every sweep above walks the entities a booted room HAS. `unaccounted_components`
/// says so in its own doc comment, and it has said so for a while: state that
/// only exists after an EVENT is structurally invisible to it, and no amount of
/// sweeping more rooms reaches it, because the entity is not there to sweep.
///
/// That silence read exactly like a pass, and five archetypes shipped inside it.
/// A GPT re-review found the first two by reading the spawn sites:
///
/// - `PortalShot` and `FallingHazard` carried a rollback CODEC and no rollback
///   ANCHOR. `rollback_component_clone::<T>` says what to save IF the entity is
///   in the envelope; `require_rollback::<T>` is what PUTS it there. Both looked
///   completely registered in a `rollback_registration.rs`, and both were inert
///   on the live entity — the registry listed them, `unaccounted_components`
///   counted them accounted, and nothing restored them.
/// - `Sentry`, `VortexWell` and the gravity grenade's `TemporaryZone`/`GravityZone`
///   were worse and quieter: not inert, ABSENT. No codec, no anchor, no waiver,
///   no line in the schema at all.
///
/// This test closes the hole by BUILDING the population instead of hoping to
/// find it. Each archetype comes into the world through the same named seam
/// production uses — `spawn_module_entity` (the sentry turret's, since it
/// became a module entity), `open_vortex_well`,
/// `open_temporary_gravity_well`, `drop_hazard`, and a real `PortalFireIntent`
/// through `portal_fire_system` — so a fixture cannot assemble a shape
/// production never builds. Then both existing sweeps run over the result.
///
/// ⭐ THE SEAMS ARE THE OTHER HALF OF THE FIX. Three of these five had no
/// callable spawn function at all: they were spawned inline inside a system that
/// first needs a held gauntlet, spent mana, an aim vector or a burnt fuse. An
/// archetype with no seam is an archetype no sweep can reach, so its state is
/// registered on trust forever.
#[test]
fn every_event_created_entity_is_registered_derived_or_waived_and_anchored() {
    use ambition_platformer2d::abilities::module_entity::{spawn_module_entity, ModuleEntity, Spawner};
    use ambition_platformer2d::abilities::thrown::gravity_grenade::open_temporary_gravity_well;
    use ambition_platformer2d::boss_encounter::{drop_hazard, FallingHazard};
    use ambition_platformer2d::actor::ActorFaction;
    use ambition_platformer2d::platformer::lifecycle::SessionSpawnScope;
    use ambition_platformer2d::platformer::sim_id::SimId;
    use ambition_platformer2d::portal::{PortalFireIntent, PortalGunColor, PortalShot};

    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()))
        .expect("sandbox sim builds");
    for _ in 0..8 {
        sim.step(AgentAction::default());
    }

    // A real body to aim the hazard at: its `target` is an ENTITY, and a hazard
    // pointed at nothing retires itself on the next tick.
    let target = {
        let world = sim.world_mut();
        let mut bodies = world
            .query_filtered::<Entity, (With<ambition_platformer2d::engine_core::BodyKinematics>, With<ambition_platformer2d::actor::BodyHealth>)>();
        bodies
            .iter(world)
            .next()
            .expect("the booted room has a body to drop a hazard on")
    };

    {
        let world = sim.world_mut();
        let mut commands = world.commands();
        spawn_module_entity(
            &mut commands,
            ModuleEntity::point("sentry", bevy::math::Vec2::new(96.0, 96.0), 5.0),
            Spawner {
                scope: SessionSpawnScope::UNSCOPED,
                side: ActorFaction::Player,
                team: None,
                presentation: None,
                // The identity production mints: these are dynamically-spawned sim
                // entities, and a turret's bolts mint under IT.
                id: SimId::spawned(&SimId::player_slot(0), 0),
            },
        );
        // The vortex well, a module entity like the turret.
        spawn_module_entity(
            &mut commands,
            ModuleEntity::point("vortex", bevy::math::Vec2::new(128.0, 96.0), 1.9),
            Spawner {
                scope: SessionSpawnScope::UNSCOPED,
                side: ActorFaction::Player,
                team: None,
                presentation: None,
                id: SimId::spawned(&SimId::player_slot(0), 1),
            },
        );
        open_temporary_gravity_well(
            &mut commands,
            SessionSpawnScope::UNSCOPED,
            bevy::math::Vec2::new(160.0, 96.0),
            Some(SimId::spawned(&SimId::player_slot(0), 2)),
        );
        drop_hazard(
            &mut commands,
            SessionSpawnScope::UNSCOPED,
            bevy::math::Vec2::new(192.0, 240.0),
            FallingHazard {
                size: bevy::math::Vec2::new(24.0, 24.0),
                gravity: 900.0,
                terminal: 600.0,
                align_tolerance: 8.0,
                target,
                impact_gate: "a_gate_this_test_never_reads".to_string(),
                vel_y: 0.0,
                dropping: false,
            },
            Some(SimId::spawned(&SimId::player_slot(0), 3)),
        );
        world.flush();
    }

    // The portal shot goes through the REAL system, not a hand-built bundle: the
    // defect was in what `portal_fire_system` spawns, so a fixture that spawned
    // its own `PortalShot` would be testing the fixture.
    sim.world_mut().write_message(PortalFireIntent {
        origin: bevy::math::Vec2::new(224.0, 96.0),
        dir: bevy::math::Vec2::new(1.0, 0.0),
        channel: ambition_platformer2d::portal::PortalChannel::Gun(PortalGunColor::BLUE),
        // This file asks whether the shot is COVERED by rollback, not whether it
        // is identified; the identity census in `rollback_populated_timeline`
        // owns that and mints there.
        id: None,
        room: None,
    });
    sim.step(AgentAction::default());

    //  ANTI-VACUITY, and it is the whole test. Every assertion below passes
    // on an EMPTY population, which is exactly the failure mode this file exists
    // to close: a sweep is silent about what is not there, and that silence
    // reads like an all-clear. Each archetype is counted before anything is
    // swept, so a seam that stops spawning turns this red rather than green.
    let counts = {
        let world = sim.world_mut();
        let kind_count = |world: &mut bevy::prelude::World, kind: &str| {
            world
                .query::<&ambition_platformer2d::abilities::module_entity::ModuleEntity>()
                .iter(world)
                .filter(|e| e.kind == kind)
                .count()
        };
        let sentries = kind_count(world, "sentry");
        let wells = kind_count(world, "vortex");
        let zones = world
            .query_filtered::<Entity, With<ambition_platformer2d::platformer::gravity::TemporaryZone>>()
            .iter(world)
            .count();
        let hazards = world
            .query_filtered::<Entity, With<FallingHazard>>()
            .iter(world)
            .count();
        let shots = world
            .query_filtered::<Entity, With<PortalShot>>()
            .iter(world)
            .count();
        [
            ("sentry", sentries),
            ("vortex well", wells),
            ("temporary gravity zone", zones),
            ("falling hazard", hazards),
            ("portal shot", shots),
        ]
    };
    for (what, count) in counts {
        assert!(
            count > 0,
            "no {what} exists after its production seam was driven, so the sweep \
             below would inspect a world without one and report a confident \
             all-clear — the exact false negative this test was written for"
        );
    }

    // And every one of them must be IN the swept population: existing is not the
    // same fact as being looked at.
    let population: BTreeSet<Entity> = simulated_population(&mut sim).into_iter().collect();
    let dynamic: Vec<(Entity, String)> = {
        let world = sim.world_mut();
        let mut found = Vec::new();
        for entity in world
            .query_filtered::<Entity, With<ambition_platformer2d::abilities::module_entity::ModuleEntity>>()
            .iter(world)
            .collect::<Vec<_>>()
        {
            found.push((entity, "sentry".to_string()));
        }
        for entity in world
            .query_filtered::<Entity, With<PortalShot>>()
            .iter(world)
            .collect::<Vec<_>>()
        {
            found.push((entity, "portal shot".to_string()));
        }
        for entity in world
            .query_filtered::<Entity, With<FallingHazard>>()
            .iter(world)
            .collect::<Vec<_>>()
        {
            found.push((entity, "falling hazard".to_string()));
        }
        found
    };
    for (entity, what) in &dynamic {
        assert!(
            population.contains(entity),
            "a live {what} ({entity}) is not in the swept population, so no \
             amount of sweeping reaches the event-created families"
        );
    }

    assert_components_accounted(&mut sim, "an event-created population");
    assert_no_inert_registrations(&mut sim, "an event-created population");
}
