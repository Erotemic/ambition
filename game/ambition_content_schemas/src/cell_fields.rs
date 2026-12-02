//! The `cell_fields` schema: cellular automata the game shows, as data in its
//! pack (`assets/data/cell_fields.ron`).
//!
//! A field is an automaton ([`ambition_cells`]): a rule, a grid, a seed and a
//! rate. A look is how its cells are drawn. Where a field is shown is the
//! room's:
//!
//! - a `Prop` whose kind is `cells.<field>` shows the field in the prop's
//!   box, as scenery (a panel, a screen, a sign);
//! - a backdrop row shows a field behind the rooms it names, tiled across
//!   the view and moved with the camera like a parallax layer.
//!
//! The presenter steps each shown field on the presentation clock and draws
//! it. Nothing in the simulation reads a cell.

use std::collections::BTreeMap;

use ambition_cells::{Pattern, Rule};
use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use serde::Deserialize;

/// The authored FILE kind.
pub const CELL_FIELDS_SCHEMA: &str = "cell_fields";

/// The prefix of a prop kind that shows a field: `cells.<field>`.
pub const CELL_PROP_PREFIX: &str = "cells.";

/// The file: looks, fields and backdrops.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellFields {
    /// How cells are drawn, by name.
    #[serde(default)]
    pub looks: BTreeMap<String, CellLookRow>,
    /// The automata, by name.
    #[serde(default)]
    pub fields: BTreeMap<String, CellFieldRow>,
    /// Fields behind rooms.
    #[serde(default)]
    pub backdrops: Vec<CellBackdropRow>,
}

/// How the cells of a field are drawn.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellLookRow {
    /// The colour of each state from 1 (`#RRGGBB` or `#RRGGBBAA`). A state
    /// past the last colour has the last colour. Life has one state that
    /// lives; Generations has its dying states after it.
    pub colors: Vec<String>,
    /// What is behind the cells. With none, a dead cell is clear.
    #[serde(default)]
    pub dead: Option<String>,
    /// The colour of a cell in the generation it is born, if not its own.
    #[serde(default)]
    pub born: Option<String>,
    /// A dead cell that was live fades from this colour over its
    /// generations. Presentation only: the rule does not see it.
    #[serde(default)]
    pub afterglow: Option<Afterglow>,
    #[serde(default)]
    pub shape: CellShape,
    /// The part of a cell left clear around its shape, from 0 to 0.9.
    #[serde(default = "default_gap")]
    pub gap: f32,
    /// The pixels on a side of one cell in the field's picture, 1 to 16.
    /// More makes a cleaner shape and a larger picture.
    #[serde(default = "default_texels")]
    pub texels: u32,
}

fn default_gap() -> f32 {
    0.15
}

fn default_texels() -> u32 {
    6
}

/// A fading trail of cells that died.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Afterglow {
    pub color: String,
    /// How many generations the fade takes, 1 to 64.
    pub generations: u32,
}

/// The shape of a cell in its square.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum CellShape {
    #[default]
    Square,
    Round,
    Diamond,
}

/// One automaton.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellFieldRow {
    /// The rule ([`Rule::parse`]): `life`, `B36/S23`, `brians_brain`, `W90`,
    /// `C14/T1`, ...
    pub rule: String,
    /// Cells across and down, each 1 to 512.
    pub size: (u32, u32),
    #[serde(default)]
    pub edges: CellEdges,
    /// What a one-dimensional field does when its rows are full.
    #[serde(default)]
    pub growth: CellGrowth,
    pub seed: CellSeed,
    /// Generations each second, more than 0 and at most 60.
    #[serde(default = "default_rate")]
    pub rate: f32,
    /// The name of its look in `looks`.
    pub look: String,
    /// When to seed the field again.
    #[serde(default)]
    pub renew: Renew,
    /// Generations run after each seeding before the field is shown, so a
    /// soup is not seen as noise. At most 1000.
    #[serde(default)]
    pub warmup: u32,
}

fn default_rate() -> f32 {
    8.0
}

/// Past the edge of a field ([`ambition_cells::Edges`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum CellEdges {
    #[default]
    Wrap,
    Dead,
}

/// A one-dimensional field's full rows ([`ambition_cells::Growth`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum CellGrowth {
    #[default]
    Scroll,
    Fill,
}

/// The cells a field starts with, and starts with again when it is renewed.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum CellSeed {
    /// Each cell live with the chance `density`. A renewed soup takes the
    /// next seed, so it is a new soup each time.
    Soup { density: f32, seed: u64 },
    /// Patterns at their places.
    Patterns(Vec<PlacedPattern>),
    /// One live cell in the middle of the first row (a one-dimensional rule).
    Centre,
}

/// A pattern at a cell of the field.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedPattern {
    /// A name (`glider`, `gosper_gun`, ...) or RLE ([`Pattern::parse`]).
    pub pattern: String,
    /// The cell of its top left.
    pub at: (i32, i32),
    /// Quarter turns clockwise, after the mirror.
    #[serde(default)]
    pub turn: u8,
    /// Mirrored left to right.
    #[serde(default)]
    pub mirror: bool,
}

/// When a field is seeded again. With neither, it runs on as it is.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Renew {
    /// After this many generations.
    #[serde(default)]
    pub every: Option<u32>,
    /// After this many generations of only repeating itself (a period of 16
    /// or shorter), or of no change.
    #[serde(default)]
    pub still: Option<u32>,
}

/// A field behind rooms.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellBackdropRow {
    /// Room ids. One that ends in `*` is every room whose id starts with
    /// what comes before it.
    pub rooms: Vec<String>,
    /// The name of the field in `fields`. It wraps, so it tiles.
    pub field: String,
    /// Room units on a side of one cell.
    pub cell: f32,
    /// How much it moves with the world: 0 stays with the camera, 1 moves
    /// with the room. The sky layer of a parallax backdrop is 0.1.
    #[serde(default = "default_parallax")]
    pub parallax: f32,
    /// The depth it is drawn at. The parallax layers are -18 (the sky) to
    /// -15; the blocks are at 0.
    #[serde(default = "default_backdrop_z")]
    pub z: f32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
}

fn default_parallax() -> f32 {
    0.15
}

fn default_backdrop_z() -> f32 {
    -17.5
}

fn default_opacity() -> f32 {
    1.0
}

impl CellBackdropRow {
    /// True when this row is behind the room `id`.
    pub fn is_behind(&self, id: &str) -> bool {
        self.rooms.iter().any(|room| match room.strip_suffix('*') {
            Some(prefix) => id.starts_with(prefix),
            None => room == id,
        })
    }
}

/// Read a colour: `#RRGGBB` or `#RRGGBBAA`.
pub fn parse_color(text: &str) -> Result<[u8; 4], String> {
    let hex = text.trim().strip_prefix('#').ok_or_else(|| format!("`{text}` is not a colour: write #RRGGBB or #RRGGBBAA"))?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("`{text}` is not a colour: write #RRGGBB or #RRGGBBAA"));
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).expect("two hex digits");
    Ok([byte(0), byte(2), byte(4), if hex.len() == 8 { byte(6) } else { 255 }])
}

/// The pattern a placed row names, mirrored and turned.
pub fn placed_pattern(placed: &PlacedPattern) -> Result<Pattern, String> {
    let pattern = Pattern::parse(&placed.pattern)?;
    let pattern = if placed.mirror { pattern.mirrored() } else { pattern };
    Ok(pattern.turned(placed.turn))
}

/// Each thing in the file that the presenter cannot show, named by where it is.
fn problems(file: &CellFields) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, look) in &file.looks {
        if look.colors.is_empty() {
            problems.push(format!("look `{name}` has no colour"));
        }
        let colors = look.colors.iter().chain(&look.dead).chain(&look.born).chain(look.afterglow.as_ref().map(|glow| &glow.color));
        for color in colors {
            if let Err(error) = parse_color(color) {
                problems.push(format!("look `{name}`: {error}"));
            }
        }
        if let Some(glow) = &look.afterglow {
            if !(1..=64).contains(&glow.generations) {
                problems.push(format!("look `{name}`: an afterglow lasts 1 to 64 generations"));
            }
        }
        if !(0.0..=0.9).contains(&look.gap) {
            problems.push(format!("look `{name}`: the gap is from 0 to 0.9 of a cell"));
        }
        if !(1..=16).contains(&look.texels) {
            problems.push(format!("look `{name}`: a cell is 1 to 16 pixels on a side"));
        }
    }
    for (name, field) in &file.fields {
        if name.is_empty() || name.contains(char::is_whitespace) {
            problems.push(format!("`{name}` is not a field name: a prop names it as `{CELL_PROP_PREFIX}{name}`"));
        }
        let rule = Rule::parse(&field.rule);
        if let Err(error) = &rule {
            problems.push(format!("field `{name}`: {error}"));
        }
        let (w, h) = field.size;
        if !(1..=512).contains(&w) || !(1..=512).contains(&h) {
            problems.push(format!("field `{name}`: a field is 1 to 512 cells on a side, not {w} by {h}"));
        }
        if !(field.rate > 0.0 && field.rate <= 60.0) {
            problems.push(format!("field `{name}`: the rate is more than 0 and at most 60 generations a second"));
        }
        if !file.looks.contains_key(&field.look) {
            problems.push(format!("field `{name}` names the look `{}`, which `looks` does not have", field.look));
        }
        match &field.seed {
            CellSeed::Soup { density, .. } if !(0.0..=1.0).contains(density) => {
                problems.push(format!("field `{name}`: a soup's density is from 0 to 1"));
            }
            CellSeed::Patterns(placed) => {
                for (index, placed) in placed.iter().enumerate() {
                    if let Err(error) = placed_pattern(placed) {
                        problems.push(format!("field `{name}` pattern [{index}]: {error}"));
                    }
                }
            }
            _ => {}
        }
        if field.growth == CellGrowth::Fill && rule.as_ref().is_ok_and(|rule| !rule.is_one_dimensional()) {
            problems.push(format!("field `{name}`: `growth: Fill` is for a one-dimensional rule (W90), whose rows fill"));
        }
        if field.warmup > 1000 {
            problems.push(format!("field `{name}`: a warmup is at most 1000 generations"));
        }
        if field.renew.every == Some(0) || field.renew.still == Some(0) {
            problems.push(format!("field `{name}`: renew after at least one generation"));
        }
    }
    for (index, backdrop) in file.backdrops.iter().enumerate() {
        if backdrop.rooms.is_empty() {
            problems.push(format!("backdrop [{index}] is behind no room"));
        }
        match file.fields.get(&backdrop.field) {
            None => problems.push(format!("backdrop [{index}] names the field `{}`, which `fields` does not have", backdrop.field)),
            Some(field) if field.edges != CellEdges::Wrap => {
                problems.push(format!("backdrop [{index}]: the field `{}` is tiled, so its edges wrap", backdrop.field));
            }
            Some(_) => {}
        }
        if !(backdrop.cell.is_finite() && backdrop.cell >= 1.0) {
            problems.push(format!("backdrop [{index}]: a cell is at least 1 room unit"));
        }
        if !(0.0..=1.0).contains(&backdrop.parallax) || !(0.0..=1.0).contains(&backdrop.opacity) {
            problems.push(format!("backdrop [{index}]: the parallax and the opacity are each from 0 to 1"));
        }
    }
    problems
}

/// The schema, for Ambition's pack.
pub fn cell_fields_schema() -> SchemaRegistration {
    rules_schema::<CellFields>(
        CELL_FIELDS_SCHEMA,
        1,
        crate::AMBITION_CAPABILITY,
        "Ambition's cellular automata: their rules, seeds and looks, and the rooms they are behind.",
        problems,
    )
}

/// The fields `pack` states, if it states any.
pub fn lowered_cell_fields(pack: &PreparedContentPack) -> Option<&CellFields> {
    lowered_rules::<CellFields>(pack, CELL_FIELDS_SCHEMA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_problems_of_a_file_name_where_they_are() {
        let file: CellFields = ron::from_str(
            r##"(
                looks: { "neon": (colors: ["#80E0FF", "blue"], gap: 1.5) },
                fields: {
                    "sky": (rule: "B3/S23", size: (64, 0), seed: Soup(density: 0.3, seed: 1), look: "neon"),
                    "panel": (rule: "W90", size: (63, 32), edges: Dead, growth: Fill, seed: Patterns([(pattern: "glidr", at: (0, 0))]), look: "none"),
                },
                backdrops: [(rooms: ["automaton_life"], field: "panel", cell: 12.0)],
            )"##,
        )
        .unwrap();
        let problems = problems(&file);
        for says in [
            "look `neon`: `blue` is not a colour",
            "look `neon`: the gap",
            "field `sky`: a field is 1 to 512 cells on a side, not 64 by 0",
            "field `panel` names the look `none`",
            "field `panel` pattern [0]",
            "backdrop [0]: the field `panel` is tiled",
        ] {
            assert!(problems.iter().any(|problem| problem.contains(says)), "{says}: {problems:#?}");
        }
        assert_eq!(problems.len(), 6, "{problems:#?}");
    }
}
