//! Hand values: the best five of up to seven cards, their order, and their names.
//!
//! The rules engine awards pots with its own evaluator. This one exists for what
//! the engine does not give: a hand's NAME ("Two Pair, Kings and Sevens"), its
//! best five cards for the showdown's emphasis, a description of an incomplete
//! hand for the player, and evaluations fast enough for the computer players'
//! equity estimates (no allocation per evaluation). A test compares its order
//! with the engine's on random hands, so the name shown is the hand that won.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

use crate::cards::{Card, Rank, Suit};

/// The kind of a five-card hand, weakest first.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HandCategory {
    HighCard,
    Pair,
    TwoPair,
    ThreeOfAKind,
    Straight,
    Flush,
    FullHouse,
    FourOfAKind,
    StraightFlush,
}

impl HandCategory {
    pub fn name(self) -> &'static str {
        match self {
            HandCategory::HighCard => "High Card",
            HandCategory::Pair => "Pair",
            HandCategory::TwoPair => "Two Pair",
            HandCategory::ThreeOfAKind => "Three of a Kind",
            HandCategory::Straight => "Straight",
            HandCategory::Flush => "Flush",
            HandCategory::FullHouse => "Full House",
            HandCategory::FourOfAKind => "Four of a Kind",
            HandCategory::StraightFlush => "Straight Flush",
        }
    }
}

/// The value of the best five cards: comparable, nameable, and holding the
/// five cards themselves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandValue {
    pub category: HandCategory,
    /// The ranks that decide ties, most significant first.
    pub ranks: Vec<Rank>,
    /// The five cards that make the hand, in the order `ranks` reads them.
    pub best_five: Vec<Card>,
}

impl HandValue {
    /// A single number with the same order as the value.
    pub fn score(&self) -> u32 {
        score_of(self.category, &self.ranks)
    }

    /// "Two Pair, Kings and Sevens", "Flush, Ace high", "Royal Flush".
    pub fn describe(&self) -> String {
        let r = |i: usize| self.ranks[i];
        match self.category {
            HandCategory::HighCard => format!("{} High", r(0).name()),
            HandCategory::Pair => format!("Pair of {}", r(0).plural()),
            HandCategory::TwoPair => format!("Two Pair, {} and {}", r(0).plural(), r(1).plural()),
            HandCategory::ThreeOfAKind => format!("Three {}", r(0).plural()),
            HandCategory::Straight => format!("Straight, {} High", r(0).name()),
            HandCategory::Flush => format!("Flush, {} High", r(0).name()),
            HandCategory::FullHouse => format!("Full House, {} over {}", r(0).plural(), r(1).plural()),
            HandCategory::FourOfAKind => format!("Four {}", r(0).plural()),
            HandCategory::StraightFlush if r(0) == Rank::Ace => "Royal Flush".to_owned(),
            HandCategory::StraightFlush => format!("Straight Flush, {} High", r(0).name()),
        }
    }
}

impl PartialOrd for HandValue {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HandValue {
    fn cmp(&self, other: &Self) -> Ordering {
        self.score().cmp(&other.score())
    }
}

fn score_of(category: HandCategory, ranks: &[Rank]) -> u32 {
    let mut score = (category as u32) << 20;
    for (i, rank) in ranks.iter().take(5).enumerate() {
        score |= u32::from(rank.value()) << (16 - 4 * i);
    }
    score
}

/// The value of the best five of `cards` (five to seven cards), or `None` for
/// fewer than five.
pub fn best_hand(cards: &[Card]) -> Option<HandValue> {
    let (category, ranks, suit) = classify(cards)?;
    Some(HandValue { category, best_five: pick_five(cards, category, &ranks, suit), ranks })
}

/// Only the score of [`best_hand`], with no allocation: for equity estimates.
pub fn score(cards: &[Card]) -> u32 {
    match classify_fast(cards) {
        Some((category, ranks, len)) => score_of(category, &ranks[..len]),
        None => 0,
    }
}


fn classify(cards: &[Card]) -> Option<(HandCategory, Vec<Rank>, Option<Suit>)> {
    let (category, ranks, len) = classify_fast(cards)?;
    let suit = matches!(category, HandCategory::Flush | HandCategory::StraightFlush).then(|| flush_suit(cards)).flatten();
    Some((category, ranks[..len].to_vec(), suit))
}

fn flush_suit(cards: &[Card]) -> Option<Suit> {
    let mut counts = [0u8; 4];
    for card in cards {
        counts[usize::from(card.suit.index())] += 1;
    }
    Suit::ALL.into_iter().find(|suit| counts[usize::from(suit.index())] >= 5)
}

/// The top rank of the highest straight in a rank bitmask (bit `v` for value
/// `v`; the ace also counts as 1), if any.
fn straight_top(mask: u16) -> Option<u8> {
    let mask = if mask & (1 << 14) != 0 { mask | 0b10 } else { mask };
    (5..=14u8).rev().find(|&top| {
        let run = 0b11111u16 << (top - 4);
        mask & run == run
    })
}

fn classify_fast(cards: &[Card]) -> Option<(HandCategory, [Rank; 5], usize)> {
    if cards.len() < 5 {
        return None;
    }
    let mut counts = [0u8; 15];
    let mut suit_masks = [0u16; 4];
    let mut mask = 0u16;
    for card in cards {
        let v = card.rank.value();
        counts[usize::from(v)] += 1;
        suit_masks[usize::from(card.suit.index())] |= 1 << v;
        mask |= 1 << v;
    }
    let rank = |v: u8| Rank::from_value(v).expect("a value from a rank");
    let mut out = [Rank::Two; 5];

    // Straight flush and flush.
    if let Some(suit_mask) = suit_masks.iter().copied().find(|m| m.count_ones() >= 5) {
        if let Some(top) = straight_top(suit_mask) {
            out[0] = rank(top);
            return Some((HandCategory::StraightFlush, out, 1));
        }
        let mut n = 0;
        for v in (2..=14u8).rev() {
            if suit_mask & (1 << v) != 0 && n < 5 {
                out[n] = rank(v);
                n += 1;
            }
        }
        // A flush outranks everything below it, but quads and full houses beat
        // it: check those first only if they are possible (seven cards can
        // hold both a flush and a full house).
        if let Some(better) = quads_or_boat(&counts) {
            return Some(better);
        }
        return Some((HandCategory::Flush, out, 5));
    }
    if let Some(better) = quads_or_boat(&counts) {
        return Some(better);
    }
    if let Some(top) = straight_top(mask) {
        out[0] = rank(top);
        return Some((HandCategory::Straight, out, 1));
    }
    let mut trips = None;
    let mut pairs = [0u8; 3];
    let mut npairs = 0;
    for v in (2..=14u8).rev() {
        match counts[usize::from(v)] {
            3 if trips.is_none() => trips = Some(v),
            2 if npairs < 3 => {
                pairs[npairs] = v;
                npairs += 1;
            }
            _ => {}
        }
    }
    let kickers = |exclude: &[u8], out: &mut [Rank; 5], from: usize, want: usize| {
        let mut n = from;
        for v in (2..=14u8).rev() {
            if n >= from + want {
                break;
            }
            if counts[usize::from(v)] > 0 && !exclude.contains(&v) {
                out[n] = rank(v);
                n += 1;
            }
        }
    };
    if let Some(t) = trips {
        out[0] = rank(t);
        kickers(&[t], &mut out, 1, 2);
        return Some((HandCategory::ThreeOfAKind, out, 3));
    }
    if npairs >= 2 {
        out[0] = rank(pairs[0]);
        out[1] = rank(pairs[1]);
        kickers(&[pairs[0], pairs[1]], &mut out, 2, 1);
        return Some((HandCategory::TwoPair, out, 3));
    }
    if npairs == 1 {
        out[0] = rank(pairs[0]);
        kickers(&[pairs[0]], &mut out, 1, 3);
        return Some((HandCategory::Pair, out, 4));
    }
    kickers(&[], &mut out, 0, 5);
    Some((HandCategory::HighCard, out, 5))
}

fn quads_or_boat(counts: &[u8; 15]) -> Option<(HandCategory, [Rank; 5], usize)> {
    let rank = |v: u8| Rank::from_value(v).expect("a value from a rank");
    let mut out = [Rank::Two; 5];
    if let Some(q) = (2..=14u8).rev().find(|&v| counts[usize::from(v)] == 4) {
        out[0] = rank(q);
        out[1] = rank((2..=14u8).rev().find(|&v| v != q && counts[usize::from(v)] > 0)?);
        return Some((HandCategory::FourOfAKind, out, 2));
    }
    let t = (2..=14u8).rev().find(|&v| counts[usize::from(v)] == 3)?;
    let p = (2..=14u8).rev().find(|&v| v != t && counts[usize::from(v)] >= 2)?;
    out[0] = rank(t);
    out[1] = rank(p);
    Some((HandCategory::FullHouse, out, 2))
}

/// The five cards a value is made of, in the order its ranks read.
fn pick_five(cards: &[Card], category: HandCategory, ranks: &[Rank], suit: Option<Suit>) -> Vec<Card> {
    let mut pool: Vec<Card> = cards.to_vec();
    pool.sort_by(|a, b| b.rank.cmp(&a.rank).then(b.suit.cmp(&a.suit)));
    let mut picked = Vec::with_capacity(5);
    let take = |pool: &mut Vec<Card>, picked: &mut Vec<Card>, pred: &dyn Fn(&Card) -> bool, n: usize| {
        let mut taken = 0;
        pool.retain(|card| {
            if taken < n && pred(card) {
                picked.push(*card);
                taken += 1;
                false
            } else {
                true
            }
        });
    };
    match category {
        HandCategory::StraightFlush | HandCategory::Straight => {
            let top = ranks[0].value();
            let wanted: Vec<u8> = (0..5).map(|i| if top == 5 && i == 4 { 14 } else { top - i }).collect();
            for v in wanted {
                take(&mut pool, &mut picked, &|c: &Card| c.rank.value() == v && suit.is_none_or(|s| c.suit == s), 1);
            }
        }
        HandCategory::Flush => {
            for r in ranks {
                take(&mut pool, &mut picked, &|c: &Card| c.rank == *r && Some(c.suit) == suit, 1);
            }
        }
        _ => {
            let groups: &[usize] = match category {
                HandCategory::FourOfAKind => &[4, 1],
                HandCategory::FullHouse => &[3, 2],
                HandCategory::ThreeOfAKind => &[3, 1, 1],
                HandCategory::TwoPair => &[2, 2, 1],
                HandCategory::Pair => &[2, 1, 1, 1],
                _ => &[1, 1, 1, 1, 1],
            };
            for (r, n) in ranks.iter().zip(groups) {
                take(&mut pool, &mut picked, &|c: &Card| c.rank == *r, *n);
            }
        }
    }
    picked
}

/// What a player holds so far, in words, from their two cards and the board
/// (any length): "Pair of Queens", "Ace-King", "Flush draw" is not attempted.
/// Preflop it names the two cards ("Pocket Jacks", "Ace-King suited").
pub fn describe_holding(hole: &[Card], board: &[Card]) -> String {
    if board.is_empty() && hole.len() == 2 {
        let (a, b) = if hole[0].rank >= hole[1].rank { (hole[0], hole[1]) } else { (hole[1], hole[0]) };
        if a.rank == b.rank {
            return format!("Pocket {}", a.rank.plural());
        }
        let suited = if a.suit == b.suit { " suited" } else { "" };
        return format!("{}-{}{}", a.rank.name(), b.rank.name(), suited);
    }
    let all: Vec<Card> = hole.iter().chain(board).copied().collect();
    if let Some(value) = best_hand(&all) {
        return value.describe();
    }
    // Fewer than five cards: pairs and trips only.
    let mut counts = [0u8; 15];
    for card in &all {
        counts[usize::from(card.rank.value())] += 1;
    }
    let best = (2..=14u8).rev().max_by_key(|&v| (counts[usize::from(v)], v)).and_then(Rank::from_value);
    match best.map(|r| (r, counts[usize::from(r.value())])) {
        Some((r, 3)) => format!("Three {}", r.plural()),
        Some((r, 2)) => format!("Pair of {}", r.plural()),
        Some((r, _)) => format!("{} High", r.name()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(text: &str) -> HandValue {
        best_hand(&Card::parse_list(text).unwrap()).unwrap()
    }

    #[test]
    fn names_and_orders() {
        assert_eq!(hand("As Ks Qs Js Ts 2d 3c").describe(), "Royal Flush");
        assert_eq!(hand("5h 4h 3h 2h Ah Kd Kc").describe(), "Straight Flush, Five High");
        assert_eq!(hand("9c 9d 9h 9s 2d 3c 4h").describe(), "Four Nines");
        assert_eq!(hand("Kc Kd Kh 7s 7d 2c 3h").describe(), "Full House, Kings over Sevens");
        assert_eq!(hand("Kc Kd Kh 7s 7d 7c 3h").describe(), "Full House, Kings over Sevens");
        assert_eq!(hand("Ah 9h 7h 4h 2h Kd Qc").describe(), "Flush, Ace High");
        assert_eq!(hand("5d 4c 3h 2s Ac Kd Qh").describe(), "Straight, Five High");
        assert_eq!(hand("Qd Qc Qh 2s 9c 7d 3h").describe(), "Three Queens");
        assert_eq!(hand("Kd Kc 7h 7s 2c 2d Ah").describe(), "Two Pair, Kings and Sevens");
        assert_eq!(hand("Jd Jc 7h 4s 2c 9d Ah").describe(), "Pair of Jacks");
        assert_eq!(hand("Ad Jc 7h 4s 2c").describe(), "Ace High");
        assert!(hand("Ah 9h 7h 4h 2h") > hand("Ad Kd Qc Jh Ts"));
        assert!(hand("Kd Kc 7h 7s Ah") > hand("Kd Kc 7h 7s Qh"));
        let two_pair = hand("Kd Kc 7h 7s 2c 2d Ah");
        assert_eq!(two_pair.best_five.len(), 5);
        assert!(two_pair.best_five.contains(&Card::parse("Ah").unwrap()));
        assert!(!two_pair.best_five.iter().any(|c| c.rank == Rank::Two));
        let wheel = hand("5d 4c 3h 2s Ac Kd Qh");
        assert_eq!(wheel.best_five.last().map(|c| c.rank), Some(Rank::Ace));
    }

    #[test]
    fn holdings_in_words() {
        let hole = Card::parse_list("Jh Js").unwrap();
        assert_eq!(describe_holding(&hole, &[]), "Pocket Jacks");
        let hole = Card::parse_list("Kh As").unwrap();
        assert_eq!(describe_holding(&hole, &[]), "Ace-King");
        let hole = Card::parse_list("Kh Ah").unwrap();
        assert_eq!(describe_holding(&hole, &[]), "Ace-King suited");
        let board = Card::parse_list("Kd 7c 2s").unwrap();
        assert_eq!(describe_holding(&hole, &board), "Pair of Kings");
    }
}
