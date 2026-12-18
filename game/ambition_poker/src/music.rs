//! The table's music and the route's sound.
//!
//! The poker routes are frontend routes, so they declare what they sound
//! like: the table's sound effects, and four songs of Ambition's music (the
//! music renderer's `dev/compose_poker_*.py`). The two table themes take
//! turns, [`HANDS_PER_TUNE`] hands each. From an all-in to the next deal the
//! table plays [`ALL_IN_TUNE`]. When the player wins the table, it plays
//! [`WIN_TUNE`]. The song follows the table as presented ([`TableView`]), so
//! it changes when the player sees the deal, not when the table decides it.
//!
//! At a table in the world (`in_world`), the room's music plays: the saloon
//! has its own.

use ambition_platformer2d::audio::selection::{ActiveAudioSelection, FrontendAudioAppExt, FrontendAudioProfile};
use ambition_platformer2d::game_shell::ShellRouter;
use bevy::prelude::*;
use bevy_poker::{TableView, TableViewer};
use bevy_poker::core::{SessionEnd, SessionOutcome};

/// The provider whose music and sound bank the table uses: Ambition's
/// content library (by its id, so that this crate does not link it).
pub const AUDIO_PROVIDER: &str = "ambition";
/// The two table themes: "Ante Up" and "The Tell".
pub const TABLE_TUNES: [&str; 2] = ["poker_ante_up", "poker_the_tell"];
/// From an all-in until the next hand is dealt.
pub const ALL_IN_TUNE: &str = "poker_all_in";
/// When the player wins the table.
pub const WIN_TUNE: &str = "poker_full_house";
/// Hands one table theme plays before the other takes over.
pub const HANDS_PER_TUNE: u32 = 5;

/// Declare the poker routes' sound: the table's songs and sound effects, and
/// the menu sounds of the controls.
pub(crate) fn declare(app: &mut App) {
    for route in [crate::POKER_ROUTE, crate::showcase::SHOWCASE_ROUTE] {
        app.declare_route_frontend_audio(
            route,
            FrontendAudioProfile::new(AUDIO_PROVIDER)
                .with_title_track(TABLE_TUNES[0])
                .with_tracks(TABLE_TUNES.into_iter().chain([ALL_IN_TUNE, WIN_TUNE]))
                .with_sfx(crate::sounds::ids().chain([
                    ambition_platformer2d::sfx::ids::UI_MENU_MOVE,
                    ambition_platformer2d::sfx::ids::UI_MENU_ACCEPT,
                    ambition_platformer2d::sfx::ids::UI_MENU_BACK,
                ])),
        );
    }
}

/// Whether the player won the table.
fn hero_won(outcome: &SessionOutcome, hero: Option<usize>) -> bool {
    let Some(hero) = hero else { return false };
    match outcome.end {
        SessionEnd::LastStanding { winner } => winner == hero,
        SessionEnd::TargetReached { seat } => seat == hero,
        SessionEnd::HandLimit => {
            let most = outcome.stacks.iter().copied().max().unwrap_or(0);
            outcome.stacks.get(hero).is_some_and(|stack| *stack == most && most > 0)
        }
        SessionEnd::HeroesBusted | SessionEnd::Left { .. } => false,
    }
}

/// The song for the table as presented, and the crossfade into it.
fn song(view: &TableView) -> (&'static str, f32) {
    let theme = TABLE_TUNES[((view.hand.max(1) - 1) / HANDS_PER_TUNE) as usize % TABLE_TUNES.len()];
    // A seat still in the hand with all its chips in: the hand plays out.
    let all_in = view.seats.iter().any(|seat| seat.in_hand && !seat.folded && seat.all_in);
    match &view.session_over {
        Some(outcome) if hero_won(outcome, view.hero) => (WIN_TUNE, 0.8),
        Some(_) => (theme, 2.0),
        None if all_in => (ALL_IN_TUNE, 0.5),
        // Between table themes, and back from an all-in, a slow crossfade.
        None => (theme, 2.5),
    }
}

/// Ask the route for the song that fits the presented table.
pub(crate) fn follow_the_table(
    router: Option<Res<ShellRouter>>,
    session: Option<Res<bevy_poker::PokerSession>>,
    views: Query<(&TableViewer, &TableView)>,
    selection: Option<ResMut<ActiveAudioSelection>>,
) {
    let on_route = router.as_deref().and_then(crate::active_poker_activation).is_some();
    let (Some(mut selection), true, true) = (selection, on_route, session.is_some()) else { return };
    // The table's voice is the player's view: one song for the room.
    let Some((_, view)) = views.iter().find(|(viewer, _)| viewer.voice) else { return };
    let (track, fade) = song(view);
    if selection.preferred_track() != Some(track) {
        selection.prefer_track(track, fade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_poker::view::SeatView;

    fn outcome(end: SessionEnd, stacks: Vec<u32>) -> SessionOutcome {
        SessionOutcome { end, hands_played: 9, stacks, eliminated: vec![] }
    }

    #[test]
    fn the_songs_follow_the_hands_the_all_in_and_the_end() {
        let mut view = TableView::default();
        view.hero = Some(0);
        view.seats = vec![SeatView { in_hand: true, ..default() }, SeatView { in_hand: true, ..default() }];
        view.hand = 1;
        assert_eq!(song(&view).0, TABLE_TUNES[0]);
        view.hand = HANDS_PER_TUNE + 1;
        assert_eq!(song(&view).0, TABLE_TUNES[1]);
        view.hand = 2 * HANDS_PER_TUNE + 1;
        assert_eq!(song(&view).0, TABLE_TUNES[0]);
        // A folded seat's all-in does not count; a live one does.
        view.seats[1] = SeatView { in_hand: true, folded: true, all_in: true, ..default() };
        assert_eq!(song(&view).0, TABLE_TUNES[0]);
        view.seats[1].folded = false;
        assert_eq!(song(&view).0, ALL_IN_TUNE);
        view.session_over = Some(outcome(SessionEnd::LastStanding { winner: 0 }, vec![4000, 0]));
        assert_eq!(song(&view).0, WIN_TUNE);
        view.session_over = Some(outcome(SessionEnd::HeroesBusted, vec![0, 4000]));
        assert_ne!(song(&view).0, WIN_TUNE);
        view.session_over = Some(outcome(SessionEnd::HandLimit, vec![2500, 1500]));
        assert_eq!(song(&view).0, WIN_TUNE);
    }
}
