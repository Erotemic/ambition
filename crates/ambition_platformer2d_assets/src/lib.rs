//! Asset catalog assembly and character materialization.
//!
//! Live body mechanics remain at the actor kernel. This crate resolves asset
//! demands and publishes readiness and presentation source facts.

pub mod character_sprites;
pub mod gameplay_defaults;
pub mod materialization;
pub mod platformer_assets;

#[cfg(test)]
mod character_roster {
    use ambition_characters::actor::character_catalog::{shipped_catalog_for_test, CharacterCatalog};
    pub(crate) fn catalog() -> CharacterCatalog {
        CharacterCatalog::from_data(shipped_catalog_for_test())
    }
}
