//! The actor BODY SEED: the prepared body facts a construction path spawns from.
//!
//! Every actor — was-NPC, was-enemy, encounter mob, seated fighter — is built
//! from one [`ActorClusterSeed`]. The seed is a VALUE over the character,
//! combat and body-cluster vocabularies: its two constructors read the prepared
//! cast and the authored sheets, resolve the collision box, the tuning and the
//! patrol path, and hand back something that names no simulation. The actor
//! kernel consumes it — [`ActorClusterSeed::into_components`] is the whole
//! contract between preparation and construction — and the kernel's per-tick
//! `ActorMut` view is bound to the seed from the kernel's side.
//!
//! Field → component map:
//! - pos/vel/size/facing      → [`BodyKinematics`]
//! - surface cling normal/gravity_scale → [`ActorSurfaceState`] (component;
//!   on_ground → [`ambition_platformer2d_core::BodyGroundState`], air jumps →
//!   [`ambition_platformer2d_core::BodyJumpState`])
//! - attack windup/active/cooldown/axis → [`BodyMelee`] (component)
//! - respawn countdown        → [`ActorStatus`] (liveness → [`ambition_characters::actor::BodyHealth`];
//!   damage-blink + post-hit i-frame → [`ambition_characters::actor::BodyCombat`])
//! - tuning/brain/spawn baseline/sprite override/id/name → [`ActorConfig`]
//! - the autonomous driver's policy → [`ActorPolicy`]
//! - patrol path             → [`ActorMotionPath`]

use ambition_characters::actor::ai::ActorStatus;
use ambition_combat::actor_tuning::{ActorConfig, ActorPolicy};
use ambition_platformer2d_core::BodyKinematics;
use bevy::prelude::Component;

use ambition_combat::components::{ActorIdentity, BodyMelee};
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::body_clusters::ActorSurfaceState;
use ambition_platformer2d_core::AabbExt;
use ambition_platformer2d_shared_tangle::body::{AncillaryMovementBundle, SpawnBaseline};

pub mod clusters;
pub mod physical_baseline;
mod intrinsic_form;
pub use intrinsic_form::{FlightStatedByRole, FormOwners, FormRebindTargets, IntrinsicForm, SizeStatedByRole};
mod snapshot_impls;
pub use physical_baseline::{
    BaselineBoundary, BodySizes, DisplacedPhysicals, PersonaBaseline, PhysicalBaseline,
    PhysicalRetraction,
};

/// An actor's authored route: the prepared path and its route progress, the
/// next ordered waypoint. Nothing here moves the body. The body's accepted
/// arrival advances the target ([`PatrolRoute::arrive`]), and a brain steers
/// toward it through ordinary intent (`BrainSnapshot::route`).
#[derive(Component, Clone, Debug, Default)]
pub struct ActorMotionPath(pub Option<PatrolRoute>);

/// How near (px, in x: a grounded walker's travel axis) a body's
/// accepted position must come to its target to have arrived.
pub const ROUTE_ARRIVAL_PX: f32 = 4.0;

/// Route progress over a prepared path: which ordered waypoint is next and
/// which way along the route the walker is going. An ordered occurrence, so
/// a self-crossing route is never recovered from the nearest point after a
/// knockback.
#[derive(Clone, Debug, PartialEq)]
pub struct PatrolRoute {
    path: ambition_platformer2d_core::PreparedPath,
    target: usize,
    forward: bool,
}

impl PatrolRoute {
    /// A route heading for its first waypoint. The body keeps its admitted
    /// placement and walks there.
    pub fn new(path: &ambition_platformer2d_core::KinematicPath) -> Result<Self, ambition_platformer2d_core::PathFault> {
        Ok(Self { path: ambition_platformer2d_core::PreparedPath::prepare(path)?, target: 0, forward: true })
    }

    /// The next ordered waypoint.
    pub fn target(&self) -> ae::Vec2 {
        self.path.points()[self.target]
    }

    /// The route's requested speed (px/s).
    pub fn speed(&self) -> f32 {
        self.path.speed()
    }

    /// Route progress, for the rollback cursor: the target index and direction.
    pub fn progress(&self) -> (usize, bool) {
        (self.target, self.forward)
    }

    /// The step a brain steers by.
    pub fn step(&self) -> ambition_characters::brain::RouteStep {
        ambition_characters::brain::RouteStep { target_x: self.target().x, speed: self.speed() }
    }

    /// Advance to the next ordered waypoint when the body's ACCEPTED position
    /// has reached the target. A body a wall holds short has not arrived, so
    /// its target stays: progress comes from arrival, never from elapsed
    /// time. `Once` holds at its last point, `Loop` wraps, and `PingPong`
    /// reverses at each end. Returns whether the target changed.
    pub fn arrive(&mut self, accepted: ae::Vec2) -> bool {
        if (accepted.x - self.target().x).abs() > ROUTE_ARRIVAL_PX {
            return false;
        }
        let last = self.path.points().len() - 1;
        let before = (self.target, self.forward);
        match self.path.mode() {
            ambition_platformer2d_core::KinematicPathMode::Once => self.target = (self.target + 1).min(last),
            ambition_platformer2d_core::KinematicPathMode::Loop => self.target = (self.target + 1) % (last + 1),
            ambition_platformer2d_core::KinematicPathMode::PingPong => {
                if self.forward && self.target == last {
                    self.forward = false;
                } else if !self.forward && self.target == 0 {
                    self.forward = true;
                }
                self.target = if self.forward { self.target + 1 } else { self.target - 1 };
            }
        }
        (self.target, self.forward) != before
    }
}

/// An actor's route, prepared. Content preparation already refused an
/// unpreparable path with its source; a native one that reaches here is
/// reported and attaches no route.
fn prepared_route(path: &ambition_platformer2d_core::KinematicPath, path_id: &str) -> Option<PatrolRoute> {
    PatrolRoute::new(path)
        .map_err(|fault| bevy::log::error!("route `{path_id}` cannot be prepared ({fault}); no route attached"))
        .ok()
}

/// Seed-side construction helper for an actor's 18 ancillary movement
/// clusters (ground/wall/jump/dash/flight/blink/ledge/dodge/shield/…) —
/// everything in the player cluster set EXCEPT [`BodyKinematics`] (the actor's
/// shared `kin` is the single source of kinematic truth).
///
/// This is not a spawned component: a spawned actor carries the 18 clusters
/// as real ECS components (via [`ambition_platformer2d_shared_tangle::body::AncillaryMovementBundle`], the
/// SAME bundle the player nests), so the per-frame integration borrows them as
/// the non-kinematics half of a `BodyClustersMut` view exactly like the player.
/// `ActorBody` only holds the scratch while a [`ActorClusterSeed`] is being
/// assembled (so `from_caps` can derive the ability mask before the
/// entity exists); [`ActorClusterSeed::into_components`] then explodes it into
/// the real components.
#[derive(Clone, Debug)]
pub struct ActorBody(pub ae::BodyClusterScratch);

impl ActorBody {
    /// Build an actor movement body from a RESOLVED ability set.
    ///
    /// ⛔ THIS CONFERS NOTHING, and that is the whole point. It was
    /// `from_kit`, which did `locomotion_abilities().union(kit)` and then
    /// `abilities.attack = true` — so a character's authored set could only be
    /// WIDENED by it. `npc_puppy_slug` authors `{ move_horizontal: true,
    /// ..AbilitySet::NONE }` and was handed a jump, a double jump and an attack;
    /// the perfect cellular automaton's own comment says *"It has no double
    /// jump, no fast fall, no dodge and no ledge grab"* and it had a double jump.
    /// A union cannot express a refusal, so authored data could not decline the
    /// floor.
    ///
    /// ⚠ `is_aerial` STILL DECIDES FLIGHT, and it is not a conferral: it is the
    /// character's own answer, resolved from its `body_kind` /
    /// `baseline_free_flight` before it reaches here. A floating body flies
    /// because it floats.
    ///
    /// `base_size` is required identity state used when resetting the body.
    pub fn from_abilities(
        abilities: ae::AbilitySet,
        is_aerial: bool,
        base_size: ae::Vec2,
    ) -> Self {
        let mut abilities = abilities;
        abilities.fly = is_aerial || abilities.fly;
        let mut scratch = ae::BodyClusterScratch::new_with_abilities(ae::Vec2::ZERO, abilities);
        scratch.flight.fly_enabled = is_aerial;
        scratch.base_size.base_size = base_size;
        Self(scratch)
    }
}

#[derive(Clone, Debug)]
pub struct ActorClusterSeed {
    pub kin: BodyKinematics,
    pub status: ActorStatus,
    /// The body's shared health (drives the spawned `BodyHealth` + the seed-based
    /// test harness's `ActorMut::health`).
    pub health: ambition_characters::actor::BodyHealth,
    /// The body's shared combat component, seeded here for the same reason
    /// `health` is: it is a component every body carries, the player included,
    /// and the seed is where a body's components are decided.
    pub combat: ambition_characters::actor::BodyCombat,
    pub surface: ActorSurfaceState,
    pub attack: BodyMelee,
    /// Who this body is. Materialized by [`Self::into_components`] in the same
    /// bundle as everything else, so no body exists without it.
    pub identity: ActorIdentity,
    pub config: ActorConfig,
    /// The policy the body's autonomous driver plays it by. Its own field and
    /// component because it is the part a provocation or a brain command
    /// replaces at runtime; `config` is construction input only.
    pub policy: ActorPolicy,
    /// The body a reset hands back — position, authored size, authored gravity
    /// scale. ⛔ IT IS NOT PART OF `ActorConfig`: a mount dissolving a dead
    /// shark restores this and nothing else about the rider's identity, and a
    /// mount crate cannot name the monolith's authored-actor definition.
    pub spawn: SpawnBaseline,
    pub motion: ActorMotionPath,
    /// Persistent player-movement ability state, spawned alongside the clusters
    /// by [`Self::into_components`].
    pub body: ActorBody,
    /// Spawn-resolved special-behavior flags (kit vocabulary), spawned
    /// alongside the clusters by [`Self::into_components`].
    pub caps: ambition_combat::CombatCapabilities,
    /// How long the body is drawn once it dies: the length of its sheet's
    /// `death` row.
    pub death_beat: ambition_combat::components::DeathBeat,
    /// Victim-owned contact material/profile resolved from the catalog row.
    pub hurt_feedback: ambition_vfx::HurtFeedback,
    /// What a blow that lands does to its motion. A role may change it before
    /// the body is spawned (a boss takes blows standing).
    pub blows: ambition_combat::components::BlowResponse,
    /// ⛔⛤ **THE PRESENTATION HALF OF THE BODY THIS SEED RESOLVED, OR `None`
    /// FOR A CHARACTER THAT AUTHORS NO `BodySource` — 2026-09-21.**
    ///
    /// [`Self::kin`]`.size` is the collision third of one
    /// [`PosedBodyGeometry`](ambition_sprite_sheet::character::sheets::PosedBodyGeometry); the render quad and the quad offset are the other
    /// two, and they are not this crate's to insert — a seed is plain data and
    /// the spawn sites own which components a body gets. Carrying them means
    /// the spawn site can seed a body's geometry from the SAME resolution that
    /// sized it, instead of asking the catalog join a second time and getting a
    /// different answer (Solid Snake: 118x118 against the sheet's 23x23).
    ///
    /// `None` is the ordinary case and means "nothing here overrides the
    /// catalog road", so every body that does not author a sprite body is
    /// untouched by this.
    pub posed: Option<ambition_sprite_sheet::character::sheets::PosedBodyGeometry>,
    /// The sprite quad of the resolution that sized [`Self::kin`]: the posed
    /// geometry's render, else the catalog join's, else `None` for a body no
    /// sheet describes.
    ///
    /// ⛔ CARRIED, NOT LOOKED UP AGAIN. The hostile spawn sites used to resolve
    /// the quad a second time from the placement's NAME, a free label: four
    /// `Skirmisher` placements of `npc_pirate_raider` resolved to nothing and
    /// spawned with no quad, and the other 39 agreed only because their label
    /// happened to be their character's display name.
    pub render_size: Option<ae::Vec2>,
}

/// How a body that wears `sheet` dies: its death traits as combat reads them,
/// each death style bound to the first row of its clip the sheet draws (a
/// style the sheet cannot draw is never chosen), and its death beat, as long
/// as the sheet's plain `death` row plays.
fn death_of(sprite_content: &ambition_sprite_sheet::SpriteContent,
    authored: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
    sheet: Option<&str>,
    death_traits: Option<&ambition_characters::actor::CharacterDeathTraits>,
) -> (ambition_combat::CombatCapabilities, ambition_combat::components::DeathBeat) {
    let record = sheet.and_then(|sheet| {
        authored
            .get(sheet)
            .or_else(|| ambition_sprite_sheet::character::sheets::record_for_sheet_key(&sprite_content, sheet))
    });
    let row_seconds = |row: &str| record.and_then(|record| record.row_seconds(row));
    let caps = death_traits.map(ambition_combat::CombatCapabilities::from).unwrap_or_default().with_death_rows(row_seconds);
    (caps, ambition_combat::components::DeathBeat::with_row(row_seconds("death")))
}

/// The death traits `prepared` authors, as combat reads them, each death style
/// bound to the rows its sheet draws: what a body that comes to wear the
/// character takes. `None`: the character authors none.
pub fn worn_death_capabilities(
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    prepared: &ambition_characters::prepared::PreparedCharacterDefinition,
) -> Option<ambition_combat::CombatCapabilities> {
    let traits = prepared.death_traits.as_ref()?;
    let record = prepared
        .sheet
        .as_deref()
        .and_then(|sheet| ambition_sprite_sheet::character::sheets::record_for_sheet_key(sprite_content, sheet));
    Some(ambition_combat::CombatCapabilities::from(traits).with_death_rows(|row| record.and_then(|record| record.row_seconds(row))))
}

/// The geometry a character's body is built from: see
/// [`ambition_sprite_sheet::character::catalog_join::CharacterBodyGeometry`].
type BuiltGeometry = ambition_sprite_sheet::character::catalog_join::CharacterBodyGeometry;

/// Convert an authored LDtk actor rectangle plus a possibly sprite-derived
/// runtime collision size into the actor's initial body center.
///
/// The authored rectangle is a spatial placement footprint: its bottom edge is
/// the authored feet/floor contact. NPCs and enemies may replace that rectangle
/// with sprite-derived collision metrics at spawn time, but doing so must not
/// move the actor's feet below the platform the author placed it on. Preserve
/// the horizontal center and the authored bottom edge under the normal LDtk
/// down-gravity frame.
fn actor_spawn_center_for_collision(authored: ae::Aabb, collision_size: ae::Vec2) -> ae::Vec2 {
    ae::Vec2::new(
        authored.center().x,
        authored.bottom() - collision_size.y * 0.5,
    )
}

/// How a body reacts to a hit: a machine's crunch for a character prepared as
/// mechanical (`PreparedCharacterDefinition::mechanical`), flesh otherwise.
fn actor_hurt_feedback(mechanical: bool) -> ambition_vfx::HurtFeedback {
    if mechanical {
        ambition_vfx::HurtFeedback::ROBOT
    } else {
        ambition_vfx::HurtFeedback::ENEMY
    }
}

/// What [`ActorClusterSeed::into_components`] spawns.
///
/// ⛔ NAMED because two test modules hand-wrote this tuple and both went stale
/// the moment `SpawnBaseline` was added to it. The compiler caught them, which is
/// the lucky case; a name means there is nothing to keep in step.
pub type ActorClusterBundle = (
    BodyKinematics,
    ActorStatus,
    ambition_characters::actor::BodyHealth,
    ActorConfig,
    SpawnBaseline,
    ActorMotionPath,
    ActorSurfaceState,
    BodyMelee,
    AncillaryMovementBundle,
    // What follows a death, and how long the dead body is drawn. Nested: a
    // bundle tuple holds at most fifteen.
    (ambition_combat::CombatCapabilities, ambition_combat::components::DeathBeat),
    ambition_combat::CombatTuning,
    ActorIdentity,
    // A fresh body's ranged weapon starts ready; nothing about it is authored.
    ambition_combat::RangedRefire,
    // Last so the positional fixtures that index this tuple keep their slots.
    ActorPolicy,
);

/// The death policy of an NPC PLACEMENT: permanent (ADR 0022 — an NPC is a unique
/// named person, whatever mob-tier policy the archetype it provokes into authors).
/// Named so the constructor that pins it and the reader that asks whether a saved
/// death applies to it cannot state two answers.
pub const NPC_PLACEMENT_RESPAWN: ambition_entity_catalog::placements::RespawnPolicy =
    ambition_entity_catalog::placements::RespawnPolicy::DeadStaysDead;

impl ActorClusterSeed {
    /// Put this un-spawned body somewhere, once.
    ///
    /// A seed's placement is TWO fields — where the body starts (`kin.pos`) and where a respawn
    /// returns it (`SpawnBaseline::pos`) — and they are the same fact.
    ///
    /// this is a SEED, not a body, which is the whole reason a bare write
    /// is not the answer even though ADR 0024's pose authority is about live
    /// bodies. There is no entity yet, no `MotionModel` to reconcile and no frame
    /// to transit through, so `transit_body` cannot be called here at all — the
    /// thing worth having is not an authority call, it is ONE name for the fact.
    /// `engine.pose-writes-are-authority-only` cannot tell a pre-spawn seed
    /// from a live body (it matches the receiver's NAME), so it read the old pair
    /// as a bare relocation; see that policy's rationale.
    pub fn place_at(&mut self, pos: ae::Vec2) {
        self.kin = BodyKinematics { pos, ..self.kin };
        self.spawn.pos = pos;
    }

    //  [`Self::new_character_in`] is the only body constructor. A body is what
    // its CHARACTER says it is, and an identifier that names no character is a
    // construction refusal rather than a silent downgrade.

    /// Build a PEACEFUL actor seed from catalog/NPC spawn inputs — the unified
    /// replacement for `NpcClusterScratch::new_with_paths`. A peaceful actor is
    /// the same cluster as a hostile enemy, just with peaceful tuning
    /// (`is_hostile = false`, zero aggro, its character's top speed or the
    /// shared one, the unauthored health) and a `Passive`/`Patrol` AI brain; its movement is driven by
    /// the catalog `Brain` component attached at spawn, not by this `config.brain`
    /// (which only feeds the integrator's patrol-stall intent). The seed's `spec`
    /// field is filled with an inert default (peaceful actors never spawn through
    /// the archetype path), so callers — including the content crate — need no
    /// `ArchetypeSpec`. Returns the seed plus the optional sprite render size
    /// Build a peaceful actor from the caller's App-local character catalog.
    pub fn new_peaceful_npc_in(sprite_content: &ambition_sprite_sheet::SpriteContent,
        authored: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
        // The prepared cast, so this road can ask the CHARACTER whether it
        // flies before it asks the catalog. `Option` because a composition with
        // no registered characters is the ordinary case, not a degraded one.
        prepared: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
        id: impl Into<String>,
        name: impl Into<String>,
        aabb: ae::Aabb,
        interactable: &ambition_interaction::Interactable,
        paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    ) -> Self {
        // Only the motion attachment is derived from the placement here.
        // `patrol_radius` PARAMETERIZES a selected patrol brain (consumed during
        // brain resolution, not here), and `patrol_path_id` is the separate
        // `ActorMotionPath` movement authority — neither classifies AI behaviour.
        let motion = match &interactable.kind {
            ambition_interaction::InteractionKind::Npc {
                patrol_path_id: Some(path_id),
                ..
            } => ambition_platformer2d_core::resolve_kinematic_path(paths, path_id)
                .and_then(|path| prepared_route(path, path_id)),
            _ => None,
        };
        let character_id = match &interactable.kind {
            ambition_interaction::InteractionKind::Npc {
                character_id: Some(cid),
                ..
            } => Some(cid.as_str()),
            _ => None,
        };
        // DOES THIS BODY FLY? THE PREPARED CHARACTER ANSWERS, AND ONLY IT.
        //
        // Silence reads as GROUNDED, as on the blueprint road: preparation
        // resolves an authored locomotion's silence to `Some(false)`, and a
        // character with no locomotion at all never said it flies. The catalog's
        // `body_kind: Floating` is a claim about SILHOUETTE, not locomotion
        // (D89); every shipped `Floating` row states its flight on its own
        // definition, and the barrier prepares every catalog row, so a catalog
        // read here could only second-guess a prepared character.
        //
        // The same value a change of form rebinds (`IntrinsicForm::rebind`).
        let prepared_character = character_id.and_then(|cid| prepared.and_then(|prepared| prepared.get(cid)));
        let form = IntrinsicForm::of(prepared_character);
        let gravity_scale = form.gravity_scale();
        let is_aerial = form.free_flight;
        // A character that authors its body is sized from it, as on the
        // blueprint road: the same resolution the live pose pass uses.
        let geometry = BuiltGeometry::resolve(&sprite_content,
            authored,
            prepared_character.and_then(|character| character.body.as_ref()),
            prepared_character.and_then(|character| character.sheet.as_deref()),
            prepared_character.and_then(|character| character.sheet_sizing.as_ref()),
            aabb.half_size() * 2.0,
        );
        let (collision_size, render_size) = (geometry.collision, geometry.render);
        let posed = geometry.posed;
        // A body on a route keeps its admitted placement: the route is walked
        // to, never assigned (PATH2).
        let pos = actor_spawn_center_for_collision(aabb, collision_size);
        // Body capability comes from authored character data when available;
        // patrol/chase speed remains controller policy. A possessed NPC can use
        // its physical top speed without changing its autonomous stroll. Respawn
        // policy remains placement-owned rather than character-owned.
        let prepared_character =
            character_id.and_then(|cid| prepared.and_then(|prepared| prepared.get(cid)));
        let authored_body = prepared_character.and_then(|prepared| prepared.body_blueprint().ok());
        // The pool this body spawns with, held as a local because
        // `BodyHealth` is the only thing that keeps it (AC6.2): `ActorTuning`
        // carried a `max_health` beside it, and the two were written
        // independently.
        //
        // ⛔ FROM THE CHARACTER'S VITALS, NOT FROM ITS BLUEPRINT. A blueprint
        // exists only when the character authored locomotion, and vitals do not
        // depend on it: reading the pool through the blueprint built the Hall's
        // `sanic` (who authors one hit point and no locomotion) with the
        // unauthored default of 4, and left the persona derive to correct it a
        // tick later. The same holds for the weight and the death traits below.
        let physical = prepared_character.map(|prepared| crate::body_seed::PhysicalBaseline::of(&sprite_content, prepared));
        let max_health = physical.map_or(
            ambition_characters::actor::DEFAULT_UNAUTHORED_BODY_HEALTH,
            |physical| {
                physical.max_health_over(ambition_characters::actor::DEFAULT_UNAUTHORED_BODY_HEALTH)
            },
        );
        let tuning = ambition_combat::actor_tuning::ActorTuning {
            // Whether it stands by its centre of gravity is its character's.
            movement: ambition_combat::components::BodyMovementTuning {
                balance: authored_body.as_ref().and_then(|body| body.locomotion.balance),
                footwork: prepared_character.map(|character| character.actor_footwork).unwrap_or_default(),
                ..Default::default()
            },
            weight: physical
                .and_then(|physical| physical.knockback_weight())
                .unwrap_or(ambition_combat::actor_tuning::ActorTuning::default().weight),
            resting_armor: prepared_character.map_or(
                ambition_characters::actor::ArmorPolicy::None,
                |prepared| prepared.vitals.resting_armor(),
            ),
            max_run_speed: authored_body
                .as_ref()
                .map_or(ambition_platformer2d_core::MAX_RUN_SPEED, |body| {
                    body.locomotion.run_speed
                }),
            is_aerial,
            // STATED, not inherited from `Default`: an NPC is a unique named
            // placement, so its death is permanent (ADR 0022) even after it
            // provokes into a mob archetype authored `OnRoomReenter`. This is
            // the pin protects: `ActorTuning` carries no respawn field, so the
            // archetype projection cannot supply one and the placement's
            // `RespawnPolicy` below is the only answer. (It used to name an
            // `ActorTuning::adopting_archetype` field (cite-ok: naming the dead
            // field is the point); respawn moved onto the
            // placement in `8fec52282` and the field went with it.)
            respawn: NPC_PLACEMENT_RESPAWN,
            ..Default::default()
        };
        // `config.brain` (the integrator-facing `CharacterBrain` read-model, which
        // only feeds patrol-stall intent) is DERIVED from the actor's resolved
        // autonomous `Brain` after spawn — never inferred here from `patrol_radius`
        // / motion presence. A nonzero radius or a path no longer classifies AI
        // behaviour; explicit brain selection is the sole authority. Seed it
        // `Passive`; `NpcActorSpawnPlan::peaceful` overwrites it to `Patrol` iff the
        // resolved brain is a Patrol brain.
        let config_brain = ambition_entity_catalog::placements::CharacterBrain::Passive;
        // ONE CONSTRUCTION PATH: A MIGRATED NPC IS BUILT FROM ITS
        // CHARACTER, then dressed as a placement (P1.10).
        //
        // patching two fields onto the peaceful seed was never the finish
        // line, and the fields it did NOT patch say why: this road hands every
        // body `AbilitySet::NONE`, `CombatCapabilities::default()`, no contact
        // damage, no `surface_walker`, no `ranged_visual` and a default brain
        // profile. So an exploding mite standing in a room could not explode, a
        // crawler did not cling, and a character's authored projectile came out
        // unadorned — each of them a fact its definition states and this
        // constructor threw away, one field at a time, invisibly.
        //
        //  when the character can carry a body, `new_character_in` builds it —
        // the SAME constructor the authored-enemy road and the match seat use.
        // What stays here is the part that is genuinely about the PLACEMENT.
        if let Some(body) = authored_body {
            let mut seed = Self::new_character_in(&sprite_content,
                authored,
                id,
                body,
                aabb,
                config_brain.clone(),
                paths,
            );
            // THE PLACEMENT'S THREE FACTS, and only those.
            //
            // `new_character_in` defaults it true because every match seat is a combatant; an
            // NPC placement is the other answer, and the aggression component
            // `NpcActorSpawnPlan::peaceful` sets is the same claim said to the brain.
            seed.config.tuning.is_hostile = false;
            // The patrol PATH is authored on the interactable; the body keeps
            // its admitted placement and walks to its first waypoint.
            seed.motion = ActorMotionPath(motion);
            // `respawn` is already `DeadStaysDead` on that road — a match
            // seat's death is the match's business and an NPC's is permanent
            // (ADR 0022), and the two happen to agree. Stated here so the
            // agreement is a fact somebody checked rather than a coincidence.
            debug_assert_eq!(
                seed.config.tuning.respawn,
                ambition_entity_catalog::placements::RespawnPolicy::DeadStaysDead,
                "an NPC placement's death is permanent (ADR 0022)"
            );
            // The quad is the constructor's, from the same resolution that
            // sized the collider, not this road's catalog join above.
            return seed;
        }
        let (caps, death_beat) = death_of(
            &sprite_content,
            authored,
            prepared_character.and_then(|character| character.sheet.as_deref()),
            prepared_character.and_then(|prepared| prepared.death_traits.as_ref()),
        );
        Self {
            kin: BodyKinematics { material: Default::default(),
                pos,
                vel: ae::Vec2::ZERO,
                canonical_size: collision_size,
                facing: 1.0,
            },
            status: ActorStatus {
                respawn_timer: 0.0,
            },
            // THE POOL HAS ONE OWNER (AC6.2). This read `tuning.max_health` — itself
            // introduced (P1.10) to stop a second literal `1` written beside this one from
            // agreeing by coincidence. `BodyHealth` is where a body's health lives, for the
            // player and for every actor, so it is the only thing that holds it now.
            health: ambition_characters::actor::BodyHealth::new(
                ambition_characters::actor::Health::new(max_health),
            ),
            // An NPC placement is nobody's practice target; a character that IS
            // one reaches the character road below.
            combat: ambition_characters::actor::BodyCombat::default(),
            surface: ActorSurfaceState {
                surface_normal: ae::Vec2::new(0.0, -1.0),
                gravity_scale,
            },
            attack: BodyMelee::default(),
            spawn: SpawnBaseline {
                pos,
                size: collision_size,
            },
            identity: ActorIdentity::new(id, name),
            config: ActorConfig {
                tuning,
                brain: config_brain,
                // this road takes no `CharacterBodyBlueprint`, so no authored
                // character trait reaches it. A peaceful catalog NPC has no CPU
                // fighter brain to give a stream to, so `false` is the answer
                // rather than a gap — and if this road ever grows a fighter, it
                // grows a blueprint first.
                preserves_mirror_symmetry: false,
            },
            // No autonomous profile reaches this road; a provocation installs one.
            policy: ActorPolicy::default(),
            motion: ActorMotionPath(motion),
            // A floating catalog body (the stochastic parrot) flies through the
            // shared flight limb from spawn; a grounded NPC runs the grounded spine.
            // ⛔ A BODY GETS WHAT WAS AUTHORED FOR IT, AND NOTHING ELSE. A
            // character that can carry a body took `new_character_in` above;
            // this road serves three populations that are NOT alike. A prepared
            // character with no body blueprint lacks only `locomotion`, so it
            // gets the same resolved verbs its blueprint would have carried (the
            // Hall's `mary_o`/`sanic` grant `RunJump` on their catalog rows). The
            // placement that names no character (the cut-rope victory NPC) and
            // an id nobody prepared (reported as a content error) have no author
            // and no provider, so they get NONE.
            body: ActorBody::from_abilities(form.abilities, is_aerial, collision_size),
            caps,
            hurt_feedback: actor_hurt_feedback(prepared_character.is_some_and(|character| character.mechanical)),
            blows: ambition_combat::components::BlowResponse::Staggers,
            death_beat,
            // Resolved above when the character authors a sprite body; `None`
            // for a placement whose character states no `BodySource`.
            posed,
            render_size,
        }
    }

    /// A BODY, BUILT FROM ITS CHARACTER.
    ///
    /// This is the same shape as [`Self::new_peaceful_npc_in`], which has built
    /// bodies without an archetype since it was written — proof the pattern was
    /// available the whole time, for the one population that never went through
    /// the roster.
    ///
    /// ```text
    /// character   size, health, weight, art identity, aerial-ness
    /// ruleset     death policy, stocks, ability mask   (applied by the match)
    /// controller  the BrainProfile passed in           (policy, not a body)
    /// ```
    ///
    /// the tuning is a FIGHTER default, not a character fact — yet. Run
    /// speed, contact damage and the rest still have no authoring surface on a
    /// definition, so they are stated here, once, where a match
    /// can see them, rather than borrowed from whichever archetype a seat
    /// happened to name. Each becomes a character fact as its field lands.
    pub fn new_character_in(sprite_content: &ambition_sprite_sheet::SpriteContent,
        authored: &ambition_sprite_sheet::character::sheets::AuthoredSheets,
        id: impl Into<String>,
        // THE PREPARED CHARACTER, AS ONE VALUE.
        //
        // this took eleven pre-unpacked arguments — character id, display
        // name, max health, brain profile, locomotion, contact damage, dream
        // seed, practice target — every one of them already resolved on the same
        // prepared definition, re-listed by every caller. That is a
        // hand-assembled projection rather than
        // `prepared definition + context → body`, and its cost is not
        // aesthetic: each new character fact meant a new parameter and a new
        // chance for one road to pass it and another to forget, which is exactly
        // how `practice_target`, the patrol path and an authored `run_speed: 0.0`
        // each went missing on this road while being correct on the other.
        //
        // completeness is the blueprint's EXISTENCE, so nothing in here
        // asks whether the character said enough — see
        // `PreparedCharacterDefinition::body_blueprint`.
        body: ambition_characters::prepared::CharacterBodyBlueprint<'_>,
        aabb: ae::Aabb,
        config_brain: ambition_entity_catalog::placements::CharacterBrain,
        // The room's authored kinematic paths, so a `Patrol { path_id }`
        // placement gets its path — see the note at [`Self::motion`] below.
        paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    ) -> Self {
        let ambition_characters::prepared::CharacterBodyBlueprint {
            display_name,
            max_health,
            locomotion,
            contact_damage,
            dream_seed,
            preserves_mirror_symmetry,
            practice_target,
            autonomous_profile,
            abilities,
            footwork,
            ranged_vfx,
            body: body_source,
            environmental_profile,
            sheet,
            sheet_sizing,
            death_traits,
            knockback_weight,
            resting_armor,
            mechanical,
            ..
        } = body;
        // a body with no policy still needs one to be paced against. The
        // default is the shared middling striker, which is what every
        // character-first body got before a definition could name a profile.
        let brain_profile = autonomous_profile.unwrap_or_default();
        // The AUTHORED silhouette, resolved exactly as a peaceful NPC of the
        // same character resolves it — one body per character, however it is
        // spawned.
        let geometry = BuiltGeometry::resolve(&sprite_content, authored, body_source, sheet, sheet_sizing.as_ref(), aabb.half_size() * 2.0);
        let collision_size = geometry.collision;
        // ASKED ONCE, AT PREPARATION. This read
        // `locomotion.baseline_free_flight || catalog.body_kind(character_id) == Floating` — a
        // constructor rediscovering what the character is.
        // The fold now happens in `finalize_character`, so `flies` on a prepared
        // character already carries the catalog's answer for every body that did
        // not state one.
        // silence reads as GROUNDED here: preparation has already folded the
        // catalog answer in, so an unresolved  at construction means no
        // authority said this body flies.
        // The role's locomotion when a role stated one (a boss flies): the
        // form a change of form rebinds from is the character's own, and the
        // rebind leaves a field holding this role value alone.
        let form = IntrinsicForm::new(abilities, locomotion.baseline_free_flight.unwrap_or(false));
        let is_aerial = form.free_flight;
        let pos = actor_spawn_center_for_collision(aabb, collision_size);
        // THE CHARACTER'S OWN TOP SPEED WHEN IT STATES ONE. A fighter
        // default otherwise: the stage has to give a body that has never said
        // how fast it is SOMETHING, and a match is the one place that may.
        // an authored `0.0` is a SPEED, not a silence. This filtered
        // zeroes out and fell through to the stage default, which conflates *"I
        // did not say"* with *"I do not move"* — the same conflation P0.1 exists
        // to delete, and `CharacterLocomotion::run_speed`'s own doc says a zero
        // is meant to stand still visibly. The giant GNU is the case: a
        // stationary mount that authors 0.0 would have been handed a sprinter's
        // top speed. Only an ABSENT locomotion block takes the default.
        let run_speed = locomotion.run_speed;
        let tuning = ambition_combat::actor_tuning::ActorTuning {
            // The BODY's top speed only. A driver's pace is its profile's
            // effort against it (`BrainProfile::patrol_speed`/`chase_speed`),
            // computed where the driver is lowered so a provoked policy paces
            // by its own effort rather than the construction policy's.
            max_run_speed: run_speed,
            // Whether it stands by its centre of gravity is its character's.
            movement: ambition_combat::components::BodyMovementTuning {
                balance: locomotion.balance,
                footwork,
                ..Default::default()
            },
            // Touching a body hurts only if its CHARACTER says so. A fighter
            // that authors none is safe to stand next to, which is what every
            // fighter has been.
            contact_strength: contact_damage.map_or(0.0, |contact| contact.strength),
            damage_amount: contact_damage.map_or(0, |contact| contact.amount),
            body_contact_damage: contact_damage.is_some(),
            contact_victims: contact_damage.map_or(Default::default(), |contact| contact.hurts),
            dream_seed,
            surface_walker: locomotion.surface_walker,
            cling_breaks_on_hit: locomotion.cling_breaks_on_hit,
            // A match seat is a combatant whoever drives it; the disposition the
            // body carries is set by realization, and this is the tuning half.
            is_hostile: true,
            // a fighter's death is the MATCH's business (stocks, blast zones),
            // never a room's respawn policy.
            respawn: ambition_entity_catalog::placements::RespawnPolicy::DeadStaysDead,
            is_aerial,
            // WHAT THIS CHARACTER'S PROJECTILE LOOKS LIKE.
            //
            // `brain_effects` reads `tuning.ranged_visual` when it spawns the shot; the
            // archetype road filled that in and this road left it empty.
            ranged_visual: ranged_vfx.unwrap_or_default().to_string(),
            weight: knockback_weight
                .unwrap_or(ambition_combat::actor_tuning::ActorTuning::default().weight),
            resting_armor,
            ..Default::default()
        };
        // ONE spelling of the authored scale, read by the live surface state
        // AND recorded on the baseline a reset restores.
        let gravity_scale = form.gravity_scale();
        let (caps, death_beat) = death_of(&sprite_content, authored, sheet, death_traits);
        Self {
            kin: BodyKinematics { material: ae::frame::BodyMaterial::IDENTITY.with_profile(environmental_profile),
                pos,
                vel: ae::Vec2::ZERO,
                canonical_size: collision_size,
                facing: 1.0,
            },
            status: ActorStatus {
                respawn_timer: 0.0,
            },
            health: ambition_characters::actor::BodyHealth::new(
                ambition_characters::actor::Health::new(max_health.max(1)),
            ),
            // THE CHARACTER'S OWN `practice_target`, written ONCE (AC6.2).
            combat: ambition_characters::actor::BodyCombat {
                training_dummy: practice_target,
                ..Default::default()
            },
            surface: ActorSurfaceState {
                surface_normal: ae::Vec2::new(0.0, -1.0),
                gravity_scale,
            },
            attack: BodyMelee::default(),
            spawn: SpawnBaseline {
                pos,
                size: collision_size,
            },
            identity: ActorIdentity::new(id, display_name),
            config: ActorConfig {
                tuning,
                brain: config_brain.clone(),
                // the character's own answer, carried on the blueprint —
                // so a seat, a room spawn and a rewind rebuild all give this
                // body the same cognitive stream.
                preserves_mirror_symmetry,
            },
            policy: ActorPolicy(brain_profile),
            // a practice target is skipped for the same reason the archetype
            // road skips it: a dummy on a patrol path is a dummy that walks away
            // from the player practising on it.
            motion: ActorMotionPath(match &config_brain {
                ambition_entity_catalog::placements::CharacterBrain::Patrol {
                    path_id: Some(path_id),
                } if !practice_target => {
                    ambition_platformer2d_core::resolve_kinematic_path(paths, path_id)
                        .and_then(|path| prepared_route(path, path_id))
                }
                _ => None,
            }),
            // THE CHARACTER'S OWN VERBS, when it authored any.
            //
            // this granted `AbilitySet::NONE` unconditionally, on the reading
            // that the MATCH declares what a fighter may do (`seat_abilities`)
            // and writes the real set in the same flush. That is true of a
            // SEATED body and false of every other one built here: the duel
            // arena's exhibition robot is a character-first ROOM actor, and it
            // came out unable to blink, shield or dash — abilities its archetype
            // row had granted and its character now states.
            //
            // a seat is unaffected: `seat_abilities` still intersects, and a
            // character that authored nothing still gets `NONE` here and the
            // mode's set there.
            // Resolved by preparation: the character's own set, or its
            // provider's declared actor default — never both, and never a
            // default held here.
            body: ActorBody::from_abilities(form.abilities, is_aerial, collision_size),
            // What this body does when it dies is the character's, built here
            // because every road that wears the character stamps its persona
            // current, so no derive arrives later to supply it. Three callers
            // used to set it after this returned, and the peaceful NPC and
            // runtime minion roads did not: the Hall's exploding mite neither
            // exploded nor its dividing mite split.
            caps,
            hurt_feedback: actor_hurt_feedback(mechanical),
            blows: ambition_combat::components::BlowResponse::Staggers,
            // Resolved above, beside the collision size, and carried rather
            // than re-derived — see the field's own note.
            posed: geometry.posed,
            render_size: geometry.render,
            death_beat,
        }
    }
    pub fn into_components(self) -> ActorClusterBundle {
        // Project the actor's authored weight onto the combat-owned carrier at
        // spawn (E2 verdict b): the damage paths read `CombatTuning`, never the
        // sim-heart `ActorConfig`.
        let combat_tuning = ambition_combat::CombatTuning {
            weight: self.config.tuning.weight,
            // CM8: an ordinary actor reacts to being hit with the plain hurt
            // profile — no red player-hurt spray. This is the per-body seam for
            // catalog-authored reactions (robot-tagged bodies crunch; ordinary
            // bodies keep the ENEMY/flesh default).
            hurt_feedback: self.hurt_feedback,
            blows: self.blows,
        };
        (
            self.kin,
            self.status,
            self.health,
            self.config,
            self.spawn,
            self.motion,
            self.surface,
            self.attack,
            AncillaryMovementBundle::from_scratch(self.body.0),
            (self.caps, self.death_beat),
            combat_tuning,
            self.identity,
            ambition_combat::RangedRefire::default(),
            self.policy,
        )
    }
}

/// A NEUTRAL fixture body, for engine unit tests that need an actor and do
/// not care which creature it is.
///
/// It states the facts the deleted `combatant` row stated, so the bodies these
/// tests measure did not change shape when the row went: 4 HP, a 155 px/s run
/// paced at 0.6774 idle / 1.0 engaged, and a 1-damage body contact.
#[cfg(any(test, feature = "test-support"))]
pub fn fixture_body_blueprint(
    display_name: &str,
) -> ambition_characters::prepared::CharacterBodyBlueprint<'_> {
    ambition_characters::prepared::CharacterBodyBlueprint {
        character_id: "fixture_body",
        display_name,
        max_health: 4,
        locomotion: ambition_characters::actor::CharacterLocomotion {
            run_speed: 155.0,
            ..Default::default()
        },
        contact_damage: Some(ambition_characters::actor::ContactDamage {
            strength: 0.70,
            amount: 1,
            ..Default::default()
        }),
        dream_seed: None,
        // A fixture body is nobody's twin.
        preserves_mirror_symmetry: false,
        practice_target: false,
        autonomous_profile: Some(ambition_characters::brain::BrainProfile {
            patrol_effort: 0.6774,
            chase_effort: 1.0,
            aggro_radius: 460.0,
            attack_range: 150.0,
            ..Default::default()
        }),
        mount: None,
        held_item: None,
        death_traits: None,
        knockback_weight: None,
        resting_armor: ambition_characters::actor::ArmorPolicy::None,
        abilities: ae::AbilitySet::classic_actor(),
        footwork: Default::default(),
        ranged_vfx: None,
        body: None,
        environmental_profile: Default::default(),
        sheet: None,
        sheet_sizing: None,
        mechanical: false,
    }
}

#[cfg(any(test, feature = "test-support"))]
impl ActorClusterSeed {
    /// Content-free convenience constructor for unit tests: a NEUTRAL body,
    /// built by the ONE production constructor.
    ///
    /// The numbers here are the ones the deleted `combatant` row carried, so a
    /// test that did not care which row it got sees the body it always saw.
    pub fn new(sprite_content: &ambition_sprite_sheet::SpriteContent,
        id: impl Into<String>,
        name: impl Into<String>,
        aabb: ae::Aabb,
        brain: ambition_entity_catalog::placements::CharacterBrain,
        paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    ) -> Self {
        let name: String = name.into();
        Self::new_character_in(&sprite_content,
            &Default::default(),
            id,
            fixture_body_blueprint(&name),
            aabb,
            brain,
            paths,
        )
    }

    /// Content-free peaceful-NPC constructor for unit tests.    /// Content-free peaceful-NPC constructor for unit tests.
    pub fn new_peaceful_npc(sprite_content: &ambition_sprite_sheet::SpriteContent,
        id: impl Into<String>,
        name: impl Into<String>,
        aabb: ae::Aabb,
        interactable: &ambition_interaction::Interactable,
        paths: &[(String, ambition_platformer2d_core::KinematicPath)],
    ) -> Self {
        Self::new_peaceful_npc_in(&sprite_content,
            // A content-free constructor has no providers, so no authored
            // sheets — the empty registry is the honest value, not a stand-in.
            &Default::default(),
            // A content-free constructor registers no characters either.
            None,
            id,
            name,
            aabb,
            interactable,
            paths,
        )
    }
}

#[cfg(test)]
mod tests {
    /// Route progress comes from accepted arrival: a body short of its target
    /// (a wall held it) keeps that target; arriving advances it, and a
    /// ping-pong reverses at each end.
    #[test]
    fn route_progress_advances_only_on_arrival() {
        let mut route = PatrolRoute::new(&ae::KinematicPath {
            points: vec![ae::Vec2::new(520.0, 650.0), ae::Vec2::new(820.0, 650.0)],
            speed: 95.0, mode: ae::KinematicPathMode::PingPong, start_offset_seconds: 0.0, stops: Vec::new(),
        }).unwrap();
        assert_eq!(route.target().x, 520.0, "a new route heads for its first waypoint");
        assert!(route.arrive(ae::Vec2::new(522.0, 600.0)));
        assert_eq!(route.target().x, 820.0);
        assert!(!route.arrive(ae::Vec2::new(700.0, 600.0)), "held short by a wall: not arrived");
        assert_eq!(route.target().x, 820.0, "the target is kept, not skipped");
        assert!(route.arrive(ae::Vec2::new(818.0, 600.0)));
        assert_eq!((route.target().x, route.progress().1), (520.0, false), "it reverses at the far end");
        assert!(route.arrive(ae::Vec2::new(521.0, 600.0)));
        assert_eq!((route.target().x, route.progress().1), (820.0, true), "and again at the near end");
    }

    /// A blueprint the way a prepared character produces one, for the
    /// construction tests.
    #[cfg(test)]
    fn test_blueprint<'a>(
        character_id: &'a str,
        display_name: &'a str,
        max_health: i32,
        locomotion: ambition_characters::actor::CharacterLocomotion,
        profile: ambition_combat::actor_tuning::BrainProfile,
        practice_target: bool,
    ) -> ambition_characters::prepared::CharacterBodyBlueprint<'a> {
        ambition_characters::prepared::CharacterBodyBlueprint {
            character_id,
            display_name,
            max_health,
            locomotion,
            contact_damage: None,
            dream_seed: None,
            preserves_mirror_symmetry: false,
            practice_target,
            autonomous_profile: Some(profile),
            mount: None,
            held_item: None,
            death_traits: None,
            knockback_weight: None,
            resting_armor: ambition_characters::actor::ArmorPolicy::None,
            abilities: ae::AbilitySet::classic_actor(),
            footwork: Default::default(),
            ranged_vfx: None,
            body: None,
            environmental_profile: Default::default(),
            sheet: None,
            sheet_sizing: None,
            mechanical: false,
        }
    }

    /// A CHARACTER-FIRST BODY FIRES ITS OWN PROJECTILE, NOT A ROCK.
    ///
    /// `new_character_in` destructured `ranged_vfx` off the blueprint and never used it, so
    /// `ActorTuning:ranged_visual` — the field `brain_effects` reads when it spawns the shot —
    /// stayed EMPTY for every character-first body.
    ///
    /// `CharacterDefinition::ranged_vfx` had exactly one reader in the
    /// repository and it was a TEST asserting the value is authored. It was:
    /// authored, carried, and dropped one step from use. An "is it authored"
    /// assertion cannot see that.
    #[test]
    fn a_characters_authored_projectile_art_reaches_its_tuning() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let authored = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let seed_for = |vfx: Option<&str>| {
            let mut blueprint = test_blueprint(
                "gunner",
                "Gunner",
                10,
                Default::default(),
                Default::default(),
                false,
            );
            blueprint.ranged_vfx = vfx;
            ActorClusterSeed::new_character_in(&sprite_content,
                &authored,
                "gunner",
                blueprint,
                ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(32.0, 32.0)),
                ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
                &[],
            )
        };

        assert_eq!(
            seed_for(Some("hadouken")).config.tuning.ranged_visual,
            "hadouken",
            "the character's authored projectile art never reached the body, so \
             its shot is drawn as the default rock"
        );
        assert_eq!(
            seed_for(None).config.tuning.ranged_visual,
            "",
            "a character that authors NO projectile art was given one"
        );
    }

    use super::*;

    /// **A SPRITE-AUTHORED BODY IS BUILT FROM THE SHEET, NOT FROM THE CATALOG.**
    ///
    /// `sync_sprite_posed_bodies` sizes a `BodySource::SpriteAuthored` body every
    /// tick from `posed_body_geometry`. Construction asked the catalog join
    /// instead, which answers from the catalog's standing height — so the body
    /// was BUILT at one scale and RESIZED to another on its first pose tick, and
    /// presentation binding inside that window latched the wrong quad with
    /// nothing left to invalidate it.
    ///
    /// The fix is not to make the binder recover. It is that there is only one
    /// resolution of one authored scale, so the two answers cannot differ — this
    /// asserts they are the SAME CALL's answer, not that they are merely close.
    /// A body is sized from the sheet its prepared character wears.
    ///
    /// Construction asked the catalog for the sheet and the sizing, by
    /// character id. Preparation now folds both into the prepared character, so
    /// construction must not need the catalog. The catalog here is EMPTY: a
    /// constructor that still asks it finds nothing and builds the placement box.
    #[test]
    fn a_body_is_sized_from_the_sheet_its_prepared_character_wears() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        const SHEET: &str = "robot";
        let authored = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let sizing = ambition_characters::prepared::SheetSizing {
            tuning: None,
            standing_height: Some(48.0),
        };
        let ldtk = ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(108.0, 20.0));
        let mut blueprint = test_blueprint(
            "sheet_worn",
            "Sheet Worn",
            10,
            Default::default(),
            Default::default(),
            false,
        );
        blueprint.sheet = Some(SHEET);
        blueprint.sheet_sizing = Some(sizing);
        let seed = ActorClusterSeed::new_character_in(&sprite_content,
            &authored,
            "sheet_worn",
            blueprint,
            ldtk,
            ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
            &[],
        );

        let from_the_sheet = ambition_sprite_sheet::character::catalog_join::sprite_body_collision_for_sheet(&sprite_content,
            &authored,
            SHEET,
            &sizing,
            ldtk.half_size() * 2.0,
        )
        .expect("the baked `robot` sheet publishes a body");
        assert_ne!(
            from_the_sheet.collision,
            ldtk.half_size() * 2.0,
            "the sheet answers the placement box, so this fixture cannot tell them apart"
        );
        assert_eq!(
            (seed.kin.size(), seed.render_size),
            (from_the_sheet.collision, Some(from_the_sheet.render_size)),
            "the body was not built from the sheet its prepared character wears"
        );
    }

    /// An explicit body is the box its author wrote on the NPC road too, also
    /// with a sheet and a standing height that would size it otherwise
    /// (CHARACTER-FORM slice 1b): the sheet draws it fitted to that box.
    #[test]
    fn an_explicit_body_is_built_at_its_box_not_its_sheets() {
        let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        const SHEET: &str = "robot";
        let authored = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let sizing = ambition_characters::prepared::SheetSizing { tuning: None, standing_height: Some(48.0) };
        let ldtk = ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(108.0, 20.0));
        let explicit = ambition_characters::actor::definition::BodySource::Explicit { half_extents: (13.0, 29.0) };
        let mut blueprint = test_blueprint("explicit_worn", "Explicit Worn", 10, Default::default(), Default::default(), false);
        blueprint.sheet = Some(SHEET);
        blueprint.sheet_sizing = Some(sizing);
        blueprint.body = Some(&explicit);
        let seed = ActorClusterSeed::new_character_in(&sprite_content,
            &authored,
            "explicit_worn",
            blueprint,
            ldtk,
            ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
            &[],
        );
        let box_ = ae::Vec2::new(26.0, 58.0);
        let from_the_sheet = ambition_sprite_sheet::character::catalog_join::sprite_body_collision_for_sheet(&sprite_content,
            &authored, SHEET, &sizing, ldtk.half_size() * 2.0,
        )
        .expect("the baked `robot` sheet publishes a body");
        assert_ne!(from_the_sheet.collision, box_, "premise: the sheet would size the body otherwise");
        assert_eq!(seed.kin.size(), box_, "the body was not built at its explicit box");
        assert_eq!(
            seed.render_size,
            ambition_sprite_sheet::character::sheets::fitted_render_size(&sprite_content, SHEET, box_),
            "its sheet does not draw it fitted to its box"
        );
    }

    #[test]
    fn a_sprite_authored_body_is_constructed_from_its_sheet() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        const SHEET: &str = "robot";
        const WORLD_PER_PIXEL: f32 = 0.5;

        let authored = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        // Deliberately NOT the sheet's answer, so a constructor that ignores the
        // body source cannot pass by coincidence.
        let ldtk = ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(108.0, 48.0));

        let seed_for = |body: Option<&ambition_characters::actor::definition::BodySource>| {
            let mut blueprint = test_blueprint(
                "sheet_body",
                "Sheet Body",
                10,
                Default::default(),
                Default::default(),
                false,
            );
            blueprint.body = body;
            blueprint.sheet = Some(SHEET);
            ActorClusterSeed::new_character_in(&sprite_content,
                &authored,
                "sheet_body",
                blueprint,
                ldtk,
                ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
                &[],
            )
        };

        let from_the_sheet = ambition_sprite_sheet::character::sheets::posed_body_geometry(&sprite_content,
            SHEET,
            ambition_sprite_sheet::character::CharacterAnim::Idle,
            WORLD_PER_PIXEL,
        )
        .expect("the baked `robot` sheet resolves a posed body");

        // ANTI-VACUITY: the sheet's answer must differ from the box the
        // placement carries, or "construction used the sheet" is unfalsifiable.
        let placement_size = ldtk.half_size() * 2.0;
        assert!(
            from_the_sheet.collision.distance(placement_size) > 1.0,
            "the sheet resolves {:?}, which is the placement box {placement_size:?} —              this fixture cannot tell the two authorities apart",
            from_the_sheet.collision
        );

        let source = ambition_characters::actor::definition::BodySource::SpriteAuthored {
            world_per_pixel: WORLD_PER_PIXEL,
        };
        let built = seed_for(Some(&source)).kin.size();
        assert_eq!(
            built, from_the_sheet.collision,
            "a `SpriteAuthored` body was constructed at {built:?} while the pose              pass sizes it at {:?} — two derivations of one authored scale, and              the body is resized out from under whatever already bound it",
            from_the_sheet.collision
        );

        // ALL THREE FACTS, NOT ONLY THE BOX. The render quad and the quad
        // offset are the other two thirds of the same resolution, and the
        // spawn sites seed the body's `ActorRenderSize` / `ActorSpriteOffset`
        // from them (`render_size`, `posed`). Asserting only the collision
        // size would leave the catalog join answering for the other two — the
        // exact split this slice exists to close, one component over.
        assert_eq!(
            seed_for(Some(&source)).posed,
            Some(from_the_sheet),
            "the seed did not carry the resolved presentation geometry, so the \
             spawn site has nothing to seed the quad and offset from and falls \
             back to the catalog join"
        );
        assert_eq!(
            seed_for(Some(&source)).render_size,
            Some(from_the_sheet.render),
            "the seed carried a quad other than the one the resolution that \
             sized its collider answered"
        );

        // THE CONTROL: a character that authors NO body source still gets the
        // placement's box, so the arm above is about the source being consumed
        // rather than about the sheet being consulted unconditionally.
        let unsourced_seed = seed_for(None);
        assert_eq!(
            unsourced_seed.posed, None,
            "a body that authors no source carries a resolved sheet geometry"
        );
        let unsourced = unsourced_seed.kin.size();
        assert_eq!(
            unsourced, placement_size,
            "a body that authors no source was sized from a sheet it never named"
        );
    }

    /// A mechanical body is one whose CATALOG ROW says so — the engine knows
    /// the tag vocabulary, never a character id. An unknown/absent row is
    /// flesh, so a content-free spawn keeps the ordinary enemy reaction.
    #[test]
    fn a_mechanical_tag_is_what_selects_the_machine_hurt_profile() {
        const CATALOG: &str = r#"(
            brain_presets: { "idle": StandStill },
            action_set_presets: { "peaceful": (move_style: Walk) },
            characters: {
                "tin_man": (
                    display_name: "Tin Man",
                    manifest: "tin_spritesheet.ron", tier: MainHall,
                    body_kind: Standard, composition: None,
                    default_brain: "idle", default_action_set: "peaceful",
                    tags: ["enemy", "automaton"],
                    barks: (),
                ),
                "ogre": (
                    display_name: "Ogre",
                    manifest: "ogre_spritesheet.ron", tier: MainHall,
                    body_kind: Standard, composition: None,
                    default_brain: "idle", default_action_set: "peaceful",
                    tags: ["enemy"],
                    barks: (),
                ),
            },
        )"#;
        let catalog = ambition_characters::actor::character_catalog::CharacterCatalog::from_data(
            ambition_characters::actor::character_catalog::parse_catalog(CATALOG),
        );
        // The tag is read once, by preparation; the body is built from the
        // prepared character and never asks the catalog.
        let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        for (id, expected) in [
            ("tin_man", ambition_vfx::HurtFeedback::ROBOT),
            ("ogre", ambition_vfx::HurtFeedback::ENEMY),
        ] {
            let character = ambition_characters::prepared::prepare_and_finalize_against_for_test(
                ambition_characters::actor::definition::CharacterDefinition::new(id, id, "test")
                    .with_locomotion(Default::default()),
                &ambition_characters::prepared::CharacterBindings::default(),
                Some(&catalog),
            )
            .prepared;
            let seed = ActorClusterSeed::new_character_in(&sprite_content,
                &Default::default(),
                id,
                character.body_blueprint().expect("the fixture states its locomotion"),
                ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(32.0, 32.0)),
                ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
                &[],
            );
            assert_eq!(seed.hurt_feedback, expected, "{id}");
        }
    }

    /// Character-first construction must preserve profile-authored patrol/chase
    /// pacing and hostility. The fixture uses deliberately distinct values so a
    /// constructor that substitutes defaults cannot pass by coincidence.
    #[test]
    fn a_character_first_body_paces_and_targets_by_its_profile() {
        let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let authored = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let locomotion = ambition_characters::actor::CharacterLocomotion {
            run_speed: 200.0,
            ..Default::default()
        };
        let profile = ambition_combat::actor_tuning::BrainProfile {
            patrol_effort: 0.25,
            chase_effort: 0.75,
            ..Default::default()
        };
        let seed = ActorClusterSeed::new_character_in(&sprite_content,
            &authored,
            "gnu",
            test_blueprint("giant_gnu", "Giant GNU", 42, locomotion, profile, false),
            ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(40.0, 40.0)),
            ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
            &[],
        );
        assert_eq!(
            seed.config.tuning.max_run_speed, 200.0,
            "the BODY's capability"
        );
        let top = seed.config.tuning.max_run_speed;
        assert_eq!(seed.policy.0.patrol_speed(top), 50.0, "0.25 of it, not half");
        assert_eq!(seed.policy.0.chase_speed(top), 150.0, "0.75 of it, not all");
        assert!(
            seed.config.tuning.is_hostile,
            "construction has no relationship to state, so it states the ordinary \
             one; the mount's PLACEMENT is what says `Peaceful`, and a policy \
             that answered this instead is the thing §6 deleted"
        );

        // An authored ZERO is a speed. A stationary mount that says so must
        // not be handed the stage's sprinter default.
        let still = ActorClusterSeed::new_character_in(&sprite_content,
            &authored,
            "gnu",
            test_blueprint(
                "giant_gnu",
                "Giant GNU",
                42,
                ambition_characters::actor::CharacterLocomotion::default(),
                profile,
                false,
            ),
            ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(40.0, 40.0)),
            ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
            &[],
        );
        assert_eq!(
            still.config.tuning.max_run_speed, 0.0,
            "a body that authored 0.0 was given the stage default instead"
        );
        assert!(
            !still.combat.training_dummy,
            "an ordinary body is not a practice target"
        );

        let dummy = ActorClusterSeed::new_character_in(&sprite_content,
            &authored,
            "dummy",
            test_blueprint(
                "sandbag",
                "Sandbag",
                6,
                ambition_characters::actor::CharacterLocomotion::default(),
                profile,
                true,
            ),
            ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(40.0, 40.0)),
            ambition_entity_catalog::placements::CharacterBrain::Custom("idle".to_string()),
            &[],
        );
        assert!(
            dummy.combat.training_dummy,
            "a character that authors itself a training dummy did not reach the body"
        );
    }

    /// A CHARACTER-FIRST BODY STILL WALKS ITS PLACEMENT'S PATROL PATH.
    ///
    /// this constructor wrote `ActorMotionPath(None)` unconditionally while
    /// the archetype road resolved `Patrol { path_id }` into a `PathMotion`, so
    /// the first patrolling creature to migrate would have stopped patrolling —
    /// and a body standing still looks exactly like a body whose path was
    /// authored badly, so there would have been nothing to read. No migrated
    /// placement uses `Patrol` today, which is precisely why it was invisible.
    ///
    /// the practice-target control is the archetype road's rule kept: a dummy
    /// on a patrol path is a dummy that walks away from whoever is practising.
    #[test]
    fn a_character_first_body_walks_the_patrol_path_its_placement_names() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let authored = ambition_sprite_sheet::character::sheets::AuthoredSheets::default();
        let paths = vec![(
            "lab_patrol_line".to_string(),
            ambition_platformer2d_core::KinematicPath::line(
                ae::Vec2::new(0.0, 0.0),
                ae::Vec2::new(120.0, 0.0),
                60.0,
            ),
        )];
        let seed = |practice_target: bool| {
            ActorClusterSeed::new_character_in(&sprite_content,
                &authored,
                "slug",
                test_blueprint(
                    "npc_puppy_slug",
                    "Puppy Slug",
                    2,
                    ambition_characters::actor::CharacterLocomotion::default(),
                    ambition_combat::actor_tuning::BrainProfile::default(),
                    practice_target,
                ),
                ae::aabb_from_min_size(ae::Vec2::ZERO, ae::Vec2::new(32.0, 48.0)),
                ambition_entity_catalog::placements::CharacterBrain::Patrol {
                    path_id: Some("lab_patrol_line".to_string()),
                },
                &paths,
            )
        };
        assert!(
            seed(false).motion.0.is_some(),
            "the placement named a path and the body did not take it"
        );
        assert!(
            seed(true).motion.0.is_none(),
            "a practice target must not walk away from the player practising on it"
        );
    }

    #[test]
    fn sprite_sized_spawn_preserves_authored_feet() {
        let authored = ae::aabb_from_min_size(ae::Vec2::new(10.0, 20.0), ae::Vec2::new(42.0, 70.0));
        let collision_size = ae::Vec2::new(44.0, 73.0);

        let center = actor_spawn_center_for_collision(authored, collision_size);

        assert_eq!(center.x, authored.center().x);
        assert_eq!(center.y + collision_size.y * 0.5, authored.bottom());
        assert_ne!(
            center.y,
            authored.center().y,
            "different collision height should move the center to keep feet planted"
        );
    }

    #[test]
    fn ldtk_sized_spawn_keeps_authored_center() {
        let authored = ae::aabb_from_min_size(ae::Vec2::new(10.0, 20.0), ae::Vec2::new(42.0, 70.0));
        let collision_size = authored.half_size() * 2.0;

        let center = actor_spawn_center_for_collision(authored, collision_size);

        assert_eq!(center, authored.center());
    }
    // that rule has no code left to govern. Every registered character can build its own body
    // and every shipped placement names one, so a body is built from a character or from an
    // archetype and never from one patched over the other.

    /// **A BODY CONSTRUCTOR MAY NOT WIDEN WHAT A CHARACTER AUTHORED.**
    ///
    /// `from_kit` resolved a body as `locomotion_abilities().union(kit)` with
    /// `attack` then forced true. A union cannot express a refusal, so every
    /// authored `false` on a floor bit was unreachable: `npc_puppy_slug` authors
    /// `{ move_horizontal: true, ..AbilitySet::NONE }` and got a jump, a double
    /// jump and an attack; the perfect cellular automaton's own comment says
    /// *"It has no double jump, no fast fall, no dodge and no ledge grab"* while
    /// its body had one.
    ///
    /// ⚠ THE EDIT THAT MAKES THIS FALSE is reintroducing a union or a forced
    /// field in [`ActorBody::from_abilities`]; it fails naming the bit that came
    /// back.
    #[test]
    fn an_authored_body_is_not_widened_by_the_constructor() {
        // The slug's own authored set, verbatim: it walks and does nothing else.
        let slug = ae::AbilitySet {
            move_horizontal: true,
            ..ae::AbilitySet::NONE
        };
        let built = ActorBody::from_abilities(slug, false, ae::Vec2::new(16.0, 16.0))
            .0
            .abilities
            .abilities;

        assert!(
            built.move_horizontal,
            "fixture: the authored ability must SURVIVE, or this arm cannot tell \
             a constructor that widens from one that discards"
        );
        assert!(
            !built.jump && !built.double_jump && !built.attack,
            "the constructor conferred a capability this character declined \
             (jump={}, double_jump={}, attack={}) — an authored body cannot be \
             widened, or authoring a narrow creature is impossible",
            built.jump,
            built.double_jump,
            built.attack,
        );
    }

    /// **AN NPC NOBODY AUTHORED IS GIVEN NO CAPABILITY.** The peaceful road's
    /// fallthrough (a placement naming no character) used to take the ruleset's
    /// actor default, so an anonymous body could jump, double-jump and attack.
    ///
    /// ⚠ THE EDIT THAT MAKES THIS FALSE is handing that fallthrough any default.
    #[test]
    fn an_anonymous_npc_is_built_with_no_abilities() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let aabb = ae::Aabb::new(ae::Vec2::new(0.0, 0.0), ae::Vec2::new(8.0, 12.0));
        let interactable = ambition_interaction::Interactable::new(
            "anonymous".to_string(),
            "Talk".to_string(),
            aabb,
            ambition_interaction::InteractionKind::Npc {
                character_id: None,
                dialogue_id: None,
                patrol_radius: 0.0,
                patrol_path_id: None,
                brain_override: None,
            },
        );
        let seed =
            ActorClusterSeed::new_peaceful_npc(&sprite_content, "anonymous", "Anonymous", aabb, &interactable, &[]);
        let built = seed.body.0.abilities.abilities;
        assert_eq!(
            built,
            ae::AbilitySet::NONE,
            "an NPC no author described was given capabilities (jump={}, \
             double_jump={}, attack={}): the fallthrough invented a body",
            built.jump,
            built.double_jump,
            built.attack,
        );
    }
}

#[cfg(test)]
mod npc_flight_tests;
#[cfg(test)]
mod npc_vitals_tests;


mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct BodySeedDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for BodySeedDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}
