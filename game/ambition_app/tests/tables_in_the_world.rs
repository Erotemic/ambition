//! Card tables in the world, in the shipped composition with real pads.
//!
//! A player at a table has given up its own input and nothing else: the world
//! and the other players go on, and the seated body can be hurt.

use ambition_platformer2d::characters::actor::{BodyCombat, BodyWallet};
use ambition_platformer2d::characters::control::{PlayerSlot, SeatActivityPresses};
use ambition_platformer2d::engine_core::{ActivityPress, ControlFrame};
use ambition_platformer2d::input::participant::SeatInputContexts;
use ambition_platformer2d::persistence::save::AmbitionGameSave;
use ambition_tables::claim::{games_everywhere, AtActivity, ACTIVITY_CONTEXT};
use ambition_tables::poker::{rules::PlayerAction, Ask, PokerGame, PokerGames, PokerTables, Sitter};
use ambition_tables::rummy::{Phase, Rummy, RummyAsk, RummyGames, RummyMove, RummyTables};
use ambition_tables::war::{WarGames, WarTables, TURN_UP};
use bevy::prelude::*;

use crate::local_play_modes::{pad_left_stick_x, seat_one_bodies, session, tap, the_primary};

const TABLE: &str = "wet_whistle";
const PURSE: i32 = 100;

/// Two players in the world, each with a pad and a full purse.
fn two_players() -> (App, Vec<Entity>, [Entity; 2]) {
    let (mut app, pads) = session(2, true);
    tap(&mut app, pads[0], GamepadButton::South);
    tap(&mut app, pads[1], GamepadButton::Start);
    updates(&mut app, 20);
    let bodies = [the_primary(&mut app), seat_one_bodies(&mut app)[0]];
    for body in bodies {
        app.world_mut().entity_mut(body).insert(BodyWallet { balance: PURSE });
    }
    (app, pads, bodies)
}

fn updates(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
    }
}

fn sit(app: &mut App, body: Entity) -> Result<(), String> {
    let def = app.world().resource::<PokerTables>().get(TABLE).unwrap().clone();
    ambition_tables::poker::sit_down(app.world_mut(), body, &def)
}

fn press(app: &mut App, slot: u8, press: ActivityPress) {
    app.world_mut().resource_mut::<SeatActivityPresses>().press(PlayerSlot(slot), press);
    app.update();
}

fn game(app: &App) -> Option<&PokerGame> {
    games_everywhere::<PokerGames>(app.world()).into_iter().find_map(|games| games.0.get(TABLE)).map(|game| &**game)
}

fn someone_is_at_war(app: &App) -> bool {
    games_everywhere::<WarGames>(app.world()).iter().any(|games| !games.0.is_empty())
}

fn purse(app: &App, body: Entity) -> i32 {
    app.world().get::<BodyWallet>(body).unwrap().balance
}

fn ended(app: &App, activity: &str) -> Vec<String> {
    let prefix = format!("{activity}.");
    app.world().resource::<AmbitionGameSave>().data().flags().iter()
        .filter(|flag| flag.on)
        .filter_map(|flag| flag.id.strip_prefix(&prefix))
        .filter(|result| *result != "played" && !result.contains('.'))
        .map(str::to_owned)
        .collect()
}

/// Update until `done`, for at most `limit` updates.
fn until(app: &mut App, limit: usize, what: &str, mut done: impl FnMut(&mut App) -> bool) {
    for _ in 0..limit {
        if done(app) {
            return;
        }
        app.update();
    }
    panic!("in {limit} updates there was no {what}");
}

fn x(app: &App, body: Entity) -> f32 {
    app.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(body).unwrap().pos.x
}

#[test]
fn a_player_sits_and_the_other_player_goes_on() {
    let (mut app, pads, [first, second]) = two_players();
    sit(&mut app, first).unwrap();
    updates(&mut app, 8);
    let contexts = app.world().resource::<SeatInputContexts>();
    assert_eq!(contexts.for_seat(0).owner(), Some(ACTIVITY_CONTEXT));
    assert_ne!(contexts.for_seat(1).owner(), Some(ACTIVITY_CONTEXT));

    let before = [x(&app, first), x(&app, second)];
    for pad in &pads {
        pad_left_stick_x(&mut app, *pad, 1.0);
    }
    updates(&mut app, 40);
    let after = [x(&app, first), x(&app, second)];
    assert!((after[1] - before[1]).abs() > 20.0, "the other player walks: {before:?} to {after:?}");
    assert!((after[0] - before[0]).abs() < 1.0, "the seated player's stick is the table's: {before:?} to {after:?}");
    assert!(app.world().get::<AtActivity>(first).is_some());
    assert!(game(&app).is_some_and(|game| game.table.hands_dealt() == 1), "the table plays while the world does");
}

#[test]
fn a_hit_stands_the_player_up_and_the_house_folds_the_hand() {
    let (mut app, _, [first, second]) = two_players();
    sit(&mut app, first).unwrap();
    sit(&mut app, second).unwrap();
    until(&mut app, 4000, "second player in a hand", |app| {
        // The first player folds until the second is dealt in.
        press(app, 0, Ask::Act(PlayerAction::Fold).press());
        game(app).unwrap().players().count() == 2
    });
    app.world_mut().get_mut::<BodyCombat>(first).unwrap().recoil_lock_timer = 0.3;
    updates(&mut app, 3);
    assert!(app.world().get::<AtActivity>(first).is_none(), "the hit ends the claim");
    assert!(app.world().get::<AtActivity>(second).is_some(), "and that of nobody else");
    let table = game(&app).expect("the other player's game goes on");
    assert_eq!(table.chairs[0].sitter, Sitter::Gone);
    assert_eq!(ended(&app, "poker.wet_whistle"), ["left"]);
    assert!(purse(&app, first) > 0 && purse(&app, first) <= PURSE, "{}", purse(&app, first));
}

#[test]
fn the_chips_a_player_gets_up_with_are_coins() {
    let (mut app, _, [first, _]) = two_players();
    app.world_mut().get_mut::<BodyWallet>(first).unwrap().balance = 39;
    assert!(sit(&mut app, first).is_err(), "a seat costs 40");
    app.world_mut().get_mut::<BodyWallet>(first).unwrap().balance = PURSE;
    sit(&mut app, first).unwrap();
    app.update();
    press(&mut app, 0, Ask::Pace(64).press());
    // All in, until the player has all it can win or nothing.
    until(&mut app, 6000, "end of the game", |app| {
        press(app, 0, Ask::Act(PlayerAction::AllIn).press());
        press(app, 0, Ask::Act(PlayerAction::Call).press());
        !ended(app, "poker.wet_whistle").is_empty()
    });
    let result = ended(&app, "poker.wet_whistle");
    match result[0].as_str() {
        "lost" => assert_eq!(purse(&app, first), PURSE - 40),
        "won" => assert!(purse(&app, first) > PURSE),
        other => panic!("the game ended with {other}"),
    }
    assert_eq!(ended(&app, "poker.wet_whistle.last_hand").len(), 1, "a story can ask who won the last hand");
    press(&mut app, 0, ActivityPress::LEAVE);
    updates(&mut app, 3);
    assert!(app.world().get::<AtActivity>(first).is_none());
    assert!(game(&app).is_none(), "the house does not play on alone");
    assert_eq!(ended(&app, "poker.wet_whistle"), result, "getting up does not change the result");
}

/// The first player loses a game in its first hand, with the second player
/// waiting for the next one if `second` sits. The first still sits there.
fn a_lost_first_hand(app: &mut App, first: Entity, second: Option<Entity>) {
    for _ in 0..40 {
        for body in [first, second.unwrap_or(first)] {
            app.world_mut().entity_mut(body).insert(BodyWallet { balance: PURSE });
        }
        sit(app, first).unwrap();
        until(app, 200, "hand in play", |app| game(app).is_some_and(|game| game.table.hands_dealt() == 1));
        if let Some(second) = second {
            sit(app, second).unwrap();
            assert_eq!(game(app).unwrap().players().count(), 1, "premise: the second player waits for a hand");
        }
        press(app, 0, Ask::Pace(64).press());
        let mut lost = false;
        until(app, 6000, "end of the hand", |app| {
            press(app, 0, Ask::Act(PlayerAction::AllIn).press());
            press(app, 0, Ask::Act(PlayerAction::Call).press());
            let table = &game(app).unwrap().table;
            // A player who wins all the chips of the table also ends its game.
            use ambition_tables::poker::rules::{SessionEnd, TablePhase};
            let over = match table.phase() {
                TablePhase::Over(outcome) => {
                    lost = outcome.end == SessionEnd::HeroesBusted;
                    true
                }
                _ => false,
            };
            over || table.hands_dealt() > 1
        });
        if lost && purse(app, first) <= PURSE {
            return;
        }
        for slot in 0..2 {
            press(app, slot, ActivityPress::LEAVE);
        }
        updates(app, 3);
        assert!(game(app).is_none(), "both players got up");
    }
    panic!("the first player never lost in its first hand");
}

/// Static review 2026-12-24, S15.
#[test]
fn a_player_who_waits_for_a_hand_that_is_not_dealt_gets_up() {
    let (mut app, _, [first, second]) = two_players();
    a_lost_first_hand(&mut app, first, Some(second));
    updates(&mut app, 3);
    assert!(app.world().get::<AtActivity>(second).is_none(), "no table is drawn for the second player, so it cannot press back");
    assert_eq!(purse(&app, second), PURSE, "it paid nothing");
}

/// Static review 2026-12-24, S20.
#[test]
fn a_new_game_gets_the_player_of_the_finished_one_up() {
    let (mut app, _, [first, second]) = two_players();
    a_lost_first_hand(&mut app, first, None);
    // Not paid yet, or paid: the player is paid one time.
    sit(&mut app, second).unwrap();
    updates(&mut app, 3);
    assert!(app.world().get::<AtActivity>(first).is_none(), "the first player sat in a chair of the second's game");
    assert!(app.world().get::<AtActivity>(second).is_some());
    assert_eq!(purse(&app, first), PURSE - 40, "the lost game was paid once");
    assert_eq!(ended(&app, "poker.wet_whistle"), ["lost"]);
    assert_eq!(game(&app).unwrap().players().count(), 1, "one player in the new game");
}

#[test]
fn a_game_of_war_has_a_winner_that_a_story_can_ask_for() {
    let (mut app, _, [first, second]) = two_players();
    let def = app.world().resource::<WarTables>().get("hobford_inn").unwrap().clone();
    for body in [first, second] {
        ambition_tables::war::sit_down(app.world_mut(), body, &def).unwrap();
        app.update();
    }
    until(&mut app, 20_000, "end of the war", |app| {
        press(app, 0, TURN_UP);
        press(app, 1, TURN_UP);
        !ended(app, "war.hobford_inn.winner").is_empty()
    });
    let winner = ended(&app, "war.hobford_inn.winner");
    let result = ended(&app, "war.hobford_inn");
    assert_eq!(result, [if winner == ["player"] { "won" } else { "lost" }]);
    for slot in 0..2 {
        press(&mut app, slot, ActivityPress::LEAVE);
    }
    updates(&mut app, 3);
    assert!(!someone_is_at_war(&app));

    // The inn's people ask these flags after a save and a load.
    use ambition_app::AmbitionSim as _;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    let written = ron::to_string(app.world().resource::<AmbitionGameSave>().data()).unwrap();
    let options = crate::common::fixed_60hz_room_options("hobford_plough").with_save(ron::from_str(&written).unwrap());
    let mut later = ambition_app::Platformer2dSimHarness::new_with_options(options).unwrap();
    later.step_n(crate::common::base(), 5);
    let flags = later.world().resource::<AmbitionGameSave>().data();
    for flag in ["war.hobford_inn.winner.played".to_owned(), format!("war.hobford_inn.winner.{}", winner[0])] {
        assert!(flags.flags().iter().any(|saved| saved.on && saved.id == flag), "{flag} is lost");
    }
}

/// Elias deals Scout in for coins, and Scout plays War at the inn. After a
/// save and a load, the purse and both results are as they were, and Elias
/// and Cricket speak about them.
#[test]
fn a_poker_night_and_a_war_are_remembered_after_a_load() {
    use crate::a_playthrough_of_the_persistent_world::{a_session_loaded_from, the_save_file};
    use crate::alices_reading_reaches_bob::{converse, the_shipped_session};
    use crate::neighbor_prefetch_prepares_rooms::cross;
    const FUNDS: i32 = 2000;
    const ELIAS: &str = "npc_frontier_prospector";
    const CARDS: &str = "Is there a card game in this town?";
    let mut app = the_shipped_session();
    let scout = the_primary(&mut app);
    cross(&mut app, scout, PlayerSlot(0), "frontier_wet_whistle");
    app.world_mut().get_mut::<BodyWallet>(scout).unwrap().balance = FUNDS;
    converse(&mut app, ELIAS, &["Lead?"]);
    let before = converse(&mut app, ELIAS, &[CARDS, "Another time."]);
    assert!(!before.iter().any(|line| line.contains("shark's hat money")), "{before:?}");

    converse(&mut app, ELIAS, &[CARDS, "Deal me in — 40g"]);
    until(&mut app, 60, "seat at the table", |app| game(app).is_some());
    // All in each hand, and a new seat after a loss, until Scout wins.
    let mut paid = 40;
    let mut last = 0;
    until(&mut app, 60_000, "win", |app| {
        if game(app).is_none() {
            sit(app, scout).unwrap();
            paid += 40;
            app.update();
        }
        press(app, 0, Ask::Pace(64).press());
        press(app, 0, Ask::Act(PlayerAction::AllIn).press());
        press(app, 0, Ask::Act(PlayerAction::Call).press());
        let result = ended(app, "poker.wet_whistle");
        if result == ["won"] {
            return true;
        }
        if result == ["lost"] && last != paid {
            last = paid;
            press(app, 0, ActivityPress::LEAVE);
            updates(app, 3);
        }
        false
    });
    press(&mut app, 0, ActivityPress::LEAVE);
    updates(&mut app, 3);
    let coins = purse(&app, scout);
    assert!(coins > FUNDS - paid, "a win pays: {coins} coins after {paid} of buy-ins");

    cross(&mut app, scout, PlayerSlot(0), "hobford_plough");
    converse(&mut app, "npc_hobford_duckworth", &["Is that a deck of cards?", "Deal me in."]);
    until(&mut app, 60, "game of War", |app| someone_is_at_war(app));
    until(&mut app, 20_000, "end of the war", |app| {
        press(app, 0, TURN_UP);
        !ended(app, "war.hobford_inn.winner").is_empty()
    });
    let winner = ended(&app, "war.hobford_inn.winner");
    press(&mut app, 0, ActivityPress::LEAVE);
    updates(&mut app, 3);

    let (root, written) = the_save_file(&mut app);
    drop(app);
    let mut app = a_session_loaded_from(&root, &written);
    let scout = the_primary(&mut app);
    assert_eq!(purse(&app, scout), coins);
    assert_eq!(ended(&app, "poker.wet_whistle"), ["won"]);
    assert_eq!(ended(&app, "war.hobford_inn.winner"), winner);
    cross(&mut app, scout, PlayerSlot(0), "frontier_wet_whistle");
    let after = converse(&mut app, ELIAS, &[CARDS, "Another time."]);
    assert!(after.iter().any(|line| line.contains("shark's hat money")), "{after:?}");
    cross(&mut app, scout, PlayerSlot(0), "hobford_plough");
    let said = converse(&mut app, "npc_hobford_cricket", &["Who won at cards?"]).join("\n");
    let names = match winner[0].as_str() {
        "player" => "You did!",
        "npc_hobford_cricket" => "Me",
        "npc_hobford_duckworth" => "Duckworth",
        _ => "Sir Cumference",
    };
    assert!(said.contains(names), "{winner:?} won, and Cricket says: {said}");
}

#[test]
fn each_player_at_a_war_table_has_a_table_and_turns_its_own_card() {
    let (mut app, pads, bodies) = two_players();
    let def = app.world().resource::<WarTables>().get("hobford_inn").unwrap().clone();
    for body in bodies {
        ambition_tables::war::sit_down(app.world_mut(), body, &def).unwrap();
    }
    updates(&mut app, 10);
    let drawn = |app: &mut App| {
        let world = app.world_mut();
        world.query::<&ambition_cards::TableViewer>().iter(world).filter_map(|viewer| viewer.seat).count()
    };
    assert_eq!(drawn(&mut app), 2);
    let battles = |app: &App| games_everywhere::<WarGames>(app.world())[0].0["hobford_inn"].war.battles();
    tap(&mut app, pads[0], GamepadButton::South);
    updates(&mut app, 10);
    assert_eq!(battles(&app), 0, "the battle waits for the second player");
    tap(&mut app, pads[1], GamepadButton::South);
    updates(&mut app, 10);
    assert_eq!(battles(&app), 1);
    tap(&mut app, pads[1], GamepadButton::East);
    assert_eq!(drawn(&mut app), 2, "the first press asks only");
    tap(&mut app, pads[1], GamepadButton::East);
    updates(&mut app, 10);
    assert_eq!(drawn(&mut app), 1, "one player got up");
    assert!(app.world().get::<AtActivity>(bodies[0]).is_some());
    assert!(app.world().get::<AtActivity>(bodies[1]).is_none());
    until(&mut app, 600, "next deal", |app| {
        games_everywhere::<WarGames>(app.world())[0].0["hobford_inn"].waits_for(0)
    });
    updates(&mut app, 2);
    tap(&mut app, pads[0], GamepadButton::South);
    updates(&mut app, 10);
    assert_eq!(battles(&app), 2, "the house plays the other pile");
    let before = x(&app, bodies[1]);
    pad_left_stick_x(&mut app, pads[1], 1.0);
    updates(&mut app, 40);
    assert!((x(&app, bodies[1]) - before).abs() > 20.0, "the player who left can walk");
}

/// What two peers do at a table, and what Alice's peer holds after.
fn at_a_table_of_two_peers(
    alices: fn(i32) -> ControlFrame,
    bobs: fn(i32) -> ControlFrame,
    prepare: fn(&mut ambition_app::Platformer2dSimHarness),
) -> ambition_app::Platformer2dSimHarness {
    use crate::two_peers::{two_prepared_peers, Poison};
    let (mut outcome, alice) = two_prepared_peers(crate::two_players_two_live_rooms::ROOM, alices, bobs, Poison::None, 300, prepare);
    assert!(outcome.rollbacks > 0, "control: no peer rolled back, so no press was predicted wrong");
    // Each peer draws the table of its own player, so the two draw different
    // cards in different places. Where a body is, is a row of its own.
    for drawn in ["transform::Transform", "global_transform::GlobalTransform"] {
        outcome.differing.retain(|row, _| !row.ends_with(drawn));
    }
    assert_eq!((outcome.healths, outcome.differing), ((Ok(()), Ok(())), Default::default()));
    alice
}

/// The two driven bodies of a peer's world, at rest, by their slot.
fn the_players(sim: &mut ambition_app::Platformer2dSimHarness) -> [Entity; 2] {
    use ambition_platformer2d::characters::control::DrivingParticipant;
    sim.step_n(crate::common::base(), 60);
    let world = sim.world_mut();
    let mut bodies: Vec<_> = world.query::<(Entity, &DrivingParticipant)>().iter(world).map(|(body, driver)| (driver.0 .0, body)).collect();
    bodies.sort();
    [bodies[0].1, bodies[1].1]
}

fn pressing(press: ActivityPress, now: bool) -> ControlFrame {
    ControlFrame { activity: if now { press } else { ActivityPress::default() }, ..Default::default() }
}

/// Two peers play a hand of poker, and agree on every row at every confirmed
/// frame.
#[test]
fn two_peers_finish_a_hand_of_poker() {
    static SCRIPT: fn(i32, i32) -> ControlFrame = |frame, period| {
        let ask = if frame % (2 * period) < period { PlayerAction::Call } else { PlayerAction::Check };
        pressing(Ask::Act(ask).press(), frame % period == 0)
    };
    let alice = at_a_table_of_two_peers(
        |frame| SCRIPT(frame, 5),
        |frame| SCRIPT(frame, 7),
        |sim| {
            let bodies = the_players(sim);
            let def = sim.world().resource::<PokerTables>().get("wet_whistle_friendly").unwrap().clone();
            for body in bodies {
                ambition_tables::poker::sit_down(sim.world_mut(), body, &def).unwrap();
            }
            let world = sim.world_mut();
            let mut games = world.query::<&mut PokerGames>().single_mut(world).unwrap();
            std::sync::Arc::make_mut(games.0.get_mut("wet_whistle_friendly").unwrap()).pace = 64;
        },
    );
    let table = games_everywhere::<PokerGames>(alice.world())[0].0.get("wet_whistle_friendly").expect("both players still sit");
    assert!(table.table.hands_dealt() >= 2, "a hand is over: {}", table.table.hands_dealt());
    assert_eq!(table.players().count(), 2, "the second player was dealt in");
}

/// Two peers turn their cards up in a game of War, and agree in the same way.
#[test]
fn two_peers_fight_a_war() {
    let alice = at_a_table_of_two_peers(
        |frame| pressing(TURN_UP, frame % 17 == 0),
        |frame| pressing(TURN_UP, frame % 23 == 0),
        |sim| {
            let def = sim.world().resource::<WarTables>().get("hobford_inn").unwrap().clone();
            for body in the_players(sim) {
                ambition_tables::war::sit_down(sim.world_mut(), body, &def).unwrap();
            }
        },
    );
    let game = &games_everywhere::<WarGames>(alice.world())[0].0["hobford_inn"];
    assert!(game.war.battles() >= 2, "{} battles", game.war.battles());
}

/// What a simple player in `seat` asks: draw, throw the dearest card that can
/// go, and lay down when that is allowed.
pub(crate) fn a_turn_of_rummy(game: &Rummy, seat: usize) -> Option<RummyAsk> {
    use ambition_tables::rummy::points;
    match game.phase() {
        Phase::Shown { .. } => Some(RummyAsk::GoOn),
        Phase::Draw { player } if player == seat => Some(RummyAsk::Move(RummyMove::DrawStock)),
        Phase::Throw { player, .. } if player == seat => {
            let mut hand = game.hand(seat).to_vec();
            hand.sort_by_key(|card| std::cmp::Reverse(points(*card)));
            let least = hand.iter().copied().min_by_key(|card| game.after_throwing(seat, *card))?;
            Some(RummyAsk::Move(RummyMove::Throw { card: least, lay_down: game.can_lay_down(seat, least) }))
        }
        _ => None,
    }
}

fn rummy(app: &App) -> Option<std::sync::Arc<ambition_tables::rummy::RummyGame>> {
    games_everywhere::<RummyGames>(app.world()).into_iter().find_map(|games| games.0.get("wet_whistle")).cloned()
}

/// Elias sits Scout down with Fia, Galwah and the Card Shark. The game goes
/// to its end, the story has the result, and Elias knows it.
#[test]
fn scout_plays_rummy_at_the_wet_whistle_and_elias_knows_who_won() {
    use crate::alices_reading_reaches_bob::{converse, the_shipped_session};
    use crate::neighbor_prefetch_prepares_rooms::cross;
    const ELIAS: &str = "npc_frontier_prospector";
    const CARDS: &str = "Is there a card game in this town?";
    const SLOWER: &str = "Do they play anything slower?";
    let mut app = the_shipped_session();
    let scout = the_primary(&mut app);
    cross(&mut app, scout, PlayerSlot(0), "frontier_wet_whistle");
    converse(&mut app, ELIAS, &["Lead?"]);
    converse(&mut app, ELIAS, &[CARDS, SLOWER, "Deal me in."]);
    until(&mut app, 60, "seat at the table", |app| rummy(app).is_some());
    let characters: Vec<String> = rummy(&app).unwrap().chairs.iter().map(|chair| chair.character.clone()).collect();
    assert_eq!(characters[1..], ["npc_fia", "npc_galwah", "card_shark"]);
    updates(&mut app, 10);
    assert!(app.world().resource::<ambition_cards::in_world::WatchedTable>().is_open(), "the table is drawn");

    let mut serial = None;
    until(&mut app, 120_000, "end of the game", |app| {
        let game = rummy(app).expect("Scout still sits");
        let now = game.shown.last().map(|shown| shown.serial);
        if serial != now {
            if let Some(ask) = a_turn_of_rummy(&game.rummy, 0) {
                press(app, 0, ask.press());
                serial = now;
            }
        }
        !ended(app, "rummy.wet_whistle.winner").is_empty()
    });
    let winner = ended(&app, "rummy.wet_whistle.winner");
    assert_eq!(ended(&app, "rummy.wet_whistle"), [if winner == ["player"] { "won" } else { "lost" }]);
    press(&mut app, 0, ActivityPress::LEAVE);
    updates(&mut app, 3);
    assert!(rummy(&app).is_none() && app.world().get::<AtActivity>(scout).is_none());
    let said = converse(&mut app, ELIAS, &[CARDS, SLOWER, "Maybe later."]).join("\n");
    let words = if winner == ["player"] { "underlined it" } else { "your score sheet" };
    assert!(said.contains(words), "{winner:?} won, and Elias says: {said}");
}

/// Two peers draw and throw at one table, and agree on every row.
#[test]
fn two_peers_play_rummy() {
    // Each press is right at some ticks and refused at the others.
    static SCRIPT: fn(i32) -> ControlFrame = |frame| {
        let ask = match frame % 3 {
            0 => RummyAsk::Move(RummyMove::DrawStock),
            _ => RummyAsk::Move(RummyMove::Throw { card: ambition_tables::rummy::Card::from_index((frame / 3 % 52) as u8).unwrap(), lay_down: false }),
        };
        pressing(ask.press(), true)
    };
    let alice = at_a_table_of_two_peers(
        |frame| SCRIPT(frame),
        |frame| SCRIPT(frame + 1),
        |sim| {
            let def = sim.world().resource::<RummyTables>().get("wet_whistle").unwrap().clone();
            for body in the_players(sim) {
                ambition_tables::rummy::sit_down(sim.world_mut(), body, &def).unwrap();
            }
        },
    );
    let games = games_everywhere::<RummyGames>(alice.world());
    let game = &games[0].0["wet_whistle"];
    assert!(game.shown.last().unwrap().serial >= 2, "a player drew and threw");
    assert_eq!((0..4).filter(|seat| game.is_player(*seat)).count(), 2);
}

/// The capture has the cameras of the activities too.
pub(crate) fn photograph_the_activities(
    mut commands: Commands,
    target: Option<Res<ambition_platformer2d::render::capture::CaptureTarget>>,
    mut cameras: Query<(Entity, &Camera, &bevy::camera::RenderTarget, &mut Projection)>,
) {
    use ambition_platformer2d::platformer::camera_layers::{ACTIVITY_CAMERA_ORDER, ACTIVITY_VIEWS};
    let Some(target) = target else { return };
    let band = ACTIVITY_CAMERA_ORDER..ACTIVITY_CAMERA_ORDER + 2 * ACTIVITY_VIEWS as isize;
    for (camera, settings, at, mut projection) in &mut cameras {
        if !band.contains(&settings.order) {
            continue;
        }
        if matches!(at, bevy::camera::RenderTarget::Image(_)) {
            // A camera measures a new target when its projection changes.
            if settings.physical_target_size().is_none() {
                projection.set_changed();
            }
        } else {
            commands.entity(camera).insert((bevy::camera::RenderTarget::Image(target.image.clone().into()), Msaa::Off));
        }
    }
}

#[test]
#[ignore = "needs a wgpu adapter; captures a poker table beside the world, and two War tables"]
fn the_tables_are_drawn_in_their_players_views() {
    use crate::local_play_modes::{capture_frame, gpu_app, split_session};
    for (name, war) in [("ambition-poker-beside-the-world.png", false), ("ambition-two-war-tables.png", true)] {
        let mut host = gpu_app(name);
        host.add_systems(PostUpdate, photograph_the_activities);
        let (mut app, _) = split_session(host);
        updates(&mut app, 20);
        let bodies = [the_primary(&mut app), seat_one_bodies(&mut app)[0]];
        if war {
            let def = app.world().resource::<WarTables>().get("hobford_inn").unwrap().clone();
            for body in bodies {
                ambition_tables::war::sit_down(app.world_mut(), body, &def).unwrap();
            }
            updates(&mut app, 20);
            press(&mut app, 0, TURN_UP);
            press(&mut app, 1, TURN_UP);
            updates(&mut app, 50);
        } else {
            app.world_mut().entity_mut(bodies[0]).insert(BodyWallet { balance: PURSE });
            sit(&mut app, bodies[0]).unwrap();
            updates(&mut app, 400);
            assert!(app.world().resource::<ambition_cards::in_world::WatchedTable>().is_open());
        }
        capture_frame(&mut app);
    }
}
