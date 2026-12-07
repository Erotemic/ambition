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

/// The move his `verb` plays now.
fn move_of(app: &App, body: Entity, verb: &str) -> ambition_platformer2d::entity_catalog::MoveSpec {
    app.world()
        .get::<ActorMoveset>(body)
        .and_then(|moves| moves.0.move_for_verb(verb).cloned())
        .unwrap_or_else(|| panic!("the fighter answers `{verb}`"))
}

/// THE SUPLEX CARRIES THE FOE OVER HIS HEAD. Max power grabs (with his own
/// grab) a rival standing
/// in front of him and back-throws it: until the release the rival rides the
/// throw's carries up over his head and down behind him, so it leaves from
/// behind him, where his pose has put it (`max_throw_back`).
#[test]
fn max_powers_suplex_carries_the_foe_over_his_head_and_down_behind_him() {
    use ambition_platformer2d::combat::capture::CapturedBy;
    use ambition_platformer2d::engine_core::BodyKinematics;

    let (mut app, body) = oiler_on_the_stage();
    down_b_into(&mut app, body, MAX_POWER);
    settle(&mut app, body);
    let rival = crate::common::smash::seat(&mut app, 1);
    let here = *app.world().get::<BodyKinematics>(body).expect("a body");
    {
        let mut kin = app.world_mut().get_mut::<BodyKinematics>(rival).expect("a rival body");
        kin.pos = here.pos + ae::Vec2::new(30.0 * here.facing, 0.0);
        kin.vel = ae::Vec2::ZERO;
    }
    for _ in 0..30 {
        app.update();
    }

    // His own grab catches the rival (a grab that catches nobody is the
    // first thing this would show).
    let grab = move_of(&app, body, "grab");
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(grab), 1.0));
    let mut caught = false;
    for _ in 0..60 {
        app.update();
        if app.world().get::<CapturedBy>(rival).is_some_and(|held| held.captor == body) {
            caught = true;
            break;
        }
    }
    let gap = {
        let him = app.world().get::<BodyKinematics>(body).expect("a body");
        let it = app.world().get::<BodyKinematics>(rival).expect("a body");
        (it.pos - him.pos, him.facing)
    };
    assert!(caught, "the grab catches a rival standing in front of him: {gap:?}");

    let throw = move_of(&app, body, "capture_throw_back");
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(throw), 1.0));
    // The rival's place in his frame (+x the way he faces, +y down) on each
    // tick it is still held.
    let mut path: Vec<ae::Vec2> = Vec::new();
    for _ in 0..60 {
        app.update();
        if app.world().get::<CapturedBy>(rival).is_none() {
            break;
        }
        let him = app.world().get::<BodyKinematics>(body).expect("a body");
        let it = app.world().get::<BodyKinematics>(rival).expect("a body");
        let d = it.pos - him.pos;
        path.push(ae::Vec2::new(d.x * him.facing, d.y));
    }
    assert!(app.world().get::<CapturedBy>(rival).is_none(), "the throw lets go: {path:?}");
    let first = path.first().copied().expect("the rival is held into the throw");
    let last = path.last().copied().expect("the rival is held into the throw");
    let highest = path.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(first.x > 15.0, "it starts in front of him: {path:?}");
    assert!(highest < -40.0, "it goes up over his head: {path:?}");
    assert!(last.x < -30.0, "it is let go behind him: {path:?}");
}

/// The stage's surface and its ceiling blast line, in world y (+y down).
fn surface_and_ceiling_blast() -> (f32, f32) {
    let room = ambition_demo_smash::smash_stage(&ambition_demo_smash::smash_pack::PACK.prepared());
    let platform = room.world.blocks[0].aabb;
    let rise = room.world.edges.rise.expect("the stage authors a ceiling blast line");
    (platform.min.y, -rise)
}

/// The highest a fighter's up-B from the stage takes the top of his body.
fn up_b_peak(app: &mut App, body: Entity) -> f32 {
    use ambition_platformer2d::engine_core::BodyKinematics;
    let up_b = move_of(app, body, "special_up");
    app.world_mut().entity_mut(body).insert(MovePlayback::new(std::sync::Arc::new(up_b), 1.0));
    let mut top = f32::MAX;
    for _ in 0..240 {
        app.update();
        let Some(kin) = app.world().get::<BodyKinematics>(body) else { break };
        top = top.min(kin.pos.y - kin.canonical_size.y * 0.5);
    }
    top
}

/// A FIGHTER'S WAY HOME DOES NOT KILL HIM. Either form's up-B, pressed
/// standing on the stage, keeps the top of his body well under the ceiling
/// blast line (it took the caster's geyser through it, 2026-12-07): its climb
/// is at most 60% of the way from the surface to the line.
#[test]
fn neither_forms_up_b_carries_him_into_the_ceiling_blast_line() {
    use ambition_platformer2d::engine_core::BodyKinematics;
    let (surface, blast) = surface_and_ceiling_blast();
    let (mut app, body) = oiler_on_the_stage();
    let mut climbs = Vec::new();
    for form in [OILER, MAX_POWER] {
        if form == MAX_POWER {
            down_b_into(&mut app, body, MAX_POWER);
            settle(&mut app, body);
        }
        let standing_top = {
            let kin = app.world().get::<BodyKinematics>(body).expect("a body");
            kin.pos.y - kin.canonical_size.y * 0.5
        };
        let climb = standing_top - up_b_peak(&mut app, body);
        for _ in 0..180 {
            app.update();
            if app.world().get::<ae::BodyGroundState>(body).is_some_and(|ground| ground.on_ground)
                && app.world().get::<MovePlayback>(body).is_none()
            {
                break;
            }
        }
        climbs.push((form, climb));
    }
    let room = surface - blast;
    for (form, climb) in &climbs {
        assert!(*climb > 0.0, "`{form}`'s up-B climbs: {climbs:?}");
        assert!(
            *climb <= 0.6 * room,
            "`{form}`'s up-B climbs {climb:.0} of the {room:.0} between the stage and its ceiling blast line: {climbs:?}"
        );
    }
}
