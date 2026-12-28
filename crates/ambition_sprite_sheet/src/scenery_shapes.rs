//! The shape of each scenery picture: where it has art, and where it is solid.
//!
//! `ambition_ldtk_tools scenery shapes` measures the published art and writes
//! `data/scenery_shapes.json`. A renderer draws only the part of a card with
//! art, and draws its solid interior first, to hide what stands behind it.

use std::collections::BTreeMap;
use std::sync::Arc;

use ambition_asset_manager::content_library::LibrarySnapshot;
use serde::Deserialize;

const LOGICAL: &str = "data/scenery_shapes.json";
const SCHEMA: &str = "ambition.scenery_shapes.v1";

/// Rectangles of one frame, each normalized `[x0, y0, x1, y1]` of the logical
/// frame, y down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PictureShape {
    /// Their union holds every texel that is not clear.
    pub cover: Vec<[f32; 4]>,
    /// Disjoint, and each texel in them is opaque. A hint only: the art can be
    /// newer, so a renderer must not show a texel of it that is not opaque.
    pub core: Vec<[f32; 4]>,
}

/// The shapes by prop kind and frame. A picture that is not here has no
/// measured shape: it draws whole.
#[derive(Clone, Debug, Default)]
pub struct SceneryShapes(Arc<BTreeMap<String, BTreeMap<u32, PictureShape>>>);

#[derive(Deserialize)]
struct ShapesFile {
    schema: String,
    pictures: BTreeMap<String, BTreeMap<u32, ShapeRow>>,
}

/// Rectangles in cells of a grid. `cell` is the size of one, as a part of the
/// frame. The last one can reach past the frame.
#[derive(Deserialize)]
struct ShapeRow {
    cell: [f32; 2],
    cover: Vec<[u16; 4]>,
    core: Vec<[u16; 4]>,
}

impl From<ShapeRow> for PictureShape {
    fn from(row: ShapeRow) -> Self {
        let [w, h] = row.cell;
        let normal = |rects: Vec<[u16; 4]>| rects.into_iter().map(|[x0, y0, x1, y1]| {
            [f32::from(x0) * w, f32::from(y0) * h, (f32::from(x1) * w).min(1.0), (f32::from(y1) * h).min(1.0)]
        }).collect();
        Self { cover: normal(row.cover), core: normal(row.core) }
    }
}

impl SceneryShapes {
    pub fn get(&self, kind: &str, frame: u32) -> Option<&PictureShape> {
        self.0.get(kind)?.get(&frame)
    }

    /// Read the tables of the selected libraries.
    pub fn from_snapshot(snapshot: &LibrarySnapshot) -> Result<Self, String> {
        let mut pictures = BTreeMap::new();
        for (key, file) in snapshot.files.iter() {
            if file.logical != LOGICAL || *key != format!("content://{}/{LOGICAL}", file.library) {
                continue;
            }
            for (kind, frames) in Self::read(&file.read()?).map_err(|error| format!("{key}: {error}"))? {
                if pictures.insert(kind.clone(), frames).is_some() {
                    return Err(format!("Two libraries state the shape of scenery picture {kind:?}"));
                }
            }
        }
        Ok(Self(Arc::new(pictures)))
    }

    fn read(json: &[u8]) -> Result<BTreeMap<String, BTreeMap<u32, PictureShape>>, String> {
        let file: ShapesFile = serde_json::from_slice(json).map_err(|error| error.to_string())?;
        if file.schema != SCHEMA {
            return Err(format!("schema `{}`, expected `{SCHEMA}`", file.schema));
        }
        Ok(file.pictures.into_iter()
            .map(|(kind, frames)| (kind, frames.into_iter().map(|(frame, row)| (frame, row.into())).collect()))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_become_parts_of_the_frame() {
        let table = SceneryShapes(Arc::new(SceneryShapes::read(br#"{"schema": "ambition.scenery_shapes.v1", "pictures":
            {"hill": {"2": {"cell": [0.25, 0.4], "cover": [[0, 1, 4, 3]], "core": []}}}}"#).unwrap()));
        assert_eq!(table.get("hill", 2).unwrap().cover, [[0.0, 0.4, 1.0, 1.0]]);
        assert!(table.get("hill", 0).is_none());
        assert!(SceneryShapes::read(br#"{"schema": "other", "pictures": {}}"#).is_err());
    }
}
