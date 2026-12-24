//! The table in the world, as the players of this machine see it.
//!
//! The simulation runs the table (`ambition_tables::poker` and `::war`).
//! While a player of this machine has a chair there, this module opens the plugin's
//! presentation with a view for each such player, in that player's part of
//! the screen, and shows what the table did up to the last confirmed tick: a
//! card that a rollback could take back is not shown. What a player presses
//! goes to the simulation as input of that player's seat.
//!
//! The world goes on. Nothing here stops it, and nothing here writes to it.

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot, SeatActivityPresses};
use ambition_platformer2d::engine_core::{ActivityPress, ConfirmedFrameBoundary};
use ambition_platformer2d::input::{ActiveDevice, InputOwner, ParticipantId, SeatActiveDevices};
use ambition_platformer2d::render::ui_surface::ParticipantSurface;
use ambition_platformer2d::rollback::LocalPlayers;
use ambition_platformer2d::time::SimTick;
use ambition_tables::claim::{local_slots, seat_of, AtActivity};
use ambition_tables::poker::{Ask, PokerGame, PokerGames, PokerTables, Sitter, TableBeat};
use ambition_tables::war::{WarEvent, WarGame, WarGames, TURN_UP};
use bevy::prelude::*;
use bevy_poker::core::{Seat, SeatConfig};
use bevy_poker::view::{Beat, PileBeat};
use bevy_poker::{Director, PokerCommand, PokerSession, PokerSessionSpec, PokerView, SeatKind, SeatSpec, TableViewer, ViewArea};

use crate::skin::{PendingTable, Room};
use crate::tables::{character, seat_of_a_character, DEFAULT_AVATAR};

/// The card table that players of this machine sit at, as it is shown.
#[derive(Resource, Default, Debug)]
pub struct WatchedTable {
    /// The table's id, the players here and their chairs, and the serial of
    /// the last change of a chair. When any of it changes, the table is
    /// drawn again.
    showing: Option<Showing>,
    /// The next beat to show.
    next: u64,
    /// The seats that the shown game of War waits for.
    waits: Vec<Seat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Game {
    Poker,
    War,
}

#[derive(Clone, Debug, PartialEq)]
struct Showing {
    game: Game,
    table: String,
    players: Vec<(PlayerSlot, Seat)>,
    chairs: Vec<String>,
}

impl WatchedTable {
    /// The player of this machine whose chair is `seat`.
    pub fn player_at(&self, seat: Seat) -> Option<PlayerSlot> {
        self.showing.as_ref()?.players.iter().find(|(_, at)| *at == seat).map(|(slot, _)| *slot)
    }

    pub fn is_open(&self) -> bool {
        self.showing.is_some()
    }
}

/// The players of this machine at a card table. One table is drawn at a
/// time: that of the first of them.
fn at_the_table(local: Option<&LocalPlayers>, seated: &Query<(&AtActivity, &DrivingParticipant)>, poker: &PokerGames, war: &WarGames) -> Option<Showing> {
    let mut found: Option<Showing> = None;
    for slot in local_slots(local) {
        let Some(claim) = seat_of(slot, seated) else { continue };
        let seat = Seat::from(claim.seat);
        let Some((name, table)) = claim.activity.split_once('.') else { continue };
        let (game, chairs): (_, Vec<String>) = match name {
            "poker" => {
                let Some(game) = poker.0.get(table) else { continue };
                // A player who waits for the next hand has no cards and no chair yet.
                if !game.chairs.get(seat).is_some_and(|chair| matches!(chair.sitter, Sitter::Player { .. })) {
                    continue;
                }
                (Game::Poker, game.chairs.iter().map(|chair| chair.character.clone()).collect())
            }
            "war" => {
                let Some(game) = war.0.get(table) else { continue };
                (Game::War, game.holders.iter().map(|holder| holder.character.clone()).collect())
            }
            _ => continue,
        };
        let showing = found.get_or_insert_with(|| Showing { game, table: table.to_owned(), players: Vec::new(), chairs });
        if (showing.game, showing.table.as_str()) == (game, table) {
            showing.players.push((slot, seat));
        }
    }
    found
}

/// The session that shows `game` to `players`.
fn spec(game: &PokerGame, showing: &Showing, peek: impl Fn(PlayerSlot) -> bool, catalog: &CharacterCatalog, surface: &ParticipantSurface) -> PokerSessionSpec {
    let config = game.table.config();
    let seats: Vec<SeatSpec> = game
        .chairs
        .iter()
        .zip(&config.seats)
        .enumerate()
        .map(|(seat, (chair, SeatConfig { stack, .. }))| {
            let drawn = character(&chair.character).or_else(|| character(DEFAULT_AVATAR)).expect("Scout plays cards");
            let kind = match &chair.sitter {
                Sitter::House(personality) => SeatKind::Computer(personality.clone()),
                _ => SeatKind::Human,
            };
            let mut spec = drawn.seat(catalog, kind, *stack);
            spec.name.clone_from(&config.seats[seat].name);
            spec
        })
        .collect();
    let mut spec = PokerSessionSpec::new(seats, config.stakes, config.seed);
    spec.followed = true;
    spec.speed = game.pace as f32 / 4.0;
    spec.limits = config.limits.clone();
    spec.viewers = showing
        .players
        .iter()
        .map(|&(slot, seat)| PokerView {
            seat: Some(seat),
            area: area_of(slot, surface),
            input: bevy_poker::PokerInputSource::off(),
            hold_to_peek: showing.players.len() > 1 && peek(slot),
            ..default()
        })
        .collect();
    spec
}

/// The table that shows `game` to `players`, as it was before the battle that
/// is shown now.
fn war_spec(game: &WarGame, showing: &Showing, catalog: &CharacterCatalog, surface: &ParticipantSurface) -> PokerSessionSpec {
    let mut counts: Vec<usize> = (0..game.holders.len()).map(|seat| game.war.count(seat)).collect();
    for shown in game.shown.iter().rev() {
        match shown.event {
            WarEvent::TurnedUp { player, .. } => counts[player] += 1,
            WarEvent::LaidDown { player, count } => counts[player] += count,
            WarEvent::Took { player, cards } => counts[player] = counts[player].saturating_sub(cards),
            _ => {}
        }
    }
    let seats = game.holders.iter().zip(&counts).enumerate().map(|(seat, (holder, count))| {
        let kind = if showing.players.iter().any(|(_, at)| *at == seat) { SeatKind::Human } else { SeatKind::Computer(bevy_poker::core::Personality::loose()) };
        seat_of_a_character(&holder.character, catalog, kind, *count as u32)
    });
    let mut spec = PokerSessionSpec::piles(seats.collect(), "Turn a card", 1);
    spec.viewers = showing
        .players
        .iter()
        .map(|&(slot, seat)| PokerView { seat: Some(seat), area: area_of(slot, surface), input: bevy_poker::PokerInputSource::off(), ..default() })
        .collect();
    spec
}

/// What the game of War did up to the tick `settled`, as beats for its table.
fn war_beats(game: &WarGame, session: &PokerSession, watched: &mut WatchedTable, settled: u64) -> Vec<Beat> {
    let name = |seat: Seat| session.spec.seats[seat].name.as_str();
    let mut beats = Vec::new();
    for shown in game.shown.iter().filter(|shown| shown.serial >= watched.next).take_while(|shown| shown.tick <= settled).collect::<Vec<_>>() {
        watched.next = shown.serial + 1;
        beats.push(match &shown.event {
            WarEvent::BattleStarted { .. } => PileBeat::Round,
            WarEvent::TurnedUp { player, card } => PileBeat::TurnedUp { seat: *player, card: *card },
            WarEvent::War { players } => PileBeat::Tied {
                seats: players.clone(),
                says: format!("War!  {}", players.iter().map(|player| name(*player)).collect::<Vec<_>>().join(" and ")),
            },
            WarEvent::LaidDown { player, count } => PileBeat::LaidDown { seat: *player, count: *count },
            WarEvent::Took { player, cards } => PileBeat::Took { seat: *player, cards: *cards },
            WarEvent::Out { player } => PileBeat::Out { seat: *player },
            WarEvent::Over { winner } => PileBeat::Over { winner: *winner },
        });
    }
    let all = game.shown.last().is_none_or(|shown| shown.serial < watched.next);
    let players = game.holders.iter().enumerate().filter(|(_, holder)| holder.player.is_some());
    let waits: Vec<Seat> = players.map(|(seat, _)| seat).filter(|seat| all && game.waits_for(*seat)).collect();
    if waits != watched.waits {
        beats.push(PileBeat::Waits { seats: waits.clone() });
        watched.waits = waits;
    }
    beats.into_iter().map(Beat::Pile).collect()
}

/// The part of the window that `slot`'s own view has.
fn area_of(slot: PlayerSlot, surface: &ParticipantSurface) -> ViewArea {
    let display = surface.display_rect();
    let owner = InputOwner::Participant(ParticipantId(slot.0));
    let rect = (surface.view_count() > 1).then(|| surface.display_rect_for(Some(owner))).flatten().unwrap_or(display);
    let size = display.size().max(Vec2::ONE);
    ViewArea(Rect::from_corners((rect.min - display.min) / size, (rect.max - display.min) / size))
}

/// Open, close and feed the presentation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn watch_the_table(
    mut commands: Commands,
    (games, wars, tables, devices): (Option<Res<PokerGames>>, Option<Res<WarGames>>, Option<Res<PokerTables>>, Option<Res<SeatActiveDevices>>),
    (local, seated): (Option<Res<LocalPlayers>>, Query<(&AtActivity, &DrivingParticipant)>),
    (tick, confirmed): (Option<Res<SimTick>>, Option<Res<ConfirmedFrameBoundary>>),
    catalog: Res<CharacterCatalog>,
    surface: ParticipantSurface,
    mut watched: ResMut<WatchedTable>,
    mut pending: ResMut<PendingTable>,
    session: Option<ResMut<PokerSession>>,
    mut director: ResMut<Director>,
    mut clock: ResMut<bevy_poker::motion::PresentationClock>,
    mut areas: Query<(&TableViewer, &mut ViewArea)>,
) {
    let (Some(games), Some(wars)) = (games, wars) else { return };
    let now = at_the_table(local.as_deref(), &seated, &games, &wars);
    if watched.showing != now {
        if watched.showing.is_some() {
            pending.0 = None;
            commands.queue(bevy_poker::session::close_table);
        }
        if let Some((showing, game)) = now.as_ref().filter(|showing| showing.game == Game::War).and_then(|showing| Some((showing, wars.0.get(&showing.table)?))) {
            watched.next = game.shown.first().map_or(0, |shown| shown.serial);
            watched.waits.clear();
            *pending = PendingTable(Some(war_spec(game, showing, &catalog, &surface)), Room::Inn);
        }
        let game = now.as_ref().filter(|showing| showing.game == Game::Poker).and_then(|showing| games.0.get(&showing.table));
        if let (Some(showing), Some(game)) = (&now, game) {
            // From the start of the hand in play.
            watched.next = game.shown.first().map_or(0, |beat| beat.serial);
            // A finger has nothing to hold: that player's hand is open.
            let peeks = tables.as_ref().and_then(|tables| tables.get(&showing.table)).is_some_and(|table| table.hold_to_peek);
            let peek = |slot: PlayerSlot| peeks && devices.as_ref().is_none_or(|devices| devices.for_seat(slot.0) != ActiveDevice::Touch);
            *pending = PendingTable(Some(spec(game, showing, peek, &catalog, &surface)), Room::Saloon);
        }
        watched.showing = now;
        return;
    }
    let Some(showing) = watched.showing.clone() else { return };
    let Some(mut session) = session else { return };
    // Confirmed ticks only.
    let ahead = confirmed.map_or(0, |boundary| boundary.current.saturating_sub(boundary.confirmed).max(0) as u64);
    let settled = tick.map_or(u64::MAX, |tick| tick.0.saturating_sub(ahead));
    let speed = match showing.game {
        Game::War => {
            let Some(game) = wars.0.get(&showing.table) else { return };
            let beats = war_beats(game, &session, &mut watched, settled);
            director.queue.extend(beats);
            1.0
        }
        Game::Poker => {
            let Some(game) = games.0.get(&showing.table) else { return };
            let from = watched.next;
            let fresh: Vec<_> = game.shown.iter().filter(|shown| shown.serial >= from && shown.tick <= settled).collect();
            if let Some(last) = fresh.last() {
                let next = last.serial + 1;
                let beats: Vec<Beat> = fresh
                    .iter()
                    .filter_map(|shown| match &shown.what {
                        TableBeat::Think { seat, decision } => Some(Beat::Think { seat: *seat, decision: *decision }),
                        TableBeat::Event(event) => Some(Beat::Event(event.clone())),
                        TableBeat::Reseated { .. } => None,
                    })
                    .collect();
                session.follow(&mut director, game.table.clone(), beats);
                watched.next = next;
            }
            game.pace as f32 / 4.0
        }
    };
    if clock.speed != speed {
        clock.speed = speed;
    }
    // The screen can split while the players sit.
    for (viewer, mut area) in &mut areas {
        if let Some((slot, _)) = showing.players.iter().find(|(_, seat)| viewer.seat == Some(*seat)) {
            area.set_if_neq(area_of(*slot, &surface));
        }
    }
}

/// What the players press at the table, as input of their seats.
pub(crate) fn press_at_the_table(
    watched: Res<WatchedTable>,
    director: Res<Director>,
    mut orders: MessageReader<PokerCommand>,
    presses: Option<ResMut<SeatActivityPresses>>,
) {
    let (true, Some(mut presses)) = (watched.is_open(), presses) else {
        orders.clear();
        return;
    };
    let players: Vec<(PlayerSlot, Seat)> = watched.showing.as_ref().map(|showing| showing.players.clone()).unwrap_or_default();
    let mut to = |seat: Option<Seat>, press: ActivityPress| {
        for (slot, _) in players.iter().filter(|(_, at)| seat.is_none_or(|seat| seat == *at)) {
            presses.press(*slot, press);
        }
    };
    let war = watched.showing.as_ref().is_some_and(|showing| showing.game == Game::War);
    for order in orders.read() {
        match *order {
            // Only at the turn that the player has been shown.
            PokerCommand::Act { seat, action } if director.turn == Some(seat) => to(Some(seat), Ask::Act(action).press()),
            PokerCommand::Leave { seat } => to(Some(seat), ActivityPress::LEAVE),
            PokerCommand::Close => to(None, ActivityPress::LEAVE),
            PokerCommand::TurnUp { seat } => to(Some(seat), TURN_UP),
            // The simulation paces War.
            PokerCommand::Skip | PokerCommand::SetSpeed(_) if war => {}
            PokerCommand::Skip => to(None, Ask::Skip.press()),
            PokerCommand::SetSpeed(speed) => to(None, Ask::Pace((speed * 4.0).round().max(1.0) as u32).press()),
            _ => {}
        }
    }
}
