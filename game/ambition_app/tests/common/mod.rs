#![allow(dead_code)]

//! Shared fixtures for `ambition_app` integration tests.
//!
//! Keep this intentionally small: integration tests should still read like
//! end-to-end scripts, but the neutral `AgentAction` and fixed-60Hz sim setup are
//! common enough that copying them into every test obscures the scenario logic.

pub mod scenario;
pub(crate) mod scene_trace;
pub(crate) mod film;
pub(crate) mod opening_review;
pub(crate) mod play;
pub mod schedule_order;
pub mod smash;
pub mod walk;
pub mod world;

use ambition_app::rl_sim::TimestepMode;
use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, Platformer2dSimHarnessOptions};
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::Entity;

/// A fully-neutral action; build scenario inputs with struct update:
/// `AgentAction { move_x: 1.0, ..base() }`.
pub fn base() -> AgentAction {
    AgentAction {
        move_x: 0.0,
        move_y: 0.0,
        left_pressed: false,
        right_pressed: false,
        up_pressed: false,
        down_pressed: false,
        jump: false,
        jump_held: false,
        jump_released: false,
        dash: false,
        attack: false,
        attack_held: false,
        attack_released: false,
        attack_strength: Default::default(),
        // A scripted action steers its attack with the movement axis; only a
        // C-stick replay says otherwise.
        attack_from_aim_stick: false,
        attack_aim: (0.0, 0.0),
        special: false,
        special_held: false,
        blink: false,
        blink_held: false,
        blink_released: false,
        pogo: false,
        interact: false,
        interact_held: false,
        projectile: false,
        projectile_held: false,
        projectile_released: false,
        fly_toggle: false,
        reset: false,
        return_to_leader: false,
        party_preference: Default::default(),
        start: false,
        activity: Default::default(),
        modifier: false,
        modifier_held: false,
        aim_x: 0.0,
        aim_y: 0.0,
        confirm: false,
        cancel_held: false,
    }
}

/// Hold full right for tests that only need a simple locomotion input.
pub fn hold_right() -> AgentAction {
    AgentAction {
        move_x: 1.0,
        ..base()
    }
}

/// The sandbox hub, where a test that names no room boots. A new game starts
/// in level 1's workshop instead (`worlds.ron` `entry_room`), which withholds
/// most of the kit and opens on a cutscene; these tests are about the robot's
/// whole kit and the hub's rooms.
pub const SANDBOX_HUB: &str = "central_hub_complex";

/// Harness options that boot the sandbox hub. A later `with_start_room` or
/// `with_required_start_room` names another room.
pub fn sandbox_options() -> Platformer2dSimHarnessOptions {
    Platformer2dSimHarnessOptions::default().with_start_room(SANDBOX_HUB)
}

/// The visible app's pre-simulation hook (`build_visible_app_with`) that
/// boots it in the sandbox hub, as [`sandbox_options`] does for the harness.
pub fn in_the_sandbox_hub(app: &mut bevy::prelude::App) {
    app.insert_resource(ambition_app::app::StartRoomOverride(SANDBOX_HUB.to_string()));
}

pub fn fixed_60hz_options() -> Platformer2dSimHarnessOptions {
    sandbox_options().with_timestep(TimestepMode::fixed_60hz())
}

pub fn fixed_60hz_room_options(room: &str) -> Platformer2dSimHarnessOptions {
    fixed_60hz_options().with_required_start_room(room)
}

pub fn fixed_60hz_sim() -> Platformer2dSimHarness {
    Platformer2dSimHarness::new_with_options(fixed_60hz_options())
        .expect("Platformer2dSimHarness::new")
}

/// Ambition's doors play a passage (`ZonePassageRules`, declared for its
/// rooms). A test whose subject is the crossing itself (its commit, its
/// cooldown, the room it arrives in) takes the passage away, so a door crosses
/// at once, as it does in a game that declares no passages.
pub fn doors_cross_at_once(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::session::rooms::passage::ZonePassageRules;
    use ambition_platformer2d::world::scoped_rules::{DeclaredRules, RulesScope};
    sim.world_mut()
        .resource_mut::<DeclaredRules<ZonePassageRules>>()
        .restate(RulesScope::UntaggedRooms, None);
}

/// Step until no driven body is in a door's passage: the body has come out of
/// the far door and has its control back. A walker that returns when the room
/// changes returns while the body still comes out, holding its control.
pub fn finish_passages(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::session::rooms::passage::ZonePassage;
    use ambition_platformer2d::characters::control::DrivingParticipant;
    for _ in 0..120 {
        let world = sim.world_mut();
        if world
            .query_filtered::<(), (bevy::prelude::With<ZonePassage>, bevy::prelude::With<DrivingParticipant>)>()
            .iter(world)
            .next()
            .is_none()
        {
            return;
        }
        sim.step(base());
    }
    panic!("a door's passage did not end within 120 steps");
}

pub fn fixed_60hz_room_sim(room: &str) -> Platformer2dSimHarness {
    Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(room))
        .expect("Platformer2dSimHarness::new")
}

/// Find the generated room that seats a character.
pub fn hall_rooms() -> &'static std::collections::HashMap<String, String> {
    static ROOMS: std::sync::OnceLock<std::collections::HashMap<String, String>> = std::sync::OnceLock::new();
    ROOMS.get_or_init(|| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ambition_map_assets/ambition_content/worlds/hall_of_characters.ldtk");
        let world: serde_json::Value = serde_json::from_slice(&std::fs::read(path).expect("Hall world"))
            .expect("Hall JSON");
        let mut seats = std::collections::HashMap::new();
        for level in world["levels"].as_array().expect("Hall levels") {
            for layer in level["layerInstances"].as_array().expect("room layers") {
                for entity in layer["entityInstances"].as_array().expect("layer entities") {
                    if entity["__identifier"] != "NpcSpawn" { continue; }
                    for field in entity["fieldInstances"].as_array().expect("spawn fields") {
                        if field["__identifier"] == "character_id" {
                            seats.insert(field["__value"].as_str().expect("character id").to_owned(),
                                         level["identifier"].as_str().expect("room id").to_owned());
                        }
                    }
                }
            }
        }
        seats
    })
}

pub fn hall_room_for(character: &str) -> String {
    hall_rooms().get(character).unwrap_or_else(|| panic!("the Hall has no seat for {character}")).clone()
}

/// Make the session one that BEGAN without `items`. The demo's starting bag
/// unlocks every real item (2026-10-30), so a fixture about how the player
/// GETS an item (a pickup, a boss drop, a grant) must first take the item
/// out of each place that remembers the start: the live bag, the bag the
/// session began with (a load keeps its unlocks), the bag's checkpoint, and
/// the save (its mirror already wrote the starter set). Without this, the
/// bag holds the item before the fixture acquires it, and the reading is
/// about the starter set, not about the acquisition.
///
/// Step the session at least once first: the bag's checkpoint lives on the
/// session root.
pub fn begin_without(sim: &mut Platformer2dSimHarness, items: &[ambition_platformer2d::item::Item]) {
    use ambition_platformer2d::item::OwnedItems;
    use ambition_platformer2d::item_runtime::pickup::minted_horizon::OwnedItemsBaseline;
    use ambition_platformer2d::item_runtime::starting_bag::StartingBag;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    let without = |bag: &OwnedItems| {
        let mut bag = bag.clone();
        for item in items {
            bag.take(*item, u32::MAX);
        }
        bag
    };
    let world = sim.world_mut();
    let starting = without(world.resource::<StartingBag>().bag());
    world.insert_resource(StartingBag::of(starting));
    let live = without(world.resource::<OwnedItems>());
    *world.resource_mut::<OwnedItems>() = live.clone();
    ambition_platformer2d::platformer::lifecycle::session_world_component_mut::<OwnedItemsBaseline>(world)
        .expect("the live session root carries the bag's checkpoint")
        .adopt(live);
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let gone: Vec<&str> = items.iter().map(|item| catalog.id(*item).expect("a named item")).collect();
    let mut save = world.resource_mut::<AmbitionGameSave>();
    if save.data().inventory_saved() {
        let wallet = save.data().wallet();
        let kept = save.data().items().iter().filter(|row| !gone.contains(&row.id.as_str())).cloned().collect();
        save.data_mut().set_inventory(kept, wallet);
    }
}

#[cfg(feature = "portal")]
use ambition_platformer2d::portal::PlacedPortal;

/// Return all currently-live authored portal pairs, after any link resolution.
///
/// `portal_lab` now authors explicit `link` ids. After the app steps once,
/// linked portals are assigned generated `Indexed` channels, so tests should not
/// assume the old Purple/Yellow channels remain on the live `PlacedPortal`s.
#[cfg(feature = "portal")]
pub fn authored_portal_pairs(
    sim: &mut Platformer2dSimHarness,
) -> Vec<(PlacedPortal, PlacedPortal)> {
    let mut q = sim.world_mut().query::<&PlacedPortal>();
    let world = sim.world();
    let mut portals: Vec<PlacedPortal> = q
        .iter(world)
        .filter(|p| !p.channel.is_gun_pair())
        .cloned()
        .collect();
    portals.sort_by(|a, b| {
        a.pos
            .x
            .total_cmp(&b.pos.x)
            .then(a.pos.y.total_cmp(&b.pos.y))
            .then(a.channel.name().cmp(&b.channel.name()))
    });

    let mut pairs = Vec::new();
    for entry in &portals {
        if let Some(exit) = portals
            .iter()
            .find(|candidate| candidate.channel == entry.channel.partner())
        {
            pairs.push((entry.clone(), exit.clone()));
        }
    }
    pairs
}

/// First live authored pair in deterministic left-to-right/top-to-bottom order.
#[cfg(feature = "portal")]
pub fn first_authored_portal_pair(
    sim: &mut Platformer2dSimHarness,
) -> (PlacedPortal, PlacedPortal) {
    authored_portal_pairs(sim)
        .into_iter()
        .next()
        .expect("room has a linked authored portal pair")
}

/// First floor-to-floor authored pair, used by tests that must exercise a floor
/// carve instead of a wall/ceiling portal.
#[cfg(feature = "portal")]
pub fn first_floor_authored_portal_pair(
    sim: &mut Platformer2dSimHarness,
) -> (PlacedPortal, PlacedPortal) {
    authored_portal_pairs(sim)
        .into_iter()
        .find(|(entry, exit)| entry.normal.y < -0.5 && exit.normal.y < -0.5)
        .expect("room has a linked floor-to-floor authored portal pair")
}

/// Drive `vertical_shaft`'s authored enemy, and return the body and the
/// identity its room minted it under.
///
/// It lives here rather than in one of them because `carried_item_crosses_rooms` and
/// `a_save_remembers_where_you_left_things` are siblings, not a hierarchy.
///
/// the possession is asserted here, once. A test whose setup silently
/// failed to possess anything measures a body nobody is driving, and every
/// assertion about custody below would pass for the wrong reason.
pub fn possess_the_authored_enemy(sim: &mut Platformer2dSimHarness) -> (Entity, SimId) {
    use ambition_platformer2d::characters::brain::Brain;
    use ambition_platformer2d::engine_core::BodyKinematics;

    for _ in 0..30 {
        sim.step(base());
    }
    let (actor, id) = {
        let world = sim.world_mut();
        let mut q = world.query::<(Entity, &SimId, &Brain, &BodyKinematics)>();
        q.iter(world)
            .find(|(_, id, _, _)| id.as_str().starts_with("placement:EnemySpawn"))
            .map(|(e, id, _, _)| (e, id.clone()))
            .expect("'vertical_shaft' authors an enemy with a placement identity")
    };
    assert!(
        possess_by_holding_on(sim, actor),
        "setup: nothing below is about a driven body unless one is being driven"
    );
    (actor, id)
}

/// The body the primary seat possesses, if any.
pub fn primary_possessed(sim: &Platformer2dSimHarness) -> Option<Entity> {
    sim.world()
        .resource::<ambition_platformer2d::actors::control::possession::PossessionState>()
        .get(ambition_platformer2d::characters::control::PlayerSlot::PRIMARY)
        .possessed
}

/// Hold Down+Interact on `target` until the primary seat possesses it, for up
/// to 900 frames. The player is put back on the target every frame: the target
/// fights back, and a staggered player drifts out of the possession radius,
/// which is a spacing race rather than anything a caller tests. Answers
/// whether the possession committed; it returns on the step that committed it.
pub fn possess_by_holding_on(sim: &mut Platformer2dSimHarness, target: Entity) -> bool {
    for i in 0..900 {
        if let Some(here) = sim
            .world()
            .get::<ambition_platformer2d::engine_core::BodyKinematics>(target)
            .map(|k| (k.pos.x, k.pos.y))
        {
            sim.teleport_player(here);
        }
        sim.step(AgentAction { move_y: 1.0, interact: i == 0, interact_held: true, ..base() });
        if primary_possessed(sim) == Some(target) {
            return true;
        }
    }
    false
}

/// THIS App's resident character pages, judged per App.
///
/// The image-stage ledger is a process-global static and `app_it` runs its
/// tests as threads of one process, so reading the ledger's resident rows
/// directly counts every sibling test's pages too — a "leak" that tracks
/// whoever else happens to be running (measured 2026-09-02: 15→14 on one
/// schedule, 20→19 on another, always a page some other App owned). Asset ids
/// are per-arena indices and collide across Apps by construction, so the id
/// alone cannot attribute a row either.
///
/// ⭐ What IS per App: `Assets<Image>` and the asset server's path for each
/// id. So residency is read from this App's own assets and the ledger is
/// consulted only as a CLASSIFIER — "was this PATH demanded on the
/// `character-sheet` road". A sibling's row can share an index; it cannot make
/// a page resident here that is not.
///
/// ⛔⛤ **AND THE CLASSIFIER WAS KEYED ON THE ID, WHICH IS THE ONE THING THE
/// PARAGRAPH ABOVE SAYS COLLIDES — MEASURED 2026-09-16.** It read
/// `ledger.get(id)` and then dropped the page unless the row's path matched
/// this App's path for that id. A sibling that inserts the same index with a
/// different path OVERWRITES the row, so the mismatch branch discarded THIS
/// App's page: the guard written to keep siblings out was throwing this App's
/// own rows away.
///
/// Instrumented over one 6-arm `hall_transition_cover` run, counting why each
/// image was rejected:
///
/// ```text
/// no-path=22 no-row=0 other-source=76 PATH-MISMATCH=120 kept=29
/// no-path=22 no-row=8 other-source=70 PATH-MISMATCH=9   kept=138
/// ```
///
/// ⇒ One arm kept 29 of 149 and its neighbour kept 138, decided by whoever else
/// was running. `two_round_trips_through_the_gallery_return_the_same_working_set`
/// compares two samples of that number, which is how it failed a full lane on
/// *"70 → 71 pages"* while passing alone at 149 three times byte-identically.
///
/// ⭐ A path is a property of the ASSET, not of the App that loaded it, so the
/// classifier is built path-keyed: every row the ledger holds, by path. Any App
/// that loaded the path answers the same question about it.
///
/// Returns `(path, megapixels)` for every such page.
pub fn resident_character_pages(app: &bevy::prelude::App) -> Vec<(String, f64)> {
    resident_character_pages_classified_by(app, &character_sheet_paths())
}

/// The classifier: every path any arm in this process has demanded on the
/// `character-sheet` road.
///
/// ⛔⛤ **IT ONLY GROWS, AND AN ARM THAT SAMPLES IT TWICE IS USING TWO
/// INSTRUMENTS.** Keying it on paths instead of asset ids fixed a census that
/// read 29 of 149 pages; it did NOT make the set stable during one arm's
/// window, because a sibling arm demanding a new character-sheet path mid-window
/// adds a row, and any page of that path already resident in THIS App starts
/// counting. `two_round_trips_through_the_gallery_return_the_same_working_set`
/// failed a full workspace run on *"126 → 127 pages"* with its REALIZATION count
/// identical at 258 on both laps and megapixels up by exactly one page — the
/// signature of the instrument moving, not the App retaining.
///
/// ⇒ An arm that COMPARES two samples takes this once and passes it to both
/// readings. `resident_character_pages` re-reads it, which is right for a
/// single-sample caller.
pub fn character_sheet_paths() -> std::collections::BTreeSet<String> {
    let ledger = ambition_platformer2d::sprite_sheet::game_assets::image_stages::ledger();
    ledger
        .rows()
        .filter(|row| row.source == Some("character-sheet"))
        .filter_map(|row| row.path.clone())
        .collect()
}

/// Every image resident in THIS App, by path, with its megapixels — UNCLASSIFIED.
///
/// ⭐ **RESIDENCY IS A PROPERTY OF THIS APP AND CLASSIFICATION IS NOT**, so an
/// arm that compares two moments records this at each moment and classifies ONCE
/// at the end. Then a page classified between the two moments lands in BOTH
/// sets and cancels, while a page that genuinely arrived between them does not —
/// which is the separation a frozen classifier alone cannot make, because the
/// App's own new load is exactly what puts a path in the ledger late.
pub fn resident_image_paths(app: &bevy::prelude::App) -> Vec<(String, f64)> {
    use bevy::prelude::{Assets, Image};
    let world = app.world();
    let images = world.resource::<Assets<Image>>();
    let server = world.resource::<bevy::asset::AssetServer>();
    let mut out = Vec::new();
    for (id, image) in images.iter() {
        let Some(path) = server.get_path(id).map(|path| path.to_string()) else {
            continue;
        };
        let megapixels = f64::from(image.width()) * f64::from(image.height()) / 1.0e6;
        out.push((path, megapixels));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// [`resident_character_pages`] against a classifier the caller holds still.
pub fn resident_character_pages_classified_by(
    app: &bevy::prelude::App,
    character_sheet_paths: &std::collections::BTreeSet<String>,
) -> Vec<(String, f64)> {
    use bevy::prelude::{Assets, Image};
    let world = app.world();
    let images = world.resource::<Assets<Image>>();
    let server = world.resource::<bevy::asset::AssetServer>();
    let mut out = Vec::new();
    for (id, image) in images.iter() {
        let Some(path) = server.get_path(id).map(|path| path.to_string()) else {
            continue;
        };
        if !character_sheet_paths.contains(&path) {
            continue;
        }
        let megapixels = f64::from(image.width()) * f64::from(image.height()) / 1.0e6;
        out.push((path, megapixels));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// The resident character pages of THIS App that no realization in its
/// tables (character sheets or props) owns. A retired realization drops its
/// pages' last handles, so a page still resident with no owner is held by
/// something else — the leak the residency rule exists to catch.
pub fn orphan_character_pages(app: &bevy::prelude::App) -> Vec<String> {
    let assets = app
        .world()
        .resource::<ambition_platformer2d::sprite_sheet::game_assets::GameAssets>();
    let owned: std::collections::BTreeSet<String> = assets
        .characters
        .resident_sheets()
        .map(|(_, sheet)| sheet)
        .chain(assets.characters.props.values())
        .flat_map(|sheet| sheet.pages.iter())
        .filter_map(|page| page.texture.path().map(|path| path.to_string()))
        .collect();
    resident_character_pages(app)
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| !owned.contains(path))
        .collect()
}

/// A sync-test rollback sim owned the way the SHIPPED GAME owns it.
///
/// ⛔⛔ **THE DEFAULT ROLLBACK FIXTURE IS NOT THE SHIPPED OWNERSHIP MODE, AND
/// UNTIL 2026-09-18 NOTHING IN THIS WORKSPACE EXERCISED THE ONE THAT IS.**
/// `with_sync_test_rollback_settings` installs the session through
/// `start_sync_test_session`, which stamps `SyncTestOwner::Caller`;
/// `locally_rebasable_timeline` answers only for `SyncTestOwner::LocalMaintainer`.
/// So on the ordinary fixture `mechanical_mutation_boundary` reports
/// `ForeignTimeline` and `decide_mechanical_edit_admission` REFUSES every
/// developer edit — correctly, because a harness that installed its own timeline
/// did not ask for it to be rebased. The shipped game arms `LocalSessionPolicy`
/// (the rollback observatory does it) and `maintain_local_session` installs the
/// session as `LocalMaintainer`, where the same edit is ADMITTED and the baseline
/// is stood down and rebased.
///
/// ⇒ Measured when this was written: `LocalSessionPolicy` appeared NOWHERE in
/// `game/ambition_app/tests/` or `crates/ambition_sim_harness/src/`, so every
/// rollback arm in the suite sat on the refusing side of the admission road
/// without saying so. Reach for this whenever an arm's subject involves a
/// mechanical edit, a session rebase, or anything that asks whether this host may
/// stop its own timeline.
///
/// ⚠ **IT STOPS THE CALLER-OWNED SESSION AND LETS THE MAINTAINER BUILD ITS OWN**,
/// rather than editing `RollbackSessionOwnership` in place: the owner stamp and
/// the installed session are ONE FACT, and writing half of it is how a fixture
/// comes to describe a world that cannot exist.
pub fn hand_the_timeline_to_the_local_maintainer(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::rollback::local_session::LocalSessionPolicy;

    let world = sim.world_mut();
    ambition_platformer2d::rollback::stop_session(world);
    // ⚠ THE ORDER IS `(check_distance, max_prediction_window)` AND GGRS REQUIRES
    // THE FIRST TO BE SMALLER — the same 4 and 10 every rollback arm here uses.
    // Inverting them does not fail loudly: `maintain_local_session` catches
    // `Invalid Request: Check distance too big`, records it in
    // `LocalSessionOwnership::last_error` and carries on with NO session, so the
    // arm silently becomes a no-rollback arm that PASSES.
    world.insert_resource(LocalSessionPolicy {
        check_distance: 4,
        max_prediction_window: 10,
        autostart: true,
    });
}

/// A rollback sim whose timeline this host owns, settled for `frames`.
///
/// The settle matters: `maintain_local_session` starts GGRS only once gameplay is
/// active (`session_world_entity(world).is_some()`), so a fixture that asserts
/// immediately after construction is asserting about a world with no timeline.
pub fn maintainer_owned_rollback_sim(frames: usize) -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(
        fixed_60hz_options().with_sync_test_rollback_settings(4, 10),
    )
    .expect("the sandbox builds headlessly under a sync-test session");
    hand_the_timeline_to_the_local_maintainer(&mut sim);
    for _ in 0..frames {
        sim.step(base());
    }
    // ⛔⛤ **THE FIXTURE ANSWERS FOR ITSELF, BECAUSE THE ARMS COULD NOT.**
    // Inverting the settings pair above leaves GGRS refusing the session —
    // `maintain_local_session` records `Invalid Request: Check distance too big`
    // and carries on with NONE — and a rollback arm handed that world passes
    // while measuring nothing: the admission reads `NoTimeline` and publishes
    // anything, and `rollback_health()` on a sessionless world reports fine.
    // Three arms of `a_dev_clone_survives_a_rewind` stayed green under exactly
    // that poison. So every caller that asked for a settled session gets the
    // check here instead of remembering to write it.
    //
    // ⚠ ONLY WHEN `frames > 0`: `maintain_local_session` installs GGRS on the
    // first step, once gameplay is active, so at zero frames there is nothing
    // to read yet and two arms deliberately want that moment.
    if frames > 0 {
        let boundary = format!(
            "{:?}",
            ambition_platformer2d::rollback::mechanical_mutation_boundary(sim.world())
        );
        assert_eq!(
            boundary, "LocallyRebasable",
            "this fixture promises a live timeline THIS host owns after {frames} frame(s) \
             and the boundary reports `{boundary}`. `NoTimeline` means no session was \
             installed — check the `(check_distance, max_prediction_window)` order above; \
             `ForeignTimeline` means it is caller-owned and every mechanical edit is refused"
        );
        sim.rollback_health().unwrap_or_else(|error| {
            panic!("this fixture promises a healthy timeline after {frames} frame(s): {error}")
        });
    }
    sim
}

/// The loading zone in the active room whose Door leads to `target`.
///
/// Asks the room set the question a player's transition asks
/// (`transition_for_player` on the zone's own box), so the door is the one the
/// resolver would take. Panics naming every room this room's doors reach.
pub fn door_to(
    sim: &mut Platformer2dSimHarness,
    target: &str,
) -> ambition_platformer2d::world::rooms::LoadingZone {
    loading_zone_to(sim, target, true)
}

/// The loading zone in the active room, of any activation, that leads to
/// `target`. [`door_to`] with walk and edge exits too.
pub fn zone_to(
    sim: &mut Platformer2dSimHarness,
    target: &str,
) -> ambition_platformer2d::world::rooms::LoadingZone {
    loading_zone_to(sim, target, false)
}

fn loading_zone_to(
    sim: &mut Platformer2dSimHarness,
    target: &str,
    doors_only: bool,
) -> ambition_platformer2d::world::rooms::LoadingZone {
    let before = sim.observation().active_room.clone();
    let world = sim.world_mut();
    // The live room the player stands in: with two live rooms, "the" live
    // room is not a fact.
    let stamp = world
        .query_filtered::<&ambition_platformer2d::platformer::lifecycle::InRoomInstance, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
        .single(world)
        .ok()
        .map(|stamp| stamp.0);
    let live_definition = ambition_platformer2d::world::rooms::live_room_definition_in(world, stamp).cloned()
        .expect("the player is in a live room");
    let mut query = world.query::<&ambition_platformer2d::world::rooms::RoomSet>();
    let room_set = query
        .iter(world)
        .next()
        .expect("the session has an active room set");
    let mut reachable: Vec<String> = Vec::new();
    let mut chosen = None;
    for zone in &room_set.spec(&live_definition).loading_zones {
        if doors_only
            && zone.activation != ambition_platformer2d::world::rooms::LoadingZoneActivation::Door
        {
            continue;
        }
        let Some(transition) = room_set.transition_for_player(
            &live_definition,
            zone.aabb,
            ambition_platformer2d::engine_core::Vec2::ZERO,
            true,
        ) else {
            continue;
        };
        let destination = transition.target.spec();
        reachable.push(destination.id.clone());
        if destination.id == target {
            chosen = Some(zone.clone());
            break;
        }
    }
    chosen.unwrap_or_else(|| {
        panic!("'{before}' has no zone to '{target}' (doors only: {doors_only}); its zones reach {reachable:?}")
    })
}

/// Stand in the door to `target` and retry Interact until the actor crosses.
/// Return the arrival room within 120 frames.
pub fn walk_through_the_door_to(sim: &mut Platformer2dSimHarness, target: &str) -> String {
    use ambition_platformer2d::engine_core::AabbExt as _;
    let before = sim.observation().active_room.clone();
    let door = door_to(sim, target);
    let center = door.aabb.center();
    sim.teleport_player((center.x, center.y));
    for frame in 0..120 {
        let room = sim
            .step(AgentAction {
                interact: frame % 2 == 0,
                interact_held: frame % 2 == 0,
                ..base()
            })
            .active_room;
        if room != before {
            // Ambition's doors play a passage: come out of the far door, with
            // control back, before the caller acts.
            finish_passages(sim);
            return room;
        }
    }
    let observed = sim.observation();
    panic!(
        "Interact did not cross the '{}' door of '{before}': position {:?}, hitstun {}, room {}",
        door.name, observed.player_pos, observed.in_hitstun, observed.active_room,
    );
}

/// S7's sharp rows: outside the peer checksum, float-bearing, read by an
/// unfiltered per-tick query and mutably borrowed in production. Row names, as
/// the registry spells them.
pub const SHARP_ROWS: [&str; 11] = [
    "item.ground_item",
    "actor.animation_facts",
    "portal.placed",
    "body.death_beat",
    "actor.render_size",
    "feature.hazard",
    "player.blink_camera_state",
    "portal.emission",
    "portal.gun_pickup",
    "portal.shot",
    "entity.transform",
];

/// The value of a component as its `Debug` text, hashed. `Debug` prints each
/// float as the shortest text that reads back to the same bits, so two values
/// hash alike only if they are equal bit for bit.
fn debug_value<T: std::fmt::Debug>(value: &T) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{value:?}").hash(&mut hasher);
    hasher.finish()
}

/// Give each sharp row a value probe.
///
/// ⛔ Registration gives each of them a presence probe, whose census is a
/// carrier count with `xor: 0`. A census comparison of two hosts or two peers
/// then compares only how many carriers each row has, never a value (measured
/// 2026-10-03: all eleven were presence-only). A value probe is a diagnostic
/// and reaches no checksum two peers compare.
///
/// Returns the type names strengthened; each one must be in the registry.
pub fn strengthen_the_sharp_rows(world: &mut bevy::prelude::World) -> Vec<&'static str> {
    use ambition_platformer2d as p;
    let mut probes = world.resource_mut::<p::rollback::RollbackChecksumProbes>();
    let mut strengthened = Vec::new();
    macro_rules! strengthen {
        ($($ty:ty),* $(,)?) => {$(
            assert!(
                probes.strengthen_with::<$ty>(debug_value::<$ty>),
                "`{}` has no rollback probe to strengthen",
                std::any::type_name::<$ty>()
            );
            strengthened.push(std::any::type_name::<$ty>());
        )*};
    }
    strengthen!(
        p::held_items::GroundItem,
        p::characters::actor::body::BodyAnimFacts,
        p::portal::PlacedPortal,
        p::combat::components::DeathBeat,
        p::combat::components::ActorRenderSize,
        p::combat::hazard_runtime::HazardFeature,
        p::platformer::camera_ease::PlayerBlinkCameraState,
        p::portal::PortalEmission,
        p::portal::PortalShot,
        bevy::prelude::Transform,
    );
    strengthened
}

/// Give each row of S7's float census a value probe: outside the peer
/// checksum, no value projection, read by an unfiltered per-tick query and
/// float-bearing (`scripts/measure/measure_unchecksummed_rollback_rows.py`, 23 rows on
/// 2026-10-03). The sharp rows are the eleven of them that production also
/// writes. See [`strengthen_the_sharp_rows`]. 22 here: `lifecycle.room_visual`
/// (`RoomVisual`) is a unit marker, so its presence is its whole value and its
/// presence probe is already exact.
pub fn strengthen_the_float_rows(world: &mut bevy::prelude::World) -> Vec<&'static str> {
    use ambition_platformer2d as p;
    let mut strengthened = strengthen_the_sharp_rows(world);
    let mut probes = world.resource_mut::<p::rollback::RollbackChecksumProbes>();
    macro_rules! strengthen {
        ($($ty:ty),* $(,)?) => {$(
            assert!(
                probes.strengthen_with::<$ty>(debug_value::<$ty>),
                "`{}` has no rollback probe to strengthen",
                std::any::type_name::<$ty>()
            );
            strengthened.push(std::any::type_name::<$ty>());
        )*};
    }
    strengthen!(
        p::platformer::body::SpawnBaseline,
        p::combat::components::ActorSpriteOffset,
        p::sprite_sheet::character::sheets::SpritePosedBody,
        p::characters::brain::boss_pattern::BossCapability,
        p::boss_encounter::BossConfig,
        p::boss_encounter::BossOverrides,
        p::combat::components::CombatTuning,
        p::encounter::EncounterCameraZoom,
        p::mount::MountedSize,
        p::platformer::body::Mass,
        p::mount::Mountable,
    );
    strengthened
}

/// The frames a session is stepped after its route is active, for a caller
/// that wants a settled session: the player lands and the first room's
/// arrivals end. Each frame of the shipped session costs ~36 ms in a test,
/// so this is the measured need, not a margin; a caller that waits for
/// something slower waits for that thing.
pub const SETTLE_FRAMES_AFTER_ACTIVATION: usize = 30;

/// Step `app` until `route` is ready (`ambition_app::app::readiness`: active,
/// nothing pending or loading, its music begun). Answers the number of frames
/// it stepped. The wait is bounded by time, because what it waits for runs on
/// other threads.
///
/// # Panics
///
/// When the route is not ready after `READINESS_CEILING`, naming what was
/// missing.
pub fn step_until_route_is_active(app: &mut bevy::prelude::App, route: &str) -> usize {
    ambition_app::app::readiness::step_until_ready(app, route)
        .unwrap_or_else(|missing| panic!("the route `{route}` is not ready: {missing:?}"))
}

/// [`step_until_route_is_active`], then [`SETTLE_FRAMES_AFTER_ACTIVATION`]
/// frames: a session that is live and settled. Answers the frame the route
/// was active on.
pub fn step_until_route_is_active_and_settled(app: &mut bevy::prelude::App, route: &str) -> usize {
    let active_on = step_until_route_is_active(app, route);
    for _ in 0..SETTLE_FRAMES_AFTER_ACTIVATION {
        app.update();
    }
    active_on
}

/// The frames of a loop that watches an activation: at least 240 frames
/// observed (the span these arms read), and on until the route has been ready
/// for [`SETTLE_FRAMES_AFTER_ACTIVATION`] frames. The wait for readiness is
/// bounded by time, as [`step_until_route_is_active`]'s is.
///
/// ```ignore
/// let mut window = ActivationWindow::new("ambition_gameplay");
/// for frame in 0.. {
///     if window.closed(&app) {
///         break;
///     }
///     app.update();
///     // what the arm reads on each frame
/// }
/// ```
pub struct ActivationWindow {
    route: &'static str,
    started: std::time::Instant,
    ceiling: std::time::Duration,
    frames: usize,
    active_on: Option<usize>,
}

impl ActivationWindow {
    pub fn new(route: &'static str) -> Self {
        Self {
            route,
            started: std::time::Instant::now(),
            ceiling: ambition_app::app::readiness::READINESS_CEILING,
            frames: 0,
            active_on: None,
        }
    }

    /// Asked before each frame of the loop. `true` when the loop has stepped
    /// its frames.
    ///
    /// # Panics
    ///
    /// When the route is not ready after `READINESS_CEILING`.
    pub fn closed(&mut self, app: &bevy::prelude::App) -> bool {
        let active = ambition_app::app::readiness::Readiness::of(app.world()).ready_on(self.route);
        if active && self.active_on.is_none() {
            self.active_on = Some(self.frames);
        }
        let closed = self.frames >= 240
            && self
                .active_on
                .is_some_and(|active_on| self.frames >= active_on + SETTLE_FRAMES_AFTER_ACTIVATION);
        if !closed {
            assert!(
                self.active_on.is_some() || self.started.elapsed() < self.ceiling,
                "the route `{}` is not ready after {} frames and {:?}",
                self.route,
                self.frames,
                self.started.elapsed()
            );
            if self.frames > 240 {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            self.frames += 1;
        }
        closed
    }
}

/// Seat each live room on the set's current version of its room, without
/// change detection. For a test that edits the room set in place: a live
/// room reads the definition it holds, and a changed one rebuilds the room.
pub fn reseat_quietly(world: &mut bevy::prelude::World) {
    use ambition_platformer2d::world::rooms::{LiveRoomDefinition, RoomSet};
    let Some(set) = ambition_platformer2d::platformer::lifecycle::session_world_component::<RoomSet>(world).cloned() else {
        return;
    };
    let mut roots = world.query_filtered::<
        &mut LiveRoomDefinition,
        bevy::prelude::With<ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot>,
    >();
    for mut definition in roots.iter_mut(world) {
        if let Some(current) = set.definition_by_id(definition.id()) {
            *bevy::ecs::change_detection::DetectChangesMut::bypass_change_detection(&mut definition) = current;
        }
    }
}

/// `gnu_ton_arena`'s giant: the one authored limbed mount (two fists and a
/// hoof, each a body of its own). GNU-ton fights beside it and does not ride
/// it, so its saddle is empty; he is taken out of the room so his conductor
/// does not pose it under a rider a test boards.
pub fn the_arena_giant(sim: &mut Platformer2dSimHarness) -> Entity {
    use ambition_platformer2d::boss_encounter::BossConfig;
    let scholar = {
        let world = sim.world_mut();
        world
            .query::<(Entity, &BossConfig)>()
            .iter(world)
            .find_map(|(body, boss)| (boss.behavior.id == ambition_content::bosses::gnu_ton::GNU_TON_ID).then_some(body))
            .expect("the arena authors GNU-ton")
    };
    let (giant, rides) =
        ambition_platformer2d::boss_encounter::conduct::conducted_host(sim.world(), scholar).expect("the arena authors his giant beside him");
    assert!(!rides, "setup: GNU-ton rides his giant");
    assert!(
        // An unridden mount has no saddle yet: boarding gives it one.
        sim.world().get::<ambition_platformer2d::mount::MountSlot>(giant).is_none_or(|slot| slot.rider.is_none()),
        "setup: the giant's saddle is empty"
    );
    sim.world_mut().despawn(scholar);
    giant
}

/// A passive pirate `name` spawned on `mount`'s back in its room, licensed
/// for it, and boarded. Asserts it rides.
pub fn board_a_pirate(sim: &mut Platformer2dSimHarness, mount: Entity, name: &str) -> Entity {
    use ambition_platformer2d::characters::brain::Brain;
    let seat = sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(mount).expect("a mount body").pos
        + ambition_platformer2d::engine_core::Vec2::new(0.0, -500.0);
    sim.spawn_enemy_character_at(
        name,
        "Pirate Raider",
        (seat.x, seat.y),
        (22.0, 39.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
        "npc_pirate_raider",
    );
    let rider = {
        let world = sim.world_mut();
        world
            .query::<(Entity, &ambition_platformer2d::combat::components::FeatureId)>()
            .iter(world)
            .find(|(_, feature)| feature.as_str() == name)
            .map(|(entity, _)| entity)
            .expect("the pirate spawned")
    };
    // A staged spawn names no live room, so it is given the mount's stamp, as
    // an authored body of that room has.
    let room = sim.world().get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(mount).copied().expect("the mount's room");
    let class = sim.world().get::<ambition_platformer2d::mount::Mountable>(mount).expect("a mount").class.clone();
    sim.world_mut().entity_mut(rider).insert((room, Brain::stand_still(), ambition_platformer2d::mount::CanPilot { classes: vec![class] }));
    assert_eq!(ambition_platformer2d::mount::BoardCase::in_world(sim.world(), rider, mount).refusal(), None, "setup: the mount refuses {name}");
    assert!(ambition_platformer2d::mount::board(sim.world_mut(), rider, mount), "setup: {name} boards the mount");
    for _ in 0..5 {
        sim.step(base());
    }
    assert_eq!(ambition_platformer2d::mount::active_mount_in(sim.world(), rider), Some(mount), "setup: {name} rides the mount");
    rider
}

/// Load the authored rooms with the vocabulary of all providers.
pub fn shipped_rooms() -> ambition_platformer2d::world::rooms::RoomSet {
    let world_manifest = ambition_content::worlds::world_manifest();
    let project = ambition_platformer2d::ldtk_map::LdtkProject::load_default_for_dev(&world_manifest)
        .expect("the shipped LDtk project loads");
    project
        .to_room_set(&world_manifest, &ambition_app::composed_ldtk_vocabulary())
        .expect("it lowers to rooms")
}
