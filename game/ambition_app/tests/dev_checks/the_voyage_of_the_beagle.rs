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
    use ambition_platformer2d::persistence::save_data::PersistedCheckpoint;
    // Load each room with the same story state. A saved berth takes
    // precedence over the start room.
    for (room, x, y) in [(SHIP, 980, 790), (DOCKS, 120, 700), (RAID, 3284, 790)] {
        let mut probe = save.clone();
        probe.set_checkpoint(PersistedCheckpoint::new(room, x, y));
        let mut sim = room_with(room, probe);
        let expected = if place == RAID && room == SHIP { RAID } else { room };
        assert_eq!(crate::common::world::live_room(sim.app_mut()), expected);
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
    watch(&mut app, "voyage_bank_return");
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

/// Drive the wheel and the encounter result. The story run exercises combat.
#[test]
#[ignore = "dev check: alternate the raids and pay once per day"]
fn roo_alternates_raids_and_splits_the_takings_once_a_day() {
    use ambition_platformer2d::characters::actor::BodyWallet;
    use ambition_platformer2d::encounter::{Encounter, EncounterCommand, EncounterCommandKind, EncounterLifecycle};
    use ambition_platformer2d::time::DayClock;
    use crate::common::world::{live_room, settle};

    let mut app = the_shipped_session();
    {
        let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
        for name in ["beagle_signed_on", "beagle_tale_told", "beagle_wrapped", "beagle_back_aboard",
            "beagle_thermidor_met", "beagle_thermidor_fell", "beagle_hailed"] {
            save.data_mut().set_flag(name, true);
        }
        for id in [BOARDERS, CAPTAIN] {
            save.data_mut().set_encounter(id, PersistedEncounterState::Cleared);
        }
    }
    go(&mut app, SHIP);
    let spoils = |app: &mut App| {
        use ambition_platformer2d::items::{BodyInventory, item_catalog};
        let player = primary_body(app);
        let gold = item_catalog(app.world()).item_by_id("goldnugget").unwrap();
        let coins = app.world().get::<BodyWallet>(player).unwrap().balance;
        (coins, app.world().get::<BodyInventory>(player).map_or(0, |items| items.count(gold)))
    };
    for (round, fight) in ["voyage.defend", "voyage.attack", "voyage.defend"].into_iter().enumerate() {
        if round == 2 {
            app.world_mut().resource_mut::<DayClock>().day += 1;
        }
        converse(&mut app, ROO, &["Go raiding."]);
        let mut running = false;
        for _ in 0..360 {
            app.update();
            let world = app.world_mut();
            running = world.query::<(&Encounter, &EncounterLifecycle)>().iter(world)
                .any(|(id, state)| id.id == fight && state.phase().in_flight());
            if running { break; }
        }
        assert_eq!(live_room(&mut app), RAID);
        assert!(running, "round {round} starts {fight}");
        app.world_mut().write_message(EncounterCommand::new(fight, EncounterCommandKind::Complete));
        for _ in 0..360 {
            if app.world().resource::<ActiveCutscene>().plays("voyage_return") { break; }
            app.update();
        }
        assert!(app.world().resource::<ActiveCutscene>().plays("voyage_return"), "return after {fight}");
        watch(&mut app, "voyage_return");
        settle(&mut app);
        assert_eq!(live_room(&mut app), SHIP);
        watch(&mut app, "voyage_bank_return");
        let (coins, gold) = spoils(&mut app);
        let talk = converse(&mut app, ROO, &["Can I see the egg?"]);
        let expected = if round == 1 { (coins, gold) } else { (coins + 30, gold + 1) };
        assert_eq!(spoils(&mut app), expected, "{talk:?}");
        assert!(!flag(&app, "voyage_share_due"));
    }
}

#[test]
#[ignore = "dev check: rewind the climb of the attacking ship"]
fn the_upper_sky_fades_on_the_same_ticks_under_rewinds() {
    use ambition_app::{AmbitionSim, Platformer2dSimHarness};
    use ambition_platformer2d::world::rooms::RoomSetPieces;
    let climb = |rewind| {
        let mut options = crate::common::sandbox_options()
            .with_timestep(ambition_app::rl_sim::TimestepMode::fixed_60hz())
            .with_required_start_room(RAID);
        if rewind {
            options = options.with_sync_test_rollback_settings(4, 10);
        }
        let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
        {
            let mut save = sim.world_mut().resource_mut::<AmbitionGameSave>();
            for name in ["voyage_raiding", "voyage_attack", "beagle_alongside"] {
                save.data_mut().set_flag(name, true);
            }
        }
        let mut path = Vec::new();
        for _ in 0..120 {
            sim.try_step(crate::common::base()).unwrap();
            let world = sim.world_mut();
            let sky = world.query::<&RoomSetPieces>().iter(world)
                .find(|stage| stage.sky.theme.as_deref() == Some("pirate_upper_air"));
            path.push(sky.map(|stage| (stage.sky.progress(), stage.sky.scroll)));
        }
        assert!(path.iter().flatten().any(|(t, _)| *t > 0. && *t < 1.));
        assert_eq!(path.last(), Some(&Some((1., Some(-140)))));
        path
    };
    assert_eq!(climb(false), climb(true));
}

#[test]
#[ignore = "dev check: join during the voyage"]
fn a_guest_boards_under_the_same_stars() {
    use crate::local_play_modes::{seat_one_bodies, session, tap};
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    use ambition_platformer2d::world::rooms::RoomSetPieces;
    let (mut app, pads) = session(2, true);
    {
        let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
        save.data_mut().set_encounter(BOARDERS, PersistedEncounterState::Cleared);
        save.data_mut().set_flag("beagle_alongside", true);
    }
    go(&mut app, RAID);
    for _ in 0..30 { app.update(); }
    let one = primary_body(&mut app);
    let room = app.world().get::<InRoomInstance>(one).unwrap().0;
    tap(&mut app, pads[1], bevy::prelude::GamepadButton::Start);
    for _ in 0..10 { app.update(); }
    let two = seat_one_bodies(&mut app)[0];
    if app.world().get::<InRoomInstance>(two).unwrap().0 != room {
        cross(&mut app, two, PlayerSlot(1), RAID);
    }
    assert_eq!(app.world().get::<InRoomInstance>(two).unwrap().0, room);
    let world = app.world_mut();
    let sky = &world.query::<(&ambition_platformer2d::platformer::lifecycle::LiveRoomInstance, &RoomSetPieces)>()
        .iter(world).find(|(owner, _)| **owner == room).unwrap().1.sky;
    assert_eq!(sky.theme.as_deref(), Some("pirate_upper_air"));
}

#[test]
#[ignore = "dev check: recover after a defeat on each deck"]
fn the_crew_can_try_each_deck_again() {
    use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
    use ambition_platformer2d::encounter::{Encounter, EncounterCommand, EncounterCommandKind, EncounterLifecycle, EncounterPhase};
    let options = crate::common::fixed_60hz_room_options(RAID);
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    {
        let mut save = sim.world_mut().resource_mut::<AmbitionGameSave>();
        for name in ["beagle_signed_on", "beagle_tale_told", "beagle_hailed", "beagle_alongside"] {
            save.data_mut().set_flag(name, true);
        }
    }
    let active = |world: &mut World, fight: &str| world.query::<(&Encounter, &EncounterLifecycle)>().iter(world)
        .any(|(id, state)| id.id == fight && state.phase() == EncounterPhase::Active);
    for fight in [BOARDERS, CAPTAIN] {
        if fight == CAPTAIN {
            sim.world_mut().write_message(EncounterCommand::new(BOARDERS, EncounterCommandKind::Complete));
            sim.step_n(crate::common::base(), 30);
            assert!(cleared(sim.world(), BOARDERS));
            let body = primary_body(sim.app_mut());
            put_body_at(sim.app_mut(), body, Vec2::new(1744., 700.));
        }
        for _ in 0..420 {
            sim.step(AgentAction { cancel_held: true, ..crate::common::base() });
            if active(sim.world_mut(), fight) { break; }
        }
        assert!(active(sim.world_mut(), fight), "{fight} did not start");
        crate::death_restores_the_checkpoint::die(&mut sim);
        for _ in 0..360 {
            sim.step(crate::common::base());
            if active(sim.world_mut(), fight) { break; }
        }
        let room = ambition_platformer2d::world::rooms::sole_live_room_definition(sim.world()).unwrap();
        assert_eq!(room.id(), RAID);
        assert!(active(sim.world_mut(), fight), "{fight} did not restart");
        assert_eq!(cleared(sim.world(), BOARDERS), fight == CAPTAIN);
        assert_eq!(active(sim.world_mut(), BOARDERS), fight == BOARDERS);
    }
}

#[test]
#[ignore = "dev check: hold cancel through departure, climb and boarding"]
fn skipping_the_voyage_still_brings_the_ships_together() {
    use ambition_app::{AgentAction, AmbitionSim, Platformer2dSimHarness};
    use ambition_platformer2d::encounter::{Encounter, EncounterLifecycle};
    let options = crate::common::fixed_60hz_room_options(SHIP);
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    sim.world_mut().resource_mut::<AmbitionGameSave>().data_mut().set_flag("beagle_signed_on", true);
    for goal in ["voyage_cast_off", "voyage_aloft", "beagle_tape_played", "beagle_hailed", "beagle_alongside"] {
        for _ in 0..240 {
            sim.step(AgentAction { cancel_held: true, ..crate::common::base() });
            if sim.world().resource::<AmbitionGameSave>().data().flag(goal) { break; }
        }
        let mut save = sim.world_mut().resource_mut::<AmbitionGameSave>();
        assert!(save.data().flag(goal), "the skip did not reach {goal}");
        if goal == "voyage_cast_off" {
            assert!(!save.data().flag("voyage_moored"));
            save.data_mut().set_flag("beagle_tale_told", true);
            save.data_mut().set_flag("beagle_filmed_all", true);
        }
    }
    sim.step_n(crate::common::base(), 90);
    let world = sim.world_mut();
    let save = world.resource::<AmbitionGameSave>().data();
    assert!(!save.flag("rival_far") && !save.flag("rival_near"));
    assert_eq!(ambition_platformer2d::world::rooms::sole_live_room_definition(world).unwrap().id(), RAID);
    assert!(world.query::<(&Encounter, &EncounterLifecycle)>().iter(world)
        .any(|(id, state)| id.id == BOARDERS && state.phase().in_flight()));
}
