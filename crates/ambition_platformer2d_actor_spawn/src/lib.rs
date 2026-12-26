//! Actor spawn/construction capability extracted from the platformer actor monolith.
//!
//! ⚠ ONE CONCERN: turning prepared characters and authored spawn facts into
//! complete simulated bodies — the body seed ([`body_seed`], the value each
//! construction path spawns from), spawn requests, the spawn/materialization
//! routines, the body/brain BUILDERS (data in, components out), spawn-time NPC
//! policy, and the actor bundles a body is built from.
//!
//! ⛔ NOTHING HERE TOUCHES A LIVE ENTITY. The per-tick actor view
//! (`ActorMut`, `ActorClusterQueryData`), combat timing, provocation of a body
//! already in the world, the fighter-ladder projection over live brains and the
//! dismounted-rider rebuild all belong to the actor kernel
//! (`ambition_platformer2d_actor`), which consumes this crate from
//! above and is never named by it. A live system may call a builder here; it may
//! not find a schedule membership or a timing constant here, and the one query
//! here is the view that `body_seed::clusters` declares for the kernel.

pub mod actor_bundles;
pub mod actor_spawn;
pub mod body_seed;
pub mod character_body;
pub mod mob_seed;

pub use actor_spawn::*;
pub use character_body::{grant_prepared_character_body, KitOwnership, ProjectedCharacterKit};
pub use mob_seed::EncounterMobSeed;

mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct ActorSpawnDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for ActorSpawnDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}
