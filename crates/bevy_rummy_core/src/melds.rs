//! Melds: which cards of a hand go together, and what the loose ones cost.

use bevy_cards_core::cards::{Card, Rank};

/// What a loose card costs: an ace one, a face card ten.
pub fn points(card: Card) -> u32 {
    u32::from(low(card)).min(10)
}

/// A card's place in a run. The ace is under the two.
fn low(card: Card) -> u8 {
    if card.rank == Rank::Ace { 1 } else { card.rank.value() }
}

/// A hand laid out: its melds, and the cards that are in none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    /// Each is three or more of one rank, or of one suit in a row.
    pub melds: Vec<Vec<Card>>,
    pub loose: Vec<Card>,
}

impl Layout {
    /// The points of the loose cards.
    pub fn loose_points(&self) -> u32 {
        self.loose.iter().copied().map(points).sum()
    }

    /// The best layout of `hand`: the fewest points loose.
    pub fn best(hand: &[Card]) -> Self {
        let mut hand = hand.to_vec();
        hand.sort_by_key(|card| (card.suit.index(), low(*card)));
        let melds = melds_in(&hand);
        let mut best = Layout { melds: Vec::new(), loose: hand.clone() };
        let mut least = best.loose_points();
        search(&hand, &melds, 0, 0, &mut Vec::new(), &mut |used, taken: &[u32]| {
            let loose: Vec<Card> = (0..hand.len()).filter(|i| used & (1 << i) == 0).map(|i| hand[i]).collect();
            let cost = loose.iter().copied().map(points).sum();
            if cost < least {
                least = cost;
                let cards = |meld: &u32| (0..hand.len()).filter(|i| meld & (1 << i) != 0).map(|i| hand[i]).collect();
                best = Layout { melds: taken.iter().map(cards).collect(), loose };
            }
        });
        // The dearest loose card is the last: the one a player thinks of first.
        best.loose.sort_by_key(|card| (low(*card), card.suit.index()));
        best
    }

    /// The hand in the order that a player holds it: its melds, then the
    /// loose cards.
    pub fn cards(&self) -> impl Iterator<Item = Card> + '_ {
        self.melds.iter().flatten().chain(&self.loose).copied()
    }
}

/// Each meld that `hand` (in order of suit, then of rank) has, as the set of
/// its places.
fn melds_in(hand: &[Card]) -> Vec<u32> {
    let mut found = Vec::new();
    for rank in Rank::ALL {
        let same: Vec<usize> = (0..hand.len()).filter(|&i| hand[i].rank == rank).collect();
        let all = same.iter().fold(0, |set, i| set | 1 << i);
        if same.len() >= 3 {
            found.push(all);
        }
        if same.len() == 4 {
            found.extend(same.iter().map(|i| all & !(1 << i)));
        }
    }
    for first in 0..hand.len() {
        let mut set = 1u32 << first;
        for next in first + 1..hand.len() {
            if hand[next].suit != hand[first].suit || low(hand[next]) != low(hand[next - 1]) + 1 {
                break;
            }
            set |= 1 << next;
            if next - first >= 2 {
                found.push(set);
            }
        }
    }
    found
}

fn search(hand: &[Card], melds: &[u32], from: usize, used: u32, taken: &mut Vec<u32>, see: &mut impl FnMut(u32, &[u32])) {
    see(used, taken);
    for at in from..melds.len() {
        if melds[at] & used == 0 {
            taken.push(melds[at]);
            search(hand, melds, at + 1, used | melds[at], taken, see);
            taken.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best(text: &str) -> Layout {
        Layout::best(&Card::parse_list(text).unwrap())
    }

    /// The nine can go with either: the layout takes the one that leaves less.
    #[test]
    fn a_card_that_two_melds_want_goes_where_it_saves_more() {
        let layout = best("7h 8h 9h 9s 9d Kc 2d");
        assert_eq!((layout.melds.len(), layout.loose_points()), (1, 27));
        let layout = best("6h 7h 8h 9h 9s 9d 9c");
        assert_eq!((layout.melds.len(), layout.loose_points()), (2, 0));
    }

    #[test]
    fn an_ace_is_low() {
        assert_eq!(best("As 2s 3s").loose_points(), 0);
        assert_eq!(best("Qs Ks As").loose_points(), 21);
    }
}
