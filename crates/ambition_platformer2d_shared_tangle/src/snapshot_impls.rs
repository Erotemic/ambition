//! `SnapshotState` for this crate's own types — the rollback wire format.
//!
//! These impls live HERE, beside the types they encode, because
//! `ambition_platformer2d_core::snapshot` owns the trait and the orphan rule binds an impl to the
//! crate owning the trait OR the type. The orphan rule is what proves this file is in the right
//! crate: if a type moves, this stops compiling rather than drifting.
//!
//! A field added to an encoded type is a WIRE FORMAT change. Encode and
//! decode must stay in the same order, and `snapshot_unit_enum!` codes are
//! authored per variant so inserting one never renumbers the rest.

use ambition_platformer2d_core::snapshot::{
    put_bool, put_f32, put_i32, put_str, put_u64, put_u8, put_vec2, Reader, SnapshotState,
};
use ambition_platformer2d_core::{snapshot_unit_enum};

impl SnapshotState for crate::lifecycle::RoomInstanceRoot {
    fn encode(&self, _out: &mut Vec<u8>) {}

    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(Self)
    }
}

impl SnapshotState for crate::lifecycle::RoomScopedEntity {
    fn encode(&self, _out: &mut Vec<u8>) {}

    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(Self)
    }
}

/// Which live room the session is standing in.
///
/// One `u32` and no projection: the whole value is the identity. It feeds the
/// session checksum, because a peer that has published one more room is in a
/// different live room.
impl SnapshotState for crate::lifecycle::LiveRoomInstance {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u64(out, u64::from(self.ordinal()));
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let ordinal = u32::try_from(r.u64()?).ok()?;
        Some(Self::from_ordinal(ordinal))
    }
}

/// The live room an entity belongs to: the same ordinal as the session's
/// [`crate::lifecycle::LiveRoomInstance`], so it feeds the checksum on the same
/// terms.
impl SnapshotState for crate::lifecycle::InRoomInstance {
    fn encode(&self, out: &mut Vec<u8>) {
        self.0.encode(out);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        crate::lifecycle::LiveRoomInstance::decode(r).map(Self)
    }
}

impl SnapshotState for crate::lifecycle::ModeScopedEntity {
    fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, &self.0);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self(r.str()?.to_string()))
    }
}

impl SnapshotState for crate::lifecycle::SessionScopedEntity {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u64(out, self.0 .0);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self(crate::lifecycle::SessionScopeId(r.u64()?)))
    }
}


impl SnapshotState for crate::sim_id::SimId {
    fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, self.as_str());
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::sim_id::SimId::from_snapshot(r.str()?.to_string()))
    }
}

/// Provenance is snapshot state, not derived state.
///
/// This is the durable fact that replaced splitting a `/`-delimited parent out of the entity's
/// own `SimId`.
impl SnapshotState for crate::construction::TransactionId {
    fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, self.as_str());
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self::from_raw(r.str()?.to_owned()))
    }
}

impl SnapshotState for crate::construction::SpawnOrigin {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::construction::SpawnOrigin as O;
        match self {
            O::Authored { source, instance } => {
                put_u8(out, 0);
                put_str(out, source);
                put_str(out, instance);
            }
            O::ProviderStaged {
                provider,
                room,
                instance,
            } => {
                put_u8(out, 1);
                put_str(out, provider);
                put_str(out, room);
                put_str(out, instance);
            }
            O::Dynamic { parent, sequence } => {
                put_u8(out, 2);
                put_str(out, parent.as_str());
                put_u64(out, *sequence);
            }
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::construction::SpawnOrigin as O;
        use crate::sim_id::SimId;
        Some(match r.u8()? {
            0 => O::Authored {
                source: r.str()?.to_string(),
                instance: r.str()?.to_string(),
            },
            1 => O::ProviderStaged {
                provider: r.str()?.to_string(),
                room: r.str()?.to_string(),
                instance: r.str()?.to_string(),
            },
            2 => O::Dynamic {
                parent: SimId::from_snapshot(r.str()?.to_string()),
                sequence: r.u64()?,
            },
            _ => return None,
        })
    }
}

impl SnapshotState for crate::sim_id::SimIdCounter {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u64(out, self.0);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::sim_id::SimIdCounter(r.u64()?))
    }
}

snapshot_unit_enum!(crate::projectile::WorldHitPolicy {
    Bouncing = 0,
    ExpireOnContact = 1,
});

impl SnapshotState for crate::projectile::ProjectileGameplay {
    fn encode(&self, out: &mut Vec<u8>) {
        self.properties.encode(out);
        self.guard.encode(out);
        put_f32(out, self.age);
        put_f32(out, self.max_lifetime);
        put_f32(out, self.gravity);
        put_i32(out, self.damage);
        put_u8(out, self.bounces_remaining);
        self.world_hit.encode(out);
        // Which leg the victim ledger belongs to. Without it a rewind across the
        // turnaround either re-arms the outbound leg's victims a second time or
        // never arms the return leg's at all.
        put_u8(out, self.hits_cleared_on_leg);
        // The burst a landing deals. A peer that decoded a fireball without it
        // would land a bolt.
        put_f32(out, self.splash_half_extent);
        // How it leaves a floor. A peer that decoded a hopping fireball
        // without it would bounce it as a ball.
        put_f32(out, self.rebound.restitution);
        put_f32(out, self.rebound.min_speed);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            properties: ambition_hit_spec::HitProperties::decode(r)?,
            guard: ambition_hit_spec::HitGuard::decode(r)?,
            age: r.f32()?,
            max_lifetime: r.f32()?,
            gravity: r.f32()?,
            damage: r.i32()?,
            bounces_remaining: r.u8()?,
            world_hit: crate::projectile::WorldHitPolicy::decode(r)?,
            hits_cleared_on_leg: r.u8()?,
            splash_half_extent: r.f32()?,
            rebound: crate::projectile::Rebound {
                restitution: r.f32()?,
                min_speed: r.f32()?,
            },
        })
    }
}

impl SnapshotState for crate::time::SimDt {
    fn encode(&self, out: &mut Vec<u8>) {
        put_f32(out, self.dt);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self { dt: r.f32()? })
    }
}

/// The turned rooms, in room order: a count, then for each a room (a flag,
/// and the ordinal when the room is named) and its gravity. A peer whose
/// switch turned another room has a different world, so the room is part of
/// the value.
impl SnapshotState for crate::gravity::BaseGravity {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u64(out, self.turned().count() as u64);
        for (room, dir) in self.turned() {
            put_bool(out, room.is_some());
            if let Some(room) = room {
                room.encode(out);
            }
            put_vec2(out, dir);
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let turned = r.u64()?;
        let mut base = Self::default();
        for _ in 0..turned {
            let room = if r.bool()? {
                Some(crate::lifecycle::LiveRoomInstance::decode(r)?)
            } else {
                None
            };
            base.turn(room, r.vec2()?);
        }
        Some(base)
    }
}

impl SnapshotState for crate::frame_env::ForceZone {
    fn encode(&self, out: &mut Vec<u8>) {
        put_vec2(out, self.aabb.min);
        put_vec2(out, self.aabb.max);
        put_vec2(out, self.accel);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            aabb: ambition_platformer2d_core::Aabb {
                min: r.vec2()?,
                max: r.vec2()?,
            },
            accel: r.vec2()?,
        })
    }
}

impl SnapshotState for crate::gravity::GravityField {
    fn encode(&self, out: &mut Vec<u8>) {
        put_vec2(out, self.dir);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self { dir: r.vec2()? })
    }
}

/// Temporary-control claims by STABLE `SimId`, both slots on the wire: a
/// shadowed claim (a ride under a possession) must survive a rewind, or
/// releasing the possession would leave a riding body looking unclaimed.
impl SnapshotState for crate::temporary_control::ControlClaims {
    fn encode(&self, out: &mut Vec<u8>) {
        for slot in [self.possession(), self.mount()] {
            match slot {
                Some(id) => {
                    put_u8(out, 1);
                    put_str(out, id.as_str());
                }
                None => put_u8(out, 0),
            }
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::sim_id::SimId;
        let mut slots = [None, None];
        for slot in slots.iter_mut() {
            *slot = match r.u8()? {
                0 => None,
                1 => Some(SimId::from_snapshot(r.str()?.to_string())),
                _ => return None,
            };
        }
        let [possession, mount] = slots;
        Some(Self::from_parts(possession, mount))
    }
}

// ⛔ THE ORPHAN RULE MOVED THESE TWO HERE, 2026-08-26, and that is the compiler
// doing the adjudication rather than a judgement call. `safe_position`'s types
// left the actor monolith; the `impl SnapshotState` blocks that stayed behind
// stopped compiling the moment they did, which is exactly what this file's own
// header promises.
impl SnapshotState for crate::safe_position::PlayerSafetyState {
    fn encode(&self, out: &mut Vec<u8>) {
        put_vec2(out, self.last_safe_pos);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self::new(r.vec2()?))
    }
}

impl SnapshotState for crate::safe_position::RoomTransitionCooldown {
    fn encode(&self, out: &mut Vec<u8>) {
        for seat in 0..Self::SEATS {
            put_f32(out, self.remaining(seat));
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let mut cooldown = Self::default();
        for seat in 0..Self::SEATS {
            cooldown.hold(seat, r.f32()?);
        }
        Some(cooldown)
    }
}

impl SnapshotState for crate::frame_env::KeptDown {
    fn encode(&self, out: &mut Vec<u8>) { put_vec2(out, self.0); }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let down = r.vec2()?;
        down.is_finite().then_some(Self(down))
    }
}

impl SnapshotState for crate::frame_env::CarriedAcceleration {
    fn encode(&self, out: &mut Vec<u8>) { put_vec2(out, self.0); }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let acceleration = r.vec2()?;
        acceleration.is_finite().then_some(Self(acceleration))
    }
}
