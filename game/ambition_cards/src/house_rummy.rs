//! Rummy at the launcher's table: the player against the saloon's regulars.
//! There is no world here, so this module has the game, its clock and its
//! presses, and sends the table what it looks like after each step.

use bevy::prelude::*;
use bevy_cards::core::Seat;
use bevy_cards::motion::PresentationClock;
use bevy_cards::view::Beat;
use bevy_cards::{CardSession, CardSessionSpec, Director, HandAsk, HandPlay, HandsNews, HandsView, SeatHand, TableCommand};
use bevy_rummy_core::{points, HousePlayer, Layout, Phase, Rummy, RummyEvent, RummyMove};

use crate::tables::PLAYER_SEAT;
use crate::RouteTable;

/// The points that win the game.
const TARGET: u32 = 60;
/// The most players that a deck serves.
const PLAYERS: usize = 4;

/// The game at the launcher's table.
#[derive(Resource)]
pub struct HouseRummy {
    game: Rummy,
    names: Vec<String>,
    house: Vec<HousePlayer>,
    seed: u64,
    /// Seconds until the house player to move does so.
    wait: f32,
    result: Option<String>,
    /// A step that the table has not been shown.
    news: Option<HandsNews>,
}

impl HouseRummy {
    /// The game, and the table that it is played at.
    pub(crate) fn new(mut spec: CardSessionSpec, seed: u64) -> (Self, CardSessionSpec) {
        spec.seats.truncate(PLAYERS);
        let names: Vec<String> = spec.seats.iter().map(|seat| seat.name.clone()).collect();
        let (game, _) = Rummy::new(names.len(), seed, TARGET);
        // Those who sit further round wait longer for a better hand.
        let house = (0..names.len()).map(|seat| HousePlayer::new(seed ^ seat as u64, 0.2 * seat as f32)).collect();
        let mut table = CardSessionSpec::hands(spec.seats, seed);
        table.viewers.truncate(1);
        table.rules = crate::rules::rummy(&game);
        let mut rummy = Self { game, names, house, seed, wait: 0.0, result: None, news: Some(HandsNews::Dealt) };
        rummy.wait = rummy.pause() + 1.0;
        (rummy, table)
    }

    pub fn game(&self) -> &Rummy {
        &self.game
    }

    /// How long the next house player thinks: a throw takes a little more
    /// than a draw, and no two turns take the same time.
    fn pause(&self) -> f32 {
        let turn = (self.game.stock() * 7 + self.game.thrown().len() * 3 + self.game.deals() as usize) % 10;
        let longer = if matches!(self.game.phase(), Phase::Throw { .. }) { 0.3 } else { 0.0 };
        0.75 + longer + turn as f32 * 0.05
    }

    fn play(&mut self, by: Seat, what: RummyMove) {
        // A press that came late, or that the rules refuse, does nothing.
        let Ok(events) = self.game.play(by, what) else { return };
        for event in events {
            let news = match event {
                RummyEvent::Drew { player, .. } | RummyEvent::TookThrown { player, .. } => HandsNews::Drew(player),
                RummyEvent::Threw { player, .. } => HandsNews::Threw(player),
                RummyEvent::LaidDown { player } => HandsNews::LaidDown(player),
                RummyEvent::Won { winner, points, clean } => {
                    self.result = Some(won(&self.names[winner], winner == PLAYER_SEAT, points, clean));
                    continue;
                }
                RummyEvent::Over { winner } => {
                    let who = if winner == PLAYER_SEAT { "You win".to_owned() } else { format!("{} wins", self.names[winner]) };
                    self.result = Some(format!("{who} the game with {} points!", self.game.scores()[winner]));
                    HandsNews::Won(winner)
                }
                RummyEvent::Dealt { .. } | RummyEvent::Turned | RummyEvent::RanOut => continue,
            };
            self.news = Some(news);
        }
        self.wait = self.pause();
    }

    /// The next deal, or the next game.
    fn go_on(&mut self) {
        match self.game.phase() {
            Phase::Shown { .. } => {
                self.game.deal();
            }
            Phase::Over { .. } => {
                self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
                self.game = Rummy::new(self.names.len(), self.seed, TARGET).0;
            }
            _ => return,
        }
        self.result = None;
        self.news = Some(HandsNews::Dealt);
        self.wait = self.pause() + 1.0;
    }

    fn house_move(&mut self) {
        let Some(player) = self.game.to_move().filter(|player| *player != PLAYER_SEAT) else { return };
        let choice = self.house[player].choose(&self.game.seen_by(Some(player)), player);
        self.play(player, choice);
    }

    /// The table as it is now.
    fn view(&self, news: HandsNews) -> HandsView {
        let game = &self.game;
        let hands: Vec<SeatHand> = (0..game.players()).map(|seat| held(game.hand(seat))).collect();
        let ask = match game.phase() {
            Phase::Draw { player: PLAYER_SEAT } => Some(HandAsk::Draw),
            Phase::Throw { player: PLAYER_SEAT, .. } => {
                let asks = |lay_down| {
                    let mine = hands[PLAYER_SEAT].cards.iter().flatten();
                    mine.map(|card| game.check(PLAYER_SEAT, RummyMove::Throw { card: *card, lay_down }).is_ok()).collect()
                };
                Some(HandAsk::Throw { may: asks(false), lay_down: asks(true) })
            }
            Phase::Shown { .. } => Some(HandAsk::GoOn("Next deal".to_owned())),
            Phase::Over { .. } => Some(HandAsk::GoOn("Play again".to_owned())),
            _ => None,
        };
        let winner = match game.phase() {
            Phase::Shown { winner } | Phase::Over { winner } => Some(winner),
            _ => None,
        };
        let mut hints = vec![String::new(); game.players()];
        hints[PLAYER_SEAT] = format!("Loose: {}. Lay down at {} or less", Layout::best(game.hand(PLAYER_SEAT)).loose_points(), game.most_to_lay_down());
        HandsView {
            hands,
            stock: game.stock(),
            thrown: game.thrown().to_vec(),
            open: winner.is_some(),
            tallies: game.scores().iter().map(|score| format!("{score} of {}", game.target())).collect(),
            to_move: game.to_move(),
            ask: ask.map(|ask| (PLAYER_SEAT, ask)),
            hints,
            result: self.result.clone(),
            winner,
            news,
        }
    }
}

/// A hand in the order that its player holds it: the melds, and then the
/// loose cards, with the dearest last.
fn held(hand: &[bevy_cards::core::Card]) -> SeatHand {
    let mut layout = Layout::best(hand);
    layout.loose.sort_by_key(|card| points(*card));
    SeatHand { cards: layout.cards().map(Some).collect(), groups: layout.melds.iter().map(Vec::len).collect() }
}

fn won(name: &str, you: bool, points: u32, clean: bool) -> String {
    let who = if you { "You win".to_owned() } else { format!("{name} wins") };
    let plural = if points == 1 { "point" } else { "points" };
    if clean { format!("{who} {points} {plural}, with no loose card!") } else { format!("{who} {points} {plural}") }
}

/// Play the game while its table is open.
pub(crate) fn run_the_house_game(
    mut commands: Commands,
    rummy: Option<ResMut<HouseRummy>>,
    route: Res<RouteTable>,
    session: Option<Res<CardSession>>,
    clock: Res<PresentationClock>,
    mut director: ResMut<Director>,
    mut orders: MessageReader<TableCommand>,
) {
    let Some(mut rummy) = rummy else {
        orders.clear();
        return;
    };
    if route.game != Some(crate::CardGame::Rummy) {
        commands.remove_resource::<HouseRummy>();
        orders.clear();
        return;
    }
    if session.is_none() {
        return;
    }
    let rummy = &mut *rummy;
    for order in orders.read() {
        match *order {
            TableCommand::Hand { seat, play } => match play {
                HandPlay::Draw => rummy.play(seat, RummyMove::DrawStock),
                HandPlay::TakeThrown => rummy.play(seat, RummyMove::TakeThrown),
                HandPlay::Throw { card, lay_down } => rummy.play(seat, RummyMove::Throw { card, lay_down }),
                HandPlay::GoOn => rummy.go_on(),
            },
            TableCommand::Leave { .. } | TableCommand::Close => {
                commands.queue(bevy_cards::session::close_table);
                return;
            }
            _ => {}
        }
    }
    rummy.wait -= clock.delta;
    if rummy.wait <= 0.0 {
        rummy.house_move();
    }
    if let Some(news) = rummy.news.take() {
        director.queue.push_back(Beat::Hands(Box::new(rummy.view(news))));
    }
}
