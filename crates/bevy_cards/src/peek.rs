//! Hold to peek: on a shared screen, a viewer's own cards rest face down, and
//! show while its player holds the control ([`HoldToPeek`]).
//!
//! It changes the picture in that viewer's view and nothing else. No other
//! view gets the cards ([`Beat::visible_to`](crate::view::Beat::visible_to)),
//! and the rules do not know that a player looked.

use bevy::prelude::*;
use bevy_poker_core::Seat;

use crate::input::{TableBindings, TableInputSource, Press};
use crate::motion::Flip;
use crate::scene::{CardSlot, TableCard};
use crate::ui::Control;
use crate::view::TableView;
use crate::viewer::{InView, TableViewer};
use crate::{TableAudioCue, TableReaction, ReactionKind};

/// This viewer's hand is face down but for the time its player holds the peek
/// control (on the viewer's entity). A key or button that is bound to
/// [`Control::Peek`] has no other use in that view.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoldToPeek {
    pub held: bool,
}

/// A player lifts its cards, or puts them down.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TablePeek {
    pub seat: Seat,
    pub started: bool,
}

pub(crate) fn hold_to_peek(
    mut viewers: Query<(&TableViewer, &TableInputSource, &TableView, &mut HoldToPeek)>,
    bindings: Res<TableBindings>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<(Entity, &Gamepad)>,
    mut peeks: MessageWriter<TablePeek>,
    mut reactions: MessageWriter<TableReaction>,
) {
    for (viewer, source, view, mut peek) in &mut viewers {
        let Some(seat) = viewer.seat else { continue };
        let down = bindings.0.iter().filter(|binding| binding.controls.contains(&Control::Peek)).any(|binding| match binding.press {
            Press::Key(key) => source.keyboard && keys.pressed(key),
            Press::Button(button) => pads.iter()
                .filter(|(pad, _)| source.pads.as_ref().is_none_or(|only| only.contains(pad)))
                .any(|(_, pad)| pad.pressed(button)),
        });
        let has_cards = view.seats.get(seat).is_some_and(|seat| seat.cards.is_some());
        let held = source.reading && down && has_cards;
        if peek.held != held {
            peek.held = held;
            peeks.write(TablePeek { seat, started: held });
            if held {
                // The character looks at its cards, as it does after a deal.
                reactions.write(TableReaction { seat, kind: ReactionKind::ReceivedCards });
            }
        }
    }
}

/// Turn a peeking player's cards over as it holds and lets go. A hand shown
/// at the showdown stays up.
pub(crate) fn turn_the_hand(
    mut commands: Commands,
    viewers: Query<(&TableViewer, &TableView, &HoldToPeek)>,
    cards: Query<(Entity, &TableCard, &InView), Without<Flip>>,
    mut audio: MessageWriter<TableAudioCue>,
) {
    for (entity, card, in_view) in &cards {
        let CardSlot::Hole { seat, index } = card.slot else { continue };
        let Ok((viewer, view, peek)) = viewers.get(in_view.0) else { continue };
        let Some(state) = view.seats.get(seat).filter(|state| viewer.seat == Some(seat) && state.cards.is_some()) else { continue };
        if state.revealed.is_some() || card.face.is_none() || card.face_up == peek.held {
            continue;
        }
        commands.entity(entity).insert(Flip::new(peek.held, 0.03 * index as f32, 0.16));
        if index == 0 {
            audio.write(TableAudioCue::Flip);
        }
    }
}
