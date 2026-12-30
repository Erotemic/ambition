//! Rollback wire-format implementations for combat-owned types.
//!
//! Encode/decode field order is schema. `snapshot_unit_enum!` codes are explicit so inserting a
//! variant does not renumber existing wire values.

use ambition_platformer2d_core::snapshot::{
    put_bool, put_f32, put_i32, put_str, put_u32, put_u64, put_u8, put_vec2, Reader, SnapshotCursor,
    SnapshotResolve, SnapshotState,
};
use ambition_platformer2d_core::{snapshot_pod, snapshot_unit_enum};

impl SnapshotState for crate::moveset::MoveOccurrence {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.0);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self(r.u32()?))
    }
}

impl SnapshotState for crate::moveset::AttackerMoveInstance {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.0);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self(r.u32()?))
    }
}

impl SnapshotState for crate::moveset::StrikeRank {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.window as u32);
        put_u32(out, self.volume as u32);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            window: r.u32()? as u16,
            volume: r.u32()? as u16,
        })
    }
}

impl SnapshotState for crate::targeting::MatchTeam {
    fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, self.as_str());
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::targeting::MatchTeam::new(r.str()?))
    }
}

impl SnapshotState for crate::components::RulesetOwnsDeath {
    fn encode(&self, _out: &mut Vec<u8>) {}
    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::components::RulesetOwnsDeath)
    }
}

// Presence is authoritative match state because elimination removes this marker.
impl SnapshotState for crate::components::ActiveCombatant {
    fn encode(&self, _out: &mut Vec<u8>) {}
    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::components::ActiveCombatant)
    }
}

// Death interlude state is authoritative simulation state and must rewind with the body.
impl SnapshotState for crate::death_rules::OutOfPlay {
    fn encode(&self, _out: &mut Vec<u8>) {}
    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::death_rules::OutOfPlay)
    }
}

impl SnapshotState for crate::death_rules::DeathInterlude {
    fn encode(&self, out: &mut Vec<u8>) {
        put_f32(out, self.remaining);
        // Pending consequence crosses a frame boundary and therefore belongs in rollback state.
        put_bool(out, self.consequence_pending);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::death_rules::DeathInterlude {
            remaining: r.f32()?,
            consequence_pending: r.bool()?,
        })
    }
}

// Stocks and elimination are authoritative match state and must rewind with fighters.
impl SnapshotState for crate::components::FighterStocks {
    fn encode(&self, out: &mut Vec<u8>) {
        put_u32(out, self.remaining);
        put_u32(out, self.started_with);
        put_f32(out, self.respawn_after);
        put_i32(out, self.respawn_damage);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let remaining = r.u32()?;
        let started_with = r.u32()?;
        let respawn_after = r.f32()?;
        let respawn_damage = r.i32()?;
        Some(crate::components::FighterStocks {
            remaining,
            started_with,
            respawn_after,
            respawn_damage,
        })
    }
}

impl SnapshotState for crate::stocks::FighterEliminated {
    fn encode(&self, _out: &mut Vec<u8>) {}
    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::stocks::FighterEliminated)
    }
}

impl SnapshotState for crate::stocks::PendingRespawn {
    // A BARE PRESENCE, and the clock it used to carry now rides
    // `DeathInterlude` beside it — which is registered too, so the pair still
    // restores "this fighter is coming back, and on this tick". Encoding a
    // second copy of the countdown here would be two rewindable answers to one
    // question, which is worse than none.
    fn encode(&self, _out: &mut Vec<u8>) {}
    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::stocks::PendingRespawn)
    }
}

impl SnapshotState for crate::stocks::KnockedOutOfTheWorld {
    fn encode(&self, _out: &mut Vec<u8>) {}
    fn decode(_r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::stocks::KnockedOutOfTheWorld)
    }
}

impl SnapshotState for crate::stocks::RespawnGrace {
    // The remaining beat is snapshot state for the same reason every other timer
    // is: a rewind that restored the protection but not its clock resimulates a
    // fighter that is safe for the wrong length of time.
    fn encode(&self, out: &mut Vec<u8>) {
        put_f32(out, self.remaining);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::stocks::RespawnGrace {
            remaining: r.f32()?,
        })
    }
}

impl SnapshotState for crate::components::BodyEnvelope {
    fn encode(&self, out: &mut Vec<u8>) {
        put_vec2(out, self.0);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::components::BodyEnvelope(r.vec2()?))
    }
}

/// `ActorTarget` is half derived, half state — see its definition-site snapshot story.
/// `entity` is rebuilt every tick by `select_actor_targets`; `pos` survives the frame
/// where no candidate exists, and a chasing brain aims at it. So `pos` rewinds and
/// `entity` does not.
/// The blob is `(move id, facing, t, the three contact facts)`; the `MoveSpec` comes back out of the
/// entity's own `ActorMoveset`, which a patched entity still carries.
///
/// What survives from that story is why the cache is safe to restore: a strike
/// volume's existence is DERIVED from `(t, window)`, and
/// `retire_orphaned_strike_volumes` re-checks that against the live world every
/// frame, so a restored slot naming a dead entity is dropped and respawned.
///
/// and `hit_targets` is in the CHECKSUM now. The restore always carried it;
/// the projection did not, so two peers could disagree about which target a
/// multi-tick strike had already hit and still agree on the hash — a divergence
/// that surfaces later as different damage and SFX. Sorted before hashing because
/// it is a SET: the same targets struck in either order are the same state, and
/// hashing the insertion order would report a false divergence.
///
/// A move id the moveset no longer knows resolves to `None`, and the component is left
/// off. That is a content change between snapshot and restore — impossible in a
/// rollback, and a loud, correct failure in a save file.
impl SnapshotResolve for crate::moveset::MovePlayback {
    fn encode_ref(&self, out: &mut Vec<u8>) {
        put_str(out, &self.spec.id);
        put_f32(out, self.facing);
        put_f32(out, self.t);
        put_bool(out, self.landed_hit);
        // ⛔ THE TWO RESOLVED FACTS ARE STATE TOO, and they arrive on a LATER
        // system than the overlap. Two peers whose in-flight move disagrees
        // about whether it connected or was blocked take different cancels out
        // of the same recovery — which is a divergence a restore that carried
        // only the overlap could not see.
        put_bool(out, self.connected_hit);
        put_bool(out, self.blocked_hit);
        // ⛔ WHICH USE THIS IS, and it is state: a self-cancel replaces a
        // playback with a fresh one of the SAME move, so two peers agreeing on
        // the id and the clock can still disagree about whether this is the
        // first jab or the second — which is a different move for staling, for
        // hit-once memory and for anything reading the instance.
        put_u32(out, self.instance);
        let mut targets: Vec<&str> = self.hit_targets.iter().map(String::as_str).collect();
        targets.sort_unstable();
        put_u32(out, targets.len() as u32);
        for target in targets {
            put_str(out, target);
        }
        // the AIM is state, so it is checksummed — added in the same change
        // that started carrying it. Two peers whose in-flight move disagrees
        // about the direction it will fire have diverged, and the shot it
        // produces later is the visible consequence. The POLICY is part of the
        // value: body-local and world `(1,0)` are different shots.
        match self.aim {
            Some(fire) => {
                put_bool(out, true);
                put_vec2(out, fire.dir);
                put_u32(out, fire.dir_policy as u32);
                match fire.at {
                    Some(at) => {
                        put_bool(out, true);
                        put_vec2(out, at);
                    }
                    None => put_bool(out, false),
                }
            }
            None => put_bool(out, false),
        }
        // AND THE AIM LATCH IS STATE. It is what the move will fire, teleport or
        // shoot, IN: two peers whose in-flight recovery disagrees about the
        // direction the player asked for send the same fighter to two different
        // places on the stage. The value is body-LOCAL, which is the frame the
        // technique resolves it in.
        match self.aimed_stick {
            Some(dir) => {
                put_bool(out, true);
                put_vec2(out, dir);
            }
            None => put_bool(out, false),
        }
        // The recent sticks decide the next aim.
        for stick in self.recent_sticks {
            put_vec2(out, stick);
        }
        match self.held_aim {
            Some(aim) => {
                put_bool(out, true);
                put_vec2(out, aim.point);
                put_vec2(out, aim.arrival);
            }
            None => put_bool(out, false),
        }
        // THE CHARGE IS STATE. Two peers whose held smash disagrees about how
        // long it has been held will land different damage and different
        // knockback from the same move, so the hold and the frozen release
        // fraction are both hashed. The POLICY rides along because it is
        // resolved once at the move's start and then frozen — a peer that
        // reconstructed it from a differently-authored spec would agree about
        // the elapsed hold and disagree about what it bought.
        // A LOOPED move's lap count is state: a rewind that restored the clock
        // without it would resimulate a flurry with a fresh maximum, so one
        // peer's rapid jab ends and the other's does not.
        // THE FLOW CURSOR IS STATE, on v145's reasoning one rung up: two peers
        // agreeing on the move id and its clock can still disagree about which
        // BRANCH the move took, and then resimulate different moves under one
        // name. ⛔ Encoded for DETECTION, not for restoration — the component is
        // a clone snapshot, so the cursor comes back on its own; what this buys
        // is that a divergence on it is noticed at the checksum instead of when
        // the world shows it.
        put_u32(out, self.flow_node as u32);
        put_f32(out, self.flow_wait_s);
        put_u32(out, u32::from(self.beats_played) << 16 | u32::from(self.beats_judged));
        put_f32(out, self.looped_s);
        match self.charge {
            Some(charge) => {
                put_bool(out, true);
                put_f32(out, charge.policy.hold_at_s);
                put_f32(out, charge.policy.max_hold_s);
                // ⛔ THE POLICY'S BOOLEANS TOO, and they were missing. The
                // paragraph above says the policy rides along because a peer
                // that reconstructed it would *"agree about the elapsed hold
                // and disagree about what it bought"* — and what a hold buys
                // is decided as much by `stores` (does reaching maximum fire?)
                // and `roots` (may this body steer while it holds?) as by the
                // two numbers that were here.
                put_bool(out, charge.policy.stores);
                put_bool(out, charge.policy.roots);
                // ...and WHAT KEEPS THE FREEZE. Two peers agreeing on the
                // elapsed hold and disagreeing about whether the button still
                // matters resume the move on different ticks.
                put_u8(
                    out,
                    match charge.policy.sustain {
                        ambition_entity_catalog::ChargeSustain::WhileHeld => 0,
                        ambition_entity_catalog::ChargeSustain::UntilPressedAgain => 1,
                    },
                );
                put_f32(out, charge.held_s);
                match charge.released_fraction {
                    Some(f) => {
                        put_bool(out, true);
                        put_f32(out, f);
                    }
                    None => put_bool(out, false),
                }
            }
            None => put_bool(out, false),
        }
        // ⛔ THE SWING'S DIRECTION IS STATE, and this is now its only hash. It
        // was checksummed inside `BodyMelee::swing`'s spec until that copy was
        // deleted; the anim picker, the HUD and the brain read it through the
        // derived swing view, so two peers disagreeing about it have diverged.
        put_attack_intent(out, self.attack_intent);
        // The ranged source this use was admitted with (ACT1) is state: two
        // peers whose in-flight move would fire different weapons have
        // diverged. Its identity is the numbers the shot is built from.
        match &self.ranged_source {
            Some(source) => {
                put_bool(out, true);
                put_i32(out, source.damage);
                put_f32(out, source.speed);
                put_f32(out, source.refire_s);
            }
            None => put_bool(out, false),
        }
        // What already went off (a peer that fired an event does not fire it
        // again), the stance the use began in, and the shots the stick steers.
        put_bool(out, self.started_grounded);
        let (fired, guided) = self.timed_state();
        put_u32(out, fired.len() as u32);
        for fired in fired {
            put_bool(out, *fired);
        }
        put_u32(out, guided.len() as u32);
        for (index, shot) in guided {
            put_u32(out, *index as u32);
            for value in [shot.speed, shot.offset.0, shot.offset.1, shot.radius, shot.lifetime_s, shot.turn_rate_rad_s] {
                put_f32(out, value);
            }
        }
    }
}

#[cfg(test)]
mod grudge_checksum_tests {
    use super::*;

    /// That a body holds a grudge is a fact peers share; which entity it is
    /// against is not.
    #[test]
    fn a_grudge_against_a_body_is_in_the_checksum_and_its_entity_is_not() {
        use crate::components::{ActorAggression, Grudge};
        let bytes = |grudge| {
            let mut out = Vec::new();
            ActorAggression { grudge, ..Default::default() }.encode_cursor(&mut out);
            out
        };
        let body = |raw| Some(Grudge::Body(bevy::prelude::Entity::from_raw_u32(raw).unwrap()));
        assert_ne!(bytes(None), bytes(body(1)));
        assert_eq!(bytes(body(1)), bytes(body(2)));
    }
}

snapshot_pod!(crate::components::BodyMelee {
    cooldown: f32,
});

snapshot_pod!(crate::components::RangedRefire {
    remaining: f32,
    armed: f32,
});

snapshot_unit_enum!(crate::components::ActorDisposition {
    Peaceful = 0,
    Hostile = 1,
});

/// Mutable aggression policy and provocation count. `target` and a BODY
/// `grudge` are entity-handle caches/relationships: target selection republishes
/// `target`, while content-staged batch reconstruction restores authored grudges.
/// Encoding allocator-local `Entity` values would violate the stable-id contract.
impl SnapshotCursor for crate::components::ActorAggression {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        use crate::components::AggressionMode;
        match self.mode {
            AggressionMode::Passive => put_u8(out, 0),
            AggressionMode::RetaliatesWhenHit { strike_threshold } => {
                put_u8(out, 1);
                put_u8(out, strike_threshold);
            }
            AggressionMode::Hostile => put_u8(out, 2),
        }
        put_i32(out, self.strikes);
        // A FACTION grudge names no entity, so unlike a body grudge it is
        // stable state and is encoded.
        use crate::components::Grudge;
        use ambition_characters::actor::ActorFaction;
        match self.grudge {
            None => put_u8(out, 0),
            // The body is an entity handle, which peers do not share. That it
            // holds a grudge at all is a fact they do.
            Some(Grudge::Body(_)) => put_u8(out, 6),
            Some(Grudge::Faction(faction)) => put_u8(
                out,
                match faction {
                    ActorFaction::Player => 1,
                    ActorFaction::Enemy => 2,
                    ActorFaction::Npc => 3,
                    ActorFaction::Boss => 4,
                    ActorFaction::Neutral => 5,
                },
            ),
        }
    }
}

impl SnapshotCursor for crate::components::ActorTarget {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        put_vec2(out, self.pos);
    }
}

snapshot_unit_enum!(crate::components::BossPhase {
    Active = 0,
    Defeated = 1,
});

fn put_attack_intent(out: &mut Vec<u8>, intent: crate::AttackIntent) {
    use crate::AttackIntent;
    put_u8(
        out,
        match intent {
            AttackIntent::Neutral => 0,
            AttackIntent::Forward => 1,
            AttackIntent::Back => 2,
            AttackIntent::Up => 3,
            AttackIntent::Down => 4,
            AttackIntent::DashForward => 5,
            AttackIntent::AirForward => 6,
            AttackIntent::AirBack => 7,
            AttackIntent::AirUp => 8,
            AttackIntent::AirDown => 9,
            AttackIntent::WallOut => 10,
        },
    );
}


/// The stale ring, by hand, because `snapshot_pod!` cannot spell an array.
///
/// That macro maps a field to a READER METHOD, and there is none for `[u32; 9]`.
/// Written out rather than flattened into nine named fields so the ring stays a
/// ring — and the explicit `[0u32; 9]` on the decode side is what the codec-shape
/// checker reads as the width.
impl SnapshotState for crate::stale::BodyStaleMoves {
    fn encode(&self, out: &mut Vec<u8>) {
        for slot in self.recent {
            put_u32(out, slot);
        }
        put_u8(out, self.next);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let mut recent = [0u32; 9];
        for slot in recent.iter_mut() {
            *slot = r.u32()?;
        }
        Some(Self {
            recent,
            next: r.u8()?,
        })
    }
}

impl SnapshotState for crate::allegiance::AttackAllegiance {
    fn encode(&self, out: &mut Vec<u8>) {
        self.faction.encode(out);
        put_bool(out, self.driver.is_some());
        if let Some(driver) = self.driver { put_u8(out, driver.0.0); }
        match &self.team {
            None => put_bool(out, false),
            Some(team) => {
                put_bool(out, true);
                put_str(out, team.as_str());
            }
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let faction = ambition_characters::actor::ActorFaction::decode(r)?;
        let driver = if r.bool()? {
            Some(ambition_characters::control::DrivingParticipant(
                ambition_characters::control::PlayerSlot(r.u8()?),
            ))
        } else { None };
        let team = if r.bool()? {
            Some(crate::targeting::MatchTeam::new(r.str()?))
        } else {
            None
        };
        Some(Self { faction, driver, team })
    }
}

impl SnapshotState for crate::strike::FixedStrikeFeaturePulse {
    fn encode(&self, out: &mut Vec<u8>) {
        put_bool(out, self.emitted);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self { emitted: r.bool()? })
    }
}

snapshot_unit_enum!(crate::events::HitSource {
    Melee = 0, Projectile = 1, Pogo = 2, Hazard = 3, Contact = 4, LeftTheWorld = 10, Drowned = 11,
});

/// The driver's policy, through its profile's codec (HP2).
impl SnapshotState for crate::actor_tuning::ActorPolicy {
    fn encode(&self, out: &mut Vec<u8>) {
        self.0.encode(out);
    }
    fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
        Some(Self(SnapshotState::decode(reader)?))
    }
}

/// An entity reference by its bits. A snapshot never stores this row through
/// it; a portable continuation (`record_portable_row`) does, after it has
/// replaced each reference with a placeholder it resolves on import.
fn put_entity(out: &mut Vec<u8>, entity: bevy::prelude::Entity) {
    put_u64(out, entity.to_bits());
}

fn read_entity(reader: &mut Reader<'_>) -> Option<bevy::prelude::Entity> {
    bevy::prelude::Entity::try_from_bits(reader.u64()?)
}

/// Whole, so a hosted guest's continuation carries a provocation's grudge
/// (HP2). The references are entities, written as their bits.
impl SnapshotState for crate::components::ActorAggression {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::components::{AggressionMode, Grudge};
        let Self { mode, target, strikes, grudge } = self;
        match mode {
            AggressionMode::Passive => put_u8(out, 0),
            AggressionMode::RetaliatesWhenHit { strike_threshold } => {
                put_u8(out, 1);
                put_u8(out, *strike_threshold);
            }
            AggressionMode::Hostile => put_u8(out, 2),
        }
        put_bool(out, target.is_some());
        if let Some(target) = target {
            put_entity(out, *target);
        }
        put_i32(out, *strikes);
        match grudge {
            None => put_u8(out, 0),
            Some(Grudge::Body(body)) => {
                put_u8(out, 1);
                put_entity(out, *body);
            }
            Some(Grudge::Faction(faction)) => {
                put_u8(out, 2);
                faction.encode(out);
            }
        }
    }
    fn decode(reader: &mut ambition_platformer2d_core::snapshot::Reader<'_>) -> Option<Self> {
        use crate::components::{AggressionMode, Grudge};
        let mode = match reader.u8()? {
            0 => AggressionMode::Passive,
            1 => AggressionMode::RetaliatesWhenHit { strike_threshold: reader.u8()? },
            2 => AggressionMode::Hostile,
            _ => return None,
        };
        let target = if reader.bool()? { Some(read_entity(reader)?) } else { None };
        let strikes = reader.i32()?;
        let grudge = match reader.u8()? {
            0 => None,
            1 => Some(Grudge::Body(read_entity(reader)?)),
            2 => Some(Grudge::Faction(SnapshotState::decode(reader)?)),
            _ => return None,
        };
        Some(Self { mode, target, strikes, grudge })
    }
}
