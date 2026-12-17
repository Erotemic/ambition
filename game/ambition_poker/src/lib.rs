//! Ambition's poker: the saloon table on `bevy_poker`.
//!
//! The launcher lists "Saloon Poker", which opens the [`POKER_ROUTE`] route.
//! Arriving there sits the player down at the demonstration table
//! ([`tables::demo_table`]); closing the table goes back to the launcher. Set
//! `AMBITION_BOOT_ROUTE=poker_table` to start at the table.
//!
//! The table's look is the saloon skin ([`skin`]), its seats are the
//! characters of [`tables`], and their reactions are lines from the same
//! place.

pub mod skin;
pub mod tables;

use bevy::prelude::*;
use bevy_poker::{PokerPlugin, PokerSession, PokerSessionFinished, StartPokerSession};

use ambition_platformer2d::game_shell::{
    ExperienceRegistration, ShellCommand, ShellExperienceRegistry, ShellRouteCatalog, ShellRouteSpec, ShellRouter,
};

/// The launcher route of the demonstration table.
pub const POKER_ROUTE: &str = "poker_table";
/// The experience that owns it.
pub const POKER_EXPERIENCE: &str = "saloon_poker";

pub struct AmbitionPokerPlugin;

impl Plugin for AmbitionPokerPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<PokerPlugin>() {
            app.add_plugins(PokerPlugin);
        }
        app.world_mut()
            .get_resource_or_insert_with(ShellRouteCatalog::default)
            .register(ShellRouteSpec::new(POKER_ROUTE, POKER_EXPERIENCE));
        app.world_mut().get_resource_or_insert_with(ShellExperienceRegistry::default).register(
            ExperienceRegistration::new(POKER_EXPERIENCE, "Saloon Poker", POKER_ROUTE)
                .with_description("Texas Hold'em at the saloon with Scout, Fia, Galwah and a card shark"),
        );
        app.init_resource::<RouteTable>();
        app.add_systems(Startup, skin::install_skin);
        app.add_systems(
            Update,
            (sit_down_on_arrival, leave_when_closed, tables::speak_reactions).before(bevy_poker::PokerSystems::Input),
        );
    }
}

/// The table the route has open, by the route activation that opened it.
#[derive(Resource, Default)]
struct RouteTable {
    activation: Option<u64>,
}

fn active_poker_activation(router: &ShellRouter) -> Option<u64> {
    router
        .active
        .as_ref()
        .filter(|active| active.route_id.as_str() == POKER_ROUTE)
        .map(|active| active.activation_id.0)
}

/// Arriving at the route opens the demonstration table.
fn sit_down_on_arrival(
    router: Option<Res<ShellRouter>>,
    session: Option<Res<PokerSession>>,
    mut opened: ResMut<RouteTable>,
    mut start: MessageWriter<StartPokerSession>,
) {
    let Some(activation) = router.as_deref().and_then(active_poker_activation) else {
        return;
    };
    if session.is_some() || opened.activation == Some(activation) {
        return;
    }
    opened.activation = Some(activation);
    start.write(StartPokerSession(tables::demo_table(tables::session_seed())));
}

/// Closing the route's table goes home.
fn leave_when_closed(
    router: Option<Res<ShellRouter>>,
    mut finished: MessageReader<PokerSessionFinished>,
    mut shell: MessageWriter<ShellCommand>,
) {
    let on_route = router.as_deref().and_then(active_poker_activation).is_some();
    for _ in finished.read() {
        if on_route {
            shell.write(ShellCommand::QuitToHome);
        }
    }
}
