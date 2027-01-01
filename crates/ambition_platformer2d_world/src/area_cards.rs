//! The areas of a game's world: the card shown on entering each, how the map
//! page draws it, and the rooms it holds.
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

/// How the map page draws an area: its colour, and a small picture on each
/// room.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaMapRow {
    /// Red, green and blue, mixed into the colour of a room's tile.
    #[serde(default, deserialize_with = "stated")]
    pub tint: Option<(u8, u8, u8)>,
    /// The asset path of the picture of each room that `rooms` does not name.
    #[serde(default, deserialize_with = "stated")]
    pub picture: Option<String>,
    /// Pictures of single rooms, by room id.
    #[serde(default)]
    pub rooms: BTreeMap<String, String>,
}

/// How the map page draws one room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomMapLook<'a> {
    pub tint: Option<(u8, u8, u8)>,
    pub picture: Option<&'a str>,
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
    /// How the map page draws the area.
    #[serde(default, deserialize_with = "stated")]
    pub map: Option<AreaMapRow>,
}

impl AreaCardRow {
    /// Whether the row names `room`, itself or by a prefix.
    fn names(&self, room: &str) -> bool {
        self.rooms.iter().any(|own| own.strip_suffix('*').map_or(own == room, |prefix| room.starts_with(prefix)))
    }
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
        for room in area.map.iter().flat_map(|map| map.rooms.keys()) {
            if !area.names(room) {
                problems.push(format!("`[{index}]` (`{}`) has a map picture for `{room}`, which is not its room", area.name));
            }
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
    pub map: Option<AreaMapRow>,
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
            let card = AreaCard { name: row.name.clone(), subtitle: row.subtitle.clone(), map: row.map.clone() };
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

    /// How the map page draws a room, when its area says so.
    pub fn map_look(&self, room: &str) -> Option<RoomMapLook<'_>> {
        let map = self.of(room)?.map.as_ref()?;
        let picture = map.rooms.get(room).or(map.picture.as_ref()).map(String::as_str);
        Some(RoomMapLook { tint: map.tint, picture })
    }
}

/// State the areas for the rooms of `scope`, in place of what the scope
/// stated before. `None` withdraws them.
pub fn state_area_cards(world: &mut World, scope: RulesScope, rows: Option<&Vec<AreaCardRow>>) {
    world
        .get_resource_or_insert_with(DeclaredRules::<AreaCards>::default)
        .restate(scope, rows.map(|rows| AreaCards::from_rows(rows)));
}
