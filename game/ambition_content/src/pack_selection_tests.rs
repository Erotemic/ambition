//! Can two `App`s in one process select different packs? Fast-iteration I3
//! step 1's acceptance: *"Two Apps can select different packs without
//! contamination."*
//!
//! `pack::shipped()` is a process-wide `OnceLock`: the first caller compiles,
//! and every later caller in any App or test receives that value. So an App
//! whose runtime content read it could not disagree with another App, a reload
//! had nowhere to put a new pack, and a test could not give a composition its
//! own content.
//!
//! Two kinds of arm:
//!
//! * the move-table arms compose a cast only and read the prepared registry;
//! * the family arms compose the REAL [`crate::AmbitionContentPlugin`] over a
//!   pack that disagrees with the shipped one in every family the plugin
//!   installs, and read what each App installed. Lowering a family from two
//!   explicit packs would prove the lowerer takes an argument; these arms prove
//!   composition honors the App's selection.
//!
//! The music-cue catalog is installed only under the `audio` feature and is not
//! read back here. Its reader takes the pack by argument, so a boot read does
//! not compile, and `music::tests` shows the catalog follows its pack.

use super::*;

/// Every move in every move-table source, half a second longer.
///
/// A typed edit, not a text substitution: a regex bump would change anything
/// else in the file that matched.
///
/// Lengthening is safe: a window must lie inside `[0, duration_s]`, so a
/// longer move cannot invalidate a window that fit. Shortening could, and the
/// refusal would look like a selection failure.
fn half_a_second_longer(path: &str, text: String) -> String {
    if !path.starts_with("data/movesets/") {
        return text;
    }
    let mut doc = ambition_entity_catalog::EntityCatalogDoc::parse(&text)
        .expect("a shipped move table parses");
    for entity in &mut doc.entities {
        if let Some(moveset) = entity.contracts.moveset.as_mut() {
            for spec in &mut moveset.moves {
                spec.duration_s += 0.5;
            }
        }
    }
    doc.to_ron().expect("and serializes back")
}

/// A composition that registered its declared cast against `pack`.
fn app_selecting(pack: std::sync::Arc<PreparedContentPack>) -> bevy::prelude::App {
    let mut app = bevy::prelude::App::new();
    select_pack(&mut app, pack).expect("nothing has consumed the selection yet");
    crate::character_catalog::register_cast(&mut app);
    // The raw road, named. This fixture installs no technique handlers, so real
    // admission would withhold every character naming a native effect, which is
    // not what this test asks.
    ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());
    app
}

/// The subject: a character that is in a shipped move table and in the
/// buildable cast, derived, not named.
///
/// Derived, so a roster change does not break a test about pack selection.
fn a_character_in_both(pack: &PreparedContentPack) -> String {
    let table = ambition_characters::moveset_content_schema::lowered_movesets(pack)
        .expect("the shipped pack carries a move section");
    let buildable: std::collections::BTreeSet<&str> =
        crate::character_catalog::shipped_buildable_cast().collect();
    table
        .keys()
        .find(|id| buildable.contains(id.as_str()))
        .expect(
            "no shipped move table names a buildable character, so every arm \
             below would be about a cast that plays nothing",
        )
        .clone()
}

fn duration_of(app: &bevy::prelude::App, id: &str) -> f32 {
    app.world()
        .resource::<ambition_characters::prepared::PreparedCharacterRegistry>()
        .get(id)
        .unwrap_or_else(|| panic!("`{id}` is published"))
        .kit
        .projectable_moveset()
        .unwrap_or_else(|| panic!("`{id}` carries a moveset"))
        .moves[0]
        .duration_s
}

/// The premise first: the two packs must differ, or "no contamination" is
/// satisfied by two Apps reading one pack.
#[test]
fn the_two_packs_really_do_disagree() {
    let shipped = compile_pack().expect("the shipped pack compiles");
    let edited = compile_pack_with(half_a_second_longer).expect("the edited pack compiles");
    let who = a_character_in_both(&shipped);

    let read = |pack: &PreparedContentPack| {
        ambition_characters::moveset_content_schema::lowered_movesets(pack).expect("a section")
            [&who]
            .moves[0]
            .duration_s
    };
    assert!(
        (read(&edited) - read(&shipped) - 0.5).abs() < 1e-6,
        "the edit did not reach the compiled pack: {} vs {}",
        read(&shipped),
        read(&edited)
    );
}

/// Two Apps, two packs, no contamination: I3 step 1's acceptance.
#[test]
fn two_apps_select_different_packs_without_contamination() {
    let shipped = std::sync::Arc::new(compile_pack().expect("compiles"));
    let edited = std::sync::Arc::new(compile_pack_with(half_a_second_longer).expect("compiles"));
    let who = a_character_in_both(&shipped);

    let first = app_selecting(std::sync::Arc::clone(&shipped));
    let second = app_selecting(std::sync::Arc::clone(&edited));

    assert!(
        (duration_of(&second, &who) - duration_of(&first, &who) - 0.5).abs() < 1e-6,
        "`{who}` plays {} in the App that selected the shipped pack and {} in the \
         App that selected the edited one — the two Apps are reading one pack",
        duration_of(&first, &who),
        duration_of(&second, &who)
    );
}

/// Order does not decide it. With a `OnceLock`, whichever App ran first would
/// win for the whole process.
#[test]
fn the_app_that_selects_second_still_gets_its_own_pack() {
    let shipped = std::sync::Arc::new(compile_pack().expect("compiles"));
    let edited = std::sync::Arc::new(compile_pack_with(half_a_second_longer).expect("compiles"));
    let who = a_character_in_both(&shipped);

    let first = app_selecting(std::sync::Arc::clone(&edited));
    let second = app_selecting(std::sync::Arc::clone(&shipped));
    assert!(
        (duration_of(&first, &who) - duration_of(&second, &who) - 0.5).abs() < 1e-6,
        "the App that selected FIRST decided what the second one plays"
    );
}

/// An App that selects nothing still gets the boot pack, which every
/// composition relies on.
#[test]
fn an_app_that_selects_nothing_reads_the_boot_pack() {
    let shipped = compile_pack().expect("compiles");
    let who = a_character_in_both(&shipped);
    let mut app = bevy::prelude::App::new();
    crate::character_catalog::register_cast(&mut app);
    ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());

    let expected = ambition_characters::moveset_content_schema::lowered_movesets(&shipped)
        .expect("a section")[&who]
        .moves[0]
        .duration_s;
    assert!(
        (duration_of(&app, &who) - expected).abs() < 1e-6,
        "an App that selected nothing did not get the shipped pack"
    );
}

/// The App tells the engine which pack. `install_selection` publishes an
/// `ambition_platformer2d_runtime::SelectedContentIdentity` beside the pack,
/// and `prepare_platformer_content` folds it into the prepared content's
/// fingerprint, so sessions prepared under different move tables are
/// different content generations.
///
/// The provider-side test proves the section reaches the fingerprint, using
/// hand-written identity strings, so it cannot see whether this crate puts
/// anything distinguishing into it: dropping `pack.fingerprint` from the
/// format string would pass there. This test catches that.
#[test]
fn two_different_packs_publish_two_different_content_identities() {
    use ambition_platformer2d_runtime::SelectedContentIdentity;

    let shipped = std::sync::Arc::new(compile_pack().expect("compiles"));
    let edited = std::sync::Arc::new(compile_pack_with(half_a_second_longer).expect("compiles"));
    assert_ne!(
        shipped.fingerprint, edited.fingerprint,
        "the premise: the two packs differ"
    );
    assert_eq!(
        (shipped.id.clone(), shipped.version.clone()),
        (edited.id.clone(), edited.version.clone()),
        "the two packs differ in id or version, so this arm would pass without \
         the fingerprint reaching the identity at all"
    );

    let identity_of = |pack: std::sync::Arc<PreparedContentPack>| {
        let mut app = bevy::prelude::App::new();
        select_pack(&mut app, pack).expect("nothing has consumed the selection yet");
        app.world().resource::<SelectedContentIdentity>().0.clone()
    };
    assert_ne!(
        identity_of(shipped),
        identity_of(edited),
        "two packs that differ only in their CONTENT publish the same identity, \
         so the engine cannot tell one generation from the other"
    );
}

/// An App that selects nothing publishes nothing. `None` is a real answer
/// ("this composition has no content pack"), and the provider's own test
/// asserts it is a third distinct generation.
#[test]
fn an_app_that_selects_nothing_publishes_no_content_identity() {
    let app = bevy::prelude::App::new();
    assert!(app
        .world()
        .get_resource::<ambition_platformer2d_runtime::SelectedContentIdentity>()
        .is_none());
}

// ---------------------------------------------------------------------------
// Whole-composition arms: one real plugin, several families.
// ---------------------------------------------------------------------------

/// The source whose first `from` becomes `to`, and the path it lives at.
const FAMILY_EDITS: &[(&str, &str, &str)] = &[
    // sfx registry
    (
        "audio/sfx_registry.ron",
        "frequency: 460.0, frequency_end: 720.0,",
        "frequency: 461.0, frequency_end: 720.0,",
    ),
    // music registry
    ("audio/music_registry.ron", "default_track: \"long_lofi_drift\"", "default_track: \"original_lofi_loop\""),
    // quest book
    ("data/quests.ron", "title: \"First Steps\"", "title: \"First Steps, Revised\""),
    // encounter waves
    ("data/encounters/goblin_encounter.ron", "delay: 0.70", "delay: 0.75"),
    // fighter brain ladder
    ("data/fighter_brain_ladder.ron", "reaction_ms: 500.0", "reaction_ms: 499.0"),
    // boss roster
    // (the first `x_radius: 130.0` is the Warden's sway)
    ("data/boss_profiles.ron", "x_radius: 130.0,", "x_radius: 131.0,"),
    // character catalog
    ("data/characters/npc_companion_dog.ron", "display_name: \"Companion Dog\"", "display_name: \"Companion Dog, Revised\""),
];

/// A pack that differs from the shipped one in EVERY family the content plugin
/// installs: moves, items, encounters, the fighter ladder, bosses, the
/// character catalog, both audio registries, the quest book and the cutscenes.
///
/// One compile road ([`compile_pack_with`]), so every difference is content.
/// Each edit has a floor: an edit that matched nothing would leave a family
/// agreeing, and the disagreement arm below would then pass for one family less
/// than it claims.
fn pack_that_disagrees_everywhere() -> std::sync::Arc<PreparedContentPack> {
    let mut applied = std::collections::BTreeSet::new();
    let mut items_swapped = false;
    let mut cutscenes_changed = false;
    let pack = compile_pack_with(|path, text| {
        let text = half_a_second_longer(path, text);
        if path == "data/items.ron" {
            let mut rows: Vec<ambition_items::ItemMeta> =
                ron::from_str(&text).expect("the shipped item grid parses as its typed document");
            let wired: Vec<usize> = rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row.held_item_id.is_some())
                .map(|(index, _)| index)
                .collect();
            assert!(wired.len() >= 2, "this edit needs two equippable rows to swap");
            let carried = rows[wired[0]].held_item_id.clone();
            rows[wired[0]].held_item_id = rows[wired[1]].held_item_id.clone();
            rows[wired[1]].held_item_id = carried;
            items_swapped = true;
            return ron::ser::to_string_pretty(&rows, ron::ser::PrettyConfig::default())
                .expect("the edited grid serializes");
        }
        if path == "data/cutscenes/intro.ron" {
            let mut scripts: Vec<ambition_cutscene::CutsceneScript> = ron::from_str(&text)
                .expect("the cutscene source parses as its typed document");
            scripts.first_mut().expect("the cutscene family has a script").beats
                .push(ambition_cutscene::CutsceneBeat::Wait { seconds: 0.125 });
            cutscenes_changed = true;
            return ron::ser::to_string_pretty(&scripts, ron::ser::PrettyConfig::default())
                .expect("the edited cutscenes serialize");
        }
        for (edit_path, from, to) in FAMILY_EDITS {
            if path == *edit_path && text.contains(from) {
                applied.insert(*edit_path);
                return text.replacen(from, to, 1);
            }
        }
        text
    })
    .expect("the edited pack compiles");
    assert!(items_swapped, "no declared source is `data/items.ron`");
    assert!(cutscenes_changed, "no declared source is `data/cutscenes/intro.ron`");
    for (path, from, _) in FAMILY_EDITS {
        assert!(
            applied.contains(path),
            "`{path}` no longer states `{from}`, so that family would AGREE across the two \
             packs and this witness would be about one family fewer than it claims"
        );
    }
    std::sync::Arc::new(pack)
}

/// One App composed with the real content plugin, over `pack` when one is
/// given, over nothing otherwise. The quest book is NOT populated yet: it fills
/// lazily, at the first simulation tick, which is the road a late selection
/// would contaminate.
fn composed_without_ticking(pack: Option<std::sync::Arc<PreparedContentPack>>) -> bevy::prelude::App {
    use bevy::prelude::*;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    if let Some(pack) = pack {
        select_pack(&mut app, pack).expect("nothing has consumed the selection yet");
    }
    app.add_plugins(crate::AmbitionContentPlugin);
    ambition_characters::prepared::close_preparation_barrier_without_admission(app.world_mut());
    app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
    app
}

/// Run the quest registry's startup system by hand, as the first tick would.
fn populate_quests(app: &mut bevy::prelude::App) {
    use bevy::ecs::system::RunSystemOnce as _;
    app.world_mut()
        .run_system_once(crate::quest::populate_quest_registry)
        .expect("the quest registry populates from the App's pack");
}

/// [`composed_without_ticking`], with the quest book already populated.
fn composed_with_the_plugin(pack: Option<std::sync::Arc<PreparedContentPack>>) -> bevy::prelude::App {
    let mut app = composed_without_ticking(pack);
    populate_quests(&mut app);
    app
}

/// What a composition holds, family by family. Each field is a different
/// family with a different source file, so a field-wise comparison names the
/// family that was contaminated.
#[derive(Debug, Clone, PartialEq)]
struct Installed {
    move_duration_s: f32,
    items: ambition_items::ItemCatalog,
    first_rung_ms: f32,
    goblin_wave_delay_s: f32,
    warden_movement: String,
    dog_display_name: String,
    default_music_track: String,
    first_sfx_frequency: f32,
    quest_titles: Vec<String>,
    cutscenes: Vec<String>,
}

const DOG: &str = "npc_companion_dog";
const WARDEN: &str = "clockwork_warden";

/// Every family's answer, read from what `app` installed.
fn installed_in(app: &bevy::prelude::App, mover: &str, pack_cutscene_ids: &[String]) -> Installed {
    let world = app.world();
    let catalogs = world.resource::<ambition_platformer2d::audio::catalog::AudioCatalogRegistry>();
    let library = world.resource::<ambition_cutscene::CutsceneLibrary>();
    Installed {
        move_duration_s: duration_of(app, mover),
        items: world.resource::<ambition_items::ItemCatalog>().clone(),
        first_rung_ms: world
            .resource::<ambition_platformer2d_world::scoped_rules::DeclaredRules<
                ambition_characters::brain::fighter::FighterBrainLadder,
            >>()
            .governing(ambition_platformer2d_world::scoped_rules::ActiveRoom::Untagged)
            .expect("Ambition declares a ladder for its own rooms")
            .level(1)
            .expect("a level 1")
            .reaction_ms,
        goblin_wave_delay_s: world
            .resource::<ambition_encounter::EncounterWaveBook>()
            .waves("goblin_encounter")
            .expect("the goblin encounter")[1]
            .mobs[1]
            .delay,
        warden_movement: format!(
            "{:?}",
            world
                .resource::<ambition_boss_encounter::BossCatalog>()
                .behavior(WARDEN)
                .expect("the warden")
                .movement
        ),
        dog_display_name: world
            .resource::<ambition_characters::actor::character_catalog::CharacterCatalog>()
            .get(DOG)
            .expect("the dog row")
            .display_name
            .clone(),
        default_music_track: catalogs
            .music_for(crate::AMBITION_CONTENT_PROVIDER)
            .expect("music")
            .default_track
            .clone(),
        first_sfx_frequency: catalogs
            .sfx_for(crate::AMBITION_CONTENT_PROVIDER)
            .expect("sfx")
            .sfx[0]
            .frequency,
        quest_titles: world
            .resource::<crate::quest::QuestRegistry>()
            .quests
            .values()
            .map(|quest| quest.spec.title.clone())
            .collect(),
        // Only the scripts the pack authors: other plugins add their own rows to
        // the shared library.
        cutscenes: pack_cutscene_ids
            .iter()
            .map(|id| format!("{:?}", library.scripts().get(id).expect("an authored cutscene")))
            .collect(),
    }
}

/// The same facts, read from the pack alone. The App must end up holding what
/// ITS pack says.
fn expected_from(sprite_content: &ambition_platformer2d::sprite_sheet::SpriteContent, pack: &PreparedContentPack, mover: &str) -> Installed {
    let library = crate::dialogue::cutscene_defaults::cutscene_library_of(pack);
    Installed {
        move_duration_s: ambition_characters::moveset_content_schema::lowered_movesets(pack)
            .expect("a section")[mover]
            .moves[0]
            .duration_s,
        items: ambition_items::content_schema::lowered_item_catalog(pack)
            .expect("items")
            .clone(),
        first_rung_ms: ambition_combat::brain::fighter::content_schema::lowered_fighter_brain_ladder(pack)
            .expect("a ladder")
            .level(1)
            .expect("a level 1")
            .reaction_ms,
        goblin_wave_delay_s: ambition_encounter::content_schema::lowered_encounter_waves(pack)
            .expect("waves")
            .get("goblin_encounter")
            .expect("the goblin encounter")[1]
            .mobs[1]
            .delay,
        warden_movement: format!(
            "{:?}",
            crate::bosses::boss_catalog_of(&sprite_content, pack)
                .behavior(WARDEN)
                .expect("the warden")
                .movement
        ),
        dog_display_name: crate::character_catalog::catalog_of(pack)
            .get(DOG)
            .expect("the dog row")
            .display_name
            .clone(),
        default_music_track: crate::audio_registries::music_registry_of(pack)
            .expect("the music registry is generated content: run scripts/regen/music.sh")
            .default_track,
        first_sfx_frequency: crate::audio_registries::sfx_registry_of(pack).expect("the SFX registry").sfx[0].frequency,
        quest_titles: {
            let mut titles: Vec<(String, String)> = crate::quest::quest_specs_of(pack)
                .into_iter()
                .map(|spec| (spec.id, spec.title))
                .collect();
            titles.sort();
            titles.into_iter().map(|(_, title)| title).collect()
        },
        cutscenes: library
            .scripts()
            .values()
            .map(|script| format!("{script:?}"))
            .collect(),
    }
}

fn cutscene_ids(pack: &PreparedContentPack) -> Vec<String> {
    crate::dialogue::cutscene_defaults::cutscene_library_of(pack)
        .scripts()
        .keys()
        .cloned()
        .collect()
}

/// The families on which two compositions disagree, by name.
fn disagreeing_families(a: &Installed, b: &Installed) -> Vec<&'static str> {
    let mut out = Vec::new();
    macro_rules! family {
        ($field:ident, $name:literal) => {
            if a.$field != b.$field {
                out.push($name);
            }
        };
    }
    family!(move_duration_s, "moves");
    family!(items, "items");
    family!(first_rung_ms, "fighter ladder");
    family!(goblin_wave_delay_s, "encounter waves");
    family!(warden_movement, "bosses");
    family!(dog_display_name, "character catalog");
    family!(default_music_track, "music registry");
    family!(first_sfx_frequency, "sfx registry");
    family!(quest_titles, "quest book");
    family!(cutscenes, "cutscenes");
    out
}

const EVERY_FAMILY: [&str; 10] = [
    "moves",
    "items",
    "fighter ladder",
    "encounter waves",
    "bosses",
    "character catalog",
    "music registry",
    "sfx registry",
    "quest book",
    "cutscenes",
];

/// ⭐ THE ACCEPTANCE. Two real compositions, two packs that disagree in ten
/// families, and each composition holds ITS pack in every one of them.
///
/// Under the process-global read the edited App would install the boot items,
/// ladder, waves, bosses, catalog, audio and quests, and the per-family
/// comparison against the pack it selected would fail naming each one.
#[test]
fn two_real_compositions_install_their_own_pack_in_every_family() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let shipped = std::sync::Arc::new(compile_pack().expect("compiles"));
    let edited = pack_that_disagrees_everywhere();
    let mover = a_character_in_both(&shipped);

    let first = composed_with_the_plugin(Some(std::sync::Arc::clone(&shipped)));
    let second = composed_with_the_plugin(Some(std::sync::Arc::clone(&edited)));

    let ids = cutscene_ids(&shipped);
    let in_first = installed_in(&first, &mover, &ids);
    let in_second = installed_in(&second, &mover, &ids);

    assert_eq!(in_first, expected_from(&sprite_content, &shipped, &mover), "the first App does not hold the pack it selected");
    assert_eq!(in_second, expected_from(&sprite_content, &edited, &mover), "the second App does not hold the pack it selected");

    // The premise that makes the two lines above mean something.
    assert_eq!(
        disagreeing_families(&in_first, &in_second),
        EVERY_FAMILY,
        "the two packs must disagree in every family, or an App could read the other's \
         pack in the families that agree and still pass"
    );
}

/// Order does not decide it, in either direction, over every family.
#[test]
fn composing_the_edited_app_first_changes_neither_apps_content() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let shipped = std::sync::Arc::new(compile_pack().expect("compiles"));
    let edited = pack_that_disagrees_everywhere();
    let mover = a_character_in_both(&shipped);
    let ids = cutscene_ids(&shipped);

    let first = composed_with_the_plugin(Some(std::sync::Arc::clone(&edited)));
    let second = composed_with_the_plugin(Some(std::sync::Arc::clone(&shipped)));

    assert_eq!(installed_in(&first, &mover, &ids), expected_from(&sprite_content, &edited, &mover));
    assert_eq!(installed_in(&second, &mover, &ids), expected_from(&sprite_content, &shipped, &mover));
}

/// A composition built while another App holds a different pack still gets the
/// shipped content when it chooses nothing.
#[test]
fn an_app_with_no_selection_gets_the_shipped_content_beside_an_edited_one() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    let shipped = compile_pack().expect("compiles");
    let mover = a_character_in_both(&shipped);
    let ids = cutscene_ids(&shipped);

    let _edited_app = composed_with_the_plugin(Some(pack_that_disagrees_everywhere()));
    let plain = composed_with_the_plugin(None);

    assert_eq!(installed_in(&plain, &mover, &ids), expected_from(&sprite_content, &shipped, &mover));
    assert_eq!(
        selected(plain.world()).map(|pack| pack.fingerprint),
        Some(shipped.fingerprint),
        "the App's selection is the shipped pack, by the canonical seam"
    );
}

/// ⭐ SELECTION IS SEALED BY ITS FIRST CONSUMER. A different pack chosen after
/// the plugin installed from the selection is refused, and refusing changes
/// nothing: not the selection, not the published identity, not an installed
/// family, and not the lazily populated quest book.
///
/// Accepting it would leave the App naming N+1 (so a reload would call a real
/// N+1 candidate `Unchanged`) while every installed family served N, and the
/// first tick would then fill the quests from N+1.
#[test]
fn a_different_pack_selected_after_composition_is_refused_and_changes_nothing() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
    use ambition_platformer2d_runtime::SelectedContentIdentity;

    let shipped = compile_pack().expect("compiles");
    let mover = a_character_in_both(&shipped);
    let ids = cutscene_ids(&shipped);

    // Composed, but the quest book has not filled: the lazy road is open.
    let mut app = composed_without_ticking(None);
    let before_fingerprint = selected(app.world()).map(|pack| pack.fingerprint);
    let before_identity = app.world().resource::<SelectedContentIdentity>().0.clone();

    let refusal = select_pack(&mut app, pack_that_disagrees_everywhere())
        .expect_err("a sealed selection must refuse a different pack");
    assert!(matches!(refusal, SelectionRefused::InUse { in_use, requested } if in_use != requested), "the refusal names both packs");

    assert_eq!(selected(app.world()).map(|pack| pack.fingerprint), before_fingerprint);
    assert_eq!(app.world().resource::<SelectedContentIdentity>().0, before_identity);

    // The lazy reader now runs: it must read the generation the rest of the
    // App serves, not the refused one.
    populate_quests(&mut app);
    assert_eq!(
        installed_in(&app, &mover, &ids),
        expected_from(&sprite_content, &shipped, &mover),
        "a refused selection still reached an installed family"
    );
}

/// The same pack again is harmless, and an unconsumed selection can still be
/// replaced: the seal is the first consumer, not the first selection.
#[test]
fn selection_is_replaceable_until_consumed_and_idempotent_after() {
    let shipped = std::sync::Arc::new(compile_pack().expect("compiles"));
    let edited = pack_that_disagrees_everywhere();

    let mut app = bevy::prelude::App::new();
    select_pack(&mut app, std::sync::Arc::clone(&shipped)).expect("first selection");
    select_pack(&mut app, std::sync::Arc::clone(&edited)).expect("nothing consumed it yet");
    assert_eq!(selected(app.world()).map(|p| p.fingerprint), Some(edited.fingerprint));

    let _consumer = select(app.world_mut());
    select_pack(&mut app, std::sync::Arc::clone(&edited)).expect("the same pack is harmless");
    select_pack(&mut app, shipped).expect_err("a different pack after the first consumer");
    assert_eq!(selected(app.world()).map(|p| p.fingerprint), Some(edited.fingerprint));
}

/// The production source reaches the boot pack only through a short, reasoned
/// list. A runtime reader that calls ANY boot-scoped road raises one of these
/// counts and fails here, with the file named.
///
/// The boot-scoped surface is not only the literal `pack::shipped()`: every
/// `shipped_*` convenience (a boot read behind a name), `authored_movesets::`
/// (the shipped fighters' tables) and a bare `lineage()` reach it too, so all
/// count. A call hidden behind a new `shipped_*` helper is counted at the
/// helper's caller; a helper not named `shipped_*` that reads the boot pack
/// would show at its own `pack::shipped()` line.
///
/// Counted per file over non-test code (`#[cfg(test)]` blocks and test files
/// are subjects of their own: they inspect the shipped product, which is what
/// these roads are for). Definitions (`fn ...`) do not count; calls do. The
/// list:
///
/// * the `*_of(pack)` siblings call `shipped()` once each in their `shipped_*`
///   helper: `audio_registries`, `bosses/mod`, `character_catalog`, `quest`;
/// * `authored_movesets.rs` — the shipped fighters' tables, for tests and the
///   `moveset_takes` tool;
/// * `content_validation::validate_embedded_content_graph` — offline validation
///   of the shipped world (a composition validates its own pack through
///   `validate_content_graph`);
/// * `worlds.rs` — `world_manifest`, read by boot preparation before any App
///   exists (the loader, the catalog and the hot reload take it by reference);
/// * `dialogue/yarn.rs` — `yarn_sources`, the boot pack's Yarn files, read
///   once per process: the Yarn plugin is built before an App selects a pack
///   (it read the files off disk the same way before they were sources), and
///   the running project reloads its own files (`content_watch::yarn`);
///
/// A module that `lib.rs` declares under `#[cfg(test)]`, or whose file opens
/// with `#![cfg(test)]`, is test code and is skipped.
///
/// Nothing in `ambition_app` production code may reach any of them: the host
/// composes through the plugin and the registers, which select. Its test files
/// are skipped by the same rule as this crate's.
#[test]
fn production_code_reaches_the_boot_pack_only_in_the_boot_scoped_roads() {
    const ALLOWED: &[(&str, usize)] = &[
        ("audio_registries.rs", 1),
        ("authored_movesets.rs", 3),
        ("bosses/mod.rs", 1),
        ("character_catalog.rs", 3),
        ("content_validation.rs", 1),
        ("dialogue/yarn.rs", 1),
        ("quest.rs", 1),
        ("worlds.rs", 1),
    ];

    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a source directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    /// Boot-scoped reads on one code line: `pack::shipped(`, `shipped_*(`,
    /// `authored_movesets::` and `lineage(`. A definition line counts nothing.
    fn boot_reads(line: &str) -> usize {
        // A definition line counts nothing, but a one-line function's BODY
        // does: only what follows its first `{` is read.
        let line = if line.contains("fn ") {
            match line.split_once('{') {
                Some((_, body)) => body,
                None => return 0,
            }
        } else {
            line
        };
        let mut count = line.matches("pack::shipped(").count()
            + line.matches("authored_movesets::").count()
            + line.matches("lineage()").count();
        let mut rest = line;
        while let Some(at) = rest.find("shipped_") {
            let after = &rest[at + "shipped_".len()..];
            let ident_len = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            // A `shipped_*` reader's name STARTS there: `add_shipped_script`
            // registers a script and reads no pack.
            let starts_a_name = rest[..at].chars().next_back().is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
            if starts_a_name && after[ident_len..].starts_with('(') {
                count += 1;
            }
            rest = &after[ident_len..];
        }
        count
    }

    /// Non-test boot reads in `text`: skips comment lines and the bodies of
    /// `#[cfg(test)]` blocks.
    fn production_hits(text: &str) -> usize {
        let mut hits = 0;
        let mut depth: i64 = 0;
        let mut test_block_depth: Option<i64> = None;
        let mut armed = false;
        for line in text.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            if test_block_depth.is_none() && trimmed.starts_with("#[cfg(test)]") {
                armed = true;
            }
            // `#[cfg(test)] use x;` or `mod x;` opens no block: disarm, so the
            // next production block is not skipped for it.
            if armed
                && !trimmed.starts_with('#')
                && !trimmed.is_empty()
                && trimmed.ends_with(';')
                && !trimmed.contains('{')
            {
                armed = false;
                continue;
            }
            if test_block_depth.is_none() && !armed {
                hits += boot_reads(line);
            }
            let opens = line.matches('{').count() as i64;
            let closes = line.matches('}').count() as i64;
            if armed && opens > 0 {
                test_block_depth = Some(depth);
                armed = false;
            }
            depth += opens - closes;
            if test_block_depth.is_some_and(|start| depth <= start) {
                test_block_depth = None;
            }
        }
        hits
    }

    // The scanner against its own blind spots, so the census below cannot pass
    // by not seeing: a one-line function body, and a test-only `use` that must
    // not swallow the production block after it.
    assert_eq!(production_hits("fn f() { pack::shipped() }"), 1, "a one-line fn body is invisible");
    assert_eq!(production_hits("fn f();"), 0);
    assert_eq!(
        production_hits("#[cfg(test)]\nuse x::y;\nfn g() {\n    pack::shipped();\n}\n"),
        1,
        "a test-only `use` swallowed the production block after it"
    );
    assert_eq!(
        production_hits("#[cfg(test)]\nmod t {\n    fn g() { pack::shipped(); }\n}\n"),
        0,
        "a test block is production"
    );

    let is_test_file = |rel: &str| {
        rel.ends_with("_tests.rs")
            || rel.ends_with("/tests.rs")
            || rel == "tests.rs"
            || rel.contains("/tests/")
            || rel.ends_with("_tests/mod.rs")
    };

    let crate_src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // Modules `lib.rs` declares under `#[cfg(test)]`: `mod name;` right after it.
    let lib = std::fs::read_to_string(crate_src.join("lib.rs")).expect("lib.rs");
    let mut test_modules = std::collections::BTreeSet::new();
    let mut after_cfg_test = false;
    for line in lib.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") {
            after_cfg_test = true;
        } else if after_cfg_test && !trimmed.starts_with("#[") && !trimmed.starts_with("//") {
            let declared = trimmed.trim_start_matches("pub ").trim_start_matches("pub(crate) ");
            if let Some(name) = declared.strip_prefix("mod ").and_then(|rest| rest.strip_suffix(';')) {
                test_modules.insert(name.to_string());
            }
            after_cfg_test = false;
        }
    }
    assert!(
        test_modules.contains("moveset_artifact"),
        "the cfg(test) module scan read nothing from lib.rs: {test_modules:?}"
    );
    let mut files = Vec::new();
    walk(&crate_src, &mut files);
    let mut found: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for path in files {
        let rel = path.strip_prefix(&crate_src).unwrap().to_string_lossy().replace('\\', "/");
        let top = rel.split('/').next().unwrap_or("").trim_end_matches(".rs");
        if is_test_file(&rel) || rel == "pack.rs" || test_modules.contains(top) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("readable source");
        if text.lines().any(|line| line.trim_start().starts_with("#![cfg(test)]")) {
            continue;
        }
        let hits = production_hits(&text);
        if hits > 0 {
            found.insert(rel, hits);
        }
    }
    let allowed: std::collections::BTreeMap<String, usize> = ALLOWED
        .iter()
        .map(|(file, count)| ((*file).to_string(), *count))
        .collect();
    assert_eq!(
        found, allowed,
        "a production file reaches the boot pack. If it is a boot-scoped inspection road, \
         add it to ALLOWED with its reason; if it installs or reads App content, take the \
         App's pack (`pack::select` at composition, `Res<SelectedContentPack>` in a system)"
    );

    let app_src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ambition_app/src");
    let mut app_files = Vec::new();
    walk(&app_src, &mut app_files);
    for path in app_files {
        let rel = path.strip_prefix(&app_src).unwrap().to_string_lossy().replace('\\', "/");
        if is_test_file(&rel) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("readable source");
        assert_eq!(
            production_hits(&text),
            0,
            "{} reaches the boot pack; the host composes through the content registers",
            path.display()
        );
    }
}

/// A source declared in a root's own `pack.ron` is played with no build: the
/// manifest is the list. The manifest was embedded with `include_str!` and
/// each source needed a Rust entry beside it, so a new file in the pack was a
/// build of `ambition_content`, and a root on disk could only edit the files
/// the binary already listed. The control is the same root without the line.
#[test]
fn a_source_declared_in_the_roots_manifest_is_played_without_a_build() {
    let root = tempfile::tempdir().expect("a temporary pack root");
    crate::pack::export_sources_to(root.path()).expect("the pack exports");
    let has_new_script = |pack: &ambition_content_pack::PreparedContentPack| {
        ambition_cutscene::content_schema::lowered_cutscenes(pack)
            .is_some_and(|scripts| scripts.iter().any(|script| script.id == "a_script_added_on_disk"))
    };
    std::fs::write(
        root.path().join("data/cutscenes/added_on_disk.ron"),
        r#"[(id: "a_script_added_on_disk", beats: [Wait(seconds: 0.1)], seen_flag: None)]"#,
    )
    .expect("the new source is written");

    let control = crate::pack::compile_pack_from(root.path()).expect("the exported root compiles");
    assert!(!has_new_script(&control), "the premise: a file that no manifest line declares is not played");

    let manifest = root.path().join("pack.ron");
    let text = std::fs::read_to_string(&manifest).expect("the root has a manifest");
    let anchor = r#"(path: "data/cutscenes/intro.ron", schema: "cutscene_library", version: 1),"#;
    assert!(text.contains(anchor), "the manifest no longer declares the intro cutscenes, so the edit has no anchor");
    std::fs::write(
        &manifest,
        text.replacen(
            anchor,
            &format!(r#"{anchor} (path: "data/cutscenes/added_on_disk.ron", schema: "cutscene_library", version: 1),"#),
            1,
        ),
    )
    .expect("the manifest is written");

    let edited = crate::pack::compile_pack_from(root.path()).expect("the root with the new source compiles");
    assert!(has_new_script(&edited), "the root's manifest declares a new source and the pack did not play it");
}

/// Ambition's own pack compiles when its generated content is absent (a fresh
/// checkout before `scripts/setup/generated_content.sh`). The music registry
/// is a LOUD warning on the prepared pack, not a panic, and the pack has no
/// music. The authored SFX registry stays.
///
/// The pack reads a copy of the shared library manifest with the real
/// authored tree and an empty generated tree. Thus this arm is the same on a
/// checkout that has its generated content.
#[cfg(unix)]
#[test]
fn the_shipped_pack_compiles_without_its_generated_content() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().expect("a temporary tree");
    let source = crate::pack::source_root();
    let shared = source.join("../../ambition_content_library").canonicalize().expect("the shared library");
    let library = temp.path().join("library");
    std::fs::create_dir_all(&library).expect("the library directory");
    std::fs::copy(shared.join("library.json"), library.join("library.json")).expect("the library manifest");
    symlink(shared.join("authored"), library.join("authored")).expect("the authored tree");
    let root = temp.path().join("pack");
    std::fs::create_dir_all(&root).expect("the pack root");
    for entry in std::fs::read_dir(&source).expect("the pack sources") {
        let entry = entry.expect("a pack entry");
        if entry.file_name() != "pack.ron" {
            symlink(entry.path(), root.join(entry.file_name())).expect("a pack entry link");
        }
    }
    let shipped = std::fs::read_to_string(source.join("pack.ron")).expect("the shipped manifest");
    let manifest = shipped.replace("\"../../ambition_content_library/library.json\"", "\"../library/library.json\"");
    assert_ne!(manifest, shipped, "the premise: the pack imports the shared library by this path");
    std::fs::write(root.join("pack.ron"), manifest).expect("the manifest");

    let pack = crate::pack::compile_pack_from(&root)
        .unwrap_or_else(|failure| panic!("the pack must compile without generated content:\n{failure}"));
    let ungenerated: Vec<&ambition_content_pack::Diagnostic> = pack
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == ambition_content_pack::DiagnosticCode::UngeneratedSource)
        .collect();
    let sources: Vec<&str> = ungenerated.iter().filter_map(|diagnostic| diagnostic.source.as_deref()).collect();
    assert!(sources.contains(&"audio/music_registry.ron"), "the absent music registry is not loud: {sources:?}");
    let cues = ambition_audio::content_schema::lowered_music_cues(&pack).expect("the authored music policies");
    assert!(cues.ungenerated().next().is_some(), "published programs have no generated descriptions");
    for (cue, _) in cues.ungenerated() {
        assert!(cues.cue(cue).is_none());
        assert!(cues.room_bindings().iter().all(|binding| binding.cue_id != cue));
        assert!(cues.encounter_bindings().iter().all(|binding| binding.cue_id != cue));
        assert!(cues.boss_bindings().iter().all(|binding| binding.cue_id != cue));
    }
    // The bosses and encounters still name their tracks. Those references
    // are not checked, and one warning says so.
    assert!(
        ungenerated.iter().any(|diagnostic| diagnostic.message.contains("to `music_track` are not checked")),
        "{ungenerated:#?}"
    );
    assert!(crate::audio_registries::music_registry_of(&pack).is_none(), "a pack without the registry has no music");
    assert!(crate::audio_registries::sfx_registry_of(&pack).is_some(), "the authored SFX registry stays");
    let fragments = crate::provider::ambition_authored_catalogs(&pack);
    assert!(!fragments.expects_music, "without music, a session must not wait for music");
    assert!(fragments.expects_procedural_sfx, "the authored SFX are still expected");
}

#[test]
fn automatic_selection_and_source_watch_use_the_host_library() {
    use ambition_platformer2d::{asset_manager::library_source::LibraryAssets, content::libraries};
    let host = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(host.path().join("authored/audio")).unwrap();
    std::fs::write(host.path().join("library.json"), r#"{
        "schema":"ambition.content_library.v1","id":"ambition_shared","version":"1",
        "asset_roots":{"authored":"authored"}, "publication":"store",
        "producers":{"music":{"roots":["audio/music"],"registry":"audio/music_registry.ron"}}
    }"#).unwrap();
    let source = pack_source_text("audio/sfx_registry.ron");
    let original: ambition_audio::spec::SfxRegistry = ron::from_str(&source).unwrap();
    let rate = original.sample_rate + 8_000;
    let edited = source.replace(&format!("sample_rate: {}", original.sample_rate), &format!("sample_rate: {rate}"));
    let file = host.path().join("authored/audio/sfx_registry.ron");
    std::fs::write(&file, &edited).unwrap();
    let mut app = bevy::prelude::App::new();
    libraries::install(app.world_mut(), host.path(), &["library.json".into()], None).unwrap();
    let default = std::sync::Arc::new(compile_pack().unwrap());
    assert!(matches!(select_pack(&mut app, default), Err(SelectionRefused::LibraryContext(_))));
    assert!(selected(app.world()).is_none());
    let pack = select(app.world_mut());
    assert_eq!(ambition_audio::content_schema::lowered_sfx_registry(&pack).unwrap().sample_rate, rate);
    let qualified = "content://ambition_shared/audio/sfx_registry.ron";
    let compiled = &pack.selected_libraries.as_ref().unwrap().files[qualified];
    let served = app.world().resource::<LibraryAssets>().snapshot();
    assert_eq!(compiled, &served.files[qualified]);
    assert_eq!(compiled.native_path(), Some(file.as_path()));

    let watch = crate::content_watch::ContentSourceWatch::new(source_root(), app.world());
    app.insert_resource(watch);
    assert!(crate::content_watch::look_at_content_sources(app.world_mut()).is_none());
    std::fs::remove_file(&file).unwrap();
    assert!(crate::content_watch::look_at_content_sources(app.world_mut()).is_some());
    crate::content_watch::forget_source_change(app.world_mut());
    assert!(crate::content_watch::look_at_content_sources(app.world_mut()).is_none());
    std::fs::create_dir_all(host.path().join("store")).unwrap();
    std::fs::write(host.path().join("store/published.json"), r#"{
        "schema":"ambition.art_publication.v1","generation":null,"files":{},"roots":[]
    }"#).unwrap();
    assert!(crate::content_watch::look_at_content_sources(app.world_mut()).is_some());
}
