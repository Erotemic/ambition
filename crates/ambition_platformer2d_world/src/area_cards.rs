//! The areas of a game's world: the card shown on entering each, its
//! colour on the map page, and the rooms it holds.
//!
//! Entering a room of another area shows that area's card: its name across
//! the view, its subtitle under it. A room in no area shows nothing and
//! leaves the last area standing.
//!
//! The authored form is the `area_cards` schema (`ambition_engine_schemas`).

use std::collections::{BTreeMap, HashMap};

use bevy_ecs::prelude::*;
use serde::{Deserialize, Deserializer};

use crate::scoped_rules::{DeclaredRules, RulesScope};

/// The authored FILE kind.
pub const AREA_CARDS_SCHEMA: &str = "area_cards";

/// A field that the file states, as itself and not in a `Some`.
fn stated<'de, T: Deserialize<'de>, D: Deserializer<'de>>(field: D) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

/// One area: its card and its rooms.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaCardRow {
    pub name: String,
    #[serde(default, deserialize_with = "stated")]
    pub subtitle: Option<String>,
    /// Room ids. One that ends in `*` is every room whose id starts with
    /// what comes before it. A room named exactly wins over a prefix, and a
    /// longer prefix over a shorter one.
    pub rooms: Vec<String>,
    /// The colour of its rooms on the map page: red, green and blue. An area
    /// with none has a colour made from its name.
    #[serde(default, deserialize_with = "stated")]
    pub tint: Option<(u8, u8, u8)>,
}

/// Each row the cards cannot show, named by its index. `&Vec` because
/// `rules_schema` passes `&T` and the file is a list.
#[allow(clippy::ptr_arg)]
pub fn area_card_problems(areas: &Vec<AreaCardRow>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut owner: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, area) in areas.iter().enumerate() {
        if area.name.trim().is_empty() {
            problems.push(format!("`[{index}]` has no name"));
        }
        if area.rooms.is_empty() {
            problems.push(format!("`[{index}]` (`{}`) holds no room", area.name));
        }
        for room in &area.rooms {
            if room.trim_end_matches('*').trim().is_empty() {
                problems.push(format!("`[{index}]` (`{}`) names an empty room", area.name));
            } else if let Some(first) = owner.insert(room.as_str(), index) {
                problems.push(format!("`{room}` is in `[{first}]` and `[{index}]`; a room is in one area"));
            }
        }
    }
    problems
}

/// What a card says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AreaCard {
    pub name: String,
    pub subtitle: Option<String>,
    pub tint: Option<(u8, u8, u8)>,
}

/// The game's areas, by the rooms each holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaCards {
    /// Rooms named exactly.
    rooms: HashMap<String, AreaCard>,
    /// Rooms by the start of their id.
    prefixes: Vec<(String, AreaCard)>,
}

impl AreaCards {
    pub fn from_rows(rows: &[AreaCardRow]) -> Self {
        let mut cards = Self::default();
        for row in rows {
            let card = AreaCard { name: row.name.clone(), subtitle: row.subtitle.clone(), tint: row.tint };
            for room in &row.rooms {
                match room.strip_suffix('*') {
                    Some(prefix) => cards.prefixes.push((prefix.to_owned(), card.clone())),
                    None => {
                        cards.rooms.insert(room.clone(), card.clone());
                    }
                }
            }
        }
        cards
    }

    /// The area a room id is in: the room named exactly, or else the longest
    /// prefix it starts with.
    pub fn of(&self, room: &str) -> Option<&AreaCard> {
        self.rooms.get(room).or_else(|| {
            self.prefixes
                .iter()
                .filter(|(prefix, _)| room.starts_with(prefix.as_str()))
                .max_by_key(|(prefix, _)| prefix.len())
                .map(|(_, card)| card)
        })
    }
}

/// State the areas for the rooms of `scope`, in place of what the scope
/// stated before. `None` withdraws them.
pub fn state_area_cards(world: &mut World, scope: RulesScope, rows: Option<&Vec<AreaCardRow>>) {
    world
        .get_resource_or_insert_with(DeclaredRules::<AreaCards>::default)
        .restate(scope, rows.map(|rows| AreaCards::from_rows(rows)));
}
