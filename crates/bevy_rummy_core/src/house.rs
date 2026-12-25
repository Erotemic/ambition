//! A player of the house. It reads the game as its seat sees it
//! ([`Rummy::seen_by`]), so it cannot look at another hand.

use bevy_cards_core::dice;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::melds::{points, Layout};
use crate::{Card, Phase, Player, Rummy, RummyMove};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HousePlayer {
    /// 0 lays down as soon as it can; 1 waits for a hand with no loose card.
    patience: f32,
    seed: u64,
    /// The throws it has chosen: each has chance of its own.
    throws: u64,
}

impl HousePlayer {
    pub fn new(seed: u64, patience: f32) -> Self {
        Self { patience: patience.clamp(0.0, 1.0), seed, throws: 0 }
    }

    /// The move of `player`, whose turn it is, in `game` as it sees it.
    pub fn choose(&mut self, game: &Rummy, player: Player) -> RummyMove {
        let taken = match game.phase() {
            Phase::Throw { taken, .. } => taken,
            _ => return self.draw(game, player),
        };
        let hand = game.hand(player);
        let card = hand
            .iter()
            .copied()
            .filter(|card| Some(*card) != taken)
            .map(|card| (card, cost(hand, card)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("a hand has a card to throw")
            .0;
        let loose = game.after_throwing(player, card);
        let most = game.most_to_lay_down();
        // A patient player waits for a better hand, but not for ever.
        let mut chance = ChaCha8Rng::seed_from_u64(self.seed);
        chance.set_stream(self.throws);
        self.throws += 1;
        let bold = loose == 0 || dice::unit(&mut chance) >= self.patience * (loose as f32 / most as f32);
        RummyMove::Throw { card, lay_down: loose <= most && bold }
    }

    /// Take the thrown card only when it goes into a meld: it tells the
    /// others what one collects.
    fn draw(&self, game: &Rummy, player: Player) -> RummyMove {
        let hand = game.hand(player);
        let Some(&top) = game.thrown().last() else { return RummyMove::DrawStock };
        let mut with = hand.to_vec();
        with.push(top);
        let used = !Layout::best(&with).loose.contains(&top);
        // Not a card that only moves another out of its meld.
        let helps = used && with.iter().any(|&card| card != top && loose_without(&with, card) < Layout::best(hand).loose_points());
        if helps { RummyMove::TakeThrown } else { RummyMove::DrawStock }
    }
}

fn loose_without(hand: &[Card], thrown: Card) -> u32 {
    let rest: Vec<Card> = hand.iter().copied().filter(|card| *card != thrown).collect();
    Layout::best(&rest).loose_points()
}

/// How bad the hand is without `thrown`: its loose points, less what the
/// cards that nearly go together are worth.
fn cost(hand: &[Card], thrown: Card) -> f32 {
    let rest: Vec<Card> = hand.iter().copied().filter(|card| *card != thrown).collect();
    let layout = Layout::best(&rest);
    let near = |a: Card, b: Card| {
        let (low, high) = (a.rank.value().min(b.rank.value()), a.rank.value().max(b.rank.value()));
        a.rank == b.rank || (a.suit == b.suit && high - low <= 2)
    };
    let mut hope = 0.0;
    for (i, &a) in layout.loose.iter().enumerate() {
        for &b in &layout.loose[i + 1..] {
            if near(a, b) {
                hope += 0.35 * (points(a) + points(b)) as f32 * 0.5 + 0.6;
            }
        }
    }
    layout.loose_points() as f32 - hope
}
