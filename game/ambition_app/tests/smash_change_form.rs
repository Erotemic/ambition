//! A fighter that changes form in a Smash match: Oiler's down-B takes him to
//! his max-power form (`npc_oiler_buff`) and its down-B takes him back
//! (`smash.change_form`, `ambition.body.change_form`). Each side is a fighter
//! of its own on the stage: its moves, its weight and its body.

use ambition_platformer2d::{
    characters::{actor::CharacterForm, brain::Brain},
    combat::{moveset::{ActorMoveset, MovePlayback}, transform_beat::TransformBeat},
    engine_core as ae,
};
use bevy::prelude::*;

const OILER: &str = "npc_oiler";
const MAX_POWER: &str = "npc_oiler_buff";

/// A live round with Oiler in seat 0, standing on the stage, and a rival that
/// stands still.
fn oiler_on_the_stage() -> (App, Entity) {
    let roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [OILER, OILER]);
    let mut app = crate::common::smash::live_round(roster);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let body = crate::common::smash::seat(&mut app, 0);
    app.world_mut().entity_mut(body).insert(Brain::stand_still());
    for _ in 0..120 {
        app.update();
        if app.world().get::<ae::BodyGroundState>(body).is_some_and(|ground| ground.on_ground) {
            break;
        }
    }
    (app, body)
}

/// What the stage sees of the fighter: the form it wears, the move its down-B
/// plays, its knockback weight and its gravity.
#[derive(Debug, PartialEq)]
struct Side {
    form: String,
    down_b: String,
    weight: f32,
    gravity: f32,
    /// What a percent is a percent of.
    pool: i32,
}

fn side(app: &App, body: Entity) -> Side {
    let world = app.world();
    Side {
        form: world.get::<CharacterForm>(body).expect("a fighter wears a character").id().to_string(),
        down_b: world
            .get::<ActorMoveset>(body)
            .and_then(|moves| moves.0.move_for_verb("special_down").map(|spec| spec.id.clone()))
            .unwrap_or_default(),
        weight: world.get::<ambition_platformer2d::combat::CombatTuning>(body).expect("a fighter has a weight").weight,
        gravity: world
            .get::<ae::AuthoredMovementTuning>(body)
            .expect("a seated fighter's body is the match's")
            .0
            .gravity,
        pool: world.get::<ambition_platformer2d::characters::actor::BodyHealth>(body).expect("a fighter has health").max(),
    }
}

/// Play the fighter's down-B, and step until it wears `into` and its new
/// side has been applied (the kit and body follow the form a tick later).
fn down_b_into(app: &mut App, body: Entity, into: &str) {
    let down_b = app
        .world()
        .get::<ActorMoveset>(body)
        .and_then(|moves| moves.0.move_for_verb("special_down").cloned())
        .expect("the fighter has a down-B");
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(down_b), 1.0));
    for _ in 0..90 {
        app.update();
        if app.world().get::<CharacterForm>(body).is_some_and(|form| form.id() == into) {
            for _ in 0..3 {
                app.update();
            }
            return;
        }
    }
    panic!("the down-B never put the fighter in `{into}`: it wears {:?}", side(app, body));
}

/// Wait out the beat of a change, so the next press is a press of the new form.
fn settle(app: &mut App, body: Entity) {
    for _ in 0..240 {
        app.update();
        if app.world().get::<TransformBeat>(body).is_none() && app.world().get::<MovePlayback>(body).is_none() {
            return;
        }
    }
    panic!("the change of form never let the fighter go");
}

#[test]
fn oilers_down_b_takes_him_to_max_power_and_back_with_each_sides_kit_and_body() {
    let (mut app, body) = oiler_on_the_stage();
    let running = side(&app, body);
    assert_eq!(running.form, OILER);
    assert_eq!(running.down_b, "oiler_power_up");

    down_b_into(&mut app, body, MAX_POWER);
    assert!(app.world().get::<TransformBeat>(body).is_some(), "the change plays the form's `transform` row");
    let max_power = side(&app, body);
    assert_eq!(max_power.down_b, "oiler_power_down", "at max power his down-B is the way back");
    assert!(max_power.weight > running.weight, "max power is heavier: {max_power:?} vs {running:?}");
    assert!(max_power.gravity > running.gravity, "max power falls harder: {max_power:?} vs {running:?}");
    assert_eq!(max_power.pool, running.pool, "the pool is the match's, in every form");

    settle(&mut app, body);
    down_b_into(&mut app, body, OILER);
    assert_eq!(side(&app, body), running, "back at running speed he is the fighter he was");
}

#[test]
fn a_special_cannot_make_a_fighter_somebody_else() {
    let (mut app, body) = oiler_on_the_stage();
    let mut stranger = app
        .world()
        .get::<ActorMoveset>(body)
        .and_then(|moves| moves.0.move_for_verb("special_down").cloned())
        .expect("the fighter has a down-B");
    for event in &mut stranger.events {
        if let ambition_platformer2d::entity_catalog::MoveEventKind::Effect(effect) = &mut event.kind {
            effect.params = ambition_platformer2d::entity_catalog::ParamValue(
                ron::from_str(r#"{ "into": "npc_bob" }"#).expect("the params parse"),
            );
        }
    }
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(stranger), 1.0));
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(side(&app, body).form, OILER, "a change into another character is refused");
}

/// Mallory turns to Malice on the first hit she lands or takes. A swing that
/// meets nobody leaves her as she is.
#[test]
fn mallory_turns_on_her_first_hit_and_not_on_her_first_swing() {
    const MALLORY: &str = "npc_mallory";
    let roster = ambition_demo_smash::smash_roster(&ambition_demo_smash::smash_pack::PACK.prepared(), [MALLORY, OILER]);
    let mut app = crate::common::smash::live_round(roster);
    crate::common::smash::stand_down_rivals(&mut app, 0);
    let (mallory, rival) = (crate::common::smash::seat(&mut app, 0), crate::common::smash::seat(&mut app, 1));
    app.world_mut().entity_mut(mallory).insert(Brain::stand_still());
    for _ in 0..120 {
        app.update();
    }
    let jab = |app: &mut App, gap: f32| {
        let at = app.world().get::<ae::BodyKinematics>(mallory).expect("she has a body").pos;
        let facing = app.world().get::<ae::BodyKinematics>(mallory).expect("she has a body").facing;
        app.world_mut().get_mut::<ae::BodyKinematics>(rival).expect("a rival has a body").pos = at + Vec2::new(gap * facing, 0.0);
        let jab = app
            .world()
            .get::<ActorMoveset>(mallory)
            .and_then(|moves| moves.0.move_for_verb("attack").cloned())
            .expect("she has a jab");
        app.world_mut().entity_mut(mallory).insert(MovePlayback::new(std::sync::Arc::new(jab), 1.0));
        for _ in 0..40 {
            app.update();
        }
        app.world().get::<CharacterForm>(mallory).expect("she wears a form").id().to_string()
    };
    assert_eq!(jab(&mut app, 260.0), MALLORY, "a swing at nobody turned her");
    assert_eq!(jab(&mut app, 34.0), "npc_mallory_malice", "the first hit she landed did not turn her");
    let panel = |app: &App| {
        app.world()
            .resource::<ambition_platformer2d::presentation::HudReadouts>()
            .get(&ambition_platformer2d::presentation::HudSlotId::from(ambition_demo_smash::FIGHTER_HUD_SLOTS[0]))
            .and_then(|readout| match &readout.figure {
                Some(ambition_platformer2d::presentation::HudFigure::Standing(standing)) => standing.portrait.clone(),
                _ => None,
            })
    };
    assert!(
        panel(&app).is_some_and(|image| image.contains("mallory_malice")),
        "her panel does not show the form she is in: {:?}",
        panel(&app)
    );
}
