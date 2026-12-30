//! The bodies that stand in for a fighter in a Smash match: the image that Eve
//! leaves (`npc_eve_image`) and the others that Sybil sends
//! (`npc_sybil_other`).

use ambition_platformer2d::{
    actor::MatchSeat,
    characters::{actor::{BodyHealth, CharacterForm}, brain::Brain},
    combat::{extension::status::{BodyStatuses, CONCEALED}, moveset::{ActorMoveset, MovePlayback}},
    engine_core as ae,
    entity_catalog::{MoveEventKind, ParamValue},
};
use bevy::prelude::*;

const EVE: &str = "npc_eve";
const IMAGE: &str = "npc_eve_image";
const SYBIL: &str = "npc_sybil";
const OTHER: &str = "npc_sybil_other";
const RIVAL: &str = "npc_bob";

/// A live round of `fighter` against a rival, both still and on the ground,
/// with `gap` pixels between them.
fn against_a_still_rival(fighter: &str, gap: f32) -> (App, Entity, Entity) {
    let roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [fighter, RIVAL]);
    let mut app = crate::common::smash::live_round(roster);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let (me, rival) = (crate::common::smash::seat(&mut app, 0), crate::common::smash::seat(&mut app, 1));
    app.world_mut().entity_mut(me).insert(Brain::stand_still());
    step(&mut app, 120);
    let place = at(&app, me) + Vec2::new(gap, 0.0);
    let world = app.world_mut();
    world.get_mut::<ae::BodyKinematics>(rival).expect("a rival has a body").pos = place;
    world.get_mut::<ae::BodyKinematics>(me).expect("she has a body").facing = 1.0;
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

fn hidden(app: &App, body: Entity) -> bool {
    app.world().get::<BodyStatuses>(body).is_some_and(|held| held.holds(CONCEALED))
}

fn wearing(app: &mut App, character: &str) -> Vec<Entity> {
    let world = app.world_mut();
    let mut found: Vec<_> = world
        .query::<(Entity, &CharacterForm)>()
        .iter(world)
        .filter(|(_, form)| form.id() == character)
        .map(|(entity, _)| entity)
        .collect();
    found.sort();
    found
}

/// Start the move of `verb`. With `stays`, what it makes does not walk: that is
/// the held move.
fn play(app: &mut App, body: Entity, verb: &str, stays: bool) {
    let mut spec = app
        .world()
        .get::<ActorMoveset>(body)
        .and_then(|moves| moves.0.move_for_verb(verb).cloned())
        .unwrap_or_else(|| panic!("no `{verb}`"));
    if stays {
        for event in &mut spec.events {
            if let MoveEventKind::Effect(effect) = &mut event.kind {
                effect.params = ParamValue(
                    ron::from_str(r#"{"character": "npc_sybil_other", "seconds": 6.0, "most": 2, "echo": 0.4, "forward": 34.0}"#)
                        .expect("the params parse"),
                );
            }
        }
    }
    let facing = app.world().get::<ae::BodyKinematics>(body).expect("it has a body").facing;
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(spec), facing));
}

fn seats(app: &mut App) -> usize {
    let world = app.world_mut();
    world.query::<&MatchSeat>().iter(world).count()
}

#[test]
fn eve_leaves_an_image_and_who_strikes_it_is_held() {
    let (mut app, eve, rival) = against_a_still_rival(EVE, 44.0);
    play(&mut app, eve, "special_down", false);
    step(&mut app, 14);
    let images = wearing(&mut app, IMAGE);
    assert_eq!(images.len(), 1, "one image stands where she was");
    assert!(hidden(&app, eve), "she is not hidden behind it");
    assert_eq!(seats(&mut app), 2, "an image took a seat in the match");

    // She is away from it, and the rival strikes the picture.
    let from = at(&app, images[0]);
    app.world_mut().get_mut::<ae::BodyKinematics>(eve).expect("she has a body").pos = from - Vec2::new(180.0, 0.0);
    app.world_mut().get_mut::<ae::BodyKinematics>(rival).expect("a rival has a body").facing = -1.0;
    let before = damage(&app, rival);
    play(&mut app, rival, "attack", false);
    step(&mut app, 40);
    assert!(wearing(&mut app, IMAGE).is_empty(), "one hit did not break the image");
    assert!(damage(&app, rival) > before, "the image broke and did not catch who struck it");
    assert_eq!(damage(&app, eve), 0, "the blow on the image reached her");
}

#[test]
fn eve_steps_out_where_her_image_stood() {
    let (mut app, eve, _) = against_a_still_rival(EVE, 400.0);
    play(&mut app, eve, "special_down", false);
    step(&mut app, 30);
    let image = wearing(&mut app, IMAGE)[0];
    let there = at(&app, image);
    app.world_mut().get_mut::<ae::BodyKinematics>(eve).expect("she has a body").pos = there - Vec2::new(150.0, 0.0);
    step(&mut app, 2);
    play(&mut app, eve, "special_down", false);
    step(&mut app, 13);
    assert!(at(&app, eve).distance(there) < 40.0, "she is not where the image was: {:?} vs {there:?}", at(&app, eve));
    assert!(wearing(&mut app, IMAGE).is_empty(), "she took the place of an image that is still there");
    assert!(!hidden(&app, eve), "she stepped out and is still hidden");
}

#[test]
fn sybil_is_never_more_than_three_and_they_leave_with_her() {
    let (mut app, sybil, rival) = against_a_still_rival(SYBIL, 420.0);
    for sent in 1..=3 {
        play(&mut app, sybil, "special", true);
        step(&mut app, 50);
        assert_eq!(wearing(&mut app, OTHER).len(), sent.min(2), "after {sent} sent");
    }
    assert_eq!(seats(&mut app), 2, "one of her took a seat in the match");
    // Her own blow passes through them, and they strike with her.
    play(&mut app, sybil, "attack", false);
    step(&mut app, 40);
    assert_eq!(wearing(&mut app, OTHER).len(), 2, "she broke one of her own");

    // She is hurt, and the rival's smash launches her.
    let beside = at(&app, sybil) - Vec2::new(40.0, 0.0);
    let world = app.world_mut();
    world.get_mut::<BodyHealth>(sybil).expect("she has health").damage(120);
    let mut kin = world.get_mut::<ae::BodyKinematics>(rival).expect("a rival has a body");
    (kin.pos, kin.facing) = (beside, 1.0);
    play(&mut app, rival, "smash_forward", false);
    for _ in 0..60 {
        app.update();
        if app.world().get::<ae::BodyMotionFacts>(sybil).is_some_and(|facts| facts.tumbling) {
            break;
        }
    }
    assert!(app.world().get::<ae::BodyMotionFacts>(sybil).is_some_and(|facts| facts.tumbling), "nothing launched her");
    step(&mut app, 2);
    assert!(wearing(&mut app, OTHER).is_empty(), "she was launched and the others stayed");
}

#[test]
fn one_that_sybil_sends_walks_to_the_foe_and_strikes_him() {
    let (mut app, sybil, rival) = against_a_still_rival(SYBIL, 180.0);
    play(&mut app, sybil, "special", false);
    step(&mut app, 200);
    assert!(damage(&app, rival) > 0, "nobody reached him");
    assert!(wearing(&mut app, OTHER).is_empty(), "she struck and is still there");
}

#[test]
fn sybil_changes_places_and_the_other_stays() {
    let (mut app, sybil, _) = against_a_still_rival(SYBIL, 420.0);
    play(&mut app, sybil, "special", true);
    step(&mut app, 50);
    let other = wearing(&mut app, OTHER)[0];
    let (mine, there) = (at(&app, sybil), at(&app, other));
    app.world_mut().get_mut::<ae::BodyKinematics>(sybil).expect("she has a body").pos = mine - Vec2::new(120.0, 0.0);
    step(&mut app, 2);
    play(&mut app, sybil, "special_forward", false);
    step(&mut app, 9);
    assert!(at(&app, sybil).x > there.x - 20.0, "she is not where the other was: {:?} vs {there:?}", at(&app, sybil));
    assert!(at(&app, other).x < mine.x - 80.0, "the other did not go where she was");
    assert_eq!(wearing(&mut app, OTHER).len(), 1);
}

/// A foe near one of her is hit for one vote; near all three, he is outvoted.
#[test]
fn a_quorum_counts_who_is_near() {
    let dealt = |sent: usize| {
        let (mut app, sybil, rival) = against_a_still_rival(SYBIL, 60.0);
        for _ in 0..sent {
            play(&mut app, sybil, "special", true);
            step(&mut app, 50);
        }
        let before = damage(&app, rival);
        play(&mut app, sybil, "special_down", false);
        step(&mut app, 50);
        damage(&app, rival) - before
    };
    assert_eq!([dealt(0), dealt(1), dealt(2)], [5, 11, 20]);
}

#[test]
fn eve_rests_before_the_next_image() {
    let (mut app, eve, _) = against_a_still_rival(EVE, 400.0);
    play(&mut app, eve, "special_down", false);
    step(&mut app, 20);
    assert_eq!(wearing(&mut app, IMAGE).len(), 1);
    // It stands for 2.2 s and she rests for 4 s after it.
    step(&mut app, 160);
    assert!(wearing(&mut app, IMAGE).is_empty());
    play(&mut app, eve, "special_down", false);
    step(&mut app, 20);
    assert!(wearing(&mut app, IMAGE).is_empty() && !hidden(&app, eve), "she made the next image too soon");
    step(&mut app, 240);
    play(&mut app, eve, "special_down", false);
    step(&mut app, 20);
    assert_eq!(wearing(&mut app, IMAGE).len(), 1, "she never makes an image again");
}

#[test]
fn a_strike_from_hiding_does_more() {
    let blow = |from_hiding: bool| {
        let (mut app, eve, rival) = against_a_still_rival(EVE, 400.0);
        if from_hiding {
            play(&mut app, eve, "special_down", false);
            step(&mut app, 34);
            assert!(hidden(&app, eve));
        }
        let place = at(&app, eve) + Vec2::new(36.0, 0.0);
        app.world_mut().get_mut::<ae::BodyKinematics>(rival).expect("a rival has a body").pos = place;
        play(&mut app, eve, "smash_down", false);
        let before = damage(&app, rival);
        step(&mut app, 90);
        damage(&app, rival) - before
    };
    let (seen, hidden) = (blow(false), blow(true));
    assert!(seen > 0 && hidden > seen, "from hiding {hidden}, and in view {seen}");
}
