//! Export room and art bindings from the same lowered values the runtime reads.

use ambition_content_pack::{lowered_rules, PreparedContentPack};
use ambition_platformer2d_ldtk::{LdtkProject, LdtkVocabulary};
use ambition_platformer2d_world::object_templates::{ObjectTemplates, OBJECT_TEMPLATES_SCHEMA};
use ambition_platformer2d_world::world_manifest::{AuthoredWorldManifest, WORLD_MANIFEST_SCHEMA};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn describe(pack: &PreparedContentPack) -> Value {
    let mut rooms = BTreeMap::new();
    let mut failures = Vec::new();
    let themes = match pack.selected_libraries.as_ref().map(ambition_sprite_sheet::game_assets::RoomThemes::from_snapshot).transpose() {
        Ok(themes) => themes.unwrap_or_default(),
        Err(error) => {
            failures.push(json!({"source": "data/room_themes.json", "error": error}));
            Default::default()
        }
    };
    if let Some(worlds) = lowered_rules::<AuthoredWorldManifest>(pack, WORLD_MANIFEST_SCHEMA) {
        let objects = lowered_rules::<ObjectTemplates>(pack, OBJECT_TEMPLATES_SCHEMA).cloned().unwrap_or_default();
        for world in &worlds.worlds {
            let path = pack.root.join("worlds").join(&world.file);
            let result = LdtkProject::load_from_path(&path).and_then(|project|
                project.with_objects(&objects).to_room_set_with_entry(&worlds.entry_room, &LdtkVocabulary::engine())
                    .map_err(|errors| errors.join("\n")));
            match result {
                Ok(set) => {
                    for room in set.rooms().iter() {
                        let theme = ambition_sprite_sheet::game_assets::ParallaxTheme::named_by_room_metadata(&room.metadata)
                            .map(|theme| theme.key());
                        let backdrop = room.metadata.visual_profile.backdrop.is_some()
                            .then(|| ambition_sprite_sheet::game_assets::ParallaxTheme::backdrop_of_room(&room.metadata).key());
                        let profile = &room.metadata.visual_profile;
                        let background_sources = if theme.is_some() || backdrop.is_some()
                            || profile.backdrop_variant_index.is_some() || !profile.backdrop_layers.is_empty()
                        {
                            themes.backdrop_source_paths(&room.metadata)
                        } else { Default::default() };
                        rooms.insert(room.id.clone(), json!({"source": path, "world": world.id, "spec": room, "theme": theme, "backdrop": backdrop, "background_sources": background_sources}));
                    }
                }
                Err(error) => failures.push(json!({"source": path, "error": error})),
            }
        }
    }
    let held = ambition_items::content_schema::held_item_art::lowered_held_item_art(pack)
        .map(|rows| rows.iter().map(|(id, row)| (id.clone(), row.path.clone())).collect::<BTreeMap<_, _>>());
    let props = lowered_rules::<ambition_sprite_sheet::prop_sheets::PropSheetRows>(pack, "prop_sheets")
        .map(|rows| rows.iter().map(|(id, row)| (id.clone(), row.target(id).to_owned())).collect::<BTreeMap<_, _>>());
    let platforms = ambition_sprite_sheet::prop_sheets::lowered_platform_looks(pack)
        .map(|rows| rows.iter().map(|(id, row)| (id.clone(), row.sheet.as_ref().unwrap_or(id).clone())).collect::<BTreeMap<_, _>>());
    // Each boss's image by behaviour: its character's, as the boss catalog
    // draws it, beside the art keys' own sheets (a fallback, a mount).
    let bosses = lowered_rules::<ambition_boss_encounter::BossArtKeys>(pack, ambition_boss_encounter::pattern::content_schema::BOSS_ART_KEYS_SCHEMA)
        .map(|keys| {
            let mut images = keys.sprite_filenames.clone();
            let characters = ambition_characters::actor::character_catalog::content_schema::lowered_catalog(pack);
            for (id, behavior) in ambition_boss_encounter::pattern::content_schema::lowered_boss_profiles(pack).into_iter().flatten() {
                let image = characters
                    .and_then(|catalog| catalog.characters.get(&behavior.character))
                    .and_then(ambition_boss_encounter::boss_image_of_character);
                if let Some(image) = image {
                    images.entry(id.clone()).or_insert(image);
                }
            }
            images
        });
    let world_items = ambition_items::content_schema::world_item_art::lowered_world_item_art(pack)
        .map(|rows| rows.iter().map(|(id, row)| (id.clone(), row.path.clone())).collect::<BTreeMap<_, _>>());
    let encounters = ambition_encounter::content_schema::lowered_encounter_waves(pack)
        .map(|rows| rows.iter().map(|(id, waves)| (id.clone(), waves.iter()
            .flat_map(|wave| &wave.mobs).filter_map(|mob| mob.character.clone()).collect::<Vec<_>>()))
            .collect::<BTreeMap<_, _>>());
    let music = ambition_audio::content_schema::lowered_music_registry(pack)
        .map(|registry| registry.tracks.iter().map(|track| (track.id.clone(), track.resolved_asset_path()))
            .collect::<BTreeMap<_, _>>());
    json!({"rooms": rooms, "room_failures": failures, "held_items": held, "props": props,
           "bosses": bosses, "platforms": platforms, "world_items": world_items, "encounters": encounters, "music": music})
}
