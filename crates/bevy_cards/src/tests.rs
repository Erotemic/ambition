//! The presentation cannot change the game.

use std::time::Duration;

use bevy::input::mouse::MouseWheel;
use bevy::time::TimeUpdateStrategy;
use bevy_poker_core::{ActionKind, Personality, PlayerAction, PokerEvent, Stakes};

use crate::*;

fn table_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_message::<MouseWheel>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(33)))
        .add_plugins(CardTablePlugin);
    app
}

/// Each viewer's view, by its seat.
fn views(app: &mut App) -> Vec<TableView> {
    let mut query = app.world_mut().query::<(&TableViewer, &TableView)>();
    let mut views: Vec<(Option<usize>, TableView)> = query.iter(app.world()).map(|(viewer, view)| (viewer.seat, view.clone())).collect();
    views.sort_by_key(|(seat, _)| *seat);
    views.into_iter().map(|(_, view)| view).collect()
}

fn spec(seed: u64) -> CardSessionSpec {
    let seats = vec![
        SeatSpec::computer("Ann", 600, Personality::aggressive()),
        SeatSpec::computer("Bo", 600, Personality::conservative()),
        SeatSpec::computer("Cy", 600, Personality::analytical()),
    ];
    let mut spec = CardSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, seed);
    spec.limits.max_hands = Some(5);
    spec
}

/// Play a whole session, presenting it as `mode` asks, and return its log.
fn play(seed: u64, mode: &str) -> Vec<PokerEvent> {
    let mut app = table_app();
    let mut s = spec(seed);
    if mode == "fast" {
        s.speed = 16.0;
    }
    app.world_mut().write_message(StartCardSession(s));
    for frame in 0..40_000 {
        if mode == "skip" {
            app.world_mut().write_message(TableCommand::Skip);
        }
        let over = views(&mut app).iter().any(|v| v.session_over.is_some());
        let idle = app.world().resource::<Director>().idle();
        if over && idle {
            app.world_mut().write_message(TableCommand::Close);
        }
        app.update();
        let finished: Vec<CardSessionFinished> =
            app.world_mut().resource_mut::<Messages<CardSessionFinished>>().drain().collect();
        if let Some(done) = finished.into_iter().next() {
            assert!(done.outcome.is_some(), "{mode}: closed before the end");
            return done.log;
        }
        assert!(frame < 39_999, "{mode}: the session never finished");
    }
    unreachable!()
}

#[test]
fn speed_and_skipping_do_not_change_the_game() {
    let normal = play(42, "normal");
    let fast = play(42, "fast");
    let skipped = play(42, "skip");
    assert!(normal.iter().filter(|e| matches!(e, PokerEvent::HandStarted { .. })).count() >= 2);
    assert_eq!(normal, fast, "16x presentation changed the game");
    assert_eq!(normal, skipped, "skipping changed the game");
}

/// Two human seats and two computer players, each human with its own
/// viewer. Each human seat acts only at its turn as presented: an action
/// from the other human, or from the right seat before its turn is shown,
/// does not reach the table. The humans here never fold, so a fold by a
/// human seat in the log is a command that got through. Presented at 1x, at
/// 16x and skipped, the session is the same, and so is each viewer's view
/// at its end; no view ever holds another seat's cards before the showdown.
#[test]
fn two_human_seats_answer_their_own_turns_and_finish_a_session() {
    fn play_two(mode: &str) -> (Vec<PokerEvent>, Vec<TableView>) {
        const HUMANS: [usize; 2] = [0, 2];
        let mut app = table_app();
        let seats = vec![
            SeatSpec::human("Ann", 600),
            SeatSpec::computer("Bo", 600, Personality::aggressive()),
            SeatSpec::human("Cy", 600),
            SeatSpec::computer("Di", 600, Personality::loose()),
        ];
        let mut spec = CardSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, 11);
        spec.limits.max_hands = Some(6);
        spec.speed = if mode == "fast" { 16.0 } else { 1.0 };
        assert_eq!(spec.viewers.iter().map(|v| v.seat).collect::<Vec<_>>(), vec![Some(0), Some(2)]);
        for viewer in &mut spec.viewers {
            viewer.input = crate::input::TableInputSource::off();
        }
        app.world_mut().write_message(StartCardSession(spec));
        let (mut turns, mut early, mut last_views) = ([0; 2], 0, Vec::new());
        for frame in 0..60_000 {
            for view in views(&mut app) {
                for (seat, s) in view.seats.iter().enumerate() {
                    let faces = s.cards.is_some_and(|c| c.iter().any(Option::is_some));
                    assert!(!faces || Some(seat) == view.hero || s.revealed.is_some(), "{mode}: seat {:?} sees seat {seat}'s cards", view.hero);
                }
            }
            if mode == "skip" {
                app.world_mut().write_message(TableCommand::Skip);
            }
            let world = app.world();
            let waiting = world.resource::<Director>().turn;
            if let Some(session) = world.get_resource::<CardSession>() {
                let to_act = session.table.to_act().filter(|s| HUMANS.contains(s));
                if let (Some(seat), Some(legal)) = (to_act, session.table.legal_actions()) {
                    let other = HUMANS.into_iter().find(|&h| h != seat).unwrap();
                    let mut orders = vec![TableCommand::Act { seat: other, action: PlayerAction::Fold }];
                    if waiting == Some(seat) {
                        turns[HUMANS.iter().position(|&h| h == seat).unwrap()] += 1;
                        // Ann checks or calls; Cy bets the least when it may.
                        let action = match legal.raise {
                            Some(r) if seat == 2 && legal.can_check => PlayerAction::RaiseTo(r.min_to),
                            _ if legal.can_check => PlayerAction::Check,
                            _ => PlayerAction::Call,
                        };
                        orders.push(TableCommand::Act { seat, action });
                    } else {
                        // Its turn is not shown yet.
                        early += 1;
                        orders.push(TableCommand::Act { seat, action: PlayerAction::Fold });
                    }
                    for order in orders {
                        app.world_mut().write_message(order);
                    }
                }
            }
            let now = views(&mut app);
            if now.iter().any(|v| v.session_over.is_some()) && app.world().resource::<Director>().idle() {
                last_views = now;
                app.world_mut().write_message(TableCommand::Close);
            }
            app.update();
            let finished: Vec<CardSessionFinished> =
                app.world_mut().resource_mut::<Messages<CardSessionFinished>>().drain().collect();
            if let Some(done) = finished.into_iter().next() {
                let outcome = done.outcome.expect("closed before the end");
                assert_eq!(done.heroes, HUMANS.to_vec());
                assert_eq!(outcome.stacks.iter().sum::<u32>(), 2400, "{mode}: chips were made or lost");
                assert!(turns.iter().all(|&n| n > 0), "{mode}: a human seat never had a turn: {turns:?}");
                assert!(mode == "skip" || early > 0, "{mode}: no command came before its turn was shown");
                let human_fold = done.log.iter().find(|e| matches!(e, PokerEvent::Acted { seat: 0 | 2, kind: ActionKind::Fold, .. }));
                assert!(human_fold.is_none(), "{mode}: an action that was not the seat's to give reached the table: {human_fold:?}");
                return (done.log, last_views);
            }
            assert!(frame < 59_999, "{mode}: the session never finished");
        }
        unreachable!()
    }
    let (normal, normal_views) = play_two("normal");
    assert!(normal.iter().filter(|e| matches!(e, PokerEvent::HandStarted { .. })).count() >= 2);
    assert_eq!(normal_views.len(), 2);
    for mode in ["fast", "skip"] {
        let (log, views) = play_two(mode);
        assert_eq!(normal, log, "{mode} presentation changed the game");
        assert_eq!(normal_views, views, "{mode} presentation changed what a viewer was shown");
    }
}

/// The reader reads only while its host lets it. A key held when reading
/// resumes (the key that closed a menu) is not a press, and a hold carried
/// over does not stake the stack; a fresh press and a fresh hold do.
#[test]
fn a_press_from_before_reading_resumes_does_not_reach_the_table() {
    use crate::input::{Binding, TableBindings, Press};
    use crate::ui::Control;

    let mut app = table_app();
    // As the input plugin does each frame: a press is "just pressed" only in
    // the frame it arrives.
    app.add_systems(PreUpdate, |mut keys: ResMut<ButtonInput<KeyCode>>| keys.clear());
    let seats = vec![
        SeatSpec::human("You", 600),
        SeatSpec::computer("Bo", 600, Personality::conservative()),
        SeatSpec::computer("Cy", 600, Personality::conservative()),
    ];
    app.world_mut().write_message(StartCardSession(CardSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, 7)));
    // All in on a held A, for the test; F folds as always.
    let mut bindings = TableBindings::default();
    bindings.0.retain(|b| b.press != Press::Key(KeyCode::KeyA));
    bindings.0.push(Binding { press: Press::Key(KeyCode::KeyA), controls: vec![Control::AllIn], hold: true });
    app.insert_resource(bindings);
    let my_turn = |app: &mut App| views(app).first().is_some_and(|view| view.hero_turn.is_some());
    let reading = |app: &mut App, on: bool| {
        let mut sources = app.world_mut().query::<&mut TableInputSource>();
        for mut source in sources.iter_mut(app.world_mut()) {
            source.reading = on;
        }
    };
    for _ in 0..4000 {
        if my_turn(&mut app) {
            break;
        }
        app.world_mut().write_message(TableCommand::Skip);
        app.update();
    }
    assert!(my_turn(&mut app), "the player never got a turn");
    let hand = views(&mut app)[0].hand;
    let keys = |app: &mut App, f: &dyn Fn(&mut ButtonInput<KeyCode>)| f(&mut app.world_mut().resource_mut::<ButtonInput<KeyCode>>());
    let frames = |app: &mut App, n: usize| (0..n).for_each(|_| app.update());

    reading(&mut app, false);
    keys(&mut app, &|k| {
        k.press(KeyCode::KeyF);
        k.press(KeyCode::KeyA);
    });
    frames(&mut app, 40);
    assert!(my_turn(&mut app), "a press reached the table while it was not reading");

    reading(&mut app, true);
    frames(&mut app, 40);
    assert!(my_turn(&mut app), "a key held from before reading resumed acted at the table");

    keys(&mut app, &|k| {
        k.release(KeyCode::KeyF);
        k.release(KeyCode::KeyA);
    });
    frames(&mut app, 2);
    keys(&mut app, &|k| k.press(KeyCode::KeyA));
    frames(&mut app, 40);
    let view = &views(&mut app)[0];
    assert!(view.hand != hand || view.seats[0].all_in, "a fresh hold did not go all in");
}

/// In a view that holds its cards to peek, the player's own cards rest face
/// down, show while the control is held, and go down again. The other view
/// never has them.
#[test]
fn a_player_holds_a_key_to_see_its_own_cards() {
    use crate::scene::{CardSlot, TableCard};
    let mut app = table_app();
    let seats = vec![SeatSpec::human("Ann", 600), SeatSpec::human("Bo", 600)];
    let mut spec = CardSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, 11);
    for viewer in &mut spec.viewers {
        viewer.hold_to_peek = true;
    }
    spec.viewers[1].input = TableInputSource::off();
    app.world_mut().write_message(StartCardSession(spec));
    // Whether each viewer's own two cards are up, and whether it has a face
    // for a card of the other seat.
    let hands = |app: &mut App| {
        let world = app.world_mut();
        let viewers: Vec<_> = world.query::<(Entity, &TableViewer)>().iter(world).map(|(entity, viewer)| (entity, viewer.seat.unwrap())).collect();
        let mut up = [0; 2];
        for (card, in_view) in world.query::<(&TableCard, &InView)>().iter(world) {
            let CardSlot::Hole { seat, .. } = card.slot else { continue };
            let viewer = viewers.iter().find(|(entity, _)| *entity == in_view.0).unwrap().1;
            assert!(viewer == seat || card.face.is_none(), "seat {viewer} has a card of seat {seat}");
            up[viewer] += usize::from(card.face_up);
        }
        up
    };
    for _ in 0..200 {
        app.update();
        assert_eq!(hands(&mut app), [0, 0]);
    }
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyP);
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(hands(&mut app), [2, 0]);
    let peeks: Vec<_> = app.world_mut().resource_mut::<Messages<TablePeek>>().drain().collect();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyP);
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(hands(&mut app), [0, 0]);
    assert!(peeks.is_empty() || peeks == [TablePeek { seat: 0, started: true }]);
}

/// A host's game of piles: cards are laid in front of their seats, and the
/// winner's pile takes them all.
#[test]
fn a_game_of_piles_plays_on_the_table() {
    use crate::scene::{CardSlot, TableCard};
    use crate::view::PileBeat;
    use bevy_poker_core::cards::full_deck;
    let mut app = table_app();
    let seats = vec![SeatSpec::human("Scout", 26), SeatSpec::human("Fia", 26)];
    let mut spec = CardSessionSpec::piles(seats, "Turn up", 3);
    spec.viewers.truncate(1);
    app.world_mut().write_message(StartCardSession(spec));
    app.update();
    let deck = full_deck();
    let play = |app: &mut App, beats: Vec<PileBeat>| {
        app.world_mut().resource_mut::<Director>().queue.extend(beats.into_iter().map(Beat::Pile));
        for _ in 0..200 {
            app.update();
        }
    };
    let laid = |app: &mut App| {
        let world = app.world_mut();
        let mut laid: Vec<_> = world.query::<&TableCard>().iter(world).map(|card| (card.slot, card.face_up)).collect();
        laid.sort_by_key(|(slot, _)| format!("{slot:?}"));
        laid
    };
    let at = |seat, index| CardSlot::Laid { seat, index };
    play(&mut app, vec![
        PileBeat::Round,
        PileBeat::TurnedUp { seat: 0, card: deck[3] },
        PileBeat::TurnedUp { seat: 1, card: deck[16] },
        PileBeat::LaidDown { seat: 0, count: 2 },
    ]);
    assert_eq!(laid(&mut app), [(at(0, 0), true), (at(0, 1), false), (at(0, 2), false), (at(1, 0), true)]);
    play(&mut app, vec![PileBeat::Took { seat: 1, cards: 4 }, PileBeat::Waits { seats: vec![0] }]);
    assert!(laid(&mut app).is_empty(), "the winner has them");
    let world = app.world_mut();
    let view = world.query::<&TableView>().single(world).unwrap();
    assert_eq!([view.seats[0].stack, view.seats[1].stack], [23, 29]);
    assert!(view.hero_turns_up);
    // A slow frame can present a whole battle at once.
    play(&mut app, vec![
        PileBeat::Round,
        PileBeat::TurnedUp { seat: 0, card: deck[3] },
        PileBeat::TurnedUp { seat: 1, card: deck[17] },
        PileBeat::Took { seat: 1, cards: 2 },
    ]);
    assert!(laid(&mut app).is_empty(), "no card stays on the table");
}

#[test]
fn leaving_a_live_table_needs_a_second_press() {
    use crate::ui::{BetSize, Control, LeaveAsked};
    let mut ask = LeaveAsked::default();
    let mut bet = BetSize::default();
    let mut spec = spec(0);
    spec.followed = true;
    let mut view = TableView::default();
    view.hero = Some(1);
    let mut press = |control, view: &TableView, now| ask.press(control, view, &mut bet, &spec, 1.0, now);
    assert!(press(Control::Leave, &view, 0.0).is_none());
    assert!(press(Control::Leave, &view, 3.1).is_none());
    assert!(matches!(press(Control::Leave, &view, 4.0), Some(TableCommand::Leave { seat: 1 })));
    assert!(press(Control::Leave, &view, 5.0).is_none());
    press(Control::Menu, &view, 5.1);
    assert!(press(Control::Leave, &view, 5.2).is_none());
    view.session_over = Some(bevy_poker_core::SessionOutcome {
        end: bevy_poker_core::SessionEnd::HandLimit, hands_played: 1, stacks: vec![], eliminated: vec![],
    });
    assert!(matches!(press(Control::Leave, &view, 10.0), Some(TableCommand::Leave { seat: 1 })));
}
