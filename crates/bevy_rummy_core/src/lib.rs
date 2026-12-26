//! Rummy, without Bevy.
//!
//! Two to four players. At a turn a player draws, from the stock or the top
//! of the thrown cards, and then throws a card. Cards go together in melds:
//! three or more of a rank, or of a suit in a row. A player whose loose cards
//! are few enough points after the throw can lay the hand down. Then every
//! hand is shown, and the fewest loose points win the difference from each of
//! the others. The first player to the target wins the game.
//!
//! The seed and the moves decide the game: it reads no clock and no other
//! chance.

pub mod house;
pub mod melds;

use bevy_cards_core::cards::full_deck;
use bevy_cards_core::dice;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

pub use bevy_cards_core::cards::{Card, Rank, Suit};
pub use house::HousePlayer;
pub use melds::{points, Layout};

/// A player's place at the table.
pub type Player = usize;

/// What a hand with no loose card wins more.
pub const CLEAN: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RummyMove {
    /// Take the top card of the stock.
    DrawStock,
    /// Take the card that was thrown last.
    TakeThrown,
    /// Throw a card, and lay the hand down if `lay_down`.
    Throw { card: Card, lay_down: bool },
}

/// Why a move is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NotYourTurn,
    /// A player draws first, and then throws.
    NotNow,
    NotYourCard,
    /// The card taken from the thrown ones cannot go straight back.
    JustTaken,
    /// The loose cards are too many points to lay down.
    TooManyPoints,
}

/// One thing that happened, in order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RummyEvent {
    /// Each player has a new hand, and one card is thrown to begin.
    Dealt { cards: usize, first: Card },
    /// `card` is known to `player` alone.
    Drew { player: Player, card: Card },
    TookThrown { player: Player, card: Card },
    Threw { player: Player, card: Card },
    /// The stock ran out: the thrown cards are the stock again, but the last.
    Turned,
    LaidDown { player: Player },
    /// The stock ran out once more: every hand is shown as it is.
    RanOut,
    /// The deal is won: the points that `winner` wins.
    Won { winner: Player, points: u32, clean: bool },
    Over { winner: Player },
}

/// Where the game waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Draw { player: Player },
    /// `taken` is the card that `player` took from the thrown ones.
    Throw { player: Player, taken: Option<Card> },
    /// The hands are shown. [`Rummy::deal`] goes on.
    Shown { winner: Player },
    Over { winner: Player },
}

/// A game of rummy: its whole state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rummy {
    hands: Vec<Vec<Card>>,
    /// The next card is the last.
    stock: Vec<Card>,
    /// The last card is on the top.
    thrown: Vec<Card>,
    scores: Vec<u32>,
    phase: Phase,
    deal: u32,
    /// Whether the thrown cards have been the stock in this deal.
    turned: bool,
    target: u32,
    seed: u64,
}

impl Rummy {
    /// A game for `players` (two to four) to `target` points. Its first hands
    /// are dealt.
    pub fn new(players: usize, seed: u64, target: u32) -> (Self, Vec<RummyEvent>) {
        let players = players.clamp(2, 4);
        let mut game = Self {
            hands: vec![Vec::new(); players],
            stock: Vec::new(),
            thrown: Vec::new(),
            scores: vec![0; players],
            phase: Phase::Shown { winner: 0 },
            deal: 0,
            turned: false,
            target: target.max(1),
            seed,
        };
        let events = game.deal();
        (game, events)
    }

    /// Deal the next hands, once the last are shown. The player who follows
    /// the last one to begin begins.
    pub fn deal(&mut self) -> Vec<RummyEvent> {
        if !matches!(self.phase, Phase::Shown { .. }) {
            return Vec::new();
        }
        let mut deck = full_deck();
        dice::shuffle(&mut self.stream(0), &mut deck);
        let each = self.hand_size();
        for hand in &mut self.hands {
            *hand = deck.split_off(deck.len() - each);
        }
        let first = deck.pop().expect("a deck has more cards than the hands");
        self.thrown = vec![first];
        self.stock = deck;
        self.turned = false;
        self.phase = Phase::Draw { player: self.deal as usize % self.players() };
        self.deal += 1;
        vec![RummyEvent::Dealt { cards: each, first }]
    }

    /// Chance for this deal, apart from that of every other use.
    fn stream(&self, use_of: u64) -> ChaCha8Rng {
        let mut stream = ChaCha8Rng::seed_from_u64(self.seed);
        stream.set_stream(u64::from(self.deal) * 4 + use_of);
        stream
    }

    pub fn players(&self) -> usize {
        self.hands.len()
    }

    /// The cards of a hand: ten for two players, seven for more.
    pub fn hand_size(&self) -> usize {
        if self.players() == 2 { 10 } else { 7 }
    }

    /// The most loose points with which a hand can be laid down.
    pub fn most_to_lay_down(&self) -> u32 {
        if self.players() == 2 { 10 } else { 7 }
    }

    pub fn target(&self) -> u32 {
        self.target
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Whether the hands lie open on the table.
    pub fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Shown { .. } | Phase::Over { .. })
    }

    /// The player whose move the game waits for.
    pub fn to_move(&self) -> Option<Player> {
        match self.phase {
            Phase::Draw { player } | Phase::Throw { player, .. } => Some(player),
            _ => None,
        }
    }

    pub fn winner(&self) -> Option<Player> {
        if let Phase::Over { winner } = self.phase { Some(winner) } else { None }
    }

    /// The hands dealt so far, this one included.
    pub fn deals(&self) -> u32 {
        self.deal
    }

    pub fn hand(&self, player: Player) -> &[Card] {
        self.hands.get(player).map_or(&[], Vec::as_slice)
    }

    pub fn stock(&self) -> usize {
        self.stock.len()
    }

    pub fn thrown(&self) -> &[Card] {
        &self.thrown
    }

    pub fn scores(&self) -> &[u32] {
        &self.scores
    }

    /// The loose points that `player` has left after throwing `card`.
    pub fn after_throwing(&self, player: Player, card: Card) -> u32 {
        let rest: Vec<Card> = self.hand(player).iter().copied().filter(|held| *held != card).collect();
        Layout::best(&rest).loose_points()
    }

    /// Whether `player` can throw `card` and lay the hand down.
    pub fn can_lay_down(&self, player: Player, card: Card) -> bool {
        self.check(player, RummyMove::Throw { card, lay_down: true }).is_ok()
    }

    /// Whether the rules allow the move.
    pub fn check(&self, by: Player, what: RummyMove) -> Result<(), Refused> {
        if self.to_move() != Some(by) {
            return Err(Refused::NotYourTurn);
        }
        match (self.phase, what) {
            (Phase::Draw { .. }, RummyMove::DrawStock | RummyMove::TakeThrown) => Ok(()),
            (Phase::Throw { taken, .. }, RummyMove::Throw { card, lay_down }) => {
                if !self.hands[by].contains(&card) {
                    Err(Refused::NotYourCard)
                } else if taken == Some(card) {
                    Err(Refused::JustTaken)
                } else if lay_down && self.after_throwing(by, card) > self.most_to_lay_down() {
                    Err(Refused::TooManyPoints)
                } else {
                    Ok(())
                }
            }
            _ => Err(Refused::NotNow),
        }
    }

    /// Make a move. A refused move changes nothing.
    pub fn play(&mut self, by: Player, what: RummyMove) -> Result<Vec<RummyEvent>, Refused> {
        self.check(by, what)?;
        let mut events = Vec::new();
        match what {
            RummyMove::DrawStock => {
                let card = self.stock.pop().expect("the stock is filled before a turn begins");
                self.hands[by].push(card);
                self.phase = Phase::Throw { player: by, taken: None };
                events.push(RummyEvent::Drew { player: by, card });
            }
            RummyMove::TakeThrown => {
                let card = self.thrown.pop().expect("a card is thrown before a turn begins");
                self.hands[by].push(card);
                self.phase = Phase::Throw { player: by, taken: Some(card) };
                events.push(RummyEvent::TookThrown { player: by, card });
            }
            RummyMove::Throw { card, lay_down } => {
                self.hands[by].retain(|held| *held != card);
                self.thrown.push(card);
                events.push(RummyEvent::Threw { player: by, card });
                if lay_down {
                    events.push(RummyEvent::LaidDown { player: by });
                    self.show(Some(by), &mut events);
                } else {
                    self.next_turn(by, &mut events);
                }
            }
        }
        Ok(events)
    }

    fn next_turn(&mut self, after: Player, events: &mut Vec<RummyEvent>) {
        if self.stock.is_empty() {
            if self.turned {
                events.push(RummyEvent::RanOut);
                self.show(None, events);
                return;
            }
            let top = self.thrown.pop().expect("a card was thrown");
            self.stock = std::mem::replace(&mut self.thrown, vec![top]);
            let mut stream = self.stream(1);
            dice::shuffle(&mut stream, &mut self.stock);
            self.turned = true;
            events.push(RummyEvent::Turned);
        }
        self.phase = Phase::Draw { player: (after + 1) % self.players() };
    }

    /// Show every hand, and give the deal to the fewest loose points. A
    /// player who laid down loses to an equal hand, but not with no point.
    fn show(&mut self, laid: Option<Player>, events: &mut Vec<RummyEvent>) {
        let loose: Vec<u32> = self.hands.iter().map(|hand| Layout::best(hand).loose_points()).collect();
        let least = *loose.iter().min().expect("there are players");
        let mut level = (0..self.players()).filter(|&player| loose[player] == least);
        let clean = laid.filter(|&player| loose[player] == 0);
        let winner = clean
            .or_else(|| level.clone().find(|&player| Some(player) != laid))
            .or_else(|| level.next())
            .expect("somebody has the fewest");
        let bonus = if clean.is_some() { CLEAN } else { 0 };
        let points = loose.iter().map(|each| each - least).sum::<u32>() + bonus;
        self.scores[winner] += points;
        events.push(RummyEvent::Won { winner, points, clean: clean.is_some() });
        self.phase = if self.scores[winner] >= self.target {
            events.push(RummyEvent::Over { winner });
            Phase::Over { winner }
        } else {
            Phase::Shown { winner }
        };
    }

    /// The game as `viewer` may see it: every hidden card is one card, and
    /// there is no seed. The hands are open once they are shown.
    pub fn seen_by(&self, viewer: Option<Player>) -> Self {
        let back = Card::from_index(0).expect("the deck has a first card");
        let open = self.is_open();
        let mut seen = self.clone();
        seen.seed = 0;
        seen.stock.fill(back);
        for (player, hand) in seen.hands.iter_mut().enumerate() {
            if !open && Some(player) != viewer {
                hand.fill(back);
            }
        }
        seen
    }

    /// Put `hand` in the place of `player`'s in a game that [`Self::seen_by`]
    /// has hidden: a view that is told one hand apart from the table.
    pub fn show_hand(&mut self, player: Player, hand: &[Card]) {
        if let Some(held) = self.hands.get_mut(player) {
            *held = hand.to_vec();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(text: &str) -> Vec<Card> {
        Card::parse_list(text).unwrap()
    }

    fn all_cards(game: &Rummy) -> usize {
        game.hands.iter().map(Vec::len).sum::<usize>() + game.stock.len() + game.thrown.len()
    }

    /// Every game that the house plays ends, keeps the whole deck, and is the
    /// same game again from the same seed.
    #[test]
    fn a_game_ends_with_the_whole_deck_and_replays_from_its_seed() {
        let play = |players: usize, seed: u64| {
            let (mut game, mut log) = Rummy::new(players, seed, 60);
            let mut house: Vec<HousePlayer> = (0..players).map(|seat| HousePlayer::new(seed ^ seat as u64, 0.2 * seat as f32)).collect();
            let mut moves = 0;
            while game.winner().is_none() {
                match game.to_move() {
                    Some(player) => {
                        let choice = house[player].choose(&game.seen_by(Some(player)), player);
                        log.extend(game.play(player, choice).expect("the house keeps the rules"));
                    }
                    None => log.extend(game.deal()),
                }
                assert_eq!(all_cards(&game), 52);
                moves += 1;
                assert!(moves < 20_000, "seed {seed} never ends");
            }
            (game, log)
        };
        let mut laid = 0;
        for players in 2..=4 {
            for seed in 0..12 {
                let (game, log) = play(players, seed);
                assert!(game.scores()[game.winner().unwrap()] >= 60);
                laid += log.iter().filter(|event| matches!(event, RummyEvent::LaidDown { .. })).count();
                assert_eq!(play(players, seed).1, log);
            }
        }
        assert!(laid > 36, "the house lays hands down: {laid}");
    }

    /// Two players at a throw, the first to move.
    fn at_a_throw(first: &str, second: &str) -> Rummy {
        let (mut game, _) = Rummy::new(2, 1, 100);
        game.hands = vec![hand(first), hand(second)];
        game.phase = Phase::Throw { player: 0, taken: None };
        game
    }

    #[test]
    fn who_lays_down_wins_the_difference_and_loses_to_an_equal_hand() {
        let throw = |card: &str| RummyMove::Throw { card: Card::parse(card).unwrap(), lay_down: true };
        let mut game = at_a_throw("5c 5d 5h 6s 7s 8s 2c 2d 3h Ks", "9c 9d 9h Js Qs Ks 4c 4d 6h");
        let events = game.play(0, throw("Ks")).unwrap();
        assert_eq!(events.last(), Some(&RummyEvent::Won { winner: 0, points: 7, clean: false }));
        let mut game = at_a_throw("5c 5d 5h 6s 7s 8s 2c 2d 3h Ks", "9c 9d 9h Js Qs Ks Ac 6h");
        game.play(0, throw("Ks")).unwrap();
        assert_eq!(game.phase(), Phase::Shown { winner: 1 });
        let mut game = at_a_throw("5c 5d 5h 6s 7s 8s Ks", "9c 9d 9h Js Qs Ks");
        let events = game.play(0, throw("Ks")).unwrap();
        assert_eq!(events.last(), Some(&RummyEvent::Won { winner: 0, points: CLEAN, clean: true }));
    }

    #[test]
    fn a_move_out_of_its_time_is_refused() {
        let mut game = at_a_throw("5c 5d 5h Ks Qs Jd", "9c");
        let throw = |card: &str, lay_down| RummyMove::Throw { card: Card::parse(card).unwrap(), lay_down };
        assert_eq!(game.play(1, throw("9c", false)), Err(Refused::NotYourTurn));
        assert_eq!(game.play(0, RummyMove::DrawStock), Err(Refused::NotNow));
        assert_eq!(game.play(0, throw("9c", false)), Err(Refused::NotYourCard));
        assert_eq!(game.play(0, throw("Ks", true)), Err(Refused::TooManyPoints));
        game.phase = Phase::Throw { player: 0, taken: Some(Card::parse("Ks").unwrap()) };
        assert_eq!(game.play(0, throw("Ks", false)), Err(Refused::JustTaken));
    }

    #[test]
    fn a_player_sees_its_own_hand_only_until_the_hands_are_shown() {
        let (game, _) = Rummy::new(3, 5, 60);
        let seen = game.seen_by(Some(1));
        assert_eq!(seen.hand(1), game.hand(1));
        assert!(seen.hand(0).iter().chain(seen.hand(2)).chain(&seen.stock).all(|card| *card == Card::from_index(0).unwrap()));
        assert_eq!(seen.thrown(), game.thrown());
    }
}
