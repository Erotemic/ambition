//! Gameplay construction of controller-neutral [`WorldView`] values.
//!
//! `ambition_characters::perception` owns the pure view/memory types and tactical
//! queries; this module collects live solids, bodies, and projectiles. Perception
//! is body-generic and hostility is relational through `FactionRelations`, not a
//! player/enemy branch. Peer/projectile snapshots are collected before mutable
//! per-body updates to avoid conflicting world borrows.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ae::layered::Layered;
use ae::AabbExt;
use ambition_platformer2d_core as ae;

use ambition_characters::actor::ActorFaction;
use ambition_characters::brain::Brain;
use ambition_characters::perception::{ModuleObservation, PerceptionRequirement};
use ambition_platformer2d_shared_tangle::lifecycle::{FeatureSimEntity, LiveRoomInstance, LiveRooms};
use bevy::prelude::{Entity, Query, ResMut, With, Without};
use ambition_characters::perception::{
    BodyPhase, PerceivedActor, PerceivedPortal, PerceivedProjectile, PerceivedSolid, SelfView,
    SolidKind, StageView, Viewport, WorldView,
};

use ambition_combat::targeting::FactionRelations;

/// Default viewport half-extent (world px) — the AI analogue of the human's
/// screen. Generous so a body perceives approaching threats with room to react.
///
/// ⛔ NOT a per-body knob, though [`Perception::Sighted`] carries `viewport_half`
/// per instance. The only override that exists is per-WORLD:
/// [`PerceptionExtentOverride`](ambition_characters::perception::PerceptionExtentOverride),
/// published once from the environment (`dev_tools::perception_extent::from_env`)
/// and resolved through [`SenseExtent`], which every sighted body in a session
/// reads the SAME value from when it decides. There is no
/// per-character keener/duller-senses authoring path today.
pub const DEFAULT_VIEWPORT_HALF: ae::Vec2 = ae::Vec2::new(480.0, 320.0);

/// A body's PERCEPTION policy: HOW it learns where its foe is.
///
/// A value, not a component. [`perception_of`] derives it each tick from what
/// the body states (whether it knows its fight) and the session's one extent,
/// so no system has to attach it and no body can carry a stale copy.
///
/// The two modes are a spectrum from primal to refined:
/// - [`Omniscient`](Self::Omniscient): the body KNOWS the nearest hostile
///   ANYWHERE (the global [`ActorTarget`](ambition_combat::components::ActorTarget)
///   `select_actor_targets` maintains). No viewport, no line-of-sight, no
///   forgetting. A body that knows its fight has this (a match seat, a summon
///   into a fight). A boss decides in its own tick
///   and reads `ActorTarget` directly, which is the same knowledge.
/// - [`Sighted`](Self::Sighted): the body perceives only within `viewport_half`
///   and pursues a foe that left it from its
///   [`PerceptionMemory`](ambition_characters::perception::PerceptionMemory)
///   (invariant I6). Ordinary actors have this: they can lose sight of you, be
///   juked, and give up. This is the world-out [`WorldView`] port
///   ([`build_world_view`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Perception {
    /// Knows the nearest hostile anywhere (reads the global `ActorTarget`).
    Omniscient,
    /// Sees within `viewport_half`; blind beyond it (+ memory pursuit).
    Sighted { viewport_half: ae::Vec2 },
}

impl Perception {
    /// How far this body's terrain, projectile and line-of-fire queries reach.
    ///
    /// An omniscient body still gets a tactical view — it has to, or it could
    /// not aim — and it gets it at the same default extent an ordinary actor
    /// sees at. What omniscience buys is [`Self::knows_bodies_anywhere`].
    pub fn tactical_extent(self) -> ae::Vec2 {
        match self {
            Perception::Omniscient => DEFAULT_VIEWPORT_HALF,
            Perception::Sighted { viewport_half } => viewport_half,
        }
    }

    /// Does this body know where every hostile is, regardless of distance?
    ///
    /// ⛔ The BOUNDARY between the two modes, and the reason it is a method
    /// rather than a `matches!` at each site: a brain that reads `view.actors`
    /// and a target derivation that reads `ActorTarget` must agree about which
    /// bodies this one can see, and they disagreed for as long as this was
    /// decided in two places.
    pub fn knows_bodies_anywhere(self) -> bool {
        matches!(self, Perception::Omniscient)
    }
}

/// The viewing body, described generically (any faction). Built for the
/// player-robot body exactly as for an enemy (guardrail #1) — this struct names
/// no character type.
pub struct PerceptionBody {
    /// What the stage's ruleset and this body's own rage do to any launch it
    /// throws. See [`ambition_characters::perception::LaunchLaw`].
    pub launch_law: ambition_characters::perception::LaunchLaw,
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub facing: f32,
    pub half_extent: ae::Vec2,
    pub faction: ActorFaction,
    /// Local gravity direction (unit) — carried so a brain can reason frame-local.
    pub gravity_down: ae::Vec2,
    pub on_ground: bool,
    pub running: bool,
    /// See [`SelfView::stop_distance`].
    pub stop_distance: f32,
    /// See [`SelfView::ground_coast_decel`].
    pub ground_coast_decel: f32,
    /// See [`SelfView::slash_recoil`].
    pub slash_recoil: f32,
    pub alive: bool,
    pub can_fire: bool,
    pub can_blink: bool,
    /// What this body's shared burst button would DO if pressed this tick —
    /// see [`ambition_characters::perception::SelfView::burst`].
    pub burst: ae::BurstManeuver,
    pub can_shield: bool,
    /// Mid-air jumps left (`jump.air_jumps_available`). The recovery budget.
    pub air_jumps_left: u8,
    /// See [`ambition_characters::perception::SelfView::helpless`].
    pub helpless: bool,
    /// What this body is doing, and how long is left of it — the no-cheat
    /// contract's "move phase / animation state" (fighter-brain.md §1).
    pub phase: BodyPhase,
    pub phase_remaining: f32,
    pub protection_remaining: f32,
    /// Falling out of a launch — the next landing is a knockdown unless it is
    /// teched. Read off this body's OWN peer row, like `phase`, so it cannot
    /// know itself more precisely than its opponents know it.
    pub tumbling: bool,
    /// The smash-percent axis (CM1) and its denominator.
    pub damage_taken: i32,
    pub health_max: i32,
    /// The capture relationship, as a fact rather than a component. Read off
    /// `CapturedBy` by the system that holds the queries and handed to the brain
    /// — the same shape `grudge` beside it takes, and for the same reason: a
    /// pure decision must not reach into the ECS to ask.
    pub captured: bool,
    /// How long it has been held, in scaled seconds. `0.0` when free.
    pub captured_for: f32,
    pub holding_captive: bool,
    pub pummels_landed: u8,
    /// This viewer's GRUDGE, if any (`ActorAggression.grudge`). A body grudge
    /// makes ONE exact body a foe even when it shares the viewer's faction — the
    /// mechanism behind two same-faction NPCs dueling. Carried here so
    /// `hostile_to_self` matches `select_actor_targets`' foe set (faction-hostile OR
    /// grudge), not faction alone; without it a grudge-duelist would perceive no
    /// target. `None` for a body with no personal feud.
    pub grudge: Option<ambition_combat::components::Grudge>,
    /// This viewer's match TEAM, when it is seated in one.
    ///
    /// perception resolved hostility from FACTION alone, and the damage rule
    /// stopped doing that when `damage_lands_between` gave teams precedence. In
    /// a free-for-all — every seat its own team, which is what the smash demo
    /// authors — `faction_for` alternates Player/Enemy by seat index, so seats 0
    /// and 2 share a faction on different teams: they could damage each other
    /// and could not SEE each other. A brain with no perceived foe stands still,
    /// and every component that would explain the stillness is present and
    /// correct.
    pub team: Option<ambition_combat::targeting::MatchTeam>,
    /// WHICH body is doing the perceiving, so the shared peer snapshot can be
    /// read in place instead of copied per viewer.
    ///
    /// ⛔⛔ THIS FIELD REPLACES A CLONE THAT COST HALF THE HALL'S COGNITION.
    /// `peers_seen_by` existed to answer one question — "all of them but me" —
    /// and answered it by allocating a `Vec` and cloning every other
    /// `PerceptionPeer`, each carrying an owned `String id`. At 130 actors that
    /// is ~16.8k struct clones with a heap allocation each, every tick, to
    /// exclude ONE row. Measured 2026-09-01: removing it took
    /// `WorldPrep.Decision.Decide` from 0.861 ms/tick to 0.482.
    ///
    /// `None` means "no viewer identity", which excludes nobody. That is the
    /// right answer for a fixture that hands in a peer list it built itself, and
    /// it is what every test in this file does.
    pub viewer: Option<bevy::prelude::Entity>,
    /// The foes in view that a watching body does not see
    /// ([`unseen_foes`]). Empty for a body that does not watch.
    pub unseen: Vec<bevy::prelude::Entity>,
}

/// A candidate other-body the viewer may perceive. Pre-collected (id +
/// kinematics + faction + body-state) before the per-body loop.
#[derive(Clone)]
pub struct PerceptionPeer {
    pub damage_to_defeat: Option<std::num::NonZeroI32>,
    /// This peer's match team, when it is seated in one. Paired with
    /// [`PerceptionBody::team`]; both are needed or the relation is undecidable.
    pub team: Option<ambition_combat::targeting::MatchTeam>,
    /// The source body's `Entity` — so the viewer can excludes itself AND resolve a
    /// per-entity grudge against this exact body (grudge is keyed by `Entity`, not id).
    pub entity: bevy::prelude::Entity,
    pub id: String,
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub facing: f32,
    pub half_extent: ae::Vec2,
    pub hurt_bounds: Option<ae::Aabb>,
    /// See [`ambition_characters::perception::PerceivedActor::gravity_down`].
    pub gravity_down: Option<ae::Vec2>,
    pub faction: ActorFaction,
    pub alive: bool,
    pub on_ground: bool,
    pub shield_raised: bool,
    /// Move phase + its remaining seconds, as a watcher reads it off the
    /// animation. This is what lets a brain punish a whiffed swing.
    pub phase: BodyPhase,
    pub phase_remaining: f32,
    /// See [`ambition_characters::perception::PerceivedActor::attack_reach`].
    pub attack_reach: Option<f32>,
    /// A shield cannot stop a grab.
    pub attack_captures: bool,
    /// See [`ambition_characters::perception::PerceivedActor::threat_reach`].
    pub threat_reach: Option<f32>,
    pub protection_remaining: f32,
    /// Falling out of a launch, so the next landing is a knockdown unless it is
    /// teched. Visible from across the stage — a tumbling body is tumbling in
    /// plain sight — which is why it rides the peer row rather than being a
    /// private fact a body knows about itself.
    pub tumbling: bool,
    /// Hanging on a ledge, in plain sight, for the same reason — see
    /// [`ambition_characters::perception::PerceivedActor::ledge_hanging`].
    pub ledge_hanging: bool,
    /// The smash-percent axis (CM1) and its denominator — kill potential.
    pub damage_taken: i32,
    pub health_max: i32,
    /// Knockback weight (CM1), so a fighter ranking its finishers divides the
    /// percent term by the same number the hit resolver does. See
    /// [`ambition_characters::perception::PerceivedActor::knockback_weight`].
    pub knockback_weight: f32,
    /// The live room this body is in. A viewer perceives only its own room's
    /// bodies (OW1 cut 4).
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

/// A live projectile the viewer may perceive. `faction` + `team` are the frozen
/// firing side when the projectile has one. No faction means an intentionally
/// ownerless/environmental shot, which the builder treats as indiscriminate.
/// Team precedence matches projectile damage whenever both sides are seated.
pub struct PerceptionProjectile {
    pub grudge: Option<ambition_combat::components::Grudge>,
    pub pos: ae::Vec2,
    pub vel: ae::Vec2,
    pub damage: i32,
    pub faction: Option<ActorFaction>,
    /// Frozen match team from the firing body, when the shot belongs to a
    /// seated combatant. `None` for unseated and ownerless shots.
    pub team: Option<ambition_combat::targeting::MatchTeam>,
    /// The live room the shot flies in: its own stamp, else its firer's.
    pub room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
}

/// A portal aperture the viewer may perceive. `channel_key` is the stable pair
/// identity the builder derives from the live `PortalChannel`, so the perceived
/// value can find the linked exit without depending on the portal crate.
pub struct PerceptionPortal {
    pub pos: ae::Vec2,
    pub normal: ae::Vec2,
    pub half_extent: ae::Vec2,
    pub channel_key: u64,
}

/// Per-frame snapshot of EVERY live body's peer data, refreshed by
/// [`collect_perception_peers`] BEFORE the per-body view build so a body perceives
/// the others without a second (mutable-aliasing) borrow of the actor query. Each
/// [`PerceptionPeer`] carries its source `Entity` so a viewer excludes ITSELF (and
/// resolves grudges) when building its own view.
#[derive(bevy::prelude::Resource, Default)]
pub struct PerceptionPeers {
    rows: Vec<PerceptionPeer>,
    by_entity: Vec<(bevy::prelude::Entity, usize)>,
    by_room: BTreeMap<Option<LiveRoomInstance>, OnceLock<Layered<ae::Aabb>>>,
}

impl PerceptionPeers {
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn peer(&self, entity: bevy::prelude::Entity) -> Option<&PerceptionPeer> {
        let index = self.by_entity.binary_search_by_key(&entity, |(entity, _)| *entity).ok()?;
        self.rows.get(self.by_entity[index].1)
    }
}

pub(crate) struct PeerCandidates<'a> {
    rows: &'a [PerceptionPeer],
    near: Option<Vec<(usize, &'a ae::Aabb)>>,
}

impl<'a> PeerCandidates<'a> {
    fn all(rows: &'a [PerceptionPeer]) -> Self {
        Self { rows, near: None }
    }

    fn examined(&self) -> usize {
        self.near.as_ref().map_or(self.rows.len(), Vec::len)
    }

    fn iter(&self) -> impl ExactSizeIterator<Item = &'a PerceptionPeer> + Clone + '_ {
        (0..self.examined()).map(|index| {
            &self.rows[self.near.as_ref().map_or(index, |near| near[index].0)]
        })
    }
}

/// Collect the peer snapshot from every live body — player, actor, AND boss all
/// carry [`BodyKinematics`](ambition_platformer2d_core::BodyKinematics), so ONE query spans them (guardrail #1: no per-type
/// path). §A7: this POPULATES the peers channel `build_world_view` reads, so
/// `WorldView`'s `nearest_hostile` / `hostiles` / `incoming_threats` are live — and
/// non-boss brains now TARGET through it (they perceive their foe, not the omniscient
/// `ActorTarget`). Each peer carries its source `Entity` so a viewer excludes ITSELF
/// and resolves a per-entity grudge. `on_ground` / `shield_raised` are left `false`
/// for now (no consumer reads them; wire them when a brain needs them).
/// Read a body's move phase off its live combat state — the one place the
/// perception vocabulary ([`BodyPhase`]) is mapped from the sim's.
///
/// The `ambition_combat` swing clock is the authority while a swing is in flight;
/// `BodyCombat`'s hitstun timer wins over it, because a body knocked out of its
/// own attack is reeling, not attacking. Shield is last: you cannot guard while
/// reeling or swinging.
///
/// Returns `(phase, seconds_remaining_in_phase)`. The remaining clock is `0.0`
/// where the sim keeps none (recovery has no dedicated timer today — CM7's
/// frame-data table is what will give it one).
pub fn body_phase(
    combat: Option<&ambition_characters::actor::BodyCombat>,
    swing: Option<&ambition_combat::components::MeleeSwing>,
    shield: Option<&ae::BodyShieldState>,
) -> (BodyPhase, f32) {
    if let Some(c) = combat {
        let remaining = c.hitstun_timer.max(c.hit_lock_timer());
        if remaining > 0.0 {
            return (BodyPhase::Hitstun, remaining);
        }
    }
    if let Some(m) = swing {
        match m.phase() {
            Some(ambition_combat::AttackPhase::Startup) => {
                return (BodyPhase::AttackStartup, m.windup_remaining());
            }
            Some(ambition_combat::AttackPhase::Active) => {
                return (BodyPhase::AttackActive, m.active_remaining());
            }
            // ⛔ IT WAS `0.0`, so every foe in recovery read as a body that could
            // answer now: `foe_commitment` was zero through every whiff, and no
            // punish was ever priced (MEASURED 2026-10-30, `whiff_drill`
            // `AMBITION_INTENT_TRACE`: `AttackRecovery left=0.00` on every tick).
            Some(ambition_combat::AttackPhase::Recovery) => {
                return (BodyPhase::AttackRecovery, m.recovery_remaining());
            }
            None => {}
        }
    }
    if shield.is_some_and(|s| s.active) {
        return (BodyPhase::Shielding, 0.0);
    }
    (BodyPhase::Neutral, 0.0)
}

/// The box the kernel's out-of-bounds gate resets a body past (`movement::kernel`:
/// `past_fall > fall || past_side > side || -past_fall > rise`), as a world AABB.
///
/// The gate resolves "past the edge" in the body's gravity frame, so which room
/// side carries the FALL margin and which the RISE depends on `down`. The box is
/// exact for axis-aligned gravity (every shipped stage); for a tilted gravity the
/// dominant axis stands in, which is the conservative reading of a kernel rule
/// that is not an AABB at all under that gravity. A margin the stage left `None`
/// is an edge a body cannot die past, and the box is infinite there.
pub fn death_envelope(world: &ae::World, down: ae::Vec2) -> ae::Aabb {
    let edges = &world.edges;
    let room = ae::aabb_from_min_size(ae::Vec2::ZERO, world.size);
    let fall = edges.fall;
    let side = edges.side.unwrap_or(f32::INFINITY);
    let rise = edges.rise.unwrap_or(f32::INFINITY);
    let (mut min, mut max) = (room.min, room.max);
    if down.y.abs() >= down.x.abs() {
        min.x -= side;
        max.x += side;
        if down.y >= 0.0 {
            max.y += fall;
            min.y -= rise;
        } else {
            min.y -= fall;
            max.y += rise;
        }
    } else {
        min.y -= side;
        max.y += side;
        if down.x >= 0.0 {
            max.x += fall;
            min.x -= rise;
        } else {
            min.x -= fall;
            max.x += rise;
        }
    }
    ae::Aabb { min, max }
}

/// The longest reach among a body's grounded normals and smashes — every
/// verb but the aerials, the specials and the grab.
pub(crate) fn threat_reach_of(moveset: Option<&ambition_combat::moveset::ActorMoveset>) -> Option<f32> {
    let contract = &moveset?.0;
    contract
        .verbs
        .iter()
        .filter(|(verb, _)| !verb.starts_with("air") && !verb.contains("special") && verb.as_str() != "grab")
        .filter_map(|(_, id)| contract.moves.iter().find(|spec| &spec.id == id))
        .map(|spec| spec.strike_reach())
        .filter(|reach| reach.is_finite() && *reach > 0.0)
        .reduce(f32::max)
}

/// Read the flash duration from the same sample as the attack phase.
fn body_protection_remaining(combat: Option<&ambition_characters::actor::BodyCombat>) -> f32 {
    combat.map_or(0.0, |c| c.damage_invuln_timer)
}

pub(crate) fn read_requirement(brain: &Brain, module: Option<&ModuleObservation>) -> PerceptionRequirement {
    brain.perception_requirement().union(module.map_or(PerceptionRequirement::None, |module| module.demand))
}

pub(crate) fn fresh_requirement(brain: &Brain, module: Option<&ModuleObservation>) -> PerceptionRequirement {
    if brain.retains_target_belief() {
        module.map_or(PerceptionRequirement::None, |module| module.demand)
    } else {
        read_requirement(brain, module)
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct PerceptionReaders<'w, 's> {
    actors: Query<'w, 's, (Entity, &'static Brain, Option<&'static ModuleObservation>), (
        With<FeatureSimEntity>,
        Without<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
        Without<ambition_characters::control::DrivingParticipant>,
        Without<super::dormancy::Dormant>,
    )>,
}

impl PerceptionReaders<'_, '_> {
    fn rooms(
        &self,
        rooms: &LiveRooms,
        reads: impl Fn(PerceptionRequirement) -> bool,
    ) -> std::collections::BTreeSet<Option<LiveRoomInstance>> {
        self.actors.iter().filter_map(|(entity, brain, module)| {
            reads(fresh_requirement(brain, module)).then(|| rooms.of(entity))
        }).collect()
    }
}

type PeerRead = (
    Entity,
    Option<&'static ambition_combat::components::FeatureId>,
    // ⛔⛤ **THE PEER-STABLE FALLBACK, AND IT IS HERE BECAUSE THE OLD ONE WAS
    // AN ECS ENTITY INDEX.** See the id assignment below.
    Option<&'static ambition_platformer2d_shared_tangle::sim_id::SimId>,
    &'static ambition_platformer2d_core::BodyKinematics,
    (&'static ambition_characters::actor::BodyHealth,
     Option<&'static ambition_combat::CombatCapabilities>,
     Option<&'static ambition_combat::components::SceneDamageFloor>,
     Option<&'static ambition_combat::components::DamageableVolumes>),
    &'static ActorFaction,
    Option<&'static ae::BodyGroundState>,
    Option<&'static ae::BodyShieldState>,
    Option<&'static ambition_characters::actor::BodyCombat>,
    ambition_combat::moveset::MeleeSwingQuery,
    // The match team, so hostility can follow the same precedence the DAMAGE
    // rule follows. `None` for anything not seated in a match, which is most
    // of the world.
    Option<&'static ambition_combat::targeting::MatchTeam>,
    // The published motion facts, for the two a watcher can see: tumbling,
    // and hanging on a ledge.
    Option<&'static ae::BodyMotionFacts>,
    // ⭐ HOW HEAVY THIS BODY IS. `None` is the reference body, which is the
    // same answer `knockback_growth_inputs` gives a body with no tuning.
    Option<&'static ambition_combat::components::CombatTuning>,
    // The body's own frame: its facing and its swing are along it.
    Option<&'static ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    // Its repertoire: how far it threatens before it swings.
    Option<bevy::prelude::Ref<'static, ambition_combat::moveset::ActorMoveset>>,
);

pub fn collect_perception_peers(
    mut peers: ResMut<PerceptionPeers>,
    bodies: Query<PeerRead>,
    rooms: LiveRooms,
    readers: PerceptionReaders,
    strikes: ambition_combat::moveset::MoveStrikeResolver,
) {
    let required = readers.rooms(&rooms, PerceptionRequirement::needs_target_belief);
    if required.is_empty() {
        peers.rows.clear();
        peers.by_entity.clear();
        peers.by_room.clear();
    } else {
        collect_peer_rows(&mut peers, &bodies, &rooms, &strikes, |room| required.contains(&room));
    }
}

fn collect_peer_rows(
    peers: &mut PerceptionPeers,
    bodies: &Query<PeerRead>,
    rooms: &LiveRooms,
    strikes: &ambition_combat::moveset::MoveStrikeResolver,
    required: impl Fn(Option<LiveRoomInstance>) -> bool,
) {
    use bevy::prelude::DetectChanges;
    let mut count = 0;
    let mut regions = Vec::new();
    for (
        entity,
        id,
        sim_id,
        kin,
        (health, caps, scene_floor, damageable),
        faction,
        ground,
        shield,
        combat,
        melee,
        team,
        facts,
        tuning,
        frame,
        moveset,
    ) in bodies
    {
        let room = rooms.of(entity);
        if !required(room) {
            continue;
        }
        // Perception memory is rollback state. Its keys must be stable
        // across peers: prefer FeatureId, then SimId. Never fall back to
        // the ECS Entity index, which depends on local allocation order.
        // Reject an unnamed body and report its missing spawn identity.
        let Some(stable_id) = id
            .map(|f| f.as_str())
            .or_else(|| sim_id.map(|id| id.as_str()))
        else {
            bevy::log::error!(
                "{entity:?} is a perceivable body with no `FeatureId` and no \
                 `SimId`, so nothing can name it: it is skipped rather than \
                 remembered under its ECS index, which is an allocation-order \
                 artefact of one App's history and is compared between peers. \
                 Its spawn site must mint an identity."
            );
            debug_assert!(
                false,
                "{entity:?}: a perceivable body reached perception with no \
                 canonical identity and nothing to derive one from"
            );
            continue;
        };
        // Reuse the same body's reach until its repertoire changes. Query and
        // room order can change, so a retained row must match the entity.
        let threat_reach = moveset.as_ref().and_then(|moveset| {
            if !moveset.is_changed() {
                if let Some(previous) = peers.rows.get(count).filter(|peer| peer.entity == entity) {
                    return previous.threat_reach;
                }
            }
            threat_reach_of(Some(moveset))
        });
        let swing = melee.observed_swing();
        let (phase, phase_remaining) = body_phase(combat, swing.as_ref(), shield);
        let team = team.map(|team| {
            let mut previous = peers.rows.get_mut(count).and_then(|peer| peer.team.take()).map(|team| team.0).unwrap_or_default();
            previous.clone_from(&team.0);
            ambition_combat::targeting::MatchTeam::new(previous)
        });
        let mut id = peers.rows.get_mut(count).map(|peer| std::mem::take(&mut peer.id)).unwrap_or_default();
        id.clear();
        id.push_str(stable_id);
        let floor = scene_floor.map(|floor| floor.0).or_else(|| caps.and_then(|c| c.beaten_at()));
        // Use the same material map as damage. Only the observed bounds
        // travel with a delayed sighting. A future pose can change them.
        let hurt_bounds = damageable.and_then(|volumes| {
            volumes.write_world_volumes(Some(kin), &mut regions).ok()?;
            regions.iter().map(ae::CombatVolume::bounds).reduce(|a, b| ae::Aabb {
                min: a.min.min(b.min),
                max: a.max.max(b.max),
            }).map(|bounds| bounds.translated(-kin.pos))
        });
        let peer = PerceptionPeer {
            hurt_bounds,
            // How a body stands to ordinary damage: one that a plain hit cannot
            // kill (its mortality survives a hit with no tags) has no number.
            damage_to_defeat: if health.policy().kills_at_max()
                && !caps.is_some_and(|c| c.standing() == ambition_characters::actor::mortality::MortalityOutcome::Survive)
            {
                std::num::NonZeroI32::new((health.current() - floor.unwrap_or(0)).max(0))
            } else {
                None
            },
            knockback_weight: tuning.map_or(1.0, |t| t.weight),
            entity,
            id,
            pos: kin.pos,
            vel: kin.vel,
            facing: kin.facing,
            // FB1: this was `kin.size` — the FULL body size passed as a HALF
            // extent, so every peer read as twice its real box. `BodyKinematics`
            // keeps full size (`aabb()` halves it); the view's contract is halves.
            // The half is in the body's OWN frame, not turned to the world
            // axes: see `PerceivedActor::half_extent`.
            half_extent: kin.size() * 0.5,
            gravity_down: frame.map(|frame| frame.down()),
            faction: *faction,
            alive: health.alive(),
            on_ground: ground.is_some_and(|g| g.on_ground),
            shield_raised: shield.is_some_and(|s| s.active),
            phase,
            phase_remaining,
            attack_captures: melee.playback.is_some_and(|playback| playback.spec.attempts_capture()),
            attack_reach: melee.playback.and_then(|playback| {
                strikes.for_owner(entity, kin.canonical_size).map(|body| body.reach(&playback.spec))
            }),
            threat_reach,
            tumbling: facts.is_some_and(|f| f.tumbling),
            // HANGING, not climbing: a body already pulling itself up has left
            // the edge, which is the same distinction `resolve_ledge_trumps`
            // draws and for the same reason — it is no longer contesting one.
            ledge_hanging: facts.is_some_and(|f| f.ledge.is_some_and(|ledge| !ledge.climbing)),
            protection_remaining: body_protection_remaining(combat),
            damage_taken: health.damage_taken(),
            health_max: health.max(),
            team,
            room,
        };
        if count < peers.rows.len() {
            peers.rows[count] = peer;
        } else {
            peers.rows.push(peer);
        }
        count += 1;
    }
    peers.rows.truncate(count);
    // Each live room's bodies in one run, so a viewer borrows its own room's
    // run (`PerceivedWorld::peers_in`). The sort is stable: the order inside
    // a room is the order the query gave, as it was before.
    peers.rows.sort_by_key(|peer| peer.room);
    let PerceptionPeers { rows, by_entity, by_room } = peers;
    by_entity.clear();
    by_entity.extend(rows.iter().enumerate().map(|(index, peer)| (peer.entity, index)));
    by_entity.sort_unstable_by_key(|(entity, _)| *entity);
    by_room.clear();
    let mut previous = None;
    for peer in rows.iter() {
        if previous != Some(peer.room) {
            by_room.entry(peer.room).or_default();
            previous = Some(peer.room);
        }
    }
}

/// Per-frame snapshot of every live projectile, refreshed by
/// [`collect_perception_projectiles`] before the per-body view build (same shape as
/// [`PerceptionPeers`]). No source `Entity` is needed — a projectile is never its own
/// viewer.
#[derive(bevy::prelude::Resource, Default)]
pub struct PerceptionProjectiles(pub Vec<PerceptionProjectile>);

/// Collect one snapshot row for every live projectile.
///
/// `LiveProjectile` is occurrence identity; `AttackAllegiance` is the frozen
/// combat side. The old player/enemy spawn-family markers are deliberately not
/// part of perception: an open-visual projectile can be friendly, and a named
/// projectile can be hostile after a reflect. An unstamped environmental shot
/// carries `None`, matching the stepper's indiscriminate ownerless semantics.
type ProjectileRead = (
    Entity,
    &'static ambition_platformer2d_core::BodyKinematics,
    &'static ambition_projectiles::ProjectileGameplay,
    Option<&'static ambition_combat::allegiance::AttackAllegiance>,
    Option<&'static ambition_projectiles::ProjectileOwner>,
);

pub fn collect_perception_projectiles(
    mut out: ResMut<PerceptionProjectiles>,
    live: Query<ProjectileRead, With<ambition_projectiles::LiveProjectile>>,
    rooms: LiveRooms,
    aggression: Query<&ambition_combat::components::ActorAggression>,
    readers: PerceptionReaders,
) {
    let required = readers.rooms(&rooms, |need| need == PerceptionRequirement::TacticalWorld);
    if required.is_empty() {
        out.0.clear();
    } else {
        collect_projectile_rows(&mut out, &live, &aggression, &rooms, |room| required.contains(&room));
    }
}

fn collect_projectile_rows(
    out: &mut PerceptionProjectiles,
    live: &Query<ProjectileRead, With<ambition_projectiles::LiveProjectile>>,
    aggression: &Query<&ambition_combat::components::ActorAggression>,
    rooms: &LiveRooms,
    required: impl Fn(Option<LiveRoomInstance>) -> bool,
) {
    out.0.clear();
    for (shot, kin, game, allegiance, owner) in live {
        let room = rooms.stamped(shot).or_else(|| rooms.of(owner.map_or(shot, |owner| owner.0)));
        if !required(room) {
            continue;
        }
        out.0.push(PerceptionProjectile {
            grudge: owner.and_then(|owner| aggression.get(owner.0).ok()?.grudge),
            pos: kin.pos,
            vel: kin.vel,
            damage: game.damage,
            faction: allegiance.map(|side| side.effective_faction()),
            team: allegiance.and_then(|side| side.team.clone()),
            room,
        });
    }
    // Grouped by room, as the peers are.
    out.0.sort_by_key(|shot| shot.room);
}

/// ⭐ A CREW SHARES WHAT IT SEES.
///
/// Every body whose policy `shares_sightings` calls out the living foes it
/// directly saw on the preceding step ([`WorldMemory::direct_reports`]), and
/// every such ally of its faction INSIDE ITS VIEW hears them, as
/// [`WorldMemory::HEARSAY_CONFIDENCE`] reports. Bounded senses stay bounded:
/// word travels between bodies that can see each other, and fades as memory
/// does. A call carries its subject, its caller and the caller's original
/// sight step; retelling never makes it firsthand.
///
/// MEASURED motivation (`room_census`, `pirate_sky_lookout`): three raiders
/// posted 450–550 px above the floor never saw a player standing on it, while
/// Iron Mary, lower down, fought him alone — the rest of her crew idled for the
/// whole fight.
///
/// ⛔ NOT A SYSTEM OF ITS OWN. It ran as one in `ActorDecisionSet::Observe`, and
/// ANY new node there — a no-op was measured — turned
/// `canonical_reconstitution::leaving_a_room_and_returning_rebuilds_what_entering_it_built`
/// red deterministically: a latent ordering dependence in the room lifecycle
/// (reported with that reproducer). `tick_actor_brains` already holds every
/// column this needs, so the call-out rides in it and the schedule is unchanged.
///
/// ⚠ ORDER-FREE BY CONSTRUCTION: a call is made only from a sight at the
/// preceding step, so every caller of one subject read the same peer row at
/// the same cut, and [`WorldMemory::hear`] keeps the first of two equals. No
/// iteration order can change what anyone hears.
#[derive(Clone, Debug)]
pub(crate) struct CrewCall {
    caller: bevy::prelude::Entity,
    /// A call is heard only in the caller's live room (OW1 cut 4).
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    view: ambition_characters::perception::Viewport,
    faction: Option<ambition_characters::actor::ActorFaction>,
    foe: String,
    seen: ambition_characters::perception::RememberedActor,
}

/// The calls a crew member makes: every living foe it directly saw at the
/// preceding step's cut `seen_at`. `None` (no preceding step) calls nothing.
#[allow(clippy::too_many_arguments)]
pub(crate) fn crew_calls(
    caller: bevy::prelude::Entity,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    pos: ae::Vec2,
    faction: Option<ambition_characters::actor::ActorFaction>,
    perception: Perception,
    memory: &ambition_characters::perception::WorldMemory,
    seen_at: Option<u64>,
    calls: &mut Vec<CrewCall>,
) {
    let Some(seen_at) = seen_at else {
        return;
    };
    let view = ambition_characters::perception::Viewport::around(pos, perception.tactical_extent());
    for (foe, seen) in memory.direct_reports(seen_at) {
        calls.push(CrewCall { caller, room, view, faction, foe: foe.to_string(), seen: *seen });
    }
}

/// What a crew member hears: its allies' calls, from those who can see it.
///
/// `listener_id` is the listener's own peer id. A call whose subject is the
/// listener is refused: a caller's grudge against a crew mate makes that mate
/// the caller's foe, not its own.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hear_crew(
    calls: &[CrewCall],
    listener: bevy::prelude::Entity,
    listener_id: Option<&str>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    pos: ae::Vec2,
    faction: Option<ambition_characters::actor::ActorFaction>,
    memory: &mut ambition_characters::perception::WorldMemory,
) {
    for call in calls {
        if call.caller == listener
            || Some(call.foe.as_str()) == listener_id
            || call.room != room
            || call.faction != faction
            || !call.view.contains(pos)
        {
            continue;
        }
        memory.hear(
            &call.foe,
            ambition_characters::perception::RememberedActor {
                // The crew's assistance policy: a crew mate's foe is this
                // listener's foe. The caller's own hostility relation is not
                // copied as if it were the listener's.
                hostile_to_self: true,
                confidence: ambition_characters::perception::WorldMemory::HEARSAY_CONFIDENCE,
                source: ambition_characters::perception::EvidenceSource::Report,
                ..call.seen
            },
        );
    }
}

/// A body that is struck knows its striker. For each hit that names who
/// landed it, the victim remembers the striker, seen or not
/// ([`WorldMemory::struck_by`]). Consume resolved hits in the same simulation
/// tick, after damage. A rewind clears the hit channel, so a later tick cannot
/// recover an unconsumed hit from the snapshot.
///
/// [`WorldMemory::struck_by`]: ambition_characters::perception::WorldMemory::struck_by
pub fn remember_who_struck_it(
    mut hits: ambition_platformer2d_core::replay_messages::ReplayMessageReader<ambition_combat::hitbox::ResolvedBodyHit>,
    perceived: PerceivedWorld,
    sim_clock: ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<ambition_time::GameplayElapsed>,
    mut memories: bevy::prelude::Query<&mut ambition_characters::perception::PerceptionMemory>,
    strikers: Query<(
        Option<&ambition_combat::components::FeatureId>,
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
        &ae::BodyKinematics,
        &ambition_characters::actor::BodyHealth,
        &ActorFaction,
    )>,
) {
    for hit in hits.read() {
        let Some(attacker) = hit.attacker.filter(|attacker| *attacker != hit.victim) else {
            continue;
        };
        let Ok(mut memory) = memories.get_mut(hit.victim) else {
            continue;
        };
        let facts = if let Some(striker) = perceived.peer(attacker) {
            (striker.id.as_str(), striker.pos, striker.vel, striker.faction, striker.alive)
        } else {
            // A resolved hit can supply evidence in a room with no viewer.
            let Ok((id, sim_id, kin, health, faction)) = strikers.get(attacker) else {
                continue;
            };
            let Some(id) = id.map(|id| id.as_str()).or_else(|| sim_id.map(|id| id.as_str())) else {
                continue;
            };
            (id, kin.pos, kin.vel, *faction, health.alive())
        };
        let (id, pos, vel, faction, alive) = facts;
        memory.0.struck_by(
            id,
            ambition_characters::perception::RememberedActor {
                pos,
                vel,
                faction,
                hostile_to_self: true,
                alive,
                last_seen: sim_clock.0,
                confidence: 1.0,
                source: ambition_characters::perception::EvidenceSource::Hit,
                cut: perceived.cut(),
            },
        );
    }
}

/// The session's one perception extent, as a deciding body asks for it.
///
/// Every sighted body in a session sees the same distance. The value belongs to
/// the activated generation (`SessionMechanics`), or to the App when a
/// composition has no generation, and `perception_extent_for` ranks the two. A
/// body reads it when it decides. It is not copied into each body when the body
/// appears, so no body can hold a value that the session does not.
#[derive(bevy::ecs::system::SystemParam)]
pub struct SenseExtent<'w> {
    // ⭐ A VALUE, NOT AN ENVIRONMENT READ. The developer crate owns the knob's
    // name and parse and publishes this; D33 removed the actor kernel's three
    // reads of `ambition_dev_tools` and a fourth would undo it. Absent (every
    // shipped run) means the default.
    app: Option<bevy::prelude::Res<'w, ambition_characters::perception::PerceptionExtentOverride>>,
    // The activated generation outranks the App: two Apps with the same
    // prepared content must give their actors the same senses. See
    // `ambition_platformer2d_construction::mechanics::perception_extent_for`.
    generation: Option<bevy::prelude::Res<'w, ambition_platformer2d_construction::mechanics::SessionMechanics>>,
    // ⛔ COMPOSITION MODE. Installed only by `ambition_game_shell`'s session
    // plugin, so its presence tells "this composition has no generation on
    // purpose" from "this shell session lost the one it had".
    session_gate: Option<
        bevy::prelude::Res<'w, ambition_platformer2d_shared_tangle::lifecycle::SessionGatedSimulation>,
    >,
}

impl SenseExtent<'_> {
    /// The half extent a sighted body sees, or `None` when this session cannot
    /// decide it: a shell-routed session whose generation is missing.
    pub fn resolve(&self) -> Option<ae::Vec2> {
        ambition_platformer2d_construction::mechanics::perception_extent_for(
            self.session_gate.is_some(),
            self.generation.as_deref(),
            self.app.as_deref(),
        )
        .map(|extent| extent.or_default(DEFAULT_VIEWPORT_HALF))
    }
}

/// The senses a body decides with this tick.
///
/// Bounded senses are the rule for an actor: being juked, losing a foe and
/// giving up are what a room full of enemies is for.
///
/// ⭐ A BODY THAT KNOWS ITS FIGHT IS THE EXCEPTION
/// ([`KnowsTheFight`](ambition_combat::components::KnowsTheFight)) and knows
/// where every foe is. A match grants it to its seats, because both fighters
/// are on screen for the whole match: `DEFAULT_VIEWPORT_HALF.x` is 480 and
/// the smash platform is 480 wide, so two fighters that drifted apart went
/// permanently blind to each other on the same stage. Over a
/// sixteen-character mirror sweep, six characters' median gap sat between 491
/// and 515 px, with nothing between 295 and 491, and three of them dealt no
/// damage in a minute.
///
/// ⛔ `None` WHEN THE SESSION CANNOT DECIDE THE EXTENT ([`SenseExtent::resolve`]),
/// and the body then does not decide this tick. It still integrates and still
/// takes hits; it only does not choose. A missing extent must not read as the
/// best senses in the game (a review of 2026-09-13 found that it did), and it
/// must not invent a third mode either: a body that hunts differently because
/// its session is between generations is a mechanic nobody authored. The room
/// road refuses in the same state (`LiveGenerationMechanicsMissing`).
pub fn perception_of(knows_the_fight: bool, extent: Option<ae::Vec2>) -> Option<Perception> {
    if knows_the_fight {
        return Some(Perception::Omniscient);
    }
    extent.map(|viewport_half| Perception::Sighted { viewport_half })
}

/// Whether `peer` is one this body can see at all — not itself, and inside the
/// viewport unless the policy knows bodies anywhere.
///
/// ⛔ EXTRACTED SO THERE IS ONE AUTHORITY. [`nearest_hostile_peer`] answers the
/// same question without building a `WorldView`, and a second copy of this
/// filter would be a second definition of "in view" that could drift from the
/// one the full view uses — the exact divergence a cheap road is tempted into.
pub(crate) fn peer_is_visible_to_body(
    perception: Perception,
    viewport: &Viewport,
    body: &PerceptionBody,
    peer: &PerceptionPeer,
) -> bool {
    Some(peer.entity) != body.viewer
        && !body.unseen.contains(&peer.entity)
        && (perception.knows_bodies_anywhere() || viewport.contains(peer.pos))
}

/// The foes near a body that watches (`BrainProfile::watches`) and that it does
/// not see: behind it while it has noticed nobody, or behind something solid.
pub(crate) fn unseen_foes(
    body: &PerceptionBody,
    peers: &PeerCandidates<'_>,
    relations: &FactionRelations,
    world: &ae::World,
    memory: Option<&ambition_characters::perception::PerceptionMemory>,
) -> Vec<bevy::prelude::Entity> {
    let noticed = memory.is_some_and(|memory| memory.0.last_known_hostile().is_some());
    let eye = super::watch::eye_of(body.pos, body.half_extent * 2.0);
    peers
        .iter()
        .filter(|peer| peer_is_hostile_to_body(body, relations, peer))
        .filter(|peer| {
            // It has noticed: it turns, so a foe at its back is seen too.
            let facing = if noticed { (peer.pos.x - eye.x).signum() } else { body.facing.signum() };
            !super::watch::sees(Some(world), eye, facing, peer.pos)
        })
        .map(|peer| peer.entity)
        .collect()
}

/// A foe by faction (`FactionRelations`) OR by a personal grudge against this
/// exact body — the SAME two-part rule `select_actor_targets` uses, so
/// `nearest_hostile` sees a same-faction grudge-duel opponent (which faction
/// hostility alone would miss).
///
/// THE SAME PRECEDENCE `damage_lands_between` USES, through the same
/// `team_allows_damage` authority: when both bodies are seated, the team
/// relation decides and factions have nothing to say. A grudge still overrides,
/// exactly as it does for damage.
///
/// ⛔ EXTRACTED FOR THE SAME REASON AS THE FILTER ABOVE. This rule is the
/// substantial one — three inputs and a precedence — and it is precisely what a
/// hand-written "cheap" hostility check would get subtly wrong.
fn grudge_names(body: &PerceptionBody, peer: &PerceptionPeer) -> bool {
    body.grudge
        .is_some_and(|grudge| grudge.names(peer.entity, peer.faction))
}

pub(crate) fn peer_is_hostile_to_body(
    body: &PerceptionBody,
    relations: &FactionRelations,
    peer: &PerceptionPeer,
) -> bool {
    match ambition_combat::targeting::team_allows_damage(body.team.as_ref(), peer.team.as_ref()) {
        Some(allowed) => allowed || grudge_names(body, peer),
        None => relations.is_hostile(body.faction, peer.faction) || grudge_names(body, peer),
    }
}

/// The nearest hostile peer this body can see — **without building a
/// `WorldView`**. Increment 2 of `bounded-perception-and-attention.md`.
///
/// ⭐⭐ SEVEN OF THE NINE BRAIN TEMPLATES ONLY EVER NEEDED THIS. `Patrol`,
/// `Skirmisher`, `Sniper`, `ChargeCrash`, `Aerial`, `MeleeBrute` and
/// `BossPattern` declare `PerceptionRequirement::TargetBelief` and read
/// `target_pos` / `target_alive`; only `Smash` and `Fighter` take a
/// `&WorldView`. Until now a `TargetBelief` brain paid for the full view to
/// answer one question: at the hall's density that is ~14 `PerceivedActor`
/// constructions to use ONE, and at the density a melee reaches (measured:
/// `kept` 113 at 4x viewport) it is 113 to use one. Construction, not
/// cognition, is 66% of `Decide`.
///
/// ⛔ IT ANSWERS THROUGH THE SAME TWO AUTHORITIES THE FULL VIEW USES —
/// [`peer_is_visible_to_body`] and [`peer_is_hostile_to_body`] — rather than
/// restating them. A cheap road with its own idea of "in view" or "hostile"
/// would be a second definition that drifts, and the hostility rule in
/// particular has three inputs and a precedence. `a_cheap_belief_agrees_with_the_view_it_replaces`
/// pins the equivalence.
///
/// ⚠ ALLOCATES NOTHING. It borrows peers and compares squared distances; the
/// `String` id clone that dominates `PerceivedActor` never happens.
pub(crate) fn nearest_hostile_peer<'p>(
    body: &PerceptionBody,
    peers: impl IntoIterator<Item = &'p PerceptionPeer>,
    relations: &FactionRelations,
    perception: Perception,
) -> CheapPerception<'p> {
    let viewport = Viewport::around(body.pos, perception.tactical_extent());
    // ⛔⛔ THE COUNT IS NOT OPTIONAL, AND IT IS EASY TO LOSE HERE. `[census]
    // perception`'s `kept` IS `world_view.actors.len()` — every peer that passed
    // the VISIBILITY filter, allies included, not the hostiles. A cheap road
    // that reported only its target would silently read `kept = 0` or `1` for
    // seven of the nine templates, and the instrument that priced this work
    // would start understating the population it measures. Counted on the same
    // pass that finds the target.
    let mut visible_count = 0;
    let nearest = peers.into_iter()
        .filter(|p| peer_is_visible_to_body(perception, &viewport, body, p))
        .inspect(|_| visible_count += 1)
        .filter(|p| p.alive && peer_is_hostile_to_body(body, relations, p))
        .min_by(|a, b| {
            // ⛔ THE SAME ORDER AS `WorldView::nearest_hostile`, squared distance
            // included: comparing distances instead would be the same ranking
            // but a different float, and two roads that disagree on a tie are
            // two roads.
            let da = a.pos.distance_squared(body.pos);
            let db = b.pos.distance_squared(body.pos);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
    CheapPerception {
        nearest_hostile: nearest,
        visible_count,
        viewport,
    }
}

/// What the cheap road learned in its one pass: the target, and how many peers
/// it saw. Both are needed — the second is the census's `kept`, which a road
/// that returned only a target would zero without anyone noticing.
pub(crate) struct CheapPerception<'p> {
    pub(crate) nearest_hostile: Option<&'p PerceptionPeer>,
    pub(crate) visible_count: usize,
    pub(crate) viewport: Viewport,
}

/// Build the headless [`WorldView`] for `body` from real world geometry, the
/// pre-collected peers/projectiles, and the relational faction matrix.
///
/// The view uses the collision world's blocks and carried supports.
#[allow(clippy::too_many_arguments)]
pub fn build_world_view<'p>(
    body: &PerceptionBody,
    peers: impl IntoIterator<Item = &'p PerceptionPeer>,
    projectiles: &[PerceptionProjectile],
    portals: &[PerceptionPortal],
    world: &ae::World,
    // The gate solids of `world` that are open for this body
    // (`RoomCollision::gates_open_for`). The body moves through them and does
    // not see or shoot through them.
    open_gates: &[&str],
    relations: &FactionRelations,
    perception: Perception,
    sim_time: f32,
) -> WorldView {
    // THE TACTICAL EXTENT — how far this body's line-of-fire, terrain and
    // projectile queries reach. Both policies have one; they differ in whether
    // the ACTOR channel below respects it.
    let viewport = Viewport::around(body.pos, perception.tactical_extent());

    let self_view = SelfView {
        pos: body.pos,
        vel: body.vel,
        facing: body.facing,
        half_extent: body.half_extent,
        gravity_down: body.gravity_down,
        on_ground: body.on_ground,
        running: body.running,
        stop_distance: body.stop_distance,
        ground_coast_decel: body.ground_coast_decel,
        slash_recoil: body.slash_recoil,
        alive: body.alive,
        faction: body.faction,
        can_fire: body.can_fire,
        can_blink: body.can_blink,
        burst: body.burst,
        can_shield: body.can_shield,
        air_jumps_left: body.air_jumps_left,
        helpless: body.helpless,
        phase: body.phase,
        phase_remaining: body.phase_remaining,
        protection_remaining: body.protection_remaining,
        tumbling: body.tumbling,
        damage_taken: body.damage_taken,
        health_max: body.health_max,
        captured: body.captured,
        captured_for: body.captured_for,
        holding_captive: body.holding_captive,
        pummels_landed: body.pummels_landed,
    };

    // The stage is NOT viewport-clipped: a fighter can see the blastzones. The
    // room box is "the stage"; the DEATH LINE is the room plus the margins the
    // world authored, which the kernel's out-of-bounds gate reads and which a
    // platform fighter sets large. Both are published, because they answer
    // different questions (`StageView` vs `WorldView::death_line`).
    let stage = StageView {
        bounds: ae::aabb_from_min_size(ae::Vec2::ZERO, world.size),
    };
    let blast = Some(death_envelope(world, body.gravity_down));

    // ⭐ THE ACTOR CHANNEL IS NOT CLIPPED FOR AN OMNISCIENT BODY, and this is
    // what `Perception::Omniscient` has always claimed to mean — *"the body
    // simply KNOWS the nearest hostile ANYWHERE"*. Until this line, it did not:
    // the view was built at `DEFAULT_VIEWPORT_HALF` whatever the policy said,
    // and only the `ActorTarget` derivation ignored the box. That was a safe
    // compromise for exactly as long as every brain reached its foe through
    // `ActorTarget` — and the fighter brain does not. It reads `view.actors`,
    // so an "omniscient" fighter was sighted at 480px and nothing said so.
    //
    // Terrain, projectiles and pickups keep the tactical extent under both
    // policies: omniscience is a claim about where BODIES are, not a licence to
    // fold a whole room's geometry into one tick's line-of-fire query.
    // ⭐ THE ATTENTION BUDGET (bounded-perception-and-attention.md): at most
    // `TACTICAL_ATTENTION` visible peers are carried EXACTLY, hostiles before
    // friends and nearer before farther, ties on id; the rest are counted
    // into the remainder. At the hall's density (`kept` ~14) this never binds
    // and the view is what it always was; at 4x the viewport `kept` reached
    // 113 and this is what caps the linear-in-`kept` term. Selected on
    // BORROWED peers, so no `PerceivedActor` is built for a peer that is not
    // kept — construction was the whole cost.
    let (attended, remainder) = attend(peers, body, relations, perception, &viewport);
    let actors = attended
        .into_iter()
        .map(|p| PerceivedActor {
            id: p.id.clone(),
            pos: p.pos,
            vel: p.vel,
            facing: p.facing,
            half_extent: p.half_extent,
            hurt_bounds: p.hurt_bounds,
            gravity_down: p.gravity_down,
            faction: p.faction,
            // A foe by faction (`FactionRelations`) OR by a personal grudge against
            // this exact body — the SAME two-part rule `select_actor_targets` uses, so
            // `nearest_hostile` sees a same-faction grudge-duel opponent (which faction
            // hostility alone would miss).
            // THE SAME PRECEDENCE `damage_lands_between` USES, through the
            // same `team_allows_damage` authority: when both bodies are seated,
            // the team relation decides and factions have nothing to say. A
            // grudge still overrides, exactly as it does for damage.
            hostile_to_self: peer_is_hostile_to_body(body, relations, p),
            ally: match ambition_combat::targeting::team_allows_damage(body.team.as_ref(), p.team.as_ref()) {
                Some(opposed) => !opposed,
                None => relations.is_allied(body.faction, p.faction),
            },
            provoker: body.grudge.and_then(ambition_combat::components::Grudge::body) == Some(p.entity),
            damage_to_defeat: p.damage_to_defeat,
            alive: p.alive,
            on_ground: p.on_ground,
            shield_raised: p.shield_raised,
            phase: p.phase,
            phase_remaining: p.phase_remaining,
            attack_reach: p.attack_reach,
            attack_captures: p.attack_captures,
            threat_reach: p.threat_reach,
            protection_remaining: p.protection_remaining,
            tumbling: p.tumbling,
            ledge_hanging: p.ledge_hanging,
            damage_taken: p.damage_taken,
            health_max: p.health_max,
            knockback_weight: p.knockback_weight,
        })
        .collect();

    let projectiles = projectiles
        .iter()
        .filter(|pr| viewport.contains(pr.pos))
        .map(|pr| PerceivedProjectile {
            pos: pr.pos,
            vel: pr.vel,
            damage: pr.damage,
            // A neutral shot can hurt a bystander. This does not make
            // the shooter a target. Ignore friendly fire in the forecast.
            hostile_to_self: pr.faction.is_none_or(|faction| {
                use ambition_combat::targeting::{damage_lands_between, Combatant, DamagePolicy};
                damage_lands_between(
                    Some(relations),
                    Combatant { faction, driver: None, team: pr.team.as_ref() },
                    Combatant { faction: body.faction, driver: None, team: body.team.as_ref() },
                    DamagePolicy::default(),
                    pr.grudge,
                    body.viewer.unwrap_or(Entity::PLACEHOLDER),
                )
            }),
        })
        .collect();

    let viewport_aabb = viewport.as_aabb();
    // ⭐ A BODY OUTSIDE THE ROOM SEES THE STAGE IT MUST GET BACK TO, for the
    // reason `StageView` is not clipped: a platform fighter's player sees the
    // whole screen. Its terrain is the viewport's AND the room's. Measured
    // 2026-12-01 (George mirror): from y -27, above the room, the viewport
    // (half height 320) ended 7 px over the platform top, so the recovery
    // lens searched an empty stage and no route could ever be found. A body
    // inside the room keeps the viewport alone, so a large room's geometry
    // is not folded into every view.
    let room = stage.bounds;
    let outside_the_room = !(room.min.x <= body.pos.x
        && body.pos.x <= room.max.x
        && room.min.y <= body.pos.y
        && body.pos.y <= room.max.y);
    let visible = |bounds: ae::Aabb| {
        bounds.strict_intersects(viewport_aabb) || (outside_the_room && bounds.strict_intersects(room))
    };
    // A long fall can have a landing surface below the visible terrain.
    let landing = (!body.on_ground).then(|| {
        let frame = self_view.acceleration_frame();
        let half = frame.project_half_extents(body.half_extent, ae::AccelerationFrame::new(ae::Vec2::Y));
        (frame.down, half)
    });
    let can_land_below = |bounds: ae::Aabb| {
        landing.is_some_and(|(down, half)| {
            ae::geometry::aabb_line_interval(body.pos, down, bounds.contact_centers(half))
                .is_some_and(|interval| interval.exit > 0.0)
        })
    };
    let blocks = world
        .blocks
        .iter()
        .filter_map(|b| perceived_solid_kind(b.kind).map(|kind| (b, kind)))
        .filter(|(b, kind)| visible(b.aabb) || (*kind != SolidKind::Hazard && can_land_below(b.aabb)))
        .map(|(b, kind)| PerceivedSolid {
            aabb: b.aabb,
            kind,
            open_for_self: open_gates.contains(&b.name.as_str()),
        });
    let supports = world.carried_support_bounds(body.gravity_down, body.viewer.map(Entity::to_bits))
        .filter(|&aabb| visible(aabb))
        .map(|aabb| PerceivedSolid { aabb, kind: SolidKind::OneWay, open_for_self: false });
    let terrain = blocks.chain(supports).collect();

    let portals = portals
        .iter()
        .filter(|p| viewport.contains(p.pos))
        .map(|p| PerceivedPortal {
            pos: p.pos,
            normal: p.normal,
            half_extent: p.half_extent,
            channel_key: p.channel_key,
        })
        .collect();

    WorldView {
        self_view,
        viewport,
        stage,
        blast,
        actors,
        projectiles,
        terrain,
        portals,
        sim_time,
        remainder,
        launch_law: body.launch_law,
    }
}

/// The peers a body attends to, in the order they are kept, and what it did
/// not: the visible peers (`peer_is_visible_to_body`) ranked living hostiles
/// first, then by squared distance, then by id, cut at
/// [`ambition_characters::perception::TACTICAL_ATTENTION`].
///
/// ⛔ DETERMINISTIC BY CONSTRUCTION. `WorldMemory` is rollback state and
/// reads the kept set, so two peers at equal distance must be kept in the
/// same order on every host — the id tiebreak is not a nicety.
fn attend<'p>(
    peers: impl IntoIterator<Item = &'p PerceptionPeer>,
    body: &PerceptionBody,
    relations: &FactionRelations,
    perception: Perception,
    viewport: &Viewport,
) -> (
    Vec<&'p PerceptionPeer>,
    ambition_characters::perception::AttentionRemainder,
) {
    use ambition_characters::perception::{AttentionRemainder, TACTICAL_ATTENTION};
    let mut visible: Vec<(bool, f32, &'p PerceptionPeer)> = peers
        .into_iter()
        // A body is not its own peer. This is the whole job `peers_seen_by`
        // used to do by copying the other 129 rows.
        .filter(|p| peer_is_visible_to_body(perception, viewport, body, p))
        .map(|p| {
            (
                // A corpse exerts no pressure and is no candidate, so it
                // never displaces a living foe from attention.
                p.alive && peer_is_hostile_to_body(body, relations, p),
                (p.pos - body.pos).length_squared(),
                p,
            )
        })
        .collect();
    if visible.len() <= TACTICAL_ATTENTION {
        // The common case, and the shipped one: every visible peer is kept,
        // in the peers' own (deterministic) order, exactly as before the cap.
        let kept = visible.into_iter().map(|(_, _, p)| p).collect();
        return (kept, AttentionRemainder::default());
    }
    visible.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(a.1.total_cmp(&b.1))
            .then_with(|| a.2.id.cmp(&b.2.id))
    });
    let beyond = visible.split_off(TACTICAL_ATTENTION);
    let remainder = AttentionRemainder {
        actors: beyond.len(),
        hostiles: beyond.iter().filter(|(hostile, _, _)| *hostile).count(),
        nearest_unattended_hostile_dist_sq: beyond
            .iter()
            .filter(|(hostile, _, _)| *hostile)
            .map(|(_, d, _)| *d)
            .min_by(f32::total_cmp),
    };
    (visible.into_iter().map(|(_, _, p)| p).collect(), remainder)
}

/// Distill an engine `BlockKind` to the perception `SolidKind`, or `None` for
/// blocks perception doesn't model as terrain (pogo / rebound surfaces — they
/// don't block sight or a straight path).
fn perceived_solid_kind(kind: ae::BlockKind) -> Option<SolidKind> {
    match kind {
        // A barrier is a solid to a brain: it blocks sight and a path, and no
        // upgrade passes it.
        ae::BlockKind::Solid | ae::BlockKind::Barrier => Some(SolidKind::Solid),
        ae::BlockKind::BlinkWall { .. } => Some(SolidKind::BlinkWall),
        ae::BlockKind::OneWay => Some(SolidKind::OneWay),
        ae::BlockKind::Hazard => Some(SolidKind::Hazard),
        // a bonk-only block is not terrain to a brain. It blocks neither
        // sight nor a straight path — nothing can walk into it or stand on it —
        // so perceiving it as ground would route a patrol over a surface that
        // will not hold it.
        ae::BlockKind::BonkOnly | ae::BlockKind::PogoOrb | ae::BlockKind::Rebound { .. } => None,
    }
}

#[cfg(test)]
mod tests;

/// The ground distances a body needs to stop (its strongest brake) and to
/// coast to rest (hands off), from its speed along its own side axis.
///
/// The side axis is the axis its run law brakes on and the axis
/// `WorldView::floor_ahead` measures the floor on. It is world x only under
/// screen-down gravity: a body under sideways gravity runs along world y.
fn ground_stop_distance(motion_model: &ae::MotionModel, vel: ae::Vec2, gravity_down: ae::Vec2) -> f32 {
    let along = vel.dot(ae::AccelerationFrame::new(gravity_down).side);
    motion_model.ground_stop_distance(along)
}

/// Project a live actor body into the perception input its own world view is
/// built from.
///
/// the projection belongs beside the type, not inside the tick. This was
/// sixty lines of struct literal in the middle of `tick_actor_brains`, between a
/// snapshot build and a brain call, which is what made "what does a body know
/// about itself" a question you answered by reading a decision loop. Every field
/// here is a read of one authority — the body's own clusters, its peer row, its
/// resolved frame — and the comments on them are the record of which authority
/// won each argument.
#[allow(clippy::too_many_arguments)]
pub(crate) fn perception_body_for(
    body: &ambition_platformer2d_actor_spawn::body_seed::clusters::ActorClusterQueryDataReadOnlyItem<'_, '_>,
    faction: ActorFaction,
    gravity_down: ae::Vec2,
    action_set: Option<&ambition_characters::brain::ActionSet>,
    // This body's OWN row in the shared peer snapshot, so it cannot know itself
    // more precisely than its opponents know it.
    self_peer: Option<&PerceptionPeer>,
    aggression: Option<&ambition_combat::components::ActorAggression>,
    // NOT `Option`, per ADR 0024 §1 ("absence is never a policy and no outer
    // query may interpret a missing component as axis-swept"). The `None` arm of
    // the old signature did precisely that, and it was invisible to
    // `engine.movement-model-is-never-optional` because that rule matches the
    // spelling `Option<&MotionModel>`, not `Option<&ae::MotionModel>`.
    motion_model: &ae::MotionModel,
    running: bool,
    // The capture relationship, resolved by the caller. Passed rather than
    // queried for the reason the whole signature is passed: this function reads
    // authorities the caller already holds, and a lookup here would be a second
    // reader of a relationship the combat layer owns.
    capture: ambition_combat::capture::systems::CaptureFacts,
    // ⭐⭐ THE STAGE'S LAUNCH LAW, RESOLVED BY THE CALLER FOR THIS BODY —
    // passed for the same reason `capture` is: the ruleset is an authority the
    // caller already holds, and a second reader here would be a second copy of
    // "what does this stage do to a launch". See
    // [`ambition_characters::perception::LaunchLaw`].
    launch_law: ambition_characters::perception::LaunchLaw,
) -> PerceptionBody {
    // the fallback below reads a PRESENT non-axis model (a crawler has no
    // air-dodge window, so "no window open, no endlag" is the honest answer for
    // one) — never a missing component, which the signature now forbids.
    let axis_motion = match motion_model {
        ae::MotionModel::AxisSwept(axis) => *axis,
        _ => ae::AxisSweptMotion::default(),
    };
    let burst_maneuver = ae::resolve_burst_maneuver(
        body.abilities,
        body.ground,
        body.dodge,
        &axis_motion.state,
        body.dash,
        axis_motion.params,
    );
    PerceptionBody {
        launch_law,
        stop_distance: ground_stop_distance(motion_model, body.kin.vel, gravity_down),
        ground_coast_decel: motion_model.ground_coast_deceleration(),
        slash_recoil: match motion_model {
            ae::MotionModel::AxisSwept(axis) => axis.params.abilities.slash_recoil,
            _ => 0.0,
        },
        // The identity `build_world_view` uses to skip this body's own row.
        // Taken from the body's OWN peer row rather than passed separately: it
        // is the same entity `peers_seen_by` compared against, and a body with
        // no row in the snapshot has nobody to exclude.
        viewer: self_peer.map(|peer| peer.entity),
        unseen: Vec::new(),
        captured: capture.captured,
        captured_for: capture.captured_for,
        holding_captive: capture.captive.is_some(),
        pummels_landed: capture.pummels_landed,
        pos: body.kin.pos,
        vel: body.kin.vel,
        facing: body.kin.facing,
        // FB1: was `body.kin.size` — the FULL size handed to a HALF
        // extent. `WorldView::reachable` swept a box twice the body (cite-ok:
        // that method was itself deleted later, in `db2dffa3a`; the bug it
        // records is why this is a half extent). It is in the body's OWN
        // frame, not turned: the recovery lens hands it to a kernel body,
        // which turns it. See `SelfView::half_extent`.
        half_extent: body.kin.size() * 0.5,
        faction,
        gravity_down,
        on_ground: body.ground.on_ground,
        running,
        alive: body.health.alive(),
        can_fire: action_set.is_some_and(|a| a.ranged.is_some()),
        // Movement capability is read off the body's own
        // `AbilitySet` — the single authority every body
        // shares — not a parallel `CombatCapabilities` mirror.
        can_blink: body.abilities.abilities.blink,
        // THIS WAS `abilities.dash` / `abilities.dodge`,
        // AND A CAPABILITY IS NOT AN AVAILABILITY. Dodge and
        // dash are one button; which maneuver a press produces
        // is decided by the body's live state, and `apply_dodge`
        // declines on cooldown WITHOUT consuming the buffered
        // press so `apply_dash` takes it. A brain reading the
        // two flags decided "dodge" and the body dashed. The
        // kernel resolves it now and perception carries the
        // answer, so there is one rule rather than a driver
        // re-deriving the kernel's precedence from outside.
        burst: burst_maneuver,
        can_shield: body.abilities.abilities.shield,
        // The same counter `actor_movement` spends; a brain
        // planning a recovery reads the body's real budget,
        // not an assumption about what a fighter usually has.
        air_jumps_left: body.jump.air_jumps_available,
        helpless: body.jump.post_recovery_helpless && !body.ground.on_ground,
        phase: self_peer.map(|p| p.phase).unwrap_or_default(),
        phase_remaining: self_peer.map_or(0.0, |p| p.phase_remaining),
        protection_remaining: self_peer.map_or(0.0, |p| p.protection_remaining),
        tumbling: self_peer.is_some_and(|p| p.tumbling),
        damage_taken: body.health.damage_taken(),
        health_max: body.health.max(),
        // A grudge makes ONE same-faction body a foe (the duel
        // mechanism); carry it so this body's `nearest_hostile`
        // matches the foe `select_actor_targets` would pick.
        grudge: aggression.and_then(|a| a.grudge),
        // Read off this body's OWN peer row rather than a
        // fresh query, exactly like `phase` above — one
        // derivation, so a body cannot disagree with the rest
        // of the world about which team it is on.
        team: self_peer.and_then(|p| p.team.clone()),
    }
}

/// Where this body BELIEVES its target is, after seeing and remembering.
///
/// Sight and memory are one answer, so they are one call: the belief store is
/// updated from what the body just saw, and the target it then reports may come
/// from either. Splitting them let a caller update memory and forget to consult
/// it, or consult it without updating.
///
/// `None` means the policy does not override — an `Omniscient` body already
/// carries the global target and simply knows. `Some(None)` means a sighted body
/// perceives nobody, which is a real answer (idle), not a missing one.
/// ⛔⛔ `None` MEANS AN EMPTY BELIEF STATE, NOT A FROZEN ONE.
///
/// [`believed_target`] is the ONLY thing that ages a `PerceptionMemory` — it
/// runs `mem.0.update(view, dt)` on its way in — and the `None` gate in
/// `actors/update.rs` skips it. So a body whose LIVE brain becomes `None` keeps
/// whatever it last believed, forever: `BrainCommand` can swap a Fighter for a
/// StandStill (`StateMachineCfg::StandStill => Need::None`) and
/// `apply_brain_selection` never touches memory. Switch back later and
/// `believed_target` finds nothing in view, falls through to
/// `last_known_hostile()`, and RESURRECTS a hostile that may have died or left
/// the room.
///
/// ⭐ ENFORCED AT THE INVARIANT rather than in `BrainCommand`, so any future road
/// that changes a brain gets it for free. Teaching each road to clear memory is a
/// hand-kept list, and the next road forgets.
///
/// ⚠ COMPARES BEFORE WRITING, and returns whether it wrote. `PerceptionMemory`
/// arrives as a `Mut<_>`; an unconditional clear would deref-mut every tick for
/// every `None` body — 129 of them in the hall — and mark the component changed
/// forever, which is a rollback/change-detection cost for a no-op.
pub(crate) fn enforce_empty_belief_for_none(
    need: ambition_characters::perception::PerceptionRequirement,
    memory: Option<&mut ambition_characters::perception::PerceptionMemory>,
) -> bool {
    if need.needs_target_belief() || need.needs_world_view() {
        return false;
    }
    let Some(memory) = memory else {
        return false;
    };
    if memory.0.is_empty() {
        return false;
    }
    memory.0 = Default::default();
    true
}

/// What one deciding body admits as direct evidence this tick, folded into
/// its memory, and the target it believes from that evidence.
///
/// ⛔ THE ADMITTED SET IS THE EVIDENCE BOUNDARY. The rows a body admits here
/// are the rows it refreshes in memory and can call out to its crew next
/// tick, so a bound on the rich view is not a bound on what the body knows
/// unless both come from the same set:
///
/// - `TacticalWorld` admits exactly the actors its bounded view attends to
///   ([`build_world_view`]). The rest of the visible crowd is counted in the
///   view's remainder and is not seen: it is not refreshed, not acquired and
///   not reported. Old memory of it decays under the usual policy; absence
///   from attention is not evidence that it left or died.
/// - `TargetBelief` keeps the cheap road: it borrows the peers, builds no
///   view, and admits every visible peer. That population has no direct
///   evidence budget yet.
///
/// The caller calls this only for a requirement that maintains a belief.
/// `None` in the result means the policy keeps its own global target
/// (`Perception::Omniscient`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn perceive_for_decision(
    need: ambition_characters::perception::PerceptionRequirement,
    body: &PerceptionBody,
    peers: &PeerCandidates<'_>,
    projectiles: &[PerceptionProjectile],
    world: &ae::World,
    open_gates: &[&str],
    relations: &FactionRelations,
    perception: Perception,
    sim_time: f32,
    cut: u64,
    dt: f32,
    mut memory: Option<&mut ambition_characters::perception::PerceptionMemory>,
) -> (
    ambition_characters::perception::WorldView,
    Option<Option<ae::Vec2>>,
) {
    use ambition_characters::perception::census::{ViewSample, note_world_view};
    let retained = |memory: &Option<&mut ambition_characters::perception::PerceptionMemory>| {
        memory.as_deref().map_or(0, |memory| memory.0.len())
    };
    if need.needs_world_view() {
        let view = build_world_view(
            body,
            peers.iter(),
            projectiles,
            &[],
            world,
            open_gates,
            relations,
            perception,
            sim_time,
        );
        let believed = believed_target(perception, &view, memory.as_deref_mut(), cut, dt);
        note_world_view(ViewSample {
            offered: peers.rows.len(),
            examined: peers.examined(),
            visible: view.actors.len() + view.remainder.actors,
            kept: view.actors.len(),
            admitted: view.actors.len(),
            rich: view.actors.len(),
            retained: retained(&memory),
        });
        return (view, believed);
    }
    let cheap = nearest_hostile_peer(body, peers.iter(), relations, perception);
    // The direct-evidence budget is the tactical one: the same `attend`
    // admission, so both roads fold the same at most `TACTICAL_ATTENTION`
    // rows. It ranks living hostiles first by distance, so the nearest foe
    // the belief names is always among them.
    let mut admitted = cheap.visible_count;
    if let Some(memory) = memory.as_deref_mut() {
        let (attended, _) = attend(peers.iter(), body, relations, perception, &cheap.viewport);
        admitted = attended.len();
        memory.0.update_from_seen(
            sim_time,
            cut,
            dt,
            attended
                .into_iter()
                .map(|p| ambition_characters::perception::SeenActor {
                    id: p.id.as_str(),
                    pos: p.pos,
                    vel: p.vel,
                    faction: p.faction,
                    hostile_to_self: peer_is_hostile_to_body(body, relations, p),
                    alive: p.alive,
                }),
        );
    }
    let believed = belief_from_nearest(
        perception,
        cheap.nearest_hostile.map(|p| p.pos),
        memory.as_deref(),
    );
    note_world_view(ViewSample {
        offered: peers.rows.len(),
        examined: peers.examined(),
        visible: cheap.visible_count,
        // The cheap road's `kept` is its visible count, so a density sweep
        // over `TargetBelief` brains reads the population it decided over.
        kept: cheap.visible_count,
        admitted,
        rich: 0,
        retained: retained(&memory),
    });
    (ambition_characters::perception::WorldView::default(), believed)
}

pub(crate) fn believed_target(
    policy: Perception,
    view: &ambition_characters::perception::WorldView,
    mut memory: Option<&mut ambition_characters::perception::PerceptionMemory>,
    cut: u64,
    dt: f32,
) -> Option<Option<ae::Vec2>> {
    if let Some(mem) = memory.as_deref_mut() {
        mem.0.update(view, cut, dt);
    }
    belief_from_nearest(policy, view.nearest_hostile().map(|a| a.pos), memory.as_deref())
}

/// The belief itself, once the fold has happened and the nearest hostile is
/// known — whichever road found it.
///
/// ⛔⛔ THIS SPLIT EXISTS BECAUSE THE OLD PARAMETER DID TWO JOBS AND LOOKED LIKE
/// IT DID ONE. `believed_target` takes a `&WorldView` and uses it twice: to fold
/// memory (which decays everything NOT seen) and to find one peer. A cheap road
/// that replaced the parameter's apparent purpose would have kept the second and
/// silently dropped the first — every remembered foe decaying as though it had
/// left the viewport, so pursuit stops, a body that can SEE its foe still looks
/// correct, and only the one CHASING breaks. Separating the fold from the belief
/// makes that mistake unavailable rather than merely documented.
pub(crate) fn belief_from_nearest(
    policy: Perception,
    nearest_hostile: Option<ae::Vec2>,
    memory: Option<&ambition_characters::perception::PerceptionMemory>,
) -> Option<Option<ae::Vec2>> {
    match policy {
        Perception::Omniscient => None,
        // The nearest foe IN VIEW, or when none is visible the most-confident foe
        // the body REMEMBERS — pursuit of one that left the viewport (invariant
        // I6).
        Perception::Sighted { .. } => Some(nearest_hostile.or_else(|| {
            memory.and_then(|m| m.0.last_known_hostile().map(|r| r.pos))
        })),
    }
}

/// What a body can perceive this tick, as one parameter.
///
/// The three channels a brain's world-out view needs are collected by three
/// systems that run before it: [`PerceptionPeers`] (the other bodies),
/// [`PerceptionProjectiles`] (the live shots), and the hostility table that says
/// which of those are enemies. A consumer needs all three or none of them —
/// building a view from two of the three is not a smaller view, it is a wrong
/// one — which is what makes this one concept rather than a bundle.
#[derive(bevy::ecs::system::SystemParam)]
pub struct PerceivedWorld<'w, 's> {
    peers: Option<bevy::prelude::Res<'w, PerceptionPeers>>,
    projectiles: Option<bevy::prelude::Res<'w, PerceptionProjectiles>>,
    relations: Option<bevy::prelude::Res<'w, FactionRelations>>,
    /// The step now running: the observation cut of everything admitted
    /// this step.
    tick: Option<bevy::prelude::Res<'w, ambition_time::SimTick>>,
    /// A borrowable all-peaceful table, so [`Self::relations`] can hand out a
    /// reference whether or not the live resource exists. Never written.
    empty_relations: bevy::prelude::Local<'s, FactionRelations>,
}

impl PerceivedWorld<'_, '_> {
    /// The observation cut: the simulation step now running (`SimTick`).
    /// `0` in a composition with no timeline.
    pub fn cut(&self) -> u64 {
        self.tick.as_deref().map_or(0, |tick| tick.0)
    }

    /// The live hostility table, or an all-peaceful one when none is registered.
    pub fn relations(&self) -> &FactionRelations {
        self.relations.as_deref().unwrap_or(&self.empty_relations)
    }

    /// The whole peer snapshot, borrowed.
    ///
    /// ⭐ EVERY VIEWER READS THE SAME SLICE. Excluding self is one comparison
    /// inside `build_world_view` (`PerceptionBody::viewer`), not a per-viewer
    /// copy of the room. The `peers_seen_by` this replaced returned an owned
    /// `Vec<PerceptionPeer>` per actor per tick and was measured at half of the
    /// hall's entire cognition cost.
    ///
    /// Only the bodies of the live room `room` (OW1 cut 4): the snapshot is
    /// grouped by room, so this is a borrowed run of it too.
    pub fn peers_in(
        &self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> &[PerceptionPeer] {
        let peers = self.peers.as_deref().map_or(&[][..], |peers| peers.rows.as_slice());
        let start = peers.partition_point(|peer| peer.room < room);
        let end = peers.partition_point(|peer| peer.room <= room);
        &peers[start..end]
    }

    pub(crate) fn candidates_in(
        &self,
        room: Option<LiveRoomInstance>,
        center: ae::Vec2,
        perception: Perception,
    ) -> PeerCandidates<'_> {
        let rows = self.peers_in(room);
        if perception.knows_bodies_anywhere() || rows.len() <= ambition_characters::perception::TACTICAL_ATTENTION {
            return PeerCandidates::all(rows);
        }
        let Some(index) = self.peers.as_deref().and_then(|peers| peers.by_room.get(&room)) else {
            return PeerCandidates::all(rows);
        };
        let index = index.get_or_init(|| rows.iter().map(|peer| ae::Aabb::new(peer.pos, ae::Vec2::ZERO)).collect());
        // The exact visibility test still checks the viewport edges.
        let bounds = ae::Aabb::new(center, perception.tactical_extent() + ae::Vec2::ONE);
        PeerCandidates { rows, near: Some(index.indexed_near(bounds)) }
    }

    /// This body's OWN peer row.
    ///
    /// a body reads its own move phase and i-frames from the same snapshot
    /// every opponent reads them from, so it cannot know itself more precisely
    /// than it is known.
    pub fn peer(&self, body: bevy::prelude::Entity) -> Option<&PerceptionPeer> {
        self.peers
            .as_ref()
            .and_then(|peers| peers.peer(body))
    }

    /// The live shots in flight in the live room `room`.
    pub fn projectiles_in(
        &self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> &[PerceptionProjectile] {
        let shots = self.projectiles.as_ref().map_or(&[][..], |p| p.0.as_slice());
        let start = shots.partition_point(|shot| shot.room < room);
        let end = shots.partition_point(|shot| shot.room <= room);
        &shots[start..end]
    }
}
