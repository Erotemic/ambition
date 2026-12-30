//! The rule that each of the fighters with a shared set of attacks has.

use ambition_platformer2d::{
    characters::{actor::BodyHealth, brain::Brain},
    combat::moveset::{ActorMoveset, MovePlayback},
    engine_core as ae,
};
use bevy::prelude::*;

/// A round of `fighter` against a still rival who stands `gap` pixels to the right of it.
fn against(fighter: &str, gap: f32) -> (App, Entity, Entity) {
    let roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [fighter, "npc_bob"]);
    let mut app = crate::common::smash::live_round(roster);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let (me, rival) = (crate::common::smash::seat(&mut app, 0), crate::common::smash::seat(&mut app, 1));
    app.world_mut().entity_mut(me).insert(Brain::stand_still());
    for _ in 0..120 {
        app.update();
    }
    let world = app.world_mut();
    let mine = world.get::<ae::BodyKinematics>(me).unwrap().pos;
    let theirs = world.get::<ae::BodyKinematics>(rival).unwrap().pos;
    let middle = (mine.x + theirs.x) * 0.5;
    world.get_mut::<ae::BodyKinematics>(me).unwrap().pos.x = middle;
    world.get_mut::<ae::BodyKinematics>(me).unwrap().facing = 1.0;
    world.get_mut::<ae::BodyKinematics>(rival).unwrap().pos.x = middle + gap;
    for _ in 0..2 {
        app.update();
    }
    (app, me, rival)
}

fn play(app: &mut App, body: Entity, verb: &str) {
    let spec = app.world().get::<ActorMoveset>(body).and_then(|moves| moves.0.move_for_verb(verb).cloned()).unwrap_or_else(|| panic!("no `{verb}`"));
    let facing = app.world().get::<ae::BodyKinematics>(body).unwrap().facing;
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(spec), facing));
}

/// The damage of the rival at the end of each tick.
fn harm(app: &mut App, rival: Entity, ticks: usize) -> Vec<i32> {
    (0..ticks)
        .map(|_| {
            app.update();
            app.world().get::<BodyHealth>(rival).unwrap().damage_taken()
        })
        .collect()
}

#[test]
fn a_blow_of_emmy_reaches_who_is_behind_her() {
    for gap in [40.0, -40.0] {
        let (mut app, emmy, rival) = against("npc_emmy_noether", gap);
        play(&mut app, emmy, "attack_forward");
        assert!(harm(&mut app, rival, 30).last() > Some(&0), "a rival at {gap} takes no harm");
    }
}

/// The rival is held in the place, so that the late blow has somebody to land on.
#[test]
fn a_blow_of_the_clerk_comes_again() {
    let (mut app, clerk, rival) = against("special_patent_clerk", 40.0);
    let place = app.world().get::<ae::BodyKinematics>(rival).unwrap().pos;
    play(&mut app, clerk, "attack_forward");
    let mut seen = Vec::new();
    for _ in 0..50 {
        app.world_mut().get_mut::<ae::BodyKinematics>(rival).unwrap().pos = place;
        seen.extend(harm(&mut app, rival, 1));
    }
    seen.dedup();
    assert_eq!(seen.iter().filter(|damage| **damage > 0).count(), 2, "one weak blow and its echo: {seen:?}");
}

#[test]
fn the_sign_of_ramen_nujan_stays_and_hurts_who_comes_into_it() {
    let (mut app, nujan, rival) = against("npc_ramen_nujan", 400.0);
    play(&mut app, nujan, "attack_forward");
    // The stroke is over at 0.14 s, and the sign stays for 0.4 s.
    assert_eq!(harm(&mut app, rival, 14).last(), Some(&0));
    let sign = app.world().get::<ae::BodyKinematics>(nujan).unwrap().pos + Vec2::new(28.0, 0.0);
    app.world_mut().get_mut::<ae::BodyKinematics>(rival).unwrap().pos.x = sign.x;
    assert!(harm(&mut app, rival, 14).last() > Some(&0), "nobody is hurt by the sign");
}

#[test]
fn the_feet_of_a_foe_slide_on_oil() {
    let slides = |oil: bool| {
        let (mut app, oiler, rival) = against("npc_oiler", 60.0);
        if oil {
            play(&mut app, oiler, "attack_down");
        }
        // The rival comes down from the blow, and is then pushed.
        harm(&mut app, rival, 40);
        let from = app.world().get::<ae::BodyKinematics>(oiler).unwrap().pos + Vec2::new(40.0, 0.0);
        app.world_mut().get_mut::<ae::BodyKinematics>(rival).unwrap().pos.x = from.x;
        app.update();
        app.world_mut().get_mut::<ae::BodyKinematics>(rival).unwrap().vel = Vec2::new(120.0, 0.0);
        harm(&mut app, rival, 20);
        app.world().get::<ae::BodyKinematics>(rival).unwrap().pos.x - from.x
    };
    let (dry, oiled) = (slides(false), slides(true));
    assert!(oiled > dry * 2.0, "on oil the push went {oiled} px, and {dry} on dry ground");
}
