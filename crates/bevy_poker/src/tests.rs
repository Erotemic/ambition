//! The presentation cannot change the game.

use std::time::Duration;

use bevy::input::mouse::MouseWheel;
use bevy::time::TimeUpdateStrategy;
use bevy_poker_core::{Personality, PokerEvent, Stakes};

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
