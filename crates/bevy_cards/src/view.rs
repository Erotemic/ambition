//! What a viewer has been shown so far: the table as the presented events
//! leave it.
//!
//! [`TableView`] is a pure function of the beats presented to its viewer: it
//! changes only in [`TableView::apply`], with each beat as that viewer's seat
//! may see it ([`Beat::visible_to`]). The drawing reads it, and the game never
//! does, so the speed of presentation cannot change the game.

use bevy::prelude::*;
use bevy_poker_core::{
    ActionKind, Card, Chips, Decision, HandValue, LegalActions, PokerEvent, Pot, Seat, SessionOutcome,
};

use crate::hands::{HandAsk, HandsView};

/// One step of a game where each seat turns cards up from a pile of its own
/// ([`crate::session::TableGame::Piles`]). The host plays the game and paces
/// its beats: each is presented when it comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PileBeat {
    /// The cards in each seat's pile, as a table opens on them.
    Piles(Vec<usize>),
    /// The table is clear for the next round.
    Round,
    TurnedUp { seat: Seat, card: Card },
    LaidDown { seat: Seat, count: usize },
    /// These seats are level, and go on.
    Tied { seats: Vec<Seat>, says: String },
    /// The seat takes every card on the table into its pile.
    Took { seat: Seat, cards: usize },
    Out { seat: Seat },
    Over { winner: Seat },
    /// The seats whose next card the game waits for.
    Waits { seats: Vec<Seat> },
}

/// One step of presentation.
#[derive(Clone, Debug, PartialEq)]
pub enum Beat {
    Event(PokerEvent),
    /// A computer seat thinks before it acts.
    Think { seat: Seat, decision: Decision },
    /// Both rounds of hole cards, dealt as one sweep around the table.
    Deal { order: Vec<(Seat, Option<[Card; 2]>)> },
    /// A human seat's turn: the presentation waits for its answer. The
    /// director makes it from the table's `ToAct`.
    Turn(LegalActions),
    Pile(PileBeat),
    /// A game of hands after a step ([`crate::hands`]).
    Hands(Box<HandsView>),
}

impl Beat {
    /// The beat as `viewer`'s seat may see it: no other seat's hole cards.
    /// A spectator (`None`) sees every card that is dealt, as a host's
    /// recording does.
    pub fn visible_to(&self, viewer: Option<Seat>) -> Beat {
        match (self, viewer) {
            (Beat::Event(event), _) => Beat::Event(event.visible_to(viewer)),
            (Beat::Deal { order }, Some(viewer)) => Beat::Deal {
                order: order.iter().map(|(seat, cards)| (*seat, if *seat == viewer { *cards } else { None })).collect(),
            },
            (Beat::Hands(table), viewer) => Beat::Hands(Box::new(table.visible_to(viewer))),
            _ => self.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeatView {
    pub name: String,
    pub stack: Chips,
    /// Chips in front of the seat this street.
    pub street_bet: Chips,
    pub in_hand: bool,
    pub folded: bool,
    pub all_in: bool,
    pub busted: bool,
    /// The seat holds cards: their faces if the viewer may see them.
    pub cards: Option<[Option<Card>; 2]>,
    /// Shown at showdown.
    pub revealed: Option<HandValue>,
    pub last_action: Option<(ActionKind, Chips, bool)>,
    pub thinking: bool,
    /// What it won this hand.
    pub won: Chips,
}

/// A viewer's table, as presented to it (on the viewer's entity).
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct TableView {
    pub hand: u32,
    pub button: Option<Seat>,
    pub seats: Vec<SeatView>,
    pub board: Vec<Card>,
    pub pots: Vec<Pot>,
    /// Chips gathered into the middle (excludes this street's bets).
    pub middle: Chips,
    pub current_bet: Chips,
    pub to_act: Option<Seat>,
    /// The hero's turn, while the table waits for its answer: what it may do.
    pub hero_turn: Option<LegalActions>,
    /// The seat the view is drawn from.
    pub hero: Option<Seat>,
    /// The winning five cards of the last award with a showdown.
    pub winning_cards: Vec<Card>,
    pub winners: Vec<Seat>,
    /// A line about the hand's result.
    pub result: Option<String>,
    /// The hand's awards so far: the winners, the chips, the hand's name.
    awards: Vec<(Vec<Seat>, Chips, Option<String>)>,
    pub session_over: Option<SessionOutcome>,
    /// The seats have piles of cards in place of chips, and each `stack` is a
    /// count of cards.
    pub piles: bool,
    /// The game waits for the hero to turn its next card up.
    pub hero_turns_up: bool,
    /// The cards that each seat has laid on the table in this round.
    pub laid: Vec<usize>,
    /// The table of a game of hands.
    pub hands: Option<Box<HandsView>>,
}

impl TableView {
    pub fn new(names: Vec<String>, stacks: Vec<Chips>, hero: Option<Seat>) -> Self {
        let seats = names
            .into_iter()
            .zip(stacks)
            .map(|(name, stack)| SeatView { name, stack, busted: stack == 0, ..default() })
            .collect();
        Self { seats, hero, ..default() }
    }

    /// The chips in the middle now, this street's bets included.
    pub fn pot_total(&self) -> Chips {
        self.middle + self.seats.iter().map(|s| s.street_bet).sum::<Chips>()
    }

    pub fn apply(&mut self, beat: &Beat) {
        match beat {
            Beat::Think { seat, .. } => {
                for (i, s) in self.seats.iter_mut().enumerate() {
                    s.thinking = i == *seat;
                }
            }
            Beat::Deal { order } => {
                for (seat, cards) in order {
                    if let Some(s) = self.seats.get_mut(*seat) {
                        s.cards = Some(cards.map_or([None, None], |c| [Some(c[0]), Some(c[1])]));
                    }
                }
            }
            Beat::Turn(legal) => self.turn_to(legal, true),
            Beat::Event(event) => self.apply_event(event),
            Beat::Pile(beat) => self.apply_pile(beat),
            Beat::Hands(table) => self.apply_hands(table),
        }
    }

    fn apply_hands(&mut self, table: &HandsView) {
        self.to_act = table.to_move;
        self.result.clone_from(&table.result);
        self.winners = table.winner.into_iter().collect();
        for (seat, state) in self.seats.iter_mut().enumerate() {
            state.thinking = table.to_move == Some(seat) && Some(seat) != self.hero;
        }
        self.hands = Some(Box::new(table.clone()));
    }

    /// What the hero is asked for, in a game of hands.
    pub fn hand_ask(&self) -> Option<&HandAsk> {
        self.hands.as_ref()?.ask.as_ref().map(|(_, ask)| ask)
    }

    /// The hero's `index`th card, in a game of hands.
    pub(crate) fn hero_card(&self, index: usize) -> Option<Card> {
        *self.hands.as_ref()?.hands.get(self.hero?)?.cards.get(index)?
    }

    /// "You take", "Fia takes".
    fn does(&self, seat: Seat, you: &str, other: &str) -> String {
        if Some(seat) == self.hero { format!("You {you}") } else { format!("{} {other}", self.seats[seat].name) }
    }

    fn apply_pile(&mut self, beat: &PileBeat) {
        self.laid.resize(self.seats.len(), 0);
        let mut lay = |seat: Seat, count: usize, seats: &mut [SeatView]| {
            self.laid[seat] += count;
            seats[seat].stack = seats[seat].stack.saturating_sub(count as Chips);
        };
        match beat {
            PileBeat::Piles(counts) => {
                for (seat, count) in self.seats.iter_mut().zip(counts) {
                    seat.stack = *count as Chips;
                    seat.busted = *count == 0;
                }
            }
            PileBeat::Round => {
                self.laid.fill(0);
                self.winners.clear();
                self.result = None;
            }
            PileBeat::TurnedUp { seat, .. } => lay(*seat, 1, &mut self.seats),
            PileBeat::LaidDown { seat, count } => lay(*seat, *count, &mut self.seats),
            PileBeat::Tied { seats, says } => {
                self.winners.clone_from(seats);
                self.result = Some(says.clone());
            }
            PileBeat::Took { seat, cards } => {
                self.seats[*seat].stack += *cards as Chips;
                self.winners = vec![*seat];
                self.result = Some(format!("{} {cards} cards", self.does(*seat, "take", "takes")));
            }
            PileBeat::Out { seat } => {
                self.seats[*seat].busted = true;
                self.result = Some(format!("{} out of cards", self.does(*seat, "are", "is")));
            }
            PileBeat::Over { winner } => {
                self.winners = vec![*winner];
                self.result = Some(self.does(*winner, "win the game", "wins the game"));
            }
            PileBeat::Waits { seats } => {
                self.hero_turns_up = self.hero.is_some_and(|hero| seats.contains(&hero));
                for (seat, state) in self.seats.iter_mut().enumerate() {
                    state.thinking = seats.contains(&seat) && Some(seat) != self.hero;
                }
            }
        }
    }

    /// The seat is to act; `answers` when a human answers for it, so the
    /// table waits.
    fn turn_to(&mut self, legal: &LegalActions, answers: bool) {
        self.to_act = Some(legal.seat);
        self.hero_turn = (answers && Some(legal.seat) == self.hero).then_some(*legal);
        for (i, s) in self.seats.iter_mut().enumerate() {
            s.thinking = i == legal.seat && Some(i) != self.hero;
        }
    }

    fn apply_event(&mut self, event: &PokerEvent) {
        match event {
            PokerEvent::HandStarted { hand, button, stacks, dealt_in, .. } => {
                self.hand = *hand;
                self.button = Some(*button);
                self.board.clear();
                self.pots.clear();
                self.middle = 0;
                self.current_bet = 0;
                self.winning_cards.clear();
                self.winners.clear();
                self.result = None;
                self.awards.clear();
                self.to_act = None;
                self.hero_turn = None;
                for (i, s) in self.seats.iter_mut().enumerate() {
                    s.stack = stacks[i];
                    s.street_bet = 0;
                    s.in_hand = dealt_in.contains(&i);
                    s.folded = false;
                    s.all_in = false;
                    s.busted = stacks[i] == 0;
                    s.cards = None;
                    s.revealed = None;
                    s.last_action = None;
                    s.thinking = false;
                    s.won = 0;
                }
            }
            PokerEvent::BlindPosted { seat, amount, all_in, .. } => {
                let s = &mut self.seats[*seat];
                s.stack -= amount;
                s.street_bet += amount;
                s.all_in = *all_in;
                self.current_bet = self.current_bet.max(s.street_bet);
            }
            PokerEvent::HoleCards { seat, cards } => {
                self.seats[*seat].cards = Some(cards.map_or([None, None], |c| [Some(c[0]), Some(c[1])]));
            }
            PokerEvent::ToAct { legal } => self.turn_to(legal, false),
            PokerEvent::Acted { seat, kind, put_in, street_total, all_in, stack } => {
                let s = &mut self.seats[*seat];
                s.stack = *stack;
                s.street_bet = *street_total;
                s.all_in = *all_in || (s.all_in && *put_in == 0 && *kind != ActionKind::Fold);
                s.last_action = Some((*kind, *street_total, *all_in));
                s.thinking = false;
                if *kind == ActionKind::Fold {
                    s.folded = true;
                    s.cards = None;
                }
                self.current_bet = self.current_bet.max(*street_total);
                self.to_act = None;
                self.hero_turn = None;
            }
            PokerEvent::BetsGathered { pots } => {
                self.pots = pots.clone();
                self.middle = pots.iter().map(|p| p.amount).sum();
                self.current_bet = 0;
                for s in &mut self.seats {
                    s.street_bet = 0;
                    if !s.folded && !s.all_in {
                        s.last_action = None;
                    }
                }
            }
            PokerEvent::StreetDealt { cards, .. } => {
                self.board.extend(cards);
            }
            PokerEvent::Returned { seat, amount } => {
                let s = &mut self.seats[*seat];
                s.stack += amount;
                let from_bet = (*amount).min(s.street_bet);
                s.street_bet -= from_bet;
                self.middle -= amount - from_bet;
            }
            PokerEvent::Revealed { seat, cards, hand } => {
                let s = &mut self.seats[*seat];
                s.cards = Some([Some(cards[0]), Some(cards[1])]);
                s.revealed = Some(hand.clone());
            }
            PokerEvent::PotAwarded { amount, shares, hand, .. } => {
                // Chips not yet gathered (a hand won by folds) leave from the bets.
                let in_bets: Chips = self.seats.iter().map(|s| s.street_bet).sum();
                if in_bets > 0 {
                    self.middle += in_bets;
                    for s in &mut self.seats {
                        s.street_bet = 0;
                    }
                }
                self.middle = self.middle.saturating_sub(*amount);
                for (seat, share) in shares {
                    self.seats[*seat].stack += share;
                    self.seats[*seat].won += share;
                    if !self.winners.contains(seat) {
                        self.winners.push(*seat);
                    }
                }
                if let Some(hand) = hand {
                    if self.winning_cards.is_empty() {
                        self.winning_cards = hand.best_five.clone();
                    }
                }
                // A side pot to the same winners with the same hand joins
                // the main pot's line: one line per distinct award.
                let winners: Vec<Seat> = shares.iter().map(|(s, _)| *s).collect();
                let described = hand.as_ref().map(|h| h.describe());
                match self.awards.iter_mut().find(|a| a.0 == winners && a.2 == described) {
                    Some(award) => award.1 += amount,
                    None => self.awards.push((winners, *amount, described)),
                }
                let lines: Vec<String> = self
                    .awards
                    .iter()
                    .map(|(winners, amount, hand)| {
                        let names: Vec<&str> = winners.iter().map(|s| self.seats[*s].name.as_str()).collect();
                        let amount = amount_text(*amount);
                        match (hand, names.len()) {
                            (Some(hand), 1) => format!("{} wins {amount} with {hand}", names[0]),
                            (Some(hand), _) => format!("{} split {amount} with {hand}", names.join(" and ")),
                            (None, _) => format!("{} takes {amount}", names.join(" and ")),
                        }
                    })
                    .collect();
                self.result = Some(lines.join("\n"));
                if self.middle == 0 {
                    self.pots.clear();
                }
            }
            PokerEvent::HandEnded { stacks, .. } => {
                for (i, s) in self.seats.iter_mut().enumerate() {
                    s.stack = stacks[i];
                    s.thinking = false;
                }
                self.to_act = None;
                self.hero_turn = None;
            }
            PokerEvent::Eliminated { seat, .. } => {
                self.seats[*seat].busted = true;
                self.seats[*seat].in_hand = false;
            }
            PokerEvent::SessionEnded { outcome } => {
                self.session_over = Some(outcome.clone());
                self.hero_turn = None;
            }
        }
    }
}

/// `12,500`: chips as the table writes them.
pub fn amount_text(amount: Chips) -> String {
    let digits = amount.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
