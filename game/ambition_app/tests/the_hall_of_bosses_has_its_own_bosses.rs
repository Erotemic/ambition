//! The Hall of Bosses has its own instance of each boss (Jon, 2026-10-06).
//!
//! It did not: its Mockingbird and Clockwork Warden doors led into the main
//! game's rooms (`mockingbird_arena`, `basement_boss`), so you walked through a
//! door in the hall and came out of the cove or the hub. Now those two doors
//! lead to the hall's own copies, PRACTICE rooms (`RoomMetadata::practice`)
//! whose bosses are separate placements from the main game's. (The
//! Mockingbird's copy is its shore, `hall_mockingbird_arena`, under its own
//! sky, `hall_mockingbird_sky`, where it is fought.)

#![cfg(feature = "rl_sim")]

use ambition_app::AmbitionSim;
use ambition_app::{AgentAction, Platformer2dSimHarness, TimestepMode};
use ambition_platformer2d::boss_encounter::BossConfig;
use std::collections::BTreeSet;

const HALL: &str = "hall_of_bosses";

fn shipped_rooms() -> ambition_platformer2d::world::rooms::RoomSet {
    let world_manifest = ambition_content::worlds::world_manifest();
    let project = ambition_platformer2d::ldtk_map::LdtkProject::load_default_for_dev(&world_manifest)
        .expect("the shipped LDtk project loads");
    project
        .to_room_set(&world_manifest, &ambition_app::composed_ldtk_vocabulary())
        .expect("it lowers to rooms")
}

/// ⭐ Every door out of the hall leads to a room whose way out leads back to
/// the hall: walking through a hall door never puts you somewhere else.
#[test]
fn every_hall_door_leads_to_a_room_that_returns_to_the_hall() {
    let rooms = shipped_rooms();
    let links = rooms.canonical_links();
    let into_hall: BTreeSet<&str> = links
        .iter()
        .filter(|link| link.to_room == HALL)
        .map(|link| link.from_room.as_str())
        .collect();
    let doors: Vec<_> = links.iter().filter(|link| link.from_room == HALL).collect();
    assert!(doors.len() >= 9, "precondition: the hall's doors are read ({})", doors.len());
    let one_way: Vec<String> = doors
        .iter()
        .filter(|door| !into_hall.contains(door.to_room.as_str()))
        .map(|door| format!("{} -> {}", door.from_zone, door.to_room))
        .collect();
    assert!(
        one_way.is_empty(),
        "these hall doors lead into a room with no way back to the hall, so the player \
         comes out somewhere else: {one_way:?}"
    );
}

/// The hall's Mockingbird, Warden and Wolfenstein are practice copies at their own
/// placements; the main game's are neither.
#[test]
fn the_halls_copied_bosses_are_practice_copies_at_their_own_placements() {
    let rooms = shipped_rooms();
    let room = |id: &str| {
        rooms
            .rooms
            .iter()
            .find(|room| room.id == id)
            .unwrap_or_else(|| panic!("room {id} is authored"))
    };
    for (hall_room, placements, game_room) in [
        // The Mockingbird is fought in the sky over its shore (2026-10-06).
        ("hall_mockingbird_sky", &["hall.mockingbird"][..], "mockingbird_sky"),
        ("hall_warden_arena", &["hall.clockwork_warden"][..], "basement_boss"),
        // Castle Godwin's throne room, cloned into the hall (2026-10-17):
        // Wolfenstein, and the Inugami that rises from him (2026-10-20).
        ("hall_wolfenstein_arena", &["hall.wolfenstein", "hall.wolfenstein_inugami"][..], "castle_godwin_throne"),
        // Hylbert's hotel's haunted wing, cloned into the hall (2026-11-11).
        ("hall_gram_reaper_arena", &["hall.gram_reaper"][..], "math_hotel_gram_reaper"),
        // The final boss's stage, cloned into the hall (2026-11-12).
        ("hall_bossofthegame_stage", &["hall.bossofthegame"][..], "boss_main_stage"),
        ("hall_barrow_king_tomb", &["hall.barrow_king"][..], "intro_barrow_royal_tomb"),
        ("hall_mother_lode_arena", &["hall.mother_lode"][..], "science_mine_lode"),
    ] {
        let hall = room(hall_room);
        let game = room(game_room);
        assert!(hall.metadata.practice, "{hall_room} is a practice room");
        assert!(!game.metadata.practice, "{game_room} is the story's room");
        let hall_ids: Vec<&str> = hall.boss_spawns.iter().map(|boss| boss.id.as_str()).collect();
        assert_eq!(hall_ids, placements, "{hall_room}'s bosses are its own placements");
        assert!(
            game.boss_spawns.iter().all(|boss| !placements.contains(&boss.id.as_str())),
            "{game_room}'s bosses are other placements"
        );
    }
}

fn boss_practice_in(room: &str) -> Vec<(String, bool)> {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(room),
    )
    .expect("the sim builds in the room");
    for _ in 0..3 {
        sim.step(AgentAction::default());
    }
    let world = sim.world_mut();
    let mut q = world.query::<&BossConfig>();
    let mut bosses: Vec<_> = q.iter(world).map(|config| (config.id.clone(), config.practice)).collect();
    bosses.sort();
    bosses
}

/// Jon, 2026-11-11: "Gram reaper (and more generally all bosses) should be
/// in the hall of bosses, and we should have a check that fails if they
/// aren't." Every boss script a shipped room places has a copy in the hall: a
/// placement of its own (`hall.*`) in a room the hall's doors reach (through
/// one room at most, as GNU-ton's approach is).
#[test]
fn every_boss_of_the_shipped_rooms_has_a_copy_in_the_hall() {
    use ambition_platformer2d::entity_catalog::placements::BossBrain;
    let rooms = shipped_rooms();
    let links = rooms.canonical_links();
    let from = |room: &str| -> BTreeSet<String> {
        links.iter().filter(|link| link.from_room == room).map(|link| link.to_room.clone()).collect()
    };
    let mut reached = from(HALL);
    for room in reached.clone() {
        reached.extend(from(&room));
    }
    let mut placed = BTreeSet::new();
    let mut in_hall = BTreeSet::new();
    for room in &rooms.rooms {
        for boss in &room.boss_spawns {
            let BossBrain::PhaseScript { script_id } = &boss.payload else { continue };
            placed.insert(script_id.clone());
            if boss.id.starts_with("hall.") && reached.contains(&room.id) {
                in_hall.insert(script_id.clone());
            }
        }
    }
    assert!(placed.len() >= 10, "precondition: the shipped bosses are read ({placed:?})");
    let missing: Vec<_> = placed.difference(&in_hall).collect();
    assert!(
        missing.is_empty(),
        "these bosses are placed in the game and have no copy behind a door of the Hall of Bosses: {missing:?}"
    );
}

/// In the running game the hall's copy is spawned as a practice boss, and
/// the main game's Mockingbird is not (the control: the same archetype, the
/// same arena geometry, another room).
#[test]
fn the_halls_mockingbird_spawns_as_a_practice_boss() {
    assert_eq!(
        boss_practice_in("hall_mockingbird_sky"),
        vec![("hall.mockingbird".to_string(), true)]
    );
    assert_eq!(
        boss_practice_in("mockingbird_sky"),
        vec![("cove.mockingbird".to_string(), false)]
    );
    assert_eq!(
        boss_practice_in("hall_wolfenstein_arena"),
        vec![("hall.wolfenstein".to_string(), true), ("hall.wolfenstein_inugami".to_string(), true)]
    );
    assert_eq!(boss_practice_in("hall_gram_reaper_arena"), vec![("hall.gram_reaper".to_string(), true)]);
}

#[test]
fn the_barrow_king_door_leads_to_practice_and_back() {
    use crate::common::walk::{Pad, Walker as _, walk_through};

    let mut sim = hall();
    let mut pad = Pad::new(&mut sim);
    walk_through(&mut pad, "hall_barrow_king_tomb").expect("enter the Barrow King's practice tomb");
    let world = pad.world_mut();
    let mut bosses = world.query::<&BossConfig>();
    assert!(bosses.iter(world).any(|boss| boss.id == "hall.barrow_king" && boss.practice));
    walk_through(&mut pad, HALL).expect("return from the practice tomb");
}

#[test]
fn mother_lodes_hall_door_and_switch_use_its_practice_placement() {
    use crate::common::walk::{Pad, Press, Walker as _, walk_through, walk_to};

    const PRACTICE: &str = "hall.mother_lode";
    const STORY: &str = "elemental_mine.mother_lode";
    const SWITCH: &str = "hall_mother_lode_life_switch";

    let mut sim = hall();
    {
        let mut pad = Pad::new(&mut sim);
        walk_through(&mut pad, "hall_mother_lode_arena").expect("enter Mother Lode's practice cavern");
        let world = pad.world_mut();
        let mut bosses = world.query::<&BossConfig>();
        assert!(bosses.iter(world).any(|boss| boss.id == PRACTICE && boss.practice));
        walk_through(&mut pad, HALL).expect("return from the practice cavern");
        let switch = switch_center(pad.world_mut(), SWITCH);
        walk_to(&mut pad, switch).expect("walk to Mother Lode's switch");
    }

    let flip = |sim: &mut Platformer2dSimHarness| {
        let mut pad = Pad::new(sim);
        pad.step(Press::default());
        pad.step(Press { interact: true, ..Press::default() });
        for _ in 0..5 {
            pad.step(Press::default());
        }
    };
    assert!(shown(&mut sim, SWITCH));
    flip(&mut sim);
    assert!(!shown(&mut sim, SWITCH));
    assert_eq!(boss_record(&sim, PRACTICE), "Cleared");
    assert_eq!(boss_record(&sim, STORY), "Untouched");
    flip(&mut sim);
    assert!(shown(&mut sim, SWITCH));
    assert_eq!(boss_record(&sim, PRACTICE), "Untouched");
}

// ---- The life switches ------------------------------------------------------

const WARDEN_SWITCH: &str = "hall_warden_life_switch";
const MOCKINGBIRD_SWITCH: &str = "hall_mockingbird_life_switch";

fn hall() -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(HALL))
        .expect("the hall boots");
    for _ in 0..10 {
        sim.step(crate::common::base());
    }
    sim
}

fn boss_record(sim: &Platformer2dSimHarness, placement: &str) -> String {
    format!(
        "{:?}",
        sim.world()
            .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
            .data()
            .boss(placement)
    )
}

/// What the switch `id` shows (its published view): green while ON.
fn shown(sim: &mut Platformer2dSimHarness, id: &str) -> bool {
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::interaction_runtime::switches::SwitchFeature;
    let world = sim.world_mut();
    let feature_id = world
        .query::<(&SwitchFeature, &FeatureId)>()
        .iter(world)
        .find(|(feature, _)| feature.activation.id == id)
        .map(|(_, feature_id)| feature_id.0.clone())
        .unwrap_or_else(|| panic!("the hall authors {id}"));
    world
        .resource::<ambition_platformer2d::sim_view::FeatureViewIndex>()
        .get(&feature_id)
        .expect("the switch publishes a view")
        .switch_on
}

fn switch_center(world: &mut bevy::prelude::World, id: &str) -> ambition_platformer2d::engine_core::Vec2 {
    world
        .query::<(
            &ambition_platformer2d::interaction_runtime::switches::SwitchFeature,
            &ambition_platformer2d::engine_core::geometry::CenteredAabb,
        )>()
        .iter(world)
        .find(|(feature, _)| feature.activation.id == id)
        .map(|(_, aabb)| aabb.center)
        .unwrap_or_else(|| panic!("the hall authors {id}"))
}

/// Stand on the switch and press Interact once, the way a player does.
fn press(sim: &mut Platformer2dSimHarness, id: &str) {
    let at = switch_center(sim.world_mut(), id);
    sim.teleport_player((at.x, at.y));
    sim.step(crate::common::base());
    sim.step(AgentAction {
        interact: true,
        ..crate::common::base()
    });
    for _ in 0..5 {
        sim.step(crate::common::base());
    }
}

/// ⭐ A switch by a hall door shows that boss's life and sets it: green while
/// it lives; a press kills it (red), another revives it (green). The boss is
/// not loaded (it is behind the door), so a kill only marks it dead. The
/// Mockingbird's switch is the control: pressing the Warden's leaves it alone.
#[test]
fn a_hall_switch_shows_and_sets_its_bosss_life() {
    let mut sim = hall();
    assert_eq!(boss_record(&sim, "hall.clockwork_warden"), "Untouched");
    assert!(shown(&mut sim, WARDEN_SWITCH), "a living boss's switch is green");

    press(&mut sim, WARDEN_SWITCH);
    assert_eq!(boss_record(&sim, "hall.clockwork_warden"), "Cleared", "the press killed it");
    assert!(!shown(&mut sim, WARDEN_SWITCH), "a dead boss's switch is red");
    assert!(
        sim.world()
            .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
            .data()
            .flag(&ambition_platformer2d::encounter::encounter_reward_looted_flag(
                "hall.clockwork_warden"
            )),
        "a switch kill pays nothing: its reward reads looted"
    );
    assert!(shown(&mut sim, MOCKINGBIRD_SWITCH), "another boss's switch is untouched");
    assert_eq!(boss_record(&sim, "hall.mockingbird"), "Untouched");

    press(&mut sim, WARDEN_SWITCH);
    assert_eq!(boss_record(&sim, "hall.clockwork_warden"), "Untouched", "the press revived it");
    assert!(shown(&mut sim, WARDEN_SWITCH), "green again");
}

/// The switch stores nothing: a boss that dies in a FIGHT (its record goes
/// `Cleared`, no press) turns its switch red.
#[test]
fn a_boss_killed_in_a_fight_turns_its_switch_red() {
    let mut sim = hall();
    assert!(shown(&mut sim, MOCKINGBIRD_SWITCH));
    sim.world_mut()
        .resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut()
        .set_boss(
            "hall.mockingbird",
            ambition_platformer2d::persistence::save_data::PersistedEncounterState::Cleared,
        );
    sim.step(crate::common::base());
    assert!(!shown(&mut sim, MOCKINGBIRD_SWITCH), "its switch shows the boss's death");
}

fn queue_life_press(sim: &mut Platformer2dSimHarness, target: &str) {
    use ambition_platformer2d::interaction_runtime::switches::SwitchActivationQueue;
    ambition_platformer2d::platformer::lifecycle::session_world_component_mut::<SwitchActivationQueue>(sim.world_mut())
        .expect("the live session root carries the switch queue")
        .0
        .push(
            ambition_platformer2d::interaction_runtime::switches::SwitchActivation {
                id: MOCKINGBIRD_SWITCH.into(),
                action: "BossLife".into(),
                target_encounter: target.into(),
            }
            .into(),
        );
}

fn mockingbird_state(sim: &mut Platformer2dSimHarness) -> (i32, String) {
    let world = sim.world_mut();
    let mut q = world.query::<(
        &BossConfig,
        &ambition_platformer2d::boss_encounter::BossEncounter,
        &ambition_platformer2d::characters::actor::BodyHealth,
    )>();
    q.iter(world)
        .find(|(config, _, _)| config.id == "hall.mockingbird")
        .map(|(_, status, health)| (health.health.current, format!("{:?}", status.encounter_phase())))
        .expect("the hall's Mockingbird is in its sky")
}

/// "If the boss is loaded in the simulation and the boss-alive switch goes
/// red, it brings the boss health to zero and kills it immediately." The
/// press comes from the hall while the boss fights in its arena (another
/// player's press), so it is queued as the switch would queue it.
#[test]
fn a_life_switch_kills_a_loaded_boss_at_once_and_revives_it() {
    let mut sim = Platformer2dSimHarness::new_with_options(
        crate::common::fixed_60hz_room_options("hall_mockingbird_sky"),
    )
    .expect("the hall's Mockingbird sky boots");
    // Until it fights: a living, woken boss is the precondition.
    let mut woke = false;
    for _ in 0..400 {
        sim.step(crate::common::base());
        let (hp, phase) = mockingbird_state(&mut sim);
        if hp > 0 && phase.starts_with("Phase") {
            woke = true;
            break;
        }
    }
    assert!(woke, "precondition: the Mockingbird wakes and fights: {:?}", mockingbird_state(&mut sim));

    queue_life_press(&mut sim, "hall.mockingbird");
    sim.step(crate::common::base());
    let (hp, phase) = mockingbird_state(&mut sim);
    assert_eq!(hp, 0, "killed at once, not after a fight");
    assert_eq!(phase, "Death");
    assert_eq!(boss_record(&sim, "hall.mockingbird"), "Cleared");

    // The boss died where it fell. Move it well away from its spawn first, so
    // that "back at its spawn" can only be the revive's doing.
    let spawn = {
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &mut ambition_platformer2d::engine_core::BodyKinematics)>();
        let (config, mut kin) = q
            .iter_mut(world)
            .find(|(config, _)| config.id == "hall.mockingbird")
            .expect("the hall's Mockingbird is in its sky");
        kin.pos = config.spawn + ambition_platformer2d::engine_core::Vec2::new(300.0, 200.0);
        config.spawn
    };
    queue_life_press(&mut sim, "hall.mockingbird");
    sim.step(crate::common::base());
    assert_eq!(boss_record(&sim, "hall.mockingbird"), "Untouched", "revived in the save");
    let at = {
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &ambition_platformer2d::engine_core::BodyKinematics)>();
        q.iter(world)
            .find(|(config, _)| config.id == "hall.mockingbird")
            .map(|(_, kin)| kin.pos)
            .expect("the hall's Mockingbird is in its sky")
    };
    assert!(
        at.distance(spawn) < 40.0,
        "the revive puts the boss back at its spawn {spawn:?}, not where it fell: {at:?}"
    );
    let mut revived = false;
    for _ in 0..400 {
        sim.step(crate::common::base());
        let (hp, phase) = mockingbird_state(&mut sim);
        if hp > 0 && phase.starts_with("Phase") {
            revived = true;
            break;
        }
    }
    assert!(revived, "it fights again: {:?}", mockingbird_state(&mut sim));
}
