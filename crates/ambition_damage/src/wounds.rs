//! Who wounded a body: the identities whose hits took health from it.
//!
//! A hit is an event; a story asks about it later ("the brute's own bomb
//! wounded the Creator"). The struck body keeps the identities of the last
//! few things that damaged it, the attacker and the projectile it threw, so
//! `actor.wounded_by` can answer about an exact object, not a kind.

use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

use crate::BodyHitResolved;

/// How many wounding identities a body keeps, the oldest dropped first.
pub const WOUNDS_KEPT: usize = 8;

/// The identities whose hits damaged this body, oldest first, each once.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct WoundedBy(Vec<SimId>);

impl WoundedBy {
    /// Did a hit of `id` (an attacker, or a projectile it threw) damage it?
    pub fn by(&self, id: &SimId) -> bool {
        self.0.contains(id)
    }

    fn remember(&mut self, id: SimId) {
        self.0.retain(|kept| *kept != id);
        self.0.push(id);
        if self.0.len() > WOUNDS_KEPT {
            self.0.remove(0);
        }
    }
}

/// The rollback localizer's value of [`WoundedBy`]: each identity, in order.
pub fn wounded_by_probe(wounds: &WoundedBy) -> u64 {
    wounds.0.iter().flat_map(|id| id.as_str().bytes().chain([0xff])).fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Remember who wounded each body this tick: every hit that took health.
/// (sim, late in the tick, after every hit has resolved)
pub fn remember_wounds(
    mut commands: Commands,
    mut hits: ReplayMessageReader<BodyHitResolved>,
    mut bodies: Query<&mut WoundedBy>,
) {
    let mut fresh: Vec<(Entity, WoundedBy)> = Vec::new();
    for hit in hits.read() {
        if hit.resolution.damage_applied() <= 0 {
            continue;
        }
        let ids = [hit.attacker_identity.as_ref(), hit.projectile.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(|identity| identity.id.clone());
        for id in ids {
            if let Ok(mut wounds) = bodies.get_mut(hit.body) {
                wounds.remember(id);
            } else if let Some((_, wounds)) = fresh.iter_mut().find(|(body, _)| *body == hit.body) {
                wounds.remember(id);
            } else {
                let mut wounds = WoundedBy::default();
                wounds.remember(id);
                fresh.push((hit.body, wounds));
            }
        }
    }
    for (body, wounds) in fresh {
        commands.entity(body).try_insert(wounds);
    }
}
