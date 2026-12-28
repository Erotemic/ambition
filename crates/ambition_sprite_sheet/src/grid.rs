//! A character sheet from a plain picture: cells of one size, one animation on
//! each line.
//!
//! ```ron
//! // content/sheets.ron (schema `sprite_grids`)
//! {
//!     // The picture, in the game's own assets folder.
//!     "sprites/hero.png": (
//!         cell: (32, 32),
//!         rows: {
//!             "idle": (line: 0, frames: 4),
//!             "run": (line: 1, frames: 6, fps: 12.0),
//!             "slash": (line: 3, frames: 5, fps: 18.0, loops: false),
//!         },
//!     ),
//! }
//! ```
//!
//! A catalog row names the picture: `manifest: "sprites/hero.png"`. The feet
//! are at the bottom edge of a cell. The picture is pixel art, with sharp
//! pixels, unless it says `smooth: true`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::Deserialize;

/// The grid sheets of a game, by the path of the picture: from the game's own
/// assets folder, or with its source (`content://...`).
pub type GridSheets = BTreeMap<String, GridSheet>;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridSheet {
    /// The width and the height of a cell, in pixels.
    pub cell: (u32, u32),
    /// The animations by name (`idle`, `run`, `jump`, `slash`, ...).
    pub rows: BTreeMap<String, GridRow>,
    /// The figure in the picture looks to the left.
    #[serde(default)]
    pub faces_left: bool,
    /// Blend the pixels when the picture is drawn larger.
    #[serde(default)]
    pub smooth: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridRow {
    /// The line of the picture, from 0 at the top.
    pub line: u32,
    /// How many cells of the line, from the left.
    pub frames: u32,
    #[serde(default = "usual_fps")]
    pub fps: f32,
    /// None: the usual rule for an animation of this name.
    #[serde(default, deserialize_with = "stated")]
    pub loops: Option<bool>,
}

/// A field that is written as its value, with no `Some(..)`.
fn stated<'de, D: serde::Deserializer<'de>>(value: D) -> Result<Option<bool>, D::Error> {
    bool::deserialize(value).map(Some)
}

/// The asset path of a picture: `sprites/hero.png` is in the game's folder.
pub use ambition_characters::actor::character_catalog::picture_path;

fn usual_fps() -> f32 {
    8.0
}

impl GridSheet {
    pub fn new(cell: (u32, u32)) -> Self {
        Self { cell, rows: BTreeMap::new(), faces_left: false, smooth: false }
    }

    /// One animation: `frames` cells of `line`, at `fps` frames a second.
    pub fn row(mut self, name: impl Into<String>, line: u32, frames: u32, fps: f32) -> Self {
        self.rows.insert(name.into(), GridRow { line, frames, fps, loops: None });
        self
    }

    /// Why the picture `name` cannot be drawn as this sheet.
    pub fn problems(&self, name: &str) -> Vec<String> {
        let mut problems = Vec::new();
        if !name.ends_with(".png") {
            problems.push(format!("the sheet `{name}` is not named by the path of a `.png` picture"));
        }
        if self.cell.0 == 0 || self.cell.1 == 0 {
            problems.push(format!("the sheet `{name}` has cells of {:?}; each side is more than 0", self.cell));
        }
        if self.rows.is_empty() {
            problems.push(format!("the sheet `{name}` has no rows"));
        }
        for (row, GridRow { frames, fps, .. }) in &self.rows {
            if *frames == 0 || !(fps.is_finite() && *fps > 0.0) || row.contains('"') {
                problems.push(format!("the row `{row}` of the sheet `{name}` needs at least 1 frame and an `fps` above 0"));
            }
        }
        problems
    }

    /// The sheet manifest that this grid stands for, as a generator writes it.
    pub fn manifest(&self, name: &str) -> String {
        let (w, h) = self.cell;
        let mut rows = String::new();
        for (animation, row) in &self.rows {
            let seconds = 1.0 / row.fps;
            let _ = write!(
                rows,
                "(animation: {animation:?}, row_index: {line}, frame_count: {frames}, duration_ms: {ms}, duration_secs: {seconds:?}, looping: {loops:?}, rects: [",
                line = row.line,
                frames = row.frames,
                ms = (seconds * 1000.0).round() as u32,
                loops = row.loops,
            );
            for frame in 0..row.frames {
                let _ = write!(rows, "(x: {}, y: {}, w: {w}, h: {h}),", frame * w, row.line * h);
            }
            rows.push_str("]),");
        }
        format!(
            "[(target: {name:?}, image: {:?}, label_width: 0, frame_width: {w}, frame_height: {h}, authored_faces_left: {}, rows: [{rows}])]",
            picture_path(name),
            self.faces_left,
        )
    }
}

/// The authored FILE kind of the grid sheets.
pub const SPRITE_GRIDS_SCHEMA: &str = "sprite_grids";

/// The schema.
#[cfg(feature = "content_pack")]
pub fn sprite_grids_schema() -> ambition_content_pack::SchemaRegistration {
    ambition_content_pack::rules_schema::<GridSheets>(
        SPRITE_GRIDS_SCHEMA,
        1,
        crate::prop_sheets::SPRITES_CAPABILITY,
        "Character sheets from plain pictures: cells of one size, one animation on each line.",
        |sheets| sheets.iter().flat_map(|(name, sheet)| sheet.problems(name)).collect(),
    )
}

/// The grid sheets that a pack states.
#[cfg(feature = "content_pack")]
pub fn lowered_sprite_grids(pack: &ambition_content_pack::PreparedContentPack) -> Option<&GridSheets> {
    ambition_content_pack::lowered_rules::<GridSheets>(pack, SPRITE_GRIDS_SCHEMA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_of_two_rows_gives_the_rectangles_and_the_times() {
        let sheets: GridSheets = ron::from_str(
            r#"{ "sprites/hero.png": (cell: (32, 24), rows: {
                "idle": (line: 0, frames: 2), "slash": (line: 3, frames: 5, fps: 20.0, loops: false) }) }"#,
        )
        .unwrap();
        let hero = &sheets["sprites/hero.png"];
        assert!(hero.problems("sprites/hero.png").is_empty());
        let mut authored = crate::character::sheets::AuthoredSheets::default();
        authored.insert_grid("sprites/hero.png", hero).unwrap();
        let record = authored.get("sprites/hero.png").unwrap();
        assert_eq!(record.image, "game://sprites/hero.png");
        let slash = record.rows.iter().find(|row| row.animation == "slash").unwrap();
        let last = slash.rects.last().unwrap();
        assert_eq!((last.x, last.y, last.w, last.h), (128, 72, 32, 24));
        assert_eq!((slash.duration_ms, slash.looping), (50, Some(false)));
        assert!(authored.is_pixel_art("game://sprites/hero.png"));

        let mut bad = hero.clone();
        bad.cell.0 = 0;
        bad.rows.get_mut("idle").unwrap().fps = 0.0;
        assert_eq!(bad.problems("sprites/hero.png").len(), 2);
    }
}
