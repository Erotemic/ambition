//! Controller-neutral per-body perception.
//!
//! [`WorldView`] contains the body's current visible world; [`WorldMemory`]
//! retains decaying last-known observations outside the viewport. The value
//! types live with brains while ECS construction lives in the gameplay layer.
//! Geometry is world-space and gravity-independent; [`SelfView::gravity_down`]
//! lets brains project into a body-local frame when needed.

/// How many peers each viewer actually KEEPS, per tick — a census over the
/// views this module builds. ⭐ IT LIVES HERE, NOT IN `ambition_dev_tools`,
/// BECAUSE THE COUNTING SITE IS IN THE SIMULATION: `build_world_view` runs in
/// the actor kernel, and while the sink was in the developer crate the kernel
/// had to name it — the last of the upward reads the dev-tools carve exists to
/// remove (D33). The developer crate still owns the REPORT; it drains this.
pub mod census;

use ae::AabbExt;
use ambition_platformer2d_core as ae;

use crate::actor::ActorFaction;

/// A world-space rectangular region a body can perceive — the AI analogue of the
/// human's screen (invariant I5). Axis-aligned, so it is gravity-independent
/// (invariant I10): rotating gravity does not rotate what a body can see.
#[derive(Clone, Copy, Debug, Default)]
pub struct Viewport {
    /// Center of the region (world px) — normally the body's position.
    pub center: ae::Vec2,
    /// Half-width / half-height of the region (world px).
    pub half_extent: ae::Vec2,
}

impl Viewport {
    /// A viewport of the given half-extent centered on `center`.
    pub fn around(center: ae::Vec2, half_extent: ae::Vec2) -> Self {
        Self {
            center,
            half_extent,
        }
    }

    /// Whether a world point is inside the viewport (inclusive of the edge).
    pub fn contains(&self, p: ae::Vec2) -> bool {
        (p.x - self.center.x).abs() <= self.half_extent.x
            && (p.y - self.center.y).abs() <= self.half_extent.y
    }

    /// The viewport as an [`ae::Aabb`], for overlap tests against block geometry.
    pub fn as_aabb(&self) -> ae::Aabb {
        ae::Aabb::new(self.center, self.half_extent)
    }
}

/// What a body is DOING this tick, as a human reads it off the animation.
///
/// The no-cheat contract (`docs/planning/engine/fighter-brain.md` §1) lists
/// *"move phase/animation state"* among the things the view may carry, because a
/// human sees the windup and knows the punish window. This is that field. It is a
/// perception vocabulary, deliberately independent of `ambition_combat`'s
/// `AttackPhase` — the view crate sits BELOW combat, and a brain reads what it
/// can see, not the combat model's internals. The gameplay-layer builder maps.
///
/// Discriminated in the order a resolver should test them: a body in hitstun is
/// not shielding, and a body mid-swing is not neutral.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BodyPhase {
    /// Free: no attack in flight, no hitstun, no guard raised.
    #[default]
    Neutral,
    /// Reeling from a hit — input authority reduced or gone. L1's `Advantage`
    /// when it is the OPPONENT, `Disadvantage` when it is self.
    Hitstun,
    /// Committed to an attack, hitbox not yet live. The punish window.
    AttackStartup,
    /// Hitbox live. Do not walk into it.
    AttackActive,
    /// Attack over, still locked in endlag. The other punish window.
    AttackRecovery,
    /// Guard raised.
    Shielding,
}

impl BodyPhase {
    /// Any part of a swing — startup, active, or recovery.
    pub fn is_attacking(self) -> bool {
        matches!(
            self,
            Self::AttackStartup | Self::AttackActive | Self::AttackRecovery
        )
    }

    /// Committed and unable to answer: the frames a punish lands in. Active is
    /// NOT punishable — that is where the hitbox is.
    pub fn is_punishable(self) -> bool {
        matches!(
            self,
            Self::AttackStartup | Self::AttackRecovery | Self::Hitstun
        )
    }
}

/// The stage a fight happens on — the geometry a human reads off the whole
/// screen, not just their viewport. L1's `Recovery` (self offstage) and
/// `EdgeGuard` (opponent recovering) are undecidable without it.
///
/// Not viewport-clipped, and that is not a cheat: a Smash player can see the
/// blastzones. `bounds` is the room's world AABB: "offstage" means outside the
/// ROOM, which is where L1's `Recovery` and `EdgeGuard` and the cornering share
/// were all measured.
///
/// ⛔⛔ IT IS NOT THE DEATH LINE. The kernel resets a body past the room PLUS
/// the margins the stage authored (`World::edges`), and a platform fighter
/// authors them large — Smash: 400 px each side, 240 above and below a 640×480
/// room. A consumer whose question is *"does this body die"* — the recovery
/// lens, survival DI, the shadow's KO — asks [`WorldView::death_line`], never
/// this box. Measured 2026-10-29, George mirror: the lens killed at this box,
/// so 64 of one seat's 131 failed recovery searches began from a body that was
/// outside the room, alive, with the platform in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageView {
    /// The room's full extent in world px.
    pub bounds: ae::Aabb,
}

impl Default for StageView {
    /// The empty stage (inverted bounds), so every point is offstage. That is
    /// the honest reading of "no stage was supplied": a brain classifying
    /// `Recovery` from it is not lulled into thinking it is standing on ground.
    /// A zero-size box at the origin would have been subtly worse — the origin,
    /// and only the origin, would have read as safe.
    fn default() -> Self {
        Self {
            bounds: ae::Aabb {
                min: ae::Vec2::splat(f32::INFINITY),
                max: ae::Vec2::splat(f32::NEG_INFINITY),
            },
        }
    }
}

impl StageView {
    /// Is this point OFF THE STAGE — beside the room or below it? The
    /// `Recovery` predicate for self and the `EdgeGuard` one for a foe.
    ///
    /// ⛔ NOT ABOVE IT. The room's top is not an edge a body goes off: a fighter
    /// launched high over the platform is being juggled, with its floor still
    /// under it, and it comes down by falling. Measured 2026-10-29 (pointed vs
    /// pugnacious polygon, 30 s, rung 5): 23% of the brawler's 166 `Recovery`
    /// decisions and 11% of the pointed polygon's 119 were bodies above the
    /// 480 px room with the platform below them, each spending its up special
    /// to "recover" onto a stage it was already over. A body above the room
    /// with nothing under it is still caught by the floor test beside this.
    pub fn offstage(&self, p: ae::Vec2) -> bool {
        p.x < self.bounds.min.x || p.x > self.bounds.max.x || p.y > self.bounds.max.y
    }

    /// Was a stage supplied at all? [`Self::default`] is the inverted box, for
    /// which `offstage` is true EVERYWHERE — honest for "am I safe" (the answer
    /// is no), and a trap for "did I just die" (the answer would be yes, at the
    /// origin, on tick zero). A consumer that turns `offstage` into a KO has to
    /// ask this first.
    pub fn is_known(&self) -> bool {
        self.bounds.min.x <= self.bounds.max.x && self.bounds.min.y <= self.bounds.max.y
    }

    /// Horizontal room from `p` to the stage edge in direction `dir` (0 when
    /// already outside).
    ///
    /// [`Self::distance_to_edge`] answers *"how exposed am I"* — the nearest
    /// edge in any direction, which is what a risk score wants. This answers
    /// *"how far can I go THAT way"*, which is what a RETREAT asks, and the two
    /// disagree exactly at a ledge the body is standing beside rather than
    /// backed against.
    pub fn room_toward(&self, p: ae::Vec2, dir: f32) -> f32 {
        if self.offstage(p) {
            return 0.0;
        }
        if dir >= 0.0 {
            self.bounds.max.x - p.x
        } else {
            p.x - self.bounds.min.x
        }
    }

    /// How far `p` can travel along `dir` before it leaves the stage.
    ///
    /// ⛔⛤ **[`Self::distance_to_edge`] IS THE WRONG QUESTION FOR A SHOVE, AND
    /// IT WAS BEING ASKED.** That one takes the minimum over all FOUR sides, so
    /// a body standing mid-stage but near the ceiling reads as maximally
    /// edge-pressured — and a sideways gust was priced as though it were about
    /// to push them out, with the side blast lines a whole stage away. What a
    /// push is worth is a question about the direction the push GOES.
    ///
    /// ⭐ **WORLD SPACE, WHICH IS ALSO WHAT MAKES IT SURVIVE ARBITRARY
    /// GRAVITY.** The authored push direction is body-local; rotating it into
    /// the world through the body's acceleration frame and asking this is one
    /// question that covers left/right shoves, up/down shoves and a stage the
    /// body is standing sideways on. The previous model — generic edge
    /// proximity times a left/right sign taken from world `x` — could not, and
    /// said it was in "the same frame" while it was not.
    ///
    /// `0.0` when `p` is already outside, and `f32::INFINITY` for a zero
    /// direction (nothing is being pushed anywhere, so nothing is nearer to
    /// going out).
    pub fn exit_distance_along(&self, p: ae::Vec2, dir: ae::Vec2) -> f32 {
        if self.offstage(p) {
            return 0.0;
        }
        let along = |half_span: f32, component: f32| {
            if component > 0.0 {
                Some(half_span / component)
            } else {
                None
            }
        };
        // The slab test, one axis at a time: the exit is the NEAREST positive
        // crossing, because a ray leaving a box leaves through the first plane
        // it reaches.
        let x = along(self.bounds.max.x - p.x, dir.x)
            .or_else(|| along(p.x - self.bounds.min.x, -dir.x));
        let y = along(self.bounds.max.y - p.y, dir.y)
            .or_else(|| along(p.y - self.bounds.min.y, -dir.y));
        let t = match (x, y) {
            (Some(x), Some(y)) => x.min(y),
            (Some(x), None) => x,
            (None, Some(y)) => y,
            (None, None) => return f32::INFINITY,
        };
        t * dir.length()
    }

    /// Distance from `p` to the nearest stage edge (0 when already outside).
    /// The corner-pressure feature L2 scores stage position risk with.
    pub fn distance_to_edge(&self, p: ae::Vec2) -> f32 {
        if self.offstage(p) {
            return 0.0;
        }
        (p.x - self.bounds.min.x)
            .min(self.bounds.max.x - p.x)
            .min(p.y - self.bounds.min.y)
            .min(self.bounds.max.y - p.y)
    }
}

/// One other actor perceived in the viewport. Controller-neutral: just the
/// facts a brain needs to decide, with hostility already resolved relationally
/// (non-player-centric) at build time, so the brain reads `hostile_to_self`
/// instead of pattern-matching factions.
#[derive(Clone, Debug, Default)]
pub struct PerceivedActor {
    /// Stable actor id (matches the body's config id) — the key [`WorldMemory`]
    /// remembers it under.
    pub id: String,
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub facing: f32,
    /// The half of the perceived body's collision box in the body's OWN frame:
    /// `x` along its side axis and `y` along its DOWN. It is not turned to the
    /// world axes. A reader lays it out with a frame: the body's own
    /// ([`Self::gravity_down`]) when the reader asks about this body's own
    /// motion or swing; the rollout projects it on the viewer's.
    pub half_extent: ae::Vec2,
    /// Bounds of visible hurt regions in world axes, relative to the body.
    /// Keep this offset with the sighting when the fighter predicts motion.
    pub hurt_bounds: Option<ae::Aabb>,
    /// The DOWN of this body's own frame (its resolved gravity), or `None`
    /// when it has none. Visible: a body stands on the floor its gravity
    /// gives it. Its `facing` and its swing's reach are along the side axis
    /// of this frame, not of the viewer's.
    pub gravity_down: Option<ae::Vec2>,
    pub faction: ActorFaction,
    /// True iff the viewing body's faction is hostile to this actor's faction
    /// (resolved against `FactionRelations` at build time). The relational,
    /// non-player-centric "is this a target" signal (invariants behind S3e).
    pub hostile_to_self: bool,
    /// A visible member of this body's side.
    pub ally: bool,
    /// This body joined the fight against this specific opponent.
    pub provoker: bool,
    /// Positive damage for a health finish. A percent meter has no such limit.
    pub damage_to_defeat: Option<std::num::NonZeroI32>,
    pub alive: bool,
    pub on_ground: bool,
    /// Whether this body currently has its reactive guard raised (S3c) — a brain
    /// can read it to avoid throwing into a block.
    pub shield_raised: bool,
    /// What it is doing, as read off the animation. The punish window.
    pub phase: BodyPhase,
    /// Seconds left in `phase`, where the body knows (windup / active / hitstun).
    /// `0.0` for `Neutral` and for phases with no authored clock. Frame data is
    /// public knowledge; a player who studied the character has this number.
    pub phase_remaining: f32,
    /// The reach of the move this body plays, from the move's own hitboxes
    /// (`MoveFrameData::reach`, Q35), or `None` when it plays no move. Seen
    /// as the phase is: a player who knows the character knows how far its
    /// swing reaches.
    pub attack_reach: Option<f32>,
    /// A shield cannot stop a grab.
    pub attack_captures: bool,
    /// How far this body threatens before it swings: the longest reach among
    /// its grounded normals and smashes (`MoveFrameData::reach`, measured
    /// from the front of the body as `attack_reach` is). `None` for a body
    /// with no moveset. Frame data a player who knows the character knows;
    /// a spacing objective stands just outside it.
    pub threat_reach: Option<f32>,
    /// Seconds left in the visible protection window after a hit.
    pub protection_remaining: f32,
    /// Falling out of a launch, so this body's next landing is a knockdown
    /// unless it techs. Visible from across the stage, which is why a watcher
    /// gets it and not only the body itself.
    pub tumbling: bool,
    /// HANGING ON A LEDGE — not climbing out of one, hanging on it.
    ///
    /// ⭐ THE EDGE-GUARD WINDOW, and without this fact nothing could see it. A
    /// body on the ledge is off the stage and has to come back through you: it
    /// cannot walk, cannot shield, and every way out of the hang is a committed
    /// animation on a clock. That is the most punishable state in the genre, and
    /// it read as ORDINARY NEUTRAL here — `phase` is `Neutral`, the hang is
    /// inside the room's box so `offstage` is false, and `is_punishable` only
    /// knows about swings and hitstun.
    pub ledge_hanging: bool,
    /// Accumulated damage — the smash-percent axis (CM1). Kill potential scales
    /// off it, so L2 cannot score a finisher without it.
    pub damage_taken: i32,
    /// This body's max health, so `damage_taken` normalizes. `0` = unknown.
    pub health_max: i32,
    /// Knockback weight (CM1): heavier bodies launch less under the same growth
    /// term. `1.0` is the reference body.
    ///
    /// ⚠ **NOT PRIVILEGED STATE.** A fighter can see who they are fighting, and
    /// how heavy a body is is exactly what it looks like. It rides here because
    /// the launch law divides the percent term by it — see [`LaunchLaw`] — and
    /// a brain that omitted it ranked its own finishers in the wrong order
    /// against anybody who is not the reference body.
    ///
    /// ⚠ `0.0` from a fixture that says nothing reads as the reference body:
    /// `launch_speed` treats a non-positive weight as `1.0`, which is the same
    /// answer the hit resolver gives a body carrying no `CombatTuning`.
    pub knockback_weight: f32,
}

impl PerceivedActor {
    /// `damage_taken / health_max`, clamped to `0..=1`. `0.0` when max is unknown.
    pub fn damage_frac(&self) -> f32 {
        if self.health_max <= 0 {
            return 0.0;
        }
        (self.damage_taken as f32 / self.health_max as f32).clamp(0.0, 1.0)
    }
}

/// One projectile perceived in the viewport. `hostile_to_self` is the threat
/// filter: a projectile fired by a faction hostile to the viewer can damage it.
#[derive(Clone, Copy, Debug)]
pub struct PerceivedProjectile {
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub damage: i32,
    /// True iff this projectile's firing faction is hostile to the viewer
    /// (i.e. it can hurt me). Resolved relationally at build time.
    pub hostile_to_self: bool,
}

impl PerceivedProjectile {
    /// Whether this projectile is closing on `target` (its velocity has a
    /// positive component along `target - pos`). A cheap "incoming" test the
    /// brain uses to decide whether to dodge.
    pub fn is_closing_on(&self, target: ae::Vec2) -> bool {
        self.vel.dot(target - self.pos) > 0.0
    }
}

/// The perceived kind of a solid, distilled from the engine's `BlockKind` to the
/// facts perception cares about. Drives the tactical queries: which solids block
/// sight (line-of-fire) versus which block a body's path (reachability).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolidKind {
    /// Full collision both axes; blocks sight and movement.
    Solid,
    /// Blink-through wall: full collision, blocks sight and movement (a brain
    /// without the blink-through upgrade treats it as `Solid`).
    BlinkWall,
    /// Landing platform: solid only when crossed from the gravity side. Does not
    /// block sight; treated as passable for a coarse reachability test.
    OneWay,
    /// Reset/damage surface — does not block sight or movement, but a brain may
    /// want to avoid pathing through it.
    Hazard,
}

impl SolidKind {
    /// Whether a solid of this kind blocks line-of-sight / line-of-fire. Full
    /// collision surfaces block; thin platforms and hazards do not.
    pub fn blocks_sight(self) -> bool {
        matches!(self, Self::Solid | Self::BlinkWall)
    }
}

/// A solid block clipped into the viewport — the local terrain a brain reasons
/// over. Carries the same `ae::Aabb` the body physically collides against, so
/// tactical queries reuse the real geometry rather than a parallel sensor.
#[derive(Clone, Copy, Debug)]
pub struct PerceivedSolid {
    pub aabb: ae::Aabb,
    pub kind: SolidKind,
    /// A gate solid that is open for THIS body (Q54, `GatePass`): the body
    /// passes through it, so its movement queries do not stand on it or stop
    /// at it. It still blocks the body's line of fire, because the body's
    /// projectile meets it as solid.
    pub open_for_self: bool,
}

/// Where a recovering body is against the floor it goes back to
/// ([`WorldView::recovery_ledge`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecoveryLedge {
    /// The observed floor for this approach.
    pub floor: ae::Aabb,
    /// From the centre of the body to the centre of the floor, on the side
    /// axis of the body (the `x` of its local stick).
    pub toward: f32,
    /// The feet of the body are lower than the top of the floor: it cannot
    /// land there yet.
    pub below_top: bool,
    /// Below the top AND the footprint is over the floor: the body is under
    /// it, and the floor stops a jump.
    pub under: bool,
    /// Below the top, not under it, and the head above the floor's bottom:
    /// the body is level with the floor's side face, so going in meets the
    /// face and the ledge rather than the underside.
    pub beside: bool,
}

/// Feet this near the top of a floor are on it, not below it.
const RECOVERY_LEDGE_TOLERANCE: f32 = 0.5;

/// A portal aperture perceived in the viewport — the data a brain needs to
/// route through it (invariant I10 / S5's portal navigation). Plain data: no
/// dependency on the portal crate, so the perception value stays headless and
/// the builder (gameplay layer) converts the live `PlacedPortal` into this.
#[derive(Clone, Copy, Debug)]
pub struct PerceivedPortal {
    /// Aperture center on the surface (world px).
    pub pos: ae::Vec2,
    /// Unit outward normal of the surface the aperture sits on (±x / ±y).
    pub normal: ae::Vec2,
    /// Oriented half-extent of the opening (world px).
    pub half_extent: ae::Vec2,
    /// Stable key identifying which pair this aperture belongs to. The linked
    /// exit is the other portal with the same key — a brain entering one emerges
    /// at the other. (The gameplay builder derives this from `PortalChannel`.)
    pub channel_key: u64,
}

/// The viewing body's own state — kinematics plus per-capability availability
/// (what it can actually do right now, the body-enforced floor of invariant I3).
#[derive(Clone, Copy, Debug, Default)]
pub struct SelfView {
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub facing: f32,
    /// The half of the body's collision box in its OWN frame: `x` along its
    /// side axis and `y` along [`Self::gravity_down`]. It is not turned to the
    /// world axes: the recovery lens hands it to a kernel body, which turns
    /// it, and the rollout projects on `side` and `down`.
    pub half_extent: ae::Vec2,
    /// Local gravity direction (unit). Frame-agnostic reasoning projects against
    /// this; defaults to screen-down `(0, 1)`.
    pub gravity_down: ae::Vec2,
    pub on_ground: bool,
    /// The body's current run gait.
    pub running: bool,
    /// The floor (px) this body needs to stop from its present speed along
    /// `x`, if it brakes as hard as its own motion law lets it
    /// (`MotionModel::ground_stop_distance`). A brain adds it to its ledge
    /// margin: a body that coasts needs more floor than a body that walks.
    /// `0` for a body at rest, and for a view that no body law built.
    pub stop_distance: f32,
    /// Ground braking rate with no steering input, in px/s².
    pub ground_coast_decel: f32,
    /// Speed lost along the facing direction on an attack press, in px/s.
    pub slash_recoil: f32,
    pub alive: bool,
    pub faction: ActorFaction,
    /// Ranged attack available this tick (cooldown elapsed + capability present).
    pub can_fire: bool,
    /// Blink available this tick (capability + cooldown).
    pub can_blink: bool,
    /// WHAT THE SHARED BURST BUTTON WOULD DO IF PRESSED THIS TICK.
    ///
    /// Dodge and dash are ONE input; which one a press produces is decided by the body's
    /// current state — grounded or not, dodge cooldown, air-dodge budget and endlag, dash
    /// charges — and not by which abilities the body owns. `apply_dodge` declines on cooldown
    /// WITHOUT consuming the buffered press, so `apply_dash` takes it: a brain reading
    /// capabilities decides *I am dodging* and the body dashes.
    ///
    ///  [`ambition_platformer2d_core::resolve_burst_maneuver`] is the one rule,
    /// and this field is its answer. The brain is handed a fact.
    pub burst: ambition_platformer2d_core::BurstManeuver,
    /// `0` on the ground is normal — the count refreshes on landing.
    pub air_jumps_left: u8,
    /// Airborne after its last recovery, and unable to act until it lands
    /// (the body's helpless episode). Where it lands is its only question.
    pub helpless: bool,
    /// Reactive guard available (capability present).
    pub can_shield: bool,
    /// What self is doing. `Disadvantage` (§1's L1 state) is `Hitstun` here.
    pub phase: BodyPhase,
    /// Seconds left in `phase` (see [`PerceivedActor::phase_remaining`]).
    pub phase_remaining: f32,
    /// Seconds left in the protection window after a hit.
    pub protection_remaining: f32,
    /// Falling out of a launch: the next landing is a knockdown unless it is
    /// teched. See [`PerceivedActor::tumbling`] — a body cannot know this about
    /// itself more precisely than a watcher knows it.
    pub tumbling: bool,
    /// Self's accumulated damage — the smash-percent axis (CM1).
    pub damage_taken: i32,
    /// Self's max health. `0` = unknown.
    pub health_max: i32,
    /// Somebody is holding this body. Its ordinary options are gone; what it
    /// can do about that is escape, which does not exist yet.
    ///
    /// a READ MODEL, not the authority. `CapturedBy` is the relationship
    /// and it lives in combat; a brain that queried it directly would be a
    /// second reader of ECS state from inside a pure decision, which is the
    /// thing this whole perception layer exists to prevent.
    pub captured: bool,
    /// How long it has been held, in scaled seconds. `0.0` when free.
    pub captured_for: f32,
    /// This body is holding somebody. Its ordinary options are gone too, and
    /// the ones it has instead are the capture context: pummel, or throw.
    pub holding_captive: bool,
    /// `0` when it holds nobody. The capture policy's whole input today.
    pub pummels_landed: u8,
}

impl SelfView {
    /// Acceleration frame defining this body's local side/down axes.
    pub fn acceleration_frame(&self) -> ae::AccelerationFrame {
        ae::AccelerationFrame::new(self.gravity_down)
    }

    /// `damage_taken / health_max`, clamped to `0..=1`. `0.0` when max is unknown.
    pub fn damage_frac(&self) -> f32 {
        if self.health_max <= 0 {
            return 0.0;
        }
        (self.damage_taken as f32 / self.health_max as f32).clamp(0.0, 1.0)
    }
}

/// How much perception a brain needs supplied to it (ADR 0034, increment 1).
///
/// ⭐ **A DECLARATION, NOT AN INFERENCE.** The engine builds a `WorldView` for
/// every perceiving body and maintains its belief store, unconditionally; at
/// `hall_of_characters` that is ~88% of the decision phase, spent on 129 bodies
/// whose brain cannot read a view. This vocabulary is what lets a brain say so.
///
/// ⛔⛔ **`None` IS NOT "DOES NOT TAKE `&WorldView`".** Most simple arms never see
/// a `WorldView` and still steer by `snapshot.target_pos` / `target_alive`,
/// which `believed_target` fills from the belief store. Classifying by the tick
/// function's SIGNATURE would put `MeleeBrute` in `None` and break every brute
/// in the game — it reads the target through `to_character_ai_snapshot`, which
/// maps `player_pos: self.target_delta_local()`. The mapping is by what an arm
/// READS, and it is checked by an exhaustive match plus a test per variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PerceptionRequirement {
    /// Nothing. No view built, no belief maintained, memory stays empty.
    ///
    /// ⚠ "STAYS EMPTY" IS ENFORCED, NOT ASSUMED — and until 2026-09-02 it was
    /// only true of a body that STARTED here. A live brain can BECOME `None`
    /// (`BrainCommand` swapping in a StandStill), and nothing on that road
    /// cleared the belief, so it froze instead: switch back later and the body
    /// resurrects a hostile that may have died or left the room. The invariant
    /// lives at the decision site rather than on every brain-changing road —
    /// see the actor kernel's `enforce_empty_belief_for_none`.
    #[default]
    None,
    /// One target belief — enough to acquire, hold and lose a foe.
    TargetBelief,
    /// The tactical view: the stage, terrain, projectiles, portals, and the
    /// actors this body ATTENDS TO — at most [`TACTICAL_ATTENTION`] of them,
    /// the rest folded into [`AttentionRemainder`]. The attended actors are
    /// also the body's whole direct evidence this tick: memory refresh,
    /// direct acquisition and crew reports read that set, not the visible
    /// crowd. See `bounded-perception-and-attention.md`.
    TacticalWorld,
}

/// How many other actors a `TacticalWorld` view carries exactly; every
/// visible actor beyond that is folded into [`AttentionRemainder`].
///
/// ⭐ 16, FROM THE MEASUREMENT AND NOT FROM TASTE. The MEAN `kept` per viewer
/// saturates at ~14.4 in a 130-body hall at the shipped viewport (n = 65 and
/// 130 alike) and is 5-12 at smaller casts, so the mean never reaches the cap
/// there; the densest single viewer in that run saw 21 and is cut to 16
/// (yardrat's sweep, 2026-09-03: `kept_max` 21 → 16 at 480x320, population
/// 130 re-brained to `medium_striker` — NOT the shipped cast, which is
/// authored `stand_still` and builds no view). It binds hard in the regime
/// the budget is FOR — density, where `visible` climbed to 124 at 6x the
/// viewport and `kept` reads 16.0 flat; before the cap `Decide` went 0.24 →
/// 1.99 ms/tick there, linear in `kept` at ~23 µs per perceived peer. The
/// budget caps that term; a fighter attending to sixteen costs what the hall
/// costs today whatever the crowd around it.
///
/// ⛔ SELECTION IS DETERMINISTIC AND LIVING HOSTILES COME FIRST: a foe is never
/// displaced from attention by a nearer friend, so `nearest_hostile()` on the
/// capped view is the same foe the uncapped view would name (pinned by test).
/// Ties break on distance, then on id, so two peers' input order never
/// changes who is kept — `WorldMemory` is rollback state and reads this set.
pub const TACTICAL_ATTENTION: usize = 16;

/// The visible actors a `TacticalWorld` view did NOT carry exactly — the
/// aggregate remainder the attention budget owes, so a brain can still tell
/// "sixteen foes and nobody else" from "sixteen foes and forty more behind
/// them". Counts and one distance; no ids, because the remainder is what
/// attention is not spent on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AttentionRemainder {
    /// Visible actors beyond the cap, all factions.
    pub actors: usize,
    /// Of those, alive and hostile to this body.
    pub hostiles: usize,
    /// Squared distance to the nearest living hostile that did NOT make the cut, if
    /// any — the pressure a crowd exerts even when nothing in it is attended.
    pub nearest_unattended_hostile_dist_sq: Option<f32>,
}

impl PerceptionRequirement {
    /// Whether a `WorldView` has to be constructed at all.
    pub fn needs_world_view(self) -> bool {
        matches!(self, Self::TacticalWorld)
    }

    /// Whether the belief store has to be maintained this tick.
    ///
    /// ⛔ `TacticalWorld` needs it too: a fighter that loses sight of a foe
    /// pursues from the same memory a skirmisher does.
    pub fn needs_target_belief(self) -> bool {
        matches!(self, Self::TargetBelief | Self::TacticalWorld)
    }

    /// The demand that serves both consumers: the richer of the two.
    pub fn union(self, other: Self) -> Self {
        let rank = |need: Self| match need {
            Self::None => 0,
            Self::TargetBelief => 1,
            Self::TacticalWorld => 2,
        };
        if rank(other) > rank(self) { other } else { self }
    }
}

/// What a body's admitted MODULE consumers demand of its perception, and the
/// product the native decision prepared for them on this step (OBS3).
///
/// Every body whose controller a think binding names carries one. The combat
/// extension resolves `demand` from those bindings (a sighted think binding
/// asks for `TargetBelief`, an authoritative one for nothing) and removes the
/// component when no binding is left. The native decision maintains memory for
/// the UNION of its own brain's need and this one, so a module's demand owns
/// maintenance even over a native `None` fallback. A module's request cannot
/// grant itself broader knowledge: it receives what this body sees.
///
/// Demand is stable across steps; the decision product is not. The demand
/// resolver clears `decision` at every execution, before the native decision
/// owner's eligibility filters, and only that owner writes it back, for a body
/// it actually decided. A dormant or skipped body therefore has no current
/// product, and no module decides for it from an old one.
///
/// Derived each step before it is read, so it is not rollback state.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct ModuleObservation {
    /// The module consumers' demand.
    pub demand: PerceptionRequirement,
    /// What this step's native decision prepared for the body's modules, or
    /// `None` when no decision ran for it on this step.
    pub decision: Option<ModuleDecision>,
}

/// The product one native decision prepares for a body's module consumers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModuleDecision {
    /// The target this decision believes in: `None` when the body believes in
    /// no target (no target evidence, not an empty room). A remembered
    /// position is a valid belief of a new decision.
    pub believed: Option<ae::Vec2>,
}

/// Everything a body perceives this tick — the headless, controller-neutral
/// world-out value (invariant I5). Built per body, any faction.
#[derive(Clone, Debug, Default)]
pub struct WorldView {
    pub self_view: SelfView,
    pub viewport: Viewport,
    /// The whole stage, NOT viewport-clipped — a fighter can see the blastzones.
    pub stage: StageView,
    /// THE DEATH LINE: the box the kernel resets a body past — the room plus
    /// the margins the stage authored, infinite along an axis the stage never
    /// closed. `None` when no builder supplied one (a fixture), and
    /// [`Self::death_line`] then answers with the room box, which is what every
    /// fixture meant before this field existed.
    pub blast: Option<ae::Aabb>,
    /// Other actors inside the viewport (self excluded).
    pub actors: Vec<PerceivedActor>,
    /// Projectiles inside the viewport.
    pub projectiles: Vec<PerceivedProjectile>,
    /// Local solid terrain clipped to the viewport.
    pub terrain: Vec<PerceivedSolid>,
    /// Portal apertures inside the viewport (for S5 routing).
    pub portals: Vec<PerceivedPortal>,
    /// Sim time (scaled clock seconds) this view was taken.
    pub sim_time: f32,
    /// What `actors` left out: visible actors beyond [`TACTICAL_ATTENTION`].
    /// Zero everywhere while the cap does not bind, which is every shipped
    /// room today.
    pub remainder: AttentionRemainder,
    /// What the STAGE'S RULESET and this body's own rage contribute to any
    /// launch it throws. See [`LaunchLaw`].
    pub launch_law: LaunchLaw,
}

/// The half of the launch law that is a fact about the STAGE and the ATTACKER,
/// so a brain ranking its kit against one opponent reads it once.
///
/// ⛔⛤ **THE BRAIN USED TO EVALUATE `base + growth × victim_damage` AND ARGUE
/// THE REST AWAY.** [`ambition_entity_catalog::LaunchEnvelope`]'s own doc said
/// the omitted factors are *"COMMON to every candidate one attacker weighs
/// against one opponent, so none of them can reorder a kit"*. They multiply the
/// PERCENT TERM and not `base`, so they move the CROSSOVER between two
/// candidates — see [`ambition_entity_catalog::launch`] for the arithmetic and
/// for the George Booul pair that crosses the wrong way without them.
///
/// ⚠ **THIS IS NOT PRIVILEGED STATE.** A ruleset's percent curve is a property
/// of the stage the fighter is standing on, and a body knows how hurt it is;
/// the no-cheat rule is about the OPPONENT's hidden state, and this is neither
/// hidden nor the opponent's.
///
/// ⚠ **AND ONE FACTOR IS DELIBERATELY ABSENT: PER-MOVE STALING.** The runtime
/// folds a move's own staleness into `growth_scale`, and a brain with no
/// move-usage history cannot. That one genuinely CAN reorder a kit, so it is
/// named here rather than argued away — it is the whiff/usage memory slice on
/// the BRAIN row, and until then a repeated finisher is priced a little high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaunchLaw {
    /// The ruleset's scale on the percent term. `1.0` is the law as first
    /// written, and the smash stage declares more than that.
    pub growth_scale: f32,
    /// The ruleset's per-`base` steepening.
    pub growth_base: ambition_entity_catalog::launch::GrowthBaseCurve,
    /// The ruleset's FALLBACK growth, for a volume that authors
    /// `knockback_growth: None`. See
    /// [`ambition_entity_catalog::launch::LaunchConditions::ruleset_growth`]:
    /// without it the brain reads every such volume as a set launch, which on
    /// a stage that declares one is a 350% error and the wrong rage rule.
    pub ruleset_growth: f32,
    /// This body's own rage multiplier, already resolved. `1.0` in a game that
    /// declares no rage.
    pub rage: f32,
    /// The ruleset's scale on a growing launch's base. `1.0` undeclared.
    pub base_scale: f32,
}

impl Default for LaunchLaw {
    /// The undeclared world: no percent scale, identity curve, no rage — which
    /// is every Ambition room, and what a fixture that says nothing means.
    fn default() -> Self {
        Self {
            growth_scale: 1.0,
            growth_base: ambition_entity_catalog::launch::GrowthBaseCurve::IDENTITY,
            ruleset_growth: 0.0,
            rage: 1.0,
            base_scale: 1.0,
        }
    }
}

impl LaunchLaw {
    /// The full conditions for a launch thrown at `victim`.
    ///
    /// ⭐ The one seam where the stage's half and the victim's half meet, so a
    /// scorer cannot assemble them two ways.
    pub fn against(
        self,
        victim: &PerceivedActor,
    ) -> ambition_entity_catalog::launch::LaunchConditions {
        ambition_entity_catalog::launch::LaunchConditions {
            victim_damage: victim.damage_taken,
            victim_weight: victim.knockback_weight,
            growth_scale: self.growth_scale,
            growth_base: self.growth_base,
            ruleset_growth: self.ruleset_growth,
            rage: self.rage,
            base_scale: self.base_scale,
        }
    }
}

/// Where a body stands, on the two axes of its own frame. Built by
/// `WorldView::footing` for the floor questions.
struct Footing {
    side: ae::Vec2,
    down: ae::Vec2,
    /// The feet of the body on its DOWN axis.
    feet: f32,
    /// The centre of the body on its side axis.
    centre: f32,
    /// Half the footprint of the body, on its side axis.
    half_width: f32,
    /// Half the body, toward its DOWN.
    height: f32,
}

impl Footing {
    /// The face of `solid` a body that falls toward its DOWN meets, on the
    /// DOWN axis.
    fn top_of(&self, solid: &ae::Aabb) -> f32 {
        WorldView::span_on(solid, self.down).0
    }

    /// Is the footprint of the body over `solid`, on the side axis?
    ///
    /// ⛔ STRICT, as the kernel is. A body flush with a solid's side shares
    /// only an edge with it, and the kernel's sweep rejects that grazing
    /// contact (`reject_grazing_contact`), so the body falls past the solid.
    /// Measured 2026-12-16, the Admiral at rung 5: horizontal collision left
    /// him flush with the stage's side, and an inclusive test read "ground
    /// below" there. He was classified as Disadvantage, not Recovery, air
    /// dodged in place, and the dodge's endlag locked out his up-B.
    fn is_over(&self, solid: &ae::Aabb) -> bool {
        let (low, high) = WorldView::span_on(solid, self.side);
        low < self.centre + self.half_width && high > self.centre - self.half_width
    }

    /// See `WorldView::horizontal_gap`.
    fn gap_to(&self, solid: &ae::Aabb) -> f32 {
        WorldView::horizontal_gap(WorldView::span_on(solid, self.side), self.centre)
    }
}

impl WorldView {
    /// How much floor is left in a direction, from the solid underfoot.
    ///
    /// `None` means no supporting solid was perceived — an AIRBORNE body, or a
    /// view whose terrain was never built. Neither is a ledge question, and
    /// reading "I cannot see the floor" as "the floor ends here" would freeze
    /// every brain in a composition that does not build terrain.
    ///
    /// On an enclosed room the room's edge and the floor's edge coincide, which is why nothing
    /// needed this until the smash stage — the first room in this engine you can walk out of.
    /// On a platform stage a body at the very edge of the floor is still 110px from the room
    /// boundary, so every "am I cornered" question answered against the stage says no while the
    /// fighter walks into the sky.
    ///
    /// One authority, because L1 asks it to classify and L2 asks it to score, and
    /// two implementations of "where does the floor end" would drift the moment
    /// one of them learned about one-way platforms.
    ///
    /// `toward` is a sign on the body's own side axis
    /// ([`Self::side_sign_toward`]), and the floor is measured on that axis, as
    /// [`Self::supporting_floor`] finds it. Under screen-down gravity that axis
    /// is world x.
    pub fn floor_ahead(&self, toward: f32) -> Option<f32> {
        let support = self.supporting_floor()?;
        let at = self.footing();
        let (low, high) = Self::span_on(&support, at.side);
        Some(if toward >= 0.0 { high - at.centre } else { at.centre - low })
    }

    /// The sign of `at` from this body on its own side axis: the direction a
    /// stick toward `at` runs, and the `toward` that [`Self::floor_ahead`]
    /// takes. `f32::signum`, so a point straight along the gravity axis reads
    /// as `1.0`.
    pub fn side_sign_toward(&self, at: ae::Vec2) -> f32 {
        let me = &self.self_view;
        (at - me.pos).dot(me.acceleration_frame().side).signum()
    }

    /// The solid I am standing on, as its full box — the authority behind
    /// [`Self::floor_ahead`], exposed because a body's *simulated* future needs
    /// the floor's EXTENT and not just the distance to one of its edges (the
    /// fighter brain's rollout walks a shadow body around and has to know when it
    /// has run out of ground).
    /// The floor a body would land on, standing or not.
    ///
    /// [`Self::supporting_floor`] answers only within about a body-height of
    /// the feet, because its question is *"what am I standing on"*. An AIRBORNE
    /// body has no supporting floor by that definition and therefore went blind
    /// about the platform exactly during recovery — the one moment the platform's
    /// extent decides whether it lives.
    ///
    /// This asks the other question: *"what is under me, if anything."* The
    /// nearest solid below the body's footprint, at any distance. `None` means
    /// there is genuinely nothing beneath — which for a fighter over the
    /// blastzone is the true and useful answer.
    /// Is this perceived solid something a body can STAND on?
    ///
    /// ⛔⛔ `BlinkWall` WAS MISSING, and [`SolidKind::BlinkWall`]'s own doc says
    /// it should not be: *"full collision, blocks sight and movement (a brain
    /// without the blink-through upgrade treats it as `Solid`)"*. Three floor
    /// questions each spelled `Solid | OneWay` inline and all three disagreed
    /// with that sentence — so a fighter standing on a platform contributed as
    /// a blink-passable block reported `ground=true supported=false
    /// floor_edge=None`, and every ledge question in the brain read through the
    /// false one.
    ///
    /// ⛔⛔ THIS COULD NOT LAND ALONE, and that is worth knowing before touching
    /// it again. The block in question was the SMASH DEMO'S RESPAWN PLATFORM,
    /// which was rebuilt under the protected fighter every tick — so making it
    /// visible handed the rollout a floor defined as *"wherever I am"*, whose
    /// perceived edge is a constant 48px however far the body walks. Every verb
    /// was then judged to walk off it and vetoed, every tick, and the ladder's
    /// level 6 regressed to its exact pre-fix numbers. The platform is placed
    /// ONCE now (`ambition_demo_smash::hold_the_respawn_platforms`), and the
    /// two changes were measured together.
    ///
    /// ⚠ `Hazard` is NOT ground and stays out: it *"does not block sight or
    /// movement"*, so nothing stands on it.
    fn is_standable(kind: SolidKind) -> bool {
        matches!(
            kind,
            SolidKind::Solid | SolidKind::OneWay | SolidKind::BlinkWall
        )
    }

    /// Whether this body can stand on `solid`: a standable kind, and not a gate
    /// that is open for the body. Every floor query asks this one question.
    pub fn stands_on(solid: &PerceivedSolid) -> bool {
        Self::is_standable(solid.kind) && !solid.open_for_self
    }

    /// How far `x` is from a solid's horizontal span — ZERO when the body's
    /// centre is over it, and the size of the overhang when it is not.
    ///
    /// ⛔⛔ **THE TIE-BREAK BETWEEN TWO FLOORS AT THE SAME HEIGHT USED TO BE
    /// TERRAIN LIST ORDER, WHICH IS NOT A FACT ABOUT THE BODY.** Both floor
    /// queries pick the nearest solid under the body's FOOTPRINT — deliberately
    /// the footprint and not the centre, so a body on the very lip of a
    /// platform is not blind about the edge it is standing on — and `min_by`
    /// returns the FIRST minimum. Two platforms at one height are exactly tied,
    /// so both bodies took whichever the terrain list happened to hold first.
    ///
    /// ⚠ MEASURED 2026-09-21 in a zero-noise MIRROR bout, where every symmetry
    /// is exact by construction: `smash_george_booul` against itself, seat 0 at
    /// `x=302` and seat 1 at `x=338` — mirror images about the 320 centre —
    /// **both reported `support_x=[240..336]`**, seat 0's respawn platform.
    /// Seat 1 was standing on its opponent's floor. `floor_ahead` is exactly
    /// right given that box, so seat 1 read `floor_edge=-3` (past the lip)
    /// against its twin's `+35`, classified `Disadvantage` where its twin
    /// classified `Neutral`, and lost `Approach` from its offered verbs. The
    /// respawn platforms are the population that makes this reachable: there is
    /// one per seat, at one height, 96px wide and 64px apart, so a body between
    /// them overlaps both.
    ///
    /// ⇒ SIGNED, and the sign is what removes the last of the list order.
    /// Negative means the body's centre is over the solid, by how far from the
    /// nearer edge; positive means it is past the end, by the overhang. So the
    /// smaller value is *"the floor I am furthest from falling off"*, which
    /// separates two floors the body is over as well as two it is beside.
    /// Clamping at zero would make every containing floor tie again and hand
    /// those back to the list.
    ///
    /// ⚠ It mirrors exactly because it is a distance from `pos.x`: reflect the
    /// body and the solid about any axis and both terms swap, so the order
    /// between two candidates is unchanged. A position in a list has no such
    /// property, which is the whole bug.
    fn horizontal_gap(span: (f32, f32), x: f32) -> f32 {
        (span.0 - x).max(x - span.1)
    }

    /// The two axes a floor question is asked on: the side axis of the body
    /// and its DOWN. In normal gravity they are world x and world y.
    ///
    /// A floor is toward the DOWN of the body, and its footprint is on its
    /// side axis. [`SelfView::half_extent`] is on these same axes.
    fn floor_axes(&self) -> (ae::Vec2, ae::Vec2) {
        let frame = self.self_view.acceleration_frame();
        (frame.side, frame.down)
    }

    /// The extent of a box on a unit axis, as (low, high).
    fn span_on(aabb: &ae::Aabb, axis: ae::Vec2) -> (f32, f32) {
        let (a, b) = (aabb.min.dot(axis), aabb.max.dot(axis));
        (a.min(b), a.max(b))
    }

    /// What every floor question measures: the feet of the body on its DOWN
    /// axis, and its centre and half footprint on its side axis.
    fn footing(&self) -> Footing {
        let me = &self.self_view;
        let (side, down) = self.floor_axes();
        Footing {
            side,
            down,
            feet: me.pos.dot(down) + me.half_extent.y,
            centre: me.pos.dot(side),
            half_width: me.half_extent.x,
            height: me.half_extent.y,
        }
    }

    /// The floor a recovering body goes back to, and where the body is
    /// against it: the standable solid nearest the body on its side axis.
    /// `None` when the view has no floor.
    ///
    /// A body below the top of that floor cannot land on it. If it goes in,
    /// it goes UNDER the floor, and the floor stops its jumps. So the
    /// recovery needs the height of the body against the top, and not only
    /// the side the floor is on.
    pub fn recovery_ledge(&self) -> Option<RecoveryLedge> {
        self.recovery_ledge_with(None, false)
    }

    /// Keep the selected floor while the body can land on it from above.
    pub fn recovery_landing(&self, preferred: Option<ae::Aabb>) -> Option<RecoveryLedge> {
        self.recovery_ledge_with(preferred, true)
    }

    fn recovery_ledge_with(&self, preferred: Option<ae::Aabb>, landing_only: bool) -> Option<RecoveryLedge> {
        let at = self.footing();
        let below = |floor: &ae::Aabb| at.feet > at.top_of(floor) + RECOVERY_LEDGE_TOLERANCE;
        let ahead = |solid: &ae::Aabb| {
            let (low, high) = Self::span_on(solid, at.side);
            ((low + high) * 0.5 - at.centre) * self.self_view.facing
        };
        let floor = self
            .terrain
            .iter()
            .filter(|solid| Self::stands_on(solid))
            .filter(|solid| !landing_only || !below(&solid.aabb))
            .min_by(|a, b| {
                (preferred == Some(b.aabb)).cmp(&(preferred == Some(a.aabb)))
                    .then_with(|| at.gap_to(&a.aabb).total_cmp(&at.gap_to(&b.aabb)))
                    // Two floors at one side distance: the one nearer the
                    // feet. Not the list order (see `horizontal_gap`).
                    .then_with(|| {
                        (at.top_of(&a.aabb) - at.feet)
                            .abs()
                            .total_cmp(&(at.top_of(&b.aabb) - at.feet).abs())
                    })
                    // ⛔ MIRROR (Q49): twin floors seen from the centre line
                    // tie on both, and the list order is not a fact about
                    // the body. The floor on the side the body faces wins.
                    .then_with(|| ahead(&b.aabb).total_cmp(&ahead(&a.aabb)))
            })?;
        let (low, high) = Self::span_on(&floor.aabb, at.side);
        let below_top = below(&floor.aabb);
        let under = below_top && at.is_over(&floor.aabb);
        let bottom = Self::span_on(&floor.aabb, at.down).1;
        Some(RecoveryLedge {
            floor: floor.aabb,
            toward: (low + high) * 0.5 - at.centre,
            below_top,
            under,
            beside: below_top && !under && at.feet - 2.0 * at.height < bottom,
        })
    }

    pub fn floor_below(&self) -> Option<ae::Aabb> {
        let at = self.footing();
        self.terrain
            .iter()
            .filter(|solid| Self::stands_on(solid))
            .filter(|solid| at.is_over(&solid.aabb) && at.top_of(&solid.aabb) >= at.feet - at.height)
            .min_by(|a, b| {
                (at.top_of(&a.aabb) - at.feet)
                    .total_cmp(&(at.top_of(&b.aabb) - at.feet))
                    // Ties are real and common — see `horizontal_gap`.
                    .then_with(|| at.gap_to(&a.aabb).total_cmp(&at.gap_to(&b.aabb)))
            })
            .map(|solid| solid.aabb)
    }

    pub fn supporting_floor(&self) -> Option<ae::Aabb> {
        let at = self.footing();
        let support = self
            .terrain
            .iter()
            .filter(|solid| Self::stands_on(solid))
            .filter(|solid| {
                // the body's FOOTPRINT, not its centre. This compared
                // `me.pos.x` against the solid's span, so a body standing on the
                // very lip of a platform — centre a few px past the edge, feet
                // still on it, `on_ground` still true — matched NO solid, and
                // `floor_ahead` answered `None`: *"I cannot see a floor"*. Every
                // ledge question in the brain reads through here, so the fighter
                // went blind about the edge at exactly the position where the
                // edge is the only thing that matters.
                //
                //     x=496 ... floor_edge=Some(34.0)   <- sees the lip
                //     x=537 ... floor_edge=None         <- ON the lip, blind
                //
                // The platform ends at x=530. Being past the edge is not the
                // absence of an edge; it is a NEGATIVE distance to one, and
                // `floor_ahead` reports it as such now.
                let top = at.top_of(&solid.aabb);
                at.is_over(&solid.aabb) && top >= at.feet - at.height && top <= at.feet + at.height * 2.0
            })
            .min_by(|a, b| {
                (at.top_of(&a.aabb) - at.feet)
                    .abs()
                    .total_cmp(&(at.top_of(&b.aabb) - at.feet).abs())
                    // ⛔ THE TIE IS WHERE THE MIRROR BROKE. Two respawn
                    // platforms sit at one height, so this comparison was
                    // decided by terrain list order for every body between
                    // them. See `horizontal_gap`.
                    .then_with(|| at.gap_to(&a.aabb).total_cmp(&at.gap_to(&b.aabb)))
            })?;
        Some(support.aabb)
    }

    /// Is there anything below me to land on?
    ///
    /// The top of the highest solid under the body's footprint, or `None` when
    /// there is nothing under it at all. Unlike [`Self::supporting_floor`] this
    /// does not care how far below: a body at the top of a jump is over its
    /// platform, and a body that has walked off the lip is over nothing, and
    /// those are different situations no matter what height either is at.
    ///
    /// The answer is a coordinate on the DOWN axis of the body
    /// (`pos.dot(gravity_down)`): in normal gravity, a world y. A reader
    /// compares it with the feet of the body on that same axis.
    ///
    /// it exists because "offstage" was a question about the ROOM.
    /// `StageView` is the room box, so on a platform stage a fighter that walked
    /// off the lip was still *inside the stage* for another hundred pixels of
    /// falling — L1 kept classifying `Neutral`, kept offering `Retreat`, and the
    /// verb that means "get back" was not on the list until the body had left
    /// the room. Having somewhere to land is the question recovery is actually
    /// about.
    pub fn ground_below(&self) -> Option<f32> {
        let at = self.footing();
        self.terrain
            .iter()
            .filter(|solid| Self::stands_on(solid))
            .filter(|solid| {
                at.is_over(&solid.aabb)
                    // Below the feet, toward the DOWN of the body. A solid the
                    // body is already inside counts: it is still something to
                    // stand on.
                    && Self::span_on(&solid.aabb, at.down).1 >= at.feet
            })
            .map(|solid| at.top_of(&solid.aabb))
            .min_by(f32::total_cmp)
    }

    /// The nearer of the two floor edges, or `None` when there is no floor.
    pub fn floor_edge_distance(&self) -> Option<f32> {
        match (self.floor_ahead(1.0), self.floor_ahead(-1.0)) {
            (Some(right), Some(left)) => Some(right.min(left)),
            _ => None,
        }
    }
    /// Is self outside the stage envelope? L1's `Recovery` predicate.
    pub fn self_offstage(&self) -> bool {
        self.stage.offstage(self.self_view.pos)
    }

    /// The box a body is GONE past: the kernel's out-of-bounds envelope. See
    /// [`WorldView::blast`] — the room box when none was supplied.
    ///
    /// This is the question for a consumer pricing DEATH (the recovery lens,
    /// survival DI, the shadow's KO). "Off the stage" is a different question
    /// and [`StageView::offstage`] answers it.
    pub fn death_line(&self) -> ae::Aabb {
        self.blast.unwrap_or(self.stage.bounds)
    }

    /// Is `actor` outside the stage envelope? L1's `EdgeGuard` predicate — the
    /// opponent is recovering, and this is the moment to take the stock.
    pub fn actor_offstage(&self, actor: &PerceivedActor) -> bool {
        self.stage.offstage(actor.pos)
    }

    /// Hostile, alive actors in view — the candidate targets, relationally
    /// resolved (non-player-centric).
    pub fn hostiles(&self) -> impl Iterator<Item = &PerceivedActor> {
        self.actors.iter().filter(|a| a.hostile_to_self && a.alive)
    }

    /// Nearest hostile, alive actor in view, by straight-line distance from self.
    pub fn nearest_hostile(&self) -> Option<&PerceivedActor> {
        self.hostiles().min_by(|a, b| {
            let da = a.pos.distance_squared(self.self_view.pos);
            let db = b.pos.distance_squared(self.self_view.pos);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// Hostile projectiles closing on self — the dodge candidates.
    pub fn incoming_threats(&self) -> impl Iterator<Item = &PerceivedProjectile> {
        let me = self.self_view.pos;
        self.projectiles
            .iter()
            .filter(move |p| p.hostile_to_self && p.is_closing_on(me))
    }

    /// Whether self has a clear line of fire to `to` — no sight-blocking solid
    /// between the body and the point. Reuses the real collision geometry (the
    /// same `ae::Aabb`s and the same swept-intersection primitive the physics
    /// uses), so "can I shoot it" agrees with "can a shot physically get there".
    pub fn line_of_fire(&self, to: ae::Vec2) -> bool {
        !segment_blocked(
            self.self_view.pos,
            to,
            ae::Vec2::splat(SIGHT_PROBE_HALF),
            &self.terrain,
            SolidKind::blocks_sight,
        )
    }

    /// The exit aperture linked to `portal` — the other portal on the same
    /// channel, if it too is in view. A brain entering `portal` emerges here, so
    /// this is what it routes toward when chasing a target across an aperture.
    pub fn linked_portal(&self, portal: &PerceivedPortal) -> Option<&PerceivedPortal> {
        self.portals
            .iter()
            .find(|p| p.channel_key == portal.channel_key && p.pos != portal.pos)
    }
}

/// Half-extent of the thin probe used for the line-of-fire ray. Non-zero so the
/// swept-AABB primitive (parry shape-cast) is well-conditioned; small enough that
/// it behaves like a ray for sight purposes.
const SIGHT_PROBE_HALF: f32 = 0.5;

/// Sweep a box of `probe_half` from `from` to `to` and report whether any solid
/// matching `pred` is hit before the end of the segment. Uses the SAME
/// [`AabbExt::sweep_hit`] primitive (parry shape-cast) the physics step uses, over
/// the SAME block AABBs — never a parallel sensor.
fn segment_blocked(
    from: ae::Vec2,
    to: ae::Vec2,
    probe_half: ae::Vec2,
    terrain: &[PerceivedSolid],
    pred: impl Fn(SolidKind) -> bool,
) -> bool {
    let probe = ae::Aabb::new(from, probe_half);
    let delta = to - from;
    terrain.iter().filter(|s| pred(s.kind)).any(|s| {
        probe
            .sweep_hit(delta, s.aabb)
            .map(|hit| hit.time_of_impact < 1.0)
            .unwrap_or(false)
    })
}

/// What established a [`RememberedActor`] row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EvidenceSource {
    /// This body admitted a direct sight of the actor.
    #[default]
    Sight,
    /// A crew member reported its own direct sight of the actor.
    Report,
    /// The actor struck this body.
    Hit,
}

/// What a controller believes about an actor — the unit of [`WorldMemory`].
///
/// `pos` is the pursuit estimate: the position at the evidence cut, advanced
/// by `vel` for every decided step since then without new evidence. It is the
/// direct sample only while `cut` is the most recent fold's step; the direct
/// report rule ([`WorldMemory::direct_reports`]) reads only such rows, so a
/// report never carries an extrapolated position as a sighting.
#[derive(Clone, Copy, Debug)]
pub struct RememberedActor {
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub faction: ActorFaction,
    pub hostile_to_self: bool,
    /// Whether the actor was alive at the evidence cut. An observed death
    /// disconfirms pursuit; a death nobody observed changes nothing here.
    pub alive: bool,
    /// Sim time the actor was last directly in view.
    pub last_seen: f32,
    /// Belief confidence in `[0, 1]`: `1.0` while in view, decaying once it
    /// leaves (invariant I6). A brain weights pursuit by this.
    pub confidence: f32,
    /// What established the current position and liveness evidence.
    pub source: EvidenceSource,
    /// The simulation step (`SimTick`) of that evidence. For a report it is
    /// the caller's original sight step, not the step it was heard.
    pub cut: u64,
}

/// The per-controller belief that outlives the viewport (invariant I6). Keyed by
/// actor id. Refreshed for everything currently seen, decayed for everything that
/// has left view, and forgotten once confidence falls below a floor.
///
/// ⛔ TACTICAL AND ROOM-LOCAL. The positions are one live room's coordinates
/// and the ids are that room's bodies, and two instances of one room hold the
/// same ids. So a memory is true only in the live room it was formed in
/// ([`Self::enter_room`]). What a body remembers ACROSS rooms (a grudge, a
/// fate) is durable social memory, and it is kept somewhere else.
///
/// Pure: `update` is a function of the previous memory + the current view + dt, so
/// it is replay-deterministic and assertable headless without a running app.
#[derive(Clone, Debug, Default)]
pub struct WorldMemory {
    /// `BTreeMap`, not `HashMap` (ADR 0023). [`WorldMemory::last_known_hostile`]
    /// takes the `max_by` confidence over these, and two hostiles both in view are
    /// both at confidence `1.0` — so the tie is broken by iteration order. Under
    /// `RandomState` that is the process seed, and the enemy chases a different
    /// player on every run of the same binary on the same inputs.
    actors: std::collections::BTreeMap<String, RememberedActor>,
    /// The live room the memory was formed in, as its `LiveRoomInstance`
    /// ordinal. `None` for a body in no live room.
    room: Option<u32>,
}
/// A brained body's persistent world-belief (invariant I6): the last-known
/// positions of foes that have left its view, with a decaying confidence, so a
/// brain can PURSUE a foe that went off-screen instead of forgetting it the
/// instant it leaves the frame.
///
/// A component, not a resource, so it lives and dies with the body.
/// [`crate::brain::Brain`] requires it: a body is built with its memory, so no
/// later system has to find brained bodies without one and attach it. A boss,
/// whose brain does not read memory, carries an empty one.
#[derive(bevy::prelude::Component, Clone, Debug, Default)]
pub struct PerceptionMemory(pub WorldMemory);

/// What memory needs to know about one actor seen this tick — and nothing more.
///
/// ⭐ THE POINT IS WHAT IS ABSENT. A `PerceivedActor` carries eighteen fields
/// including an owned `String` id; `WorldMemory::update` reads exactly five of
/// them, and borrows the id rather than owning it except for a genuinely new
/// body. Naming that subset is what lets a `TargetBelief` brain maintain its
/// memory without constructing the other thirteen fields per peer per tick.
#[derive(Clone, Copy, Debug)]
pub struct SeenActor<'a> {
    /// Borrowed: the steady state is a body already in the map, where the fold
    /// only needs to look up. A `String` is allocated for first sightings alone.
    pub id: &'a str,
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub faction: ActorFaction,
    pub hostile_to_self: bool,
    /// Alive at this sight. A seen corpse is admitted: it disconfirms a
    /// prior living belief.
    pub alive: bool,
}

impl WorldMemory {
    /// Confidence half-life (seconds) once an actor leaves the viewport: every
    /// `DECAY_HALF_LIFE_S` of not-seeing it, confidence halves.
    pub const DECAY_HALF_LIFE_S: f32 = 3.0;
    /// Drop a remembered actor once confidence falls below this — fully forgotten.
    pub const FORGET_BELOW: f32 = 0.05;
    /// The most rows a body keeps: twice the [`TACTICAL_ATTENTION`] a fold
    /// admits, so a full admission and as many fading memories fit.
    ///
    /// Decay bounds memory only in time; a body in a churning crowd meets new
    /// peers faster than old ones fade. Above this, `Self::bound_retention`
    /// keeps living hostiles first, then the most confident, then by id —
    /// so the pursuit target ([`Self::last_known_hostile`]) is the last row
    /// evicted, and two hosts evict the same rows.
    pub const RETAINED_AT_MOST: usize = 2 * TACTICAL_ATTENTION;

    /// Fold this tick's view into memory: decay everything not currently seen,
    /// forget what has faded, then refresh everything in view to full confidence.
    ///
    /// ⭐ A THIN WRAPPER OVER [`Self::update_from_seen`], which is the real body.
    /// A `TargetBelief` brain must still maintain memory — pursuit depends on it
    /// — but it does not need a `WorldView` to do so, and building one costs a
    /// `PerceivedActor` per peer. This overload keeps every existing caller
    /// unchanged while the cheap road feeds the same logic from borrowed peers.
    pub fn update(&mut self, view: &WorldView, cut: u64, dt: f32) {
        self.update_from_seen(
            view.sim_time,
            cut,
            dt,
            view.actors.iter().map(|a| SeenActor {
                id: a.id.as_str(),
                pos: a.pos,
                vel: a.vel,
                faction: a.faction,
                hostile_to_self: a.hostile_to_self,
                alive: a.alive,
            }),
        );
    }

    /// The same fold, over anything that can name what was seen this tick.
    ///
    /// ⛔⛔ THIS EXISTS BECAUSE SKIPPING THE FOLD IS NOT AN OPTION, and that is
    /// the trap the cheap-belief road walks into. `believed_target` uses its
    /// `&WorldView` TWICE — once for `nearest_hostile`, once for this — and only
    /// the first is what the parameter looks like it is for. Drop the view for a
    /// `TargetBelief` body and every remembered foe decays as though it had left
    /// the viewport: **pursuit (invariant I6) silently stops, a body that can
    /// SEE its foe still looks perfectly correct, and only the one CHASING
    /// breaks.**
    ///
    /// ⭐ SO NARROW THE DEPENDENCY RATHER THAN THE BEHAVIOUR. Nothing about the
    /// fold changes: the same values are stored, in the same order, so this is
    /// not a rollback-schema change. What changes is that the caller may supply
    /// borrowed ids and positions instead of constructing a `PerceivedActor`
    /// (with its owned `String`) for every peer it will never read.
    ///
    /// ⚠ `Clone` ON THE ITERATOR, because the fold is genuinely two passes: the
    /// membership set first, then the refresh. A single-pass version would have
    /// to allocate the set it already builds.
    /// `cut` is the simulation step of this observation.
    pub fn update_from_seen<'a, I>(&mut self, sim_time: f32, cut: u64, dt: f32, seen_actors: I)
    where
        I: Iterator<Item = SeenActor<'a>> + Clone,
    {
        let now = sim_time;
        let decay = 0.5_f32.powf((dt / Self::DECAY_HALF_LIFE_S).max(0.0));
        // ⛔⛔ THIS MEMBERSHIP TEST WAS A LINEAR SCAN OF THE WHOLE VIEW, PER
        // REMEMBERED ACTOR. `view.actors.iter().any(|a| &a.id == id)` is
        // O(remembered x seen) with a `String` comparison inside, and both terms
        // are the crowd size: at 113 perceived peers that is ~12,800 string
        // compares per actor per tick, ~1.6 MILLION across 130 actors. Measured
        // 2026-09-01 with the tactical extent widened to simulate a crowded
        // room, `WorldMemory::update` was the single largest symbol in the whole
        // profile at 12.89%, with the `BTreeMap` work beneath it at 4.09%.
        //
        // ⭐ SORTED BORROWED KEYS, NOT A HASH SET. The ids are borrowed from the
        // view, so this clones no `String`s; and it is sorted rather than hashed
        // because ADR 0023 keeps this type on `BTreeMap` for determinism, and
        // reaching for a `HashSet` here would put process-seeded iteration back
        // into the one function that was deliberately kept free of it — even
        // though only membership is asked. A sorted slice cannot regress that way.
        let mut seen: Vec<&str> = seen_actors.clone().map(|a| a.id).collect();
        seen.sort_unstable();

        // Decay the unseen. (Iterating then inserting below is two disjoint
        // phases, so there's no borrow conflict.)
        for (id, mem) in self.actors.iter_mut() {
            if seen.binary_search(&id.as_str()).is_err() {
                mem.confidence *= decay;
                // Dead-reckon the last-known position by its last-known velocity
                // so a pursuing brain heads where the target was going, not where
                // it last stood. Cheap, and self-correcting the moment it's re-seen.
                mem.pos += mem.vel * dt;
            }
        }
        self.actors
            .retain(|_, m| m.confidence >= Self::FORGET_BELOW);
        // Refresh everything in view to full confidence.
        //
        // ⛔ `insert` CLONES THE KEY EVERY TICK, INCLUDING THE OVERWHELMING CASE
        // WHERE IT IS ALREADY THERE. A body in view this tick was almost
        // certainly in view last tick, so the map already holds its id: the
        // clone allocates a `String`, the insert re-descends the tree, and both
        // are thrown away against an existing key. At 113 perceived peers across
        // 130 actors that is ~14,700 needless `String` allocations per tick, and
        // `BTreeMap::insert` measured 4.06% of the process beneath them.
        //
        // ⭐ A LOOKUP FIRST, SO THE STEADY STATE COSTS NO ALLOCATION. The insert
        // road survives for the genuinely new — a body seen for the first time —
        // which is rare per tick and is the only case that needs to own its key.
        for a in seen_actors {
            let fresh = RememberedActor {
                pos: a.pos,
                vel: a.vel,
                faction: a.faction,
                hostile_to_self: a.hostile_to_self,
                alive: a.alive,
                last_seen: now,
                confidence: 1.0,
                source: EvidenceSource::Sight,
                cut,
            };
            match self.actors.get_mut(a.id) {
                Some(remembered) => *remembered = fresh,
                None => {
                    self.actors.insert(a.id.to_string(), fresh);
                }
            }
        }
        self.bound_retention();
    }

    /// Evict down to [`Self::RETAINED_AT_MOST`] rows. Free when under it.
    fn bound_retention(&mut self) {
        let excess = self.actors.len().saturating_sub(Self::RETAINED_AT_MOST);
        if excess == 0 {
            return;
        }
        let mut ranked: Vec<(&String, &RememberedActor)> = self.actors.iter().collect();
        ranked.sort_by(|(a_id, a), (b_id, b)| {
            (b.hostile_to_self && b.alive)
                .cmp(&(a.hostile_to_self && a.alive))
                .then(b.confidence.total_cmp(&a.confidence))
                .then_with(|| a_id.cmp(b_id))
        });
        let evicted: Vec<String> = ranked[Self::RETAINED_AT_MOST..]
            .iter()
            .map(|(id, _)| (*id).clone())
            .collect();
        for id in evicted {
            self.actors.remove(&id);
        }
    }

    /// How sure a body is of a foe it only HEARD about: below sight, so what
    /// it sees for itself always wins, and fading on the same half-life.
    pub const HEARSAY_CONFIDENCE: f32 = 0.5;

    /// The living hostiles this body directly saw at step `cut` — what it can
    /// call out as firsthand.
    ///
    /// ⛔ THE CUT, NOT CONFIDENCE, MAKES A SIGHTING FRESH. A body that stops
    /// deciding (a participant drives it) stops folding, so its last sight
    /// keeps confidence `1.0` indefinitely. The caller passes the preceding
    /// step's cut: a row from an older fold is not reported, and a skipped
    /// decision does not extend it. A heard or struck row is not a sight, so
    /// hearsay is never retold as firsthand.
    pub fn direct_reports(&self, cut: u64) -> impl Iterator<Item = (&str, &RememberedActor)> {
        self.actors
            .iter()
            .filter(move |(_, m)| {
                m.source == EvidenceSource::Sight && m.cut == cut && m.hostile_to_self && m.alive
            })
            .map(|(id, m)| (id.as_str(), m))
    }

    /// Take in a sighting an ally called out.
    ///
    /// - An observed death at the report's cut or later is not undone by it.
    /// - Otherwise the report is kept only when it is more confident than
    ///   what this body already believes, so a body that can see the actor
    ///   itself is never overruled by word of it.
    ///
    /// Reports of one subject at one cut carry the same facts, so delivery
    /// order cannot change the result.
    pub fn hear(&mut self, id: &str, heard: RememberedActor) {
        match self.actors.get_mut(id) {
            Some(known) if !known.alive && known.cut >= heard.cut => {}
            Some(known) if known.confidence >= heard.confidence => {}
            Some(known) => *known = heard,
            None => {
                self.actors.insert(id.to_string(), heard);
                self.bound_retention();
            }
        }
    }

    /// How sure a body is of the foe that just struck it, unseen: it knows
    /// where the blow came from, as surely as word from an ally.
    pub const STRUCK_CONFIDENCE: f32 = Self::HEARSAY_CONFIDENCE;

    /// Take in the foe that struck this body. A body that is hit knows it has
    /// a foe and where the blow came from, seen or not.
    ///
    /// ⛔ TWO FACTS, MERGED SEPARATELY. The hostile act is established by the
    /// hit whatever this body believed about the striker, so it always sets
    /// `hostile_to_self`. The position is kept from better evidence: a more
    /// confident row already held keeps its position, liveness and cut.
    pub fn struck_by(&mut self, id: &str, striker: RememberedActor) {
        let struck = RememberedActor {
            hostile_to_self: true,
            confidence: Self::STRUCK_CONFIDENCE,
            source: EvidenceSource::Hit,
            ..striker
        };
        match self.actors.get_mut(id) {
            Some(known) if known.confidence >= struck.confidence => known.hostile_to_self = true,
            Some(known) => *known = struck,
            None => {
                self.actors.insert(id.to_string(), struck);
                self.bound_retention();
            }
        }
    }

    /// What we remember about a specific actor, if anything.
    pub fn get(&self, id: &str) -> Option<&RememberedActor> {
        self.actors.get(id)
    }

    /// The most-confident remembered hostile — the target a brain pursues when
    /// none is currently in view (invariant I6: "move towards the last known
    /// position of the player to look for them").
    /// The most-confidently-remembered hostile. Ties break on the greatest actor id
    /// — `max_by` keeps the last maximum, and a `BTreeMap` walks ids in order — so
    /// two foes at equal confidence resolve the same way on every run. That is not a
    /// tiebreak anyone would *choose*; it is a tiebreak that EXISTS, which is the
    /// whole requirement (ADR 0023).
    ///
    /// A hostile last observed dead is not a pursuit target.
    pub fn last_known_hostile(&self) -> Option<&RememberedActor> {
        self.actors
            .values()
            .filter(|m| m.hostile_to_self && m.alive)
            .max_by(|a, b| {
                a.confidence
                    .partial_cmp(&b.confidence)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    /// Every remembered actor, in id order. For deterministic GGRS checksums, and
    /// deterministic by construction now that the map is a `BTreeMap`.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &RememberedActor)> {
        self.actors.iter().map(|(id, m)| (id.as_str(), m))
    }

    /// Rebuild from a snapshot blob. The only way to construct a `WorldMemory` other
    /// than by [`WorldMemory::update`], and named for its one caller.
    pub fn from_snapshot(
        room: Option<u32>,
        entries: impl IntoIterator<Item = (String, RememberedActor)>,
    ) -> Self {
        Self {
            actors: entries.into_iter().collect(),
            room,
        }
    }

    /// The live room this memory was formed in (its ordinal).
    pub fn room(&self) -> Option<u32> {
        self.room
    }

    /// The body is in live room `room` now. A memory formed in another live
    /// room is forgotten, and the memory starts again in `room`.
    ///
    /// ⛔ FORGOTTEN, NOT MOVED. The old positions are the old room's
    /// coordinates: in the new room a remembered hostile is a place where no
    /// foe was seen, and a brain that pursues it walks to nothing. The old ids
    /// are the old room's bodies: the same id in the new room is a different
    /// body. Returns whether anything was forgotten.
    pub fn enter_room(&mut self, room: Option<u32>) -> bool {
        if self.room == room {
            return false;
        }
        self.room = room;
        let forgot = !self.actors.is_empty();
        self.actors.clear();
        forgot
    }

    /// How many actors are currently remembered (in view or fading).
    pub fn len(&self) -> usize {
        self.actors.len()
    }

    /// Whether memory is empty.
    pub fn is_empty(&self) -> bool {
        self.actors.is_empty()
    }
}

/// A view a brain is allowed to read. The no-cheat contract, made a type.
///
/// `docs/planning/engine/fighter-brain.md` §3's humanity checks ask for a test
/// that *"the delay buffer is on the ONLY read path"*. A test can be forgotten,
/// and a grep lint can be argued with. This cannot: `Perceived` has a private
/// field and only [`DelayedPerception::perceive`] constructs one, so a brain layer
/// that wanted to read the LIVE world would have to change this file to do it.
///
/// It derefs to the view, so reading is free. Minting is not.
#[derive(Clone, Copy, Debug)]
pub struct Perceived<'a> {
    view: &'a WorldView,
    staleness_s: f32,
}

impl std::ops::Deref for Perceived<'_> {
    type Target = WorldView;
    fn deref(&self) -> &WorldView {
        self.view
    }
}

impl<'a> Perceived<'a> {
    /// **HOW OLD THIS VIEW IS, IN SECONDS.** Zero for a cheating view.
    ///
    /// ⛔⛤ **A BRAIN THAT REASONS ABOUT A STALE WORLD AS IF IT WERE THE
    /// PRESENT SWINGS WHERE SOMEBODY WAS.** The delay is the whole point of
    /// [`DelayedPerception`] and it was invisible to everything downstream: a
    /// consumer got a `WorldView` and no way to ask how late it was, so every
    /// geometric question in the option layer was asked of the past. At rung 5
    /// that is `reaction_ms: 300` — eighteen ticks, about 60px of walking —
    /// and it went unnoticed while attack admission forgave three times a
    /// move's reach. Measured 2026-09-20, the tick a `medic` mirror started
    /// `medic_tourniquet`: the real gap was **153.6px** against an admission
    /// ceiling of 104, so the move was judged against a world that had already
    /// moved on, and `LandedBodyHit` stayed at zero for the whole bout.
    ///
    /// ⚠ **IT IS NOT A LICENCE TO UN-DELAY THE BRAIN.** `reaction_ms` is the
    /// shipped difficulty axis and predicting perfectly would flatten it. This
    /// says how stale the view is so a consumer can LEAD ITS AIM the way a
    /// person does; it does not hand anybody the present.
    ///
    /// ⭐ THE WORLD'S AGE, NOT THE BODY'S. `self_view` is the present
    /// ([`DelayedPerception::observe`], Q167), so a lead advances the FOE by
    /// `staleness + t` and this body by `t` alone.
    pub fn staleness_s(&self) -> f32 {
        self.staleness_s
    }

    /// Mint a `Perceived` from a view WITHOUT any latency. The name is the
    /// documentation: this is the frame-perfect path, and it exists for RL rigs,
    /// replay determinism fixtures, and the unit tests of the brain layers
    /// themselves — never for a shipped difficulty (§1.3: *"Level 9 = small
    /// numbers, never zero"*).
    ///
    /// FB4's profile loader is the only production caller, and only for a row whose
    /// `reaction_ms` is zero, which no shipped row has.
    pub fn cheating(view: &'a WorldView) -> Self {
        Self {
            view,
            staleness_s: 0.0,
        }
    }
}

/// The perception delay-buffer — the no-cheat contract's reaction latency,
/// made structural (`docs/planning/engine/fighter-brain.md` §1.3, §5).
///
/// A brain that reads the live view reacts in zero milliseconds, which no human
/// does. `FighterBrainProfile.reaction_ms` says how late the brain should see the
/// world; this is the thing that makes it so. Wrap the ONE view read: the
/// gameplay layer `observe`s each tick's fresh view, and every L1/L2/L3 code path
/// reads `perceive()`.
///
/// Warm-up is deliberately stale, never fresh. Before the buffer fills, it returns the oldest
/// view it holds — so a brain spawned mid-fight reacts *more* slowly than its profile for a few
/// ticks, never faster.
///
/// Shipped difficulty rows never use it — §1.3: *"Level 9 = small numbers, never zero."*
///
/// The delay is a MEAN, not a constant. The brain calls [`Self::react`] at each
/// decision, and the view it reads is then up to one [`REACTION_SPREAD`]th of
/// the delay older or younger. A person does not react in the same time twice.
#[derive(Clone, Debug, Default)]
pub struct DelayedPerception {
    /// Oldest first. Length is capped at `delay_ticks + spread_ticks() + 1`.
    buf: std::collections::VecDeque<WorldView>,
    delay_ticks: usize,
    /// How old the view that `perceive` returns is, in ticks. Set by
    /// [`Self::react`]; `delay_ticks` until the first call.
    age_ticks: usize,
}

/// A reaction varies by up to one sixth of its delay in each direction.
///
/// ⛔ A CONSTANT REACTION LOCKS TWO CPUS INTO PHASE. Measured 2026-10-16 with
/// Smash's authored rows declared for its mode: the George mirror at rung 5
/// (18 ticks) walked through itself on the same orbit for the whole bout and
/// started no move, because each body turned at the moment the other's turn
/// was still out of its view (`fighter-brain.md` F1). With this spread, the two
/// seats draw from their own noise streams, the orbit breaks, and the same
/// repertoire tests start their moves.
///
/// ⚠ The spread is in whole ticks (`delay_ticks / 6`), so a delay under six
/// ticks gets none. No shipped rung is under nine.
pub const REACTION_SPREAD: usize = 6;

impl DelayedPerception {
    /// A buffer that shows the world `delay_ticks` ticks late.
    pub fn new(delay_ticks: usize) -> Self {
        Self {
            buf: std::collections::VecDeque::with_capacity(delay_ticks + delay_ticks / REACTION_SPREAD + 1),
            delay_ticks,
            age_ticks: delay_ticks,
        }
    }

    /// Convert a profile's `reaction_ms` into ticks at the sim's rate, rounding to
    /// nearest. At 60 Hz: 150 ms → 9 ticks (level 9), 500 ms → 30 (level 1).
    pub fn from_reaction_ms(reaction_ms: f32, tick_hz: f32) -> Self {
        let ticks = if tick_hz > 0.0 && reaction_ms > 0.0 {
            (reaction_ms * tick_hz / 1000.0).round().max(0.0) as usize
        } else {
            0
        };
        Self::new(ticks)
    }

    /// How many ticks late this buffer shows the world, on average.
    pub fn delay_ticks(&self) -> usize {
        self.delay_ticks
    }

    /// How far a reaction can move from `delay_ticks`, in each direction.
    pub fn spread_ticks(&self) -> usize {
        self.delay_ticks / REACTION_SPREAD
    }

    /// Requested delay. The view can be younger while the buffer fills.
    pub fn age_ticks(&self) -> usize {
        self.age_ticks
    }

    /// Choose how late the reads until the next call see the world. `sample` is
    /// in `[-1, 1]`; the age is `delay_ticks` moved by `sample` times the spread.
    ///
    /// The brain owns the noise, so the brain draws the sample. This keeps every
    /// random draw in the one stream that rollback restores.
    pub fn react(&mut self, sample: f32) {
        let spread = self.spread_ticks() as f32;
        let age = self.delay_ticks as f32 + (sample.clamp(-1.0, 1.0) * spread).round();
        self.age_ticks = age.max(0.0) as usize;
        self.discard_past_views();
    }

    // A slower reaction keeps the last sighting until the new delay
    // elapses. It cannot put a fighter back before a visible attack.
    fn discard_past_views(&mut self) {
        while self.buf.len() > self.age_ticks + 1 {
            self.buf.pop_front();
        }
    }

    /// Feed this tick's live view. Call exactly once per sim tick, from the
    /// gameplay layer — the brain never calls it.
    /// ⭐ THE BODY IS SEEN NOW; THE WORLD IS SEEN LATE (Q167, queue row
    /// SELF-PERCEPTION). Every view held here carries the NEWEST
    /// [`SelfView`], whole: position, velocity, ground and support, move
    /// phase and every other proprioceptive fact, as one consistent
    /// snapshot of this tick — never a live position beside a stale contact.
    /// The foes, projectiles, terrain and `sim_time` of each view stay as they
    /// were seen, so [`Perceived::staleness_s`] is how old the WORLD is.
    ///
    /// Measured 2026-10-30 (pointed vs pugnacious, rung 5, seed 0): with the
    /// self delayed too, the brain's own position at each attack press was a
    /// median 87 px from its live body on a whiff and 72 px on a hit — more
    /// than most strikes reach — so admission reasoned about where both
    /// bodies had been. The 2026-10-18 probe of the same rule took the
    /// roster's self-KOs from 46 to 11 in 20 fighter-minutes.
    pub fn observe(&mut self, view: WorldView) {
        let now = view.self_view;
        for held in self.buf.iter_mut() {
            held.self_view = now;
        }
        self.buf.push_back(view);
        self.discard_past_views();
    }

    /// What the brain is allowed to read: the view from `age_ticks` ticks ago,
    /// or the oldest one held if the buffer has not filled yet. `None` only before
    /// the first `observe`.
    ///
    /// Returns a [`Perceived`], not a `&WorldView`. That is the enforcement: §3's
    /// humanity check asks a test to *"assert the delay buffer is on the ONLY read
    /// path"*, and a type that only this method can mint makes the assertion
    /// unnecessary. A brain layer cannot accept a live view, because it cannot name
    /// one.
    pub fn perceive(&self) -> Option<Perceived<'_>> {
        // ⭐ THE STALENESS IS READ OFF THE BUFFER, NOT COMPUTED FROM
        // `delay_ticks`. Two reasons, and the second is the one that would
        // have bitten: the clock is already in the views, so no tick rate has
        // to be passed down and agreed on; and during WARM-UP this buffer
        // deliberately returns the oldest view it holds rather than one
        // `delay_ticks` old, so a number derived from the configuration would
        // overstate the lag for exactly the few ticks after a spawn or a room
        // change.
        let front = self
            .buf
            .len()
            .checked_sub(self.age_ticks + 1)
            .and_then(|at| self.buf.get(at))
            .or(self.buf.front())?;
        let staleness_s = self
            .buf
            .back()
            .map_or(0.0, |live| (live.sim_time - front.sim_time).max(0.0));
        Some(Perceived {
            view: front,
            staleness_s,
        })
    }

    /// Ticks currently buffered. `delay_ticks + spread_ticks() + 1` once full.
    pub fn buffered(&self) -> usize {
        self.buf.len()
    }

    /// True once `perceive()` is returning a view exactly `age_ticks` old.
    pub fn warm(&self) -> bool {
        self.buf.len() > self.age_ticks
    }

    /// Drop every buffered view (respawn, room change, match reset). The brain
    /// goes blind for one tick rather than acting on a view of the old room.
    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

/// A MEASUREMENT KNOB: override the viewport half-extent every `Sighted` body
/// is given. Absent means the shipped default.
///
/// ⭐⭐ THE ROOM CANNOT ASK THE QUESTION THE DESIGN IS ABOUT.
/// `bounded-perception-and-attention.md` measures `kept` saturating at ~14.4
/// across 65 → 130 bodies and says so plainly: the hall's geometry is already a
/// crude attention budget, so *"the hall CANNOT demonstrate why attention is
/// needed"*. The regime that matters is DENSITY — a melee where fighters sit
/// inside one another's viewports and `kept` keeps rising with population. The
/// only way to reach it in an existing room is to widen the viewport at fixed
/// population, which is what this does.
///
/// ⛔ IT CHANGES THE SIMULATION AND NO NUMBER TAKEN UNDER IT DESCRIBES THE
/// SHIPPED GAME, exactly as [`crate::actor::AuthoredPopulationCap`] says of
/// itself. Density is the other axis of the same experiment; the two are held
/// one-at-a-time, never together, or the curve cannot be attributed.
///
/// ⛔ AND THE SIM DOES NOT READ THE ENVIRONMENT. This is a value; the developer
/// crate owns the name and the parse and publishes it, and the brain tick reads
/// the resource (`SenseExtent`). That inversion is D33's, and adding a second env read to
/// the actor kernel would undo the thing D33 just finished.
///
/// ⚠ The prior density figures on that page came from a probe that no longer
/// exists — the same "a number from a throwaway probe, quoted long after the
/// probe was gone" this subsystem's census was built to end. This makes the
/// sweep re-runnable.
#[derive(bevy::prelude::Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct PerceptionExtentOverride(pub Option<ae::Vec2>);

impl PerceptionExtentOverride {
    pub const NONE: Self = Self(None);

    pub fn half_extent(self) -> Option<ae::Vec2> {
        self.0
    }

    /// The extent a `Sighted` body should get: the override when one is
    /// published, otherwise the caller's default.
    pub fn or_default(self, shipped: ae::Vec2) -> ae::Vec2 {
        self.0.unwrap_or(shipped)
    }
}

#[cfg(test)]
mod tests;
