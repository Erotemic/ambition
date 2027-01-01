//! Ambition's card games, on the tables of `bevy_cards`.
//!
//! The launcher lists "Cards", which opens the [`CARDS_ROUTE`] route. The
//! player chooses a game there ([`GameChoice`]) and sits down: Hold'em at the
//! saloon ([`tables::demo_table`]), War at the inn ([`house_war`]), or
//! rummy ([`house_rummy`]). A
//! closed table goes back to the choice. Set `AMBITION_BOOT_ROUTE=card_table`
//! to start at the choice, and `AMBITION_CARD_GAME=war` with it to start at a
//! game.
//!
//! The table's look is the saloon skin ([`skin`]), its seats are the
//! characters of [`tables`], and their reactions are lines from the same
//! place.

mod launcher;
pub mod controls;
mod floor_cards;
pub mod house_rummy;
pub mod house_war;
pub mod in_world;
pub mod music;
mod pause;
pub mod puppets;
mod rules;
pub mod showcase;
pub mod skin;
pub mod sounds;
pub mod tables;

use bevy::prelude::*;
pub use bevy_cards::{CardSession, HandPlay, TableCommand, TableGame, TableViewer};
use bevy_cards::{CardTablePlugin, CardSessionFinished};

use ambition_platformer2d::characters::actor::character_catalog::CharacterCatalog;
use ambition_platformer2d::game_shell::{
    ExperienceRegistration, ShellCommand, ShellExperienceRegistry, ShellRouteCatalog, ShellRouteSpec, ShellRouter,
};

pub use launcher::GameChoice;

/// A card game that the launcher offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardGame {
    Poker,
    War,
    Rummy,
}

impl CardGame {
    pub const ALL: [Self; 3] = [Self::Poker, Self::War, Self::Rummy];

    /// The name that `AMBITION_CARD_GAME` takes.
    pub fn key(self) -> &'static str {
        match self {
            Self::Poker => "poker",
            Self::War => "war",
            Self::Rummy => "rummy",
        }
    }

    /// The cards on its tile.
    fn fan(self) -> &'static str {
        match self {
            Self::Poker => "Ts Js Qs Ks As",
            Self::War => "Kh Ks",
            Self::Rummy => "7h 8h 9h",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|game| game.key().eq_ignore_ascii_case(key.trim()))
    }

    /// The game that the environment names.
    pub(crate) fn asked_for() -> Option<Self> {
        let key = std::env::var("AMBITION_CARD_GAME").ok().filter(|key| !key.trim().is_empty())?;
        let game = Self::from_key(&key);
        if game.is_none() {
            warn!("cards: AMBITION_CARD_GAME={key} is none of {:?}", Self::ALL.map(Self::key));
        }
        game
    }
}

/// The launcher route: the choice of a game, and its table.
pub const CARDS_ROUTE: &str = "card_table";
/// The experience that owns it.
pub const CARDS_EXPERIENCE: &str = "card_games";

pub struct AmbitionCardsPlugin;

impl Plugin for AmbitionCardsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .get_resource_or_insert_with(ShellRouteCatalog::default)
            .register(ShellRouteSpec::new(CARDS_ROUTE, CARDS_EXPERIENCE));
        app.world_mut()
            .get_resource_or_insert_with(ShellRouteCatalog::default)
            .register(ShellRouteSpec::new(showcase::SHOWCASE_ROUTE, showcase::SHOWCASE_EXPERIENCE));
        {
            let mut registry = app.world_mut().get_resource_or_insert_with(ShellExperienceRegistry::default);
            registry.register(
                ExperienceRegistration::new(CARDS_EXPERIENCE, "Cards", CARDS_ROUTE)
                    .with_description("Texas Hold'em and rummy at the saloon, or War at the inn"),
            );
            registry.register(
                ExperienceRegistration::new(showcase::SHOWCASE_EXPERIENCE, "Saloon Poker: showcase", showcase::SHOWCASE_ROUTE)
                    .with_description("The poker table's characters and motions, played from a script")
                    .unlisted(),
            );
        }
        {
            // The table has its own bindings (`controls`), also in Ambition's world.
            use ambition_platformer2d::input::{DeclareGameControls as _, GameControls};
            for experience in [CARDS_EXPERIENCE, showcase::SHOWCASE_EXPERIENCE] {
                app.declare_game_controls(experience, GameControls::speaking([]));
            }
        }
        app.init_resource::<showcase::Showcase>();
        app.init_resource::<RouteTable>();
        app.init_resource::<TableActivation>();
        app.init_resource::<in_world::WatchedTable>();
        music::declare(app);
        app.add_systems(Update, (floor_cards::draw_the_floor_cards, floor_cards::count_the_floor_cards));
        app.init_resource::<skin::PendingTable>();
        let mut a_player_has_a_place = bevy_system_sleep::any::<With<ambition_tables::claim::AtActivity>>();
        let in_use = move |world: &World| a_table_is_wanted(world) || a_player_has_a_place(world);
        bevy_system_sleep::sleep_until(app, &[], in_use, build_the_tables);
    }
}

/// Whether a table is open or on its way, or its art is still here.
fn a_table_is_wanted(world: &World) -> bool {
    world.get_resource::<ShellRouter>().and_then(active_card_route).is_some()
        || world.contains_resource::<CardSession>()
        || world.contains_resource::<skin::SaloonArt>()
        || world.contains_resource::<GameChoice>()
        || world.resource::<skin::PendingTable>().0.is_some()
        || world.resource::<TableActivation>().0.is_some()
        || world.resource::<RouteTable>().activation.is_some()
        || world.resource::<in_world::WatchedTable>().is_open()
}

fn build_the_tables(app: &mut App) {
    if !app.is_plugin_added::<CardTablePlugin>() {
        app.add_plugins(CardTablePlugin);
    }
    // `AMBITION_CARDS_STEP=0.0333`: each frame is that many seconds of the
    // table, whatever it took to draw; for recordings.
    if let Some(step) = std::env::var("AMBITION_CARDS_STEP").ok().and_then(|s| s.trim().parse::<f32>().ok()) {
        app.world_mut().resource_mut::<bevy_cards::motion::PresentationClock>().fixed_step = Some(step);
    }
    app.add_systems(PreUpdate, controls::fit_to_safe_area);
    app.add_systems(Update, controls::claim_the_route.in_set(ambition_platformer2d::input::InputSet::ResolveContext));
    app.add_systems(
        Update,
        (controls::route_the_seats, controls::name_the_controls)
            .chain()
            .after(ambition_platformer2d::input::InputSet::ResolveContext)
            .before(bevy_cards::TableSystems::Input),
    );
    // Before each reader of menu input: what the rules take, the pause menu
    // does not see.
    app.add_systems(
        Update,
        (pause::publish_the_rows, pause::take_the_rows, pause::open_the_menu, pause::read_the_rules)
            .chain()
            .after(controls::route_the_seats)
            .after(ambition_platformer2d::input::InputSet::Route)
            .before(ambition_platformer2d::input::InputSet::Consume)
            .before(ambition_platformer2d::input::MenuNavConsume)
            .before(bevy_cards::TableSystems::Input),
    );
    app.add_systems(
        Update,
        (
            (
                close_with_the_route,
                arrive,
                launcher::choose,
                open_the_game,
                launcher::show_the_choice,
                in_world::watch_the_table,
                skin::load_saloon_art,
                skin::settle_saloon_art,
                skin::open_pending_table,
                note_the_table_activation,
                skin::release_saloon_art,
            )
                .chain(),
            leave_when_closed.before(arrive),
            tables::speak_reactions,
            tables::remark_on_a_peek,
        )
            .before(bevy_cards::TableSystems::Input),
    );
    app.add_systems(Update, (in_world::press_at_the_table, house_war::run_the_house_game, house_rummy::run_the_house_game).after(bevy_cards::TableSystems::Input).before(bevy_cards::TableSystems::Present));
    app.add_systems(
        Update,
        (showcase::run_showcase, showcase::keep_dealing, sounds::play_cues, sounds::click_controls, music::follow_the_table)
            .chain()
            .after(bevy_cards::TableSystems::Present)
            .before(bevy_cards::TableSystems::Draw),
    );
}

/// What the route has open, by the route activation that opened it.
#[derive(Resource, Default)]
pub(crate) struct RouteTable {
    activation: Option<u64>,
    /// The game at its table.
    pub(crate) game: Option<CardGame>,
}

/// The active route, if it is one of the card routes: its activation, and
/// whether it is the showcase.
pub(crate) fn active_card_route(router: &ShellRouter) -> Option<(u64, bool)> {
    router
        .active
        .as_ref()
        .filter(|active| [CARDS_ROUTE, showcase::SHOWCASE_ROUTE].contains(&active.route_id.as_str()))
        .map(|active| (active.activation_id.0, active.route_id.as_str() == showcase::SHOWCASE_ROUTE))
}

/// Arriving at a route opens the choice of a game, or the showcase's table.
/// The choice ends with its route.
fn arrive(
    mut commands: Commands,
    router: Option<Res<ShellRouter>>,
    session: Option<Res<CardSession>>,
    mut route: ResMut<RouteTable>,
    mut showcase: ResMut<showcase::Showcase>,
    mut pending: ResMut<skin::PendingTable>,
    catalog: Res<CharacterCatalog>,
) {
    let current = router.as_deref().and_then(active_card_route);
    if route.activation.is_some() && route.activation != current.map(|(activation, _)| activation) {
        *route = RouteTable::default();
        commands.remove_resource::<GameChoice>();
    }
    let Some((activation, is_showcase)) = current else { return };
    if session.is_some() || route.activation == Some(activation) {
        return;
    }
    route.activation = Some(activation);
    *showcase = showcase::Showcase { active: is_showcase, ..default() };
    if is_showcase {
        *pending = skin::PendingTable(Some(showcase::showcase_table(&catalog)), skin::Room::Saloon);
    } else {
        let taken = CardGame::asked_for();
        let mut choice = GameChoice::at(taken);
        choice.taken = taken;
        commands.insert_resource(choice);
    }
}

/// Open the table of the game that the player took. The choice stays on the
/// screen until the table is there.
fn open_the_game(
    mut commands: Commands,
    choice: Option<Res<GameChoice>>,
    session: Option<Res<CardSession>>,
    mut route: ResMut<RouteTable>,
    mut pending: ResMut<skin::PendingTable>,
    catalog: Res<CharacterCatalog>,
) {
    let Some(game) = choice.and_then(|choice| choice.taken) else { return };
    if session.is_some() {
        commands.remove_resource::<GameChoice>();
        return;
    }
    if route.game.is_some() {
        return;
    }
    route.game = Some(game);
    let (avatar, seed) = (tables::avatar(&catalog), tables::session_seed());
    *pending = match game {
        CardGame::Poker => skin::PendingTable(Some(tables::demo_table(seed, avatar, &catalog)), skin::Room::Saloon),
        CardGame::War => {
            let war = house_war::HouseWar::new(avatar.id, seed);
            let table = war.table(&catalog);
            commands.insert_resource(war);
            skin::PendingTable(Some(table), skin::Room::Inn)
        }
        CardGame::Rummy => {
            let rummy = house_rummy::HouseRummy::new(avatar.id, seed);
            let table = rummy.table(&catalog);
            commands.insert_resource(rummy);
            skin::PendingTable(Some(table), skin::Room::Saloon)
        }
    };
}

/// A closed table goes back to the choice, and the showcase's goes home. Only
/// the table of the route now active: a table closed because its route ended
/// goes nowhere.
fn leave_when_closed(
    mut commands: Commands,
    router: Option<Res<ShellRouter>>,
    mut route: ResMut<RouteTable>,
    mut finished: MessageReader<CardSessionFinished>,
    mut shell: MessageWriter<ShellCommand>,
) {
    let current = router.as_deref().and_then(active_card_route);
    for _ in finished.read() {
        match current {
            Some((activation, showcase)) if route.activation == Some(activation) => {
                if showcase {
                    shell.write(ShellCommand::QuitToHome);
                } else {
                    commands.insert_resource(GameChoice::at(route.game.take()));
                }
            }
            _ => {}
        }
    }
}

/// The route activation a table belongs to: the card route that opened it,
/// or the game route in which a story sat the player down.
#[derive(Resource, Default)]
struct TableActivation(Option<u64>);

/// Note the activation a table opens in; forget it when the table closes.
fn note_the_table_activation(
    router: Option<Res<ShellRouter>>,
    session: Option<Res<CardSession>>,
    pending: Res<skin::PendingTable>,
    mut owner: ResMut<TableActivation>,
) {
    if session.is_none() && pending.0.is_none() {
        owner.0 = None;
    } else if owner.0.is_none() {
        owner.0 = router.as_deref().and_then(|router| router.active.as_ref()).map(|active| active.activation_id.0);
    }
}

/// A table ends with its route activation. Going home, or to another game,
/// closes it, so that nothing of it stays drawn over the next route.
fn close_with_the_route(world: &mut World) {
    let Some(owner) = world.resource::<TableActivation>().0 else { return };
    let current = world.get_resource::<ShellRouter>().and_then(|router| router.active.as_ref()).map(|active| active.activation_id.0);
    if current == Some(owner) {
        return;
    }
    world.resource_mut::<TableActivation>().0 = None;
    world.resource_mut::<skin::PendingTable>().0 = None;
    world.resource_mut::<showcase::Showcase>().active = false;
    // The world the table was in has ended, and its claims with it.
    *world.resource_mut::<in_world::WatchedTable>() = default();
    bevy_cards::session::close_table(world);
}
