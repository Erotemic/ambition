//! The combat domain's extension ports, and the held-item ports of the
//! [`wielded`] module.
//!
//! The combat domain creates strikes before contact resolution. The body
//! that asks supplies its faction. A strike with a slot keeps the hit
//! history of the same entry, slot and generation until the entry stops
//! the request. A strike without a slot has its own lifetime.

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
pub mod strike;
pub use strike::{Knockback, Shape, Strike, StrikePort};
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
    AimedStick, AimedStickPort, ChangeForm, ChangeFormPort, MoveEffect, MoveEffectPort, Mend, MendPort, Recoil, RecoilPort, SeizeStruck, SeizeStruckPort, ParryWindow,
    ParryWindowPort, RefillResource, RefillResourcePort, SleepArea, SleepAreaPort, SpecialParam,
};
pub use intent::{Intent, INTENT_DOMAIN, IntentPort, Verb};
pub use place::{Toward, Where, Who};
pub use surroundings::{Gap, Side, Surroundings, SurroundingsPort, SURROUNDINGS_REACH};
pub use lightning::{Lightning, LightningAura, LightningAuraPort, LightningPort};
pub use launch::Launch;
pub use ray::{ArtPart, HeldRay, HeldRayPort, PartSpot};
pub use motion::{
    Destination, Effect, EffectPort, HangOnRope, HangOnRopePort, HitMark, HitMarkPort, LetGoOfRope, LetGoOfRopePort,
    MovementCooldown, MovementCooldownPort, ObserverSlow,
    ObserverSlowPort, SetVelocity,
    SetVelocityPort, Transit, TransitPort,
};
pub use ride::{
    BodyPresses, BodyPressesPort, BodyRoom, BodyRoomPort, Dismiss, DismissPort, Dismount, DismountPort, DismountWhy,
    HoldCourse, HoldCoursePort, Ride, RidePort, Saddle, SaddlePort, SummonRide, SummonRidePort, TumblingPort,
};
pub use riding::{
    Burst, BurstPort, Cue, CuePort, CameraShake, CameraShakePort, Caption, CaptionPort, SpeechBubble,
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

use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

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
