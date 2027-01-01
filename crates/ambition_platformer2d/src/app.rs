//! High-level platformer application composition.
//!
//! Consumers state policy; this module owns engine installation order. In
//! particular, asset sources precede `AssetPlugin`, engine state precedes engine
//! plugins, engine plugins precede host/shell plugins, and platformer assets are
//! prepared after content registration but before presentation.
//!
//! [`PlatformerApp::try_build`] refuses missing or unserved initial routes. Manual
//! stepping pins frame dt to the configured simulation tick. This module sequences
//! composition only; gameplay behavior remains in the domain crates.
//!
//! ```ignore
//! use crate::app::prelude::*;
//!
//! PlatformerApp::windowed("My Game")
//!     .mount(MyModule::default())
//!     .run();
//! ```

use bevy::app::Plugins;
use bevy::prelude::*;

use crate::game::GameDescription;
use crate::world::rooms::{RoomLink, RoomMetadata, RoomSet, RoomSpec};

/// The supported engine profiles: named sets of capabilities a game leaves
/// out. Here, beside [`PlatformerApp::profile`] that takes one, so a game
/// names a profile through the composition surface.
#[cfg(feature = "perf_probe")]
pub use ambition_dev_tools::perf_probe::CountingAlloc;
pub use ambition_platformer2d_runtime::profile;
pub use ambition_platformer2d_provider::{AuthoredCatalogFragments, PlatformerExperienceAuthoring};
pub use ambition_asset_manager::content_library::ContentLibraries;
pub use ambition_platformer2d_shared_tangle::{
    app_finalization::finalize, capability::{Capability, UsedCapabilities},
};

/// Curated imports for a game's `main`.
///
/// This domain prelude avoids exposing the broader implementation topology of
/// `crate::prelude`.
pub mod prelude {
    pub use super::{
        host_status, AssetSource, CompositionError, Display, GameDefaults, GameModule, HostStatus, ModuleDraft,
        ModuleManifest, Part, PlatformerApp, SessionMode, StartAt, EMPTY_CHARACTER_ROSTER_RON,
        MINIMAL_CHARACTER_ROSTER_RON,
    };
    pub use bevy::prelude::App;

    /// The room types this module's own signatures demand.
    ///
    /// A prelude that omits the types its own signatures require is a prelude
    /// that sends its reader into `crates/`.
    pub use crate::game::{GameDescription, GameStart};
    pub use ambition_sprite_sheet::grid::GridSheet;
    pub use crate::world::rooms::{RoomLink, RoomMetadata, RoomSpec};
}

/// Did my game actually start?
///
/// The one question a consumer could not ask. Every consumer would have invented that same smoke
/// test, badly.
///
/// [`HostStatus::Running`] deliberately carries `prepared`, because "a route is
/// active" and "a session was prepared for it" are different facts and the gap
/// between them is exactly the empty host: an earlier draft of the fixture's
/// headless binary "ran" 120 ticks of a host that had activated nothing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HostStatus {
    /// No shell router exists. The engine was never installed into this `App`.
    NotComposed,
    /// Composed, but the router has not initialized yet — usually means no
    /// `update()` has run.
    Initializing,
    /// A route is being prepared. Normal for a few frames after boot; a host
    /// stuck here is a preparation that never completed.
    Activating { route: String },
    /// Why routing refused this host.
    ///
    /// Stored explicitly so headless and no-log consumers can diagnose failed activation.
    Refused { reasons: Vec<String> },
    /// A route is live.
    ///
    ///  `prepared == false` is the quiet failure: the router is pointing at a
    /// route and no prepared session sits behind it, so the world is empty and
    /// nothing says why.
    Running {
        route: String,
        experience: String,
        prepared: bool,
    },
}

impl HostStatus {
    /// Live AND backed by a prepared session — the state a consumer means when
    /// it asks "did it start?".
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running { prepared: true, .. })
    }

    /// Routing refused this host. A poll loop should STOP rather than spin.
    ///
    /// The distinction `Activating` could not make. Spinning 600 ticks on a
    /// decision the engine reached on tick 3 is not patience, it is a consumer
    /// with no way to know.
    pub fn is_refused(&self) -> bool {
        matches!(self, Self::Refused { .. })
    }

    /// Why routing refused, if it did.
    pub fn refusal(&self) -> &[String] {
        match self {
            Self::Refused { reasons } => reasons,
            _ => &[],
        }
    }

    /// The active route, if any.
    pub fn route(&self) -> Option<&str> {
        match self {
            Self::Activating { route } | Self::Running { route, .. } => Some(route),
            _ => None,
        }
    }
}

/// Read [`HostStatus`] off a composed `App`.
///
/// A read-model over what the shell already holds — it computes nothing and
/// stores nothing, so it cannot disagree with the router about what is running.
pub fn host_status(app: &App) -> HostStatus {
    let Some(router) = app.world().get_resource::<crate::game_shell::ShellRouter>() else {
        return HostStatus::NotComposed;
    };
    if let Some(active) = router.active.as_ref() {
        return HostStatus::Running {
            route: active.route_id.as_str().to_string(),
            experience: active.experience_id.as_str().to_string(),
            prepared: active.prepared_session.is_some(),
        };
    }
    if let Some(failures) = app
        .world()
        .get_resource::<crate::game_shell::ShellFailureLog>()
    {
        if !failures.is_empty() {
            return HostStatus::Refused {
                reasons: failures.reasons().to_vec(),
            };
        }
    }
    if let Some(pending) = router.pending.as_ref() {
        return HostStatus::Activating {
            route: pending.route_id.as_str().to_string(),
        };
    }
    HostStatus::Initializing
}

/// A named asset tree the game owns.
///
/// Carried as data rather than applied as a call, because the moment it
/// must be applied is a moment only the engine knows (rule 1) — and because a
/// declaration can be CHECKED in the one composition shape where the engine
/// cannot apply it. See [`PlatformerApp::install_into`].
#[derive(Clone, Debug)]
pub struct AssetSource {
    name: String,
    //  read by the native installer, which builds a layered filesystem reader
    // from it. A browser build declares the same source and reads it over HTTP
    // from the page origin, so it never consults the root — but the DECLARATION
    // must still carry it, which is the whole point of checking declarations in
    // a composition shape the engine cannot apply.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    root: String,
}

impl AssetSource {
    /// `name` is the URL scheme (`game://…`); `root` is the game's asset
    /// directory.
    ///
    /// The source reads this directory and the content libraries that the game
    /// imports. There is no fallback to the engine's art.
    pub fn at(name: impl Into<String>, root: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            root: root.into(),
        }
    }
}

/// How the simulation is clocked.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SessionMode {
    #[default]
    FixedStep,
}

/// What a module needs the engine to know before the Bevy foundation
/// builds.
///
/// Separate from [`ModuleDraft`] because it is needed EARLIER, not because two
/// types are tidier. Asset sources must be registered before `AssetPlugin`;
/// routes and capabilities must not. Folding them into one method would put the
/// asset source behind the same barrier as the content and reintroduce rule 1
/// from the inside.
#[derive(Clone, Debug)]
pub struct ModuleManifest {
    id: String,
    asset_sources: Vec<AssetSource>,
}

impl ModuleManifest {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            asset_sources: Vec::new(),
        }
    }

    pub fn asset_source(mut self, source: AssetSource) -> Self {
        self.asset_sources.push(source);
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }
}

/// One declared capability, as the closure that installs it.
///
/// ADR 0032 decision 2: *capability is code, and code is declared, then lowered
/// by the engine.* You cannot serialise a Bevy system into a document, so the
/// declaration is a deferred install and the engine chooses when to run it.
///
/// A closure rather than `Box<dyn Plugin>` because `Plugin::build` takes
/// `&self` and cannot move a boxed plugin out of a collection it borrows.
///
/// `FnOnce`, drained through a `Mutex` by [`DeclaredCapabilities`]. A bound that excludes the API's
/// own types is the API being wrong, not the caller.
type CapabilityInstaller = Box<dyn FnOnce(&mut App) + Send + 'static>;

/// What a game says about its keys and buttons.
#[cfg(feature = "input")]
enum Controls {
    Bindings(ambition_input::BindingDefaults),
    /// The game makes its own input.
    DeclaredNone,
}

/// What a game gets when it says nothing: the standard keys, and the parts of a
/// window that each game wants. A module of defaults states one
/// ([`ModuleDraft::defaults`]), and what the game states itself wins.
#[derive(Default)]
pub struct GameDefaults {
    #[cfg(feature = "input")]
    controls: Option<ambition_input::BindingDefaults>,
    audio: crate::audio::catalog::AudioDefaults,
    hud: Option<crate::platformer::gameplay_presentation::HudDeclaration>,
    library: Option<crate::libraries::DefaultLibrary>,
    room_theme: Option<String>,
    character_sheet: Option<String>,
    windowed: Vec<CapabilityInstaller>,
}

impl GameDefaults {
    #[cfg(feature = "input")]
    pub fn controls(mut self, controls: ambition_input::BindingDefaults) -> Self {
        self.controls = Some(controls);
        self
    }

    /// Cues for each one that the game neither states nor keeps silent.
    pub fn sounds(mut self, sounds: crate::audio::spec::SfxRegistry) -> Self {
        self.audio.sfx = Some(sounds);
        self
    }

    /// Music for a game that states none.
    pub fn music(mut self, music: crate::audio::spec::MusicRegistry) -> Self {
        self.audio.music = Some(music);
        self
    }

    /// The HUD of a game that declares none.
    pub fn hud(mut self, hud: crate::platformer::gameplay_presentation::HudDeclaration) -> Self {
        self.hud = Some(hud);
        self
    }

    /// A content library with the pictures that the other defaults name.
    pub fn library(mut self, library: crate::libraries::DefaultLibrary) -> Self {
        self.library = Some(library);
        self
    }

    /// The theme of a room that names no `parallax_theme`. A room with the
    /// theme `none` has flat shapes.
    pub fn room_theme(mut self, theme: impl Into<String>) -> Self {
        self.room_theme = Some(theme.into());
        self
    }

    /// The sheet of a character whose row names no `manifest`.
    pub fn character_sheet(mut self, manifest: impl Into<String>) -> Self {
        self.character_sheet = Some(manifest.into());
        self
    }

    /// Plugins for a windowed face. A headless composition installs none.
    pub fn windowed_plugins<M>(mut self, plugins: impl Plugins<M> + Send + 'static) -> Self {
        self.windowed.push(Box::new(move |app: &mut App| {
            app.add_plugins(plugins);
        }));
        self
    }
}

/// A part of the window that the engine draws, and that a game can leave out
/// ([`ModuleDraft::without`]) or draw itself ([`ModuleDraft::replace`]).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The title screen. It shows `game_shell::ShellLauncherState` (the cursor)
    /// over the rows of `game_shell::ShellExperienceRegistry`. The shell moves
    /// the cursor and starts the row also when a game draws it.
    Title,
    /// The pause menu. A game's own opens on its own key and sends
    /// `game_shell::ShellCommand`.
    Pause,
    /// The readouts over play. `sim_view::PlayerHudFacts` has the player's
    /// health and coins.
    Hud,
    /// The box that dialogue is read in. It shows `sim_view::DialogView`.
    Dialogue,
    /// The panels of `panels.ron`. They show `world::panels::PanelViews`, and
    /// a press is a `world::panels::PanelPress`.
    Panels,
}

/// A character roster with nothing in it.
///
/// A value obtainable only by brute-forcing diagnostics is a value the engine knows and would not
/// say.
pub const EMPTY_CHARACTER_ROSTER_RON: &str =
    "(brain_presets: {}, action_set_presets: {}, characters: {})";

/// A roster with ONE character — the case a game actually starts from.
///
///  Published because [`EMPTY_CHARACTER_ROSTER_RON`] solved the case nobody needs. It gave up
/// after four cycles and opened a fixture — which is the SDK's acceptance test failing by the
/// SDK's own remedy.
///
/// The enum-valued fields, since those are the ones no error message will tell
/// you:
///
/// * `tier` — `MainHall` for an ordinary character.
/// * `body_kind` — `Standard`.
/// * `composition` — `None` unless the body is assembled from parts.
/// * `move_style` — `Walk`.
/// * a brain preset value — `StandStill` for a character that does not act.
pub const MINIMAL_CHARACTER_ROSTER_RON: &str = r#"(
    brain_presets: { "still": StandStill },
    action_set_presets: {
        "walk_only": (
            move_style: Walk,
            melee: None,
            ranged: None,
            special: None,
        ),
    },
    characters: {
        "my_hero": (
            display_name: "My Hero",
            manifest: "my_hero_spritesheet.ron",
            tier: MainHall,
            body_kind: Standard,
            composition: None,
            default_brain: "still",
            default_action_set: "walk_only",
            tags: ["player"],
        ),
    },
)"#;

/// One experience declaration owned by one module. A composition may contain
/// multiple independent drafts before they are validated and published.
struct ExperienceDraft {
    /// Which module declared it, so a collision can name both sides.
    owner: String,
    id: String,
    launcher_route: Option<String>,
    gameplay_route: Option<String>,
    room: Option<RoomMetadata>,
    characters: Option<CharacterContent>,
    /// What the module says about this game. An experience without one is
    /// registered by a capability of the module.
    game: Option<GameDescription>,
    rooms: Vec<RoomSpec>,
    links: Vec<RoomLink>,
    sheets: ambition_sprite_sheet::grid::GridSheets,
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    worlds: Vec<crate::content::PackText>,
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    object_templates: Option<crate::content::PackText>,
    hud: Option<crate::platformer::gameplay_presentation::HudDeclaration>,
    declared_silence: bool,
    sounds: Option<crate::audio::spec::SfxRegistry>,
    music: Option<crate::audio::spec::MusicRegistry>,
}

#[cfg(all(feature = "script_modules", feature = "content_pack"))]
impl ModuleDraft {
    /// Check each script. One in a file joins the list of files that the engine
    /// loads and watches, and one in the program is installed with the capabilities.
    fn take_scripts(&mut self, app: &mut App, problems: &mut Vec<String>) {
        use crate::extension::{add_prepared_script, prepare_platformer_script, ExtensionModuleFiles, EXTENSION_MODULES_VAR};
        let mut files = Vec::new();
        for (owner, script) in std::mem::take(&mut self.scripts) {
            let prepared = script.text().and_then(|text| {
                prepare_platformer_script(script.file, &text, |id| Err(format!("the game has no library {id:?}")))
            });
            match prepared {
                Err(problem) => problems.push(format!("`{owner}`: {problem}")),
                Ok(_) if script.embedded.is_none() => files.push(std::path::PathBuf::from(script.file)),
                Ok(prepared) => self.capabilities.push(Box::new(move |app: &mut App| add_prepared_script(app, script.file, &prepared))),
            }
        }
        if files.is_empty() {
            return;
        }
        // The list takes the place of the variable, so it keeps what that names.
        let listed = app.world_mut().remove_resource::<ExtensionModuleFiles>().map(|list| list.0).unwrap_or_else(|| {
            std::env::var_os(EXTENSION_MODULES_VAR)
                .map(|list| std::env::split_paths(&list).filter(|path| !path.as_os_str().is_empty()).collect())
                .unwrap_or_default()
        });
        app.insert_resource(ExtensionModuleFiles(files.into_iter().chain(listed).collect()));
    }
}

/// What a module says about its cast.
///
/// An `Option<CharacterContent>` rather than a bare `Option<&str>` so that
/// "authored a roster", "authored none ON PURPOSE" and "said nothing" are three
/// distinguishable states. The third is the one that must fail.
enum CharacterContent {
    Ron(&'static str),
    DeclaredEmpty,
}
/// The inert accumulation a module writes into.
///
/// Nothing here is live when `define` returns. ADR 0032 decision 1: the
/// engine — which calls `define` — seals the draft, validates it, and only then
/// installs anything. That is what makes "is the declaration complete?" an
/// answerable question, and it is why this is not `&mut App`.
///
/// A content pack is declared here ([`Self::content_pack`]) and admitted when
/// the composition is built, against the schemas of what it installs.
#[derive(Default)]
pub struct ModuleDraft {
    motion: ambition_characters::actor::character_catalog::MotionDeclarations,
    /// Which module is currently being defined, so a conflict can name both
    /// sides rather than just reporting that one exists.
    defining: String,
    /// Every declared experience, in declaration order. The FIRST is the host's
    /// initial route — a host starts somewhere, and "the first one mounted"
    /// is a rule a consumer can predict without a second knob to set.
    experiences: Vec<ExperienceDraft>,
    /// Which experience subsequent calls apply to.
    current: Option<usize>,
    capabilities: Vec<CapabilityInstaller>,
    /// The keys that the game states, with the module that stated them.
    #[cfg(feature = "input")]
    controls: Option<(String, Controls)>,
    /// What the game gets where it states nothing, with the module of it.
    defaults: Option<(String, GameDefaults)>,
    conflicts: Vec<String>,
    /// The parts that the engine does not draw, with the module that said so.
    parts: Vec<(String, Part)>,
    /// The plugins that draw some of them.
    replacements: Vec<CapabilityInstaller>,
    /// Each content pack a module ships, with the module that declared it.
    #[cfg(feature = "content_pack")]
    content_packs: Vec<(String, &'static crate::content::EmbeddedPack)>,
    /// The schemas each content domain reads, with the module that mounted it.
    #[cfg(feature = "content_pack")]
    domain_schemas: Vec<(String, crate::content::SchemaRegistration)>,
    /// The scripts of the modules, with the module that stated each.
    #[cfg(all(feature = "script_modules", feature = "content_pack"))]
    scripts: Vec<(String, crate::content::PackText)>,
    /// What admission prepared from `content_packs`, read by each content
    /// domain's installer.
    #[cfg(feature = "content_pack")]
    admitted: std::sync::Arc<std::sync::OnceLock<Vec<crate::content::PreparedContentPack>>>,
}

impl ModuleDraft {
    /// Make this controller available to character rows and motion prediction.
    pub fn motion_kernel<K: ambition_platformer2d_core::movement::MotionKernel>(&mut self) {
        self.motion.register::<K>();
    }

    /// Add a script that declares itself (`fn declare()`): a rule, an enemy or
    /// a move in Rhai. A development build reads the file and loads an edit
    /// while the game runs. With the crate's `static_content` feature the text
    /// is in the program. A script that does not load refuses the composition.
    ///
    /// ```ignore
    /// module.script(ambition_platformer2d::content_text!("content/rules.rhai"));
    /// ```
    #[cfg(all(feature = "script_modules", feature = "content_pack"))]
    pub fn script(&mut self, script: crate::content::PackText) -> &mut Self {
        self.scripts.push((self.defining.clone(), script));
        self
    }

    /// Declare a content pack this module ships. The composition admits it
    /// when it is built, against the schemas of the capabilities it installs
    /// ([`PlatformerApp::profile`]), and refuses to build when it cannot.
    ///
    /// A pack beside a [`Self::game`] states its files for that game, with no
    /// other call: see [`crate::content::EmbeddedPack::state_for_game`].
    #[cfg(feature = "content_pack")]
    pub fn content_pack(&mut self, pack: &'static crate::content::EmbeddedPack) -> &mut Self {
        self.content_packs.push((self.defining.clone(), pack));
        self
    }

    /// Begin declaring an experience. Subsequent calls apply to it.
    ///
    /// A composition may declare several distinct experience ids; redeclaring an
    /// id is a conflict. Secondary experiences currently inherit primary asset
    /// policy for music catalogs, SFX bank publication, and startup room theme.
    /// TODO(experience-assets): virtualize those asset policies per experience.
    pub fn experience(&mut self, id: impl Into<String>) -> &mut Self {
        let id = id.into();
        let owner = self.defining.clone();
        if let Some(existing) = self.experiences.iter().find(|e| e.id == id) {
            self.conflicts.push(format!(
                "two modules declare the experience `{id}`: `{}` and `{owner}`. \
                 Experiences are keyed by id, so two modules may coexist only \
                 with distinct ids.",
                existing.owner
            ));
            return self;
        }
        self.experiences.push(ExperienceDraft {
            owner,
            id,
            launcher_route: None,
            gameplay_route: None,
            room: None,
            characters: None,
            game: None,
            rooms: Vec::new(),
            links: Vec::new(),
            sheets: Default::default(),
            #[cfg(all(feature = "ldtk", feature = "content_pack"))]
            worlds: Vec::new(),
            #[cfg(all(feature = "ldtk", feature = "content_pack"))]
            object_templates: None,
            hud: None,
            declared_silence: false,
            sounds: None,
            music: None,
        });
        self.current = Some(self.experiences.len() - 1);
        self
    }

    /// Where the host starts, and what `QuitToHome` resolves to.
    pub fn launcher_route(&mut self, route: impl Into<String>) -> &mut Self {
        let route = route.into();
        self.on_current("launcher route", move |e| {
            e.launcher_route = Some(route);
        })
    }

    /// The route this experience registers for its session. Required — rule 7.
    pub fn gameplay_route(&mut self, route: impl Into<String>) -> &mut Self {
        let route = route.into();
        self.on_current("gameplay route", move |e| {
            e.gameplay_route = Some(route);
        })
    }

    /// Declare this experience's character roster, as catalog RON.
    pub fn characters(&mut self, catalog_ron: &'static str) -> &mut Self {
        self.on_current("characters", move |e| {
            e.characters = Some(CharacterContent::Ron(catalog_ron));
        })
    }

    /// Declare, explicitly, that this experience authors no characters.
    ///
    ///  Instead of a silent default. `PlatformerAssetsPlugin` refuses to
    /// substitute an empty catalog — *"silently substituting an empty catalog
    /// is how a game ships with its bosses drawn as the fallback body and
    /// nobody notices"* — and that judgement is right. What this changes is WHO
    /// says the catalog is empty. See [`EMPTY_CHARACTER_ROSTER_RON`].
    pub fn no_characters(&mut self) -> &mut Self {
        self.on_current("characters", |e| {
            e.characters = Some(CharacterContent::DeclaredEmpty);
        })
    }

    /// The room whose metadata picks block and biome art at `Startup`, for an
    /// experience that a capability registers. A game's is its first room.
    pub fn room(&mut self, room: RoomMetadata) -> &mut Self {
        self.on_current("room", move |e| e.room = Some(room))
    }

    /// Declare, explicitly, that this experience authors no sound.
    ///
    /// Preparation REFUSES an experience whose provider registered no audio
    /// fragment, so silence has always been mandatory paperwork — there was
    /// simply no word for it on the public surface.
    pub fn no_audio(&mut self) -> &mut Self {
        self.on_current("audio", |e| e.declared_silence = true)
    }

    /// State the sound of each cue. A content pack of this module that states
    /// an `sfx_registry` needs no call.
    pub fn sounds(&mut self, sounds: crate::audio::spec::SfxRegistry) -> &mut Self {
        self.on_current("sounds", move |e| e.sounds = Some(sounds))
    }

    /// State the music. A content pack of this module that states a
    /// `music_registry` needs no call.
    pub fn music(&mut self, music: crate::audio::spec::MusicRegistry) -> &mut Self {
        self.on_current("music", move |e| e.music = Some(music))
    }

    /// Declare a game: its name, and where a play of it begins. The other words
    /// (`characters`, `rooms`, `sounds`, ...) then speak about this game.
    pub fn game(&mut self, game: GameDescription) -> &mut Self {
        self.conflicts.extend(game.id_problem());
        self.experience(game.id.clone()).launcher_route(game.title_route()).gameplay_route(game.play_route());
        self.on_current("game", move |e| e.game = Some(game))
    }

    /// A character sheet from a plain picture. A catalog row names it:
    /// `manifest: "sprites/hero.png"`. A content pack of this module that states
    /// `sprite_grids` needs no call.
    ///
    /// ```ignore
    /// module.sheet("sprites/hero.png", GridSheet::new((32, 32)).row("idle", 0, 4, 8.0).row("run", 1, 6, 12.0));
    /// ```
    pub fn sheet(&mut self, picture: impl Into<String>, sheet: ambition_sprite_sheet::grid::GridSheet) -> &mut Self {
        let name = picture.into();
        self.conflicts.extend(sheet.problems(&name));
        self.on_current("sheet", move |e| {
            e.sheets.insert(name, sheet);
        })
    }

    /// The rooms of this game.
    pub fn rooms(&mut self, rooms: impl IntoIterator<Item = RoomSpec>) -> &mut Self {
        self.on_current("rooms", move |e| e.rooms.extend(rooms))
    }

    /// The rooms of one LDtk map file, and the doors that its loading zones
    /// make. A game can state several files, and rooms of its own beside them.
    /// A painted map stands below the folder of [`GameDescription::assets`],
    /// where its pictures are found.
    ///
    /// ```ignore
    /// module.world(ambition_platformer2d::content_text!("assets/worlds/cave.ldtk"));
    /// ```
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    pub fn world(&mut self, map: crate::content::PackText) -> &mut Self {
        self.on_current("world", move |e| e.worlds.push(map))
    }

    /// The file of the groups that an `Object` in the maps of [`Self::world`]
    /// places ([`crate::world::object_templates`]). A template with a script
    /// needs a content pack, as its script does.
    ///
    /// ```ignore
    /// module.object_templates(ambition_platformer2d::content_text!("assets/worlds/object_templates.ron"));
    /// ```
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    pub fn object_templates(&mut self, templates: crate::content::PackText) -> &mut Self {
        self.on_current("object_templates", move |e| e.object_templates = Some(templates))
    }

    /// The doors between the rooms: [`RoomLink::both_ways`] and
    /// [`RoomLink::one_way`].
    pub fn links(&mut self, links: impl IntoIterator<Item = RoomLink>) -> &mut Self {
        self.on_current("links", move |e| e.links.extend(links))
    }

    /// The readouts of this game's HUD. An empty declaration is no HUD.
    pub fn hud(&mut self, hud: crate::platformer::gameplay_presentation::HudDeclaration) -> &mut Self {
        self.on_current("hud", move |e| e.hud = Some(hud))
    }

    /// Declare the keys and buttons of this game. They belong to the
    /// composition: a player has one set of them.
    #[cfg(feature = "input")]
    pub fn controls(&mut self, controls: ambition_input::BindingDefaults) -> &mut Self {
        self.state_controls(Controls::Bindings(controls))
    }

    /// Declare, explicitly, that the engine binds no key and no button: the
    /// game makes its own input.
    #[cfg(feature = "input")]
    pub fn no_controls(&mut self) -> &mut Self {
        self.state_controls(Controls::DeclaredNone)
    }

    #[cfg(feature = "input")]
    fn state_controls(&mut self, controls: Controls) -> &mut Self {
        let owner = self.defining.clone();
        match &self.controls {
            Some((first, _)) => self.conflicts.push(format!("both `{first}` and `{owner}` state the controls of this game; a game has one set")),
            None => self.controls = Some((owner, controls)),
        }
        self
    }

    /// Leave a part of the engine out of this game's window.
    pub fn without(&mut self, part: Part) -> &mut Self {
        let owner = self.defining.clone();
        match self.parts.iter().find(|(_, taken)| *taken == part) {
            Some((first, _)) => self.conflicts.push(format!("both `{first}` and `{owner}` take the place of {part:?}")),
            None => self.parts.push((owner, part)),
        }
        self
    }

    /// Draw a part of the window with a plugin of this game, in place of the
    /// engine's. See [`Part`] for what each one can read. A face with no
    /// window part installs none.
    pub fn replace<M>(&mut self, part: Part, plugins: impl Plugins<M> + Send + 'static) -> &mut Self {
        self.without(part);
        self.replacements.push(Box::new(move |app: &mut App| {
            app.add_plugins(plugins);
        }));
        self
    }

    /// State what a game gets where it says nothing. The order of the mounts
    /// does not matter.
    pub fn defaults(&mut self, defaults: GameDefaults) -> &mut Self {
        let owner = self.defining.clone();
        match &self.defaults {
            Some((first, _)) => self.conflicts.push(format!("both `{first}` and `{owner}` state the defaults of this game; mount one of them")),
            None => self.defaults = Some((owner, defaults)),
        }
        self
    }

    /// Declare a capability. Installed by the engine, in its own order.
    ///
    /// Capabilities belong to the COMPOSITION rather than to one experience: a
    /// plugin installs systems into an `App`, and an App has one schedule.
    ///
    ///  PROVISIONAL, and deliberately under-promised. A capability is an
    /// opaque closure: the engine can run it, and cannot ask it what it
    /// provides, needs, or conflicts with. So there is no dependency
    /// resolution, no conflict detection, and no claim that two modules
    /// declaring overlapping capabilities compose in either order — today they
    /// install in declaration order and whichever wrote last wins, which is
    /// Bevy's own behaviour and not a contract this API is defending.
    ///
    /// A capability whose state rewinds is mounted with [`Self::domain`], so
    /// its rows arrive with it.
    pub fn capability<M>(&mut self, plugin: impl Plugins<M> + Send + 'static) -> &mut Self {
        self.capabilities.push(Box::new(move |app: &mut App| {
            app.add_plugins(plugin);
        }));
        self
    }

    /// Declare a domain: a capability that states its own rollback rows
    /// ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
    ///
    /// The engine installs the plugin and declares the domain's rows with
    /// every registrar the composition has (the schema recorder, and the
    /// rollback backend when it rewinds), the way its own group installs a
    /// selected domain. The module names the domain once; which components
    /// rewind, under what names and with what probes stays the domain's.
    pub fn domain<D>(&mut self, plugin: D) -> &mut Self
    where
        D: Plugin + ambition_platformer2d_core::snapshot::DomainDeclaration,
    {
        self.capabilities.push(Box::new(move |app: &mut App| {
            app.add_plugins(plugin);
            crate::engine_preset::declare_domain_rows::<D>(app);
        }));
        self
    }

    /// Declare a domain whose tuning or definitions are authored content
    /// ([`ContentDomain`](crate::content::ContentDomain)).
    ///
    /// As [`Self::domain`], and the composition also admits this module's
    /// packs against the schemas the domain reads, then hands the domain what
    /// they prepared before installing it. The game ships the files; it does
    /// not register the domain's schema or carry the lowered value across.
    #[cfg(feature = "content_pack")]
    pub fn content_domain<D>(&mut self, mut plugin: D) -> &mut Self
    where
        D: Plugin + ambition_platformer2d_core::snapshot::DomainDeclaration + crate::content::ContentDomain,
    {
        for schema in D::content_schemas() {
            self.domain_schemas.push((self.defining.clone(), schema));
        }
        let admitted = self.admitted.clone();
        self.capabilities.push(Box::new(move |app: &mut App| {
            plugin.admit(admitted.get().map(Vec::as_slice).unwrap_or(&[]));
            app.add_plugins(plugin);
            crate::engine_preset::declare_domain_rows::<D>(app);
        }));
        self
    }

    /// Apply an edit to the experience currently being declared.
    ///
    /// The explicit association prevents routes from attaching to the wrong experience or none.
    fn on_current(&mut self, what: &str, edit: impl FnOnce(&mut ExperienceDraft)) -> &mut Self {
        let owner = self.defining.clone();
        match self.current.and_then(|i| self.experiences.get_mut(i)) {
            Some(experience) => edit(experience),
            None => self.conflicts.push(format!(
                "`{owner}` declared a {what} before naming an experience; call \
                 `experience(id)` first so the {what} has an owner"
            )),
        }
        self
    }
}

/// A game module: what it needs before the foundation, and what it declares.
///
/// [`Self::define`] is all that a game must write. Both methods take `&self` so modules may carry configuration:
///
/// ```ignore
/// PlatformerApp::windowed("Sanic").mount(SanicModule { difficulty: Hard })
/// ```
pub trait GameModule {
    /// The name of the type, and no asset source.
    fn manifest(&self) -> ModuleManifest {
        let name = std::any::type_name::<Self>();
        ModuleManifest::new(name.rsplit("::").next().unwrap_or(name))
    }

    /// Accumulate into the draft. Never touches `App`.
    fn define(&self, module: &mut ModuleDraft);
}

/// Everything wrong with a declaration, at once.
///
/// ADR 0032: *"a draft yields one build error listing every conflict in the
/// experience. `&mut App` yields a resource-missing panic three plugins later
/// — the failure `ShellComposition` was created to end."*
#[derive(Debug, Clone)]
pub struct CompositionError {
    pub problems: Vec<String>,
    /// Which pass produced these, and therefore what has NOT been checked yet.
    pub stage: CompositionStage,
}

/// Which pass of composition refused.
///
/// ADR 0032's promise — *"a draft yields one build error listing every conflict
/// in the experience"* — is true WITHIN a pass and cannot be true across them:
/// the second pass's checks need the capabilities BUILT (a module may
/// legitimately register its roster through one), so a draft that does not
/// assemble cannot be asked whether its roster exists.
///
/// Fix it, rebuild for ten minutes, discover the next one.
///
/// Naming the stage does not merge the passes — that is not possible — but it
/// turns a funnel into a STATED funnel, which is the difference between "this is
/// everything" and "this is everything I could see from here".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositionStage {
    /// The DRAFT was refused: nothing was assembled, so no capability-dependent
    /// check has run.
    Declaration,
    /// The draft was accepted and the capabilities built; this is a fact about
    /// the assembled app, and everything before it passed.
    Assembly,
}

impl CompositionError {
    /// A refusal from the declaration pass. Later checks did NOT run.
    pub fn declaration(problems: Vec<String>) -> Self {
        Self {
            problems,
            stage: CompositionStage::Declaration,
        }
    }

    /// A refusal from the assembly pass. Everything before it passed.
    pub fn assembly(problems: Vec<String>) -> Self {
        Self {
            problems,
            stage: CompositionStage::Assembly,
        }
    }
}

impl std::fmt::Display for CompositionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            formatter,
            "this game's composition cannot be built ({} problem(s)):",
            self.problems.len()
        )?;
        for problem in &self.problems {
            writeln!(formatter, "  - {problem}")?;
        }
        if self.stage == CompositionStage::Declaration {
            writeln!(
                formatter,
                "  (these are the DECLARATION's problems. The capability-dependent \
                 checks — routes, roster — have not run yet, so fixing these may \
                 reveal more.)"
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for CompositionError {}

/// The route that opens when the host starts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum StartAt {
    /// Straight into the first mounted experience. Right for a single game.
    #[default]
    PrimaryGameplay,
    /// Into a launcher listing every mounted experience. Right for a host that
    /// ships more than one.
    Launcher,
    /// A route that the mounted game registers, such as a character selector.
    Route(String),
}

/// How a windowed face meets the GPU and the desktop.
///
/// Three, because "windowed" was two questions wearing one boolean: whether
/// there is a real wgpu backend, and whether there is a window on it. The
/// combination that had no name is the one a capture tool needs.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Display {
    /// A real backend presenting to a real window. The shipped game.
    #[default]
    Window,
    /// A real backend with NO window: frames are rendered and can be read back,
    /// nothing is presented.
    ///
    /// This is the face an offscreen capture needs, and it is an ENGINE fact
    /// rather than a tool's, for the same reason [`Self::NoGpu`] is: disabling
    /// `winit` also removes the app RUNNER, so an offscreen app must be stepped
    /// by its caller. A consumer rediscovering that is the leak, not the
    /// convenience.
    Offscreen,
    /// No backend at all — the render graph is built against `backends: None`.
    /// For GPU-less CI that still has to assert something was DRAWN. There is
    /// no `RenderApp`, so nothing can be read back.
    NoGpu,
}

impl Display {
    /// Is there a real wgpu backend behind this face?
    fn has_backend(self) -> bool {
        !matches!(self, Self::NoGpu)
    }
}

/// How the game meets a display.
#[derive(Clone, Debug)]
enum Face {
    Headless,
    /// No title: the title of the first game.
    Windowed { title: Option<String>, display: Display },
}

/// The lowering of every declared capability, in declaration order.
///
/// The `Mutex` is what lets `Plugin::build(&self)` consume `FnOnce` installers:
/// it drains rather than borrowing. Uncontended — `build` runs once, on one
/// thread — so it costs nothing and buys the removal of the `Clone` bound that
/// the blind run showed excluded the engine's own plugins.
struct DeclaredCapabilities(std::sync::Mutex<Vec<CapabilityInstaller>>);

impl Plugin for DeclaredCapabilities {
    fn build(&self, app: &mut App) {
        let drained: Vec<CapabilityInstaller> = self
            .0
            .lock()
            .expect("capability installers are drained once, on one thread")
            .drain(..)
            .collect();
        for install in drained {
            install(app);
        }
    }
}

/// The composition. State policy; the engine states the order.
pub struct PlatformerApp {
    face: Face,
    session: SessionMode,
    /// Internal rollback composition without making rollback a public [`SessionMode`].
    ///
    /// This keeps one composition authority while avoiding a public mode commitment.
    rollback_participants: Option<usize>,
    game_assets: bool,
    /// What the caller asked for. None: the game says ([`crate::game::OpensOn`]).
    start_at: Option<StartAt>,
    frontend_audio: Option<crate::effects::FrontendAudioProfile>,
    manifests: Vec<ModuleManifest>,
    draft: ModuleDraft,
    /// The supported profile this game composes, when it leaves capabilities
    /// out. `None` installs every capability.
    profile: Option<profile::EngineProfile>,
}

impl PlatformerApp {
    /// A game that opens a window.
    pub fn windowed(title: impl Into<String>) -> Self {
        Self::with_face(Face::Windowed {
            title: Some(title.into()),
            display: Display::Window,
        })
    }

    /// A window with the title of the first mounted game.
    pub fn for_game() -> Self {
        Self::with_face(Face::Windowed { title: None, display: Display::Window })
    }

    /// A game with no display: tests, tools, RL, trace replay.
    ///
    /// Frame dt is pinned to the tick dt, so one `App::update` is exactly one
    /// sim tick (rule 8).
    pub fn headless() -> Self {
        Self::with_face(Face::Headless)
    }

    /// Keep the mounted modules and profile for a simulation without a display.
    pub fn into_headless(mut self) -> Self {
        self.face = Face::Headless;
        self
    }

    /// Open the primary game directly. Check overrides with the rest of the description.
    pub fn start_gameplay(mut self, room: Option<String>, character: Option<String>) -> Self {
        self.start_at = Some(StartAt::PrimaryGameplay);
        if let Some(game) = self.draft.experiences.first_mut().and_then(|entry| entry.game.as_mut()) {
            if room.is_some() {
                game.start.room = room;
            }
            if character.is_some() {
                game.start.character = character;
            }
        } else if room.is_some() || character.is_some() {
            self.draft.conflicts.push("A start override needs a mounted game description".into());
        }
        self
    }

    /// Build the full render graph against no wgpu backend.
    ///
    /// For GPU-less CI that still has to assert something was DRAWN. This is an
    /// engine concern — the five disables it implies are rule 3, and a consumer
    /// re-deriving them is the leak, not the convenience.
    pub fn without_gpu(self) -> Self {
        self.set_display(Display::NoGpu, "without_gpu")
    }

    /// Render for real, present to nothing.
    ///
    /// The face an offscreen capture runs on: a full render graph on a real
    /// backend, with no window and therefore no `winit` — which also means no
    /// app runner, so the caller steps the app itself. That is what makes a
    /// burst of frames exactly as long as the caller says.
    pub fn offscreen(self) -> Self {
        self.set_display(Display::Offscreen, "offscreen")
    }

    fn set_display(mut self, display: Display, verb: &str) -> Self {
        match &mut self.face {
            Face::Windowed { display: slot, .. } => *slot = display,
            Face::Headless => self.draft.conflicts.push(format!(
                "`{verb}` needs a windowed face; headless has no render graph"
            )),
        }
        self
    }

    /// Mount a module: fold in its manifest, and let it define itself.
    ///
    /// `define` runs now, into an inert draft. Nothing is live.
    ///
    /// A module may only modify an experience it declared during its own `define`; anything
    /// cross-module has to name its target, and nothing does yet.
    pub fn mount(mut self, module: impl GameModule) -> Self {
        let manifest = module.manifest();
        self.draft.defining = manifest.id().to_string();
        self.draft.current = None;
        module.define(&mut self.draft);
        self.draft.defining.clear();
        self.draft.current = None;
        self.manifests.push(manifest);
        self
    }

    /// The composition, or every reason it cannot be built.
    pub fn try_build(self) -> Result<App, CompositionError> {
        let mut app = App::new();
        self.install_into(&mut app)?;
        Ok(app)
    }

    /// The composition. Panics with every problem listed, for a `main` that
    /// would only `unwrap` anyway.
    pub fn build(self) -> App {
        match self.try_build() {
            Ok(app) => app,
            Err(error) => panic!("{error}"),
        }
    }

    /// Build and run.
    pub fn run(self) {
        self.build().run();
    }

    /// Install into an `App` the consumer already owns.
    ///
    /// ADR 0031 decision 5 — a studio must be able to add this without
    /// surrendering its `App`.
    ///
    ///  A failed installation is FATAL to that `App`, and retrying is not a
    /// supported operation. Everything decidable from the declaration is
    /// decided before the first mutation — a `CompositionStage::Declaration`
    /// refusal has touched nothing, and there is a test that asks the `App`
    /// rather than trusting the stage. An `Assembly` refusal is the other case
    /// by definition: those checks need the built App, so by the time one fails,
    /// asset sources, the Bevy foundation and some capabilities are installed.
    /// Drop it and compose again.
    ///
    /// This is a stated limit rather than a plan.
    ///
    ///  This form cannot honor rule 1, and says so instead of pretending.
    /// Asset sources must be registered before `AssetPlugin` builds; an `App`
    /// that already has `DefaultPlugins` is past that point, and no ordering
    /// inside this call fixes it. What the engine can still do is *notice*: a
    /// declared source with a sealed `AssetPlugin` is a
    /// [`CompositionError`] naming the source, not assets that quietly resolve
    /// against the wrong tree. A rule the engine cannot own must at least be a
    /// rule the engine enforces.
    pub fn install_into(self, app: &mut App) -> Result<(), CompositionError> {
        let Self {
            face,
            session: SessionMode::FixedStep,
            rollback_participants,
            game_assets,
            start_at,
            frontend_audio,
            manifests,
            mut draft,
            profile,
        } = self;
        std::mem::take(&mut draft.motion).install(app).map_err(|problem| CompositionError {
            stage: CompositionStage::Assembly,
            problems: vec![problem],
        })?;
        let defaults = draft.defaults.take().map(|(_, defaults)| defaults).unwrap_or_default();

        let left_out: Vec<Part> = draft.parts.iter().map(|(_, part)| *part).collect();
        let engine_draws = |part| !left_out.contains(&part);

        let sources: Vec<AssetSource> = manifests
            .into_iter()
            .flat_map(|manifest| manifest.asset_sources)
            .chain(draft.experiences.iter().filter_map(|experience| {
                let folder = experience.game.as_ref()?.assets.clone()?;
                Some(AssetSource::at("game", folder))
            }))
            .collect();

        let mut problems = draft.conflicts.clone();
        if draft.experiences.is_empty() {
            problems.push("no module declared an experience id".into());
        }
        #[cfg(all(feature = "script_modules", feature = "content_pack"))]
        draft.take_scripts(app, &mut problems);
        // A build without the rollback backend cannot seat rollback
        // participants; dropping them would start a game the caller did not ask for.
        #[cfg(not(feature = "rollback"))]
        if rollback_participants.is_some() {
            problems.push(
                "the composition declares rollback participants, but this build has no \
                 rollback backend (the `rollback` feature)"
                    .into(),
            );
        }
        for experience in &draft.experiences {
            if experience.gameplay_route.is_none() {
                // Rule 7, as a type rather than as a comment.
                problems.push(format!(
                    "experience `{}` declared no gameplay route; a host that names \
                     none prepares and activates nothing, and does it silently",
                    experience.id
                ));
            }
        }
        // Only the PRIMARY needs a launcher: it is the host's home, and a host
        // has one. Requiring one per experience would be inventing a rule the
        // shell does not have.
        if let Some(primary) = draft.experiences.first() {
            if primary.launcher_route.is_none() {
                problems.push(format!(
                    "experience `{}` is first and therefore the host's home, but \
                     declared no launcher route; `QuitToHome` would have nowhere \
                     to land",
                    primary.id
                ));
            }
        }
        // A window with no key and no button looks like a game that hangs.
        #[cfg(feature = "input")]
        let controls = match (draft.controls.take().map(|(_, controls)| controls), defaults.controls) {
            (Some(Controls::Bindings(stated)), _) | (None, Some(stated)) => Some(stated),
            (Some(Controls::DeclaredNone), _) => None,
            (None, None) => {
                if matches!(face, Face::Windowed { display: Display::Window, .. }) {
                    problems.push("no controls: mount `ambition_standard_game::StandardGame`, or say `controls(..)` or `no_controls()`".into());
                }
                None
            }
        };
        let prepares_art = matches!(face, Face::Windowed { .. }) || game_assets;
        debug_assert!(
            !matches!(face, Face::Windowed { display, .. } if display.has_backend() && !prepares_art),
            "a face with a real backend always prepares the art it would draw"
        );
        // ── Slice H ── a facade built without the `ambition_render` capability
        // has no presentation to install, and a composition that prepares art
        // must be REFUSED here rather than silently drawing nothing. This
        // refusal was probed red: `minimal_game` with the capability removed
        // fails its windowed tests on exactly this message.
        #[cfg(not(feature = "ambition_render"))]
        if prepares_art {
            problems.push(
                "this composition prepares art (a windowed face, or `with_game_assets`), \
                 but `ambition_platformer2d` was built without the `ambition_render` capability. \
                 Enable the `ambition_render` feature (on by default via \
                 `all_capabilities`), or compose headless without `with_game_assets`."
                    .to_string(),
            );
        }
        for (index, source) in sources.iter().enumerate() {
            if sources[..index].iter().any(|earlier| earlier.name == source.name && earlier.root != source.root) {
                problems.push(format!("two games state the asset folder of `{}://`; one composition has one", source.name));
            }
        }
        // Each game's rooms, joined by its doors. Taken by its installer below.
        let mut room_sets: Vec<Option<RoomSet>> = Vec::new();
        let several = draft.experiences.len() > 1;
        for experience in &mut draft.experiences {
            if several && experience.game.is_some() {
                for room in experience.rooms.iter_mut().filter(|room| room.metadata.mode.is_none()) {
                    room.metadata.mode = Some(experience.id.clone());
                }
            }
            room_sets.push(match declared_room_set(experience, defaults.room_theme.as_deref()) {
                Ok(room_set) => room_set,
                Err(found) => {
                    problems.extend(found);
                    None
                }
            });
        }
        if !sources.is_empty() && app.is_plugin_added::<bevy::asset::AssetPlugin>() {
            for source in &sources {
                problems.push(format!(
                    "asset source `{}://` was declared, but `AssetPlugin` has already \
                     built in this App and Bevy seals its sources there. Let \
                     `PlatformerApp::build` own the whole stack, or register the \
                     source before adding `DefaultPlugins`.",
                    source.name
                ));
            }
        }
        // ── PREPARE the declared content, before anything is installed ──
        //
        // This is the practical half: everything that can be decided from the declaration is
        // decided here, and what remains in assembly genuinely needs the built App to answer —
        // a fragment conflict is a fact about what is already registered.
        let mut prepared_casts: Vec<(String, PreparedCast)> = Vec::new();
        for experience in &draft.experiences {
            match prepare_declared_cast(experience) {
                Ok(Some(prepared)) => prepared_casts.push((experience.id.clone(), prepared)),
                Ok(None) => {}
                Err(reasons) => problems.extend(reasons),
            }
        }

        // ── ADMIT the declared content packs, against what this composition
        // installs. The same pack compiles against every engine schema in a full
        // composition; a pack that requires a capability the engine group will
        // not install (the profile omits it, or this build does not select its
        // domain) is refused with `MissingCapability`.
        #[cfg(feature = "content_pack")]
        {
            let omitted = crate::engine_preset::unoffered_content_capabilities(
                profile.as_ref().map_or(&[], |profile| profile.omits),
            );
            let mut schemas = ambition_engine_schemas::engine_schemas_without(&omitted);
            for (module, schema) in &draft.domain_schemas {
                if let Err(refusal) = schemas.register(schema.clone()) {
                    problems.push(format!(
                        "module `{module}` mounts a content domain this composition cannot admit: {}", refusal.message
                    ));
                }
            }
            let mut admitted = Vec::new();
            for (module, pack) in &draft.content_packs {
                match pack.compile_with(&schemas) {
                    Ok(prepared) => admitted.push(prepared),
                    Err(failure) => problems.push(format!(
                        "module `{module}` declares a content pack this composition cannot admit{}:\n{failure}",
                        profile.as_ref().map(|profile| format!(" (profile `{}`)", profile.name)).unwrap_or_default()
                    )),
                }
            }
            let _ = draft.admitted.set(admitted);
        }

        if !problems.is_empty() {
            return Err(CompositionError {
                stage: CompositionStage::Declaration,
                problems,
            });
        }

        for source in sources {
            ambition_asset_manager::library_source::register_game_source(app, source.name, &source.root);
        }

        // In each face: the sheet of a body says how large the body is.
        if let Some(library) = defaults.library {
            library.import(app.world_mut());
        }
        if let Some(sheet) = defaults.character_sheet {
            app.world_mut()
                .get_resource_or_init::<crate::characters::actor::character_catalog::registry::CharacterCatalogRegistry>()
                .set_default_sheet(sheet);
        }

        // ── Rules 2, 3, 4 ── the Bevy foundation.
        match &face {
            Face::Headless => crate::engine::add_headless_foundation(app),
            Face::Windowed { title, display } => {
                let first = &draft.experiences[0];
                let title = title.clone().unwrap_or_else(|| {
                    first.game.as_ref().map_or_else(|| first.id.clone(), GameDescription::display_title)
                });
                #[cfg(feature = "ambition_render")]
                install_windowed_foundation(app, &title, *display);
                #[cfg(not(feature = "ambition_render"))]
                unreachable!(
                    "windowed face `{title}` ({display:?}) passed declaration without rendering"
                );
            }
        }

        // Before the cast, whose rows name the sheets.
        {
            use ambition_sprite_sheet::AuthoredSheetAppExt as _;
            for experience in &draft.experiences {
                app.register_sprite_grids(&experience.sheets);
            }
            #[cfg(feature = "content_pack")]
            for pack in draft.admitted.get().into_iter().flatten() {
                if let Some(sheets) = ambition_sprite_sheet::grid::lowered_sprite_grids(pack) {
                    app.register_sprite_grids(sheets);
                }
            }
        }

        // Before any provider registers its audio, so each is completed as it
        // comes, also one that a capability registers.
        let has_default_audio = defaults.audio != Default::default();
        app.world_mut()
            .get_resource_or_init::<crate::audio::catalog::AudioCatalogRegistry>()
            .set_defaults(defaults.audio);

        // ── The cast and the audio, per experience, through the seams a
        // provider plugin would have used.
        //
        // Both fragments were BUILT in the declaration pass; what is left here is
        // registration, and only the roster's can still fail — on a conflict with
        // a fragment some capability registered, which is a fact about the built
        // App and cannot be known earlier.
        for (id, prepared) in prepared_casts {
            let PreparedCast { characters, audio } = prepared;
            if let Some(fragment) = characters {
                use crate::characters::prepared::CharacterCatalogAppExt as _;
                app.try_register_character_catalog_fragment(fragment)
                    .map_err(|error| CompositionError {
                        stage: CompositionStage::Assembly,
                        problems: vec![format!(
                            "the character roster declared by `{id}` conflicts with one \
                             already registered: {error}"
                        )],
                    })?;
            }
            if let Some(fragment) = audio {
                use crate::audio::catalog::AudioCatalogAppExt as _;
                app.register_audio_catalog_fragment(fragment);
            }
        }

        // Who a game starts as: refuse at build, do not hang.
        for experience in &mut draft.experiences {
            let Some(game) = experience.game.as_mut() else {
                continue;
            };
            let roster = app.world().get_resource::<crate::characters::actor::character_catalog::CharacterCatalog>();
            let mut rows: Vec<(String, Vec<String>)> =
                roster.iter().flat_map(|roster| roster.iter()).map(|(id, entry)| (id.to_string(), entry.tags.to_vec())).collect();
            // A cast that a pack of the module states is registered with the capabilities, below.
            #[cfg(feature = "content_pack")]
            if experience.characters.is_none() {
                for (_, pack) in draft.content_packs.iter().filter(|(owner, _)| *owner == experience.owner) {
                    rows.extend(pack.cast_rows());
                }
            }
            if rows.is_empty() && roster.is_none() {
                if game.start.character.is_none() {
                    return Err(CompositionError {
                        stage: CompositionStage::Assembly,
                        problems: vec![format!(
                            "`{}` states no characters and does not name `start.character`",
                            experience.id
                        )],
                    });
                }
                continue;
            }
            let rows = rows.iter().map(|(id, tags)| (id.as_str(), tags.as_slice()));
            match crate::game::starting_character(&experience.id, game.start.character.as_deref(), rows) {
                Ok(character) => game.start.character = Some(character),
                Err(problem) => {
                    return Err(CompositionError { stage: CompositionStage::Assembly, problems: vec![problem] });
                }
            }
        }

        #[cfg(feature = "input")]
        if let Some(controls) = controls {
            app.insert_resource(controls);
        }

        // ── Rule 5 ── engine, then host, then shell.
        #[cfg(feature = "rollback")]
        if let Some(participants) = rollback_participants {
            match profile {
                Some(profile) => app.add_plugins(crate::rollback::RollbackProfilePlugin(profile)),
                None => app.add_plugins(crate::rollback::RollbackEnginePlugin),
            };
            // The declaration travels with the composition, so a restart reads
            // the count the game stated rather than re-sampling live devices.
            app.insert_resource(crate::rollback::DeclaredParticipants(participants));
            // The public builder owns session start after construction, so keep
            // the backend's local maintainer from racing it.
            let mut policy = app
                .world()
                .get_resource::<crate::rollback::local_session::LocalSessionPolicy>()
                .copied()
                .unwrap_or_default();
            policy.autostart = false;
            app.insert_resource(policy);
        } else {
            app.add_plugins(engine_group(profile.as_ref()));
        }
        #[cfg(not(feature = "rollback"))]
        app.add_plugins(engine_group(profile.as_ref()));
        app.add_plugins(crate::windowed_host::PlatformerHostPlugins);

        // Every experience's authoring, lowered into one capability bundle so
        // installation order is the engine's rather than the mount order's.
        let mut capabilities = draft.capabilities;
        #[cfg(feature = "content_pack")]
        for experience in draft.experiences.iter().filter(|experience| experience.game.is_some()) {
            use crate::world::scoped_rules::RulesScope;
            // The name of a game lives as long as the program.
            let id: &'static str = String::leak(experience.id.clone());
            // A game that is alone has each room. Beside another it has the
            // rooms with its mode.
            let scope = if draft.experiences.len() == 1 { RulesScope::EveryRoom } else { RulesScope::Mode(id) };
            for (_, pack) in draft.content_packs.iter().filter(|(owner, _)| *owner == experience.owner) {
                let pack = *pack;
                capabilities.push(Box::new(move |app: &mut App| pack.state_for_game(app, id, scope)));
                // The cast, when the module does not state one itself.
                let cast = pack.cast_rows();
                if experience.characters.is_none() && !cast.is_empty() {
                    let start = experience.game.as_ref().and_then(|game| game.start.character.clone())
                        .filter(|start| cast.iter().any(|(id, _)| id == start));
                    capabilities.push(Box::new(move |app: &mut App| pack.cast(id, start.as_deref()).register(app)));
                }
                if let Some(route) = experience.gameplay_route.clone().filter(|_| experience.hud.is_none() && pack.states_a_hud()) {
                    let route: &'static str = String::leak(route);
                    capabilities.push(Box::new(move |app: &mut App| {
                        app.add_plugins(crate::content::live_reload::EmbeddedPackReloadPlugin::hud(pack, route));
                    }));
                }
            }
        }
        #[cfg(feature = "ambition_render")]
        let first_room = room_sets.first().and_then(Option::as_ref).map(|rooms| rooms.activation_spec().metadata.clone());
        for (experience, room_set) in draft.experiences.iter().zip(room_sets) {
            // The HUD that a pack of the game states is before the standard one.
            #[cfg(feature = "content_pack")]
            let stated = draft.content_packs.iter()
                .find(|(owner, pack)| *owner == experience.owner && pack.states_a_hud())
                .map(|(_, pack)| pack.hud());
            #[cfg(not(feature = "content_pack"))]
            let stated = None;
            let hud = stated.as_ref().or(defaults.hud.as_ref()).filter(|_| engine_draws(Part::Hud));
            if let Some(installer) = room_set.and_then(|rooms| experience_installer(experience, rooms, hud)) {
                capabilities.push(installer);
            }
        }

        let primary = draft
            .experiences
            .first()
            .expect("checked above: at least one experience");
        let primary_id = primary.id.clone();
        let primary_launcher = primary
            .launcher_route
            .clone()
            .expect("checked above: the primary declares a launcher");
        let primary_gameplay = primary
            .gameplay_route
            .clone()
            .expect("checked above: every experience declares a gameplay route");
        let declared_routes: Vec<(String, String)> = draft
            .experiences
            .iter()
            .map(|e| {
                (
                    e.id.clone(),
                    e.gameplay_route.clone().expect("checked above"),
                )
            })
            .collect();

        let shell = crate::provider::ShellComposition::new(
            primary_id,
            primary_launcher.clone(),
            primary_gameplay,
        );
        let shell = match &start_at {
            Some(StartAt::Route(route)) => shell.starting_at(route),
            _ => shell,
        };
        let shell = match frontend_audio {
            Some(profile) => shell.with_frontend_audio(profile),
            None => shell,
        };
        let shell = if engine_draws(Part::Pause) { shell } else { shell.without_pause_menu() };
        shell.install(
            app,
            DeclaredCapabilities(std::sync::Mutex::new(capabilities)),
        );

        // An experience for which nobody registered audio yet: a pack of its
        // module states it, or the defaults do.
        for experience in &draft.experiences {
            use crate::audio::catalog::{AudioCatalogAppExt as _, AudioCatalogFragment, AudioCatalogRegistry};
            if app.world().resource::<AudioCatalogRegistry>().has_provider(&experience.id) {
                continue;
            }
            #[cfg(feature = "content_pack")]
            if let Some(audio) = draft
                .content_packs
                .iter()
                .filter(|(owner, _)| *owner == experience.owner)
                .map(|(_, pack)| pack.audio(&experience.id))
                .find(|audio| audio.music().is_some() || audio.sfx().is_some())
            {
                audio.register(app);
                continue;
            }
            if has_default_audio {
                app.register_audio_catalog_fragment(
                    AudioCatalogFragment::new(experience.id.clone(), None, None).expect("an experience has an id"),
                );
            }
        }
        // This composition installs the rollback backend and the shell, so
        // it states the frame on which the timeline starts.
        #[cfg(feature = "rollback")]
        if rollback_participants.is_some() {
            crate::rollback::start_the_timeline_with_the_session_world(app);
        }

        // A person who opens a window sees the title first. Every other face
        // opens in the room.
        let opens_on_title = cfg!(feature = "title_screen")
            && matches!(face, Face::Windowed { display: Display::Window, .. })
            && draft.experiences[0].game.as_ref().is_some_and(|game| game.opens_on == crate::game::OpensOn::Title);
        let start_at = start_at.unwrap_or(if opens_on_title { StartAt::Launcher } else { StartAt::PrimaryGameplay });

        // ── The start policy ──
        //
        // Applied AFTER `ShellComposition` rather than instead of it: the
        // composition also installs the frontend audio context, the route
        // table and the experience plugins, and forking it for one field would
        // be two composition paths for one difference.
        if matches!(start_at, StartAt::Launcher) {
            use crate::game_shell::{
                ShellHostConfiguration, ShellHostSpec, ShellExperienceId, ShellRouteCatalog,
                ShellRouteSpec,
            };
            app.world_mut()
                .resource_mut::<ShellRouteCatalog>()
                .register(ShellRouteSpec::new(
                    primary_launcher.clone(),
                    ShellExperienceId::basic_launcher(),
                ));
            app.world_mut()
                .resource_mut::<ShellHostConfiguration>()
                .spec = Some(ShellHostSpec::new(
                primary_launcher.clone(),
                primary_launcher.clone(),
            ));
        }

        // ── The semantic action vocabulary this composition understands ──
        //
        // Engine actions plus whatever the installed plugins offered, as ONE registry a
        // prompt / help screen / rebind UI can ask. Built here rather than by a
        // capability because a registry belongs to the composition — the same
        // rule the content compiler's `SchemaRegistry` follows.
        {
            let mut registry = ambition_input::ActionRegistry::with_engine_actions();
            let mut conflicts = Vec::new();
            let offered = app.world().get_resource::<ambition_input::OfferedActions>().map(|offered| offered.0.clone());
            for action in offered.into_iter().flatten() {
                if let Err(conflict) = registry.register(action) {
                    conflicts.push(conflict.to_string());
                }
            }
            if !conflicts.is_empty() {
                return Err(CompositionError {
                    stage: CompositionStage::Assembly,
                    problems: conflicts,
                });
            }
            app.insert_resource(ambition_input::InstalledActions(registry));
        }

        // ── Rule 7, ACTUALLY enforced, for EVERY declared experience ──
        //
        // The capability plugins have built, so the routes they register exist.
        // A declared route that no capability registers means the host would
        // prepare and activate NOTHING while appearing to run.
        {
            let catalog = app
                .world()
                .get_resource::<crate::game_shell::ShellRouteCatalog>()
                .map(|catalog| {
                    let ids: Vec<String> = catalog.ids().map(str::to_string).collect();
                    ids
                });
            if let Some(available) = catalog {
                let missing: Vec<String> = declared_routes
                    .iter()
                    .filter(|(_, route)| !available.iter().any(|known| known == route))
                    .map(|(experience, route)| {
                        format!(
                            "experience `{experience}` declared gameplay route \
                             `{route}`, which no mounted capability registers — call \
                             `game(..)`, or install a capability that registers it"
                        )
                    })
                    .chain(
                        (!available.iter().any(|known| known == &primary_launcher)).then(|| {
                            format!(
                                "the launcher route `{primary_launcher}` is not \
                                     registered by any mounted capability"
                            )
                        }),
                    )
                    .collect();
                if !missing.is_empty() {
                    let known = if available.is_empty() {
                        "none — no capability registered any route".to_string()
                    } else {
                        available.join(", ")
                    };
                    return Err(CompositionError {
                        stage: CompositionStage::Assembly,
                        problems: missing
                            .into_iter()
                            .map(|problem| format!("{problem}. Registered routes: {known}"))
                            .collect(),
                    });
                }
            }
        }

        // ── A cast must EXIST by now, and "nobody said" is the failure ──
        //
        //  Checked AFTER the capabilities built, not against the draft. A
        // module may legitimately register its roster through a capability —
        // Outlander does, and an earlier version of this rewrite moved the
        // check to draft-declaration and broke it. What must fail is a
        // composition that prepares art with NO roster from any source.
        if prepares_art
            && app
                .world()
                .get_resource::<crate::characters::actor::character_catalog::CharacterCatalog>()
                .is_none()
        {
            return Err(CompositionError {
                stage: CompositionStage::Assembly,
                problems: vec![
                    "this composition prepares art and no character roster exists: no \
                     experience declared one and no mounted capability registered one. \
                     Either declare a roster with `characters(..)`, or say \
                     `no_characters()` if this game genuinely has no cast — an empty \
                     roster is valid, but the engine will not GUESS that you meant \
                     one, because a cast that silently vanished looks exactly like a \
                     cast that never existed."
                        .to_string(),
                ],
            });
        }

        // ── Rule 6 ── assets after the content that fills their catalogs,
        // before the presentation that draws them. Rides the `ambition_render`
        // capability; a composition that needs it without the feature was
        // already refused above, so this cfg never silently skips work.
        #[cfg(feature = "ambition_render")]
        {
            let windowed = matches!(face, Face::Windowed { .. });
            if windowed || game_assets {
                if !windowed {
                    app.init_asset::<Image>();
                    app.init_asset::<TextureAtlasLayout>();
                }
                //  The PRIMARY's policy, for every mounted experience, and
                // that is a stated limit rather than an oversight — see
                // `ModuleDraft::experience`. The plugin resolves three things
                // per experience id (the music fold, the SFX bank attribution,
                // the startup room theme) and installs once, so a secondary
                // experience gets the primary's three. The cast is unaffected:
                // catalog fragments merge, which is what makes the second
                // experience's characters draw correctly anyway.
                let room = draft.experiences.first().and_then(|e| e.room.clone()).or(first_room).unwrap_or_default();
                app.add_plugins(
                    crate::game_assets::PlatformerAssetsPlugin::for_experience(
                        draft.experiences[0].id.clone(),
                    )
                    .with_room(room),
                );
            }
            if windowed {
                app.add_plugins(crate::presentation::PlatformerPresentationPlugin);
                if !engine_draws(Part::Panels) {
                    app.insert_resource(crate::render::panel_ui::PanelDrawer::Game);
                }
                #[cfg(feature = "title_screen")]
                if engine_draws(Part::Title) {
                    app.add_plugins(crate::title_screen::TitleScreenPlugin);
                }
                // The title of a host of one game is the game's.
                if let [only] = draft.experiences.as_slice() {
                    if let Some(game) = &only.game {
                        app.insert_resource(crate::game_shell::ShellLauncherPresentation::of_one_game(game.display_title()));
                    }
                }
                app.world_mut()
                    .get_resource_or_init::<crate::game_shell::ShellLauncherPresentation>()
                    .drawn = engine_draws(Part::Title);
                #[cfg(feature = "audio")]
                {
                    // Only a real window opens the sound device of the computer.
                    if !matches!(face, Face::Windowed { display: Display::Window, .. }) {
                        app.insert_resource(crate::audio::AudioOutputMode::Recording);
                    }
                    app.add_plugins(crate::platformer_audio::Platformer2dAudioPlugin::for_provider(
                        draft.experiences[0].id.clone(),
                    ));
                }
                for install in defaults.windowed {
                    install(app);
                }
                for install in draft.replacements {
                    install(app);
                }
                // The plain box, for a game whose modules draw none.
                if engine_draws(Part::Dialogue) && !app.world().contains_resource::<crate::render::dialog_ui::DialogPresentationOwner>() {
                    app.add_plugins(crate::presentation::DefaultDialogUiPlugin);
                }
            }
        }

        // ── Rule 8 ── one update is one tick.
        if matches!(face, Face::Headless) {
            //  The two hosts need DIFFERENT dt values, and the difference is
            // one nanosecond. `Time::<Fixed>::from_hz(60.0)` rounds to
            // 16_666_667ns; GGRS wants the truncated 16_666_666. Feeding a GGRS
            // host the rounded value cost the fixture's parity walk 192
            // `update()` calls to reach a state the fixed-tick host reached in
            // 180. LEAK, found by migrating the fixture onto this
            // builder; the rule existed only in a comment on the code being
            // deleted.
            // ⭐ RULE 8 ASKS THE SAME QUESTION EVERYBODY ELSE DOES. It briefly
            // passed `rollback_participants.is_some()` under a comment claiming
            // `SimulationHost` might not exist yet — MEASURED FALSE: Rule 5
            // installs either `RollbackEnginePlugin` (which inserts
            // `SimulationHost::Rollback`) or the fixed-tick foundation (which
            // calls `set_simulation_host`), and Rule 5 is ~280 lines above this.
            // So the last host interpretation is gone from the clock policy and
            // there is genuinely one answer.
            enable_manual_stepping(app);
        }

        Ok(())
    }

    /// Open a route that the game registers. Keep its launcher as the home route.
    pub fn start_at_route(mut self, route: impl Into<String>) -> Self {
        self.start_at = Some(StartAt::Route(route.into()));
        self
    }

    /// Select the sounds for menus outside gameplay.
    pub fn frontend_audio(mut self, profile: crate::effects::FrontendAudioProfile) -> Self {
        self.frontend_audio = Some(profile);
        self
    }

    /// Boot into a launcher listing every mounted experience, instead of
    /// straight into the first one.
    ///
    /// What a host that ships several games needs, and what `game/ambition_app`
    /// wrote by hand before this existed.
    pub fn start_at_launcher(mut self) -> Self {
        self.start_at = Some(StartAt::Launcher);
        self
    }

    /// Decode and publish this game's art even with no display.
    ///
    ///  It is a POLICY knob rather than a face, and the difference is load-bearing. That was a
    /// misreading — the criterion is about content identity in slice B, not about which plugins
    /// a display-less host installs — and the fixture's rollback parity test caught it: under
    /// GGRS the sim advances only through session requests, so extra asset frames are frames
    /// the sim does not move, and the two hosts reached the same world state twelve `update()`
    /// calls apart.
    pub fn with_game_assets(mut self) -> Self {
        self.game_assets = true;
        self
    }

    /// Compose a supported profile: the engine installs none of the
    /// capabilities it omits, and a content pack a module declares
    /// ([`ModuleDraft::content_pack`]) is admitted against the schemas of what
    /// is installed. A pack that needs an omitted capability refuses the
    /// composition (Q146: content that needs a capability the composition
    /// lacks is refused, not left inert).
    ///
    /// Only the named profiles (`app::profile::SUPPORTED_PROFILES`) are
    /// offered: each is stepped by a test, and an arbitrary set of omissions is
    /// not.
    pub fn profile(mut self, profile: profile::EngineProfile) -> Self {
        self.profile = Some(profile);
        self
    }

    /// Compose this host for rollback, seating `participants` local
    /// players.
    ///
    /// ADR 0031 deferred rollback-as-a-public-knob deliberately: it is "a far
    /// larger promise than a clock — frozen schema, complete authoritative
    /// baseline, stable participants, deterministic activation, lifecycle
    /// rebasing, confirmation boundaries. Its own slice, its own acceptance
    /// tests." Slice F is that slice; see [`crate::rollback`] for how each of
    /// the six is kept.
    ///
    /// This is the COMPOSITION half only. It selects the GGRS host and freezes
    /// the participant count; it does not start a session, because a session
    /// rebases frame zero onto a world that has to be CONSTRUCTED first. Call
    /// [`crate::rollback::start`] on the built app.
    ///
    ///  `participants` is asked for rather than defaulted. Every path that
    /// guessed it guessed ONE, and the engine ran a rollback oracle over a
    /// single input stream for the week its couch versus mode seated four.
    ///
    /// A public API that reports a topology the running session does not have is worse than one
    /// that refuses, so this refuses.
    #[cfg(feature = "rollback")]
    pub fn rollback(mut self, participants: usize) -> Self {
        let seats = crate::characters::control::SlotControls::MAX_SLOTS;
        if participants == 0 || participants > seats {
            self.draft.conflicts.push(format!(
                "`rollback({participants})` cannot be seated: a session carries \
                 between 1 and {seats} participants. Zero participants is a \
                 session with no input streams to compare, and more than {seats} \
                 is more than the control slots the engine holds."
            ));
            return self;
        }
        self.rollback_participants = Some(participants);
        self
    }

    fn with_face(face: Face) -> Self {
        Self {
            face,
            session: SessionMode::FixedStep,
            rollback_participants: None,
            game_assets: false,
            start_at: None,
            frontend_audio: None,
            manifests: Vec::new(),
            draft: ModuleDraft::default(),
            profile: None,
        }
    }
}

/// The fixed-tick engine group, without what `profile` omits.
fn engine_group(profile: Option<&profile::EngineProfile>) -> crate::engine::PlatformerEnginePlugins {
    match profile {
        Some(profile) => crate::engine::PlatformerEnginePlugins::for_profile(crate::engine::SimulationHost::Fixed60Hz, profile),
        None => crate::engine::PlatformerEnginePlugins::fixed_tick(),
    }
}

/// One experience's declared content, built and ready to register.
///
/// The output of the declaration pass's prepare step.
struct PreparedCast {
    characters:
        Option<crate::characters::actor::character_catalog::registry::CharacterCatalogFragment>,
    audio: Option<crate::audio::catalog::AudioCatalogFragment>,
}

/// Build one experience's cast and silence fragments from its declaration.
///
/// PURE — it reads the draft and touches no `App`. That is what lets its
/// failures be declaration problems rather than half-installed apps, and it is
/// the same prepare/commit split the rollback rebase uses: do the only fallible
/// work first, then commit infallibly.
///
/// Not `insert_resource(CharacterCatalog)`: that would be a second authority on
/// what the cast is, and fragments MERGE, which is what lets several
/// experiences coexist in one composition at all.
fn prepare_declared_cast(
    experience: &ExperienceDraft,
) -> Result<Option<PreparedCast>, Vec<String>> {
    use crate::characters::actor::character_catalog::registry::CharacterCatalogFragment;

    let mut problems = Vec::new();
    let characters = match experience.characters {
        Some(CharacterContent::Ron(ron)) => Some(ron),
        Some(CharacterContent::DeclaredEmpty) => Some(EMPTY_CHARACTER_ROSTER_RON),
        None => None,
    }
    .and_then(|ron| {
        match CharacterCatalogFragment::from_ron(experience.id.clone(), None::<String>, ron) {
            Ok(fragment) => Some(fragment),
            Err(error) => {
                problems.push(format!(
                    "the character roster declared by `{}` did not parse: {error}",
                    experience.id
                ));
                None
            }
        }
    });

    use crate::audio::catalog::AudioCatalogFragment;
    let states_audio = experience.sounds.is_some() || experience.music.is_some();
    if experience.declared_silence && states_audio {
        problems.push(format!("`{}` says `no_audio()` and also states sounds or music", experience.id));
    }
    let audio = if experience.declared_silence {
        Some(AudioCatalogFragment::silent(experience.id.clone()))
    } else {
        states_audio.then(|| {
            AudioCatalogFragment::new(experience.id.clone(), experience.music.clone(), experience.sounds.clone())
        })
    };
    let audio = match audio {
        Some(Ok(fragment)) => Some(fragment),
        Some(Err(error)) => {
            problems.push(format!(
                "the audio that `{}` states was refused: {error}",
                experience.id
            ));
            None
        }
        None => None,
    };

    if !problems.is_empty() {
        return Err(problems);
    }
    if characters.is_none() && audio.is_none() {
        return Ok(None);
    }
    Ok(Some(PreparedCast { characters, audio }))
}

/// The rooms of one game, joined by its doors, or each reason why they do not
/// make a world. None for an experience that states no game.
fn declared_room_set(experience: &ExperienceDraft, default_theme: Option<&str>) -> Result<Option<RoomSet>, Vec<String>> {
    let id = &experience.id;
    let mut rooms = experience.rooms.clone();
    #[allow(unused_mut)]
    let mut links = experience.links.clone();
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    let templates = match &experience.object_templates {
        None => Default::default(),
        Some(file) => file
            .text()
            .map_err(|problem| vec![problem])
            .and_then(|text| crate::world::object_templates::ObjectTemplates::from_ron(&text))
            .map_err(|problems| problems.into_iter().map(|problem| format!("`{id}`: {}: {problem}", file.file)).collect::<Vec<_>>())?,
    };
    // The map file of each room that comes from one.
    #[allow(unused_mut)]
    let mut map_of: std::collections::BTreeMap<String, &'static str> = Default::default();
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    for map in &experience.worlds {
        let assets = experience.game.as_ref().and_then(|game| game.assets.as_deref());
        let (map_rooms, map_links) = rooms_of_map(map, assets, &templates)
            .map_err(|problems| problems.into_iter().map(|problem| format!("`{id}`: {problem}")).collect::<Vec<_>>())?;
        map_of.extend(map_rooms.iter().map(|room| (room.id.clone(), map.file)));
        rooms.extend(map_rooms);
        links.extend(map_links);
    }
    for room in &mut rooms {
        let theme = &mut room.metadata.visual_profile.parallax_theme;
        match theme.as_deref() {
            None => *theme = default_theme.map(str::to_string),
            Some("none") => *theme = None,
            Some(_) => {}
        }
    }
    let Some(game) = &experience.game else {
        let states_rooms = !rooms.is_empty() || !links.is_empty();
        return if states_rooms {
            Err(vec![format!("`{id}` states rooms and no game: call `game(..)`")])
        } else {
            Ok(None)
        };
    };
    let start = match (&game.start.room, rooms.as_slice()) {
        (_, []) => return Err(vec![format!("the game `{id}` has no rooms: call `rooms(..)` or `world(..)`")]),
        (Some(room), _) => room.clone(),
        (None, [only]) => only.id.clone(),
        (None, rooms) => {
            let known: Vec<&str> = rooms.iter().map(|room| room.id.as_str()).collect();
            return Err(vec![format!("`{id}` does not say in which room it starts: name `start.room`. Rooms: {}", known.join(", "))]);
        }
    };
    let unresolved: Vec<String> = crate::world::rooms::unresolved_links(&rooms, &links)
        .iter()
        .map(|link| format!("`{id}`: {link}"))
        .collect();
    if !unresolved.is_empty() {
        return Err(unresolved);
    }
    let unjoined: Vec<String> = crate::world::rooms::unjoined_zones(&rooms, &links)
        .into_iter()
        .filter_map(|door| {
            let file = map_of.get(&door.room)?;
            Some(format!("`{id}`: {file}: {door}; give it a target_room and a target_zone in the map, or join it with `links(..)`"))
        })
        .collect();
    if !unjoined.is_empty() {
        return Err(unjoined);
    }
    RoomSet::try_from_parts(start, rooms, links)
        .map(Some)
        .map_err(|why| vec![format!("`{id}`: {why}")])
}

/// The rooms and the doors of one map file. `assets` is the folder that
/// `game://` reads.
#[cfg(all(feature = "ldtk", feature = "content_pack"))]
fn rooms_of_map(
    map: &crate::content::PackText,
    assets: Option<&str>,
    templates: &crate::world::object_templates::ObjectTemplates,
) -> Result<(Vec<RoomSpec>, Vec<RoomLink>), Vec<String>> {
    use crate::ldtk_map::{LdtkProject, LdtkVocabulary};
    let file = std::path::Path::new(map.file);
    let named = |problem: String| format!("{}: {problem}", map.file);
    let text = map.text().map_err(|problem| vec![problem])?;
    let mut project = LdtkProject::from_json_str(&text).map_err(|problem| vec![named(problem)])?;
    let below_assets = assets.zip(file.parent()).and_then(|(assets, folder)| folder.strip_prefix(assets).ok());
    if let Some(folder) = below_assets.and_then(std::path::Path::to_str) {
        project = project.in_folder(&format!("game://{}/", folder.replace('\\', "/")));
    }
    project.place_objects(templates);
    project
        .to_room_parts(&Default::default(), &LdtkVocabulary::engine())
        .map_err(|problems| problems.into_iter().map(named).collect())
}

/// Lower one declared game into a deferred install.
///
/// Through the SAME `PlatformerExperienceAuthoring` seam a provider plugin
/// would have used — the draft removes the boilerplate, not the authority.
fn experience_installer(experience: &ExperienceDraft, room_set: RoomSet, standard_hud: Option<&crate::platformer::gameplay_presentation::HudDeclaration>) -> Option<CapabilityInstaller> {
    let hud = experience.hud.as_ref().or(standard_hud).cloned().unwrap_or_default();
    let game = experience.game.as_ref()?;
    let id = experience.id.clone();
    let route = experience.gameplay_route.clone()?;
    let label = game.display_title();
    let description = game.summary.clone();
    let starting_character = game.start.character.clone()?;
    let items = ambition_platformer2d_items::starting_bag::PreparedStartingBag(game.start.items.clone());

    Some(Box::new(move |app: &mut App| {
        // The geometry is of the room that the set activates, so the two cannot
        // name different rooms.
        let look = &room_set.activation_spec().metadata.visual_profile;
        let scene = look.backdrop.clone().or_else(|| look.parallax_theme.clone());
        let geometry = crate::engine_core::RoomGeometry(room_set.activation_spec().world.clone());
        let prepared = crate::runtime::PreparedPlatformerSource::new(
            id.clone(),
            room_set,
            geometry,
            crate::session::StartingCharacter::new(starting_character.clone()),
        );
        let authoring = crate::provider::PlatformerExperienceAuthoring::new(
            id.clone(),
            route.clone(),
            label.clone(),
            description.clone(),
            label.clone(),
            crate::provider::AuthoredCatalogFragments::new(starting_character.clone(), id.clone()),
        );
        // The title screen shows the scene of the first room.
        let authoring = match scene.clone() {
            Some(scene) => authoring.with_launcher_look(scene),
            None => authoring,
        };
        authoring.with_defense_presentation(
            ambition_platformer2d_shared_tangle::gameplay_presentation::DefensePresentationPolicy::shared_iframe_blink(),
        )
        .with_hud(hud)
        .with_initial_inventory(std::sync::Arc::new(move |catalog| {
            items.bag(catalog).unwrap_or_else(|problem| {
                bevy::log::error!("{problem}; the session begins with an empty bag");
                Default::default()
            })
        }))
        .install(app, move || prepared.clone());
    }))
}

/// `DefaultPlugins`, configured. Rules 2, 3 and 4.
///
/// Public because a standalone demo shell needs exactly this and nothing else:
/// three demos hand-roll their own `DefaultPlugins` today and each re-derives
/// the disables that [`Display`] documents. A fourth copy would be the leak.
/// The manual-step period for the simulation host this app is running — the ONE
/// answer to *"how much time is one externally-driven `App::update()` worth"*.
///
/// ⛔⛤ THE TWO HOSTS DIFFER BY ONE NANOSECOND AND IT IS NOT COSMETIC.
/// `Time::<Fixed>::from_hz(60.0)` rounds to `16_666_667ns`; GGRS truncates to
/// `16_666_666`. Feeding a GGRS host the rounded value cost a parity fixture 192
/// `update()` calls to reach a state the fixed-tick host reached in 180 — the
/// accumulator gains a tick every few thousand frames.
///
/// ⛔⛔ AND THE CALLER DOES NOT GET TO ANSWER WHICH HOST IT HAS. This briefly took
/// a `rollback: bool`, which moved the arithmetic into one place and left the
/// DECISION scattered — `moveset_takes` passed a literal `true` under a comment
/// admitting the app should know. `SimulationHost` is already a resource and is
/// already the canonical answer; asking it is the difference between one
/// authority and one formula with many opinions about its input.
///
/// `RenderFrame` REFUSES rather than defaulting: that host has no fixed tick at
/// all — it advances with the render frame — so "one update is one tick" is not
/// a promise it can keep, and quietly handing back a 60Hz period would fabricate
/// a guarantee.
pub fn manual_step_period(app: &App) -> Option<std::time::Duration> {
    use crate::runtime::SimulationHost;
    match app
        .world()
        .get_resource::<SimulationHost>()
        .copied()
        .unwrap_or_default()
    {
        SimulationHost::Rollback => Some(host_step_period(app, true)),
        SimulationHost::Fixed60Hz => Some(host_step_period(app, false)),
        SimulationHost::RenderFrame => None,
    }
}

/// THE arithmetic, in one place, for the two hosts that have a fixed tick.
///
/// ⛔ PRIVATE, and reached only through [`manual_step_period`]. Nothing outside
/// this file gets to state which host it has; the resource is the answer.
fn host_step_period(app: &App, rollback: bool) -> std::time::Duration {
    if rollback {
        std::time::Duration::from_nanos(1_000_000_000u64 / crate::runtime::SIM_TICK_HZ as u64)
    } else {
        app.world().resource::<Time<Fixed>>().timestep()
    }
}

/// Put an already-built app under manual stepping, so one `update()` is one
/// simulation tick. Returns the period installed.
///
/// ⭐ FOR ANY APP A DRIVER STEPS, headless or not. Rule 8 calls this for the
/// headless face; an offscreen or windowed app that a driver steps itself wants
/// the same contract and reaches it the same way. Presence of presentation and
/// who owns the clock are INDEPENDENT questions — a GPU capture of a
/// deterministic simulation needs both, which is precisely the case this exists
/// for and the reason it is not gated on a face.
///
/// ⛔ INSTALL BEFORE THE SESSION RUNS. Switching a live rollback host from wall
/// time to manual time leaves whatever the accumulator had already banked, so
/// the first few steps are not one-for-one.
///
/// # Panics
///
/// Under `SimulationHost::RenderFrame`, which cannot honour the contract. A
/// silent no-op would leave a driver stepping by the wall clock while believing
/// otherwise, which is the failure this whole seam exists to end.
pub fn enable_manual_stepping(app: &mut App) -> std::time::Duration {
    let period = manual_step_period(app).expect(
        "manual stepping needs a fixed-tick simulation host; `SimulationHost::RenderFrame` \
         advances with the render frame and cannot promise one tick per update",
    );
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(period));
    period
}

/// Finish the plugins of an app that its caller steps with `App::update()`.
///
/// A runner does this before the first update (`App::run`); `update()` does
/// not. So a stepped app that skips it runs without what a plugin registers in
/// `Plugin::finish`, which is not the composition a player runs. Call it after
/// the last plugin is added: Bevy refuses a plugin added later. It does nothing
/// to an app that is finished.
pub fn finish_stepped_app(app: &mut App) {
    use bevy::app::PluginsState;
    while app.plugins_state() == PluginsState::Adding {
        // The web task pool has one thread and no such tick; Bevy's own
        // runner leaves the call out there too (`run_once`).
        #[cfg(not(target_arch = "wasm32"))]
        bevy::tasks::tick_global_task_pools_on_main_thread();
    }
    if app.plugins_state() == PluginsState::Ready {
        app.finish();
        app.cleanup();
    }
}

/// The threads of a drawn game: Bevy's defaults, with one compute thread.
///
/// The compute pool shares the parallel loops of a frame. With one thread they
/// run where they are called. The loops of a 2D frame are short: to wake a
/// thread for a part of one costs more than the part. Work that is long enough
/// to share, or that no frame waits for, goes to the `AsyncComputeTaskPool`.
pub fn task_pools() -> bevy::app::TaskPoolOptions {
    let mut options = bevy::app::TaskPoolOptions::default();
    options.compute.min_threads = 1;
    options.compute.max_threads = 1;
    options
}

/// Bevy's `DefaultPlugins` less what no game here uses. Every windowed,
/// offscreen and web host starts from this.
///
/// Left out: `AnimationPlugin`. Nothing plays Bevy animation clips (the
/// animators drive sprite frames and rig parts themselves), and its six
/// systems ran every frame with nothing to animate. A game that plays a clip
/// adds the plugin back; an `AnimationPlayer` without it finds no clip assets.
///
/// The gizmo plugins are there, asleep until something draws with them.
///
/// The threads are those of [`task_pools`].
pub fn default_plugins() -> bevy::app::PluginGroupBuilder {
    let plugins = DefaultPlugins.build()
        .disable::<bevy::animation::AnimationPlugin>()
        .set(bevy::app::TaskPoolPlugin { task_pool_options: task_pools() });
    #[cfg(feature = "ambition_render")]
    let plugins = ambition_render::gizmos_on_demand::with_gizmos_on_demand(plugins);
    #[cfg(all(target_arch = "wasm32", feature = "web_platform", feature = "ambition_render"))]
    let plugins = plugins.set(bevy::render::RenderPlugin {
        render_creation: bevy::render::settings::RenderCreation::Automatic(Box::new(
            bevy::render::settings::WgpuSettings {
                // This platform profile uses WebGL2, including on browsers with no WebGPU adapter.
                backends: Some(bevy::render::settings::Backends::GL),
                ..Default::default()
            },
        )),
        ..Default::default()
    });
    plugins
}

/// The window stays open when its monitor goes away.
///
/// Bevy links a window to its monitor with a relationship that despawns the
/// window with the monitor (`HasWindows`, `linked_spawn`). A desktop takes all
/// monitors away for a moment when a locked screen comes back, so the window
/// was despawned and `exit_on_all_closed` ended the game. This takes each link
/// off again. Read the monitor from an observer of `Insert<OnMonitor>`.
#[cfg(feature = "ambition_render")]
pub struct WindowOutlivesMonitorPlugin;

#[cfg(feature = "ambition_render")]
impl Plugin for WindowOutlivesMonitorPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(|link: On<Insert, bevy::window::OnMonitor>, mut commands: Commands| {
            commands.entity(link.entity).remove::<bevy::window::OnMonitor>();
        });
    }
}

#[cfg(feature = "ambition_render")]
pub fn install_windowed_foundation(app: &mut App, title: &str, display: Display) {
    use bevy::window::{ExitCondition, Window, WindowPlugin};

    ambition_asset_manager::library_source::register_sources(app, "assets");
    let window = matches!(display, Display::Window);
    if window {
        app.add_plugins(WindowOutlivesMonitorPlugin);
    }
    let plugins = default_plugins()
        .set(bevy::asset::AssetPlugin {
            file_path: "assets".to_owned(),
            // Runtime assets have no .meta files. A browser probe costs a request.
            meta_check: bevy::asset::AssetMetaCheck::Never,
            ..Default::default()
        })
        .set(WindowPlugin {
            primary_window: window.then(|| Window {
                title: title.to_string(),
                #[cfg(target_arch = "wasm32")]
                canvas: Some("#bevy".to_owned()),
                #[cfg(target_arch = "wasm32")]
                fit_canvas_to_parent: true,
                ..Default::default()
            }),
            // Without a window there is nothing whose closing could mean "quit",
            // so the app exits when its caller says so and not before.
            exit_condition: if window {
                ExitCondition::OnAllClosed
            } else {
                ExitCondition::DontExit
            },
            close_when_requested: window,
            ..Default::default()
        });
    // The probe's span stack rides on the log subscriber (`perf_probe::log_layer`).
    #[cfg(feature = "perf_probe")]
    let plugins = plugins.set(bevy::log::LogPlugin {
        custom_layer: ambition_dev_tools::perf_probe::log_layer,
        ..Default::default()
    });

    match display {
        Display::Window => app.add_plugins(plugins),
        // Rule 3, offscreen half: a REAL backend and a real render graph, with
        // no window in front of it.
        //
        // Disabling `winit` is what removes the window, and it takes the app
        // RUNNER with it — so an offscreen app is stepped by its caller rather
        // than by `run()`. That is the property a capture wants (a burst is
        // exactly as many frames as it asks for) and the trap a consumer falls
        // into (`run()` returns immediately and nothing is ever drawn), which is
        // why this lives here and is written down.
        //
        // The core pipeline and gizmo passes STAY, unlike the no-GPU face
        // below: without them the graph produces no picture, and a capture that
        // reads back an empty texture reports success on a transparent PNG.
        Display::Offscreen => {
            app.add_plugins(windowless_plugins(plugins))
        }
        // Rule 3. A `backends: None` renderer has no RenderApp, and
        // process-global logging / Ctrl+C handlers belong to an executable
        // rather than to a manually stepped fixture.
        Display::NoGpu => {
            use bevy::render::settings::{RenderCreation, WgpuSettings};
            use bevy::render::RenderPlugin;
            let plugins = plugins
                .disable::<bevy::log::LogPlugin>()
                .disable::<bevy::core_pipeline::CorePipelinePlugin>()
                .disable::<bevy::gizmos_render::GizmoRenderPlugin>()
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                        backends: None,
                        ..Default::default()
                    })),
                    ..Default::default()
                });
            // With no backend, Bevy registers the render-sync remove hooks
            // (`CameraPlugin`) and not the resource they write
            // (`PendingSyncEntity`, which `ExtractPlugin` owns), so the despawn
            // of a camera panics. `SyncWorldPlugin` is that resource. Nothing
            // drains it here, so it holds one record for each such despawn
            // (the same fix, with its measurement, is in `ambition_app`'s
            // no-window arm, Q114).
            app.add_plugins(windowless_plugins(plugins)).add_plugins(bevy::render::sync_world::SyncWorldPlugin)
        }
    };

    // Rule 4: after Bevy's StatesPlugin exists, before the sim plugins whose
    // run conditions read the state.
    crate::engine::init_engine_states(app);
    crate::runtime::serialize_main_schedules(app);
}

/// Windowless hosts are stepped by their caller, with no process signal handler.
#[cfg(feature = "ambition_render")]
fn windowless_plugins(plugins: bevy::app::PluginGroupBuilder) -> bevy::app::PluginGroupBuilder {
    #[cfg(any(feature = "desktop_platform", feature = "android_platform", feature = "web_platform"))]
    let plugins = plugins.disable::<bevy::winit::WinitPlugin>();
    #[cfg(not(target_arch = "wasm32"))]
    let plugins = plugins.disable::<bevy::app::TerminalCtrlCHandlerPlugin>();
    plugins
}

/// Declaration-time refusals that no consumer crate can reach.
///
/// These live here rather than in `fixtures/external_consumer` for the reason
/// that fixture states about itself: a consumer test proves what a third party
/// CAN do, and both cases below are things a third party must NOT be able to
/// do. They are also pure draft arithmetic — `try_build` refuses at the
/// declaration pass, before an `App` is touched — so they cost a `App::new()`.
#[cfg(test)]
mod tests {
    use super::*;

    /// A desktop takes its monitors away when a locked screen comes back.
    #[cfg(feature = "ambition_render")]
    #[test]
    fn the_window_stays_when_its_monitor_goes_away() {
        use bevy::window::{Monitor, OnMonitor, Window};

        let window_left = |keep: bool| {
            let mut app = App::new();
            if keep {
                app.add_plugins(WindowOutlivesMonitorPlugin);
            }
            let monitor = app.world_mut().spawn(Monitor {
                name: None,
                physical_width: 1920,
                physical_height: 1080,
                physical_position: IVec2::ZERO,
                refresh_rate_millihertz: None,
                scale_factor: 1.0,
                video_modes: vec![],
            }).id();
            let window = app.world_mut().spawn(Window::default()).id();
            app.world_mut().entity_mut(window).insert(OnMonitor(monitor));
            app.update();
            app.world_mut().despawn(monitor);
            app.update();
            app.world().get::<Window>(window).is_some()
        };
        assert!(!window_left(false), "Bevy keeps the window now: the plugin has no more work");
        assert!(window_left(true));
    }


    /// Well-formed: declares its own experience and every required route.
    struct FirstGame;
    impl GameModule for FirstGame {
        fn manifest(&self) -> ModuleManifest {
            ModuleManifest::new("first")
        }
        fn define(&self, module: &mut ModuleDraft) {
            module
                .experience("first")
                .launcher_route("home")
                .gameplay_route("first/play");
        }
    }

    /// A window that no key can move is refused, and the refusal names the ways out.
    #[cfg(all(feature = "input", feature = "ambition_render", feature = "rollback"))]
    #[test]
    fn a_window_with_no_controls_is_refused_and_a_game_can_state_them() {
        struct Says(fn(&mut ModuleDraft));
        impl GameModule for Says {
            fn manifest(&self) -> ModuleManifest {
                ModuleManifest::new("says")
            }
            fn define(&self, module: &mut ModuleDraft) {
                (self.0)(module);
            }
        }
        let asks = |app: PlatformerApp| match app.mount(FirstGame).try_build() {
            Err(error) if error.stage == CompositionStage::Declaration => error.to_string(),
            _ => String::new(),
        };
        let refused = asks(PlatformerApp::windowed("mute"));
        assert!(refused.contains("no controls") && refused.contains("StandardGame") && refused.contains("no_controls()"), "{refused}");
        // Each of these has another problem, so nothing opens a window here.
        let broken = |says: fn(&mut ModuleDraft)| asks(PlatformerApp::windowed("broken").rollback(0).mount(Says(says)));
        for says in [
            (|m: &mut ModuleDraft| { m.no_controls(); }) as fn(&mut ModuleDraft),
            |m| { m.controls(Default::default()); },
            |m| { m.defaults(GameDefaults::default().controls(Default::default())); },
        ] {
            let error = broken(says);
            assert!(!error.is_empty() && !error.contains("no controls"), "{error}");
        }
        let twice = broken(|m| { m.no_controls().controls(Default::default()); });
        assert!(twice.contains("state the controls"), "{twice}");
    }

    /// A game whose rooms do not join is refused when it is declared, with one
    /// line for each fault.
    #[test]
    fn a_game_with_a_wrong_start_room_or_door_is_refused_by_name() {
        struct Cave(&'static str, (&'static str, &'static str));
        impl GameModule for Cave {
            fn define(&self, module: &mut ModuleDraft) {
                let room = |id: &str| RoomSpec::new(id, crate::world::prelude::AuthoredWorld::new(id, Default::default(), Default::default(), Vec::new()));
                module
                    .game(GameDescription::new("coin_cave", "").start(self.0, "hero"))
                    .rooms([room("cave"), room("exit")])
                    .links([RoomLink::one_way(self.1, ("exit", "west"))]);
            }
        }
        let refused = |cave: Cave| PlatformerApp::headless().mount(cave).try_build().expect_err("a broken world").to_string();
        let door = refused(Cave("cave", ("cellar", "east")));
        assert!(door.contains("cellar") && door.contains("exit:west"), "{door}");
        struct Lost;
        impl GameModule for Lost {
            fn define(&self, module: &mut ModuleDraft) {
                let room = RoomSpec::new("cave", crate::world::prelude::AuthoredWorld::new("cave", Default::default(), Default::default(), Vec::new()));
                module.game(GameDescription::new("coin_cave", "").start("cavern", "hero")).rooms([room]);
            }
        }
        let start = PlatformerApp::headless().mount(Lost).try_build().expect_err("an unknown start room").to_string();
        assert!(start.contains("cavern") && start.contains("cave"), "{start}");
    }

    /// A map file gives a game its rooms and the door between them, and a
    /// problem in it is told with the name of the file.
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    #[test]
    fn a_game_takes_its_rooms_from_a_map_file() {
        use crate::content::PackText;
        let level = |id: &str, x: i32| format!(
            r#"{{"identifier": "{id}", "iid": "{id}", "worldX": {x}, "worldY": 0, "pxWid": 320, "pxHei": 240,
                "fieldInstances": [{{"__identifier": "activeArea", "__value": "{id}"}}],
                "layerInstances": [{{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [
                    {{"__identifier": "PlayerStart", "iid": "{id}_start", "px": [160, 200], "width": 16, "height": 16, "fieldInstances": []}}]}}]}}"#
        );
        let map = format!(r#"{{"jsonVersion": "1.5.3", "levels": [{}, {}]}}"#, level("cave", 0), level("exit", 640));
        // The cave has one object of a template.
        let map = map.replacen(
            r#""entityInstances": ["#,
            r#""entityInstances": [{"__identifier": "Object", "iid": "o", "px": [32, 200], "width": 32, "height": 32,
                "fieldInstances": [{"__identifier": "id", "__value": "crates"}, {"__identifier": "template", "__value": "shelf"}]},"#,
            1,
        );
        struct Cave(String);
        impl GameModule for Cave {
            fn define(&self, module: &mut ModuleDraft) {
                let map: &'static str = self.0.clone().leak();
                module
                    .game(GameDescription::new("coin_cave", "").start("exit", "hero"))
                    .world(PackText { file: "/game/assets/worlds/cave.ldtk", embedded: Some(map) })
                    .object_templates(PackText {
                        file: "/game/assets/worlds/object_templates.ron",
                        embedded: Some(r#"{"shelf": (size: (32, 32), parts: {"top": (noun: "Solid", at: (0, 0), size: (32, 8))})}"#),
                    });
            }
        }
        let rooms = |cave: Cave| {
            let mut draft = ModuleDraft::default();
            cave.define(&mut draft);
            declared_room_set(&draft.experiences[0], None)
        };
        let set = rooms(Cave(map)).expect("the map is a world").expect("a game has rooms");
        assert_eq!(set.activation_spec().id, "exit");
        assert_eq!(set.rooms().len(), 2);
        let cave = set.rooms().iter().find(|room| room.id == "cave").expect("the cave");
        assert!(cave.world.blocks.iter().any(|block| block.aabb.max.y - block.aabb.min.y == 8.0), "the shelf of the object stands in the cave");
        let broken = rooms(Cave("{".into())).expect_err("a broken map").join("\n");
        assert!(broken.contains("cave.ldtk"), "{broken}");
    }

    /// One part has one owner.
    #[test]
    fn two_modules_cannot_both_take_one_part() {
        struct Own(&'static str);
        impl GameModule for Own {
            fn manifest(&self) -> ModuleManifest {
                ModuleManifest::new(self.0)
            }
            fn define(&self, module: &mut ModuleDraft) {
                module.without(Part::Pause);
            }
        }
        let refused = PlatformerApp::headless().mount(Own("one")).mount(Own("two")).try_build().expect_err("two owners").to_string();
        assert!(refused.contains("`one` and `two`") && refused.contains("Pause"), "{refused}");
    }

    /// A door of a map that no link and no field joins is refused, with its
    /// file, its room and its name. `links(..)` joins one.
    #[cfg(all(feature = "ldtk", feature = "content_pack"))]
    #[test]
    fn a_door_of_a_map_that_nothing_joins_is_refused() {
        use crate::content::PackText;
        const MAP: &str = r#"{"jsonVersion": "1.5.3", "levels": [{"identifier": "cave", "iid": "cave", "worldX": 0, "worldY": 0, "pxWid": 320, "pxHei": 240,
            "fieldInstances": [{"__identifier": "activeArea", "__value": "cave"}],
            "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": [
                {"__identifier": "PlayerStart", "iid": "start", "px": [160, 200], "width": 16, "height": 16, "fieldInstances": []},
                {"__identifier": "LoadingZone", "iid": "door", "px": [0, 100], "width": 24, "height": 120, "fieldInstances": [
                    {"__identifier": "id", "__value": "west"}, {"__identifier": "activation", "__value": "EdgeExit"}]}]}]}]}"#;
        let set = |links: &[RoomLink]| {
            let mut draft = ModuleDraft::default();
            draft
                .game(GameDescription::new("coin_cave", "").start("cave", "hero"))
                .world(PackText { file: "/game/assets/worlds/cave.ldtk", embedded: Some(MAP) })
                .links(links.to_vec());
            declared_room_set(&draft.experiences[0], None)
        };
        let refused = set(&[]).expect_err("nothing joins the door").join("\n");
        assert!(refused.contains("cave.ldtk") && refused.contains("'west'") && refused.contains("'cave'"), "{refused}");
        assert!(set(&[RoomLink::one_way(("cave", "west"), ("cave", "west"))]).is_ok());
    }

    /// The hazard, as a module: it routes without ever naming an experience.
    struct SecondGameThatForgot;
    impl GameModule for SecondGameThatForgot {
        fn manifest(&self) -> ModuleManifest {
            ModuleManifest::new("second")
        }
        fn define(&self, module: &mut ModuleDraft) {
            module.gameplay_route("second/play");
        }
    }

    /// ⭐ A PROFILE REFUSES, AT COMPOSITION, A PACK THAT NEEDS WHAT IT OMITS
    /// (SDK-GAME SG3, Q146). A module ships a pack that requires the cutscene
    /// capability. Under `WORLD_WITHOUT_CUTSCENES` the composition is refused
    /// at declaration with `missing-capability`. The control: with no profile
    /// the same pack passes declaration. That the profile installs none of
    /// what it omits is Outlander's witness (`a_reduced_profile_omits_...`).
    #[cfg(feature = "content_pack")]
    #[test]
    fn a_profile_refuses_a_pack_that_needs_a_capability_it_omits() {
        use crate::app::profile::WORLD_WITHOUT_CUTSCENES;
        static NEEDS_CUTSCENES: crate::content::EmbeddedPack = crate::content::EmbeddedPack::new(
            r#"(id: "needs_cutscenes", version: "1.0.0", namespace: "profile_test", requires: ["cutscene"], sources: [])"#,
            &[],
        );
        struct ShipsAPack;
        impl GameModule for ShipsAPack {
            fn manifest(&self) -> ModuleManifest {
                ModuleManifest::new("ships_a_pack")
            }
            fn define(&self, module: &mut ModuleDraft) {
                module
                    .experience("ships_a_pack")
                    .launcher_route("home")
                    .gameplay_route("ships_a_pack/play")
                    .content_pack(&NEEDS_CUTSCENES);
            }
        }

        let refused = PlatformerApp::headless()
            .profile(WORLD_WITHOUT_CUTSCENES)
            .mount(ShipsAPack)
            .try_build()
            .expect_err("a profile without cutscenes admitted a pack that requires them");
        assert_eq!(refused.stage, CompositionStage::Declaration);
        let message = refused.to_string();
        assert!(
            message.contains("module `ships_a_pack` declares a content pack this composition cannot admit")
                && message.contains("cutscene"),
            "the refusal must name the module and the capability: {message}"
        );

        // The control: with every capability, the same pack is admitted. This
        // module is not playable, so the composition still fails, later and
        // for that reason only.
        let later = PlatformerApp::headless()
            .mount(ShipsAPack)
            .try_build()
            .expect_err("the module declares no game");
        if cfg!(feature = "ambition_cutscene_playback") {
            assert!(
                later.stage == CompositionStage::Assembly && !later.to_string().contains("content pack"),
                "control: a full composition refused the pack: {later}"
            );
        } else {
            // A build that does not select playback installs none, whatever
            // the profile: the cutscene schema is still registered, and the
            // pack is refused as it is under the profile.
            assert!(
                later.stage == CompositionStage::Declaration && later.to_string().contains("cutscene"),
                "a build without cutscene playback admitted a pack that requires it: {later}"
            );
        }
    }

    /// A module cannot modify the experience the PREVIOUS module declared.
    ///
    /// Deterministic, and with no diagnostic anywhere.
    #[test]
    fn a_module_that_routes_before_declaring_an_experience_is_refused() {
        let refused = PlatformerApp::headless()
            .mount(FirstGame)
            .mount(SecondGameThatForgot)
            .try_build()
            .expect_err(
                "a module that never named an experience must not silently \
                 edit the previous module's",
            );

        assert_eq!(refused.stage, CompositionStage::Declaration);
        let message = refused.to_string();
        assert!(
            message.contains("`second` declared a gameplay route before naming an experience"),
            "the refusal must name the module that forgot: {message}"
        );
        //  Non-vacuity: the FIRST module's identical call is fine, so the
        // refusal is about the boundary rather than about the method.
        assert!(
            !message.contains("`first` declared"),
            "the well-formed module was blamed too: {message}"
        );
    }

    /// A roster that does not parse is refused BEFORE the `App` is touched.
    ///
    /// The prepare step moved to the declaration pass.
    ///
    /// The `install_into` form is what makes this observable: the consumer owns
    /// the `App`, so "was anything installed" is a question it can ask.
    #[test]
    fn a_roster_that_does_not_parse_is_refused_before_anything_is_installed() {
        struct MalformedRoster;
        impl GameModule for MalformedRoster {
            fn manifest(&self) -> ModuleManifest {
                ModuleManifest::new("malformed")
            }
            fn define(&self, module: &mut ModuleDraft) {
                module
                    .experience("malformed")
                    .launcher_route("home")
                    .gameplay_route("malformed/play")
                    .characters("this is not a catalog");
            }
        }

        let mut app = App::new();
        let refused = PlatformerApp::headless()
            .mount(MalformedRoster)
            .install_into(&mut app)
            .expect_err("a roster that does not parse must refuse");

        assert_eq!(
            refused.stage,
            CompositionStage::Declaration,
            "the parse is pure, so its failure belongs to the pass that runs \
             before any mutation: {refused}"
        );
        assert!(
            refused.to_string().contains("did not parse"),
            "the refusal must say what was wrong with the roster: {refused}"
        );
        //  the half that makes the stage mean anything. A `Declaration`
        // refusal claims nothing was installed; this asks the `App`.
        assert!(
            !app.is_plugin_added::<bevy::asset::AssetPlugin>(),
            "the composition refused at the declaration stage and had still \
             installed the Bevy foundation into the consumer's App"
        );

        // NON-VACUITY, and the control that makes the assertion above mean
        // something: a refusal from the ASSEMBLY pass has installed the
        // foundation, because assembly is defined as the pass that needs the
        // built App. `FirstGame` declares a route no capability registers, which
        // is exactly that kind of check.
        let mut assembled = App::new();
        let assembly_refusal = PlatformerApp::headless()
            .mount(FirstGame)
            .install_into(&mut assembled)
            .expect_err("a route nothing registers must refuse");
        assert_eq!(assembly_refusal.stage, CompositionStage::Assembly);
        assert!(
            assembled.is_plugin_added::<bevy::asset::AssetPlugin>(),
            "an assembly-stage refusal is supposed to have built the App it \
             refused on — if it has not, the check above proves nothing"
        );
    }

    /// A capability's semantic action reaches the composition's registry,
    /// offered by its plugin, beside the engine's own vocabulary and without
    /// editing a closed enum.
    ///
    /// `InputAction` is leafwing's concrete `Actionlike` and cannot grow a
    /// variant from outside. This is the open half arriving where a prompt, a
    /// help screen or a rebind UI can ask ONE question.
    #[test]
    fn a_capabilitys_action_lands_in_the_compositions_registry() {
        use ambition_input::{
            ActionControlKind, InstalledActions, SemanticActionDef, SemanticActionId,
            GAMEPLAY_CONTEXT,
        };

        const GRAPPLE: &[SemanticActionDef] = &[SemanticActionDef {
            id: SemanticActionId("grapple"),
            capability: "traversal",
            kind: ActionControlKind::Button,
            contexts: &[GAMEPLAY_CONTEXT],
            doc: "Fire the grapple",
        }];

        struct Traversal;
        impl Plugin for Traversal {
            fn build(&self, app: &mut App) {
                use ambition_input::OfferActions as _;
                app.offer_actions(GRAPPLE);
            }
        }

        struct TraversalModule;
        impl GameModule for TraversalModule {
            fn manifest(&self) -> ModuleManifest {
                ModuleManifest::new("traversal")
            }
            fn define(&self, module: &mut ModuleDraft) {
                module
                    .experience("traversal")
                    .launcher_route("home")
                    .gameplay_route("traversal/play");
                module.capability(Traversal);
            }
        }

        let mut app = App::new();
        // The composition refuses later (no capability registers the route),
        // which is fine: the registry is built BEFORE that, and what this test
        // is about is whether the action arrived.
        let _ = PlatformerApp::headless()
            .mount(TraversalModule)
            .install_into(&mut app);

        let installed = app
            .world()
            .get_resource::<InstalledActions>()
            .expect("the composition builds an action registry");
        assert_eq!(
            installed
                .get(SemanticActionId("grapple"))
                .map(|d| d.capability),
            Some("traversal"),
            "a capability's action is in the composition's vocabulary"
        );
        assert!(
            installed.get(SemanticActionId("jump")).is_some(),
            "and the engine's own vocabulary is there too, unasked"
        );
        assert!(
            installed
                .for_context(GAMEPLAY_CONTEXT)
                .any(|d| d.id.0 == "grapple"),
            "so ONE question answers what may be pressed here, for both"
        );
    }

    ///  two owners for one action id is a composition refusal, for the same
    /// reason an ambiguous content schema is: letting it through means the
    /// winner is decided by iteration order.
    #[test]
    fn two_capabilities_claiming_one_action_refuse_the_composition() {
        use ambition_input::{
            ActionControlKind, SemanticActionDef, SemanticActionId, GAMEPLAY_CONTEXT,
        };

        const STOLEN: &[SemanticActionDef] = &[SemanticActionDef {
            id: SemanticActionId("jump"),
            capability: "traversal",
            kind: ActionControlKind::Button,
            contexts: &[GAMEPLAY_CONTEXT],
            doc: "a second jump",
        }];

        struct SecondJump;
        impl Plugin for SecondJump {
            fn build(&self, app: &mut App) {
                use ambition_input::OfferActions as _;
                app.offer_actions(STOLEN);
            }
        }

        struct Thief;
        impl GameModule for Thief {
            fn manifest(&self) -> ModuleManifest {
                ModuleManifest::new("thief")
            }
            fn define(&self, module: &mut ModuleDraft) {
                module
                    .experience("thief")
                    .launcher_route("home")
                    .gameplay_route("thief/play");
                module.capability(SecondJump);
            }
        }

        let mut app = App::new();
        let refused = PlatformerApp::headless()
            .mount(Thief)
            .install_into(&mut app)
            .expect_err("`jump` is the platformer's");
        let message = refused.to_string();
        assert!(
            message.contains("jump") && message.contains("traversal") && message.contains("platformer"),
            "the refusal names the action and BOTH claimants: {message}"
        );
    }

    /// A participant count no session can seat is refused at composition.
    #[test]
    fn a_participant_count_the_session_cannot_seat_is_refused() {
        let seats = crate::characters::control::SlotControls::MAX_SLOTS;
        for count in [0, seats + 1] {
            let refused = PlatformerApp::headless()
                .rollback(count)
                .mount(FirstGame)
                .try_build()
                .expect_err("an unseatable participant count must refuse");
            let message = refused.to_string();
            assert!(
                message.contains(&format!("`rollback({count})` cannot be seated")),
                "the refusal must name the count it rejected: {message}"
            );
        }
        // Non-vacuity: a count in range is accepted and travels with the
        // composition. Read off the draft rather than by building, because
        // building a rollback host is a whole engine and this is arithmetic.
        let composed = PlatformerApp::headless().rollback(seats).mount(FirstGame);
        assert!(
            composed.draft.conflicts.is_empty(),
            "a legal participant count was refused: {:?}",
            composed.draft.conflicts
        );
        assert_eq!(composed.rollback_participants, Some(seats));
    }
}
