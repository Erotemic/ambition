//! The Great Puppy Slug is the boss of the salt mine (story: the salt mine's
//! minor boss). It sleeps until Scout comes near, howls under its name card,
//! crawls to and fro in its cavern, falls as a boss does, and is back after a
//! rest (`BossSpawnSpec::respawn: OnRest`), as the strongbox behind it is.

#![cfg(feature = "rl_sim")]

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter, BossEncounterPhase};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::sprite_sheet::character::PinnedRow;

use crate::breakable_respawn_across_rooms::cross_to;
use crate::common::{base, fixed_60hz_room_sim};

const ROOM: &str = "intro_salt_cavern";
const ROOTS: &str = "intro_salt_roots";
const SLUG: &str = "intro_salt_run_great_slug";

struct Seen {
    phase: BossEncounterPhase,
    x: f32,
    feet: f32,
    alive: bool,
    row: Option<String>,
}

fn the_slug(sim: &mut Platformer2dSimHarness) -> Seen {
    let world = sim.world_mut();
    let mut q = world.query::<(&BossConfig, &BossEncounter, &BodyKinematics, &BodyHealth, Option<&PinnedRow>)>();
    q.iter(world)
        .find(|(config, ..)| config.id == SLUG)
        .map(|(_, boss, kin, health, row)| Seen {
            phase: boss.encounter.as_ref().map_or(BossEncounterPhase::Dormant, |state| state.phase),
            x: kin.pos.x,
            feet: kin.aabb().max.y,
            alive: health.alive(),
            row: row.and_then(|row| row.rows.first().cloned()),
        })
        .expect("the cavern holds its boss")
}

fn cleared(sim: &Platformer2dSimHarness) -> bool {
    sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().boss_is_cleared(SLUG)
}

/// Step until the slug is in `phase`.
fn until_phase(sim: &mut Platformer2dSimHarness, phase: BossEncounterPhase, ticks: usize) {
    for _ in 0..ticks {
        if the_slug(sim).phase == phase {
            return;
        }
        sim.step(base());
    }
    panic!("the slug never came to {phase:?}: it is in {:?}", the_slug(sim).phase);
}

#[test]
fn it_wakes_with_a_howl_and_crawls_to_and_fro() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 60);
    let asleep = the_slug(&mut sim);
    assert_eq!(asleep.phase, BossEncounterPhase::Dormant, "it sleeps while Scout is far");
    assert!((asleep.feet - 528.0).abs() <= 2.0, "its foot is on the cavern's floor: {}", asleep.feet);

    sim.teleport_player((asleep.x - 240.0, 504.0));
    until_phase(&mut sim, BossEncounterPhase::Intro, 30);
    let world = sim.world_mut();
    let mut bodies = world.query::<(&BossConfig, &mut BodyKinematics)>();
    let (_, mut slug) = bodies.iter_mut(world).find(|(config, _)| config.id == SLUG).unwrap();
    slug.pos.y -= 40.0;
    sim.step_n(base(), 30);
    assert!((the_slug(&mut sim).feet - asleep.feet).abs() <= 2.0);
    assert_eq!(the_slug(&mut sim).row.as_deref(), Some("cry"), "it howls in its intro");
    until_phase(&mut sim, BossEncounterPhase::Phase1, 240);

    // Out of its reach, and near enough to be its target.
    let (mut west, mut east) = (f32::MAX, f32::MIN);
    let mut rows = std::collections::BTreeSet::new();
    for _ in 0..1500 {
        sim.teleport_player((asleep.x, 100.0));
        sim.step(base());
        let now = the_slug(&mut sim);
        west = west.min(now.x);
        east = east.max(now.x);
        rows.extend(now.row);
        assert!((now.feet - 528.0).abs() <= 2.0, "it stays on the floor: {}", now.feet);
        assert!(now.x > 176.0 && now.x < 944.0, "it stays in its cavern: {}", now.x);
    }
    assert!(east - west > 240.0, "it goes left and right: {west} to {east}");
    for row in ["walk", "slam_tell", "slam", "rush_tell", "rush", "dazed"] {
        assert!(rows.contains(row), "it plays `{row}`: {rows:?}");
    }
}

#[test]
fn it_falls_as_a_boss_and_is_back_after_a_rest() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 30);
    let at = the_slug(&mut sim).x;
    sim.teleport_player((at - 240.0, 504.0));
    until_phase(&mut sim, BossEncounterPhase::Phase1, 300);
    // Its guard comes down with its intro.
    sim.step_n(base(), 5);
    {
        let world = sim.world_mut();
        let mut q = world.query::<(&BossConfig, &mut BodyHealth)>();
        let (_, mut health) = q.iter_mut(world).find(|(config, _)| config.id == SLUG).unwrap();
        let all = health.current();
        health.damage(all);
    }
    sim.rebase_rollback_history().expect("the blow is in the fixture baseline");
    until_phase(&mut sim, BossEncounterPhase::Death, 30);
    for _ in 0..600 {
        if cleared(&sim) {
            break;
        }
        sim.step(base());
    }
    assert!(cleared(&sim), "its defeat is in the save");

    // The control: a room built again does not bring it back.
    assert_eq!(cross_to(&mut sim, ROOTS), ROOTS);
    assert_eq!(cross_to(&mut sim, ROOM), ROOM);
    sim.step_n(base(), 5);
    assert!(!the_slug(&mut sim).alive, "without a rest it stays down");

    // Use a rest point outside both door prompts.
    sim.teleport_player((490.0, 503.0));
    crate::death_restores_the_checkpoint::commit_a_checkpoint(&mut sim);
    assert!(!cleared(&sim), "the rest forgets its defeat");
    let mine = "intro_salt_run";
    sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_flag("door_lock_open.salt_run_boss_door", true);
    assert_eq!(cross_to(&mut sim, mine), mine);
    assert_eq!(cross_to(&mut sim, ROOM), ROOM);
    sim.step_n(base(), 5);
    let back = the_slug(&mut sim);
    assert!(back.alive && back.phase == BossEncounterPhase::Dormant, "it is back, asleep: {:?}", back.phase);
}

#[test]
fn a_distant_target_does_not_make_the_slug_spin_at_the_wall() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 60);
    let home = the_slug(&mut sim).x;
    sim.teleport_player((home + 240.0, 504.0));
    until_phase(&mut sim, BossEncounterPhase::Phase1, 300);
    let mut turns = 0;
    let mut facing = None;
    for _ in 0..300 {
        sim.teleport_player((home + 410.0, 504.0));
        sim.step(base());
        let world = sim.world_mut();
        let mut bodies = world.query::<(&BossConfig, &BodyKinematics)>();
        let (_, slug) = bodies.iter(world).find(|(config, _)| config.id == SLUG).unwrap();
        if facing.replace(slug.facing).is_some_and(|last| last != slug.facing) { turns += 1; }
    }
    assert!(turns <= 1, "the slug turned {turns} times");
}
