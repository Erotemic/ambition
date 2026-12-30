//! When a move pays: the moment it is made for, read from what the move does.
//!
//! The fighter brain prices reach, speed and damage by itself. Some moves are worth little by those
//! numbers and much at one moment, and this says which moment.

use crate::{EffectRef, MoveEvent, MoveEventKind};

/// The moment a move is made for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opening {
    /// A foe who has missed, and cannot turn before the strike comes.
    FoeOpen,
    /// A foe who comes in from farther than this, in pixels.
    FoeRushes { beyond_px: f32 },
    /// With no stand-in out: leave one, while the foe is near but not yet in reach. With one out: a blow
    /// is on its way, and that one is farther from the foe.
    Swap,
    /// A foe with the fighter's own stand-ins beside it, this near. Each one adds a vote.
    Votes { within_px: f32 },
}

/// A foe nearer than this is too near to leave an image for.
const ROOM_FOR_AN_IMAGE: f32 = 150.0;

fn opening_of_effect(effect: &EffectRef) -> Option<Opening> {
    match effect.key.as_str() {
        crate::smash_teleport::TELEPORT => {
            let step = effect.params.hydrate::<crate::smash_teleport::TeleportParams>().ok()?;
            step.behind_nearest_foe.then_some(Opening::FoeOpen)
        }
        crate::smash_stand_in::TRADE_PLACES => {
            let trade = effect.params.hydrate::<crate::smash_stand_in::TradePlacesParams>().ok()?;
            let left = trade.or_leave?;
            Some(if left.break_holds_s > 0.0 { Opening::FoeRushes { beyond_px: ROOM_FOR_AN_IMAGE } } else { Opening::Swap })
        }
        crate::smash_stand_in::QUORUM => {
            let count = effect.params.hydrate::<crate::smash_stand_in::QuorumParams>().ok()?;
            (!count.damage.is_empty()).then_some(Opening::Votes { within_px: count.radius })
        }
        _ => None,
    }
}

/// The opening of a move, from the first of its events that has one.
pub(crate) fn opening_of(events: &[MoveEvent]) -> Option<Opening> {
    events.iter().find_map(|event| match &event.kind {
        MoveEventKind::Effect(effect) => opening_of_effect(effect),
        _ => None,
    })
}
