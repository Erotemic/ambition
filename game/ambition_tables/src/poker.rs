//! Poker tables in the world.
//!
//! `poker.sit <who> <table>` gives a body a seat at a table of
//! `assets/data/poker.ron`: it opens the table, or joins the game in progress
//! from the next hand. The whole table is rollback state. A computer player
//! decides from its seat's `Observation` and a stream that is a function of
//! the seed and the hand, so a replayed tick decides the same.
//!
//! The table keeps the pace of its own picture (`bevy_poker_core::pace`), so
//! a presentation that starts each motion when it hears of it is not left
//! behind, and no message goes from the picture to the table.

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d::characters::actor::{BodyWallet, CharacterForm};
use ambition_platformer2d::characters::control::DrivingParticipant;
use ambition_platformer2d::engine_core::snapshot::{checksum_bytes, put_str, put_u64};
use ambition_platformer2d::engine_core::ActivityPress;
use ambition_platformer2d::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand as _, PublishCondition as _, WhyNot,
};
use ambition_platformer2d::platformer::lifecycle::LiveRoomInstance;
use ambition_platformer2d::platformer::sim_id::SimId;
use ambition_platformer2d::time::SimTick;
use bevy::prelude::*;
use bevy_poker_core::{
    best_hand, pace, AuthoredDeal, Card, Chips, Decision, LegalActions, Observation, Personality, PersonalityStrategy, PlayerAction, PokerEvent, Seat, SeatConfig,
    SessionEnd, SessionLimits, Stakes, Strategy, Table, TableConfig, TablePhase,
};
use serde::{Deserialize, Serialize};

pub use bevy_poker_core as rules;

use crate::claim::{self, AtActivity, Seated};
use crate::ending::Endings;

/// Simulation ticks in a second of the table.
const TICKS: f32 = 60.0;
/// The character of a player whose own character does not play cards.
pub const DEFAULT_CHARACTER: &str = "player_robot_v3";

/// A table a story can open.
#[derive(Clone, Debug, Deserialize)]
pub struct TableDef {
    pub id: String,
    pub name: String,
    pub characters: Vec<String>,
    pub stakes: (u32, u32),
    /// Everyone's chips at the start.
    pub stack: u32,
    /// What a player's stack costs, in the wallet's coins. The chips a player
    /// gets up with are worth coins at the same rate. Zero: a friendly game.
    #[serde(default)]
    pub buy_in: u32,
    #[serde(default)]
    pub max_hands: Option<u32>,
    #[serde(default)]
    pub target: Option<u32>,
    /// Players who share a screen here hold a control to see their own cards.
    /// The rules do not read it.
    #[serde(default)]
    pub hold_to_peek: bool,
    /// Seconds a player has for a turn while another player waits. At the
    /// limit the seat checks, or folds. `None`: no limit.
    #[serde(default)]
    pub turn_seconds: Option<u32>,
    /// A story's table, with `max_hands`: the last hand goes to a player or
    /// to one of these characters. Only the cards of that hand are chosen; the
    /// player can win it, and the earlier hands are as they fall. Nobody goes
    /// out before it: who has no chips gets a new stack.
    #[serde(default)]
    pub last_hand_among: Vec<String>,
}

/// Every table, from `assets/data/poker.ron`.
#[derive(Resource, Clone, Debug)]
pub struct PokerTables(pub Vec<TableDef>);

impl PokerTables {
    pub fn load() -> Self {
        Self(ron::from_str(include_str!("../assets/data/poker.ron")).expect("poker.ron parses"))
    }

    pub fn get(&self, id: &str) -> Option<&TableDef> {
        self.0.iter().find(|table| table.id == id)
    }
}

/// The activity a table is, for a claim and for a story.
pub fn activity(table: &str) -> String {
    format!("poker.{table}")
}

/// How a character plays cards, if it does.
pub fn personality(character: &str) -> Option<Personality> {
    Some(match character {
        "npc_galwah" => Personality::analytical(),
        "npc_fia" => Personality::conservative(),
        "player_robot_v3" => Personality::loose(),
        "card_shark" => Personality::aggressive(),
        "loan_shark" => Personality::loose(),
        _ => return None,
    })
}

/// What a seated player asks of the table: the verbs of its `ActivityPress`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Act(PlayerAction),
    /// Go on to the next turn at once.
    Skip,
    /// The table's pace, in quarters of its normal speed.
    Pace(u32),
}

impl Ask {
    pub fn press(self) -> ActivityPress {
        match self {
            Ask::Act(PlayerAction::Fold) => ActivityPress::new(1, 0),
            Ask::Act(PlayerAction::Check) => ActivityPress::new(2, 0),
            Ask::Act(PlayerAction::Call) => ActivityPress::new(3, 0),
            Ask::Act(PlayerAction::RaiseTo(to)) => ActivityPress::new(4, to),
            Ask::Act(PlayerAction::AllIn) => ActivityPress::new(5, 0),
            Ask::Skip => ActivityPress::new(6, 0),
            Ask::Pace(quarters) => ActivityPress::new(7, quarters),
        }
    }

    pub fn of(press: ActivityPress) -> Option<Self> {
        Some(match press.verb()? {
            1 => Ask::Act(PlayerAction::Fold),
            2 => Ask::Act(PlayerAction::Check),
            3 => Ask::Act(PlayerAction::Call),
            4 => Ask::Act(PlayerAction::RaiseTo(press.amount())),
            5 => Ask::Act(PlayerAction::AllIn),
            6 => Ask::Skip,
            7 => Ask::Pace(press.amount()),
            _ => return None,
        })
    }
}

/// Who has a chair.
#[derive(Clone, Debug, PartialEq)]
pub enum Sitter {
    /// A character of the house.
    House(Personality),
    /// A player's body, which holds the claim on this seat.
    Player {
        /// The body, for the settlement: a hit can end its claim first.
        body: SimId,
        /// The table paid this player out: the player looks on until it gets
        /// up.
        settled: bool,
    },
    /// The player got up. The house folds this hand for it, and takes the
    /// chair with its own chips at the next one.
    Gone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chair {
    pub character: String,
    pub sitter: Sitter,
}

/// A player who sat down during a hand: dealt in from the next one.
#[derive(Clone, Debug, PartialEq)]
struct Arrival {
    body: SimId,
    seat: Seat,
    character: String,
}

/// One thing to show, with the tick on which it is a fact.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub serial: u64,
    pub tick: u64,
    pub what: TableBeat,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TableBeat {
    Think { seat: Seat, decision: Decision },
    Event(PokerEvent),
    /// Another character has the chair now.
    Reseated { seat: Seat, character: String, stack: Chips },
}

impl TableBeat {
    /// The beat as all who are in the room may see it.
    pub fn for_the_room(&self) -> Self {
        match self {
            Self::Think { seat, decision } => Self::Think { seat: *seat, decision: Decision { confidence: 0.0, bluff: false, ..*decision } },
            Self::Event(PokerEvent::HoleCards { seat, .. }) => Self::Event(PokerEvent::HoleCards { seat: *seat, cards: None }),
            _ => self.clone(),
        }
    }
}

/// A table in play.
#[derive(Clone)]
pub struct PokerGame {
    pub table: Table,
    pub chairs: Vec<Chair>,
    arrivals: Vec<Arrival>,
    pub shown: Vec<Shown>,
    next_serial: u64,
    /// Ticks until the last motion is over.
    wait: f32,
    /// The pace, in quarters of normal speed.
    pub pace: u32,
    /// Ticks that the player to act has taken.
    turn_ticks: u32,
    /// What a full stack cost, and its size.
    buy_in: u32,
    stack: Chips,
    turn_seconds: Option<u32>,
    /// The seat of the house that the last hand is dealt to (`last_hand_among`).
    last_hand_to: Option<Seat>,
}

/// The cards of hand `hand` in which the best cards of the house are in one of
/// the seats `among`, and that seat: the first such deal of a seeded sequence.
/// A player's seat gets what falls, which can be better still.
fn dealt_to(seed: u64, hand: u32, seats: usize, players: &[Seat], among: &[Seat]) -> Option<(AuthoredDeal, Seat)> {
    use bevy_poker_core::rand_chacha::{rand_core::{RngCore, SeedableRng}, ChaCha8Rng};
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x1a57_0000_0000);
    rng.set_stream(u64::from(hand));
    (0..1000).find_map(|_| {
        let mut deck: Vec<u8> = (0..52).collect();
        let mut draw = || {
            let at = (rng.next_u64() % deck.len() as u64) as usize;
            Card::from_index(deck.swap_remove(at)).expect("a card of the deck")
        };
        let hole: Vec<[Card; 2]> = (0..seats).map(|_| [draw(), draw()]).collect();
        let board: Vec<Card> = (0..5).map(|_| draw()).collect();
        let score = |seat: &Seat| best_hand(&[&hole[*seat][..], &board].concat()).map(|hand| hand.score());
        let house = || (0..seats).filter(|seat| !players.contains(seat));
        let best = house().max_by_key(score)?;
        let alone = house().all(|seat| seat == best || score(&seat) < score(&best));
        (alone && among.contains(&best)).then(|| (AuthoredDeal { hole: hole.iter().copied().map(Some).collect(), board }, best))
    })
}

/// Every table in play in a room, by its id: a component of the room's root.
#[derive(Component, Clone, Default)]
pub struct PokerGames(pub BTreeMap<String, Arc<PokerGame>>);

impl PokerGames {
    pub fn checksum(&self) -> u64 {
        let mut bytes = Vec::new();
        for (id, game) in &self.0 {
            put_str(&mut bytes, id);
            put_u64(&mut bytes, game.table.fingerprint());
            put_u64(&mut bytes, game.next_serial);
            put_u64(&mut bytes, u64::from(game.wait.to_bits()));
            put_u64(&mut bytes, u64::from(game.pace) << 32 | u64::from(game.turn_ticks));
            put_str(&mut bytes, &format!("{:?}{:?}", game.chairs, game.arrivals));
        }
        checksum_bytes(&bytes)
    }
}

/// A table as the link of a hosted world carries it: what a player's view of
/// it reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PokerRow {
    config: TableConfig,
    /// Each chair: its character, and who plays there.
    chairs: Vec<(String, SitterRow)>,
    shown: Vec<(u64, TableBeat)>,
    pace: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum SitterRow {
    House(Personality),
    Player { body: String, settled: bool },
    Gone,
}

/// The cards dealt to one seat, by the serial of the beat that deals them.
pub type OwnCards = Vec<(u64, [Card; 2])>;

/// The first beat of `shown` at which `seat` has the sitter it has now.
fn sat_down_at<'a>(seat: Seat, shown: impl DoubleEndedIterator<Item = &'a TableBeat> + ExactSizeIterator) -> usize {
    shown.enumerate().rev().find(|(_, what)| matches!(what, TableBeat::Reseated { seat: at, .. } if *at == seat)).map_or(0, |(at, _)| at)
}

impl PokerRow {
    /// The table of a view that decides nothing: its chairs and what was
    /// shown there. Its cards are not dealt. `own` is the seat of this
    /// machine's player and the cards that the host sent to that seat alone.
    /// The deal of a hand waits for them: the two rows can arrive apart, and a
    /// beat is shown once.
    pub fn game(&self, own: Option<(Seat, &OwnCards)>) -> Option<PokerGame> {
        let mut dealt = self.shown.clone();
        if let Some((seat, cards)) = own.filter(|(seat, _)| matches!(self.chairs.get(*seat), Some((_, SitterRow::Player { .. })))) {
            let since = sat_down_at(seat, dealt.iter().map(|(_, what)| what));
            let mut waits = None;
            for (at, (serial, what)) in dealt.iter_mut().enumerate().skip(since) {
                let TableBeat::Event(PokerEvent::HoleCards { seat: to, cards: hand }) = what else { continue };
                if *to != seat {
                    continue;
                }
                *hand = cards.iter().find(|(of, _)| of == serial).map(|(_, hand)| *hand);
                if hand.is_none() {
                    waits = Some(at);
                    break;
                }
            }
            dealt.truncate(waits.unwrap_or(dealt.len()));
        }
        let table = Table::new(self.config.clone()).map_err(|error| warn!("poker: the host sent no table: {error}")).ok()?;
        let sitter = |row: &SitterRow| match row {
            SitterRow::House(personality) => Sitter::House(personality.clone()),
            SitterRow::Player { body, settled } => Sitter::Player { body: SimId::from_snapshot(body.clone()), settled: *settled },
            SitterRow::Gone => Sitter::Gone,
        };
        Some(PokerGame {
            table,
            chairs: self.chairs.iter().map(|(character, row)| Chair { character: character.clone(), sitter: sitter(row) }).collect(),
            arrivals: Vec::new(),
            // The host sent only what is final.
            next_serial: dealt.last().map_or(0, |(serial, _)| serial + 1),
            shown: dealt.into_iter().map(|(serial, what)| Shown { serial, tick: 0, what }).collect(),
            wait: 0.0,
            pace: self.pace,
            turn_ticks: 0,
            buy_in: 0,
            stack: 0,
            turn_seconds: None,
            last_hand_to: None,
        })
    }
}

impl PokerGame {
    /// The cards dealt to the player at `seat`, for that player alone.
    pub fn cards_of(&self, seat: Seat, final_at: impl Fn(u64) -> bool) -> OwnCards {
        if !matches!(self.chairs.get(seat).map(|chair| &chair.sitter), Some(Sitter::Player { .. })) {
            return OwnCards::new();
        }
        let since = sat_down_at(seat, self.shown.iter().map(|shown| &shown.what));
        self.shown
            .iter()
            .skip(since)
            .take_while(|shown| final_at(shown.tick))
            .filter_map(|shown| match &shown.what {
                TableBeat::Event(PokerEvent::HoleCards { seat: to, cards: Some(cards) }) if *to == seat => Some((shown.serial, *cards)),
                _ => None,
            })
            .collect()
    }

    /// The table for the link, with the beats whose ticks are `final_at`. It
    /// goes to all who are in the room, so it has nobody's cards
    /// ([`Self::cards_of`]) and nothing that tells what a character thinks of
    /// its own.
    pub fn row(&self, final_at: impl Fn(u64) -> bool) -> PokerRow {
        let sitter = |sitter: &Sitter| match sitter {
            Sitter::House(personality) => SitterRow::House(personality.clone()),
            Sitter::Player { body, settled } => SitterRow::Player { body: body.as_str().to_owned(), settled: *settled },
            Sitter::Gone => SitterRow::Gone,
        };
        PokerRow {
            // The seed and the authored cards tell every card to come.
            config: TableConfig { seed: 0, deals: Vec::new(), ..self.table.config().clone() },
            chairs: self.chairs.iter().map(|chair| (chair.character.clone(), sitter(&chair.sitter))).collect(),
            shown: self.shown.iter().take_while(|shown| final_at(shown.tick)).map(|shown| (shown.serial, shown.what.for_the_room())).collect(),
            pace: self.pace,
        }
    }

    fn new(def: &TableDef, body: SimId, character: &str, name: impl Fn(&str) -> String, seed: u64) -> Result<Self, String> {
        let house = |id: &String| {
            let plays = personality(id);
            if plays.is_none() {
                warn!("poker: table {} names {id}, who does not play cards", def.id);
            }
            Some(Chair { character: id.clone(), sitter: Sitter::House(plays?) })
        };
        // A character does not sit across from itself.
        let chairs: Vec<Chair> = std::iter::once(Chair { character: character.to_owned(), sitter: Sitter::Player { body, settled: false } })
            .chain(def.characters.iter().filter(|id| *id != character).filter_map(house))
            .collect();
        let among: Vec<Seat> = (0..chairs.len()).filter(|&seat| def.last_hand_among.contains(&chairs[seat].character)).collect();
        let last = def.max_hands.filter(|_| !among.is_empty()).and_then(|hands| hands.checked_sub(1));
        let arranged = last.and_then(|hand| Some((hand, dealt_to(seed, hand, chairs.len(), &[0], &among)?)));
        let mut deals = Vec::new();
        let mut last_hand_to = None;
        if let Some((hand, (deal, seat))) = arranged {
            deals.resize(hand as usize, AuthoredDeal::default());
            deals.push(deal);
            last_hand_to = Some(seat);
        }
        let table = Table::new(TableConfig {
            seats: chairs.iter().map(|chair| SeatConfig { name: name(&chair.character), stack: def.stack }).collect(),
            stakes: Stakes { small_blind: def.stakes.0, big_blind: def.stakes.1 },
            seed,
            first_button: Some((seed % chairs.len() as u64) as Seat),
            deals,
            limits: SessionLimits { heroes: vec![0], end_when_heroes_bust: last_hand_to.is_none(), refills: last_hand_to.is_some(), max_hands: def.max_hands, hero_target: def.target },
        })
        .map_err(|error| error.to_string())?;
        Ok(Self {
            table,
            chairs,
            arrivals: Vec::new(),
            shown: Vec::new(),
            next_serial: 0,
            wait: 0.0,
            pace: 4,
            turn_ticks: 0,
            buy_in: def.buy_in,
            stack: def.stack,
            turn_seconds: def.turn_seconds,
            last_hand_to,
        })
    }

    /// The hand in play is the last one, and it is dealt to a seat.
    fn on_the_last_hand(&self) -> bool {
        self.last_hand_to.is_some() && self.table.config().limits.max_hands == Some(self.table.hands_dealt())
    }

    /// Seats of players who still have chips in the game.
    pub fn players(&self) -> impl Iterator<Item = Seat> + '_ {
        self.chairs.iter().enumerate().filter(|(_, chair)| matches!(chair.sitter, Sitter::Player { settled: false, .. })).map(|(seat, _)| seat)
    }

    /// The seat whose player the table waits for, and what it may do.
    pub fn waits_for(&self) -> Option<LegalActions> {
        let legal = self.table.legal_actions()?;
        (self.wait <= 0.0 && self.players().any(|seat| seat == legal.seat)).then_some(legal)
    }

    /// Coins for `chips`, at the rate of the buy-in.
    fn worth(&self, chips: Chips) -> i32 {
        (u64::from(chips) * u64::from(self.buy_in) / u64::from(self.stack.max(1))).min(i32::MAX as u64) as i32
    }

    /// Give the player who leaves with `chips` what it won, or take what it lost.
    fn pay(&self, chips: Chips, wallet: &mut BodyWallet) {
        let change = self.worth(chips) - self.worth(self.stack);
        if change >= 0 {
            wallet.add(change);
        } else {
            let loss = (-change).min(wallet.balance.max(0));
            wallet.balance -= loss;
        }
    }

    fn show(&mut self, tick: u64, what: TableBeat) {
        // What came before the hand in play is of no use to a new viewer.
        if matches!(what, TableBeat::Event(PokerEvent::HandStarted { .. })) {
            let last = self.shown.iter().rposition(|shown| matches!(shown.what, TableBeat::Event(PokerEvent::HandStarted { .. })));
            self.shown.drain(..last.unwrap_or(0));
        }
        self.shown.push(Shown { serial: self.next_serial, tick, what });
        self.next_serial += 1;
    }

    fn show_events(&mut self, tick: u64, events: Vec<PokerEvent>) {
        self.wait += pace::events_seconds(&events) * TICKS;
        for event in events {
            self.show(tick, TableBeat::Event(event));
        }
    }

    fn act(&mut self, tick: u64, seat: Seat, action: PlayerAction) {
        match self.table.act(seat, action) {
            Ok(events) => {
                self.turn_ticks = 0;
                self.show_events(tick, events);
            }
            Err(error) => warn!("poker: the table refused {action:?} from seat {seat}: {error}"),
        }
    }

    /// The choice of a house player: a function of what the seat sees and of
    /// the seed, the hand and the turn.
    fn decide(&self, seat: Seat, personality: &Personality, legal: &LegalActions) -> Decision {
        use bevy_poker_core::rand_chacha::{rand_core::SeedableRng, ChaCha8Rng};
        let mut rng = ChaCha8Rng::seed_from_u64(self.table.config().seed ^ 0x5eed_0000_0000);
        rng.set_stream(u64::from(self.table.hands_dealt()) << 16 | self.table.history().len() as u64);
        let mut decision = PersonalityStrategy::new(personality.clone()).decide(&Observation::of(&self.table, seat), legal, &mut rng);
        let keeps = self.last_hand_to == Some(seat) && self.on_the_last_hand() && decision.action == PlayerAction::Fold;
        if keeps || !legal.allows(decision.action) {
            decision.action = if legal.can_check { PlayerAction::Check } else { PlayerAction::Call };
        }
        decision
    }

    /// Between hands: chairs change hands, and the next hand is dealt.
    fn between_hands(&mut self, tick: u64, name: &dyn Fn(&str) -> String) {
        for seat in 0..self.chairs.len() {
            if self.chairs[seat].sitter == Sitter::Gone {
                // The player took its chips away. The house brings as many.
                let character = self.chairs[seat].character.clone();
                let plays = personality(&character).unwrap_or_else(Personality::conservative);
                self.chairs[seat].sitter = Sitter::House(plays);
            }
        }
        for Arrival { body, seat, character } in std::mem::take(&mut self.arrivals) {
            if let Err(error) = self.table.reseat(seat, name(&character), self.stack) {
                warn!("poker: {character} could not take seat {seat}: {error}");
                continue;
            }
            self.chairs[seat] = Chair { character: character.clone(), sitter: Sitter::Player { body, settled: false } };
            self.show(tick, TableBeat::Reseated { seat, character, stack: self.stack });
        }
        if self.last_hand_to.is_some() {
            for seat in 0..self.chairs.len() {
                if self.table.stacks()[seat] == 0 {
                    let character = self.chairs[seat].character.clone();
                    if let Err(error) = self.table.reseat(seat, name(&character), self.stack) {
                        warn!("poker: {character} could not get new chips: {error}");
                        continue;
                    }
                    self.show(tick, TableBeat::Reseated { seat, character, stack: self.stack });
                }
            }
        }
        self.table.set_heroes(self.players().collect());
        match self.table.start_hand() {
            Ok(events) => self.show_events(tick, events),
            Err(error) => error!("poker: could not deal: {error}"),
        }
    }

    /// One tick of the table, after the players' presses.
    fn advance(&mut self, tick: u64, name: &dyn Fn(&str) -> String) {
        if self.wait > 0.0 {
            self.wait = (self.wait - self.pace as f32 / 4.0).max(0.0);
            return;
        }
        match self.table.phase().clone() {
            TablePhase::Over(_) => {}
            TablePhase::BetweenHands => self.between_hands(tick, name),
            TablePhase::Acting { seat } => {
                let Some(legal) = self.table.legal_actions() else { return };
                match self.chairs[seat].sitter.clone() {
                    Sitter::House(personality) => {
                        let decision = self.decide(seat, &personality, &legal);
                        self.wait += pace::think_seconds(&decision) * TICKS;
                        self.show(tick, TableBeat::Think { seat, decision });
                        self.act(tick, seat, decision.action);
                    }
                    Sitter::Gone => self.act(tick, seat, PlayerAction::Fold),
                    Sitter::Player { .. } => {
                        self.turn_ticks += 1;
                        // Nobody else waits at a table of one player.
                        let limit = self.turn_seconds.filter(|_| self.players().count() + self.arrivals.len() > 1);
                        if limit.is_some_and(|limit| self.turn_ticks > limit * TICKS as u32) {
                            self.act(tick, seat, if legal.can_check { PlayerAction::Check } else { PlayerAction::Fold });
                        }
                    }
                }
            }
        }
    }

    /// Carry out what the player in `seat` asked.
    fn ask(&mut self, tick: u64, seat: Seat, ask: Ask) {
        match ask {
            Ask::Act(action) => {
                if self.waits_for().is_some_and(|legal| legal.seat == seat && legal.allows(action)) {
                    self.act(tick, seat, action);
                }
            }
            // The pace belongs to a player who shares the table with none.
            Ask::Skip if self.players().count() == 1 => self.wait = 0.0,
            Ask::Pace(quarters) if self.players().count() == 1 => self.pace = quarters.clamp(1, 64),
            Ask::Skip | Ask::Pace(_) => {}
        }
    }

    /// How a player who leaves the game now with `chips` did.
    fn ending(&self, seat: Seat, chips: Chips) -> &'static str {
        match self.table.phase() {
            TablePhase::Over(outcome) => match outcome.end {
                SessionEnd::LastStanding { winner: first } | SessionEnd::TargetReached { seat: first } if first == seat => "won",
                _ if chips > self.stack => "won",
                _ => "lost",
            },
            _ if chips == 0 => "lost",
            _ => "left",
        }
    }
}

const WHO: ParamSpec = ParamSpec {
    name: "who",
    kind: ParamKind::Individual,
    summary: "the body that sits down: `@initiator` in a conversation, or the character id of the body a player drives",
};
const TABLE: ParamSpec = ParamSpec { name: "table", kind: ParamKind::Name, summary: "the table's id in the poker tables data" };

pub(crate) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("poker", "sit"),
            summary: "sit a player down at a poker table; `activity.ended poker.<table>` answers won, lost or left, and `poker.<table>.last_hand` who won the last hand",
            params: &[WHO, TABLE],
        },
        sit,
    );
    app.publish_command(
        CommandDescriptor { id: CommandId::new("poker", "leave"), summary: "get a player up from its poker table", params: &[WHO] },
        leave,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("poker", "can_sit"),
            summary: "true while a player has the coins for a seat at a poker table, and the table has a chair for it",
            params: &[WHO, TABLE],
        },
        can_sit,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("poker", "in_play"),
            summary: "true while a player has a seat at a poker table, also after the last hand until it gets up",
            params: &[TABLE],
        },
        in_play,
    );
}

fn in_play(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let Some(id) = args[0].as_name().filter(|id| world.get_resource::<PokerTables>().is_some_and(|tables| tables.get(id).is_some())) else {
        return ConditionOutcome::unanswerable("`poker.in_play` takes a poker table");
    };
    let open = claim::games_everywhere::<PokerGames>(world).iter().any(|games| games.0.contains_key(id));
    ConditionOutcome::from_bool(open, || WhyNot::new("poker.in_play", id.to_owned(), "nobody sits there"))
}

fn can_sit(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let def = args[1].as_name().and_then(|id| world.get_resource::<PokerTables>()?.get(id));
    let Some(def) = def else {
        return ConditionOutcome::unanswerable("`poker.can_sit` takes a player and a poker table");
    };
    let player = world.try_query::<(Entity, &SimId, &CharacterForm, &BodyWallet, &DrivingParticipant)>().and_then(|mut bodies| {
        bodies.iter(world).find(|(_, id, form, ..)| claim::names(&args[0], id, Some(form.id()))).map(|(body, _, _, wallet, _)| (body, wallet.balance))
    });
    let Some((body, purse)) = player else {
        return ConditionOutcome::unanswerable(format!("{:?} is no body with a wallet that a player drives", args[0]));
    };
    let full = claim::games_beside::<PokerGames>(world, body).and_then(|games| games.0.get(&def.id))
        .is_some_and(|game| !matches!(game.table.phase(), TablePhase::Over(_)) && chair_for(game, "").is_none());
    let open = !full && i64::from(purse) >= i64::from(def.buy_in);
    ConditionOutcome::from_bool(open, || {
        let why = if full { "every chair has a player".to_owned() } else { format!("a seat costs {}, and the player has {purse}", def.buy_in) };
        WhyNot::new("poker.can_sit", def.id.clone(), why)
    })
}

fn sit(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(id) = args[1].as_name() else {
        return CommandOutcome::refused("`table` must be a name");
    };
    let Some(def) = world.resource::<PokerTables>().get(id).cloned() else {
        let known: Vec<String> = world.resource::<PokerTables>().0.iter().map(|table| table.id.clone()).collect();
        return CommandOutcome::refused(format!("no poker table `{id}`; the tables are {known:?}"));
    };
    if claim::is_decided_elsewhere(world) {
        return CommandOutcome::Done;
    }
    let body = match claim::driven_body(world, &args[0], context) {
        Ok(body) => body,
        Err(why) => return CommandOutcome::refused(why),
    };
    match sit_down(world, body, &def) {
        Ok(()) => CommandOutcome::Done,
        Err(why) => CommandOutcome::refused(why),
    }
}

/// Give `body` a chair at the table `def`, and open the table if nobody
/// plays there.
pub fn sit_down(world: &mut World, body: Entity, def: &TableDef) -> Result<(), String> {
    let purse = world.get::<BodyWallet>(body).map_or(0, |wallet| wallet.balance);
    if i64::from(purse) < i64::from(def.buy_in) {
        return Err(format!("a seat at {} costs {}, and the player has {purse}", def.name, def.buy_in));
    }
    let sim = world.get::<SimId>(body).cloned().ok_or("the body has no identity in the simulation")?;
    let character = world.get::<CharacterForm>(body).map(|form| form.id().to_owned());
    let character = character.filter(|id| personality(id).is_some()).unwrap_or_else(|| DEFAULT_CHARACTER.to_owned());
    let tick = world.get_resource::<SimTick>().map_or(0, |tick| tick.0);
    let root = claim::root_of(world, body).ok_or("the body is in no live room")?;
    let open = world.get::<PokerGames>(root).and_then(|games| games.0.get(&def.id).cloned());
    let (open, finished) = match open {
        Some(game) if matches!(game.table.phase(), TablePhase::Over(_)) => (None, Some(game)),
        open => (open, None),
    };
    let (seat, game) = match open {
        Some(mut game) => {
            let seat = chair_for(&game, &character).ok_or("every chair at the table has a player")?;
            let playing = Arc::make_mut(&mut game);
            playing.arrivals.push(Arrival { body: sim, seat, character });
            (seat, game)
        }
        None => {
            let catalog = world.get_resource::<CharacterCatalog>().cloned();
            let name = |id: &str| catalog.as_ref().and_then(|catalog| catalog.display_name(id)).unwrap_or(id).to_owned();
            // The tick of the visit: another visit is another deal, and a
            // replay of this one is the same deal.
            let seed = checksum_bytes(format!("{}/{tick}", def.id).as_bytes());
            (0, Arc::new(PokerGame::new(def, sim, &character, name, seed)?))
        }
    };
    claim::take_seat(world, body, &activity(&def.id), seat as u8)?;
    if let Some(finished) = finished {
        // Players still look at the last game. It is over, so each is paid
        // now if it was not yet, and gets up.
        settle_the_last_of(world, &finished, &activity(&def.id));
        claim::release_the_others(world, body);
    }
    world.entity_mut(root).entry::<PokerGames>().or_default().get_mut().0.insert(def.id.clone(), game);
    Ok(())
}

/// Pay each player of a finished game that the table did not pay yet.
fn settle_the_last_of(world: &mut World, game: &PokerGame, activity: &str) {
    for (seat, chair) in game.chairs.iter().enumerate() {
        let Sitter::Player { body: sim, settled: false } = &chair.sitter else { continue };
        let chips = game.table.stacks()[seat];
        let mut wallets = world.query::<(Entity, &SimId, &mut BodyWallet)>();
        let mut paid = None;
        if let Some((body, _, mut wallet)) = wallets.iter_mut(world).find(|(_, id, _)| *id == sim) {
            game.pay(chips, &mut wallet);
            paid = Some(body);
        }
        let mut state = bevy::ecs::system::SystemState::<Endings>::new(world);
        if let Ok(mut endings) = state.get_mut(world) {
            endings.record(paid, activity, game.ending(seat, chips));
        }
        state.apply(world);
    }
}

/// The chair a new player takes: a chair of the same character, else one with
/// no chips, else the last of the house.
fn chair_for(game: &PokerGame, character: &str) -> Option<Seat> {
    let free = |seat: &Seat| {
        !matches!(game.chairs[*seat].sitter, Sitter::Player { .. }) && !game.arrivals.iter().any(|arrival| arrival.seat == *seat)
    };
    let stacks = game.table.stacks();
    let chairs = || (0..game.chairs.len()).filter(free);
    chairs()
        .find(|&seat| game.chairs[seat].character == character)
        .or_else(|| chairs().find(|&seat| stacks[seat] == 0))
        .or_else(|| chairs().last())
}

fn leave(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    if claim::is_decided_elsewhere(world) {
        return CommandOutcome::Done;
    }
    let body = match claim::driven_body(world, &args[0], context) {
        Ok(body) => body,
        Err(why) => return CommandOutcome::refused(why),
    };
    if world.get::<AtActivity>(body).is_none_or(|claim| !claim.activity.starts_with("poker.")) {
        return CommandOutcome::refused("the player is not at a poker table");
    }
    // The table sees that the claim is gone, as it does when a hit ends it.
    world.entity_mut(body).remove::<AtActivity>();
    CommandOutcome::Done
}

/// One tick of each table.
pub(crate) fn play(
    mut commands: Commands,
    mut rooms: Query<(&LiveRoomInstance, &mut PokerGames)>,
    seated: Seated,
    tick: Option<Res<SimTick>>,
    catalog: Res<CharacterCatalog>,
    mut wallets: Query<(Entity, &SimId, &mut BodyWallet)>,
    mut endings: Endings,
) {
    let tick = tick.map_or(0, |tick| tick.0);
    let name = |id: &str| catalog.display_name(id).unwrap_or(id).to_owned();
    for (&room, mut games) in rooms.iter_mut().sort::<&LiveRoomInstance>().filter(|(_, games)| !games.0.is_empty()) {
        games.0.retain(|id, game| {
            let activity = activity(id);
            let game = Arc::make_mut(game);
            // An arrival that got up again before it was dealt in, or whose
            // game ended before its first hand: it paid nothing, and it has no
            // chair to get up from.
            let no_more_hands = matches!(game.table.phase(), TablePhase::Over(_));
            game.arrivals.retain(|arrival| match seated.at(room, &activity, arrival.seat as u8) {
                Some((body, press)) if no_more_hands || press == ActivityPress::LEAVE => {
                    commands.entity(body).remove::<AtActivity>();
                    false
                }
                held => held.is_some(),
            });
            let mut someone = !game.arrivals.is_empty();
            for seat in 0..game.chairs.len() {
                let Sitter::Player { body: sim, settled } = game.chairs[seat].sitter.clone() else { continue };
                let at = seated.at(room, &activity, seat as u8);
                let leaves = at.is_none_or(|(_, press)| press == ActivityPress::LEAVE);
                if let Some((_, press)) = at.filter(|_| !leaves && !settled) {
                    if let Some(ask) = Ask::of(press) {
                        game.ask(tick, seat, ask);
                    }
                }
                let chips = game.table.stacks()[seat];
                // Settle when the last chips have been seen to move.
                let over = game.wait <= 0.0
                    && (matches!(game.table.phase(), TablePhase::Over(_)) || (*game.table.phase() == TablePhase::BetweenHands && chips == 0 && game.last_hand_to.is_none()));
                if !settled && (leaves || over) {
                    let mut body = None;
                    if let Some((entity, _, mut wallet)) = wallets.iter_mut().find(|(_, id, _)| **id == sim) {
                        body = Some(entity);
                        game.pay(chips, &mut wallet);
                    }
                    let ending = game.ending(seat, chips);
                    info!("poker: seat {seat} is done at {id} with {chips} chips: {ending}");
                    endings.record(body, &activity, ending);
                    game.chairs[seat].sitter = Sitter::Player { body: sim, settled: true };
                }
                if leaves {
                    if let Some((body, _)) = at {
                        commands.entity(body).remove::<AtActivity>();
                    }
                    game.chairs[seat].sitter = Sitter::Gone;
                } else {
                    someone = true;
                }
            }
            let shown = game.next_serial;
            game.advance(tick, &name);
            // The main pot, which is the first one paid.
            let won = game.shown.iter().filter(|beat| beat.serial >= shown).find_map(|beat| match &beat.what {
                TableBeat::Event(PokerEvent::PotAwarded { shares, .. }) => shares.iter().max_by_key(|(_, chips)| *chips).map(|(seat, _)| *seat),
                _ => None,
            });
            if let Some(seat) = won {
                let result = match game.chairs[seat].sitter {
                    Sitter::Player { .. } => "player",
                    _ => game.chairs[seat].character.as_str(),
                };
                let guest = game.chairs.iter().find_map(|chair| match &chair.sitter {
                    Sitter::Player { body, .. } => wallets.iter().find(|(_, id, _)| *id == body).map(|(body, ..)| body),
                    _ => None,
                });
                endings.record(guest, &format!("{activity}.last_hand"), result);
            }
            // The house does not play on without a guest.
            someone
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A story's table gives its last hand to the player or to one of the
    /// characters that it names, whether the player calls, folds or goes all in.
    #[test]
    fn the_last_hand_of_a_story_goes_to_one_of_its_people() {
        let tables = PokerTables::load();
        let def = tables.get("wet_whistle_date").unwrap();
        let mut wins = BTreeMap::<String, u32>::new();
        for seed in 0..60u64 {
            let mut game = PokerGame::new(def, SimId::player_slot(0), DEFAULT_CHARACTER, str::to_owned, seed).unwrap();
            for tick in 0..200_000 {
                game.wait = 0.0;
                if matches!(game.table.phase(), TablePhase::Over(_)) {
                    break;
                }
                match game.waits_for() {
                    Some(legal) => {
                        let ask = match seed % 3 {
                            0 if legal.can_check => PlayerAction::Check,
                            0 => PlayerAction::Call,
                            1 => PlayerAction::AllIn,
                            _ => PlayerAction::Fold,
                        };
                        let ask = if legal.allows(ask) { ask } else if legal.can_check { PlayerAction::Check } else { PlayerAction::Call };
                        game.act(tick, legal.seat, ask);
                    }
                    None => game.advance(tick, &str::to_owned),
                }
            }
            assert_eq!(game.table.hands_dealt(), 4, "seed {seed}: every hand is played");
            let from = game.shown.iter().rposition(|beat| matches!(beat.what, TableBeat::Event(PokerEvent::HandStarted { .. }))).unwrap();
            let winner = game.shown[from..].iter().find_map(|beat| match &beat.what {
                TableBeat::Event(PokerEvent::PotAwarded { shares, .. }) => shares.iter().max_by_key(|(_, chips)| *chips).map(|(seat, _)| *seat),
                _ => None,
            });
            let winner = game.chairs[winner.unwrap()].character.clone();
            assert!([DEFAULT_CHARACTER, "npc_fia", "npc_galwah"].contains(&winner.as_str()), "seed {seed}: {winner} won the last hand");
            *wins.entry(winner).or_default() += 1;
        }
        assert_eq!(wins.len(), 3, "each of the three can win it: {wins:?}");
        eprintln!("last hands: {wins:?}");
    }
}
