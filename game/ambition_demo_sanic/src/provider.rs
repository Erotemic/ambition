//! The Sanic experience provider.

use bevy::prelude::*;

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
    use ambition_platformer2d::input::InputAction as Verb;
    ambition_platformer2d::input::GameControls::speaking([
        Verb::Jump, Verb::ShortHop, Verb::Attack, Verb::Utility, Verb::Interact,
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
        // The ring tally. One declared readout; the engine never learns what a
        // ring is — `publish_sanic_ring_readout` writes the word "RINGS".
        .with_hud(
            ambition_platformer2d::platformer::gameplay_presentation::HudDeclaration::new()
                .slot(
                    ambition_platformer2d::platformer::gameplay_presentation::HudSlotSpec::new(RINGS_HUD_SLOT)
                        .with_region(ambition_platformer2d::platformer::gameplay_presentation::SurroundRegion::Top)
                        .with_font_size(22.0)
                        .with_color([1.0, 0.85, 0.25, 1.0]),
                )
                // The clock of the act, beside the rings.
                .slot(
                    ambition_platformer2d::platformer::gameplay_presentation::HudSlotSpec::new(TIME_HUD_SLOT)
                        .with_region(ambition_platformer2d::platformer::gameplay_presentation::SurroundRegion::Top)
                        .with_order(1)
                        .with_font_size(22.0)
                        .with_color([0.96, 0.97, 1.0, 1.0]),
                )
                // The name of the act, for its first seconds.
                .slot(
                    ambition_platformer2d::platformer::gameplay_presentation::HudSlotSpec::new(TITLE_HUD_SLOT)
                        .with_order(98)
                        .with_font_size(34.0)
                        .with_color([1.0, 1.0, 1.0, 1.0])
                        .centered(),
                )
                // The results card. Published only while the act is cleared, so it
                // needs no hide path — an unpublished slot draws nothing.
                .slot(
                    ambition_platformer2d::platformer::gameplay_presentation::HudSlotSpec::new(RESULTS_HUD_SLOT)
                        .with_order(99)
                        .with_font_size(30.0)
                        .with_color([1.0, 0.94, 0.60, 1.0])
                        .centered(),
                ),
        )
        .with_defense_presentation(
            ambition_platformer2d::platformer::gameplay_presentation::DefensePresentationPolicy::shared_iframe_blink(),
        )
        .install(app, sanic_prepared_session_world);
        // Sanic's readouts, only while Sanic is on screen: in the hub, another
        // game's player has HUD facts too.
        app.add_systems(
            bevy::prelude::Update,
            bevy::prelude::IntoScheduleConfigs::run_if(
                publish_sanic_ring_readout,
                ambition_platformer2d::game_shell::shell_scope_is_on_screen_or_routing(SANIC_EXPERIENCE),
            ),
        );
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

/// The slot id Sanic's ring tally publishes into. Opaque to the engine.
pub const RINGS_HUD_SLOT: &str = "sanic_rings";

/// The end-of-act results card.
pub const RESULTS_HUD_SLOT: &str = "sanic_results";

/// The clock of the act.
pub const TIME_HUD_SLOT: &str = "sanic_time";

/// The name of the act, shown as it begins.
pub const TITLE_HUD_SLOT: &str = "sanic_title";

/// Publish the ring count into the declared HUD.
///
/// Rings are ordinary `currency:1` pickups: the shared economy credits the
/// collector's `BodyWallet`, and `PlayerHudFacts` republishes that balance
/// for the controlled subject every tick. This reads the fact, names it
/// "RINGS", and hands it to the slot.
fn publish_sanic_ring_readout(
    facts: bevy::prelude::Res<ambition_platformer2d::sim_view::PlayerHudFacts>,
    act: bevy::prelude::Query<&crate::SanicActState>,
    runner: bevy::prelude::Query<
        bevy::prelude::Entity,
        bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>,
    >,
    // The room the runner is in: its act has the name the title card shows.
    rooms: ambition_platformer2d::world::rooms::LiveRoomSpecs,
    mut readouts: bevy::prelude::ResMut<ambition_platformer2d::platformer::gameplay_presentation::HudReadouts>,
    packs: ambition_platformer2d::content::SelectedPacks,
) {
    if !facts.present {
        return;
    }
    let (rules, text) = (crate::rules::sanic_rules(&packs), crate::text::sanic_text(&packs));
    readouts.set_labelled(RINGS_HUD_SLOT, crate::text::line(&text, "hud.rings"), facts.balance);

    // The clock: the act's own, which stops when the act is cleared.
    let running = act.iter().find_map(|state| match state.phase {
        crate::SanicActPhase::Running => Some(state.elapsed),
        crate::SanicActPhase::Cleared { .. } => None,
    });
    match running.or_else(|| {
        act.iter().find_map(|state| match state.phase {
            crate::SanicActPhase::Cleared { time, .. } => Some(time),
            crate::SanicActPhase::Running => None,
        })
    }) {
        Some(seconds) => readouts.set_labelled(TIME_HUD_SLOT, crate::text::line(&text, "hud.time"), crate::act_clock_text(seconds)),
        None => readouts.clear_slot(TIME_HUD_SLOT),
    }

    // The name of the act, while the act is young.
    let title = running
        .filter(|elapsed| *elapsed < rules.act.title_seconds)
        .and_then(|_| runner.single().ok())
        .and_then(|runner| rooms.spec_of(runner))
        .and_then(|spec| crate::act_title(&rules, &spec.id));
    match title {
        Some((name, number)) => readouts.set(
            TITLE_HUD_SLOT,
            ambition_platformer2d::platformer::gameplay_presentation::HudReadout::bare(title_card(&text, &name, number)),
        ),
        None => readouts.clear_slot(TITLE_HUD_SLOT),
    }

    // The results card, published only while the act is cleared.
    match act.iter().find_map(|state| match state.phase {
        crate::SanicActPhase::Cleared { time, rings, .. } => Some((time, rings)),
        crate::SanicActPhase::Running => None,
    }) {
        Some((time, rings)) => readouts.set(
            RESULTS_HUD_SLOT,
            ambition_platformer2d::platformer::gameplay_presentation::HudReadout::bare(results_card(&rules, &text, time, rings)),
        ),
        None => readouts.clear_slot(RESULTS_HUD_SLOT),
    }
}

/// The card while an act is young: its name and its number.
pub fn title_card(text: &ambition_platformer2d::content::ShownText, name: &str, number: u8) -> String {
    text.fill("card.act_title", &[hole("name", &name), hole("number", &number)])
}

/// The card when an act is cleared after `time` seconds with `rings` held.
pub fn results_card(rules: &crate::rules::SanicRules, text: &ambition_platformer2d::content::ShownText, time: f32, rings: i32) -> String {
    text.fill(
        "card.act_clear",
        &[hole("time", &crate::act_time_text(time)), hole("rings", &rings), hole("score", &crate::act_score(rules, time, rings))],
    )
}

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
