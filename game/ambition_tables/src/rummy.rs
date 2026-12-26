//! Games of rummy in the world.
//!
//! `rummy.sit <who> <table>` starts a game at a table of
//! `assets/data/rummy.ron`, or takes the hand of a house player in the game in
//! progress. The house plays each hand that no player has, and it sees what
//! that seat may see. The game is rollback state, as a poker table is.
//!
//! What a view shows is the table after each step ([`RummyShown`]), so a view
//! can wait for a step to be final, and a view that opens late has the last
//! one.

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_platformer2d::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand as _, PublishCondition as _, WhyNot,
};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::snapshot::{checksum_bytes, put_str, put_u64};
use ambition_platformer2d::engine_core::ActivityPress;
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d::platformer::sim_id::SimId;
use ambition_platformer2d::time::SimTick;
use ambition_platformer2d::world::rooms::{live_room_definition_in, live_room_ids};
use bevy::prelude::*;
pub use bevy_rummy_core::{points, Card, Layout, Phase, Rummy, RummyMove};
use bevy_rummy_core::{HousePlayer, RummyEvent};
use serde::{Deserialize, Serialize};

use crate::claim::{self, AtActivity, Seated};
use crate::ending::Endings;

/// Ticks that a player may think while another player waits. Then the house
/// makes that one move.
const PATIENCE: u32 = 60 * 60;
/// Ticks that the shown hands stay for players who do not go on, while
/// another player waits.
const LOOK: u32 = 60 * 20;
/// The steps that a game remembers: more than a view is behind the
/// simulation.
const REMEMBERED: usize = 8;

/// A table where rummy is played.
#[derive(Clone, Debug, Deserialize)]
pub struct RummyTableDef {
    pub id: String,
    pub name: String,
    /// The room it stands in: nobody plays there from another room.
    pub room: String,
    pub characters: Vec<String>,
    /// The points that win the game.
    pub target: u32,
}

/// Every table, from `assets/data/rummy.ron`.
#[derive(Resource, Clone, Debug)]
pub struct RummyTables(pub Vec<RummyTableDef>);

impl RummyTables {
    pub fn load() -> Self {
        Self(ron::from_str(include_str!("../assets/data/rummy.ron")).expect("rummy.ron parses"))
    }

    pub fn get(&self, id: &str) -> Option<&RummyTableDef> {
        self.0.iter().find(|table| table.id == id)
    }
}

/// The activity a table is, for a claim and for a story.
pub fn activity(table: &str) -> String {
    format!("rummy.{table}")
}

/// What a player asks for at the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RummyAsk {
    Move(RummyMove),
    /// The next deal, when the hands are shown.
    GoOn,
}

impl RummyAsk {
    const LAY_DOWN: u32 = 1 << 8;

    pub fn press(self) -> ActivityPress {
        match self {
            Self::Move(RummyMove::DrawStock) => ActivityPress::new(1, 0),
            Self::Move(RummyMove::TakeThrown) => ActivityPress::new(2, 0),
            Self::Move(RummyMove::Throw { card, lay_down }) => {
                ActivityPress::new(3, u32::from(card.index()) | if lay_down { Self::LAY_DOWN } else { 0 })
            }
            Self::GoOn => ActivityPress::new(4, 0),
        }
    }

    pub fn of(press: ActivityPress) -> Option<Self> {
        Some(match press.verb()? {
            1 => Self::Move(RummyMove::DrawStock),
            2 => Self::Move(RummyMove::TakeThrown),
            3 => {
                let card = Card::from_index((press.amount() & 0xff) as u8)?;
                Self::Move(RummyMove::Throw { card, lay_down: press.amount() & Self::LAY_DOWN != 0 })
            }
            4 => Self::GoOn,
            _ => return None,
        })
    }
}

/// Who holds a hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chair {
    pub character: String,
    /// The body of the player, or `None` for a character of the house.
    pub player: Option<String>,
}

/// What a step was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RummyNews {
    Dealt,
    Drew(usize),
    Threw(usize),
    LaidDown(usize),
    Won(usize),
}

/// How a deal ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Win {
    pub winner: usize,
    pub points: u32,
    pub clean: bool,
}

/// The table after one step, with the tick of the step.
#[derive(Clone, Debug, PartialEq)]
pub struct RummyShown {
    pub serial: u64,
    pub tick: u64,
    pub news: RummyNews,
    pub win: Option<Win>,
    pub game: Rummy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RummyGame {
    pub rummy: Rummy,
    pub chairs: Vec<Chair>,
    /// The steps to show, the last one last.
    pub shown: Vec<RummyShown>,
    /// The house's own player for each chair: it plays when nobody sits there.
    house: Vec<HousePlayer>,
    next_serial: u64,
    /// Ticks until the house player to move does so.
    wait: u32,
    /// Ticks since the last step.
    idle: u32,
    recorded: bool,
    seed: u64,
    /// Whether the same table can begin another game when one is over. In the
    /// world the players get up, and a story has its result.
    pub again: bool,
}

/// Every game in progress in a room, by its table's id: a component of the
/// room's root.
#[derive(Component, Clone, Default)]
pub struct RummyGames(pub BTreeMap<String, Arc<RummyGame>>);

impl RummyGames {
    pub(crate) fn checksum(&self) -> u64 {
        let mut bytes = Vec::new();
        for (id, game) in &self.0 {
            put_str(&mut bytes, id);
            put_u64(&mut bytes, game.next_serial);
            // The steps to show follow from these.
            let state = (&game.rummy, &game.chairs, &game.house, game.wait, game.idle, game.recorded);
            put_str(&mut bytes, &format!("{state:?}"));
        }
        checksum_bytes(&bytes)
    }
}

/// A game as the link of a hosted world carries it to each guest in the room.
/// No hand is in it before the hands are shown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RummyRow {
    chairs: Vec<Chair>,
    shown: Vec<(u64, RummyNews, Option<Win>, Rummy)>,
}

/// One seat's hand at each step of a [`RummyRow`], for the machine of the
/// player who holds it.
pub type OwnHands = Vec<(u64, Vec<Card>)>;

impl RummyRow {
    /// The game of a view that decides nothing, with the hands of `own`. The
    /// hands come apart from the table: it stops before the first step whose
    /// hand is not here yet, because a view shows each step once.
    pub fn game(&self, own: Option<(usize, &OwnHands)>) -> Option<RummyGame> {
        let shown: Vec<RummyShown> = self
            .shown
            .iter()
            .map_while(|(serial, news, win, game)| {
                let mut game = game.clone();
                if let Some((seat, hands)) = own {
                    match hands.iter().find(|(at, _)| at == serial) {
                        Some((_, hand)) => game.show_hand(seat, hand),
                        None if game.is_open() => {}
                        None => return None,
                    }
                }
                // The host sent only what is final.
                Some(RummyShown { serial: *serial, tick: 0, news: *news, win: *win, game })
            })
            .collect();
        let last = shown.last()?;
        Some(RummyGame {
            rummy: last.game.clone(),
            chairs: self.chairs.clone(),
            next_serial: last.serial + 1,
            shown,
            house: Vec::new(),
            wait: 0,
            idle: 0,
            recorded: false,
            seed: 0,
            again: false,
        })
    }
}

impl RummyGame {
    fn new(def: &RummyTableDef, body: &SimId, character: &str, seed: u64, tick: u64) -> Self {
        let player = Chair { character: character.to_owned(), player: Some(body.as_str().to_owned()) };
        // A character does not play against itself.
        let house = def.characters.iter().filter(|id| *id != character).map(|id| Chair { character: id.clone(), player: None });
        let chairs: Vec<Chair> = std::iter::once(player).chain(house).take(4).collect();
        let (rummy, _) = Rummy::new(chairs.len(), seed, def.target);
        // Those who sit further round wait longer for a better hand.
        let house = (0..chairs.len()).map(|seat| HousePlayer::new(seed ^ seat as u64, 0.2 * seat as f32)).collect();
        let mut game = Self { rummy, chairs, shown: Vec::new(), house, next_serial: 0, wait: 0, idle: 0, recorded: false, seed, again: false };
        game.show(tick, RummyNews::Dealt, None);
        game
    }

    /// A game at a table that is not in the world: the player has the first
    /// hand, as `character`. The caller has the clock ([`Self::advance`]) and
    /// the presses ([`Self::ask`]).
    pub fn outside_the_world(def: &RummyTableDef, character: &str, seed: u64) -> Self {
        Self { again: true, ..Self::new(def, &SimId::singleton("card_table", "player"), character, seed, 0) }
    }

    /// The game for the link, with the steps whose ticks are `final_at`.
    pub fn row(&self, final_at: impl Fn(u64) -> bool) -> RummyRow {
        let shown = self.shown.iter().take_while(|shown| final_at(shown.tick));
        RummyRow {
            chairs: self.chairs.clone(),
            shown: shown.map(|shown| (shown.serial, shown.news, shown.win, shown.game.seen_by(None))).collect(),
        }
    }

    /// The hand of `seat` at each step that [`Self::row`] has.
    pub fn hands_of(&self, seat: usize, final_at: impl Fn(u64) -> bool) -> OwnHands {
        self.shown.iter().take_while(|shown| final_at(shown.tick)).map(|shown| (shown.serial, shown.game.hand(seat).to_vec())).collect()
    }

    pub fn is_player(&self, seat: usize) -> bool {
        self.chairs.get(seat).is_some_and(|chair| chair.player.is_some())
    }

    fn chair_for_a_player(&self) -> Option<usize> {
        (0..self.chairs.len()).rfind(|&seat| !self.is_player(seat))
    }

    fn show(&mut self, tick: u64, news: RummyNews, win: Option<Win>) {
        if self.shown.len() >= REMEMBERED {
            self.shown.remove(0);
        }
        self.shown.push(RummyShown { serial: self.next_serial, tick, news, win, game: self.rummy.clone() });
        self.next_serial += 1;
        self.idle = 0;
        // A throw takes a little more thought than a draw, new hands take a
        // look, and no two turns take the same time.
        let turn = (self.rummy.stock() * 7 + self.rummy.thrown().len() * 3 + self.rummy.deals() as usize) % 10;
        let throws = matches!(self.rummy.phase(), Phase::Throw { .. });
        self.wait = 45 + turn as u32 * 3 + if throws { 18 } else { 0 } + if news == RummyNews::Dealt { 60 } else { 0 };
    }

    fn play(&mut self, by: usize, what: RummyMove, tick: u64) {
        // A press that came late, or that the rules refuse, does nothing.
        let Ok(events) = self.rummy.play(by, what) else { return };
        let (mut news, mut win) = (None, None);
        for event in events {
            match event {
                RummyEvent::Drew { player, .. } | RummyEvent::TookThrown { player, .. } => news = Some(RummyNews::Drew(player)),
                RummyEvent::Threw { player, .. } => news = Some(RummyNews::Threw(player)),
                RummyEvent::LaidDown { player } => news = Some(RummyNews::LaidDown(player)),
                RummyEvent::Won { winner, points, clean } => win = Some(Win { winner, points, clean }),
                RummyEvent::Over { winner } => news = Some(RummyNews::Won(winner)),
                RummyEvent::Dealt { .. } | RummyEvent::Turned | RummyEvent::RanOut => {}
            }
        }
        if let Some(news) = news {
            self.show(tick, news, win);
        }
    }

    fn go_on(&mut self, tick: u64) {
        match self.rummy.phase() {
            Phase::Shown { .. } => {
                self.rummy.deal();
            }
            Phase::Over { .. } if self.again => {
                self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
                self.rummy = Rummy::new(self.chairs.len(), self.seed, self.rummy.target()).0;
            }
            _ => return,
        }
        self.show(tick, RummyNews::Dealt, None);
    }

    /// What the player in `seat` asks.
    pub fn ask(&mut self, seat: usize, ask: RummyAsk, tick: u64) {
        match ask {
            RummyAsk::Move(what) => self.play(seat, what, tick),
            RummyAsk::GoOn => self.go_on(tick),
        }
    }

    /// One tick of the game.
    pub fn advance(&mut self, tick: u64) {
        self.idle = self.idle.saturating_add(1);
        let players = (0..self.chairs.len()).filter(|&seat| self.is_player(seat)).count();
        let Some(player) = self.rummy.to_move() else {
            if self.rummy.winner().is_none() && players > 1 && self.idle > LOOK {
                self.go_on(tick);
            }
            return;
        };
        let after = if self.is_player(player) {
            // One player alone has all the time there is.
            if players < 2 { return } else { PATIENCE }
        } else {
            self.wait
        };
        if self.idle >= after {
            let choice = self.house[player].choose(&self.rummy.seen_by(Some(player)), player);
            self.play(player, choice, tick);
        }
    }
}

const WHO: ParamSpec = ParamSpec {
    name: "who",
    kind: ParamKind::Individual,
    summary: "the body that sits down: `@initiator` in a conversation, or the character id of the body a player drives",
};
const TABLE: ParamSpec = ParamSpec { name: "table", kind: ParamKind::Name, summary: "the table's id in the rummy tables data" };

pub(crate) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("rummy", "sit"),
            summary: "sit a player down to rummy; `activity.ended rummy.<table>` answers won, lost or left, and `rummy.<table>.winner` who won",
            params: &[WHO, TABLE],
        },
        sit,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("rummy", "open"),
            summary: "true where a player can sit down to rummy: the table's room is live, and a hand there has no player",
            params: &[TABLE],
        },
        open,
    );
}

fn open(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(id), Some(tables)) = (args[0].as_name(), world.get_resource::<RummyTables>()) else {
        return ConditionOutcome::unanswerable("`rummy.open` takes a rummy table");
    };
    let Some(def) = tables.get(id) else {
        return ConditionOutcome::unanswerable(format!("no rummy table `{id}`"));
    };
    if !live_room_ids(world).contains(&def.room) {
        return ConditionOutcome::from_bool(false, || WhyNot::new("rummy.open", id, format!("nobody is in `{}`", def.room)));
    }
    // Each table stands in one room.
    let games = claim::games_everywhere::<RummyGames>(world);
    let full = games.iter().filter_map(|games| games.0.get(id)).any(|game| game.rummy.winner().is_none() && game.chair_for_a_player().is_none());
    ConditionOutcome::from_bool(!full, || WhyNot::new("rummy.open", id, "every hand at the table has a player".to_owned()))
}

fn sit(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(id) = args[1].as_name() else {
        return CommandOutcome::refused("`table` must be a name");
    };
    let Some(def) = world.resource::<RummyTables>().get(id).cloned() else {
        let known: Vec<String> = world.resource::<RummyTables>().0.iter().map(|table| table.id.clone()).collect();
        return CommandOutcome::refused(format!("no rummy table `{id}`; the tables are {known:?}"));
    };
    if claim::is_decided_elsewhere(world) {
        return CommandOutcome::Done;
    }
    let body = match claim::driven_body(world, &args[0], context) {
        Ok(body) => body,
        Err(why) => return CommandOutcome::refused(why),
    };
    let room = world.get::<InRoomInstance>(body).map(|room| room.0);
    if live_room_definition_in(world, room).is_none_or(|room| room.id() != def.room) {
        return CommandOutcome::refused(format!("{} stands in `{}`", def.name, def.room));
    }
    match sit_down(world, body, &def) {
        Ok(()) => CommandOutcome::Done,
        Err(why) => CommandOutcome::refused(why),
    }
}

/// Give `body` a hand at the table `def`: a new game, or the hand of a house
/// player in the game in progress.
pub fn sit_down(world: &mut World, body: Entity, def: &RummyTableDef) -> Result<(), String> {
    let sim = world.get::<SimId>(body).cloned().ok_or("the body has no identity in the simulation")?;
    let character = world.get::<CharacterForm>(body).map_or_else(|| crate::poker::DEFAULT_CHARACTER.to_owned(), |form| form.id().to_owned());
    let tick = world.get_resource::<SimTick>().map_or(0, |tick| tick.0);
    let root = claim::root_of(world, body).ok_or("the body is in no live room")?;
    let open = world.get::<RummyGames>(root).and_then(|games| games.0.get(&def.id).cloned()).filter(|game| game.rummy.winner().is_none());
    let new_game = open.is_none();
    let (seat, game) = match open {
        Some(mut game) => {
            let playing = Arc::make_mut(&mut game);
            let seat = playing.chair_for_a_player().ok_or("every hand at the table has a player")?;
            playing.chairs[seat] = Chair { character, player: Some(sim.as_str().to_owned()) };
            (seat, game)
        }
        None => {
            let seed = checksum_bytes(format!("rummy/{}/{tick}", def.id).as_bytes());
            (0, Arc::new(RummyGame::new(def, &sim, &character, seed, tick)))
        }
    };
    claim::take_seat(world, body, &activity(&def.id), seat as u8)?;
    if new_game {
        // Players who still look at the last game get up from it.
        claim::release_the_others(world, body);
    }
    world.entity_mut(root).entry::<RummyGames>().or_default().get_mut().0.insert(def.id.clone(), game);
    Ok(())
}

/// One tick of each game.
pub(crate) fn play(
    mut commands: Commands,
    mut rooms: Query<(&LiveRoomInstance, &mut RummyGames)>,
    seated: Seated,
    tick: Option<Res<SimTick>>,
    bodies: Query<(Entity, &SimId)>,
    mut endings: Endings,
) {
    let tick = tick.map_or(0, |tick| tick.0);
    let body_of = |sim: &str| bodies.iter().find(|(_, id)| id.as_str() == sim).map(|(body, _)| body);
    for (&room, mut games) in rooms.iter_mut().sort::<&LiveRoomInstance>().filter(|(_, games)| !games.0.is_empty()) {
        games.0.retain(|id, game| {
            let activity = activity(id);
            let game = Arc::make_mut(game);
            let mut someone = false;
            for seat in 0..game.chairs.len() {
                let Some(sim) = game.chairs[seat].player.clone() else { continue };
                let at = seated.at(room, &activity, seat as u8);
                match at {
                    Some((_, press)) if press != ActivityPress::LEAVE => {
                        if let Some(ask) = RummyAsk::of(press) {
                            game.ask(seat, ask, tick);
                        }
                        someone = true;
                    }
                    _ => {
                        if let Some((body, _)) = at {
                            commands.entity(body).remove::<AtActivity>();
                        }
                        // The game has its result when it is over; a player who
                        // goes before that left it, and the house plays the hand.
                        if !game.recorded {
                            endings.record(body_of(&sim), &activity, "left");
                        }
                        game.chairs[seat].player = None;
                    }
                }
            }
            game.advance(tick);
            if let Some(winner) = game.rummy.winner().filter(|_| !game.recorded) {
                game.recorded = true;
                let won = game.is_player(winner);
                if let Some(sim) = game.chairs.iter().find_map(|chair| chair.player.as_deref()) {
                    let body = body_of(sim);
                    endings.record(body, &activity, if won { "won" } else { "lost" });
                    let name = if won { "player" } else { game.chairs[winner].character.as_str() };
                    endings.record(body, &format!("{activity}.winner"), name);
                }
            }
            someone
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> RummyTableDef {
        RummyTables::load().0.remove(0)
    }

    #[test]
    fn a_press_carries_each_ask() {
        let mut asks = vec![RummyAsk::GoOn, RummyAsk::Move(RummyMove::DrawStock), RummyAsk::Move(RummyMove::TakeThrown)];
        for index in 0..52 {
            for lay_down in [false, true] {
                asks.push(RummyAsk::Move(RummyMove::Throw { card: Card::from_index(index).unwrap(), lay_down }));
            }
        }
        for ask in asks {
            assert_eq!(RummyAsk::of(ask.press()), Some(ask));
        }
        assert_eq!(RummyAsk::of(ActivityPress::LEAVE), None);
        assert_eq!(RummyAsk::of(ActivityPress::NONE), None);
    }

    /// The first player draws and throws what the house would.
    fn play_to_the_end(game: &mut RummyGame) -> u64 {
        let mut advisor = HousePlayer::new(5, 0.0);
        for tick in 1..200_000 {
            match game.rummy.phase() {
                Phase::Over { .. } => return tick,
                Phase::Shown { .. } => game.ask(0, RummyAsk::GoOn, tick),
                _ if game.rummy.to_move() == Some(0) => {
                    let choice = advisor.choose(&game.rummy.seen_by(Some(0)), 0);
                    game.ask(0, RummyAsk::Move(choice), tick);
                }
                _ => {}
            }
            game.advance(tick);
        }
        panic!("the game never ends");
    }

    #[test]
    fn a_game_ends_and_only_the_launchers_table_begins_another() {
        for again in [false, true] {
            let mut game = RummyGame::outside_the_world(&table(), "player_robot_v3", 11);
            game.again = again;
            let end = play_to_the_end(&mut game);
            game.ask(0, RummyAsk::GoOn, end + 1);
            assert_eq!(game.rummy.winner().is_none(), again);
        }
    }

    /// The game waits for one player as long as they like, and for one of two
    /// until the other has waited enough.
    #[test]
    fn the_house_moves_for_a_player_only_while_another_waits() {
        for (others, moves) in [(false, false), (true, true)] {
            let mut game = RummyGame::outside_the_world(&table(), "player_robot_v3", 3);
            if others {
                game.chairs[1].player = Some("second".into());
            }
            assert_eq!(game.rummy.to_move(), Some(0), "control: the player begins");
            for tick in 1..=u64::from(PATIENCE) + 1 {
                game.advance(tick);
            }
            assert_eq!(game.next_serial > 1, moves);
        }
    }

    /// A guest is sent no hand but its own, and draws the same table from it.
    #[test]
    fn a_row_tells_a_guest_its_own_hand_only() {
        let game = RummyGame::outside_the_world(&table(), "player_robot_v3", 9);
        let hidden = game.row(|_| true).game(None).unwrap();
        let back = Card::from_index(0).unwrap();
        assert!((0..game.chairs.len()).all(|seat| hidden.rummy.hand(seat).iter().all(|card| *card == back)));
        let hands = game.hands_of(1, |_| true);
        let own = game.row(|_| true).game(Some((1, &hands))).unwrap();
        assert_eq!(own.rummy, game.rummy.seen_by(Some(1)));
        assert_eq!(own.shown.len(), game.shown.len());
        assert!(game.row(|_| false).game(None).is_none(), "nothing is final yet");
        assert!(game.row(|_| true).game(Some((1, &OwnHands::new()))).is_none(), "its hand is still on the way");
    }
}
