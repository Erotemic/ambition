//! What a defeat leaves in the world, in the vocabulary the death path speaks.
//!
//! The death path decides what falls where a body was defeated. The item
//! domain decides what a coin, a heal, an ability pickup and a dropped weapon
//! are, through the [`DefeatLootSpawner`] its composition installs. So the
//! actor kernel builds no item entities. The death path calls the spawner at
//! the place it used to spawn each drop, so the spawn order is unchanged.

use ambition_characters::brain::HeldItemSpec;
use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::{Commands, Resource, Vec2};

/// One thing a defeat leaves where the body fell.
#[derive(Clone, Debug)]
pub enum DefeatLoot<'a> {
    /// Currency worth `amount`.
    Coin { amount: i32 },
    /// A heal worth `amount`.
    Health { amount: i32 },
    /// The pickup that grants ability `id`, shown as `name`.
    Ability { id: &'a str, name: &'a str },
    /// A weapon left as a ground item at rest, named `name`.
    Weapon {
        spec: HeldItemSpec,
        half_extent: Vec2,
        name: &'a str,
    },
}

/// One drop: what falls, where, and whose death it fell out of.
#[derive(Clone, Debug)]
pub struct DefeatLootDrop<'a> {
    /// The session and room the drop belongs to.
    pub scope: SessionSpawnScope,
    /// The defeated body's identity. Each drop states it as its provenance;
    /// without it no render family claims the pickup.
    pub parent: &'a SimId,
    /// The catalog id the drop is named for: the defeated body's.
    pub source: &'a str,
    pub pos: Vec2,
    pub loot: DefeatLoot<'a>,
}

/// The item domain's builder for defeat loot. The composition that schedules
/// the item systems installs it. A composition without one leaves nothing
/// where a body fell.
#[derive(Resource, Clone, Copy)]
pub struct DefeatLootSpawner(pub fn(&mut Commands, DefeatLootDrop<'_>));

/// Whether enemy kind `id` drops a heart: about 1 kind in 4, by an FNV-1a hash
/// of the id. It is deterministic, not random, so the headless simulation is
/// reproducible: the same enemy always drops one or never does.
pub fn id_drops_health(id: &str) -> bool {
    let h = id
        .bytes()
        .fold(2166136261u32, |a, b| (a ^ b as u32).wrapping_mul(16777619));
    h % 4 == 0
}
