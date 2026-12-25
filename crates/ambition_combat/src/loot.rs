//! What a defeat leaves, stated by the death path for the domain that owns it.
//!
//! The death path states the spoils of each defeat as a fact
//! ([`DefeatSpoils`]) and builds nothing. The item domain reads the fact in
//! the same tick and decides what falls: the exploration economy's bounty and
//! heart, the body's own weapon, the drops its role states. So the actor
//! kernel holds no item policy and builds no item entities.

use ambition_characters::brain::HeldItemSpec;
use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::{Entity, Message, Vec2};

use crate::components::DefeatDrops;

/// The spoils of one defeat: whose it was, where the body fell, and what of
/// it can fall. Written only for a body with a simulation identity, because a
/// drop that cannot state the body it fell out of is drawn by no render
/// family.
#[derive(Message, Clone, Debug)]
pub struct DefeatSpoils {
    /// The defeated body. The item domain asks whether it carried a world
    /// object, which comes down by custody instead of a minted weapon.
    pub body: Entity,
    /// The defeated body's identity. Each drop states it as its provenance.
    pub parent: SimId,
    /// The session and room the drops belong to: the dead body's.
    pub scope: SessionSpawnScope,
    /// Where the body fell.
    pub pos: Vec2,
    /// The world economy's share. `None` when the defeat does not run the
    /// world's death consequences: a ruleset owns it, the body fell out of
    /// the world, or it respawns in place.
    pub economy: Option<EconomySpoils>,
    /// What the body's role states it drops, whoever owns its death.
    pub role: Option<DefeatDrops>,
}

/// What a defeat that runs the world's death consequences can leave.
#[derive(Clone, Debug)]
pub struct EconomySpoils {
    /// The body's catalog id. It names the bounty, and the item domain decides
    /// the heart from it.
    pub id: String,
    /// The weapon the body wielded as its own equipment, when the body drops
    /// what it wields. It falls only when the body carried no world object.
    pub weapon: Option<HeldItemSpec>,
}

/// What a defeat in a game's rooms leaves: a rule each game states for its own
/// rooms (`defeat_spoils` in its `room_rules`). Absent, a defeat leaves the
/// world's spoils.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum DefeatSpoilsRule {
    /// The world's: the exploration economy's bounty coin and heart, the
    /// body's own weapon, and what its role states it drops.
    World,
    /// Nothing falls. Mary-O's enemies leave no coin and no loot (Jon,
    /// 2026-12-18): her coins are in the level, and a stomp pays in score.
    Nothing,
}
