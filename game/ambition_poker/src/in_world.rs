//! The table in the world, as the players of this machine see it.
//!
//! The simulation runs the table (`ambition_tables::poker`). While a player
//! of this machine has a chair there, this module opens the poker plugin's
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
use bevy::prelude::*;
use bevy_poker::core::{Seat, SeatConfig};
use bevy_poker::view::Beat;
use bevy_poker::{Director, PokerCommand, PokerSession, PokerSessionSpec, PokerView, SeatKind, SeatSpec, TableViewer, ViewArea};

use crate::skin::PendingTable;
use crate::tables::{character, DEFAULT_AVATAR};

/// The poker table that players of this machine sit at, as it is shown.
#[derive(Resource, Default, Debug)]
pub struct WatchedTable {
    /// The table's id, the players here and their chairs, and the serial of
    /// the last change of a chair. When any of it changes, the table is
    /// drawn again.
    showing: Option<Showing>,
    /// The next beat to show.
    next: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct Showing {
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

/// The players of this machine at a poker table. One table is drawn at a
/// time: that of the first of them.
fn at_the_table(local: Option<&LocalPlayers>, seated: &Query<(&AtActivity, &DrivingParticipant)>, games: &PokerGames) -> Option<Showing> {
    let mut found: Option<Showing> = None;
    for slot in local_slots(local) {
        let Some(claim) = seat_of(slot, seated) else { continue };
        let Some(table) = claim.activity.strip_prefix("poker.") else { continue };
        let Some(game) = games.0.get(table) else { continue };
        let seat = Seat::from(claim.seat);
        // A player who waits for the next hand has no cards and no chair yet.
        if !game.chairs.get(seat).is_some_and(|chair| matches!(chair.sitter, Sitter::Player { .. })) {
            continue;
        }
        let showing = found.get_or_insert_with(|| Showing {
            table: table.to_owned(),
            players: Vec::new(),
            chairs: game.chairs.iter().map(|chair| chair.character.clone()).collect(),
        });
        if showing.table == table {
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
    (games, tables, devices): (Option<Res<PokerGames>>, Option<Res<PokerTables>>, Option<Res<SeatActiveDevices>>),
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
    let Some(games) = games else { return };
    let now = at_the_table(local.as_deref(), &seated, &games);
    if watched.showing != now {
        if watched.showing.is_some() {
            pending.0 = None;
            commands.queue(bevy_poker::session::close_table);
        }
        let game = now.as_ref().and_then(|showing| games.0.get(&showing.table));
        if let (Some(showing), Some(game)) = (&now, game) {
            // From the start of the hand in play.
            watched.next = game.shown.first().map_or(0, |beat| beat.serial);
            // A finger has nothing to hold: that player's hand is open.
            let peeks = tables.as_ref().and_then(|tables| tables.get(&showing.table)).is_some_and(|table| table.hold_to_peek);
            let peek = |slot: PlayerSlot| peeks && devices.as_ref().is_none_or(|devices| devices.for_seat(slot.0) != ActiveDevice::Touch);
            pending.0 = Some(spec(game, showing, peek, &catalog, &surface));
        }
        watched.showing = now;
        return;
    }
    let Some(showing) = &watched.showing else { return };
    let (Some(game), Some(mut session)) = (games.0.get(&showing.table), session) else { return };
    // Confirmed ticks only.
    let ahead = confirmed.map_or(0, |boundary| boundary.current.saturating_sub(boundary.confirmed).max(0) as u64);
    let settled = tick.map_or(u64::MAX, |tick| tick.0.saturating_sub(ahead));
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
    let speed = game.pace as f32 / 4.0;
    if clock.speed != speed {
        clock.speed = speed;
    }
    // The screen can split while the players sit.
    let showing = watched.showing.as_ref().expect("a table is shown");
    for (viewer, mut area) in &mut areas {
        if let Some((slot, _)) = showing.players.iter().find(|(_, seat)| viewer.seat == Some(*seat)) {
            area.set_if_neq(area_of(*slot, &surface));
        }
    }
}

/// What the players press at the table, as input of their seats.
pub(crate) fn press(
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
    for order in orders.read() {
        match *order {
            // Only at the turn that the player has been shown.
            PokerCommand::Act { seat, action } if director.turn == Some(seat) => to(Some(seat), Ask::Act(action).press()),
            PokerCommand::Leave { seat } => to(Some(seat), ActivityPress::LEAVE),
            PokerCommand::Close => to(None, ActivityPress::LEAVE),
            PokerCommand::Skip => to(None, Ask::Skip.press()),
            PokerCommand::SetSpeed(speed) => to(None, Ask::Pace((speed * 4.0).round().max(1.0) as u32).press()),
            _ => {}
        }
    }
}
