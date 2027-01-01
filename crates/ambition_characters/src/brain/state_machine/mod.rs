//! State-machine brain templates.
//!
//! Each variant of [`StateMachineCfg`] is a reusable AI policy. The
//! variant carries both the cfg (per-template tuning) and the
//! per-actor runtime state in one bundle so callers can't pass
//! mismatched state to a brain. The set is small and closed (per
//! the universal-brain design): adding a template means adding a
//! variant + a `tick_*` function. Per-entity *variety* lives in the
//! actor's `ActionSet`, not here — two `MeleeBrute` brains can
//! resolve the same press of `BodyVerb::Melee` into different
//! concrete attacks depending on the entity's action set.
//!
//! Melee attacks get their windup and recovery from the ActionSet. A ranged
//! controller can instead hold an aim warning and a fire request for a set
//! time; the body's weapon still decides when each shot is possible.

use ambition_platformer2d_core as ae;

use super::smash::{SmashCfg, SmashState};
use super::snapshot::BrainSnapshot;

pub mod nav_follower;
pub mod roam;
pub use nav_follower::{DriveFollower, Followed, NavFollower};
pub use roam::{RoamCfg, RoamState};

// ===== Top-level state-machine variant =====

/// A reusable AI policy + its per-actor runtime state.
#[derive(Clone, Debug)]
pub enum StateMachineCfg {
    /// No motion, and no turning: the body keeps the facing it has. Used by
    /// static NPCs and sandbag-style targets.
    StandStill,
    /// No motion, but the body turns to a visitor near it. A body opts in to
    /// this: a body in a still pose (lying on a bench) or with no
    /// `turnaround` row would snap round, so turning is not the default
    /// (Jon, 2026-11-24).
    TurnToVisitors,
    /// Do one thing, for a person to practise against.
    Dummy { habit: super::dummy::DummyHabit },
    /// `aggressiveness` controls engagement.
    Patrol { cfg: PatrolCfg, state: PatrolState },
    /// Move forward in `actor_facing`. Drives the puppy slug today. Surface
    /// wrapping belongs to the crawler motion model; a simple walker's choice to
    /// reverse at a semantic side contact belongs to this autonomous policy.
    Wanderer { cfg: WandererCfg },
    /// Approach + melee + recover. Aggressiveness gates engagement.
    MeleeBrute {
        cfg: MeleeBruteCfg,
        state: MeleeBruteState,
    },
    /// Strafe + ranged harass.
    Skirmisher {
        cfg: SkirmisherCfg,
        state: SkirmisherState,
    },
    /// Hold position + long-range fire.
    Sniper { cfg: SniperCfg, state: SniperState },
    /// Dedicated shark charge brain. Riderless sharks use this to
    /// stalk, lunge, and then cool down after a crash or bite.
    ChargeCrash {
        cfg: ChargeCrashCfg,
        state: ChargeCrashState,
    },
    /// Scripted multi-phase boss policy. The cfg + state live in
    /// `brain/boss_pattern/mod.rs`; its tick lives in
    /// `brain/boss_pattern/tick.rs` and the common brain dispatch
    /// (`ambition_platformer2d_actor::brain_tick`) calls it.
    BossPattern {
        cfg: super::BossPatternCfg,
        state: super::BossPatternState,
    },
    /// Smash-brawl pipeline: observe → mode → action → difficulty
    /// → emit. The dispatcher needs the actor's `ActionSet` (to
    /// know what attacks are available), so the regular
    /// `tick_state_machine` falls through to `tick_smash_via_state_machine`
    /// only when the caller threads the ActionSet in. See
    /// [`tick_state_machine_with_actions`] below.
    Smash { cfg: SmashCfg, state: SmashState },
    /// The fighter brain that PLAYS (FB4b §13). L1 classify → L2 options →
    /// L3 rollout → a held control frame, on a human cadence with an APM ceiling
    /// and execution noise.
    ///
    /// A `StateMachineCfg` variant rather than a new `Brain` arm on purpose: this
    /// is where the dispatcher already threads `Option<&WorldView>`, which the
    /// delay buffer needs, and where the snapshot cursor already rewinds per-arm
    /// state. Every field of `FighterState` gates behaviour, so all of it is
    /// rollback state — the derive-memo rule applied before the desync rather
    /// than after it.
    Fighter {
        cfg: Box<super::fighter::FighterCfg>,
        state: Box<super::fighter::FighterState>,
    },
    /// Lively flyer: peaceful (perch/fly/walk/land-by-player) or hostile
    /// (stalk/dive/recover), selected by `cfg.aggressiveness`.
    Aerial { cfg: AerialCfg, state: AerialState },
    /// Go to places in the room, by the routes the navigation advisor gives,
    /// and rest at each. See [`roam`].
    Roam { cfg: RoamCfg, state: RoamState },
}

impl StateMachineCfg {
    /// Control for a brain that has no decision inputs or mutable state.
    pub(super) fn fixed_control(&self) -> Option<crate::actor::control::ActorControlFrame> {
        match self {
            Self::StandStill => Some(crate::actor::control::ActorControlFrame::neutral()),
            _ => None,
        }
    }

    /// Is this brain currently hostile? Used by debug tooling and
    /// the EFFECTS-stage attack gate for the (rare) case where a
    /// brain has melee capability but is in a peaceful sub-state.
    pub fn is_hostile(&self) -> bool {
        match self {
            Self::StandStill | Self::TurnToVisitors | Self::Dummy { .. } => false,
            Self::Patrol { cfg, .. } => cfg.aggressiveness > 0.0,
            Self::Wanderer { cfg, .. } => cfg.aggressiveness > 0.0,
            Self::MeleeBrute { cfg, .. } => cfg.aggressiveness > 0.0,
            Self::Skirmisher { cfg, .. } => cfg.aggressiveness > 0.0,
            Self::Sniper { cfg, .. } => cfg.aggressiveness > 0.0,
            Self::ChargeCrash { cfg, .. } => cfg.aggressiveness > 0.0,
            Self::BossPattern { cfg, .. } => cfg.aggressiveness > 0.0,
            // A fighter is in a MATCH. There is no peaceful fighter brain: the
            // thing it exists to do is fight somebody who agreed to it.
            Self::Fighter { .. } => true,
            // Smash brain is always hostile by construction — peaceful
            // archetypes don't use it (they get Patrol / Wanderer
            // instead). If we add a peaceful Smash variant later, this
            // gate moves into `SmashCfg`.
            Self::Smash { .. } => true,
            Self::Aerial { cfg, .. } => cfg.aggressiveness > 0.0,
            // A roamer presses no attack.
            Self::Roam { .. } => false,
        }
    }
}

impl StateMachineCfg {
    /// What perception this brain needs supplied (ADR 0034, increment 1).
    ///
    /// ⛔⛔ EXHAUSTIVE, AND THE ARMS ARE EVIDENCE, NOT TASTE. Each classification
    /// below is what that arm actually READS, established by grepping the
    /// capability — `target_pos`, `target_alive`, `target_delta_local`,
    /// `to_character_ai_snapshot` — rather than the tick function's signature.
    /// Classifying by signature would have put `MeleeBrute` in `None`: it never
    /// sees a `WorldView` and never names `target_pos`, and it steers entirely
    /// by the belief, through `to_character_ai_snapshot`'s
    /// `player_pos: self.target_delta_local()`.
    ///
    /// A new variant is a compile error here rather than a body that silently
    /// stops being told where its foe is.
    pub fn perception_requirement(&self) -> crate::perception::PerceptionRequirement {
        use crate::perception::PerceptionRequirement as Need;
        match self {
            // `tick_stand_still(out)` takes no snapshot AT ALL — the strongest
            // evidence available, and the case increment 1 exists for.
            Self::StandStill => Need::None,
            // Reads `target_pos` with no foe, which is then where the player
            // is: the snapshot fills it whatever the belief holds.
            Self::TurnToVisitors => Need::None,
            // Which side its foe is on, and how near.
            Self::Dummy { .. } => Need::TargetBelief,
            // Steers by wall contact and its own facing; names no target.
            Self::Wanderer { .. } => Need::None,
            // Roam reads the navigation advice for its company and its goal.
            Self::Roam { .. } => Need::None,

            // Reads the belief directly (`target_pos` / `target_alive`).
            Self::Patrol { .. }
            | Self::Skirmisher { .. }
            | Self::Sniper { .. }
            | Self::ChargeCrash { .. }
            | Self::Aerial { .. } => Need::TargetBelief,
            // Reads it through `to_character_ai_snapshot`.
            Self::MeleeBrute { .. } => Need::TargetBelief,
            // `tick.rs` copies `target_pos` into the boss pattern's own snapshot.
            // A boss is omniscient by POLICY, which is a question about what
            // fills the belief, not about whether it needs one.
            Self::BossPattern { .. } => Need::TargetBelief,

            // The only two arms that take a `&WorldView`.
            Self::Smash { .. } | Self::Fighter { .. } => Need::TacticalWorld,
        }
    }
}

pub fn tick_simple_state_machine(
    sm: &mut StateMachineCfg,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) -> bool {
    if !snapshot.alive {
        // Dead actors emit a neutral frame regardless of brain. Write
        // explicitly so a pre-poisoned `out` doesn't leak through.
        *out = crate::actor::control::ActorControlFrame::neutral();
        return true;
    }
    // A held fighter struggles at the pace of each other brain. Its attack
    // press is a level (it asks on each tick that it is in reach), and each
    // press shortens the hold, so its own arm would break a hold at once.
    if snapshot.captured
        && matches!(
            sm,
            StateMachineCfg::MeleeBrute { .. }
                | StateMachineCfg::Skirmisher { .. }
                | StateMachineCfg::Sniper { .. }
                | StateMachineCfg::ChargeCrash { .. }
                | StateMachineCfg::Aerial { .. }
                | StateMachineCfg::Roam { .. }
        )
    {
        *out = crate::actor::control::ActorControlFrame::neutral();
        out.facing = snapshot.actor_facing;
        out.set_melee_pressed(crate::control::struggling_this_tick(snapshot.captured_for, snapshot.dt));
        return true;
    }
    match sm {
        StateMachineCfg::StandStill => *out = sm.fixed_control().expect("fixed brain control"),
        StateMachineCfg::TurnToVisitors => tick_turn_to_visitors(snapshot, out),
        StateMachineCfg::Dummy { habit } => super::dummy::tick_dummy(*habit, snapshot, out),
        StateMachineCfg::Patrol { cfg, state } => tick_patrol(cfg, state, snapshot, out),
        StateMachineCfg::Wanderer { cfg } => tick_wanderer(cfg, snapshot, out),
        StateMachineCfg::MeleeBrute { cfg, state } => tick_melee_brute(cfg, state, snapshot, out),
        StateMachineCfg::Skirmisher { cfg, state } => tick_skirmisher(cfg, state, snapshot, out),
        StateMachineCfg::Sniper { cfg, state } => tick_sniper(cfg, state, snapshot, out),
        StateMachineCfg::ChargeCrash { cfg, state } => tick_charge_crash(cfg, state, snapshot, out),
        StateMachineCfg::Aerial { cfg, state } => tick_aerial(cfg, state, snapshot, out),
        StateMachineCfg::Roam { cfg, state } => roam::tick_roam(cfg, state, snapshot, out),
        // ⚠ NAMED, not a `_` arm. A new variant has to come here and say which
        // side of the split it is on, instead of silently becoming somebody
        // else's problem at runtime.
        StateMachineCfg::BossPattern { .. }
        | StateMachineCfg::Smash { .. }
        | StateMachineCfg::Fighter { .. } => return false,
    }
    true
}

// ===== TurnToVisitors =====

/// How near a visitor is when a body that stands turns to it (px).
pub const STAND_TURN_RADIUS: f32 = 150.0;

/// A body wider than this from its centre to its edge does not turn to its
/// target when it stands (px).
///
/// Jon, 2026-10-13: "maybe they turn to face the player ... Not every
/// character should do this, very large characters like the mockingbird
/// probably should not turn to face the player." A person is 13 to 22 wide.
/// Jon, 2026-11-24: a body turns only when it opts in
/// ([`StateMachineCfg::TurnToVisitors`]).
pub const STAND_TURN_MAX_HALF_WIDTH: f32 = 48.0;

/// Stand. A body that is not very large turns to the one who is near it; it
/// does nothing else.
///
/// The one near it is at `target_pos`. A body with no foe has no living
/// target (`target_alive` is false), and `target_pos` is then where the
/// player is: the visitor a peaceful body turns to. With no player it is the
/// body's own place, and the body keeps its facing.
fn tick_turn_to_visitors(snapshot: &BrainSnapshot, out: &mut crate::actor::control::ActorControlFrame) {
    *out = crate::actor::control::ActorControlFrame::neutral();
    let to_target = snapshot.target_delta_local();
    if snapshot.actor_half_width <= STAND_TURN_MAX_HALF_WIDTH && to_target.x.abs().max(to_target.y.abs()) <= STAND_TURN_RADIUS {
        out.facing = snapshot.face_toward(to_target.x);
    }
}

// ===== Patrol =====

/// Patrol speed for NPCs (px/s). Slightly slower than the standard
/// enemy patrol speed so peaceful NPCs read as casual rather than
/// alert. Owned by the brain (its consumer); content re-exports it
/// for authoring-side reference.
pub const NPC_PATROL_SPEED: f32 = 60.0;

/// Authored world-lane route for a simple patroller.
///
/// This is intentionally world/environment space: peaceful NPCs pace along an
/// authored hallway lane, not the controlled actor's current local side axis.
/// Combat decisions can still be controlled-actor-local; the route anchor is a
/// separate authored-world concept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuthoredWorldPatrolLane {
    /// Center of the lane on world X.
    pub center_x: f32,
    /// Half-width of the lane (px). 0.0 = pinned to center.
    pub radius_px: f32,
}

impl AuthoredWorldPatrolLane {
    pub const fn new(center_x: f32, radius_px: f32) -> Self {
        Self {
            center_x,
            radius_px,
        }
    }

    pub fn signed_offset(self, world_pos: ae::Vec2) -> f32 {
        world_pos.x - self.center_x
    }

    pub fn facing_after_bounds(self, world_pos: ae::Vec2, current_facing: f32) -> f32 {
        let from_center = self.signed_offset(world_pos);
        if from_center > self.radius_px {
            -1.0
        } else if from_center < -self.radius_px {
            1.0
        } else {
            current_facing
        }
    }
}

/// Hostility is controlled separately — a hostile Patrol brain still emits melee_pressed when
/// in range and can flip facing to chase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatrolCfg {
    /// World/environment route lane. This is route-space, not local side.
    pub lane: AuthoredWorldPatrolLane,
    /// Walk speed (px/s).
    pub speed: f32,
    /// `0.0` = peaceful patroller (NPC), `>0.0` = engages target
    /// when in range.
    pub aggressiveness: f32,
    /// If `aggressiveness > 0`, the distance below which the
    /// patroller becomes Chase/Attack.
    pub aggro_radius: f32,
    /// If `aggressiveness > 0`, the distance (px) at which a body with no
    /// attack move presses. A body with an attack move reads
    /// [`BrainSnapshot::melee_reach`].
    pub attack_range: f32,
}

impl PatrolCfg {
    /// Peaceful NPC default. Speed is [`NPC_PATROL_SPEED`] so the
    /// brain-driven Patrol gait matches what the pre-brain
    /// `NpcRuntime::update` used.
    pub const NPC_DEFAULT: Self = Self {
        lane: AuthoredWorldPatrolLane::new(0.0, 64.0),
        speed: NPC_PATROL_SPEED,
        aggressiveness: 0.0,
        aggro_radius: 80.0, // talk radius for peaceful patrol
        attack_range: 0.0,
    };
}

/// Per-actor Patrol runtime state.
#[derive(Clone, Copy, Debug, Default)]
pub struct PatrolState {
    /// Most recently evaluated mode. Cached so HUD / animation
    /// systems can read it without re-evaluating.
    pub mode: crate::actor::ai::CharacterAiMode,
}

fn local_target_side(snapshot: &BrainSnapshot) -> f32 {
    snapshot.target_delta_local().x
}

// the two named conversions this module already routed everything through.
// Typing them is what makes the naming convention enforceable rather than a
// habit: a caller cannot reach world space except by passing through here.
fn frame_to_world(snapshot: &BrainSnapshot, local: ae::LocalAxes) -> ae::WorldVec2 {
    ae::WorldVec2(snapshot.acceleration_frame().to_world(local.vec()))
}

fn frame_to_local(snapshot: &BrainSnapshot, world: ae::WorldVec2) -> ae::LocalAxes {
    ae::LocalAxes::from_vec(snapshot.acceleration_frame().to_local(world.vec()))
}

/// Autonomous "turn away from the wall I am walking into" policy.
///
/// The movement kernel publishes the local-side contact normal; this helper
/// interprets that fact for simple autonomous walkers. A human-controlled body
/// or a fighter brain never calls this helper, so collision cannot silently
/// override its facing intent.
fn wall_turn_facing(snapshot: &BrainSnapshot) -> Option<f32> {
    let facing = snapshot.actor_facing.signum_or(1.0);
    // Where the ground runs out is a wall to a walker that keeps to its ground.
    if snapshot.ground_ends_ahead {
        return Some(-facing);
    }
    // A bank is the way out of the water, not a wall ([`swim_stroke`]).
    if !snapshot.turns_at_walls || snapshot.bank_ahead {
        return None;
    }
    let wall_normal = snapshot.side_contact_normal?;
    (wall_normal.abs() > 0.5 && wall_normal * facing < 0.0).then_some(wall_normal.signum())
}

/// The swim of each autonomous body, whatever its brain: a stroke when it
/// wants to go up, and when a bank stops it on its way. A brain steers a body
/// on land and says nothing of water, so without this a body that fell into a
/// pool walks against its wall for good. A body with no wish stays down.
///
/// The hold stays while the body rises out along the bank: a jump that is let
/// go is cut short.
pub fn swim_stroke(snapshot: &BrainSnapshot, out: &mut crate::actor::control::ActorControlFrame) {
    if !snapshot.alive || snapshot.actor_aerial {
        return;
    }
    let against = snapshot.side_contact_normal.is_some_and(|normal| normal * out.locomotion.x < 0.0);
    let falls = snapshot.actor_vel_local().y;
    let wants_up = out.locomotion.y < -0.5;
    if snapshot.swimming && (wants_up || (against && snapshot.bank_ahead)) {
        out.set_jump_pressed(out.jump_pressed() || falls > -ae::navigation::SWIM_STROKE_AGAIN);
        out.set_jump_held(true);
    } else if !snapshot.swimming && !snapshot.actor_on_ground && against && falls < 0.0 {
        out.set_jump_held(true);
    }
}

/// Steer an idle walker along its authored route: face the route's next
/// ordered target and walk at the route's speed through ordinary intent. The
/// route's owner advances the target from accepted arrival, so a body a wall
/// holds short keeps facing the same target; it does not turn away from the
/// wall, and it does not skip ahead. `false` for a body with no route.
fn follow_route(snapshot: &BrainSnapshot, out: &mut crate::actor::control::ActorControlFrame) -> bool {
    let Some(route) = snapshot.route else { return false };
    let side = route.target_x - snapshot.actor_pos.x;
    let facing = if side.abs() > 0.5 { side.signum() } else { snapshot.actor_facing.signum_or(1.0) };
    out.facing = facing;
    out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(facing * route.speed, 0.0));
    true
}

fn tick_patrol(
    cfg: &PatrolCfg,
    state: &mut PatrolState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    // An aggressive patroller presses its attack in the reach of its attack
    // move (Q35). The cfg distance is for a body with no attack move, and for
    // a peaceful patroller: it presses no attack, and its `attack_range` is the
    // distance at which it stops to talk.
    let reach = if cfg.aggressiveness > 0.0 {
        snapshot.melee_reach.unwrap_or(cfg.attack_range)
    } else {
        cfg.attack_range
    };
    let ai = crate::actor::ai::evaluate_character_ai_output(snapshot.to_character_ai_snapshot(
        cfg.aggro_radius,
        reach,
        true,
    ));
    state.mode = ai.mode;
    *out = crate::actor::control::ActorControlFrame::neutral();
    match ai.intent {
        crate::actor::ai::CharacterAiIntent::Hold => {
            // Player in talk range or otherwise hold position.
            // Face toward target if any.
            if snapshot.target_alive {
                out.facing = snapshot.face_toward(local_target_side(snapshot));
            }
        }
        crate::actor::ai::CharacterAiIntent::Patrol => {
            // An authored route replaces the lane.
            if follow_route(snapshot, out) {
                return;
            }
            // Bounce within the authored world lane, with a semantic side
            // contact taking precedence over the geometric lane bound. Both are
            // steering decisions owned by this brain.
            let facing = wall_turn_facing(snapshot).unwrap_or_else(|| {
                cfg.lane
                    .facing_after_bounds(snapshot.actor_pos, snapshot.actor_facing)
            });
            out.facing = facing;
            out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(facing * cfg.speed, 0.0));
        }
        crate::actor::ai::CharacterAiIntent::Chase { direction_side } => {
            // Only triggers when `aggressiveness > 0` — peaceful
            // patrollers' aggro_radius gates as "talk", which the
            // evaluator returns as Hold for `attack_range = 0`.
            // For aggressive patrol we close the distance.
            if cfg.aggressiveness > 0.0 {
                out.locomotion =
                    snapshot.locomotion_for(ae::LocalAxes::new(direction_side * cfg.speed, 0.0));
                out.facing = snapshot.face_toward(local_target_side(snapshot));
            } else {
                // Peaceful patroller in "Chase" mode = HOLD. The
                // npc semantics: "player is close, face them".
                out.facing = snapshot.face_toward(local_target_side(snapshot));
            }
        }
        crate::actor::ai::CharacterAiIntent::Attack { .. } => {
            if cfg.aggressiveness > 0.0 {
                out.facing = snapshot.face_toward(local_target_side(snapshot));
                out.set_melee_pressed(snapshot.attack_cooldown_remaining <= 0.0);
            }
        }
    }
}

// ===== Wanderer =====

/// Forward-motion brain: emits locomotion in its chosen facing. Drives the
/// puppy slug today. A crawler body still wraps surfaces in the movement kernel;
/// a simple grounded walker may turn away from a real semantic side contact here
/// when its authored autonomous-steering policy enables that behavior.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WandererCfg {
    /// Forward speed (px/s).
    pub speed: f32,
    /// Aggressiveness gate. `0.0` for the puppy slug; positive
    /// values would make a hostile Wanderer that triggers melee
    /// when in range of `target_pos`.
    pub aggressiveness: f32,
}

impl WandererCfg {
    /// Puppy slug defaults — slither forward; the crawler body owns walls.
    pub const PUPPY_SLUG_DEFAULT: Self = Self {
        speed: 36.0,
        aggressiveness: 0.0,
    };
}

fn tick_wanderer(
    cfg: &WandererCfg,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    *out = crate::actor::control::ActorControlFrame::neutral();
    // A wanderer given an authored route walks it instead of wandering.
    if follow_route(snapshot, out) {
        return;
    }
    // Surface wrapping is movement physics; choosing to reverse a simple
    // walker is autonomous control policy.
    out.facing = wall_turn_facing(snapshot).unwrap_or_else(|| snapshot.actor_facing.signum_or(1.0));
    out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(out.facing * cfg.speed, 0.0));
}

// ===== MeleeBrute =====

/// Approach + melee + recover. The brain decides WHEN to attack;
/// the ActionSet decides WHAT the attack looks like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeleeBruteCfg {
    pub aggressiveness: f32,
    pub aggro_radius: f32,
    /// The distance (px) at which a body with no attack move stops and
    /// presses. A body with an attack move reads
    /// [`BrainSnapshot::melee_reach`].
    pub attack_range: f32,
    pub chase_speed: f32,
    /// The body goes to a target that stands on another surface by the
    /// room's routes (jumps, drops), and does not only run at it. Needs the
    /// navigation advisor.
    pub navigates: bool,
    /// After each swing it backs away this long (s): hit and run
    /// ([`super::BrainProfile::retreat_after_swing_s`]). `0.0` presses on.
    pub retreat_after_swing_s: f32,
    /// How it fights besides closing and swinging ([`super::MeleeTactics`]).
    pub tactics: super::MeleeTactics,
}

impl MeleeBruteCfg {
    pub const STRIKER_DEFAULT: Self = Self {
        aggressiveness: 1.0,
        aggro_radius: 220.0,
        attack_range: 36.0,
        chase_speed: 110.0,
        navigates: false,
        retreat_after_swing_s: 0.0,
        tactics: super::MeleeTactics {
            lurk_px: 0.0,
            waits_its_turn: false,
            backs_out_of_melee_gap: false,
            footsies: None,
            flinch_back_s: 0.0,
            counter: None,
            fades: false,
            notice_s: 0.0,
            dive_tell_s: 0.0,
            ceiling_drop_px: 0.0,
        },
    };
    pub const BRUTE_DEFAULT: Self = Self {
        aggressiveness: 1.0,
        aggro_radius: 240.0,
        attack_range: 44.0,
        chase_speed: 75.0,
        navigates: false,
        retreat_after_swing_s: 0.0,
        tactics: super::MeleeTactics {
            lurk_px: 0.0,
            waits_its_turn: false,
            backs_out_of_melee_gap: false,
            footsies: None,
            flinch_back_s: 0.0,
            counter: None,
            fades: false,
            notice_s: 0.0,
            dive_tell_s: 0.0,
            ceiling_drop_px: 0.0,
        },
    };
}

/// Per-actor MeleeBrute state.
#[derive(Clone, Copy, Debug, Default)]
pub struct MeleeBruteState {
    pub mode: crate::actor::ai::CharacterAiMode,
    /// The route to a target on another surface, for a brute that navigates.
    pub nav: NavFollower,
    /// Its own swing was live (wound up, striking or recovering) last tick.
    pub was_swinging: bool,
    /// Seconds it still backs away after its last swing, or after a hit.
    pub backing_off: f32,
    /// Its health fraction last tick: a drop is a hit
    /// ([`super::MeleeTactics::flinch_back_s`]).
    pub last_health: f32,
    /// Footsies: it has committed in, and closes until it swings.
    pub closing: bool,
    /// Footsies: seconds it has held out of reach since its last commit.
    pub holding: f32,
    /// How many swings it has made: each hold differs from the last.
    pub swings: u32,
    /// The deflects of its guard it has seen ([`super::GuardFact::deflects`]).
    pub deflects_seen: u32,
    /// Seconds until it answers a deflect ([`super::MeleeTactics::counter`]).
    pub answer_in: Option<f32>,
    /// It has seen its foe since it last lost it ([`super::MeleeTactics::notice_s`]).
    pub noticed: bool,
    /// Seconds it still stands and looks at the foe it has just seen.
    pub noticing: f32,
}

impl MeleeBruteState {
    /// It stands and looks at a foe it has just seen ([`super::MeleeTactics::notice_s`]).
    pub fn is_noticing(&self) -> bool {
        self.noticing > 0.0
    }
}

/// A target's place that moved less than this is the same goal (px).
const PURSUIT_SAME_PLACE: f32 = 48.0;

/// One tick of a pursuit by the room's routes. `true`: the frame is written
/// and the brute does nothing more this tick.
fn pursue_by_route(
    cfg: &MeleeBruteCfg,
    state: &mut MeleeBruteState,
    chasing: bool,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) -> bool {
    let pace = |_far: bool| cfg.chase_speed;
    // Keep the leg during pursuit. Finish a committed maneuver if pursuit ends.
    if state.nav.committed() || (chasing && state.nav.leg.is_some()) {
        return state.nav.drive(snapshot, pace, out) == Followed::Going;
    }
    let advice = &snapshot.navigation;
    let place = advice.target_place.filter(|_| chasing && !advice.target_shares_surface);
    let Some(place) = place else {
        // A walk gets there, or no route does: the plain chase.
        state.nav.stop();
        return false;
    };
    if state.nav.goal.is_none_or(|goal| goal.distance(place) > PURSUIT_SAME_PLACE) {
        state.nav.go_to(place);
    }
    state.nav.drive(snapshot, pace, out) == Followed::Going
}

fn tick_melee_brute(
    cfg: &MeleeBruteCfg,
    state: &mut MeleeBruteState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    // The reach of the body's attack move (Q35). The cfg distance is only for
    // a body with no attack move.
    let mut ai_snapshot = snapshot.to_character_ai_snapshot(
        cfg.aggro_radius,
        snapshot.melee_reach.unwrap_or(cfg.attack_range),
        // It patrols only an authored route; with none it holds while idle.
        snapshot.route.is_some(),
    );
    let down = ai_snapshot.player_pos.y;
    if let Some(reach) = snapshot.melee_reach {
        if down > 0.0 && down <= snapshot.melee_drop_reach_px {
            // The evaluator uses radial distance. Keep the full side reach at this height.
            ai_snapshot.attack_range = reach.hypot(down);
        }
    }
    let ai = crate::actor::ai::evaluate_character_ai_output(ai_snapshot);
    state.mode = ai.mode;
    *out = crate::actor::control::ActorControlFrame::neutral();
    let tactics = cfg.tactics;
    // NOTICE: the first sight of a foe stops it a beat, facing the foe, before
    // it chases; out of its sight again, it will notice again. Its own swing
    // and a stun hold its intent too: the foe is lost only when nothing is
    // in sight to chase (idle or patrolling), not mid-swing.
    let sees = matches!(
        ai.intent,
        crate::actor::ai::CharacterAiIntent::Chase { .. } | crate::actor::ai::CharacterAiIntent::Attack { .. }
    );
    let lost = matches!(ai.mode, crate::actor::ai::CharacterAiMode::Idle | crate::actor::ai::CharacterAiMode::Patrol);
    if lost {
        state.noticed = false;
        state.noticing = 0.0;
    } else if sees && !state.noticed {
        state.noticed = true;
        state.noticing = tactics.notice_s;
    }
    if state.is_noticing() && snapshot.alive {
        state.noticing = (state.noticing - snapshot.dt).max(0.0);
        out.facing = snapshot.face_toward(local_target_side(snapshot));
        state.last_health = snapshot.health_fraction;
        return;
    }
    // COUNTER: its guard turned a strike aside, and the body that swung is
    // locked out; it answers after its tell, standing its ground and facing
    // its foe until then.
    if snapshot.guard.deflects != state.deflects_seen {
        state.deflects_seen = snapshot.guard.deflects;
        if let Some(counter) = tactics.counter.filter(|_| snapshot.alive && !snapshot.guard.broken) {
            state.answer_in = Some(counter.after_s);
        }
    }
    if let (Some(left), Some(counter)) = (state.answer_in, tactics.counter) {
        out.facing = snapshot.face_toward(local_target_side(snapshot));
        let left = left - snapshot.dt;
        if left > 0.0 && !snapshot.guard.broken {
            state.answer_in = Some(left);
            return;
        }
        state.answer_in = None;
        if !snapshot.guard.broken {
            match counter.with {
                super::CounterVerb::Melee => out.set_melee_pressed(true),
                super::CounterVerb::Special => out.set_special_pressed(true),
            }
            state.closing = false;
            state.last_health = snapshot.health_fraction;
            return;
        }
    }
    // FLINCH: hit, it backs away (its health fell since last tick).
    if tactics.flinch_back_s > 0.0 && snapshot.health_fraction < state.last_health - 1e-4 && snapshot.alive {
        state.backing_off = state.backing_off.max(tactics.flinch_back_s);
        state.closing = false;
    }
    state.last_health = snapshot.health_fraction;
    // HIT AND RUN: when its swing ends, it backs away a while, facing its foe.
    let overhead_move = snapshot.own_move.as_ref().is_some_and(|movement| movement.spec.gates.overhead_anchor.is_some());
    let swinging = snapshot.attack_windup_remaining > 0.0
        || snapshot.attack_active_remaining > 0.0
        || snapshot.attack_recover_remaining > 0.0
        || overhead_move;
    if state.was_swinging && !swinging {
        if cfg.retreat_after_swing_s > 0.0 {
            state.backing_off = cfg.retreat_after_swing_s;
        }
        // Footsies: out again, and a new hold.
        state.closing = false;
        state.swings = state.swings.wrapping_add(1);
        state.holding = 0.0;
    }
    state.was_swinging = swinging;
    if overhead_move {
        out.facing = snapshot.actor_facing;
        return;
    }
    if state.backing_off > 0.0 {
        state.backing_off = (state.backing_off - snapshot.dt).max(0.0);
        let toward = local_target_side(snapshot);
        let away = if toward < 0.0 { 1.0 } else { -1.0 };
        out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(away * cfg.chase_speed, 0.0));
        out.holds_floor_edge = true;
        out.facing = snapshot.face_toward(toward);
        return;
    }
    if let Some(grip) = snapshot.crawler_grip.filter(|_| tactics.ceiling_drop_px > 0.0) {
        use super::snapshot::CeilingDropClearance;
        let gravity = grip.gravity_down;
        let alignment = snapshot.control_down.dot(gravity);
        let offset = snapshot.target_pos - snapshot.actor_pos;
        if alignment < 0.5 {
            if sees && !swinging {
                let frame = snapshot.acceleration_frame();
                let toward = if alignment < -0.5 {
                    let across = offset.dot(frame.side);
                    match grip.drop_clearance {
                        CeilingDropClearance::StepAway(direction) => direction,
                        CeilingDropClearance::Blocked => return,
                        CeilingDropClearance::Clear if across.abs() <= 32.0 => {
                            out.set_special_pressed((36.0..=tactics.ceiling_drop_px).contains(&offset.dot(gravity))
                                && snapshot.attack_cooldown_remaining <= 0.0);
                            return;
                        }
                        CeilingDropClearance::Clear => across,
                    }
                } else {
                    -frame.side.dot(gravity)
                };
                out.facing = toward.signum();
                out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(out.facing * cfg.chase_speed, 0.0));
            }
            return;
        }
        if sees && !swinging && offset.dot(gravity) < -36.0 {
            let toward = local_target_side(snapshot).signum();
            out.facing = toward;
            out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(toward * cfg.chase_speed, 0.0));
            return;
        }
    }
    let chasing = matches!(ai.intent, crate::actor::ai::CharacterAiIntent::Chase { .. });
    if cfg.navigates {
        out.facing = snapshot.actor_facing;
        if pursue_by_route(cfg, state, chasing, snapshot, out) {
            return;
        }
        *out = crate::actor::control::ActorControlFrame::neutral();
    }
    // LURK: a foe above, out of reach (and of its routes), is waited for
    // beside where it stands, not stood under.
    if sees && tactics.lurk_px > 0.0 && out_of_reach_above(cfg, snapshot) {
        lurk(cfg, tactics.lurk_px, snapshot, out);
        return;
    }
    // A moving foe can bring the rear fighter into range during a
    // chase. Give the front fighter room before starting either strike.
    if tactics.waits_its_turn && !swinging
        && matches!(ai.intent, crate::actor::ai::CharacterAiIntent::Chase { .. } | crate::actor::ai::CharacterAiIntent::Attack { .. })
    {
        if let Some(ally) = ally_ahead(snapshot) {
            let toward = local_target_side(snapshot);
            // Each fighter keeps a place behind the next ally. A common
            // distance from the foe puts the whole rear rank in one place.
            let spacing = (snapshot.actor_half_width * 2.0 + 14.0).clamp(44.0, 60.0);
            let speed = hold_band(ally, spacing, cfg.chase_speed * 0.6);
            out.facing = snapshot.face_toward(toward);
            out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(speed, 0.0));
            out.holds_floor_edge = true;
            return;
        }
    }
    if sees && !swinging && state.swings % 2 == 0 && snapshot.attack_cooldown_remaining <= 0.0 {
        if let Some(reach) = snapshot.overhead_attack {
            let across = local_target_side(snapshot);
            let down = (snapshot.target_pos - snapshot.actor_pos).dot(snapshot.control_down);
            if (reach.near_side..=reach.far_side).contains(&across.abs()) && (-16.0..=16.0).contains(&down) {
                out.facing = across.signum();
                out.set_special_pressed(true);
                return;
            }
        }
    }
    match ai.intent {
        crate::actor::ai::CharacterAiIntent::Hold => {}
        crate::actor::ai::CharacterAiIntent::Patrol => {
            // Idle with an authored route: walk it until a foe is noticed.
            follow_route(snapshot, out);
        }
        crate::actor::ai::CharacterAiIntent::Chase { direction_side } => {
            let toward = local_target_side(snapshot);
            out.facing = snapshot.face_toward(toward);
            let reach = snapshot.melee_reach.unwrap_or(cfg.attack_range);
            // FOOTSIES: hold out of reach, then commit in.
            if let (Some(footsies), false) = (tactics.footsies, state.closing) {
                let at = hold_band(toward, footsies.hold_px.max(reach + 16.0), cfg.chase_speed * 0.55);
                if at == 0.0 {
                    state.holding += snapshot.dt;
                }
                if state.holding >= hold_for(footsies, state.swings) && at == 0.0 {
                    state.closing = true;
                } else {
                    // It sways in the band while it holds: a step in, a step back.
                    let step = if (snapshot.sim_time * 0.75).fract() < 0.5 { 0.25 } else { -0.25 };
                    let sway = if at == 0.0 { step * cfg.chase_speed } else { at };
                    out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(sway, 0.0));
                    return;
                }
            }
            let lunge = if state.closing { 1.35 } else { 1.0 };
            out.locomotion =
                snapshot.locomotion_for(ae::LocalAxes::new(direction_side * cfg.chase_speed * lunge, 0.0));
        }
        crate::actor::ai::CharacterAiIntent::Attack { .. } => {
            let toward = local_target_side(snapshot);
            out.facing = snapshot.face_toward(toward);
            if tactics.backs_out_of_melee_gap && !swinging {
                if let Some(away) = melee_backstep(snapshot, toward, out.facing) {
                    out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(away * cfg.chase_speed, 0.0));
                    return;
                }
            }
            // Brain wants to start an attack windup if the cooldown
            // is clear. The ActionSet's attack spec timing then
            // determines the concrete windup → active → recover
            // window the EFFECTS stage applies.
            out.set_melee_pressed(snapshot.attack_cooldown_remaining <= 0.0
                && snapshot.attack_windup_remaining <= 0.0
                && snapshot.attack_active_remaining <= 0.0
                && snapshot.attack_recover_remaining <= 0.0);
            if out.melee_pressed() {
                out.facing = toward.signum_or(snapshot.actor_facing);
            }
            // In a run, its reach was its running attack's (a pounce from
            // far out): it keeps its stride into the press, so the press is
            // that attack, and not the standing one of a body that pulled up.
            if out.melee_pressed() && snapshot.running {
                out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(toward.signum() * cfg.chase_speed, 0.0));
            }
        }
    }
}

/// Make space for the strike or for a turn toward the target.
fn melee_backstep(snapshot: &BrainSnapshot, toward: f32, facing: f32) -> Option<f32> {
    (toward.abs() < snapshot.melee_gap_px || facing * toward < 0.0)
        .then(|| -toward.signum_or(snapshot.actor_facing))
        // A body against a wall or a crate on that side cannot step back: it
        // fights where it stands. Before, it pressed into the wall for ever.
        .filter(|away| snapshot.side_contact_normal != Some(-*away))
}

/// How long footsies hold before the `swings`th commit: the authored wait,
/// longer and shorter by turns, so the rhythm is not a metronome.
fn hold_for(footsies: super::Footsies, swings: u32) -> f32 {
    const BEATS: [f32; 4] = [1.0, 0.6, 1.35, 0.8];
    footsies.wait_s * BEATS[(swings % 4) as usize]
}

/// The speed (local x) that keeps a body `at` px from its foe, `toward` px
/// away along its side axis: in when further, out when nearer, and `0.0`
/// inside a band about it.
fn hold_band(toward: f32, at: f32, speed: f32) -> f32 {
    const BAND: f32 = 14.0;
    let dist = toward.abs();
    let side = if toward < 0.0 { -1.0 } else { 1.0 };
    if dist > at + BAND {
        side * speed
    } else if dist < at - BAND {
        -side * speed
    } else {
        0.0
    }
}

/// Allies on opposite sides of a foe can both attack. Use the
/// direction of travel in the body's gravity frame.
fn ally_ahead(snapshot: &BrainSnapshot) -> Option<f32> {
    let toward = local_target_side(snapshot);
    let ally = snapshot.acceleration_frame().to_local(snapshot.crowding?.nearest_ally).x;
    (ally * toward > 0.0 && ally.abs() < toward.abs()).then_some(ally)
}

/// Its foe is above it and out of its reach: standing under it does nothing.
fn out_of_reach_above(cfg: &MeleeBruteCfg, snapshot: &BrainSnapshot) -> bool {
    let rise = snapshot.melee_rise_reach_px.unwrap_or(cfg.attack_range);
    // Allow for the distance from the target center to its feet.
    snapshot.target_delta_local().y < -(rise + 40.0)
}

/// Wait for a foe above beside where it stands, `lurk_px` to the body's own
/// side of it, facing up at it.
fn lurk(cfg: &MeleeBruteCfg, lurk_px: f32, snapshot: &BrainSnapshot, out: &mut crate::actor::control::ActorControlFrame) {
    let toward = local_target_side(snapshot);
    out.facing = snapshot.face_toward(toward);
    out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(hold_band(toward, lurk_px, cfg.chase_speed * 0.5), 0.0));
}

// ===== Skirmisher =====

/// Strafe + ranged harass. Maintains a stand-off distance and fires.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkirmisherCfg {
    pub aggressiveness: f32,
    pub aggro_radius: f32,
    /// Distance from target the actor tries to maintain.
    pub standoff_px: f32,
    pub strafe_speed: f32,
    /// Cooldown between shots (s).
    pub fire_cooldown_s: f32,
    /// How fast the orbital phase drifts (radians / s). Drives the
    /// "reposition to different locations" behavior the user asked
    /// for — without drift the actor would lock onto its initial
    /// offset and never move around the target. Range ~0.4 to 1.2
    /// reads as a slow orbit that takes 5-15s to circle.
    pub orbit_drift_rad_s: f32,
    /// Optional controller volley; the body's ranged action owns the shot cadence.
    pub ranged_volley: Option<super::RangedVolley>,
    /// Seconds it stands, facing its foe, when it first sees it: its notice
    /// ([`super::MeleeTactics::notice_s`]). 0 is none.
    pub notice_s: f32,
    pub backs_out_of_melee_gap: bool,
}

impl SkirmisherCfg {
    pub const RANGER_DEFAULT: Self = Self {
        aggressiveness: 1.0,
        aggro_radius: 320.0,
        standoff_px: 140.0,
        strafe_speed: 85.0,
        fire_cooldown_s: 0.8,
        orbit_drift_rad_s: 0.6,
        ranged_volley: None,
        notice_s: 0.0,
        backs_out_of_melee_gap: false,
    };
}

/// A controller's volley phase. Timers use simulation delta time only.
/// The driver locks its aim when the warning starts.
///
/// `aim` stores the target offset or the level direction at the start of the warning.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum RangedVolleyPhase {
    #[default]
    Ready,
    Windup { remaining: f32, aim: ae::Vec2 },
    Firing { remaining: f32, aim: ae::Vec2 },
    Recovery { remaining: f32 },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SkirmisherState {
    pub mode: crate::actor::ai::CharacterAiMode,
    /// Counts down each tick by `snapshot.dt`. Reset to `cfg.fire_cooldown_s` on fire. The
    /// previous shape compared an absolute `sim_time` against `last_fire_t`, but the sandbox
    /// actors path doesn't populate `snapshot.sim_time` — it's hard-coded to 0.0 — so every
    /// comparison evaluated `0 - 0 >= 1.5` and Skirmisher never fired in production. The
    /// decrementing-timer shape is what MeleeBrute uses via `attack_cooldown_remaining` and
    /// avoids the global-clock dependency.
    pub cooldown_remaining: f32,
    /// Per-actor orbital phase in radians. The Skirmisher orbits the target on a circle of
    /// radius `cfg.standoff_px` and picks its desired position via `target_pos + (cos θ, sin θ)
    /// * standoff_px` where θ is this phase. Seeding it from the actor's stable id-derived RNG
    /// spreads a squadron of shark-riders around the player (above / below / left / right)
    /// instead of stacking them all at the same offset axis.
    pub orbit_phase: f32,
    /// The stage of the controller's ranged volley, if it has one.
    pub volley_phase: RangedVolleyPhase,
    /// It has seen its foe; cleared when it loses it, so it notices again.
    pub noticed: bool,
    /// Seconds left of its notice ([`SkirmisherCfg::notice_s`]).
    pub noticing: f32,
}

impl SkirmisherState {
    /// It stands and looks at a foe it has just seen.
    pub fn is_noticing(&self) -> bool {
        self.noticing > 0.0
    }
}

/// Advance a volley against a living target. Only this function owns its clock;
/// the body still decides whether each fire attempt is accepted.
fn tick_ranged_volley(
    volley: super::RangedVolley,
    state: &mut SkirmisherState,
    dt: f32,
    (body, aim): (ae::Vec2, ae::Vec2),
    out: &mut crate::actor::control::ActorControlFrame,
) {
    use crate::actor::ai::CharacterAiMode as Mode;
    use crate::actor::control::ActorFireRequest;
    use RangedVolleyPhase as Phase;
    let fire = |aim| match volley.aim {
        super::VolleyAim::Target => ActorFireRequest::world_point(body, body + aim),
        super::VolleyAim::Level { .. } => ActorFireRequest::world_space(aim),
    };
    // A volley commits in place. The first aim pose is also its warning.
    out.velocity_target = ae::WorldVec2::ZERO;
    out.locomotion = ae::LocalAxes::ZERO;
    match state.volley_phase {
        Phase::Ready => {
            if state.cooldown_remaining > 0.0 {
                // The initial per-body delay has not elapsed. The caller
                // supplies ordinary approach movement in this state.
                return;
            }
            state.volley_phase = Phase::Windup {
                remaining: volley.windup_s.max(0.0),
                aim,
            };
            state.mode = Mode::Telegraph;
            out.ranged_aim_held = true;
        }
        Phase::Windup { remaining, aim } => {
            let remaining = (remaining - dt).max(0.0);
            if remaining > 0.0 {
                state.volley_phase = Phase::Windup { remaining, aim };
                state.mode = Mode::Telegraph;
                out.ranged_aim_held = true;
            } else {
                // The lane was locked when the warning began. The first shot
                // cannot track a player who dodged during the warning.
                state.volley_phase = Phase::Firing {
                    remaining: volley.firing_s.max(0.0),
                    aim,
                };
                state.mode = Mode::Attack;
                out.ranged_aim_held = true;
                out.fire = Some(fire(aim));
            }
        }
        Phase::Firing { remaining, aim } => {
            let remaining = remaining - dt;
            if remaining > 0.0 {
                state.volley_phase = Phase::Firing { remaining, aim };
                state.mode = Mode::Attack;
                out.ranged_aim_held = true;
                out.fire = Some(fire(aim));
            } else {
                state.volley_phase = Phase::Recovery { remaining: volley.recovery_s.max(0.0) };
                state.mode = Mode::Recover;
            }
        }
        Phase::Recovery { remaining } => {
            let remaining = (remaining - dt).max(0.0);
            state.volley_phase = if remaining > 0.0 {
                Phase::Recovery { remaining }
            } else {
                Phase::Ready
            };
            state.mode = Mode::Recover;
        }
    }
}

fn tick_skirmisher(
    cfg: &SkirmisherCfg,
    state: &mut SkirmisherState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    *out = crate::actor::control::ActorControlFrame::neutral();
    // Cooldown ticks down every frame regardless of target state so
    // a Skirmisher that loses sight mid-cooldown doesn't get a free
    // first shot the moment the player re-enters aggro.
    state.cooldown_remaining = (state.cooldown_remaining - snapshot.dt).max(0.0);
    // The per-actor initial phase (seeded at spawn) keeps a squadron spread out around the
    // player.
    state.orbit_phase = (state.orbit_phase + cfg.orbit_drift_rad_s * snapshot.dt)
        .rem_euclid(std::f32::consts::TAU);
    let to_target_raw = snapshot.target_pos - snapshot.actor_pos;
    let to_target_local = snapshot.target_delta_local();
    let raw_dist = to_target_raw.length();
    let engaged = cfg.aggressiveness > 0.0
        && snapshot.target_alive
        && raw_dist <= cfg.aggro_radius;
    if !engaged {
        // An interrupted windup or burst cannot resume without a new warning.
        // Keep the remaining recovery when the target leaves the room.
        if let Some(volley) = cfg.ranged_volley {
            match state.volley_phase {
                RangedVolleyPhase::Windup { .. } | RangedVolleyPhase::Firing { .. } => {
                    state.volley_phase = RangedVolleyPhase::Recovery {
                        remaining: volley.recovery_s.max(0.0),
                    };
                }
                RangedVolleyPhase::Recovery { remaining } => {
                    state.volley_phase = if remaining > snapshot.dt {
                        RangedVolleyPhase::Recovery { remaining: remaining - snapshot.dt }
                    } else {
                        RangedVolleyPhase::Ready
                    };
                }
                RangedVolleyPhase::Ready => {}
            }
        }
        state.noticed = false;
        state.noticing = 0.0;
        skirmisher_idle(cfg, state, snapshot, out);
        return;
    }
    state.mode = crate::actor::ai::CharacterAiMode::Chase;
    // NOTICE: on first sight of its foe it stands where it is, facing it, a
    // beat before it moves or shoots.
    if !state.noticed {
        state.noticed = true;
        state.noticing = cfg.notice_s;
    }
    if state.is_noticing() {
        state.noticing = (state.noticing - snapshot.dt).max(0.0);
        out.facing = snapshot.face_toward(to_target_local.x);
        return;
    }
    // A volley starts after the melee move releases the body.
    if snapshot.attack_windup_remaining > 0.0 || snapshot.attack_active_remaining > 0.0
        || snapshot.attack_recover_remaining > 0.0
    {
        return;
    }
    // Compute the actor's desired position offset from the target.
    // The horizontal component sweeps the full ±standoff range so
    // shark-riders fan out left and right of the player. The
    // vertical component is biased upward (negative y in sandbox
    // coordinates) and clamped to a shallow band so aerial actors
    // stay at altitude rather than orbiting through the floor. Each
    // actor has its own initial phase, so a squadron spreads to
    // different positions around the target; the phase drifts so
    // the offsets aren't static.
    //
    // Sandbox world Y grows DOWNWARD, so "above the player" is
    // `target_y - something`. The bias `vertical_center` plus the
    // sine modulation `vertical_amp` keeps the actor above the
    // player throughout the orbit.
    let (sin_p, cos_p) = state.orbit_phase.sin_cos();
    let side_offset = cos_p * cfg.standoff_px;
    let away_from_feet_center = -0.45 * cfg.standoff_px;
    let away_from_feet_amp = 0.20 * cfg.standoff_px;
    let down_offset = away_from_feet_center + sin_p * away_from_feet_amp;
    let level_tolerance = cfg.ranged_volley.and_then(|volley| match volley.aim {
        super::VolleyAim::Target => None,
        super::VolleyAim::Level { height_tolerance_px } => Some(height_tolerance_px),
    });
    let in_lane = level_tolerance.is_none_or(|tolerance| to_target_local.y.abs() <= tolerance);
    let toward_side = to_target_local.x.signum_or(snapshot.actor_facing);
    let offset = if level_tolerance.is_some() {
        ae::LocalAxes::new(-toward_side * cfg.standoff_px, 0.0)
    } else {
        ae::LocalAxes::new(side_offset, down_offset)
    };
    let orbit_offset = frame_to_world(snapshot, offset);
    let desired_pos = snapshot.target_pos + orbit_offset.vec();
    let to_orbit = desired_pos - snapshot.actor_pos;
    let approach_dist = to_orbit.length();
    let approach_dir = to_orbit.normalize_or_zero();
    // Facing always toward the actual target so the rider / muzzle
    // aims at the player rather than the orbit point.
    let aim_dir = to_target_raw.normalize_or_zero();
    out.facing = snapshot.face_toward(to_target_local.x);
    // CLOSE QUARTERS: a body with a swing uses it on a foe inside its reach
    // instead of backing off to shoot, unless a volley is already under way.
    let volley_busy = matches!(state.volley_phase, RangedVolleyPhase::Windup { .. } | RangedVolleyPhase::Firing { .. });
    if let (Some(reach), false) = (snapshot.melee_reach, volley_busy) {
        if in_lane && raw_dist <= reach {
            if cfg.backs_out_of_melee_gap {
                if let Some(away) = melee_backstep(snapshot, to_target_local.x, out.facing) {
                    let backstep = ae::LocalAxes::new(away * cfg.strafe_speed, 0.0);
                    if snapshot.actor_aerial {
                        out.velocity_target = frame_to_world(snapshot, backstep);
                    } else {
                        out.locomotion = snapshot.locomotion_for(backstep);
                    }
                    return;
                }
            }
            out.set_melee_pressed(snapshot.attack_cooldown_remaining <= 0.0);
            if out.melee_pressed() && snapshot.running {
                let along = snapshot.acceleration_frame().to_local(snapshot.actor_vel).x;
                if along * toward_side > 0.0 {
                    out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(along, 0.0));
                }
            }
            return;
        }
    }
    // Move toward the orbit point at strafe_speed. Aerial archetypes
    // (sharks etc.) need 2D motion to actually orbit; the
    // integration uses both x and y when `is_aerial = true`.
    // Scale down speed when within a small radius of the desired
    // position so the actor doesn't oscillate around it.
    let speed_scale = (approach_dist / 24.0).min(1.0);
    out.velocity_target = ae::WorldVec2(approach_dir * cfg.strafe_speed * speed_scale);
    out.velocity_target = apply_flying_separation(out.velocity_target, cfg.strafe_speed, snapshot);
    if !snapshot.actor_aerial {
        // Grounded movement consumes the local locomotion throttle, not the
        // free-flight velocity. Both are projections of the same orbit choice.
        let local = snapshot.acceleration_frame().to_local(out.velocity_target.vec());
        out.locomotion = snapshot.locomotion_for(ae::LocalAxes::new(local.x, 0.0));
        out.velocity_target = ae::WorldVec2::ZERO;
    }
    if let Some(volley) = cfg.ranged_volley {
        let ready = matches!(state.volley_phase, RangedVolleyPhase::Ready);
        if ready && !in_lane {
            return;
        }
        // A shooter on the ground (or in a lane) does not start a volley from
        // beyond its stand-off distance. Its recoil pushes it back (the
        // gun-sword's, about 100 px on the ground), and a volley from where it
        // lands pushes it back again, out of its aggro radius: it walks back
        // in first. Nearer than that it shoots, also where its stand-off
        // place is behind a wall.
        let walks_in = level_tolerance.is_some() || !snapshot.actor_aerial;
        if ready && walks_in && to_target_local.x.abs() > cfg.standoff_px * 1.5 {
            return;
        }
        let approaching = ready && state.cooldown_remaining > 0.0;
        let approach_frame = *out;
        let aim = if level_tolerance.is_some() {
            frame_to_world(snapshot, ae::LocalAxes::new(toward_side, 0.0)).vec()
        } else {
            to_target_raw
        };
        tick_ranged_volley(volley, state, snapshot.dt, (snapshot.actor_pos, aim), out);
        if approaching {
            out.locomotion = approach_frame.locomotion;
            out.velocity_target = approach_frame.velocity_target;
        }
        // A flyer does not freeze to aim: it holds its place in a slow small
        // circle, so the volley's warning reads as aiming, not as a broken
        // body hanging in the air (MEASURED in `pirate_sky_crew`). 16 px/s
        // moves it a few pixels over a warning; the lane it fires down is
        // still the one locked when the warning began. After it, in its
        // recovery, a flyer goes back to its orbit: it does not hang there
        // catching its breath (a rider on a shark did, MEASURED, 10-31).
        let aiming = matches!(state.volley_phase, RangedVolleyPhase::Windup { .. } | RangedVolleyPhase::Firing { .. });
        if aiming && snapshot.actor_aerial && level_tolerance.is_none() {
            let (sin_t, cos_t) = (state.orbit_phase * 3.0).sin_cos();
            out.velocity_target = frame_to_world(snapshot, ae::LocalAxes::new(cos_t * 16.0, sin_t * 16.0));
        } else if matches!(state.volley_phase, RangedVolleyPhase::Recovery { .. }) && snapshot.actor_aerial {
            out.velocity_target = approach_frame.velocity_target;
        }
        let committed_aim = match state.volley_phase {
            RangedVolleyPhase::Windup { aim, .. } | RangedVolleyPhase::Firing { aim, .. } => {
                Some(aim)
            }
            _ => None,
        };
        if let Some(aim) = committed_aim {
            let local_aim = snapshot.acceleration_frame().to_local(aim);
            // The muzzle follows the side of the committed lane, even when
            // the aim point lies inside the body's turn band.
            out.facing = local_aim.x.signum_or(snapshot.actor_facing);
            // The held gun reads this same direction during the warning and
            // every shot. Do not let its visual aim track the moving target.
            out.aim = ae::LocalAxes::from_vec(local_aim.normalize_or_zero());
        }
        return;
    }
    out.aim = ae::LocalAxes::from_vec(snapshot.acceleration_frame().to_local(aim_dir));
    // Fire at the actual target when the cooldown timer is clear.
    // ActionSet supplies the concrete projectile (speed, damage);
    // brain just emits dir.
    if state.cooldown_remaining <= 0.0 {
        // The action_set resolver pulls speed from the actor's
        // RangedActionSpec when it builds the projectile spawn. The shot is
        // aimed at the target itself, so the spawn aims from its muzzle.
        out.fire = Some(crate::actor::control::ActorFireRequest::world_point(
            snapshot.actor_pos,
            snapshot.target_pos,
        ));
        state.cooldown_remaining = cfg.fire_cooldown_s;
        state.mode = crate::actor::ai::CharacterAiMode::Attack;
    }
}

/// A Skirmisher with nobody to fight. On the ground it stands; in the air it
/// SWEEPS — a lazy figure-eight about where it is, on the orbit clock it
/// already keeps, and spread from its crew. A flyer that hangs motionless
/// reads as broken (MEASURED in `pirate_sky_lookout`: three riders at 0%
/// moving for a whole fight, waiting for a player they could not see).
///
/// Bounded by construction: the velocity is periodic in the phase, so the body
/// returns where it started each cycle — about `0.4 × speed / drift` px either
/// side — and never wanders off its post.
fn skirmisher_idle(
    cfg: &SkirmisherCfg,
    state: &mut SkirmisherState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    state.mode = crate::actor::ai::CharacterAiMode::Idle;
    if !snapshot.actor_aerial {
        return;
    }
    let sweep = frame_to_world(
        snapshot,
        ae::LocalAxes::new(0.4 * state.orbit_phase.cos(), 0.15 * (2.0 * state.orbit_phase).cos()),
    );
    out.velocity_target = apply_flying_separation(
        ae::WorldVec2(sweep.vec() * cfg.strafe_speed),
        cfg.strafe_speed,
        snapshot,
    );
    if sweep.vec().x.abs() > 1e-3 {
        out.facing = sweep.vec().x.signum();
    }
}

// ===== Sniper =====

/// Hold position + long-range fire. Like a Skirmisher but does not
/// strafe — used by stationary turret-like enemies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SniperCfg {
    pub aggressiveness: f32,
    pub aggro_radius: f32,
    pub fire_cooldown_s: f32,
}

impl SniperCfg {
    pub const DEFAULT: Self = Self {
        aggressiveness: 1.0,
        aggro_radius: 480.0,
        fire_cooldown_s: 1.5,
    };
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SniperState {
    /// Decrements each tick by `snapshot.dt`.
    pub cooldown_remaining: f32,
}

fn tick_sniper(
    cfg: &SniperCfg,
    state: &mut SniperState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    *out = crate::actor::control::ActorControlFrame::neutral();
    state.cooldown_remaining = (state.cooldown_remaining - snapshot.dt).max(0.0);
    if !snapshot.target_alive {
        return;
    }
    let to_target = snapshot.target_pos - snapshot.actor_pos;
    let to_target_local = snapshot.target_delta_local();
    let dist = to_target.length();
    if dist > cfg.aggro_radius {
        return;
    }
    out.facing = snapshot.face_toward(to_target_local.x);
    if state.cooldown_remaining <= 0.0 {
        out.fire = Some(crate::actor::control::ActorFireRequest::world_point(
            snapshot.actor_pos,
            snapshot.target_pos,
        ));
        state.cooldown_remaining = cfg.fire_cooldown_s;
    }
}

// ===== ChargeCrash =====

/// Dedicated shark charge policy. The riderless burning shark uses
/// this to lunge forward in bursts rather than simply marching like
/// a melee brute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChargeCrashCfg {
    pub aggressiveness: f32,
    pub aggro_radius: f32,
    pub cruise_speed: f32,
    pub charge_speed: f32,
    pub charge_range: f32,
    pub charge_tell_s: f32,
    pub charge_duration_s: f32,
    pub charge_cooldown_s: f32,
    pub standoff_px: f32,
    pub vertical_wobble_px: f32,
    pub orbit_drift_rad_s: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ChargeCrashState {
    pub mode: crate::actor::ai::CharacterAiMode,
    pub windup_remaining: f32,
    pub charge_remaining: f32,
    pub charge_cooldown_remaining: f32,
    pub orbit_phase: f32,
    pub charge_direction: ae::Vec2,
    pub charge_facing: f32,
}

fn tick_charge_crash(
    cfg: &ChargeCrashCfg,
    state: &mut ChargeCrashState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    *out = crate::actor::control::ActorControlFrame::neutral();
    state.charge_cooldown_remaining = (state.charge_cooldown_remaining - snapshot.dt).max(0.0);
    state.orbit_phase += cfg.orbit_drift_rad_s * snapshot.dt;
    if state.orbit_phase > std::f32::consts::TAU {
        state.orbit_phase -= std::f32::consts::TAU;
    }

    let to_target = snapshot.target_pos - snapshot.actor_pos;
    let to_target_local = snapshot.target_delta_local();
    let dist = to_target.length();
    if cfg.aggressiveness <= 0.0 || !snapshot.target_alive || dist > cfg.aggro_radius {
        state.mode = crate::actor::ai::CharacterAiMode::Idle;
        state.windup_remaining = 0.0;
        state.charge_remaining = 0.0;
        return;
    }

    if state.windup_remaining > 0.0 {
        state.windup_remaining = (state.windup_remaining - snapshot.dt).max(0.0);
        out.facing = state.charge_facing;
        if state.windup_remaining > 0.0 {
            return;
        }
        state.charge_remaining = cfg.charge_duration_s;
        state.charge_cooldown_remaining = cfg.charge_cooldown_s;
    }

    if state.charge_remaining > 0.0 {
        state.mode = crate::actor::ai::CharacterAiMode::Attack;
        out.facing = state.charge_facing;
        let charge_velocity = state.charge_direction * cfg.charge_speed;
        out.velocity_target = ae::WorldVec2(charge_velocity);
        if let Some(reach) = snapshot.melee_reach {
            // Use the body's speed during the dive to time the bite.
            let bite_lead = state.charge_remaining.min(0.15);
            let at_bite = snapshot
                .acceleration_frame()
                .to_local(to_target - snapshot.actor_vel * bite_lead);
            let x = at_bite.x * out.facing;
            let rise = snapshot.melee_rise_reach_px.unwrap_or(0.0);
            out.set_melee_pressed(snapshot.attack_cooldown_remaining <= 0.0
                && snapshot.attack_windup_remaining <= 0.0
                && snapshot.attack_active_remaining <= 0.0
                && snapshot.attack_recover_remaining <= 0.0
                && x >= snapshot.melee_gap_px
                && x <= reach
                && at_bite.y >= -rise - 10.0
                && at_bite.y <= snapshot.melee_drop_reach_px + 10.0);
        }
        state.charge_remaining = (state.charge_remaining - snapshot.dt).max(0.0);
        return;
    }

    let recovery_threshold = (cfg.charge_cooldown_s - cfg.charge_duration_s - 0.22).max(0.0);
    if matches!(state.mode, crate::actor::ai::CharacterAiMode::Attack | crate::actor::ai::CharacterAiMode::Recover)
        && state.charge_cooldown_remaining > recovery_threshold
    {
        state.mode = crate::actor::ai::CharacterAiMode::Recover;
        out.facing = state.charge_facing;
        return;
    }

    if state.charge_cooldown_remaining <= 0.0
        && dist <= cfg.charge_range
        && to_target_local.x.abs() >= snapshot.melee_gap_px
    {
        state.mode = crate::actor::ai::CharacterAiMode::Telegraph;
        state.charge_direction = to_target.normalize_or_zero();
        state.charge_facing = to_target_local.x.signum_or(snapshot.actor_facing);
        state.windup_remaining = cfg.charge_tell_s.max(snapshot.dt);
        out.facing = state.charge_facing;
        return;
    }

    out.facing = snapshot.face_toward(to_target_local.x);
    let (sin_p, cos_p) = state.orbit_phase.sin_cos();
    let orbit_offset = frame_to_world(
        snapshot,
        ae::LocalAxes::new(
            cos_p * cfg.standoff_px,
            -0.42 * cfg.standoff_px + sin_p * cfg.vertical_wobble_px,
        ),
    );
    let orbit_dir = (to_target + orbit_offset.vec()).normalize_or_zero();
    state.mode = crate::actor::ai::CharacterAiMode::Chase;
    out.velocity_target = apply_flying_separation(
        ae::WorldVec2(orbit_dir * cfg.cruise_speed),
        cfg.cruise_speed,
        snapshot,
    );
}

fn apply_flying_separation(
    desired_vel: ae::WorldVec2,
    base_speed: f32,
    snapshot: &BrainSnapshot,
) -> ae::WorldVec2 {
    let Some(crowding) = snapshot.crowding else {
        return desired_vel;
    };
    if crowding.same_faction_count == 0 || crowding.away_dir.length_squared() <= f32::EPSILON {
        return desired_vel;
    }
    let pressure = crowding.pressure.clamp(0.0, 1.0);
    // `crowding.away_dir` is a world direction, so the separation it builds is a
    // world velocity and adds to a world one.
    let separation =
        ae::WorldVec2(crowding.away_dir.normalize_or_zero() * base_speed * (1.25 + pressure));
    let blended = desired_vel + separation;
    let max_speed = base_speed * (1.45 + pressure * 0.35);
    let speed = blended.length();
    if speed > max_speed && speed > 0.0 {
        blended * (max_speed / speed)
    } else {
        blended
    }
}

// ===== Aerial =====
//
// A lively flying brain with two faces selected by `aggressiveness`:
//   - peaceful (0.0): a bird that feels ALIVE — it flits between airborne
//     perches and ground spots, dwells/hops, and when the player comes near
//     it drops down beside them to be talked to (like a grounded NPC).
//   - hostile (>0): an aerial dive-bomber — stalks to an altitude above its
//     target, dives, pecks on contact, then peels off to recover.
//
// Pure + DETERMINISTIC: every "random" choice is hashed from `sim_time` + the
// spawn anchor, so the whole performance reproduces in a headless test (no RNG,
// no frame-timing dependence beyond `dt`). The actor must be gravity-free
// (enemy `is_aerial`, or a `Floating` NPC) so `velocity_target` drives 2D flight.

/// Deterministic pseudo-random in `[0, 1)` from a float seed (the classic
/// fract-of-a-big-sine hash). Keeps the brain reproducible without an RNG.
fn aerial_hash01(seed: f32) -> f32 {
    let x = (seed * 12.9898 + 7.137).sin() * 43758.5453;
    x - x.floor()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AerialCfg {
    /// `0.0` = lively peaceful bird; `>0.0` = aerial dive attacker.
    pub aggressiveness: f32,
    /// Wander / reposition speed (px/s).
    pub cruise_speed: f32,
    /// Attack dive speed (px/s).
    pub dive_speed: f32,
    /// Peaceful: drop-beside-player "talk" radius. Hostile: the reach of its
    /// sight on its perch, with a `roam_radius` of zero.
    pub aggro_radius: f32,
    /// The reach (px) of the dive peck of a body with no attack move. A body
    /// with an attack move reads [`BrainSnapshot::melee_reach`].
    pub attack_range: f32,
    /// How far the bird ranges from its anchor (px); also the dive altitude.
    /// A hostile bird with `0.0` hangs still at its anchor until its foe comes
    /// into its aggro radius.
    pub roam_radius: f32,
    /// Seconds it hangs still, lined up over its foe, before it dives: the
    /// tell ([`super::MeleeTactics::dive_tell_s`]).
    pub dive_tell_s: f32,
    /// Seconds it hangs where it is, facing its foe, when it first sees it:
    /// its notice ([`super::MeleeTactics::notice_s`]).
    pub notice_s: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AerialPhase {
    /// Lively: airborne dwell on a high perch. Hostile, with no roam: still at
    /// its anchor, and it has not seen its foe.
    #[default]
    Perch,
    /// Lively: in transit to the current waypoint.
    Fly,
    /// Lively: small hops along the ground.
    Walk,
    /// Hostile: repositioning to an altitude above the target.
    Stalk,
    /// Hostile: committed dive at the target.
    Dive,
    /// Hostile: approach the strike point through windup and contact.
    Strike,
    /// Hostile: peeling off + climbing after a dive.
    Recover,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AerialState {
    pub phase: AerialPhase,
    /// Sim time at which the current dwell/recover ends.
    pub phase_until: f32,
    /// Current perch or point for a committed strike.
    pub waypoint: ae::Vec2,
    /// Home anchor — captured from the actor's position on the first tick, so
    /// the brain needs no spawn coordinate threaded through construction. For a
    /// lively bird `anchor.y` is also the ground/perch reference it lands on.
    pub anchor: ae::Vec2,
    /// Cached mode for HUD / animation.
    pub mode: crate::actor::ai::CharacterAiMode,
    /// Lazily seeded on first tick (anchor/waypoint/phase need real values).
    pub initialized: bool,
    /// It has seen its foe; cleared when it loses it, so it notices again.
    pub noticed: bool,
    /// Seconds left of its notice ([`AerialCfg::notice_s`]).
    pub noticing: f32,
}

impl AerialState {
    /// It hangs and looks at a foe it has just seen.
    pub fn is_noticing(&self) -> bool {
        self.noticing > 0.0
    }
}

fn aerial_pick_waypoint(
    cfg: &AerialCfg,
    state: &mut AerialState,
    now: f32,
    frame: ae::AccelerationFrame,
) {
    let anchor = state.anchor;
    let h1 = aerial_hash01(now * 0.37 + anchor.x * 0.13);
    let h2 = aerial_hash01(now * 0.71 + anchor.y * 0.17 + 3.3);
    let dx = (h1 - 0.5) * 2.0 * cfg.roam_radius;
    // ~60% airborne perches, ~40% ground stops, so it mixes flight + walking.
    let airborne = h2 > 0.4;
    let dy = if airborne {
        -(0.3 + h2 * 0.7) * cfg.roam_radius
    } else {
        0.0
    };
    state.waypoint = anchor + frame.to_world(ae::Vec2::new(dx, dy));
}

/// A hostile bird's next patrol point: always in the air about its roost (a
/// hunting bird does not stop to walk).
///
/// ⛔ SEEDED BY THE BIRD, NOT THE CLOCK. Each point is hashed from the roost and
/// the point before it, so a bird's patrol is the same path whenever its room
/// is entered. Hashed on sim time (as the lively picker is), a re-entered room
/// flew a different patrol than a fresh one and `canonical_reconstitution`
/// caught the drift.
fn aerial_pick_roost_waypoint(cfg: &AerialCfg, state: &mut AerialState, frame: ae::AccelerationFrame) {
    let anchor = state.anchor;
    let last = state.waypoint;
    let h1 = aerial_hash01(last.x * 0.37 + last.y * 0.29 + anchor.x * 0.13);
    let h2 = aerial_hash01(last.y * 0.71 + last.x * 0.11 + anchor.y * 0.17 + 3.3);
    let dx = (h1 - 0.5) * 2.0 * cfg.roam_radius;
    let dy = (h2 - 0.5) * cfg.roam_radius;
    state.waypoint = anchor + frame.to_world(ae::Vec2::new(dx, dy));
}

fn tick_aerial(
    cfg: &AerialCfg,
    state: &mut AerialState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
) {
    *out = crate::actor::control::ActorControlFrame::neutral();
    let pos = snapshot.actor_pos;
    let now = snapshot.sim_time;
    if snapshot.target_alive {
        out.facing = snapshot.face_toward(local_target_side(snapshot));
    }

    if cfg.aggressiveness > 0.0 {
        tick_aerial_hostile(cfg, state, snapshot, out, pos, now);
    } else {
        tick_aerial_lively(cfg, state, snapshot, out, pos, now);
    }

    // A travel direction uses the minimum turn band.
    if !snapshot.target_alive {
        let travel = frame_to_local(snapshot, out.velocity_target).x;
        out.facing = crate::brain::face_toward(snapshot.actor_facing, travel, 0.0);
    }
}

fn tick_aerial_lively(
    cfg: &AerialCfg,
    state: &mut AerialState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
    pos: ae::Vec2,
    now: f32,
) {
    use crate::actor::ai::CharacterAiMode;

    // Player-near: drop down beside the player at their feet level and hold,
    // so they can strike up a conversation — same "stop and face" feel as a
    // grounded patrol NPC, but the bird flies down to do it.
    if snapshot.target_alive {
        let to_target = snapshot.target_pos - pos;
        let to_target_local = frame_to_local(snapshot, ae::WorldVec2(to_target));
        if to_target.length() < cfg.aggro_radius {
            state.mode = CharacterAiMode::Idle;
            state.initialized = false; // re-roll a fresh leg once the player leaves
            let side = if to_target_local.x >= 0.0 { -1.0 } else { 1.0 };
            let perch = snapshot.target_pos
                + frame_to_world(snapshot, ae::LocalAxes::new(side * 30.0, 0.0)).vec();
            let delta = perch - pos;
            out.velocity_target = ae::WorldVec2(if delta.length() > 6.0 {
                delta.normalize_or_zero() * cfg.cruise_speed
            } else {
                ae::Vec2::ZERO
            });
            return;
        }
    }

    if !state.initialized {
        state.initialized = true;
        state.anchor = pos;
        aerial_pick_waypoint(cfg, state, now, snapshot.acceleration_frame());
        state.phase = AerialPhase::Fly;
    }

    match state.phase {
        AerialPhase::Fly => {
            state.mode = CharacterAiMode::Patrol;
            let delta = state.waypoint - pos;
            if delta.length() <= 10.0 {
                // Arrived: dwell. A high waypoint → perch; a ground one → walk.
                let airborne =
                    frame_to_local(snapshot, ae::WorldVec2(state.waypoint - state.anchor)).y < -8.0;
                state.phase = if airborne {
                    AerialPhase::Perch
                } else {
                    AerialPhase::Walk
                };
                let dwell = 1.1 + aerial_hash01(now + state.anchor.x) * 1.7;
                state.phase_until = now + dwell;
                out.velocity_target = ae::WorldVec2::ZERO;
            } else {
                out.velocity_target = ae::WorldVec2(delta.normalize_or_zero() * cfg.cruise_speed);
            }
        }
        AerialPhase::Walk => {
            state.mode = CharacterAiMode::Patrol;
            // Little ground hops: a slow back-and-forth drift.
            let hop = (now * 2.4).sin() * cfg.cruise_speed * 0.3;
            out.velocity_target = frame_to_world(snapshot, ae::LocalAxes::new(hop, 0.0));
            if now >= state.phase_until {
                aerial_pick_waypoint(cfg, state, now, snapshot.acceleration_frame());
                state.phase = AerialPhase::Fly;
            }
        }
        AerialPhase::Perch => {
            state.mode = CharacterAiMode::Patrol;
            out.velocity_target = ae::WorldVec2::ZERO;
            if now >= state.phase_until {
                aerial_pick_waypoint(cfg, state, now, snapshot.acceleration_frame());
                state.phase = AerialPhase::Fly;
            }
        }
        // Hostile phases can't occur on a peaceful bird; reset defensively.
        _ => state.phase = AerialPhase::Fly,
    }
}

fn tick_aerial_hostile(
    cfg: &AerialCfg,
    state: &mut AerialState,
    snapshot: &BrainSnapshot,
    out: &mut crate::actor::control::ActorControlFrame,
    pos: ae::Vec2,
    now: f32,
) {
    use crate::actor::ai::CharacterAiMode;

    if !state.initialized {
        state.initialized = true;
        state.anchor = pos;
        state.phase = AerialPhase::Stalk;
    }

    // One that keeps to its perch (`roam_radius` 0) wakes only for a foe in
    // its aggro radius.
    let perches = cfg.roam_radius == 0.0;
    let asleep = perches && !state.noticed && (snapshot.target_pos - pos).length() > cfg.aggro_radius;
    if !snapshot.target_alive || asleep {
        state.noticed = false;
        state.noticing = 0.0;
        // No prey: circle the roost, waypoint to waypoint, instead of parking on
        // its anchor (MEASURED: a parrot at 0% moving for a whole fight).
        state.mode = CharacterAiMode::Patrol;
        let stray = (state.waypoint - state.anchor).length() > cfg.roam_radius * 1.5;
        if stray || (state.waypoint - pos).length() < 16.0 {
            aerial_pick_roost_waypoint(cfg, state, snapshot.acceleration_frame());
        }
        let delta = state.waypoint - pos;
        state.phase = if perches && delta.length() < 2.0 { AerialPhase::Perch } else { AerialPhase::Stalk };
        out.velocity_target = apply_flying_separation(
            // The clamp stops it at a perch: a body on its anchor has no speed.
            ae::WorldVec2((delta * 8.0).clamp_length_max(cfg.cruise_speed * 0.6)),
            cfg.cruise_speed,
            snapshot,
        );
        return;
    }

    // NOTICE: on first sight of its foe it hangs where it is, facing it, a
    // beat before it climbs to stalk.
    if !state.noticed {
        state.noticed = true;
        state.noticing = cfg.notice_s;
        state.phase = AerialPhase::Stalk;
    }
    if state.is_noticing() {
        state.noticing = (state.noticing - snapshot.dt).max(0.0);
        state.mode = CharacterAiMode::Chase;
        return;
    }

    let target = snapshot.target_pos;
    let to_t = target - pos;
    let dist = to_t.length();
    let altitude = cfg.roam_radius.max(80.0);
    // The reach of the dive peck is that of the body's attack move (Q35). The
    // cfg distance is only for a body with no attack move.
    let attack_range = snapshot.melee_reach.unwrap_or(cfg.attack_range);
    let recover_s = 1.1;

    match state.phase {
        AerialPhase::Stalk => {
            state.mode = CharacterAiMode::Chase;
            // Climb to a point above the target, then commit to a dive.
            let anchor =
                target + frame_to_world(snapshot, ae::LocalAxes::new(0.0, -altitude)).vec();
            let delta = anchor - pos;
            out.velocity_target = apply_flying_separation(
                ae::WorldVec2(delta.normalize_or_zero() * cfg.cruise_speed),
                cfg.cruise_speed,
                snapshot,
            );
            let actor_from_target = frame_to_local(snapshot, ae::WorldVec2(pos - target));
            let lined_up = actor_from_target.y < -altitude * 0.5
                && actor_from_target.x.abs() < attack_range * 2.5;
            if lined_up && snapshot.attack_cooldown_remaining <= 0.0 {
                state.phase = AerialPhase::Dive;
                state.mode = CharacterAiMode::Telegraph;
                // The tell: it hangs still before the dive, from this tick.
                state.phase_until = now + cfg.dive_tell_s;
                if cfg.dive_tell_s > 0.0 {
                    out.velocity_target = frame_to_world(snapshot, ae::LocalAxes::new(0.0, -20.0));
                }
            }
        }
        AerialPhase::Dive if now < state.phase_until => {
            // THE TELL: it hangs where it lined up, rising a little, before
            // it commits.
            state.mode = CharacterAiMode::Telegraph;
            out.velocity_target = frame_to_world(snapshot, ae::LocalAxes::new(0.0, -20.0));
        }
        AerialPhase::Dive => {
            state.mode = CharacterAiMode::Attack;
            let dive_dir = to_t.normalize_or_zero();
            let from_foe = frame_to_local(snapshot, ae::WorldVec2(pos - target));
            out.velocity_target = ae::WorldVec2(dive_dir * cfg.dive_speed);
            // A jump press with the dive's downward steer can pass through a one-way ledge.
            out.set_jump_pressed(from_foe.y < -attack_range);
            let dive = snapshot.dive_strike.filter(|hit| {
                let x = -from_foe.x * out.facing;
                from_foe.y < 0.0 && (hit.min.0..=hit.max.0).contains(&x)
            });
            let below = from_foe.y < 0.0 && from_foe.x.abs() <= attack_range;
            let in_reach = dive.map_or(
                dist <= attack_range || (below && dist <= snapshot.melee_drop_reach_px),
                |hit| -from_foe.y <= hit.max.1,
            );
            if in_reach && snapshot.attack_cooldown_remaining <= 0.0 {
                out.set_melee_pressed(true);
                let offset = if let Some(hit) = dive {
                    out.attack_axis = ae::LocalAxes::new(0.0, 1.0);
                    ae::LocalAxes::new(0.0, -0.5 * (hit.min.1 + hit.max.1))
                } else {
                    // Keep the committed facing when the dive crosses the target.
                    let gap = 0.5 * (snapshot.melee_gap_px + attack_range);
                    ae::LocalAxes::new(-out.facing * gap, 0.0)
                };
                state.waypoint = target + frame_to_world(snapshot, offset).vec();
                state.phase = AerialPhase::Strike;
            } else {
                // Exit a dive that a solid surface stops.
                let stalled = now - state.phase_until > 0.35
                    && snapshot.actor_vel.dot(dive_dir) < cfg.dive_speed * 0.10;
                if in_reach || from_foe.y > 8.0 || stalled {
                    state.phase = AerialPhase::Recover;
                    state.phase_until = now + recover_s;
                }
            }
        }
        AerialPhase::Strike => {
            state.mode = CharacterAiMode::Attack;
            if snapshot.attack_windup_remaining > 0.0 || snapshot.attack_active_remaining > 0.0 {
                let approach = ae::WorldVec2(state.waypoint - pos);
                out.velocity_target = ae::WorldVec2((approach.vec() * 10.0).clamp_length_max(cfg.dive_speed));
                out.set_jump_pressed(frame_to_local(snapshot, approach).y > 0.0);
            } else {
                state.phase = AerialPhase::Recover;
                state.phase_until = now + recover_s;
            }
        }
        AerialPhase::Recover => {
            state.mode = CharacterAiMode::Chase;
            let away_local = ae::LocalAxes::new(
                frame_to_local(snapshot, ae::WorldVec2(pos - target))
                    .x
                    .signum_or(1.0),
                -1.0,
            )
            .normalize_or_zero();
            let away = frame_to_world(snapshot, away_local);
            out.velocity_target =
                apply_flying_separation(away * cfg.cruise_speed, cfg.cruise_speed, snapshot);
            if now >= state.phase_until {
                state.phase = AerialPhase::Stalk;
            }
        }
        // Lively phases can't occur on a hostile bird; reset defensively.
        _ => state.phase = AerialPhase::Stalk,
    }
}

// ===== Trait helpers =====
//
// `ae::Vec2::signum_or` isn't in the engine; provide a tiny ext
// trait here so the brain templates above read cleanly. Adding it to
// the engine itself is overkill for a single use site.

trait SignumOr {
    fn signum_or(self, fallback: f32) -> f32;
}

impl SignumOr for f32 {
    fn signum_or(self, fallback: f32) -> f32 {
        if self.abs() < f32::EPSILON {
            fallback
        } else {
            self.signum()
        }
    }
}

#[cfg(test)]
mod tests;
