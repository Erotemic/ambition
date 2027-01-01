//! Body movement and contact attacks through the shared movement kernel.
//!
//! The body's explicit motion model selects its physics policy. This module
//! supplies live movement and contact behavior for the body seed's ECS view.

use ambition_platformer2d_actor_spawn::body_seed::clusters::ActorMut;
use super::*;
use ambition_characters::actor::BodyCondition;
use ambition_combat::events::{
    HitEvent, HitKnockback, HitKnockbackMagnitude, HitMode, HitSource,
    HitTarget,
};

/// Minimum knockback strength a body-contact hit imparts on the struck body, even
/// when the archetype authored `contact_strength = 0`. Guarantees a body that
/// overlaps an enemy is pushed back OUT of its box rather than sitting inside it
/// taking a hit every i-frame window. Feel-tunable.
const BODY_CONTACT_MIN_KNOCKBACK: f32 = 0.6;

pub(crate) fn fallback_movement_tuning(
    tuning: &ambition_combat::actor_tuning::ActorTuning,
    flight_speed: f32,
) -> ae::MovementTuning {
    let flight_response = (flight_speed * 3.0).max(900.0);
    let mut fallback = tuning.movement.body_tuning(tuning.max_run_speed);
    fallback.flight_terminal_speed = flight_speed;
    fallback.flight_accel = flight_response;
    fallback.flight_drag = flight_response;
    fallback.flight_hover_speed = 0.0;
    fallback.flight_hover_hz = 0.0;
    fallback.flight_direct_velocity = tuning.flight_direct_velocity;
    fallback
}

/// Step an actor's body: its revival, its step while dead, and its step.
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_actor(
    kernels: Option<&ambition_platformer2d_core::movement::MotionKernels>,
    em: &mut ActorMut<'_>,
    world: &ae::World,
    dt: f32,
    condition: BodyCondition,
    frame: ambition_characters::actor::control::ActorControlFrame,
    motion_model: &mut ambition_platformer2d_core::movement::MotionModel,
    // The body's current acceleration/reference frame, resolved ONCE by the
    // environment (the driver) for this body tick. Input projection, the
    // active policy, and every frame-relative limb consume this same value.
    motion_frame: ae::MotionFrame,
    // The move PLAYING on this body, for the helpless derivation. ⛔⛔ THIS
    // WAS HARDCODED `false` with a comment claiming no actor authors a
    // recovery — and that stopped being true the day Smash's CPU fighters
    // took the common moveset resolver, which spends
    // `BodyJumpState::recovery_charges` for ANY body. A human was helpless
    // and a CPU was not, on the same rule.
    playing_a_move: Option<&ambition_combat::moveset::MovePlayback>,
    // Post-hit stagger (§A2 step 7): the body's own `BodyCombat`, applied to
    // the FINAL InputState by the SAME gate the player's input bridge uses.
    hitstun_control_scale: f32,
    // The body's OWN feel, when its character authored one.
    //
    // without this the line below overwrote the axis params from the
    // SHARED dev tuning every tick, so a seated fighter's authored feel was
    // granted by seating and discarded by movement — the asymmetry the
    // grant site's own comment says it exists to prevent.
    authored_tuning: Option<&ae::MovementTuning>,
    combat: &mut ambition_characters::actor::BodyCombat,
    // Inert for every body whose composition never granted the capability, which is every
    // body outside a smash match.
    contact_field: ae::BodyContactField<'_>,
    portal: Option<ae::frame::thread::MotionAdmission<'_>>,
) -> (
    ambition_characters::actor::control::ActorControlFrame,
    ae::FrameEvents,
) {
    if !em.health.alive() {
        em.status.respawn_timer = (em.status.respawn_timer - dt).max(0.0);
        if matches!(
            em.config.tuning.respawn,
            ambition_entity_catalog::placements::RespawnPolicy::InPlace(_)
        ) && em.status.respawn_timer <= 0.0
        {
            // `health.reset()` IS the revive — restoring HP makes `alive()` true.
            em.health.reset();
            // A revive is a RESTART. Same reasoning as the respawn below:
            // `transit_body` keeps maneuver state on purpose, which is right
            // for a blink and wrong for coming back from the dead, and it
            // does not announce `ae::BodyRestarted` to any provider.
            let spawn = em.spawn.pos;
            ambition_characters::actor::restart_body(
                motion_model,
                &mut em.clusters_mut(),
                combat,
                spawn,
                // An IN-PLACE revive moves the body nowhere, so nothing
                // about it turned around. ⚠ The authored `SpawnFacing` is
                // not available to restore instead: `SpawnBaseline` records
                // pos, size and gravity scale and no facing, so a revive
                // could not return one even if it wanted to. Measured
                // 2026-09-21 over `mary_o.ldtk`: 30 authored entities face
                // Left and 0 of them author a respawn interval, so no
                // shipped content reaches this arm with a facing to lose —
                // which is why the baseline is not being widened (and its
                // rollback schema bumped) for it today.
                ae::ResetFacing::Keep,
                ae::DEFAULT_TUNING.air_jumps,
            );
            return (
                ambition_characters::actor::control::ActorControlFrame::neutral(),
                ae::FrameEvents::default(),
            );
        }
        // A DEAD BODY IS STILL A BODY (Jon, 2026-10-18: "dead things are
        // still subject to physics"). Only its will stops: it is moved
        // by the same kernel with no intent. It cannot fly, and a crawler
        // lets go of its surface. Its weight comes back in the frame
        // resolution (`dead_gravity_scale`), so a flyer falls under the
        // normal gravity of its room. A revive restores its flight
        // (`reset_body_clusters`), and a crawler takes hold again by its
        // own contact rule.
        em.flight.fly_enabled = false;
        if let Some(crawler) = motion_model.crawler_mut() {
            crawler.detach();
        }
        let still = ambition_characters::actor::control::ActorControlFrame::neutral();
        let events = integrate_body(
            kernels,
            em,
            world,
            &still,
            motion_model,
            dt,
            motion_frame,
            None,
            hitstun_control_scale,
            authored_tuning,
            combat,
            condition,
            contact_field,
            portal,
        );
        return (still, events);
    }

    // Melee is NOT advanced here. A body's swing is a moveset `"attack"` move
    // (Combat set): `advance_move_playback` ticks it on the owner's proper time
    // and spawns the active-window strike, so movement integration owns movement
    // only. The AI reads `em.attack` (the projected `BodyMelee` read-model) as
    // of the previous frame's advance — a consistent one-frame view.
    // ONE integration arm for every actor: the kernel dispatches on the
    // body's explicit MotionModel (axis-swept, surface momentum, or the
    // adhesive crawler — the former hidden surface-walker path).
    let move_events = integrate_body(
        kernels,
        em,
        world,
        &frame,
        motion_model,
        dt,
        motion_frame,
        playing_a_move,
        hitstun_control_scale,
        authored_tuning,
        combat,
        condition,
        contact_field,
        portal,
    );


    (frame, move_events)
}

/// Integration through the shared movement kernel
/// (`ae::step_motion`) — the unification's core seam, for EVERY actor body.
/// The actor's `kin` supplies the kinematics; its persistent [`ActorBody`]
/// supplies the ancillary movement clusters. The brain's `ActorControlFrame`
/// becomes the body's typed `InputState`, so an actor runs / jumps /
/// coyote-grace-jumps / dashes / flies / crawls and collides through the
/// EXACT code the human player uses — no parallel enemy integrator.
///
/// Grounded bodies map `locomotion → run` + `jump_pressed → buffered jump`.
/// Flying bodies (`flight.fly_enabled`) are steered by the brain's exact
/// `velocity_target` (the free-mover command): it is projected into the body
/// frame and normalised by the flight terminal so the shared flight limb steers
/// toward it at the body's own flight speed — the `velocity_target`→intent
/// bridge that lets aerial actors share the pipeline.
///
/// The pipeline owns hazard/out-of-bounds as a *flag* (it never teleports an
/// actor to the player spawn); the actor's damage / OOB systems own that. The
/// pipeline `FrameEvents` are RETURNED so the driver can react to body events
/// it cares about (e.g. emit the blink sfx/vfx from `events.blinks`).
#[allow(clippy::too_many_arguments)]
fn integrate_body(
    kernels: Option<&ambition_platformer2d_core::movement::MotionKernels>,
    em: &mut ActorMut<'_>,
    world: &ae::World,
    frame: &ambition_characters::actor::control::ActorControlFrame,
    motion_model: &mut ambition_platformer2d_core::movement::MotionModel,
    dt: f32,
    motion_frame: ae::MotionFrame,
    // Threaded to `update`'s helpless derivation. See its parameter.
    playing_a_move: Option<&ambition_combat::moveset::MovePlayback>,
    hitstun_control_scale: f32,
    // The body's OWN feel, when its character authored one.
    //
    // without this the line below overwrote the axis params from the
    // SHARED dev tuning every tick, so a seated fighter's authored feel was
    // granted by seating and discarded by movement — the asymmetry the
    // grant site's own comment says it exists to prevent.
    authored_tuning: Option<&ae::MovementTuning>,
    combat: &mut ambition_characters::actor::BodyCombat,
    condition: BodyCondition,
    contact_field: ae::BodyContactField<'_>,
    portal: Option<ae::frame::thread::MotionAdmission<'_>>,
) -> ae::FrameEvents {
    let flying = em.flight.fly_enabled;
    let flight_speed = em.config.tuning.flight_speed(&em.policy.0);
    let fallback;
    let resolved_tuning = if let Some(tuning) = authored_tuning {
        tuning
    } else {
        fallback = fallback_movement_tuning(&em.config.tuning, flight_speed);
        &fallback
    };

    let mut input = if flying {
        // `velocity_target` (world px/s) → flight stick intent: project onto the
        // body frame the flight limb integrates in, normalise by the terminal so
        // a full-speed command maps to a full-deflection stick.
        let vt = frame.velocity_target;
        let mut i = frame.to_input_state();
        let local_target = motion_frame.to_local(vt.vec());
        i.axes = ae::LocalAxes::new(
            (local_target.x / flight_speed).clamp(-1.0, 1.0),
            (local_target.y / flight_speed).clamp(-1.0, 1.0),
        );
        i
    } else {
        frame.to_input_state()
    };
    // Post-hit stagger on the FINAL InputState (§A2 step 7) — the SAME gate
    // the player's input bridge applies: recoil-lock is a hard zero (the
    // knockback carries the body, it can't steer back in), hitstun reduces
    // movement authority but preserves the attack verb. Applied after the
    // flight-axis override so a knocked flyer loses its steering too.
    ambition_combat::attack_support::apply_post_hit_input_gates(
        &mut input,
        hitstun_control_scale,
        combat,
        em.shield,
        condition.tumbling,
        // THE SAME RULE THE HUMAN ROAD ASKS. An actor with no recovery never
        // satisfies it, so ordinary enemies are unaffected by construction —
        // which is what the hardcoded `false` was trying to say and got
        // wrong the moment a CPU fighter authored one.
        ambition_combat::moveset::body_is_helpless(
            em.jump,
            em.ground.on_ground,
            playing_a_move,
        ),
    );
    // A press while a move plays starts nothing, so it owes no slash
    // recoil. The kernel shoves a body back on every tick its attack is
    // pressed, and a brain holds the press through its swing: the shoves
    // added up to a run three times the body's own.
    if playing_a_move.is_some() {
        input.attack_pressed = false;
    }
    // The move playing may hold this body on its floor at an edge, as on
    // the human road (`body/integration.rs`).
    input.holds_floor_edge |= playing_a_move.is_some_and(|playing| playing.spec.gates.stops_at_ledge);
    input.ledge_catch = move_ledge_catch(playing_a_move.map(|playing| (&playing.spec.gates, playing.t)));
    // A crawler's params are refreshed here as `step_body` refreshes the
    // axis params: its pace is its DRIVER's, asked of the live policy like
    // the flight speed above, so a policy a provocation installs paces the
    // body on its next step; its fall is the body's resolved tuning.
    if let Some(crawler) = motion_model.crawler_mut() {
        crawler.params = ae::CrawlerParams {
            crawl_speed: em.config.tuning.crawl_speed(&em.policy.0),
            max_fall_speed: resolved_tuning.max_fall_speed,
        };
    }
    let mut clusters = em.clusters_mut();
    clusters.grounding = if flying {
        ae::Grounding::Airborne
    } else {
        ae::Grounding::RefillAirJumps(MAX_ENEMY_AIR_JUMPS)
    };
    let result = ambition_characters::actor::step_body(
        motion_model,
        &mut clusters,
        combat,
        resolved_tuning,
        condition.out_of_play,
        ae::MotionStepContext {
            kernels,
            admission: portal,
            world,
            input,
            frame: motion_frame,
            facing_intent: frame.facing,
            dt,
            contact: contact_field,
            pose_owned_externally: condition.pose_owned_externally,
            // ⭐ THE SAME PLAYBACK THE HELPLESS DERIVATION READS, asked a
            // second question. A recovery spent on the floor must not be
            // handed back by the grounded refresh while the move that spent
            // it is still running — see
            // `MotionStepContext::recovery_commitment_outstanding`.
            recovery_commitment_outstanding:
                ambition_combat::moveset::recovery_commitment_outstanding(playing_a_move),
        },
    );
    drop(clusters);
    // Publish the body's support/orientation fact from the ONE kernel
    // result: a crawler's clung surface, a supported body's contact normal,
    // anti-down otherwise. This keeps the read-model live for every body
    // (§B2) without any policy-specific branch.
    em.surface.surface_normal = result.surface_normal;
    // Route progress from the ACCEPTED position, after this step's
    // collision: a body held short by a wall has not arrived.
    if let Some(route) = &mut em.motion.0 {
        route.arrive(em.kin.pos);
    }
    result.events
}

// ---- Consumer-facing geometry / combat helpers (ports of the
// matching the cluster component accessors.

pub(crate) fn bark_anchor(kin: &ae::BodyKinematics) -> ae::Vec2 {
    kin.pos + ae::Vec2::new(0.0, -kin.size().y * 0.72 - 16.0)
}

/// A body's contact attack, read from its motion and authored tuning.
pub struct ContactAttack {
    pub volume: ae::Aabb,
    pub damage: i32,
    pub strength: f32,
    pub source_pos: ae::Vec2,
    pub facing: f32,
    /// The attacker's local side axis, for the frame-correct separating push.
    pub frame_side: ae::Vec2,
}

impl ContactAttack {
    pub fn from_body(
        kin: &ae::BodyKinematics,
        surface: &ae::body_clusters::ActorSurfaceState,
        tuning: &ambition_combat::actor_tuning::ActorTuning,
    ) -> Option<Self> {
        if !tuning.body_contact_damage { return None; }
        let down = -surface.surface_normal.normalize_or(ae::Vec2::new(0.0, -1.0));
        Some(Self {
            volume: kin.aabb(),
            damage: tuning.damage_amount,
            strength: tuning.contact_strength.max(BODY_CONTACT_MIN_KNOCKBACK),
            source_pos: kin.pos,
            facing: kin.facing,
            frame_side: ae::AccelerationFrame::new(down).side,
        })
    }

    pub fn hit_event(
        &self,
        attacker: bevy::prelude::Entity,
        target: bevy::prelude::Entity,
        target_body: ae::Aabb,
        touching_at_entry: bool,
    ) -> Option<HitEvent> {
        if !touching_at_entry && !self.volume.strict_intersects(target_body) {
            return None;
        }
        let impact = midpoint(target_body.center(), self.volume.center());
        let dir =
            ((target_body.center() - self.source_pos).dot(self.frame_side)).signum_or(self.facing);
        Some(HitEvent { status: None,
            origin: None,
            properties: Default::default(),
            contact: None,
            pieces: Vec::new(),
            strike_sfx: None,
            volume: self.volume.into(),
            damage: self.damage,
            source: HitSource::Contact,
            attacker: Some(attacker),
            room: None,
            target: HitTarget::Body(target),
            mode: HitMode::Knockback,
            knockback: Some(HitKnockback {
                // An ordinary hit: it stuns.
                reaction: ambition_platformer2d_core::hit_response::HitReaction::Strike,
                dir,
                magnitude: HitKnockbackMagnitude::FeelScale(self.strength),
                source_pos: self.source_pos,
                impact_pos: impact,
                launch_dir: None,
                follow: None,
                guard: Default::default(),
            }),
            ignored_targets: Vec::new(),
                    attacker_move_instance: None,
        })
    }
}

#[cfg(test)]
pub(crate) trait SeedActorIntegrationTestExt:
    ambition_platformer2d_actor_spawn::body_seed::clusters::SeedActorMut
{
    /// One integration tick over a pre-spawn seed, with optional runtime inputs
    /// defaulted exactly as the historical actor-movement scratch harness did.
    #[allow(clippy::too_many_arguments)]
    fn update_for_test(
        &mut self,
        world: &ae::World,
        dt: f32,
        pose_owned_externally: bool,
        frame: ambition_characters::actor::control::ActorControlFrame,
        motion_model: &mut ambition_platformer2d_core::movement::MotionModel,
        motion_frame: ae::MotionFrame,
    ) -> ambition_characters::actor::control::ActorControlFrame {
        update_actor(
                None,
                &mut self.as_actor_mut(),
                world,
                dt,
                BodyCondition { pose_owned_externally, ..Default::default() },
                frame,
                motion_model,
                motion_frame,
                // No move playing on a scratch rig, so it is never helpless.
                None,
                ambition_combat::feel::FeelTuning::default().hitstun_control_scale,
                None,
                &mut ambition_characters::actor::BodyCombat::default(),
                // A single-body rig: nobody to be solid to.
                ae::BodyContactField::NONE,
                None,
            )
            .0
    }
}

#[cfg(test)]
impl SeedActorIntegrationTestExt for ambition_platformer2d_actor_spawn::body_seed::ActorClusterSeed {}

#[cfg(test)]
mod body_box_tests;
#[cfg(test)]
mod dash_tests;
#[cfg(test)]
mod hitlag_tests;
#[cfg(test)]
mod ledge_facing_tests;
#[cfg(test)]
mod lunge_tests;
