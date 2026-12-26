//! The card tables of a hosted world, on the link.
//!
//! The host alone plays the tables. A guest's press reaches it in the control
//! frame of the guest's seat, as a jump does. The host sends each room's
//! tables back as a [`TablesRow`], to the guests in that room. The guest puts
//! them on its own room and its own bodies, where the same presentation reads
//! them as in an offline game. The row holds what all of them may be shown:
//! an event that a late input can still change is not in it, and neither are
//! the cards in a hand. Those go to the seat that holds them ([`HandRow`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_hosted_world::bevy_replicon::prelude::*;
use ambition_hosted_world::{ForSeat, HostedRole, InputFromSeat, LocalSeat, RoomOf};
use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d::engine_core::{BodyKinematics, ConfirmedFrameBoundary, RoomConfirmations};
use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, LiveRooms, RoomInstanceRoot};
use ambition_platformer2d::world::rooms::LiveRoomDefinition;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::claim::{AtActivity, GuestPlayer};
use crate::fifty_two::{Scatter, ScatteredDeck};
use crate::poker::{OwnCards, PokerGames, PokerRow};
use crate::rummy::{OwnHands, RummyGames, RummyRow};
use crate::war::{WarGames, WarRow};

/// The card tables of one live room, as the host has them.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TablesRow {
    /// The definition of the room.
    room: String,
    /// The player, the activity and the seat of each claim.
    claims: Vec<(u8, String, u8)>,
    poker: Vec<(String, PokerRow)>,
    war: Vec<(String, WarRow)>,
    rummy: Vec<(String, RummyRow)>,
    /// The cards on the floor as the host has them now. A late input can give
    /// one to another player, which only the host's record shows.
    scattered: Option<Scatter>,
}

/// The cards of one player at the tables of a room, for that player's
/// machine alone.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HandRow {
    room: String,
    hands: Vec<(String, OwnCards)>,
    rummy: Vec<(String, OwnHands)>,
}

impl TablesRow {
    fn is_empty(&self) -> bool {
        self.claims.is_empty() && self.poker.is_empty() && self.war.is_empty() && self.rummy.is_empty() && self.scattered.is_none()
    }
}

/// The card tables on a hosted world's link. Add it to both Apps, after
/// `HostedWorldPlugin` and [`crate::TablesPlugin`].
pub struct HostedTablesPlugin {
    pub role: HostedRole,
}

impl Plugin for HostedTablesPlugin {
    fn build(&self, app: &mut App) {
        app.replicate::<TablesRow>().replicate::<HandRow>();
        match self.role {
            HostedRole::Host => app.add_systems(PostUpdate, (write_rows, write_the_hands).before(ServerSystems::Send)),
            HostedRole::Guest => app.add_systems(
                Update,
                (follow_the_seat, take_the_row)
                    .chain()
                    .before(crate::claim::claim_input)
                    .before(ambition_platformer2d::input::InputSet::ResolveContext),
            ),
        };
    }
}

fn is_a_card_table(activity: &str) -> bool {
    ["poker.", "war.", "rummy."].iter().any(|table| activity.starts_with(table))
}

/// On the host: a row for each live room with a table in play.
fn write_rows(
    mut commands: Commands,
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition, &PokerGames, &WarGames, &RummyGames, &ScatteredDeck), With<RoomInstanceRoot>>,
    seated: Query<(&AtActivity, &DrivingParticipant)>,
    (boundary, confirmations): (Option<Res<ConfirmedFrameBoundary>>, Option<Res<RoomConfirmations>>),
    mut rows: Query<(Entity, &RoomOf, &mut TablesRow)>,
) {
    let mut sent: BTreeMap<u32, (Entity, Mut<TablesRow>)> = rows.iter_mut().map(|(entity, room, row)| (room.room, (entity, row))).collect();
    for (room, definition, poker, war, rummy, deck) in &rooms {
        let place = room.ordinal();
        let old = sent.remove(&place);
        let final_at = |tick: u64| RoomConfirmations::is_confirmed_in(confirmations.as_deref(), boundary.as_deref(), place, tick as i32);
        let mut claims: Vec<_> = seated
            .iter()
            .filter(|(claim, _)| claim.room() == Some(*room) && is_a_card_table(&claim.activity))
            .map(|(claim, driver)| (driver.0 .0, claim.activity.clone(), claim.seat))
            .collect();
        claims.sort();
        let row = TablesRow {
            room: definition.id().to_string(),
            claims,
            poker: poker.0.iter().map(|(id, game)| (id.clone(), game.row(final_at))).collect(),
            war: war.0.iter().map(|(id, game)| (id.clone(), game.row(final_at))).collect(),
            rummy: rummy.0.iter().map(|(id, game)| (id.clone(), game.row(final_at))).collect(),
            scattered: deck.0.as_deref().cloned(),
        };
        match old {
            // An empty row stays while the room lives: it tells the guests
            // that the last table closed.
            Some((_, mut old)) => {
                old.set_if_neq(row);
            }
            None if !row.is_empty() => {
                commands.spawn((Name::new("card tables of a room"), Replicated, RoomOf { room: place, seat: None }, row));
            }
            None => {}
        }
    }
    for (entity, _) in sent.into_values() {
        commands.entity(entity).despawn();
    }
}

/// On the host: the cards of each player at a table with hands, for its machine.
fn write_the_hands(
    mut commands: Commands,
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition, &PokerGames, &RummyGames), With<RoomInstanceRoot>>,
    seated: Query<(&AtActivity, &DrivingParticipant)>,
    (boundary, confirmations): (Option<Res<ConfirmedFrameBoundary>>, Option<Res<RoomConfirmations>>),
    mut rows: Query<(Entity, &ForSeat, &mut HandRow)>,
) {
    let mut sent: BTreeMap<u8, (Entity, Mut<HandRow>)> = rows.iter_mut().map(|(entity, seat, row)| (seat.0 .0, (entity, row))).collect();
    for (claim, driver) in &seated {
        let Some((name, table)) = claim.activity.split_once('.') else { continue };
        let Some((room, definition, poker, rummy)) = rooms.iter().find(|(room, ..)| claim.room() == Some(**room)) else { continue };
        let final_at = |tick: u64| RoomConfirmations::is_confirmed_in(confirmations.as_deref(), boundary.as_deref(), room.ordinal(), tick as i32);
        let seat = usize::from(claim.seat);
        let mut row = HandRow { room: definition.id().to_string(), ..default() };
        match name {
            "poker" => row.hands.extend(poker.0.get(table).map(|game| (table.to_owned(), game.cards_of(seat, final_at)))),
            "rummy" => row.rummy.extend(rummy.0.get(table).map(|game| (table.to_owned(), game.hands_of(seat, final_at)))),
            _ => continue,
        }
        match sent.remove(&driver.0 .0) {
            Some((_, mut old)) => {
                old.set_if_neq(row);
            }
            None => {
                commands.spawn((Name::new("cards of a player"), Replicated, ForSeat(driver.0), row));
            }
        }
    }
    for (entity, _) in sent.into_values() {
        commands.entity(entity).despawn();
    }
}

/// On a guest: the seat that the host gave this machine's player.
fn follow_the_seat(mut commands: Commands, seat: Option<Res<LocalSeat>>, from: Option<Res<InputFromSeat>>, now: Option<Res<GuestPlayer>>) {
    let Some(seat) = seat else { return };
    let next = GuestPlayer { devices: from.map_or(seat.0, |from| from.0), seat: seat.0 };
    if now.is_none_or(|now| *now != next) {
        commands.insert_resource(next);
    }
}

/// What a guest made from the last row.
#[derive(Default)]
struct Taken {
    row: TablesRow,
    hand: HandRow,
    poker: PokerGames,
    war: WarGames,
    rummy: RummyGames,
    scattered: Option<Arc<Scatter>>,
}

/// On a guest: put the row of the room it stands in on that room and on the
/// bodies in it. A correction puts older values back, so this looks at each
/// frame.
fn take_the_row(
    mut commands: Commands,
    (rows, hands, seat): (Query<&TablesRow>, Query<&HandRow>, Option<Res<LocalSeat>>),
    mut rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition, &mut PokerGames, &mut WarGames, &mut RummyGames, &mut ScatteredDeck), With<RoomInstanceRoot>>,
    bodies: Query<(Entity, &DrivingParticipant, &BodyKinematics, Option<&AtActivity>)>,
    live: LiveRooms,
    mut taken: Local<Taken>,
) {
    for (room, definition, mut poker, mut war, mut rummy, mut deck) in &mut rooms {
        let row = rows.iter().find(|row| row.room == definition.id().to_string()).cloned().unwrap_or_default();
        let hand = hands.iter().find(|hand| hand.room == row.room).cloned().unwrap_or_default();
        if taken.row != row || taken.hand != hand {
            let (none, no_hands) = (OwnCards::new(), OwnHands::new());
            // The seat of this machine's player at a table of `game`.
            let own_seat = |game: &str, id: &str| {
                let mut own = row.claims.iter().filter(|(player, ..)| seat.as_ref().is_some_and(|seat| seat.0 .0 == *player));
                own.find(|(_, activity, _)| activity.split_once('.') == Some((game, id))).map(|(.., at)| usize::from(*at))
            };
            let own = |id: &str| {
                let at = own_seat("poker", id)?;
                Some((at, hand.hands.iter().find(|(table, _)| table == id).map_or(&none, |(_, cards)| cards)))
            };
            *taken = Taken {
                poker: PokerGames(row.poker.iter().filter_map(|(id, row)| Some((id.clone(), Arc::new(row.game(own(id))?)))).collect()),
                war: WarGames(row.war.iter().map(|(id, row)| (id.clone(), Arc::new(row.game()))).collect()),
                rummy: RummyGames(row.rummy.iter().filter_map(|(id, row)| {
                    let hands = hand.rummy.iter().find(|(table, _)| table == id).map_or(&no_hands, |(_, hands)| hands);
                    Some((id.clone(), Arc::new(row.game(own_seat("rummy", id).map(|at| (at, hands)))?)))
                }).collect()),
                scattered: row.scattered.clone().map(Arc::new),
                row,
                hand,
            };
        }
        if !same(&poker.0, &taken.poker.0) {
            poker.0.clone_from(&taken.poker.0);
        }
        if !same(&war.0, &taken.war.0) {
            war.0.clone_from(&taken.war.0);
        }
        if !same(&rummy.0, &taken.rummy.0) {
            rummy.0.clone_from(&taken.rummy.0);
        }
        if deck.0.as_ref().map(Arc::as_ptr) != taken.scattered.as_ref().map(Arc::as_ptr) {
            deck.0.clone_from(&taken.scattered);
        }
        for (body, driver, kin, claim) in &bodies {
            if live.of(body) != Some(*room) {
                continue;
            }
            let wanted = taken.row.claims.iter().find(|(player, ..)| PlayerSlot(*player) == driver.0);
            let holds = claim.map(|claim| (claim.activity.as_str(), claim.seat));
            if holds == wanted.map(|(_, activity, seat)| (activity.as_str(), *seat)) {
                continue;
            }
            match wanted {
                Some((_, activity, seat)) => {
                    commands.entity(body).insert(AtActivity::here(activity.clone(), *seat, Some(*room), kin.pos));
                }
                None => {
                    commands.entity(body).remove::<AtActivity>();
                }
            }
        }
    }
}

/// Whether two sets of games are the same games, not equal ones.
fn same<T>(a: &BTreeMap<String, Arc<T>>, b: &BTreeMap<String, Arc<T>>) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((a, x), (b, y))| a == b && Arc::ptr_eq(x, y))
}
