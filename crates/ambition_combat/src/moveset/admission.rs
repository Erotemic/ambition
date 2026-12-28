//! Whether a body would be accepted for a move now (ACT1). The trigger's
//! acceptance and a brain's forecast of its attack kit ask this one question,
//! so the two cannot drift.

use super::*;

/// What a body can pay for a move start, read without spending anything
/// (ACT1). The trigger accepts with it and a brain's attack kit is offered
/// from it, so the forecast and the acceptance answer one question: the body's
/// locks, then the move gates, then the one-hop authored variant.
#[derive(Clone, Copy, Debug)]
pub struct MoveAdmission<'a> {
    /// The body's reaction or guard locks take its actions away now
    /// ([`crate::attack_support::body_action_lock_timer`]).
    pub locked: bool,
    /// Recovery charges left; `None` for a body with no jump cluster.
    pub recovery_charges: Option<u8>,
    /// Something else owns this body's pose (a saddle, a hold).
    pub body_is_held: bool,
    /// The owner's movement model grips a ceiling.
    pub ceiling_grip: bool,
    /// Distance to the overhead surface that can hold a line.
    pub overhead_anchor_distance: Option<f32>,
    /// The weapon's refire floor, when the body has one.
    pub refire: Option<&'a RangedRefire>,
    /// The body's own ranged action. A candidate that fires resolves the
    /// source it would actually fire from this and its own `equips`
    /// ([`emission_source`]) before its weapon gate.
    pub body_ranged: Option<&'a ambition_characters::brain::action_set::RangedActionSpec>,
    /// The held items that `equips` names.
    pub items: &'a ambition_characters::held_items::HeldItemCatalog,
    /// The body's weapon shots in flight, for a source's live-shot limit.
    pub live_shots: usize,
    /// The body's meters.
    pub bank: Option<&'a ambition_platformer2d_core::resources::ActorResources>,
    /// The guard's out-of-shield rule, for a forecast: which presses may
    /// begin from behind a raised guard ([`OutOfShieldForecast::admits`]).
    /// `None` where the asker applies the gate itself (the trigger's own
    /// arms) or the body has no guard; [`Self::offer`] never reads it.
    pub out_of_shield: Option<OutOfShieldForecast<'a>>,
}

/// A body's guard gate with the action set its guard special is named by.
#[derive(Clone, Copy, Debug)]
pub struct OutOfShieldForecast<'a> {
    pub gate: ae::OutOfShieldGate,
    pub action_set: Option<&'a ambition_characters::brain::action_set::ActionSet>,
}

impl OutOfShieldForecast<'_> {
    /// [`out_of_shield_admits`] for this body.
    pub fn admits(&self, verb: RequestedVerb, dir: AttackDir, moveset: &MovesetContract, grounded: bool) -> bool {
        out_of_shield_admits(&self.gate, verb, dir, moveset, self.action_set, grounded)
    }
}

impl MoveAdmission<'_> {
    /// True when the body satisfies the move gates.
    pub fn affords(&self, spec: &ambition_entity_catalog::MoveSpec) -> bool {
        afford_recovery(spec, self.recovery_charges)
            && permitted_while_held(spec, self.body_is_held)
            && (!spec.gates.requires_ceiling_grip || self.ceiling_grip)
            && spec.gates.overhead_anchor.is_none_or(|(near, far)| {
                self.overhead_anchor_distance.is_some_and(|distance| (near..=far).contains(&distance))
            })
            && weapon_ready(spec, self.refire, self.body_ranged, self.live_shots, self.items)
            && afford_meter(spec, self.bank)
    }

    /// The move a request for `spec` would start now, borrowed: `spec`
    /// itself, its authored `when_refused` variant, or `None` when the body
    /// would refuse the press. Nothing is reserved or spent, and a later
    /// request is accepted only against the facts of its own tick.
    ///
    /// The trigger's two roads (a fresh start and a cancel) accept with this,
    /// and a brain's attack kit is offered from it, so the fallback cannot
    /// drift between them. A move that costs something may author what a
    /// refused press gets instead; with nothing authored the press is refused,
    /// never silently dropped. One hop: the variant's own `when_refused` is
    /// not followed, which bounds a cycle without a visited set, and the
    /// variant faces the same affordances, so it is no way around the gates.
    pub fn offer<'c>(
        &self,
        spec: &'c ambition_entity_catalog::MoveSpec,
        contract: &'c ambition_entity_catalog::MovesetContract,
    ) -> Option<&'c ambition_entity_catalog::MoveSpec> {
        if self.locked {
            return None;
        }
        if self.affords(spec) {
            return Some(spec);
        }
        spec.gates
            .when_refused
            .as_deref()
            .and_then(|id| contract.move_by_id(id))
            .filter(|variant| self.affords(variant))
    }
}

/// The reads a [`MoveAdmission`] needs that a body's movement clusters do not
/// carry: its reaction locks, its weapon's refire floor, whether another
/// authority holds it, and its weapon shots in flight. A system that forecasts
/// moves (a brain's attack kit) asks the trigger's question through this.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MoveAdmissionReads<'w, 's> {
    locks: Query<
        'w,
        's,
        (
            &'static ambition_characters::actor::BodyCombat,
            Option<&'static RangedRefire>,
            bevy::prelude::Has<ambition_platformer2d_core::PoseOwnedExternally>,
            // The trigger's body gates, asked by the same functions.
            Option<&'static ae::BodyMotionFacts>,
            Option<&'static ae::BodyJumpState>,
            Option<&'static ae::BodyGroundState>,
            Option<&'static MovePlayback>,
        ),
    >,
    weapon_shots: Query<
        'w,
        's,
        &'static ambition_projectiles::ProjectileOwner,
        With<ambition_projectiles::WeaponShot>,
    >,
    // What a held item does to the body's attack requests, which the
    // forecast selects by the trigger's own rule (`MoveRequest`).
    held: Query<'w, 's, &'static crate::held_items::HeldItem>,
    items: ambition_characters::held_items::HeldItems<'w>,
}

impl MoveAdmissionReads<'_, '_> {
    /// What `body`'s held item does to its attack requests.
    pub fn held_melee(&self, body: Entity) -> HeldMelee {
        HeldMelee::of(self.held.get(body).ok())
    }

    /// The admission `body` would be accepted with now. The guard, recovery
    /// charges, meters and ranged action come from the caller, which holds
    /// them; `None` for a body with no combat state.
    pub fn admission<'a>(
        &'a self,
        body: Entity,
        shield: Option<&ae::BodyShieldState>,
        recovery_charges: Option<u8>,
        bank: Option<&'a ambition_platformer2d_core::resources::ActorResources>,
        action_set: Option<&'a ambition_characters::brain::action_set::ActionSet>,
        // The body's authored out-of-shield rule (`ShieldTuning::out_of_shield`).
        out_of_shield: Option<ae::OutOfShield>,
        ceiling_grip: bool,
        overhead_anchor_distance: Option<f32>,
    ) -> Option<MoveAdmission<'a>> {
        let (combat, refire, body_is_held, facts, jump, ground, playing) = self.locks.get(body).ok()?;
        let lock = match shield {
            Some(shield) => crate::attack_support::body_action_lock_timer(combat, shield),
            None => combat.hard_lock_timer(),
        };
        // ACT1: the trigger refuses a helpless body and a body in its own
        // maneuver's lag before it resolves any press, so the offer does too.
        let grounded = ground.is_none_or(|ground| ground.on_ground);
        let helpless = jump.is_some_and(|jump| body_is_helpless(jump, grounded, playing));
        Some(MoveAdmission {
            locked: lock > 0.0 || helpless || motion_refuses_moves(facts),
            recovery_charges,
            body_is_held,
            ceiling_grip,
            overhead_anchor_distance,
            refire,
            body_ranged: action_set.and_then(|actions| actions.ranged.as_ref()),
            items: &self.items,
            live_shots: self.weapon_shots.iter().filter(|owner| owner.0 == body).count(),
            bank,
            out_of_shield: shield.map(|shield| OutOfShieldForecast {
                gate: ae::OutOfShieldGate::read(shield.active, out_of_shield),
                action_set,
            }),
        })
    }
}
