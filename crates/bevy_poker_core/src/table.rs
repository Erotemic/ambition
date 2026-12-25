//! The table: the authoritative state of a session of hands, the actions it
//! admits, and the ordered events each change produces.
//!
//! The rules (betting order, minimum raises, which raises reopen the action,
//! side pots and their award) are the engine's (`chironaut`). This module
//! seats the players, chooses the cards, asks the engine what is legal by
//! trying an action on a copy of the game, and reads each change back as
//! events. Nothing here waits for time: a caller drives the table one action
//! at a time and presents the events at its own pace.

use serde::{Deserialize, Serialize};

use chironaut::{Action as EngineAction, Game, GameStage};

use crate::cards::{from_engine, to_engine, Card};
use crate::deal::{deal_hand, AuthoredDeal, HandCards};
use crate::hand::{best_hand, HandValue};

/// Chips. Every quantity at the table is a whole number of chips.
pub type Chips = u32;

/// A seat's index at the table, `0..seats`.
pub type Seat = usize;

/// The blinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stakes {
    pub small_blind: Chips,
    pub big_blind: Chips,
}

/// One seat of a table: its name and the chips it sits down with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatConfig {
    pub name: String,
    pub stack: Chips,
}

/// When a session ends, besides one player holding every chip.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionLimits {
    /// The seats the session is about: its human players. None is a table
    /// of computer players.
    #[serde(default)]
    pub heroes: Vec<Seat>,
    /// End when every hero has no chips left.
    #[serde(default)]
    pub end_when_heroes_bust: bool,
    /// End after this many hands.
    #[serde(default)]
    pub max_hands: Option<u32>,
    /// Seats with no chips get new ones between hands, so one player who holds
    /// every chip is not the end.
    #[serde(default)]
    pub refills: bool,
    /// End when a hero holds at least this many chips between hands.
    #[serde(default)]
    pub hero_target: Option<Chips>,
}

/// Everything a table needs to start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableConfig {
    pub seats: Vec<SeatConfig>,
    pub stakes: Stakes,
    /// Decides every shuffle and every computer player's choices.
    pub seed: u64,
    /// The seat with the button on the first hand. `None`: seat 0.
    #[serde(default)]
    pub first_button: Option<Seat>,
    /// Authored cards for the first hands, in order: hand `i` uses entry `i`.
    #[serde(default)]
    pub deals: Vec<AuthoredDeal>,
    #[serde(default)]
    pub limits: SessionLimits,
}

/// A betting round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

/// What a player asks to do. Amounts are TOTALS for the street ("raise to").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerAction {
    Fold,
    Check,
    Call,
    /// Bet or raise so that this street's bet is `to` chips.
    RaiseTo(Chips),
    AllIn,
}

/// What a player did, as the table saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionKind {
    Fold,
    Check,
    Call,
    /// The first chips of a street.
    Bet,
    Raise,
}

/// The bounds of a bet or raise, as street totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaiseBounds {
    pub min_to: Chips,
    pub max_to: Chips,
}

/// What the seat to act may do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalActions {
    pub seat: Seat,
    /// The chips a call adds (0 when the seat can check). Never more than its
    /// stack: a call for less is an all-in call.
    pub to_call: Chips,
    pub can_check: bool,
    /// The street's bet the seat faces.
    pub current_bet: Chips,
    /// What the seat has put in this street.
    pub committed: Chips,
    pub stack: Chips,
    /// A bet or raise it may make (the top is all-in). `None` when it may not
    /// raise: no chips beyond a call, or an all-in for less did not reopen the
    /// action to it.
    pub raise: Option<RaiseBounds>,
    /// Whether the first chips of the street (a bet) or a raise.
    pub raise_is_bet: bool,
    /// Every chip in the middle, including this street's bets.
    pub pot: Chips,
}

impl LegalActions {
    pub fn allows(&self, action: PlayerAction) -> bool {
        match action {
            PlayerAction::Fold => true,
            PlayerAction::Check => self.can_check,
            PlayerAction::Call => !self.can_check,
            PlayerAction::RaiseTo(to) => self.raise.is_some_and(|r| (r.min_to..=r.max_to).contains(&to)),
            PlayerAction::AllIn => self.stack > 0 && (self.stack <= self.to_call || self.raise.is_some()),
        }
    }

    /// The street total an all-in makes.
    pub fn all_in_to(&self) -> Chips {
        self.committed + self.stack
    }

    /// A raise to `to`, clamped into the bounds; `None` when no raise is legal.
    pub fn clamp_raise(&self, to: Chips) -> Option<PlayerAction> {
        let r = self.raise?;
        let to = to.clamp(r.min_to, r.max_to);
        Some(if to == r.max_to { PlayerAction::AllIn } else { PlayerAction::RaiseTo(to) })
    }
}

/// A pot: its chips and the seats that can win it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pot {
    pub amount: Chips,
    pub eligible: Vec<Seat>,
}

/// Why a session ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionEnd {
    /// One seat holds every chip.
    LastStanding { winner: Seat },
    /// Every hero is out of chips.
    HeroesBusted,
    /// A seat got up: the first to ask, if several did in one hand.
    Left { seat: Seat },
    HandLimit,
    /// A hero holds the chip target.
    TargetReached { seat: Seat },
}

/// The end of a session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOutcome {
    pub end: SessionEnd,
    pub hands_played: u32,
    pub stacks: Vec<Chips>,
    /// Seats in the order they were eliminated, first out first.
    pub eliminated: Vec<Seat>,
}

/// One thing that happened at the table. Hole cards travel in
/// [`PokerEvent::HoleCards`]; [`PokerEvent::visible_to`] hides the ones a viewer
/// may not see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PokerEvent {
    HandStarted { hand: u32, button: Seat, small_blind: Seat, big_blind: Seat, stacks: Vec<Chips>, dealt_in: Vec<Seat> },
    BlindPosted { seat: Seat, amount: Chips, big: bool, all_in: bool },
    /// Two cards to a seat, in dealing order. `cards` is `None` when hidden.
    HoleCards { seat: Seat, cards: Option<[Card; 2]> },
    /// The seat to act, and what it may do.
    ToAct { legal: LegalActions },
    Acted { seat: Seat, kind: ActionKind, put_in: Chips, street_total: Chips, all_in: bool, stack: Chips },
    /// The street's bets go into the middle.
    BetsGathered { pots: Vec<Pot> },
    StreetDealt { street: Street, cards: Vec<Card> },
    /// Chips a seat put in that nobody matched go back to it.
    Returned { seat: Seat, amount: Chips },
    /// A seat shows its cards at showdown.
    Revealed { seat: Seat, cards: [Card; 2], hand: HandValue },
    /// A pot is paid to its winners. `hand` is the winning hand's value when the
    /// pot went to showdown.
    PotAwarded { pot: usize, amount: Chips, shares: Vec<(Seat, Chips)>, hand: Option<HandValue> },
    HandEnded { hand: u32, stacks: Vec<Chips> },
    Eliminated { seat: Seat, place: usize },
    SessionEnded { outcome: SessionOutcome },
}

impl PokerEvent {
    /// The event as `viewer` may see it: other seats' hole cards hidden.
    /// `None` shows everything (a spectator with the dealer's view).
    pub fn visible_to(&self, viewer: Option<Seat>) -> PokerEvent {
        match (self, viewer) {
            (PokerEvent::HoleCards { seat, .. }, Some(viewer)) if *seat != viewer => {
                PokerEvent::HoleCards { seat: *seat, cards: None }
            }
            _ => self.clone(),
        }
    }
}

/// Where the table is between calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TablePhase {
    /// No hand is live; `start_hand` deals the next.
    BetweenHands,
    /// A hand is live and `seat` must act.
    Acting { seat: Seat },
    Over(SessionOutcome),
}

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TableError {
    Config(String),
    NotYourTurn { seat: Seat, to_act: Option<Seat> },
    Illegal { seat: Seat, action: PlayerAction },
    WrongPhase(&'static str),
    Engine(String),
}

impl std::fmt::Display for TableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for TableError {}

/// A public record of one action this hand, for computer players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicAction {
    pub seat: Seat,
    pub street: Street,
    pub kind: ActionKind,
    pub street_total: Chips,
}

/// A session at one table.
#[derive(Clone)]
pub struct Table {
    config: TableConfig,
    game: Game,
    phase: TablePhase,
    hand: u32,
    cards: Option<HandCards>,
    /// Chips each seat had when the live hand was dealt.
    start_stacks: Vec<Chips>,
    /// What each seat has put into the live hand.
    contributed: Vec<Chips>,
    folded: Vec<bool>,
    dealt_in: Vec<bool>,
    history: Vec<PublicAction>,
    eliminated: Vec<Seat>,
    /// The seats that asked to get up, in the order they asked.
    leaving: Vec<Seat>,
}

impl Table {
    pub fn new(config: TableConfig) -> Result<Table, TableError> {
        let seats = config.seats.len();
        if !(2..=10).contains(&seats) {
            return Err(TableError::Config(format!("a table seats 2 to 10 players, not {seats}")));
        }
        if config.stakes.small_blind == 0 || config.stakes.big_blind < config.stakes.small_blind {
            return Err(TableError::Config("the big blind must be at least the small blind, and both above 0".into()));
        }
        if config.seats.iter().filter(|seat| seat.stack > 0).count() < 2 {
            return Err(TableError::Config("at least two seats need chips".into()));
        }
        for (i, deal) in config.deals.iter().enumerate() {
            deal.check().map_err(|card| TableError::Config(format!("deal {i} names {card} twice")))?;
            if deal.board.len() > 5 || deal.hole.len() > seats {
                return Err(TableError::Config(format!("deal {i} names more cards than a hand deals")));
            }
        }
        let rules = chironaut::rules::GameRules::nlhe(config.stakes.small_blind, config.stakes.big_blind);
        let mut game = Game::new(rules);
        for (seat, entry) in config.seats.iter().enumerate() {
            game.add_player_to_seat(entry.name.clone(), entry.stack, seat).map_err(|e| TableError::Engine(e.into()))?;
        }
        // The engine moves the button to the next funded seat as it deals, so
        // the seat before the first button holds it now.
        let first = config.first_button.unwrap_or(0) % seats;
        let mut snapshot = game.get_snapshot();
        snapshot.dealer_position = (first + seats - 1) % seats;
        let game = Game::try_from_snapshot(snapshot).map_err(|e| TableError::Engine(e.to_string()))?;
        let stacks = config.seats.iter().map(|seat| seat.stack).collect();
        Ok(Table {
            game,
            phase: TablePhase::BetweenHands,
            hand: 0,
            cards: None,
            start_stacks: stacks,
            contributed: vec![0; seats],
            folded: vec![false; seats],
            dealt_in: vec![false; seats],
            history: Vec::new(),
            eliminated: Vec::new(),
            leaving: Vec::new(),
            config,
        })
    }

    pub fn config(&self) -> &TableConfig {
        &self.config
    }

    pub fn phase(&self) -> &TablePhase {
        &self.phase
    }

    pub fn seats(&self) -> usize {
        self.config.seats.len()
    }

    /// Hands dealt so far (the live hand included).
    pub fn hands_dealt(&self) -> u32 {
        self.hand
    }

    pub fn to_act(&self) -> Option<Seat> {
        match self.phase {
            TablePhase::Acting { seat } => Some(seat),
            _ => None,
        }
    }

    pub fn stacks(&self) -> Vec<Chips> {
        self.game.players().iter().map(|p| p.chips).collect()
    }

    /// Every chip at the table: stacks plus the middle. Constant for a session.
    pub fn total_chips(&self) -> Chips {
        self.stacks().iter().sum::<Chips>() + self.game.pot()
    }

    pub fn button(&self) -> Seat {
        self.game.dealer_position()
    }

    pub fn board(&self) -> Vec<Card> {
        self.game.community_cards().iter().copied().map(from_engine).collect()
    }

    pub fn street(&self) -> Option<Street> {
        if !matches!(self.phase, TablePhase::Acting { .. }) {
            return None;
        }
        Some(match self.game.stage() {
            GameStage::Preflop => Street::Preflop,
            GameStage::Flop => Street::Flop,
            GameStage::Turn => Street::Turn,
            GameStage::River | GameStage::Showdown => Street::River,
        })
    }

    /// A seat's hole cards in the live hand. For a seat's own view, or the
    /// table's: a computer player is given an [`crate::Observation`] instead.
    pub fn hole_cards(&self, seat: Seat) -> Option<[Card; 2]> {
        self.cards.as_ref()?.hole.get(seat).copied().flatten()
    }

    pub fn folded(&self, seat: Seat) -> bool {
        self.folded.get(seat).copied().unwrap_or(true)
    }

    pub fn dealt_in(&self, seat: Seat) -> bool {
        self.dealt_in.get(seat).copied().unwrap_or(false)
    }

    pub fn contributed(&self, seat: Seat) -> Chips {
        self.contributed.get(seat).copied().unwrap_or(0)
    }

    pub fn street_bet(&self, seat: Seat) -> Chips {
        self.game.players().get(seat).map_or(0, |p| p.bet_amount)
    }

    pub fn all_in(&self, seat: Seat) -> bool {
        self.game.players().get(seat).is_some_and(|p| p.is_all_in)
    }

    pub fn current_bet(&self) -> Chips {
        self.game.current_bet()
    }

    pub fn pot(&self) -> Chips {
        self.game.pot()
    }

    pub fn history(&self) -> &[PublicAction] {
        &self.history
    }

    pub fn eliminated(&self) -> &[Seat] {
        &self.eliminated
    }

    /// Deal the next hand.
    pub fn start_hand(&mut self) -> Result<Vec<PokerEvent>, TableError> {
        if self.phase != TablePhase::BetweenHands {
            return Err(TableError::WrongPhase("a hand is live or the session is over"));
        }
        let before = self.stacks();
        self.game.start_hand().map_err(|e| TableError::Engine(e.into()))?;
        let dealt_in: Vec<bool> = before.iter().map(|&chips| chips > 0).collect();
        let cards = deal_hand(self.config.seed, self.hand, &dealt_in, self.config.deals.get(self.hand as usize));
        self.replace_engine_cards(&cards)?;
        self.hand += 1;
        self.cards = Some(cards.clone());
        self.start_stacks = before.clone();
        self.dealt_in = dealt_in.clone();
        self.folded = dealt_in.iter().map(|d| !d).collect();
        self.history.clear();

        let seats = self.seats();
        let players = self.game.players();
        self.contributed = players.iter().map(|p| p.bet_amount).collect();
        let button = self.game.dealer_position();
        // The blinds by position among the seats dealt in: the engine's own
        // position helpers skip a seat that went all-in posting its blind.
        let next_in = |from: Seat| (1..=seats).map(|i| (from + i) % seats).find(|&s| dealt_in[s]).unwrap_or(from);
        let sb = if dealt_in.iter().filter(|&&d| d).count() == 2 { button } else { next_in(button) };
        let bb = next_in(sb);
        let mut events = vec![PokerEvent::HandStarted {
            hand: self.hand,
            button,
            small_blind: sb,
            big_blind: bb,
            stacks: before.clone(),
            dealt_in: (0..seats).filter(|&s| dealt_in[s]).collect(),
        }];
        for (seat, big) in [(sb, false), (bb, true)] {
            let p = &players[seat];
            if p.bet_amount > 0 {
                events.push(PokerEvent::BlindPosted { seat, amount: p.bet_amount, big, all_in: p.chips == 0 });
            }
        }
        for i in 1..=seats {
            let seat = (button + i) % seats;
            if let Some(hole) = cards.hole[seat] {
                events.push(PokerEvent::HoleCards { seat, cards: Some(hole) });
            }
        }
        let stage_before = (GameStage::Preflop, 0usize);
        let after_blinds = self.stacks();
        self.finish_change(stage_before, &after_blinds, &mut events)?;
        Ok(events)
    }

    /// The engine dealt from its own shuffle; put this hand's cards in its place.
    fn replace_engine_cards(&mut self, cards: &HandCards) -> Result<(), TableError> {
        let mut snapshot = self.game.get_snapshot();
        for player in &mut snapshot.players {
            let hole = cards.hole.get(player.id).copied().flatten();
            player.hand = match hole {
                Some([a, b]) if !player.hand.is_empty() => chironaut::Hand::with_cards(vec![to_engine(a), to_engine(b)]),
                _ => chironaut::Hand::new(),
            };
        }
        // The engine deals from the END of its deck: the board's first card last.
        let mut deck: Vec<chironaut::Card> = cards.rest.iter().copied().map(to_engine).collect();
        deck.extend(cards.board.iter().rev().copied().map(to_engine));
        snapshot.deck_state = deck;
        self.game = Game::try_from_snapshot(snapshot).map_err(|e| TableError::Engine(e.to_string()))?;
        Ok(())
    }

    /// What the seat to act may do, asked of the engine itself: each candidate
    /// is tried on a copy of the game.
    pub fn legal_actions(&self) -> Option<LegalActions> {
        let seat = self.to_act()?;
        let player = &self.game.players()[seat];
        let current_bet = self.game.current_bet();
        let committed = player.bet_amount;
        let stack = player.chips;
        let to_call = current_bet.saturating_sub(committed).min(stack);
        let can_check = current_bet <= committed;
        let accepts = |delta: Chips| {
            let mut copy = self.game.clone();
            copy.handle_action(EngineAction::Bet(delta)).is_ok()
        };
        let max_to = committed + stack;
        let raise = if stack > to_call && accepts(stack) && max_to > current_bet {
            let big_blind = self.config.stakes.big_blind;
            let increment = self.game.last_raise_amount().max(big_blind);
            let guess = (current_bet + increment).min(max_to);
            let min_to = if accepts(guess - committed) {
                guess
            } else {
                // The engine wants more than the usual minimum: find its least.
                let (mut lo, mut hi) = (guess, max_to);
                while lo + 1 < hi {
                    let mid = lo + (hi - lo) / 2;
                    if accepts(mid - committed) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                hi
            };
            Some(RaiseBounds { min_to, max_to })
        } else {
            None
        };
        Some(LegalActions {
            seat,
            to_call,
            can_check,
            current_bet,
            committed,
            stack,
            raise,
            raise_is_bet: current_bet == 0,
            pot: self.game.pot(),
        })
    }

    /// `seat` takes `action`.
    pub fn act(&mut self, seat: Seat, action: PlayerAction) -> Result<Vec<PokerEvent>, TableError> {
        let legal = self.legal_actions().ok_or(TableError::WrongPhase("no seat is to act"))?;
        if legal.seat != seat {
            return Err(TableError::NotYourTurn { seat, to_act: Some(legal.seat) });
        }
        if !legal.allows(action) {
            return Err(TableError::Illegal { seat, action });
        }
        let delta = match action {
            PlayerAction::Fold => None,
            PlayerAction::Check => Some(0),
            PlayerAction::Call => Some(legal.to_call),
            PlayerAction::RaiseTo(to) => Some(to - legal.committed),
            PlayerAction::AllIn => Some(legal.stack),
        };
        let stage_before = (self.game.stage(), self.game.community_cards().len());
        let stacks_before = self.stacks();
        let engine_action = delta.map_or(EngineAction::Fold, EngineAction::Bet);
        self.game.handle_action(engine_action).map_err(|e| TableError::Engine(e.into()))?;

        let street = street_of(stage_before.0);
        let mut events = Vec::new();
        let (kind, put_in) = match delta {
            None => (ActionKind::Fold, 0),
            Some(0) => (ActionKind::Check, 0),
            Some(d) if legal.committed + d <= legal.current_bet => (ActionKind::Call, d),
            Some(d) if legal.current_bet == 0 => (ActionKind::Bet, d),
            Some(d) => (ActionKind::Raise, d),
        };
        let street_total = legal.committed + put_in;
        if kind == ActionKind::Fold {
            self.folded[seat] = true;
        }
        self.contributed[seat] += put_in;
        self.history.push(PublicAction { seat, street, kind, street_total });
        let mut after_action = stacks_before.clone();
        after_action[seat] -= put_in;
        events.push(PokerEvent::Acted {
            seat,
            kind,
            put_in,
            street_total,
            all_in: put_in > 0 && put_in == legal.stack,
            stack: after_action[seat],
        });
        self.finish_change(stage_before, &after_action, &mut events)?;
        Ok(events)
    }

    /// A seat gets up. Between hands the session ends now. In a hand the seat
    /// folds at its next turn (now, if it is to act), and the session ends when
    /// the hand does. The engine has no empty seat, so one seat that leaves
    /// ends the session for every seat.
    pub fn leave(&mut self, seat: Seat) -> Result<Vec<PokerEvent>, TableError> {
        if seat >= self.seats() {
            return Err(TableError::Config(format!("no seat {seat}")));
        }
        if !self.leaving.contains(&seat) {
            self.leaving.push(seat);
        }
        match self.phase.clone() {
            TablePhase::BetweenHands => {
                let mut events = Vec::new();
                self.end_session(SessionEnd::Left { seat: self.leaving[0] }, &mut events);
                Ok(events)
            }
            TablePhase::Acting { seat: to_act } if to_act == seat => self.act(seat, PlayerAction::Fold),
            _ => Ok(Vec::new()),
        }
    }

    /// Whether the seat asked to get up: a driver folds its turns.
    pub fn leaving(&self, seat: Seat) -> bool {
        self.leaving.contains(&seat)
    }

    /// Another player takes `seat` between hands and sits down with `stack`:
    /// a friend who joins, or the house in the chair of a player who left.
    /// The chips that were at the seat leave the table with whoever held them.
    /// A seat that was out of the session is in it again.
    pub fn reseat(&mut self, seat: Seat, name: impl Into<String>, stack: Chips) -> Result<(), TableError> {
        if self.phase != TablePhase::BetweenHands {
            return Err(TableError::WrongPhase("a seat changes hands between hands"));
        }
        let name = name.into();
        let mut snapshot = self.game.get_snapshot();
        let Some(player) = snapshot.players.iter_mut().find(|player| player.id == seat) else {
            return Err(TableError::Config(format!("no seat {seat}")));
        };
        player.name = name.clone();
        player.chips = stack;
        self.game = Game::try_from_snapshot(snapshot).map_err(|e| TableError::Engine(e.to_string()))?;
        self.config.seats[seat] = SeatConfig { name, stack };
        self.eliminated.retain(|&out| out != seat);
        self.leaving.retain(|&left| left != seat);
        Ok(())
    }

    /// Name the seats the session is about, as players join and leave it.
    /// They decide when it ends ([`SessionLimits`]).
    pub fn set_heroes(&mut self, heroes: Vec<Seat>) {
        self.config.limits.heroes = heroes;
    }

    /// A number that differs when what the table will do differs: for a host
    /// that compares two copies of one table.
    pub fn fingerprint(&self) -> u64 {
        // FNV-1a over the state's text: every field that decides a later hand.
        let text = format!(
            "{:?}{}{:?}{:?}{:?}{:?}{:?}{}{}{}",
            self.phase, self.hand, self.stacks(), self.contributed, self.folded, self.history, self.leaving,
            self.config.seed, self.button(), self.current_bet(),
        );
        text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
    }

    /// After an engine change: deal what the engine dealt, run the board out
    /// when nobody can act, settle the hand when it ended, and name who acts.
    fn finish_change(
        &mut self,
        stage_before: (GameStage, usize),
        stacks_before_settle: &[Chips],
        events: &mut Vec<PokerEvent>,
    ) -> Result<(), TableError> {
        // Nobody can act but the hand is not over (an all-in on the blinds):
        // the engine waits on a seat that cannot act. Run the board out.
        if self.game.stage() != GameStage::Showdown && !self.someone_can_act() {
            self.game.calculate_side_pots().map_err(|e| TableError::Engine(e.into()))?;
            while self.game.stage() != GameStage::Showdown {
                self.game.next_street().map_err(|e| TableError::Engine(e.into()))?;
            }
        }
        let settled = self.game.stage() == GameStage::Showdown;
        // Uncalled chips go back before the bets are gathered.
        let won = if settled { self.return_uncalled(stacks_before_settle, events) } else { Vec::new() };
        let board = self.board();
        let streets_dealt = [(3usize, Street::Flop), (4, Street::Turn), (5, Street::River)];
        let mut gathered = false;
        for (len, street) in streets_dealt {
            if stage_before.1 < len && board.len() >= len {
                if !gathered {
                    events.push(PokerEvent::BetsGathered { pots: self.pots() });
                    gathered = true;
                }
                let from = if len == 3 { 0 } else { len - 1 };
                events.push(PokerEvent::StreetDealt { street, cards: board[from..len].to_vec() });
            }
        }
        if settled {
            if !gathered {
                events.push(PokerEvent::BetsGathered { pots: self.pots() });
            }
            self.settle(&won, events);
            return Ok(());
        }
        if let Some(seat) = self.current_seat() {
            self.phase = TablePhase::Acting { seat };
            if self.leaving(seat) {
                let mut fold = self.act(seat, PlayerAction::Fold)?;
                events.append(&mut fold);
                return Ok(());
            }
            if let Some(legal) = self.legal_actions() {
                // Nobody else can bet: a free check decides nothing, so take it.
                let others_can_act = (0..self.seats()).any(|s| {
                    s != seat && self.dealt_in[s] && !self.folded[s] && !self.all_in(s) && self.stacks()[s] > 0
                });
                if legal.can_check && !others_can_act {
                    let mut check = self.act(seat, PlayerAction::Check)?;
                    events.append(&mut check);
                    return Ok(());
                }
                events.push(PokerEvent::ToAct { legal });
            }
        }
        Ok(())
    }

    /// The seats still in a settled hand.
    fn live(&self) -> Vec<Seat> {
        (0..self.seats()).filter(|&s| self.dealt_in[s] && !self.folded[s]).collect()
    }

    /// After the engine settled a hand: give back, as events, the chips nobody
    /// called, and return what each seat won.
    ///
    /// A seat's gain over the hand's settlement is its winnings plus its
    /// uncalled chips. The engine reports winnings at a showdown. When
    /// everyone else folded, the uncalled part is the winner's contribution
    /// above the next largest (a folded seat's chips count: it matched them).
    fn return_uncalled(&mut self, stacks_before: &[Chips], events: &mut Vec<PokerEvent>) -> Vec<Chips> {
        let seats = self.seats();
        let final_stacks = self.stacks();
        let live = self.live();
        let mut won = vec![0; seats];
        let mut returned = vec![0; seats];
        if let [winner] = live[..] {
            let top_other = (0..seats).filter(|&s| s != winner).map(|s| self.contributed[s]).max().unwrap_or(0);
            returned[winner] = self.contributed[winner].saturating_sub(top_other);
            won[winner] = final_stacks[winner].saturating_sub(stacks_before[winner]) - returned[winner];
        } else {
            let showdown = self.game.last_showdown();
            for s in 0..seats {
                won[s] = showdown.map_or(0, |result| {
                    result.disbursements.iter().filter(|d| d.player == s).map(|d| d.total_won).sum()
                });
                returned[s] = final_stacks[s].saturating_sub(stacks_before[s]).saturating_sub(won[s]);
            }
        }
        for (s, amount) in returned.into_iter().enumerate() {
            if amount > 0 {
                self.contributed[s] -= amount;
                events.push(PokerEvent::Returned { seat: s, amount });
            }
        }
        won
    }

    fn someone_can_act(&self) -> bool {
        self.current_seat().is_some()
    }

    fn current_seat(&self) -> Option<Seat> {
        let seat = self.game.current_position();
        let p = self.game.players().get(seat)?;
        (!p.is_folded && !p.is_all_in && p.chips > 0).then_some(seat)
    }

    /// The pots as they stand: every seat's contribution this hand, split at
    /// each all-in level. Folded chips stay in the pots they reached.
    pub fn pots(&self) -> Vec<Pot> {
        pots_of(&self.contributed, &self.folded)
    }

    fn settle(&mut self, won: &[Chips], events: &mut Vec<PokerEvent>) {
        let seats = self.seats();
        let final_stacks = self.stacks();
        let live = self.live();
        let board = self.board();
        let mut values: Vec<Option<HandValue>> = vec![None; seats];
        if live.len() > 1 {
            for &seat in &live {
                if let Some(hole) = self.hole_cards(seat) {
                    let all: Vec<Card> = hole.iter().chain(&board).copied().collect();
                    let value = best_hand(&all).expect("seven cards make a hand");
                    values[seat] = Some(value.clone());
                    events.push(PokerEvent::Revealed { seat, cards: hole, hand: value });
                }
            }
        }
        let showdown = self.game.last_showdown().cloned();
        match showdown {
            Some(result) if live.len() > 1 && !result.pot_distributions.is_empty() => {
                for dist in &result.pot_distributions {
                    let n = dist.winners.len() as Chips;
                    let mut shares: Vec<(Seat, Chips)> =
                        dist.winners.iter().map(|&w| (w, dist.chips_per_winner)).collect();
                    // The odd chips, as the engine gives them: from the first
                    // seat left of the button.
                    let mut leftover = dist.leftover;
                    let start = (self.game.dealer_position() + 1) % seats;
                    shares.sort_by_key(|(w, _)| (w + seats - start) % seats);
                    for share in &mut shares {
                        if leftover == 0 {
                            break;
                        }
                        share.1 += 1;
                        leftover -= 1;
                    }
                    shares.sort_by_key(|(w, _)| *w);
                    let amount = dist.chips_per_winner * n + dist.leftover;
                    let hand = dist.winners.first().and_then(|&w| values[w].clone());
                    events.push(PokerEvent::PotAwarded { pot: dist.pot_id, amount, shares, hand });
                }
            }
            _ => {
                // One seat took everything.
                let winner = (0..seats).max_by_key(|&s| won.get(s).copied().unwrap_or(0)).unwrap_or(0);
                let amount: Chips = self.contributed.iter().sum();
                events.push(PokerEvent::PotAwarded {
                    pot: 0,
                    amount,
                    shares: vec![(winner, amount)],
                    hand: values[winner].clone(),
                });
            }
        }
        self.contributed = vec![0; seats];
        events.push(PokerEvent::HandEnded { hand: self.hand, stacks: final_stacks.clone() });
        let mut busted: Vec<Seat> =
            (0..seats).filter(|&s| self.start_stacks[s] > 0 && final_stacks[s] == 0).collect();
        // Of seats out in the same hand, the one that started it with more
        // finishes higher.
        busted.sort_by_key(|&s| std::cmp::Reverse(self.start_stacks[s]));
        busted.reverse();
        for seat in busted {
            self.eliminated.push(seat);
            let place = seats - self.eliminated.len() + 1;
            events.push(PokerEvent::Eliminated { seat, place });
        }
        self.phase = TablePhase::BetweenHands;
        let funded = final_stacks.iter().filter(|&&c| c > 0).count();
        let limits = &self.config.limits;
        let on_target = limits.hero_target.and_then(|target| limits.heroes.iter().copied().find(|&h| final_stacks[h] >= target));
        let hands_left = limits.max_hands.is_none_or(|max| self.hand < max);
        let end = if funded <= 1 && !(limits.refills && hands_left) {
            Some(SessionEnd::LastStanding { winner: (0..seats).find(|&s| final_stacks[s] > 0).unwrap_or(0) })
        } else if let Some(&seat) = self.leaving.first() {
            Some(SessionEnd::Left { seat })
        } else if limits.end_when_heroes_bust && !limits.heroes.is_empty() && limits.heroes.iter().all(|&h| final_stacks[h] == 0) {
            Some(SessionEnd::HeroesBusted)
        } else if let Some(seat) = on_target {
            Some(SessionEnd::TargetReached { seat })
        } else if limits.max_hands.is_some_and(|max| self.hand >= max) {
            Some(SessionEnd::HandLimit)
        } else {
            None
        };
        if let Some(end) = end {
            self.end_session(end, events);
        }
    }

    fn end_session(&mut self, end: SessionEnd, events: &mut Vec<PokerEvent>) {
        let outcome = SessionOutcome {
            end,
            hands_played: self.hand,
            stacks: self.stacks(),
            eliminated: self.eliminated.clone(),
        };
        self.phase = TablePhase::Over(outcome.clone());
        events.push(PokerEvent::SessionEnded { outcome });
    }
}

fn street_of(stage: GameStage) -> Street {
    match stage {
        GameStage::Preflop => Street::Preflop,
        GameStage::Flop => Street::Flop,
        GameStage::Turn => Street::Turn,
        GameStage::River | GameStage::Showdown => Street::River,
    }
}

/// Split contributions into a main pot and side pots.
pub fn pots_of(contributed: &[Chips], folded: &[bool]) -> Vec<Pot> {
    let mut levels: Vec<Chips> = contributed
        .iter()
        .zip(folded)
        .filter(|(c, f)| **c > 0 && !**f)
        .map(|(c, _)| *c)
        .collect();
    levels.sort_unstable();
    levels.dedup();
    let mut pots = Vec::new();
    let mut floor = 0;
    for level in levels {
        let amount: Chips = contributed.iter().map(|c| (*c).min(level).saturating_sub(floor)).sum();
        let eligible: Vec<Seat> =
            (0..contributed.len()).filter(|&s| !folded[s] && contributed[s] >= level).collect();
        if amount > 0 {
            pots.push(Pot { amount, eligible });
        }
        floor = level;
    }
    // Chips folded above every live seat's level (a folded raise) join the last pot.
    let counted: Chips = pots.iter().map(|p| p.amount).sum();
    let total: Chips = contributed.iter().sum();
    if total > counted {
        match pots.last_mut() {
            Some(last) => last.amount += total - counted,
            None => pots.push(Pot { amount: total - counted, eligible: Vec::new() }),
        }
    }
    pots
}
