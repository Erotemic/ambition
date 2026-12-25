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
    put_bool, put_f32, put_i32, put_opt_str, put_str, put_u32, put_u64, put_u8, put_vec2, Reader,
    SnapshotCursor, SnapshotState,
};
use ambition_platformer2d_core::{self as ae, snapshot_pod, snapshot_unit_enum};

snapshot_unit_enum!(crate::actor::ai::CharacterAiMode {
    Idle = 0,
    Patrol = 1,
    Chase = 2,
    Telegraph = 3,
    Attack = 4,
    Recover = 5,
    Stunned = 6,
    Dead = 7,
});

// The platform-fighter half of a capture. Split off
// `ambition_combat:capture:CapturedBy`: the relation is generic
// and these four are the ruleset's, so they rewind under this crate's ownership
// rather than widening a row somebody else owns.
snapshot_pod!(crate::smash_hold_state::SmashHoldState {
    reel_delta: vec2,
    reel_grip: vec2,
    pummels_landed: u8,
    held_for: f32,
    mash_credit: f32,
    escape_seconds: f32,
    // The throw edge is an INPUT LATCH and it must rewind: a rollback past the
    // frame the captor centred the stick has to un-arm it, or a replay throws
    // where the live session pummelled.
    throw_armed: bool,
    // The cargo carry. Decided once and constant after, which is exactly why it
    // has to rewind: a restore without it gives the resimulated captor a hold
    // they can no longer walk with.
    carrying: bool,
    roll_degrees: f32,
});

snapshot_pod!(crate::actor::body::BodyCombat {
    hit_flash: f32,
    // Gameplay: bark dedup and chatter suppression read it, so a rewind that
    // lost it would let a resimulated hit bark where the original did not.
    struck_recently: f32,
    // A count, so a resimulated second hit restarts its recoil picture where
    // the original did.
    struck_occurrence: u32,
    hitstop_timer: f32,
    asdi_owed: bool,
    hitlag_sdi_scale: state,
    landing_lag_timer: f32,
    damage_invuln_timer: f32,
    damage_invuln_use: u64,
    hitstun_timer: f32,
    recoil_lock_timer: f32,
    // A lock like the one above: two peers that disagree about how long a
    // trumped fighter cannot act resimulate different matches.
    ledge_trump_lock_timer: f32,
    // ASLEEP. A control status a move applied, and rollback state for the same
    // reason every lock beside it is: two peers disagreeing about how long a
    // fighter stays helpless resimulate different matches from that moment.
    sleep_timer: f32,
    // PARALYZED. A lock like the sleep, and it freezes the body's step: two
    // peers that disagree about it disagree about where the body is.
    paralysis_timer: f32,
    // BURIED. The same: a lock that freezes the body's step.
    bury_timer: f32,
    // FROZEN. A lock like the others; the block's travel is its own physics.
    freeze_timer: f32,
    // CRUMPLING, and the collapse it owes: a peer that lost the latch would
    // leave a body standing that the other put prone.
    crumple_timer: f32,
    crumple_collapse_owed: bool,
    // SLOWED. A status like the sleep above it: two peers that disagree about
    // how long a body wades through honey resimulate different matches.
    slow_timer: f32,
    slow_scale: f32,
    // DERIVED and still encoded: it is republished from the live move every
    // tick, so a restore converges — but the tick a rewind lands ON reads it
    // before the projection runs again, and a peer that decided a launch from a
    // stale armor bit has already diverged.
    //
    // ⭐ `state` RATHER THAN A PRIMITIVE ACCESSOR: this is an `ArmorPolicy`
    // enum now, not a bool, because a threshold has a NUMBER in it and a peer
    // that restored the kind without the number would disagree about which hits
    // break through — the same divergence the paragraph above is about, one
    // field deeper. `Reader::state` decodes any nested `SnapshotState` by
    // inference, so this field costs one word here instead of a hand-rolled
    // codec for the whole component.
    armor: state,
    // A picture fact, encoded so a replay and a rewind draw the recoil the
    // live session drew.
    struck_height: f32,
    training_dummy: bool,
});

// Actor-side mutable state. An attack cooldown that survives a rollback is an
// attack the enemy did not pay for.
// ⛔⛔ **THE VARIANT CODES ARE AUTHORED AND THE PAYLOAD RIDES BEHIND THE TAG.**
// Hand-written rather than a macro because no macro here encodes a payload enum,
// and the shape matters: one byte names the variant, then the variant's own
// number if it has one. A code inserted in the middle would silently renumber
// everything after it and a snapshot decoded across that change would be WRONG
// rather than absent — which is the same reason `snapshot_unit_enum!` authors
// its codes.
//
// ⚠ AND A TRAILING PAYLOAD IS NOT OPTIONAL FOR `None`/`Super`. Every variant
// writes the SAME number of bytes for its own code path, and the decoder reads
// exactly what that code wrote — a variable-length record is fine, a
// variable-length record whose length the reader has to GUESS is not.
impl ambition_platformer2d_core::snapshot::SnapshotState for crate::actor::ArmorPolicy {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::actor::ArmorPolicy as P;
        use ambition_platformer2d_core::snapshot::{put_i32, put_u8};
        match self {
            P::None => put_u8(out, 0),
            P::Super => put_u8(out, 1),
            P::Damage { breaks_at } => {
                put_u8(out, 2);
                put_i32(out, *breaks_at);
            }
        }
    }

    fn decode(
        r: &mut ambition_platformer2d_core::snapshot::Reader<'_>,
    ) -> Option<Self> {
        use crate::actor::ArmorPolicy as P;
        match r.u8()? {
            0 => Some(P::None),
            1 => Some(P::Super),
            2 => Some(P::Damage { breaks_at: r.i32()? }),
            // ⭐ CODE 3 IS RESERVED for the knockback threshold that
            // `ArmorPolicy` explains it does not have yet — so adding it later
            // cannot renumber anything already written to a snapshot.
            // ⛔ NOT a default: an unknown code is a snapshot this build cannot
            // read, and guessing `None` would silently un-armor a fighter.
            _ => None,
        }
    }
}

impl ambition_platformer2d_core::snapshot::PasteEncode for crate::actor::ArmorPolicy {
    fn put(self, out: &mut Vec<u8>) {
        ambition_platformer2d_core::snapshot::SnapshotState::encode(&self, out);
    }
}

snapshot_unit_enum!(crate::actor::DeathPolicy {
    HpDepleted = 0,
    Unbounded = 1,
});

/// This encoding still carried only the pool, and `decode` rebuilt the component with
/// `BodyHealth::new` — which resets the meter to 0 and the policy to `HpDepleted`.
///
/// `CanonicalCodecStrategy` uses this encoding for the STORED GGRS value, so it
/// was not a checksum omission: a fighter at 188% under `Unbounded` came back
/// from any rewind at 0% under `HpDepleted`. Knockback scales off the meter, so
/// its launch distance silently reset; and under the restored policy later damage
/// began draining the pool, so it could die by HP in a ruleset whose whole design
/// is that only the world kills. The checksum could not see any of it, because it
/// was computed over the same incomplete representation.
///
/// The policy rides as a coded unit enum rather than a bool, so a third variant
/// is a new code rather than a re-interpretation of an old byte.
impl SnapshotState for crate::actor::BodyHealth {
    fn encode(&self, out: &mut Vec<u8>) {
        put_i32(out, self.health.current);
        put_i32(out, self.health.max);
        put_u32(out, self.health.invulnerable.bits());
        put_i32(out, self.damage_taken());
        self.policy().encode(out);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let health = crate::actor::Health {
            current: r.i32()?,
            max: r.i32()?,
            invulnerable: crate::actor::Invulnerability::from_bits(r.u32()?),
        };
        let damage_taken = r.i32()?;
        let policy = crate::actor::DeathPolicy::decode(r)?;
        Some(crate::actor::BodyHealth::restored(
            health,
            damage_taken,
            policy,
        ))
    }
}

/// The canonical playable-persona identity: WHICH catalog character a body
/// wears. A length-delimited string id — the choice, not the content: the
/// catalog it names is authored data that survives the rewind. Registered as a
/// full component (not a resolve) because the id IS the value; the entity's
/// gameplay/presentation are re-derived from the restored identity (and, for an
/// id the catalog does not know, the restored `BodyAbilities`) the following
/// tick.
impl SnapshotState for crate::actor::CharacterForm {
    fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, self.id());
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::actor::CharacterForm::new(r.str()?))
    }
}

snapshot_unit_enum!(crate::actor::ActorFaction {
    Player = 0,
    Enemy = 1,
    Npc = 2,
    Boss = 3,
    Neutral = 4,
});

/// `Strike(key)` / `Special(key)` — a keyed reference by construction, because "a new
/// geometry strike is a new key + authored rects, with NO edit to this enum".
impl SnapshotState for crate::brain::boss_pattern::BossAttackProfile {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::brain::boss_pattern::BossAttackProfile as P;
        match self {
            P::Strike(key) => {
                put_u8(out, 0);
                put_str(out, key);
            }
            P::Special(key) => {
                put_u8(out, 1);
                put_str(out, key);
            }
        }
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::brain::boss_pattern::BossAttackProfile as P;
        match r.u8()? {
            0 => Some(P::Strike(r.str()?.to_string())),
            1 => Some(P::Special(r.str()?.to_string())),
            _ => None,
        }
    }
}

impl SnapshotState for crate::brain::boss_pattern::BossAttackState {
    fn encode(&self, out: &mut Vec<u8>) {
        put_opt_profile(out, &self.telegraph_profile);
        put_f32(out, self.telegraph_remaining);
        put_f32(out, self.telegraph_elapsed);
        put_opt_profile(out, &self.active_profile);
        put_f32(out, self.active_remaining);
        put_f32(out, self.active_elapsed);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::brain::boss_pattern::BossAttackState;
        let telegraph_profile = read_opt_profile(r)?;
        let telegraph_remaining = r.f32()?;
        let telegraph_elapsed = r.f32()?;
        Some(BossAttackState {
            telegraph_profile,
            telegraph_remaining,
            telegraph_elapsed,
            active_profile: read_opt_profile(r)?,
            active_remaining: r.f32()?,
            active_elapsed: r.f32()?,
        })
    }
}

impl SnapshotState for crate::brain::boss_pattern::BossAttackIntent {
    fn encode(&self, out: &mut Vec<u8>) {
        put_opt_profile(out, &self.telegraph_profile);
        put_opt_profile(out, &self.active_profile);
        // The beat's lengths are state: they choose which move the trigger
        // starts.
        put_f32(out, self.telegraph_s);
        put_f32(out, self.strike_s);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::brain::boss_pattern::BossAttackIntent {
            telegraph_profile: read_opt_profile(r)?,
            active_profile: read_opt_profile(r)?,
            telegraph_s: r.f32()?,
            strike_s: r.f32()?,
        })
    }
}

snapshot_unit_enum!(crate::brain::boss_pattern::BossEncounterPhase {
    Dormant = 0,
    Intro = 1,
    Phase1 = 2,
    Transition = 3,
    Phase2 = 4,
    Stagger = 5,
    Enrage = 6,
    Death = 7,
});

/// Not a unit enum — `Approach` and `Retreat` carry their own clocks, and a boss
/// that rewinds into `Retreat` must rewind to the same retreat POSITION. Explicit
/// discriminants for the same reason as `snapshot_unit_enum!`.
impl SnapshotState for crate::brain::boss_pattern::BossMacroState {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::brain::boss_pattern::BossMacroState as M;
        match self {
            M::Engage => put_u8(out, 0),
            M::Approach { remaining_s } => {
                put_u8(out, 1);
                put_f32(out, *remaining_s);
            }
            M::Retreat {
                remaining_s,
                retreat_pos,
            } => {
                put_u8(out, 2);
                put_f32(out, *remaining_s);
                put_vec2(out, *retreat_pos);
            }
        }
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::brain::boss_pattern::BossMacroState as M;
        match r.u8()? {
            0 => Some(M::Engage),
            1 => Some(M::Approach {
                remaining_s: r.f32()?,
            }),
            2 => Some(M::Retreat {
                remaining_s: r.f32()?,
                retreat_pos: r.vec2()?,
            }),
            _ => None,
        }
    }
}

/// One step of the boss's current timeline. A selection stays in this timeline
/// until the cursor reaches it. Save the table and each chosen branch.
impl SnapshotState for crate::brain::boss_pattern::BossPatternStep {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::brain::boss_pattern::{BossPatternStep as S, SituationBucket as B};
        match self {
            S::Telegraph {
                profile,
                duration,
                telegraph,
            } => {
                put_u8(out, 0);
                profile.encode(out);
                put_f32(out, *duration);
                match telegraph {
                    None => put_bool(out, false),
                    Some(spec) => {
                        put_bool(out, true);
                        put_opt_str(out, spec.pose.as_deref());
                        put_opt_str(out, spec.cue.as_deref());
                        put_opt_str(out, spec.vfx.as_deref());
                    }
                }
            }
            S::Strike { profile, duration } => {
                put_u8(out, 1);
                profile.encode(out);
                put_f32(out, *duration);
            }
            S::Rest { duration } => {
                put_u8(out, 2);
                put_f32(out, *duration);
            }
            S::Stance { id } => {
                put_u8(out, 3);
                put_str(out, id);
            }
            S::Select { table } => {
                put_u8(out, 4);
                put_u32(out, table.len() as u32);
                for arm in table {
                    put_f32(out, arm.weight);
                    match arm.when {
                        None => put_u8(out, 0),
                        Some(B::PlayerNear) => put_u8(out, 1),
                        Some(B::PlayerFar) => put_u8(out, 2),
                        Some(B::PlayerAbove) => put_u8(out, 3),
                        Some(B::PlayerBehind) => put_u8(out, 4),
                        Some(B::HpBelow(fraction)) => {
                            put_u8(out, 5);
                            put_f32(out, fraction);
                        }
                    }
                    put_timeline(out, &arm.steps);
                }
            }
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::brain::boss_pattern::{BossAttackProfile, BossPatternStep as S, SituationBucket as B, TelegraphSpec, WeightedArm};
        match r.u8()? {
            0 => {
                let profile = BossAttackProfile::decode(r)?;
                let duration = r.f32()?;
                let telegraph = if r.bool()? {
                    Some(TelegraphSpec {
                        pose: r.opt_str()?.map(str::to_string),
                        cue: r.opt_str()?.map(str::to_string),
                        vfx: r.opt_str()?.map(str::to_string),
                    })
                } else {
                    None
                };
                Some(S::Telegraph {
                    profile,
                    duration,
                    telegraph,
                })
            }
            1 => Some(S::Strike {
                profile: BossAttackProfile::decode(r)?,
                duration: r.f32()?,
            }),
            2 => Some(S::Rest { duration: r.f32()? }),
            3 => Some(S::Stance {
                id: r.str()?.to_string(),
            }),
            4 => {
                let mut table = Vec::new();
                for _ in 0..r.u32()? {
                    let weight = r.f32()?;
                    let when = match r.u8()? {
                        0 => None,
                        1 => Some(B::PlayerNear),
                        2 => Some(B::PlayerFar),
                        3 => Some(B::PlayerAbove),
                        4 => Some(B::PlayerBehind),
                        5 => Some(B::HpBelow(r.f32()?)),
                        _ => return None,
                    };
                    let mut steps = Vec::new();
                    for _ in 0..r.u32()? {
                        steps.push(S::decode(r)?);
                    }
                    table.push(WeightedArm { weight, when, steps });
                }
                Some(S::Select { table })
            }
            _ => None,
        }
    }
}

#[test]
fn an_unreached_boss_selection_survives_the_snapshot() {
    use crate::brain::boss_pattern::{BossAttackProfile, BossPatternStep, SituationBucket, WeightedArm};
    use ambition_platformer2d_core::snapshot::{decode_state, encode_state};

    let step = BossPatternStep::Select { table: vec![
        WeightedArm { weight: 1.5, when: Some(SituationBucket::HpBelow(0.55)), steps: vec![
            BossPatternStep::Strike { profile: BossAttackProfile::Special("apple_rain".into()), duration: 2.5 },
        ] },
        WeightedArm { weight: 1.0, when: None, steps: vec![BossPatternStep::Rest { duration: 0.5 }] },
    ] };
    assert_eq!(decode_state::<BossPatternStep>(&encode_state(&step)), Some(step));
}

impl SnapshotCursor for crate::brain::boss_pattern::BossPatternState {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        match &self.last_phase {
            None => put_bool(out, false),
            Some(phase) => {
                put_bool(out, true);
                phase.encode(out);
            }
        }
        put_u32(out, self.step_index as u32);
        put_f32(out, self.step_elapsed);
        put_f32(out, self.movement_timer);
        put_f32(out, self.pattern_timer);
        put_f32(out, self.cycle_rest_remaining);
        self.macro_state.encode(out);
        put_f32(out, self.engage_timer);
        put_u64(out, self.rng_seed);
        put_timeline(out, &self.timeline);
        put_opt_str(out, self.stance.as_deref());
        put_u32(out, self.stance_stack.len() as u32);
        for ret in &self.stance_stack {
            put_timeline(out, &ret.timeline);
            put_opt_str(out, ret.stance.as_deref());
            put_u32(out, ret.step_index as u32);
            put_f32(out, ret.step_elapsed);
        }
        put_u32(out, self.interrupt_cooldowns.len() as u32);
        for value in &self.interrupt_cooldowns {
            put_f32(out, *value);
        }
        put_u32(out, self.interrupt_timers.len() as u32);
        for value in &self.interrupt_timers {
            put_f32(out, *value);
        }
        match self.last_hp {
            None => put_bool(out, false),
            Some(hp) => {
                put_bool(out, true);
                put_i32(out, hp);
            }
        }
    }
}

/// Rewind the mutable cursor of state-machine brains while leaving authored tuning in place.
/// Each template that keeps state has an arm: its clocks and its history
/// decide what the body does next.
impl SnapshotCursor for crate::brain::Brain {
    fn encode_cursor(&self, out: &mut Vec<u8>) {
        use crate::brain::{Brain, StateMachineCfg};
        match self {
            Brain::StateMachine(StateMachineCfg::BossPattern { state, .. }) => {
                put_u8(out, 1);
                state.encode_cursor(out);
            }
            Brain::StateMachine(StateMachineCfg::Smash { state, .. }) => {
                put_u8(out, 2);
                put_smash_state(out, state);
            }
            // FB4b. EVERY field of `FighterState` gates what the brain does next,
            // so every field is projected — the derive-memo rule applied in
            // advance. The two that would be easiest to leave out are the two
            // that matter most: `noise` decides press timing (the same fighter
            // would throw a different jab on a replay) and `apm` decides whether
            // a press happens at all.
            //
            // The perception buffer is deliberately NOT projected. It is a
            // window over views the world already owns and rewinds, and encoding
            // it would put every observed actor's full state into the checksum
            // of every fighter that can see them — quadratic, and a duplicate of
            // truth the population sweep already covers. The requested
            // delay and the number of retained views select the sighting.
            Brain::StateMachine(StateMachineCfg::Fighter { state, .. }) => {
                put_u8(out, 3);
                put_u32(out, state.ticks_until_decision);
                put_u32(out, state.perception.age_ticks() as u32);
                put_u32(out, state.perception.buffered() as u32);
                put_u32(out, state.apm.presses);
                put_u32(out, state.apm.elapsed_ticks);
                match &state.pending_press {
                    None => put_bool(out, false),
                    Some(pending) => {
                        put_bool(out, true);
                        put_u32(out, pending.ticks);
                        put_u32(out, pending.hold_ticks);
                        put_u32(out, pending.move_ticks);
                        put_attack_binding(out, pending.binding);
                        put_str(out, &pending.move_id);
                    }
                }
                put_u64(out, state.noise);
                match &state.last_foe {
                    None => put_bool(out, false),
                    Some(foe) => {
                        put_bool(out, true);
                        put_bool(out, foe.attacking);
                        put_bool(out, foe.on_ground);
                        put_bool(out, foe.shielding);
                        put_f32(out, foe.closing);
                    }
                }
                // The habit model is a read of the opponent that survives across
                // decisions, so a rewind that restored a fighter with somebody
                // else's reads would play differently. Rows in a stable order —
                // `rows()` is over a BTreeMap, not a hash map.
                let rows: Vec<_> = state.habits.rows().collect();
                put_u32(out, rows.len() as u32);
                for ((situation, choice), weight) in rows {
                    put_u8(out, situation as u8);
                    put_u8(out, choice as u8);
                    put_f32(out, weight);
                }
                // The HELD intent, by the fields the emission actually uses.
                // `ActorControlFrame` is not `SnapshotState` — it is a per-tick
                // command, not stored state — and projecting the whole struct
                // here would freeze a wire format over a type that exists to
                // change.
                put_f32(out, state.held.locomotion.x);
                put_f32(out, state.held.locomotion.y);
                put_f32(out, state.held.facing);
                put_bool(out, state.held.jump_held);
                put_bool(out, state.held.shield_held);
                put_bool(out, state.held.melee_held);
                // The charge in flight. `melee_held` above is DERIVED from it,
                // so projecting only the button would let two brains agree on
                // this tick's press and disagree about how much longer the smash
                // is being paid for.
                put_u32(out, state.charge_hold_ticks);
                // ...and WHICH button it is holding, because the two sustains
                // are derived from the pair. Projecting only the counter would
                // let a rewound brain hold the wrong button for the right
                // number of ticks.
                put_u8(
                    out,
                    match state.charge_hold_gesture {
                        ambition_entity_catalog::ChargeGesture::Smash => 0,
                        ambition_entity_catalog::ChargeGesture::Special => 1,
                    },
                );
                // Its memory of its own last attack, and the binding it
                // declines: both decide what it presses next.
                match &state.own_attack {
                    None => put_bool(out, false),
                    Some(own) => {
                        put_bool(out, true);
                        put_attack_binding(out, own.binding);
                        put_str(out, &own.move_id);
                        put_u32(out, own.watch_ticks);
                        put_u32(out, own.refuse_ticks);
                        for instance in [own.before, own.instance] {
                            match instance {
                                None => put_bool(out, false),
                                Some(instance) => {
                                    put_bool(out, true);
                                    put_u32(out, instance);
                                }
                            }
                        }
                        put_bool(out, own.landed);
                    }
                }
                match &state.refused {
                    None => put_bool(out, false),
                    Some(refused) => {
                        put_bool(out, true);
                        put_attack_binding(out, refused.binding);
                        put_str(out, &refused.move_id);
                        put_u32(out, refused.ticks);
                    }
                }
                match state.sustained_recovery {
                    None => put_u8(out, 0),
                    Some(progress) => {
                        let (phase, instance, floor) = progress.wire();
                        put_u8(out, phase);
                        put_u32(out, instance);
                        put_bool(out, floor.is_some());
                        if let Some(floor) = floor {
                            put_vec2(out, floor.min);
                            put_vec2(out, floor.max);
                        }
                    }
                }
                match &state.intent {
                    None => put_bool(out, false),
                    Some(intent) => {
                        put_bool(out, true);
                        put_u8(out, intent.kind.code());
                        put_str(out, &intent.target);
                        put_u32(out, intent.ticks_left);
                    }
                }
                // Whether it has noticed its foe, and the beat it stands for.
                put_bool(out, state.noticed);
                put_f32(out, state.noticing);
                put_bool(out, state.idle_health.is_some());
                put_f32(out, state.idle_health.unwrap_or(0.0));
            }
            // Every field of `RoamState` decides what the body does next: the
            // place it goes to, the leg it is on, and when its rest ends.
            Brain::StateMachine(StateMachineCfg::Roam { state, .. }) => {
                put_u8(out, 4);
                put_nav_follower(out, &state.nav);
                put_f32(out, state.clock);
                put_f32(out, state.until);
                put_f32(out, state.look_again_at);
                put_u32(out, state.picks);
                put_u8(out, match state.task {
                    None => 0,
                    Some(ae::navigation::NavigationTask::Fetch) => 1,
                    Some(ae::navigation::NavigationTask::Visit) => 2,
                });
            }
            // A brute's hit and run decides where it goes next.
            Brain::StateMachine(StateMachineCfg::MeleeBrute { state, .. }) => {
                put_u8(out, 6);
                put_bool(out, state.was_swinging);
                put_f32(out, state.backing_off);
                // The route of a brute that navigates, as Roam's; and its
                // tactics (`MeleeTactics`): the hit it flinches from, its
                // footsies.
                put_nav_follower(out, &state.nav);
                put_f32(out, state.last_health);
                put_bool(out, state.closing);
                put_f32(out, state.holding);
                put_u32(out, state.swings);
                // Its answer to a deflect of its guard.
                put_u32(out, state.deflects_seen);
                put_bool(out, state.answer_in.is_some());
                put_f32(out, state.answer_in.unwrap_or(0.0));
                // Its first sight of its foe, and the beat it stands for.
                put_bool(out, state.noticed);
                put_f32(out, state.noticing);
            }
            Brain::StateMachine(StateMachineCfg::Skirmisher { state, .. }) => {
                use crate::brain::state_machine::RangedVolleyPhase as P;
                put_u8(out, 5);
                put_f32(out, state.cooldown_remaining);
                put_f32(out, state.orbit_phase);
                match state.volley_phase {
                    P::Ready => put_u8(out, 0),
                    P::Windup { remaining, aim } => {
                        put_u8(out, 1);
                        put_f32(out, remaining);
                        put_vec2(out, aim);
                    }
                    P::Firing { remaining, aim } => {
                        put_u8(out, 2);
                        put_f32(out, remaining);
                        put_vec2(out, aim);
                    }
                    P::Recovery { remaining } => {
                        put_u8(out, 3);
                        put_f32(out, remaining);
                    }
                }
                // Its first sight of its foe, and the beat it stands for.
                put_bool(out, state.noticed);
                put_f32(out, state.noticing);
            }
            Brain::StateMachine(StateMachineCfg::Sniper { state, .. }) => {
                put_u8(out, 7);
                put_f32(out, state.cooldown_remaining);
            }
            Brain::StateMachine(StateMachineCfg::ChargeCrash { state, .. }) => {
                put_u8(out, 8);
                put_ai_mode(out, state.mode);
                put_f32(out, state.windup_remaining);
                put_f32(out, state.charge_remaining);
                put_f32(out, state.charge_cooldown_remaining);
                put_f32(out, state.orbit_phase);
                put_vec2(out, state.charge_direction);
                put_f32(out, state.charge_facing);
            }
            Brain::StateMachine(StateMachineCfg::Aerial { state, .. }) => {
                use crate::brain::state_machine::AerialPhase as P;
                put_u8(out, 9);
                put_u8(out, match state.phase {
                    P::Perch => 0,
                    P::Fly => 1,
                    P::Walk => 2,
                    P::Stalk => 3,
                    P::Dive => 4,
                    P::Strike => 5,
                    P::Recover => 6,
                });
                put_f32(out, state.phase_until);
                put_vec2(out, state.waypoint);
                put_vec2(out, state.anchor);
                put_ai_mode(out, state.mode);
                put_bool(out, state.initialized);
                put_bool(out, state.noticed);
                put_f32(out, state.noticing);
            }
            Brain::StateMachine(StateMachineCfg::Patrol { state, .. }) => {
                put_u8(out, 10);
                put_ai_mode(out, state.mode);
            }
            // These keep no state. No `_` arm: a new template that does keep
            // some must say so here, or two peers disagree about it unseen.
            Brain::StateMachine(
                StateMachineCfg::StandStill
                | StateMachineCfg::TurnToVisitors
                | StateMachineCfg::Dummy { .. }
                | StateMachineCfg::Wanderer { .. },
            ) => put_u8(out, 0),
        }
    }
}

fn put_ai_mode(out: &mut Vec<u8>, mode: crate::actor::ai::CharacterAiMode) {
    use crate::actor::ai::CharacterAiMode as M;
    put_u8(out, match mode {
        M::Idle => 0,
        M::Patrol => 1,
        M::Chase => 2,
        M::Telegraph => 3,
        M::Attack => 4,
        M::Recover => 5,
        M::Stunned => 6,
        M::Dead => 7,
    });
}

/// An attack binding: its verb, then its direction.
fn put_attack_binding(out: &mut Vec<u8>, binding: crate::brain::attack_kit::AttackBinding) {
    put_u8(
        out,
        match binding.verb {
            crate::brain::attack_kit::AttackVerb::Basic => 0,
            crate::brain::attack_kit::AttackVerb::Smash => 1,
            crate::brain::attack_kit::AttackVerb::Special => 2,
            crate::brain::attack_kit::AttackVerb::Grab => 3,
        },
    );
    put_u8(out, attack_dir_tag(binding.direction));
}

/// The explicit brain SELECTION for a catalog-backed NPC: its character
/// default preset plus whether it is on the default or an override. Self-contained
/// (preset-id strings only — no `Entity`, no runtime brain), so it is a plain
/// `register_component` and restores its own presence.
///
/// This is the snapshot state for "which brain is selected". The live
/// [`Brain`](crate::brain::Brain) is restored whole beside it (its cursor is only
/// the checksum projection), so a rewind restores the pair exactly as saved and
/// nothing rebuilds one from the other.
impl SnapshotState for crate::control::brain_binding::BrainBinding {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::control::brain_binding::AutonomousDefault;
        use crate::control::brain_binding::AutonomousSource;
        // THREE cases, not two. A tag byte: 0 = nothing to restore (a boss), 1 = a catalog preset,
        // 2 = the character's own authored profile.
        match &self.default_preset {
            AutonomousDefault::Preset(preset) => {
                put_u8(out, 1);
                put_str(out, preset.as_str());
            }
            AutonomousDefault::None => put_u8(out, 0),
            AutonomousDefault::CharacterProfile => put_u8(out, 2),
        }
        match &self.source {
            AutonomousSource::CatalogDefault => put_u8(out, 0),
            AutonomousSource::CatalogPreset(preset) => {
                put_u8(out, 1);
                put_str(out, preset.as_str());
            }
            // Tag 2 was the engine's payloadless default provoked policy. Every
            // provoked body now names its resolved profile (tag 4), and the tag
            // stays retired so an old byte decodes as an error, not as a guess.
            // Boss: the live brain is a `BossPattern` rebuilt from the boss
            // catalog by this id (or resumed from the suspended runtime), never a
            // catalog preset. The stable boss id is all a rebuild needs.
            AutonomousSource::Boss { archetype } => {
                put_u8(out, 3);
                put_str(out, archetype.as_str());
            }
            // A provoked CHARACTER's own combat policy, by canonical id — the
            // same shape as its three neighbours, and the reason the variant
            // names a profile instead of carrying one: a tag and a string,
            // rather than a dozen tuned floats in the rollback codec.
            AutonomousSource::ProvokedProfile { profile } => {
                put_u8(out, 4);
                put_str(out, profile.as_str());
            }
            // A TAG AND NOTHING ELSE. The character's own authored policy
            // is the default; the character is reachable from the body's
            // identity, so there is no id to carry — and carrying the
            // `BrainProfile` itself would put a dozen tuned floats in the
            // rollback codec, which is the mistake `ProvokedProfile` above was
            // rewritten to avoid.
            AutonomousSource::CharacterProfile => put_u8(out, 5),
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::actor::character_catalog::{BossAutonomyId, BrainPresetId};
        use crate::control::brain_binding::AutonomousDefault;
        use crate::control::brain_binding::AutonomousSource;
        use crate::control::brain_binding::BrainBinding;
        let default_preset = match r.u8()? {
            0 => AutonomousDefault::None,
            1 => AutonomousDefault::Preset(BrainPresetId::new(r.str()?.to_string())),
            2 => AutonomousDefault::CharacterProfile,
            _ => return None,
        };
        let source = match r.u8()? {
            0 => AutonomousSource::CatalogDefault,
            1 => AutonomousSource::CatalogPreset(BrainPresetId::new(r.str()?.to_string())),
            3 => AutonomousSource::Boss {
                archetype: BossAutonomyId::new(r.str()?.to_string()),
            },
            4 => AutonomousSource::ProvokedProfile {
                profile: ambition_entity_catalog::BrainProfileId::new(r.str()?.to_string()),
            },
            5 => AutonomousSource::CharacterProfile,
            _ => return None,
        };
        Some(BrainBinding {
            default_preset,
            source,
        })
    }
}

/// The authored brain-build context (spawn anchor + patrol radius) a catalog NPC
/// rebuilds its default/override brain from. A self-contained POD component, so a
/// plain `register_component`. Snapshot-safe so a `RestoreDefault` resimulated
/// after a rewind recenters a patrol brain on its AUTHORED home, not wherever the
/// actor wandered before the rewind.
impl SnapshotState for crate::control::brain_binding::AuthoredBrainContext {
    fn encode(&self, out: &mut Vec<u8>) {
        put_f32(out, self.spawn_anchor_x);
        match self.patrol_radius {
            Some(r) => {
                put_bool(out, true);
                put_f32(out, r);
            }
            None => put_bool(out, false),
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::control::brain_binding::AuthoredBrainContext {
            spawn_anchor_x: r.f32()?,
            patrol_radius: if r.bool()? { Some(r.f32()?) } else { None },
        })
    }
}

/// The brain's last-tick intent, which the sim reads on the NEXT tick — the
/// `brain/README.md` calls it exactly that. So it is state, not a per-frame scratchpad,
/// and a rewind that leaves it stale hands the body an input it never chose.
///
/// Every field, in declaration order. There is no clever half of this component.
impl SnapshotState for crate::control::ActorControl {
    fn encode(&self, out: &mut Vec<u8>) {
        let f = &self.0;
        put_vec2(out, f.locomotion.vec());
        put_bool(out, f.holds_floor_edge);
        put_vec2(out, f.velocity_target.vec());
        put_f32(out, f.facing);
        put_bool(out, f.melee_pressed);
        put_bool(out, f.melee_held);
        put_bool(out, f.melee_released);
        // ⛔ A BYTE, NOT A BOOL, and this is the schema change: the strength
        // hint became three-valued (`Auto`/`Tilt`/`Smash`) so a tilt-stick can
        // force a tilt at full deflection. Encoding it as the old bool would
        // round `Tilt` to whichever of the two it happened to alias.
        put_u8(
            out,
            match f.melee_strength_hint {
                ae::AttackStrengthHint::Auto => 0,
                ae::AttackStrengthHint::Tilt => 1,
                ae::AttackStrengthHint::Smash => 2,
                ae::AttackStrengthHint::NoSmash => 3,
            },
        );
        put_bool(out, f.ranged_aim_held);
        match &f.fire {
            None => put_bool(out, false),
            Some(fire) => {
                put_bool(out, true);
                put_vec2(out, fire.dir);
                fire.dir_policy.encode(out);
                // The aim point is part of the shot: two peers that agree on
                // the direction and not on the point fire two different shots.
                match fire.at {
                    Some(at) => {
                        put_bool(out, true);
                        put_vec2(out, at);
                    }
                    None => put_bool(out, false),
                }
            }
        }
        put_vec2(out, f.attack_axis.vec());
        put_bool(out, f.attack_axis_from_aim_stick);
        for b in [
            f.jump_pressed,
            f.jump_held,
            f.jump_released,
            f.burst_pressed,
            f.interact_pressed,
            f.shield_held,
            f.special_pressed,
            // The special SUSTAIN, and it is rollback state for the same reason
            // `shield_held` above it is: a chargeable neutral special reads it
            // every tick, so a resimulated tick that lost it would release a
            // charge the original tick was still holding.
            f.special_held,
            f.pogo_pressed,
            f.fast_fall_pressed,
            f.fly_toggle_pressed,
            f.projectile_pressed,
            f.projectile_held,
            f.projectile_released,
            f.blink_pressed,
            f.blink_held,
            f.blink_released,
            // The sustained modifier is rollback state like any other control
            // level: a body's rules read it every tick, so a resimulated tick that
            // lost it would diverge from the one it is replacing.
            f.modifier_held,
            f.modifier_pressed,
            // The capture EDGE. An edge is rollback state exactly like a level:
            // a resimulated tick that lost the press would not attempt the grab
            // the original tick attempted, and the two histories diverge at the
            // relationship rather than at a pixel.
            f.grab_pressed,
            // Same argument as the grab edge: a lost taunt press replays as a
            // body that never taunted, and the two histories diverge.
            f.taunt_pressed,
        ] {
            put_bool(out, b);
        }
        put_vec2(out, f.blink_quick_dir.vec());
        put_vec2(out, f.blink_aim_step.vec());
        put_vec2(out, f.aim.vec());
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::actor::control::{ActorControlFrame, ActorFireRequest};
        use ambition_platformer2d_core::reference_frame::GameplayFramePolicy;
        let locomotion = ae::LocalAxes::from_vec(r.vec2()?);
        let holds_floor_edge = r.bool()?;
        let velocity_target = ae::WorldVec2(r.vec2()?);
        let facing = r.f32()?;
        let melee_pressed = r.bool()?;
        let melee_held = r.bool()?;
        let melee_released = r.bool()?;
        let melee_strength_hint = match r.u8()? {
            0 => ae::AttackStrengthHint::Auto,
            1 => ae::AttackStrengthHint::Tilt,
            2 => ae::AttackStrengthHint::Smash,
            3 => ae::AttackStrengthHint::NoSmash,
            // ⛔ REFUSE rather than default. A byte this codec did not write is
            // a stream from another schema, and silently reading it as `Auto`
            // would desync one peer's tilt into another's smash.
            _ => return None,
        };
        let ranged_aim_held = r.bool()?;
        let fire = if r.bool()? {
            Some(ActorFireRequest {
                dir: r.vec2()?,
                dir_policy: GameplayFramePolicy::decode(r)?,
                at: if r.bool()? { Some(r.vec2()?) } else { None },
            })
        } else {
            None
        };
        let attack_axis = ae::LocalAxes::from_vec(r.vec2()?);
        let attack_axis_from_aim_stick = r.bool()?;
        let mut flags = [false; 21];
        for f in flags.iter_mut() {
            *f = r.bool()?;
        }
        Some(crate::control::ActorControl(ActorControlFrame {
            locomotion,
            holds_floor_edge,
            // ⛔ NOT ON THE WIRE, and deliberately. `damped_by_move_motion`
            // records it on a LOCAL COPY at each integrator, after this
            // component has been read — the stored frame is always the
            // undamped one, so there is nothing here to restore.
            undamped_locomotion: None,
            velocity_target,
            facing,
            melee_pressed,
            melee_held,
            melee_released,
            melee_strength_hint,
            ranged_aim_held,
            fire,
            attack_axis,
            attack_axis_from_aim_stick,
            jump_pressed: flags[0],
            jump_held: flags[1],
            jump_released: flags[2],
            burst_pressed: flags[3],
            interact_pressed: flags[4],
            shield_held: flags[5],
            special_pressed: flags[6],
            special_held: flags[7],
            pogo_pressed: flags[8],
            fast_fall_pressed: flags[9],
            fly_toggle_pressed: flags[10],
            projectile_pressed: flags[11],
            projectile_held: flags[12],
            projectile_released: flags[13],
            blink_pressed: flags[14],
            blink_held: flags[15],
            blink_released: flags[16],
            modifier_held: flags[17],
            modifier_pressed: flags[18],
            grab_pressed: flags[19],
            taunt_pressed: flags[20],
            blink_quick_dir: ae::WorldVec2(r.vec2()?),
            blink_aim_step: ae::WorldVec2(r.vec2()?),
            aim: ae::LocalAxes::from_vec(r.vec2()?),
        }))
    }
}

#[cfg(test)]
mod actor_control_snapshot_tests {
    use crate::actor::control::ActorControlFrame;
    use crate::control::ActorControl;
    use ambition_platformer2d_core::snapshot::{decode_state, encode_state};

    #[test]
    fn a_retreat_preserves_its_floor_request_across_rollback() {
        let frame = ActorControlFrame {
            holds_floor_edge: true,
            ..ActorControlFrame::neutral()
        };
        let bytes = encode_state(&ActorControl(frame));
        let restored: ActorControl = decode_state(&bytes).expect("decode actor intent");
        assert!(restored.0.holds_floor_edge);
    }

    #[test]
    fn held_aim_and_ranged_fire_survive_a_rollback_round_trip() {
        let mut frame = ActorControlFrame::neutral();
        frame.ranged_aim_held = true;
        frame.fire = Some(crate::actor::control::ActorFireRequest::world_space(
            ambition_platformer2d_core::Vec2::new(-1.0, 0.0),
        ));
        let bytes = encode_state(&ActorControl(frame));
        let restored: ActorControl = decode_state(&bytes).expect("decode actor intent");
        assert_eq!(restored.0, frame);
        // And a shot aimed at a point keeps its point.
        frame.fire = Some(crate::actor::control::ActorFireRequest::world_point(
            ambition_platformer2d_core::Vec2::new(10.0, 4.0),
            ambition_platformer2d_core::Vec2::new(-30.0, 9.0),
        ));
        let bytes = encode_state(&ActorControl(frame));
        let restored: ActorControl = decode_state(&bytes).expect("decode actor intent");
        assert_eq!(restored.0, frame);
    }
}

impl SnapshotState for crate::actor::BodyWallet {
    fn encode(&self, out: &mut Vec<u8>) {
        put_i32(out, self.balance);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self { balance: r.i32()? })
    }
}

impl SnapshotState for crate::actor::attack_gesture::AttackGestureState {
    fn encode(&self, out: &mut Vec<u8>) {
        put_bool(out, self.flick_armed);
        match self.recent_flick {
            None => put_bool(out, false),
            Some(flick) => {
                put_bool(out, true);
                put_u8(out, attack_dir_tag(flick.direction));
                put_u8(out, flick.age_ticks);
            }
        }
        match self.active {
            None => put_bool(out, false),
            Some(intent) => {
                put_bool(out, true);
                put_attack_gesture_intent(out, intent);
            }
        }
        match self.buffered_press {
            None => put_bool(out, false),
            Some(intent) => {
                put_bool(out, true);
                put_attack_gesture_intent(out, intent);
            }
        }
        // The SPECIAL press waiting for its window, whose meaning cannot be
        // recovered from the live stick a few ticks later.
        match self.buffered_special {
            None => put_bool(out, false),
            Some(intent) => {
                use crate::actor::attack_gesture::AttackPosture;
                put_bool(out, true);
                put_u8(out, attack_dir_tag(intent.direction));
                put_u8(
                    out,
                    match intent.posture {
                        AttackPosture::Grounded => 0,
                        AttackPosture::Airborne => 1,
                    },
                );
                put_bool(out, intent.aim.is_some());
                if let Some(aim) = intent.aim {
                    put_vec2(out, aim);
                }
            }
        }
        put_u8(out, self.special_turn_ticks);
        put_f32(out, self.prev_lateral_sign);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::actor::attack_gesture::{AttackGestureState, RecentAttackFlick};
        let flick_armed = r.bool()?;
        let recent_flick = if r.bool()? {
            Some(RecentAttackFlick {
                direction: attack_dir_from_tag(r.u8()?)?,
                age_ticks: r.u8()?,
            })
        } else {
            None
        };
        let active = if r.bool()? {
            Some(read_attack_gesture_intent(r)?)
        } else {
            None
        };
        let buffered_press = if r.bool()? {
            Some(read_attack_gesture_intent(r)?)
        } else {
            None
        };
        let buffered_special = if r.bool()? {
            use crate::actor::attack_gesture::{AttackPosture, SpecialGestureIntent};
            Some(SpecialGestureIntent {
                direction: attack_dir_from_tag(r.u8()?)?,
                posture: match r.u8()? {
                    0 => AttackPosture::Grounded,
                    1 => AttackPosture::Airborne,
                    _ => return None,
                },
                aim: if r.bool()? { Some(r.vec2()?) } else { None },
            })
        } else {
            None
        };
        Some(AttackGestureState {
            flick_armed,
            recent_flick,
            active,
            buffered_press,
            buffered_special,
            special_turn_ticks: r.u8()?,
            prev_lateral_sign: r.f32()?,
        })
    }
}

impl SnapshotState for crate::actor::attack_gesture::AttackGestureTuning {
    fn encode(&self, out: &mut Vec<u8>) {
        put_f32(out, self.flick_threshold);
        put_f32(out, self.rearm_threshold);
        put_u8(out, self.flick_window_ticks);
        put_f32(out, self.special_turn_deflection);
        put_u8(out, self.special_turn_window_ticks);
        put_f32(out, self.directional_deadzone);
        put_f32(out, self.action_buffer_s);
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            flick_threshold: r.f32()?,
            rearm_threshold: r.f32()?,
            flick_window_ticks: r.u8()?,
            special_turn_deflection: r.f32()?,
            special_turn_window_ticks: r.u8()?,
            directional_deadzone: r.f32()?,
            action_buffer_s: r.f32()?,
        })
    }
}

/// A route follower, whole: each field decides what its body does next.
fn put_nav_follower(out: &mut Vec<u8>, nav: &crate::brain::state_machine::NavFollower) {
    match nav.goal {
        None => put_bool(out, false),
        Some(goal) => {
            put_bool(out, true);
            put_vec2(out, goal);
        }
    }
    match nav.leg {
        None => put_bool(out, false),
        Some(leg) => {
            put_bool(out, true);
            put_u8(out, leg.kind as u8);
            put_vec2(out, leg.start);
            put_vec2(out, leg.takeoff);
            put_vec2(out, leg.land);
            put_f32(out, leg.land_span[0]);
            put_f32(out, leg.land_span[1]);
            put_bool(out, leg.admitted_s.is_some());
            if let Some(seconds) = leg.admitted_s {
                put_f32(out, seconds);
            }
        }
    }
    put_u8(out, nav.phase as u8);
    put_f32(out, nav.time_left);
    put_f32(out, nav.approach_pace);
    put_u8(out, nav.misses);
}

fn put_opt_profile(out: &mut Vec<u8>, v: &Option<crate::brain::boss_pattern::BossAttackProfile>) {
    match v {
        None => put_bool(out, false),
        Some(p) => {
            put_bool(out, true);
            p.encode(out);
        }
    }
}

#[allow(clippy::option_option)]
fn read_opt_profile(
    r: &mut Reader<'_>,
) -> Option<Option<crate::brain::boss_pattern::BossAttackProfile>> {
    use crate::brain::boss_pattern::BossAttackProfile as P;
    Some(if r.bool()? { Some(P::decode(r)?) } else { None })
}

fn put_timeline(out: &mut Vec<u8>, steps: &[crate::brain::boss_pattern::BossPatternStep]) {
    put_u32(out, steps.len() as u32);
    for s in steps {
        s.encode(out);
    }
}

fn put_smash_mode(out: &mut Vec<u8>, mode: crate::brain::smash::BroadMode) {
    use crate::brain::smash::BroadMode;
    put_u8(
        out,
        match mode {
            BroadMode::Idle => 0,
            BroadMode::Approach => 1,
            BroadMode::Retreat => 2,
            BroadMode::Engage => 3,
            BroadMode::Reposition => 4,
            BroadMode::Recover => 5,
        },
    );
}

fn put_smash_state(out: &mut Vec<u8>, state: &crate::brain::smash::SmashState) {
    put_smash_mode(out, state.mode);
    put_f32(out, state.mode_dwell_s);
    put_u64(out, state.rng_seed);
    put_f32(out, state.sprint_cooldown_remaining);
    let (samples, write, count) = state.obs_history.snapshot_parts();
    for (time, pos) in samples {
        put_f32(out, *time);
        put_vec2(out, *pos);
    }
    put_u32(out, write as u32);
    put_u32(out, count as u32);
    put_f32(out, state.spacing_phase);
    put_f32(out, state.neutral_jump_cooldown);
    put_f32(out, state.blink_cooldown);
    put_f32(out, state.shield_hold_timer);
    put_f32(out, state.neutral_reset_timer);
    put_bool(out, state.was_attacking);
    put_f32(out, state.regroup_timer);
    put_f32(out, state.last_health_fraction);
    put_f32(out, state.damage_accum);
    put_f32(out, state.time_since_offense);
}

fn attack_dir_tag(dir: crate::actor::attack_gesture::AttackDir) -> u8 {
    use crate::actor::attack_gesture::AttackDir;
    match dir {
        AttackDir::Neutral => 0,
        AttackDir::Forward => 1,
        AttackDir::Up => 2,
        AttackDir::Down => 3,
        AttackDir::Back => 4,
    }
}

fn attack_dir_from_tag(tag: u8) -> Option<crate::actor::attack_gesture::AttackDir> {
    use crate::actor::attack_gesture::AttackDir;
    Some(match tag {
        0 => AttackDir::Neutral,
        1 => AttackDir::Forward,
        2 => AttackDir::Up,
        3 => AttackDir::Down,
        4 => AttackDir::Back,
        _ => return None,
    })
}

fn put_attack_gesture_intent(
    out: &mut Vec<u8>,
    intent: crate::actor::attack_gesture::AttackGestureIntent,
) {
    use crate::actor::attack_gesture::{AttackInputPhase, AttackPosture, AttackStrength};
    put_u8(out, attack_dir_tag(intent.direction));
    put_u8(
        out,
        match intent.strength {
            AttackStrength::Tilt => 0,
            AttackStrength::Smash => 1,
            AttackStrength::Normal => 2,
        },
    );
    put_u8(
        out,
        match intent.posture {
            AttackPosture::Grounded => 0,
            AttackPosture::Airborne => 1,
        },
    );
    put_u8(
        out,
        match intent.phase {
            AttackInputPhase::Press => 0,
            AttackInputPhase::Hold => 1,
            AttackInputPhase::Release => 2,
        },
    );
}

fn read_attack_gesture_intent(
    r: &mut Reader<'_>,
) -> Option<crate::actor::attack_gesture::AttackGestureIntent> {
    use crate::actor::attack_gesture::{
        AttackGestureIntent, AttackInputPhase, AttackPosture, AttackStrength,
    };
    Some(AttackGestureIntent {
        direction: attack_dir_from_tag(r.u8()?)?,
        strength: match r.u8()? {
            0 => AttackStrength::Tilt,
            1 => AttackStrength::Smash,
            2 => AttackStrength::Normal,
            _ => return None,
        },
        posture: match r.u8()? {
            0 => AttackPosture::Grounded,
            1 => AttackPosture::Airborne,
            _ => return None,
        },
        phase: match r.u8()? {
            0 => AttackInputPhase::Press,
            1 => AttackInputPhase::Hold,
            2 => AttackInputPhase::Release,
            _ => return None,
        },
    })
}

/// The brain's memory of what it has seen — FB5's habit model reads it, and FB6's rollouts
/// cannot run until it rewinds.
impl SnapshotState for crate::perception::PerceptionMemory {
    fn encode(&self, out: &mut Vec<u8>) {
        use crate::perception::EvidenceSource;
        put_bool(out, self.0.room().is_some());
        put_u32(out, self.0.room().unwrap_or(0));
        let rows: Vec<_> = self.0.entries().collect();
        put_u32(out, rows.len() as u32);
        for (id, m) in rows {
            put_str(out, id);
            put_vec2(out, m.pos);
            put_vec2(out, m.vel);
            m.faction.encode(out);
            put_bool(out, m.hostile_to_self);
            put_bool(out, m.alive);
            put_f32(out, m.last_seen);
            put_f32(out, m.confidence);
            put_u8(
                out,
                match m.source {
                    EvidenceSource::Sight => 0,
                    EvidenceSource::Report => 1,
                    EvidenceSource::Hit => 2,
                },
            );
            put_u64(out, m.cut);
        }
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        use crate::perception::{EvidenceSource, RememberedActor, WorldMemory};
        let has_room = r.bool()?;
        let ordinal = r.u32()?;
        let room = has_room.then_some(ordinal);
        let n = r.u32()?;
        let mut rows = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let id = r.str()?.to_string();
            rows.push((
                id,
                RememberedActor {
                    pos: r.vec2()?,
                    vel: r.vec2()?,
                    faction: crate::actor::ActorFaction::decode(r)?,
                    hostile_to_self: r.bool()?,
                    alive: r.bool()?,
                    last_seen: r.f32()?,
                    confidence: r.f32()?,
                    source: match r.u8()? {
                        0 => EvidenceSource::Sight,
                        1 => EvidenceSource::Report,
                        2 => EvidenceSource::Hit,
                        _ => return None,
                    },
                    cut: r.u64()?,
                },
            ));
        }
        Some(crate::perception::PerceptionMemory(
            WorldMemory::from_snapshot(room, rows),
        ))
    }
}

#[cfg(test)]
mod body_health_wire_tests {
    use crate::actor::{BodyHealth, DeathPolicy, Health};

    fn round_trip(health: &BodyHealth) -> BodyHealth {
        let bytes = ambition_platformer2d_core::snapshot::encode_state(health);
        ambition_platformer2d_core::snapshot::decode_state::<BodyHealth>(&bytes)
            .expect("the encoding decodes")
    }

    /// A fighter above 100% under `Unbounded` comes back as itself.
    ///
    /// The encoding carried the pool only, and `decode` rebuilt the component
    /// with `BodyHealth::new` — a zero meter and the default policy. This is the
    /// smallest statement of what that cost.
    #[test]
    fn a_body_over_100_percent_keeps_its_meter_and_its_policy() {
        let mut health = BodyHealth::new(Health::new(100)).with_policy(DeathPolicy::Unbounded);
        health.damage(188);
        assert_eq!(health.damage_taken(), 188);
        assert!(health.alive(), "an unbounded pool does not drain");

        let restored = round_trip(&health);
        assert_eq!(
            restored.damage_taken(),
            188,
            "the meter reset across the wire, so the body's knockback scaling \
             silently went back to a fresh fighter's"
        );
        assert_eq!(
            restored.policy(),
            DeathPolicy::Unbounded,
            "the policy reset to HpDepleted, so later damage drains the pool and \
             the fighter can die by HP in a ruleset where only the world kills"
        );
        assert_eq!(restored.current(), health.current());
        assert_eq!(restored.max(), health.max());
    }

    /// The ordinary body is unchanged — the default policy and an empty meter
    /// survive as themselves rather than by accident.
    #[test]
    fn an_ordinary_damaged_body_round_trips_too() {
        let mut health = BodyHealth::new(Health::new(50));
        health.damage(20);
        let restored = round_trip(&health);
        assert_eq!(restored.current(), 30);
        assert_eq!(restored.damage_taken(), 20);
        assert_eq!(restored.policy(), DeathPolicy::HpDepleted);
    }
}
impl SnapshotState for crate::control::SlotInteractionState {
    fn encode(&self, out: &mut Vec<u8>) {
        for index in 0..crate::control::SlotControls::MAX_SLOTS {
            let gestures = self.get(crate::control::PlayerSlot(index as u8));
            put_f32(out, gestures.down_tap_timer);
            put_f32(out, gestures.up_tap_timer);
            put_f32(out, gestures.interact_buffer_timer);
            put_bool(out, gestures.double_tap_down_pending);
            put_bool(out, gestures.double_tap_up_pending);
            put_f32(out, gestures.up_hold_timer);
        }
    }

    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        let mut state = Self::default();
        for index in 0..crate::control::SlotControls::MAX_SLOTS {
            // `?` rather than an unwrap: the loop is bounded by `MAX_SLOTS`, so
            // this cannot be `None` today, and a decode that could not address
            // one of its own slots is a failed decode rather than a panic.
            *state.get_mut(crate::control::PlayerSlot(index as u8))? =
                crate::control::SlotGestures {
                    down_tap_timer: r.f32()?,
                    up_tap_timer: r.f32()?,
                    interact_buffer_timer: r.f32()?,
                    double_tap_down_pending: r.bool()?,
                    double_tap_up_pending: r.bool()?,
                    up_hold_timer: r.f32()?,
                };
        }
        Some(state)
    }
}

#[cfg(test)]
mod attack_gesture_wire_tests {
    use crate::actor::attack_gesture::{
        AttackDir, AttackGestureIntent, AttackGestureState, AttackInputPhase, AttackPosture,
        AttackStrength,
    };

    /// A press held open by the input buffer is rollback state: a resimulation
    /// that restores mid-window has to replay the SAME press, or the corrected
    /// timeline throws a tilt where the original threw a smash.
    ///
    /// ⭐ BOTH SLOTS, and the SPECIAL one carries a direction and a posture for
    /// the same reason the attack one carries a strength: neither can be
    /// recovered from the live stick a few ticks later. A buffered up-special
    /// replayed off a centred stick is a neutral special, which is a different
    /// move.
    #[test]
    fn a_buffered_press_survives_the_wire_intact() {
        use crate::actor::attack_gesture::SpecialGestureIntent;
        let state = AttackGestureState {
            flick_armed: false,
            recent_flick: None,
            active: None,
            buffered_press: Some(AttackGestureIntent {
                direction: AttackDir::Forward,
                strength: AttackStrength::Smash,
                posture: AttackPosture::Grounded,
                phase: AttackInputPhase::Press,
            }),
            buffered_special: Some(SpecialGestureIntent {
                direction: AttackDir::Up,
                posture: AttackPosture::Airborne,
                aim: Some(ambition_platformer2d_core::Vec2::new(-0.4, -0.8)),
            }),
            // Mid-window and mid-flick: a restore that lost either would
            // classify the replayed B-reverse differently.
            special_turn_ticks: 3,
            prev_lateral_sign: -1.0,
        };
        let bytes = ambition_platformer2d_core::snapshot::encode_state(&state);
        let back = ambition_platformer2d_core::snapshot::decode_state::<AttackGestureState>(&bytes)
            .expect("the encoding decodes");
        assert_eq!(
            back, state,
            "the buffered press did not round-trip, so a rollback across the \
             buffer window replays a different press than the one that was made"
        );
    }
}

impl SnapshotState for crate::actor::ai::ActorStatus {
    fn encode(&self, out: &mut Vec<u8>) {
        put_f32(out, self.respawn_timer);
    }
    fn decode(r: &mut Reader<'_>) -> Option<Self> {
        Some(crate::actor::ai::ActorStatus {
            respawn_timer: r.f32()?,
        })
    }
}

#[cfg(test)]
mod armor_policy_codec_tests {
    use crate::actor::ArmorPolicy;
    use ambition_platformer2d_core::snapshot::{decode_state, encode_state};

    /// ⛔⛔ **A HAND-WRITTEN ROLLBACK CODEC IS A DESYNC WAITING FOR A TYPO, AND
    /// THIS ONE CARRIES A PAYLOAD BEHIND A TAG.** Every variant must survive the
    /// round trip — including the number, which is the whole reason this stopped
    /// being a `bool`: a peer that restored the KIND without the THRESHOLD would
    /// disagree about which hits break through and resimulate a different match.
    #[test]
    fn every_armor_policy_survives_the_round_trip() {
        for policy in [
            ArmorPolicy::None,
            ArmorPolicy::Super,
            ArmorPolicy::Damage { breaks_at: 10 },
            // Boundaries, because a tag byte and an i32 are exactly where a
            // truncation would hide.
            ArmorPolicy::Damage { breaks_at: 0 },
            ArmorPolicy::Damage { breaks_at: -1 },
            ArmorPolicy::Damage { breaks_at: i32::MAX },
        ] {
            let bytes = encode_state(&policy);
            let back = decode_state::<ArmorPolicy>(&bytes)
                .unwrap_or_else(|| panic!("{policy:?} did not decode at all"));
            assert_eq!(back, policy, "{policy:?} did not round-trip");
        }
    }

    /// ⭐ THE VARIANTS ARE DISTINGUISHABLE ON THE WIRE, which "it round-trips"
    /// does not prove on its own: a codec that wrote the same bytes for `None`
    /// and `Super` would round-trip whichever one it decoded to, every time.
    #[test]
    fn the_variants_do_not_share_an_encoding() {
        let encodings = [
            encode_state(&ArmorPolicy::None),
            encode_state(&ArmorPolicy::Super),
            encode_state(&ArmorPolicy::Damage { breaks_at: 10 }),
            encode_state(&ArmorPolicy::Damage { breaks_at: 11 }),
        ];
        for (i, a) in encodings.iter().enumerate() {
            for (j, b) in encodings.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b, "encodings {i} and {j} are the same bytes");
                }
            }
        }
    }

    /// ⛔ AN UNKNOWN TAG IS A REFUSAL, NOT A DEFAULT. Code 3 is RESERVED for the
    /// knockback threshold `ArmorPolicy` explains it does not have yet; a build
    /// that meets it must say it cannot read the snapshot rather than silently
    /// un-armouring a fighter.
    #[test]
    fn a_reserved_or_unknown_tag_refuses_rather_than_defaulting() {
        assert_eq!(decode_state::<ArmorPolicy>(&[3]), None);
        assert_eq!(decode_state::<ArmorPolicy>(&[7]), None);
    }
}

// The driver's policy (`ActorPolicy` in `ambition_combat`). It changes at
// runtime (a provocation installs another), and a body's next steps read it:
// a crawler's pace is its policy's patrol effort. So it is continuation state
// and has a canonical value (HP2). Every type below is destructured whole, so
// a field added to one does not compile until its encoding is written.

snapshot_unit_enum!(crate::brain::CharacterBrainTemplate {
    StandStill = 0,
    TurnToVisitors = 1,
    Wanderer = 2,
    MeleeBrute = 3,
    Skirmisher = 4,
    Sniper = 5,
    ChargeCrash = 6,
    Smash = 7,
    Aerial = 8,
    Fighter = 9,
    Dummy = 10,
});

snapshot_unit_enum!(crate::brain::dummy::DummyHabit {
    Crouch = 0,
    Jump = 1,
    Guard = 2,
    Jab = 3,
    InfluenceIn = 4,
    InfluenceOut = 5,
});

snapshot_unit_enum!(crate::brain::SmashBase { Striker = 0, Heavy = 1, Duelist = 2 });

snapshot_unit_enum!(crate::brain::CounterVerb { Melee = 0, Special = 1 });

fn put_option<T: SnapshotState>(out: &mut Vec<u8>, value: &Option<T>) {
    put_bool(out, value.is_some());
    if let Some(value) = value {
        value.encode(out);
    }
}

fn read_option<T: SnapshotState>(reader: &mut Reader<'_>) -> Option<Option<T>> {
    Some(if reader.bool()? { Some(T::decode(reader)?) } else { None })
}

impl SnapshotState for crate::brain::VolleyAim {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Target => put_u8(out, 0),
            Self::Level { height_tolerance_px } => {
                put_u8(out, 1);
                put_f32(out, *height_tolerance_px);
            }
        }
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        match reader.u8()? {
            0 => Some(Self::Target),
            1 => Some(Self::Level { height_tolerance_px: reader.f32()? }),
            _ => None,
        }
    }
}

impl SnapshotState for crate::brain::RangedVolley {
    fn encode(&self, out: &mut Vec<u8>) {
        let Self { windup_s, firing_s, recovery_s, aim } = self;
        put_f32(out, *windup_s);
        put_f32(out, *firing_s);
        put_f32(out, *recovery_s);
        aim.encode(out);
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            windup_s: reader.f32()?,
            firing_s: reader.f32()?,
            recovery_s: reader.f32()?,
            aim: SnapshotState::decode(reader)?,
        })
    }
}

impl SnapshotState for crate::brain::Footsies {
    fn encode(&self, out: &mut Vec<u8>) {
        let Self { hold_px, wait_s } = self;
        put_f32(out, *hold_px);
        put_f32(out, *wait_s);
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self { hold_px: reader.f32()?, wait_s: reader.f32()? })
    }
}

impl SnapshotState for crate::brain::Counter {
    fn encode(&self, out: &mut Vec<u8>) {
        let Self { after_s, with } = self;
        put_f32(out, *after_s);
        with.encode(out);
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self { after_s: reader.f32()?, with: SnapshotState::decode(reader)? })
    }
}

impl SnapshotState for crate::brain::MeleeTactics {
    fn encode(&self, out: &mut Vec<u8>) {
        let Self {
            lurk_px,
            waits_its_turn,
            backs_out_of_melee_gap,
            footsies,
            flinch_back_s,
            counter,
            fades,
            notice_s,
            dive_tell_s,
            ceiling_drop_px,
        } = self;
        put_f32(out, *lurk_px);
        put_bool(out, *waits_its_turn);
        put_bool(out, *backs_out_of_melee_gap);
        put_option(out, footsies);
        put_f32(out, *flinch_back_s);
        put_option(out, counter);
        put_bool(out, *fades);
        put_f32(out, *notice_s);
        put_f32(out, *dive_tell_s);
        put_f32(out, *ceiling_drop_px);
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            lurk_px: reader.f32()?,
            waits_its_turn: reader.bool()?,
            backs_out_of_melee_gap: reader.bool()?,
            footsies: read_option(reader)?,
            flinch_back_s: reader.f32()?,
            counter: read_option(reader)?,
            fades: reader.bool()?,
            notice_s: reader.f32()?,
            dive_tell_s: reader.f32()?,
            ceiling_drop_px: reader.f32()?,
        })
    }
}

impl SnapshotState for crate::brain::BrainProfile {
    fn encode(&self, out: &mut Vec<u8>) {
        let Self {
            template,
            aggro_radius,
            attack_range,
            turns_at_walls,
            turns_at_ledges,
            patrol_effort,
            chase_effort,
            navigates,
            fighter_level,
            raises_guard,
            dummy,
            smash_base,
            smash_sprint_to_close,
            provoke_forced_brute_min_aggro,
            attack_cooldown_s,
            ranged_volley,
            shares_sightings,
            watches,
            retreat_after_swing_s,
            tactics,
        } = self;
        template.encode(out);
        put_f32(out, *aggro_radius);
        put_f32(out, *attack_range);
        put_bool(out, *turns_at_walls);
        put_bool(out, *turns_at_ledges);
        put_f32(out, *patrol_effort);
        put_f32(out, *chase_effort);
        put_bool(out, *navigates);
        put_u8(out, *fighter_level);
        put_bool(out, *raises_guard);
        dummy.encode(out);
        smash_base.encode(out);
        put_bool(out, *smash_sprint_to_close);
        provoke_forced_brute_min_aggro.encode(out);
        put_f32(out, *attack_cooldown_s);
        put_option(out, ranged_volley);
        put_bool(out, *shares_sightings);
        put_bool(out, *watches);
        put_f32(out, *retreat_after_swing_s);
        tactics.encode(out);
    }
    fn decode(reader: &mut Reader<'_>) -> Option<Self> {
        Some(Self {
            template: SnapshotState::decode(reader)?,
            aggro_radius: reader.f32()?,
            attack_range: reader.f32()?,
            turns_at_walls: reader.bool()?,
            turns_at_ledges: reader.bool()?,
            patrol_effort: reader.f32()?,
            chase_effort: reader.f32()?,
            navigates: reader.bool()?,
            fighter_level: reader.u8()?,
            raises_guard: reader.bool()?,
            dummy: SnapshotState::decode(reader)?,
            smash_base: SnapshotState::decode(reader)?,
            smash_sprint_to_close: reader.bool()?,
            provoke_forced_brute_min_aggro: SnapshotState::decode(reader)?,
            attack_cooldown_s: reader.f32()?,
            ranged_volley: read_option(reader)?,
            shares_sightings: reader.bool()?,
            watches: reader.bool()?,
            retreat_after_swing_s: reader.f32()?,
            tactics: SnapshotState::decode(reader)?,
        })
    }
}

#[cfg(test)]
mod brain_cursor_tests {
    use super::*;
    use crate::brain::{state_machine, Brain, StateMachineCfg};

    fn bytes(cfg: StateMachineCfg) -> Vec<u8> {
        let mut out = Vec::new();
        Brain::StateMachine(cfg).encode_cursor(&mut out);
        out
    }

    /// Two peers that disagree about a sniper's cooldown, a charger's charge
    /// or a bird's dive disagree in the checksum. Each of these brains wrote
    /// the one byte of a brain with no state.
    #[test]
    fn a_brain_that_keeps_state_shows_it_to_the_checksum() {
        let still = bytes(StateMachineCfg::StandStill);
        let sniper = |cooldown_remaining| bytes(StateMachineCfg::Sniper {
            cfg: state_machine::SniperCfg::DEFAULT,
            state: state_machine::SniperState { cooldown_remaining },
        });
        let charge = |charge_remaining| bytes(StateMachineCfg::ChargeCrash {
            cfg: state_machine::ChargeCrashCfg {
        aggressiveness: 1.0,
        aggro_radius: 360.0,
        cruise_speed: 120.0,
        charge_speed: 420.0,
        charge_range: 34.0,
        charge_tell_s: 0.3,
        charge_duration_s: 0.45,
        charge_cooldown_s: 0.8,
        standoff_px: 140.0,
        vertical_wobble_px: 24.0,
        orbit_drift_rad_s: 0.8,
    },
            state: state_machine::ChargeCrashState { charge_remaining, ..Default::default() },
        });
        let bird = |phase_until| bytes(StateMachineCfg::Aerial {
            cfg: state_machine::AerialCfg {
        aggressiveness: 1.0,
        cruise_speed: 120.0,
        dive_speed: 300.0,
        aggro_radius: 90.0,
        attack_range: 40.0,
        roam_radius: 120.0,
        dive_tell_s: 0.0,
        notice_s: 0.0,
    },
            state: state_machine::AerialState { phase_until, ..Default::default() },
        });
        for (name, calm, changed) in [
            ("sniper", sniper(0.0), sniper(0.5)),
            ("charge", charge(0.0), charge(0.5)),
            ("aerial", bird(0.0), bird(0.5)),
        ] {
            assert_ne!(calm, changed, "{name}: two states read the same");
            assert_ne!(calm, still, "{name}: it reads as a brain that keeps no state");
        }
    }
}
