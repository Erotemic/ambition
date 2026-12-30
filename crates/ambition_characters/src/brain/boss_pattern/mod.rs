//! Boss-policy brain template.
//!
//! This module defines the content-free vocabulary for scripted boss brains:
//! movement profiles, attack profiles, pattern steps, looping/cyclic attack
//! schedules, per-boss tuning, per-actor cursors, and transient attack intent.
//!
//! The tick lives beside the vocabulary ([`tick`], [`control_flow`]). The
//! actor kernel's brain dispatch calls it as it calls the simple arms, so the
//! kernel does not depend on the boss domain. The boss domain keeps what a
//! boss is (its seeds, validator, catalog and encounter) and how its
//! encounter states the [`PatternSituation`].
//!
//! [`tick_boss_pattern`] turns [`BossPatternCfg`] + [`BossPatternState`] +
//! [`BossPatternContext`] into an [`crate::actor::control::ActorControlFrame`]
//! plus [`BossAttackIntent`]. The matching move owns the execution timeline and
//! projects [`BossAttackState`]. The pattern is ticked by the common brain
//! dispatch; what it needs beyond the shared snapshot (encounter phase, arena
//! bounds, its live move) rides on it as one optional [`PatternSituation`],
//! so it does not bloat every actor snapshot.
//!
//! The named boss roster lives in content; this crate only defines reusable
//! behavior vocabulary such as "floor slam" or "debris rain".

#![allow(unused_imports)]
use ambition_platformer2d_core as ae;
use bevy::prelude::Component;

pub mod control_flow;
pub mod tick;

pub use tick::{advance_conducted_sequence, tick_boss_pattern, tick_boss_pattern_via_state_machine};

#[cfg(test)]
mod tests;

// ===== Vocabulary =====

/// Movement family for a live boss actor. Encounter phases decide *when* a boss
/// is active; this profile decides how the authored actor moves while active.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum BossMovementProfile {
    /// Existing grounded/hovering sentinel feel: stay near the authored spawn,
    /// sway horizontally, and chase the player a little without abandoning the
    /// arena anchor.
    AnchorSway {
        x_radius: f32,
        y_bob: f32,
        x_frequency: f32,
        y_frequency: f32,
        chase_scale: f32,
        chase_limit: f32,
        speed: f32,
    },
    /// Wide airborne arcs for ship/bird-like bosses. Keeps a stable home anchor
    /// but spends more of the fight sweeping across it.
    AirSwoop {
        x_radius: f32,
        y_radius: f32,
        x_frequency: f32,
        y_frequency: f32,
        chase_scale: f32,
        chase_limit: f32,
        speed: f32,
    },
    /// Stationary giant: the entity barely moves — only a slow breath-like sway.
    StationaryGiant {
        sway_amplitude: f32,
        sway_frequency: f32,
        speed: f32,
    },
}

/// Frame/route policy used by a boss movement profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossMovementFramePolicy {
    /// Move on an authored world-arena lateral lane.
    WorldArenaLateral,
    /// Move freely in authored world-arena XY space.
    WorldArenaPlanar,
}

impl BossMovementProfile {
    /// Where the movement profile wants the boss to be this tick, in
    /// world space. Pure function of (profile, spawn anchor,
    /// movement_timer, target).
    pub fn target(&self, spawn: ae::Vec2, movement_timer: f32, target_pos: ae::Vec2) -> ae::Vec2 {
        let anchor_to_player = target_pos - spawn;
        match *self {
            Self::AnchorSway {
                x_radius,
                y_bob,
                x_frequency,
                y_frequency,
                chase_scale,
                chase_limit,
                ..
            } => {
                let chase = (anchor_to_player.x * chase_scale).clamp(-chase_limit, chase_limit);
                ae::Vec2::new(
                    spawn.x + (movement_timer * x_frequency).sin() * x_radius + chase,
                    spawn.y - (movement_timer * y_frequency).sin().abs() * y_bob,
                )
            }
            Self::AirSwoop {
                x_radius,
                y_radius,
                x_frequency,
                y_frequency,
                chase_scale,
                chase_limit,
                ..
            } => {
                let chase = (anchor_to_player.x * chase_scale).clamp(-chase_limit, chase_limit);
                ae::Vec2::new(
                    spawn.x + (movement_timer * x_frequency).sin() * x_radius + chase,
                    spawn.y + (movement_timer * y_frequency).sin() * y_radius - y_radius * 0.35,
                )
            }
            Self::StationaryGiant {
                sway_amplitude,
                sway_frequency,
                ..
            } => {
                let _ = anchor_to_player; // giant ignores player for movement
                ae::Vec2::new(
                    spawn.x + (movement_timer * sway_frequency).sin() * sway_amplitude,
                    spawn.y,
                )
            }
        }
    }

    /// Max speed (px/s) the profile is willing to move at this tick.
    pub fn speed(&self) -> f32 {
        match *self {
            Self::AnchorSway { speed, .. }
            | Self::AirSwoop { speed, .. }
            | Self::StationaryGiant { speed, .. } => speed,
        }
    }

    /// Movement policy for the profile's authored route.
    pub fn frame_policy(&self) -> BossMovementFramePolicy {
        match *self {
            Self::AnchorSway {
                y_bob, y_frequency, ..
            } => {
                if y_bob.abs() <= f32::EPSILON && y_frequency.abs() <= f32::EPSILON {
                    BossMovementFramePolicy::WorldArenaLateral
                } else {
                    BossMovementFramePolicy::WorldArenaPlanar
                }
            }
            Self::StationaryGiant { .. } => BossMovementFramePolicy::WorldArenaLateral,
            Self::AirSwoop { .. } => BossMovementFramePolicy::WorldArenaPlanar,
        }
    }

    /// True when this movement profile is explicitly locked to an authored world-arena lateral
    /// lane. Macro Approach / Retreat can otherwise introduce a vertical component by steering
    /// toward the player's center or a retreat anchor.
    pub fn world_arena_lateral_only(&self) -> bool {
        self.frame_policy() == BossMovementFramePolicy::WorldArenaLateral
    }
}

/// One beat in a scripted boss attack timeline. Patterns built from these
/// steps give each boss a memorizable rhythm — explicit rest beats let the
/// player read the telegraph, react, and then learn the sequence over time.
/// Bosses without a scripted pattern fall back to the older
/// `attack_cooldown`-driven cycle through `BossBehaviorProfile::attacks`.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum BossPatternStep {
    /// Boss is winding up: telegraph volumes draw, no damage yet.
    Telegraph {
        profile: BossAttackProfile,
        duration: f32,
        /// BD3 — the authored anticipation. `#[serde(default)]`, so every
        /// pre-BD3 row parses unchanged. `None` means "this attack telegraphs by
        /// duration alone", which §3 rule 5 counts as *no telegraph identity*.
        #[serde(default)]
        telegraph: Option<TelegraphSpec>,
    },
    /// Hitbox is live: active volumes draw, contact damages the player.
    Strike {
        profile: BossAttackProfile,
        duration: f32,
    },
    /// No volume. Pure breathing room so the player can reposition or punish.
    Rest { duration: f32 },
    /// Select an arm with the current situation when the phase cursor reaches this step.
    /// Insert the selected arm's steps in the timeline. This step has zero duration.
    Select { table: Vec<WeightedArm> },
    /// BD1 — stance entry. Jump to the named stance's steps, remembering where
    /// to come back to. Zero duration. Reaching the end of a stance returns to the
    /// step after the `Stance` that entered it.
    Stance { id: String },
}

/// BD3 — the telegraph a player READS. `docs/planning/engine/boss-design.md`
/// §1: *"a `telegraph` presentation event on pattern/move rows (pose row, flash,
/// sfx cue — combat-model CM5's event channel) so anticipation is AUTHORED per
/// attack, and the validator (§3) can SEE it."*
///
/// The duration of a wind-up says how LONG the player has. This says what they
/// are looking at. §3 rule 5 — *"distinct attacks must differ in telegraph (pose
/// row OR cue)"* — is a statement about THIS type, and cannot be made about a
/// duration: two attacks that both wind up for 1.2 s are not thereby
/// distinguishable, and a fight in which every attack looks the same is
/// unreadable however generous its timings.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
pub struct TelegraphSpec {
    /// The animation row the boss holds while winding up. The strongest signal,
    /// because it is on screen the whole time.
    #[serde(default)]
    pub pose: Option<String>,
    /// A CM5 sfx cue id, played once on the telegraph's rising edge.
    #[serde(default)]
    pub cue: Option<String>,
    /// A CM5 vfx effect id, spawned once on the rising edge.
    #[serde(default)]
    pub vfx: Option<String>,
}

impl TelegraphSpec {
    /// Does this spec say anything at all? An all-`None` spec is authored noise
    /// and reads as absent — the validator treats it as no telegraph identity.
    pub fn is_authored(&self) -> bool {
        self.pose.is_some() || self.cue.is_some() || self.vfx.is_some()
    }

    /// §3 rule 5's IDENTITY: what makes this telegraph distinguishable from
    /// another. Two attacks may share a `vfx` flourish; they may not share both a
    /// pose and a cue, because then nothing on screen tells them apart.
    pub fn identity(&self) -> (Option<&str>, Option<&str>) {
        (self.pose.as_deref(), self.cue.as_deref())
    }
}

/// One arm of a [`BossPatternStep::Select`] table.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct WeightedArm {
    /// Relative weight among the ELIGIBLE arms. `<= 0` never wins.
    pub weight: f32,
    /// `None` = always eligible. `Some(bucket)` = eligible only while the bucket
    /// holds. A table whose arms are all ineligible resolves to nothing (the
    /// `Select` becomes zero beats), which is a legal, deliberate "do nothing here".
    #[serde(default)]
    pub when: Option<SituationBucket>,
    /// The sub-sequence spliced in when this arm wins. May itself contain
    /// `Select`/`Stance` steps; resolution recurses, depth-limited.
    pub steps: Vec<BossPatternStep>,
}

/// The CLOSED situation vocabulary a `Select` arm can gate on, computed from the
/// boss's existing context (`BossPatternContext`) — never from a private query.
///
/// Closed on purpose (`docs/planning/engine/boss-design.md` §1 BD1: *"No scripting
/// language — three enum arms"*). A bucket an authoring agent cannot name is a
/// bucket BD5's validator cannot reason about.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum SituationBucket {
    /// The target is within [`PLAYER_NEAR_PX`] of the boss.
    PlayerNear,
    /// The target is beyond [`PLAYER_NEAR_PX`].
    PlayerFar,
    /// The target is above the boss in the world frame (`+y` is down).
    PlayerAbove,
    /// The target is on the side the boss is NOT facing.
    PlayerBehind,
    /// The boss's own health fraction (`0..=1`) is below this.
    HpBelow(f32),
}

/// The near/far split, in world px. A per-game tuning number that lives here as a
/// const until a SECOND game needs a different one — grow, don't mint (§4b.3).
/// 220px is a little over two body-widths of the shipped bosses: close enough that
/// a sweep reaches, far enough that a rain has somewhere to land.
pub const PLAYER_NEAR_PX: f32 = 220.0;

/// What makes an [`InterruptRule`] fire.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum InterruptTrigger {
    /// The boss took at least `min_damage` in one tick.
    OnHitTaken { min_damage: i32 },
    /// The encounter just entered this phase (a rising edge, once per entry).
    OnPhaseEnter { phase: BossEncounterPhase },
    /// Every `every_s` seconds of pattern time.
    OnTimer { every_s: f32 },
    /// The boss's health is below this fraction (`0..=1`). It holds for as long
    /// as the health is there, so the rule's `cooldown_s` says how often.
    OnHpBelow { fraction: f32 },
}

/// A rule that yanks the boss out of its timeline and into a named stance.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct InterruptRule {
    pub on: InterruptTrigger,
    /// Minimum seconds between two firings of THIS rule. `0` means every chance.
    pub cooldown_s: f32,
    /// The stance id to enter. An id with no stance is a no-op and warns once at
    /// validation time (BD5); the ticker ignores it rather than panicking mid-fight.
    pub enter: String,
}

/// A full attack script for one boss phase. Loops when it reaches the end.
///
/// `stances` and `interrupts` are `#[serde(default)]`, so every existing
/// `boss_profiles.ron` row parses unchanged (byte-parity, as BD1's sketch
/// requires). A pattern with neither behaves exactly as it did before BD1.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct BossPattern {
    pub steps: Vec<BossPatternStep>,
    /// Named sub-sequences, entered via [`BossPatternStep::Stance`] or an
    /// [`InterruptRule`]. A `BTreeMap`, not the sketch's `HashMap`: the ticker
    /// only ever `get`s by id, but a validator and a trace both WALK it, and
    /// ADR 0023 bans std-hash iteration anywhere the sim can observe the order.
    #[serde(default)]
    pub stances: std::collections::BTreeMap<String, Vec<BossPatternStep>>,
    #[serde(default)]
    pub interrupts: Vec<InterruptRule>,
}

impl BossPattern {
    /// Total time of the phase's OWN steps, with control-flow steps counting zero
    /// and `Select` counting its heaviest arm — the worst case a designer should
    /// budget against. Stances are not included: they are entered, not scheduled.
    pub fn total_duration(&self) -> f32 {
        self.steps.iter().map(step_duration).sum()
    }

    /// Every step this phase can ever run, in authored order: its own steps,
    /// each `Select` arm's (recursively), then each stance's.
    ///
    /// ⛔ A walk of `steps` alone is a walk of what the phase runs UNCONDITIONALLY.
    /// The move-timing scans below used it, so a move authored only inside a
    /// `Select` arm had no move built for it: the arm won, its beats ran, and the
    /// boss stood still for their length (GNU-ton's buck/stomp choice, measured).
    pub fn every_step(&self) -> Vec<&BossPatternStep> {
        fn walk<'a>(steps: &'a [BossPatternStep], out: &mut Vec<&'a BossPatternStep>) {
            for step in steps {
                out.push(step);
                if let BossPatternStep::Select { table } = step {
                    for arm in table {
                        walk(&arm.steps, out);
                    }
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.steps, &mut out);
        for stance in self.stances.values() {
            walk(stance, &mut out);
        }
        out
    }
}

/// How a boss decides which attack hitbox is active each frame.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub enum BossAttackPattern {
    /// Rotate through `attacks`, each with the same rhythm.
    Cycle {
        attacks: Vec<BossAttackProfile>,
        /// The telegraph of each attack's move ([`BossPatternCfg::beats`]).
        windup_s: f32,
        /// The strike window of each attack's move.
        active_s: f32,
        /// The rest between a move's end and the next request. The rotation
        /// goes one attack on for each length of it.
        cooldown_s: f32,
    },
    /// Scripted timeline keyed off `BossEncounterPhase`. Each phase the boss
    /// attacks in carries its own ordered list of telegraph / strike / rest
    /// beats. The intro and the transition have none: the boss runs no move
    /// then, and its encounter and its conductor own those beats. An authored
    /// `intro` or `transition` is refused (`deny_unknown_fields`), so no field
    /// decides nothing.
    Scripted {
        phase1: BossPattern,
        phase2: BossPattern,
        enrage: BossPattern,
    },
}

impl BossAttackPattern {
    /// Each attack that the pattern strikes with, one time, in authored order.
    pub fn attacks(&self) -> Vec<BossAttackProfile> {
        let mut out: Vec<BossAttackProfile> = Vec::new();
        let mut push = |profile: &BossAttackProfile| {
            if !out.contains(profile) {
                out.push(profile.clone());
            }
        };
        match self {
            Self::Cycle { attacks, .. } => attacks.iter().for_each(push),
            Self::Scripted { phase1, phase2, enrage } => {
                for step in [phase1, phase2, enrage].into_iter().flat_map(BossPattern::every_step) {
                    if let BossPatternStep::Strike { profile, .. } = step {
                        push(profile);
                    }
                }
            }
        }
        out
    }

    /// This pattern with the shortest lengths a body can play. `least_active_s`
    /// is the game's shortest strike window.
    pub fn playable(mut self, least_active_s: f32) -> Self {
        if let Self::Cycle { windup_s, active_s, cooldown_s, .. } = &mut self {
            *windup_s = windup_s.max(0.01);
            *active_s = active_s.max(least_active_s).max(0.01);
            *cooldown_s = cooldown_s.max(0.05);
        }
        self
    }

    pub fn pattern_for(&self, phase: BossEncounterPhase) -> Option<&BossPattern> {
        match self {
            BossAttackPattern::Cycle { .. } => None,
            BossAttackPattern::Scripted { phase1, phase2, enrage } => match phase {
                BossEncounterPhase::Phase1 => Some(phase1),
                BossEncounterPhase::Phase2 => Some(phase2),
                BossEncounterPhase::Enrage => Some(enrage),
                // A boss runs no move in any other phase.
                _ => None,
            },
        }
    }
}

/// Attack hitbox identity emitted by a `BossPatternStep`. The concrete
/// world-space AABB for each profile is computed by
/// `BossRuntime::volumes_for(&BossAttackProfile)` because the math
/// reads boss pos / spawn / combat_size / is_gnu_ton; this enum is
/// pure data so the brain can pick a profile without touching the
/// runtime.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum BossAttackProfile {
    /// A body-mounted GEOMETRY strike. The `String` is the strike key (snake_case, e.g.
    /// `"floor_slam"`): it selects the move's body-local hitbox rects from the strike-geometry
    /// table — a built-in engine default (`floor_slam`, `side_sweep`, `full_body_pulse`,
    /// `wing_sweep`, `dive_lane`, `broadside`, `hand_slam`, `hand_sweep`, `head_descent`,
    /// `converging_shockwave`, `hazard_column`) OR the boss's RON `strike_geometry` override.
    /// Damage flows through the moveset's `HitVolume`s.
    Strike(String),
    /// A content-defined SPECIAL. The `String` is the technique key
    /// (snake_case, e.g. `"overfit_volley"`); a content-owned *Technique*
    /// recognizes it, reads its own params, and emits the effects. Damage
    /// routes through whatever that technique spawns (projectiles /
    /// World-anchored hitboxes / minions), so a `Special` carries no
    /// body-mounted geometry. A new game adds a boss special by registering a
    /// content technique under a new key — no edit to this enum. (The old
    /// per-boss `DebrisRain`/`MemorizedVolley`/… collapsed here earlier.)
    Special(String),
}

/// The engine's built-in geometry strike keys — the default strike-geometry
/// vocabulary a `BossAttackProfile::Strike` selects from. A move id in this set
/// is a geometry `Strike`; any other id is a content-technique `Special` (used
/// by [`BossAttackProfile::from_move_id`] to reconstruct a profile from a
/// content-free move id). The strike RECTS for these keys live in the
/// gameplay-core strike-geometry table; this crate holds only the key
/// vocabulary the brain authors against.
pub const BUILTIN_STRIKE_KEYS: &[&str] = &[
    "floor_slam",
    "side_sweep",
    "full_body_pulse",
    "wing_sweep",
    "dive_lane",
    "broadside",
    "hand_slam",
    "hand_sweep",
    "head_descent",
    "converging_shockwave",
    "hazard_column",
];

impl BossAttackProfile {
    /// True iff this profile is a content-Technique `Special`. Both variants
    /// run through the shared move timeline: specials sustain a typed effect,
    /// while geometry strikes carry body-mounted hitbox volumes.
    pub fn is_special(&self) -> bool {
        matches!(self, BossAttackProfile::Special(_))
    }

    /// The content technique key for a `Special` profile, else `None`.
    pub fn special_key(&self) -> Option<&str> {
        match self {
            BossAttackProfile::Special(key) => Some(key.as_str()),
            BossAttackProfile::Strike(_) => None,
        }
    }

    /// The moveset move id this profile binds to — its key (for BOTH a `Strike`
    /// and a `Special`, the id IS the key). The boss attack trigger
    /// (`trigger_boss_attack_moves`) looks the active profile's move up by this
    /// id, so EVERY boss strike (geometry AND special) runs through the SAME
    /// moveset runtime as an actor's swing (fable review §A1: the moveset is the
    /// boss's melee system too).
    pub fn move_id(&self) -> String {
        match self {
            BossAttackProfile::Strike(key) | BossAttackProfile::Special(key) => key.clone(),
        }
    }

    /// The inverse of [`move_id`](Self::move_id): recover the profile a live
    /// boss move belongs to from its move id. A key in [`BUILTIN_STRIKE_KEYS`]
    /// (the engine's default geometry vocabulary) is a `Strike`; any other id is
    /// a content-technique `Special(key)` (its move id IS the key). This lets a
    /// `BossAttackState` PROJECTION derive which profile a `MovePlayback`
    /// represents without threading the profile through the content-free move
    /// runtime.
    ///
    /// `from_move_id(p.move_id()) == p` for every profile whose key is a built-in
    /// strike or a non-colliding special (pinned by `move_id_round_trips`). A
    /// `Special` whose key happens to equal a built-in strike key resolves to the
    /// `Strike` — the same documented collision the old variant table had, which
    /// no content authors. (A wholly new content geometry key not in the built-in
    /// set projects as `Special` in the READ-MODEL only; its damage still flows
    /// through the authored `Strike` move, so this is cosmetic — refine if a game
    /// needs custom geometry keys visible in the projected telegraph.)
    ///
    /// A beat's move id ([`beat_move_id`]) names its profile before the `@`, so
    /// every move of one profile resolves to that profile.
    pub fn from_move_id(id: &str) -> BossAttackProfile {
        let id = id.split_once(BEAT_ID_MARK).map_or(id, |(key, _)| key);
        if BUILTIN_STRIKE_KEYS.contains(&id) {
            BossAttackProfile::Strike(id.to_string())
        } else {
            BossAttackProfile::Special(id.to_string())
        }
    }
}

/// The mark between a profile key and a beat's lengths in a move id.
pub const BEAT_ID_MARK: char = '@';

/// The move id of the beat `profile` winds up for `telegraph_s` and strikes
/// for `strike_s`: `key@<telegraph ms>+<strike ms>`. The first beat of a
/// profile in a pattern has the plain [`BossAttackProfile::move_id`] instead
/// (see [`BossPatternCfg::beats`]), so the trigger looks this id up first and
/// the plain id after it.
pub fn beat_move_id(profile: &BossAttackProfile, telegraph_s: f32, strike_s: f32) -> String {
    let ms = |s: f32| (s.max(0.0) * 1000.0).round() as u32;
    format!("{}{BEAT_ID_MARK}{}+{}", profile.move_id(), ms(telegraph_s), ms(strike_s))
}

/// One attack as a pattern authors it: a profile, the windup of the
/// `Telegraph` step before its `Strike` (zero for a bare `Strike`), and the
/// strike's length. One move is baked for each distinct beat, so each step
/// plays at its own authored lengths.
#[derive(Clone, Debug, PartialEq)]
pub struct BossBeat {
    pub profile: BossAttackProfile,
    pub telegraph_s: f32,
    pub strike_s: f32,
    /// The `Telegraph` step's authored anticipation, if it says anything.
    pub telegraph: Option<TelegraphSpec>,
    /// The move id: the plain profile key for the profile's first beat, else
    /// [`beat_move_id`].
    pub move_id: String,
}

impl BossBeat {
    /// A profile's first beat: its move id is the plain profile key.
    pub fn new(profile: BossAttackProfile, telegraph_s: f32, strike_s: f32, telegraph: Option<TelegraphSpec>) -> Self {
        let move_id = profile.move_id();
        Self {
            profile,
            telegraph_s,
            strike_s,
            telegraph,
            move_id,
        }
    }

    /// One first beat per `(profile, strike)` of a capability, each wound up for
    /// the length `windup` names (zero when it names none).
    pub fn of_capability(
        capability: &BossCapability,
        windup: &[(BossAttackProfile, f32, Option<TelegraphSpec>)],
    ) -> Vec<Self> {
        capability
            .specials
            .iter()
            .map(|(profile, strike_s)| {
                let (telegraph_s, spec) = windup
                    .iter()
                    .find(|(p, _, _)| p == profile)
                    .map_or((0.0, None), |(_, t, spec)| (*t, spec.clone()));
                Self::new(profile.clone(), telegraph_s, *strike_s, spec)
            })
            .collect()
    }
}

/// Free function used by both `BossPattern::total_duration` and the
/// brain's cursor advancement.
/// A step's authored duration. Control-flow steps (`Select`, `Stance`) take no
/// time; `Select` reports its HEAVIEST arm so `total_duration` is a worst-case
/// budget rather than a lie. The ticker never sees either — `resolve_timeline`
/// removes `Select` and `Stance` is consumed as a jump.
pub fn step_duration(step: &BossPatternStep) -> f32 {
    match step {
        BossPatternStep::Telegraph { duration, .. }
        | BossPatternStep::Strike { duration, .. }
        | BossPatternStep::Rest { duration } => *duration,
        BossPatternStep::Stance { .. } => 0.0,
        BossPatternStep::Select { table } => table
            .iter()
            .map(|arm| arm.steps.iter().map(step_duration).sum::<f32>())
            .fold(0.0, f32::max),
    }
}

// ===== Brain-template cfg / state =====

/// Scripted multi-phase boss policy. Built at spawn time from the
/// authored `BossBehaviorProfile`; the brain ticks the cursor and
/// emits per-tick intent against this cfg.
#[derive(Clone, Debug)]
pub struct BossPatternCfg {
    /// Engagement gating shared with every other state-machine brain.
    /// `0.0` means the brain is currently peaceful: its cursor still
    /// advances, but it emits no [`BossAttackIntent`].
    pub aggressiveness: f32,
    /// Encounter id (matches `boss_encounter::encounter_id_from_name`).
    /// Stays a `String` so the brain can pull straight from the
    /// existing registry instead of forcing a parallel id type.
    pub encounter_id: String,
    /// Pattern choice plus per-phase scripted steps, or `Cycle` for the classic
    /// roster rhythm. The brain owns the schedule.
    pub pattern: BossAttackPattern,
    /// Movement profile (anchor sway / air swoop / stationary giant).
    /// Tells the brain how to fill `frame.desired_vel` each tick.
    /// Used as the fallback for any phase whose dedicated override
    /// (`movement_phase2`, `movement_enrage`) is `None`.
    pub movement: BossMovementProfile,
    /// Per-phase movement overrides. `None` means "use `movement`
    /// during this phase." Lets a single boss escalate from a slow
    /// anchored sway in phase 1 to a wide AirSwoop in phase 2, or to
    /// a faster aggressive AnchorSway in enrage — without bloating
    /// `BossMovementProfile` itself into a phase-aware variant.
    pub movement_phase2: Option<BossMovementProfile>,
    pub movement_enrage: Option<BossMovementProfile>,
    /// World-space anchor the movement profile sways around. Captured
    /// from `BossRuntime::spawn` at spawn time so the brain doesn't
    /// have to query the runtime.
    pub spawn: ae::Vec2,
    /// Combat collision size (used for the soft world-bounds clamp on
    /// `desired_vel`). Captured from `BossRuntime::combat_size`.
    pub combat_size: ae::Vec2,
    /// Self-dodge horizontal amplitude (px). A boss that dodges its OWN
    /// strike adds a horizontal sway during the active window so it reads as
    /// "stepping aside to avoid its own experiment" (GNU-ton weaves out of its
    /// apple rain). Set to 0 for bosses that hold their ground. Authored as
    /// boss DATA (`BossBehaviorProfile::self_dodge`); the engine names no boss.
    pub self_dodge_amp: f32,
    /// Self-dodge horizontal frequency (Hz-ish, fed into a
    /// `sin(movement_timer * freq)` oscillator).
    pub self_dodge_freq: f32,
    /// Chase/engage/retreat macro tuning. Use
    /// [`BossMacroTuning::disabled`] for legacy behavior (boss
    /// stays in `Engage` permanently and movement = movement
    /// profile). Set non-zero thresholds to opt into the
    /// chase/retreat dance.
    pub macro_tuning: BossMacroTuning,
}

impl BossPatternCfg {
    /// Build a default cfg for testing — peaceful, empty pattern,
    /// stationary-giant movement. Call sites that need a real boss
    /// build their own from `BossBehaviorProfile` at spawn time.
    pub fn neutral_test() -> Self {
        Self {
            aggressiveness: 0.0,
            encounter_id: String::new(),
            pattern: BossAttackPattern::Cycle { attacks: Vec::new(), windup_s: 0.5, active_s: 0.2, cooldown_s: 0.5 },
            movement: BossMovementProfile::StationaryGiant {
                sway_amplitude: 0.0,
                sway_frequency: 0.0,
                speed: 0.0,
            },
            movement_phase2: None,
            movement_enrage: None,
            spawn: ae::Vec2::ZERO,
            combat_size: ae::Vec2::new(100.0, 100.0),
            self_dodge_amp: 0.0,
            self_dodge_freq: 0.0,
            macro_tuning: BossMacroTuning::disabled(),
        }
    }

    /// The boss body's authored special repertoire — the ordered,
    /// deduplicated list of `(profile, strike-window seconds)` this boss can
    /// perform, derived from its authored pattern. This is the boss's CAPABILITY
    /// (what its body can do when commanded), independent of the autonomous
    /// POLICY (the pattern schedule that chooses *when*). The scripted brain
    /// drives these profiles on its own timeline; a possessing human controller
    /// maps input onto the SAME list (unified-actors I2/I7: possession grants the
    /// body's full kit, nothing special-cased). Scripted bosses contribute their
    /// `Strike` profiles across every phase, and `Cycle` bosses their `attacks`.
    /// The strike window is the authored one, floored so a zero can't make a
    /// strike instant.
    pub fn special_repertoire(&self) -> Vec<(BossAttackProfile, f32)> {
        let mut out: Vec<(BossAttackProfile, f32)> = Vec::new();
        let mut push = |profile: &BossAttackProfile, duration: f32| {
            if !out.iter().any(|(p, _)| p == profile) {
                out.push((profile.clone(), duration.max(0.05)));
            }
        };
        match &self.pattern {
            BossAttackPattern::Cycle { attacks, active_s, .. } => {
                for profile in attacks {
                    push(profile, *active_s);
                }
            }
            BossAttackPattern::Scripted { phase1, phase2, enrage } => {
                for pattern in [phase1, phase2, enrage] {
                    for step in pattern.every_step() {
                        if let BossPatternStep::Strike { profile, duration } = step {
                            push(profile, *duration);
                        }
                    }
                }
            }
        }
        out
    }

    /// Every distinct beat this boss's pattern authors, in authored order (see
    /// [`BossBeat`]). A `Strike` step makes a beat with the `Telegraph` step just
    /// before it, when that step winds up the same profile. Two steps with the
    /// same profile and the same two lengths are one beat; the first one's
    /// anticipation is the beat's. `Cycle` bosses have one beat per rotation
    /// profile, with the cycle's windup and active lengths.
    ///
    /// The boss moveset bakes one move per beat, so the moves span the whole
    /// telegraph→strike as one timeline: a move's Active window opens at its
    /// beat's `telegraph_s` (E53).
    pub fn beats(&self) -> Vec<BossBeat> {
        let mut out: Vec<BossBeat> = Vec::new();
        let mut push = |profile: &BossAttackProfile, telegraph_s: f32, strike_s: f32, spec: Option<&TelegraphSpec>| {
            let strike_s = strike_s.max(0.05);
            let telegraph_s = telegraph_s.max(0.0);
            let same = |b: &BossBeat| b.profile == *profile;
            if out.iter().any(|b| same(b) && b.telegraph_s == telegraph_s && b.strike_s == strike_s) {
                return;
            }
            let move_id = if out.iter().any(same) {
                beat_move_id(profile, telegraph_s, strike_s)
            } else {
                profile.move_id()
            };
            out.push(BossBeat {
                profile: profile.clone(),
                telegraph_s,
                strike_s,
                telegraph: spec.filter(|s| s.is_authored()).cloned(),
                move_id,
            });
        };
        match &self.pattern {
            BossAttackPattern::Cycle { attacks, windup_s, active_s, .. } => {
                for profile in attacks {
                    push(profile, *windup_s, *active_s, None);
                }
            }
            BossAttackPattern::Scripted { phase1, phase2, enrage } => {
                for pattern in [phase1, phase2, enrage] {
                    let steps = pattern.every_step();
                    for (i, step) in steps.iter().enumerate() {
                        let BossPatternStep::Strike { profile, duration } = step else {
                            continue;
                        };
                        let windup = i.checked_sub(1).and_then(|before| match steps[before] {
                            BossPatternStep::Telegraph {
                                profile: wound,
                                duration,
                                telegraph,
                            } if wound == profile => Some((*duration, telegraph.as_ref())),
                            _ => None,
                        });
                        let (telegraph_s, spec) = windup.unwrap_or((0.0, None));
                        push(profile, telegraph_s, *duration, spec);
                    }
                }
            }
        }
        out
    }

    /// Pick the movement profile this cfg wants for the given
    /// encounter phase. Phases without a dedicated override fall
    /// back to the default `movement`. Dormant/Stagger/Death are
    /// non-attacking — the brain handles them upstream.
    pub fn movement_for_phase(&self, phase: BossEncounterPhase) -> &BossMovementProfile {
        match phase {
            BossEncounterPhase::Phase2 | BossEncounterPhase::Transition => {
                self.movement_phase2.as_ref().unwrap_or(&self.movement)
            }
            BossEncounterPhase::Enrage => self.movement_enrage.as_ref().unwrap_or(&self.movement),
            _ => &self.movement,
        }
    }
}

/// Per-actor cursor and clock state advanced by `tick_boss_pattern`.
/// Component-equivalent — held inside the `Brain::StateMachine(BossPattern{...})`
/// variant so brain swaps don't accidentally drop the cursor.
///
/// The cursor is durable simulation state. [`BossAttackIntent`] is only the
/// transient output cache required by the universal `Brain::tick` seam: the ECS
/// boss adapter copies it out each tick, and [`BossAttackState`] is projected
/// separately from the authoritative live move. The intent cache is therefore
/// deliberately omitted from rollback snapshots.
#[derive(Clone, Debug, Default)]
pub struct BossPatternState {
    /// Last encounter phase the brain ticked under. When the phase
    /// changes the brain resets the scripted cursor so a new phase's
    /// timeline begins at step 0 rather than mid-step. `None` until
    /// the first tick.
    pub last_phase: Option<BossEncounterPhase>,
    /// Cursor into the active scripted pattern's `steps`. Cycle-mode
    /// patterns leave this at 0.
    pub step_index: usize,
    /// Seconds spent in the current scripted step. Reset on step
    /// advance.
    pub step_elapsed: f32,
    /// Free-running clock the movement profile reads to seed its
    /// sin() oscillator. Advances by `dt` each tick the brain runs.
    pub movement_timer: f32,
    /// Free-running clock the cycle-mode pattern reads to pick which
    /// attack profile is current (`pattern_timer / cooldown_s`).
    /// Advances by `dt` each tick.
    pub pattern_timer: f32,
    /// Cycle-mode REST clock: seconds until the pattern requests its next
    /// attack, counting down only while no move is playing. This is decision
    /// policy (when to attack next) — the windup→strike timeline itself is the
    /// live move's own windows, observed back through
    /// [`BossPatternContext::live_attack`], never a parallel brain clock.
    /// Scripted patterns ignore it.
    pub cycle_rest_remaining: f32,
    /// High-level chase/engage/retreat state. Defaults to `Engage`.
    pub macro_state: BossMacroState,
    /// Seconds spent in the current `Engage` window. Reset to 0
    /// when a non-Engage state is exited; drives the periodic
    /// `engage_max_duration_s` retreat trigger.
    pub engage_timer: f32,
    /// Tiny deterministic RNG state used only by optional probabilistic
    /// idle attack gates. Zero means "seed from cfg on first roll."
    pub rng_seed: u64,
    /// Transient per-tick attack request emitted by `tick_boss_pattern`.
    /// This is not an execution timeline and is not snapshotted: the live move
    /// owns execution, while the ECS [`BossAttackState`] is projected from it.
    pub attack_intent: BossAttackIntent,

    // ── BD1: control flow ────────────────────────────────────────────────────
    /// The active steps. The cursor replaces each selection with its chosen
    /// steps. The phase's authored steps return when the cursor loops.
    pub timeline: Vec<BossPatternStep>,
    /// Where to come back to. Pushed on `Stance` entry or an interrupt; popped
    /// when the stance's timeline runs out. A stack, not a slot, so a stance may
    /// enter another stance without losing the way home.
    pub stance_stack: Vec<StanceReturn>,
    /// The stance the boss is inside, `None` at the phase's own timeline.
    pub stance: Option<String>,
    /// Seconds until each `interrupts[i]` may fire again. Parallel to the rule
    /// list; resized on phase change.
    pub interrupt_cooldowns: Vec<f32>,
    /// Seconds accumulated toward each `OnTimer` rule's `every_s`.
    pub interrupt_timers: Vec<f32>,
    /// The boss's HP as of the previous tick, so `OnHitTaken` can read the drop.
    pub last_hp: Option<i32>,
}

/// A saved cursor: where a `Stance` (or an interrupt) interrupted the timeline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StanceReturn {
    /// The timeline to restore.
    pub timeline: Vec<BossPatternStep>,
    /// The stance name that timeline belonged to (`None` = the phase's own).
    pub stance: Option<String>,
    /// The step to resume AT (already advanced past the `Stance` marker).
    pub step_index: usize,
    /// Elapsed within that step. An interrupt keeps it, so a boss yanked out of a
    /// telegraph resumes the telegraph where it left off rather than restarting.
    pub step_elapsed: f32,
}

/// High-level "what is the boss doing right now?" state, layered
/// over the scripted attack schedule. The schedule still ticks
/// independently; the macro state decides where the boss *wants*
/// to be in the arena so the fight has a chase/disengage rhythm:
///
/// - [`BossMacroState::Engage`] — default. Movement uses the per-phase
///   [`BossMovementProfile`].
/// - [`BossMacroState::Approach`] — boss closes distance to the player; movement
///   target = player position, speed scaled up. Triggered when the
///   player has run too far away or the boss has been in Engage
///   too long.
/// - [`BossMacroState::Retreat`] — boss pulls back from the player; movement
///   target = a retreat anchor on the opposite side of the arena.
///   Triggered when the player is too close (anti-cornering) or
///   periodically so the player sees the boss "prepare something"
///   and wants to chase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BossMacroState {
    Engage,
    Approach {
        remaining_s: f32,
    },
    Retreat {
        remaining_s: f32,
        retreat_pos: ae::Vec2,
    },
}

impl Default for BossMacroState {
    fn default() -> Self {
        Self::Engage
    }
}

impl BossMacroState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Engage => "engage",
            Self::Approach { .. } => "approach",
            Self::Retreat { .. } => "retreat",
        }
    }
}

/// Tuning knobs for the macro state machine. Held inside
/// [`BossPatternCfg`] so each boss can author its own
/// engagement-distance feel. Bosses that don't need a chase/retreat
/// dance leave these at the zero defaults — the state machine then
/// permanently stays in `Engage` and the legacy "always move via
/// movement profile" behavior holds.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct BossMacroTuning {
    /// Distance (px) below which the boss flees the player to
    /// avoid cornering. Set to 0 to disable the too-close trigger.
    pub too_close_distance: f32,
    /// Distance (px) above which the boss commits to chasing the
    /// player. Set to 0 to disable the too-far trigger.
    pub too_far_distance: f32,
    /// Target distance (px) the boss tries to settle at during
    /// Approach — once within this radius the boss returns to
    /// Engage.
    pub engage_distance: f32,
    /// Seconds the boss spends in Approach before automatically
    /// returning to Engage (cap so a player who keeps running
    /// doesn't keep the boss in chase forever).
    pub approach_duration_s: f32,
    /// Seconds the boss spends in Retreat. Long enough to feel like
    /// preparation; short enough that the player gets a real
    /// "chase" window before the next engage.
    pub retreat_duration_s: f32,
    /// Max seconds in Engage before the boss force-triggers a
    /// Retreat (the "preparing something" beat). 0 disables the
    /// periodic retreat.
    pub engage_max_duration_s: f32,
    /// Horizontal clearance (px) the brain preserves between the boss
    /// body and the nearest solid/blink-wall tile in the direction it
    /// wants to move. This is a brain-level intent clamp only; the
    /// kinematic sweep remains the hard authority downstream.
    #[serde(default = "default_front_wall_standoff")]
    pub front_wall_standoff: f32,
    /// Per-second chance that an idle scripted boss advances out of a
    /// Rest beat into its next attack once that Rest beat's minimum
    /// duration has elapsed. 0 keeps fully deterministic scripts.
    #[serde(default)]
    pub idle_attack_chance_per_second: f32,
    /// If true, Engage holds the current body position instead of
    /// returning to the movement profile's spawn/sway target. Useful
    /// for contact bosses whose macro layer is the only movement
    /// policy: Approach closes distance, Engage idles/fires in place.
    #[serde(default)]
    pub hold_position_while_engaged: bool,
    /// Multiplier applied to movement speed during Approach. > 1.0
    /// makes the boss commit visually to the chase.
    pub approach_speed_scale: f32,
    /// Multiplier applied to movement speed during Retreat. < 1.0
    /// makes the boss feel like it's pulling away deliberately.
    pub retreat_speed_scale: f32,
    /// How far (px) the boss retreats from the player along the
    /// player→boss axis. Larger = bigger retreat arc.
    pub retreat_distance: f32,
    /// If true, the boss suppresses Telegraph/Strike actions while
    /// Approach or Retreat is active. Useful for YHTBTR-style bosses
    /// that only choose idle/attack once they have reached their
    /// preferred standoff range.
    #[serde(default)]
    pub suppress_attacks_while_moving: bool,
}

fn default_front_wall_standoff() -> f32 {
    48.0
}

impl BossMacroTuning {
    /// Disabled tuning — the boss permanently stays in `Engage`.
    /// Returned for bosses that don't carry their own macro tuning
    /// so the existing fights don't change behavior.
    pub fn disabled() -> Self {
        Self {
            too_close_distance: 0.0,
            too_far_distance: 0.0,
            engage_distance: 0.0,
            approach_duration_s: 0.0,
            retreat_duration_s: 0.0,
            engage_max_duration_s: 0.0,
            front_wall_standoff: 0.0,
            idle_attack_chance_per_second: 0.0,
            hold_position_while_engaged: false,
            approach_speed_scale: 1.0,
            retreat_speed_scale: 1.0,
            retreat_distance: 0.0,
            suppress_attacks_while_moving: false,
        }
    }

    /// True iff this tuning has at least one transition trigger
    /// enabled. Used as the gate to skip the macro state machine
    /// entirely for bosses that opted out.
    pub fn is_enabled(&self) -> bool {
        self.too_close_distance > 0.0
            || self.too_far_distance > 0.0
            || self.engage_max_duration_s > 0.0
            || self.contact_chase_mode()
    }

    /// Contact bosses like Smirking Behemoth do not want a preferred
    /// distance ring: if they are not blocked and the player is not
    /// horizontally overlapping them yet, they should keep closing until
    /// collision stops them. This mode is intentionally opt-in through the
    /// existing macro knobs rather than a boss-id branch.
    pub fn contact_chase_mode(&self) -> bool {
        self.too_close_distance <= 0.0
            && self.approach_duration_s > 0.0
            && self.hold_position_while_engaged
    }
}

/// The brain's per-tick OBSERVATION of its own live attack move — stated by the
/// boss's encounter (`PatternSituation`) from the projected [`BossAttackState`] read-model (one
/// frame stale, deterministically). The move is the ONE execution timeline;
/// the brain reads it back instead of running a parallel windup/active clock:
/// cycle mode sustains its request through the observed windup (an intent that
/// vanishes mid-windup tells the trigger to abort) and starts its rest clock
/// when the observed move ends.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveBossAttack {
    /// The profile of the move currently playing.
    pub profile: BossAttackProfile,
    /// `true` once the move is inside its Active (strike) window — committed;
    /// `false` while it is still winding up.
    pub striking: bool,
}

/// What a `BossPattern` brain reads that a body's shared snapshot does not
/// carry, stated on the body by its encounter every tick before brains decide.
///
/// The common brain tick copies it onto the snapshot and names no kind of
/// body; the pattern is ticked by the same dispatch as every other brain.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct PatternSituation {
    /// The encounter's phase this tick.
    pub encounter_phase: BossEncounterPhase,
    /// The target's collision box (see [`BossPatternContext::target_body_size`]).
    pub target_body_size: ae::Vec2,
    /// The size of the live room the body is in.
    pub world_size: ae::Vec2,
    /// Distance to the first wall in the approach lane, if one is in probe range.
    pub front_wall_clearance: Option<f32>,
    /// The body's live HP pool.
    pub hp_current: i32,
    pub hp_max: i32,
    /// The live attack move it observes (see [`LiveBossAttack`]).
    pub live_attack: Option<LiveBossAttack>,
}

/// Per-tick read-only inputs to `tick_boss_pattern`, built from the shared
/// snapshot and the encounter's [`PatternSituation`].
#[derive(Default, Clone, Debug)]
pub struct BossPatternContext {
    /// The boss's current phase. It controls pattern selection and `is_attacking()`.
    pub encounter_phase: BossEncounterPhase,
    /// Boss's current authoritative world position. Read by the
    /// movement profile's velocity computation.
    pub actor_pos: ae::Vec2,
    /// Target position the boss is interested in (typically the
    /// primary player). Drives the movement profile's chase math.
    pub target_pos: ae::Vec2,
    /// The TARGET body's COLLISION box, centred on [`Self::target_pos`].
    /// Together with the boss's own [`BossPatternCfg::combat_size`] — also a
    /// collision extent — it is what makes *body contact* a fact about two
    /// bodies rather than about two points.
    ///
    /// COLLISION, not the coarse footprint, and the two genuinely differ. The caller must read
    /// the size the movement seam sweeps (`BodyKinematics::size`), NOT the published `CenteredAabb`
    /// — that box is the coarse hurtbox footprint, and for a boss it is deliberately the much
    /// larger `BodyEnvelope` render envelope (the AJ5.1 envelope split).
    ///
    /// It is not an "unknown" — there is no second rule.
    pub target_body_size: ae::Vec2,
    /// World size (px). Used for the soft `desired_vel` clamp so the
    /// brain doesn't ask the boss to walk off the map. Real collision
    /// is still enforced by `step_motion` downstream.
    pub world_size: ae::Vec2,
    /// Distance from the boss body to the first blocking wall tile in
    /// the horizontal direction of the player, if one is in probe range.
    /// `None` means the approach lane is clear for this tick.
    pub front_wall_clearance: Option<f32>,
    /// Scaled sim dt for this tick. The cursor + clocks all advance
    /// by this value.
    pub dt: f32,
    /// The boss's own facing (`+1` right, `-1` left). BD1's
    /// [`SituationBucket::PlayerBehind`] reads it; `0.0` means "no opinion", and
    /// the bucket then never holds.
    pub actor_facing: f32,
    /// Half the side extent of the body that turns when this boss turns — its
    /// own collision box, or its mount's when it rides one that mirrors. The boss faces its
    /// target by [`crate::brain::face_toward`] with this band. `0.0` (the
    /// default) leaves the minimum band.
    pub actor_half_width: f32,
    /// The boss's live HP. BD1's [`SituationBucket::HpBelow`] reads the fraction,
    /// and [`InterruptTrigger::OnHitTaken`] reads the DROP since last tick — which
    /// the brain remembers itself (`BossPatternState::last_hp`) rather than asking
    /// the damage system for a per-tick channel that does not exist. A boss's own
    /// health is the only evidence of a hit it actually needs.
    pub hp_current: i32,
    pub hp_max: i32,
    /// The boss's live attack move, observed from the projected
    /// [`BossAttackState`] read-model (see [`LiveBossAttack`]). `None` when no
    /// move is playing — including on the universal snapshot tick path, which
    /// runs Dormant and never attacks.
    pub live_attack: Option<LiveBossAttack>,
}

impl BossPatternContext {
    /// `hp_current / hp_max`, clamped to `0..=1`. `1.0` when max is unknown, so a
    /// context that never learned the boss's health never trips `HpBelow`.
    pub fn hp_frac(&self) -> f32 {
        if self.hp_max <= 0 {
            return 1.0;
        }
        (self.hp_current as f32 / self.hp_max as f32).clamp(0.0, 1.0)
    }
}

/// Read-model projection of the authoritative live boss move. Written only by
/// the move-projection system; read by rendering, animation, geometry, and damage
/// consumers. The brain emits [`BossAttackIntent`] instead of writing this timing
/// state directly.
#[derive(Component, Clone, Debug, Default)]
pub struct BossAttackState {
    /// The center and half size of each ground warning for the next decision.
    pub warnings: Vec<(ae::Vec2, ae::Vec2)>,
    /// `Some(profile)` while the live move is in its telegraph/windup window;
    /// `None` outside that window.
    pub telegraph_profile: Option<BossAttackProfile>,
    /// Seconds left in the current telegraph window. `0.0` when no
    /// telegraph is active.
    pub telegraph_remaining: f32,
    /// Seconds elapsed in the current attack pose while telegraphing.
    /// Consumers use this to sample sprite-authored per-frame
    /// hit/hurt boxes without depending on presentation components.
    pub telegraph_elapsed: f32,
    /// `Some(profile)` while the live move is in its active strike window;
    /// `None` outside that window.
    pub active_profile: Option<BossAttackProfile>,
    /// Seconds left in the current strike window. `0.0` when no
    /// strike is active.
    pub active_remaining: f32,
    /// Seconds elapsed in the current attack pose while striking. If
    /// the immediately-preceding scripted step was a Telegraph for
    /// the same profile, that telegraph duration is included so a
    /// non-looping visual row and its gameplay boxes stay continuous
    /// across Telegraph -> Strike.
    pub active_elapsed: f32,
}

/// The boss's per-frame ATTACK INTENT — which profile it WANTS to fire this
/// frame, written by whatever drives the body (the autonomous `BossPattern` brain
/// or a possessing controller) and read by `trigger_boss_attack_moves` to START
/// the matching moveset move.
///
/// This is the INTENT half of the fable-review §A1 intent/projection split: the
/// trigger reads its intent from HERE, so [`BossAttackState`] is free to become a
/// pure PROJECTION of the live `MovePlayback` (`project_boss_attack_state_from_move`)
/// rather than doubling as both the brain's intent signal AND the read-model. A
/// `Telegraph` step sets `telegraph_profile` (play the move from its windup); a
/// `Strike`/possession step with no telegraph sets `active_profile` (start at the
/// strike edge). Cleared when the driver has no attack intent this frame.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct BossAttackIntent {
    /// The profile whose move should play FROM ITS WINDUP (a telegraph edge).
    pub telegraph_profile: Option<BossAttackProfile>,
    /// The profile whose move should start AT THE STRIKE (no telegraph — a
    /// possession press or a `tel = 0` path).
    pub active_profile: Option<BossAttackProfile>,
    /// The beat's authored windup and strike lengths (see [`BossBeat`]): the
    /// trigger plays the move baked for them. Zero for a possession press,
    /// which plays the profile's first beat.
    pub telegraph_s: f32,
    pub strike_s: f32,
}

impl BossAttackIntent {
    /// Clear both intents — the driver wants no attack this frame.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

impl BossAttackState {
    /// Clear every field — used when a boss enters a non-attacking
    /// phase (Dormant / Stagger / Death).
    pub fn clear(&mut self) {
        self.warnings.clear();
        self.telegraph_profile = None;
        self.telegraph_remaining = 0.0;
        self.telegraph_elapsed = 0.0;
        self.active_profile = None;
        self.active_remaining = 0.0;
        self.active_elapsed = 0.0;
    }
}

/// The boss body's authored action repertoire — its CAPABILITY, persisted as a
/// component (not brain state) so it survives a brain swap. When a human
/// possesses a boss, its `Brain::StateMachine(BossPattern{..})` is transferred
/// away and stashed for restore; the pattern cfg is no longer reachable from the
/// boss tick, but this component keeps the boss's special list in scope so the
/// controller can still command the body's authored moves.
///
/// This is the boss analogue of an actor's `ActionSet`: capability is body data,
/// the brain is policy. Populated at spawn from
/// [`BossPatternCfg::special_repertoire`]; both the autonomous pattern and a
/// possessing controller drive the same profiles.
#[derive(Component, Clone, Debug, Default)]
pub struct BossCapability {
    /// `(profile, strike-window seconds)`, in first-seen order from the authored
    /// pattern. Empty for a boss with no authored strikes → possession maps to a
    /// no-op (the body simply has no special to command).
    pub specials: Vec<(BossAttackProfile, f32)>,
}

impl BossCapability {
    /// Derive the repertoire from a boss pattern cfg (call at spawn).
    pub fn from_cfg(cfg: &BossPatternCfg) -> Self {
        Self {
            specials: cfg.special_repertoire(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.specials.is_empty()
    }

    /// The move mapped to a controller "slot": `0` = attack / primary, wrapping
    /// around the repertoire so a boss with one move maps every control to it.
    /// `None` iff the boss authors no strikes.
    pub fn slot(&self, index: usize) -> Option<&(BossAttackProfile, f32)> {
        if self.specials.is_empty() {
            None
        } else {
            self.specials.get(index % self.specials.len())
        }
    }

    /// The boss's SIGNATURE special: the first content-technique `Special` profile
    /// in the repertoire (e.g. `echo_fan` / `apple_rain` / `overfit_volley`),
    /// regardless of where it sits among the geometry strikes. The possession
    /// special-button maps here so it fires a real boss special. `None` if the
    /// boss authors no content special (only geometry strikes).
    pub fn signature_special(&self) -> Option<&(BossAttackProfile, f32)> {
        self.specials.iter().find(|(p, _)| p.is_special())
    }
}

// ===== WHAT LEFT, AND WHY THIS FILE IS ALL THAT STAYED =====
//
// ⭐⭐ THE BEHAVIOUR IS `ambition_boss_encounter::pattern` NOW (D168, 2026-08-27):
// the tick, the control flow, the validator, the seeds and the profile. This
// crate is the FLOOR — it owns what a character is — and boss thinking is the
// boss domain's own business, in the crate that already re-exported this
// module's `profile` and already read `boss_pattern_state()`.
//
// ⭐ WHAT COULD NOT GO is everything above: `Brain`'s snapshot encoder is bound
// to this crate by the orphan rule and `ambition_boss_encounter` depends on this
// crate, so the six types the encoder reads — and `BossEncounterPhase`, which
// `BrainSnapshot` names by value — are pinned here permanently.
//
// ⚠ AND THE SPLIT NEEDED NO PREPARATORY SLICE, unlike smash and fighter: the
// data and the behaviour were ALREADY separate files. The only line coupling
// them was `pub use tick::*`, a glob over a module with one public item.

/// Where the boss is in the encounter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BossEncounterPhase {
    #[default]
    Dormant,
    /// Pre-fight intro: title card, boss roar, camera-pan.
    Intro,
    /// First phase of attacks.
    Phase1,
    /// Brief transition between Phase1 and Phase2 — boss is
    /// invulnerable, plays a tell. Patterns from neither phase fire.
    Transition,
    /// Second phase of attacks (faster patterns, more variety).
    Phase2,
    /// Boss is staggered and vulnerable to a punish window. Triggered by hitting a stagger HP
    /// threshold.
    Stagger,
    /// Final low-HP phase: tighter, faster patterns. Visible "enraged"
    /// presentation cue.
    Enrage,
    /// Boss is dead, playing outro logic.
    Death,
}

impl BossEncounterPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dormant => "dormant",
            Self::Intro => "intro",
            Self::Phase1 => "phase1",
            Self::Transition => "transition",
            Self::Phase2 => "phase2",
            Self::Stagger => "stagger",
            Self::Enrage => "enrage",
            Self::Death => "death",
        }
    }

    pub fn boss_invulnerable(self) -> bool {
        matches!(
            self,
            Self::Dormant | Self::Intro | Self::Transition | Self::Death
        )
    }

    /// True while the boss should be running its attack patterns.
    /// Stagger is not an attacking phase.
    pub fn is_attacking(self) -> bool {
        matches!(self, Self::Phase1 | Self::Phase2 | Self::Enrage)
    }
}
