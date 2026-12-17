//! Cards, ranks, suits and the standard deck.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A suit. The order is the conventional bridge order; it decides nothing in
/// Hold'em, where suits never break ties.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Suit {
    Clubs,
    Diamonds,
    Hearts,
    Spades,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades];

    /// The one-letter code: `c`, `d`, `h`, `s`.
    pub fn letter(self) -> char {
        match self {
            Suit::Clubs => 'c',
            Suit::Diamonds => 'd',
            Suit::Hearts => 'h',
            Suit::Spades => 's',
        }
    }

    pub fn symbol(self) -> char {
        match self {
            Suit::Clubs => '♣',
            Suit::Diamonds => '♦',
            Suit::Hearts => '♥',
            Suit::Spades => '♠',
        }
    }

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Diamonds | Suit::Hearts)
    }

    pub fn index(self) -> u8 {
        self as u8
    }
}

/// A rank. The discriminant is the rank's value, with the ace high (14).
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rank {
    Two = 2,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

impl Rank {
    pub const ALL: [Rank; 13] = [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    /// 2 to 14.
    pub fn value(self) -> u8 {
        self as u8
    }

    pub fn from_value(value: u8) -> Option<Rank> {
        Rank::ALL.get(usize::from(value.checked_sub(2)?)).copied()
    }

    /// `2`..`9`, `T`, `J`, `Q`, `K`, `A`.
    pub fn letter(self) -> char {
        match self {
            Rank::Ten => 'T',
            Rank::Jack => 'J',
            Rank::Queen => 'Q',
            Rank::King => 'K',
            Rank::Ace => 'A',
            other => char::from(b'0' + other.value()),
        }
    }

    /// The rank as a card face prints it: `10` for ten.
    pub fn face(self) -> &'static str {
        const FACES: [&str; 13] = ["2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A"];
        FACES[usize::from(self.value() - 2)]
    }

    /// The singular name: "Queen".
    pub fn name(self) -> &'static str {
        const NAMES: [&str; 13] =
            ["Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Jack", "Queen", "King", "Ace"];
        NAMES[usize::from(self.value() - 2)]
    }

    /// The plural name: "Queens", "Sixes".
    pub fn plural(self) -> &'static str {
        const NAMES: [&str; 13] = [
            "Twos", "Threes", "Fours", "Fives", "Sixes", "Sevens", "Eights", "Nines", "Tens", "Jacks", "Queens", "Kings",
            "Aces",
        ];
        NAMES[usize::from(self.value() - 2)]
    }
}

/// A playing card.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Card {
    pub rank: Rank,
    pub suit: Suit,
}

impl Card {
    pub const fn new(rank: Rank, suit: Suit) -> Self {
        Self { rank, suit }
    }

    /// 0..52: suit-major, rank-minor. A stable index for atlases and sets.
    pub fn index(self) -> u8 {
        self.suit.index() * 13 + (self.rank.value() - 2)
    }

    pub fn from_index(index: u8) -> Option<Card> {
        if index >= 52 {
            return None;
        }
        Some(Card::new(Rank::ALL[usize::from(index % 13)], Suit::ALL[usize::from(index / 13)]))
    }

    /// Parse `As`, `Td`, `10h`, `9c` (case-insensitive).
    pub fn parse(text: &str) -> Option<Card> {
        let text = text.trim();
        let (rank, suit) = text.split_at(text.len().checked_sub(1)?);
        let rank = match rank.to_ascii_uppercase().as_str() {
            "A" => Rank::Ace,
            "K" => Rank::King,
            "Q" => Rank::Queen,
            "J" => Rank::Jack,
            "T" | "10" => Rank::Ten,
            digit => Rank::from_value(digit.parse().ok()?)?,
        };
        let suit = match suit.to_ascii_lowercase().as_str() {
            "c" | "♣" => Suit::Clubs,
            "d" | "♦" => Suit::Diamonds,
            "h" | "♥" => Suit::Hearts,
            "s" | "♠" => Suit::Spades,
            _ => return None,
        };
        Some(Card::new(rank, suit))
    }

    /// Parse a list such as `"As Kd 7h"`.
    pub fn parse_list(text: &str) -> Option<Vec<Card>> {
        text.split_whitespace().map(Card::parse).collect()
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.rank.letter(), self.suit.letter())
    }
}

/// The 52 cards in index order.
pub fn full_deck() -> Vec<Card> {
    (0..52).filter_map(Card::from_index).collect()
}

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
    fn indices_round_trip_and_parse() {
        for index in 0..52 {
            let card = Card::from_index(index).unwrap();
            assert_eq!(card.index(), index);
            assert_eq!(Card::parse(&card.to_string()), Some(card));
            assert_eq!(from_engine(to_engine(card)), card);
        }
        assert_eq!(Card::parse("10h"), Some(Card::new(Rank::Ten, Suit::Hearts)));
        assert_eq!(Card::parse("1h"), None);
        assert_eq!(Card::parse("Ax"), None);
    }
}
