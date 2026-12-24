//! Ambition catalog fixture used only by this crate's conformance tests.
//!
//! Runtime character authority is the App-local `CharacterCatalog` resource.
//! This module deliberately contains no install seam, cache, or process-global
//! lookup API; it simply parses the checked-in Ambition data for tests that pin
//! catalog/sprite integration without introducing a dependency on the content
//! crate.

use ambition_characters::actor::character_catalog::{shipped_catalog_for_test, CharacterCatalog};

pub(crate) fn catalog() -> CharacterCatalog {
    CharacterCatalog::from_data(shipped_catalog_for_test())
}

#[cfg(test)]
mod tests;
