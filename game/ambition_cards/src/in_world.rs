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
use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, LiveRoomOf};
use ambition_tables::claim::{local_players, seat_of, AtActivity, GuestPlayer};
use ambition_tables::poker::{Ask, PokerGame, PokerGames, PokerTables, Sitter, TableBeat};
use ambition_tables::war::{WarEvent, WarGame, WarGames, TURN_UP};
use bevy::prelude::*;
use bevy_cards::core::{Seat, SeatConfig};
use bevy_cards::view::{Beat, PileBeat};
use bevy_cards::{Director, TableCommand, CardSession, CardSessionSpec, ViewSpec, SeatKind, SeatSpec, TableViewer, ViewArea};

use crate::skin::{PendingTable, Room};
use crate::tables::{character, seat_of_a_character, DEFAULT_AVATAR};

/// The card table that players of this machine sit at, as it is shown.
#[derive(Resource, Default, Debug)]
pub struct WatchedTable {
    /// The table's id, the players here and their chairs, and the serial of
    /// the last change of a chair. When any of it changes, the table is
    /// drawn again.
    showing: Option<Showing>,
    shown: Shown,
}

/// How far a table's game has been shown.
#[derive(Default, Debug)]
pub(crate) struct Shown {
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
    room: LiveRoomInstance,
    table: String,
    players: Vec<(PlayerSlot, Seat)>,
    chairs: Vec<String>,
}

impl Shown {
    fn from_serial(next: u64) -> Self {
        Self { next, waits: Vec::new() }
    }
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
fn at_the_table(
    players: impl Iterator<Item = (PlayerSlot, PlayerSlot)>,
    seated: &Query<(&AtActivity, &DrivingParticipant)>,
    poker: &LiveRoomOf<PokerGames>,
    war: &LiveRoomOf<WarGames>,
) -> Option<Showing> {
    let mut found: Option<Showing> = None;
    for (slot, driver) in players {
        let Some(claim) = seat_of(driver, seated) else { continue };
        let Some(room) = claim.room() else { continue };
        let seat = Seat::from(claim.seat);
        let Some((name, table)) = claim.activity.split_once('.') else { continue };
        let (game, chairs): (_, Vec<String>) = match name {
            "poker" => {
                let Some(game) = poker.in_room(room).and_then(|games| games.0.get(table)) else { continue };
                // A player who waits for the next hand has no cards and no chair yet.
                if !game.chairs.get(seat).is_some_and(|chair| matches!(chair.sitter, Sitter::Player { .. })) {
                    continue;
                }
                (Game::Poker, game.chairs.iter().map(|chair| chair.character.clone()).collect())
            }
            "war" => {
                let Some(game) = war.in_room(room).and_then(|games| games.0.get(table)) else { continue };
                (Game::War, game.holders.iter().map(|holder| holder.character.clone()).collect())
            }
            _ => continue,
        };
        let showing = found.get_or_insert_with(|| Showing { game, room, table: table.to_owned(), players: Vec::new(), chairs });
        if (showing.game, showing.room, showing.table.as_str()) == (game, room, table) {
            showing.players.push((slot, seat));
        }
    }
    found
}

/// The session that shows `game` to `players`.
fn spec(game: &PokerGame, showing: &Showing, peek: impl Fn(PlayerSlot) -> bool, catalog: &CharacterCatalog, surface: &ParticipantSurface) -> CardSessionSpec {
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
    let mut spec = CardSessionSpec::new(seats, config.stakes, config.seed);
    spec.followed = true;
    spec.speed = game.pace as f32 / 4.0;
    spec.limits = config.limits.clone();
    spec.rules = crate::rules::poker(&spec);
    spec.viewers = showing
        .players
        .iter()
        .map(|&(slot, seat)| ViewSpec {
            seat: Some(seat),
            area: area_of(slot, surface),
            input: bevy_cards::TableInputSource::off(),
            hold_to_peek: showing.players.len() > 1 && peek(slot),
            ..default()
        })
        .collect();
    spec
}

/// The table that shows `game`, as it was before the battle that is shown
/// now, with a view for each seat of `watched`.
pub(crate) fn war_table(game: &WarGame, watched: &[Seat], catalog: &CharacterCatalog) -> CardSessionSpec {
    let seats = game.holders.iter().zip(&game.before).enumerate().map(|(seat, (holder, count))| {
        let kind = if watched.contains(&seat) { SeatKind::Human } else { SeatKind::Computer(bevy_cards::core::Personality::loose()) };
        seat_of_a_character(&holder.character, catalog, kind, *count as u32)
    });
    let mut spec = CardSessionSpec::piles(seats.collect(), "Turn a card", 1);
    spec.rules = crate::rules::war(game);
    spec
}

/// The table that shows `game` to the players of this machine.
fn war_spec(game: &WarGame, showing: &Showing, catalog: &CharacterCatalog, surface: &ParticipantSurface) -> CardSessionSpec {
    let seats: Vec<Seat> = showing.players.iter().map(|(_, seat)| *seat).collect();
    let mut spec = war_table(game, &seats, catalog);
    spec.viewers = showing
        .players
        .iter()
        .map(|&(slot, seat)| ViewSpec { seat: Some(seat), area: area_of(slot, surface), input: bevy_cards::TableInputSource::off(), ..default() })
        .collect();
    spec
}

/// What the game of War did up to the tick `settled`, as beats for its table.
pub(crate) fn war_beats(game: &WarGame, session: &CardSession, watched: &mut Shown, settled: u64) -> Vec<Beat> {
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
    (games, wars, tables, devices): (LiveRoomOf<PokerGames>, LiveRoomOf<WarGames>, Option<Res<PokerTables>>, Option<Res<SeatActiveDevices>>),
    (local, guest, seated): (Option<Res<LocalPlayers>>, Option<Res<GuestPlayer>>, Query<(&AtActivity, &DrivingParticipant)>),
    (tick, confirmed): (Option<Res<SimTick>>, Option<Res<ConfirmedFrameBoundary>>),
    catalog: Res<CharacterCatalog>,
    surface: ParticipantSurface,
    mut watched: ResMut<WatchedTable>,
    mut pending: ResMut<PendingTable>,
    session: Option<ResMut<CardSession>>,
    mut director: ResMut<Director>,
    mut clock: ResMut<bevy_cards::motion::PresentationClock>,
    mut areas: Query<(&TableViewer, &mut ViewArea)>,
) {
    let poker_at = |showing: &Showing| games.in_room(showing.room)?.0.get(&showing.table);
    let war_at = |showing: &Showing| wars.in_room(showing.room)?.0.get(&showing.table);
    let now = at_the_table(local_players(local.as_deref(), guest.as_deref()), &seated, &games, &wars);
    if watched.showing != now {
        if watched.showing.is_some() {
            pending.0 = None;
            commands.queue(bevy_cards::session::close_table);
        }
        if let Some((showing, game)) = now.as_ref().filter(|showing| showing.game == Game::War).and_then(|showing| Some((showing, war_at(showing)?))) {
            watched.shown = Shown::from_serial(game.shown.first().map_or(0, |shown| shown.serial));
            *pending = PendingTable(Some(war_spec(game, showing, &catalog, &surface)), Room::Inn);
        }
        let game = now.as_ref().filter(|showing| showing.game == Game::Poker).and_then(poker_at);
        if let (Some(showing), Some(game)) = (&now, game) {
            // From the start of the hand in play.
            watched.shown = Shown::from_serial(game.shown.first().map_or(0, |beat| beat.serial));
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
            let Some(game) = war_at(&showing) else { return };
            let beats = war_beats(game, &session, &mut watched.shown, settled);
            director.queue.extend(beats);
            1.0
        }
        Game::Poker => {
            let Some(game) = poker_at(&showing) else { return };
            let from = watched.shown.next;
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
                watched.shown.next = next;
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
    mut orders: MessageReader<TableCommand>,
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
            TableCommand::Act { seat, action } if director.turn == Some(seat) => to(Some(seat), Ask::Act(action).press()),
            TableCommand::Leave { seat } => to(Some(seat), ActivityPress::LEAVE),
            TableCommand::Close => to(None, ActivityPress::LEAVE),
            TableCommand::TurnUp { seat } => to(Some(seat), TURN_UP),
            // The simulation paces War.
            TableCommand::Skip | TableCommand::SetSpeed(_) if war => {}
            TableCommand::Skip => to(None, Ask::Skip.press()),
            TableCommand::SetSpeed(speed) => to(None, Ask::Pace((speed * 4.0).round().max(1.0) as u32).press()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A view that opens in the middle of a battle has only the events that
    /// are final. It draws the piles as they were before the battle, as a view
    /// that has them all does.
    #[test]
    fn a_table_opened_in_a_battle_has_the_piles_from_before_it() {
        let game = WarGame::after_one_battle(3, 7, 100);
        let catalog = CharacterCatalog::empty();
        let piles = |game: &WarGame| war_table(game, &[0], &catalog).seats.iter().map(|seat| seat.stack).collect::<Vec<_>>();
        assert!(game.shown.len() > 3, "control: a battle has events");
        for known in 0..=game.shown.len() {
            let known: Vec<u64> = game.shown[..known].iter().map(|shown| shown.tick).collect();
            let sent = game.row(|tick| known.contains(&tick)).game();
            assert_eq!(piles(&sent), vec![17, 17, 17], "with {} final ticks", known.len());
        }
    }
}
