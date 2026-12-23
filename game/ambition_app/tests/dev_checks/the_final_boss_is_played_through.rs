//! The final boss's fight played from the first chord to the walk-out by a
//! simple player with a body's own inputs. It prints how long each part of the
//! show takes and what it costs, which is what the fight is tuned by.
//!
//! The player's health is filled again when it is nearly out, and counted, so
//! one run measures the whole fight.

use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::boss_encounter::BossConfig;
use ambition_platformer2d::characters::actor::BodyHealth;
use ambition_platformer2d::engine_core::BodyKinematics;
use ambition_platformer2d::extension::sdk::{SchemaKey, Value};
use ambition_platformer2d::extension::BodyRecords;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_platformer2d::projectiles::LiveProjectile;
use bevy::math::Vec2;
use bevy::prelude::{Entity, With, Without};

const SHOW: SchemaKey = SchemaKey::new("ambition", "bossofthegame.show", 1);
const BEAT: SchemaKey = SchemaKey::new("ambition", "bossofthegame.beat", 1);
/// The feet of a body on Full Stack's top or a truss.
const LANE: f32 = 608.0;
/// The speed of a shockwave, which no swing cuts.
const SHOCK_SPEED: f32 = 380.0;

#[derive(Clone, Copy, Debug, Default)]
struct Show {
    mistakes: u32,
    broken: u32,
    flub: bool,
    blast: bool,
    blasts: u32,
    part: u32,
    last: bool,
    tries: u32,
}

fn show(sim: &Platformer2dSimHarness, boss: Entity) -> Option<Show> {
    let records = sim.world().get::<BodyRecords>(boss)?;
    let values = records.get(&SHOW)?.values();
    let count = |at: usize| match values[at] { Value::U32(n) => n, _ => panic!("{at}: {values:?}") };
    let time = |at: usize| match values[at] { Value::F32(s) => s, _ => panic!("{at}: {values:?}") };
    Some(Show {
        mistakes: count(1), broken: count(2), flub: time(4) > 0.0, blast: time(8) > 0.0, blasts: count(9),
        part: count(11), last: matches!(values[17], Value::Bool(true)), tries: count(18),
    })
}

/// The move he is in and its stage, as his pose and the lit lane show it.
fn beat(sim: &Platformer2dSimHarness, boss: Entity) -> String {
    let words = sim.world().get::<BodyRecords>(boss).and_then(|records| {
        let texts = records.get(&BEAT)?.values().iter().filter_map(|value| match value {
            Value::Text(text) => Some(text.to_string()),
            _ => None,
        });
        Some(texts.collect::<Vec<_>>().join(" "))
    });
    words.unwrap_or_default()
}

/// What the player does on this tick, from what is on the screen.
fn play(me: &BodyKinematics, boss: Vec2, show: Show, beat: &str, warned: u32, shots: &[(Vec2, Vec2)], others: &[Vec2], ready: bool) -> AgentAction {
    let feet = me.pos.y + me.size().y * 0.5;
    let mut act = AgentAction::default();
    let swing = ready;
    // Off the lane: to a stage lift.
    if feet > LANE + 60.0 {
        let lift = if me.pos.x < 1280.0 { 900.0 } else { 1660.0 };
        if (me.pos.x - lift).abs() > 20.0 { act.move_x = (lift - me.pos.x).signum(); }
        return act;
    }
    let away = if me.pos.x < boss.x { -1.0 } else { 1.0 };
    let gap = (me.pos.x - boss.x).abs();
    // Jump what cannot be cut: a shockwave, and his slide.
    let wave = shots.iter().any(|(at, vel)| {
        (vel.x.abs() - SHOCK_SPEED).abs() < 2.0 && (at.x - me.pos.x).abs() < 90.0 && (me.pos.x - at.x) * vel.x > 0.0
    });
    if wave && feet > LANE - 6.0 {
        act.jump = true;
    }
    // He slides after the lane has been lit for 0.8 s: a jump late in it.
    if beat.contains("boss_knee_slide") && feet > LANE - 6.0 && gap < 420.0 && !show.flub && warned == 44 {
        act.jump = true;
    }
    act.jump_held = feet < LANE - 6.0 || act.jump;
    if show.blast && gap < 160.0 {
        act.move_x = away;
        return act;
    }
    // Cut what comes; face it first.
    if let Some((at, _)) = shots.iter().find(|(at, vel)| {
        (at.y - me.pos.y).abs() < 40.0 && (at.x - me.pos.x).abs() < 78.0 && (me.pos.x - at.x) * vel.x > 0.0
    }) {
        if (at.x - me.pos.x) * me.facing < 0.0 { act.move_x = (at.x - me.pos.x).signum(); }
        act.attack = swing;
        act.attack_held = swing;
        return act;
    }
    if let Some(at) = others.iter().find(|at| at.distance(me.pos) < 70.0) {
        if (at.x - me.pos.x) * me.facing < 0.0 { act.move_x = (at.x - me.pos.x).signum(); }
        act.attack = swing;
        act.attack_held = swing;
        return act;
    }
    // Down: go and hit him. Playing: keep a few steps off.
    let want = if show.flub { 44.0 } else { 210.0 };
    if gap > want + 16.0 {
        act.move_x = -away;
    } else if gap < want - 30.0 {
        act.move_x = away;
    } else if me.facing * away > 0.0 {
        act.move_x = -away * 0.4;
    } else if show.flub {
        act.attack = swing;
        act.attack_held = swing;
    }
    act
}

#[test]
#[ignore = "dev check: run when you change the final boss's fight"]
fn the_final_boss_is_beaten_by_a_plain_player() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options("boss_main_stage")).unwrap();
    for frame in 0..60 * 12 {
        sim.step(AgentAction { confirm: frame % 30 == 0, ..Default::default() });
    }
    let world = sim.world_mut();
    let boss = world.query::<(Entity, &BossConfig)>().iter(world).find(|(_, config)| config.behavior.id == "bossofthegame").unwrap().0;
    let player = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
    sim.teleport_player((1000.0, LANE - 24.0));
    // `AMBITION_FINAL_BOSS_HP=8` starts at the last solo.
    if let Some(hp) = std::env::var("AMBITION_FINAL_BOSS_HP").ok().and_then(|hp| hp.parse().ok()) {
        sim.world_mut().get_mut::<BodyHealth>(boss).unwrap().health.current = hp;
    }
    let mut lost = 0;
    let mut mark = (0, 0, Show::default(), sim.world().get::<BodyHealth>(boss).unwrap().health.current);
    let (mut had, mut mended, mut bars) = (sim.world().get::<BodyHealth>(player).unwrap().health.current, 0, 0);
    let mut fell = 0;
    let mut wait = 0u32;
    let (mut doing, mut since) = (String::new(), 0);
    let mut costs = std::collections::BTreeMap::<String, (u32, i32)>::new();
    for tick in 0..60 * 60 * 8 {
        let world = sim.world_mut();
        // His resolve is spent: he is no boss any more, and the scene has him.
        if world.get::<BossConfig>(boss).is_none() {
            println!("BEATEN at {:.1} s; lost {lost}, mended {mended}, {bars} more bars of 60, {fell} ticks off the lane; {costs:?}", tick as f32 / 60.0);
            for frame in 0..60 * 40 {
                sim.step(AgentAction { confirm: frame % 30 == 0, ..Default::default() });
                if sim.world().get::<BodyKinematics>(boss).is_none() {
                    println!("GONE {:.1} s later", frame as f32 / 60.0);
                    return;
                }
                if frame % 60 == 0 {
                    let scenes: Vec<_> = sim.world().resource::<ambition_platformer2d::cutscene::ActiveCutscene>().iter()
                        .map(|playing| (playing.script_id().to_string(), playing.runtime.beat_index)).collect();
                    println!("  leaving {frame}: him {:?}, me {:?}, {scenes:?}", sim.world().get::<BodyKinematics>(boss).unwrap().pos,
                        sim.world().get::<BodyKinematics>(player).unwrap().pos);
                }
            }
            panic!("he did not leave the stage");
        }
        let mut health = world.get_mut::<BodyHealth>(player).unwrap();
        let hurt = (had - health.health.current).max(0);
        lost += hurt;
        mended += (health.health.current - had).max(0);
        if health.health.current <= 10 {
            bars += 1;
            println!("  {:.1} s: a new bar", tick as f32 / 60.0);
            health.health.current = health.health.max;
        }
        had = health.health.current;
        let hp = world.get::<BodyHealth>(boss).unwrap().health.current;
        let me = world.get::<BodyKinematics>(player).unwrap().clone();
        let at = world.get::<BodyKinematics>(boss).unwrap().pos;
        let shots: Vec<_> = world.query_filtered::<&BodyKinematics, With<LiveProjectile>>().iter(world).map(|shot| (shot.pos, shot.vel)).collect();
        let others: Vec<_> = world
            .query_filtered::<(Entity, &BodyKinematics, &BodyHealth), Without<LiveProjectile>>()
            .iter(world)
            .filter(|(body, kin, health)| *body != boss && *body != player && kin.size().y < 200.0 && health.health.current > 0)
            .map(|(_, kin, _)| kin.pos)
            .collect();
        let now = show(&sim, boss).unwrap_or_default();
        let does = beat(&sim, boss);
        if does != doing { (doing, since) = (does, tick); }
        if hurt > 0 {
            let cause = if now.blast { "blast".to_string() }
                else if shots.iter().any(|(at, _)| at.distance(me.pos) < 60.0) { format!("shot in {doing}") }
                else if others.iter().any(|at| at.distance(me.pos) < 110.0) { "agent".to_string() }
                else { format!("other in {doing}") };
            let cost = costs.entry(cause).or_default();
            *cost = (cost.0 + 1, cost.1 + hurt);
        }
        if (now.part, now.last, now.tries) != (mark.2.part, mark.2.last, mark.2.tries) {
            println!(
                "{:6.1} s: {:?} hp {hp}; the part before took {:.1} s, {} of his health, {} of yours, {} mistakes, {} streaks, {} blasts",
                tick as f32 / 60.0, now, (tick - mark.0) as f32 / 60.0, mark.3 - hp, lost - mark.1,
                now.mistakes - mark.2.mistakes, now.broken - mark.2.broken, now.blasts - mark.2.blasts,
            );
            mark = (tick, lost, now, hp);
        }
        if tick % 600 == 0 {
            println!("  {:5.0} s: hp {hp}, me {:?}, him {:.0}, broken {}, mistakes {}, lost {lost}, mended {mended}, costs {costs:?}", tick as f32 / 60.0, me.pos, at.x, now.broken, now.mistakes);
        }
        if me.pos.y > LANE + 60.0 { fell += 1; }
        let act = play(&me, at, now, &doing, tick - since, &shots, &others, wait == 0);
        wait = if act.attack { 14 } else { wait.saturating_sub(1) };
        sim.step(act);
    }
    panic!("eight minutes did not beat him: {:?}", show(&sim, boss));
}
