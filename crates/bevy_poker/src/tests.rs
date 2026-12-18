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
        .add_plugins(PokerPlugin);
    app
}

fn spec(seed: u64) -> PokerSessionSpec {
    let seats = vec![
        SeatSpec::computer("Ann", 600, Personality::aggressive()),
        SeatSpec::computer("Bo", 600, Personality::conservative()),
        SeatSpec::computer("Cy", 600, Personality::analytical()),
    ];
    let mut spec = PokerSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, seed);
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
    app.world_mut().write_message(StartPokerSession(s));
    for frame in 0..40_000 {
        if mode == "skip" {
            app.world_mut().write_message(PokerCommand::Skip);
        }
        let over = app.world().get_resource::<TableView>().is_some_and(|v| v.session_over.is_some());
        let idle = app.world().resource::<Director>().idle();
        if over && idle {
            app.world_mut().write_message(PokerCommand::Close);
        }
        app.update();
        let finished: Vec<PokerSessionFinished> =
            app.world_mut().resource_mut::<Messages<PokerSessionFinished>>().drain().collect();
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

/// Two human seats and two computer players. Each human seat acts only at
/// its turn as presented: an action from the other human, or from the right
/// seat before its turn is shown, does not reach the table. The humans here
/// never fold, so a fold by a human seat in the log is a command that got
/// through. Presented at 1x, at 16x and skipped, the session is the same.
#[test]
fn two_human_seats_answer_their_own_turns_and_finish_a_session() {
    fn play_two(mode: &str) -> Vec<PokerEvent> {
        const HUMANS: [usize; 2] = [0, 2];
        let mut app = table_app();
        let seats = vec![
            SeatSpec::human("Ann", 600),
            SeatSpec::computer("Bo", 600, Personality::aggressive()),
            SeatSpec::human("Cy", 600),
            SeatSpec::computer("Di", 600, Personality::loose()),
        ];
        let mut spec = PokerSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, 11);
        spec.limits.max_hands = Some(6);
        spec.speed = if mode == "fast" { 16.0 } else { 1.0 };
        app.insert_resource(crate::input::PokerInputSource::off());
        app.world_mut().write_message(StartPokerSession(spec));
        let (mut turns, mut early) = ([0; 2], 0);
        for frame in 0..60_000 {
            if mode == "skip" {
                app.world_mut().write_message(PokerCommand::Skip);
            }
            let world = app.world();
            let waiting = world.resource::<Director>().turn;
            if let Some(session) = world.get_resource::<PokerSession>() {
                let to_act = session.table.to_act().filter(|s| HUMANS.contains(s));
                if let (Some(seat), Some(legal)) = (to_act, session.table.legal_actions()) {
                    let other = HUMANS.into_iter().find(|&h| h != seat).unwrap();
                    let mut orders = vec![PokerCommand::Act { seat: other, action: PlayerAction::Fold }];
                    if waiting == Some(seat) {
                        turns[HUMANS.iter().position(|&h| h == seat).unwrap()] += 1;
                        // Ann checks or calls; Cy bets the least when it may.
                        let action = match legal.raise {
                            Some(r) if seat == 2 && legal.can_check => PlayerAction::RaiseTo(r.min_to),
                            _ if legal.can_check => PlayerAction::Check,
                            _ => PlayerAction::Call,
                        };
                        orders.push(PokerCommand::Act { seat, action });
                    } else {
                        // Its turn is not shown yet.
                        early += 1;
                        orders.push(PokerCommand::Act { seat, action: PlayerAction::Fold });
                    }
                    for order in orders {
                        app.world_mut().write_message(order);
                    }
                }
            }
            let over = app.world().get_resource::<TableView>().is_some_and(|v| v.session_over.is_some());
            if over && app.world().resource::<Director>().idle() {
                app.world_mut().write_message(PokerCommand::Close);
            }
            app.update();
            let finished: Vec<PokerSessionFinished> =
                app.world_mut().resource_mut::<Messages<PokerSessionFinished>>().drain().collect();
            if let Some(done) = finished.into_iter().next() {
                let outcome = done.outcome.expect("closed before the end");
                assert_eq!(done.heroes, HUMANS.to_vec());
                assert_eq!(outcome.stacks.iter().sum::<u32>(), 2400, "{mode}: chips were made or lost");
                assert!(turns.iter().all(|&n| n > 0), "{mode}: a human seat never had a turn: {turns:?}");
                assert!(mode == "skip" || early > 0, "{mode}: no command came before its turn was shown");
                let human_fold = done.log.iter().find(|e| matches!(e, PokerEvent::Acted { seat: 0 | 2, kind: ActionKind::Fold, .. }));
                assert!(human_fold.is_none(), "{mode}: an action that was not the seat's to give reached the table: {human_fold:?}");
                return done.log;
            }
            assert!(frame < 59_999, "{mode}: the session never finished");
        }
        unreachable!()
    }
    let normal = play_two("normal");
    assert!(normal.iter().filter(|e| matches!(e, PokerEvent::HandStarted { .. })).count() >= 2);
    assert_eq!(normal, play_two("fast"), "16x presentation changed the game");
    assert_eq!(normal, play_two("skip"), "skipping changed the game");
}

/// The reader reads only while its host lets it. A key held when reading
/// resumes (the key that closed a menu) is not a press, and a hold carried
/// over does not stake the stack; a fresh press and a fresh hold do.
#[test]
fn a_press_from_before_reading_resumes_does_not_reach_the_table() {
    use crate::input::{Binding, PokerBindings, PokerInputSource, Press};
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
    app.world_mut().write_message(StartPokerSession(PokerSessionSpec::new(seats, Stakes { small_blind: 10, big_blind: 20 }, 7)));
    // All in on a held A, for the test; F folds as always.
    let mut bindings = PokerBindings::default();
    bindings.0.retain(|b| b.press != Press::Key(KeyCode::KeyA));
    bindings.0.push(Binding { press: Press::Key(KeyCode::KeyA), controls: vec![Control::AllIn], hold: true });
    app.insert_resource(bindings);
    let my_turn = |app: &App| app.world().resource::<TableView>().hero_turn.is_some();
    for _ in 0..4000 {
        if my_turn(&app) {
            break;
        }
        app.world_mut().write_message(PokerCommand::Skip);
        app.update();
    }
    assert!(my_turn(&app), "the player never got a turn");
    let hand = app.world().resource::<TableView>().hand;
    let keys = |app: &mut App, f: &dyn Fn(&mut ButtonInput<KeyCode>)| f(&mut app.world_mut().resource_mut::<ButtonInput<KeyCode>>());
    let frames = |app: &mut App, n: usize| (0..n).for_each(|_| app.update());

    app.world_mut().resource_mut::<PokerInputSource>().reading = false;
    keys(&mut app, &|k| {
        k.press(KeyCode::KeyF);
        k.press(KeyCode::KeyA);
    });
    frames(&mut app, 40);
    assert!(my_turn(&app), "a press reached the table while it was not reading");

    app.world_mut().resource_mut::<PokerInputSource>().reading = true;
    frames(&mut app, 40);
    assert!(my_turn(&app), "a key held from before reading resumed acted at the table");

    keys(&mut app, &|k| {
        k.release(KeyCode::KeyF);
        k.release(KeyCode::KeyA);
    });
    frames(&mut app, 2);
    keys(&mut app, &|k| k.press(KeyCode::KeyA));
    frames(&mut app, 40);
    let view = app.world().resource::<TableView>();
    assert!(view.hand != hand || view.seats[0].all_in, "a fresh hold did not go all in");
}
