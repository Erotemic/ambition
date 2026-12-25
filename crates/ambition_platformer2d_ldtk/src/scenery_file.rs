//! A world's `SceneryCard`s, read from `<world>.scenery.json` beside it.
//!
//! Cards are a product of Scene Composer recipes and room generators, and
//! there are thousands of them; kept in the LDtk file they buried every room
//! in the editor. The world file holds the rooms and this file their cards
//! (`ambition_ldtk_tools/ldtk/scenery_file.py` writes it). Loading attaches
//! each card to its room as an in-memory `SceneryCard` entity, so the one
//! converter that reads a card in an LDtk room still reads it here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::project::{LdtkEntityInstance, LdtkFieldInstance, LdtkLayerInstance, LdtkProject};

/// The card file's schema id.
pub const SCENERY_SCHEMA: &str = "ambition.room_scenery.v1";

/// The layer an attached card is read from, as the cards' own layer was.
const SCENERY_LAYER: &str = "Ambition";

#[derive(Deserialize)]
struct SceneryFile {
    schema: String,
    #[serde(default)]
    rooms: BTreeMap<String, Vec<SceneryFileCard>>,
}

#[derive(Deserialize)]
struct SceneryFileCard {
    iid: String,
    px: [i32; 2],
    size: [i32; 2],
    #[serde(default)]
    fields: serde_json::Map<String, Value>,
}

/// `fantasy.ldtk` -> `fantasy.scenery.json`, its name beside the world.
pub fn scenery_file_name(world_file: &str) -> String {
    let stem = world_file.strip_suffix(".ldtk").unwrap_or(world_file);
    format!("{stem}.scenery.json")
}

/// The card file of the world at `world`: beside the path, else beside the
/// file a linked path names (the map repository's copy). `None` when the
/// world has no cards.
pub fn scenery_path(world: &Path) -> Option<PathBuf> {
    let name = scenery_file_name(&world.file_name()?.to_string_lossy());
    let beside = world.with_file_name(&name);
    if beside.is_file() {
        return Some(beside);
    }
    let real = std::fs::canonicalize(world).ok()?.with_file_name(&name);
    real.is_file().then_some(real)
}

impl LdtkProject {
    /// Attach each room's cards from a card file's text, as `SceneryCard`
    /// entities of a layer of their own. A room the file names that this
    /// project lacks is skipped: a card file may be a step ahead of a world
    /// mid-edit, and cards are presentation only.
    pub fn attach_scenery(&mut self, text: &str) -> Result<(), String> {
        let file: SceneryFile =
            serde_json::from_str(text).map_err(|error| format!("could not parse the scenery card file: {error}"))?;
        if file.schema != SCENERY_SCHEMA {
            return Err(format!("scenery card file schema `{}`, expected `{SCENERY_SCHEMA}`", file.schema));
        }
        let mut rooms = file.rooms;
        for level in &mut self.levels {
            let Some(cards) = rooms.remove(&level.identifier) else { continue };
            let entity_instances = cards
                .into_iter()
                .map(|card| LdtkEntityInstance {
                    iid: card.iid,
                    identifier: "SceneryCard".to_string(),
                    pivot: vec![0.0, 0.0],
                    px: card.px,
                    width: card.size[0],
                    height: card.size[1],
                    field_instances: card
                        .fields
                        .into_iter()
                        .map(|(identifier, value)| LdtkFieldInstance { identifier, value, real_editor_values: Vec::new() })
                        .collect(),
                })
                .collect();
            level.layer_instances.push(LdtkLayerInstance {
                identifier: SCENERY_LAYER.to_string(),
                layer_type: "Entities".to_string(),
                c_wid: 0,
                c_hei: 0,
                grid_size: 16,
                entity_instances,
                int_grid_csv: Vec::new(),
                grid_tiles: Vec::new(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORLD: &str = r#"{"jsonVersion": "1.5.3", "levels": [
        {"identifier": "hall", "iid": "h", "worldX": 0, "worldY": 0, "pxWid": 64, "pxHei": 64,
         "layerInstances": [{"__identifier": "Ambition", "__type": "Entities", "entityInstances": []}]}]}"#;

    #[test]
    fn a_card_file_attaches_its_cards_to_their_rooms_as_scenery_cards() {
        let mut project: LdtkProject = serde_json::from_str(WORLD).unwrap();
        project
            .attach_scenery(
                r#"{"schema": "ambition.room_scenery.v1", "rooms": {
                "hall": [{"iid": "SceneryCard-hall-hill", "px": [-8, 4], "size": [40, 20],
                          "fields": {"id": "hill", "kind": "green_hill", "depth": -300.0}}],
                "elsewhere": [{"iid": "x", "px": [0, 0], "size": [1, 1], "fields": {}}]}}"#,
            )
            .unwrap();
        let cards: Vec<_> = project.levels[0].all_entity_instances().collect();
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].identifier, "SceneryCard");
        assert_eq!((cards[0].px, cards[0].width, cards[0].height), ([-8, 4], 40, 20));
        assert!(cards[0].field_instances.iter().any(|f| f.identifier == "kind" && f.value == "green_hill"));
    }

    #[test]
    fn another_schema_is_refused() {
        let mut project: LdtkProject = serde_json::from_str(WORLD).unwrap();
        assert!(project.attach_scenery(r#"{"schema": "something.else", "rooms": {}}"#).is_err());
    }

    /// The shipped world and its card file, through the loader the game uses:
    /// every card the file holds reaches its room, and the world file holds none.
    #[test]
    fn a_shipped_world_loads_with_the_cards_of_its_card_file() {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game/ambition_content/assets/worlds/math.ldtk");
        let Some(cards) = scenery_path(&world) else {
            eprintln!("skipped: no card file beside {} in this checkout", world.display());
            return;
        };
        let file: SceneryFile = serde_json::from_str(&std::fs::read_to_string(cards).unwrap()).unwrap();
        let expected: usize = file.rooms.values().map(Vec::len).sum();
        let raw: LdtkProject = serde_json::from_str(&std::fs::read_to_string(&world).unwrap()).unwrap();
        let in_world_file = raw.levels.iter().flat_map(|l| l.all_entity_instances()).filter(|e| e.identifier == "SceneryCard").count();
        assert_eq!(in_world_file, 0, "the world file holds no SceneryCard");
        let project = LdtkProject::load_from_path(&world).unwrap();
        let loaded = project.levels.iter().flat_map(|l| l.all_entity_instances()).filter(|e| e.identifier == "SceneryCard").count();
        assert!(expected > 0);
        assert_eq!(loaded, expected);
    }

    #[test]
    fn the_card_file_is_named_after_its_world() {
        assert_eq!(scenery_file_name("fantasy.ldtk"), "fantasy.scenery.json");
    }
}
