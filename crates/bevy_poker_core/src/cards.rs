//! The cards of [`bevy_cards_core`], and their form in the rules engine.

pub use bevy_cards_core::cards::*;

pub(crate) fn to_engine(card: Card) -> chironaut::Card {
    use chironaut::{Rank as R, Suit as S};
    let suit = match card.suit {
        Suit::Clubs => S::Clubs,
        Suit::Diamonds => S::Diamonds,
        Suit::Hearts => S::Hearts,
        Suit::Spades => S::Spades,
    };
    let rank = match card.rank {
        Rank::Two => R::Two,
        Rank::Three => R::Three,
        Rank::Four => R::Four,
        Rank::Five => R::Five,
        Rank::Six => R::Six,
        Rank::Seven => R::Seven,
        Rank::Eight => R::Eight,
        Rank::Nine => R::Nine,
        Rank::Ten => R::Ten,
        Rank::Jack => R::Jack,
        Rank::Queen => R::Queen,
        Rank::King => R::King,
        Rank::Ace => R::Ace,
    };
    chironaut::Card::new(rank, suit)
}

pub(crate) fn from_engine(card: chironaut::Card) -> Card {
    use chironaut::{Rank as R, Suit as S};
    let suit = match card.suit {
        S::Clubs => Suit::Clubs,
        S::Diamonds => Suit::Diamonds,
        S::Hearts => Suit::Hearts,
        S::Spades => Suit::Spades,
    };
    let rank = match card.rank {
        R::Two => Rank::Two,
        R::Three => Rank::Three,
        R::Four => Rank::Four,
        R::Five => Rank::Five,
        R::Six => Rank::Six,
        R::Seven => Rank::Seven,
        R::Eight => Rank::Eight,
        R::Nine => Rank::Nine,
        R::Ten => Rank::Ten,
        R::Jack => Rank::Jack,
        R::Queen => Rank::Queen,
        R::King => Rank::King,
        R::Ace => Rank::Ace,
    };
    Card::new(rank, suit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_comes_back_from_the_engine() {
        for card in full_deck() {
            assert_eq!(from_engine(to_engine(card)), card);
        }
    }
}
