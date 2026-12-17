//! Computer players: a strategy decides from an observation and the legal
//! actions, never from the table.
//!
//! The built-in strategy is one rule with dials ([`Personality`]): it
//! estimates its hand's equity against the opponents still in the hand by
//! dealing out their unknown cards at random (only the cards it can see are
//! excluded), then weighs that against the price of the pot, its looseness,
//! its aggression and its taste for bluffing. The four presets are four
//! settings of the dials.

use rand::seq::SliceRandom;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::cards::{full_deck, Card};
use crate::hand::score;
use crate::observation::Observation;
use crate::table::{Chips, LegalActions, PlayerAction, Street};

/// A choice, and how hard it was: `deliberation` is 0 for an obvious action
/// and 1 for a close call. A presentation can use it for thinking time and
/// for the face a character makes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub action: PlayerAction,
    pub deliberation: f32,
    /// The equity the strategy believed it had, 0..1 (for reactions).
    pub confidence: f32,
    /// The action is a bluff: a bet or raise with a weak hand.
    pub bluff: bool,
}

/// Something that plays a seat.
pub trait Strategy: Send + Sync {
    fn decide(&mut self, observation: &Observation, legal: &LegalActions, rng: &mut ChaCha8Rng) -> Decision;
}

/// The dials of the built-in strategy. Each is 0..1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Personality {
    pub name: String,
    /// How weak a hand it will play on: a loose player calls with less.
    pub looseness: f32,
    /// How often it bets or raises rather than calls, and how big.
    pub aggression: f32,
    /// How often it bets with a weak hand.
    pub bluffing: f32,
    /// How carefully it reckons: more samples and less noise in its equity.
    pub analysis: f32,
}

impl Personality {
    /// Plays few hands, rarely bluffs, bets when it has it.
    pub fn conservative() -> Self {
        Self { name: "Conservative".into(), looseness: 0.15, aggression: 0.35, bluffing: 0.03, analysis: 0.5 }
    }

    /// Bets and raises often, bluffs, puts on pressure.
    pub fn aggressive() -> Self {
        Self { name: "Aggressive".into(), looseness: 0.6, aggression: 0.85, bluffing: 0.25, analysis: 0.4 }
    }

    /// Plays the odds closely, sizes bets to the pot, bluffs in balance.
    pub fn analytical() -> Self {
        Self { name: "Analytical".into(), looseness: 0.35, aggression: 0.55, bluffing: 0.1, analysis: 1.0 }
    }

    /// Plays most hands and calls too much; seldom raises.
    pub fn loose() -> Self {
        Self { name: "Loose".into(), looseness: 0.9, aggression: 0.2, bluffing: 0.08, analysis: 0.2 }
    }

    pub fn preset(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "conservative" | "tight" => Some(Self::conservative()),
            "aggressive" => Some(Self::aggressive()),
            "analytical" => Some(Self::analytical()),
            "loose" => Some(Self::loose()),
            _ => None,
        }
    }
}

/// The built-in strategy, steered by a [`Personality`].
#[derive(Clone, Debug)]
pub struct PersonalityStrategy {
    pub personality: Personality,
}

impl PersonalityStrategy {
    pub fn new(personality: Personality) -> Self {
        Self { personality }
    }
}

/// The chance `hole` wins against `opponents` random hands with `board` and
/// the cards still to come, from `samples` deals. A split counts as a share.
/// Only `hole` and `board` are excluded from the unknown cards.
pub fn estimate_equity(hole: [Card; 2], board: &[Card], opponents: usize, samples: u32, rng: &mut ChaCha8Rng) -> f32 {
    if opponents == 0 {
        return 1.0;
    }
    let known: Vec<Card> = hole.iter().chain(board).copied().collect();
    let mut unknown: Vec<Card> = full_deck().into_iter().filter(|c| !known.contains(c)).collect();
    let need = 5 - board.len() + 2 * opponents;
    if unknown.len() < need {
        return 0.5;
    }
    let mut total = 0.0f32;
    let mut mine = [Card::from_index(0).unwrap(); 7];
    let mut theirs = [Card::from_index(0).unwrap(); 7];
    for _ in 0..samples.max(1) {
        let (drawn, _) = unknown.partial_shuffle(rng, need);
        let full_board: Vec<Card> = board.iter().copied().chain(drawn[..5 - board.len()].iter().copied()).collect();
        mine[..2].copy_from_slice(&hole);
        mine[2..].copy_from_slice(&full_board);
        let my_score = score(&mine);
        let mut best_other = 0;
        let mut ties = 0usize;
        for o in 0..opponents {
            let at = 5 - board.len() + 2 * o;
            theirs[..2].copy_from_slice(&drawn[at..at + 2]);
            theirs[2..].copy_from_slice(&full_board);
            let s = score(&theirs);
            match s.cmp(&best_other) {
                std::cmp::Ordering::Greater => {
                    best_other = s;
                    ties = usize::from(s == my_score);
                }
                std::cmp::Ordering::Equal if s == my_score => ties += 1,
                _ => {}
            }
        }
        if my_score > best_other {
            total += 1.0;
        } else if my_score == best_other {
            total += 1.0 / (ties as f32 + 1.0);
        }
    }
    total / samples.max(1) as f32
}

impl Strategy for PersonalityStrategy {
    fn decide(&mut self, obs: &Observation, legal: &LegalActions, rng: &mut ChaCha8Rng) -> Decision {
        let p = &self.personality;
        let Some(hole) = obs.hole else {
            return Decision { action: PlayerAction::Fold, deliberation: 0.0, confidence: 0.0, bluff: false };
        };
        let opponents = obs.opponents_in_hand().max(1);
        let samples = (60.0 + 440.0 * p.analysis) as u32;
        let raw = estimate_equity(hole, &obs.board, opponents, samples, rng);
        // A careless player misjudges its hand.
        let noise = (1.0 - p.analysis) * 0.12;
        let equity = (raw + rng.gen_range(-noise..=noise)).clamp(0.0, 1.0);
        // Equity against the field, scaled to "how good is this hand here": one
        // opponent's fair share is 1/(n+1).
        let fair = 1.0 / (opponents as f32 + 1.0);
        let strength = ((equity - fair) / (1.0 - fair)).clamp(-1.0, 1.0);

        let pot = legal.pot.max(1);
        let price = legal.to_call as f32 / (pot + legal.to_call) as f32;
        let preflop = obs.street == Some(Street::Preflop);
        // Looseness lowers the bar to continue; position helps a little.
        let late = obs.seats_behind() == 0;
        let slack = (p.looseness - 0.4) * 0.25 + if late { 0.03 } else { 0.0 };
        let continue_bar = price - slack + if preflop { 0.02 } else { 0.0 };
        let value_bar = 0.45 - 0.25 * p.aggression;
        let deliberation = (1.0 - ((equity - continue_bar).abs() * 4.0)).clamp(0.0, 1.0);
        let raises = obs.raises_this_street();

        let size = |rng: &mut ChaCha8Rng, strength: f32| -> Chips {
            // A bet of half the pot to the pot and a quarter, bigger for an
            // aggressive player and a strong hand.
            let fraction = 0.45 + 0.5 * p.aggression + 0.3 * strength.max(0.0) + rng.gen_range(-0.1f32..0.1);
            let base = if legal.raise_is_bet { 0 } else { legal.current_bet };
            let preflop_open = preflop && legal.current_bet <= obs.stakes.big_blind;
            let add = if preflop_open {
                obs.stakes.big_blind * (2 + (p.aggression * 2.0) as Chips)
            } else {
                ((pot as f32) * fraction) as Chips
            };
            base + add.max(obs.stakes.big_blind)
        };
        let raise_to = |rng: &mut ChaCha8Rng, strength: f32| -> Option<PlayerAction> {
            let to = size(rng, strength);
            legal.clamp_raise(to)
        };
        let decision = |action, bluff| Decision { action, deliberation, confidence: equity, bluff };

        if preflop {
            // Before the flop a player picks the hands it plays, not the price:
            // its heads-up equity (0.3 to 0.85) against a bar its looseness sets.
            // About the top 18% of hands for the conservative player, about 65%
            // for the loose one; each raise faced tightens the bar.
            let heads_up = estimate_equity(hole, &[], 1, samples / 2, rng) + rng.gen_range(-noise..=noise) * 0.5;
            let play_bar = 0.6 - 0.16 * p.looseness + 0.04 * raises as f32;
            let raise_bar = play_bar + 0.1 - 0.08 * p.aggression;
            let close = (1.0 - (heads_up - play_bar).abs() * 8.0).clamp(0.0, 1.0);
            let decision = |action, bluff| Decision { action, deliberation: close, confidence: heads_up, bluff };
            if heads_up >= raise_bar && rng.gen::<f32>() < 0.45 + 0.55 * p.aggression {
                if let Some(action) = raise_to(rng, (heads_up - 0.5) * 2.0) {
                    return decision(action, false);
                }
            }
            let cheap = legal.to_call <= obs.stakes.big_blind / 2;
            if heads_up >= play_bar || (cheap && heads_up >= play_bar - 0.06) {
                return decision(if legal.can_check { PlayerAction::Check } else { PlayerAction::Call }, false);
            }
            if legal.can_check {
                return decision(PlayerAction::Check, false);
            }
            if raises == 0 && rng.gen::<f32>() < p.bluffing * p.aggression * 0.6 {
                if let Some(action) = raise_to(rng, 0.0) {
                    return decision(action, true);
                }
            }
            return decision(PlayerAction::Fold, false);
        }

        if legal.can_check {
            // Nothing to call: bet for value, sometimes bluff, else check.
            let wants_value = strength > value_bar && rng.gen::<f32>() < 0.55 + 0.45 * p.aggression;
            let wants_bluff = !wants_value
                && raises == 0
                && rng.gen::<f32>() < p.bluffing * if late { 1.4 } else { 0.8 };
            if wants_value || wants_bluff {
                if let Some(action) = raise_to(rng, strength) {
                    return decision(action, wants_bluff);
                }
            }
            return decision(PlayerAction::Check, false);
        }

        // Facing a bet.
        let raise_bar = value_bar + 0.15 + 0.1 * raises as f32;
        if strength > raise_bar && rng.gen::<f32>() < 0.35 + 0.6 * p.aggression {
            if let Some(action) = raise_to(rng, strength) {
                return decision(action, false);
            }
        }
        if equity >= continue_bar {
            return decision(PlayerAction::Call, false);
        }
        // Too weak for the price. A re-bluff, or a stubborn call, now and then.
        if raises <= 1 && rng.gen::<f32>() < p.bluffing * 0.35 {
            if let Some(action) = raise_to(rng, 0.0) {
                return decision(action, true);
            }
        }
        let stubborn = p.looseness * 0.25 * (1.0 - price);
        if rng.gen::<f32>() < stubborn {
            return decision(PlayerAction::Call, false);
        }
        decision(PlayerAction::Fold, false)
    }
}

/// A strategy that always takes the cheapest legal action: checks or calls.
/// For tests and as a stand-in.
#[derive(Clone, Copy, Debug, Default)]
pub struct CallingStation;

impl Strategy for CallingStation {
    fn decide(&mut self, _: &Observation, legal: &LegalActions, _: &mut ChaCha8Rng) -> Decision {
        let action = if legal.can_check { PlayerAction::Check } else { PlayerAction::Call };
        Decision { action, deliberation: 0.0, confidence: 0.5, bluff: false }
    }
}

/// A strategy that plays a script: each turn it takes the next scripted step,
/// and when the script is spent (or a step is not legal at that moment) it
/// plays `then`. For authored scenes, tutorials and showcases.
///
/// A step that cannot be taken as written is mended rather than dropped: a
/// check facing a bet calls, a call with nothing to call checks, a raise is
/// clamped into the legal sizes, and a raise when none is legal calls.
pub struct Scripted {
    steps: std::collections::VecDeque<ScriptStep>,
    then: Box<dyn Strategy>,
}

/// One scripted turn: the action and how long the seat appears to think.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptStep {
    pub action: PlayerAction,
    /// 0 (at once) to 1 (a long think).
    pub deliberation: f32,
}

impl Scripted {
    pub fn new(steps: impl IntoIterator<Item = ScriptStep>, then: Box<dyn Strategy>) -> Self {
        Self { steps: steps.into_iter().collect(), then }
    }

    /// Steps from actions, each with the same deliberation.
    pub fn actions(actions: impl IntoIterator<Item = PlayerAction>, deliberation: f32, then: Box<dyn Strategy>) -> Self {
        Self::new(actions.into_iter().map(|action| ScriptStep { action, deliberation }), then)
    }

    fn mend(action: PlayerAction, legal: &LegalActions) -> PlayerAction {
        if legal.allows(action) {
            return action;
        }
        let passive = if legal.can_check { PlayerAction::Check } else { PlayerAction::Call };
        match action {
            PlayerAction::Fold => PlayerAction::Fold,
            PlayerAction::Check | PlayerAction::Call => passive,
            PlayerAction::RaiseTo(to) => legal.clamp_raise(to).unwrap_or(passive),
            PlayerAction::AllIn => legal.clamp_raise(legal.all_in_to()).unwrap_or(passive),
        }
    }
}

impl Strategy for Scripted {
    fn decide(&mut self, obs: &Observation, legal: &LegalActions, rng: &mut ChaCha8Rng) -> Decision {
        match self.steps.pop_front() {
            Some(step) => Decision {
                action: Self::mend(step.action, legal),
                deliberation: step.deliberation.clamp(0.0, 1.0),
                confidence: 0.5,
                bluff: false,
            },
            None => self.then.decide(obs, legal, rng),
        }
    }
}
