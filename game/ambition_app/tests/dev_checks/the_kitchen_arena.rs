//! The Kitchen Arena of Brothlehem (`rhai/kitchen_arena.rhai`): a contest is
//! played through its four rounds with ordinary controls, and a verdict comes.
//!
//! The cook here is simple: it runs under what it wants and strikes. It is
//! the floor of what a player does, so a round that it scores nothing in is a
//! round that does not work.

#![cfg(feature = "rl_sim")]
use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
use ambition_platformer2d::{
    characters::actor::{BodyHealth, CharacterForm},
    engine_core as ae,
    extension::{sdk::{FieldRef, SchemaKey, Value}, BodyRecords},
    persistence::save::AmbitionGameSave,
    platformer::{lifecycle::RoomInstanceRoot, markers::PrimaryPlayerOnly},
};
use bevy::prelude::*;

const ROOM: &str = "noodle_village_kitchen_arena";
const DECK: f32 = 304.0;
/// The west stair: where to stand to jump to each step, and the feet there.
const STAIR: [(f32, f32); 4] = [(352.0, 520.0), (408.0, 448.0), (456.0, 376.0), (510.0, DECK)];

struct Contest {
    phase: u32,
    round: u32,
    points: f32,
    cook: f32,
    rival: f32,
    heat: f32,
    served: u32,
    carrying: bool,
}

fn contest(world: &mut World) -> Contest {
    let root = world.query_filtered::<Entity, With<RoomInstanceRoot>>().single(world).unwrap();
    let record = world.get::<BodyRecords>(root).expect("the room has a contest").get(&SchemaKey::new("ambition", "kitchen_arena.contest", 1)).unwrap().clone();
    let whole = |field| match record.get(FieldRef(field)).unwrap() {
        Value::U32(value) => *value,
        other => panic!("field {field} is {other:?}"),
    };
    let part = |field| match record.get(FieldRef(field)).unwrap() {
        Value::F32(value) => *value,
        other => panic!("field {field} is {other:?}"),
    };
    Contest {
        phase: whole(0), round: whole(1), cook: part(5), rival: part(6), points: part(7), heat: part(13),
        served: whole(14), carrying: matches!(record.get(FieldRef(15)).unwrap(), Value::Bool(true)),
    }
}

fn bodies(world: &mut World) -> Vec<(String, Vec2)> {
    world
        .query::<(&CharacterForm, &ae::BodyKinematics, &BodyHealth)>()
        .iter(world)
        .filter(|(.., health)| health.alive())
        .map(|(form, body, _)| (form.id().to_owned(), Vec2::new(body.pos.x, body.pos.y)))
        .collect()
}

/// Run to `x`.
fn toward(action: &mut AgentAction, at: f32, x: f32, near: f32) -> bool {
    if (x - at).abs() > near {
        action.move_x = (x - at).signum();
        return false;
    }
    true
}

fn play(level: u32) -> (Vec<f32>, f32, f32, bool) {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(ROOM)).unwrap();
    sim.step_n(AgentAction::default(), 30);
    sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag(&format!("arena_call_{level}"), true);
    let mut points = vec![0.0f32; 4];
    let (mut cook, mut rival) = (0.0, 0.0);
    let mut strike = 0;
    for tick in 0..60 * 170 {
        let now = contest(sim.world_mut());
        let all = bodies(sim.world_mut());
        let world = sim.world_mut();
        let (me, grounded) = {
            let (body, ground) = world.query_filtered::<(&ae::BodyKinematics, &ae::BodyGroundState), PrimaryPlayerOnly>().single(world).unwrap();
            (Vec2::new(body.pos.x, body.pos.y), ground.on_ground)
        };
        let mut action = AgentAction::default();
        strike = (strike - 1).max(0);
        if now.phase > 2 {
            (cook, rival) = (now.cook, now.rival);
        }
        if now.phase == 2 {
            points[now.round as usize - 1] = now.points;
            match now.round {
                1 | 2 => {
                    let wanted = all.iter()
                        .filter(|(form, _)| if now.round == 1 { form.starts_with("arena_") && form != "arena_bellows" && form != "arena_udon_nest" } else { form == "arena_dough" })
                        .map(|(_, at)| *at)
                        .min_by(|a, b| (a.x - me.x).abs().total_cmp(&(b.x - me.x).abs()));
                    if let Some(at) = wanted {
                        let under = toward(&mut action, me.x, at.x, 14.0);
                        let over = me.y - at.y;
                        if under && over > 30.0 { action.move_y = -1.0; }
                        if (at.x - me.x).abs() < 60.0 && over.abs() < 78.0 && strike == 0 {
                            action.attack = true;
                            strike = 14;
                        } else if (at.x - me.x).abs() < 70.0 && over > 78.0 && over < 190.0 && grounded && now.round == 1 {
                            action.jump = true;
                        }
                        action.jump_held = !grounded;
                    }
                }
                3 => {
                    let ready = toward(&mut action, me.x, 586.0, 8.0);
                    if ready && now.heat < 1.05 && strike == 0 {
                        action.move_x = 1.0;
                        action.attack = true;
                        strike = 24;
                    }
                }
                _ => {
                    let feet = me.y + 24.0;
                    if !now.carrying {
                        if feet < DECK + 30.0 { toward(&mut action, me.x, 450.0, 8.0); }
                        else { toward(&mut action, me.x, 788.0, 20.0); }
                    } else {
                        // Up the west stair, then along the gallery.
                        let judges = [668.0, 776.0, 884.0];
                        // The next step is the first one over the feet.
                        if let Some((x, _)) = STAIR.iter().find(|(_, top)| feet > top + 8.0) {
                            toward(&mut action, me.x, *x, 10.0);
                            action.jump = grounded && (x - me.x).abs() < 66.0;
                        } else {
                            toward(&mut action, me.x, judges[(0..3).find(|n| now.served & (2 << n) == 0).unwrap_or(2)], 14.0);
                        }
                        action.jump_held = !grounded;
                    }
                }
            }
        }
        sim.step(action);
        let save = sim.world().resource::<AmbitionGameSave>().data();
        let (won, lost) = (save.flag("arena_won"), save.flag("arena_lost"));
        if won || lost {
            println!("level {level}: a verdict at tick {tick}: points {points:?}, {cook:.1} to {rival:.1}, won {won}");
            return (points, cook, rival, won);
        }
    }
    let end = contest(sim.world_mut());
    panic!("no verdict: phase {} round {} points {points:?}", end.phase, end.round);
}

fn a_verdict_follows_four_rounds(level: u32) {
    let (points, cook, rival, won) = play(level);
    assert!(points.iter().all(|round| *round > 1.0), "a round gave nothing: {points:?}");
    assert_eq!(won, cook >= rival, "{cook} to {rival}");
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn a_contest_with_the_iron_cook_is_cooked_through() {
    a_verdict_follows_four_rounds(1);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn a_contest_with_the_chairman_is_cooked_through() {
    a_verdict_follows_four_rounds(5);
}
