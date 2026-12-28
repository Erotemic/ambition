//! The Sanic experience provider.

use bevy::prelude::*;

#[cfg(test)]
use ambition_platformer2d::content::hole;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::gameplay_presentation::profiles;
use ambition_platformer2d::provider::{AuthoredCatalogFragments, PlatformerExperienceAuthoring};
use ambition_platformer2d::world::rooms::RoomSet;
use ambition_platformer2d::session::StartingCharacter;
use ambition_platformer2d::runtime::PreparedPlatformerSource;

use crate::{
    sanic_darkness, sanic_highway, sanic_speedway, SanicRulesPlugin, AVECICICIC_CHARACTER_ID,
    SPEEDWAY_ROOM_ID,
};

pub const SANIC_EXPERIENCE: &str = "sanic";
pub const SANIC_GAMEPLAY_ROUTE: &str = "sanic_gameplay";
pub const SANIC_SELECT_ROUTE: &str = "sanic_select";
pub const SANIC_LAUNCHER_ROUTE: &str = "sanic_launcher";

#[derive(Clone)]
pub struct SanicSessionWorld {
    pub geometry: ae::RoomGeometry,
    pub room_set: RoomSet,
    pub starting_character: StartingCharacter,
}

/// Which act a session enters at. Set once, before the app is built, by a
/// binary's `--act` flag. The Act 3 profile selects Act 3 when this is unset.
static START_ROOM: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn start_room() -> &'static str {
    START_ROOM.get().map(String::as_str).unwrap_or_else(|| {
        if ambition_platformer2d::scripted_input::autoplay_from_env().as_deref() == Some(crate::autoplay::ACT3_PROFILE) {
            crate::DARKNESS_ROOM_ID
        } else {
            SPEEDWAY_ROOM_ID
        }
    })
}

/// Enter the session at act `act` (1, 2, or 3) instead of Act 1: for playing or
/// photographing a later act without finishing the ones before it. Call before
/// building the app; the first call wins.
pub fn start_at_act(act: u32) -> Result<(), String> {
    // Before any App is built, its compiled source is the only generation.
    let pack = crate::pack::PACK.prepared();
    let rules = crate::rules::sanic_rules_in(&pack);
    let acts = &rules.acts;
    let room = act
        .checked_sub(1)
        .and_then(|index| acts.get(index as usize))
        .ok_or_else(|| format!("Sanic has acts 1 to {}, not {act}", acts.len()))?;
    let _ = START_ROOM.set(room.room.clone());
    Ok(())
}

pub fn sanic_session_world(pack: &ambition_platformer2d::content::PreparedContentPack, sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent) -> SanicSessionWorld {
    sanic_session_world_for(pack, sprite_content, crate::select::Runner::default())
}

fn sanic_session_world_for(
    pack: &ambition_platformer2d::content::PreparedContentPack,
    sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent,
    runner: crate::select::Runner,
) -> SanicSessionWorld {
    let start = start_room();
    let rooms = vec![sanic_speedway(pack, sprite_content), sanic_highway(pack, sprite_content), sanic_darkness(pack, sprite_content)];
    let geometry = ae::RoomGeometry(
        rooms
            .iter()
            .find(|room| room.id == start)
            .expect("the start room is one of the acts")
            .world
            .clone(),
    );
    // Each act's `next_room` says where its goal leads.
    let room_set = RoomSet::from_parts_or_panic(start, rooms, Vec::new());
    SanicSessionWorld {
        geometry,
        room_set,
        starting_character: StartingCharacter::new(runner.character_id()),
    }
}

/// Read the starting room's theme before sprite preparation and activation.
pub fn sanic_starting_room_metadata() -> ambition_platformer2d::world::rooms::RoomMetadata {
    use ambition_platformer2d::ldtk_map::LdtkProject;
    let start = start_room();
    for world in [&crate::SPEEDWAY_WORLD, &crate::HIGHWAY_WORLD, &crate::DARKNESS_WORLD] {
        let project = LdtkProject::from_json_str(&crate::world_text(world))
            .expect("the Sanic world must parse");
        let mut levels = project.levels.iter().filter(|level| level.active_area() == start).peekable();
        if levels.peek().is_some() {
            let mut metadata = ambition_platformer2d::world::rooms::RoomMetadata::default();
            for level in levels {
                metadata.merge(level.level_metadata());
            }
            return metadata;
        }
    }
    panic!("the Sanic worlds must contain starting room {start}");
}

pub fn sanic_authored_catalogs() -> AuthoredCatalogFragments {
    AuthoredCatalogFragments::new(AVECICICIC_CHARACTER_ID, SANIC_EXPERIENCE)
        .with_music()
        .with_procedural_sfx()
        .with_packed_sfx()
}

pub struct SanicExperiencePlugin;

/// The controls of this game. Run and jump. The spin dash is on Attack, and the change of form on Utility.
pub fn controls() -> ambition_platformer2d::input::GameControls {
    use ambition_platformer2d::input::verbs;
    ambition_platformer2d::input::GameControls::speaking([
        verbs::JUMP, verbs::SHORT_HOP, verbs::ATTACK, verbs::UTILITY, verbs::INTERACT,
    ])
}

impl Plugin for SanicExperiencePlugin {
    fn build(&self, app: &mut App) {
        crate::install_sanic_content(app);
        ambition_platformer2d::input::DeclareGameControls::declare_game_controls(app, SANIC_EXPERIENCE, controls());
        crate::select::install(app);
        // A development build reads the three acts off disk, so the
        // developer's world reload reads them again into the running session.
        ambition_platformer2d::provider::declare_world_reload_source(
            app,
            SANIC_EXPERIENCE,
            ambition_platformer2d::provider::WorldReloadSource {
                files: [&crate::SPEEDWAY_WORLD, &crate::HIGHWAY_WORLD, &crate::DARKNESS_WORLD]
                    .into_iter()
                    .filter(|world| world.embedded.is_none())
                    .map(|world| std::path::PathBuf::from(world.file))
                    .collect(),
                read: read_sanic_world,
            },
        );
        let pack = crate::pack::PACK.selected_in(app.world());
        let text = crate::text::sanic_text_in(&pack);
        PlatformerExperienceAuthoring::new(
            SANIC_EXPERIENCE,
            SANIC_GAMEPLAY_ROUTE,
            crate::text::line(text, "launcher.label"),
            crate::text::line(text, "launcher.description"),
            crate::text::line(text, "launcher.preparing"),
            sanic_authored_catalogs(),
        )
        // The look of its launcher row.
        .with_launcher_look("open_sky")
        .entered_at(SANIC_SELECT_ROUTE)
        // Speed is the whole game: soft velocity-aware framing on every
        // platform, so the camera leads the runner instead of trailing it.
        .with_presentation_profiles(profiles::high_speed_full_bleed())
        .with_defense_presentation(
            ambition_platformer2d::platformer::gameplay_presentation::DefensePresentationPolicy::shared_iframe_blink(),
        )
        .install(app, sanic_prepared_session_world);
        crate::hud_values::install(app);
        crate::pack::PACK.state_hud(app, SANIC_GAMEPLAY_ROUTE);
        app.add_plugins(SanicRulesPlugin::hosted());
    }
}

/// The provider's authored speedway source for the shared preparation lifecycle.
fn sanic_prepared_session_world(
    sprite_content: bevy::prelude::Res<ambition_platformer2d::sprite_sheet::SpriteContent>,
    packs: ambition_platformer2d::content::SelectedPacks,
    runner: Res<crate::select::SelectedRunner>,
) -> PreparedPlatformerSource {
    let source = sanic_session_world_for(&packs.of(&crate::pack::PACK), &sprite_content, runner.0);
    PreparedPlatformerSource::new(
        SANIC_EXPERIENCE,
        source.room_set,
        source.geometry,
        source.starting_character,
    )
}

/// The three acts, read from their files at `paths` (speedway, highway,
/// darkness): what the developer's world reload publishes into the running
/// session.
fn read_sanic_world(
    world: &World,
    paths: &[std::path::PathBuf],
    active: &PreparedPlatformerSource,
) -> Result<PreparedPlatformerSource, Vec<String>> {
    let [speedway, highway, darkness] = paths else {
        return Err(vec![format!("Sanic's world is three act files; {} are watched", paths.len())]);
    };
    let read = |path: &std::path::PathBuf| {
        std::fs::read_to_string(path).map_err(|error| vec![format!("{} is not readable: {error}", path.display())])
    };
    let sprite_content = world
        .get_resource::<ambition_platformer2d::sprite_sheet::SpriteContent>()
        .ok_or_else(|| vec!["the sprite content is not installed".to_string()])?;
    let generation = crate::pack::PACK.selected_in(world);
    let rooms = vec![
        crate::sanic_speedway_from(&generation, sprite_content, &read(speedway)?)?,
        crate::sanic_highway_from(&generation, sprite_content, &read(highway)?)?,
        crate::sanic_darkness_from(&generation, sprite_content, &read(darkness)?)?,
    ];
    let room_set = RoomSet::try_from_parts(active.active_room_id(), rooms, Vec::new())
        .map_err(|refused| vec![refused.to_string()])?;
    let geometry = ae::RoomGeometry(room_set.activation_spec().world.clone());
    Ok(active.with_world(room_set, geometry))
}

#[cfg(test)]
use crate::hud_values::{results_card, title_card};

#[cfg(test)]
mod tests {
    use super::*;

    /// The act cards' words are his text file's; the code fills the act's
    /// name and number, and the time, rings and score of a clear.
    #[test]
    fn his_cards_say_what_his_text_file_states() {
        let pack = crate::pack::PACK.prepared();
        let (rules, text) = (crate::rules::sanic_rules_in(&pack), crate::text::sanic_text_in(&pack));
        assert_eq!(title_card(text, "COVE HIGHWAY", 2), text.fill("card.act_title", &[hole("name", &"COVE HIGHWAY"), hole("number", &2)]));
        let score = crate::act_score(rules, 65.0, 12);
        assert_eq!(
            results_card(rules, text, 65.0, 12),
            text.fill("card.act_clear", &[hole("time", &"1:05"), hole("rings", &12), hole("score", &score)])
        );
        assert!(results_card(rules, text, 65.0, 12).contains("1:05"), "the shipped card shows the time");
    }
}
