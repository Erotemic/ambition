//! The table's music and the route's sound.
//!
//! The poker routes are frontend routes, so they declare what they sound
//! like: the table's sound effects, and four songs of Ambition's music (the
//! music renderer's `dev/compose_poker_*.py`). The two table themes take
//! turns, [`HANDS_PER_TUNE`] hands each. From an all-in to the next deal the
//! table plays [`ALL_IN_TUNE`]. When the player wins the table, it plays
//! [`WIN_TUNE`].
//!
//! At a table in the world (`in_world`), the room's music plays: the saloon
//! has its own.

use ambition_platformer2d::audio::selection::{ActiveAudioSelection, FrontendAudioAppExt, FrontendAudioProfile};
use ambition_platformer2d::game_shell::ShellRouter;
use bevy::prelude::*;
use bevy_poker::{PokerAudioCue, TableView};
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

/// What the table's music follows: the hands dealt, and whether an all-in
/// is waiting for its showdown.
#[derive(Resource, Default, Debug)]
pub(crate) struct TableMusic {
    hands: u32,
    all_in: bool,
}

/// Whether the player won the table.
fn hero_won(outcome: &SessionOutcome, hero: Option<usize>) -> bool {
    let Some(hero) = hero else { return false };
    match outcome.end {
        SessionEnd::LastStanding { winner } => winner == hero,
        SessionEnd::TargetReached => true,
        SessionEnd::HandLimit => {
            let most = outcome.stacks.iter().copied().max().unwrap_or(0);
            outcome.stacks.get(hero).is_some_and(|stack| *stack == most && most > 0)
        }
        SessionEnd::HeroBusted | SessionEnd::HeroLeft => false,
    }
}

/// The song for the table as presented, and the crossfade into it.
fn song(music: &TableMusic, view: &TableView) -> (&'static str, f32) {
    let theme = TABLE_TUNES[((music.hands.max(1) - 1) / HANDS_PER_TUNE) as usize % TABLE_TUNES.len()];
    match &view.session_over {
        Some(outcome) if hero_won(outcome, view.hero) => (WIN_TUNE, 0.8),
        Some(_) => (theme, 2.0),
        None if music.all_in => (ALL_IN_TUNE, 0.5),
        // Between table themes, and back from an all-in, a slow crossfade.
        None => (theme, 2.5),
    }
}

/// Follow the presented table: count the deals, note an all-in, and ask the
/// route for the song that fits.
pub(crate) fn follow_the_table(
    mut cues: MessageReader<PokerAudioCue>,
    router: Option<Res<ShellRouter>>,
    session: Option<Res<bevy_poker::PokerSession>>,
    view: Res<TableView>,
    mut music: ResMut<TableMusic>,
    selection: Option<ResMut<ActiveAudioSelection>>,
) {
    if session.is_none() {
        cues.clear();
        *music = TableMusic::default();
        return;
    }
    for cue in cues.read() {
        match cue {
            PokerAudioCue::Shuffle => {
                music.hands += 1;
                music.all_in = false;
            }
            PokerAudioCue::AllIn => music.all_in = true,
            _ => {}
        }
    }
    let on_route = router.as_deref().and_then(crate::active_poker_activation).is_some();
    let (Some(mut selection), true) = (selection, on_route) else { return };
    let (track, fade) = song(&music, &view);
    if selection.preferred_track() != Some(track) {
        selection.prefer_track(track, fade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(end: SessionEnd, stacks: Vec<u32>) -> SessionOutcome {
        SessionOutcome { end, hands_played: 9, stacks, eliminated: vec![] }
    }

    #[test]
    fn the_songs_follow_the_hands_the_all_in_and_the_end() {
        let mut view = TableView::default();
        view.hero = Some(0);
        let mut music = TableMusic { hands: 1, all_in: false };
        assert_eq!(song(&music, &view).0, TABLE_TUNES[0]);
        music.hands = HANDS_PER_TUNE + 1;
        assert_eq!(song(&music, &view).0, TABLE_TUNES[1]);
        music.hands = 2 * HANDS_PER_TUNE + 1;
        assert_eq!(song(&music, &view).0, TABLE_TUNES[0]);
        music.all_in = true;
        assert_eq!(song(&music, &view).0, ALL_IN_TUNE);
        view.session_over = Some(outcome(SessionEnd::LastStanding { winner: 0 }, vec![4000, 0]));
        assert_eq!(song(&music, &view).0, WIN_TUNE);
        view.session_over = Some(outcome(SessionEnd::HeroBusted, vec![0, 4000]));
        assert_ne!(song(&music, &view).0, WIN_TUNE);
        view.session_over = Some(outcome(SessionEnd::HandLimit, vec![2500, 1500]));
        assert_eq!(song(&music, &view).0, WIN_TUNE);
    }
}
