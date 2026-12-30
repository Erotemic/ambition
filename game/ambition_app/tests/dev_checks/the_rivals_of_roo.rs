//! The rivals of Roo Badely (`cutscenes/roo_rivals.ron`) come aboard when Iron Mary
//! sends for them: the next one on the slate, or one by name. The talk, the fight with
//! Roo at the player's side and the farewell are one `callers` row, so this is also the
//! test of that system in play (`ambition_cutscene::callers`).

use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::combat::components::ActorDisposition;
use ambition_platformer2d::engine_core::Vec2;
use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
use ambition_platformer2d::session::AmbitionGameSave;
use bevy::prelude::{App, Entity, World};

use super::the_voyage_of_the_beagle::{says, watch};
use crate::alices_reading_reaches_bob::{converse, flag, the_shipped_session};
use crate::common::walk::{fight, the_designed_kit, Keys};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};

const SHIP: &str = "pvn_voyage_ship";
const MARY: &str = "npc_pirate_heavy_iron_mary";

/// Aboard, with the film made.
fn aboard() -> App {
    let mut app = the_shipped_session();
    the_designed_kit(&mut Keys::new(&mut app));
    for fact in ["beagle_signed_on", "beagle_tale_told", "beagle_filmed_all", "beagle_hailed", "beagle_wrapped"] {
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag(fact, true);
    }
    for fight in ["beagle.boarders", "beagle.rival_captain"] {
        app.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_encounter(fight, PersistedEncounterState::Cleared);
    }
    let body = primary_body(&mut app);
    cross(&mut app, body, PlayerSlot::PRIMARY, SHIP);
    app
}

fn count(world: &mut World, who: &str) -> usize {
    world.query::<&CharacterForm>().iter(world).filter(|worn| worn.id() == who).count()
}

/// The answer of `actor.<question> <who>`.
fn holds(world: &mut World, question: &'static str, who: &str) -> bool {
    use ambition_platformer2d::authored_logic::{AuthoredArg, AuthoredAsk, ConditionCatalog, ConditionId, ConditionOutcome};
    world.resource_scope::<ConditionCatalog, _>(|world, catalog| {
        let answer = catalog.evaluate(world, &ConditionId::new("actor", question), &[AuthoredArg::Name(who.into())], &AuthoredAsk::new("probe", "a test"));
        matches!(answer, ConditionOutcome::Satisfied)
    })
}

/// Fight until `done`.
fn win(app: &mut App, done: impl Fn(&World) -> bool, what: &str) {
    // Roo's crew fights too, and is as hostile as the boarders.
    let boarder = |id: &str| id.starts_with("npc_rival_") || matches!(id, "npc_pirate_raider" | "sea_raider");
    let foe = |world: &World, body: Entity| {
        world.get::<CharacterForm>(body).is_some_and(|worn| boarder(worn.id()))
            && world.get::<ActorDisposition>(body).is_some_and(|side| side.is_hostile())
            && world.get::<BodyHealth>(body).is_some_and(|health| health.alive())
    };
    let frames = fight(&mut Keys::new(app), foe, done, Vec2::new(760.0, 796.0), 60 * 150).unwrap_or_else(|why| panic!("{what}: {why}"));
    eprintln!("RIVALS {what}: {} s", frames / 60);
}

fn cleared(world: &World, encounter: &str) -> bool {
    world.resource::<AmbitionGameSave>().data().encounter(encounter) == PersistedEncounterState::Cleared
}

fn wait_for(app: &mut App, fact: &str) {
    for _ in 0..900 {
        if flag(app, fact) {
            return;
        }
        app.update();
    }
    panic!("`{fact}` does not come on");
}

/// The next one on the slate is Musgrave, and then it is Caddick.
#[test]
#[ignore = "dev check: change the rivals of Roo Badely, or the `callers` system"]
fn the_next_rival_comes_talks_fights_and_goes() {
    let mut app = aboard();
    converse(&mut app, MARY, &["Is anybody due today?", "Send up whoever's next."]);
    says(&watch(&mut app, "roo_rivals.musgrave.hail"), "Ship alongside!");
    let talk = watch(&mut app, "roo_rivals.musgrave.talk");
    says(&talk, "nothing but a spoon!");
    says(&talk, "BEST SPEECH I EVER HEARD!");
    assert_eq!(count(app.world_mut(), "npc_rival_musgrave"), 1, "he is there, and one time");
    // Roo is in it too.
    let roo_fights = (0..240).any(|_| {
        app.update();
        holds(app.world_mut(), "in_directed_fight", "npc_pirate_admiral")
    });
    assert!(roo_fights, "Roo fights at the player's side");
    win(&mut app, |world| cleared(world, "roo.musgrave"), "Musgrave");
    wait_for(&mut app, "roo_rivals.musgrave.been");
    for _ in 0..60 {
        app.update();
    }
    assert!(!cleared(app.world(), "roo.musgrave") && !flag(&app, "roo_rivals.here"), "the slate is clean, and he can come again");
    assert_eq!(count(app.world_mut(), "npc_pirate_admiral"), 1, "Roo is still aboard");
    let world = app.world_mut();
    for mate in [MARY, "npc_pirate_heavy_broadside_bess", "npc_pirate_heavy_salt_annet"] {
        let stands = world.query::<(&CharacterForm, &BodyHealth)>().iter(world).any(|(worn, health)| worn.id() == mate && health.alive());
        assert!(stands, "the boarders do not kill `{mate}`");
    }

    converse(&mut app, MARY, &["Is anybody due today?", "Send up whoever's next."]);
    watch(&mut app, "roo_rivals.caddick.hail");
    says(&watch(&mut app, "roo_rivals.caddick.talk"), "I was proud of ye!");
}

/// Holdfast, by name, and one time more. He gives in, and goes home with his cutlass.
#[test]
#[ignore = "dev check: change the rivals of Roo Badely, or the `callers` system"]
fn a_rival_who_gives_in_leaves_alive_and_can_come_again() {
    let mut app = aboard();
    for visit in 0..2 {
        converse(&mut app, MARY, &["Is anybody due today?", "Captain Holdfast. The handwriting is bad."]);
        watch(&mut app, "roo_rivals.holdfast.hail");
        says(&watch(&mut app, "roo_rivals.holdfast.talk"), "I can't let GO of it!");
        win(&mut app, |world| world.resource::<ambition_platformer2d::cutscene::ActiveCutscene>().plays("roo_rivals.holdfast.gives_in"), "Holdfast");
        says(&watch(&mut app, "roo_rivals.holdfast.gives_in"), "This is a really good cutlass.");
        for _ in 0..600 {
            if !flag(&app, "roo_rivals.here") {
                break;
            }
            app.update();
        }
        assert!(!flag(&app, "roo_rivals.here") && flag(&app, "roo_rivals.holdfast.been"), "visit {visit} is over");
        assert_eq!(count(app.world_mut(), "npc_rival_holdfast"), 0, "he goes home after visit {visit}");
    }
}
