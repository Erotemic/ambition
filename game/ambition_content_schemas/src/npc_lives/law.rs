//! One set of guards can work in several rooms.
use std::collections::{BTreeMap, BTreeSet};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub room: String,
    pub out: (String, String),
    #[serde(default)]
    pub desk: Option<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Law {
    pub rooms: BTreeSet<String>,
    pub guards: BTreeSet<String>,
    pub goods: BTreeMap<String, i32>,
    pub assault: i32,
    pub resisting: i32,
    pub escape: i32,
    pub arrest_at: i32,
    pub word_seconds: u32,
    pub forget_hours: u32,
    pub talk: String,
    #[serde(default)]
    pub cell: Option<Cell>,
    #[serde(default)]
    pub until_boss: Option<String>,
    #[serde(default)]
    pub excused: Vec<(String, String)>,
}

pub(super) fn check(laws: &BTreeMap<String, Law>, problems: &mut Vec<String>) {
    let mut owners = BTreeMap::new();
    for (name, law) in laws {
        if law.goods.iter().any(|(id, amount)| id.is_empty() || *amount <= 0)
            || [law.assault, law.resisting, law.escape, law.arrest_at].into_iter().any(|value| value <= 0)
        {
            problems.push(format!("laws.{name} needs named goods and positive fines and arrest threshold"));
        }
        if law.cell.as_ref().is_some_and(|cell| !law.rooms.contains(&cell.room)) || law.guards.is_empty() {
            problems.push(format!("laws.{name} needs guards and any cell must be in its rooms"));
        }
        for room in &law.rooms {
            if let Some(other) = owners.insert(room, name) {
                problems.push(format!("laws.{name} and laws.{other} both cover {room}"));
            }
        }
    }
}
