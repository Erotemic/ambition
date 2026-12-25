//! Games of War in the world.
//!
//! `war.sit <who> <table>` starts a game at a table of
//! `assets/data/war.ron`, or takes the hand of a house player in the game in
//! progress. Nobody decides anything in War, so the one press is to turn up
//! the next card, and a battle waits for each player at the table. The game
//! is rollback state, as a poker table is.

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core::snapshot::{checksum_bytes, put_str, put_u64};
use ambition_platformer2d::engine_core::ActivityPress;
use ambition_platformer2d::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand as _, PublishCondition as _, WhyNot,
};
use ambition_platformer2d::platformer::sim_id::SimId;
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d::time::SimTick;
use ambition_platformer2d::world::rooms::{live_room_definition_in, live_room_ids};
use bevy::prelude::*;
use bevy_war_core::War;
pub use bevy_war_core::{Card, WarEvent, FACE_DOWN};
use serde::{Deserialize, Serialize};

use crate::claim::{self, AtActivity, Seated};
use crate::ending::Endings;

/// Ticks a player who does not turn a card up is waited for, while another
/// player waits.
const PATIENCE: u32 = 60 * 20;

/// The press that turns up the next card.
pub const TURN_UP: ActivityPress = ActivityPress::new(1, 0);

/// A table where War is played.
#[derive(Clone, Debug, Deserialize)]
pub struct WarTableDef {
    pub id: String,
    pub name: String,
    /// The room it stands in: nobody plays there from another room.
    pub room: String,
    pub characters: Vec<String>,
    #[serde(default)]
    pub battles: Option<u32>,
}

/// Every table, from `assets/data/war.ron`.
#[derive(Resource, Clone, Debug)]
pub struct WarTables(pub Vec<WarTableDef>);

impl WarTables {
    pub fn load() -> Self {
        Self(ron::from_str(include_str!("../assets/data/war.ron")).expect("war.ron parses"))
    }

    pub fn get(&self, id: &str) -> Option<&WarTableDef> {
        self.0.iter().find(|table| table.id == id)
    }
}

/// The activity a table is, for a claim and for a story.
pub fn activity(table: &str) -> String {
    format!("war.{table}")
}

/// Who holds a pile.
#[derive(Clone, Debug, PartialEq)]
pub struct Holder {
    pub character: String,
    /// The body of the player, or `None` for a character of the house.
    pub player: Option<SimId>,
    /// The player has asked for the next card.
    pub ready: bool,
}

/// One event to show, with the tick from which it is shown. The battle is
/// decided at once, and its events follow one another ([`event_ticks`]).
#[derive(Clone, Debug, PartialEq)]
pub struct WarShown {
    pub serial: u64,
    pub tick: u64,
    pub event: WarEvent,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarGame {
    pub war: War,
    pub holders: Vec<Holder>,
    /// The cards in each pile before the last battle.
    pub before: Vec<usize>,
    /// The events of the last battle.
    pub shown: Vec<WarShown>,
    next_serial: u64,
    /// Ticks until the last motion is over.
    pub wait: u32,
    /// Ticks since the last battle was over.
    idle: u32,
    recorded: bool,
}

/// Every game in progress in a room, by its table's id: a component of the
/// room's root.
#[derive(Component, Clone, Default)]
pub struct WarGames(pub BTreeMap<String, Arc<WarGame>>);

impl WarGames {
    pub(crate) fn checksum(&self) -> u64 {
        let mut bytes = Vec::new();
        for (id, game) in &self.0 {
            put_str(&mut bytes, id);
            put_u64(&mut bytes, game.next_serial);
            put_str(&mut bytes, &format!("{game:?}"));
        }
        checksum_bytes(&bytes)
    }
}

/// A game as the link of a hosted world carries it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarRow {
    /// The cards in each pile, and not which they are: the order of a pile
    /// tells every card to come.
    counts: Vec<usize>,
    /// The same, before the battle in `shown`, which can have only its first
    /// events yet.
    before: Vec<usize>,
    battles: u32,
    limit: Option<u32>,
    winner: Option<usize>,
    /// Each pile's character, the body of its player, and whether the player
    /// has asked for the next card.
    holders: Vec<(String, Option<String>, bool)>,
    shown: Vec<(u64, WarEvent)>,
    /// A motion is on the screen: the table waits for nobody.
    moving: bool,
}

impl WarRow {
    /// The game of a view that decides nothing.
    pub fn game(&self) -> WarGame {
        let holder = |(character, player, ready): &(String, Option<String>, bool)| Holder {
            character: character.clone(),
            player: player.clone().map(SimId::from_snapshot),
            ready: *ready,
        };
        WarGame {
            war: War::face_down(&self.counts, self.battles, self.limit, self.winner),
            before: self.before.clone(),
            holders: self.holders.iter().map(holder).collect(),
            // The host sent only what is final.
            shown: self.shown.iter().map(|(serial, event)| WarShown { serial: *serial, tick: 0, event: event.clone() }).collect(),
            next_serial: self.shown.last().map_or(0, |(serial, _)| serial + 1),
            wait: u32::from(self.moving),
            idle: 0,
            recorded: false,
        }
    }
}

/// The cards in each pile.
fn counts(war: &War) -> Vec<usize> {
    (0..war.players()).map(|player| war.count(player)).collect()
}

/// Ticks one event is on the screen before the next.
pub fn event_ticks(event: &WarEvent) -> u32 {
    match event {
        WarEvent::BattleStarted { .. } => 0,
        WarEvent::TurnedUp { .. } => 14,
        WarEvent::War { .. } => 40,
        WarEvent::LaidDown { .. } => 18,
        WarEvent::Took { .. } => 40,
        WarEvent::Out { .. } => 40,
        WarEvent::Over { .. } => 60,
    }
}

impl WarGame {
    /// The game for the link, with the events whose ticks are `final_at`.
    pub fn row(&self, final_at: impl Fn(u64) -> bool) -> WarRow {
        let shown: Vec<_> = self.shown.iter().take_while(|shown| final_at(shown.tick)).map(|shown| (shown.serial, shown.event.clone())).collect();
        WarRow {
            counts: counts(&self.war),
            before: self.before.clone(),
            battles: self.war.battles(),
            limit: self.war.limit(),
            winner: self.war.winner(),
            holders: self.holders.iter().map(|holder| (holder.character.clone(), holder.player.as_ref().map(|body| body.as_str().to_owned()), holder.ready)).collect(),
            moving: self.wait > 0 || shown.len() < self.shown.len(),
            shown,
        }
    }

    fn new(def: &WarTableDef, body: SimId, character: &str, seed: u64) -> Self {
        let player = Holder { character: character.to_owned(), player: Some(body), ready: false };
        // A character does not play against itself.
        let house = def.characters.iter().filter(|id| *id != character).map(|id| Holder { character: id.clone(), player: None, ready: false });
        let holders: Vec<Holder> = std::iter::once(player).chain(house).take(4).collect();
        let war = War::new(holders.len(), seed, def.battles);
        Self {
            before: counts(&war),
            war,
            holders,
            shown: Vec::new(),
            next_serial: 0,
            wait: 0,
            idle: 0,
            recorded: false,
        }
    }

    /// A game at a table that is not in the world: the player has the first
    /// pile, as `character`, and `house` the others. The caller has the clock
    /// ([`Self::advance`]) and the presses ([`Self::turn_up`]).
    pub fn outside_the_world(def: &WarTableDef, character: &str, seed: u64) -> Self {
        Self::new(def, SimId::singleton("card_table", "player"), character, seed)
    }

    /// The holder of `seat` asks for the next card, if the table waits for it.
    pub fn turn_up(&mut self, seat: usize) {
        if self.waits_for(seat) {
            self.holders[seat].ready = true;
        }
    }

    /// A house game whose first battle was at `tick`: a fixture for a view.
    pub fn after_one_battle(players: usize, seed: u64, tick: u64) -> Self {
        let holder = Holder { character: String::new(), player: None, ready: false };
        let war = War::new(players, seed, None);
        let mut game = Self {
            before: counts(&war),
            war,
            holders: vec![holder; players],
            shown: Vec::new(),
            next_serial: 0,
            wait: 0,
            idle: 0,
            recorded: false,
        };
        game.advance(tick);
        game
    }

    /// Whether the table waits for the holder of `seat` to turn a card up.
    pub fn waits_for(&self, seat: usize) -> bool {
        self.wait == 0 && self.war.winner().is_none() && self.war.count(seat) > 0 && !self.holders[seat].ready
    }

    /// The pile of the house that a new player takes.
    fn pile_for_a_player(&self) -> Option<usize> {
        (0..self.holders.len()).rfind(|&seat| self.holders[seat].player.is_none() && self.war.count(seat) > 0)
    }

    /// One tick of the game.
    pub fn advance(&mut self, tick: u64) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        if self.war.winner().is_some() {
            return;
        }
        self.idle += 1;
        // A player with no cards has none to turn up.
        let (mut ready, mut waiting) = (0, 0);
        for (seat, holder) in self.holders.iter().enumerate() {
            if holder.player.is_some() && self.war.count(seat) > 0 {
                if holder.ready { ready += 1 } else { waiting += 1 }
            }
        }
        // When every player is out, the house plays the game to its end.
        if waiting > 0 && !(ready > 0 && self.idle > PATIENCE) {
            return;
        }
        self.idle = 0;
        self.shown.clear();
        self.before = counts(&self.war);
        for event in self.war.battle() {
            let from = tick + u64::from(self.wait);
            self.wait += event_ticks(&event);
            self.shown.push(WarShown { serial: self.next_serial, tick: from, event });
            self.next_serial += 1;
        }
        for holder in &mut self.holders {
            holder.ready = false;
        }
    }
}

const WHO: ParamSpec = ParamSpec {
    name: "who",
    kind: ParamKind::Individual,
    summary: "the body that sits down: `@initiator` in a conversation, or the character id of the body a player drives",
};
const TABLE: ParamSpec = ParamSpec { name: "table", kind: ParamKind::Name, summary: "the table's id in the War tables data" };

pub(crate) fn publish(app: &mut App) {
    app.publish_command(
        CommandDescriptor {
            id: CommandId::new("war", "sit"),
            summary: "sit a player down to a game of War; `activity.ended war.<table>` answers won, lost or left, and `war.<table>.winner` who won",
            params: &[WHO, TABLE],
        },
        sit,
    );
    app.publish_condition(
        ConditionDescriptor {
            id: ConditionId::new("war", "open"),
            summary: "true where a player can sit down to War: the table's room is live, and a pile there has no player",
            params: &[TABLE],
        },
        open,
    );
}

fn open(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (Some(id), Some(tables)) = (args[0].as_name(), world.get_resource::<WarTables>()) else {
        return ConditionOutcome::unanswerable("`war.open` takes a War table");
    };
    let Some(def) = tables.get(id) else {
        return ConditionOutcome::unanswerable(format!("no War table `{id}`"));
    };
    if !live_room_ids(world).contains(&def.room) {
        return ConditionOutcome::from_bool(false, || WhyNot::new("war.open", id, format!("nobody is in `{}`", def.room)));
    }
    // Each table stands in one room.
    let full = claim::games_everywhere::<WarGames>(world).iter().filter_map(|games| games.0.get(id)).any(|game| game.war.winner().is_none() && game.pile_for_a_player().is_none());
    ConditionOutcome::from_bool(!full, || WhyNot::new("war.open", id, "every pile at the table has a player".to_owned()))
}

fn sit(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(id) = args[1].as_name() else {
        return CommandOutcome::refused("`table` must be a name");
    };
    let Some(def) = world.resource::<WarTables>().get(id).cloned() else {
        let known: Vec<String> = world.resource::<WarTables>().0.iter().map(|table| table.id.clone()).collect();
        return CommandOutcome::refused(format!("no War table `{id}`; the tables are {known:?}"));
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

/// Give `body` a pile at the table `def`: a new game, or the pile of a house
/// player in the game in progress.
pub fn sit_down(world: &mut World, body: Entity, def: &WarTableDef) -> Result<(), String> {
    let sim = world.get::<SimId>(body).cloned().ok_or("the body has no identity in the simulation")?;
    let character = world.get::<CharacterForm>(body).map_or_else(|| crate::poker::DEFAULT_CHARACTER.to_owned(), |form| form.id().to_owned());
    let tick = world.get_resource::<SimTick>().map_or(0, |tick| tick.0);
    let root = claim::root_of(world, body).ok_or("the body is in no live room")?;
    let open = world.get::<WarGames>(root).and_then(|games| games.0.get(&def.id).cloned()).filter(|game| game.war.winner().is_none());
    let new_game = open.is_none();
    let (seat, game) = match open {
        Some(mut game) => {
            let playing = Arc::make_mut(&mut game);
            let seat = playing.pile_for_a_player().ok_or("every pile at the table has a player")?;
            playing.holders[seat] = Holder { character, player: Some(sim), ready: false };
            (seat, game)
        }
        None => {
            let seed = checksum_bytes(format!("{}/{tick}", def.id).as_bytes());
            (0, Arc::new(WarGame::new(def, sim, &character, seed)))
        }
    };
    claim::take_seat(world, body, &activity(&def.id), seat as u8)?;
    if new_game {
        // Players who still look at the last game get up from it.
        claim::release_the_others(world, body);
    }
    world.entity_mut(root).entry::<WarGames>().or_default().get_mut().0.insert(def.id.clone(), game);
    Ok(())
}

/// One tick of each game.
pub(crate) fn play(
    mut commands: Commands,
    mut rooms: Query<(&LiveRoomInstance, &mut WarGames)>,
    seated: Seated,
    tick: Option<Res<SimTick>>,
    bodies: Query<(Entity, &SimId)>,
    mut endings: Endings,
) {
    let tick = tick.map_or(0, |tick| tick.0);
    for (&room, mut games) in rooms.iter_mut().sort::<&LiveRoomInstance>().filter(|(_, games)| !games.0.is_empty()) {
        games.0.retain(|id, game| {
            let activity = activity(id);
            let game = Arc::make_mut(game);
            let mut someone = false;
            for seat in 0..game.holders.len() {
                let Some(sim) = game.holders[seat].player.clone() else { continue };
                let at = seated.at(room, &activity, seat as u8);
                match at {
                    Some((_, press)) if press != ActivityPress::LEAVE => {
                        if press == TURN_UP {
                            game.turn_up(seat);
                        }
                        someone = true;
                    }
                    _ => {
                        if let Some((body, _)) = at {
                            commands.entity(body).remove::<AtActivity>();
                        }
                        // The game has its result when it is over; a player who
                        // goes before that left it, and the house plays the pile.
                        if !game.recorded {
                            let body = bodies.iter().find(|(_, id)| **id == sim).map(|(body, _)| body);
                            let ending = if game.war.count(seat) == 0 { "lost" } else { "left" };
                            endings.record(body, &activity, ending);
                        }
                        game.holders[seat].player = None;
                    }
                }
            }
            game.advance(tick);
            if let Some(winner) = game.war.winner().filter(|_| game.wait == 0 && !game.recorded) {
                game.recorded = true;
                let won = game.holders[winner].player.is_some();
                for sim in game.holders.iter().filter_map(|holder| holder.player.as_ref()).take(1) {
                    let body = bodies.iter().find(|(_, id)| *id == sim).map(|(body, _)| body);
                    endings.record(body, &activity, if won { "won" } else { "lost" });
                    let name = if won { "player" } else { game.holders[winner].character.as_str() };
                    endings.record(body, &format!("{activity}.winner"), name);
                }
            }
            someone
        });
    }
}
