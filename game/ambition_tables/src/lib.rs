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

pub mod band;
pub mod claim;
pub mod ending;
pub mod poker;
pub mod war;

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
            .rollback_resource_clone_checksum::<poker::PokerGames>(
                OWNER,
                "tables.poker_games",
                "each open table: its cards, chips, players, pace and pending arrivals",
                poker::PokerGames::checksum,
            )
            .rollback_resource_clone_checksum::<war::WarGames>(
                OWNER,
                "tables.war_games",
                "each open game of War: the piles, the players and the pace",
                war::WarGames::checksum,
            )
            .rollback_resource_clone_checksum::<band::BandSongs>(
                OWNER,
                "tables.band_songs",
                "the song on each stage where a player sits in: its clock and each player's run",
                band::BandSongs::checksum,
            );
    }

    fn session<S: SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<poker::PokerGames>().reset_with_each_session::<war::WarGames>().reset_with_each_session::<band::BandSongs>();
    }
}

pub struct TablesPlugin;

impl Plugin for TablesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<poker::PokerGames>()
            .init_resource::<war::WarGames>()
            .init_resource::<band::BandSongs>()
            .init_resource::<ambition_platformer2d::characters::control::SeatActivityPresses>()
            .insert_resource(poker::PokerTables::load())
            .insert_resource(war::WarTables::load());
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
                .in_set(Platformer2dSimulationPhase::FeatureInteraction),
        );
        app.add_systems(
            sim,
            (
                claim::end_disturbed_claims.run_if(any_with_component::<claim::AtActivity>).in_set(ActivitySet::EndClaims),
                (
                    poker::play.run_if(|games: Res<poker::PokerGames>| !games.0.is_empty()),
                    war::play.run_if(|games: Res<war::WarGames>| !games.0.is_empty()),
                    band::play.run_if(|songs: Res<band::BandSongs>| !songs.0.is_empty()),
                    band::join.run_if(any_with_component::<ambition_platformer2d::actors::body::performance::SittingIn>),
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
    }
}
