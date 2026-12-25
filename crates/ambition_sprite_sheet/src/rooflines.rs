//! What rain does to the drawn picture of a prop.
//!
//! Most houses of a town are pictures with no collision, so nothing in a room
//! says where a roof is. This table does. Its lines are measured from the
//! published art by `scripts/regen/rooflines.py`; a person writes only which
//! kinds are in it.

use std::collections::BTreeMap;

use bevy::prelude::Resource;
use serde::Deserialize;

/// The authored FILE kind of the table.
pub const SCHEMA: &str = "rooflines";

/// What rain does to one prop kind.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum RainOn {
    /// It lands on the outline of the picture: for each of the columns that
    /// the frame is cut in, how far down the art begins, as a part of the
    /// frame's height. -1 is a column with no art.
    Roof(Vec<f32>),
    /// Its box stops all rain: a room that is cut open in an outdoor level.
    Shelter,
}

/// What rain does to each prop kind. It passes a kind that is not named.
#[derive(Resource, Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Rooflines(pub BTreeMap<String, RainOn>);

/// Each row that is not a line of a frame.
pub fn problems(rows: &Rooflines) -> Vec<String> {
    rows.0
        .iter()
        .filter_map(|(kind, on)| match on {
            RainOn::Roof(line) if line.len() < 2 => Some(format!("`{kind}` has no line: run scripts/regen/rooflines.py")),
            RainOn::Roof(line) if line.iter().any(|down| *down != -1.0 && !(0.0..=1.0).contains(down)) => {
                Some(format!("`{kind}` has a place that is not a part of its frame"))
            }
            _ => None,
        })
        .collect()
}
