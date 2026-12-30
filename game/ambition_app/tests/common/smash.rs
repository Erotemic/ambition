//! The Smash fixture: the shipped composition with a match staged and live.
//!
//! In the SHIPPED composition, not the demo shell: the demo shell's catalog
//! carries George and two stand-ins, so most fighters cannot be seated there
//! and a rig that tried would measure an empty stage.

use ambition_platformer2d::actor::MatchSeat;
use ambition_platformer2d::characters::control::ControlHolds;
use ambition_platformer2d::game_shell::{ShellCommand, ShellRouteId};
use bevy::prelude::{App, Entity, With};

/// The shipped composition, windowless, 30 frames in: the frames are
/// load-bearing, since `PreparedCharacterRegistry` is filled by a `Startup`
/// system and a grid assembled before it would be empty.
pub fn shipped_host() -> App {
    let mut app = ambition_app::app::build_visible_app_with(ambition_app::app::VisibleRenderMode::NoWindow, true, crate::common::in_the_sandbox_hub);
    for _ in 0..30 {
        app.update();
    }
    app
}

/// Step until the round is live: a cast exists and nothing in it is still
/// held by `ControlHolds`. Both halves, because a cast that does not exist
/// yet is not a cast whose hold has come off.
///
/// Waits for the condition, not a frame count: a fixed 240 frames encoded the
/// opening ceremony's length, and D248's dev mode, which runs the ceremony 10x
/// fast, turned every such settle into a different starting world.
pub fn wait_for_live_round(app: &mut App) {
    for _ in 0..900 {
        app.update();
        let (seated, held) = {
            let world = app.world_mut();
            let seated = world.query::<&MatchSeat>().iter(world).count();
            let held = world.query_filtered::<&MatchSeat, With<ControlHolds>>().iter(world).count();
            (seated, held)
        };
        if seated > 0 && held == 0 {
            return;
        }
    }
    let refused = app.world().get_resource::<ambition_platformer2d::versus_match::MatchPreparationProblems>();
    panic!("the opening ceremony never released the cast, so nothing after this is about a live round; the match says {refused:?}");
}

/// A live round of `roster` in the shipped composition.
///
/// Stage it with `ambition_demo_smash::smash_roster`, which seats slot 0 as a
/// human, when the test drives seat 0: `smash_roster_at_levels` makes every
/// participant a CPU, and a control frame driven at slot 0 then reaches
/// nobody, which looks exactly like a broken move.
pub fn live_round(roster: ambition_platformer2d::actor::MatchParticipantRoster) -> App {
    let mut app = shipped_host();
    app.world_mut().insert_resource(roster);
    app.world_mut()
        .write_message(ShellCommand::GoTo(ShellRouteId::new(ambition_demo_smash::SMASH_GAMEPLAY_ROUTE)));
    wait_for_live_round(&mut app);
    app
}

/// The body in match seat `n`.
pub fn seat(app: &mut App, n: usize) -> Entity {
    let world = app.world_mut();
    world
        .query::<(Entity, &MatchSeat)>()
        .iter(world)
        .find(|(_, seat)| seat.0 == n)
        .map(|(entity, _)| entity)
        .unwrap_or_else(|| panic!("the match seats fighter {n}"))
}

/// Give every seat but `keep` a brain that stands still, so a test that drives
/// one seat by hand measures that seat and not what a live CPU did to it.
///
/// Call it as soon as the round is live. A rival stood down only after the
/// press under test has already had the whole settle to act: it summons, it
/// hits, and the assertions about the driven seat read its work.
pub fn stand_down_rivals(app: &mut App, keep: usize) {
    let rivals: Vec<Entity> = {
        let world = app.world_mut();
        world
            .query::<(Entity, &MatchSeat)>()
            .iter(world)
            .filter(|(_, seat)| seat.0 != keep)
            .map(|(entity, _)| entity)
            .collect()
    };
    assert!(!rivals.is_empty(), "no rival to stand down, so this is not a match against anyone");
    for rival in rivals {
        app.world_mut()
            .entity_mut(rival)
            .insert(ambition_platformer2d::characters::brain::Brain::stand_still());
    }
}
