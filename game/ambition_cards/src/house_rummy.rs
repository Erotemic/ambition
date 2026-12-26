//! Rummy at the launcher's table: the player against the saloon's regulars.
//! The simulation runs a game of rummy in the world; here there is no world,
//! so this module has its clock and its presses, and shows it as
//! [`crate::in_world`] shows the other.

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use ambition_tables::rummy::{Rummy, RummyGame, RummyTables};
use bevy::prelude::*;
use bevy_cards::motion::PresentationClock;
use bevy_cards::{CardSession, CardSessionSpec, Director, TableCommand};

use crate::in_world::{rummy_ask, rummy_beats, rummy_table, Shown};
use crate::tables::PLAYER_SEAT;
use crate::RouteTable;

/// The rules count ticks: this many in a second.
const TICKS: f32 = 60.0;

/// The game at the launcher's table.
#[derive(Resource)]
pub struct HouseRummy {
    game: RummyGame,
    shown: Shown,
    /// Ticks of the presentation's clock that the game has not had.
    owed: f32,
    tick: u64,
}

impl HouseRummy {
    /// The player, as `character`, against the regulars of the first table
    /// where rummy is played.
    pub(crate) fn new(character: &str, seed: u64) -> Self {
        let tables = RummyTables::load();
        let table = tables.0.first().expect("a table has rummy");
        Self { game: RummyGame::outside_the_world(table, character, seed), shown: Shown::default(), owed: 0.0, tick: 0 }
    }

    pub fn game(&self) -> &Rummy {
        &self.game.rummy
    }

    pub(crate) fn table(&self, catalog: &CharacterCatalog) -> CardSessionSpec {
        rummy_table(&self.game, &[PLAYER_SEAT], catalog)
    }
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
    let Some(session) = session else { return };
    let rummy = &mut *rummy;
    for order in orders.read() {
        match *order {
            TableCommand::Hand { seat, play } => rummy.game.ask(seat, rummy_ask(play), rummy.tick),
            TableCommand::Leave { .. } | TableCommand::Close => {
                commands.queue(bevy_cards::session::close_table);
                return;
            }
            _ => {}
        }
    }
    rummy.owed += clock.delta * TICKS;
    while rummy.owed >= 1.0 {
        rummy.owed -= 1.0;
        rummy.tick += 1;
        rummy.game.advance(rummy.tick);
    }
    director.queue.extend(rummy_beats(&rummy.game, &session, &mut rummy.shown, &[PLAYER_SEAT], rummy.tick));
}
