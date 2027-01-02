//! The combat domain's extension ports, and the held-item ports of the
//! [`wielded`] module.
//!
//! Port card for [`DamageBoxPort`] (`docs/planning/engine/extension-domain-contracts.md`):
//!
//! * **Operation** — put a short-lived damage box into the world.
//! * **Owner** — `ambition_combat::extension`, which lowers it into
//!   `DamageBoxRequest` → combat materialization, the effect executor's one road.
//! * **Scope and grant** — the box's owner is the body the invocation ran
//!   for, and its FACTION is that body's own faction. A module cannot choose
//!   whom a box hurts; a body with no faction has its boxes refused.
//! * **Time** — offered in `technique_execution` and `wielded_use`, before the
//!   effect executor: the box exists this tick.
//! * **Read model** — world units, +Y down.
//! * **Result** — submitted is not applied. No acknowledgement port yet.

pub mod attachments;
pub mod body_path;
mod attack_mark;
pub mod blast;
pub mod contact;
pub mod custody;
pub mod force;
pub mod group;
pub mod hold;
pub mod hud;
mod launch;
pub mod intent;
pub mod ledge;
pub mod lightning;
pub mod module_entity;
pub mod motion;
pub mod place;
pub mod ray;
pub mod reaction;
pub mod reception;
pub mod projectile_outcome;
pub use reception::{HitReception, HitReceptions, HitReceptionsPort, ReceptionBody, ReceptionProjectile, ReceptionDecision, ReceptionSource};
pub mod ride;
pub mod riding;
pub mod slow;
pub mod special;
pub mod status;
pub mod surroundings;
pub mod targets;
pub mod body_query;
pub mod technique;
pub mod think;
pub mod whereabouts;
pub mod wielded;
pub use attack_mark::{AttackMark, AttackMarkPort, EMBER};
pub use blast::{Blast, BlastPort, CreditPort};
pub use force::{GravityWell, HeldForce, HeldForcePort};
pub use reaction::{AnswerParry, AnswerParryPort, Parried, ParriedPort, Struck, StruckPort};
pub use targets::{Foe, Foes, FoesPort};
pub use technique::{TechniqueUse, TechniqueUsePort};
pub use status::{
    HoldStatus, HoldStatusPort, InPlayPort, StatusClock, StatusClockPort, StatusTick, StatusTickPort, TimeScale,
    TimeScalePort,
};
pub use module_entity::{
    EndModuleEntity, EndModuleEntityPort, EndOwnedEntity, EndOwnedEntityPort, ItemState, ItemStatePort, LaunchToucher,
    LaunchToucherPort, ModuleEntitySpawn, ModuleEntityTick, ModuleEntityTickPort, ModuleItemSpawn, MoveModuleEntity,
    MoveModuleEntityPort, OwnedEntities, OwnedEntitiesPort, OwnedEntity, PullBodies, PullBodiesPort, SpawnModuleEntityPort,
    SpawnModuleItemPort, SpawnerBody, SpawnerBodyPort, SpawnerFoes, SpawnerFoesPort, MarkedFoe, ToucherCreditsPort,
};
pub use attachments::{BodyAttachment, BodyAttachments, BodyAttachmentsPort};
pub use ambition_world_port::geometry as world_geometry;
pub use contact::{
    BodyContact, BodyContactPort, BodyDefeat, BodyDefeatPort, ContactBody, ContactBounce, ContactBouncePort, ContactCue,
    ContactCuePort, ContactParticipant, ContactRefusal, ContactSurface, ContactThreat, ContactThreatPort, ControlHold,
    ControlHoldPort, KineticHazard, KineticHazardPort, PosePin, PosePinPort, WorldContact,
};
pub use hold::{BodyHold, BodyHoldPort};
pub use ledge::{BodyLine, BodyLinePort, LedgeAhead, LedgeAheadPort, LedgeSight, OnGroundPort, LEDGE_SEARCH_REACH};
pub use special::{
    HELD_SHARE,
    AimedStick, AimedStickPort, BodyStrike, BodyStrikePort, ChangeForm, ChangeFormPort, MoveEffect, MoveEffectPort, Mend, MendPort, Recoil, RecoilPort, SeizeStruck, SeizeStruckPort, ParryWindow,
    ParryWindowPort, RefillResource, RefillResourcePort, SleepArea, SleepAreaPort, SpecialParam,
};
pub use intent::{Intent, INTENT_DOMAIN, IntentPort, Verb};
pub use place::{Toward, Where, Who};
pub use surroundings::{Gap, Side, Surroundings, SurroundingsPort, SURROUNDINGS_REACH};
pub use lightning::{Lightning, LightningAura, LightningAuraPort, LightningPort};
pub use launch::LaunchDirection;
pub use ray::{ArtPart, HeldRay, HeldRayPort, PartSpot, Spot};
pub use motion::{
    Destination, Effect, EffectPort, HangOnRope, HangOnRopePort, HitMark, HitMarkPort, LetGoOfRope, LetGoOfRopePort,
    MovementCooldown, MovementCooldownPort, ObserverSlow,
    ObserverSlowPort, Place, SetVelocity,
    SetVelocityPort, Strike, StrikeKnockback, StrikePort, StrikeVolume, Transit, TransitPort,
};
pub use ride::{
    BodyPresses, BodyPressesPort, BodyRoom, BodyRoomPort, Dismiss, DismissPort, Dismount, DismountPort, DismountWhy,
    HoldCourse, HoldCoursePort, Ride, RidePort, Saddle, SaddlePort, SummonRide, SummonRidePort, TumblingPort,
};
pub use riding::{
    Burst, BurstPort, Cue, CuePort, CameraShake, CameraShakePort, Caption, CaptionPort, RidingHitbox, RidingHitboxPort, RidingKnockback, SpeechBubble,
    SpeechBubblePort,
};
pub use slow::{SlowBodies, SlowBodiesPort};
pub use custody::{ReleaseItem, ReleaseItemPort, TakeItem, TakeItemPort, TAKE_REACH};
pub use group::{GroupItem, GroupMember, GroupThink, GroupThinkPort, Steer, SteerPort};
pub use whereabouts::{Standing, Whereabouts, WhereaboutsPort};
pub use think::{ActorFire, ActorFirePort, ActorSightedThinkPort, ActorThink, ActorThinkPort};
pub use wielded::{
    AimCast, AimCastPort, AimHit, BodySound, BodySoundPort, MarkPort, MarkView, ReelInItem, ReelInItemPort, SetMark,
    SetMarkPort, SpendMana,
    SpendManaPort, WieldedAlternatePort, WieldedUsePort, Wielder, AIM_CAST_REACH,
};

use ambition_extension_sdk::wire::{self, WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// The request port marker.
pub struct DamageBoxPort;

/// A damage box a module asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct DamageBox {
    pub center: [f32; 2],
    pub half_extent: [f32; 2],
    pub damage: i32,
    /// A multiplier over the victim's standard feel-tuned launch.
    pub knockback: f32,
    pub lifetime_s: f32,
}

impl Port for DamageBoxPort {
    const KEY: PortKey = PortKey::new("ambition.combat.damage_box", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = DamageBox;

    fn encode(v: &DamageBox, out: &mut Vec<u8>) {
        wire::put_vec2(out, v.center);
        wire::put_vec2(out, v.half_extent);
        wire::put_i32(out, v.damage);
        wire::put_f32(out, v.knockback);
        wire::put_f32(out, v.lifetime_s);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<DamageBox, WireError> {
        Ok(DamageBox {
            center: r.vec2()?,
            half_extent: r.vec2()?,
            damage: r.i32()?,
            knockback: r.f32()?,
            lifetime_s: r.f32()?,
        })
    }
}

/// The request port marker for a HELD damage box.
///
/// Port card (`docs/planning/engine/extension-domain-contracts.md`):
///
/// * **Operation** — keep a damage box in the world for as long as the module
///   asks for it. The box is named by its SLOT and its GENERATION.
/// * **Owner** — `ambition_combat::extension`, which spawns, keeps and
///   despawns the box entity. The module never holds an entity.
/// * **Scope and grant** — as [`DamageBoxPort`]: the owner is the body the
///   invocation ran for, and the box is on that body's faction.
/// * **Time** — offered in `technique_execution` and `boss_conduct`. Each
///   tick the adapter runs, for each body: a held box that the body's entry
///   did NOT submit this tick is despawned; a submitted (slot, generation)
///   that is not held is spawned (a held box of the same slot with another
///   generation is despawned first); a submitted (slot, generation) that is
///   held is kept, and moves to the submitted `center` (its other values are
///   not read again). A box that ran out of lifetime is not spawned again for
///   the same generation.
/// * **Version 2** (2026-10-01): a held box follows its submitted `center`
///   (a shock rolling along a floor); version 1 kept it where it spawned.
/// * **Read model** — world units, +Y down.
/// * **Replay** — the adapter's record of what is held is rollback state on
///   the body.
/// * **Result** — submitted is not applied. No acknowledgement port yet.
pub struct HeldDamageBoxPort;

/// A held damage box a module asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldDamageBox {
    /// The module's name for the box. Slots are per entry.
    pub slot: u32,
    /// A new generation in a slot replaces the box.
    pub generation: u32,
    pub center: [f32; 2],
    pub half_extent: [f32; 2],
    pub damage: i32,
    /// A multiplier over the victim's standard feel-tuned launch.
    pub knockback: f32,
    /// The box's own lifetime: an upper bound on how long it stays held.
    pub lifetime_s: f32,
}

impl Port for HeldDamageBoxPort {
    const KEY: PortKey = PortKey::new("ambition.combat.held_damage_box", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = HeldDamageBox;

    fn encode(v: &HeldDamageBox, out: &mut Vec<u8>) {
        wire::put_u32(out, v.slot);
        wire::put_u32(out, v.generation);
        wire::put_vec2(out, v.center);
        wire::put_vec2(out, v.half_extent);
        wire::put_i32(out, v.damage);
        wire::put_f32(out, v.knockback);
        wire::put_f32(out, v.lifetime_s);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<HeldDamageBox, WireError> {
        Ok(HeldDamageBox {
            slot: r.u32()?,
            generation: r.u32()?,
            center: r.vec2()?,
            half_extent: r.vec2()?,
            damage: r.i32()?,
            knockback: r.f32()?,
            lifetime_s: r.f32()?,
        })
    }
}

ambition_extension_sdk::port_record! {
    HeldDamageBox {
        /// Slot within this entry and body.
        slot: u32,
        /// Change this when a new strike starts in the slot.
        generation: u32,
        /// World center of the box, with +Y down.
        center: [f32; 2],
        half_extent: [f32; 2],
        damage: i32,
        knockback: f32,
        lifetime_s: f32,
    }
}
ambition_extension_sdk::script_port!(HeldDamageBoxPort);

/// Keep the hit shape of the boss's pinned art frame for this tick.
/// The same slot and generation keep their hit history when the shape changes.
pub struct HeldArtStrikePort;

#[derive(Clone, Debug, PartialEq)]
pub struct HeldArtStrike {
    pub slot: u32,
    pub generation: u32,
    pub damage: i32,
    pub knockback: f32,
}

ambition_extension_sdk::port_record! {
    HeldArtStrike {
        slot: u32,
        generation: u32,
        damage: i32,
        knockback: f32,
    }
}

impl Port for HeldArtStrikePort {
    const KEY: PortKey = PortKey::new("ambition.combat.held_art_strike", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = HeldArtStrike;

    fn encode(value: &HeldArtStrike, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }

    fn decode(r: &mut WireReader<'_>) -> Result<HeldArtStrike, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::script_port!(HeldArtStrikePort);
