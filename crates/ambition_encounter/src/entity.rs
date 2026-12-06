//! The encounter as a first-class ENTITY.
//!
//! E1 makes the live encounter a Bevy entity rather than a value in a
//! resource-owned map: [`Encounter`] is its stable identity and the entity
//! carries the live [`EncounterState`](crate::EncounterState) component.

use bevy::prelude::*;

/// Stable identity of a live encounter entity — matches the authored id (the
/// LDtk `EncounterTrigger.id` for waves; the boss placement id for a boss
/// fight).
#[derive(Component, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Encounter {
    pub id: String,
}

impl Encounter {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}
