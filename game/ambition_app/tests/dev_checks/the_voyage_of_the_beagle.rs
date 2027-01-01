//! The Voyage of the Beagle (`docs/planning/game/voyage-of-the-beagle.md`),
//! played by the player's own answers and sword: Scout signs on, the Admiral
//! tells his tale, the parrots tell it back wrong, a Commodore comes to
//! complain, and the film is on the television. Once with the booty, once
//! without.

use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::combat::components::ActorDisposition;
use ambition_platformer2d::cutscene::ActiveCutscene;
use ambition_platformer2d::engine_core::{BodyKinematics, Vec2};
use ambition_platformer2d::persistence::quest::QuestRegistry;
use ambition_platformer2d::persistence::save_data::PersistedEncounterState;
use ambition_platformer2d::session::AmbitionGameSave;
use bevy::prelude::{App, Entity, KeyCode, World};

use crate::alices_reading_reaches_bob::{converse, dialog_active, flag, put_body_at, tap, the_shipped_session};
use crate::common::walk::{fight, the_designed_kit, walk_to, Keys, Press, Walker as _};
use crate::neighbor_prefetch_prepares_rooms::{alice as primary_body, cross};
use crate::the_gate_network::room_with;

const DOCKS: &str = "pirate_port_docks";
const TAVERN: &str = "pirate_port_tavern";
const SHIP: &str = "pvn_voyage_ship";
const ISLE: &str = "pvn_voyage_isle";
const RAID: &str = "pvn_voyage_raid";

const CHARLIE: &str = "npc_charley_beagle_svg";
const CAM: &str = "npc_carmen_canary";
const ROO: &str = "npc_pirate_admiral";
const BOARDERS: &str = "beagle.boarders";
const CAPTAIN: &str = "beagle.rival_captain";

fn go(app: &mut App, room: &str) {
    let body = primary_body(app);
    cross(app, body, PlayerSlot::PRIMARY, room);
}

fn cleared(world: &World, encounter: &str) -> bool {
    world.resource::<AmbitionGameSave>().data().encounter(encounter) == PersistedEncounterState::Cleared
}

/// The lines of the scene that comes next, pressed through.
pub(super) fn watch(app: &mut App, scene: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut seen = false;
    for _ in 0..4000 {
        let playing = app.world().resource::<ActiveCutscene>().plays(scene);
        if seen && !playing {
            return lines;
        }
        seen |= playing;
        let shown = app.world().resource::<ActiveCutscene>().iter().find_map(|cutscene| cutscene.runtime.presentation().dialogue);
        if let Some((_, text)) = shown {
            if lines.last() != Some(&text) {
                lines.push(text);
            }
            tap(app, KeyCode::Space);
        } else {
            app.update();
        }
    }
    panic!("the scene `{scene}` did not play to its end (it began: {seen}); lines {lines:?}");
}

pub(super) fn says(lines: &[String], what: &str) {
    assert!(lines.iter().any(|line| line.contains(what)), "nobody says {what:?}: {lines:?}");
}

/// Win the fight `encounter` with the sword. `rally` is where the player
/// waits for the next wave.
fn win(app: &mut App, encounter: &str, rally: Vec2) {
    let foe = |world: &World, body: Entity| {
        world.get::<ActorDisposition>(body).is_some_and(|side| side.is_hostile())
            && world.get::<CharacterForm>(body).is_some_and(|worn| worn.id().starts_with("npc_rival_"))
    };
    let me = primary_body(app);
    let whole = app.world().get::<BodyHealth>(me).unwrap().current();
    let frames = fight(&mut Keys::new(app), foe, |world| cleared(world, encounter), rally, 60 * 180)
        .unwrap_or_else(|why| panic!("`{encounter}` is not won: {why}"));
    let me = primary_body(app);
    let left = app.world().get::<BodyHealth>(me).unwrap().current();
    eprintln!("VOYAGE {encounter}: {} s, health {whole} to {left}", frames / 60);
}

fn count_of(world: &mut World, who: &str) -> usize {
    world.query::<&CharacterForm>().iter(world).filter(|worn| worn.id() == who).count()
}

/// A game loaded from this save has Charlie and Cam at `place`, and nowhere
/// else.
fn the_crew_is_in(app: &App, place: &str) {
    let save = app.world().resource::<AmbitionGameSave>().data().clone();
    for room in [DOCKS, SHIP, RAID] {
        let mut sim = room_with(room, save.clone());
        // On load the arrival scene moves the whole crew to the joined decks.
        let expected = if place == RAID && room == SHIP { RAID } else { room };
        let actual = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).unwrap();
        assert_eq!(actual.id(), expected);
        for who in [CHARLIE, CAM] {
            assert_eq!(count_of(sim.world_mut(), who), usize::from(expected == place), "`{who}` in `{expected}`, when the crew is in `{place}`");
        }
    }
}

/// Stand at the parrots at `place`, and film them.
fn film(app: &mut App, place: Vec2, shot: &str) {
    let me = primary_body(app);
    put_body_at(app, me, place);
    for _ in 0..15 {
        app.update();
    }
    tap(app, KeyCode::KeyF);
    for _ in 0..30 {
        app.update();
    }
    assert!(dialog_active(app), "the parrots at {place:?} say something");
    // "Film them." is the first answer of the one menu.
    for _ in 0..60 {
        if !dialog_active(app) {
            break;
        }
        tap(app, KeyCode::Space);
    }
    assert!(!dialog_active(app) && flag(app, shot), "`{shot}` is filmed");
}

/// Down the hatch, along the hold to the chest, and up the ladder again.
fn take_the_booty(app: &mut App) {
    let mut keys = Keys::new(app);
    let feet = |keys: &mut Keys| {
        let me = primary_body(keys.app);
        keys.app.world().get::<BodyKinematics>(me).map(|body| body.pos.y + body.size().y * 0.5).unwrap()
    };
    let over_the_hatch = Vec2::new(1400.0, 718.0);
    walk_to(&mut keys, over_the_hatch).unwrap_or_else(|why| panic!("to the hatch: {why}"));
    for tick in 0..240 {
        if feet(&mut keys) > 928.0 {
            break;
        }
        keys.step(Press { down: true, jump_pressed: tick == 5, jump_held: (5..12).contains(&tick), ..Press::default() });
    }
    assert!(feet(&mut keys) > 928.0, "down the hatch: feet {}", feet(&mut keys));
    // Stand up: the walk is planned for the body as it is.
    for _ in 0..20 {
        keys.step(Press::default());
    }
    walk_to(&mut keys, Vec2::new(758.0, 908.0)).unwrap_or_else(|why| panic!("along the hold: {why}"));
    tap(keys.app, KeyCode::KeyF);
    for _ in 0..120 {
        keys.step(Press::default());
    }
    walk_to(&mut keys, Vec2::new(1400.0, 908.0)).unwrap_or_else(|why| panic!("back to the ladder: {why}"));
    for _ in 0..240 {
        if feet(&mut keys) < 744.0 {
            break;
        }
        keys.step(Press { up: true, ..Press::default() });
    }
    // Off the ladder, onto the deck.
    for tick in 0..60 {
        keys.step(Press { axis: if tick < 20 { 1.0 } else { 0.0 }, jump_pressed: tick == 0, ..Press::default() });
    }
    assert!(feet(&mut keys) < 768.0, "up the ladder: feet {}", feet(&mut keys));
}

fn voyage(booty: bool) {
    let mut app = the_shipped_session();
    the_designed_kit(&mut Keys::new(&mut app));

    go(&mut app, DOCKS);
    converse(&mut app, CHARLIE, &["What is the film about?", "I can climb. Sign me on.", "What fire?"]);
    assert!(flag(&app, "beagle_signed_on"));

    go(&mut app, SHIP);
    says(&watch(&mut app, "voyage_cast_off"), "Cast off!");
    let tale = converse(&mut app, ROO, &["It's on. Go ahead, Admiral.", "Is this about parrots?", "How many guns?"]);
    says(&tale, "I swung across on a rope");
    says(&tale, "That never happened.");
    assert!(flag(&app, "beagle_tale_told"));
    if booty {
        the_crew_is_in(&app, SHIP);
    }

    // The order is the player's: the quest waits for all three.
    go(&mut app, ISLE);
    film(&mut app, Vec2::new(1440.0, 920.0), "beagle_filmed_pool");
    film(&mut app, Vec2::new(260.0, 810.0), "beagle_filmed_wreck");
    assert!(!flag(&app, "beagle_filmed_all"), "two are not three");
    film(&mut app, Vec2::new(1190.0, 280.0), "beagle_filmed_roost");
    assert!(flag(&app, "beagle_filmed_all"));

    go(&mut app, SHIP);
    says(&watch(&mut app, "voyage_take_her_up"), "Take her up!");
    let hail = watch(&mut app, "beagle_boarders");
    says(&hail, "I swung across on HIM!");
    says(&watch(&mut app, "voyage_rival_comes"), "Commodore Thermidor");
    for _ in 0..180 {
        if crate::common::world::live_room(&mut app) == RAID { break; }
        app.update();
    }
    assert_eq!(crate::common::world::live_room(&mut app), RAID);
    win(&mut app, BOARDERS, Vec2::new(2820.0, 652.0));
    if booty {
        the_crew_is_in(&app, RAID);
    }

    let world = app.world_mut();
    let mut stage = world.query::<&ambition_platformer2d::world::rooms::RoomSetPieces>();
    assert!(stage.iter(world).any(|pieces| pieces.sky.theme.as_deref() == Some("pirate_upper_air")));

    // The plank is down.
    crate::common::world::go_to(&mut app, Vec2::new(2224., 652.), "the plank");
    assert!(!flag(&app, "beagle_thermidor_met"));
    let mut keys = Keys::new(&mut app);
    for _ in 0..240 {
        if keys.app.world().resource::<ActiveCutscene>().plays("beagle_thermidor") { break; }
        keys.step(Press { axis: -1., ..Press::default() });
    }
    drop(keys);
    let body = primary_body(&mut app);
    let at = app.world().get::<BodyKinematics>(body).unwrap().pos;
    assert!(app.world().resource::<ActiveCutscene>().plays("beagle_thermidor"),
        "crossing the plank at {at:?}, boarders cleared {}, captain met {}", cleared(app.world(), BOARDERS), flag(&app, "beagle_thermidor_met"));
    says(&watch(&mut app, "beagle_thermidor"), "SCOURGE OF THE SAUCEPAN!");
    win(&mut app, CAPTAIN, Vec2::new(1500.0, 716.0));
    says(&watch(&mut app, "beagle_thermidor_falls"), "I have fallen in the sea!");
    if booty {
        take_the_booty(&mut app);
    }
    assert_eq!(flag(&app, "beagle_took_booty"), booty);

    crate::common::world::go_to(&mut app, Vec2::new(2224., 652.), "the plank on the way home");
    let mut keys = Keys::new(&mut app);
    for _ in 0..320 {
        if crate::common::world::live_room(keys.app) == SHIP { break; }
        keys.step(Press { axis: 1., ..Press::default() });
    }
    drop(keys);
    assert_eq!(crate::common::world::live_room(&mut app), SHIP);
    crate::common::world::settle(&mut app);
    converse(&mut app, CHARLIE, &["You have a pirate film."]);
    assert!(flag(&app, "beagle_wrapped"));
    for _ in 0..30 {
        app.update();
    }
    let done = app.world().resource::<QuestRegistry>().get("beagle_voyage").is_some_and(|quest| quest.is_complete());
    assert!(done, "the quest is complete");
    if booty {
        the_crew_is_in(&app, DOCKS);
    }
    // The game that goes on agrees with the game that is loaded.
    go(&mut app, DOCKS);
    for who in [CHARLIE, CAM] {
        assert_eq!(count_of(app.world_mut(), who), 1, "`{who}` is back on the pier");
    }

    go(&mut app, TAVERN);
    let world = app.world_mut();
    let at = world.query::<(&ambition_platformer2d::interaction_runtime::PropTalk, &ambition_platformer2d::engine_core::CenteredAabb)>()
        .iter(world).find(|(prop, _)| prop.node == "voyage_film").expect("the television").1.center;
    let viewer = primary_body(&mut app);
    put_body_at(&mut app, viewer, at);
    for _ in 0..15 {
        app.update();
    }
    tap(&mut app, KeyCode::KeyF);
    for _ in 0..30 {
        app.update();
    }
    crate::alices_reading_reaches_bob::answer(&mut app, "voyage_film", &["Watch The Voyage of the Beagle."], &[]);
    let shown = watch(&mut app, "beagle_film");
    says(&shown, "the winter of the big egg!");
    says(&shown, if booty { "Then it takes the box." } else { "does not open it" });
    says(&shown, "That never happened.");
    assert!(flag(&app, "beagle_film_seen"));
}

#[test]
#[ignore = "dev check: run when you change the Voyage of the Beagle"]
fn scout_makes_a_film_and_takes_the_booty() {
    voyage(true);
}

#[test]
#[ignore = "dev check: run when you change the Voyage of the Beagle"]
fn scout_makes_a_film_and_leaves_the_booty() {
    voyage(false);
}
