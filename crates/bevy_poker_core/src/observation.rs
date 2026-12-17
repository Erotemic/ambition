//! What one seat can see: its own cards and the public table, nothing else.
//!
//! A computer player decides from an [`Observation`] alone. It holds no other
//! seat's hole cards and no deck, so a strategy cannot read hidden
//! information even by mistake.

use serde::{Deserialize, Serialize};

use crate::cards::Card;
use crate::table::{Chips, PublicAction, Seat, Stakes, Street, Table};

/// One seat as everyone sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicSeat {
    pub name: String,
    pub stack: Chips,
    /// Chips in front of the seat this street.
    pub street_bet: Chips,
    /// Chips the seat put into this hand.
    pub contributed: Chips,
    /// Dealt into this hand and not folded.
    pub in_hand: bool,
    pub all_in: bool,
    /// Out of the session: no chips.
    pub busted: bool,
}

/// One seat's view of the table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub seat: Seat,
    pub hand_number: u32,
    pub street: Option<Street>,
    pub hole: Option<[Card; 2]>,
    pub board: Vec<Card>,
    pub seats: Vec<PublicSeat>,
    pub button: Seat,
    pub to_act: Option<Seat>,
    pub current_bet: Chips,
    /// Every chip in the middle, this street's bets included.
    pub pot: Chips,
    pub stakes: Stakes,
    /// This hand's actions so far, in order.
    pub actions: Vec<PublicAction>,
}

impl Observation {
    pub fn of(table: &Table, seat: Seat) -> Observation {
        let stacks = table.stacks();
        let seats = (0..table.seats())
            .map(|s| PublicSeat {
                name: table.config().seats[s].name.clone(),
                stack: stacks[s],
                street_bet: table.street_bet(s),
                contributed: table.contributed(s),
                in_hand: table.dealt_in(s) && !table.folded(s),
                all_in: table.all_in(s),
                busted: stacks[s] == 0 && !(table.dealt_in(s) && !table.folded(s)),
            })
            .collect();
        Observation {
            seat,
            hand_number: table.hands_dealt(),
            street: table.street(),
            hole: table.hole_cards(seat),
            board: table.board(),
            seats,
            button: table.button(),
            to_act: table.to_act(),
            current_bet: table.current_bet(),
            pot: table.pot(),
            stakes: table.config().stakes,
            actions: table.history().to_vec(),
        }
    }

    /// Seats still in the hand other than this one.
    pub fn opponents_in_hand(&self) -> usize {
        self.seats.iter().enumerate().filter(|(s, seat)| *s != self.seat && seat.in_hand).count()
    }

    /// How many seats act after this one on this street (0: it acts last).
    pub fn seats_behind(&self) -> usize {
        let n = self.seats.len();
        // The button acts last after the flop; a seat further from the button
        // (clockwise) acts earlier.
        let from_button = |s: Seat| (s + n - self.button) % n;
        let mine = if from_button(self.seat) == 0 { n } else { from_button(self.seat) };
        self.seats
            .iter()
            .enumerate()
            .filter(|(s, seat)| {
                *s != self.seat && seat.in_hand && !seat.all_in && {
                    let theirs = if from_button(*s) == 0 { n } else { from_button(*s) };
                    theirs > mine
                }
            })
            .count()
    }

    /// Bets and raises made on this street.
    pub fn raises_this_street(&self) -> usize {
        let street = self.street;
        self.actions
            .iter()
            .filter(|a| Some(a.street) == street && matches!(a.kind, crate::ActionKind::Bet | crate::ActionKind::Raise))
            .count()
    }
}
