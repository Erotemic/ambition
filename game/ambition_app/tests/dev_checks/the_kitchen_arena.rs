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
/// The food of the board, in the order of the script's `FOODS`.
const FOODS: [&str; 9] = ["arena_carrot", "arena_daikon", "arena_eggplant", "arena_leek", "arena_onion", "arena_pepper",
                          "arena_cucumber", "arena_cabbage", "arena_udon_nest"];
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
    kind: u32,
    count: u32,
    want: u32,
    left: f32,
    things: Vec<Vec2>,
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
        served: whole(14), carrying: matches!(record.get(FieldRef(15)).unwrap(), Value::Text(id) if !id.is_empty()),
        kind: whole(20), count: whole(22), want: whole(23), left: part(3),
        things: match record.get(FieldRef(24)).unwrap() {
            Value::Seq(pairs) => pairs.iter().map(|pair| if let Value::Vec2([x, y]) = pair { Vec2::new(*x, *y) } else { Vec2::ZERO }).collect(),
            _ => Vec::new(),
        },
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

/// Play until the room is done with `call`: a contest, or the practice of one
/// round.
fn play(call: &str, level: u32) -> (Vec<f32>, f32, f32, bool) {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(ROOM)).unwrap();
    sim.step_n(AgentAction::default(), 30);
    sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag(call, true);
    let mut points = vec![0.0f32; 4];
    let mut kinds = vec![0u32; 4];
    let (mut cook, mut rival) = (0.0, 0.0);
    let mut strike = 0;
    let mut played = false;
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
            played = true;
            points[now.round as usize - 1] = now.points;
            kinds[now.round as usize - 1] = now.kind;
            match now.kind {
                1 | 2 | 9 => {
                    let wanted = all.iter()
                        .filter(|(form, _)| match now.kind {
                            1 => FOODS[..8].contains(&form.as_str()),
                            2 => form == "arena_dough",
                            _ => FOODS.get(now.want as usize).is_some_and(|food| food == form),
                        })
                        .map(|(_, at)| *at)
                        .min_by(|a, b| (a.x - me.x).abs().total_cmp(&(b.x - me.x).abs()));
                    if let Some(at) = wanted {
                        let under = toward(&mut action, me.x, at.x, 14.0);
                        let over = me.y - at.y;
                        if under && over > 30.0 { action.move_y = -1.0; }
                        if (at.x - me.x).abs() < 60.0 && over.abs() < 78.0 && strike == 0 {
                            action.attack = true;
                            strike = 14;
                        } else if (at.x - me.x).abs() < 70.0 && over > 78.0 && over < 190.0 && grounded && now.kind != 2 {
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
                5 => {
                    // The pan that is golden now, or the one that is golden next.
                    let golden = 1.55 - 0.1 * level as f32;
                    let next = (0..3usize)
                        .filter(|n| now.things[*n].x < now.things[*n].y + golden - 0.2)
                        .min_by(|a, b| (now.things[*a].y - now.things[*a].x).total_cmp(&(now.things[*b].y - now.things[*b].x)));
                    if let Some(n) = next {
                        let ready = toward(&mut action, me.x, [480.0, 1010.0, 1130.0][n] - 52.0, 8.0);
                        if ready && now.things[n].x > now.things[n].y + 0.05 && strike == 0 {
                            action.move_x = 1.0;
                            action.attack = true;
                            strike = 24;
                        }
                    }
                }
                6 => {
                    toward(&mut action, me.x, [470.0, 1000.0][now.want as usize % 2], 12.0);
                    let near = now.things[..2].iter().any(|wheel| (wheel.x - me.x).abs() < 80.0 && (wheel.x - me.x) * wheel.y < 0.0);
                    action.jump = grounded && near;
                    action.jump_held = !grounded;
                }
                7 => {
                    let next = now.things[..8].iter().filter(|leaf| leaf.y > me.y - 170.0).max_by(|a, b| a.y.total_cmp(&b.y));
                    if let Some(leaf) = next { toward(&mut action, me.x, leaf.x, 14.0); }
                }
                8 => {
                    let ready = toward(&mut action, me.x, 846.0, 8.0);
                    let (clock, side, top, swing) = (now.things[0].x, now.things[0].y, now.things[1].x, now.things[1].y);
                    // The blow lands some ticks after the button.
                    let t = ((clock + 0.1) / swing).clamp(0.0, 1.0);
                    let at = side * 130.0 * (2.0 * t * t * (3.0 - 2.0 * t) - 1.0);
                    if ready && clock > 0.0 && (at - top).abs() < 22.0 && strike == 0 {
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
        if won || lost || (played && now.phase == 0) {
            println!("{call}: a verdict at tick {tick}: rounds {kinds:?} points {points:?}, {cook:.1} to {rival:.1}, won {won}");
            return (points, cook, rival, won);
        }
    }
    let end = contest(sim.world_mut());
    panic!("no verdict: phase {} round {} kind {} count {} left {} points {points:?}", end.phase, end.round, end.kind, end.count, end.left);
}

fn a_verdict_follows_four_rounds(level: u32) {
    let (points, cook, rival, won) = play(&format!("arena_call_{level}"), level);
    assert!(points.iter().all(|round| *round > 1.0), "a round gave nothing: {points:?}");
    assert_eq!(won, cook >= rival, "{cook} to {rival}");
}

fn a_practice_can_be_cooked(round: u32) {
    let level = if round > 4 { round - 4 } else { 2 };
    let (points, ..) = play(&format!("arena_try_{round}"), level);
    assert!(points[0] > 2.0, "round {round} gave {}", points[0]);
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

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_board_can_be_practised() {
    a_practice_can_be_cooked(1);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_dough_can_be_practised() {
    a_practice_can_be_cooked(2);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_fire_can_be_practised() {
    a_practice_can_be_cooked(3);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_service_can_be_practised() {
    a_practice_can_be_cooked(4);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_oil_can_be_practised() {
    a_practice_can_be_cooked(5);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_pull_can_be_practised() {
    a_practice_can_be_cooked(6);
}

/// Two cooks, one at each post: the noodle is in the hands of one of them, so
/// it does not cross the room by itself.
#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn two_cooks_who_stand_still_do_not_pull_the_noodle() {
    let mut sim = Platformer2dSimHarness::new_with_options(crate::common::fixed_60hz_room_options(ROOM)).unwrap();
    sim.step_n(AgentAction::default(), 30);
    let cooks = {
        let world = sim.world_mut();
        let first = world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).unwrap();
        crate::two_players_two_live_rooms::bob_beside_alice(&mut sim, ROOM, Some(ambition_platformer2d::characters::control::PlayerSlot(1)));
        let world = sim.world_mut();
        let all: Vec<_> = world.query_filtered::<Entity, With<ambition_platformer2d::characters::control::DrivingParticipant>>().iter(world).collect();
        let second = all.into_iter().find(|body| *body != first).unwrap();
        [first, second]
    };
    sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("arena_try_6", true);
    let mut played = 0;
    for _ in 0..60 * 8 {
        for (cook, x) in cooks.iter().zip([470.0, 1000.0]) {
            let mut body = sim.world_mut().get_mut::<ae::BodyKinematics>(*cook).unwrap();
            body.pos = ae::Vec2::new(x, 592.0 - body.size().y * 0.5);
            body.vel = ae::Vec2::ZERO;
        }
        sim.step(AgentAction::default());
        let now = contest(sim.world_mut());
        if now.phase == 2 {
            played += 1;
            assert!(now.count == 0, "tick {played} of the round: doubled {} times", now.count);
            if played > 40 { return assert!(now.carrying, "the cook at the first post took the noodle"); }
        }
    }
    panic!("the round did not start");
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_gold_can_be_practised() {
    a_practice_can_be_cooked(7);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_layers_can_be_practised() {
    a_practice_can_be_cooked(8);
}

#[test]
#[ignore = "dev check: change the Kitchen Arena, its cooks or its food"]
fn the_secret_ingredient_can_be_practised() {
    a_practice_can_be_cooked(9);
}
