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

pub mod in_world;
pub mod controls;
pub mod music;
pub mod puppets;
pub mod showcase;
pub mod skin;
pub mod sounds;
pub mod tables;

use bevy::prelude::*;
use bevy_poker::{PokerPlugin, PokerSession, PokerSessionFinished};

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
        app.world_mut()
            .get_resource_or_insert_with(ShellRouteCatalog::default)
            .register(ShellRouteSpec::new(showcase::SHOWCASE_ROUTE, showcase::SHOWCASE_EXPERIENCE));
        {
            let mut registry = app.world_mut().get_resource_or_insert_with(ShellExperienceRegistry::default);
            registry.register(
                ExperienceRegistration::new(POKER_EXPERIENCE, "Saloon Poker", POKER_ROUTE)
                    .with_description("Texas Hold'em at the saloon with Scout, Fia, Galwah and a card shark"),
            );
            registry.register(
                ExperienceRegistration::new(showcase::SHOWCASE_EXPERIENCE, "Saloon Poker: showcase", showcase::SHOWCASE_ROUTE)
                    .with_description("The poker table's characters and motions, played from a script"),
            );
        }
        app.init_resource::<showcase::Showcase>();
        app.init_resource::<RouteTable>();
        in_world::publish(app);
        // `AMBITION_POKER_STEP=0.0333`: each frame is that many seconds of the
        // table, whatever it took to draw; for recordings.
        if let Some(step) = std::env::var("AMBITION_POKER_STEP").ok().and_then(|s| s.trim().parse::<f32>().ok()) {
            app.world_mut().resource_mut::<bevy_poker::motion::PresentationClock>().fixed_step = Some(step);
        }
        music::declare(app);
        app.init_resource::<skin::PendingTable>();
        app.add_systems(Startup, skin::load_saloon_art);
        app.add_systems(Update, in_world::claim_input.in_set(ambition_platformer2d::input::InputSet::ResolveContext));
        app.add_systems(
            Update,
            (controls::route_the_seat, controls::name_the_controls)
                .chain()
                .after(ambition_platformer2d::input::InputSet::ResolveContext)
                .before(bevy_poker::PokerSystems::Input),
        );
        app.add_systems(
            Update,
            (
                (sit_down_on_arrival, skin::settle_saloon_art, skin::open_pending_table).chain(),
                leave_when_closed,
                tables::speak_reactions,
                in_world::hold_the_world,
                in_world::stand_up,
            )
                .before(bevy_poker::PokerSystems::Input),
        );
        app.add_systems(
            Update,
            (showcase::run_showcase, showcase::keep_dealing, sounds::play_cues, sounds::click_controls, music::follow_the_table)
                .chain()
                .after(bevy_poker::PokerSystems::Present)
                .before(bevy_poker::PokerSystems::Draw),
        );
    }
}

/// The table the route has open, by the route activation that opened it.
#[derive(Resource, Default)]
struct RouteTable {
    activation: Option<u64>,
}

/// The active route, if it is one of the poker routes: its activation, and
/// whether it is the showcase.
pub(crate) fn active_poker_activation(router: &ShellRouter) -> Option<(u64, bool)> {
    router
        .active
        .as_ref()
        .filter(|active| [POKER_ROUTE, showcase::SHOWCASE_ROUTE].contains(&active.route_id.as_str()))
        .map(|active| (active.activation_id.0, active.route_id.as_str() == showcase::SHOWCASE_ROUTE))
}

/// Arriving at a route opens its table: the demonstration table, or the
/// showcase.
fn sit_down_on_arrival(
    router: Option<Res<ShellRouter>>,
    session: Option<Res<PokerSession>>,
    mut opened: ResMut<RouteTable>,
    mut showcase: ResMut<showcase::Showcase>,
    mut pending: ResMut<skin::PendingTable>,
    catalog: Res<ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog>,
) {
    let Some((activation, is_showcase)) = router.as_deref().and_then(active_poker_activation) else {
        return;
    };
    if session.is_some() || opened.activation == Some(activation) {
        return;
    }
    opened.activation = Some(activation);
    *showcase = showcase::Showcase { active: is_showcase, ..default() };
    let spec = if is_showcase {
        showcase::showcase_table(&catalog)
    } else {
        tables::demo_table(tables::session_seed(), tables::avatar(&catalog), &catalog)
    };
    pending.0 = Some(spec);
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
