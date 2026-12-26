//! A developer moves the game's day clock forward. A rewind across that tick
//! keeps the jump and makes it once, and the keys work under the pause menu.

use ambition_platformer2d::platformer::host_intents::write_host_intent;
use ambition_platformer2d::time::{ClockAdvanceRequest, DayClock, DayCycle, DayPhase};
use ambition_sim_harness::{AgentAction, Platformer2dSimHarness, TimestepMode};

/// Hours since the start of day 1.
fn hours(sim: &Platformer2dSimHarness) -> f32 {
    let (clock, cycle) = (sim.world().resource::<DayClock>(), sim.world().resource::<DayCycle>());
    (clock.day - 1) as f32 * 24.0 + clock.hour(cycle)
}

#[test]
fn a_developers_jump_of_the_day_clock_survives_the_rewind_and_is_made_once() {
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_sync_test_rollback_settings(4, 10),
        |app, options| ambition_app::rl_sim::ambition_sim_composition(app, options),
    )
    .expect("the sync-test sandbox builds");
    crate::common::hand_the_timeline_to_the_local_maintainer(&mut sim);
    sim.step_n(AgentAction::default(), 40);

    let before = hours(&sim);
    write_host_intent(sim.world_mut(), ClockAdvanceRequest::Hours(1));
    sim.step_n(AgentAction::default(), 60);
    let passed = hours(&sim) - before;
    assert!((passed - 1.0).abs() < 0.1, "one hour was asked for; {passed} passed");

    // Four phases bring the same phase of the next day.
    let phase = |sim: &Platformer2dSimHarness| {
        sim.world().resource::<DayClock>().phase(sim.world().resource::<DayCycle>())
    };
    let (day, first) = (sim.world().resource::<DayClock>().day, phase(&sim));
    let mut seen = vec![first];
    for _ in 0..4 {
        write_host_intent(sim.world_mut(), ClockAdvanceRequest::NextPhase);
        sim.step_n(AgentAction::default(), 30);
        seen.push(phase(&sim));
    }
    let start = DayPhase::ALL.iter().position(|phase| *phase == first).expect("a phase");
    let expected: Vec<_> = (0..=4).map(|step| DayPhase::ALL[(start + step) % 4]).collect();
    assert_eq!(seen, expected, "each press goes on by one phase");
    assert_eq!(sim.world().resource::<DayClock>().day, day + 1);
    sim.rollback_health().expect("the timeline stays healthy through the rewinds");
}

/// The shipped game's keys, pressed while the pause menu is open: the menu's
/// rows ask through the same request, and are always used in that state.
#[test]
fn the_keys_move_the_clock_while_the_menu_is_open() {
    use bevy::prelude::*;
    let mut app = crate::alices_reading_reaches_bob::the_shipped_session();
    let now = |app: &App| {
        let (clock, cycle) = (*app.world().resource::<DayClock>(), *app.world().resource::<DayCycle>());
        ((clock.day.max(1) - 1) as f32 * 24.0 + clock.hour(&cycle), clock.phase(&cycle))
    };
    for _ in 0..10 {
        app.update();
    }
    crate::alices_reading_reaches_bob::tap(&mut app, KeyCode::Escape);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(
        *app.world().resource::<State<ambition_platformer2d::platformer::schedule::GameMode>>().get(),
        ambition_platformer2d::platformer::schedule::GameMode::Paused
    );

    let shifted = |app: &mut App, key: KeyCode| {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ShiftLeft);
        crate::alices_reading_reaches_bob::tap(app, key);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::ShiftLeft);
        for _ in 0..5 {
            app.update();
        }
    };
    let (before, _) = now(&app);
    shifted(&mut app, KeyCode::F2);
    let (hour_later, phase) = now(&app);
    assert!((hour_later - before - 1.0).abs() < 0.1, "Shift+F2 passed {} hours", hour_later - before);
    shifted(&mut app, KeyCode::F3);
    let (later, next) = now(&app);
    assert!(later > hour_later && next != phase, "Shift+F3 left {phase:?} at {later}");
}
