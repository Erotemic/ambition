//! The card game War, without Bevy.
//!
//! The deck is split between the players. In each battle every player turns
//! up a top card, and the highest rank takes them all. Players who tie for
//! the highest go to war: each lays up to three cards face down and turns up
//! one more. The game ends when one player holds the deck, or after a set
//! number of battles, when the most cards win.
//!
//! No player decides anything, so the seed decides the game. A caller asks
//! for one battle at a time ([`War::battle`]) and presents its events at its
//! own pace.

use std::collections::VecDeque;

use bevy_cards_core::cards::full_deck;
use bevy_cards_core::dice;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

pub use bevy_cards_core::cards::{Card, Rank, Suit};

/// A player's place at the table.
pub type Player = usize;

/// The cards each player lays face down in a war, when it has them.
pub const FACE_DOWN: usize = 3;

/// One thing that happened, in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarEvent {
    BattleStarted { battle: u32 },
    /// A player turned up its top card.
    TurnedUp { player: Player, card: Card },
    /// These players tied for the highest card.
    War { players: Vec<Player> },
    /// A player laid cards face down.
    LaidDown { player: Player, count: usize },
    /// The winner of the battle took every card on the table.
    Took { player: Player, cards: usize },
    /// A player has no cards left.
    Out { player: Player },
    Over { winner: Player },
}

/// A game of War. Its whole state: the same seed and the same calls give the
/// same game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct War {
    /// Each player's pile, top first.
    piles: Vec<VecDeque<Card>>,
    battle: u32,
    /// The game ends after this many battles, when the piles then differ.
    limit: Option<u32>,
    winner: Option<Player>,
    seed: u64,
}

impl War {
    /// Deal the deck to `players` (two to four), one card at a time.
    pub fn new(players: usize, seed: u64, limit: Option<u32>) -> Self {
        let players = players.clamp(2, 4);
        let mut deck = full_deck();
        dice::shuffle(&mut ChaCha8Rng::seed_from_u64(seed), &mut deck);
        // An equal share for each: a card over is left in the box.
        let share = deck.len() / players;
        let piles = (0..players).map(|player| deck.iter().skip(player).step_by(players).take(share).copied().collect()).collect();
        Self { piles, battle: 0, limit, winner: None, seed }
    }

    /// A game as one sees it who may not see the cards: piles of `counts`
    /// cards that are all one card, and no seed. It is for a view, and its
    /// next battle means nothing.
    pub fn face_down(counts: &[usize], battle: u32, limit: Option<u32>, winner: Option<Player>) -> Self {
        let back = Card::from_index(0).expect("the deck has a first card");
        let piles = counts.iter().map(|&count| std::iter::repeat_n(back, count).collect()).collect();
        Self { piles, battle, limit, winner, seed: 0 }
    }

    pub fn players(&self) -> usize {
        self.piles.len()
    }

    /// How many cards `player` holds.
    pub fn count(&self, player: Player) -> usize {
        self.piles.get(player).map_or(0, VecDeque::len)
    }

    pub fn battles(&self) -> u32 {
        self.battle
    }

    /// The most battles there are, unless the piles are then level.
    pub fn limit(&self) -> Option<u32> {
        self.limit
    }

    pub fn winner(&self) -> Option<Player> {
        self.winner
    }

    /// Play one battle, with each war it brings. No events once the game is
    /// over.
    pub fn battle(&mut self) -> Vec<WarEvent> {
        if self.winner.is_some() {
            return Vec::new();
        }
        self.battle += 1;
        let mut events = vec![WarEvent::BattleStarted { battle: self.battle }];
        let mut table: Vec<Card> = Vec::new();
        let mut fighting: Vec<Player> = (0..self.players()).filter(|&player| self.count(player) > 0).collect();
        let before = fighting.clone();
        let taker = loop {
            // A player whose pile ran out in this battle has no card to turn
            // up, and is out of the war. When no one has, the first of them
            // takes the table: the cards must go to someone.
            let able: Vec<Player> = fighting.iter().copied().filter(|&player| self.count(player) > 0).collect();
            match able[..] {
                [] => break fighting[0],
                [last] if fighting.len() > 1 => break last,
                _ => {}
            }
            let mut turned: Vec<(Player, Card)> = Vec::new();
            for &player in &able {
                let card = self.piles[player].pop_front().expect("this player holds a card");
                events.push(WarEvent::TurnedUp { player, card });
                table.push(card);
                turned.push((player, card));
            }
            let highest = turned.iter().map(|(_, card)| card.rank).max().expect("somebody turned up a card");
            let tied: Vec<Player> = turned.iter().filter(|(_, card)| card.rank == highest).map(|(player, _)| *player).collect();
            if let [winner] = tied[..] {
                break winner;
            }
            events.push(WarEvent::War { players: tied.clone() });
            for &player in &tied {
                // Keep one card to turn up.
                let count = self.count(player).saturating_sub(1).min(FACE_DOWN);
                table.extend(self.piles[player].drain(..count));
                if count > 0 {
                    events.push(WarEvent::LaidDown { player, count });
                }
            }
            fighting = tied;
        };
        // In a fixed order the same cards can go round for ever.
        let mut stream = ChaCha8Rng::seed_from_u64(self.seed);
        stream.set_stream(u64::from(self.battle));
        dice::shuffle(&mut stream, &mut table);
        events.push(WarEvent::Took { player: taker, cards: table.len() });
        self.piles[taker].extend(table);
        events.extend(before.into_iter().filter(|&player| self.count(player) == 0).map(|player| WarEvent::Out { player }));
        self.winner = self.decided();
        events.extend(self.winner.map(|winner| WarEvent::Over { winner }));
        events
    }

    fn decided(&self) -> Option<Player> {
        let most = self.piles.iter().map(VecDeque::len).max()?;
        let mut leaders = (0..self.players()).filter(|&player| self.count(player) == most);
        let leader = leaders.next()?;
        let alone = (0..self.players()).all(|player| player == leader || self.count(player) == 0);
        let time = self.limit.is_some_and(|limit| self.battle >= limit) && leaders.next().is_none();
        (alone || time).then_some(leader)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(players: usize, seed: u64, limit: Option<u32>) -> (War, Vec<WarEvent>) {
        let mut war = War::new(players, seed, limit);
        let all: usize = (0..players).map(|player| war.count(player)).sum();
        let mut log = Vec::new();
        while war.winner().is_none() {
            log.extend(war.battle());
            assert_eq!((0..players).map(|player| war.count(player)).sum::<usize>(), all, "a card was lost or made");
            assert!(war.battles() < 20_000, "seed {seed} never ends");
        }
        (war, log)
    }

    /// Every deal ends, keeps its cards, and is the same game again from the
    /// same seed.
    #[test]
    fn a_war_ends_with_every_card_and_replays_from_its_seed() {
        for players in 2..=4 {
            for seed in 0..60 {
                let (war, log) = play(players, seed, None);
                let winner = war.winner().unwrap();
                assert_eq!(war.count(winner), 52 / players * players);
                assert_eq!(play(players, seed, None).1, log);
            }
        }
    }

    #[test]
    fn a_short_war_goes_to_the_most_cards() {
        let (war, _) = play(3, 4, Some(12));
        let winner = war.winner().unwrap();
        assert!(war.battles() >= 12);
        assert!((0..3).all(|player| player == winner || war.count(player) < war.count(winner)));
    }

    /// Equal cards go to war: three down, one up, and the second card decides.
    #[test]
    fn a_tie_is_settled_by_the_next_card_up() {
        let hand = |text: &str| Card::parse_list(text).unwrap().into_iter().collect::<VecDeque<_>>();
        let mut war = War { piles: vec![hand("9h 2c 3c 4c Kd 5h"), hand("9s 2d 3d 4d Qd 5s")], battle: 0, limit: None, winner: None, seed: 1 };
        let events = war.battle();
        assert!(events.contains(&WarEvent::War { players: vec![0, 1] }));
        assert!(events.contains(&WarEvent::LaidDown { player: 1, count: 3 }));
        assert!(events.contains(&WarEvent::Took { player: 0, cards: 10 }));
        assert_eq!((war.count(0), war.count(1)), (11, 1));
    }

    /// The last card of a player who ties is its card in the war, and it can
    /// win no more: the other takes the table.
    #[test]
    fn a_player_with_no_card_for_the_war_loses_it() {
        let hand = |text: &str| Card::parse_list(text).unwrap().into_iter().collect::<VecDeque<_>>();
        let mut war = War { piles: vec![hand("9h"), hand("9s 2d")], battle: 0, limit: None, winner: None, seed: 1 };
        let events = war.battle();
        assert_eq!(events.last(), Some(&WarEvent::Over { winner: 1 }));
        assert!(events.contains(&WarEvent::Out { player: 0 }));
    }
}
