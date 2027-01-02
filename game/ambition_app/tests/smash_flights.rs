//! Up specials that fly a drawn way in a Smash match (`smash.flight`).

use ambition_platformer2d::{
    characters::brain::Brain,
    combat::moveset::{ActorMoveset, MovePlayback},
    engine_core as ae,
};
use bevy::prelude::*;

const PCA: &str = "perfect_cellular_automaton";

fn alone_on_the_stage(fighter: &str) -> (App, Entity, Entity) {
    let roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [fighter, "npc_bob"]);
    let mut app = crate::common::smash::live_round(roster);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let (me, rival) = (crate::common::smash::seat(&mut app, 0), crate::common::smash::seat(&mut app, 1));
    app.world_mut().entity_mut(me).insert(Brain::stand_still());
    for _ in 0..120 {
        app.update();
    }
    (app, me, rival)
}

fn at(app: &App, body: Entity) -> Vec2 {
    app.world().get::<ae::BodyKinematics>(body).expect("it has a body").pos
}

/// The places of `body` while its up special plays, from the press.
fn up_special(app: &mut App, body: Entity) -> Vec<Vec2> {
    let spec = app
        .world()
        .get::<ActorMoveset>(body)
        .and_then(|moves| moves.0.move_for_verb("special_up").cloned())
        .expect("it has an up special");
    app.world_mut().get_mut::<ae::BodyKinematics>(body).expect("it has a body").facing = 1.0;
    let ticks = (spec.duration_s * 60.0) as usize + 1;
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(spec), 1.0));
    let from = at(app, body);
    (0..ticks)
        .map(|_| {
            app.update();
            at(app, body) - from
        })
        .collect()
}

#[test]
fn the_automaton_rides_one_cell_at_a_time_up_and_ahead() {
    let (mut app, pca, _) = alone_on_the_stage(PCA);
    let way = up_special(&mut app, pca);
    let top = way.iter().map(|at| -at.y).fold(0.0, f32::max);
    assert!((205.0..250.0).contains(&top), "he rose {top}");
    let ahead = way.iter().map(|at| at.x).fold(0.0, f32::max);
    assert!((110.0..175.0).contains(&ahead), "he went {ahead} ahead");
    let cell = Vec2::new(126.0, -218.0) / 21.0;
    let cells = way.windows(2).filter(|pair| (pair[1] - pair[0]).distance(cell) < 0.1).count();
    assert_eq!(cells, 21, "the final cell must move before exit speed applies: {way:?}");
    // On every second tick he waits on his cell.
    let waits = way.windows(2).filter(|pair| (pair[1] - pair[0]).length() < 0.5).count();
    assert!(waits > 14, "he glided and did not step: {waits} waits");
}

#[test]
fn a_single_step_flight_moves_before_it_stops() {
    use ambition_platformer2d::entity_catalog::{MoveEventKind, ParamValue};
    let (mut app, body, _) = alone_on_the_stage(PCA);
    let mut spec = app.world().get::<ActorMoveset>(body).unwrap().0.move_for_verb("special_up").unwrap().clone();
    spec.events.retain_mut(|event| {
        let MoveEventKind::Effect(effect) = &mut event.kind else { return false };
        if effect.key != "smash.flight" {
            return false;
        }
        effect.params = ParamValue::parse(r#"{"legs": [{"way": [(0.0, -8.0)], "seconds": 0.016666668}]}"#).unwrap();
        true
    });
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(spec), 1.0));
    for _ in 0..20 {
        app.update();
        let kin = app.world().get::<ae::BodyKinematics>(body).unwrap();
        if kin.vel.y < -400.0 {
            let start = kin.pos;
            app.update();
            let end = app.world().get::<ae::BodyKinematics>(body).unwrap();
            assert!((start.y - end.pos.y - 8.0).abs() < 0.01, "{start:?} to {:?}", end.pos);
            assert_eq!(end.vel, Vec2::ZERO);
            return;
        }
    }
    panic!("the flight did not take its step");
}

/// Where Mallory ends, with the stick held one way until the crossing and
/// another way after it.
fn butterfly(first: f32, second: f32) -> (Vec2, Vec2) {
    let (mut app, mallory, _) = alone_on_the_stage("npc_mallory_malice");
    let spec = app
        .world()
        .get::<ActorMoveset>(mallory)
        .and_then(|moves| moves.0.move_for_verb("special_up").cloned())
        .expect("it has an up special");
    app.world_mut().get_mut::<ae::BodyKinematics>(mallory).expect("she has a body").facing = 1.0;
    app.world_mut().entity_mut(mallory).insert(MovePlayback::new(std::sync::Arc::new(spec), 1.0));
    let from = at(&app, mallory);
    let mut half_way = Vec2::ZERO;
    for tick in 0..68 {
        let stick = if tick < 30 { first } else { second };
        if let Some(mut playback) = app.world_mut().get_mut::<MovePlayback>(mallory) {
            playback.recent_sticks = playback.recent_sticks.map(|_| Vec2::new(stick, 0.0));
        }
        app.update();
        if tick == 20 {
            half_way = at(&app, mallory) - from;
        }
    }
    (half_way, at(&app, mallory) - from)
}

#[test]
fn mallory_flies_round_the_wing_that_the_stick_picks_and_ends_over_her_start() {
    for (first, side) in [(0.0, 1.0), (1.0, 1.0), (-1.0, -1.0)] {
        let (half_way, end) = butterfly(first, 0.0);
        assert!(half_way.x * side > 40.0, "stick {first}: she is at {half_way:?} in the first wing");
        assert!((-265.0..=-225.0).contains(&end.y), "stick {first}: she ended at {end:?}");
        assert!(end.x.abs() < 25.0, "stick {first}: she ended at {end:?}");
    }
}

/// The least height of each up special: what it rises with no skill.
#[test]
fn a_plain_press_still_reaches_the_ledge() {
    for (fighter, least) in [
        ("goblin", 230.0), ("npc_ninja_shadow_oni_leader", 300.0), ("npc_carl_stargan", 200.0), ("npc_emmy_noether", 200.0), ("npc_ramen_nujan", 300.0), ("special_patent_clerk", 240.0), ("npc_bob", 240.0), ("npc_oiler", 235.0), ("npc_wren", 235.0),
        ("pointed_polygon", 200.0), ("pugnacious_polygon", 200.0), ("projectile_polygon", 220.0), ("npc_clause", 200.0), ("npc_galwah", 240.0), ("npc_sybil", 215.0)] {
        let (mut app, body, _) = alone_on_the_stage(fighter);
        let way = up_special(&mut app, body);
        let top = way.iter().map(|at| -at.y).fold(0.0, f32::max);
        eprintln!("[up special] {fighter} rises {top}");
        assert!(top > least, "{fighter} rose only {top}");
    }
}

/// Zorlack burns, so he flies: from under the lip of the stage a person who only presses up special, and then
/// steers in, comes back up.
#[cfg(feature = "input")]
#[test]
fn zorlack_flies_round_the_lip_from_under_the_stage() {
    use crate::smash_in_the_host::SPECIAL_KEY;
    use leafwing_input_manager::prelude::Buttonlike;
    let (mut app, zorlack) = crate::smash_in_the_host::a_person_fighting_as("npc_ninja_shadow_oni_leader");
    crate::common::smash::stand_down_rivals(&mut app, 0);
    for _ in 0..90 {
        app.update();
    }
    let body = |app: &App| app.world().get::<ae::BodyKinematics>(zorlack).expect("he has a body").aabb();
    let feet = body(&app).max.y;
    let floor = floor_under(&mut app, zorlack, feet);
    let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(zorlack).expect("he has a body");
    (kin.pos, kin.vel) = (Vec2::new(floor.max.x - 30.0, feet + 170.0), Vec2::ZERO);
    let mut down: Vec<KeyCode> = Vec::new();
    let mut top = f32::MAX;
    for tick in 0..110 {
        let next = if tick < 12 { vec![KeyCode::ArrowUp, SPECIAL_KEY] } else if body(&app).max.y < feet { vec![KeyCode::ArrowLeft] } else { vec![] };
        down.iter().filter(|key| !next.contains(key)).for_each(|key| Buttonlike::release(key, app.world_mut()));
        next.iter().filter(|key| !down.contains(key)).for_each(|key| Buttonlike::press(key, app.world_mut()));
        down = next;
        app.update();
        top = top.min(body(&app).max.y);
        if matches!(app.world().get::<ae::MotionModel>(zorlack), Some(ae::MotionModel::AxisSwept(axis)) if axis.state.ledge_grab.is_some()) {
            return;
        }
    }
    assert!(top < feet, "his feet came no higher than {} under the floor", top - feet);
}

/// The solid that `body` stands on.
fn floor_under(app: &mut App, body: Entity, feet: f32) -> ae::Aabb {
    let x = at(app, body).x;
    use bevy::ecs::system::RunSystemOnce;
    let solids: Vec<ae::Aabb> = app.world_mut()
        .run_system_once(|collision: ambition_platformer2d::world::collision::CollisionWorld| {
            collision.base().expect("one live room").blocks.iter().map(|block| block.aabb).collect::<Vec<ae::Aabb>>()
        })
        .expect("the room has collision");
    solids.into_iter()
        .find(|solid| (solid.min.y - feet).abs() < 4.0 && solid.min.x < x && solid.max.x > x)
        .expect("he stands on a solid")
}

#[test]
fn emmy_turns_a_fall_into_height() {
    let height = |fall: f32| {
        let (mut app, emmy, _) = alone_on_the_stage("npc_emmy_noether");
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(emmy).expect("she has a body");
        (kin.pos.y, kin.vel.y) = (kin.pos.y - 260.0, fall);
        let way = up_special(&mut app, emmy);
        let low = way.iter().map(|at| at.y).fold(f32::MIN, f32::max);
        let top = way.iter().map(|at| at.y).fold(f32::MAX, f32::min);
        low - top
    };
    let (plain, fast) = (height(0.0), height(500.0));
    assert!(fast > plain * 1.15, "a fast fall gave {fast}, a press at rest {plain}");
}

/// A person's up special, with real keys. `keys` says which are down on each
/// tick after the press; the way from the press.
#[cfg(feature = "input")]
fn with_keys(fighter: &str, keys: impl Fn(usize) -> Vec<KeyCode>) -> Vec<Vec2> {
    use leafwing_input_manager::prelude::Buttonlike;
    let (mut app, body) = crate::smash_in_the_host::a_person_fighting_as(fighter);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    for _ in 0..90 {
        app.update();
    }
    let from = at(&app, body);
    let mut down: Vec<KeyCode> = Vec::new();
    (0..150)
        .map(|tick| {
            let next = keys(tick);
            for key in down.iter().filter(|key| !next.contains(key)) {
                Buttonlike::release(key, app.world_mut());
            }
            for key in next.iter().filter(|key| !down.contains(key)) {
                Buttonlike::press(key, app.world_mut());
            }
            down = next;
            app.update();
            at(&app, body) - from
        })
        .collect()
}

#[cfg(feature = "input")]
#[test]
fn ramen_nujan_hops_on_with_each_press_and_not_for_ever() {
    use crate::smash_in_the_host::SPECIAL_KEY;
    let top = |way: Vec<Vec2>| way.iter().map(|at| -at.y).fold(0.0, f32::max);
    let three = top(with_keys("npc_ramen_nujan", |tick| if tick < 6 { vec![KeyCode::ArrowUp, SPECIAL_KEY] } else { vec![] }));
    // The sum of three terms of 190 px, and of eight.
    assert!((330.0..380.0).contains(&three), "three hops gave {three}");
    let all = top(with_keys("npc_ramen_nujan", |tick| if tick < 6 || (tick > 30 && tick % 5 < 2) { vec![KeyCode::ArrowUp, SPECIAL_KEY] } else { vec![] }));
    assert!((470.0..560.0).contains(&all), "eight hops gave {all}");
}

#[cfg(feature = "input")]
#[test]
fn bob_burns_where_the_stick_points_and_his_tank_ends() {
    use crate::smash_in_the_host::SPECIAL_KEY;
    let way = with_keys("npc_bob", |tick| match tick {
        0..=17 => vec![KeyCode::ArrowUp, SPECIAL_KEY],
        18..=120 => vec![KeyCode::ArrowRight, SPECIAL_KEY],
        _ => vec![],
    });
    let (top, ahead) = way[..60].iter().fold((0.0_f32, 0.0_f32), |(top, ahead), at| (top.max(-at.y), ahead.max(at.x)));
    assert!(top > 60.0 && ahead > 120.0, "he rose {top} and went {ahead} ahead");
    // Held on, an empty tank does not lift him.
    assert!(way[149].y > way[45].y + 40.0, "the tank does not end: {:?} then {:?}", way[45], way[149]);
}

/// Wren beats her wings four times in the air, and each beat is smaller.
#[cfg(feature = "input")]
#[test]
fn wrens_four_beats_each_lift_her_less() {
    let way = with_keys("npc_wren", |tick| if tick < 3 || (tick >= 30 && tick % 24 < 3 && tick < 30 + 24 * 6) { vec![KeyCode::KeyZ] } else { vec![] });
    // The start of each rise: she goes up faster than on the tick before.
    let rise: Vec<f32> = way.windows(2).map(|pair| pair[0].y - pair[1].y).collect();
    let beats: Vec<f32> = rise.windows(2).filter(|pair| pair[1] > pair[0] + 2.0 && pair[1] > 2.0).map(|pair| pair[1]).collect();
    assert_eq!(beats.len(), 5, "one jump and four beats: {beats:?}");
    assert!(beats[1..].windows(2).all(|pair| pair[1] < pair[0]), "a later beat lifts her as much: {beats:?}");
}

/// Galwah's steps are ground: he stands on the last one, over his start.
#[test]
fn galwah_climbs_three_roots_and_they_hold_him() {
    let (mut app, galwah, _) = alone_on_the_stage("npc_galwah");
    let from = at(&app, galwah);
    let spec = app
        .world()
        .get::<ActorMoveset>(galwah)
        .and_then(|moves| moves.0.move_for_verb("special_up").cloned())
        .expect("it has an up special");
    app.world_mut().get_mut::<ae::BodyKinematics>(galwah).expect("he has a body").facing = 1.0;
    app.world_mut().entity_mut(galwah).insert(MovePlayback::new(std::sync::Arc::new(spec), 1.0));
    let mut stood = None;
    for _ in 0..100 {
        app.update();
        let grounded = app.world().get::<ae::BodyGroundState>(galwah).expect("he has feet").on_ground;
        if grounded && at(&app, galwah).y < from.y - 200.0 {
            stood = Some(at(&app, galwah) - from);
            break;
        }
    }
    let end = stood.expect("no step held him");
    // Plus, minus, plus ends at 23 px, and 255 px up.
    assert!((end.x - 23.0).abs() < 12.0 && (end.y + 255.0).abs() < 12.0, "he stands at {end:?}");
    // They go out, and he falls to the stage.
    for _ in 0..200 {
        app.update();
    }
    assert!((at(&app, galwah).y - from.y).abs() < 6.0, "he did not fall back to the stage");
}

/// A round of `fighter` with a still rival `gap` pixels away. The rival stands on the same ground.
fn beside_a_rival(fighter: &str, gap: Vec2) -> (App, Entity, Entity) {
    let (mut app, me, rival) = alone_on_the_stage(fighter);
    let world = app.world_mut();
    let middle = (world.get::<ae::BodyKinematics>(me).unwrap().pos + world.get::<ae::BodyKinematics>(rival).unwrap().pos) * 0.5;
    world.get_mut::<ae::BodyKinematics>(me).unwrap().pos = middle;
    world.get_mut::<ae::BodyKinematics>(rival).unwrap().pos = middle + gap;
    app.update();
    (app, me, rival)
}

#[test]
fn who_touches_the_door_of_clause_falls_out_of_the_other_one() {
    let (mut app, clause, rival) = beside_a_rival("npc_clause", Vec2::new(300.0, 0.0));
    let from = at(&app, clause);
    let rose = up_special(&mut app, clause);
    let top = rose.iter().map(|at| -at.y).fold(0.0, f32::max);
    app.world_mut().get_mut::<ae::BodyKinematics>(rival).unwrap().pos = from;
    for _ in 0..3 {
        app.update();
    }
    let place = at(&app, rival);
    assert!(from.y - place.y > top * 0.5, "the rival is at {place:?}, and the door is at {from:?}");
    let turn = |app: &App| app.world().get::<ambition_platformer2d::characters::actor::BodyAnimFacts>(rival).expect("he is drawn").capture_roll;
    assert_eq!(turn(&app), std::f32::consts::PI, "he comes out upside down");
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(turn(&app), 0.0, "and he is upright again");
}

/// The floor of the elevator stops a blow from below. A blow from the side goes through the grille.
#[test]
fn the_floor_of_the_elevator_stops_a_blow_from_below() {
    use ambition_platformer2d::combat::strike::{spawn_body_strike, StrikeOrigin};
    let hurt_from = |under: Vec2| {
        let (mut app, clerk, rival) = beside_a_rival("special_patent_clerk", Vec2::new(300.0, 0.0));
        let spec = app.world().get::<ActorMoveset>(clerk).and_then(|moves| moves.0.move_for_verb("special_up").cloned()).expect("an up special");
        app.world_mut().entity_mut(clerk).insert(MovePlayback::new(std::sync::Arc::new(spec), 1.0));
        for _ in 0..15 {
            app.update();
        }
        let hurt = |app: &App| app.world().get::<ambition_platformer2d::characters::actor::BodyHealth>(clerk).expect("he has health").damage_taken();
        let before = hurt(&app);
        for tick in 0..6 {
            let place = at(&app, clerk) + under;
            let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(rival).expect("he has a body");
            (kin.pos, kin.vel) = (place, Vec2::ZERO);
            if tick == 0 {
                spawn_body_strike(&mut app.world_mut().commands(), rival, StrikeOrigin::Independent, Vec2::ZERO, 1.0, Vec2::new(70.0, 90.0), 5, 1.0, 0.1, None);
            }
            app.update();
        }
        hurt(&app) - before
    };
    assert_eq!(hurt_from(Vec2::new(0.0, 80.0)), 0, "a blow from below came through the floor");
    assert!(hurt_from(Vec2::new(70.0, 0.0)) > 0, "a blow from the side does not land");
}

#[test]
fn the_exit_of_gnu_ton_pulls_a_foe() {
    let (mut app, gnu, rival) = beside_a_rival("npc_gnu_ton", Vec2::new(600.0, 0.0));
    let ticks = up_special(&mut app, gnu);
    assert!(ticks.iter().any(|at| -at.y > 80.0), "he did not come out of his portal: {:?}", ticks.last());
    // The same press again, with a foe held in the air beside the exit.
    let (mut app, gnu, rival2) = beside_a_rival("npc_gnu_ton", Vec2::new(600.0, 0.0));
    let _ = rival;
    let spec = app.world().get::<ActorMoveset>(gnu).unwrap().0.move_for_verb("special_up").cloned().unwrap();
    app.world_mut().entity_mut(gnu).insert(MovePlayback::new(std::sync::Arc::new(spec), 1.0));
    for _ in 0..35 {
        app.update();
    }
    let beside = at(&app, gnu) + Vec2::new(110.0, 0.0);
    app.world_mut().get_mut::<ae::BodyKinematics>(rival2).unwrap().pos = beside;
    for _ in 0..14 {
        app.update();
    }
    let moved = at(&app, rival2).x - beside.x;
    assert!(moved < -20.0, "the pull moved the foe by {moved}");
}

/// How often the last tick asked for the effect `name`.
fn asked_for(app: &App, name: &str) -> usize {
    use ambition_platformer2d::vfx::{fx::FxId, vfx::{VfxInRoom, VfxMessage}, FxRequest};
    let (world, wanted) = (app.world(), FxId::new(name));
    let one_shots = world.resource::<Messages<VfxInRoom>>().iter_current_update_messages()
        .filter(|sent| matches!(&sent.vfx, VfxMessage::Effect { fx, .. } if *fx == wanted)).count();
    one_shots + world.resource::<Messages<FxRequest>>().iter_current_update_messages().filter(|request| request.fx == wanted).count()
}

#[test]
fn a_ring_round_emmy_fills_as_she_falls_faster() {
    let ring = |fall: f32| {
        let (mut app, emmy, _) = alone_on_the_stage("npc_emmy_noether");
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(emmy).expect("she has a body");
        (kin.pos.y, kin.vel.y) = (kin.pos.y - 300.0, fall);
        (0..11).map(|_| { app.update(); (1..=5).map(|step| asked_for(&app, &format!("emmy_ring_{step}"))).sum::<usize>() }).sum::<usize>()
    };
    assert_eq!(ring(-600.0), 0, "she rises, and has nothing to keep");
    assert!(ring(260.0) > 0, "she falls, and no ring shows it");
}

#[test]
fn a_blow_on_the_way_sets_the_rocket_off_early() {
    let (mut app, goblin, rival) = alone_on_the_stage("goblin");
    let spec = app.world().get::<ActorMoveset>(goblin).and_then(|moves| moves.0.move_for_verb("special_up").cloned()).expect("an up special");
    app.world_mut().entity_mut(goblin).insert(MovePlayback::new(std::sync::Arc::new(spec), 1.0));
    for _ in 0..20 {
        app.update();
    }
    // A blow ends his move and leaves him reeling. The rival is beside him.
    let place = at(&app, goblin) + Vec2::new(34.0, 0.0);
    let hurt = |app: &App| app.world().get::<ambition_platformer2d::characters::actor::BodyHealth>(rival).expect("he has health").damage_taken();
    let before = hurt(&app);
    app.world_mut().get_mut::<ambition_platformer2d::characters::actor::BodyCombat>(goblin).expect("he can be hit").hitstun_timer = 0.4;
    app.world_mut().entity_mut(goblin).remove::<MovePlayback>();
    for _ in 0..20 {
        let mut kin = app.world_mut().get_mut::<ae::BodyKinematics>(rival).expect("he has a body");
        (kin.pos, kin.vel) = (place, Vec2::ZERO);
        app.update();
    }
    assert!(hurt(&app) >= before + 9, "the rocket did not go off: {} to {}", before, hurt(&app));
}

#[cfg(feature = "input")]
#[test]
fn each_beat_of_wrens_wings_throws_feathers() {
    use leafwing_input_manager::prelude::Buttonlike;
    let (mut app, _) = crate::smash_in_the_host::a_person_fighting_as("npc_wren");
    crate::common::smash::stand_down_rivals(&mut app, 0);
    for _ in 0..90 {
        app.update();
    }
    let mut beats = 0;
    for tick in 0..75 {
        // A jump, and then two beats.
        match tick % 25 {
            0 => Buttonlike::press(&KeyCode::KeyZ, app.world_mut()),
            5 => Buttonlike::release(&KeyCode::KeyZ, app.world_mut()),
            _ => {}
        }
        app.update();
        beats += asked_for(&app, "wren_wing_beat");
    }
    assert_eq!(beats, 2, "one burst of feathers for each beat");
}
