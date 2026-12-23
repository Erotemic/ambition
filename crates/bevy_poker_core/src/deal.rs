//! Where each hand's cards come from: a seeded shuffle, or an authored deal.
//!
//! The engine shuffles with an unseeded generator inside `start_hand`. The
//! table replaces that deck at once (`Table::start_hand`), so the cards here
//! are the cards dealt: a seed replays a session, and an authored deal stages
//! an encounter.

use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::cards::{full_deck, Card};

/// The cards of one hand, chosen in advance. Seats or board cards left out are
/// filled from a seeded shuffle of the cards that remain.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthoredDeal {
    /// Hole cards by seat. A missing or `None` entry is dealt from the shuffle.
    #[serde(default)]
    pub hole: Vec<Option<[Card; 2]>>,
    /// The board in order: flop (three), turn, river. Up to five cards; the
    /// rest come from the shuffle.
    #[serde(default)]
    pub board: Vec<Card>,
}

impl AuthoredDeal {
    /// Parse hole cards per seat (`"As Kd"`, or `""`/`"-"` for a random seat)
    /// and a board (`"Qh Jh Th 2c 3d"`).
    pub fn parse(hole: &[&str], board: &str) -> Option<AuthoredDeal> {
        let hole = hole
            .iter()
            .map(|text| {
                let text = text.trim();
                if text.is_empty() || text == "-" {
                    return Some(None);
                }
                let cards = Card::parse_list(text)?;
                <[Card; 2]>::try_from(cards).ok().map(Some)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(AuthoredDeal { hole, board: Card::parse_list(board)? })
    }

    /// The cards it names, each once, or the first card named twice.
    pub fn check(&self) -> Result<(), Card> {
        let mut seen = std::collections::BTreeSet::new();
        for card in self.hole.iter().flatten().flatten().chain(&self.board) {
            if !seen.insert(*card) {
                return Err(*card);
            }
        }
        Ok(())
    }
}

/// The cards of one hand: two per seat that is dealt in, then five for the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HandCards {
    pub hole: Vec<Option<[Card; 2]>>,
    pub board: [Card; 5],
    /// Every card not dealt, in a seeded order.
    pub rest: Vec<Card>,
}

/// The generator for hand `hand` of a session seeded with `seed`. Each hand
/// has its own stream, so a hand's cards do not depend on how many decisions
/// the hands before it took.
pub(crate) fn hand_rng(seed: u64, hand: u32) -> ChaCha8Rng {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    rng.set_stream(u64::from(hand) + 1);
    rng
}

/// Deal `dealt_in` seats (by index; a `false` seat gets nothing) for hand
/// `hand`, honouring `authored` where it names cards.
pub(crate) fn deal_hand(seed: u64, hand: u32, dealt_in: &[bool], authored: Option<&AuthoredDeal>) -> HandCards {
    let mut rng = hand_rng(seed, hand);
    let named: Vec<Card> = authored
        .map(|deal| deal.hole.iter().flatten().flatten().chain(&deal.board).copied().collect())
        .unwrap_or_default();
    let mut pool: Vec<Card> = full_deck().into_iter().filter(|card| !named.contains(card)).collect();
    crate::dice::shuffle(&mut rng, &mut pool);
    let mut draw = || pool.pop().expect("a deck has enough cards for ten seats and a board");
    let mut hole = vec![None; dealt_in.len()];
    for (seat, dealt) in dealt_in.iter().enumerate() {
        if !dealt {
            continue;
        }
        let authored_hole = authored.and_then(|deal| deal.hole.get(seat).copied().flatten());
        hole[seat] = Some(authored_hole.unwrap_or_else(|| [draw(), draw()]));
    }
    let mut board = [Card::from_index(0).unwrap(); 5];
    for (i, slot) in board.iter_mut().enumerate() {
        *slot = authored.and_then(|deal| deal.board.get(i).copied()).unwrap_or_else(&mut draw);
    }
    HandCards { hole, board, rest: pool }
}
