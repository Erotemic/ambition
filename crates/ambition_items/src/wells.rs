//! The props that take what a hand lets go into them: the rows a game states,
//! by prop kind, and the registry that the simulation reads.

use std::collections::BTreeMap;

use bevy::prelude::Resource;
use serde::Deserialize;

/// What a well leaves of one held item.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum WellTakes {
    /// All of it.
    Whole,
    /// One part. What is left is the held item of this id.
    AllBut(String),
}

/// One kind of prop that takes things.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemWell {
    /// The part of the prop's box that takes a thing: its left, top, right
    /// and bottom, each from 0 to 1.
    pub mouth: (f32, f32, f32, f32),
    /// The held items it takes. It lets each other item pass.
    pub takes: BTreeMap<String, WellTakes>,
    /// The start of the world flags that it sets: `<fact>_<item>` at the first
    /// of an item, and `<fact>_<item>_again` at each later one.
    pub fact: String,
}

impl ItemWell {
    /// The world flags that it sets for `item`: at the first one, and at each
    /// later one.
    pub fn facts(&self, item: &str) -> [String; 2] {
        let first = format!("{}_{item}", self.fact);
        let again = format!("{first}_again");
        [first, again]
    }
}

/// A game's wells, by prop kind.
pub type ItemWellRows = BTreeMap<String, ItemWell>;

/// The authored wells, by prop kind. Not rollback state: a rewind does not
/// change which props are wells.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct ItemWellRegistry {
    stated: BTreeMap<String, ItemWellRows>,
}

impl ItemWellRegistry {
    /// State `provider`'s wells: they replace what it stated before. A kind
    /// that another provider states is refused, and nothing changes.
    pub fn state(&mut self, provider: &str, rows: &ItemWellRows) -> Result<(), String> {
        let taken = self.stated.iter().filter(|(other, _)| *other != provider);
        if let Some(kind) = taken.flat_map(|(_, rows)| rows.keys()).find(|kind| rows.contains_key(*kind)) {
            return Err(format!("the item well `{kind}` is another provider's"));
        }
        self.stated.insert(provider.to_string(), rows.clone());
        Ok(())
    }

    /// The well that each prop of `kind` is.
    pub fn of_prop(&self, kind: &str) -> Option<&ItemWell> {
        self.stated.values().find_map(|rows| rows.get(kind))
    }

    /// Whether no game states a well.
    pub fn is_empty(&self) -> bool {
        self.stated.values().all(BTreeMap::is_empty)
    }
}
