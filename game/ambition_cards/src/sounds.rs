//! The table's sounds: each of the plugin's cues played as one of Ambition's
//! sound effects. The cues are `art/make_poker_sfx.py`'s recipes, rendered
//! into the sound bank by `scripts/regen/sfx.sh`.

use ambition_platformer2d::sfx::{SfxEmitter, SfxId, SfxMessage, SfxWriter};
use bevy::prelude::*;
use bevy_cards::ui::Control;
use bevy_cards::{ControlUsed, TableAudioCue};

/// A card landing and a card turned over: each is a set of takes
/// (`<cue>.01` to `.03`), of which playback chooses one and varies its pitch
/// and loudness, so a deal is not one sound repeated.
const DEAL: &str = "poker.card.deal";
const FLIP: &str = "poker.card.flip";
const TAKES: u8 = 3;

/// Every sound effect the table plays: the route allows these. The route
/// allows clips, so a take set is allowed take by take.
pub(crate) fn ids() -> impl Iterator<Item = SfxId> {
    let takes = [DEAL, FLIP].into_iter().flat_map(|cue| (1..=TAKES).map(move |n| SfxId::from_static(cue).take(n)));
    takes.chain(
        [
            "poker.card.shuffle", "poker.card.reveal", "poker.check", "poker.card.fold", "poker.chip.bet",
            "poker.chip.clack", "poker.chip.gather", "poker.chip.all_in", "poker.win", "poker.turn", "poker.session_over",
        ]
        .map(SfxId::from_static),
    )
}

/// The sound effect for a cue, and how loud (0 to 1).
fn sound(cue: TableAudioCue) -> (&'static str, f32) {
    match cue {
        TableAudioCue::Shuffle => ("poker.card.shuffle", 0.8),
        TableAudioCue::Deal { .. } => (DEAL, 0.75),
        TableAudioCue::Flip => (FLIP, 0.8),
        TableAudioCue::Reveal => ("poker.card.reveal", 0.9),
        TableAudioCue::Check => ("poker.check", 0.9),
        TableAudioCue::Fold => ("poker.card.fold", 0.8),
        // Bigger bets sound fuller.
        TableAudioCue::ChipsBet { amount } => ("poker.chip.bet", if amount >= 100 { 1.0 } else { 0.8 }),
        TableAudioCue::ChipsLand => ("poker.chip.clack", 0.6),
        TableAudioCue::Gather => ("poker.chip.gather", 0.85),
        TableAudioCue::AllIn => ("poker.chip.all_in", 1.0),
        TableAudioCue::Win { .. } => ("poker.win", 0.9),
        TableAudioCue::YourTurn => ("poker.turn", 0.7),
        TableAudioCue::SessionOver => ("poker.session_over", 0.85),
    }
}

pub(crate) fn play_cues(mut cues: MessageReader<TableAudioCue>, mut sfx: SfxWriter) {
    for cue in cues.read() {
        let (id, gain) = sound(*cue);
        sfx.write(SfxMessage::PlayWithGain { id: SfxId::from_static(id), emitter: SfxEmitter::Global, gain });
    }
}

/// The game's interface sounds for the table's controls, as its menus make
/// them: sizing a bet moves, a choice accepts, getting up goes back. The
/// actions themselves (fold, call, raise, all in) sound as the table
/// presents them.
fn interface_sound(control: Control) -> Option<SfxId> {
    use ambition_platformer2d::sfx::ids;
    match control {
        Control::Less | Control::More | Control::Preset(_) | Control::PageBack | Control::PageOn | Control::MarkLeft | Control::MarkRight => Some(ids::UI_MENU_MOVE),
        // The menu that opens has a sound of its own.
        Control::Peek | Control::Menu => None,
        Control::Speed | Control::Skip | Control::Face | Control::GoOn => Some(ids::UI_MENU_ACCEPT),
        Control::Leave | Control::Close | Control::CloseRules => Some(ids::UI_MENU_BACK),
        Control::Fold | Control::CheckCall | Control::Raise | Control::AllIn | Control::TurnUp => None,
        Control::DrawCard | Control::TakeThrown | Control::ThrowCard | Control::LayDown => None,
    }
}

pub(crate) fn click_controls(mut used: MessageReader<ControlUsed>, mut sfx: SfxWriter) {
    for ControlUsed(control) in used.read() {
        if let Some(id) = interface_sound(*control) {
            sfx.write(SfxMessage::Play { id, emitter: SfxEmitter::Global });
        }
    }
}
