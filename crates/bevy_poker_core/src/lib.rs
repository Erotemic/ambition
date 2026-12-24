//! Texas Hold'em tables without Bevy.
//!
//! A [`Table`] holds a session's authoritative state. A caller deals hands
//! ([`Table::start_hand`]), asks what the seat to act may do
//! ([`Table::legal_actions`]) and acts ([`Table::act`]); each change returns the
//! [`PokerEvent`]s it produced, in order. Nothing waits for time, so a
//! presentation may play the events at any speed, or skip them, and the game
//! is the same.
//!
//! The rules are the `chironaut` engine's. The cards are ours: a seed, or an
//! authored deal, decides every card dealt ([`deal`]). Computer players see an
//! [`Observation`], never the table ([`strategy`]).

pub mod cards;
pub mod deal;
pub mod hand;
pub mod observation;
pub mod pace;
pub mod strategy;
pub mod table;

pub use bevy_cards_core::dice;
pub use cards::{Card, Rank, Suit};
pub use deal::AuthoredDeal;
pub use hand::{best_hand, describe_holding, HandCategory, HandValue};
pub use observation::{Observation, PublicSeat};
pub use strategy::{estimate_equity, CallingStation, Decision, Personality, PersonalityStrategy, ScriptStep, Scripted, Strategy};
pub use table::{
    ActionKind, Chips, LegalActions, PlayerAction, PokerEvent, Pot, PublicAction, RaiseBounds, Seat, SeatConfig,
    SessionEnd, SessionLimits, SessionOutcome, Stakes, Street, Table, TableConfig, TableError, TablePhase,
};

/// The seeded streams that a host gives a strategy.
pub use rand_chacha;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Who plays each seat.
pub enum SeatPlayer {
    /// A person: the caller supplies the action.
    Human,
    Computer(Box<dyn Strategy>),
}

/// Computer players with their own random streams, one per seat, seeded from
/// the table's seed. A seat's choices depend only on what it observed and its
/// own stream, so a session replays from its seed and its human actions.
pub struct Players {
    seats: Vec<SeatPlayer>,
    rngs: Vec<ChaCha8Rng>,
}

impl Players {
    pub fn new(seed: u64, seats: Vec<SeatPlayer>) -> Self {
        let rngs = (0..seats.len())
            .map(|seat| {
                let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x5eed_0000_0000);
                rng.set_stream(seat as u64 + 1000);
                rng
            })
            .collect();
        Self { seats, rngs }
    }

    pub fn is_human(&self, seat: Seat) -> bool {
        matches!(self.seats.get(seat), Some(SeatPlayer::Human))
    }

    /// The decision of computer seat `seat`, from its observation.
    pub fn decide(&mut self, table: &Table, seat: Seat) -> Option<Decision> {
        let legal = table.legal_actions().filter(|legal| legal.seat == seat)?;
        let SeatPlayer::Computer(strategy) = self.seats.get_mut(seat)? else {
            return None;
        };
        let observation = Observation::of(table, seat);
        let mut decision = strategy.decide(&observation, &legal, &mut self.rngs[seat]);
        if !legal.allows(decision.action) {
            // A strategy that asks for the impossible gets the cheapest action.
            decision.action = if legal.can_check { PlayerAction::Check } else { PlayerAction::Call };
        }
        Some(decision)
    }
}

/// Play computer seats until a human must act, a hand ends, or the session
/// does. Returns the events and the decisions made, in order.
pub fn advance(table: &mut Table, players: &mut Players) -> Result<(Vec<PokerEvent>, Vec<(Seat, Decision)>), TableError> {
    let mut events = Vec::new();
    let mut decisions = Vec::new();
    loop {
        match table.phase().clone() {
            TablePhase::Over(_) | TablePhase::BetweenHands => return Ok((events, decisions)),
            TablePhase::Acting { seat } if players.is_human(seat) => return Ok((events, decisions)),
            TablePhase::Acting { seat } => {
                let decision = players.decide(table, seat).ok_or(TableError::WrongPhase("no legal actions"))?;
                decisions.push((seat, decision));
                events.extend(table.act(seat, decision.action)?);
            }
        }
    }
}

#[cfg(test)]
mod tests;
