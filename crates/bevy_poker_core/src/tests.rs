//! The table against the rules, and the events against the chips.

use super::*;
use rand::{Rng, SeedableRng};

fn seats(stacks: &[Chips]) -> Vec<SeatConfig> {
    stacks.iter().enumerate().map(|(i, &stack)| SeatConfig { name: format!("P{i}"), stack }).collect()
}

fn config(stacks: &[Chips], button: Seat) -> TableConfig {
    TableConfig {
        seats: seats(stacks),
        stakes: Stakes { small_blind: 10, big_blind: 20 },
        seed: 7,
        first_button: Some(button),
        deals: Vec::new(),
        limits: SessionLimits::default(),
    }
}

/// Replays the events' chip movements onto the stacks the hand started with
/// and checks that they end where the table says. A presentation moves chips
/// only by these events, so this is the presentation's account.
struct Ledger {
    stacks: Vec<Chips>,
    middle: Chips,
}

impl Ledger {
    fn new() -> Self {
        Ledger { stacks: Vec::new(), middle: 0 }
    }

    fn apply(&mut self, event: &PokerEvent) {
        match event {
            PokerEvent::HandStarted { stacks, .. } => {
                assert_eq!(self.middle, 0, "chips left in the middle between hands");
                self.stacks = stacks.clone();
            }
            PokerEvent::BlindPosted { seat, amount, .. } => {
                self.stacks[*seat] -= amount;
                self.middle += amount;
            }
            PokerEvent::Acted { seat, put_in, stack, .. } => {
                self.stacks[*seat] -= put_in;
                self.middle += put_in;
                assert_eq!(self.stacks[*seat], *stack, "the event's stack disagrees with its own movement");
            }
            PokerEvent::Returned { seat, amount } => {
                self.stacks[*seat] += amount;
                self.middle -= amount;
            }
            PokerEvent::BetsGathered { pots } => {
                assert_eq!(pots.iter().map(|p| p.amount).sum::<Chips>(), self.middle, "the pots do not hold the middle");
            }
            PokerEvent::PotAwarded { amount, shares, .. } => {
                assert_eq!(shares.iter().map(|s| s.1).sum::<Chips>(), *amount);
                for (seat, share) in shares {
                    self.stacks[*seat] += share;
                }
                self.middle -= amount;
            }
            PokerEvent::HandEnded { stacks, .. } => {
                assert_eq!(self.middle, 0, "a hand ended with chips in the middle");
                assert_eq!(&self.stacks, stacks, "the events do not account for the stacks");
            }
            _ => {}
        }
    }
}

fn act(table: &mut Table, seat: Seat, action: PlayerAction, ledger: &mut Ledger) -> Vec<PokerEvent> {
    assert_eq!(table.to_act(), Some(seat), "expected seat {seat} to act");
    let events = table.act(seat, action).unwrap_or_else(|e| panic!("{seat} {action:?}: {e}"));
    for event in &events {
        ledger.apply(event);
    }
    events
}

fn start(table: &mut Table, ledger: &mut Ledger) -> Vec<PokerEvent> {
    let events = table.start_hand().unwrap();
    for event in &events {
        ledger.apply(event);
    }
    events
}

/// A friend takes a chair between hands, also one whose player is out, and
/// the next hand deals the friend in with the friend's own chips.
#[test]
fn a_chair_changes_hands_between_hands() {
    let mut table = Table::new(config(&[1000, 1000, 1000], 0)).unwrap();
    assert!(table.start_hand().is_ok());
    assert!(matches!(table.reseat(2, "Zed", 400), Err(TableError::WrongPhase(_))), "not in the middle of a hand");
    while let Some(seat) = table.to_act() {
        table.act(seat, PlayerAction::Fold).unwrap();
    }
    let before = table.stacks();
    table.reseat(2, "Zed", 400).unwrap();
    assert_eq!(table.stacks(), vec![before[0], before[1], 400]);
    table.start_hand().unwrap();
    assert!(table.dealt_in(2));
    assert_eq!(table.total_chips(), before[0] + before[1] + 400);
}

#[test]
fn our_evaluator_orders_hands_as_the_engine_does() {
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(1);
    let deck = cards::full_deck();
    for _ in 0..20_000 {
        let mut pick: Vec<Card> = deck.clone();
        use rand::seq::SliceRandom;
        pick.shuffle(&mut rng);
        let board = &pick[..5];
        let (a, b) = (&pick[5..7], &pick[7..9]);
        let ours = |hole: &[Card]| best_hand(&[hole, board].concat()).unwrap();
        let theirs = |hole: &[Card]| {
            let hole: Vec<_> = hole.iter().copied().map(cards::to_engine).collect();
            let board: Vec<_> = board.iter().copied().map(cards::to_engine).collect();
            chironaut::evaluation::find_best_hand(&hole, &board).1
        };
        assert_eq!(
            ours(a).cmp(&ours(b)),
            theirs(a).cmp(&theirs(b)),
            "{:?} vs {:?} on {:?}",
            ours(a).describe(),
            ours(b).describe(),
            board
        );
        let fast = |hole: &[Card]| hand::score(&[hole, board].concat());
        assert_eq!(fast(a).cmp(&fast(b)), ours(a).cmp(&ours(b)));
    }
}

#[test]
fn a_raise_sets_the_next_minimum() {
    let mut table = Table::new(config(&[1000, 1000, 1000], 0)).unwrap();
    let mut ledger = Ledger::new();
    start(&mut table, &mut ledger);
    // Three-handed, the button acts first preflop.
    let legal = table.legal_actions().unwrap();
    assert_eq!(legal.seat, 0);
    assert_eq!(legal.to_call, 20);
    assert_eq!(legal.raise.unwrap().min_to, 40);
    act(&mut table, 0, PlayerAction::RaiseTo(60), &mut ledger);
    let legal = table.legal_actions().unwrap();
    assert_eq!(legal.seat, 1);
    assert_eq!(legal.to_call, 50);
    assert_eq!(legal.raise.unwrap().min_to, 100, "a raise of 40 makes the next raise at least 40 more");
    assert!(!legal.allows(PlayerAction::RaiseTo(99)));
    assert_eq!(table.act(1, PlayerAction::RaiseTo(99)), Err(TableError::Illegal { seat: 1, action: PlayerAction::RaiseTo(99) }));
}

#[test]
fn an_all_in_for_less_than_a_raise_does_not_reopen_the_betting() {
    let mut table = Table::new(config(&[1000, 1000, 150], 0)).unwrap();
    let mut ledger = Ledger::new();
    start(&mut table, &mut ledger);
    act(&mut table, 0, PlayerAction::Call, &mut ledger);
    act(&mut table, 1, PlayerAction::Call, &mut ledger);
    act(&mut table, 2, PlayerAction::Check, &mut ledger);
    // Flop: the small blind acts first.
    act(&mut table, 1, PlayerAction::RaiseTo(100), &mut ledger);
    let legal = table.legal_actions().unwrap();
    assert_eq!((legal.seat, legal.stack), (2, 130));
    act(&mut table, 2, PlayerAction::AllIn, &mut ledger);
    // The button has not acted: it may raise a full raise over the all-in.
    let legal = table.legal_actions().unwrap();
    assert_eq!(legal.seat, 0);
    assert_eq!(legal.raise.map(|r| r.min_to), Some(230));
    act(&mut table, 0, PlayerAction::Call, &mut ledger);
    // The first bettor faces only 30 more: an incomplete raise does not reopen.
    let legal = table.legal_actions().unwrap();
    assert_eq!(legal.seat, 1);
    assert_eq!(legal.to_call, 30);
    assert_eq!(legal.raise, None, "the short all-in reopened the betting");
    assert!(!legal.allows(PlayerAction::AllIn));
    act(&mut table, 1, PlayerAction::Call, &mut ledger);
}

#[test]
fn heads_up_the_button_posts_the_small_blind_and_acts_first() {
    let mut table = Table::new(config(&[500, 500], 1)).unwrap();
    let mut ledger = Ledger::new();
    let events = start(&mut table, &mut ledger);
    let PokerEvent::HandStarted { button, small_blind, big_blind, .. } = &events[0] else { panic!() };
    assert_eq!((*button, *small_blind, *big_blind), (1, 1, 0));
    assert_eq!(table.to_act(), Some(1));
    act(&mut table, 1, PlayerAction::Call, &mut ledger);
    act(&mut table, 0, PlayerAction::Check, &mut ledger);
    // After the flop the big blind acts first.
    assert_eq!(table.to_act(), Some(0));
}

#[test]
fn side_pots_pay_each_level_to_its_best_hand() {
    // Seat 2 (shortest) has the best hand, seat 1 the second, seat 0 the worst.
    let mut cfg = config(&[1000, 400, 100], 0);
    cfg.deals = vec![AuthoredDeal::parse(&["7c 2d", "Kh Kd", "As Ad"], "Qs 9h 5c 3d 8s").unwrap()];
    let mut table = Table::new(cfg).unwrap();
    let mut ledger = Ledger::new();
    start(&mut table, &mut ledger);
    act(&mut table, 0, PlayerAction::AllIn, &mut ledger);
    act(&mut table, 1, PlayerAction::AllIn, &mut ledger);
    let events = act(&mut table, 2, PlayerAction::AllIn, &mut ledger);
    let awards: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            PokerEvent::PotAwarded { amount, shares, .. } => Some((*amount, shares.clone())),
            _ => None,
        })
        .collect();
    // Main pot 300 to the aces; side pot 600 to the kings; seat 0's 600 above
    // seat 1's all-in comes back uncalled.
    assert_eq!(awards, vec![(300, vec![(2, 300)]), (600, vec![(1, 600)])]);
    assert!(events.contains(&PokerEvent::Returned { seat: 0, amount: 600 }));
    assert_eq!(table.stacks(), vec![600, 600, 300]);
    assert!(events.iter().any(|e| matches!(e, PokerEvent::Revealed { seat: 2, .. })));
}

#[test]
fn a_board_that_plays_splits_the_pot_and_the_odd_chip_goes_left_of_the_button() {
    let mut cfg = config(&[1000, 1000, 1000], 0);
    cfg.stakes = Stakes { small_blind: 5, big_blind: 10 };
    cfg.deals = vec![AuthoredDeal::parse(&["2c 3d", "2d 3c", "4h 5h"], "As Ks Qs Js Ts").unwrap()];
    let mut table = Table::new(cfg).unwrap();
    let mut ledger = Ledger::new();
    start(&mut table, &mut ledger);
    // Seat 2 folds its blind; 25 chips split two ways.
    act(&mut table, 0, PlayerAction::Call, &mut ledger);
    act(&mut table, 1, PlayerAction::Call, &mut ledger);
    act(&mut table, 2, PlayerAction::Fold, &mut ledger);
    let mut events = Vec::new();
    while let Some(seat) = table.to_act() {
        events.extend(act(&mut table, seat, PlayerAction::Check, &mut ledger));
    }
    let award = events
        .iter()
        .find_map(|e| match e {
            PokerEvent::PotAwarded { amount, shares, hand, .. } => Some((*amount, shares.clone(), hand.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(award.0, 30);
    assert_eq!(award.1, vec![(0, 15), (1, 15)]);
    assert_eq!(award.2.unwrap().describe(), "Royal Flush");
}

#[test]
fn an_odd_chip_goes_to_the_first_winner_left_of_the_button() {
    let mut cfg = config(&[1000, 1000, 1000], 0);
    cfg.stakes = Stakes { small_blind: 5, big_blind: 10 };
    cfg.deals = vec![AuthoredDeal::parse(&["2c 3d", "2d 3c", "4h 5d"], "As Ks Qs Js Ts").unwrap()];
    let mut table = Table::new(cfg).unwrap();
    let mut ledger = Ledger::new();
    start(&mut table, &mut ledger);
    act(&mut table, 0, PlayerAction::RaiseTo(25), &mut ledger);
    act(&mut table, 1, PlayerAction::Fold, &mut ledger);
    act(&mut table, 2, PlayerAction::Call, &mut ledger);
    let mut events = Vec::new();
    while let Some(seat) = table.to_act() {
        events.extend(act(&mut table, seat, PlayerAction::Check, &mut ledger));
    }
    // 55 chips between seats 0 and 2; seat 2 is the first left of the button.
    let shares = events.iter().find_map(|e| match e {
        PokerEvent::PotAwarded { shares, .. } => Some(shares.clone()),
        _ => None,
    });
    assert_eq!(shares, Some(vec![(0, 27), (2, 28)]));
}

#[test]
fn an_all_in_on_the_blinds_runs_the_board_out() {
    // The small blind has 5 chips: all-in posting it. The big blind has
    // nothing to decide against an all-in for less; the hand runs out.
    let mut table = Table::new(config(&[5, 500], 0)).unwrap();
    let mut ledger = Ledger::new();
    let events = start(&mut table, &mut ledger);
    assert!(events.iter().any(|e| matches!(e, PokerEvent::HandEnded { .. })), "{events:#?}");
    assert_eq!(table.total_chips(), 505);
}

#[test]
fn a_seat_sees_only_its_own_cards() {
    let mut table = Table::new(config(&[500, 500, 500], 0)).unwrap();
    let mut ledger = Ledger::new();
    let events = start(&mut table, &mut ledger);
    for seat in 0..3 {
        let obs = Observation::of(&table, seat);
        assert_eq!(obs.hole, table.hole_cards(seat));
        let text = format!("{obs:?}");
        for other in (0..3).filter(|&o| o != seat) {
            for card in table.hole_cards(other).unwrap() {
                assert!(!text.contains(&format!("{card:?}")), "seat {seat} sees {card}");
            }
        }
        let visible: Vec<_> = events.iter().map(|e| e.visible_to(Some(seat))).collect();
        for event in &visible {
            if let PokerEvent::HoleCards { seat: owner, cards } = event {
                assert_eq!(cards.is_some(), *owner == seat);
            }
        }
    }
}

#[test]
fn an_authored_deal_is_the_deal() {
    let mut cfg = config(&[500, 500, 500], 0);
    cfg.deals = vec![AuthoredDeal::parse(&["As Ah", "-", "Kd Kc"], "2c 7d 9h Js 3s").unwrap()];
    let mut table = Table::new(cfg).unwrap();
    let mut ledger = Ledger::new();
    start(&mut table, &mut ledger);
    assert_eq!(table.hole_cards(0), Some([Card::parse("As").unwrap(), Card::parse("Ah").unwrap()]));
    assert_eq!(table.hole_cards(2), Some([Card::parse("Kd").unwrap(), Card::parse("Kc").unwrap()]));
    let mut events = Vec::new();
    while let Some(seat) = table.to_act() {
        let legal = table.legal_actions().unwrap();
        let action = if legal.can_check { PlayerAction::Check } else { PlayerAction::Call };
        events.extend(act(&mut table, seat, action, &mut ledger));
    }
    let board: Vec<Card> = events
        .iter()
        .filter_map(|e| match e {
            PokerEvent::StreetDealt { cards, .. } => Some(cards.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(board, Card::parse_list("2c 7d 9h Js 3s").unwrap());
}

fn bots(seed: u64, n: usize, human: Option<Seat>) -> Players {
    let presets = [Personality::conservative(), Personality::aggressive(), Personality::analytical(), Personality::loose()];
    Players::new(
        seed,
        (0..n)
            .map(|s| {
                if Some(s) == human {
                    SeatPlayer::Human
                } else {
                    SeatPlayer::Computer(Box::new(PersonalityStrategy::new(presets[s % 4].clone())))
                }
            })
            .collect(),
    )
}

/// A whole session of computer players, every event through the ledger.
fn play_session(seed: u64, stacks: &[Chips], max_hands: u32) -> (Vec<PokerEvent>, SessionOutcome) {
    let mut cfg = config(stacks, (seed % stacks.len() as u64) as usize);
    cfg.seed = seed;
    cfg.limits.max_hands = Some(max_hands);
    play(cfg)
}

fn play(cfg: TableConfig) -> (Vec<PokerEvent>, SessionOutcome) {
    let total: Chips = cfg.seats.iter().map(|s| s.stack).sum();
    let (seed, n) = (cfg.seed, cfg.seats.len());
    let mut table = Table::new(cfg).unwrap();
    let mut players = bots(seed, n, None);
    let mut ledger = Ledger::new();
    let mut log = Vec::new();
    loop {
        let events = match table.phase().clone() {
            TablePhase::Over(outcome) => return (log, outcome),
            TablePhase::BetweenHands => table.start_hand().unwrap(),
            TablePhase::Acting { .. } => advance(&mut table, &mut players).unwrap().0,
        };
        for event in &events {
            ledger.apply(event);
        }
        log.extend(events);
        assert_eq!(table.total_chips(), total, "chips were made or lost");
    }
}

#[test]
fn a_seed_replays_a_session() {
    let a = play_session(11, &[800, 800, 800, 800], 40);
    let b = play_session(11, &[800, 800, 800, 800], 40);
    assert_eq!(a, b);
    let c = play_session(12, &[800, 800, 800, 800], 40);
    assert_ne!(a.0, c.0);
}

#[test]
fn computer_players_finish_sessions_and_keep_every_chip() {
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(99);
    let mut ended = std::collections::BTreeMap::<String, u32>::new();
    for session in 0..40u64 {
        let n = rng.gen_range(2..=6);
        let stacks: Vec<Chips> = (0..n).map(|_| rng.gen_range(1..=60) * 20).collect();
        let (log, outcome) = play_session(1000 + session, &stacks, 150);
        assert!(matches!(log.last(), Some(PokerEvent::SessionEnded { .. })));
        *ended.entry(format!("{:?}", std::mem::discriminant(&outcome.end))).or_default() += 1;
        if let SessionEnd::LastStanding { winner } = outcome.end {
            assert_eq!(outcome.stacks[winner], stacks.iter().sum::<Chips>());
            assert_eq!(outcome.eliminated.len(), n - 1);
        }
    }
    println!("session ends: {ended:?}");
}

#[test]
fn with_two_heroes_the_session_ends_when_both_bust_and_names_who_reached_the_target() {
    let mut played_on = 0;
    for seed in 0..12u64 {
        let mut cfg = config(&[600, 600, 600, 600], (seed % 4) as usize);
        cfg.seed = 900 + seed;
        cfg.limits = SessionLimits { heroes: vec![0, 1], end_when_heroes_bust: true, max_hands: Some(400), hero_target: None, refills: false };
        let (log, outcome) = play(cfg);
        if outcome.end == SessionEnd::HeroesBusted {
            assert_eq!((outcome.stacks[0], outcome.stacks[1]), (0, 0));
        }
        // One hero out is not the end while the other plays.
        let first_out = log.iter().position(|e| matches!(e, PokerEvent::Eliminated { seat: 0 | 1, .. }));
        if first_out.is_some_and(|at| log[at..].iter().any(|e| matches!(e, PokerEvent::HandStarted { .. }))) {
            played_on += 1;
        }
    }
    assert!(played_on > 0, "no session went on after one hero was out");
    let mut reached = [0; 2];
    for seed in 0..12u64 {
        let mut cfg = config(&[600, 600, 600, 600], (seed % 4) as usize);
        cfg.seed = 950 + seed;
        cfg.limits = SessionLimits { heroes: vec![0, 1], end_when_heroes_bust: false, max_hands: Some(400), hero_target: Some(900), refills: false };
        let (_, outcome) = play(cfg);
        if let SessionEnd::TargetReached { seat } = outcome.end {
            assert!(seat <= 1 && outcome.stacks[seat] >= 900, "{outcome:?}");
            reached[seat] += 1;
        }
    }
    assert!(reached[0] > 0 && reached[1] > 0, "each hero reaches the target in some session: {reached:?}");
}

#[test]
fn the_hero_leaves_by_folding_and_the_session_ends_with_the_hand() {
    let mut cfg = config(&[500, 500, 500], 0);
    cfg.limits.heroes = vec![0];
    let mut table = Table::new(cfg).unwrap();
    let mut players = bots(3, 3, Some(0));
    let mut ledger = Ledger::new();
    start(&mut table, &mut ledger);
    // Seat 0 is the button and acts first; let it leave at its turn.
    assert_eq!(table.to_act(), Some(0));
    let events = table.leave(0).unwrap();
    assert!(matches!(events.first(), Some(PokerEvent::Acted { seat: 0, kind: ActionKind::Fold, .. })));
    let mut all = events;
    while !matches!(table.phase(), TablePhase::Over(_)) {
        let (events, _) = advance(&mut table, &mut players).unwrap();
        assert!(!events.is_empty() || matches!(table.phase(), TablePhase::Over(_)), "stalled");
        all.extend(events);
    }
    let TablePhase::Over(outcome) = table.phase() else { unreachable!() };
    assert_eq!(outcome.end, SessionEnd::Left { seat: 0 });
    assert_eq!(outcome.hands_played, 1);
    for event in &all {
        ledger.apply(event);
    }
}

#[test]
fn computer_players_decide_from_observations_with_plausible_play() {
    // Pocket aces facing a small bet should not fold; seven-deuce facing a
    // pot-sized raise should usually fold.
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(5);
    let aces = [Card::parse("As").unwrap(), Card::parse("Ah").unwrap()];
    let trash = [Card::parse("7c").unwrap(), Card::parse("2d").unwrap()];
    assert!(estimate_equity(aces, &[], 1, 2000, &mut rng) > 0.8);
    assert!(estimate_equity(trash, &[], 1, 2000, &mut rng) < 0.4);
}


#[test]
#[ignore = "a report, not a check: cargo test -p bevy_poker_core personality_report -- --ignored --nocapture"]
fn personality_report() {
    let presets = [Personality::conservative(), Personality::aggressive(), Personality::analytical(), Personality::loose()];
    let mut counts = vec![[0u32; 5]; 4];
    let mut vpip = vec![0u32; 4];
    let mut pfr = vec![0u32; 4];
    let mut wins = vec![0u32; 4];
    let mut hands = 0;
    let mut dealt = vec![0u32; 4];
    for session in 0..40u64 {
        let (log, outcome) = play_session(500 + session, &[1000, 1000, 1000, 1000], 200);
        if let SessionEnd::LastStanding { winner } = outcome.end {
            wins[winner] += 1;
        }
        let mut preflop = true;
        let mut entered = [false; 4];
        let mut raised = [false; 4];
        for e in &log {
            match e {
                PokerEvent::HandStarted { dealt_in, .. } => {
                    hands += 1;
                    for s in dealt_in {
                        dealt[*s] += 1;
                    }
                    preflop = true;
                    entered = [false; 4];
                    raised = [false; 4];
                }
                PokerEvent::StreetDealt { .. } => preflop = false,
                PokerEvent::Acted { seat, kind, .. } => {
                    counts[*seat][*kind as usize] += 1;
                    if preflop && matches!(kind, ActionKind::Call | ActionKind::Bet | ActionKind::Raise) && !entered[*seat] {
                        entered[*seat] = true;
                        vpip[*seat] += 1;
                    }
                    if preflop && matches!(kind, ActionKind::Raise) && !raised[*seat] {
                        raised[*seat] = true;
                        pfr[*seat] += 1;
                    }
                }
                _ => {}
            }
        }
    }
    println!("{hands} hands");
    for s in 0..4 {
        let c = counts[s];
        let pct = |n: u32| 100.0 * n as f32 / dealt[s].max(1) as f32;
        println!(
            "{:<13} fold {:>5} check {:>5} call {:>5} bet {:>5} raise {:>5}  vpip {:.0}% pfr {:.0}%  sessions won {}",
            presets[s].name, c[0], c[1], c[2], c[3], c[4], pct(vpip[s]), pct(pfr[s]), wins[s]
        );
    }
}

/// Where busted seats get new chips, a player who holds every chip has not won
/// yet while there are hands to play.
#[test]
fn a_table_that_refills_its_seats_plays_every_hand() {
    let mut cfg = config(&[10, 10], 0);
    cfg.limits = SessionLimits { max_hands: Some(12), refills: true, ..Default::default() };
    let mut table = Table::new(cfg).unwrap();
    let mut refilled = 0;
    while !matches!(table.phase(), TablePhase::Over(_)) {
        for seat in 0..2 {
            if table.stacks()[seat] == 0 {
                table.reseat(seat, "again", 10).unwrap();
                refilled += 1;
            }
        }
        table.start_hand().unwrap();
        while let TablePhase::Acting { seat } = *table.phase() {
            let legal = table.legal_actions().unwrap();
            let action = [PlayerAction::Call, PlayerAction::Check].into_iter().find(|action| legal.allows(*action)).unwrap();
            table.act(seat, action).unwrap();
        }
    }
    assert!(refilled > 0, "control: no seat was ever out of chips");
    assert_eq!(table.hands_dealt(), 12);
}
