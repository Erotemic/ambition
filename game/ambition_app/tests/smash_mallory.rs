//! The three specials of Mallory with power: two of her, two seeds, and the
//! butterfly that multiplies.

use ambition_platformer2d::{
    abilities::module_entity::ModuleEntity,
    characters::{actor::{BodyHealth, CharacterForm}, brain::Brain},
    combat::moveset::{ActorMoveset, MovePlayback},
    engine_core as ae,
};
use ambition_demo_smash::fighter_specials::butterflies::Butterflies;
use bevy::prelude::*;

const MALLORY: &str = "npc_mallory_malice";
const RIVAL: &str = "npc_bob";

/// A live round of her against a still rival who is `gap` pixels to the right.
fn against(gap: f32) -> (App, Entity, Entity) {
    let roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [MALLORY, RIVAL]);
    let mut app = crate::common::smash::live_round(roster);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let (me, rival) = (crate::common::smash::seat(&mut app, 0), crate::common::smash::seat(&mut app, 1));
    app.world_mut().entity_mut(me).insert(Brain::stand_still());
    step(&mut app, 120);
    let world = app.world_mut();
    let middle = (world.get::<ae::BodyKinematics>(me).unwrap().pos + world.get::<ae::BodyKinematics>(rival).unwrap().pos) * 0.5;
    world.get_mut::<ae::BodyKinematics>(me).unwrap().pos = middle;
    world.get_mut::<ae::BodyKinematics>(me).unwrap().facing = 1.0;
    world.get_mut::<ae::BodyKinematics>(rival).unwrap().pos = middle + Vec2::new(gap, 0.0);
    step(&mut app, 2);
    (app, me, rival)
}

fn step(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn at(app: &App, body: Entity) -> Vec2 {
    app.world().get::<ae::BodyKinematics>(body).expect("it has a body").pos
}

fn damage(app: &App, body: Entity) -> i32 {
    app.world().get::<BodyHealth>(body).expect("it has health").damage_taken()
}

/// Play `verb` for `frames`, with the stick held at `stick`.
fn play(app: &mut App, body: Entity, verb: &str, stick: Vec2, frames: usize) {
    let spec = app
        .world()
        .get::<ActorMoveset>(body)
        .and_then(|moves| moves.0.move_for_verb(verb).cloned())
        .unwrap_or_else(|| panic!("no `{verb}`"));
    let facing = app.world().get::<ae::BodyKinematics>(body).unwrap().facing;
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(spec), facing));
    for _ in 0..frames {
        if let Some(mut playback) = app.world_mut().get_mut::<MovePlayback>(body) {
            playback.recent_sticks = playback.recent_sticks.map(|_| stick);
        }
        step(app, 1);
    }
}

fn others(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    world
        .query::<(Entity, &CharacterForm)>()
        .iter(world)
        .filter(|(_, form)| form.id().starts_with("npc_mallory_") && form.id().ends_with("_other"))
        .map(|(entity, _)| entity)
        .collect()
}

#[test]
fn the_stick_says_which_of_the_two_she_is() {
    let mut ends = Vec::new();
    for stick in [Vec2::ZERO, Vec2::new(0.0, -1.0)] {
        let (mut app, me, _) = against(700.0);
        let from = at(&app, me);
        play(&mut app, me, "special_forward", stick, 27);
        let other = others(&mut app);
        assert_eq!(other.len(), 1, "one other of her");
        let (me, other) = (at(&app, me) - from, at(&app, other[0]) - from);
        assert!(me.x > 180.0 && (me.x - other.x).abs() < 30.0, "they fly side by side: {me:?} {other:?}");
        assert!((me.y - other.y).abs() > 60.0, "one is high and one is low: {me:?} {other:?}");
        ends.push(me.y);
        step(&mut app, 40);
        assert!(others(&mut app).is_empty(), "the other one stayed");
    }
    assert!(ends[1] < ends[0] - 60.0, "up is the high one: {ends:?}");
}

#[test]
fn two_seeds_part_and_hurt() {
    let seeds = |app: &mut App| -> Vec<Vec2> {
        let world = app.world_mut();
        let mut found: Vec<_> = world.query::<&ModuleEntity>().iter(world).filter(|made| made.kind == "smash.diverging_seed").map(|made| made.pos).collect();
        found.sort_by(|a, b| a.y.total_cmp(&b.y));
        found
    };
    let (mut app, me, _) = against(900.0);
    play(&mut app, me, "special", Vec2::ZERO, 24);
    let pair = seeds(&mut app);
    assert_eq!(pair.len(), 2);
    assert!(pair[0].distance(pair[1]) < 12.0, "they begin as one: {pair:?}");
    step(&mut app, 40);
    let pair = seeds(&mut app);
    assert!(pair.len() == 2 && pair[0].distance(pair[1]) > 50.0, "they did not part: {pair:?}");

    let (mut app, me, rival) = against(110.0);
    let before = damage(&app, rival);
    play(&mut app, me, "special", Vec2::ZERO, 45);
    assert!(damage(&app, rival) > before, "a foe in the way takes no harm");
}

#[test]
fn a_blow_makes_two_of_it_and_the_next_use_bursts_them() {
    let count = |app: &App, me: Entity| app.world().get::<Butterflies>(me).map_or(0, |set| set.list.len());
    let (mut app, me, rival) = against(900.0);
    play(&mut app, me, "special_down", Vec2::ZERO, 45);
    assert_eq!(count(&app, me), 1);
    // Her own blow splits it.
    play(&mut app, me, "attack", Vec2::ZERO, 40);
    assert_eq!(count(&app, me), 2, "one blow makes two of one");
    let flies: Vec<_> = app.world().get::<Butterflies>(me).unwrap().list.iter().map(|one| one.at).collect();
    assert!((flies[0].distance(flies[1]) - 70.0).abs() < 2.0, "{flies:?}");
    // A foe who stands by one is hurt when they burst.
    app.world_mut().get_mut::<ae::BodyKinematics>(rival).unwrap().pos = flies[1] + Vec2::new(24.0, 0.0);
    let before = damage(&app, rival);
    play(&mut app, me, "special_down", Vec2::ZERO, 30);
    assert_eq!(count(&app, me), 0, "the second use bursts all of them");
    assert!(damage(&app, rival) - before >= 4, "the burst did {}", damage(&app, rival) - before);
}

#[test]
fn in_heart_of_gold_the_other_one_repeats_her_next_attack() {
    use ambition_platformer2d::{engine_core::resources::ActorResources, entity_catalog::smash_limit::LIMIT};
    let (mut app, me, _) = against(300.0);
    // A full Limit turns her, and then it runs down.
    let mut bank = app.world_mut().get_mut::<ActorResources>(me).expect("she has a meter bank");
    bank.level_of_mut(&LIMIT).expect("she has a Limit").refill(f32::MAX);
    step(&mut app, 90);
    assert_eq!(app.world().get::<CharacterForm>(me).unwrap().id(), "npc_mallory_heart_of_gold");
    play(&mut app, me, "special_forward", Vec2::ZERO, 70);
    let other = others(&mut app).into_iter().next().expect("the other one stays");
    assert!(app.world().get::<MovePlayback>(other).is_none(), "she repeats the split");
    play(&mut app, me, "attack_forward", Vec2::ZERO, 0);
    // The game numbers each move that starts. A move that a test starts has the number 0.
    let attack = app.world_mut().entity_mut(me).take::<MovePlayback>().expect("she attacks").at_occurrence(u32::MAX);
    app.world_mut().entity_mut(me).insert(attack);
    let strikes = (0..30).any(|_| {
        step(&mut app, 1);
        app.world().get::<MovePlayback>(other).is_some()
    });
    assert!(strikes, "the other one stood there and did nothing");
}
