//! Rollback declaration owned by `ambition_combat`.
//!
//! This module names this domain's concrete rewindable state while the host
//! supplies the backend through [`RollbackRegistrar`]. It deliberately contains
//! no `bevy_ggrs` dependency and no host/composition logic.

use ambition_platformer2d_core::snapshot::RollbackRegistrar;
use ambition_platformer2d_core::snapshot::{
    checksum_bytes, put_bool, put_f32, put_i32, put_str, put_u8, put_u64, put_vec2, SnapshotState,
};

const OWNER: &str = env!("CARGO_PKG_NAME");

/// Register everything the combat domain needs rewound.
pub fn register_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    registrar.rollback_component_clone_checksum::<crate::projectile_outcomes::extension::PendingProjectileOutcomes>(
        OWNER, "combat.pending_projectile_outcomes", "bounded pending projectile facts on their observer", crate::projectile_outcomes::extension::PendingProjectileOutcomes::checksum,
    );
    registrar.rollback_component_clone_checksum::<crate::extension::reaction::PressedAnswers>(
        OWNER, "combat.pressed_answers", "the answers of the last tick's parries, on the body that presses them", crate::extension::reaction::PressedAnswers::checksum,
    );
    registrar.clear_message_on_rollback::<crate::projectile_outcomes::ProjectileOutcome>(
        OWNER, "message.projectile_outcome",
    );
    registrar.rollback_component_clone_checksum::<crate::HitOrigin>(
        OWNER, "combat.hit_origin", "source identity and credit without host session counters", crate::HitOrigin::checksum,
    );
    registrar.rollback_component_canonical::<crate::extension::body_query::BodyQueryHistory>(OWNER, "combat.body_query_history");
    registrar
        .rollback_component_clone_probed::<crate::hurtbox_resolution::BodyPoseClock>(
            OWNER,
            "actor.body_pose_clock",
            |clock| {
                ambition_platformer2d_core::snapshot::checksum_bytes(clock.pose.as_bytes())
                    ^ clock.elapsed_s.to_bits() as u64
                    ^ ((clock.gait as u64) << 32)
                    ^ (u64::from(clock.gait_elapsed_s.to_bits()) << 8)
            },
        );
    registrar.rollback_component_clone_probed::<crate::hurtbox_resolution::BodyReactionClock>(
        OWNER,
        "actor.body_reaction_clock",
        crate::hurtbox_resolution::BodyReactionClock::probe,
    );
    registrar.rollback_resource_clone_checksum::<crate::projectile_spawn::PendingProjectileEmissions>(
        OWNER, "resource.pending_projectile_emissions", "captured emission data with semantic owner identity and local session counters excluded",
        crate::projectile_spawn::PendingProjectileEmissions::checksum,
    );
    registrar.rollback_resource_map_entities::<crate::projectile_spawn::PendingProjectileEmissions>(
        OWNER, "map.resource.pending_projectile_emissions",
    );
    registrar.clear_message_on_rollback::<crate::projectile_spawn::ProjectileEmission>(
        OWNER, "message.spawn_projectile",
    );
    registrar.clear_message_on_rollback::<crate::damage_box::DamageBoxRequest>(
        OWNER, "message.damage_box_request",
    );
    registrar.clear_message_on_rollback::<crate::loot::DefeatSpoils>(
        OWNER, "message.defeat_spoils",
    );
    registrar.rollback_component_canonical::<crate::allegiance::AttackAllegiance>(
        OWNER, "combat.attack_allegiance",
    );
    registrar.rollback_component_clone::<crate::hurtbox_resolution::AuthoredHurtboxes>(
        OWNER,
        "actor.authored_hurtboxes",
    );
    // Presence follows the worn character, exactly as the authored hurtboxes
    // do: a restore across a re-wear must bring back the rig the restored
    // character granted. The value is a shared `Arc`, so a clone is cheap.
    registrar.rollback_component_clone::<crate::body_rig::BodyRig>(
        OWNER,
        "actor.body_rig");
    // Granted with the rig, by a body whose feet are not under its centre (a
    // conducted boss's birth kit), and constant after: presence like the rig's.
    // Probed by value: it is two floats, and a presence probe would see a
    // restore that brought back the wrong offset as the right one.
    registrar.rollback_component_clone_probed::<crate::body_rig::RigFeetOffset>(
        OWNER,
        "actor.rig_feet_offset",
        |feet| (u64::from(feet.0.x.to_bits()) << 32) | u64::from(feet.0.y.to_bits()),
    );
    registrar.declare_rollback_derived_component::<crate::hurtbox_resolution::ResolvedHurtboxes>(
        OWNER,
        "derived.resolved_hurtboxes",
        "recomputed from AuthoredHurtboxes plus the move and pose clocks each tick",
    );
    registrar.declare_rollback_derived_component::<crate::body_rig::BodyRigPose>(
        OWNER,
        "derived.body_rig_pose",
        "resolved from BodyRig plus the move and pose clocks each tick, before any consumer",
    );

    registrar.rollback_resource_clone::<crate::targeting::FactionRelations>(
        OWNER,
        "resource.faction_relations",
    );
    registrar
        .rollback_resource_clone::<crate::targeting::FriendlyFire>(OWNER, "resource.friendly_fire");
    // ⛔⛔ THE MATCH FREEZE DECIDES THE SIM CLOCK, so it is canonical simulation
    // state, not feel. It shipped for one gate as an unregistered wall-clock
    // float on the camera-shake precedent and the forced-rollback oracle
    // refused it: a shake writes PRESENTATION, this writes the `dt` every body
    // integrates with, so a resimulated frame ran at a different pace.
    //
    // ⭐ its expiry is an absolute `SimTick`, which rewinds with everything
    // else — so the hold and the clock it is compared against move together.
    registrar.rollback_resource_clone_checksum::<crate::impact_hitstop::ImpactHitstop>(
        OWNER,
        "resource.impact_hitstop",
        "the freeze's expiry tick, which decides the sim clock",
        impact_hitstop_checksum,
    );
    // A live room's own pace on its root (ISL-1b): it scales the `dt` the
    // room's bodies integrate with, as the shared clock does, so a rewind
    // (of the session, or of the room alone) must restore it.
    registrar.rollback_component_clone_checksum::<ambition_platformer2d_shared_tangle::lifecycle::RoomPace>(
        OWNER,
        "combat.room_pace",
        "a live room's impact hold expiry and eased clock scale",
        room_pace_checksum,
    );
    // The scale a room's pace eases toward (HP4). A host's clock control
    // writes it each tick from the requested clock scale; a guest admits it
    // with the room's pace from the host's word. The eased pace above is the
    // state a rewind restores.
    registrar.declare_rollback_derived_component::<ambition_platformer2d_shared_tangle::lifecycle::RoomPaceTarget>(
        OWNER,
        "derived.room_pace_target",
        "the clock control rewrites it each tick from the requested clock scale; a guest admits it from the host",
    );
    registrar.rollback_resource_clone_checksum::<crate::events::PendingPlayerHitEvents>(
        OWNER,
        "resource.pending_player_hit_events",
        "entity-free staged-hit and room checksum projection",
        pending_player_hits_checksum,
    );
    registrar.rollback_resource_map_entities::<crate::events::PendingPlayerHitEvents>(
        OWNER,
        "map.resource.pending_player_hit_events",
    );
    registrar.rollback_component_clone_entity_ref::<crate::moveset::StrikeVolume>(
        OWNER,
        "combat.strike_volume",
        |volume| volume.owner,
    );
    registrar.rollback_map_entities::<crate::moveset::StrikeVolume>(OWNER, "map.strike_volume");
    // The held-box adapter's record of which box each module slot holds. A
    // rewind that lost it would spawn the box again on the replay.
    registrar
        .rollback_component_cursor::<crate::extension::HeldDamageBoxes>(
            OWNER,
            "combat.held_damage_boxes",
        )
        .rollback_map_entities::<crate::extension::HeldDamageBoxes>(
            OWNER,
            "map.combat.held_damage_boxes",
        );
    // The authored order the arbitration reads. DERIVED rather than registered:
    // it is stamped from the move's own `(window, volume)` indices by the same
    // system that spawns the volume, so a rewind that restores `MovePlayback`
    // re-spawns the volume and re-stamps the identical rank. There is nothing a
    // snapshot could hold that the respawn would not immediately overwrite.
    //
    // ⚠ it still has to be DECLARED. `rollback_coverage` refuses any component
    // on a simulated entity that is neither registered, derived nor waived, and
    // it caught this one the run it was added — which is the whole reason that
    // test asks about components rather than about a list somebody maintains.
    registrar.rollback_component_canonical::<crate::moveset::StrikeRank>(
        OWNER,
        "actor.strike_rank");
    // Same shape, same reason: stamped once at the spawn from state the
    // resimulation replays, so a rewind mints the identical number and there is
    // nothing to snapshot.
    // ⛔⛔ AUTHORITATIVE, NOT DERIVED, AND THAT IS THE WHOLE DIFFERENCE. The
    // stamps below are re-minted by a resimulation because the state they are
    // computed from replays. This counter IS that state: nothing else records
    // how many moves a body has started, so a rewind that kept the abandoned
    // future's count would make the replayed move claim a number already spent,
    // and a shot still in flight would then match nothing.
    //
    // ⚠ Absent on a body that has started no move, which is a real state and
    // not a default — see `MoveOccurrence`.
    registrar.rollback_component_canonical::<crate::moveset::MoveOccurrence>(
        OWNER,
        "actor.move_occurrence",
    );
    registrar.rollback_component_canonical::<crate::moveset::AttackerMoveInstance>(
        OWNER,
        "actor.attacker_move_instance",
    );
    // ⛔ EVENT-CREATED: a chest starts falling when it is knocked loose, so it
    // exists in no boot world and the coverage census never saw it. `vel_y` is
    // where the chest IS a tick later, and a rewind that kept the future speed
    // lands it somewhere the resimulation did not put it.

    registrar.rollback_component_clone_checksum::<crate::on_hit::HitboxOnHit>(
        OWNER,
        "combat.hitbox_on_hit",
        "entity-less world-contact fired-state checksum projection",
        |on_hit| if on_hit.world_fired() { 1 } else { 0 },
    );
    // the stale ring is COMBAT's, and this is where it says so. It was
    // registered under the ENGINE domain as `body.stale_moves` while living in
    // the movement core, so a composition with no staling rule still rewound a
    // nine-slot combat history on every body it moved.
    registrar
        .rollback_component_canonical::<crate::stale::BodyStaleMoves>(OWNER, "combat.stale_moves");
    registrar
        .rollback_component_canonical::<crate::components::BodyMelee>(OWNER, "actor.body_melee");
    registrar
        .rollback_component_canonical::<crate::components::RangedRefire>(OWNER, "actor.ranged_refire",
    );
    registrar.declare_rollback_derived_component::<crate::components::BodyWeaponReadiness>(
        OWNER,
        "derived.weapon_readiness",
        "re-derived every tick from the fire-rate floor, the authored action and the shots in flight, before the prompt reads it",
    );
    registrar.rollback_component_canonical::<crate::components::ActorDisposition>(
        OWNER,
        "actor.disposition",
    );
    registrar
        .rollback_component_cursor::<crate::components::ActorAggression>(OWNER, "actor.aggression");
    registrar
        .rollback_map_entities::<crate::components::ActorAggression>(OWNER, "map.actor_aggression");
    // A provocation's grudge names its attacker: a hosted guest's
    // continuation carries the row, the attacker by its stable identity (HP2).
    registrar.declare_portable_references::<crate::components::ActorAggression>("actor.aggression");
    registrar
        .rollback_component_canonical::<crate::targeting::MatchTeam>(OWNER, "actor.match_team");
    registrar.rollback_component_canonical::<crate::components::FighterStocks>(
        OWNER,
        "entity:fighter_stocks",
    );
    registrar.rollback_component_canonical::<crate::stocks::FighterEliminated>(
        OWNER,
        "entity:fighter_eliminated",
    );
    // A returning fighter's protection is SIM state: a rollback that lost it
    // would resurrect a fighter's invulnerability, and one that kept it after
    // the fighter acted would hand back a grant it had already spent.
    registrar
        .rollback_component_canonical::<crate::stocks::RespawnGrace>(OWNER, "entity:respawn_grace");
    // D192's return beat, D201's one remaining bit: WHICH consequence this
    // body's open death window owes. Registered because a rewind that dropped
    // it would resimulate a fighter whose window closes into nothing — it would
    // never be placed — and a body that never comes back is the loudest
    // position desync there is. Its COUNTDOWN lives on `DeathInterlude`, which
    // is registered a few lines below.
    registrar.rollback_component_canonical::<crate::stocks::PendingRespawn>(
        OWNER,
        "entity:pending_respawn",
    );
    // Whether a fighter waiting to come back is drawn: set with the window by
    // a ring-out, so a rewind into the window must restore it with the window.
    registrar.rollback_component_canonical::<crate::stocks::KnockedOutOfTheWorld>(
        OWNER,
        "entity:knocked_out_of_the_world",
    );
    registrar.rollback_component_canonical::<crate::components::RulesetOwnsDeath>(
        OWNER,
        "actor.ruleset_owns_death",
    );
    // The death interlude (ADR 0033) — the window between a participant's
    // death and its consequence, and the state that keeps the world's hands off
    // the body while it is open. Both change mid-run, so both rewind: without
    // them a rewound branch resimulates with a body the world has stopped
    // touching for a death that has not happened in that branch.
    registrar
        .rollback_component_canonical::<crate::death_rules::OutOfPlay>(OWNER, "actor.out_of_play");
    registrar.rollback_component_canonical::<crate::death_rules::DeathInterlude>(
        OWNER,
        "actor.death_interlude",
    );
    // Is this body IN a fight? Registered beside the death-ownership marker
    // it was standing in for, and for the same reason that one is: elimination
    // REMOVES it, so a rewind past an elimination has to put it back or the
    // replayed branch runs with a fighter that is out of a match it has not lost
    // yet. See `ActiveCombatant`.
    registrar.rollback_component_canonical::<crate::components::ActiveCombatant>(
        OWNER,
        "actor.active_combatant",
    );
    registrar.rollback_component_cursor::<crate::components::ActorTarget>(OWNER, "actor.target");
    registrar.rollback_map_entities::<crate::components::ActorTarget>(OWNER, "map.actor_target");
    registrar
        .rollback_component_resolved::<crate::moveset::MovePlayback>(OWNER, "actor.move_playback");
    registrar.rollback_map_entities::<crate::moveset::MovePlayback>(OWNER, "map.move_playback");
    registrar.rollback_component_canonical::<crate::components::BossPhase>(OWNER, "boss.phase");
    registrar.rollback_component_canonical::<crate::components::BodyEnvelope>(
        OWNER,
        "actor.body_envelope",
    );
    registrar.rollback_component_clone::<crate::components::CombatCapabilities>(
        OWNER,
        "combat.capabilities",
    );
    registrar.rollback_component_clone_probed::<crate::components::SceneDamageFloor>(
        OWNER,
        "combat.scene_damage_floor",
        |floor| u64::from(floor.0 as u32),
    );
    registrar.rollback_component_clone::<crate::components::CombatTuning>(OWNER, "combat.tuning");
    registrar.rollback_component_clone::<crate::components::ActorIdentity>(OWNER, "actor.identity");
    registrar.rollback_component_clone::<crate::components::ActorInteraction>(
        OWNER,
        "actor.interaction",
    );
    registrar
        .rollback_component_clone::<crate::components::ActorRenderSize>(OWNER, "actor.render_size");
    registrar.rollback_component_clone::<crate::components::ActorSpriteOffset>(
        OWNER,
        "actor.sprite_offset",
    );
    registrar.rollback_component_clone::<crate::components::DeathBeat>(OWNER, "body.death_beat");
    registrar.clear_message_on_rollback::<crate::wear::WearRequested>(OWNER, "message.wear_requested");
    registrar.require_rollback::<crate::transform_beat::TransformBeat>(OWNER, "entity:transform_beat");
    registrar.rollback_component_clone_probed::<crate::transform_beat::TransformBeat>(
        OWNER,
        "actor.transform_beat",
        |beat| u64::from(beat.remaining.to_bits()) ^ beat.policy.probe().rotate_left(17),
    );
    // Probed by value: the request carries the policy of the beat it asks for.
    registrar.rollback_component_clone_probed::<crate::transform_beat::TransformBeatRequested>(
        OWNER,
        "actor.transform_beat_requested",
        |request| request.0.probe(),
    );
    registrar.rollback_component_clone::<crate::components::DamageableVolumes>(
        OWNER,
        "feature.damageable_volumes",
    );
    // The statuses a module holds on a body: whether a body is ticked for a
    // status decides what its module does next (its state is the module's
    // body records, `extension.body_records`).
    registrar.rollback_component_clone_probed::<crate::extension::status::BodyStatuses>(
        OWNER,
        "body.statuses",
        crate::extension::status::body_statuses_probe,
    );
    // How much of each status is left, which a player reads as a clock on
    // the body: a rewind restores it with the status it belongs to.
    registrar.rollback_component_clone_probed::<crate::extension::status::StatusClocks>(
        OWNER,
        "body.status_clocks",
        crate::extension::status::status_clocks_probe,
    );
    // A guard's run toward breaking, its stagger, and its deflect count, which
    // the guarded body's brain reads to answer a deflect.
    registrar.rollback_component_clone_checksum::<crate::guard::GuardState>(
        OWNER,
        "body.guard_state",
        "run, since_deflect_s, deflects, broken_s",
        |state| {
            use std::hash::{Hash, Hasher};
            let mut hasher = ambition_platformer2d_core::snapshot::PortableHasher::new();
            (state.run, state.since_deflect_s.to_bits(), state.deflects, state.broken_s.to_bits(),
            ).hash(&mut hasher);
            hasher.finish()
        },
    );
    registrar.declare_rollback_derived_component::<crate::guard::GuardVolumes>(
        OWNER,
        "derived.guard_volumes",
        "placed from the worn character's guards, its art and its clocks every tick, before any strike is resolved",
    );
    registrar.rollback_component_clone::<crate::components::FeatureId>(OWNER, "feature.id");
    // The dormancy rule reads this marker: an encounter mob never sleeps. A
    // restored mob must keep it, or the rule would put it to sleep.
    // Granted where a body is put into its fight (a summon's construction, a
    // match's seating) and constant after: presence.
    registrar.rollback_component_clone::<crate::components::KnowsTheFight>(
        OWNER,
        "actor.knows_the_fight",
    );
    // Granted once by an assembly (a boss's) and constant after: presence.
    registrar.rollback_component_clone::<crate::components::HitsHeavy>(OWNER, "actor.hits_heavy");
    registrar.rollback_component_clone::<crate::components::PressesEnterAtStrike>(OWNER, "actor.presses_enter_at_strike");
    // A MARKER, and presence is the whole of it: a summoner's companion cap
    // counts these, so a rewind that dropped one would let one more through.
    registrar.rollback_component_clone::<crate::components::SummonedCompanion>(
        OWNER,
        "actor.summoned_companion",
    );
    registrar.rollback_component_clone_probed::<crate::components::EncounterMob>(
        OWNER,
        "encounter.mob",
        |mob| {
            use std::hash::{Hash, Hasher};
            let mut hasher = ambition_platformer2d_core::snapshot::PortableHasher::new();
            mob.encounter_id.hash(&mut hasher);
            hasher.finish()
        },
    );
    registrar.rollback_component_clone::<crate::components::FeatureName>(OWNER, "feature.name");
    registrar.rollback_component_clone::<crate::components::RequiresFacing>(
        OWNER,
        "feature.requires_facing",
    );
    registrar.rollback_component_clone::<crate::hazard_runtime::HazardFeature>(OWNER, "feature.hazard");
    registrar
        .rollback_component_clone::<crate::components::PogoPolicy>(OWNER, "feature.pogo_policy");
    registrar.rollback_component_clone::<crate::components::PogoTargetContributor>(
        OWNER,
        "feature.pogo_target_contributor",
    );
    registrar.rollback_component_clone::<crate::components::PogoTargetVolumes>(
        OWNER,
        "feature.pogo_target_volumes",
    );
    registrar.rollback_component_clone::<crate::held_items::HeldItem>(OWNER, "actor.held_item");
    // The brandish's own memory. Derived from `MovePlayback` on the tick a move
    // that equips something starts, and it OUTLIVES that tick — which is the
    // definition of state a rewind has to carry. Unregistered, a body rolled
    // back to before the draw would keep the sword forever.
    registrar.rollback_component_clone_probed::<crate::held_items::MoveBrandishedItem>(
        OWNER,
        "actor.move_brandished_item",
        crate::held_items::move_brandished_item_probe,
    );
    // The banked charge. It OUTLIVES the move that made it, which is the whole
    // point of it, so a rewind that un-does the interruption must un-do the bank.
    registrar.rollback_component_clone_probed::<crate::moveset::StoredMoveCharge>(
        OWNER,
        "actor.stored_move_charge",
        crate::moveset::stored_move_charge_probe,
    );
    registrar.rollback_component_clone::<crate::moveset::ActorMoveset>(OWNER, "actor.moveset");
    registrar.rollback_component_clone::<crate::components::RuntimeStagedActor>(
        OWNER,
        "marker.runtime_staged_actor",
    );
    // A defeated boss's celebrant is spawned by the simulation, and the attempt
    // reset retires it by this marker. A restored celebrant without it would
    // survive the replay of the fight it celebrates.
    registrar.rollback_component_clone::<crate::components::PostBossNpc>(
        OWNER,
        "marker.post_boss_npc");
    registrar.declare_rollback_derived_resource::<crate::extension::contact::ContactTouchers>(
        OWNER,
        "derived.contact_touchers",
        "written again in each tick's body_contact collect and read only by that tick's lowering",
    );
    registrar.declare_rollback_derived_resource::<crate::extension::reaction::TickParries>(
        OWNER,
        "derived.tick_parries",
        "written again in each tick's hit_reaction collect and read only by that tick's lowering",
    );
    registrar.declare_rollback_derived_resource::<crate::extension::ProjectedArtStrikes>(
        OWNER,
        "derived.projected_art_strikes",
        "filled by the boss conductor's art-strike projection and taken whole by that tick's held-strike lowering, hitstop or not",
    );
    registrar.declare_rollback_derived_resource::<crate::rules::ResolvedCombatTuning>(
        OWNER,
        "derived.resolved_combat_tuning",
        "refolded from the CombatRules that govern no room over the world baseline every WorldPrep",
    );
    registrar.declare_rollback_derived_component::<crate::rules::RoomCombatTuning>(
        OWNER,
        "derived.room_combat_tuning",
        "refolded on each live room root from that room's CombatRules over the world baseline every WorldPrep",
    );
    registrar.declare_rollback_derived_component::<crate::targeting::ParticipantFriendlyFire>(
        OWNER,
        "derived.participant_friendly_fire",
        "immutable session rule covered by prepared content identity",
    );
    registrar.declare_rollback_derived_component::<crate::death_rules::ParticipantRecovery>(
        OWNER,
        "derived.participant_recovery",
        "immutable session rule covered by prepared content identity",
    );
    // CAPTURE: the relationship is state; the requests are not.
    //
    // `CapturedBy` is authoritative sim state — a rewind past a grab must undo
    // the grab, and a rewind past a THROW must put the captive back in the hold.
    // Cloned rather than blob-encoded because it carries an `Entity`, which N3.1
    // forbids in a blob; the `map_entities` pass below re-points that handle the
    // way `RidingOn`'s does. Same shape, for the same reason: a component on the
    // dependent body naming the other one.
    registrar.rollback_component_clone_entity_ref::<crate::capture::CapturedBy>(
        OWNER,
        "capture.captured_by",
        |held| held.captor,
    );
    registrar.rollback_map_entities::<crate::capture::CapturedBy>(OWNER, "map.captured_by");
    // the four capture REQUESTS are same-frame transients.
    registrar.clear_message_on_rollback::<crate::capture::CaptureAttemptRequested>(
        OWNER,
        "message.capture_attempt_requested",
    );
    // Written by the acquisition and read by the rebound after it, in one tick.
    registrar.clear_message_on_rollback::<crate::capture::GrabsParried>(
        OWNER,
        "message.grabs_parried");
    registrar.clear_message_on_rollback::<crate::capture::CaptureDamaged>(
        OWNER,
        "message.capture_damaged",
    );
    registrar.clear_message_on_rollback::<crate::capture::CapturePummelRequested>(
        OWNER,
        "message.capture_pummel_requested",
    );
    registrar.clear_message_on_rollback::<crate::capture::CaptureThrowRequested>(
        OWNER,
        "message.capture_throw_requested",
    );
    registrar.clear_message_on_rollback::<crate::capture::CaptureCarryRequested>(
        OWNER,
        "message.capture_carry_requested",
    );
    registrar.clear_message_on_rollback::<crate::hitbox::LandedBodyHit>(
        OWNER,
        "message.landed_body_hit",
    );
    // The hit's RESULT, beside the overlap that produced it and cleared for the
    // same reason: a reader's cursor is `Local` state GGRS never rewinds.
    registrar.clear_message_on_rollback::<crate::hitbox::ResolvedBodyHit>(
        OWNER,
        "message.resolved_body_hit",
    );
    // The other half of the resolver's answer, cleared for the same reason.
    registrar.clear_message_on_rollback::<crate::hitbox::BlockedBodyHit>(
        OWNER,
        "message.blocked_body_hit",
    );
    // The successful-defence answer, cleared for the same reason as the other
    // two: a rewound frame must not leave a counter armed by a parry that the
    // resimulation no longer produces.
    registrar.clear_message_on_rollback::<crate::hitbox::ParriedBodyHit>(
        OWNER,
        "message.parried_body_hit",
    );
    // A turned strike, cleared for the same reason: a rewound frame must not
    // throw an attacker back for a deflect the resimulation does not produce.
    registrar.clear_message_on_rollback::<crate::guard::DeflectedBodyHit>(
        OWNER,
        "message.deflected_body_hit",
    );
    registrar.clear_message_on_rollback::<crate::events::HitEvent>(OWNER, "message.hit_event");
    registrar.clear_message_on_rollback::<crate::stocks::BodyKnockedOut>(
        OWNER,
        "message.body_knocked_out",
    );
    registrar.clear_message_on_rollback::<crate::components::RangedFireRefused>(
        OWNER,
        "message.ranged_fire_refused",
    );
    registrar.clear_message_on_rollback::<crate::stocks::FighterStockSpent>(
        OWNER,
        "message.fighter_stock_spent",
    );
    // ⛔ D192's return cue. A reader's cursor is `Local` state GGRS never rewinds,
    // so an abandoned future's cursor would either re-read a consumed
    // `FighterRespawnDue` — placing a body twice — or skip an unread one, leaving
    // a fighter waiting forever on a beat that already elapsed. Both are
    // positions on the stage, which is the loudest kind of desync.
    //
    // ⭐ AND CLEARING IS RIGHT HERE, WHICH IS NOT TRUE OF EVERY CHANNEL. The
    // backend `.clear()`s the buffer rather than restoring a cursor, so a
    // request MADE OUTSIDE THE SIMULATION is simply lost by a rewind — that is
    // why `MatchAbandoned` had to become a latch instead. This cue is the
    // opposite: `respawn_when_the_interlude_closes` DERIVES it every tick from
    // `PendingRespawn` and `DeathInterlude`, both rollback-registered, so a
    // resim re-emits it on the same tick it emitted it before. Losing the
    // buffered copy is exactly what should happen to a message the simulation
    // will say again.
    registrar.clear_message_on_rollback::<crate::stocks::FighterRespawnDue>(
        OWNER,
        "message.fighter_respawn_due",
    );
    registrar.clear_message_on_rollback::<crate::stocks::StocksMatchDecided>(
        OWNER,
        "message.stocks_match_decided",
    );
    // Two attacks traded. Written INSIDE the sim and read inside it — the
    // rebound a clank owes is a gameplay consequence — so its reader's cursor
    // must rewind with everything else, exactly as the landed-hit channel's does.
    registrar.clear_message_on_rollback::<crate::clank::AttacksClanked>(
        OWNER,
        "message.attacks_clanked",
    );
    registrar.clear_message_on_rollback::<crate::on_hit::OnHitEffectMessage>(
        OWNER,
        "message.on_hit_effect",
    );
    registrar
        .clear_message_on_rollback::<crate::moveset::MoveEventMessage>(OWNER, "message.move_event");
    registrar
        .clear_message_on_rollback::<crate::events::ActorStimulus>(OWNER, "message.actor_stimulus");
    registrar.clear_message_on_rollback::<crate::events::GameplayBannerRequested>(
        OWNER,
        "message.gameplay_banner_requested",
    );
    // ⛔ THE STABLE NAME STAYS `message.actor_died` THOUGH THE TYPE MOVED, 2026-08-26.
    // It came from the actor monolith's crate root with `DeathCause`, which is
    // built from this crate's own `HitSource`. A stable name is an identity on the
    // wire, not an address.
    registrar.clear_message_on_rollback::<crate::death_rules::ActorDiedMessage>(
        OWNER,
        "message.actor_died",
    );
    registrar.clear_message_on_rollback::<crate::events::GameplaySfxRequested>(
        OWNER,
        "message.gameplay_sfx_requested",
    );
    registrar.clear_message_on_rollback::<crate::events::RoomReplayAdmitted>(
        OWNER,
        "message.room_replay_admitted",
    );
    registrar.clear_message_on_rollback::<crate::events::SetFlagsRequested>(
        OWNER,
        "message.set_flags_requested",
    );
    // ⛔⛤ FIVE OF THESE WERE DECLARED TWICE, VERBATIM, AND NOTHING COULD SEE IT.
    // `ActorStimulus`, `GameplayBannerRequested`, `GameplaySfxRequested`,
    // `RoomReplayAdmitted` and `SetFlagsRequested` each had a second
    // `clear_message_on_rollback` call with the same type AND the same stable
    // name, so `schema_dump()` emitted one row per name and the baseline — the
    // one guard that member-diffs every row — was byte-identical either way.
    // A duplicate DECLARATION is invisible to a census of what is DECLARED.
    // Removed 2026-09-17; the schema is unchanged, so no version moves.
    // Strike entities and hit-once bookkeeping are combat state even when their
    // presentation is VFX-driven.
    registrar.require_rollback::<crate::strike::Hitbox>(OWNER, "entity:hitbox");
    registrar.rollback_component_clone_entity_ref::<crate::strike::Hitbox>(
        OWNER,
        "combat.hitbox",
        |hitbox| hitbox.owner,
    );
    registrar.rollback_map_entities::<crate::strike::Hitbox>(OWNER, "map.hitbox");
    registrar.rollback_component_canonical::<crate::events::HitSource>(OWNER, "combat.strike_cause");
    registrar.rollback_component_canonical::<crate::strike::FixedStrikeFeaturePulse>(
        OWNER, "combat.fixed_strike_feature_pulse",
    );
    registrar.rollback_component_clone_entity_set::<crate::strike::HitboxHits>(
        OWNER,
        "combat.hitbox_hits",
        |hits| hits.hit.iter().copied().collect(),
    );
    registrar.rollback_map_entities::<crate::strike::HitboxHits>(OWNER, "map.hitbox_hits");
    registrar.rollback_component_clone_entity_set::<crate::strike::HitboxExclusions>(
        OWNER, "combat.hitbox_exclusions", |excluded| excluded.bodies.iter().copied().collect(),
    );
    registrar.rollback_map_entities::<crate::strike::HitboxExclusions>(OWNER, "map.hitbox_exclusions");
    registrar.rollback_component_clone_entity_ref::<crate::strike::HitboxTarget>(
        OWNER, "combat.hitbox_target", |target| target.0,
    );
    registrar.rollback_map_entities::<crate::strike::HitboxTarget>(OWNER, "map.hitbox_target");
    // Presentation, but it rides the strike entity family: a volume restored
    // without it would grow the unauthored stand-in over its owner's own art.
    registrar.rollback_component_clone::<crate::strike::DepictedByOwner>(OWNER, "combat.depicted_by_owner",
    );
    // The verb families of a strike's move ride the strike entity family: a
    // volume restored without them would land a smash that a mortality tree
    // cannot see as one. Value-probed: a replay that restored other families
    // must be found.
    registrar.rollback_component_clone_probed::<crate::moveset::StrikeVerbs>(OWNER, "combat.strike_verbs", |verbs| {
        // FNV-1a over the family names, each ended by a zero byte.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in verbs.0.iter().flat_map(|family| family.bytes().chain([0])) {
            h = (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        h
    });
    // A ray's geometry rides its strike: restored with it, so the drawn ray
    // and the volume that hurts stay one line.
    // Value-probed: a held ray is cast again each tick, so a replay that put
    // it somewhere else must be found.
    registrar.rollback_component_clone_probed::<crate::strike::RayStrike>(OWNER, "combat.ray_strike", |ray| {
        // FNV-1a over the line and the look: stable across runs.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let words = [ray.dir.x.to_bits(), ray.dir.y.to_bits(), ray.length.to_bits(), ray.width.to_bits(),
            ];
        for byte in words.iter().flat_map(|w| w.to_le_bytes()).chain(ray.look.bytes()) {
            h = (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        h
    },
    );
    registrar.rollback_component_clone_probed::<crate::strike::HitboxLifetime>(
        OWNER,
        "combat.hitbox_lifetime",
        |lifetime| lifetime.remaining_s.to_bits() as u64,
    );
    // ⭐ MOVED WITH ITS TYPE 2026-08-27 (D33). A declaration compiles perfectly
    // well in the crate its type just left, which is why this is the obligation
    // nothing enforces. ⛔ the STABLE NAME is unchanged — `actor.config` — so the
    // wire did not move; only the OWNER string did.
    registrar.rollback_component_clone::<crate::actor_tuning::ActorConfig>(OWNER, "actor.config");
    // The runtime-written half `actor.config` shed (W017): provocation and brain
    // commands replace it, so it rewinds like the config did. Canonical since
    // 2026-12-14 (HP2): a hosted guest imports it with the body's continuation,
    // and the peer checksum compares the whole policy, not seven of its fields.
    registrar.rollback_component_canonical::<crate::actor_tuning::ActorPolicy>(OWNER, "actor.policy");
    registrar.declare_rollback_derived_component::<crate::actor_tuning::ContactThreatWithdrawn>(
        OWNER,
        "derived.contact_threat_withdrawn",
        "re-derived every tick, before the contact pass, by the system owning the body's canonical state",
    );
    registrar.declare_rollback_derived_component::<crate::components::HurtSilhouette>(
        OWNER,
        "derived.hurt_silhouette",
        "re-derived every tick by the body's owner, before each damage-facing volume publication reads it",
    );
    registrar.declare_rollback_derived_component::<crate::components::HealthFloor>(
        OWNER,
        "derived.health_floor",
        "re-derived every tick by the body's owner, before any hit reads it",
    );
    registrar.declare_rollback_derived_component::<crate::components::TurnsBlows>(
        OWNER,
        "derived.turns_blows",
        "re-derived every tick by the body's owner, before any hit reads it",
    );
    registrar.declare_rollback_derived_component::<crate::components::PlaytestShotFloor>(
        OWNER,
        "derived.playtest_shot_floor",
        "re-derived every tick by the body's owner, before any hit reads it",
    );
    // Granted once by an assembly (a boss's) and constant after.
    registrar.rollback_component_clone_probed::<crate::components::DefeatDrops>(
        OWNER,
        "combat.defeat_drops",
        crate::components::DefeatDrops::probe_key,
    );
}

/// Entity-free canonical projection of the staged victim-hit FIFO.
///
/// The exact `Entity` handles (`attacker`, pre-resolved targets) stay out —
/// the stable-id contract keeps allocator-local values out of every checksum —
/// but everything that decides what the hit DOES participates, so a diverged
/// queue surfaces as a sync-test mismatch at the staging frame instead of one
/// frame later as mystery damage.
/// ⛔⛔ THE VALUE, NOT THE PRESENCE. A plain `rollback_resource_clone` gives the
/// exit oracle a PRESENCE-only probe — it can see the resource exists and
/// nothing of what it holds — and `every_presence_only_probe_is_named_with_its_reason`
/// refused that here, correctly: this expiry decides the sim clock, so a
/// `until_tick` that diverged would silently run a resimulated frame at a
/// different pace. That is precisely the failure the forced-rollback oracle
/// caught when this state was unregistered.
fn impact_hitstop_checksum(hold: &crate::impact_hitstop::ImpactHitstop) -> u64 {
    let mut bytes = Vec::new();
    // `None` and `Some(0)` are different states and must not share a digest.
    put_u64(&mut bytes, u64::from(hold.until_tick.is_some()));
    put_u64(&mut bytes, hold.until_tick.unwrap_or(0));
    checksum_bytes(&bytes)
}

fn room_pace_checksum(pace: &ambition_platformer2d_shared_tangle::lifecycle::RoomPace) -> u64 {
    let mut bytes = Vec::new();
    put_u64(&mut bytes, pace.held_until);
    put_u64(&mut bytes, u64::from(pace.clock_scale.to_bits()));
    checksum_bytes(&bytes)
}

fn pending_player_hits_checksum(pending: &crate::events::PendingPlayerHitEvents) -> u64 {
    use crate::events::{HitKnockbackMagnitude, HitMode, HitTarget};
    let mut bytes = Vec::new();
    put_u64(&mut bytes, pending.0.len() as u64);
    for staged in &pending.0 {
        // ⛔⛔ WHO, AND IT WAS THE BIGGER HOLE. The reaction byte below separated
        // "same people, different reaction"; nothing separated "different
        // people, same reaction". The attacker was reduced to `is_some()` and
        // `HitTarget::Body(victim)` to its tag, so A-hits-X and B-hits-Y
        // fingerprinted identically — and `HitTarget::Body` is documented as the
        // COMPLETE victim-routing answer, used by projectiles, contact damage,
        // empowerment, enemy hits and blast-zone events alike.
        //
        // ⛔ NOT THE `Entity`, EVER. That is allocator identity: hashing it
        // would report a desync every time two peers allocated in a different
        // order, which is a worse instrument than a blind one. The staged row
        // carries the bodies' stable ids for exactly this — resolved at staging,
        // where a `World` is in hand, because a registered checksum never has one.
        match &staged.attacker_id {
            None => put_bool(&mut bytes, false),
            Some(id) => {
                put_bool(&mut bytes, true);
                put_str(&mut bytes, id.as_str());
            }
        }
        match &staged.victim_id {
            None => put_bool(&mut bytes, false),
            Some(id) => {
                put_bool(&mut bytes, true);
                put_str(&mut bytes, id.as_str());
            }
        }
        put_bool(&mut bytes, staged.reaction_replaced);
        let event = &staged.event;
        put_bool(&mut bytes, event.origin.is_some());
        if let Some(origin) = &event.origin { origin.encode_semantics(&mut bytes); }
        match &event.contact {
            None => put_bool(&mut bytes, false),
            Some(contact) => {
                put_bool(&mut bytes, true);
                put_u64(&mut bytes, contact.time.to_bits());
                put_vec2(&mut bytes, contact.point);
                put_vec2(&mut bytes, contact.normal);
                put_u64(&mut bytes, contact.target_path.len() as u64);
                for link in &contact.target_path { bytes.extend_from_slice(&link.to_le_bytes()); }
            }
        }
        let bounds = event.volume.bounds();
        put_vec2(&mut bytes, bounds.min);
        put_vec2(&mut bytes, bounds.max);
        event.properties.encode(&mut bytes);
        put_i32(&mut bytes, event.damage);
        event.source.encode(&mut bytes);
        put_bool(&mut bytes, event.attacker.is_some());
        // The room decides which bodies a staged `Volume` hit can reach, so
        // two peers that stage it in different rooms must not agree. It is a
        // value, not an `Entity`, so it is stable across a rewind.
        match event.room {
            None => put_bool(&mut bytes, false),
            Some(room) => {
                put_bool(&mut bytes, true);
                put_u64(&mut bytes, u64::from(room.ordinal()));
            }
        }
        put_u8(
            &mut bytes,
            match event.target {
                HitTarget::Body(_) => 1,
                HitTarget::OrbMatch => 3,
                HitTarget::UnresolvedFeatures => 4,
                // Wire tag 0 is retired. Raw entity indices are not stable across restore.
                HitTarget::Feature(_) => 5,
            },
        );
        put_u8(
            &mut bytes,
            match event.mode {
                HitMode::Knockback => 0,
                HitMode::SafeRespawn => 1,
                HitMode::Capture => 2,
            },
        );
        match &event.knockback {
            None => put_bool(&mut bytes, false),
            Some(kb) => {
                put_bool(&mut bytes, true);
                put_f32(&mut bytes, kb.dir);
                match kb.magnitude {
                    HitKnockbackMagnitude::FeelScale(value) => {
                        put_u8(&mut bytes, 0);
                        put_f32(&mut bytes, value);
                    }
                    HitKnockbackMagnitude::LaunchSpeed(value) => {
                        put_u8(&mut bytes, 1);
                        put_f32(&mut bytes, value);
                    }
                }
                put_vec2(&mut bytes, kb.source_pos);
                put_vec2(&mut bytes, kb.impact_pos);
                match kb.launch_dir {
                    None => put_bool(&mut bytes, false),
                    Some(dir) => {
                        put_bool(&mut bytes, true);
                        put_vec2(&mut bytes, dir.world());
                    }
                }
                // ⛔⛔ THE REACTION KIND, AND IT WAS MISSING. `HitReaction`
                // decides whether the victim gets its air dodge back, leaves
                // helplessness, takes hitlag, takes hitstun, takes the recoil
                // lock, and which launch path it enters — six outcomes — and two
                // staged hits identical in every other field but Strike-vs-
                // Windbox fingerprinted the SAME. That is exactly the thing this
                // function's own header forbids: *"everything that decides what
                // the hit DOES participates"*.
                //
                // ⭐ AN EXPLICIT TAG, never a derive: the byte is the wire's, so
                // adding a variant must be a decision about the wire rather than
                // a silent renumber.
                put_u8(
                    &mut bytes,
                    match kb.reaction {
                        ambition_platformer2d_core::hit_response::HitReaction::Strike => 0,
                        ambition_platformer2d_core::hit_response::HitReaction::Windbox => 1,
                    },
                );
                // The guard policy decides whether a raised guard blocks the
                // hit and what the block spends, so it is in the fingerprint.
                // An explicit tag, as for the reaction.
                match kb.guard {
                    ambition_platformer2d_core::hit_response::HitGuard::Blockable { extra_shield_damage,
                    } => {
                        put_u8(&mut bytes, 0);
                        bytes.extend_from_slice(&extra_shield_damage.to_le_bytes());
                    }
                    ambition_platformer2d_core::hit_response::HitGuard::Unblockable => {
                        put_u8(&mut bytes, 1)
                    }
                }
                // AUTOLINK, and it must be IN the fingerprint: it decides the
                // victim's velocity, so two peers that disagree about whether a
                // pulse holds or launches disagree about the whole match. One
                // byte on every ordinary hit, which is what `None` costs.
                match &kb.follow {
                    None => put_bool(&mut bytes, false),
                    Some(follow) => {
                        put_bool(&mut bytes, true);
                        put_vec2(&mut bytes, follow.anchor_world);
                        put_f32(&mut bytes, follow.carry);
                        put_f32(&mut bytes, follow.pull);
                        put_f32(&mut bytes, follow.max_speed);
                        put_vec2(&mut bytes, follow.source_vel);
                    }
                }
            }
        }
        for key in &event.ignored_targets {
            put_str(&mut bytes, key);
        }
    }
    checksum_bytes(&bytes)
}

#[cfg(test)]
mod pending_hit_checksum_tests {
    use super::*;
    use crate::events::{HitEvent, HitMode, HitSource, HitTarget, PendingPlayerHitEvents};
    use ambition_platformer2d_core as ae;
    use ambition_platformer2d_core::hit_response::HitReaction;

    fn staged(reaction: HitReaction) -> PendingPlayerHitEvents {
        staged_between(reaction, Some("alpha"), Some("xavier"))
    }

    #[test]
    fn deferred_hits_keep_shot_and_credit_facts_without_host_session_counters() {
        use ambition_platformer2d_shared_tangle::{lifecycle::{LiveRoomInstance, SessionScopeId}, sim_id::SimId};
        use crate::{HitIdentity, HitOrigin};
        let mut pending = staged(HitReaction::Strike);
        pending.0[0].event.origin = Some(HitOrigin {
            damage_types: Default::default(),
            ray_jump: None,
            verb_families: Vec::new(),
            projectile: Some(HitIdentity { id: Some(SimId::placement("shot")), room: Some(LiveRoomInstance::ACTIVATION), session: Some(SessionScopeId(1)) }),
            attacker: Some(HitIdentity { id: Some(SimId::placement("deflector")), room: Some(LiveRoomInstance::ACTIVATION), session: Some(SessionScopeId(1)) }),
        });
        let baseline = pending_player_hits_checksum(&pending);
        let mut changed = pending.clone();
        let origin = changed.0[0].event.origin.as_mut().unwrap();
        origin.projectile.as_mut().unwrap().session = Some(SessionScopeId(99));
        origin.attacker.as_mut().unwrap().session = Some(SessionScopeId(99));
        assert_eq!(baseline, pending_player_hits_checksum(&changed));
        for variant in 0..5 {
            let mut changed = pending.clone();
            let origin = changed.0[0].event.origin.as_mut().unwrap();
            match variant {
                0 => origin.projectile.as_mut().unwrap().id = Some(SimId::placement("other shot")),
                1 => origin.attacker.as_mut().unwrap().id = Some(SimId::placement("other deflector")),
                2 => origin.attacker.as_mut().unwrap().room = Some(LiveRoomInstance::from_ordinal(1)),
                3 => origin.projectile.as_mut().unwrap().room = Some(LiveRoomInstance::from_ordinal(1)),
                _ => origin.projectile.as_mut().unwrap().session = None,
            }
            assert_ne!(baseline, pending_player_hits_checksum(&changed));
        }
    }

    fn staged_between(
        reaction: HitReaction,
        attacker: Option<&str>,
        victim: Option<&str>,
    ) -> PendingPlayerHitEvents {
        use ambition_platformer2d_shared_tangle::sim_id::SimId;
        PendingPlayerHitEvents(vec![crate::events::StagedPlayerHit {
            reaction_replaced: false,
            attacker_id: attacker.map(SimId::placement),
            victim_id: victim.map(SimId::placement),
            event: HitEvent { status: None,
                origin: None,
                properties: Default::default(),
                contact: None,
                pieces: Vec::new(),
                volume: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::new(8.0, 8.0)).into(),
                damage: 0,
                source: HitSource::Melee,
                attacker: None,
                room: None,
                target: HitTarget::UnresolvedFeatures,
                mode: HitMode::Knockback,
                knockback: Some(crate::HitKnockback {
                    reaction,
                    dir: 1.0,
                    magnitude: crate::HitKnockbackMagnitude::LaunchSpeed(120.0),
                    source_pos: ae::Vec2::ZERO,
                    impact_pos: ae::Vec2::new(10.0, 0.0),
                    launch_dir: None,
                    follow: None,
                    guard: Default::default(),
                }),
                ignored_targets: Vec::new(),
                strike_sfx: None,
                            attacker_move_instance: None,
            },
        }])
    }

    /// ⛔⛔ TWO STAGED HITS THAT DIFFER ONLY IN WHAT THEY DO MUST NOT FINGERPRINT
    /// THE SAME.
    ///
    /// `HitReaction` decides six outcomes for the victim — the air-dodge refund,
    /// leaving helplessness, hitlag, hitstun, the recoil lock, and which launch
    /// path it takes — and it was absent from this projection, so a Strike and a
    /// Windbox identical in every other field checksummed identically. The
    /// desync oracle was blind to the most consequential field the pulse
    /// carries, which is precisely what this function's header forbids:
    /// "everything that decides what the hit DOES participates".
    ///
    /// ⭐ NOT SNAPSHOT LOSS — `PendingPlayerHitEvents` is clone-rewound, so the
    /// value itself always came back. What was broken is the ORACLE: two peers
    /// that had genuinely diverged here agreed on their checksums and reported
    /// health.
    ///
    /// ⭐ THE EQUALITY ARM IS THE PREMISE GUARD. Without it this passes against a
    /// projection that has become sensitive to something incidental — the vector's
    /// address, an iteration order — and would then differ for two IDENTICAL
    /// queues too.
    /// ⛔⛔ AND WHO THE HIT CONNECTS, WHICH WAS THE BIGGER HOLE OF THE TWO.
    ///
    /// The reaction byte separates "same people, different reaction". Nothing
    /// separated "different people, same reaction": the attacker was reduced to
    /// `is_some()` and `HitTarget::Body(victim)` to its bare tag, so a staged
    /// A-hits-X and a staged B-hits-Y fingerprinted identically with every other
    /// field equal — while `HitTarget::Body` is documented as the COMPLETE
    /// victim-routing answer.
    ///
    /// ⭐ THE LAST ARM IS THE ONE THAT SAYS THE KEY IS SEMANTIC. Rebuilding the
    /// same two named bodies must give the same fingerprint however the world
    /// allocated them — which is the property `Entity` could never have, and the
    /// reason hashing it would have been a worse instrument than the blindness
    /// it replaced.
    /// The guard policy decides whether a raised guard blocks the staged hit
    /// and what the block spends (S0.3), so two staged hits one policy apart
    /// fingerprint apart. The equality arm is the premise guard.
    #[test]
    fn the_guard_policy_is_in_the_fingerprint() {
        use ambition_platformer2d_core::hit_response::HitGuard;
        let with = |guard: HitGuard| {
            let mut queue = staged(HitReaction::Strike);
            queue.0[0].event.knockback.as_mut().expect("the staged hit pushes").guard = guard;
            pending_player_hits_checksum(&queue)
        };
        let ordinary = with(HitGuard::default());
        assert_eq!(ordinary, with(HitGuard::default()), "one queue fingerprinted two ways");
        assert_ne!(ordinary, with(HitGuard::Unblockable), "an unblockable hit fingerprinted as an ordinary one");
        assert_ne!(
            ordinary,
            with(HitGuard::Blockable { extra_shield_damage: 6 }),
            "a guard breaker fingerprinted as an ordinary hit"
        );
    }

    #[test]
    fn who_the_hit_connects_is_in_the_fingerprint_and_it_is_not_the_entity() {
        let baseline = pending_player_hits_checksum(&staged_between(
            HitReaction::Strike,
            Some("alpha"),
            Some("xavier"),
        ));

        assert_ne!(
            baseline,
            pending_player_hits_checksum(&staged_between(
                HitReaction::Strike,
                Some("alpha"),
                Some("yolanda"),
            )),
            "the same attacker hitting a DIFFERENT victim fingerprinted the same"
        );
        assert_ne!(
            baseline,
            pending_player_hits_checksum(&staged_between(
                HitReaction::Strike,
                Some("bravo"),
                Some("xavier"),
            )),
            "a DIFFERENT attacker hitting the same victim fingerprinted the same"
        );
        assert_ne!(
            baseline,
            pending_player_hits_checksum(&staged_between(
                HitReaction::Strike,
                None,
                Some("xavier"),
            )),
            "an UNIDENTIFIED attacker fingerprinted the same as a named one"
        );
        assert_eq!(
            baseline,
            pending_player_hits_checksum(&staged_between(
                HitReaction::Strike,
                Some("alpha"),
                Some("xavier"),
            )),
            "two queues naming the same two bodies fingerprinted differently, so \
             the key is not semantic identity after all"
        );
    }

    #[test]
    fn a_windbox_and_a_strike_do_not_fingerprint_the_same() {
        assert_eq!(
            pending_player_hits_checksum(&staged(HitReaction::Strike)),
            pending_player_hits_checksum(&staged(HitReaction::Strike)),
            "two identical staged queues fingerprinted differently, so the \
             inequality below would prove nothing"
        );
        assert_ne!(
            pending_player_hits_checksum(&staged(HitReaction::Strike)),
            pending_player_hits_checksum(&staged(HitReaction::Windbox)),
            "a staged Strike and a staged Windbox fingerprint the same. They \
             differ in six things the victim will experience on the next step, \
             and a desync between them would report as agreement"
        );
    }
    #[test]
    fn a_pending_contacts_geometry_and_path_affect_its_checksum() {
        let mut pending = staged(HitReaction::Strike);
        let none = pending_player_hits_checksum(&pending);
        let contact = crate::events::HitContact { time: 0.25, point: ae::Vec2::new(10.0, 20.0), normal: ae::Vec2::X, target_path: vec![2, 5] };
        pending.0[0].event.contact = Some(contact.clone());
        let baseline = pending_player_hits_checksum(&pending);
        assert_ne!(none, baseline);
        let mut changes = Vec::new();
        let mut changed = contact.clone(); changed.time = 0.5; changes.push(changed);
        let mut changed = contact.clone(); changed.point.x += 1.0; changes.push(changed);
        let mut changed = contact.clone(); changed.normal = ae::Vec2::Y; changes.push(changed);
        let mut changed = contact.clone(); changed.target_path.reverse(); changes.push(changed);
        for changed in changes {
            pending.0[0].event.contact = Some(changed);
            assert_ne!(baseline, pending_player_hits_checksum(&pending));
        }
    }

}
