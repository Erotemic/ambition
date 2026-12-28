//! Content-free character identity, control, behavior, and authoring vocabulary.
//!
//! This crate sits above the pure movement kernel and provides actor/control types,
//! character definitions, brains, perception, and preparation. Named world content stays
//! in game content crates. Genre-specific platform-fighter policy currently lives here for
//! dependency reasons but is a carve target; floor-level APIs should remain vocabulary that
//! every platformer composition can reasonably share.
//!
//! ⛔⛔ WHAT THIS CRATE REFUSES, because a destination that says nothing accepts
//! everything.
//!
//! - **The actor INTEGRATION layer.** A character is what a body IS and what
//!   decides for it; wiring bodies into a running simulation is the layer above.
//!   Enforced rather than promised —
//!   `characters-do-not-depend-on-the-actor-integration-layer` in
//!   `scripts/checks/check_absence_contracts.py` is that sentence as a check.
//! - **Anything the SHEET derives.** Frame rects, measured body extents and
//!   render sizes belong to `ambition_sprite_sheet`, which depends on this crate;
//!   hosting them here inverts that edge. `ActorSpriteMetrics` was refused on
//!   exactly this ground before it found its owner.

pub mod summon;
pub mod action_scheme;
pub mod actor;
pub mod binding_namespaces;
pub mod boss_encounter;
pub mod brain;
pub mod control;
pub mod equipment;
pub mod held_items;
pub mod load_demand;
pub mod move_damage;
pub mod moveset_prefabs;
pub mod perception;
pub mod prepared;
pub mod repertoire;
pub mod session_cast;
#[cfg(any(test, feature = "test-support"))]
pub mod prepared_fixtures;
/// The `moveset` authored-content schema, owned by the character capability.
/// Behind `content_pack`: a game that never validates its content must not link
/// a compiler.
#[cfg(feature = "content_pack")]
pub mod moveset_content_schema;
/// Every character facet a pack authors, folded into a definition by one call.
#[cfg(feature = "content_pack")]
pub mod pack_facets;
pub mod smash_fighter;
pub mod smash_hold_state;
mod snapshot_impls;
pub mod technique;

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct CharactersDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for CharactersDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// A buffered gesture belongs to the session whose seat pressed it.
    fn session<S: ambition_platformer2d_core::snapshot::SessionRegistrar>(session: &mut S) {
        session.reset_with_each_session::<control::SlotInteractionState>();
    }
}
