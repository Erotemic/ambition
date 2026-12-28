//! Universal brain interface.
//!
//! See `brain/README.md`, `docs/systems/actors-brains-and-character-content.md`, and
//! `docs/recipes/extending-brains-and-action-sets.md` for the full navigation map
//! and extension recipe.
//!
//! Every controllable actor carries a [`Brain`]. Each tick the brain reads a
//! [`BrainSnapshot`] and writes intent into
//! [`crate::actor::control::ActorControlFrame`]. Simulation code then consumes
//! that frame uniformly for players, NPCs, enemies, bosses, and future learned
//! or remote policies.
//!
//! Per-entity variety lives in [`ActionSet`]: the brain emits abstract intent
//! such as "melee pressed", and the action set resolves it into the concrete
//! effect for that actor. The resolver emits one [`ActorActionMessage`] per
//! resolved [`action_set::ActionRequest`].

pub mod action_set;
pub mod attack_kit;
pub mod boss_pattern;
/// The advanced fighter brain (fighter-brain.md): L1's situation classifier today.
pub mod dummy;
pub mod fighter;
pub mod player;
pub mod profile;
pub mod smash;
pub mod snapshot;
pub mod state_machine;

// Re-exports are the brain module's public surface. Some action-spec variants
// are not exercised by every current consumer in every build target.
#[allow(unused_imports)]
pub use action_set::{
    held_item_by_id, held_item_ids, HeldItemId, resolve as resolve_action_requests, ActionRequest, ActionSet,
    BatterSpec, BiteSpec, DetonateSpec, HeldItemSpec, HeldUseBehavior, LungeSpec, MeleeActionSpec, RiffSpec, MoveStyleSpec,
    ProjectileFlight, PunchSpec, RangedActionSpec, RangedCharge, RangedCommitment, RangedExecution,
    SlamSpec, SpecialActionSpec, SwipeSpec,
};
pub use ambition_entity_catalog::{BrainProfileId, BrainProfileRef};
#[allow(unused_imports)]
pub use boss_pattern::{
    BossAttackIntent, BossAttackPattern, BossAttackProfile, BossAttackState, BossCapability,
    BossEncounterPhase, BossMacroState, BossMacroTuning, BossMovementFramePolicy,
    BossMovementProfile, BossPattern, BossPatternCfg, BossPatternContext, BossPatternState,
    BossPatternStep, LiveBossAttack,
};
#[allow(unused_imports)]
pub use player::tick_player_brain;
pub use profile::AuthoredBrainOverride;
pub use profile::{BrainProfile, Counter, CounterVerb, Footsies, MeleeTactics, RangedVolley, SmashBase, VolleyAim};
#[allow(unused_imports)]
// ⛔ THE DATA ONLY. `CrowdingSignal`, `ObservationFrame`, `SpecificAction` and
// `TerrainAwareness` went with the behaviour to `ambition_platformer2d::combat::brain::smash`
// — they are the stages' own vocabulary, not the enum's. What stays is what
// `StateMachineCfg::Smash` names by value and what the snapshot encoder reads.
pub use smash::{BroadMode, DifficultyProfile, SmashCfg, SmashState};
#[allow(unused_imports)]
pub use snapshot::{face_toward, BrainSnapshot, GuardFact, OwnMoveFact, RouteStep, MIN_TURN_BAND};
#[allow(unused_imports)]
pub use state_machine::{
    tick_simple_state_machine, AuthoredWorldPatrolLane, ChargeCrashCfg, ChargeCrashState,
    MeleeBruteCfg, MeleeBruteState, PatrolCfg, PatrolState, SkirmisherCfg, SkirmisherState,
    SniperCfg, SniperState, StateMachineCfg, STAND_TURN_MAX_HALF_WIDTH, WandererCfg, NPC_PATROL_SPEED,
};

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use bevy::prelude::*;

/// Autonomous policy attached to an actor.
///
/// Driver identity lives in [`crate::control::DrivingParticipant`]; possession
/// does not replace the actor's brain. Enum dispatch keeps per-tick policy
/// selection to a direct match rather than trait-object dispatch.
///
/// A brain remembers what it has seen, so the memory is built with it.
#[derive(Component, Clone, Debug)]
#[require(crate::perception::PerceptionMemory)]
pub enum Brain {
    /// Pre-canned AI policy template. The variant carries both the
    /// cfg (tuning) and the per-actor runtime state.
    StateMachine(StateMachineCfg),
}

/// Questions for the current decision and facts needed by a retained leg.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NavigationRequest {
    pub method: ae::navigation::NavigationMethod,
    pub preferred_landing_margin: f32,
    pub local_trip_min_px: Option<f32>,
    pub next_leg: Option<ae::Vec2>,
    pub destination_seed: Option<u64>,
    pub approach: ApproachDemand,
    pub following_leg: bool,
    pub failed_task_goal: Option<(ae::navigation::NavigationTask, ae::Vec2)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ApproachDemand {
    #[default]
    None,
    /// The brain can look at or greet a nearby actor during rest.
    Nearby(f32),
    /// The brain can use an approach for its next destination.
    Any,
    /// The brain asks for an approach to its selected combat target.
    CombatTarget,
}

/// A beat a brain holds that is heard as well as seen ([`Brain::beat`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrainBeat {
    /// It stands and looks at a foe it has just seen.
    Notice,
    /// It winds up an attack its brain times.
    Tell,
}

impl Brain {
    /// Forget the foe, so that the next sight of it is noticed again: a body
    /// that comes back from the dead.
    pub fn forget_foe(&mut self) {
        if let Brain::StateMachine(StateMachineCfg::MeleeBrute { state, .. }) = self {
            *state = Default::default();
        }
    }

    /// It stands and looks at a foe it has just seen (a brute's, a flyer's or
    /// a skirmisher's [`MeleeTactics::notice_s`], a fighter's engagement): its sheet's
    /// `notice` row is drawn.
    pub fn is_noticing(&self) -> bool {
        match self {
            Brain::StateMachine(StateMachineCfg::MeleeBrute { state, .. }) => state.is_noticing(),
            Brain::StateMachine(StateMachineCfg::Aerial { state, .. }) => state.is_noticing(),
            Brain::StateMachine(StateMachineCfg::Fighter { state, .. }) => state.is_noticing(),
            Brain::StateMachine(StateMachineCfg::Skirmisher { state, .. }) => state.is_noticing(),
            _ => false,
        }
    }

    /// How long a flyer has looked at the foe it has just seen, so that its
    /// `notice` row starts with the beat. `None` for the other brains.
    pub fn notice_elapsed(&self) -> Option<f32> {
        match self {
            Brain::StateMachine(StateMachineCfg::Aerial { cfg, state }) if state.is_noticing() => Some((cfg.notice_s - state.noticing).max(0.0)),
            _ => None,
        }
    }

    /// A flyer that hunts keeps still on its perch and has seen nobody. Its
    /// sheet's `perch` row is drawn: a thing on a shelf that is not what it
    /// seems.
    pub fn is_perched(&self) -> bool {
        matches!(self, Brain::StateMachine(StateMachineCfg::Aerial { cfg, state })
            if cfg.aggressiveness > 0.0 && cfg.roam_radius == 0.0 && state.phase == state_machine::AerialPhase::Perch)
    }

    /// It winds up an attack its brain times, not its move: a skirmisher's
    /// volley ([`RangedVolley::windup_s`]), a flyer's tell before its dive
    /// ([`MeleeTactics::dive_tell_s`]). Its sheet's `windup` row is drawn.
    pub fn is_winding_up(&self) -> bool {
        match self {
            Brain::StateMachine(StateMachineCfg::Skirmisher { state, .. }) => {
                matches!(state.volley_phase, state_machine::RangedVolleyPhase::Windup { .. })
            }
            Brain::StateMachine(StateMachineCfg::Aerial { state, .. }) => {
                state.phase == state_machine::AerialPhase::Dive && state.mode == crate::actor::ai::CharacterAiMode::Telegraph
            }
            Brain::StateMachine(StateMachineCfg::ChargeCrash { state, .. }) => state.windup_remaining > 0.0,
            _ => false,
        }
    }

    /// Time since this ranged volley locked its aim.
    pub fn ranged_windup_elapsed(&self) -> Option<f32> {
        let Self::StateMachine(StateMachineCfg::Skirmisher { cfg, state, .. }) = self else {
            return None;
        };
        let state_machine::RangedVolleyPhase::Windup { remaining, .. } = state.volley_phase else {
            return None;
        };
        Some((cfg.ranged_volley?.windup_s - remaining).max(0.0))
    }

    /// The beat it holds now that a creature voices: its notice, else a
    /// windup its brain times ([`Self::is_winding_up`]). A beat that begins on
    /// a tick plays the creature's cue for it (its catalog `cues`).
    pub fn beat(&self) -> Option<BrainBeat> {
        if self.is_noticing() {
            Some(BrainBeat::Notice)
        } else if self.is_winding_up() {
            Some(BrainBeat::Tell)
        } else {
            None
        }
    }

    /// Construct a `Brain::StateMachine(StandStill)`. Used by spawn
    /// sites that want a no-op AI brain (sandbags, dialogue-only
    /// NPCs).
    /// What perception this brain needs supplied (ADR 0034).
    ///
    /// ⚠ A possessed body's brain is masked by a transient controller, but the
    /// CONFIG this reads is rollback state either way, so two peers gate
    /// identically.
    pub fn perception_requirement(&self) -> crate::perception::PerceptionRequirement {
        let Self::StateMachine(sm) = self;
        sm.perception_requirement()
    }

    /// Control that the brain can emit without preparing a decision snapshot.
    pub fn fixed_control(&self) -> Option<crate::actor::control::ActorControlFrame> {
        let Self::StateMachine(sm) = self;
        sm.fixed_control()
    }

    /// A committed pursuit leg can use the actor's current belief.
    pub fn retains_target_belief(&self) -> bool {
        matches!(self, Self::StateMachine(StateMachineCfg::MeleeBrute { cfg, state })
            if cfg.navigates && state.nav.committed())
    }

    /// Whether the body turns to face whoever talks to it
    /// ([`StateMachineCfg::turns_to_talk`]).
    pub fn turns_to_talk(&self) -> bool {
        let Self::StateMachine(sm) = self;
        sm.turns_to_talk()
    }

    pub fn stand_still() -> Self {
        Self::StateMachine(StateMachineCfg::StandStill)
    }

    /// Construct a peaceful NPC patrol brain at the given spawn
    /// position. Convenience wrapper for the spawn-time mapping.
    pub fn npc_patrol(spawn_x: f32, radius: f32) -> Self {
        let mut cfg = PatrolCfg::NPC_DEFAULT;
        cfg.lane = AuthoredWorldPatrolLane::new(spawn_x, radius);
        Self::StateMachine(StateMachineCfg::Patrol {
            cfg,
            state: PatrolState::default(),
        })
    }

    // ⛔⛔ `Brain::tick` AND `Brain::tick_with_actions` ARE GONE (cite-ok), and their
    // absence is the point. They were a match over every variant, so behaviour
    // placement followed the enum: three of the twelve arms are platform-fighter
    // and boss thinking whose destination is a crate ABOVE this one, and a
    // dispatcher living here could never call upward (D168).
    //
    // ⚠ the three arms are 5,399 lines with tests — fighter 3,596, boss_pattern
    // 1,218, smash 585 — and the argument does not depend on the figure: a
    // dispatcher here cannot call upward at any size. ⛔ so do not price the
    // carve from a number in a comment; measure it.
    //
    // ⭐ THE SPLIT, not a move. `state_machine::tick_simple_state_machine`
    // answers the nine ordinary NPC arms — this crate's own business — and says
    // so; the composition that owns the whole set dispatches the other three.
    // That is `ambition_platformer2d_actor::brain_tick`, which already
    // depends on every candidate destination and is in every capability closure
    // anyway.
    //
    // ⚠ measured before doing it: this crate had ZERO production callers of
    // either method. It was an inherent method by habit, not by need.

    /// Is this brain currently hostile? Debug tooling / "is this
    /// actor a threat right now" queries use this. State-machine
    /// brains delegate to their cfg.
    ///
    ///  this answers a question about a POLICY. Whether a body a person is
    /// driving is a threat is a question about the person, and the honest place
    /// to ask it is [`crate::control::DrivingParticipant`] on the body — a driven body's
    /// autonomous policy has no opinion about what its driver is about to do.
    pub fn is_hostile(&self) -> bool {
        match self {
            Brain::StateMachine(cfg) => cfg.is_hostile(),
        }
    }

    /// Read-only access to the actor's `BossPatternState` if this is
    /// a `BossPattern` brain. Returns `None` for every other brain
    /// backend. Convenience for presentation / debug code that needs
    /// the brain's `pattern_timer` clock without match-deconstructing
    /// the variant by hand.
    pub fn boss_pattern_state(&self) -> Option<&boss_pattern::BossPatternState> {
        match self {
            Brain::StateMachine(StateMachineCfg::BossPattern { state, .. }) => Some(state),
            _ => None,
        }
    }

    /// Mutable access to the actor's `BossPatternState`. For
    /// `ambition_platformer2d_runtime::rollback`, which rewinds the boss's clocks, its step
    /// cursor, and its `rng_seed` — see `SnapshotCursor for Brain`.
    pub fn boss_pattern_state_mut(&mut self) -> Option<&mut boss_pattern::BossPatternState> {
        match self {
            Brain::StateMachine(StateMachineCfg::BossPattern { state, .. }) => Some(state),
            _ => None,
        }
    }

    /// What this brain asks of the navigation advisor, when it is a brain
    /// that navigates; `None` for a brain that does not. The advisor reads it
    /// to know which bodies to advise, and for what.
    pub fn navigation_request(&self, dt: f32, grounded: bool) -> Option<NavigationRequest> {
        match self {
            Brain::StateMachine(StateMachineCfg::Roam { cfg, state }) => {
                let idle = state.nav.goal.is_none();
                let now = state.clock + dt;
                let due = idle && grounded && now >= state.until
                    && (state.picks != 0 || state.until != 0.0);
                let nearby = cfg.notice_radius.max(if grounded { cfg.greet_within } else { 0.0 });
                Some(NavigationRequest {
                    method: cfg.navigation,
                    preferred_landing_margin: cfg.preferred_landing_margin,
                    local_trip_min_px: cfg.local_trip_min_px,
                    next_leg: state.nav.needs_route(),
                    destination_seed: due.then_some(state.picks as u64),
                    approach: if due && (cfg.company > 0.0 || cfg.stay_within > 0.0) {
                        ApproachDemand::Any
                    } else if idle && nearby > 0.0 && now >= state.look_again_at {
                        ApproachDemand::Nearby(nearby)
                    } else {
                        ApproachDemand::None
                    },
                    following_leg: state.nav.leg.is_some(),
                    failed_task_goal: state.task.zip(state.nav.failed_goal()),
                })
            }
            Brain::StateMachine(StateMachineCfg::MeleeBrute { cfg, state }) if cfg.navigates => {
                Some(NavigationRequest {
                    next_leg: state.nav.needs_route(),
                    approach: if state.nav.leg.is_some() { ApproachDemand::None } else { ApproachDemand::CombatTarget },
                    following_leg: state.nav.leg.is_some(),
                    ..NavigationRequest::default()
                })
            }
            Brain::StateMachine(_) => None,
        }
    }

    /// The pace (px/s) the brain walks to a place far away: a roamer's trot,
    /// or `None` when it runs at the body's top speed (a roamer at play) or
    /// is not a roamer. A journey's unseen legs are estimated at it, so a
    /// traveler is not faster unseen than seen.
    pub fn travel_pace(&self) -> Option<f32> {
        match self {
            Brain::StateMachine(StateMachineCfg::Roam { cfg, .. }) if cfg.playful < 1.0 && cfg.trot_speed > 0.0 => {
                Some(cfg.trot_speed)
            }
            Brain::StateMachine(_) => None,
        }
    }

    /// The current goal, including while the follower has a leg.
    pub fn navigation_goal(&self) -> Option<ae::Vec2> {
        match self {
            Brain::StateMachine(StateMachineCfg::Roam { state, .. }) => state.nav.goal,
            Brain::StateMachine(StateMachineCfg::MeleeBrute { state, .. }) => state.nav.goal,
            Brain::StateMachine(_) => None,
        }
    }

    /// Where the body walks to before its next maneuver, or on a walk its end.
    /// `None` while it has no leg or is past that point.
    pub fn leg_approach(&self) -> Option<ae::Vec2> {
        let nav = match self {
            Brain::StateMachine(StateMachineCfg::Roam { state, .. }) => &state.nav,
            Brain::StateMachine(StateMachineCfg::MeleeBrute { state, .. }) => &state.nav,
            Brain::StateMachine(_) => return None,
        };
        nav.leg.as_ref().filter(|_| nav.phase == ae::navigation::LegPhase::Approach).map(ae::navigation::approach_point)
    }

    /// Short label for this brain backend — useful in debug overlays
    /// and trace dumps. Single word per backend.
    pub fn label(&self) -> &'static str {
        match self {
            Brain::StateMachine(cfg) => match cfg {
                StateMachineCfg::StandStill => "stand_still",
                StateMachineCfg::TurnToVisitors => "turn_to_visitors",
                StateMachineCfg::Dummy { .. } => "dummy",
                StateMachineCfg::Patrol { .. } => "patrol",
                StateMachineCfg::Wanderer { .. } => "wanderer",
                StateMachineCfg::MeleeBrute { .. } => "melee_brute",
                StateMachineCfg::Skirmisher { .. } => "skirmisher",
                StateMachineCfg::Sniper { .. } => "sniper",
                StateMachineCfg::ChargeCrash { .. } => "charge_crash",
                StateMachineCfg::BossPattern { .. } => "boss_pattern",
                StateMachineCfg::Smash { .. } => "smash",
                StateMachineCfg::Fighter { .. } => "fighter",
                StateMachineCfg::Aerial { .. } => "aerial",
                StateMachineCfg::Roam { .. } => "roam",
            },
        }
    }

    /// Two brains share the same AUTHORED configuration iff they are the same
    /// variant with equal immutable tuning — ignoring mutable runtime state
    /// (patrol/skirmisher cursors, boss/smash clocks and history). This is
    /// finer-grained than [`label`](Self::label): `wanderer_slow` and
    /// `wanderer_fast` both label as `"wanderer"` but differ here.
    ///
    /// Snapshot reconciliation uses it to decide whether a live brain already
    /// matches the brain a restored selection resolves to (leave the ticking
    /// state in place) versus a genuinely different preset in the same family
    /// (rebuild). Every preset-backed variant compares its immutable authored
    /// configuration, ignoring only mutable runtime state (patrol/skirmisher
    /// cursors, boss/smash clocks and history):
    /// - `Smash` compares the full [`SmashCfg`] — two Smash presets differing in
    ///   any authored knob (aggro radius, engage distance, reach, chase/retreat
    ///   speed, difficulty, …) are DISTINCT, so a rewind across such a switch
    ///   rebuilds rather than keeping the future tuning.
    /// - `BossPattern` compares `aggressiveness` + `encounter_id`, which are the
    ///   only authored inputs a `BrainPreset::BossPattern` carries: every other
    ///   `BossPatternCfg` field is DERIVED from `encounter_id` (pattern /
    ///   movement / cycle attacks, via the encounter registry) or captured from
    ///   the live runtime (`spawn` / `combat_size`), so comparing the two
    ///   authored fields is both minimal and complete for the catalog path.
    pub fn same_authored_configuration(&self, other: &Self) -> bool {
        use StateMachineCfg as C;
        match (self, other) {
            (Brain::StateMachine(a), Brain::StateMachine(b)) => match (a, b) {
                (C::StandStill, C::StandStill) => true,
                (C::TurnToVisitors, C::TurnToVisitors) => true,
                (C::Dummy { habit: x }, C::Dummy { habit: y }) => x == y,
                (C::Patrol { cfg: x, .. }, C::Patrol { cfg: y, .. }) => x == y,
                (C::Wanderer { cfg: x }, C::Wanderer { cfg: y }) => x == y,
                (C::MeleeBrute { cfg: x, .. }, C::MeleeBrute { cfg: y, .. }) => x == y,
                (C::Skirmisher { cfg: x, .. }, C::Skirmisher { cfg: y, .. }) => x == y,
                (C::Sniper { cfg: x, .. }, C::Sniper { cfg: y, .. }) => x == y,
                (C::ChargeCrash { cfg: x, .. }, C::ChargeCrash { cfg: y, .. }) => x == y,
                (C::Aerial { cfg: x, .. }, C::Aerial { cfg: y, .. }) => x == y,
                (C::Roam { cfg: x, .. }, C::Roam { cfg: y, .. }) => x == y,
                // The full authored SmashCfg — differing tuning is a different preset.
                (C::Smash { cfg: x, .. }, C::Smash { cfg: y, .. }) => x == y,
                // The authored preset inputs; the rest of the cfg is derived from
                // encounter_id or captured at spawn (see the doc note).
                (C::BossPattern { cfg: x, .. }, C::BossPattern { cfg: y, .. }) => {
                    x.aggressiveness == y.aggressiveness && x.encounter_id == y.encounter_id
                }
                _ => false,
            },
        }
    }
}

/// Module-local Bevy plugin: registers the universal-brain
/// message channel + counter resource. Use this in place of the
/// raw `app.add_message::<ActorActionMessage>() + init_resource`
/// calls so extraction work (e.g. lifting the brain
/// module into its own crate) is a single `app.add_plugins(...)`
/// change at the call site.
///
/// The plugin owns resources, not schedule: the per-tick systems
/// (`tick_controlled_brains`, and the action stream in
/// `ambition_combat::action_emission`) are scheduled by the runtime
/// because they chain after sandbox-side input systems.
#[derive(Default)]
pub struct BrainPlugin;

impl bevy::app::Plugin for BrainPlugin {
    fn build(&self, app: &mut bevy::app::App) {
        app.add_message::<ActorActionMessage>();
        app.init_resource::<BrainActionCounter>();
        // The slot-based controller input model. One entry per participant
        // slot; the body carrying `DrivingParticipant(slot)` reads its frame.
        app.init_resource::<crate::control::SlotControls>();
        //  and the table it is committed FROM. Beside its destination
        // rather than in the host, because a composition that has slots has
        // somewhere for their raw frames to be shaped — the two are one model,
        // and installing them apart is how seat zero ended up with a shaping bus
        // nobody else had.
        app.init_resource::<crate::control::SeatRawFrames>();
        // ⭐ AND THE POLICY THAT INTERPRETS THEM, installed in the same place for
        // the same reason: a composition that has seats has an interpretation for
        // each seat's sticks. Default until a capture stage publishes — which is
        // the exact answer the three readers gave when `UserSettings` was absent.
        app.init_resource::<crate::control::SeatControlFrameModes>();
    }
}

impl std::fmt::Display for Brain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Brain::StateMachine(_) => write!(f, "StateMachine({})", self.label()),
        }
    }
}

/// Bevy `Message` emitted by the ActionSet resolver — one per
/// concrete action the brain wants this tick. Consumers (combat
/// spawn systems, projectile spawners, special-ability dispatchers)
/// read this to decide what hitboxes / projectiles / FX to spawn.
///
/// Live channel: current consumers include enemy ranged projectiles,
/// enemy melee windup starts, player melee-start gating, GNU-ton
/// apple rain, and Gradient Sentinel boss specials. Pogo and player
/// projectile charge / motion-input handling remain explicit
/// player-specific direct paths.
#[derive(Message, Clone, Debug)]
pub struct ActorActionMessage {
    /// The actor that wants the action.
    pub actor: Entity,
    /// The concrete action request produced by the actor's
    /// ActionSet.
    pub request: action_set::ActionRequest,
    /// The use of the actor's move that asked for this action, when a move
    /// asked for it.
    ///
    /// ⭐ `None` IS A CORRECT ANSWER, not a placeholder. A brain that presses
    /// its special, a held item, and an equipment grant all emit actions that
    /// no move authored. Only the moveset runtime fills this in.
    ///
    /// ⛔⛤ WHY IT EXISTS. A move `Effect` event becomes an
    /// [`ActionRequest::Special`](action_set::ActionRequest::Special), the
    /// keyed technique spawns a projectile, and the bolt lands SECONDS LATER.
    /// Without this field the spawn request carries `move_instance: None`, and
    /// a `None` verdict is credited to whatever move plays when the bolt
    /// connects — which is the A12 defect the moveset road already fixed for
    /// its own `Ranged` branch. The Effect road dropped it here.
    ///
    /// ⚠ THE EMITTER SETS THIS. A CONSUMER MUST NOT RE-DERIVE IT by reading
    /// the actor's current `MovePlayback`: at the moment a technique runs, the
    /// authoring move may already have ended. That re-read IS the defect.
    pub move_instance: Option<u32>,
    /// For a move's SUSTAINED effect, the move's action interval this step
    /// (ACT2): the cadence the answering technique spends instead of the
    /// room's clock. `None` for every other action, which runs on its scope's
    /// pace. Stamped by the emitter, like `move_instance`.
    pub action_interval: Option<f32>,
}

impl ActorActionMessage {
    /// True iff this message carries a melee request. Cheap
    /// shorthand for `matches!(self.request, ActionRequest::Melee
    /// { .. })`.
    #[allow(dead_code, reason = "filter helper for EFFECTS consumers")]
    pub fn is_melee(&self) -> bool {
        matches!(self.request, action_set::ActionRequest::Melee { .. })
    }

    /// True iff this message carries a ranged request.
    pub fn is_ranged(&self) -> bool {
        matches!(self.request, action_set::ActionRequest::Ranged { .. })
    }

    /// True iff this message carries a special-ability request.
    #[allow(dead_code, reason = "filter helper for EFFECTS consumers")]
    pub fn is_special(&self) -> bool {
        matches!(self.request, action_set::ActionRequest::Special { .. })
    }

    /// True iff this message carries a charge-capable projectile tick. The
    /// body-fire input consumer filters the action stream with this predicate
    /// to drive its charge state machine.
    pub fn is_player_projectile_tick(&self) -> bool {
        matches!(
            self.request,
            action_set::ActionRequest::PlayerProjectileTick { .. }
        )
    }
}

/// Capability marker: this actor uses the chargeable-projectile ability — the
/// hold-to-charge / motion-gesture Fireball with its per-frame axis buffer. The
/// projectile-tick stream (`emit_player_projectile_tick_messages`) fires for any
/// actor that carries this, NOT for "the player" — so the mechanic is a per-actor
/// CAPABILITY (pay-for-use, possession-ready), not a property of brain type.
/// Only the player carries it today; a possessed body that adopts the player's
/// kit gets it too. Distinct from an actor's `ActionSet::ranged` slot, which an
/// enemy/boss uses for its OWN (non-chargeable) projectiles.
///
/// ⚠ A CAPABILITY, NOT THE ROUTE: while the effective moveset carries a
/// `ranged` move (a held ranged item), that move owns the press and the charge
/// stream is not emitted.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ChargesProjectiles;

/// This body's brain was chosen for it, and is not a derivation from its kit.
///
/// Whoever assembles a body around a brain of its own choosing grants this:
/// an authored fight gives its boss a scripted pattern, a match gives a seat
/// the brain its policy picked (a CPU fighter, or the placeholder a human
/// seat holds). A game's own scripted actor is the same case.
///
/// The kernel has policies that replace a brain with one derived from what
/// the body is and holds. A rider whose mount dies "falls off and fights":
/// it gets a skirmisher or a brute built from its config and held item. Those
/// policies skip a body carrying this, because a derived brain is not a worse
/// version of the assigned one; it is a different character.
///
/// It says nothing about who drives the body this tick. A participant can
/// drive a body whose brain is assigned, and the brain is there when the
/// participant lets go.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AssignedBrain;

/// Resource: per-frame counter of `ActorActionMessage`s observed.
/// EFFECTS consumers uses this to confirm the resolver is
/// actually firing during gameplay before wiring real consumers.
/// HUD / debug tooling can surface it as "brain actions/frame: N".
#[derive(bevy::ecs::resource::Resource, Default, Clone, Copy, Debug)]
pub struct BrainActionCounter {
    /// Total messages observed since last reset (sum across actors).
    pub total: u64,
    /// Messages observed this frame.
    pub last_frame: u32,
}

/// Bevy system: log each `ActorActionMessage` at debug level using
/// `tracing::debug!`. Gated by the standard tracing filter — set
/// `RUST_LOG=crate::brain=debug` to see the per-tick
/// resolver output. Useful for EFFECTS-consumer verification
/// without a HUD readout. Not registered by default.
#[allow(dead_code, reason = "diagnostic system; off by default")]
pub fn log_brain_action_messages(mut reader: ReplayMessageReader<ActorActionMessage>) {
    for msg in reader.read() {
        bevy::log::debug!(
            target: "crate::brain",
            "brain action: actor={:?} req={}",
            msg.actor,
            msg.request,
        );
    }
}

#[cfg(test)]
mod slot_gesture_tests;

#[cfg(test)]
mod tests;

/// It is authored vocabulary — the character catalog names these variants — and the content
/// compiler cannot link the actor crate. Generic kit vocabulary: the brain module is the
/// universal-actor abstraction and shouldn't know named enemies, and the runtime brain rebuild
/// (provoke-to-hostile, dismount) must reconstruct a brain from projected data without naming the
/// content archetype enum. A [`BrainProfile`] in the character catalog carries one.
//  `Serialize` because a `BrainProfile` carrying one is now authorable in the
// character catalog, and `CharacterCatalogData` round-trips through serde for
// the content pack. Deserialize alone would have made the new map write-only.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum CharacterBrainTemplate {
    /// No motion / no AI — the actor only reacts to events (sandbag's
    /// PunchWeak counter, dialogue-only NPCs that become hostile). It keeps
    /// its facing.
    StandStill,
    /// Stand, and turn to a visitor who comes near. Opt-in: see
    /// [`StateMachineCfg::TurnToVisitors`].
    TurnToVisitors,
    /// A training dummy: it does its profile's [`BrainProfile::dummy`] and
    /// nothing else.
    Dummy,
    /// Surface-walking idle wanderer.
    Wanderer,
    /// Approach-then-strike melee policy. Variety comes from the
    /// per-actor chase_speed / attack_range / aggro_radius in
    /// [`ActorTuning`].
    MeleeBrute,
    /// Strafe-and-fire ranged policy.
    Skirmisher,
    /// Hold position + long-range fire. Like `Skirmisher` but does not
    /// strafe — stationary turret-like enemies.
    Sniper,
    /// Charge-and-crash motion policy: dive at the target, then recover.
    ChargeCrash,
    /// Smash-brawl pipeline: observe → mode → action → difficulty →
    /// emit. See `crate::brain::smash`.
    Smash,
    /// Lively flyer: an aerial dive-bomber when hostile (stalk → dive →
    /// recover). Shares its code with the peaceful catalog `Aerial` bird via
    /// `StateMachineCfg::Aerial` — hostility is just `aggressiveness > 0`.
    Aerial,
    /// The FB4b fighter brain: L1 classify → L2 options → L3 rollout, on a
    /// human cadence with an APM ceiling and execution noise.
    ///
    /// A match seat travels the archetype path, so a rig reachable only from the catalog was
    /// reachable from everything except a match. Worth stating plainly because the next brain will
    /// need all three too, and nothing currently says so.
    Fighter,
}
