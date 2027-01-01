//! ⭐ A RUNNING DEMO PLAYS AN EDIT TO ITS OWN PACK, with no Rust build and no
//! restart.
//!
//! A game whose [`EmbeddedPack`] is read off disk (a build without the crate's
//! `static_content` feature) adds [`EmbeddedPackReloadPlugin`]. The plugin
//! looks at `pack.ron` and at each source it declares. When a file changes, it
//! compiles the pack again from disk and stages the result. Between two
//! sessions it publishes the staged generation, and every later
//! [`EmbeddedPack::prepared`] reads it.
//!
//! The rules of the road:
//!
//! - A pack that does not compile is refused, with the file and the field
//!   named, and the running pack stays.
//! - A save that changes no content publishes nothing.
//! - The game names the schemas it reads where it uses them (`live`), and the
//!   schemas it read once at start but can state again (`restated`: each
//!   owner's product, admitted again from the new generation). A change to
//!   another schema is refused: the game read that schema once when it
//!   started (its cast, its move tables, its audio), so a publication would
//!   give a mix of two generations. Restart to play that edit.
//! - A publication is all of its owners or none: every affected product is
//!   admitted from the candidate before the pack is selected, and one
//!   refusal keeps the running pack and every product.
//! - Nothing is published while a route is preparing a session. Between
//!   sessions each admitted change is published. Inside a session only a
//!   change to `live` schemas is, and only where the rollback timeline allows
//!   it (`mechanical_mutation_boundary`): with no timeline at once, with a
//!   timeline this host owns at once and the timeline is rebased in the same
//!   step, and with any other timeline at the session's end. A restated
//!   schema waits for the session's end: the session's bodies and rows were
//!   built from it.
//!
//! Ambition's own pack has a fuller road (`ambition_content::reload`): it
//! publishes into a live session at a rollback boundary. This road is for the
//! demo packs, whose rules are read through a `static`.

use bevy::prelude::*;

use super::{changed_domains, EmbeddedPack, PreparedContentPack};

/// Frames between two looks at the files. A stat per file is cheap, and a
/// third of a second is less than the time to change from an editor to the
/// game.
const POLL_FRAMES: u32 = 20;

/// Watch `pack`'s files and publish each admitted edit (see the module's
/// rules for when).
///
/// `live` are the schemas the game reads where it uses them, each through
/// `pack.prepared()` at that time. `restated` are the products it built once
/// at start, each with the schemas it reads and how it is admitted again
/// ([`Restater`]). With an embedded pack it adds nothing.
///
/// Add it where the game reads the pack: a second add of one pack adds its
/// schemas to the same watch, so the code that reads a schema at start can
/// give its restater beside that read. A host of several demos watches each
/// pack.
#[derive(Clone)]
pub struct EmbeddedPackReloadPlugin {
    pub pack: &'static EmbeddedPack,
    pub live: &'static [&'static str],
    pub restated: Vec<Restater>,
}

/// An owner's product the game built once at start from some of the pack's
/// schemas, and how to build it again.
///
/// A publication prepares every affected owner from the candidate before it
/// changes anything: each preparation reads the World and admits its product
/// or refuses it. Only when all of them admit is the pack selected and each
/// [`Commit`] run, so a refusal leaves the old pack and every product as they
/// were.
#[derive(Clone)]
pub struct Restater {
    /// The schemas the product is read from. An edit to any of them prepares
    /// it once, however many of them changed.
    pub schemas: Vec<&'static str>,
    /// Admit the product from the candidate generation, changing nothing.
    pub prepare: std::sync::Arc<dyn Fn(&World, &PreparedContentPack) -> Result<Commit, String> + Send + Sync>,
}

/// An admitted product's installation. It runs after the candidate is
/// selected, with that generation, and it cannot refuse.
pub type Commit = Box<dyn FnOnce(&mut World, &PreparedContentPack) + Send>;

impl EmbeddedPackReloadPlugin {
    /// The pack's `room_rules`, declared in `scope` once at start
    /// (`declare_room_rules`), stated again at each publication that changes
    /// them.
    pub fn room_rules(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::combat::room_rules::{lowered_room_rules, restate_room_rules, ROOM_RULES_SCHEMA};
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(ROOM_RULES_SCHEMA, move |world, pack| {
                restate_room_rules(world, scope, lowered_room_rules(pack));
            })],
        }
    }
}

impl EmbeddedPackReloadPlugin {
    /// The pack's `game_look`, stated for `scope` once at start
    /// (`state_game_look`), stated again at each publication that changes it.
    pub fn game_look(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::world::game_look::{state_game_look, GameLook, GAME_LOOK_SCHEMA};
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(GAME_LOOK_SCHEMA, move |world, pack| {
                state_game_look(world, scope, ambition_content_pack::lowered_rules::<GameLook>(pack, GAME_LOOK_SCHEMA));
            })],
        }
    }

    /// The pack's `hud`, stated for `route` once at start (`state_hud`),
    /// stated again at each publication that changes it. A file that names a
    /// value or a condition that this game does not have is refused.
    pub fn hud(pack: &'static EmbeddedPack, route: &'static str) -> Self {
        use crate::platformer::gameplay_presentation::{HudDeclarationCatalog, HudFile, HUD_SCHEMA};
        Self {
            pack,
            live: &[],
            restated: vec![Restater {
                schemas: vec![HUD_SCHEMA],
                prepare: std::sync::Arc::new(move |world, pack| {
                    let file = ambition_content_pack::lowered_rules::<HudFile>(pack, HUD_SCHEMA).cloned().unwrap_or_default();
                    let hud = file.declaration();
                    let problems = crate::runtime::hud_values::hud_problems(world, &hud);
                    if !problems.is_empty() {
                        return Err(problems.join("; "));
                    }
                    Ok(Box::new(move |world: &mut World, _: &PreparedContentPack| {
                        world.resource_mut::<HudDeclarationCatalog>().restate(route, Some(hud));
                    }))
                }),
            }],
        }
    }

    /// The pack's `panels`, stated for `scope` once at start
    /// (`state_panels`), stated again at each publication that changes them.
    /// A file that names an item, a condition or a command that this game does
    /// not have is refused.
    pub fn panels(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::world::panels::{PanelFile, PANELS_SCHEMA};
        use crate::world::scoped_rules::DeclaredRules;
        Self {
            pack,
            live: &[],
            restated: vec![Restater {
                schemas: vec![PANELS_SCHEMA],
                prepare: std::sync::Arc::new(move |world, pack| {
                    let file = ambition_content_pack::lowered_rules::<PanelFile>(pack, PANELS_SCHEMA).cloned();
                    let problems = file.as_ref().map(|file| crate::runtime::panels::panel_problems(world, file)).unwrap_or_default();
                    if !problems.is_empty() {
                        return Err(problems.join("; "));
                    }
                    Ok(Box::new(move |world: &mut World, _: &PreparedContentPack| {
                        world.get_resource_or_init::<DeclaredRules<PanelFile>>().restate(scope, file);
                    }))
                }),
            }],
        }
    }

    /// The pack's `ui_theme`, stated for `scope` once at start
    /// (`state_ui_theme`), stated again at each publication that changes it.
    pub fn ui_theme(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::world::ui_theme::{state_ui_theme, AuthoredUiTheme, UI_THEME_SCHEMA};
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(UI_THEME_SCHEMA, move |world, pack| {
                state_ui_theme(world, scope, ambition_content_pack::lowered_rules::<AuthoredUiTheme>(pack, UI_THEME_SCHEMA));
            })],
        }
    }

    /// The pack's `area_cards`, stated for `scope` once at start
    /// (`state_area_cards`), stated again at each publication that changes them.
    pub fn area_cards(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::world::area_cards::{state_area_cards, AreaCardRow, AREA_CARDS_SCHEMA};
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(AREA_CARDS_SCHEMA, move |world, pack| {
                state_area_cards(world, scope, ambition_content_pack::lowered_rules::<Vec<AreaCardRow>>(pack, AREA_CARDS_SCHEMA));
            })],
        }
    }

    /// The pack's `portal_rules`, stated again at each publication that changes them.
    pub fn portal_rules(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::world::portal_rules::{state_portal_rules, PortalRules, PORTAL_RULES_SCHEMA};
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(PORTAL_RULES_SCHEMA, move |world, pack| {
                state_portal_rules(world, scope, ambition_content_pack::lowered_rules::<PortalRules>(pack, PORTAL_RULES_SCHEMA));
            })],
        }
    }

    /// The pack's `looks` and its look shaders, stated for `scope` once at
    /// start (`state_looks`), stated again at each publication that changes
    /// one of them.
    pub fn looks(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::world::looks::{state_looks, LookFile, LookShaders, LOOKS_SCHEMA, LOOK_SHADER_SCHEMA};
        Self {
            pack,
            live: &[],
            restated: vec![Restater {
                schemas: vec![LOOKS_SCHEMA, LOOK_SHADER_SCHEMA],
                prepare: std::sync::Arc::new(move |_, _| {
                    Ok(Box::new(move |world: &mut World, pack: &PreparedContentPack| {
                        state_looks(world, scope, ambition_content_pack::lowered_rules::<LookFile>(pack, LOOKS_SCHEMA),
                            ambition_content_pack::lowered_rules::<LookShaders>(pack, LOOK_SHADER_SCHEMA));
                    }))
                }),
            }],
        }
    }

    /// The pack's `particle_looks`, declared in `scope` once at start
    /// (`declare_particle_looks`), stated again at each publication that
    /// changes them.
    pub fn particle_looks(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(ambition_vfx::cue::SCHEMA, move |world, pack| {
                super::publish_particle_looks(world, scope, pack);
            })],
        }
    }

    /// `experience`'s launcher words, which its authoring read once at start
    /// from the pack's shown text `text_schema`, stated again at each
    /// publication that changes the text ([`restate_launcher_words_from_text`]).
    pub fn launcher_words(pack: &'static EmbeddedPack, text_schema: &'static str, experience: &'static str) -> Self {
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(text_schema, move |world, pack| {
                restate_launcher_words_from_text(world, pack, text_schema, experience);
            })],
        }
    }
}

/// State `experience`'s launcher row and preparation label again from the
/// lines `launcher.label`, `launcher.description` and `launcher.preparing` of
/// `pack`'s shown text `text_schema`: the launcher draws its rows from the
/// experience registry and the next preparation names itself from the route
/// catalog, so the edited words are shown without a restart. A pack without
/// the text keeps the running words (an authoring that reads them at start
/// refuses such a pack there).
pub fn restate_launcher_words_from_text(
    world: &mut World,
    pack: &PreparedContentPack,
    text_schema: &str,
    experience: &str,
) {
    let Some(text) = super::lowered_shown_text(pack, text_schema) else {
        return;
    };
    crate::game_shell::restate_launcher_words(
        world,
        &crate::game_shell::ShellExperienceId::new(experience),
        text.line("launcher.label"),
        text.line("launcher.description"),
        text.line("launcher.preparing"),
    );
}

impl EmbeddedPackReloadPlugin {
    /// The pack's `fighter_brain_ladder`, declared in `scope` once at start,
    /// stated again at each publication that changes it. A pack that no
    /// longer states a ladder removes the declaration: its fighters then play
    /// the engine floor.
    pub fn fighter_ladder(pack: &'static EmbeddedPack, scope: crate::world::scoped_rules::RulesScope) -> Self {
        use crate::combat::brain::fighter::content_schema::{lowered_fighter_brain_ladder, FIGHTER_BRAIN_LADDER_SCHEMA};
        use crate::world::scoped_rules::DeclaredRules;
        Self {
            pack,
            live: &[],
            restated: vec![Restater::new(FIGHTER_BRAIN_LADDER_SCHEMA, move |world, pack| {
                world
                    .get_resource_or_insert_with(DeclaredRules::<crate::characters::brain::fighter::FighterBrainLadder>::default)
                    .restate(scope, lowered_fighter_brain_ladder(pack).cloned());
            })],
        }
    }
}

impl EmbeddedPackReloadPlugin {
    /// The pack's `prop_sheets`, registered once at start
    /// (`register_prop_sheet_rows`), restated at each publication that
    /// changes them; their sheets are loaded again.
    pub fn prop_sheets(pack: &'static EmbeddedPack, world_provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::prop_sheets(world_provider)] }
    }

    /// The pack's `platform_looks`, stated once at start as `provider`'s
    /// (`state_platform_looks`), stated again at each publication that
    /// changes them. The looks know which kinds are `provider`'s.
    #[cfg(feature = "ambition_render")]
    pub fn platform_looks(pack: &'static EmbeddedPack, provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::platform_looks(provider)] }
    }

    /// The pack's `projectile_visuals`, stated once at start as `provider`'s
    /// (`state_projectile_looks`), stated again at each publication that
    /// changes them. The catalog knows which looks are `provider`'s.
    pub fn projectile_looks(pack: &'static EmbeddedPack, provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::projectile_looks(provider)] }
    }

    /// The pack's `cutscene_library`, stated once at start as `provider`'s
    /// (`CutsceneLibrary::state`), stated again at each publication that
    /// changes it. Another provider's scripts stay.
    pub fn cutscenes(pack: &'static EmbeddedPack, provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::cutscenes(provider)] }
    }

    /// The pack's `music_registry` and `sfx_registry`, registered once at
    /// start as `provider`'s audio fragment (`PackAudio::register`), published
    /// again at each publication that changes them.
    pub(crate) fn audio(pack: &'static EmbeddedPack, provider: impl Into<std::sync::Arc<str>>) -> Self {
        let provider: std::sync::Arc<str> = provider.into();
        use crate::audio::content_schema::{
            lowered_music_registry, lowered_sfx_registry, MUSIC_REGISTRY_SCHEMA, SFX_REGISTRY_SCHEMA,
        };
        // One product from both registries: an edit to both prepares it once.
        // A registry the pack does not state is not read.
        let stated = &pack.prepared().schemas;
        let schemas: Vec<&'static str> = [MUSIC_REGISTRY_SCHEMA, SFX_REGISTRY_SCHEMA]
            .into_iter()
            .filter(|schema| stated.keys().any(|stated| stated.0 == *schema))
            .collect();
        if schemas.is_empty() {
            return Self { pack, live: &[], restated: Vec::new() };
        }
        let prepare = move |world: &World, pack: &PreparedContentPack| -> Result<Commit, String> {
            let Some(registry) = world.get_resource::<crate::audio::catalog::AudioCatalogRegistry>() else {
                return Ok(Box::new(|_: &mut World, _: &PreparedContentPack| {}));
            };
            let revised = registry
                .with_replaced(&provider, lowered_music_registry(pack).cloned(), lowered_sfx_registry(pack).cloned())
                .map_err(|problem| format!("the audio of `{provider}` refuses it: {problem}"))?;
            let provider = provider.clone();
            Ok(Box::new(move |world: &mut World, _: &PreparedContentPack| {
                crate::audio::catalog::publish_revised_audio(world, &provider, revised);
            }))
        };
        Self { pack, live: &[], restated: vec![Restater { schemas, prepare: std::sync::Arc::new(prepare) }] }
    }

    /// The pack's `script_tables`, stated once at start as `provider`'s
    /// (`state_script_tables`), stated again at each publication that changes
    /// them. A call reads the new rows from the next tick.
    pub fn script_tables(pack: &'static EmbeddedPack, provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::script_tables(provider)] }
    }

    /// The pack's `held_items`, stated once at start as `provider`'s
    /// (`state_held_items`), stated again at each publication that changes
    /// them. An item in a hand keeps the row it was picked up with.
    pub fn held_items(pack: &'static EmbeddedPack, provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::held_items(provider)] }
    }

    /// The pack's `held_item_art`, stated once at start as `provider`'s
    /// (`state_held_item_art`), stated again at each publication that changes
    /// it.
    pub fn held_item_art(pack: &'static EmbeddedPack, provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::held_item_art(provider)] }
    }

    /// The pack's `world_item_art`, stated once at start as `provider`'s
    /// (`state_world_item_art`), stated again at each publication that changes
    /// it; the render layer resolves the changed manifest again. The manifest
    /// knows which entries are `provider`'s.
    pub fn world_item_art(pack: &'static EmbeddedPack, provider: &'static str) -> Self {
        Self { pack, live: &[], restated: vec![Restater::world_item_art(provider)] }
    }

    /// The pack's cast: its character catalog, and the move tables and
    /// platform-fighter facets folded into each character's definition once
    /// at start (`PackCast::register`). At each publication that changes one
    /// of them, the fragment is built again and replaced in the catalog
    /// registry, every character of the new catalog is defined again
    /// (`cast_definitions`, the registration's road) and staged, and the cast
    /// is admitted and published as one revision with its catalog. A row the
    /// pack no longer states is retired. A refused revision changes nothing
    /// and keeps the last good cast and catalog.
    pub fn cast(reload: CastReload) -> Self {
        use ambition_characters::actor::character_catalog::CHARACTER_CATALOG_SCHEMA;
        use ambition_characters::held_items::content_schema::HELD_ITEMS_SCHEMA;
        use ambition_characters::moveset_content_schema::MOVESET_SCHEMA;
        use ambition_characters::smash_fighter::SMASH_FIGHTER_SCHEMA;

        let pack = reload.pack;
        // The rows this pack's cast builds, so a row it drops is retired.
        let built: Vec<String> = ambition_characters::actor::character_catalog::lowered_catalog(&pack.prepared())
            .map(|catalog| catalog.characters.keys().cloned().collect())
            .unwrap_or_default();
        let built = std::sync::Arc::new(std::sync::Mutex::new(built));
        // One product from every family: an edit to two of them prepares the
        // cast once. A family the pack does not state is not read.
        let stated = &pack.prepared().schemas;
        // The cast is admitted against the pack's held items, so an edit to
        // them asks again.
        let schemas: Vec<&'static str> = [CHARACTER_CATALOG_SCHEMA, MOVESET_SCHEMA, SMASH_FIGHTER_SCHEMA, HELD_ITEMS_SCHEMA]
            .into_iter()
            .filter(|schema| stated.keys().any(|stated| stated.0 == *schema))
            .collect();
        if schemas.is_empty() {
            return Self { pack, live: &[], restated: Vec::new() };
        }
        let prepare = move |world: &World, pack: &PreparedContentPack| -> Result<Commit, String> {
            let previous = built.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            let admitted = reload.prepare(world, pack, &previous).map_err(|problem| format!("the cast refuses it: {problem}"))?;
            let built = built.clone();
            Ok(Box::new(move |world: &mut World, _: &PreparedContentPack| {
                if let Some((admitted, now)) = admitted {
                    ambition_characters::prepared::publish_admitted_revision(world, admitted);
                    *built.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = now;
                }
            }))
        };
        Self { pack, live: &[], restated: vec![Restater { schemas, prepare: std::sync::Arc::new(prepare) }] }
    }

}

/// Owner products for rows a provider states into a catalog it shares with
/// other providers. None names a pack: an embedded pack's watch uses them,
/// and so does a game's own reload transaction, which prepares them at its
/// admission and again at its activation.
impl Restater {
    /// Rows `schema` lowers, stated into the shared catalog `R` on a copy
    /// of the World's: `state` admits them (a refusal, such as an id another
    /// provider holds, refuses the publication), and the commit installs the
    /// copy.
    pub fn rows_in<R: Resource + Clone + Default>(
        schema: &'static str,
        state: impl Fn(&mut R, &PreparedContentPack) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        Self::shared_rows(schema, move |world, pack| on_a_copy::<R>(world, |catalog| state(catalog, pack)))
    }

    /// `provider`'s `prop_sheets` rows; their sheets are loaded again.
    pub fn prop_sheets(world_provider: &'static str) -> Self {
        use crate::sprite_sheet::prop_sheets::{lowered_prop_sheets, PROP_SHEETS_SCHEMA};
        let rows = |pack: &PreparedContentPack| lowered_prop_sheets(pack).cloned().unwrap_or_default();
        Self::shared_rows(PROP_SHEETS_SCHEMA, move |world, pack| {
            let admitted = crate::game_assets::admit_prop_sheet_rows(world, world_provider, &rows(pack))?;
            Ok(Box::new(move |world: &mut World| crate::game_assets::commit_prop_sheet_rows(world, admitted)))
        })
    }

    /// `provider`'s `platform_looks` rows.
    #[cfg(feature = "ambition_render")]
    pub fn platform_looks(provider: &'static str) -> Self {
        use crate::render::rendering::moving_platforms::PlatformLooks;
        use crate::sprite_sheet::prop_sheets::{lowered_platform_looks, PLATFORM_LOOKS_SCHEMA};
        Self::rows_in::<PlatformLooks>(PLATFORM_LOOKS_SCHEMA, move |looks, pack| {
            looks.state(provider, &lowered_platform_looks(pack).cloned().unwrap_or_default())
        })
    }

    /// `provider`'s `projectile_visuals` rows.
    pub fn projectile_looks(provider: &'static str) -> Self {
        use crate::projectiles::content_schema::{lowered_projectile_looks, PROJECTILE_VISUALS_SCHEMA};
        use crate::projectiles::ProjectileVisualCatalog;
        Self::rows_in::<ProjectileVisualCatalog>(PROJECTILE_VISUALS_SCHEMA, move |catalog, pack| {
            catalog.state(provider, &lowered_projectile_looks(pack).cloned().unwrap_or_default())
        })
    }

    /// `provider`'s `cutscene_library` scripts. Another provider's stay.
    pub fn cutscenes(provider: &'static str) -> Self {
        use crate::cutscene::content_schema::{lowered_cutscenes, CUTSCENE_LIBRARY_SCHEMA};
        use crate::cutscene::CutsceneLibrary;
        Self::rows_in::<CutsceneLibrary>(CUTSCENE_LIBRARY_SCHEMA, move |library, pack| {
            library.state(provider, &lowered_cutscenes(pack).cloned().unwrap_or_default())
        })
    }

    /// `provider`'s `script_tables`. A pack that takes away a table a running
    /// entry names is refused: change the script first.
    pub fn script_tables(provider: &'static str) -> Self {
        use ambition_extension_host::tables::SCRIPT_TABLES_SCHEMA;
        Self::shared_rows(SCRIPT_TABLES_SCHEMA, move |world, pack| {
            let mut tables = world.get_resource::<ambition_extension_host::ScriptTables>().cloned().unwrap_or_default();
            tables.state(provider, super::script_tables(pack)?);
            if let Some(admitted) = world.get_resource::<ambition_extension_host::AdmittedExtensions>() {
                let lost = tables.unresolved(&admitted.0);
                if !lost.is_empty() {
                    return Err(lost.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "));
                }
            }
            Ok(Box::new(move |world: &mut World| world.insert_resource(tables)))
        })
    }

    /// `provider`'s `held_items`.
    pub fn held_items(provider: &'static str) -> Self {
        use ambition_characters::held_items::content_schema::{lowered_held_items, HELD_ITEMS_SCHEMA};
        use ambition_characters::held_items::HeldItemCatalog;
        Self::rows_in::<HeldItemCatalog>(HELD_ITEMS_SCHEMA, move |catalog, pack| {
            catalog.state(provider, lowered_held_items(pack).cloned().unwrap_or_default())
        })
    }

    /// `provider`'s `held_item_art` entries; the render layer resolves the
    /// changed manifest again.
    pub fn held_item_art(provider: &'static str) -> Self {
        use crate::items::content_schema::held_item_art::HELD_ITEM_ART_SCHEMA;
        use crate::platformer::held_item_art::HeldItemArtManifest;
        Self::rows_in::<HeldItemArtManifest>(HELD_ITEM_ART_SCHEMA, move |manifest, pack| {
            manifest.state(provider, super::held_item_art_entries(pack));
            Ok(())
        })
    }

    /// `provider`'s `world_item_art` entries; the render layer resolves the
    /// changed manifest again.
    pub fn world_item_art(provider: &'static str) -> Self {
        use crate::items::content_schema::world_item_art::WORLD_ITEM_ART_SCHEMA;
        use crate::platformer::world_item_art::WorldItemArtManifest;
        Self::rows_in::<WorldItemArtManifest>(WORLD_ITEM_ART_SCHEMA, move |manifest, pack| {
            manifest.state(provider, super::world_item_art_entries(pack));
            Ok(())
        })
    }

    fn shared_rows(
        schema: &'static str,
        admit: impl Fn(&World, &PreparedContentPack) -> Result<Box<dyn FnOnce(&mut World) + Send>, String>
            + Send + Sync + 'static,
    ) -> Self {
        let prepare = move |world: &World, pack: &PreparedContentPack| -> Result<Commit, String> {
            let install = admit(world, pack).map_err(|problem| format!("its `{schema}` rows refuse it: {problem}"))?;
            Ok(Box::new(move |world: &mut World, _: &PreparedContentPack| install(world)))
        };
        Self { schemas: vec![schema], prepare: std::sync::Arc::new(prepare) }
    }

    /// Prepare against `world` and, admitted, install: for a statement no
    /// gate admitted, such as a build's first one. A caller with a gate
    /// keeps the [`Commit`] its gate prepared and runs that instead.
    pub fn restate(&self, world: &mut World, pack: &PreparedContentPack) -> Result<(), String> {
        let commit = (self.prepare)(world, pack)?;
        commit(world, pack);
        Ok(())
    }
}

/// What a pack's cast was registered from (`PackCast`), so a reload builds
/// it again the same way.
pub struct CastReload {
    pub pack: &'static EmbeddedPack,
    pub provider: String,
    pub default_character: Option<String>,
    pub actor_default_abilities: Option<crate::engine_core::AbilitySet>,
    pub carried: Vec<(String, crate::engine_core::CarriedComponent)>,
}

impl CastReload {
    /// Admit the cast `pack` states, staged in a revision of its own, so it
    /// consumes no other caller's staged edits and changes nothing. `built`
    /// are the rows the last publication built. Returns the admitted revision
    /// and the rows it builds, or `None` when the cast did not change.
    fn prepare(&self, world: &World, pack: &PreparedContentPack, built: &[String])
        -> Result<Option<(ambition_characters::prepared::AdmittedRevision, Vec<String>)>, String> {

    let sprite_content = world.resource::<ambition_sprite_sheet::SpriteContent>().clone();
        use ambition_characters::actor::character_catalog::{lowered_catalog, CharacterCatalogRegistry};
        use ambition_characters::prepared::{
            admit_revision_with_catalog, CandidateCatalog, CharacterBindings, RevisionAdmission, StagedCastRevision,
        };

        // An absent table is reported, not taken as empty: a revision
        // admitted against the wrong table would refuse or admit the wrong
        // moves.
        let support = crate::combat::technique::technique_support(world)
            .ok_or("this App installs no technique table")?;
        let catalog = lowered_catalog(pack).ok_or("the pack states no cast")?;
        if let Some((character, _)) = self.carried.iter().find(|(character, _)| !catalog.characters.contains_key(character)) {
            return Err(format!("the pack states no character `{character}`, which the game's bodies carry state for"));
        }
        let fragment = super::cast_fragment(pack, &self.provider, self.default_character.as_deref(), self.actor_default_abilities)?;
        let (registry, assembled) = world
            .get_resource::<CharacterCatalogRegistry>()
            .ok_or("this App registers no character catalog")?
            .with_replaced(fragment)
            .map_err(|error| error.to_string())?;
        let now: Vec<String> = catalog.characters.keys().cloned().collect();
        let retired = built
            .iter()
            .filter(|id| !now.contains(id))
            .map(|id| ambition_entity_catalog::CharacterId::new(id.as_str()))
            .collect();
        let rigs_admitted = ambition_characters::actor::BodyRigAdmission::of(world).admit;
        let mut revision = StagedCastRevision::default();
        if let Some(rows) = ambition_characters::held_items::content_schema::lowered_held_items(pack) {
            let mut items = ambition_characters::held_items::held_items(world).clone();
            // An id of another provider is refused by the items' own product.
            if items.state(&self.provider, rows.clone()).is_ok() {
                revision.held_items = Some(items);
            }
        }
        for definition in super::cast_definitions(&sprite_content, pack, catalog, &self.provider, &self.carried, rigs_admitted) {
            let bindings = crate::assets::materialization::definition::with_engine_vocabularies(&sprite_content, CharacterBindings::default());
            revision.stage(definition, &bindings).map_err(|problem| format!("a character cannot be staged: {problem}"))?;
        }
        match admit_revision_with_catalog(world, &support, &CandidateCatalog { registry, assembled, retired }, &revision) {
            RevisionAdmission::Admitted(admitted) => Ok(Some((admitted, now))),
            RevisionAdmission::Unchanged { .. } | RevisionAdmission::NothingStaged => Ok(None),
            RevisionAdmission::Refused { refusals, .. } => Err(format!(
                "the cast revision is refused: {}",
                refusals.iter().map(|refusal| refusal.detail.as_str()).collect::<Vec<_>>().join("; ")
            )),
        }
    }
}

impl Restater {
    /// A product whose restatement cannot refuse: it is stated again from
    /// the selected generation.
    pub fn new(
        schema: &'static str,
        restate: impl Fn(&mut World, &PreparedContentPack) + Send + Sync + 'static,
    ) -> Self {
        let restate = std::sync::Arc::new(restate);
        let prepare = move |_: &World, _: &PreparedContentPack| -> Result<Commit, String> {
            let restate = restate.clone();
            Ok(Box::new(move |world: &mut World, pack: &PreparedContentPack| restate(world, pack)))
        };
        Self { schemas: vec![schema], prepare: std::sync::Arc::new(prepare) }
    }
}

/// Restate a shared catalog on a copy of the World's: the copy and the
/// installation that replaces the catalog with it.
fn on_a_copy<R: Resource + Clone + Default>(
    world: &World,
    state: impl FnOnce(&mut R) -> Result<(), String>,
) -> Result<Box<dyn FnOnce(&mut World) + Send>, String> {
    let mut copy = world.get_resource::<R>().cloned().unwrap_or_default();
    state(&mut copy)?;
    Ok(Box::new(move |world: &mut World| { world.insert_resource(copy); }))
}

impl Plugin for EmbeddedPackReloadPlugin {
    fn build(&self, app: &mut App) {
        let Some(root) = self.pack.root_on_disk() else {
            return;
        };
        // A name the pack does not state is a typo, and it would refuse each
        // edit to the schema it meant.
        let pack = self.pack.prepared();
        for schema in self.live.iter().chain(self.restated.iter().flat_map(|restater| &restater.schemas)) {
            assert!(
                pack.schemas.keys().any(|stated| stated.0 == *schema),
                "the live schema `{schema}` is not a schema of the pack `{}`; it states {:?}",
                pack.id.0,
                pack.schemas.keys().map(|stated| stated.0.as_str()).collect::<Vec<_>>(),
            );
        }
        if !app.world().contains_resource::<EmbeddedPackWatches>() {
            app.init_resource::<EmbeddedPackWatches>().add_systems(
                Update,
                (
                    look_at_the_pack_sources.run_if(ambition_dev_tools::saved_edits_apply),
                    // Exclusive, so only while a pack waits.
                    publish_the_staged_pack_between_sessions
                        .run_if(|watches: Res<EmbeddedPackWatches>| watches.any_staged()),
                )
                    .chain(),
            );
        }
        let mut watches = app.world_mut().resource_mut::<EmbeddedPackWatches>();
        match watches.0.iter_mut().find(|watch| std::ptr::eq(watch.pack, self.pack)) {
            Some(watch) => {
                for schema in self.live {
                    if !watch.live.contains(schema) {
                        watch.live.push(schema);
                    }
                }
                watch.restated.extend(self.restated.iter().cloned());
            }
            None => {
                acknowledge("watching", &pack, "");
                watches.0.push(EmbeddedPackWatch::new(self.clone(), root.into()));
            }
        }
    }

    fn is_unique(&self) -> bool {
        false
    }
}

/// The host's acknowledgment of a generation, one line on stdout, for a
/// person and for `scripts/measure/iteration_record.py`, which times an edit to the
/// acknowledgment of the generation it made (fast-iteration I0). The line
/// names the generation by its fingerprint, so a recorder can refuse an old
/// acknowledgment as the answer to a new edit.
fn acknowledge(event: &str, generation: &PreparedContentPack, detail: &str) {
    println!(
        "[live-reload] event={event} pack={} generation={}{}{detail}",
        generation.id.0,
        generation.fingerprint.hex(),
        if detail.is_empty() { "" } else { " " },
    );
}

/// One watch for each pack read off disk.
#[derive(Resource, Default)]
pub struct EmbeddedPackWatches(pub Vec<EmbeddedPackWatch>);

impl EmbeddedPackWatches {
    /// Whether a watch holds a pack that waits to be published.
    pub fn any_staged(&self) -> bool {
        self.0.iter().any(|watch| watch.staged.is_some())
    }

    /// The watch of `pack`, when the pack is read off disk.
    pub fn of(&self, pack: &'static EmbeddedPack) -> Option<&EmbeddedPackWatch> {
        self.0.iter().find(|watch| std::ptr::eq(watch.pack, pack))
    }

    /// The schemas `pack` states that its watch does not publish: an edit to
    /// one is refused and costs a restart. Each, when the pack is not
    /// watched.
    pub fn unwatched(&self, pack: &'static EmbeddedPack) -> Vec<String> {
        let watched: Vec<&str> = self.of(pack).map(|watch| watch.schemas().collect()).unwrap_or_default();
        pack.prepared()
            .schemas
            .keys()
            .map(|schema| schema.0.clone())
            .filter(|schema| !watched.contains(&schema.as_str()))
            .collect()
    }
}

/// What the watch of one pack saw and did. Public for tests and the inspector.
pub struct EmbeddedPackWatch {
    pack: &'static EmbeddedPack,
    live: Vec<&'static str>,
    restated: Vec<Restater>,
    root: std::path::PathBuf,
    files: Vec<(String, Option<std::time::SystemTime>)>,
    frames_until_poll: u32,
    staged: Option<PreparedContentPack>,
    /// Generations this watch published.
    pub published: u32,
    /// Why the last change was refused, while no later change was admitted.
    pub refused: Option<String>,
}

impl EmbeddedPackWatch {
    fn new(plugin: EmbeddedPackReloadPlugin, root: std::path::PathBuf) -> Self {
        let files = stamped(&root, watched_files(&root));
        let EmbeddedPackReloadPlugin { pack, live, restated } = plugin;
        Self { pack, live: live.to_vec(), restated, root, files, frames_until_poll: POLL_FRAMES, staged: None, published: 0, refused: None }
    }

    /// Look at the files at the next update.
    pub fn poll_now(&mut self) {
        self.frames_until_poll = 0;
    }

    /// The pack this watch reads.
    pub fn pack(&self) -> &'static EmbeddedPack {
        self.pack
    }

    fn takes_part(&self, schema: &str) -> bool {
        self.live.contains(&schema) || self.restated.iter().any(|restater| restater.schemas.contains(&schema))
    }

    /// The schemas this watch publishes: the live ones and the restated ones.
    pub fn schemas(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.live.iter().copied().chain(self.restated.iter().flat_map(|restater| restater.schemas.iter().copied()))
    }

    /// An admitted change waits for the end of the session.
    pub fn is_staged(&self) -> bool {
        self.staged.is_some()
    }
}

/// The manifest and each source it declares.
fn watched_files(root: &std::path::Path) -> Vec<String> {
    let declared = ambition_content_pack::embed::source_paths(root).unwrap_or_default()
        .into_iter().map(|path| path.to_string_lossy().into_owned());
    std::iter::once("pack.ron".to_string()).chain(declared).collect()
}

fn stamped(root: &std::path::Path, files: Vec<String>) -> Vec<(String, Option<std::time::SystemTime>)> {
    files
        .into_iter()
        .map(|path| {
            let seen = modified(&root.join(&path));
            (path, seen)
        })
        .collect()
}

fn modified(path: &std::path::Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn look_at_the_pack_sources(mut watches: ResMut<EmbeddedPackWatches>, packs: super::SelectedPacks) {
    for watch in &mut watches.0 {
        look_at(watch, &packs);
    }
}

/// On a changed file, compile the pack from disk and stage it or refuse it.
/// It is compared with the generation this App selected.
fn look_at(watch: &mut EmbeddedPackWatch, packs: &super::SelectedPacks) {
    if watch.frames_until_poll > 0 {
        watch.frames_until_poll -= 1;
        return;
    }
    watch.frames_until_poll = POLL_FRAMES;
    let mut changed = false;
    for (path, seen) in &mut watch.files {
        let now = modified(&watch.root.join(path.as_str()));
        if now != *seen {
            *seen = now;
            changed = true;
        }
    }
    if !changed {
        return;
    }
    // The manifest can name other files now. Each is looked at from here on.
    watch.files = stamped(&watch.root, watched_files(&watch.root));
    let compiling = std::time::Instant::now();
    let compiled = watch.pack.compile();
    let prepare_ms = compiling.elapsed().as_secs_f64() * 1000.0;
    let candidate = match compiled {
        Ok(candidate) => candidate,
        Err(failure) => {
            let why = format!("the pack `{}` does not compile; the running pack stays:\n{failure}", watch.root.display());
            error!("{why}");
            acknowledge("refused", &packs.of(watch.pack), &format!("prepare_ms={prepare_ms:.1}"));
            watch.staged = None;
            watch.refused = Some(why);
            return;
        }
    };
    let running = packs.of(watch.pack);
    if candidate.fingerprint == running.fingerprint {
        // A save with no change, or an edit put back before it was published.
        watch.staged = None;
        watch.refused = None;
        return;
    }
    let read_at_start: Vec<String> = changed_domains(&running, &candidate)
        .into_iter()
        .map(|schema| schema.0)
        .filter(|schema| !watch.takes_part(schema))
        .collect();
    if !read_at_start.is_empty() {
        let why = format!(
            "the edit to the pack `{}` changes {read_at_start:?}, which the game reads only when it \
             starts; restart the game to play it. The running pack stays.",
            running.id.0
        );
        warn!("{why}");
        acknowledge("refused", &running, &format!("prepare_ms={prepare_ms:.1}"));
        watch.staged = None;
        watch.refused = Some(why);
        return;
    }
    info!("the edit to the pack `{}` is admitted; it is played from the next session", running.id.0);
    acknowledge("staged", &candidate, &format!("prepare_ms={prepare_ms:.1}"));
    watch.staged = Some(candidate);
    watch.refused = None;
}

/// Publish each staged generation the moment allows (see the module's rules).
fn publish_the_staged_pack_between_sessions(world: &mut World) {
    let in_a_session = world
        .get_resource::<crate::actor::ActiveSessionScope>()
        .is_some_and(|scope| scope.current().is_some());
    let preparing = world
        .get_resource::<crate::game_shell::ShellRouter>()
        .is_some_and(|router| router.pending.is_some());
    if preparing {
        return;
    }
    let in_session = if in_a_session { in_session_publication(world) } else { InSession::NotInOne };
    let mut published = Vec::new();
    let mut rebase = false;
    world.init_resource::<super::PackSelections>();
    world.resource_scope(|world, mut watches: Mut<EmbeddedPackWatches>| {
        for watch in &mut watches.0 {
            let Some(staged) = watch.staged.as_ref() else {
                continue;
            };
            let running = watch.pack.selected_in(world);
            let changed = changed_domains(&running, staged);
            // Inside a session, only a change to schemas the game reads where
            // it uses them, and only where the timeline allows it. A restated
            // schema (the cast, the tables a start registered) waits for the
            // session's end: the session's bodies and rows were built from it.
            let only_live = changed.iter().all(|schema| watch.live.contains(&schema.0.as_str()));
            match in_session {
                InSession::NotInOne => {}
                InSession::Publish if only_live => {}
                InSession::PublishAndRebase if only_live => {}
                _ => continue,
            }
            // Every affected owner admits its product from the candidate
            // before anything changes, each once. One refusal keeps the whole
            // publication out: the old pack and every product stay.
            let affected = watch.restated.iter()
                .filter(|restater| changed.iter().any(|schema| restater.schemas.contains(&schema.0.as_str())));
            let commits: Result<Vec<Commit>, String> = affected.map(|restater| (restater.prepare)(world, staged)).collect();
            let Some(generation) = watch.staged.take() else {
                continue;
            };
            let commits = match commits {
                Ok(commits) => commits,
                Err(why) => {
                    let why = format!("the edit to the pack `{}` is refused, and the running pack stays: {why}", generation.id.0);
                    error!("{why}");
                    acknowledge("refused", &running, "");
                    watch.refused = Some(why);
                    continue;
                }
            };
            rebase |= in_session == InSession::PublishAndRebase;
            info!("the pack `{}` is published again from its files", generation.id.0);
            world.resource_mut::<super::PackSelections>().select(watch.pack, generation);
            let selected = watch.pack.selected_in(world);
            for commit in commits {
                commit(world, &selected);
            }
            published.push(watch.pack);
            watch.published += 1;
        }
    });
    #[cfg(feature = "rollback")]
    if rebase {
        crate::rollback::rebase_local_timeline_onto_published_content(world);
    }
    #[cfg(not(feature = "rollback"))]
    let _ = rebase;
    // After the products and the rebase: from here the generation is played.
    for pack in published {
        acknowledge("published", &pack.selected_in(world), "");
    }
}

/// What a live session allows a publication of live schemas to do.
#[derive(Clone, Copy, PartialEq, Eq)]
enum InSession {
    /// No session is live.
    NotInOne,
    /// No rollback timeline speculates, so no history can read two
    /// generations.
    Publish,
    /// This host owns the rollback timeline: publish, and rebase the timeline
    /// in the same step.
    PublishAndRebase,
    /// A timeline that peers own, or one that recorded a divergence: wait for
    /// the session's end.
    Wait,
}

/// The rollback timeline's answer, from the one authority on mechanical
/// mutation around rollback (`mechanical_mutation_boundary`).
#[cfg(feature = "rollback")]
fn in_session_publication(world: &World) -> InSession {
    use crate::rollback::MechanicalMutationBoundary;
    match crate::rollback::mechanical_mutation_boundary(world) {
        MechanicalMutationBoundary::NoTimeline => InSession::Publish,
        MechanicalMutationBoundary::LocallyRebasable => InSession::PublishAndRebase,
        MechanicalMutationBoundary::ForeignTimeline | MechanicalMutationBoundary::Unhealthy(_) => InSession::Wait,
    }
}

/// Without the `rollback` feature this crate cannot ask the timeline, and
/// another crate of the App can still run one, so a live session keeps its
/// pack until it ends.
#[cfg(not(feature = "rollback"))]
fn in_session_publication(_world: &World) -> InSession {
    InSession::Wait
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::room_rules::lowered_room_rules;

    /// A pack in a new directory with one `room_rules` source. Leaked, as a
    /// game's `static` is.
    fn pack_with_rules(name: &str, rules: &str) -> (&'static EmbeddedPack, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("live_reload_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::write(
            root.join("pack.ron"),
            r#"(id: "live_reload_probe", version: "0.1.0", namespace: "probe", requires: [],
                sources: [(path: "data/room_rules.ron", schema: "room_rules", version: 1)])"#,
        )
        .unwrap();
        std::fs::write(root.join("data/room_rules.ron"), rules).unwrap();
        let leaked_root: &'static str = Box::leak(root.to_string_lossy().into_owned().into_boxed_str());
        (Box::leak(Box::new(EmbeddedPack::rooted(leaked_root, None))), root)
    }

    fn app_watching(pack: &'static EmbeddedPack, live: &'static [&'static str]) -> App {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.init_resource::<crate::actor::ActiveSessionScope>();
        app.add_plugins(EmbeddedPackReloadPlugin { pack, live, restated: Vec::new() });
        app
    }

    fn watch_of<'a>(app: &'a App, pack: &'static EmbeddedPack) -> &'a EmbeddedPackWatch {
        app.world().resource::<EmbeddedPackWatches>().of(pack).expect("the probe pack is read off disk")
    }

    /// Save `text` and let the watch look at it. The file's time is moved on
    /// by one second, so a file system with coarse times sees the change.
    fn save_and_look(app: &mut App, file: &std::path::Path, text: &str) {
        std::fs::write(file, text).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(1);
        std::fs::File::options().write(true).open(file).unwrap().set_modified(later).unwrap();
        for watch in &mut app.world_mut().resource_mut::<EmbeddedPackWatches>().0 {
            watch.poll_now();
        }
        app.update();
    }

    fn heavy(pack: &PreparedContentPack) -> crate::combat::room_rules::RoomRules {
        lowered_room_rules(pack).expect("the probe pack states room rules").clone()
    }

    /// ⭐ An edit to a live schema reaches a live session only where the
    /// timeline allows it. With no rollback timeline (the `rollback` feature
    /// can ask) it is published at once, and the value read is the value a
    /// new compile of the saved files gives. Without the feature this crate
    /// cannot ask, so the session keeps its pack until it ends.
    #[test]
    fn an_edit_to_a_live_schema_reaches_a_live_session_only_where_the_timeline_allows() {
        let (pack, root) = pack_with_rules("next_session", "(heavy_hit_damage: Some(12))");
        let mut app = app_watching(pack, &["room_rules"]);
        let before = heavy(&pack.prepared());
        app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().begin();

        save_and_look(&mut app, &root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))");
        let authority = EmbeddedPack::rooted(pack.root_on_disk().unwrap(), None).compile().unwrap();
        #[cfg(feature = "rollback")]
        {
            assert_eq!(watch_of(&app, pack).published, 1, "with no timeline, the live session takes the edit at once");
            assert_eq!(heavy(&pack.selected_in(app.world())), heavy(&authority), "the pack reads the saved file");
        }
        #[cfg(not(feature = "rollback"))]
        {
            let watch = watch_of(&app, pack);
            assert_eq!(watch.published, 0, "nothing is published while a session is live");
            assert_eq!(heavy(&pack.selected_in(app.world())), before, "the live session reads the generation it began with");
            assert!(watch.is_staged(), "the edit is admitted: {:?}", watch.refused);
            app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().clear();
            app.update();
            assert_eq!(watch_of(&app, pack).published, 1);
            assert_eq!(heavy(&pack.selected_in(app.world())), heavy(&authority), "the pack reads the saved file");
        }
        assert_ne!(heavy(&pack.selected_in(app.world())), before);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A generation an App selects replaces the one before it for every later
    /// read in that App, and the replaced one lives exactly as long as its
    /// last reader: a row read before the reload keeps reading the old file,
    /// and when it is dropped nothing holds the old generation.
    #[test]
    fn a_replaced_generation_is_dropped_with_its_last_reader() {
        use super::super::PackSelections;
        let (pack, root) = pack_with_rules("generation_release", "(heavy_hit_damage: Some(12))");
        let mut world = World::new();
        world.init_resource::<PackSelections>();
        std::fs::write(root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(20))").unwrap();
        world.resource_mut::<PackSelections>().select(pack, pack.compile().unwrap());
        let first = pack.selected_in(&world);
        let before = heavy(&first);
        let replaced = first.downgrade();
        let reader = first.row(|pack| lowered_room_rules(pack).expect("the probe pack states room rules"));
        std::fs::write(root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))").unwrap();
        world.resource_mut::<PackSelections>().select(pack, pack.compile().unwrap());

        assert_ne!(heavy(&pack.selected_in(&world)), before, "a later read gets the new generation");
        assert_eq!(*reader, before, "a reader of the old generation still reads it");
        assert!(replaced.upgrade().is_some(), "the old generation is held by its reader");
        drop(reader);
        assert!(replaced.upgrade().is_none(), "the replaced generation outlived its last reader");
        let _ = std::fs::remove_dir_all(root);
    }

    /// ⭐ A reload selects its generation in the App that watched the edit,
    /// not for the process: a second App built from the same embedded source
    /// keeps the generation it selected, and a new App starts from the
    /// compiled source.
    #[test]
    fn a_reload_in_one_app_leaves_another_apps_selection() {
        let (pack, root) = pack_with_rules("two_apps", "(heavy_hit_damage: Some(12))");
        let mut first = app_watching(pack, &["room_rules"]);
        let second = app_watching(pack, &["room_rules"]);
        let before = heavy(&pack.prepared());
        save_and_look(&mut first, &root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))");
        assert_eq!(watch_of(&first, pack).published, 1, "the watching App publishes the edit");
        assert_ne!(heavy(&pack.selected_in(first.world())), before, "the watching App plays the saved file");
        assert_eq!(heavy(&pack.selected_in(second.world())), before, "the other App keeps its generation");
        assert_eq!(heavy(&pack.prepared()), before, "the compiled source is not replaced");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A route that is preparing its session holds the publication: the
    /// session it prepares reads one generation from its preparation on.
    #[test]
    fn a_route_that_is_preparing_holds_the_publication() {
        use crate::game_shell::{PendingShellRoute, ShellActivationId, ShellRouteId, ShellRouter};

        let (pack, root) = pack_with_rules("preparing", "(heavy_hit_damage: Some(12))");
        let mut app = app_watching(pack, &["room_rules"]);
        let before = heavy(&pack.prepared());
        let mut router = ShellRouter::default();
        router.pending = Some(PendingShellRoute {
            reserved_activation: ShellActivationId(1),
            route_id: ShellRouteId::new("match"),
            push_history: false,
            barrier: crate::load::LoadBarrierRef::new("load", "barrier"),
            requires_prepared_session: true,
            terminal_reported: false,
            request: None,
        });
        app.insert_resource(router);

        save_and_look(&mut app, &root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))");
        assert_eq!(watch_of(&app, pack).published, 0, "nothing is published while a route prepares");
        assert_eq!(heavy(&pack.selected_in(app.world())), before);

        app.world_mut().resource_mut::<ShellRouter>().pending = None;
        app.update();
        assert_eq!(watch_of(&app, pack).published, 1);
        assert_ne!(heavy(&pack.selected_in(app.world())), before);
        let _ = std::fs::remove_dir_all(root);
    }

    /// What the probe's restater stated last.
    #[derive(Resource, Default)]
    struct Restated(Vec<crate::combat::room_rules::RoomRules>);

    fn restate_probe(world: &mut World, pack: &PreparedContentPack) {
        world.get_resource_or_insert_with(Restated::default).0.push(heavy(pack));
    }

    /// ⭐ A schema the game read once at start is stated again from the
    /// published generation, between sessions and not before.
    #[test]
    fn a_restated_schema_is_stated_again_from_the_published_generation() {
        let (pack, root) = pack_with_rules("restated", "(heavy_hit_damage: Some(12))");
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.init_resource::<crate::actor::ActiveSessionScope>();
        app.add_plugins(EmbeddedPackReloadPlugin {
            pack,
            live: &[],
            restated: vec![Restater::new("room_rules", restate_probe)],
        });
        app.init_resource::<Restated>();
        app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().begin();

        save_and_look(&mut app, &root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))");
        assert!(app.world().resource::<Restated>().0.is_empty(), "nothing is stated again while a session is live");
        assert!(watch_of(&app, pack).is_staged(), "the edit is admitted: {:?}", watch_of(&app, pack).refused);

        app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().clear();
        app.update();
        let authority = EmbeddedPack::rooted(pack.root_on_disk().unwrap(), None).compile().unwrap();
        assert_eq!(app.world().resource::<Restated>().0, vec![heavy(&authority)], "stated once, from the saved file");
        let _ = std::fs::remove_dir_all(root);
    }

    /// The room-rules restater a demo gives states the scope's rules again:
    /// the next room of that mode is governed by the saved file.
    #[test]
    fn the_room_rules_restater_states_the_scopes_rules_again() {
        use crate::world::scoped_rules::{ActiveRoom, DeclaredRules, RulesScope};
        use crate::combat::strike_weight::StrikeWeightRules;

        let (pack, root) = pack_with_rules("room_rules_restater", "(heavy_hit_damage: Some(12))");
        let scope = RulesScope::Mode("probe_mode");
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(EmbeddedPackReloadPlugin::room_rules(pack, scope));
        let mut declared = DeclaredRules::<StrikeWeightRules>::default();
        declared.declare(scope, heavy(&pack.prepared()).strike_weight.expect("the probe states a heavy line"));
        app.insert_resource(declared);
        let heavy_line = |app: &App| {
            app.world()
                .resource::<DeclaredRules<StrikeWeightRules>>()
                .governing(ActiveRoom::live(Some("probe_mode")))
                .map(|rules| rules.heavy_at_damage)
        };
        assert_eq!(heavy_line(&app), Some(12));

        save_and_look(&mut app, &root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))");
        assert_eq!(heavy_line(&app), Some(30));
        let _ = std::fs::remove_dir_all(root);
    }

    /// A game states its look for its own rooms, and a saved file changes it
    /// there only: the rooms of the host keep the engine's look.
    #[test]
    fn a_games_look_is_its_own_rooms_and_follows_the_saved_file() {
        use crate::platformer::camera_ease::CameraShakeTuning;
        use crate::world::game_look::{LookOfSpec, TransitionLook};
        use crate::world::scoped_rules::RulesScope;
        use bevy::ecs::system::RunSystemOnce;

        let (pack, root) = pack_with("game_look", "data/game_look.ron", "game_look",
            "(camera: (shake: (max_amplitude_px: 3.0)), transition: Cut(color: (1.0, 1.0, 1.0)), rooms: { \"quake\": (camera: (shake: (max_amplitude_px: 20.0))) })");
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        pack.state_game_look(&mut app, RulesScope::Mode("guest"));
        let looks = |app: &mut App| {
            app.world_mut().run_system_once(|shake: LookOfSpec<CameraShakeTuning>, transition: LookOfSpec<TransitionLook>| {
                [("hall", Some("guest")), ("quake", Some("guest")), ("quake", None)]
                    .map(|(room, mode)| (shake.of_room(room, mode).max_amplitude_px, transition.of_room(room, mode)))
            }).unwrap()
        };
        let engine = (CameraShakeTuning::default().max_amplitude_px, TransitionLook::default());
        let cut = TransitionLook::Cut { color: [1.0; 3] };
        assert_eq!(looks(&mut app), [(3.0, cut), (20.0, cut), engine]);

        save_and_look(&mut app, &root.join("data/game_look.ron"), "(camera: (shake: (max_amplitude_px: 5.0)))");
        assert_eq!(looks(&mut app), [(5.0, TransitionLook::default()), (5.0, TransitionLook::default()), engine], "an absent field is the engine's again");
    }

    /// A game states the colours of its menus for its own rooms, and a saved
    /// file changes them there only.
    #[test]
    fn a_games_theme_is_its_own_rooms_and_follows_the_saved_file() {
        use crate::world::scoped_rules::{ActiveRoom, DeclaredRules, RulesScope};
        use crate::world::ui_theme::UiTheme;
        let (pack, root) = pack_with("ui_theme", "data/ui_theme.ron", "ui_theme", r##"(like: "engine.paper", colors: (cursor: "#ff0000"))"##);
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        pack.state_ui_theme(&mut app, RulesScope::Mode("guest"));
        let theme = |app: &App, mode| {
            app.world().resource::<DeclaredRules<UiTheme>>().governing(ActiveRoom::live(mode)).map(|theme| (theme.colors.cursor, theme.colors.text))
        };
        let colors = |name| UiTheme::engine(name).unwrap().colors;
        assert_eq!(theme(&app, Some("guest")), Some(([1.0, 0.0, 0.0, 1.0], colors("engine.paper").text)));
        assert_eq!(theme(&app, None), None);
        save_and_look(&mut app, &root.join("data/ui_theme.ron"), r#"(like: "engine.arcade")"#);
        assert_eq!(theme(&app, Some("guest")), Some((colors("engine.arcade").cursor, colors("engine.arcade").text)));
    }

    /// The ladder restater a demo gives states the scope's ladder again: the
    /// next session's fighters in that mode play the saved rows.
    #[test]
    fn the_ladder_restater_states_the_scopes_ladder_again() {
        use crate::characters::brain::fighter::FighterBrainLadder;
        use crate::combat::brain::fighter::content_schema::lowered_fighter_brain_ladder;
        use crate::world::scoped_rules::{ActiveRoom, DeclaredRules, RulesScope};

        let shipped = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game/ambition_content/assets/data/fighter_brain_ladder.ron"),
        )
        .unwrap();
        assert!(shipped.contains("reaction_ms: 500.0"), "the probe edits the first rung's reaction");
        let (pack, root) = pack_with("ladder_restater", "data/fighter_brain_ladder.ron", "fighter_brain_ladder", &shipped);
        let scope = RulesScope::Mode("probe_mode");
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(EmbeddedPackReloadPlugin::fighter_ladder(pack, scope));
        let mut declared = DeclaredRules::<FighterBrainLadder>::default();
        declared.declare(scope, lowered_fighter_brain_ladder(&pack.prepared()).cloned().expect("the probe states a ladder"));
        app.insert_resource(declared);
        let first_rung = |app: &App| {
            app.world()
                .resource::<DeclaredRules<FighterBrainLadder>>()
                .governing(ActiveRoom::live(Some("probe_mode")))
                .and_then(|ladder| ladder.level(1).map(|rung| rung.reaction_ms))
        };
        assert_eq!(first_rung(&app), Some(500.0));

        save_and_look(&mut app, &root.join("data/fighter_brain_ladder.ron"), &shipped.replacen("reaction_ms: 500.0", "reaction_ms: 499.0", 1));
        assert_eq!(first_rung(&app), Some(499.0));
        let _ = std::fs::remove_dir_all(root);
    }

    /// A pack in a new directory with one source of `schema` at `path`.
    fn pack_with(name: &str, path: &str, schema: &str, text: &str) -> (&'static EmbeddedPack, std::path::PathBuf) {
        let root = std::env::temp_dir().join(format!("live_reload_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::write(
            root.join("pack.ron"),
            format!(
                r#"(id: "live_reload_probe", version: "0.1.0", namespace: "probe", requires: [],
                    sources: [(path: "{path}", schema: "{schema}", version: 1)])"#
            ),
        )
        .unwrap();
        std::fs::write(root.join(path), text).unwrap();
        let leaked_root: &'static str = Box::leak(root.to_string_lossy().into_owned().into_boxed_str());
        (Box::leak(Box::new(EmbeddedPack::rooted(leaked_root, None))), root)
    }

    /// ⭐ Rows a pack shares a catalog with: a publication replaces the
    /// pack's own rows (changed, added, dropped) and keeps another
    /// provider's; an edit that takes another provider's id keeps the pack's
    /// rows.
    #[test]
    fn a_pack_restates_only_its_own_rows_of_a_shared_catalog() {
        use ambition_sprite_sheet::prop_sheets::{PropSheets, PropSheetsAppExt};
        use crate::sprite_sheet::prop_sheets::lowered_prop_sheets;

        let rows_of = |pack: &PreparedContentPack| lowered_prop_sheets(pack).cloned().unwrap_or_default();
        let (pack, root) = pack_with(
            "owned_rows",
            "data/prop_sheets.ron",
            "prop_sheets",
            r#"{ "probe_prop": (frame_sample_inset: 2), "probe_other": () }"#,
        );
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.register_prop_sheet_rows("owned_rows", &rows_of(&pack.prepared()));
        let (foreign, foreign_root) = pack_with("owned_rows_foreign", "data/prop_sheets.ron", "prop_sheets", r#"{ "foreign_prop": () }"#);
        app.register_prop_sheet_rows("foreign", &rows_of(&foreign.prepared()));
        let _ = std::fs::remove_dir_all(foreign_root);
        app.add_plugins(EmbeddedPackReloadPlugin::prop_sheets(pack, "owned_rows"));
        let kinds = |app: &App| {
            let mut kinds: Vec<String> =
                app.world().resource::<PropSheets>().iter().map(|(kind, _)| kind.to_string()).collect();
            kinds.sort();
            kinds
        };
        let source_of = |app: &App, kind: &str| {
            app.world().resource::<PropSheets>().iter().find(|(known, _)| *known == kind).map(|(_, source)| format!("{source:?}"))
        };
        let file = root.join("data/prop_sheets.ron");

        save_and_look(&mut app, &file, r#"{ "probe_prop": (frame_sample_inset: 5), "probe_new": () }"#);
        assert_eq!(kinds(&app), ["foreign_prop", "probe_new", "probe_prop"]);
        let mut authority = App::new();
        authority.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        authority.register_prop_sheet_rows("owned_rows", &rows_of(&EmbeddedPack::rooted(pack.root_on_disk().unwrap(), None).compile().unwrap()));
        assert_eq!(source_of(&app, "probe_prop"), source_of(&authority, "probe_prop"), "the row is the saved file's");
        assert_ne!(source_of(&app, "probe_prop"), source_of(&{
            let mut before = App::new();
            before.register_prop_sheet_rows("owned_rows", &rows_of(&{
                let (old, old_root) = pack_with("owned_rows_before", "data/prop_sheets.ron", "prop_sheets", r#"{ "probe_prop": (frame_sample_inset: 2) }"#);
                let compiled = old.compile().unwrap();
                let _ = std::fs::remove_dir_all(old_root);
                compiled
            }));
            before
        }, "probe_prop"), "the edit changed the row");

        save_and_look(&mut app, &file, r#"{ "probe_prop": (), "foreign_prop": () }"#);
        assert_eq!(kinds(&app), ["foreign_prop", "probe_new", "probe_prop"], "another provider's id is not taken");
        assert_eq!(source_of(&app, "probe_prop"), source_of(&authority, "probe_prop"), "the pack's rows are kept");

        // `probe_new` is the pack's since the first publication.
        save_and_look(&mut app, &file, r#"{ "probe_prop": () }"#);
        assert_eq!(kinds(&app), ["foreign_prop", "probe_prop"], "a row the pack added and then dropped is gone");
        let _ = std::fs::remove_dir_all(root);
    }

    /// An edit to the pack's cutscenes is the library's from the next
    /// session: the pack's scripts change, are added and are dropped, another
    /// provider's script stays, and an edit that takes its id is refused.
    #[test]
    fn an_edit_to_the_cutscenes_restates_only_the_packs_scripts() {
        use crate::cutscene::{CutsceneBeat, CutsceneLibrary, CutsceneScript};

        let (pack, root) = pack_with(
            "owned_cutscenes",
            "data/cutscenes.ron",
            "cutscene_library",
            r#"[(id: "probe_scene", beats: [Wait(seconds: 0.5)])]"#,
        );
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.init_resource::<CutsceneLibrary>();
        {
            let mut library = app.world_mut().resource_mut::<CutsceneLibrary>();
            library
                .state("probe", &[CutsceneScript::new("probe_scene", vec![CutsceneBeat::Wait { seconds: 0.5 }])])
                .unwrap();
            library.insert(CutsceneScript::new("foreign_scene", vec![CutsceneBeat::Wait { seconds: 1.0 }]));
        }
        app.add_plugins(EmbeddedPackReloadPlugin::cutscenes(pack, "probe"));
        let ids = |app: &App| app.world().resource::<CutsceneLibrary>().scripts().keys().cloned().collect::<Vec<_>>();
        let wait = |app: &App, id: &str| match app.world().resource::<CutsceneLibrary>().get(id).map(|script| script.beats[0].clone()) {
            Some(CutsceneBeat::Wait { seconds }) => Some(seconds),
            _ => None,
        };
        let file = root.join("data/cutscenes.ron");

        save_and_look(&mut app, &file, r#"[(id: "probe_scene", beats: [Wait(seconds: 0.75)]), (id: "probe_new", beats: [Wait(seconds: 0.1)])]"#);
        assert_eq!(ids(&app), ["foreign_scene", "probe_new", "probe_scene"]);
        assert_eq!(wait(&app, "probe_scene"), Some(0.75), "the script is the saved file's");

        save_and_look(&mut app, &file, r#"[(id: "probe_scene", beats: [Wait(seconds: 0.2)]), (id: "foreign_scene", beats: [Wait(seconds: 0.2)])]"#);
        assert_eq!(wait(&app, "foreign_scene"), Some(1.0), "another provider's script is not taken");
        assert_eq!(wait(&app, "probe_scene"), Some(0.75), "a refused edit keeps the pack's scripts");

        save_and_look(&mut app, &file, r#"[(id: "probe_scene", beats: [Wait(seconds: 0.75)])]"#);
        assert_eq!(ids(&app), ["foreign_scene", "probe_scene"], "a script the pack added and then dropped is gone");
        let _ = std::fs::remove_dir_all(root);
    }

    /// ⭐ An edit to the pack's music is the provider's music in the audio
    /// catalog from the next session, and another provider's music stays.
    #[test]
    fn an_edit_to_the_music_is_the_providers_music_from_the_next_session() {
        use crate::audio::catalog::{AudioCatalogAppExt, AudioCatalogRegistry};
        use crate::audio::content_schema::lowered_music_registry;

        let (pack, root) = pack_with(
            "audio",
            "data/music_registry.ron",
            "music_registry",
            r#"(default_track: "probe_theme", tracks: [(id: "probe_theme", display_name: "Probe Theme")])"#,
        );
        let (host, host_root) = pack_with(
            "audio_host",
            "data/music_registry.ron",
            "music_registry",
            r#"(default_track: "host_theme", tracks: [(id: "host_theme", display_name: "Host Theme")])"#,
        );
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.init_resource::<crate::actor::ActiveSessionScope>();
        pack.audio("probe").register(&mut app);
        app.register_audio_catalog_fragment(host.audio("host").into_fragment());
        let host_music = app.world().resource::<AudioCatalogRegistry>().music_for("host").cloned();
        app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().begin();

        save_and_look(
            &mut app,
            &root.join("data/music_registry.ron"),
            r#"(default_track: "probe_theme", tracks: [(id: "probe_theme", display_name: "Probe Theme"), (id: "probe_sting", display_name: "Probe Sting", one_shot: true)])"#,
        );
        let tracks = |app: &App| app.world().resource::<AudioCatalogRegistry>().music_for("probe").map(|music| music.tracks.len());
        assert_eq!(tracks(&app), Some(1), "the live session keeps its music");

        app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().clear();
        app.update();
        let authority = EmbeddedPack::rooted(pack.root_on_disk().unwrap(), None).compile().unwrap();
        let catalog = app.world().resource::<AudioCatalogRegistry>();
        assert_eq!(catalog.music_for("probe"), lowered_music_registry(&authority), "the provider's music is the saved file's");
        assert_eq!(catalog.music_for("host").cloned(), host_music, "another provider's music stays");
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(host_root);
    }

    /// ⭐ A publication is all of its owners or none. One save edits the
    /// rules and the music, and the music's new track takes another
    /// provider's id for another recording. The whole edit is refused: the
    /// old pack, its rules and its music stay selected, nothing is counted
    /// as published, and the refusal names the owner that refused.
    #[test]
    fn a_refused_owner_keeps_the_whole_publication_out() {
        use crate::audio::catalog::{AudioCatalogAppExt, AudioCatalogRegistry};
        let root = std::env::temp_dir().join(format!("live_reload_atomic_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::write(root.join("pack.ron"), r#"(id: "live_reload_probe", version: "0.1.0", namespace: "probe", requires: [],
            sources: [(path: "data/room_rules.ron", schema: "room_rules", version: 1),
                      (path: "data/music_registry.ron", schema: "music_registry", version: 1)])"#).unwrap();
        std::fs::write(root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(12))").unwrap();
        let music = |tracks: &str| format!(r#"(default_track: "probe_theme", tracks: [(id: "probe_theme", display_name: "Probe Theme"){tracks}])"#);
        std::fs::write(root.join("data/music_registry.ron"), music("")).unwrap();
        let leaked: &'static str = Box::leak(root.to_string_lossy().into_owned().into_boxed_str());
        let pack: &'static EmbeddedPack = Box::leak(Box::new(EmbeddedPack::rooted(leaked, None)));
        let (host, host_root) = pack_with("atomic_host", "data/music_registry.ron", "music_registry",
            r#"(default_track: "host_theme", tracks: [(id: "host_theme", display_name: "Host Theme")])"#);

        let mut app = app_watching(pack, &["room_rules"]);
        pack.audio("probe").register(&mut app);
        app.register_audio_catalog_fragment(host.audio("host").into_fragment());
        let (rules, catalog) = (heavy(&pack.prepared()), app.world().resource::<AudioCatalogRegistry>().music_for("probe").cloned());

        std::fs::write(root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))").unwrap();
        save_and_look(&mut app, &root.join("data/music_registry.ron"),
            &music(r#", (id: "host_theme", display_name: "Taken", asset_path: Some("audio/music/taken.ogg"))"#));
        app.update();
        let watch = watch_of(&app, pack);
        assert_eq!(watch.published, 0, "a refused owner counts nothing as published");
        assert!(!watch.is_staged(), "the refused edit is not kept to be tried again");
        let refused = watch.refused.clone().unwrap_or_default();
        assert!(refused.contains("audio") && refused.contains("host_theme"), "the refusal names its owner and why: {refused:?}");
        assert_eq!(heavy(&pack.selected_in(app.world())), rules, "the old pack's rules stay selected");
        assert_eq!(app.world().resource::<AudioCatalogRegistry>().music_for("probe").cloned(), catalog, "the old music stays");
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(host_root);
    }

    /// The pickup-art restater replaces the pack's entries in the manifest
    /// with the saved file's, and keeps another provider's.
    #[test]
    fn the_pickup_art_restater_restates_the_packs_entries() {
        use crate::platformer::world_item_art::{WorldItemArtAppExt, WorldItemArtEntry, WorldItemArtManifest};

        let (pack, root) = pack_with(
            "world_item_art",
            "data/world_item_art.ron",
            "world_item_art",
            r#"{ "probe_wand": (path: "sprites/full/props/probe_wand.png", size: (24.0, 31.0)), "probe_orb": (path: "sprites/full/props/probe_orb.png", size: (8.0, 8.0)) }"#,
        );
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.state_world_item_art("probe", pack.world_item_art());
        app.register_world_item_art([WorldItemArtEntry::new("host_key", "sprites/full/props/key.png", bevy::math::Vec2::new(16.0, 16.0))]);
        app.add_plugins(EmbeddedPackReloadPlugin::world_item_art(pack, "probe"));

        save_and_look(
            &mut app,
            &root.join("data/world_item_art.ron"),
            r#"{ "probe_wand": (path: "sprites/full/props/probe_wand.png", size: (30.0, 31.0)) }"#,
        );
        let effective: Vec<WorldItemArtEntry> =
            app.world().resource::<WorldItemArtManifest>().effective().into_iter().cloned().collect();
        let authority = super::super::world_item_art_entries(&EmbeddedPack::rooted(pack.root_on_disk().unwrap(), None).compile().unwrap());
        assert_eq!(
            effective,
            [WorldItemArtEntry::new("host_key", "sprites/full/props/key.png", bevy::math::Vec2::new(16.0, 16.0)), authority[0].clone()],
            "the pack's entries are the saved file's, and another provider's stays"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// ⭐ An edit to a character's move table, or to the cast's catalog, is
    /// what the next session's cast plays: the cast revision is staged and
    /// published between sessions with its catalog, the published definition
    /// carries the saved file's move, an added row is a character, and a
    /// dropped row is retired.
    #[test]
    fn an_edit_to_the_cast_is_played_by_the_next_sessions_cast() {
        use ambition_characters::prepared::{close_preparation_barrier_admitting, PreparedCharacterRegistry};

        let root = std::env::temp_dir().join(format!("live_reload_cast_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data")).unwrap();
        std::fs::write(
            root.join("pack.ron"),
            r#"(id: "live_reload_probe", version: "0.1.0", namespace: "probe", requires: [], sources: [
                (path: "data/cast.ron", schema: "character_catalog", version: 2),
                (path: "data/newcomer.ron", schema: "moveset", version: 1),
            ])"#,
        )
        .unwrap();
        std::fs::write(
            root.join("data/cast.ron"),
            r#"(
                brain_presets: { "stand_still": StandStill },
                action_set_presets: { "peaceful": (move_style: Walk) },
                characters: {
                    "newcomer": (
                        display_name: "Newcomer", manifest: "newcomer.ron", tier: MainHall,
                        body_kind: Standard, composition: None, default_brain: "stand_still",
                        default_action_set: "peaceful", tags: [],
                    ),
                },
            )"#,
        )
        .unwrap();
        let moves = |duration: f32| {
            format!(
                r#"(schema_version: 1, entities: [(id: "newcomer", contracts: (moveset: Some((
                    verbs: {{ "attack": "newcomer_jab" }},
                    moves: [(id: "newcomer_jab", clip: (clip: "jab"), duration_s: {duration},
                        windows: [(start_s: 0.0, end_s: {duration}, tag: Recovery, volumes: [])])],
                ))))])"#
            )
        };
        std::fs::write(root.join("data/newcomer.ron"), moves(0.25)).unwrap();
        let leaked_root: &'static str = Box::leak(root.to_string_lossy().into_owned().into_boxed_str());
        let pack: &'static EmbeddedPack = Box::leak(Box::new(EmbeddedPack::rooted(leaked_root, None)));

        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.init_resource::<crate::actor::ActiveSessionScope>();
        app.init_resource::<crate::combat::technique::InstalledTechniques>();
        pack.cast("probe", None).register(&mut app);
        close_preparation_barrier_admitting(app.world_mut(), &Default::default());
        let jab = |app: &App| {
            app.world()
                .resource::<PreparedCharacterRegistry>()
                .get("newcomer")
                .and_then(|newcomer| newcomer.kit.projectable_moveset().cloned())
                .and_then(|moves| moves.move_by_id("newcomer_jab").map(|jab| jab.duration_s))
        };
        assert_eq!(jab(&app), Some(0.25), "the premise: the cast plays the file as it was at start");
        app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().begin();

        save_and_look(&mut app, &root.join("data/newcomer.ron"), &moves(0.5));
        assert_eq!(jab(&app), Some(0.25), "the live session keeps its cast");

        app.world_mut().resource_mut::<crate::actor::ActiveSessionScope>().clear();
        app.update();
        let authority = EmbeddedPack::rooted(leaked_root, None);
        assert_eq!(
            jab(&app),
            authority.moveset("newcomer").move_by_id("newcomer_jab").map(|jab| jab.duration_s),
            "the next session's cast plays the saved file"
        );
        assert_eq!(jab(&app), Some(0.5));

        // A row added to the catalog is a character of the next session's
        // cast and of the catalog; a row dropped again is retired from both.
        let cast_with = |rival: bool| {
            let rival = if rival {
                r#""rival": (
                    display_name: "Rival", manifest: "rival.ron", tier: MainHall,
                    body_kind: Standard, composition: None, default_brain: "stand_still",
                    default_action_set: "peaceful", tags: [],
                ),"#
            } else {
                ""
            };
            format!(
                r#"(
                    brain_presets: {{ "stand_still": StandStill }},
                    action_set_presets: {{ "peaceful": (move_style: Walk) }},
                    characters: {{
                        "newcomer": (
                            display_name: "Newcomer", manifest: "newcomer.ron", tier: MainHall,
                            body_kind: Standard, composition: None, default_brain: "stand_still",
                            default_action_set: "peaceful", tags: [],
                        ),
                        {rival}
                    }},
                )"#
            )
        };
        let rival = |app: &App| {
            (
                app.world().resource::<PreparedCharacterRegistry>().get("rival").is_some(),
                app.world()
                    .resource::<ambition_characters::actor::character_catalog::CharacterCatalog>()
                    .data()
                    .characters
                    .contains_key("rival"),
            )
        };
        assert_eq!(rival(&app), (false, false), "the premise: no rival yet");
        save_and_look(&mut app, &root.join("data/cast.ron"), &cast_with(true));
        assert_eq!(rival(&app), (true, true), "an added row is a character of the cast and of the catalog");
        save_and_look(&mut app, &root.join("data/cast.ron"), &cast_with(false));
        assert_eq!(rival(&app), (false, false), "a dropped row is retired from the cast and the catalog");
        assert_eq!(jab(&app), Some(0.5), "the other character keeps its moves");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A host of two demos watches both packs, and a second add of one pack
    /// does not watch it twice.
    #[test]
    fn each_pack_is_watched_once() {
        let (first, first_root) = pack_with_rules("first", "(heavy_hit_damage: Some(12))");
        let (second, second_root) = pack_with_rules("second", "(heavy_hit_damage: Some(12))");
        let mut app = app_watching(first, &["room_rules"]);
        app.add_plugins(EmbeddedPackReloadPlugin {
            pack: first,
            live: &["room_rules"],
            restated: vec![Restater::new("room_rules", restate_probe)],
        });
        app.add_plugins(EmbeddedPackReloadPlugin { pack: second, live: &["room_rules"], restated: Vec::new() });
        let watches = app.world().resource::<EmbeddedPackWatches>();
        assert_eq!(watches.0.len(), 2);
        let schemas: Vec<_> = watches.of(first).expect("the first pack is watched").schemas().collect();
        assert_eq!(schemas, ["room_rules", "room_rules"], "the second add gives its restater to the same watch");
        assert!(watches.of(second).is_some());
        let _ = std::fs::remove_dir_all(first_root);
        let _ = std::fs::remove_dir_all(second_root);
    }

    /// A live schema the pack does not state is refused when the plugin is
    /// added.
    #[test]
    #[should_panic(expected = "the live schema `room_rulez` is not a schema of the pack")]
    fn a_live_schema_the_pack_does_not_state_is_refused() {
        let (pack, _root) = pack_with_rules("typo", "(heavy_hit_damage: Some(12))");
        let _ = app_watching(pack, &["room_rulez"]);
    }

    /// The control: the same edit to a schema the game reads only when it
    /// starts is refused, and nothing is published.
    #[test]
    fn an_edit_to_a_schema_read_at_start_is_refused() {
        let (pack, root) = pack_with_rules("read_at_start", "(heavy_hit_damage: Some(12))");
        let mut app = app_watching(pack, &[]);
        let before = heavy(&pack.prepared());

        save_and_look(&mut app, &root.join("data/room_rules.ron"), "(heavy_hit_damage: Some(30))");
        app.update();
        let watch = watch_of(&app, pack);
        let why = watch.refused.as_deref().expect("the edit is refused");
        assert!(why.contains("room_rules") && why.contains("restart"), "{why}");
        assert_eq!(watch.published, 0);
        assert_eq!(heavy(&pack.selected_in(app.world())), before);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A value the schema refuses is refused with its field named, and a save
    /// that puts the text back publishes nothing.
    #[test]
    fn a_refused_value_names_its_field_and_an_unchanged_save_publishes_nothing() {
        let (pack, root) = pack_with_rules("refused", "(heavy_hit_damage: Some(12))");
        let mut app = app_watching(pack, &["room_rules"]);
        let file = root.join("data/room_rules.ron");
        let before = heavy(&pack.prepared());

        save_and_look(&mut app, &file, "(heavy_hit_damage: Some(0))");
        let why = watch_of(&app, pack).refused.clone().expect("a damage of 0 is refused");
        assert!(why.contains("heavy_hit_damage") && why.contains("room_rules.ron"), "{why}");

        save_and_look(&mut app, &file, "(heavy_hit_damage: Some(12))");
        app.update();
        let watch = watch_of(&app, pack);
        assert!(!watch.is_staged() && watch.refused.is_none() && watch.published == 0);
        assert_eq!(heavy(&pack.selected_in(app.world())), before);
        let _ = std::fs::remove_dir_all(root);
    }
}
