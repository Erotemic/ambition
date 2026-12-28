//! The painted tiles of a map file, as [`RoomPaint`].
//!
//! [`LdtkProject::resolve_paint`] runs for each file by itself: two files can
//! use one uid for two tilesets, and a picture's path is from its own file.
//! It leaves what a layer needs on the layer ([`ResolvedPaint`]), so the levels
//! of many files can go in one project.

use std::sync::Arc;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::rooms::{
    PaintParallax, PaintPlace, PaintedGround, PaintedLayer, PaintedTile, RoomPaint, TileSheet,
};
use serde::Deserialize;

use super::project::{LdtkLevel, LdtkProject};

/// More layers than this would be drawn over doors and ladders.
const GROUND_LAYERS_AT_MOST: usize = 8;

/// The definitions that painted layers need.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LdtkDefs {
    pub layers: Vec<LdtkLayerDef>,
    pub tilesets: Vec<LdtkTilesetDef>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LdtkLayerDef {
    pub uid: i32,
    #[serde(rename = "type")]
    pub kind: String,
    pub parallax_factor_x: f32,
    pub parallax_factor_y: f32,
    pub parallax_scaling: bool,
    pub tile_pivot_x: f32,
    pub tile_pivot_y: f32,
    pub ui_filter_tags: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LdtkTilesetDef {
    pub uid: i32,
    pub identifier: String,
    pub rel_path: Option<String>,
    pub tile_grid_size: i32,
    pub spacing: i32,
    pub padding: i32,
    pub tags: Vec<String>,
}

/// One tile of a layer. The first of a list is beneath.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct LdtkTile {
    pub px: [i32; 2],
    pub src: [i32; 2],
    /// Bit 0 mirrors it left to right, bit 1 top to bottom.
    #[serde(default)]
    pub f: u8,
    #[serde(default = "opaque")]
    pub a: f32,
}

fn opaque() -> f32 {
    1.0
}

/// What a layer's definition and tileset say of its tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedPaint {
    /// Its place in the paint order of its file: a higher one is on top.
    pub order: usize,
    pub place: PaintPlace,
    pub sheet: TileSheet,
    pub parallax: Option<PaintParallax>,
    pub pivot: ae::Vec2,
}

/// Where a layer goes. A tag wins over a parallax factor, and that wins over
/// the order. Auto tiles are ground; hand-painted tiles are ground when an
/// entity layer is above them, or when the map has none.
fn place_of(def: &LdtkLayerDef, under_entities: bool) -> PaintPlace {
    let tagged = |tag: &str| def.ui_filter_tags.iter().any(|own| own.trim().eq_ignore_ascii_case(tag));
    if tagged("back") {
        PaintPlace::Back
    } else if tagged("front") {
        PaintPlace::Front
    } else if def.parallax_factor_x != 0.0 || def.parallax_factor_y != 0.0 {
        if def.parallax_factor_x < 0.0 || def.parallax_factor_y < 0.0 { PaintPlace::Front } else { PaintPlace::Back }
    } else if def.kind == "Tiles" && !under_entities {
        PaintPlace::Front
    } else {
        PaintPlace::Ground
    }
}

/// `rel_path` from `folder` (`game://worlds/`), or `None` when it leaves the
/// asset source.
fn picture_path(folder: &str, rel_path: &str) -> Option<String> {
    let (source, folder) = match folder.split_once("://") {
        Some((source, folder)) => (format!("{source}://"), folder),
        None => (String::new(), folder),
    };
    let rel_path = rel_path.replace('\\', "/");
    if rel_path.starts_with('/') || rel_path.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in rel_path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(source + &parts.join("/"))
}

impl LdtkProject {
    /// The asset path of each picture that the game draws tiles from, after
    /// [`Self::resolve_paint`]. A package needs these files.
    pub fn painted_pictures(&self) -> std::collections::BTreeSet<&str> {
        let layers = self.levels.iter().flat_map(|level| &level.layer_instances);
        layers.filter_map(|layer| layer.resolved.as_ref()).map(|paint| paint.sheet.image.as_str()).collect()
    }

    /// [`Self::resolve_paint`], by value.
    pub fn in_folder(mut self, folder: &str) -> Self {
        self.resolve_paint(folder);
        self
    }

    /// Find the picture and the place of each painted layer. `folder` is the
    /// folder of the file as an asset path (`game://worlds/`), which its
    /// tileset paths start from. A layer that cannot be drawn is named in the
    /// log and loses its tiles, as does one with the tag `editor`.
    pub fn resolve_paint(&mut self, folder: &str) {
        let defs = std::mem::take(&mut self.defs);
        // LDtk lists the top layer first.
        let first_entities = defs.layers.iter().position(|layer| layer.kind == "Entities");
        let mut said = std::collections::BTreeSet::new();
        for layer in self.levels.iter_mut().flat_map(|level| &mut level.layer_instances) {
            if layer.grid_tiles.is_empty() && layer.auto_layer_tiles.is_empty() {
                continue;
            }
            let resolved = (|| {
                let (index, def) = defs
                    .layers
                    .iter()
                    .enumerate()
                    .find(|(_, def)| def.uid == layer.layer_def_uid)
                    .ok_or_else(|| Some("the file has no definition of it".to_owned()))?;
                if def.ui_filter_tags.iter().any(|tag| tag.trim().eq_ignore_ascii_case("editor")) {
                    return Err(None);
                }
                let sheet = defs
                    .tilesets
                    .iter()
                    .find(|sheet| Some(sheet.uid) == layer.tileset_def_uid)
                    .ok_or_else(|| Some("it has no tileset".to_owned()))?;
                let rel_path = sheet
                    .rel_path
                    .as_deref()
                    .ok_or_else(|| Some(format!("its tileset `{}` has no file", sheet.identifier)))?;
                let image = picture_path(folder, rel_path)
                    .ok_or_else(|| Some(format!("its tileset `{rel_path}` is outside the game's asset folder")))?;
                let pixels = |value: i32| u16::try_from(value).ok();
                let (Some(tile @ 1..), Some(spacing), Some(padding)) =
                    (pixels(sheet.tile_grid_size), pixels(sheet.spacing), pixels(sheet.padding))
                else {
                    return Err(Some(format!("its tileset `{}` has an impossible grid", sheet.identifier)));
                };
                let place = place_of(def, first_entities.is_none_or(|entities| entities < index));
                let factor = ae::Vec2::new(def.parallax_factor_x, def.parallax_factor_y);
                let moves = factor != ae::Vec2::ZERO;
                if moves && place == PaintPlace::Front && said.insert((layer.identifier.clone(), "parallax".into())) {
                    eprintln!(
                        "LDtk warning: layer `{}` is in front of bodies, so it is fixed in the room; its parallax factor is not used",
                        layer.identifier
                    );
                }
                Ok(ResolvedPaint {
                    order: defs.layers.len() - index,
                    place,
                    sheet: TileSheet {
                        image,
                        tile,
                        spacing,
                        padding,
                        smooth: sheet.tags.iter().any(|tag| tag.trim().eq_ignore_ascii_case("smooth")),
                    },
                    parallax: (moves && place != PaintPlace::Front).then_some(PaintParallax { factor, scales: def.parallax_scaling }),
                    pivot: ae::Vec2::new(def.tile_pivot_x, def.tile_pivot_y),
                })
            })();
            match resolved {
                Ok(paint) => {
                    if layer.grid_tiles.iter().chain(&layer.auto_layer_tiles).any(|tile| tile.a != 1.0)
                        && said.insert((layer.identifier.clone(), String::new()))
                    {
                        eprintln!(
                            "LDtk warning: layer `{}` has tiles with an alpha of their own; the game draws them whole",
                            layer.identifier
                        );
                    }
                    layer.resolved = Some(paint);
                }
                Err(why) => {
                    if let Some(why) = why.filter(|why| said.insert((layer.identifier.clone(), why.clone()))) {
                        eprintln!("LDtk warning: the tiles of layer `{}` are not drawn: {why}", layer.identifier);
                    }
                    layer.grid_tiles = Vec::new();
                    layer.auto_layer_tiles = Vec::new();
                }
            }
        }
    }
}

/// The paint of the room that `levels` make. The upper left corner of the
/// room is at `origin` in the world of the map. Problems are named in `errors`.
pub(super) fn room_paint(area_id: &str, levels: &[&LdtkLevel], origin: [i32; 2], errors: &mut Vec<String>) -> RoomPaint {
    let mut ground: Option<PaintedGround> = None;
    // Each layer of the map file, with its tiles in every level of the room.
    let mut layers: Vec<(&ResolvedPaint, &str, f32, Vec<PaintedTile>)> = Vec::new();
    let mut unresolved = None;
    for level in levels {
        if let Some(name) = level.field_string("painted_ground").map(|name| name.trim().to_owned()).filter(|name| !name.is_empty()) {
            match PaintedGround::named(&name) {
                None => errors.push(format!(
                    "level '{}' authors painted_ground `{name}`, which is not one of {}",
                    level.identifier,
                    PaintedGround::NAMES.join(" / ")
                )),
                Some(value) if ground.is_some_and(|earlier| earlier != value) => errors.push(format!(
                    "active area '{area_id}' sets `painted_ground` twice, and level '{}' says another value; set it on one level only",
                    level.identifier
                )),
                Some(value) => ground = Some(value),
            }
        }
        for layer in &level.layer_instances {
            if layer.grid_tiles.is_empty() && layer.auto_layer_tiles.is_empty() {
                continue;
            }
            let Some(paint) = &layer.resolved else {
                unresolved.get_or_insert(&layer.identifier);
                continue;
            };
            let past_grid = (f32::from(paint.sheet.tile) - layer.grid_size as f32) * paint.pivot;
            let corner = [
                level.world_x - origin[0] + layer.px_total_offset_x - past_grid.x.round() as i32,
                level.world_y - origin[1] + layer.px_total_offset_y - past_grid.y.round() as i32,
            ];
            let tiles = layer.grid_tiles.iter().chain(&layer.auto_layer_tiles).filter_map(|tile| {
                // A tile that LDtk lost the picture of is at -1.
                let src = [u16::try_from(tile.src[0]).ok()?, u16::try_from(tile.src[1]).ok()?];
                Some(PaintedTile { at: [corner[0] + tile.px[0], corner[1] + tile.px[1]], src, flip: tile.f & 3 })
            });
            match layers.iter_mut().find(|(other, name, ..)| *other == paint && *name == layer.identifier) {
                Some((.., all)) => all.extend(tiles),
                None => layers.push((paint, &layer.identifier, layer.opacity, tiles.collect())),
            }
        }
    }
    if let Some(layer) = unresolved {
        eprintln!(
            "LDtk warning: room '{area_id}' does not draw the tiles of layer `{layer}`: the reader of the file gave no \
             asset folder (`LdtkProject::in_folder`)"
        );
    }
    layers.sort_by_key(|(paint, ..)| paint.order);
    if layers.iter().filter(|(paint, ..)| paint.place == PaintPlace::Ground).count() > GROUND_LAYERS_AT_MOST {
        errors.push(format!("active area '{area_id}' paints its ground in more than {GROUND_LAYERS_AT_MOST} layers"));
    }
    RoomPaint {
        ground: ground.unwrap_or_default(),
        layers: layers
            .into_iter()
            .map(|(paint, name, opacity, tiles)| PaintedLayer {
                name: name.to_owned(),
                sheet: paint.sheet.clone(),
                place: paint.place,
                parallax: paint.parallax,
                opacity,
                tiles: Arc::from(tiles),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LdtkVocabulary;

    /// Two levels side by side make one room. `Ground` is hand-painted below
    /// the entities, `Sky` above them, `Auto` mirrors its tile and is moved by
    /// an offset, and `Notes` is for the person who edits.
    fn map(painted_ground: &str) -> LdtkProject {
        let layer = |name: &str, kind: &str, uid: i32, offset: i32, tiles: serde_json::Value| {
            serde_json::json!({
                "__identifier": name, "__type": kind, "__cWid": 4, "__cHei": 4, "__gridSize": 16, "__opacity": 0.5,
                "__pxTotalOffsetX": offset, "__pxTotalOffsetY": 0, "layerDefUid": uid, "__tilesetDefUid": 9,
                "gridTiles": if kind == "Tiles" { tiles.clone() } else { serde_json::json!([]) },
                "autoLayerTiles": if kind == "Tiles" { serde_json::json!([]) } else { tiles },
            })
        };
        let level = |name: &str, x: i32, entities: serde_json::Value| {
            let tile = |f: i32| serde_json::json!([{"px": [16, 32], "src": [48, 0], "f": f, "t": 3, "d": [0], "a": 1}]);
            let mut entity_layer = layer("Ambition", "Entities", 2, 0, serde_json::json!([]));
            entity_layer["entityInstances"] = entities;
            serde_json::json!({
                "identifier": name, "iid": name, "worldX": x, "worldY": 32, "pxWid": 64, "pxHei": 64,
                "fieldInstances": [
                    {"__identifier": "activeArea", "__value": "cave"},
                    {"__identifier": "painted_ground", "__value": painted_ground},
                ],
                "layerInstances": [
                    layer("Sky", "Tiles", 1, 0, tile(0)), entity_layer, layer("Notes", "AutoLayer", 5, 0, tile(0)),
                    layer("Auto", "AutoLayer", 3, 3, tile(1)), layer("Ground", "Tiles", 4, 0, tile(0)),
                ],
            })
        };
        let start = serde_json::json!([{
            "iid": "start", "__identifier": "PlayerStart", "__pivot": [0, 0], "px": [16, 16], "width": 16, "height": 16,
        }]);
        let def = |uid: i32, kind: &str, tags: &[&str]| serde_json::json!({"uid": uid, "type": kind, "uiFilterTags": tags});
        serde_json::from_value(serde_json::json!({
            "jsonVersion": "1.5.3",
            "defs": {
                "layers": [def(1, "Tiles", &[]), def(2, "Entities", &[]), def(5, "AutoLayer", &["editor"]),
                    def(3, "AutoLayer", &[]), def(4, "Tiles", &[])],
                "tilesets": [{"uid": 9, "identifier": "cave", "relPath": "../tiles/cave.png", "tileGridSize": 16, "tags": ["smooth"]}],
            },
            "levels": [level("west", 160, start), level("east", 224, serde_json::json!([]))],
        }))
        .expect("the map parses")
    }

    fn paint_of(project: &LdtkProject) -> Result<RoomPaint, Vec<String>> {
        let rooms = project.to_room_set_with_entry("cave", &LdtkVocabulary::engine())?;
        Ok(rooms.into_rooms().remove(0).paint)
    }

    #[test]
    fn the_painted_layers_of_a_room_are_its_paint() {
        let map = map("under").in_folder("game://worlds/");
        assert_eq!(map.painted_pictures().into_iter().collect::<Vec<_>>(), ["game://tiles/cave.png"]);
        let paint = paint_of(&map).expect("the map converts");
        assert_eq!(paint.ground, PaintedGround::Under);
        let seen: Vec<_> = paint.layers.iter().map(|layer| (layer.name.as_str(), layer.place, layer.opacity)).collect();
        assert_eq!(seen, [("Ground", PaintPlace::Ground, 0.5), ("Auto", PaintPlace::Ground, 0.5), ("Sky", PaintPlace::Front, 0.5)]);
        let sheet = &paint.layers[0].sheet;
        assert_eq!((sheet.image.as_str(), sheet.tile, sheet.smooth), ("game://tiles/cave.png", 16, true));
        let tile = |x, flip| PaintedTile { at: [x, 32], src: [48, 0], flip };
        assert_eq!(*paint.layers[0].tiles, [tile(16, 0), tile(80, 0)], "a tile of each level, at its pixel of the room");
        assert_eq!(*paint.layers[1].tiles, [tile(19, 1), tile(83, 1)], "moved by the offset of its layer, and mirrored");
    }

    /// The tiles are pictures: the serialized room, which peers compare, has
    /// none. A file read with no folder has no paint and still converts.
    #[test]
    fn paint_is_not_in_the_serialized_room_and_needs_a_folder() {
        let project = map("auto");
        assert!(paint_of(&project).expect("the map converts").layers.is_empty());
        let text = |project: &LdtkProject| {
            let rooms = project.to_room_set_with_entry("cave", &LdtkVocabulary::engine()).unwrap().into_rooms();
            serde_json::to_string(&rooms).unwrap()
        };
        assert_eq!(text(&project), text(&project.clone().in_folder("game://worlds/")));
    }

    #[test]
    fn an_unknown_painted_ground_names_the_three() {
        let errors = paint_of(&map("sometimes").in_folder("game://worlds/")).unwrap_err().join("\n");
        assert!(errors.contains("painted_ground `sometimes`") && errors.contains("auto / only / under"), "{errors}");
    }

    #[test]
    fn a_picture_is_found_from_the_folder_of_the_map_and_stays_in_the_source() {
        let path = |rel_path| picture_path("game://worlds/", rel_path);
        assert_eq!(path("cave.png").as_deref(), Some("game://worlds/cave.png"));
        assert_eq!(path("..\\tiles\\cave.png").as_deref(), Some("game://tiles/cave.png"));
        assert_eq!(path("../../elsewhere/cave.png"), None);
        assert_eq!(path("/home/me/cave.png"), None);
        assert_eq!(path("C:/art/cave.png"), None);
    }

    #[test]
    fn a_far_layer_moves_and_one_in_front_of_bodies_does_not() {
        let layer = |factor: f32| {
            let mut map = map("auto");
            map.defs.layers[0].parallax_factor_x = factor;
            paint_of(&map.in_folder("game://worlds/")).unwrap().layers.iter().find(|layer| layer.name == "Sky").cloned().unwrap()
        };
        let far = layer(0.5);
        assert_eq!((far.place, far.parallax.map(|parallax| parallax.factor.x)), (PaintPlace::Back, Some(0.5)));
        let near = layer(-0.5);
        assert_eq!((near.place, near.parallax), (PaintPlace::Front, None));
    }

    #[test]
    fn a_tag_wins_over_a_parallax_factor_and_that_over_the_order() {
        let def = |kind: &str, tag: &str, factor: f32| LdtkLayerDef {
            kind: kind.into(),
            ui_filter_tags: vec![tag.into()],
            parallax_factor_x: factor,
            ..Default::default()
        };
        for (kind, tag, factor, under_entities, wanted) in [
            ("Tiles", "", 0.0, true, PaintPlace::Ground),
            ("Tiles", "", 0.0, false, PaintPlace::Front),
            ("AutoLayer", "", 0.0, false, PaintPlace::Ground),
            ("AutoLayer", "", 0.5, false, PaintPlace::Back),
            ("Tiles", "", -0.5, true, PaintPlace::Front),
            ("Tiles", "Back", -0.5, false, PaintPlace::Back),
            ("AutoLayer", "front", 0.5, true, PaintPlace::Front),
        ] {
            assert_eq!(place_of(&def(kind, tag, factor), under_entities), wanted, "{kind} `{tag}` {factor} {under_entities}");
        }
    }
}
