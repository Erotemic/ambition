//! What a body sits down to: card tables and stages, as simulation state.
//!
//! An activity is a claim on one seat ([`claim::AtActivity`]), never a game
//! mode. The world goes on around the body, which can be hurt, and a hit that
//! moves it ends the claim. The seat's owner (a table here) sees the claim go
//! and settles.
//!
//! A choice at a table is input. It rides the seat's `ControlFrame`
//! (`ActivityPress`), so a replay and a peer receive it as they receive a
//! jump, and the tables here are ordinary rollback state. The drawing crates
//! read the tables and press; they decide nothing.
//!
//! The games of a room are components of that room's root
//! (`RoomInstanceRoot`). A hosted world replays one room alone, and its games
//! then go back and run again with it, while those of the other rooms stay as
//! they are. A room that ends takes its games with it.

pub mod band;
pub mod claim;
pub mod ending;
pub mod fifty_two;
#[cfg(feature = "hosted_world")]
pub mod hosted;
pub mod poker;
pub mod rummy;
pub mod war;

use ambition_platformer2d::platformer::lifecycle::RoomInstanceRoot;
use ambition_platformer2d::platformer::schedule::{GameplayGated, Platformer2dSimulationPhase, SimScheduleExt as _};
use ambition_platformer2d::engine_core::snapshot::{DomainDeclaration, RollbackRegistrar, SessionRegistrar};
use bevy::prelude::*;

/// The order of a tick: claims that ended go first, then each table plays.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActivitySet {
    EndClaims,
    Play,
}

const OWNER: &str = "ambition_tables";

pub struct TablesDomain;

impl DomainDeclaration for TablesDomain {
    fn rollback_rows<R: RollbackRegistrar>(registrar: &mut R) {
        registrar
            .rollback_component_clone_probed::<claim::AtActivity>(OWNER, "tables.at_activity", claim::AtActivity::probe)
            .rollback_component_clone_checksum::<poker::PokerGames>(
                OWNER,
                "tables.poker_games",
                "each open table: its cards, chips, players, pace and pending arrivals",
                poker::PokerGames::checksum,
            )
            .rollback_component_clone_checksum::<rummy::RummyGames>(
                OWNER,
                "tables.rummy_games",
                "each room's games of rummy in progress: the hands, the stock, the scores and who holds them",
                rummy::RummyGames::checksum,
            )
            .rollback_component_clone_checksum::<war::WarGames>(
                OWNER,
                "tables.war_games",
                "each open game of War: the piles, the players and the pace",
                war::WarGames::checksum,
            )
            .rollback_component_clone_checksum::<fifty_two::ScatteredDeck>(
                OWNER,
                "tables.scattered_deck",
                "the deck thrown about each room: where each card is that nobody has picked up",
                fifty_two::ScatteredDeck::checksum,
            )
            .rollback_component_clone_checksum::<band::BandSongs>(
                OWNER,
                "tables.band_songs",
                "the song on each stage where a player sits in: its clock and each player's run",
                band::BandSongs::checksum,
            );
    }

    // The room roots go with their session, and the games with them.
    fn session<S: SessionRegistrar>(_: &mut S) {}
}

pub struct TablesPlugin;

impl Plugin for TablesPlugin {
    fn build(&self, app: &mut App) {
        app.register_required_components::<RoomInstanceRoot, poker::PokerGames>();
        app.register_required_components::<RoomInstanceRoot, war::WarGames>();
        app.register_required_components::<RoomInstanceRoot, rummy::RummyGames>();
        app.register_required_components::<RoomInstanceRoot, band::BandSongs>();
        app.register_required_components::<RoomInstanceRoot, fifty_two::ScatteredDeck>();
        app.init_resource::<ambition_platformer2d::characters::control::SeatActivityPresses>()
            .insert_resource(poker::PokerTables::load())
            .insert_resource(war::WarTables::load())
            .insert_resource(rummy::RummyTables::load());
        let bands = band::Bands::load();
        app.insert_resource(bands.slots()).insert_resource(bands);
        ambition_platformer2d::engine::declare_domain_rows::<TablesDomain>(app);
        ambition_platformer2d::platformer::lifecycle::declare_session::<TablesDomain>(app);
        let sim = app.sim_schedule();
        app.configure_sets(
            sim,
            // After combat, so a hit of this tick ends the claim in this tick.
            (ActivitySet::EndClaims, ActivitySet::Play)
                .chain()
                .in_set(GameplayGated)
                .in_set(Platformer2dSimulationPhase::FeatureInteraction)
                // A guest of a hosted world gets the tables from its host.
                .run_if(not(claim::decided_elsewhere)),
        );
        app.add_systems(
            sim,
            (
                claim::end_disturbed_claims.run_if(any_with_component::<claim::AtActivity>).in_set(ActivitySet::EndClaims),
                (
                    poker::play.run_if(|games: Query<&poker::PokerGames>| games.iter().any(|games| !games.0.is_empty())),
                    war::play.run_if(|games: Query<&war::WarGames>| games.iter().any(|games| !games.0.is_empty())),
                    rummy::play.run_if(|games: Query<&rummy::RummyGames>| games.iter().any(|games| !games.0.is_empty())),
                    fifty_two::play.run_if(|decks: Query<&fifty_two::ScatteredDeck>| decks.iter().any(|deck| deck.0.is_some())),
                    band::play.run_if(|songs: Query<&band::BandSongs>| songs.iter().any(|songs| !songs.0.is_empty())),
                    band::join.run_if(any_with_component::<ambition_platformer2d::lives::performance::SittingIn>),
                )
                    .chain()
                    .in_set(ActivitySet::Play),
            ),
        );
        app.add_systems(
            Update,
            claim::claim_input
                .run_if(claim::someone_is_or_was_seated)
                .in_set(ambition_platformer2d::input::InputSet::ResolveContext),
        );
        poker::publish(app);
        war::publish(app);
        rummy::publish(app);
        fifty_two::publish(app);
    }
}
