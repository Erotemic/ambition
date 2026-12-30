//! The Great Puppy Slug is the boss of the salt mine (story: the salt mine's
//! minor boss). It sleeps until Scout comes near, howls under its name card,
//! crawls to and fro in its cavern, lies down for a pat, and is back after a
//! rest (`BossSpawnSpec::respawn: OnRest`), as the strongbox behind it is.

#![cfg(feature = "rl_sim")]

use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::boss_encounter::{BossConfig, BossEncounter, BossEncounterPhase};
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::combat::actor_tuning::ContactThreatWithdrawn;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::sprite_sheet::character::PinnedRow;

use crate::breakable_respawn_across_rooms::cross_to;
use crate::common::{base, fixed_60hz_room_sim};

const ROOM: &str = "intro_salt_cavern";
const ROOTS: &str = "intro_salt_roots";
const SLUG: &str = "intro_salt_run_great_slug";
/// The west face of the bars at the east end of its pit.
const BARS: f32 = 1488.0;

struct Seen {
    phase: BossEncounterPhase,
    x: f32,
    feet: f32,
    alive: bool,
    harmless_touch: bool,
    row: Option<String>,
}

fn the_slug(sim: &mut Platformer2dSimHarness) -> Seen {
    let world = sim.world_mut();
    let mut q = world.query::<(&BossConfig, &BossEncounter, &BodyKinematics, &BodyHealth, &ContactThreatWithdrawn, Option<&PinnedRow>)>();
    q.iter(world)
        .find(|(config, ..)| config.id == SLUG)
        .map(|(_, boss, kin, health, contact, row)| Seen {
            phase: boss.encounter.as_ref().map_or(BossEncounterPhase::Dormant, |state| state.phase),
            x: kin.pos.x,
            feet: kin.aabb().max.y,
            alive: health.alive(),
            harmless_touch: contact.0,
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
    assert!(the_slug(&mut sim).harmless_touch);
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
        match now.row.as_deref() {
            Some("walk") => assert!(!now.harmless_touch),
            Some("dazed" | "rush_tell" | "rush") => assert!(now.harmless_touch),
            _ => {}
        }
        rows.extend(now.row);
        assert!((now.feet - 528.0).abs() <= 2.0, "it stays on the floor: {}", now.feet);
        assert!(now.x > 176.0 && now.x < BARS, "it stays in its cavern: {}", now.x);
    }
    assert!(east - west > 240.0, "it goes left and right: {west} to {east}");
    for row in ["walk", "slam_tell", "slam", "rush_tell", "rush", "dazed"] {
        assert!(rows.contains(row), "it plays `{row}`: {rows:?}");
    }
}

#[test]
fn it_eats_three_roots_yields_and_is_back_after_a_rest() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    feed_the_slug(&mut sim);
    check_rest(&mut sim);
}

#[test]
fn a_rewind_over_a_meal_gives_one_meal_and_one_yield() {
    let options = crate::common::sandbox_options()
        .with_timestep(ambition_app::rl_sim::TimestepMode::fixed_60hz())
        .with_required_start_room(ROOM)
        .with_sync_test_rollback_settings(4, 10);
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    feed_the_slug(&mut sim);
}

fn feed_the_slug(sim: &mut Platformer2dSimHarness) {
    sim.step_n(base(), 30);
    let at = the_slug(sim).x;
    sim.teleport_player((at - 240.0, 504.0));
    until_phase(sim, BossEncounterPhase::Phase1, 300);
    use ambition_platformer2d::held_items::LooseProp;
    // Drop all three at once. The slug must finish each meal and its
    // phase change before it can take the next one.
    let world = sim.world_mut();
    let mut tips = world.query::<&mut LooseProp>();
    let mut count = 0;
    for mut tip in tips.iter_mut(world) {
        assert!(tip.hung);
        tip.hung = false;
        count += 1;
    }
    assert_eq!(count, 3);
    // Watch from the gallery. Do not move a body during a replay.
    sim.teleport_player((108.0, 280.0));
    sim.rebase_rollback_history().unwrap();
    let mut phases = vec![];
    for _ in 0..1800 {
        sim.try_step(base()).unwrap();
        let phase = the_slug(sim).phase;
        if phases.last() != Some(&phase) { phases.push(phase); }
        if phase == BossEncounterPhase::Death { break; }
    }
    assert_eq!(phases.last(), Some(&BossEncounterPhase::Death), "after three meals: {phases:?}");
    assert!(phases.contains(&BossEncounterPhase::Enrage), "the last meal follows the last phase: {phases:?}");
    for _ in 0..600 {
        if cleared(sim) && calm(sim) {
            break;
        }
        sim.step(base());
    }
    assert!(cleared(sim), "its defeat is in the save");

    assert!(calm(sim), "it lives and accepts a conversation");
    sim.step_n(base(), 20);
    let world = sim.world_mut();
    assert_eq!(world.query::<&BossConfig>().iter(world).filter(|cfg| cfg.id == SLUG).count(), 1);
    assert_eq!(world.query::<&LooseProp>().iter(world).count(), 0);
}

fn calm(sim: &mut Platformer2dSimHarness) -> bool {
    use ambition_platformer2d::combat::components::{ActorDisposition, ActorInteraction};
    let world = sim.world_mut();
    world.query::<(&BossConfig, &ActorDisposition, &BodyHealth, &ActorInteraction)>()
        .iter(world).any(|(config, disposition, health, _)| {
            config.id == SLUG && *disposition == ActorDisposition::Peaceful && health.alive()
        })
}

fn check_rest(sim: &mut Platformer2dSimHarness) {
    // A return before a rest must keep the slug at peace.
    assert_eq!(cross_to(sim, ROOTS), ROOTS);
    assert_eq!(cross_to(sim, ROOM), ROOM);
    sim.step_n(base(), 120);
    assert_eq!(the_slug(sim).row.as_deref(), Some("rest"));
    assert!(calm(sim), "the room must build a calm slug");

    // Use a rest point outside both door prompts.
    sim.teleport_player((640.0, 503.0));
    type Save = ambition_platformer2d::persistence::save::AmbitionGameSave;
    let wage = "until_rest.salt_mine_wage";
    sim.world_mut().resource_mut::<Save>().data_mut().set_flag(wage, true);
    crate::death_restores_the_checkpoint::commit_a_checkpoint(sim);
    assert!(!sim.world().resource::<Save>().data().flag(wage));
    assert!(!cleared(sim), "the rest forgets its defeat");
    let mine = "intro_salt_run";
    sim.world_mut().resource_mut::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data_mut().set_flag("door_lock_open.salt_run_boss_door", true);
    assert_eq!(cross_to(sim, mine), mine);
    assert_eq!(cross_to(sim, ROOM), ROOM);
    sim.step_n(base(), 5);
    let back = the_slug(sim);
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
        sim.teleport_player((home + 600.0, 504.0));
        sim.step(base());
        let world = sim.world_mut();
        let mut bodies = world.query::<(&BossConfig, &BodyKinematics)>();
        let (_, slug) = bodies.iter(world).find(|(config, _)| config.id == SLUG).unwrap();
        if facing.replace(slug.facing).is_some_and(|last| last != slug.facing) { turns += 1; }
    }
    assert!(turns <= 1, "the slug turned {turns} times");
}

#[test]
fn one_jump_and_an_up_strike_cut_a_carrot() {
    use ambition_platformer2d::held_items::LooseProp;

    let mut sim = fixed_60hz_room_sim(ROOM);
    crate::common::walk::the_base_kit(&mut crate::common::walk::Pad::new(&mut sim));
    sim.step_n(base(), 30);
    let home = the_slug(&mut sim).x;
    // Wake it, and stand under the east root.
    sim.teleport_player((home + 300.0, 503.0));
    until_phase(&mut sim, BossEncounterPhase::Phase1, 300);
    sim.teleport_player((home + 344.0, 503.0));
    for tick in 0..55 {
        let mut action = base();
        action.jump = tick == 0;
        action.jump_held = tick < 24;
        action.move_y = -1.0;
        action.attack = tick == 8;
        sim.step(action);
    }
    let world = sim.world_mut();
    let mut tips = world.query::<&LooseProp>();
    assert_eq!(tips.iter(world).filter(|tip| tip.hung).count(), 2);
}

#[test]
fn two_bodies_behind_the_slug_change_its_second_phase_slam() {
    use ambition_platformer2d::combat::components::ActorTarget;
    use ambition_platformer2d::platformer::{lifecycle::InRoomInstance, sim_id::SimId};
    use ambition_platformer2d::held_items::LooseProp;
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 30);
    let x = the_slug(&mut sim).x;
    sim.teleport_player((x - 240.0, 504.0));
    until_phase(&mut sim, BossEncounterPhase::Phase1, 300);
    let world = sim.world_mut();
    let (boss, kin, health, room) = world.query::<(bevy::prelude::Entity, &BodyKinematics, &BodyHealth, &InRoomInstance, &BossConfig)>()
        .iter(world).find(|(.., cfg)| cfg.id == SLUG)
        .map(|(id, kin, hp, room, _)| (id, kin.clone(), *hp, *room)).unwrap();
    let pair = ["left", "right"].map(|id| {
        world.spawn((SimId::placement(id), room, kin.clone(), health,
            ActorTarget { entity: Some(boss), pos: kin.pos })).id()
    });
    let mut fed = false;
    let mut first = false;
    let mut warned = false;
    for _ in 0..2100 {
        let seen = the_slug(&mut sim);
        sim.teleport_player((seen.x - 140.0, 100.0));
        let world = sim.world_mut();
        for (i, id) in pair.iter().enumerate() {
            world.get_mut::<BodyKinematics>(*id).unwrap().pos.x = seen.x + 60.0 + i as f32 * 40.0;
        }
        match seen.row.as_deref() {
            Some("slam_tell") if seen.phase == BossEncounterPhase::Phase1 => first = true,
            Some("slam") if first && !fed => {
                world.query::<&mut LooseProp>().iter_mut(world).find(|tip| tip.hung).unwrap().hung = false;
                fed = true;
            }
            Some("shake_tell") => {
                assert_eq!(seen.phase, BossEncounterPhase::Phase2);
                warned = true;
            }
            Some("shake") => {
                assert!(first && warned);
                return;
            }
            _ => {}
        }
        sim.step(base());
    }
    panic!("no shake after the first slam and meal, first={first} fed={fed} warned={warned}");
}

/// It rushes at a player who stands at the bars, many times. The bars stop it:
/// it once went into them, and from there onto the rock over them.
#[test]
fn the_bars_stop_its_rush_and_it_stays_on_the_pit_floor() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(base(), 60);
    let home = the_slug(&mut sim).x;
    sim.teleport_player((home + 280.0, 504.0));
    until_phase(&mut sim, BossEncounterPhase::Phase1, 300);
    let (mut rushes, mut rushed, mut east) = (0, false, f32::MIN);
    for tick in 0..3600 {
        // It crawls west after Scout, and then rushes east at the bars.
        sim.teleport_player((if tick % 1080 < 540 { BARS - 14.0 } else { 700.0 }, 400.0));
        sim.step(base());
        let now = the_slug(&mut sim);
        let rushes_now = now.row.as_deref() == Some("rush");
        rushes += usize::from(rushes_now && !rushed);
        rushed = rushes_now;
        east = east.max(now.x + 122.0);
        assert!((now.feet - 528.0).abs() <= 2.0, "it left the floor at x {}: feet {}", now.x, now.feet);
        assert!(now.x + 122.0 <= BARS + 1.0, "it is in the bars: {}", now.x);
    }
    assert!(rushes >= 4, "premise: it rushes: {rushes}");
    assert!(east > BARS - 60.0, "premise: it comes to the bars: {east}");
}
