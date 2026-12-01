//! Unified body kinematics for every controllable platformer body.
//!
//! Systems that hold multiple mutable [`ambition_platformer2d_core::BodyKinematics`] queries must prove
//! them disjoint with marker filters (`With<PlayerEntity>`, `With<ActorConfig>`,
//! `With<BossConfig>`, plus `Without<...>` guards where needed). Do that with
//! filters, never by re-splitting the component.

use bevy::prelude::*;
use ambition_platformer2d_core::AabbExt;

/// Marks the single body whose position drives the room's live gravity
/// resolution (the active player). The runtime's `resolve_active_gravity`
/// queries `(&BodyKinematics, With<PrimaryBody>)` so it stays content-free; the
/// host (`ambition_platformer2d_actor`) adds this marker to its primary player entity.
///
/// Distinct from [`crate::markers::PrimaryPlayer`]: `PrimaryBody` is the
/// gravity-relevant body, `PrimaryPlayer` is the presentation/HUD-followed
/// player. The spawn bundle attaches both to the same entity today, but gravity
/// filters only on `PrimaryBody` so it never depends on the player-specific
/// marker.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PrimaryBody;

/// A body that stone does not hold: its own movement meets no solid block or
/// surface chain of its room, only the room's edges. A spirit in a chase
/// (`ambition.boss.intangible`). Other bodies still meet it as they meet any
/// body; this says only what the room's solids are to it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassesSolids;

/// A body knocked clean out of the scene (`actor.launch`): it flies, spins
/// and passes the room's solids, and leaves the world in a knockout blast
/// when its flight ends or it is out of its room. The renderer spins it by
/// `spin` turns a second.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Launched {
    /// Seconds of flight left.
    pub left: f32,
    /// Seconds flown.
    pub flown: f32,
    /// Turns a second; the sign is the way it spins.
    pub spin: f32,
}

impl Launched {
    /// One number for the rollback probe.
    pub fn probe(&self) -> u64 {
        let mut bytes = Vec::new();
        for value in [self.left, self.flown, self.spin] {
            bytes.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        ambition_platformer2d_core::snapshot::checksum_bytes(&bytes)
    }
}

/// Emitted the frame a mount dies and its rider dismounts (the
/// `(dead-mount, still-mounted)` dissolution the mount coupling enforces).
/// Carries both entities so a consumer can react to either side.
///
/// This is a body FACT crossing out of the mount coupling — deliberately NOT
/// routed through the `EncounterGate` script bus (that channel is
/// script-vocabulary). The boss-encounter bridge subscribes to turn it into a
/// `mount_died` external phase trigger — the boss whose mount died fights on
/// foot in an authored mini-phase (ADR 0020; Q19). Any other system may
/// subscribe to the same message later without touching this one.
///
/// it lives HERE, below the domains, because two of them share it. The
/// writer is the mount coupling in the actor monolith and the reader is
/// `ambition_boss_encounter`; a message owned by one of the two would make the
/// other depend on it for a type carrying nothing but a pair of entities. Same
/// shape, and the same reason, as `FeatureInteractionSet` being put here so a
/// carved module could still name the ordering it participates in.
#[derive(Message, Clone, Copy, Debug)]
pub struct MountDied {
    pub mount: Entity,
    pub rider: Entity,
}

/// HOW HEAVY THIS BODY IS, and `1.0` is the reference.
///
/// ⭐⭐ IT LIVES HERE FOR THE REASON `MountDied` DOES, one type up: two domains
/// share it. The WRITER is the character runtime's physical baseline — mass
/// arrives with a character's authored vitals — and the READER is the mount
/// coupling's mass-weighted centre of gravity. A physics fact owned by one
/// mechanic makes every other consumer depend on that mechanic to say how heavy
/// something is.
///
/// ⛔ IT USED TO LIVE IN `body::mount`, and 27 references outside that
/// module spelled it `crate::body::Mass` — a generic fact wearing one
/// mechanic's address. ⇒ imported, never re-exported, exactly as `MountDied`'s
/// own note demands: a `pub use` would let callers keep the old spelling and
/// hide whose type it is.
#[derive(Component, Clone, Copy, Debug)]
pub struct Mass(pub f32);

impl Default for Mass {
    /// The reference body. ⛔ NOT zero — mass is a divisor in the mount pair's
    /// centre of gravity, and a default that made a body weightless would move
    /// that centre onto whichever body forgot to author one.
    fn default() -> Self {
        Self(1.0)
    }
}

/// EVERY SOLID BODY'S CONTACT BOX, SAMPLED ONCE BEFORE ANY OF THEM MOVES.
///
/// the snapshot is the fairness argument, not an optimisation. Two
/// bodies resolved in sequence against each other's LIVE poses would each see
/// the other somewhere different — the first at its entry pose, the second at
/// the first's already-integrated one — so whichever the query yielded first
/// would win the contest. Under rollback that is a desync; on a couch it is one
/// player being harder to push than the other for no reason anybody authored.
///
/// grounded bodies only, first slice. An airborne fighter passing over
/// another one is not in its way, and STANDING on a body is `footstool`, which
/// already exists and means something else.
///
/// Each box carries its live room (`crate::lifecycle::LiveRooms`), and a
/// body meets only the boxes of its own room (OW1 cut 4). Two live rooms
/// author their positions in one local frame, so a body in one room would
/// otherwise stall against a body at the same position in another.
#[derive(Resource, Default, Clone, Debug)]
pub struct BodyContactSnapshot {
    bodies: Vec<(
        Entity,
        Option<crate::lifecycle::LiveRoomInstance>,
        ambition_platformer2d_core::movement::BodyContactBlocker,
        f32,
    )>,
    /// What only one body meets: a body at the far end of the pair it is in,
    /// mapped back to where that body's own box is (`push_seen_by`).
    seen_by: Vec<(Entity, ambition_platformer2d_core::movement::BodyContactBlocker)>,
}

impl BodyContactSnapshot {
    pub fn clear(&mut self) {
        self.bodies.clear();
        self.seen_by.clear();
    }

    /// the VELOCITY is not decoration. It is what lets two bodies closing
    /// on one gap divide it instead of each spending all of it; see
    /// `constrain_motion`. Sampled from the same pre-integration pass as the
    /// pose, because a split derived from two different instants is the
    /// order-dependence this snapshot exists to remove.
    pub fn push(
        &mut self,
        body: Entity,
        room: Option<crate::lifecycle::LiveRoomInstance>,
        contact_box: ambition_platformer2d_core::Aabb,
        velocity: ambition_platformer2d_core::Vec2,
        resistance: f32,
    ) {
        self.bodies.push((
            body,
            room,
            ambition_platformer2d_core::movement::BodyContactBlocker::new(contact_box, velocity),
            resistance,
        ));
    }

    /// One more part of a body already pushed ([`Self::push`]): a part of it
    /// a portal pair carries elsewhere. Others meet it there; the body's own
    /// field is from its first entry.
    pub fn push_part(
        &mut self,
        body: Entity,
        room: Option<crate::lifecycle::LiveRoomInstance>,
        part: ambition_platformer2d_core::Aabb,
        velocity: ambition_platformer2d_core::Vec2,
    ) {
        let resistance = self.bodies.iter().find(|(b, ..)| *b == body).map_or(0.0, |(.., r)| *r);
        self.bodies.push((
            body,
            room,
            ambition_platformer2d_core::movement::BodyContactBlocker::new(part, velocity),
            resistance,
        ));
    }

    /// A blocker only `body` meets: another body at the far end of the pair
    /// `body` is in, mapped back into `body`'s chart, as the walls there are
    /// (`docs/planning/engine/portals-a-body-in-two-places.md`).
    pub fn push_seen_by(
        &mut self,
        body: Entity,
        part: ambition_platformer2d_core::Aabb,
        velocity: ambition_platformer2d_core::Vec2,
    ) {
        self.seen_by.push((body, ambition_platformer2d_core::movement::BodyContactBlocker::new(part, velocity)));
    }

    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    pub fn len(&self) -> usize {
        self.bodies.len()
    }

    /// Get the bodies with contact boxes. A body can have more than one box.
    pub fn subjects(&self) -> impl Iterator<Item = Entity> + '_ {
        self.bodies.iter().map(|(body, ..)| *body)
    }

    /// Whether this pair touched at entry, before either body moved away.
    pub fn touching_pair(&self, first: Entity, second: Entity) -> bool {
        if first == second { return false; }
        let Some((_, room, first, _)) = self.bodies.iter().find(|(entity, ..)| *entity == first) else { return false; };
        let Some((_, other_room, second, _)) = self.bodies.iter().find(|(entity, ..)| *entity == second) else { return false; };
        if room != other_room { return false; }
        first.aabb.strict_intersects(second.aabb)
            || [ambition_platformer2d_core::Vec2::X, ambition_platformer2d_core::Vec2::NEG_X,
                ambition_platformer2d_core::Vec2::Y, ambition_platformer2d_core::Vec2::NEG_Y].into_iter()
                .any(|direction| ambition_platformer2d_core::movement::touches_body_side(first.aabb, second.aabb, direction))
    }

    /// Whether another body touches the side this body faces.
    pub fn blocks_side(&self, body: Entity, direction: ambition_platformer2d_core::Vec2) -> bool {
        let Some((_, room, own, resistance)) = self.bodies.iter().find(|(entity, ..)| *entity == body) else { return false; };
        if *resistance <= 0.0 { return false; }
        self.bodies.iter()
            .filter(|(other, other_room, ..)| *other != body && other_room == room)
            .map(|(_, _, blocker, _)| blocker)
            .chain(self.seen_by.iter().filter(|(seer, _)| *seer == body).map(|(_, blocker)| blocker))
            .any(|blocker| ambition_platformer2d_core::movement::touches_body_side(own.aabb, blocker.aabb, direction))
    }

    /// THIS BODY'S CONTACT FIELD: the boxes of every OTHER solid body in its
    /// live room, and this body's own resistance to them.
    ///
    /// a body that is not in the snapshot gets an INERT field, which is
    /// the whole opt-in expressed once. It is not in the snapshot because it
    /// carries no [`ambition_platformer2d_core::movement::BodyContact`], or because it is airborne — and neither of
    /// those needs a second question at the call site.
    ///
    /// a caller-owned scratch buffer, not a returned `Vec`. This runs per
    /// body per tick inside the integrator; allocating there would be a
    /// per-frame allocation for a capability most bodies do not have.
    pub fn field_for<'s>(
        &self,
        body: Entity,
        out: &'s mut Vec<ambition_platformer2d_core::movement::BodyContactBlocker>,
    ) -> ambition_platformer2d_core::movement::BodyContactField<'s> {
        out.clear();
        let Some((room, own, resistance)) = self
            .bodies
            .iter()
            .find(|(entity, ..)| *entity == body)
            .map(|(_, room, blocker, resistance)| (*room, *blocker, *resistance))
        else {
            return ambition_platformer2d_core::movement::BodyContactField::NONE;
        };
        out.extend(
            self.bodies
                .iter()
                .filter(|(other, other_room, ..)| *other != body && *other_room == room)
                .map(|(_, _, blocker, _)| *blocker),
        );
        out.extend(self.seen_by.iter().filter(|(seer, _)| *seer == body).map(|(_, blocker)| *blocker));
        // this body's own snapshot velocity travels with the field, so
        // both halves of a contacting pair divide one gap by the same two
        // numbers. See `constrain_motion`.
        ambition_platformer2d_core::movement::BodyContactField::moving(
            out,
            resistance,
            own.entry_velocity,
        )
    }
}

/// The body a RESET hands back: where it started, how big it was, and whether
/// gravity applies to it.
///
/// ⭐⭐ THE LIVE COMPONENTS ARE NOT THIS FACT, and that is the whole reason it
/// exists as its own name. `BodyBaseSize` follows the FORM, `BodyFlightState::
/// fly_enabled` is toggled at runtime, and `ActorSurfaceState::gravity_scale` is
/// the value a mount ZEROES while it carries a rider. A respawn or a dismount
/// asking any of them "what body should this be?" gets the answer for the body it
/// currently is.
///
/// ⛔ THIS SAID "STANCE" UNTIL 2026-09-05, AND THAT WAS THE ONE WRONG WORD IT
/// COULD HAVE PICKED. `BodyBaseSize` is the authored STANDING size — *"the
/// baseline the morph / crouch / slide stances read from"*
/// (`crates/ambition_platformer2d_core/src/body_clusters.rs:222`), written only
/// by the identity authority
/// (`crates/ambition_character_sprites/src/posed_body.rs:120`). A crouch moves
/// `BodyKinematics::size` and leaves it alone. The ARGUMENT here is unchanged
/// and still right — it follows the FORM, so Mary-O GROWING moves it and a
/// respawn must not ask it — but "stance" is precisely what it does not follow.
/// ⚠ `awaiting-maintainer-decision.md` #58 turns on that exact distinction: a
/// reader checking whether `body.fits` could read this component would have been
/// talked out of the option that works.
///
/// ⛔ IT USED TO BE `ActorConfig::spawn`, two of its three fields, inside the
/// actor monolith — so a mount dissolving a dead shark had to name the monolith's
/// authored-actor definition in order to hand the rider its own body back.
///
/// It records no gravity scale. `ActorSurfaceState::gravity_scale` stays as
/// authored for the whole life of a body: a hold (a saddle) makes the frame
/// resolve no pull instead of writing the scale, so nothing needs a copy to
/// restore.
///
/// Imported, never re-exported — the same rule [`Mass`] and [`MountDied`] state.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct SpawnBaseline {
    /// World position a respawn returns the body to.
    pub pos: ambition_platformer2d_core::Vec2,
    /// Authored collision size. A body that grew, crouched or rode a mount comes
    /// back to this one.
    pub size: ambition_platformer2d_core::Vec2,
}

use ambition_platformer2d_core::body_clusters::*;

/// ⭐ IT LIVES HERE BECAUSE ITS TWENTY FIELDS DO. Nineteen are
/// `ambition_platformer2d_core`'s body clusters and one is this crate's
/// `ResolvedMotionFrame`, so `shared_tangle` is the lowest crate that can name
/// them all. It sat in the actor monolith's `actor` module, which
/// `actor-monolith-decomposition.md` measured as *"138 lines that OWN
/// `AncillaryMovementBundle` (110 of them)"* and concluded therefore had to stay
/// — the conclusion followed from the bundle, and the bundle did not have to.
/// Moved 2026-08-28 (D33).
/// Ancillary movement components spawned on every body. [`ambition_platformer2d_core::BodyKinematics`] is
/// separate so rendering, gravity, and targeting can read kinematics without
/// borrowing the full movement aggregate. Player and non-player construction use
/// this same bundle and the same `BodyClusterQueryData` path.
#[derive(bevy::prelude::Bundle)]
pub struct AncillaryMovementBundle {
    pub abilities: BodyAbilities,
    /// The body's intrinsic capability set, captured at spawn from the same
    /// `AbilitySet` the effective [`BodyAbilities`] starts at. Held constant so a
    /// session mask (the F3 dev editable) can gate verbs off `abilities` without
    /// erasing what the character was authored to do. Carried by EVERY body
    /// (player + actors) so it is an inseparable companion of `BodyAbilities`,
    /// never a component a spawn path can forget.
    pub ability_base: ambition_platformer2d_core::AbilityBase,
    /// §3.1 motion record — spawned default (zero-length at origin) and
    /// overwritten by the body's first simulation step.
    pub sweep: ambition_platformer2d_core::SweepSample,
    pub base_size: BodyBaseSize,
    pub ground: BodyGroundState,
    pub wall: BodyWallState,
    pub jump: BodyJumpState,
    pub dash: BodyDashState,
    pub flight: BodyFlightState,
    pub blink: BodyBlinkState,
    pub ledge: BodyLedgeState,
    pub dodge: BodyDodgeState,
    pub shield: BodyShieldState,
    pub body_mode: BodyModeState,
    pub env_contact: BodyEnvironmentContact,
    pub action_buffer: BodyActionBuffer,
    pub restart: BodyRestartLatch,
    /// Live numeric effects the scratch body was built with (usually none).
    pub effects: ambition_platformer2d_core::BodyEffects,
    /// Diagnostics only; not a cluster member and not rollback state.
    pub life_stats: BodyLifeStats,
    /// The per-tick environment-resolved frame artifact (ADR 0024): spawned at
    /// its default and published by the frame resolution phase each sim tick.
    pub frame: crate::frame_env::ResolvedMotionFrame,
    /// The published semantic movement facts (ADR 0024): rewritten from the
    /// body's policy after every movement step; THE read surface for
    /// animation/combat/affordances/HUD instead of policy internals.
    pub motion_facts: ambition_platformer2d_core::BodyMotionFacts,
}

impl AncillaryMovementBundle {
    /// Split the ancillary clusters out of a [`BodyClusterScratch`],
    /// dropping its vestigial `kinematics` field (the body's authoritative
    /// [`ambition_platformer2d_core::BodyKinematics`] is spawned separately).
    pub fn from_scratch(scratch: ambition_platformer2d_core::BodyClusterScratch) -> Self {
        let (bundle, resources) = Self::split_scratch(scratch);
        assert!(
            resources.is_none(),
            "this scratch body declared resources, and a bundle cannot carry an \
             optional component — spawn through `split_scratch` and insert the bank"
        );
        bundle
    }

    /// [`Self::from_scratch`], handing back the body's resource bank — which a
    /// bundle cannot hold, because only a body that DECLARED resources has one.
    pub fn split_scratch(
        scratch: ambition_platformer2d_core::BodyClusterScratch,
    ) -> (Self, Option<ambition_platformer2d_core::resources::ActorResources>) {
        let ambition_platformer2d_core::BodyClusterScratch {
            abilities,
            kinematics: _,
            // The movement policy is its own component in ECS; callers spawn it
            // separately (ADR 0024).
            model: _,
            base_size,
            mut ground,
            wall,
            jump,
            dash,
            flight,
            blink,
            ledge,
            dodge,
            shield,
            body_mode,
            env_contact,
            resources,
            effects,
            action_buffer,
            restart,
        } = scratch;
        // A scratch body is an explicit state fixture, but an ECS spawn has no
        // prior world-contact sample. The movement kernel will establish the
        // gravity-relative baseline at the authored pose before its first
        // control/integration step.
        ground.invalidate();
        let bundle = Self {
            ability_base: ambition_platformer2d_core::AbilityBase::new(abilities.abilities),
            abilities,
            sweep: Default::default(),
            base_size,
            ground,
            wall,
            jump,
            dash,
            flight,
            blink,
            ledge,
            dodge,
            shield,
            body_mode,
            env_contact,
            action_buffer,
            restart,
            effects,
            life_stats: Default::default(),
            frame: Default::default(),
            motion_facts: Default::default(),
        };
        (bundle, resources)
    }
}

#[cfg(test)]
mod body_contact_room_tests {
    use super::*;
    use crate::lifecycle::LiveRoomInstance;
    use ambition_platformer2d_core::{Aabb, Vec2};

    fn blockers(first: Option<LiveRoomInstance>, second: Option<LiveRoomInstance>) -> usize {
        let mut snapshot = BodyContactSnapshot::default();
        let mut world = World::new();
        let (a, b) = (world.spawn_empty().id(), world.spawn_empty().id());
        let pose = Aabb::new(Vec2::new(100.0, 100.0), Vec2::new(8.0, 16.0));
        snapshot.push(a, first, pose, Vec2::ZERO, 0.85);
        snapshot.push(b, second, pose, Vec2::ZERO, 0.85);
        let mut scratch = Vec::new();
        let _ = snapshot.field_for(a, &mut scratch);
        scratch.len()
    }

    /// A body half through a portal pair blocks others where its far part is
    /// too (`push_part`), and its own field is its whole box's: it does not
    /// meet its own far part.
    #[test]
    fn a_body_in_a_pair_blocks_others_at_its_far_part_and_not_itself() {
        let mut snapshot = BodyContactSnapshot::default();
        let mut world = World::new();
        let (a, b) = (world.spawn_empty().id(), world.spawn_empty().id());
        snapshot.push(a, None, Aabb::new(Vec2::new(100.0, 100.0), Vec2::new(8.0, 16.0)), Vec2::new(5.0, 0.0), 0.85);
        let far = Aabb::new(Vec2::new(600.0, 100.0), Vec2::new(4.0, 16.0));
        snapshot.push_part(a, None, far, Vec2::new(-5.0, 0.0));
        snapshot.push(b, None, Aabb::new(Vec2::new(620.0, 100.0), Vec2::new(8.0, 16.0)), Vec2::ZERO, 0.85);
        let mut scratch = Vec::new();
        let field = snapshot.field_for(b, &mut scratch);
        assert!(field.blockers.iter().any(|blocker| blocker.aabb == far), "the far part is not in the way");
        let mut own = Vec::new();
        let field = snapshot.field_for(a, &mut own);
        assert_eq!(field.own_entry_velocity, Vec2::new(5.0, 0.0));
        assert_eq!(field.blockers.len(), 1, "a body met its own far part");
        // What `a` meets at its far end, mapped back, `a` alone meets.
        let mapped = Aabb::new(Vec2::new(110.0, 100.0), Vec2::new(8.0, 16.0));
        snapshot.push_seen_by(a, mapped, Vec2::ZERO);
        let mut own = Vec::new();
        assert!(snapshot.field_for(a, &mut own).blockers.iter().any(|blocker| blocker.aabb == mapped));
        let mut other = Vec::new();
        assert!(!snapshot.field_for(b, &mut other).blockers.iter().any(|blocker| blocker.aabb == mapped));
    }

    /// OW1 cut 4: two bodies at one local position in two live rooms do not
    /// meet. The control is the same two bodies in one room: they do. A body
    /// whose room is unknown meets only another whose room is unknown.
    #[test]
    fn bodies_in_two_live_rooms_do_not_meet() {
        let first = Some(LiveRoomInstance::ACTIVATION);
        let second = Some(LiveRoomInstance::ACTIVATION.next());
        assert_eq!(blockers(first, first), 1, "control: one room, one blocker");
        assert_eq!(blockers(first, second), 0, "a body met a body in another live room");
        assert_eq!(blockers(None, None), 1, "two bodies of unknown room still meet");
        assert_eq!(blockers(first, None), 0, "a body met a body whose room is unknown");
    }
}

mod room;
pub use room::PrimaryLiveRoom;

pub mod geometry;
pub mod pose;
