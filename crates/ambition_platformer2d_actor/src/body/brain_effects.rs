//! EFFECTS-stage consumers for `ActorActionMessage`.
//!
//! Hitboxes, projectiles, SFX, VFX, and recoil are driven from resolved
//! action messages rather than from per-actor integration loops.
//!
//! This module owns the consumer Bevy systems that read
//! `ReplayMessageReader<ActorActionMessage>` and produce effects. Each
//! system is one variant of `ActionRequest`; the upstream
//! `emit_brain_action_messages` resolver translates the actor's
//! `ActorControl` frame + `ActionSet` into the per-request stream
//! these systems consume.
//!
//! Schedule:
//! - `emit_brain_action_messages` runs first
//! - these systems run after, reading the same message stream
//! - the `BrainActionCounter` observer is unaffected (it counts but
//!   doesn't consume)

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use bevy::prelude::*;

use ambition_characters::brain::{
    action_set::{ActionRequest, ProjectileFlight, RangedCommitment},
    ActorActionMessage,
};
#[cfg(test)]
use ambition_combat::feel::FeelTuning;
use ambition_projectiles::{ProjectileSpawn};
use ambition_combat::projectile_spawn::{ProjectileSpawnRequest, ProjectileStart};
use ambition_sfx::{SfxMessage, SfxWriter};

/// Projectile envelope shared by every ranged enemy. Future
/// per-archetype overrides (slower arrows, gravity-arc rocks)
/// will move this into an `ActionSet`-derived parameter.
const PROJECTILE_HALF_EXTENT: ae::Vec2 = ae::Vec2::new(10.0, 8.0);
const PROJECTILE_MAX_LIFETIME: f32 = 2.4;

/// How long the actor's post-fire Shoot overlay pose holds — matches the player's
/// `SHOOT_ANIM_HOLD_SECS` (`projectile::systems`) so a possessed body and an
/// autonomous one pulse the same, short enough that rapid fire stutters
/// Shoot↔locomotion rather than locking the read (§A9 follow-up).
const SHOOT_ANIM_HOLD_SECS: f32 = 0.18;

/// Read every `ActorActionMessage::Ranged` and spawn the matching projectile.
/// Applies recoil to the firing body's velocity.
///
/// BODY-GENERIC. The query now names only what firing actually needs: kinematics, the body's refire
/// floor ([`ambition_combat::RangedRefire`]), its surface frame, and an OPTIONAL archetype config
/// for the per-archetype default look. Any body that emits `ActionRequest::Ranged` now fires
/// through this one consumer.
/// WHERE A SHOT IS BORN, for every muzzle a ranged action can name.
///
/// ⭐ EXTRACTED SO IT CAN BE ASKED. This was inline in the fire system, which
/// meant the only way to check that an authored muzzle actually moved the spawn
/// point was to stand up an app, a body, a weapon and a fired shot — so nothing
/// checked it, and `Muzzle::Offset` could have resolved to the body origin
/// forever without a test noticing.
///
/// `origin` is the body's spawn origin; `facing` comes from the same
/// kinematics, and `height` scales the normalized offsets.
///
/// `hand_world` is where the body holds its weapon on this tick, in the world
/// (`ambition_combat::body_landmarks::holding_hand_world`: the hand its rig or its art
/// puts there, else the fixed hand offset). A hand muzzle fires from it.
pub fn muzzle_world_pos(
    muzzle: ambition_characters::brain::action_set::Muzzle,
    origin: ae::Vec2,
    facing: f32,
    height: f32,
    world_dir: ae::Vec2,
    frame: ae::AccelerationFrame,
    hand_world: ae::Vec2,
) -> ae::Vec2 {
    match muzzle {
        ambition_characters::brain::action_set::Muzzle::Hand { ahead, above } => {
            hand_world + world_dir * ahead + frame.to_world(ae::Vec2::new(0.0, -above))
        }
        ambition_characters::brain::action_set::Muzzle::BodyOrigin => {
            origin + frame.to_world(ae::Vec2::new(0.0, -8.0))
        }
        // ⭐ THE ACTION'S OWN MUZZLE, resolved exactly the way the hand is:
        // scaled by body height so one authored value fits every body and every
        // sprite tier, flipped by facing, then taken through the acceleration
        // frame so sideways gravity moves the muzzle with the fighter rather
        // than leaving it pointing at the screen's up.
        ambition_characters::brain::action_set::Muzzle::Offset { x, y } => {
            let facing_sign = if facing >= 0.0 { 1.0 } else { -1.0 };
            origin + frame.to_world(ae::Vec2::new(x * height * facing_sign, y * height))
        }
    }
}

pub fn spawn_projectiles_from_brain_actions(
    births: ambition_projectiles::ProjectileBirth,
    mut messages: ReplayMessageReader<ActorActionMessage>,
    mut projectiles: ambition_combat::projectile_spawn::ProjectileWriter,
    mut refused: MessageWriter<ambition_combat::RangedFireRefused>,
    mut sfx: SfxWriter,
    mut actors: Query<(
        // ⭐ READ-ONLY NOW, AND THAT IS A CONSEQUENCE OF THE RECOIL MOVE. This was
        // `&mut BodyKinematics` and the aim-assist comment below justified it as
        // *"borrows kinematics mutably for the recoil"* — the recoil no longer
        // writes here, so a mutable borrow would be an access this system claims
        // and does not use, which constrains the scheduler for nothing.
        &ae::BodyKinematics,
        &mut ambition_combat::RangedRefire,
        Option<&super::ActorSurfaceState>,
        Option<&ambition_combat::actor_tuning::ActorConfig>,
        Option<&ambition_characters::actor::BodyHealth>,
        // ⭐ THE LAUNCH GATEWAY, so recoil is STAGED like every other external
        // push instead of written onto `vel` — see the recoil site below.
        // `Option` because a body with no flight state (a bare fixture, a
        // non-kinematic shooter) still fires; what it does not get is recoil,
        // which is honest, where a direct write would have moved it in a way its
        // motion model does not agree with.
        Option<&mut ae::BodyFlightState>,
    )>,
    // The shots each body's weapon has in flight, for its authored `max_live`.
    weapon_shots: Query<
        &ambition_projectiles::ProjectileOwner,
        With<ambition_projectiles::WeaponShot>,
    >,
    // Disjoint from `actors` — `ActorClusterQueryData` carries no `BodyAnimFacts`,
    // so this second view borrows the firing body's overlay-pose facts without
    // aliasing. Arms the Shoot pose on the frame the body accepts a shot.
    mut anim_facts: Query<&mut ambition_characters::actor::BodyAnimFacts>,
    // A body's weapon hand this tick, for a hand muzzle. The installer orders
    // this system after `BodyRigPoseResolved`, so a rig's pose is this tick's,
    // and the clocks an art package answers under are the clocks that pose
    // was resolved from.
    landmarks: ambition_combat::body_landmarks::BodyLandmarks,
    // ── AIM ASSIST ── the three reads that turn "the way I was pointing" into
    // "at the one opponent over there". Read-only, and so is `actors`' view of
    // kinematics now that recoil stages at the launch gateway instead of writing
    // velocity here.
    relations: Option<Res<ambition_combat::targeting::FactionRelations>>,
    shooters: Query<(
        &ambition_characters::actor::ActorFaction,
        Option<&ambition_combat::targeting::MatchTeam>,
        Option<&ambition_characters::control::DrivingParticipant>,
    )>,
    candidates: Query<(
        Entity,
        &ae::CenteredAabb,
        &ambition_characters::actor::ActorFaction,
        &ambition_characters::actor::BodyHealth,
        Option<&ambition_combat::targeting::MatchTeam>,
        Option<&ambition_characters::control::DrivingParticipant>,
        // ⛔⛔ THE WORLD'S HANDS ARE OFF IT, AND HEALTH DOES NOT SAY SO. D201's
        // stock loss calls `health.reset()` the instant the stock is spent, so a
        // fighter waiting out its death beat reads FULL HEALTH while lying
        // untouchable at the blast line. This scan asked `health.alive()` and
        // therefore bent an assisted shot toward a body nothing can hit — the
        // same defect `select_actor_targets` already carries the lesson for, one
        // authority over.
        (
            Has<ambition_combat::death_rules::OutOfPlay>,
            Option<&ambition_platformer2d_core::DepthPlane>,
        ),
        // ⛔ THE STABLE IDENTITY, because an exact distance tie decided by
        // `Entity` is a desync: bevy_ggrs destroys and recreates rollback
        // entities, so the raw id a resimulation sees is not the one the
        // confirmed timeline saw.
        Option<&ambition_platformer2d_shared_tangle::sim_id::SimId>,
    )>,
    // The shot's report is heard in the shooter's live room.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    // WHO WROTE THIS BODY'S VELOCITY. The causal log answers "what is the
    // velocity" and never "who set it", so a body that moves without asking to
    // costs a survey of all 70 velocity writers to explain — measured, six
    // rebuild-and-print cycles on one 12-tick window. Recoil is one
    // of those writers and the first to say so out loud.
    //
    // `Option`, because the FEATURE and the PLUGIN are two switches: a host
    // may compile the publishers without installing an inspector.
    #[cfg(feature = "causal")] log: Option<ResMut<ambition_causal::CausalRecording>>,
    #[cfg(feature = "causal")] identities: Query<&ambition_combat::components::ActorIdentity>,
    #[cfg(feature = "causal")] tick: Option<Res<ambition_time::SimTick>>,
) {
    #[cfg(feature = "causal")]
    let mut log = log;
    for msg in messages.read() {
        let ActionRequest::Ranged {
            spec,
            origin,
            fire,
            commitment,
        } = msg.request.clone()
        else {
            continue;
        };
        // ⛔ `body_flight`, NOT `flight`: this scope already binds `flight` to
        // `ProjectileFlight`, the projectile's own envelope. Two different things
        // called the same word one block apart is how the wrong one gets staged.
        let Ok((kin, mut refire, surface, config, health, body_flight)) =
            actors.get_mut(msg.actor)
        else {
            // Message references a body that no longer exists
            // (despawned this frame). Skip silently.
            continue;
        };
        // Capability, not AI policy: the body fires because it OWNS a ranged
        // `ActionSet` slot (the upstream resolver only emits `Ranged` for a body
        // whose `ActionSet.ranged.is_some()`). A player possessing a peaceful NPC
        // fires its authored weapon; an autonomous peaceful NPC has no ranged
        // slot, so it emits nothing. Disposition (attack-or-not while autonomous)
        // is the BRAIN's business, not this effect consumer's.
        // A dead body fires nothing. `None` (a headless test body with no health
        // pool) is treated as alive, matching the shared hit resolver.
        if health.is_some_and(|h| !h.alive()) {
            continue;
        }
        let discharge = spec.discharge.clone().unwrap_or_default();
        let hand_world = if matches!(discharge.muzzle, ambition_characters::brain::action_set::Muzzle::Hand { .. }) {
            match ambition_combat::body_landmarks::holding_hand_world(&landmarks, msg.actor, &kin) {
                Ok(hand) => hand,
                Err(fault) => { warn!(?fault, "hand muzzle map refused"); continue; }
            }
        } else { kin.pos };
        // ⭐⭐ HOW THIS SHOT LEAVES THE WEAPON, ASKED OF THE WEAPON. These four
        // choices — the look, the muzzle, the cue, the kick — were decided here
        // by `held_item_id == Some("gun_sword")`, so R. Badely's side-B
        // got none of them despite drawing a weapon whose own row says *"same
        // art, same discharge, same hand"*. See
        // `ambition_characters::brain::action_set::Discharge`; this site no
        // longer knows any weapon's name.
        // The projectile's APPEARANCE is an OPEN visual id the render layer
        // resolves through the content catalog — never the owner-id string.
        // Precedence: the ACTION's own authored visual (a drawn weapon and an
        // equipment-granted verb both bring their look with them), else the
        // archetype's default ranged look, else the look of the action's
        // style (a thrown rock is a rock).
        let visual_id = spec
            .visual
            .clone()
            .or_else(|| config.map(|c| c.tuning.ranged_visual.clone()).filter(|id| !id.is_empty()))
            .unwrap_or_else(|| spec.style.default_visual().to_string());
        // Flight is the ACTION's to author; the shared envelope is the fallback
        // for every ranged verb that doesn't care.
        let flight = spec.flight.unwrap_or(ProjectileFlight {
            properties: Default::default(), guard: Default::default(),
            gravity: 0.0,
            bounces: 0,
            bounce_on_world_contact: false,
            max_lifetime: PROJECTILE_MAX_LIFETIME,
            half_extent: PROJECTILE_HALF_EXTENT,
            // The pool's own straight envelope never turns around; a shot that
            // does says so on its authored flight.
            boomerang_return_s: None,
            splash_half_extent: 0.0,
        });
        let gravity_dir = -surface
            .map(|s| s.surface_normal)
            .unwrap_or(ae::Vec2::new(0.0, -1.0))
            .normalize_or(ae::Vec2::new(0.0, -1.0));
        let frame = ae::AccelerationFrame::new(gravity_dir);
        // The body can turn during a move. An offset muzzle follows the move pose.
        let muzzle_facing = match commitment {
            RangedCommitment::Attempt => kin.facing,
            RangedCommitment::CommittedMove { mirrored, .. } => {
                if mirrored { -1.0 } else { 1.0 }
            }
        };
        // The shot points from the barrel pivot to its target. Moving the
        // muzzle ahead along that line does not change the aim.
        let pivot = muzzle_world_pos(
            discharge.muzzle,
            origin,
            muzzle_facing,
            kin.size().y,
            ae::Vec2::ZERO,
            frame,
            hand_world,
        );
        // A brain that aimed at a point is aimed from the pivot at it. Its
        // direction was taken from the body centre, and a shot sent along it
        // from an offset muzzle passes the point by the offset.
        let commanded = match fire.at {
            Some(at) => (at - pivot).normalize_or(fire.dir_to_world(frame).normalize_or_zero()),
            None => fire.dir_to_world(frame).normalize_or_zero(),
        };
        // ⭐ THE ONE PLACE A SHOT'S DIRECTION BECOMES WORLD-SPACE, which is the
        // only place an assist can be applied once and hold for every path that
        // fires — a move's timed `Ranged` event, a flat brain fire, a possessed
        // body, a replay. Bending it upstream would have to bend a
        // frame-relative vector and would miss half of them.
        let world_dir = match spec.aim_assist {
            None => commanded,
            Some(assist) => {
                let muzzle = pivot;
                let matrix = relations.as_deref();
                let foes = shooters.get(msg.actor).ok().map(|(faction, team, driver)| {
                    candidates
                        .iter()
                        .filter(
                            move |(
                                candidate,
                                _,
                                candidate_faction,
                                health,
                                candidate_team,
                                candidate_driver,
                                (out_of_play, plane),
                                _,
                            )| {
                                *candidate != msg.actor
                                // The shared gate, not a second health reading.
                                && !ambition_combat::util::body_is_untouchable(
                                    Some(health),
                                    *out_of_play,
                                    *plane,
                                )
                                && ambition_combat::targeting::combat_relation(
                                    matrix,
                                    ambition_combat::targeting::Combatant { faction: *faction, driver: driver, team },
                                    None,
                                    *candidate,
                                    ambition_combat::targeting::Combatant {
                                        faction: **candidate_faction,
                                        driver: *candidate_driver,
                                        team: *candidate_team,
                                    },
                                )
                                .is_target()
                            },
                        )
                        .map(|(candidate, aabb, _, _, _, _, _, sim_id)| {
                            (candidate, sim_id.cloned(), aabb.center)
                        })
                        .collect::<Vec<_>>()
                });
                match foes {
                    Some(foes) => ambition_combat::targeting::assisted_fire_direction(
                        muzzle, commanded, assist, foes,
                    ),
                    None => commanded,
                }
            }
        };
        let spawn_origin = muzzle_world_pos(
            discharge.muzzle,
            origin,
            muzzle_facing,
            kin.size().y,
            world_dir,
            frame,
            hand_world,
        );
        // A hand at the hip of a short body is closer to its feet than the shot
        // is tall: the shot is born clear of the ground it stands on.
        let spawn_origin = match discharge.muzzle {
            ambition_characters::brain::action_set::Muzzle::Hand { .. } => {
                let prepared = landmarks.place_rig_point(msg.actor, ae::Vec2::ZERO, &kin)
                    .and_then(|feet| ambition_combat::shot_birth::clear_of_the_feet(spawn_origin, &kin, feet, flight.half_extent));
                match prepared {
                    Ok(origin) => origin,
                    Err(fault) => { warn!(?fault, "hand muzzle clearance refused"); continue; }
                }
            }
            _ => spawn_origin,
        };
        let spawn = ProjectileSpawn {
            reply: None, properties: flight.properties, guard: flight.guard,
            origin: spawn_origin,
            dir: world_dir,
            speed: spec.speed(),
            damage: spec.damage(),
            max_lifetime: flight.max_lifetime,
            half_extent: flight.half_extent,
            gravity: flight.gravity,
            visual_id,
            bounces: flight.bounces,
            bounce_on_world_contact: flight.bounce_on_world_contact,
            splash_half_extent: flight.splash_half_extent,
            boomerang_return_s: flight.boomerang_return_s,
        };
        let mut request = ProjectileSpawnRequest::open(msg.actor, spawn, ProjectileStart::StepThisTick)
            .from_weapon()
            // The weapon's growing launch, at the charge this shot was released
            // with (`RangedActionSpec::at_charge` scaled it).
            .with_launch(spec.launch.map(|launch| ambition_projectiles::ProjectileLaunch {
                base: launch.base,
                growth: launch.growth,
            }));
        request.projectile.body = match births.prepare(msg.actor, kin.pos, request.projectile.body) {
            Ok(body) => body,
            Err(refusal) => { warn!(?refusal, "body projectile birth refused"); continue; }
        };
        // Body-side fire-rate enforcement for an ATTEMPT (invariant I3): a
        // controller emits `fire` every in-band tick and never rate-limits
        // itself, so the body accepts a shot only when the weapon is off
        // cooldown. A blocked attempt spawns nothing, and that is honest — the
        // controller was told nothing and the player was shown nothing.
        //
        // ⭐⭐ A COMMITTED MOVE IS NOT AN ATTEMPT. Its recharge was spent where
        // the move was ACCEPTED (`moveset::start_move`), a quarter of a second
        // and one whole windup animation ago. Asking again here is what made an
        // accepted Charge Shot play its charge and fire nothing — 22 of 28
        // authored ranged events in the duel arena, measured 2026-08-23.
        //
        // ⛔ SO THE FLOOR DID NOT GO AWAY; IT MOVED UPSTREAM, and it is authored
        // now (`RangedActionSpec::refire_s`) rather than being one constant in
        // this file that every character in the game was silently balanced
        // around.
        //
        // The live-shot limit is the same kind of gate and is asked with it. A
        // committed move asked it where the move was accepted.
        if commitment == RangedCommitment::Attempt {
            let live = weapon_shots.iter().filter(|owner| owner.0 == msg.actor).count();
            let readiness = ambition_combat::WeaponReadiness::of(&*refire, Some(&spec), live);
            if !readiness.ready() || !refire.try_fire(spec.refire_s).accepted() {
                // ⭐ THE REFUSAL IS A FACT (`Q33`): before, a refused press and
                // no press looked the same to everything downstream.
                refused.write(ambition_combat::RangedFireRefused {
                    actor: msg.actor,
                    readiness,
                });
                continue;
            }
        }
        // The shot is committed — arm the firing body's Shoot overlay pose (the
        // actor analogue of the player's post-fire pulse in `projectile::systems`).
        // The pick reads `shoot_anim_timer`; the pose shows for whatever body owns
        // a Shoot row, autonomous or possessed (§A9 follow-up).
        if let Ok(mut anim) = anim_facts.get_mut(msg.actor) {
            anim.shoot_anim_timer = SHOOT_ANIM_HOLD_SECS;
        }
        if let Some(cue) = discharge.fire_sfx.as_deref() {
            sfx.in_space(ambition_vfx::sfx_space(rooms.of(msg.actor))).write(SfxMessage::Play {
                id: ambition_sfx::SfxId::new(cue),
                emitter: request.projectile.body.kin.pos.into(),
            });
        }
        // ⭐ A SHOT THAT A MOVE FIRES NAMES THE USE THAT FIRED IT. The
        // commitment carries the instance from the move event. A read of the
        // playback of the owner here gets the move that plays now. That is the
        // defect this value prevents. Every other road leaves the value empty.
        // Empty is the correct answer for a gun or a bomb.
        let request = match commitment {
            RangedCommitment::CommittedMove { instance, .. } => request.fired_by_move(instance),
            RangedCommitment::Attempt => request,
        };
        projectiles.write(request);
        // Recoil: push the firing actor backward along the negative
        // fire direction.
        let kick = world_dir * -discharge.recoil;
        #[cfg(feature = "causal")]
        let before = kin.vel;
        // ⭐⭐ **RECOIL IS STAGED AT THE LAUNCH GATEWAY, NOT WRITTEN ONTO
        // `vel` — RULED 2026-09-12 AND THE AUTHORED MAGNITUDE IS UNCHANGED.**
        // This was `kin.vel += kick`, the ONE workspace violation of
        // `engine.velocity-writes-are-authority-only`, and it was filed as a
        // maintainer question because moving it "changes game feel". The ruling
        // is that it is not primarily a feel question: **who may interpret an
        // externally authored world-space impulse for a body whose movement
        // model owns its velocity semantics** is already answered by the motion
        // architecture — the movement model does.
        //
        // ⛔ **AND A DIRECT WRITE IS NOT MERELY IRREGULAR, IT IS INERT FOR A
        // WHOLE MOTION MODEL.** The kernel's own doc: a `vel` write *"is
        // authoritative for an axis-swept body and a LIE for a riding
        // surface-momentum one, whose `vel` is derived from `v_t` and
        // republished every step — which is why Sanic took knockback with every
        // number non-zero and never moved."* So this line did nothing at all for
        // a surface-momentum shooter, which is a DEFECT wearing a tuning
        // question's clothes. `hit_reaction` stages knockback here for the
        // identical stated reason, and ADR 0024 §8 names knockback and recoil in
        // one sentence.
        //
        // ⭐ `flinchless: true` IS THE METADATA DECISION, stated rather than
        // defaulted: `PendingLaunch::flinchless` means *"a push, not a hit: it
        // moves the body and leaves it in control, so it neither pins a prone
        // body nor starts a tumble."* A gun's kick is exactly that. Recoil that
        // tumbled its own shooter would be a new mechanic, not a relocation.
        //
        // ⛔⛤ **AND IT ADDS TO A WAITING LAUNCH RATHER THAN REPLACING IT**, which
        // `stage_launch` alone would do. A shooter struck on the frame it fires
        // has a knockback already at this gateway; overwriting it would delete
        // the hit, and `flinchless` must stay FALSE in that case because the hit
        // still hit. That pair is why this is not a one-line call.
        if let Some(mut body_flight) = body_flight {
            let waiting = body_flight.pending_launch_state();
            if waiting.is_empty() {
                body_flight.stage_launch(kick, true, Default::default());
            } else {
                body_flight.stage_launch(waiting.velocity + kick, waiting.flinchless, Default::default());
            }
        }


        // The authorship fact: this site NAMES itself as the writer, with the
        // velocity either side of its own write. An explanation of the tick now
        // says who moved the body instead of only that it moved.
        #[cfg(feature = "causal")]
        if let (Some(log), Ok(identity)) = (log.as_mut(), identities.get(msg.actor)) {
            if log.is_recording() {
                log.record(ambition_causal::velocity_authored(
                    tick.as_deref().map_or(0, |t| t.get()),
                    ambition_causal::SubjectKey::Sim(identity.id.clone()),
                    "ranged_recoil",
                    before.x,
                    kin.vel.x,
                ));
            }
        }
    }
}

// Melee is a moveset move for EVERY body — there is no actor-specific (or player-specific)
// melee driver. A body's melee capability (`ActionSet.melee`) is folded into a `"attack"`-verb
// move at spawn (`build_actor_moveset`); the brain's `melee_pressed` edge starts it via
// `combat::moveset::trigger_moveset_moves` and `advance_move_playback` spawns the active-window
// strike.

/// Helper: combat-tuning lookup. Lives on the test side to make
/// the helper available to the unit tests below without leaking
/// `FeelTuning` through the public API.
#[cfg(test)]
fn default_combat_tuning() -> ambition_combat::events::FeatureCombatTuning {
    FeelTuning::default().feature_combat_tuning()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod muzzle_tests {
    use super::muzzle_world_pos;
    use ambition_characters::brain::action_set::Muzzle;
    use ambition_platformer2d_core as ae;

    const HEIGHT: f32 = 48.0;
    const DOWN: ae::Vec2 = ae::Vec2::new(0.0, 1.0);
    /// Where the body holds its weapon, in the world.
    const HAND: ae::Vec2 = ae::Vec2::new(7.0, 16.0);

    fn at(muzzle: Muzzle, facing: f32) -> ae::Vec2 {
        muzzle_world_pos(
            muzzle,
            ae::Vec2::ZERO,
            facing,
            HEIGHT,
            ae::Vec2::new(1.0, 0.0),
            ae::AccelerationFrame::new(DOWN),
            HAND,
        )
    }

    /// An authored muzzle actually MOVES the spawn point.
    ///
    /// ⛔ THE FAILURE THIS EXISTS FOR IS SILENT. A `Muzzle::Offset` arm that
    /// fell through to the body origin would spawn every shot eight pixels above
    /// the midriff — exactly what the fighter did before the variant existed —
    /// and the only symptom is art that looks slightly wrong to somebody who
    /// never saw it right.
    #[test]
    fn an_authored_muzzle_is_not_the_body_origin() {
        let authored = at(Muzzle::Offset { x: 0.22, y: -0.34 }, 1.0);
        let default = at(Muzzle::BodyOrigin, 1.0);
        assert!(
            authored.distance(default) > 1.0,
            "an authored muzzle resolved to the body origin ({authored:?} vs \
             {default:?}), so the action stated where its cannon is and the \
             engine fired from the stomach anyway"
        );
        assert!(
            authored.y < default.y,
            "the cannon did not resolve ABOVE the default muzzle: {authored:?} \
             against {default:?} — up is negative"
        );
    }

    /// The offset is scaled by the BODY, not pasted in pixels.
    ///
    /// ⭐ THE REASON THE FIELD IS NORMALIZED. Two fighters sharing one action
    /// must put the muzzle at the same place on their own silhouettes; a pixel
    /// offset would put a small fighter's cannon outside its own body.
    #[test]
    fn the_offset_scales_with_the_body() {
        let muzzle = Muzzle::Offset { x: 0.22, y: -0.34 };
        let small = muzzle_world_pos(
            muzzle,
            ae::Vec2::ZERO,
            1.0,
            HEIGHT / 2.0,
            ae::Vec2::new(1.0, 0.0),
            ae::AccelerationFrame::new(DOWN),
            HAND,
        );
        let big = at(muzzle, 1.0);
        assert!(
            small.length() < big.length(),
            "halving the body height did not move the muzzle in ({small:?} vs \
             {big:?}), so the offset is being read as pixels"
        );
    }

    /// The barrel extends along the shot from its height above the hand.
    #[test]
    fn a_hand_muzzle_is_ahead_of_the_holding_hand_along_the_shot() {
        let up_left = ae::Vec2::new(-0.6, -0.8);
        let fired = muzzle_world_pos(
            Muzzle::Hand { ahead: 10.0, above: 8.0 },
            ae::Vec2::ZERO,
            -1.0,
            HEIGHT,
            up_left,
            ae::AccelerationFrame::new(DOWN),
            HAND,
        );
        assert_eq!(fired, HAND + up_left * 10.0 + ae::Vec2::new(0.0, -8.0));
        assert_eq!(at(Muzzle::Hand { ahead: 0.0, above: 0.0 }, 1.0), HAND);
        assert_ne!(at(Muzzle::BodyOrigin, 1.0), HAND);
    }

    /// Facing flips the muzzle to the side the fighter is looking.
    ///
    /// ⛔ A CANNON THAT STAYS ON ONE SIDE fires out of the back of the head when
    /// the fighter turns, and the shot is born behind its own barrel.
    #[test]
    fn the_muzzle_follows_the_facing() {
        let right = at(Muzzle::Offset { x: 0.22, y: -0.34 }, 1.0);
        let left = at(Muzzle::Offset { x: 0.22, y: -0.34 }, -1.0);
        assert!(
            right.x > 0.0 && left.x < 0.0,
            "the muzzle did not flip with facing: right={right:?} left={left:?}"
        );
        assert_eq!(
            right.y, left.y,
            "turning around moved the cannon vertically, so facing is being \
             applied to the wrong axis"
        );
    }
}
