//! War at the launcher's table. The simulation runs a game of War in the
//! world; here there is no world, so this module has its clock and its
//! presses, and shows it as [`crate::in_world`] shows the other.

use ambition_tables::war::{WarGame, WarTables};
use bevy::prelude::*;
use bevy_cards::motion::PresentationClock;
use bevy_cards::{CardSession, CardSessionSpec, Director, TableCommand};

use crate::in_world::{war_beats, war_table, Shown};
use crate::tables::PLAYER_SEAT;
use crate::RouteTable;

/// The rules count ticks: this many in a second.
const TICKS: f32 = 60.0;

/// The game at the launcher's table.
#[derive(Resource)]
pub struct HouseWar {
    game: WarGame,
    shown: Shown,
    /// Ticks of the presentation's clock that the game has not had.
    owed: f32,
    tick: u64,
}

impl HouseWar {
    /// The player, as `character`, against the regulars of the first table
    /// where War is played.
    pub(crate) fn new(character: &str, seed: u64) -> Self {
        let tables = WarTables::load();
        let table = tables.0.first().expect("a table has War");
        Self { game: WarGame::outside_the_world(table, character, seed), shown: Shown::default(), owed: 0.0, tick: 0 }
    }

    /// Battles fought.
    pub fn battles(&self) -> u32 {
        self.game.war.battles()
    }

    pub(crate) fn table(&self, catalog: &ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog) -> CardSessionSpec {
        war_table(&self.game, &[PLAYER_SEAT], catalog)
    }
}

/// Play the game while its table is open.
pub(crate) fn run_the_house_game(
    mut commands: Commands,
    war: Option<ResMut<HouseWar>>,
    route: Res<RouteTable>,
    session: Option<Res<CardSession>>,
    clock: Res<PresentationClock>,
    mut director: ResMut<Director>,
    mut orders: MessageReader<TableCommand>,
) {
    let Some(mut war) = war else {
        orders.clear();
        return;
    };
    if route.game != Some(crate::CardGame::War) {
        commands.remove_resource::<HouseWar>();
        orders.clear();
        return;
    }
    let Some(session) = session else { return };
    let war = &mut *war;
    for order in orders.read() {
        match *order {
            TableCommand::TurnUp { seat } => war.game.turn_up(seat),
            TableCommand::Leave { .. } | TableCommand::Close => {
                commands.queue(bevy_cards::session::close_table);
                return;
            }
            _ => {}
        }
    }
    war.owed += clock.delta * TICKS;
    while war.owed >= 1.0 {
        war.owed -= 1.0;
        war.tick += 1;
        war.game.advance(war.tick);
        // Before the next battle clears the events of this one.
        director.queue.extend(war_beats(&war.game, &session, &mut war.shown, war.tick));
    }
}
