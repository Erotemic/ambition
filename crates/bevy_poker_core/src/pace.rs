//! How long each thing at the table takes, at speed 1.
//!
//! One clock for the table and for its picture. A host that runs the table
//! ahead of the presentation reads it to fit each motion; a host that runs
//! the table inside a simulation reads it to know when the next seat may act,
//! so that the two stay together with no message between them.

use crate::strategy::Decision;
use crate::table::{ActionKind, PokerEvent, Street};

/// Seconds a computer player seems to think before `decision`.
pub fn think_seconds(decision: &Decision) -> f32 {
    0.35 + 1.1 * decision.deliberation
}

/// Seconds a sweep of the deal takes for `seats` seats.
pub fn deal_seconds(seats: usize) -> f32 {
    0.09 * (seats * 2) as f32 + 0.45
}

pub fn event_seconds(event: &PokerEvent) -> f32 {
    match event {
        PokerEvent::HandStarted { .. } => 0.55,
        PokerEvent::BlindPosted { .. } => 0.28,
        PokerEvent::HoleCards { .. } => 0.2,
        PokerEvent::ToAct { .. } => 0.0,
        PokerEvent::Acted { kind: ActionKind::Fold, .. } => 0.45,
        PokerEvent::Acted { kind: ActionKind::Check, .. } => 0.4,
        PokerEvent::Acted { all_in: true, .. } => 0.8,
        PokerEvent::Acted { .. } => 0.55,
        PokerEvent::BetsGathered { .. } => 0.5,
        PokerEvent::StreetDealt { street: Street::Flop, .. } => 1.0,
        PokerEvent::StreetDealt { .. } => 0.75,
        PokerEvent::Returned { .. } => 0.4,
        PokerEvent::Revealed { .. } => 0.6,
        PokerEvent::PotAwarded { .. } => 1.3,
        PokerEvent::HandEnded { .. } => 1.6,
        PokerEvent::Eliminated { .. } => 1.2,
        PokerEvent::SessionEnded { .. } => 0.5,
    }
}

/// Seconds `events` take, presented in order: the hole cards of a deal are
/// one sweep.
pub fn events_seconds(events: &[PokerEvent]) -> f32 {
    let dealt = events.iter().filter(|event| matches!(event, PokerEvent::HoleCards { .. })).count();
    let sweep = if dealt > 0 { deal_seconds(dealt) } else { 0.0 };
    sweep + events.iter().filter(|event| !matches!(event, PokerEvent::HoleCards { .. })).map(event_seconds).sum::<f32>()
}
