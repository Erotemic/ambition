//! The table's sounds: each of the plugin's cues played as one of Ambition's
//! sound effects. The cues are `art/make_poker_sfx.py`'s recipes, rendered
//! into the sound bank by `scripts/regen/sfx.sh`.

use ambition_platformer2d::sfx::{SfxEmitter, SfxId, SfxMessage, SfxWriter};
use bevy::prelude::*;
use bevy_poker::PokerAudioCue;

/// The sound effect for a cue, and how loud (0 to 1).
fn sound(cue: PokerAudioCue) -> (&'static str, f32) {
    match cue {
        PokerAudioCue::Shuffle => ("poker.card.shuffle", 0.8),
        PokerAudioCue::Deal { .. } => ("poker.card.deal", 0.75),
        PokerAudioCue::Flip => ("poker.card.flip", 0.8),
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

pub(crate) fn play_cues(mut cues: MessageReader<PokerAudioCue>, mut sfx: SfxWriter) {
    for cue in cues.read() {
        let (id, gain) = sound(*cue);
        sfx.write(SfxMessage::PlayWithGain { id: SfxId::from_static(id), emitter: SfxEmitter::Global, gain });
    }
}
