//! The table's sounds: each of the plugin's cues played as one of Ambition's
//! sound effects. The cues are `art/make_poker_sfx.py`'s recipes, rendered
//! into the sound bank by `scripts/regen/sfx.sh`.

use ambition_platformer2d::sfx::{SfxEmitter, SfxId, SfxMessage, SfxWriter};
use bevy::prelude::*;
use bevy_poker::PokerAudioCue;

/// The takes of a card landing and of a card turned over: cards dealt in a
/// run play them in turn, so a deal is not one sound repeated.
const DEAL_TAKES: [&str; 3] = ["poker.card.deal", "poker.card.deal.2", "poker.card.deal.3"];
const FLIP_TAKES: [&str; 3] = ["poker.card.flip", "poker.card.flip.2", "poker.card.flip.3"];

/// Every sound effect the table plays: the route allows these.
pub(crate) fn ids() -> impl Iterator<Item = SfxId> {
    DEAL_TAKES.into_iter().chain(FLIP_TAKES).chain([
        "poker.card.shuffle", "poker.card.reveal", "poker.check", "poker.card.fold", "poker.chip.bet",
        "poker.chip.clack", "poker.chip.gather", "poker.chip.all_in", "poker.win", "poker.turn", "poker.session_over",
    ]).map(SfxId::from_static)
}

/// The sound effect for a cue, and how loud (0 to 1); `take` counts the
/// cues played, to choose among takes.
fn sound(cue: PokerAudioCue, take: usize) -> (&'static str, f32) {
    match cue {
        PokerAudioCue::Shuffle => ("poker.card.shuffle", 0.8),
        PokerAudioCue::Deal { .. } => (DEAL_TAKES[take % DEAL_TAKES.len()], 0.75),
        PokerAudioCue::Flip => (FLIP_TAKES[take % FLIP_TAKES.len()], 0.8),
        PokerAudioCue::Reveal => ("poker.card.reveal", 0.9),
        PokerAudioCue::Check => ("poker.check", 0.9),
        PokerAudioCue::Fold => ("poker.card.fold", 0.8),
        // Bigger bets sound fuller.
        PokerAudioCue::ChipsBet { amount } => ("poker.chip.bet", if amount >= 100 { 1.0 } else { 0.8 }),
        PokerAudioCue::ChipsLand => ("poker.chip.clack", 0.6),
        PokerAudioCue::Gather => ("poker.chip.gather", 0.85),
        PokerAudioCue::AllIn => ("poker.chip.all_in", 1.0),
        PokerAudioCue::Win { .. } => ("poker.win", 0.9),
        PokerAudioCue::YourTurn => ("poker.turn", 0.7),
        PokerAudioCue::SessionOver => ("poker.session_over", 0.85),
    }
}

pub(crate) fn play_cues(mut cues: MessageReader<PokerAudioCue>, mut sfx: SfxWriter, mut take: Local<usize>) {
    for cue in cues.read() {
        *take = take.wrapping_add(1);
        let (id, gain) = sound(*cue, *take);
        sfx.write(SfxMessage::PlayWithGain { id: SfxId::from_static(id), emitter: SfxEmitter::Global, gain });
    }
}
