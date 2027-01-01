//! Hitbox-entity lifecycle: spawn, resolve overlaps, then despawn.
//!
//! `HitboxHits` deduplicates victims across a multi-tick active window. `HitboxAnchor::FollowOwner`
//! resolves world geometry from the owner's current position each tick.

use bevy::ecs::query::QueryData;
use bevy::prelude::{Commands, Entity, Has, Message, MessageWriter, Query, Res, With};

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;

use super::components::ActorAggression;
use super::events::{HitEvent, HitKnockback, HitKnockbackMagnitude, HitMode, HitSource, HitTarget};
use super::targeting::effective_faction;
use super::util::midpoint;
use crate::actor_faction_from_hit_side;
use ambition_characters::actor::ActorFaction;
use ambition_time::WorldTime;
use ambition_vfx::vfx::VfxInRoom;

// Public hitbox vocabulary remains available beside the resolution systems.
pub use crate::strike::{
    HitSide, Hitbox, HitboxAnchor, HitboxHits, HitboxKnockback, HitboxLifetime,
};

/// One authoritative body contact resolved by a live strike.
///
/// [`apply_hitbox_damage`] is the one system that knows all of the facts needed
/// to say a body strike connected: attacker identity, victim identity, combat
/// relationship, published hurtbox geometry, self-exclusion, and per-strike
/// deduplication. Systems that care about a connect (move confirms, pogo,
/// lifesteal, status effects) consume this fact instead of independently
/// re-running overlap or relationship logic.
#[derive(Message, Clone, Debug)]
pub struct LandedBodyHit {
    /// The live strike entity that produced the contact.
    pub hitbox: Entity,
    /// Body that owns the strike.
    pub attacker: Entity,
    /// Concrete body selected by the shared victim resolver.
    pub victim: Entity,
    pub volume: ae::CombatVolume,
    /// Representative world-space contact point for effects/presentation.
    pub contact: ae::Vec2,
    /// The move use the strike credits (`AttackerMoveInstance`), or `None`
    /// for a strike no move use owns. Move-local consumers compare it with
    /// the attacker's playback; it never names whatever plays now.
    pub attacker_move_instance: Option<u32>,
}

/// A hit that RESOLVED — damage applied, defences asked, reaction chosen, and
/// the hitlag it earned known.
///
/// ⭐⭐ [`LandedBodyHit`] MEANS OVERLAP; THIS MEANS CONNECT. They looked like the
/// same fact for as long as the only consumer was presentation, and they stopped
/// being one the moment a consumer needed the RESULT of the hit rather than its
/// geometry. The match freeze was that consumer: it read the victim's
/// `hitstop_timer` in `CombatSet::Settle`, which is written that frame for an
/// actor victim and NEXT frame for a player victim (the player resolver drains a
/// rollback FIFO in `PlayerSimulation`). ⛔⛔ SO THE CONNECT THAT STOPPED THE
/// WORLD FOR A CPU DID NOT STOP IT FOR THE HUMAN — measured 2026-08-25 in the
/// real schedule: 0.036s of player hitlag, zero frozen frames.
///
/// `ambition_damage::BodyHitResolved` reports all reception decisions. This
/// channel reports the connect and reaction used by hitstop and move confirms.
#[derive(bevy::prelude::Message, Clone, Debug, PartialEq)]
pub struct ResolvedBodyHit {
    /// The body that took it.
    pub victim: bevy::prelude::Entity,
    /// WHO LANDED IT, where the road knows.
    ///
    /// ⭐⭐ THIS IS WHAT MAKES THE CHANNEL USABLE BY THE ATTACKER'S OWN MOVE.
    /// `LandedBodyHit` carries an attacker and means OVERLAP; this one meant
    /// CONNECT and named only the victim, so a consumer asking *"did MY move
    /// connect"* had no channel that could answer and read the overlap instead —
    /// which is why an ordinary held guard confirms an `OnHit` cancel today
    /// (queue row D-CANCEL-ONBLOCK).
    ///
    /// `None` for a resolution with no striker: the blast zone, a hazard, a
    /// stage. ⛔ NOT "unknown" — a road that knows its attacker must say so, and
    /// a `None` here is a claim that nothing struck this body.
    pub attacker: Option<bevy::prelude::Entity>,
    /// The hitlag this connect earned, in seconds — the resolver's own answer,
    /// carried rather than re-read off the victim, because WHEN it is readable
    /// differs by road and that is the whole bug.
    pub hitlag_seconds: f32,
    /// HOW MUCH the victim actually took, after every defence had its say.
    ///
    /// ⭐⭐ THE MESSAGE'S OWN DOC ALREADY PROMISED THIS. It says a resolved hit
    /// is one where *"damage applied, defences asked, reaction chosen"* — and it
    /// carried WHO and HOW LONG the hitlag was, and never HOW MUCH. ⇒ A consumer
    /// scaling anything by the hit's size (a Limit meter, a rage curve, a combo
    /// score) had no channel to read it from and would have had to re-derive it
    /// from health deltas, which is a second authority on a number the resolver
    /// already knows.
    ///
    /// ⚠ THE RESOLVED AMOUNT, NOT THE AUTHORED ONE. `HitEvent::damage` is what
    /// the strike PROPOSED; this is what landed, so a blocked or armoured hit
    /// reports what it actually cost.
    pub damage: i32,
    /// WHAT HIT IT.
    ///
    /// ⛔⛔ THIS CHANNEL IS BROADER THAN `LandedBodyHit` AND THE SOURCE IS HOW A
    /// CONSUMER NARROWS IT. `LandedBodyHit` comes off the hitbox sweep, so it is
    /// strikes and shots only; this comes off the RESOLVER, which also serves
    /// contact attrition, hazards and the blast zone. Measured 2026-08-25: a
    /// fighter leaning on another produced SEVENTEEN `Contact` resolutions in
    /// twenty-three ticks, and a match freeze that armed on all of them
    /// alternated frozen/moving forever. A consumer that wants a CONNECT must
    /// say so.
    pub source: crate::HitSource,
    /// WHICH USE of the attacker's move earned this verdict, when a move did.
    ///
    /// ⛔⛔ WITHOUT IT THE CHANNEL CANNOT SAY, and a verdict draining after its
    /// move has been replaced is credited to the successor —
    /// `mark_move_playback_resolved_hits` keys on the attacker ENTITY alone and
    /// one body plays one move after another on that entity. Carried from
    /// `HitEvent::attacker_move_instance`, which is stamped from
    /// `crate::moveset::AttackerMoveInstance` on the volume.
    ///
    /// ⛔ `None` MEANS NO MOVE CLAIMED THIS, never "instance 0": this channel
    /// also carries contact attrition, hazards and the blast zone.
    pub attacker_move_instance: Option<u32>,
    /// The VICTIM's move use this reaction interrupted (ACT1), captured by the
    /// receiver when it decided the reaction. `None` when the reaction does
    /// not interrupt (armor, a gust, a damage-only tick, a death) or the body
    /// was playing no move. Carried as the occurrence, not as a flag, so a
    /// verdict read after the victim started another move cancels nothing.
    pub interrupted_move: Option<u32>,
}

/// A strike a GUARD consumed.
///
/// ⭐⭐ THE POSITIVE FACT, because the negative one is a timing guess. A block is
/// "overlapped and did not connect", and a consumer could try to derive it from
/// [`LandedBodyHit`] plus the absence of a [`ResolvedBodyHit`] — but the two
/// roads resolve on different frames (an actor victim the same frame the
/// overlap is seen, a player victim the next one), so absence means "blocked"
/// and "not decided yet" and nothing distinguishes them. The resolver knows, so
/// the resolver says.
///
/// ⛔ ONE AUTHORITY. This is written where `BodyHitResolution::Blocked` is
/// decided and nowhere else — a consumer that instead read the victim's shield
/// state would be a second opinion on a question the damage road already
/// answers, which is the class this repo keeps finding.
#[derive(bevy::prelude::Message, Debug, Clone, Copy, PartialEq)]
pub struct BlockedBodyHit {
    /// The body whose guard ate it.
    pub victim: bevy::prelude::Entity,
    /// Whose strike it was, where the road knows. `None` for a resolution with
    /// no striker.
    pub attacker: Option<bevy::prelude::Entity>,
    /// WHICH USE of the attacker's move earned this verdict, when a move did.
    ///
    /// ⛔⛔ WITHOUT IT THE CHANNEL CANNOT SAY, and a verdict draining after its
    /// move has been replaced is credited to the successor —
    /// `mark_move_playback_resolved_hits` keys on the attacker ENTITY alone and
    /// one body plays one move after another on that entity. Carried from
    /// `HitEvent::attacker_move_instance`, which is stamped from
    /// `crate::moveset::AttackerMoveInstance` on the volume.
    ///
    /// ⛔ `None` MEANS NO MOVE CLAIMED THIS, never "instance 0": this channel
    /// also carries contact attrition, hazards and the blast zone.
    pub attacker_move_instance: Option<u32>,
}

/// A strike a PERFECT SHIELD caught: the defence succeeded and the attack was
/// negated rather than absorbed.
///
/// ⭐⭐ THE THIRD ANSWER, and the family is the argument for it.
/// [`LandedBodyHit`] means overlap, [`BlockedBodyHit`] means a guard ate it,
/// and this means the window beat it. A consumer could not previously tell a
/// parry from a block at all — the parry arm negates the strike BEFORE either
/// of the other two is written, so a caught parry published exactly nothing and
/// looked from the outside like a swing that never reached anybody.
///
/// ⛔ ONE AUTHORITY, on the same rule its sibling states: written where the
/// parry is decided and nowhere else. A consumer that instead watched
/// `BodyShieldState` for a `parry_window_timer` that stopped early would be a
/// second opinion on a question this seam already answers, and it could not
/// name the attacker at all.
///
/// ⇒ THE POINT OF PUBLISHING IT is that "a successful defensive interception"
/// is the fact a counter, a Revenge-style gauge and a Witch-Time-style slow all
/// need, and none of them should re-derive it. Those three differ only in what
/// they do NEXT, which is composition rather than three defensive mechanics.
/// See `docs/planning/engine/expressive-move-capabilities.md`.
#[derive(bevy::prelude::Message, Debug, Clone, Copy, PartialEq)]
pub struct ParriedBodyHit {
    /// The body whose parry window caught the strike.
    pub defender: bevy::prelude::Entity,
    /// The body that swung it. Known here, unlike on the block road, because a
    /// parry is resolved at the strike rather than at a damage resolution that
    /// may have lost the striker.
    pub attacker: bevy::prelude::Entity,
    /// The live strike entity that was caught.
    pub hitbox: bevy::prelude::Entity,
    /// Representative world-space contact point, resolved exactly as
    /// [`LandedBodyHit::contact`] is — so a retaliation and an ordinary hit
    /// place their effects by the same rule.
    pub contact: ae::Vec2,
}

/// Resolve a live hitbox's unit-bearing payload for one victim.
///
/// Feel multipliers pass through unchanged. Launch-speed growth is resolved against the victim's
/// accumulated damage and weight; authored nonzero growth overrides the ruleset fraction of base
/// launch speed.
/// The least damage a hit may be reduced to: one for a volume that authors
/// damage, none for one that does not.
///
/// ⭐ the distinction the unconditional `max(1)` could not make. Staling and
/// difficulty may wear a real hit down but must never wear it to nothing — and
/// a WINDBOX authors no damage on purpose, so flooring it to one turns a push
/// into a hit and makes the whole category unauthorable.
fn damage_floor(authored: i32) -> i32 {
    if authored > 0 {
        1
    } else {
        0
    }
}

/// The damage a use deals after staling: the authored damage times the stale
/// scale, rounded, and never below `damage_floor`. The hitbox road and the
/// throw road use this one law.
pub(crate) fn staled_damage(authored: i32, stale: f32) -> i32 {
    scale_authored_damage(authored, stale)
}

/// Authored damage scaled by `scale` (staling, a difficulty slider): rounded,
/// and never below `damage_floor`, so a real hit keeps at least one and an
/// authored zero stays zero.
pub fn scale_authored_damage(authored: i32, scale: f32) -> i32 {
    ((authored as f32 * scale).round() as i32).max(damage_floor(authored))
}

/// THE LAUNCH A SHOT DEALS, by the strike law a hitbox's goes through: a
/// growing `base + growth` resolved against the victim's percent and weight
/// and its room's rules (`rules`). A shot is not in the staling queue and its
/// firer's rage is not read here, so both are `1.0`.
pub fn projectile_launch_magnitude(
    base: f32,
    growth: f32,
    victim_damage_taken: i32,
    victim_weight: f32,
    rules: &crate::rules::ResolvedCombatTuning,
) -> HitKnockbackMagnitude {
    resolved_hitbox_knockback_magnitude(
        HitboxKnockback::LaunchSpeed {
            base,
            growth: Some(growth),
        },
        victim_damage_taken,
        victim_weight,
        rules.knockback_growth,
        rules.victim_percent_knockback_scale,
        rules.growth_base,
        rules.base_knockback_scale,
        1.0,
    )
}

fn resolved_hitbox_knockback_magnitude(
    knockback: HitboxKnockback,
    victim_damage_taken: i32,
    victim_weight: f32,
    ruleset_growth: f32,
    growth_scale: f32,
    // ⭐ THE VOLUME'S OWN `base` STEEPENS ITS PERCENT CURVE, and this is the
    // curve that says by how much. `GrowthBaseCurve::IDENTITY` is the law
    // exactly as first written, which is what every undeclared world passes.
    //
    // ⛔ THE CURVE RATHER THAN A PRECOMPUTED FACTOR, because `base` is bound
    // only inside the match arm below — a caller holding just a
    // `HitboxKnockback` cannot compute the factor to hand in.
    growth_base: crate::rules::GrowthBaseCurve,
    // The ruleset's scale on a growing launch's base (`1.0` undeclared).
    base_scale: f32,
    // ⭐ RAGE ARRIVES HERE RATHER THAN AT THE CALLER because this is the only
    // place that knows whether the launch GROWS. The two authoring roads for
    // growth are collapsed below, and a set launch must decline rage — see
    // `ambition_entity_catalog::launch::launch_speed`. A caller holding a bare
    // `HitboxKnockback` cannot make that call without re-deriving the collapse.
    rage: f32,
) -> HitKnockbackMagnitude {
    match knockback {
        // ⛔ A FEEL SCALE TAKES NO GROWTH SCALE, because it has no percent term
        // to scale. It is a dimensionless multiplier over the victim's own feel
        // tuning — there is no `base + growth * percent` to decompose — so the
        // ruleset's percent knob has nothing to act on here. Its staling is
        // applied whole by the caller, which is what it has always been.
        HitboxKnockback::FeelScale(scale) | HitboxKnockback::DirectedFeelScale { scale, .. } => HitKnockbackMagnitude::FeelScale(scale.max(0.0)),
        HitboxKnockback::LaunchSpeed { base, growth } => {
            // Preserve authored growth until the shared launch law resolves it.
            // `Some(0.0)` means fixed knockback; `None` selects the ruleset
            // growth fallback. The shared law in `ambition_entity_catalog`
            // serves combat and fighter evaluation with the same result.
            // Apply growth scaling to both authored and fallback growth,
            // without changing the fixed-knockback case.
            HitKnockbackMagnitude::LaunchSpeed(ambition_entity_catalog::launch::launch_speed(
                base,
                growth,
                ambition_entity_catalog::launch::LaunchConditions {
                    victim_damage: victim_damage_taken,
                    victim_weight,
                    growth_scale,
                    growth_base,
                    ruleset_growth,
                    rage,
                    base_scale,
                },
            ))
        }
    }
}

/// Test the event against published hurt material in the root chart.
/// Without publication, use the physical body box. Use the coarse world box
/// only when the body pose is absent. Empty publication is intangible.
pub fn hit_reaches_victim(
    event: &crate::events::HitEvent,
    victim_damageable: Option<&super::components::DamageableVolumes>,
    victim_aabb: &super::components::CenteredAabb,
    victim_pose: Option<&ae::BodyKinematics>,
) -> bool {
    let Ok(hurt) = hurt_pieces_of(
        Entity::PLACEHOLDER,
        victim_pose,
        victim_aabb,
        victim_damageable,
        None,
        None,
    ) else {
        return false;
    };
    hurt.iter().any(|part| event.meets_piece(part))
}

/// [`hit_reaches_victim`] for a victim a portal pair may cut: a body half
/// through a pair, or a limb a conductor holds in one, is reached where each
/// piece of it is (`docs/systems/portals.md`),
/// as [`apply_hitbox_damage`] reaches it. A victim no pair cuts is
/// [`hit_reaches_victim`].
pub fn hit_reaches_victim_through(
    event: &crate::events::HitEvent,
    victim_damageable: Option<&super::components::DamageableVolumes>,
    victim_aabb: &super::components::CenteredAabb,
    victim_pose: Option<&ae::BodyKinematics>,
    victim: Entity,
    passages: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> bool {
    let Some(passages) = passages.filter(|p| p.cuts_in(room, Some(victim))) else {
        return hit_reaches_victim(event, victim_damageable, victim_aabb, victim_pose);
    };
    let Ok(cut) = hurt_pieces_of(
        victim,
        victim_pose,
        victim_aabb,
        victim_damageable,
        Some(passages),
        room,
    ) else {
        return false;
    };
    cut.iter().any(|part| event.meets_piece(part))
}

pub fn strike_reaches_victim(
    world_volume: &ambition_platformer2d_core::CombatVolume,
    victim_damageable: Option<&super::components::DamageableVolumes>,
    victim_aabb: &super::components::CenteredAabb,
    victim_pose: Option<&ae::BodyKinematics>,
) -> bool {
    let Ok(hurt) = hurt_pieces_of(
        Entity::PLACEHOLDER,
        victim_pose,
        victim_aabb,
        victim_damageable,
        None,
        None,
    ) else {
        return false;
    };
    let strike = ae::frame::thread::VolumePiece::whole(world_volume.clone());
    hurt.iter()
            .any(|part| part.meets(&strike))
}

/// Shared query contract for a body that may receive a strike.
///
/// `aabb` and `faction` are required. Optional components each have a defined absence semantic;
/// callers that require a narrower victim population must express that with query filters.
#[derive(QueryData)]
pub struct StrikeVictim {
    pub entity: Entity,
    /// The coarse collision box. The framing fallback when nothing finer is
    /// published, and the impact/knockback geometry in every case.
    pub aabb: &'static super::components::CenteredAabb,
    /// Authored allegiance. Run it through [`StrikeVictimItem::effective_faction`]
    /// rather than reading it raw — a possessed body fights as its driver's side.
    pub faction: &'static ActorFaction,
    /// Who drives this body, if anybody.
    pub driver: Option<&'static ambition_characters::control::DrivingParticipant>,
    /// The published silhouette, when this body publishes one. See
    /// [`strike_reaches_victim`] for why absent and empty mean opposite things.
    pub volumes: Option<&'static super::components::DamageableVolumes>,
    pub kinematics: Option<&'static ae::BodyKinematics>,
    pub ground: Option<&'static ae::BodyGroundState>,
    pub posture: Option<&'static ae::movement::BodyMotionFacts>,
    pub motion: Option<&'static ae::SweepSample>,
    /// Its travel up to a portal crossing this tick, if it crossed one.
    pub crossed: Option<&'static ae::CrossedTravel>,
    pub health: Option<&'static ambition_characters::actor::BodyHealth>,
    /// The world's hands are off this body — see [`crate::death_rules::OutOfPlay`].
    ///
    /// ⛔ IT IS NOT REDUNDANT WITH `health`. A fighter waiting out its death beat
    /// has had `health.reset()` called on it already, so it reads ALIVE for the
    /// whole interlude while being explicitly out of the fight.
    pub out_of_play: bevy::prelude::Has<crate::death_rules::OutOfPlay>,
    /// A backdrop body is out of reach (`ae::DepthPlane`).
    pub plane: Option<&'static ambition_platformer2d_core::DepthPlane>,
    /// Knockback weight (CM1). Absent  the reference weight `1.0`.
    pub tuning: Option<&'static super::components::CombatTuning>,
    /// Outranks faction for "may this land": two humans share a faction, so a
    /// match could not otherwise let them hit each other.
    pub team: Option<&'static crate::targeting::MatchTeam>,
    // THERE IS NO `shield` FIELD, AND ITS ABSENCE IS THE DESIGN.
    //
    // One sat here documented "read for the parry window only", and catching a
    // parry is not a read: it spends nothing but it PUBLISHES
    // (`BodyShieldState::catch_parry`), and a decision that has to be followed
    // by a write somewhere else is the shape this tree keeps paying for. Every
    // seam that resolves a parry now takes the guard mutably by entity —
    // `guards.get_mut(victim.entity)` — so the test and the consequence are one
    // step. Asking for it here as well would be a second access to the same
    // component in the same system, which Bevy refuses.
    /// This body's voice, for the cue its striker emits (the parry clang).
    pub voice: Option<&'static ambition_sfx::BodyPresentationSource>,
    /// The victim's resolved motion frame; knockback direction is interpreted in this frame.
    pub frame: Option<&'static ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    pub is_player: Has<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
    /// The victim's stable identity, for a FIRST-WINS resolver's final
    /// tie-break. Two bodies at one position (a spawn point, a stack) tie on
    /// every geometric key, and `Entity` is not stable across a rewind; a body
    /// without one still gets hit, it just cannot win the tie.
    ///
    /// ⚠ ORDER IT THROUGH [`victim_identity_key`], never by comparing the
    /// `Option`s: the derived ordering puts `None` FIRST and so says the
    /// opposite of the sentence above.
    pub sim_id: Option<&'static ambition_platformer2d_shared_tangle::sim_id::SimId>,
}

/// THE ordering key for a victim's stable identity, read by every resolver that
/// breaks a geometric tie.
///
/// ⛔⛔ **`Option`'s DERIVED ORDERING SAYS THE OPPOSITE OF THE RULE.**
/// [`StrikeVictim::sim_id`] documents it exactly — *"a body without one still
/// gets hit, it just cannot win the tie"* — and the resolvers implemented that
/// as a bare `a.sim_id.cmp(&b.sim_id)`. `None` sorts FIRST, so an unidentified
/// body BEAT every identified one at a full tie, which is the rule inverted.
/// `an_unidentified_victim_does_not_beat_an_identified_one` is that case.
///
/// ⇒ Absent identity sorts LAST, and the rank is a separate leading field rather
/// than a sentinel string: an authored id could otherwise collide with whatever
/// stand-in was chosen.
///
/// ⚠ **TWO ABSENT IDENTITIES STILL COMPARE EQUAL, AND THAT IS NOT A TIE-BREAK
/// THIS FUNCTION CAN INVENT.** Two coincident bodies that both lack a `SimId`
/// have no stable discriminator on `StrikeVictim` at all — `Entity` does not
/// survive a rewind, and every geometric key is already spent by the time this
/// is reached. The protocol calls missing required target identity a
/// construction failure rather than a sort fallback, so the answer lives where
/// bodies are BUILT, not here. Callers that must not be ambiguous say so at
/// their own seam.
pub fn victim_identity_key(sim_id: Option<&str>) -> (u8, &str) {
    match sim_id {
        Some(id) => (0, id),
        None => (1, ""),
    }
}

impl StrikeVictimItem<'_, '_> {
    pub fn hit_posture(&self) -> ambition_hit_spec::VictimPosture {
        use ambition_hit_spec::VictimPosture;
        if self.posture.is_some_and(|facts| facts.knocked_down) { VictimPosture::Prone }
        else if self.ground.is_none_or(|ground| ground.on_ground) { VictimPosture::Grounded }
        else { VictimPosture::Airborne }
    }

    /// Allegiance as this body actually fights: a possessed victim carrying
    /// `DrivingParticipant` is a Player-effective body, without its authored
    /// faction being mutated.
    pub fn effective_faction(&self) -> ActorFaction {
        effective_faction(*self.faction, self.driver)
    }

    /// A dead body, or one the world has its hands off, is intangible — the
    /// strike passes through it.
    pub fn is_corpse(&self) -> bool {
        crate::util::body_is_untouchable(self.health, self.out_of_play, self.plane)
    }

    /// This body published NO hurtbox: nothing can reach it.
    ///
    /// For a family that has not adopted [`Self::reached_by`] — a consumer whose
    /// strike geometry is still its own — this is the part of the shared rule it
    /// owes anyway. A caller that asks [`Self::reached_by`] gets it for free and
    /// must not ask twice.
    pub fn is_intangible(&self) -> bool {
        self.volumes
            .is_some_and(super::components::DamageableVolumes::intangible)
    }

    /// The volumes this body is hit on, each cut where it is when a portal
    /// pair cuts it (`docs/systems/portals.md`):
    /// its published parts, else its coarse box, and none when intangible.
    /// The rule of [`strike_reaches_victim`], in pieces.
    pub fn hurt_pieces(
        &self,
        passages: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> ambition_platformer2d_core::frame::thread::Partition {
        hurt_pieces_of(
            self.entity,
            self.kinematics,
            self.aabb,
            self.volumes,
            passages, room,
        )
    }

    /// Does `world_volume` reach the geometry this body actually published?
    ///
    /// The single victim-geometry rule, applied to the victim that owns it.
    pub fn reached_by(&self, world_volume: &ambition_platformer2d_core::CombatVolume) -> bool {
        strike_reaches_victim(world_volume, self.volumes, self.aabb, self.kinematics)
    }

    /// Contact of the physical source body with this victim's admitted path.
    pub fn contact_along(
        &self,
        cells: &ae::frame::material_cast::MaterialCastCells<'_>,
        geometry: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Result<Option<super::components::BodySweepContact>, ae::frame::thread::Refusal> {
        resolve_hurt_material(self.volumes, self.kinematics, self.aabb)
            .swept_body_contact(self.entity, self.kinematics, self.motion, self.crossed, geometry, room, cells)
    }

    /// Sweep against one region in this body's material frame.
    pub fn contact_along_region(
        &self,
        region: ae::CombatVolume,
        cells: &ae::frame::material_cast::MaterialCastCells<'_>,
        geometry: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    ) -> Result<Option<super::components::BodySweepContact>, ae::frame::thread::Refusal> {
        let mut regions = super::components::DamageableVolumes::default();
        regions.replace_body_volumes(std::iter::once(region));
        regions.swept_body_contact(self.entity, self.kinematics, self.motion, self.crossed, geometry, room, cells)
    }

    /// The "away" axis in the VICTIM's local frame (§B11).
    ///
    /// Not the world axis: under sideways gravity the pair separates along
    /// world-Y, which is exactly when a screen-X comparison degenerates.
    pub fn knockback_side(&self) -> ae::Vec2 {
        self.frame
            .map(|frame| frame.basis())
            .unwrap_or(ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR))
            .side
    }

    /// Accumulated damage and weight, the two CM1 knockback-growth inputs.
    /// Absent components answer with the inert defaults rather than skipping
    /// the body.
    pub fn knockback_growth_inputs(&self) -> (i32, f32) {
        (
            self.health.map(|h| h.damage_taken()).unwrap_or(0),
            self.tuning.map(|ct| ct.weight).unwrap_or(1.0),
        )
    }
}

/// Apply each live hitbox's damage to the bodies it reaches.
///
/// Body-owned melee (`FollowOwner`) resolves every attacker side through ONE
/// victim loop: self exclusion, combat relationship, overlap, per-hitbox dedup,
/// and victim-specific knockback are identical for human- and brain-controlled
/// bodies. The remaining `Player` + `World` branch is deliberately not melee: it
/// is the legacy wielded world-AOE primitive consumed as a broadcast volume.
/// Everything this sweep knows about the body that SWUNG, keyed by that body.
///
/// ⭐⭐ FIVE QUERIES THAT WERE ALWAYS ASKED THE SAME QUESTION. Each of these was
/// a separate top-level parameter, and every single call site read it with
/// `.get(hitbox.owner)` — so the entity was repeated at each use and the fact
/// that they are one subject was expressible only by a shared `attacker_` name
/// prefix. The accessors take the owner once and return the FACT, so a call
/// site asks for the attacker's rage rather than for a health component it then
/// has to reduce.
///
/// ⛔ AND THERE WERE SIX, BECAUSE TWO OF THEM WERE THE SAME QUERY.
/// `attacker_playback` and `attacker_moves` were both
/// `Query<&MovePlayback>` on the swing owner — one read for the stale-queue
/// hash, one for the already-hit list — so the system carried two independent
/// borrows of one component to answer two questions about it. Collapsing them
/// is a removal, not a rename.
#[derive(bevy::ecs::system::SystemParam)]
pub struct AttackerFacts<'w, 's> {
    aggression: Query<'w, 's, &'static ActorAggression>,
    allegiance: Query<'w, 's, (
        Option<&'static ActorFaction>,
        Option<&'static ambition_characters::control::DrivingParticipant>,
        Option<&'static crate::targeting::MatchTeam>,
    )>,
    health: Query<'w, 's, &'static ambition_characters::actor::BodyHealth>,
    stale: Query<'w, 's, &'static crate::stale::BodyStaleMoves>,
    playback: Query<'w, 's, &'static crate::moveset::MovePlayback>,
}

impl AttackerFacts<'_, '_> {
    /// The DAMAGE-side per-entity override: a specific body this one has decided
    /// to oppose, which lets a hit land on a same-faction target without
    /// re-tagging factions.
    fn grudge(&self, owner: Entity) -> Option<crate::components::Grudge> {
        self.aggression.get(owner).ok().and_then(|a| a.grudge)
    }

    /// Accumulated damage, for RAGE. A body with no health pool has taken none.
    fn damage_taken(&self, owner: Entity) -> i32 {
        self.health.get(owner).map(|h| h.damage_taken()).unwrap_or(0)
    }

    /// How many times the move being swung has already been thrown. A body with
    /// no live move or no queue has thrown nothing, and answers zero.
    fn staleness(&self, owner: Entity) -> u32 {
        match (self.playback.get(owner), self.stale.get(owner)) {
            (Ok(playback), Ok(queue)) => {
                queue.occurrences(crate::stale::stale_move_hash(&playback.spec.id))
            }
            _ => 0,
        }
    }

    /// The per-strike dedup accumulator that keeps a multi-tick Active window
    /// from re-smashing the same breakable every frame. A body with no playback
    /// answers with an empty list and still strikes.
    fn already_hit(&self, owner: Entity) -> Vec<String> {
        self.playback
            .get(owner)
            .map(|pb| pb.hit_targets.clone())
            .unwrap_or_default()
    }
}

/// Register every message [`StrikeOutcomeWriters`] can write.
///
/// ⛔⛔ THE LIST AND THE STRUCT MUST CHANGE TOGETHER, AND THIS EXISTS BECAUSE
/// THEY ONCE DID NOT. Adding `ParriedBodyHit` to the writer struct broke nine
/// tests in another crate, in a way no compiler could see: those apps
/// hand-listed `HitEvent`, `LandedBodyHit` and `VfxMessage` — precisely the set
/// the system needed at the time — and a `MessageWriter` for an unregistered
/// message panics inside `Main::run_main` with the underlying message swallowed,
/// so the whole diagnostic was "a system panicked".
///
/// ⇒ A hand-listed set of dependencies is a POPULATION, and adding to the source
/// does not update the lists. Every app that runs [`apply_hitbox_damage`] calls
/// this instead of enumerating, so the next output added to the struct reaches
/// all of them at once.
pub fn register_strike_outcome_messages(app: &mut bevy::prelude::App) {
    app.add_message::<crate::damage_box::DamageBoxRequest>();
    app.add_message::<VfxInRoom>();
    app.add_message::<HitEvent>();
    app.add_message::<LandedBodyHit>();
    app.add_message::<ParriedBodyHit>();
    app.add_message::<crate::guard::DeflectedBodyHit>();
}

/// Everything the strike sweep PUBLISHES, in one parameter.
///
/// These four are the system's OUTPUTS, which is a group a reader can name, so
/// the next publication belongs here rather than in another top-level slot.
///
/// ⓘ Bevy's system-parameter limit is 16 and this system was at it, which is
/// what prompted the grouping — but the limit is worth knowing about for how it
/// FAILS, not as a justification. A seventeenth parameter does not report "too
/// many parameters": the function silently stops satisfying `IntoSystem`, and
/// every `.chain()` mentioning it instead reports that a tuple of function types
/// does not implement `Curve` — screens of `bevy_math::curve` diagnostics for a
/// combat change that touched no curve. The error names nothing that appears in
/// the edit that caused it.
#[derive(bevy::ecs::system::SystemParam)]
pub struct StrikeOutcomeWriters<'w, 's> {
    pub hit_events: crate::HitWriter<'w, 's>,
    /// Overlap.
    pub landed: MessageWriter<'w, LandedBodyHit>,
    /// A perfect shield caught it.
    pub parried: MessageWriter<'w, ParriedBodyHit>,
    /// A guard turned it aside (`crate::guard`).
    pub deflected: MessageWriter<'w, crate::guard::DeflectedBodyHit>,
}

/// Where a victim can be reached this tick: the box around its hurt parts
/// and its guards; anywhere, when a pair cuts it; nowhere, when it has
/// neither.
#[derive(Clone, Copy, Debug)]
enum VictimReach {
    Anywhere,
    Within(ae::Aabb),
    Nowhere,
}

/// Whether two boxes touch, edges included, with a pixel to spare: the broad
/// phase must never reject a pair the exact test accepts.
fn boxes_touch(a: ae::Aabb, b: ae::Aabb) -> bool {
    const SPARE: f32 = 1.0;
    a.min.x <= b.max.x + SPARE && b.min.x <= a.max.x + SPARE && a.min.y <= b.max.y + SPARE && b.min.y <= a.max.y + SPARE
}

/// A volume of a ranked move, placed once a tick: who owns it, its rank, its
/// pieces, where it strikes from, and whether a guard can turn it.
struct RankedStrike<'a> {
    entity: Entity,
    owner: Entity,
    rank: crate::moveset::StrikeRank,
    pieces: Vec<ae::frame::thread::VolumePiece>,
    source: ae::Vec2,
    meets_guard: bool,
    targets: ambition_hit_spec::HitTargets,
    exclusions: Option<&'a crate::strike::HitboxExclusions>,
    target: Option<&'a crate::strike::HitboxTarget>,
}

/// A guard of a body and its pieces, cut by the body's own room and transit.
type CutGuard = (crate::guard::GuardPiece, Vec<ae::frame::thread::VolumePiece>);

struct TurnedStrike<'a> {
    guard: u8,
    contact: ae::Vec2,
    strike_piece: &'a ae::frame::thread::VolumePiece,
    guard_piece: &'a ae::frame::thread::VolumePiece,
}

/// The guard that turns aside a strike of `strike` pieces from `source`, and
/// where they touch. A guard turns a strike that meets it from a side it
/// covers.
fn turned_aside<'a>(
    strike: &'a [ae::frame::thread::VolumePiece],
    source: ae::Vec2,
    guards: &'a [CutGuard],
) -> Result<Option<TurnedStrike<'a>>, ae::frame::thread::Refusal> {
    let numeric = |fault| ae::frame::thread::Refusal { path: Vec::new(), link: None,
        reason: ae::frame::thread::RefusalReason::Numeric(fault) };
    for (guard, guard_pieces) in guards {
        for sp in strike {
            for gp in guard_pieces.iter().filter(|gp| sp.meets(gp)) {
                let source = gp.uncarry(sp.carry(source).map_err(numeric)?).map_err(numeric)?;
                if guard.covers(source)? { return Ok(Some(TurnedStrike { guard: guard.guard, contact: midpoint(sp.center(), gp.center()), strike_piece: sp, guard_piece: gp })); }
            }
        }
    }
    Ok(None)
}

/// Where a hit comes from: a placed volume's own centre, a carried one's
/// owner. The knockback direction and the portal cut start there.
fn spatial_source_of(hitbox: &Hitbox, owner_pos: ae::Vec2) -> ae::Vec2 {
    match hitbox.anchor {
        HitboxAnchor::World { center } => center,
        HitboxAnchor::FollowOwner { .. } => owner_pos,
    }
}

/// Where a strike's volume is in live room `room`: its pieces, as the portal
/// pairs cut it, or its whole volume, or the pairs' refusal (what of it still
/// acts then is [`strike_reach`]). A volume the owner carries
/// (it follows the owner) reaches from it: through an opening it goes in the
/// wedge from the owner through the opening's ends, and what it swept beside
/// the opening met the host (its drawing is cut the same way,
/// `ambition_portal2d_presentation::carry`). One placed in the world is cut
/// square on by what it reaches through.
pub fn strike_pieces(
    passages: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    hitbox: &Hitbox,
    owner: Option<&ae::BodyKinematics>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> ambition_platformer2d_core::frame::thread::Partition {
    strike_cut(passages, hitbox, owner, room, false)
}

/// What of a strike acts: its [`strike_pieces`], or, when the pairs refuse
/// its cut, what is in front of the first mouth the refusal reached. The one
/// rule [`apply_hitbox_damage`] resolves by and the combat read model shows.
/// Nothing
/// past a refusing mouth is hit, and a body in front of it still is: a swing
/// beside a mouth whose far side runs out of hops hit nothing at all.
pub fn strike_reach(
    passages: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    hitbox: &Hitbox,
    owner: Option<&ae::BodyKinematics>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> ambition_platformer2d_core::frame::thread::Partition {
    strike_cut(passages, hitbox, owner, room, true)
}

fn strike_cut(
    passages: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    hitbox: &Hitbox,
    owner: Option<&ae::BodyKinematics>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    short_of_refusal: bool,
) -> ambition_platformer2d_core::frame::thread::Partition {
    use ae::frame::thread::{MaterialPrimitive, Refusal, RefusalReason, VolumePiece};
    let numeric = |fault| Refusal { path: vec![], link: None, reason: RefusalReason::Numeric(fault) };
    if matches!(hitbox.anchor, HitboxAnchor::FollowOwner { .. }) {
        let pose = owner.ok_or(Refusal { path: vec![], link: None, reason: RefusalReason::MissingMaterial })?;
        let domain = hitbox.source_volume();
        let material = MaterialPrimitive { domain: &domain, to_world: pose.material_map().map_err(numeric)? };
        return match passages {
            Some(passages) => {
                let cut = passages.body_pieces_reaching(material, hitbox.owner, room);
                if short_of_refusal { passages.short_of_refusal(cut, material, Some(hitbox.owner), room) } else { cut }
            }
            None => VolumePiece::from_material(material).map(|piece| vec![piece]).map_err(numeric),
        };
    }
    let volume = hitbox.world_volume(owner)?;
    let owner_pos = owner.map_or(volume.center(), |owner| owner.pos);
    match passages {
        Some(passages) => {
            let cut = passages.world_pieces(&volume, Some(hitbox.owner), spatial_source_of(hitbox, owner_pos), room);
            if short_of_refusal { passages.short_of_refusal(cut, MaterialPrimitive::world(&volume), None, room) } else { cut }
        }
        None => Ok(vec![VolumePiece::whole(volume)]),
    }
}

fn resolve_hurt_material<'a>(
    published: Option<&'a super::components::DamageableVolumes>,
    body: Option<&ae::BodyKinematics>,
    coarse: &ae::CenteredAabb,
) -> std::borrow::Cow<'a, super::components::DamageableVolumes> {
    if let Some(published) = published.filter(|published| published.published()) {
        return std::borrow::Cow::Borrowed(published);
    }
    std::borrow::Cow::Owned(match body {
        Some(body) => super::components::DamageableVolumes::body_box(body.canonical_size * 0.5),
        None => super::components::DamageableVolumes::world_box(coarse.aabb()),
    })
}

/// Project admitted hurt material into reusable world-volume storage.
/// A refusal clears the output. Portal partition is a separate operation.
pub fn hurt_volumes_of(
    body: Option<&ae::BodyKinematics>,
    coarse: &ae::CenteredAabb,
    published: Option<&super::components::DamageableVolumes>,
    out: &mut Vec<ae::CombatVolume>,
) -> Result<(), ae::frame::thread::Refusal> {
    resolve_hurt_material(published, body, coarse).write_world_volumes(body, out)
}

/// Resolve published hurt material and cut it with the current room policy.
pub fn hurt_pieces_of(
    owner: Entity,
    body: Option<&ae::BodyKinematics>,
    coarse: &ae::CenteredAabb,
    published: Option<&super::components::DamageableVolumes>,
    geometry: Option<&ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>,
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
) -> ae::frame::thread::Partition {
    resolve_hurt_material(published, body, coarse).pieces(owner, body, geometry, room)
}

pub fn apply_hitbox_damage(
    cabins: ambition_platformer2d_world::cabins::CabinAccess,
    // ⭐ THE MOVE INSTANCE RIDES ALONG, `Option` because this system resolves
    // volumes that no move spawned (an ability's own box, a hazard). See
    // `crate::moveset::AttackerMoveInstance`: `None` here means no move claims
    // the verdict, which is not the same as instance 0.
    mut hitboxes: Query<(
        Entity,
        &Hitbox,
        &HitSource,
        &mut HitboxHits,
        Option<&crate::moveset::AttackerMoveInstance>,
        Option<&crate::allegiance::AttackAllegiance>,
        &mut crate::strike::FixedStrikeFeaturePulse,
        Option<&crate::strike::HitboxExclusions>,
        Option<&crate::HitOrigin>,
        Option<&crate::strike::HitboxTarget>,
        // The verb families of the move this volume belongs to.
        Option<&crate::moveset::StrikeVerbs>,
    )>,
    // Owner-position fallback when the owner carries no `CenteredAabb`
    // (bare test bodies); every real body — player included — publishes one.
    owner_kin: Query<&ambition_platformer2d_core::BodyKinematics>,
    // Friendly-fire policy (the DAMAGE side; targeting is `FactionRelations`).
    // Optional so minimal headless tests that don't stand up the plugin still run
    // (fall back to the default: friendly fire OFF — same-faction allies safe).
    // AE6: resolved match rules, not the world's baseline toggle, of the
    // strike's own live room.
    tuning: crate::rules::CombatTuningOf,
    // These components narrow hostile melee to complete combat bodies; victim-side resolution
    // owns their actual semantics.
    victims: Query<
        StrikeVictim,
        (
            With<ambition_platformer2d_core::BodyMotionFacts>,
            With<ambition_platformer2d_core::BodyShieldState>,
            With<ambition_characters::actor::BodyCombat>,
        ),
    >,
    // EVERYTHING KNOWN ABOUT THE BODY THAT SWUNG — grudge, team, rage,
    // staleness and its already-hit list. All read-only, so they may overlap the
    // victim query, and all keyed by the swing owner, which is why they are one
    // parameter rather than five. See `AttackerFacts`.
    attacker: AttackerFacts,
    // THE SIBLING VOLUMES of whatever move is swinging — read-only, so it
    // overlaps the `hitboxes` query above on `Hitbox` without conflicting
    // (only `HitboxHits` is taken mutably there).
    //
    // This is the whole of the sweetspot rule's input: which other volumes one
    // move has live right now, and which of them the author wrote first.
    strike_ranks: Query<(
        Entity, &Hitbox, &crate::moveset::StrikeRank,
        Option<&crate::strike::HitboxExclusions>, Option<&crate::strike::HitboxTarget>,
    )>,
    // EVERY VICTIM'S GUARD, taken mutably and looked up by entity like the
    // attacker rows below. This is where a perfect shield CATCHES a strike, so
    // the guard is written, not read — see the parry arm in the victim loop.
    // `BodyShieldState` is deliberately absent from `StrikeVictim` so this is
    // the system's only access to it.
    mut guards: Query<&mut ambition_platformer2d_core::BodyShieldState>,
    // The parts of each body that turn strikes aside, where they are this
    // tick (`crate::guard`): asked before the body.
    turning: Query<&crate::guard::GuardVolumes>,
    // Live Hitbox state is authoritative for damage; presentation projections must
    // not gate it. One parameter rather than four — see `StrikeOutcomeWriters`.
    mut out: StrikeOutcomeWriters,
    // A strike reaches only the bodies of its own live room (OW1 cut 4).
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // ⭐ WHERE A VOLUME IS when a portal pair cuts it: a strike that reaches
    // through a pair hurts at its far end, and a body half through is hit at
    // both (`docs/systems/portals.md`). Absent in
    // a composition with no portals: every volume is whole.
    passages: Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
) {
    if hitboxes.is_empty() {
        return;
    }
    // Each victim's pieces, cut once a tick.
    let mut victim_pieces: std::collections::BTreeMap<Entity, ae::frame::thread::Partition> = std::collections::BTreeMap::new();
    // Each victim's guards, cut once a tick.
    let mut victim_guards: std::collections::BTreeMap<Entity, Result<Vec<CutGuard>, ae::frame::thread::Refusal>> = std::collections::BTreeMap::new();
    // ⭐⭐ THE PULSE'S LEDGER, collected here and written to every sibling after
    // the sweep. `(striker, owner, victim)`.
    //
    // ⛔⛔ "ONE SWING LANDS ONCE" WAS NOT WHAT THE ARBITRATION ABOVE
    // IMPLEMENTED. It resolves a TIE — which of two overlapping volumes takes a
    // body reached by both, on one tick — and the ledger it deduplicates
    // against belonged to ONE hitbox. So a victim struck by the sourspot on one
    // tick, stepping into the sweetspot on the next, was unknown to the
    // sweetspot's own empty ledger and was hit AGAIN by the same swing. Both
    // orders, and no test could see it: they placed the victim where both
    // volumes overlapped AT ONCE, which is the tie and not the invariant.
    //
    // ⚠ A DESIGN COLLISION, not an oversight. The arbitration's own note
    // defended "a sourspot whose sweetspot window has closed is free again on
    // the very next tick, which is what a lingering late hit should be" — and
    // that sentence and "one swing lands once" cannot both be true of
    // independent per-volume ledgers. The pulse is the level that owns both: a
    // late sourspot is the SAME pulse and does not re-hit, while a genuine
    // multi-hit puts a GAP in Active time and earns its second hit.
    let mut pulse_records: Vec<(Entity, Entity, Entity)> = Vec::new();
    let owner_position = |hitbox: &Hitbox| match hitbox.anchor {
        HitboxAnchor::FollowOwner { .. } => owner_kin.get(hitbox.owner).ok().map(|kin| kin.pos),
        HitboxAnchor::World { center } => Some(center),
    };
    // Where a strike is: its live room and its pieces. Each volume is placed
    // by its own anchor, carrier and room, also when another volume of the
    // same move asks about it.
    let place = |hitbox_entity: Entity, hitbox: &Hitbox| {
        // The strike's live room: the volume's own, else its owner's. Two
        // live rooms share one local frame, so a body at the same place
        // in another room is not in reach.
        let room = rooms.stamped(hitbox_entity).or_else(|| rooms.of(hitbox.owner));
        (room, strike_reach(passages.as_deref(), hitbox, owner_kin.get(hitbox.owner).ok(), room))
    };
    let mut ordered = None;
    // Where each victim can be reached this tick (`VictimReach`), worked out
    // once.
    let mut victim_reach: std::collections::BTreeMap<Entity, VictimReach> = std::collections::BTreeMap::new();
    // The ranked volumes live this tick, each placed once: a victim loop asks
    // about each sibling for each body.
    let ranked: Vec<RankedStrike<'_>> = strike_ranks
        .iter()
        .filter_map(|(entity, hitbox, rank, exclusions, target)| {
            let owner_pos = owner_position(hitbox)?;
            Some(RankedStrike {
                entity,
                owner: hitbox.owner,
                rank: *rank,
                pieces: place(entity, hitbox).1.ok()?,
                source: spatial_source_of(hitbox, owner_pos),
                meets_guard: hitbox.meets_guard(),
                targets: hitbox.properties.targets,
                exclusions,
                target,
            })
        })
        .collect();
    for (hitbox_entity, hitbox, cause, mut hits, move_instance, captured, mut feature_pulse, exclusions, origin, target, verbs) in &mut hitboxes {
        let Some(owner_pos) = owner_position(hitbox) else {
            continue;
        };
        let Ok(world_volume) = hitbox.world_volume(owner_kin.get(hitbox.owner).ok()) else { continue; };
        // ⭐⭐ WHERE THE HIT CAME FROM IS THE ANCHOR'S QUESTION, NOT THE OWNER'S.
        // `world_volume` already ignores `owner_pos` for a `World` anchor, but
        // the knockback DIRECTION and `source_pos` still read it — so the same
        // explosion threw a victim differently depending on where the entity
        // CREDITED with it happened to be standing. ⇒ A steered bolt centres its
        // blast at the bolt while its owner is the caster, so a curved shot
        // struck from one side and launched away from the caster on the other.
        //
        // ⛔ ATTRIBUTION IS A DIFFERENT QUESTION AND KEEPS ITS OWN FIELD.
        // `hitbox.owner` still answers "who is credited" for kills, grudges and
        // staleness; this answers "what did the victim get hit BY", and a blast
        // is hit by the blast.
        let spatial_source = spatial_source_of(hitbox, owner_pos);
        let (faction, driver, team) = attacker.allegiance.get(hitbox.owner).unwrap_or_default();
        let live_side = crate::targeting::Combatant {
            faction: faction.copied().unwrap_or_else(|| actor_faction_from_hit_side(hitbox.source)),
            driver,
            team,
        };
        let source_side = match hitbox.anchor {
            HitboxAnchor::FollowOwner { .. } => live_side,
            HitboxAnchor::World { .. } => captured.map_or(live_side, |side| side.as_combatant()),
        };

        // Every strike uses these body contacts. Side controls damage permission;
        // cause describes the result.
        let body_source = (hitbox.source != HitSide::Neutral).then_some(*cause);

        let (strike_room, pieces) = place(hitbox_entity, hitbox);
        let Ok(pieces) = pieces else { continue; };
        // What a feature (a boss, a breakable) is hit by: the pieces, when a
        // pair cut the strike; else the volume, whole.
        let cut = pieces.len() != 1 || !pieces[0].source_bounds().is_empty();
        let feature_pieces = || if cut { pieces.clone() } else { Vec::new() };
        if let Some(source_kind) = body_source {
            let owner_grudge = attacker.grudge(hitbox.owner);
            // Sort victims once per tick when a strike can reach bodies.
            let ordered = ordered.get_or_insert_with(|| {
                let mut rows: Vec<_> = victims.iter().collect();
                rows.sort_by(|a, b| {
                    victim_identity_key(a.sim_id.map(|id| id.as_str()))
                        .cmp(&victim_identity_key(b.sim_id.map(|id| id.as_str())))
                });
                rows
            });

            // ⛔⛤ IN A STABLE ORDER, NOT QUERY ORDER. This was
            // `for victim in &victims` — Bevy archetype order — and a rewind
            // need not reproduce it. One strike reaching TWO victims on one tick
            // then damaged them in an order the resimulation could disagree
            // about, and the damage road writes shared state on the way through
            // (hitstop, the attacker's own contact facts, a spent ledger), so
            // the order is not private to each victim.
            //
            // ⭐ THE PROJECTILE ROAD ALREADY HAD THIS AUTHORITY and the melee
            // road never adopted it: `victim_identity_key` is used twice in
            // `projectile/systems.rs` and nowhere else. One rule, one key, both
            // roads — rather than two answers to "which victim first".
            //
            // ⚠ TWO VICTIMS THAT BOTH LACK A `SimId` STILL COMPARE EQUAL, and
            // `victim_identity_key`'s own doc says why that cannot be repaired
            // here: `Entity` does not survive a rewind and every geometric key
            // is already spent. That residue is a CONSTRUCTION question — a
            // damageable rollback-authoritative body should carry identity by
            // the time it reaches a resolver — and it is not made worse by
            // ordering the rest.
            // The rules of the strike's room: two live rooms can play under
            // two games' rules.
            let room_rules = tuning.in_room(strike_room);
            let ruleset_growth = room_rules.map(|t| t.knockback_growth).unwrap_or_default();
            let rules = room_rules.unwrap_or_default();
            let friendly_fire = room_rules.map(|t| t.damage_policy()).unwrap_or_default();
            // What the strike can touch at most, when no pair cuts it: the
            // broad phase below rejects a body none of whose parts it reaches.
            let strike_bounds = (!cut).then(|| world_volume.bounds());
            for victim in ordered.iter() {
                // Identity beats every relationship rule. Friendly fire, match
                // teams, and grudges can decide whether TWO bodies may fight;
                // none of them can make one body become its own victim.
                // ⛔⛔ …EXCEPT A HAZARD, WHICH HAS NO SELF TO EXCLUDE. This is
                // the collision Jon's four questions name: `hitbox.owner` was
                // doing two jobs — WHO IS CREDITED and WHO IS IMMUNE — and the
                // genre wants them to disagree. Your own bomb hurts you, and you
                // still placed it.
                //
                // ⭐ Splitting them here rather than at attribution is what lets
                // the owner stay the placing FIGHTER (so a kill is credited, a
                // grudge is tracked, and a rollback names the same body) while
                // the blast still catches them. `DamageTeam::Environment` says
                // the same thing one layer down: it damages Player, Enemy and
                // Neutral, with no exception carved for whoever spawned it.
                if victim.entity == hitbox.owner && hitbox.source != HitSide::Environment {
                    continue;
                }
                if target.is_some_and(|target| target.0 != victim.entity)
                    || exclusions.is_some_and(|excluded| excluded.bodies.contains(&victim.entity))
                {
                    continue;
                }
                // Spent contacts are the common case for a sustained strike.
                // This lookup also precedes room, relation and geometry work.
                // Repeating windboxes never add the victim to this ledger.
                if hits.hit.contains(&victim.entity) {
                    continue;
                }
                // PERF: eligibility is cheaper than constructing a victim's
                // published hurt volumes, guard reach, and portal cut. These
                // checks are read-only and do not affect strike arbitration:
                // reject bodies that cannot receive this strike BEFORE the
                // lazy broad-phase cache materializes their geometry. In
                // particular, long-lived boxes mostly revisit the same
                // entries in `HitboxHits` on subsequent ticks.
                // Structural tangibility gate: a dead body is
                // an intangible corpse — the swing passes through it. Skipping
                // here means NO event and NO impact VFX are produced at the
                // corpse, so a dead thing neither interacts nor presents. (The
                // consume-time `resolve_body_hit` alive check stays as defense.)
                if victim.is_corpse() || !hitbox.properties.targets.permits(victim.hit_posture()) {
                    continue;
                }
                let victim_room = rooms.of(victim.entity);
                if victim_room != strike_room || !cabins.together(hitbox.owner, victim.entity) {
                    continue;
                }
                // ⛔ A HAZARD ASKS NO RELATIONSHIP QUESTION EITHER, and routing
                // it through one would be worse than pointless: the faction
                // projection of `Environment` is `Neutral`, and a same-faction
                // rule would then make a bomb harmless to any Neutral body while
                // `DamageTeam::Environment::can_damage(Neutral)` says the
                // opposite. ⇒ One relationship, stated once, in the vocabulary
                // that already had it.
                if hitbox.source != HitSide::Environment
                    && !crate::targeting::damage_lands_between(
                        tuning.relations(),
                        source_side,
                        crate::targeting::Combatant {
                            faction: *victim.faction,
                            driver: victim.driver,
                            team: victim.team,
                        },
                        friendly_fire,
                        owner_grudge,
                        victim.entity,
                    )
                {
                    continue;
                }
                // THE BROAD PHASE: only an eligible victim needs reach geometry.
                // Bodies threaded by a portal remain conservatively Anywhere;
                // exact piece collision and sweetspot arbitration below are
                // unchanged. Cache the envelope once per eligible victim/tick.
                let reach = *victim_reach.entry(victim.entity).or_insert_with(|| {
                    if passages.as_deref().is_some_and(|p| p.cuts_in(victim_room, Some(victim.entity))) {
                        return VictimReach::Anywhere;
                    }
                    let hurt = victim.hurt_pieces(None, victim_room).into_iter().flatten().map(|piece| piece.world_volume().bounds());
                    let guarded: Result<Option<ae::Aabb>, ae::frame::thread::Refusal> = turning
                        .get(victim.entity).into_iter().flat_map(|turning| &turning.pieces)
                        .try_fold(None, |bounds: Option<ae::Aabb>, guard| {
                            let next = guard.world_volume()?.bounds();
                            Ok(Some(bounds.map_or(next, |bounds| ae::Aabb {
                                min: bounds.min.min(next.min), max: bounds.max.max(next.max),
                            })))
                        });
                    let guarded = match guarded {
                        Ok(bounds) => bounds,
                        Err(_) => return VictimReach::Anywhere,
                    };
                    hurt.chain(guarded)
                        .reduce(|a, b| ae::Aabb { min: a.min.min(b.min), max: a.max.max(b.max) })
                        .map_or(VictimReach::Nowhere, VictimReach::Within)
                });
                match (strike_bounds, reach) {
                    (_, VictimReach::Nowhere) => continue,
                    (Some(strike), VictimReach::Within(within)) if !boxes_touch(strike, within) => {
                        continue;
                    }
                    _ => {}
                }
                // Cut by the victim's own room and transit, not the strike's:
                // the pieces are kept for each strike of the tick.
                let hurt = victim_pieces.entry(victim.entity).or_insert_with(|| {
                    let threaded = passages.as_deref().filter(|p| p.cuts_in(victim_room, Some(victim.entity)));
                    victim.hurt_pieces(threaded, victim_room)
                });
                let Ok(hurt) = hurt else { continue; };
                let guards_here = victim_guards.entry(victim.entity).or_insert_with(|| {
                    let threaded = passages.as_deref().filter(|p| p.cuts_in(victim_room, Some(victim.entity)));
                    turning.get(victim.entity).map_or_else(
                        |_| Ok(Vec::new()),
                        |turning| {
                            turning
                                .pieces
                                .iter()
                                .map(|guard| {
                                    let cut = guard.pieces(threaded, victim.entity, victim_room);
                                    cut.map(|pieces| (*guard, pieces))
                                })
                                .collect()
                        },
                    )
                });
                let Ok(guards_here) = guards_here else { continue; };
                // ⭐ A GUARD IS ASKED BEFORE THE BODY. A strike that meets a
                // guard from a side it covers is turned aside and reaches
                // nothing behind it, whether or not it also reaches the body:
                // the shield is in front. Like a parry it is a negation (no
                // damage, no `LandedBodyHit`), and the strike is recorded as
                // having reached this body so it cannot reach it again.
                //
                // An unblockable strike and a windbox pass every guard: the
                // first breaks through a guard by its contract, and the second
                // only pushes.
                let turned = if hitbox.meets_guard() {
                    match turned_aside(&pieces, spatial_source, guards_here) {
                        Ok(turned) => turned, Err(_) => continue,
                    }
                } else { None };
                // The piece of the strike that reaches a piece of the victim.
                let reach = pieces
                    .iter()
                    .find_map(|sp| hurt.iter().find(|vp| sp.meets(vp)).map(|vp| (sp, vp.clone())));
                if turned.is_none() && reach.is_none() {
                    continue;
                }
                // ⭐ THE SWEETSPOT WINS. A move that authors a tip and a base
                // has both live at once, and a body standing between them is
                // reached by both — so one swing landed twice, for two
                // different damages and two knockbacks, until this.
                //
                // The victim takes the FIRST-AUTHORED volume that reaches it
                // and no other: the loser stands down whenever a lower-ranked
                // sibling of the same move also reaches this body. Asked from
                // the LOSER's side deliberately — it needs no shared ledger and
                // no write, so there is no order for two writers to disagree
                // about, and a sourspot whose sweetspot window has closed is
                // free again on the very next tick, which is what a lingering
                // late hit should be.
                //
                // ⛔ A GUARD IS PART OF WHAT A VOLUME REACHES. The guard used to
                // be asked before this rule, so a sourspot that met the shield
                // was turned aside while the sweetspot landed on the body: one
                // swing deflected and landed. A sibling that the guard turns
                // aside has reached this body as surely as one that hits it.
                if let Some(me) = ranked.iter().find(|ranked| ranked.entity == hitbox_entity) {
                    let outranked = ranked.iter().try_fold(false, |outranked, sibling| {
                        if outranked { return Ok(true); }
                        if !sibling.targets.permits(victim.hit_posture())
                            || sibling.owner != hitbox.owner || sibling.rank >= me.rank
                            || sibling.target.is_some_and(|target| target.0 != victim.entity)
                            || sibling.exclusions.is_some_and(|excluded| excluded.bodies.contains(&victim.entity)) {
                            return Ok(false);
                        }
                        if sibling.pieces.iter().any(|sp| hurt.iter().any(|vp| sp.meets(vp))) { return Ok(true); }
                        Ok(sibling.meets_guard && turned_aside(&sibling.pieces, sibling.source, guards_here)?.is_some())
                    });
                    let Ok::<_, ae::frame::thread::Refusal>(outranked) = outranked else { continue; };
                    if outranked {
                        continue;
                    }
                }
                if let Some(turned) = turned {
                    let contact = crate::guard::DeflectContact::at(turned.strike_piece, turned.guard_piece,
                        spatial_source, owner_kin.get(victim.entity).map_or(victim.aabb.center, |kin| kin.pos), turned.contact,
                        passages.as_deref().and_then(|p| p.motion_for(hitbox.owner, strike_room)),
                        passages.as_deref().and_then(|p| p.motion_for(victim.entity, victim_room)));
                    let Ok(contact) = contact else { continue; };
                    hits.hit.insert(victim.entity);
                    pulse_records.push((hitbox_entity, hitbox.owner, victim.entity));
                    out.deflected.write(crate::guard::DeflectedBodyHit {
                        defender: victim.entity,
                        attacker: hitbox.owner,
                        hitbox: hitbox_entity,
                        guard: turned.guard,
                        contact,
                        damage: hitbox.damage,
                    });
                    continue;
                }
                let Some((strike_piece, victim_piece)) = reach else {
                    continue;
                };
                // The strike's own chart into the victim's own: through the pair
                // the strike piece was carried by, back through the victim's.
                let Ok(victim_root) = victim_piece.path_transform().and_then(|map| map.inverse()) else { continue; };
                let Ok(into_victim) = strike_piece.path_transform().and_then(|map| map.then(victim_root)) else { continue; };
                let Ok(material_into_victim) = strike_piece.transform().then(victim_root) else { continue; };
                let Ok(from_victim) = into_victim.inverse() else { continue; };
                let through = strike_piece.is_carried() || victim_piece.is_carried();
                // Where they touch: in the chart they meet in.
                let impact = if through {
                    midpoint(strike_piece.center(), victim_piece.center())
                } else {
                    midpoint(victim.aabb.center, world_volume.center())
                };
                let Ok(source_here) = into_victim.point(spatial_source) else { continue; };
                // A PERFECT SHIELD CATCHES THE STRIKE, and it is resolved HERE
                // because this is the one seam every body-strike passes through.
                // The two damage roads below it did not agree: the primary
                // player's refused a parried hit inside `body_vulnerable`, and
                // the actor road — which is the road every match fighter takes —
                // never asked at all, so a fighter's parry was an ordinary block
                // that spent guard and paid shieldstun.
                //
                // A caught parry is a NEGATION, not a block. No damage event, and
                // no `LandedBodyHit`: the attacker's move did not connect, so it
                // neither confirms an on-hit cancel nor wears itself out on the
                // stale queue. The strike is still recorded as having reached
                // this victim so it cannot re-reach it while the window is open.
                // ⛔⛔ A WINDBOX CANNOT BE PARRIED. Its authored contract is that
                // it PUSHES and does nothing else — no damage, no hitstun, NO
                // SHIELD — and a parry is the strongest form of the thing it
                // says it does not interact with. Caught here, a gust produced
                // no push at all, so a defender could simply parry the wind.
                //
                // ⭐ THE FACT IS ALREADY ON THE HITBOX (`reaction`), which is
                // why this reads as one condition rather than a new channel.
                //
                // ⭐⭐ AND THE OTHER HALF IS FIXED TOO — this paragraph used to
                // say it was not. Ordinary guard resolution happens later, and
                // `GuardUnderFire::offered_to` returns `None` for a flinchless
                // knockback, so a gust spends no shield integrity, charges no
                // shieldstun and applies no pushback. The fact rode the
                // knockback that was already going there; no channel was added.
                // An unblockable strike is not parried either: a parry is a
                // guard (S0.3).
                if hitbox.meets_guard() {
                    if let Ok(mut shield) = guards.get_mut(victim.entity) {
                        if shield.parrying() {
                            shield.catch_parry();
                            hits.hit.insert(victim.entity);
                            pulse_records.push((hitbox_entity, hitbox.owner, victim.entity));
                            // ⭐ THE SUCCESSFUL DEFENCE, SAID OUT LOUD. Everything
                            // above this line negates the strike; this is the only
                            // place that reports the negation happened, and it is
                            // written before the `continue` that ends the victim's
                            // participation in the ordinary damage road.
                            out.parried.write(ParriedBodyHit {
                                defender: victim.entity,
                                attacker: hitbox.owner,
                                hitbox: hitbox_entity,
                                contact: impact,
                            });
                            continue;
                        }
                    }
                }

                let victim_body = victim.aabb.aabb();
                // Knockback side in the victim's LOCAL frame (§B11): under
                // sideways gravity the attacker and victim separate along
                // world-Y, exactly when a screen-X comparison degenerates.
                let side = victim.knockback_side();
                let dir = if let HitboxKnockback::DirectedFeelScale { dir, .. } = hitbox.knockback {
                    dir
                } else if (victim_body.center() - source_here).dot(side) >= 0.0 {
                    1.0
                } else {
                    -1.0
                };
                let (victim_damage_taken, victim_weight) = victim.knockback_growth_inputs();
                // RAGE, and it is the mirror of the percent mechanic. The
                // victim's damage already scaled that launch; without this the
                // fighter behind is punished twice — easier to launch and no
                // harder to launch with. `1.0` in a game that declares no rage.
                let rage = rules.rage_scale(attacker.damage_taken(hitbox.owner));
                // STALING, which is ONE number with TWO jobs and used to be
                // applied as though it had one. It still scales the DAMAGE this
                // hit deals, further down this same loop, unchanged.
                let stale = rules.stale_scale(attacker.staleness(hitbox.owner));
                // Staling scales percent-based launch growth, not its base.
                // Rage scales the entire launch. Preserve this split when
                // resolving the shared launch law for combat and AI.
                let growth_scale =
                    rules.victim_percent_knockback_scale * rules.knockback_stale_scale(stale);
                let magnitude = resolved_hitbox_knockback_magnitude(
                    hitbox.knockback,
                    victim_damage_taken,
                    hitbox.properties.weight.resolve(victim_weight),
                    ruleset_growth,
                    growth_scale,
                    rules.growth_base,
                    rules.base_knockback_scale,
                    rage,
                );
                // ⛔ A FEEL SCALE KEEPS TAKING STALING WHOLE. It carries no
                // `base + growth` to split, so there is no percent term for the
                // influence above to ride — and every hazard, dive and
                // projectile in Ambition's PvE is a `FeelScale`. Dropping the
                // stale multiply for them would have been a silent PvE change
                // smuggled in behind a platform-fighter repair.
                let magnitude = match magnitude {
                    HitKnockbackMagnitude::FeelScale(_) => magnitude.scaled(rage * stale),
                    // ⭐ RAGE ALREADY RODE THIS ARM, inside the resolver, which
                    // is the only place that can see whether the launch grows
                    // with percent — a SET launch declines rage and this line
                    // could not tell one from a weak one.
                    HitKnockbackMagnitude::LaunchSpeed(_) => magnitude,
                };
                // Only unit-bearing speed changes between material charts.
                let magnitude = magnitude.in_chart(material_into_victim);
                let Ok(magnitude) = magnitude else { continue; };
                let Ok(victim_in_source) = from_victim.point(victim_body.center()) else { continue; };
                let Ok(launch_dir) = hitbox.launch_world(owner_kin.get(hitbox.owner).ok(), spatial_source, victim_in_source) else { continue; };
                let launch_dir = launch_dir
                    .map(|launch| into_victim.vector(launch.world()).map(ae::hit_response::WorldLaunchDir::from_world))
                    .transpose();
                let Ok(launch_dir) = launch_dir else { continue; };
                let follow = hitbox.autolink().map(|link| -> Result<_, ae::frame::thread::Refusal> {
                    let numeric = |fault| ae::frame::thread::Refusal {
                        path: Vec::new(), link: None, reason: ae::frame::thread::RefusalReason::Numeric(fault),
                    };
                    Ok(ae::hit_response::AutolinkFollow {
                        anchor_world: into_victim.point(hitbox.anchor_world(
                            ae::Vec2::new(link.anchor.0, link.anchor.1), owner_kin.get(hitbox.owner).ok(),
                        )?).map_err(numeric)?,
                        // The ceiling is the source's authored speed, mapped
                        // into the victim's chart as its launch speed is; the
                        // carry share and pull gain are dimensionless.
                        carry: link.carry, pull: link.pull,
                        max_speed: material_into_victim.length(link.max_speed.max(0.0)).map_err(numeric)?,
                        source_vel: into_victim.vector(owner_kin.get(hitbox.owner).map(|kin| kin.vel).unwrap_or(ae::Vec2::ZERO)).map_err(numeric)?,
                    })
                }).transpose();
                let Ok(follow) = follow else { continue; };
                let knockback = Some(HitKnockback {
                    // ⭐ A GUST IS THROWN THE SAME WAY A PUNCH IS — the strength
                    // and direction above are the volume's ordinary authoring —
                    // and what it declines is the INJURY, not the physics. So
                    // the authored KIND is carried through rather than a second
                    // push vector on the volume…
                    //
                    // ⛔⛔ …AND IT IS THE KIND, NOT A BOOL. This lowered to
                    // `flinchless: bool`, which named ONE of the four things a
                    // windbox declines; the other three (the air-dodge refund,
                    // the helplessness clear, the hitlag) went on happening
                    // because nothing downstream could still tell a gust from a
                    // weak punch. See `HitReaction`.
                    reaction: if hitbox.windbox().is_some() {
                        ae::hit_response::HitReaction::Windbox
                    } else {
                        ae::hit_response::HitReaction::Strike
                    },
                    guard: hitbox.hit_guard(),
                    dir,
                    magnitude,
                    source_pos: source_here,
                    impact_pos: impact,
                    // LOWERED HERE, as the autolink anchor below is: the
                    // volume has the facing and the frame of the body that
                    // threw it, and the reaction of the victim has neither.
                    launch_dir,
                    follow,
                });
                out.hit_events.write_from_move(HitEvent {
                    origin: origin.cloned(),
                    properties: hitbox.properties,
                    contact: None,
                    pieces: Vec::new(),
                    strike_sfx: hitbox.strike_sfx,
                    volume: world_volume.clone(),
                    // the DAMAGE stales with the launch. A move worn out that
                    // still filled the percent meter at full rate would be half a
                    // mechanic — and the floor keeps a fully stale hit a hit.
                    //
                    // ⭐ THE FLOOR IS ONE, OR NONE, and which depends on what the
                    // author wrote. A volume that authors damage keeps at least a
                    // point of it however stale it gets; a volume that authors
                    // NO damage is a WINDBOX, and flooring it to one turned a
                    // push into a hit. The floor was unconditional, so a
                    // damageless volume was unauthorable: you could write
                    // `damage: 0` and the runtime dealt one.
                    damage: staled_damage(hitbox.damage, stale),
                    source: source_kind.clone(),
                    attacker: Some(hitbox.owner),
                    room: strike_room,
                    target: HitTarget::Body(victim.entity),
                    mode: HitMode::Knockback,
                    knockback,
                    status: hitbox.status,
                    ignored_targets: Vec::new(),
                                    attacker_move_instance: move_instance.map(|i| i.0),
                }, verbs);
                out.landed.write(LandedBodyHit {
                    hitbox: hitbox_entity,
                    attacker: hitbox.owner,
                    victim: victim.entity,
                    volume: world_volume.clone(),
                    contact: impact,
                    attacker_move_instance: move_instance.map(|i| i.0),
                });
                // ⭐⭐ A SUSTAINED GUST DOES NOT SPEND ITS HIT-ONCE SLOT. The set
                // exists so a long active window cannot re-hit a stationary
                // target every frame — exactly right for a strike, and exactly
                // wrong for a wind, which is supposed to keep pushing for as
                // long as you stand in it.
                //
                // ⛔ AUTHORED, NOT ASSUMED. A one-shot shove is a windbox too,
                // and it wants the ordinary once-only rule; only a volume that
                // says `repeating` opts out.
                if !hitbox
                    .windbox()
                    .is_some_and(|gust: ambition_entity_catalog::WindboxVolume| gust.repeating)
                {
                    hits.hit.insert(victim.entity);
                }
                pulse_records.push((hitbox_entity, hitbox.owner, victim.entity));
            }

            // Publish the unresolved feature half of the strike after body targets
            // have been resolved. Feature consumers may scan bosses/breakables but
            // must not damage bodies again. A fixed strike publishes this pulse once.
            // A moving strike uses the move's feature hit list.
            let fixed = matches!(hitbox.anchor, HitboxAnchor::World { .. });
            if target.is_none() && (!fixed || !feature_pulse.emitted) {
                if fixed { feature_pulse.emitted = true; }
                out.hit_events.write_from_move(HitEvent { status: None,
                    origin: origin.cloned(),
                    properties: hitbox.properties,
                    contact: None,
                    pieces: feature_pieces(),
                    strike_sfx: hitbox.strike_sfx,
                    volume: world_volume.clone(),
                    damage: hitbox.damage.max(damage_floor(hitbox.damage)),
                    source: source_kind,
                    attacker: Some(hitbox.owner),
                    room: strike_room,
                    target: HitTarget::UnresolvedFeatures,
                    mode: HitMode::Knockback,
                    knockback: None,
                    ignored_targets: attacker.already_hit(hitbox.owner),
                                    attacker_move_instance: move_instance.map(|i| i.0),
                }, verbs);
            }
            continue;
        }
    }

    // THE PULSE RECORDS ITS VICTIMS ON EVERY SIBLING, so a swing that lands
    // with one of its volumes cannot land again with another.
    //
    // ⛔ written AFTER the sweep, not during it: the sweep holds `hits`
    // mutably for the striking box, and the siblings are rows of the same
    // query. Deferring is also what keeps the order irrelevant — a set union
    // is the same however it is built.
    //
    // ⚠ MOVE VOLUMES ONLY. A projectile or a stage hazard has no pulse and no
    // siblings, so it keeps the per-hitbox ledger it always had; membership of
    // a pulse is exactly `StrikeRank`, which only `advance_move_playback`
    // grants.
    let siblings: Vec<(Entity, Entity)> = strike_ranks
        .iter()
        .map(|(entity, hitbox, ..)| (entity, hitbox.owner))
        .collect();
    for (striker, owner, victim) in pulse_records {
        for (sibling, sibling_owner) in &siblings {
            if *sibling_owner != owner || *sibling == striker {
                continue;
            }
            if let Ok((_, _, _, mut hits, ..)) = hitboxes.get_mut(*sibling) {
                hits.hit.insert(victim);
            }
        }
    }
}

pub fn tick_and_despawn_hitboxes(
    mut commands: Commands,
    world_time: Res<WorldTime>,
    mut hitboxes: Query<(Entity, &mut HitboxLifetime), With<Hitbox>>,
    // A strike's window runs at its room's pace: a held room keeps it open
    // (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let dt = world_time.sim_dt();
    for (entity, mut lifetime) in &mut hitboxes {
        lifetime.remaining_s -= dt * freeze.scale_of(entity);
        if lifetime.remaining_s <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

// The former flat melee strike spawns (`spawn_melee_strike` = hitbox + slash from
// one gravity-resolved box, and its `spawn_melee_hitbox` primitive) are deleted:
// melee is a moveset move now, and `advance_move_playback` spawns its own richer
// window-scoped strike (convex authored blades, per-window multi-volumes, charge
// scaling, on-hit techniques) inline — the sole melee strike spawn.

#[cfg(test)]
mod tests;
