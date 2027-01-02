//! Rollback declaration owned by `ambition_characters`.
//!
//! This module names this domain's concrete rewindable state while the host
//! supplies the backend through [`RollbackRegistrar`]. It deliberately contains
//! no `bevy_ggrs` dependency and no host/composition logic.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;

const OWNER: &str = env!("CARGO_PKG_NAME");

/// Register everything the characters domain needs rewound.
pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.clear_message_on_rollback::<crate::summon::SummonRequest>(OWNER, "message.summon_request");
    registrar.rollback_component_canonical::<crate::perception::PerceptionMemory>(
        OWNER,
        "actor.perception_memory",
    );
    registrar.declare_rollback_derived_component::<crate::actor::BodyActionStep>(
        OWNER,
        "derived.body_action_step",
        "re-derived from the body's restored reaction timers and the step's clocks at the reaction cut, before any reader",
    );
    registrar.declare_rollback_derived_component::<crate::perception::ModuleObservation>(
        OWNER,
        "derived.module_observation",
        "demand re-derived from the admitted bindings each step; the decision product withdrawn each step and written only by that step's native decision",
    );
    registrar.declare_rollback_derived_component::<crate::actor::BodyWalletShield>(
        OWNER,
        "derived.wallet_shield",
        "re-derived from the worn character and the room's rules every tick, before any hit is resolved",
    );

    registrar.rollback_component_canonical::<crate::actor::BodyHealth>(OWNER, "body.health");
    registrar
        .rollback_component_canonical::<crate::actor::CharacterForm>(OWNER, "actor.worn_character");
    registrar
        .rollback_component_clone::<crate::equipment::WornEquipment>(OWNER, "actor.worn_equipment");
    // Art only, but it is spawned with a match seat, so a rewind that rebuilt
    // the seat without it would draw the wrong skin.
    registrar.rollback_component_clone_probed::<crate::actor::PartDye>(
        OWNER, "actor.part_dye", ambition_platformer2d_core::snapshot::PortableHasher::of,
    );
    registrar.rollback_component_clone::<crate::actor::WornSkin>(OWNER, "actor.worn_skin");
    // ⛔⛤ A ONE-SHOT REQUEST THAT DELIBERATELY CROSSES A FRAME BOUNDARY, so its
    // presence IS simulation state. Mary-O inserts it in `FeatureInteraction`;
    // `apply_worn_character_gameplay` consumes it in `PlayerInputSet::Persona`,
    // which is an EARLIER phase, so the request always waits a frame before it
    // is read and removed. A rewind across that frame that did not put the
    // request back would apply the template zero times or twice, and the
    // component's only state is whether it is there.
    registrar.rollback_component_clone::<crate::actor::RecharacterizeBody>(
        OWNER,
        "actor.recharacterize_request",
    );
    registrar
        .rollback_component_canonical::<crate::actor::body::BodyCombat>(OWNER, "actor.body_combat");
    registrar.rollback_component_canonical::<crate::brain::boss_pattern::BossAttackState>(
        OWNER,
        "boss.attack_state",
    );
    registrar.declare_rollback_derived_component::<crate::brain::boss_pattern::PatternSituation>(
        OWNER,
        "derived.pattern_situation",
        "re-derived every tick by the body's encounter, before brains decide",
    );
    registrar.rollback_component_canonical::<crate::brain::boss_pattern::BossAttackIntent>(
        OWNER,
        "boss.attack_intent",
    );
    registrar.rollback_component_cursor::<crate::brain::Brain>(OWNER, "actor.brain");
    // A script's walk to a mark writes the body's control every tick it is
    // present, and a script attaches it mid-play (an encounter's lure, a pet's
    // walk-up), so it is in no boot world. A rewind that restored the body's
    // position but not its mark would walk it where the resimulation never
    // chose.
    registrar.rollback_component_clone_probed::<crate::control::CommandedMove>(
        OWNER,
        "body.commanded_move",
        |cmd| {
            (cmd.target.x.to_bits() as u64) << 32
                ^ (cmd.target.y.to_bits() as u64)
                ^ (cmd.speed.to_bits() as u64)
        },
    );
    // A script's drive writes the body's control every tick it is present,
    // for the same reason as the walk.
    registrar.rollback_component_clone_probed::<crate::control::CommandedVelocity>(
        OWNER,
        "body.commanded_velocity",
        |cmd| ((cmd.velocity.x.to_bits() as u64) << 32 ^ cmd.velocity.y.to_bits() as u64)
            .rotate_left(17).wrapping_add(cmd.left.to_bits() as u64),
    );
    registrar.rollback_component_clone_entity_map::<crate::actor::limb::LimbRig>(
        OWNER,
        "limb.rig",
        |rig| {
            rig.limbs
                .iter()
                .map(|(slot, limb)| (slot.probe_key(), *limb))
                .collect()
        },
    );
    registrar.rollback_map_entities::<crate::actor::limb::LimbRig>(OWNER, "map.limb_rig");
    registrar.rollback_component_clone_entity_ref::<crate::actor::limb::Limb>(
        OWNER,
        "limb.member",
        |limb| limb.of,
    );
    registrar.rollback_map_entities::<crate::actor::limb::Limb>(OWNER, "map.limb_member");
    registrar
        .rollback_component_clone::<crate::actor::limb::LimbRouteState>(OWNER, "limb.route_state");
    registrar.rollback_component_clone::<crate::actor::limb::LimbIntents>(OWNER, "limb.intents");
    // Authored per rider and granted once at assembly: a rider restored after
    // its despawn must still say which of its moves drive its host's hands.
    registrar.rollback_component_clone_probed::<crate::actor::limb::LimbRouting>(
        OWNER,
        "limb.routing",
        crate::actor::limb::LimbRouting::probe_key,
    );
    registrar.rollback_component_canonical::<crate::control::brain_binding::BrainBinding>(
        OWNER,
        "actor.brain_binding",
    );
    registrar
        .rollback_component_canonical::<crate::control::brain_binding::AuthoredBrainContext>(
            OWNER,
            "actor.authored_brain_context",
        );
    registrar.rollback_component_canonical::<crate::control::ActorControl>(OWNER, "actor.control");
    registrar.rollback_component_canonical::<crate::actor::attack_gesture::AttackGestureState>(
        OWNER,
        "actor.attack_gesture_state",
    );
    registrar.rollback_component_canonical::<crate::actor::attack_gesture::AttackGestureTuning>(
        OWNER,
        "actor.attack_gesture_tuning",
    );
    registrar.rollback_component_canonical::<crate::actor::BodyWallet>(OWNER, "body.wallet");
    // `DrivingParticipant` is authoritative rollback state. Possession may
    // reconcile its value from registered `PossessionState`, but there is no
    // independent source from which it can be fully reprojected.
    //
    // Probe the slot value, not only component presence, because the slot number
    // determines who is driving and must participate in desync localization.
    registrar.rollback_component_clone_probed::<crate::control::DrivingParticipant>(
        OWNER,
        "actor.driving_participant",
        |driver| u64::from(driver.0 .0),
    );
    // Presence means ordinary control is suppressed; the bits say which authority holds it.
    registrar.rollback_component_clone_probed::<crate::control::ControlHolds>(
        OWNER,
        "actor.control_holds",
        |holds| u64::from(holds.bits()),
    );
    // The applications holding a body, by key: a rewind gives each issuer
    // back its own claim, and two peers that agree a body is held and
    // disagree by whom are a desync.
    registrar.rollback_component_clone_probed::<crate::control::HoldClaims>(
        OWNER,
        "actor.hold_claims",
        |claims| claims.0.checksum(|_, _| {}),
    );
    registrar
        .rollback_component_clone::<crate::actor::BodyAnimFacts>(OWNER, "actor.animation_facts");
    registrar.rollback_component_clone::<crate::actor::ActorFaction>(OWNER, "actor.faction");
    registrar.rollback_component_clone::<crate::brain::ChargesProjectiles>(
        OWNER,
        "actor.charges_projectiles",
    );
    // How the body fires is a capability: a guest that predicts a body
    // without it would fire another shot than the host's body (HP3).
    registrar.declare_body_construction("actor.charges_projectiles");
    // Granted once where the brain's owner assembles the body, so a restored
    // body must carry it or the next dismount replaces the brain it was given.
    registrar.rollback_component_clone::<crate::brain::AssignedBrain>(OWNER, "actor.assigned_brain");
    registrar.rollback_component_clone::<crate::brain::ActionSet>(OWNER, "actor.action_set");
    registrar.rollback_component_clone::<crate::brain::action_set::IdentityKit>(
        OWNER,
        "actor.identity_kit",
    );
    registrar.rollback_component_clone::<crate::brain::BossCapability>(OWNER, "boss.capability");
    registrar.declare_rollback_derived_component::<crate::action_scheme::ResolvedTechniqueEdges>(
        OWNER,
        "derived.resolved_technique_edges",
        "cleared and republished from current input every frame",
    );
    registrar.declare_rollback_derived_component::<crate::action_scheme::DerivedActionScheme>(
        OWNER,
        "derived.action_scheme",
        "derived again by the control gate when an authority it reads changed; a rewind marks a differing authority changed",
    );
    registrar
        .declare_rollback_derived_component::<crate::actor::attack_gesture::ResolvedAttackGesture>(
        OWNER,
        "derived.resolved_attack_gesture",
        "republished from ActorControl and rollback-backed gesture history before move triggering",
    );
    registrar.declare_rollback_derived_component::<crate::actor::LimbBondStart>(
        OWNER,
        "derived.limb_bond_start",
        "written again each tick from its game's rollback state before any reader",
    );
    registrar.rollback_resource_canonical::<crate::control::SlotInteractionState>(
        OWNER,
        "resource.slot_interaction_state",
    );
    registrar.declare_rollback_derived_resource::<crate::control::SlotControls>(
        OWNER,
        "derived.slot_controls",
        "republished from GGRS PlayerInputs at the head of every frame",
    );
    registrar.clear_message_on_rollback::<crate::brain::ActorActionMessage>(
        OWNER,
        "message.actor_action",
    );
    // the PLATFORM-FIGHTER half of a capture — pummel count, hold age and
    // escape progress. Authoritative sim state for exactly the reason its
    // relation half is: a rewind past a pummel must undo the pummel, and a
    // rewind past a mash must undo the progress it bought.
    registrar.rollback_component_canonical::<crate::smash_hold_state::SmashHoldState>(
        OWNER,
        "smash.hold_state",
    );
    // The in-place respawn countdown.
    registrar.rollback_component_canonical::<crate::actor::ai::ActorStatus>(OWNER, "actor.status");
}
