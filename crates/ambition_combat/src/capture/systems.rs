//! ECS systems for capture acquisition, hold, pummels, throws, and release.
//!
//! Capture acquisition requires the body state needed by the full relationship so
//! a capture cannot be established that later lifecycle stages cannot process.
//! Shields do not block grabs. Decisions are made read-only and applied afterward
//! in deterministic order.

use bevy::math::bounding::IntersectsVolume as _;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use bevy::prelude::*;

use super::{CaptureAttemptRequested, CapturedBy, GrabsParried};
use crate::hitbox::StrikeVictim;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt as _;
use ambition_platformer2d_shared_tangle::sim_id::SimId;

/// What a body must BE to take part in a capture, at either end of it.
///
/// acquisition asks for what the whole LIFECYCLE needs, and this is that list. A capture is not
/// one moment. It is a hold, then pummels, then a throw or a release, and each beat reaches for
/// different body state. Stating the requirement once, and asking it at the one moment where
/// refusing is still free, is what makes an established capture mean "every beat of this
/// relationship can run".
///
/// ```text
/// BodyKinematics      the hold anchor; a throw's impact point
/// BodyGroundState     v1 eligibility (standing grabs), suspended by the hold
/// BodyHealth          a pummel's damage; a throw's damage and percent scaling
/// BodyCombat          the interruption rule at BOTH ends; a throw's hitstun
/// BodyFlightState     the throw's launch reaction
/// ```
///
///  it is deliberately not `CenteredAabb`. The coarse box is victim-side
/// geometry, already required by [`StrikeVictim`] where the overlap is asked; a
/// captor needs none. This type is the BODY ROLE the relationship operates on,
/// not everything either end happens to carry.
#[derive(bevy::ecs::query::QueryData)]
pub struct CaptureParticipant {
    pub kin: &'static ae::BodyKinematics,
    pub ground: &'static ambition_platformer2d_core::BodyGroundState,
    pub health: &'static ambition_characters::actor::BodyHealth,
    /// The world's hands are off this body. NOT redundant with `health`: a
    /// fighter waiting out its death beat has already had `health.reset()`
    /// called on it, so it reads ALIVE for the whole interlude.
    pub out_of_play: bevy::prelude::Has<crate::death_rules::OutOfPlay>,
    /// A backdrop body is out of reach (`ae::DepthPlane`).
    pub plane: Option<&'static ambition_platformer2d_core::DepthPlane>,
    pub combat: &'static ambition_characters::actor::BodyCombat,
    pub flight: &'static ae::BodyFlightState,
}

/// Everything a body needs to be ALLOWED to start a capture: the shared
/// [`CaptureParticipant`] role, plus the allegiance facts only the captor's side
/// of the hostility question reads.
#[derive(bevy::ecs::query::QueryData)]
pub struct CaptorView {
    body: CaptureParticipant,
    aggression: Option<&'static crate::components::ActorAggression>,
    faction: &'static ambition_characters::actor::ActorFaction,
    team: Option<&'static crate::targeting::MatchTeam>,
    driver: Option<&'static ambition_characters::control::DrivingParticipant>,
    frame: Option<&'static ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
}

fn clear_tip(
    collision: &ambition_platformer2d_world::collision::CollisionWorld,
    room: Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    entity: Entity,
    origin: ae::Vec2,
    tip: ae::Vec2,
) -> ae::Vec2 {
    let delta = tip - origin;
    let Some(direction) = delta.try_normalize() else { return tip };
    collision.room(room)
        .and_then(|room| room.solids_for(entity))
        .and_then(|world| ae::cast::raycast_solids(&*world, origin, direction, delta.length(), false))
        .map_or(tip, |(point, _)| point)
}

impl CaptureAttemptRequested {
    pub(crate) fn from_params(
        captor: Entity,
        move_instance: Option<u32>,
        params: ambition_entity_catalog::smash_capture::CaptureAttemptParams,
    ) -> Self {
        Self {
            captor,
            move_instance,
            tether: params.tether,
            offset: params.offset.into(),
            half_extents: params.half_extents.into(),
            hold_offset: params.hold_offset.into(),
            target: None,
            replaces_reaction: false,
        }
    }
}

/// The cast and the active grab use the same view of eligible bodies.
/// Only the active grab can reserve a body.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CaptureTargets<'w, 's> {
    collision: ambition_platformer2d_world::collision::CollisionWorld<'w, 's>,
    captors: Query<'w, 's, CaptorView, Without<ambition_characters::control::ControlHolds>>,
    victims: Query<'w, 's, StrikeVictim, Without<ambition_characters::control::ControlHolds>>,
    captives: Query<'w, 's, (Entity, &'static CapturedBy)>,
    participants: Query<'w, 's, CaptureParticipant>,
    identities: Query<'w, 's, &'static SimId>,
    tuning: crate::rules::CombatTuningOf<'w, 's>,
}

impl CaptureTargets<'_, '_> {
    fn select(
        &self,
        attempt: &CaptureAttemptRequested,
        occupancy: &super::CaptureOccupancy,
        struck_by_captor_alone: impl Fn(Entity, Entity) -> bool,
    ) -> Option<Entity> {
        let captor = self.captors.get(attempt.captor).ok()?;
        // The captor's live room: its rules, and the only room it can reach
        // into (OW1). Two live rooms share one local frame, so a body at the
        // same place in another room is not in reach.
        let captor_room = self.tuning.room_of(attempt.captor);
        let rules = self.tuning.in_room(captor_room).unwrap_or_default();
        let (friendly_fire, height_limit) = (rules.damage_policy(), rules.grab_height_limit);
        if crate::util::body_is_untouchable(Some(captor.body.health), captor.body.out_of_play, captor.body.plane) {
            return None;
        }
        if !captor.body.ground.on_ground || captor.body.combat.is_knocked() {
            return None;
        }
        // A captor already in a capture, at either end, is not a captor twice.
        if !occupancy.is_free(attempt.captor) {
            return None;
        }

        let body_frame = captor
            .frame
            .map(|f| f.basis())
            .unwrap_or(ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR));
        let placed = crate::moveset::place_body_local_volume(
            &ambition_entity_catalog::VolumeShape::Rect {
                offset: (attempt.offset.x, attempt.offset.y),
                half_extents: (attempt.half_extents.x, attempt.half_extents.y),
            },
            captor.body.kin.facing,
            &body_frame,
        );
        let reach_centre = captor.body.kin.pos + placed.world_offset;
        let reach = ae::CenteredAabb::new(reach_centre, placed.half_extent).aabb();

        let room = captor_room.map(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance);
        // Gather, then rank.  never "take the first overlap": see the doc.
        let mut candidates: Vec<(f32, &SimId, Entity)> = Vec::new();
        for victim in &self.victims {
            if victim.entity == attempt.captor || self.tuning.room_of(victim.entity) != captor_room {
                continue;
            }
            if attempt.target.is_some_and(|target| target != victim.entity) {
                continue;
            }
            if victim.is_corpse() || victim.is_intangible() {
                continue;
            }
            // ⭐ AN EVADE BEATS A GRAB, AS IT BEATS A STRIKE: a dodge's
            // i-frames, a getup's invulnerability and a ledge's intangibility
            // are the one term the damage rule takes (`evading`). A shield is
            // not part of it (grab beats shield, below). A body lying in a
            // knockdown is not caught either: it is below the reach of a
            // standing grab. Its getup's open tail is caught, and the hold
            // ends the recovery (ACT3).
            if victim.posture.is_some_and(|facts| facts.evading() || facts.knocked_down) {
                continue;
            }
            //  the same role the captor had to satisfy. A body with no health,
            // no combat state or no surface can be reached by a grab volume and
            // still cannot be pummelled, thrown or released — so it is not a
            // victim, it is a bystander.
            let Ok(victim_body) = self.participants.get(victim.entity) else {
                continue;
            };
            if !victim_body.ground.on_ground {
                continue;
            }
            // Too tall to hold (`grab_height_limit`).
            if height_limit > 0.0
                && victim_body.kin.canonical_size.y > captor.body.kin.canonical_size.y * height_limit
            {
                continue;
            }
            if victim_body.combat.is_knocked() && (!attempt.replaces_reaction || !struck_by_captor_alone(victim.entity, attempt.captor)) {
                continue;
            }
            // A body holding somebody is not caught either: its captive would
            // be left with a captor no pose or throw owner can act for.
            if !occupancy.is_free(victim.entity) {
                continue;
            }
            if !crate::targeting::damage_lands_between(
                self.tuning.relations(),
                crate::targeting::Combatant {
                    faction: *captor.faction,
                    driver: captor.driver,
                    team: captor.team,
                },
                crate::targeting::Combatant {
                    faction: *victim.faction,
                    driver: victim.driver,
                    team: victim.team,
                },
                friendly_fire,
                captor.aggression.and_then(|actor| actor.grudge),
                victim.entity,
            ) {
                continue;
            }
            // The published silhouette when there is one, the coarse box when
            // there is not — the same fallback every body-overlap road uses.
            let body = victim.aabb.aabb();
            if attempt.target.is_none() && !reach.intersects(&body) {
                continue;
            }
            // A line cannot pull a captive through a solid wall.
            if attempt.tether {
                let origin = captor.body.kin.pos;
                let tip = body.center();
                if clear_tip(&self.collision, room.as_ref(), attempt.captor, origin, tip) != tip {
                    continue;
                }
            }
            //  a body with no `SimId` cannot participate in the deterministic
            // tie-break, so it cannot be captured. That is a fixture shape, not
            // a live one: every constructed body has an identity.
            let Ok(id) = self.identities.get(victim.entity) else {
                continue;
            };
            candidates.push((
                body.center().distance_squared(reach_centre),
                id,
                victim.entity,
            ));
        }
        candidates.sort_by(|a, b| {
            a.0.partial_cmp(&b.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(b.1))
        });
        candidates.first().map(|row| row.2)
    }
}

/// Acquire a captive for each live grab attempt that reaches an eligible body.
///
/// Captor and victim must both be grounded, alive, uncaptured
/// [`CaptureParticipant`] bodies with free controls, and the ordinary
/// `damage_lands_between` relation must permit the interaction. Overlapping
/// candidates are ordered by distance to the grab volume, then stable [`SimId`],
/// so arbitration is deterministic rather than query-order dependent.
pub fn acquire_captures(
    targets: CaptureTargets,
    mut commands: Commands,
    mut attempts: ReplayMessageReader<CaptureAttemptRequested>,
    mut parried: MessageWriter<GrabsParried>,
    mut playbacks: Query<&mut crate::moveset::MovePlayback>,
    // This tick's accepted hits. A hit-grab's grant replaces its victim's
    // reaction, so a knocked victim is waived only when the captor's own hit
    // on it was accepted this tick and nobody else's was. A contact the
    // receiver did not accept (an invulnerable or ignored overlap) leaves the
    // victim's earlier reaction, which is not the grab's to clear.
    mut accepted_hits: ReplayMessageReader<crate::hitbox::ResolvedBodyHit>,
) {
    let mut struck_by: Vec<(Entity, Option<Entity>)> =
        accepted_hits.read().map(|hit| (hit.victim, hit.attacker)).collect();
    struck_by.sort_unstable();
    struck_by.dedup();
    let struck_by_captor_alone = |victim: Entity, captor: Entity| {
        let mut on_victim = struck_by.iter().filter(|&&(struck, _)| struck == victim);
        on_victim.clone().any(|&(_, attacker)| attacker == Some(captor))
            && on_victim.all(|&(_, attacker)| attacker == Some(captor))
    };
    //  the WHOLE resolved row, not just the friendly-fire flag: a hold's
    // deadline is a declared rule too, and it is decided at acquisition.
    // ⛔⛔ RESOLVED FIRST, GRANTED SECOND, because `Commands` are DEFERRED and
    // the `captives` query below cannot see what this pass is about to insert.
    //
    // ⭐ THE INVARIANT THIS FUNCTION CLAIMS — "one captor, one captive" — held
    // for every tick except the one it mattered on. Two grabs that connect on
    // the SAME tick are two messages in one pass: neither body is in `captives`
    // yet when the other's attempt is judged, so BOTH succeeded and each fighter
    // became captor AND captive of the other.
    //
    // ⛔ and it DEADLOCKED, which is why it cost a third of a match rather than
    // looking odd: the brain's capture policy answers `captured` FIRST and
    // returns, so a body that is both can only ever struggle. Neither side could
    // pummel, neither could throw, both were control-held, and the lock ended
    // only when the hold clock ran out. Measured 2026-08-23 in the full app,
    // `npc_pirate_admiral` rung 9 mirror: 40 captures, 2028 capture-ticks (28% of
    // the match), ZERO pummels and ZERO throws.
    //
    // ⚠ a MIRROR match makes it CERTAIN rather than rare: two identical brains
    // reach for a grab on the same tick, every time.
    // PHASE ONE: who would each attempt catch? Resolved against the state as
    // this pass found it, so the answer does not depend on message order.
    // The structural law, shared with every other ingress: committed holds
    // at both ends, then each edge this pass admits.
    let mut occupancy = super::CaptureOccupancy::committed(&targets.captives);
    let mut resolved: Vec<(CaptureAttemptRequested, Entity)> = Vec::new();
    for attempt in attempts.read() {
        if let Some(victim) = targets.select(attempt, &occupancy, struck_by_captor_alone) {
            resolved.push((*attempt, victim));
        }
    }

    // PHASE TWO: the accepted captures are a matching. An edge is admitted
    // only when neither endpoint takes part in a capture yet
    // (`CaptureOccupancy`), so `A↔B`, `A→B→C`, `A→C←B` and a three-cycle are
    // all instances of one rule. The order is the declared priority, not the
    // mailbox, so the outcome does not depend on message order and is stable
    // across a rollback.
    super::sort_by_capture_priority(&mut resolved, |(attempt, victim)| (attempt.captor, *victim), &targets.identities);

    // ⭐ A MUTUAL GRAB IS A PARRY, NOT A CONTEST (S0.2). Two bodies that grab
    // each other on one tick are a tie, and the rule for it is the one a clank
    // has: neither grab holds, both end, and both bodies rebound. A winner by
    // `SimId` treated two mirrored bodies differently on a symmetric stage, and
    // Q49 calls that a defect. The cost is known and accepted: a mirror match is
    // a fixed point, so two identical brains that grab on one tick parry every
    // time.
    //
    // ⚠ BEFORE THE MATCHING, so a parried body is spent for the tick: a third
    // body's grab on the same tick does not take a body in the middle of a
    // parry.
    for (attempt, victim) in &resolved {
        let (a, b) = (attempt.captor, *victim);
        if a >= b || !occupancy.is_free(a) || !occupancy.is_free(b) {
            continue;
        }
        if !resolved.iter().any(|(other, back)| other.captor == b && *back == a) {
            continue;
        }
        occupancy.occupy(a);
        occupancy.occupy(b);
        for body in [a, b] {
            if let Ok(mut playback) = playbacks.get_mut(body) {
                crate::moveset::cancel_move_playback(
                    &mut commands,
                    body,
                    &mut playback,
                    crate::moveset::MoveEnd::Interrupted,
                );
            }
        }
        let owners = match (targets.identities.get(a).ok(), targets.identities.get(b).ok()) {
            (Some(ia), Some(ib)) if ib < ia => (b, a),
            _ => (a, b),
        };
        parried.write(GrabsParried { owners });
    }
    for (attempt, victim) in &resolved {
        let (attempt, victim) = (*attempt, *victim);
        if !occupancy.admit(attempt.captor, victim) {
            continue;
        }

        //  the RULESET's half of the hold. Its deadline is decided HERE, once,
        // from the captive's damage at the moment it was caught. That is the
        // genre's rule — a hold does not grow because its captor pummelled.
        let rules = targets.tuning.of(attempt.captor).unwrap_or_default();
        let hold_seconds = rules.grab_hold_seconds(
            targets.participants
                .get(victim)
                .map(|body| body.health.damage_taken())
                .unwrap_or(0),
        );
        begin_capture(
            &mut commands,
            attempt.captor,
            victim,
            attempt.hold_offset,
            // A fighter's grab authors its hold from its position.
            None,
            hold_seconds,
            // Its first pose is posed later in this chain, with no hit
            // resolution between: the move ends only if that pose is
            // admitted (AC3).
            CaptiveMoveEnd::AtFirstPose,
            // The hold replaces the hit's reaction, for the granted pair only,
            // once its first pose is admitted, so no other proposal's victim,
            // and no hold its pose refuses, loses its launch or stun (AC3).
            attempt.replaces_reaction,
        );
        if attempt.tether {
            let captor = targets.captors.get(attempt.captor).expect("admitted captor");
            let body = targets.participants.get(victim).expect("admitted captive");
            let basis = captor.frame.map(|f| f.basis())
                .unwrap_or(ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR));
            let mut from = basis.to_local(body.kin.pos - captor.body.kin.pos);
            from.x *= captor.body.kin.facing;
            let grip = ae::Vec2::new(attempt.offset.x - attempt.half_extents.x, attempt.offset.y);
            commands.entity(victim).entry::<ambition_characters::smash_hold_state::SmashHoldState>()
                .and_modify(move |mut hold| {
                    hold.reel_delta = from - attempt.hold_offset;
                    hold.reel_grip = grip;
                });
        }
        // ⭐ A GRAB THAT CATCHES IS A USE THAT CONNECTED, marked on the same
        // flag the hitbox road and the throw mark theirs. Nothing else sets
        // it for a grab: the capture box is a sustain effect, not a strike
        // volume, so no `LandedBodyHit` is ever written for it. Measured
        // before this (polygons, rung 5, 60 s): every collar that caught and
        // went on to pummel and throw still read as a WHIFF to the match
        // report, to the brain's own `landed` and to every on-hit cancel.
        if let (Ok(mut pb), Some(instance)) =
            (playbacks.get_mut(attempt.captor), attempt.move_instance)
        {
            if pb.instance == instance {
                pb.landed_hit = true;
            }
        }
    }
}

/// A capture granted this tick whose consequences wait for its first admitted
/// pose ([`finalize_new_capture_pose`], later in the same tick). A hold that
/// pose refuses is released and never caught the body, so it neither restores
/// the captive's air recovery nor replaces a hit's reaction (AC3).
///
/// It does not cross a tick: finalize removes every one, admitted or not, and
/// a release removes it with the relation.
#[derive(Component, Clone, Copy, Debug)]
pub struct CaughtThisTick {
    /// A hit-grab: the hold replaces the reaction of the hit that caught.
    pub replaces_reaction: bool,
    /// The captive's own move ends with the admitted pose
    /// ([`CaptiveMoveEnd::AtFirstPose`]), so a hold its pose refuses has
    /// not interrupted it.
    pub ends_move: bool,
}

/// When a grant ends the captive's own move.
pub enum CaptiveMoveEnd<'w> {
    /// At the grant. For a grant whose first pose is not posed in the same
    /// chain: a module's seize runs in `WorldPrep`, before this tick's hits
    /// resolve, and a move left playing until `Settle` could still strike.
    AtGrant(Option<Mut<'w, crate::moveset::MovePlayback>>),
    /// With the hold's first admitted pose ([`finalize_new_capture_pose`]).
    /// A fighter's grab: acquisition and that pose are one chain in `Settle`,
    /// with no hit resolution between them.
    AtFirstPose,
}

/// What a catch does to its captive once the hold is admitted.
///
/// ⭐ THE CAPTIVE'S AIR RECOVERY IS RESTORED BY THE CATCH. Being grabbed
/// re-seats a body: the hold suspends its gravity and pins it to the captor,
/// and what it is released into is a fresh airtime. The genre gives the double
/// jump and the air dodge back for that, and the CAUSE is the capture: not the
/// throw, and not "a throw is a hit so the hit rule covers it". A captive that
/// escapes a hold instead of being thrown was grabbed just the same and gets
/// the same recovery. The body step spends no movement verb or budget while it
/// is held (REL6), so a buffered dodge cannot spend it before the release.
///
/// A granted hit-grab's hold also replaces the hit's reaction, as a burial
/// does ([`hold_replaces_reaction`]). Its velocity is the hold's already: the
/// admitted pose wrote its captor's.
fn settle_admitted_catch(replaces_reaction: bool) -> impl FnOnce(EntityWorldMut) {
    move |mut body: EntityWorldMut| {
        let air_jumps = body
            .get::<ae::BodyAbilities>()
            .zip(body.get::<ae::MotionModel>())
            .map(|(abilities, model)| abilities.abilities.air_jump_count(model.air_jumps()));
        if let Some(air_jumps) = air_jumps {
            if let Some(mut jump) = body.get_mut::<ae::BodyJumpState>() {
                jump.air_jumps_available = air_jumps;
            }
            if let Some(mut dodge) = body.get_mut::<ae::BodyDodgeState>() {
                dodge.air_dodge_spent = false;
            }
        }
        if !replaces_reaction {
            return;
        }
        if let Ok((mut flight, mut combat)) =
            body.get_components_mut::<(&mut ae::BodyFlightState, &mut ambition_characters::actor::BodyCombat)>()
        {
            hold_replaces_reaction(&mut flight, &mut combat);
        }
        // A body whose hits react a tick late (the home body's staged FIFO)
        // has not reacted yet: its captor's hits are marked, and the drain
        // replaces their reaction when it lands.
        let Some(captor) = body.get::<CapturedBy>().map(|held| held.captor) else {
            return;
        };
        let victim = body.id();
        body.world_scope(|world| {
            if let Some(mut pending) = world.get_resource_mut::<crate::events::PendingPlayerHitEvents>() {
                pending.replace_reactions(captor, victim);
            }
        });
    }
}

/// A hit-grab's hold replaces the reaction of the hit that caught the body:
/// the staged launch is dropped and the hitstun and recoil end. The damage,
/// hitlag and any status the hit installed stand. One rule for the body that
/// reacted this tick and the body whose reaction drains on the next.
pub fn hold_replaces_reaction(flight: &mut ae::BodyFlightState, combat: &mut ambition_characters::actor::BodyCombat) {
    flight.take_launch();
    combat.hitstun_timer = 0.0;
    combat.recoil_lock_timer = 0.0;
}

/// The rebound of a parried grab: both bodies are pushed apart and locked, as
/// two attacks that clank are ([`crate::clank::recoil_apart`]). Runs after
/// [`acquire_captures`] in the same tick, so the parry and its rebound are one
/// step and no rewind can fall between them.
pub fn rebound_from_parried_grabs(
    mut parried: ReplayMessageReader<GrabsParried>,
    tuning: crate::rules::CombatTuningOf,
    feel: Option<Res<crate::feel::FeelTuning>>,
    mut bodies: Query<(&mut ae::BodyKinematics, &mut ambition_characters::actor::BodyCombat)>,
) {
    let lock = feel.as_deref().copied().unwrap_or_default().knockback_recoil_lock_time;
    crate::clank::recoil_apart(
        parried.read().map(|parry| parry.owners),
        |body| tuning.of(body).unwrap_or_default().clank_rebound_speed,
        lock,
        &mut bodies,
    );
}

/// Grant a capture: `captor` holds `victim` at `hold_offset_local` (from its
/// position, or from the attachment `hold_point` of its body rig) for at
/// most `hold_seconds` (or until the victim mashes free). The one grant, for a
/// fighter's grab ([`acquire_captures`]) and a module's seize
/// (`crate::extension`, `ambition.combat.body_hold`).
#[allow(clippy::too_many_arguments)]
pub fn begin_capture(
    commands: &mut Commands,
    captor: Entity,
    victim: Entity,
    hold_offset_local: ae::Vec2,
    hold_point: Option<crate::capture::HoldPoint>,
    hold_seconds: f32,
    move_end: CaptiveMoveEnd,
    replaces_reaction: bool,
) {
    //  THE CAPTIVE'S MOVE ENDS, AND ITS VOLUMES WITH IT, here or at the
    // first admitted pose (`move_end`).
    //
    //  through the ONE teardown path (`cancel_move_playback`), which is why
    // that was extracted from its four hand-copies first rather than becoming
    // a fifth here.
    let ends_move = matches!(move_end, CaptiveMoveEnd::AtFirstPose);
    if let CaptiveMoveEnd::AtGrant(Some(mut playback)) = move_end {
        crate::moveset::cancel_move_playback(commands, victim, &mut playback, crate::moveset::MoveEnd::Interrupted);
    }
    // The captive's control projection. `CapturedBy` stays the authority;
    // this is only what it means for input, and it is CLAIMED rather than
    // inserted: a KO card or a round break can legitimately hold this same
    // body while the grab lasts, and a release that removed the marker
    // outright would take their hold off with its own.
    //
    //  it is a PROJECTION, and that is the shape escape needs later: a
    // mash-to-escape read samples the captive's raw participant input into a
    // restricted capture channel, and would be impossible if capture meant
    // "this body's input ceases to exist".
    ambition_characters::control::claim_control_hold(
        commands,
        victim,
        ambition_characters::control::ControlHold::Relationship,
    );
    // And the captive's displacement is the hold's (REL6): the body step
    // spends no movement verb or budget while it is held. Buffers are kept
    // and expire on their own clock.
    ae::claim_pose_hold(commands, victim, ae::PoseHold::Capture);
    // The catch's air recovery and any reaction it replaces wait for the
    // hold's first admitted pose ([`CaughtThisTick`]).
    commands.entity(victim).insert(CaughtThisTick { replaces_reaction, ends_move });
    commands.entity(victim).insert(CapturedBy {
        captor,
        hold_offset_local,
        hold_point,
    });
    //  the RULESET's half of the hold, inserted beside the relation.
    // Pummel count, hold age and escape progress are platform-fighter
    // policy; `CapturedBy` is the relation and answers none of them.
    commands
        .entity(victim)
        .insert(ambition_characters::smash_hold_state::SmashHoldState::lasting(hold_seconds));
}

/// What a brain is told about this body's place in a capture.
///
///  a struct rather than the `(bool, bool, u8)` it replaces, and the tuple's
/// own comment is the argument: *"inserting it mid-list silently shifted two
/// positional arguments into the wrong slots and the compiler reported it as a
/// type error three parameters away"*. Giving a brain the hold's AGE would have
/// been that edit a second time.
///
///  it also deletes the two byte-identical inline resolutions that stood at
/// the snapshot's two call sites.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CaptureFacts {
    /// This body is held by somebody.
    pub captured: bool,
    /// How long it has been held, in scaled seconds. `0.0` when free.
    pub captured_for: f32,
    /// The body in this actor's hold.
    pub captive: Option<Entity>,
    /// Pummels on this hold. Zero when the actor holds nobody.
    pub pummels_landed: u8,
}

impl CaptureFacts {
    /// Read both ends of the relationship out of the one table that records it.
    ///
    ///  the RELATION answers who, and the RULESET's state answers how long
    /// and how many. `SmashHoldState` is `Option` because a hold this ruleset
    /// has no opinion about is a real thing — a game that constrains bodies
    /// without pummelling them has the relation and not the policy — and
    /// `unwrap_or_default` reads that as "no pummels, no age", which is true.
    pub fn resolve(
        body: Entity,
        captives: &Query<(
            Entity,
            &CapturedBy,
            Option<&ambition_characters::smash_hold_state::SmashHoldState>,
        )>,
    ) -> Self {
        let held = captives.iter().find(|(entity, _, _)| *entity == body);
        let holding = captives.iter().find(|(_, held, _)| held.captor == body);
        Self {
            captured: held.is_some(),
            captured_for: held
                .and_then(|(_, _, state)| state)
                .map(|state| state.held_for)
                .unwrap_or(0.0),
            captive: holding.map(|(entity, _, _)| entity),
            pummels_landed: holding
                .and_then(|(_, _, state)| state)
                .map(|state| state.pummels_landed)
                .unwrap_or(0),
        }
    }
}

/// The captive's restricted channel: a mash reaches the hold, and nothing
/// else does.
///
///  placed where the frame is still LIVE, and that placement IS the
/// design. A captive carries `ControlHolds`, and blanking is what makes
/// that marker mean something — so a reader placed after the blanking samples
/// zeros and would conclude that captives never struggle. This runs immediately
/// before each blanking, which is why it is scheduled TWICE: human input is
/// blanked in `PlayerInputSet::ControlGate`, and an actor brain writes its frame
/// a whole phase later in `WorldPrep`, so there is no single position where both
/// are observable. The blanking pair has exactly this shape for exactly this
/// reason, and neither placement double-counts the other: whichever writer is
/// live for a body, the other position sees the zeros the first blanking left.
///
///  it reads the frame and writes nothing back to it. The captive still
/// cannot walk, jump or attack — the press is credited to an escape and then
/// blanked exactly as before. That is what a restricted context means here: the
/// input exists, and there is precisely one thing it can do.
///
///  one credit per tick, not one per button. Otherwise a chord of six
/// buttons would be six presses, and escape would reward a control-scheme trick
/// rather than a mash.
pub fn sample_capture_escape(
    mut captives: Query<
        (
            Entity,
            &mut ambition_characters::smash_hold_state::SmashHoldState,
            &ambition_characters::control::ActorControl,
        ),
        //  without this filter every body that has ever been captured keeps accumulating
        // escape progress from ordinary play, forever — a write to ROLLBACK STATE every tick,
        // churning the checksum for a hold that ended.
        bevy::prelude::With<CapturedBy>,
    >,
    // The rules of each captive's own live room.
    tuning: crate::rules::CombatTuningOf,
) {
    for (captive, mut held, control) in &mut captives {
        let rules = tuning.of(captive).unwrap_or_default();
        let frame = &control.0;
        // Any action press. Asking for one specific button would be a
        // control-scheme decision this has no reason to make, and a captive
        // mashing the "wrong" one would look like a broken mechanic.
        let pressed = frame.melee_pressed
            || frame.jump_pressed
            || frame.burst_pressed
            || frame.special_pressed
            || frame.grab_pressed
            || frame.projectile_pressed;
        if pressed {
            held.mash_credit += rules.grab_mash_seconds;
        }
    }
}

/// The captor centred its stick, so a DIRECTION now means "throw".
///
/// ⛔⛔ THIS IS RULESET STATE AND IT LIVES IN A RULESET SYSTEM. It was first
/// written inside `restrict_captor_control` — the generic restricted-control
/// projection — mutating the generic `CapturedBy` relation to implement a
/// platform-fighter input gesture. "Centre the stick before a direction-alone
/// throw" is not a fact about who holds whom or what release restores, and a
/// game that constrains bodies without a throw vocabulary should not pay to
/// rewind it.
///
/// ⭐ THE QUERY IS THE BOUNDARY. Asking for `SmashHoldState` is what scopes this
/// to holds this ruleset has an opinion about; a capture without one is simply
/// not seen here, exactly as `tick_capture_holds` reads it.
pub fn arm_smash_throw_edge(
    captors: Query<(Entity, &ambition_characters::control::ActorControl)>,
    mut holds: Query<(
        &CapturedBy,
        &mut ambition_characters::smash_hold_state::SmashHoldState,
    )>,
) {
    if holds.is_empty() {
        return;
    }
    let centred: std::collections::BTreeSet<Entity> = captors
        .iter()
        .filter(|(_, control)| control.0.attack_axis == ae::LocalAxes::ZERO)
        .map(|(entity, _)| entity)
        .collect();
    for (held, mut state) in &mut holds {
        // ⛔ LATCHED, never cleared here. The edge is spent by the throw that
        // consumes it and by the hold ending; un-arming on a re-press would
        // make a captor who flicks the stick twice unable to throw at all.
        if !state.throw_armed && centred.contains(&held.captor) {
            state.throw_armed = true;
        }
    }
}

/// A hold ages, and ends when its clock runs out or its captive gets out.
///
/// The third and fourth ways a capture can end, beside the throw and the
/// interruption — and like both of those, through the ONE
/// [`release_capture`], so gravity, the relationship and the control claim come
/// back together however the hold ended.
///
///  scaled seconds, so a hold does not age during hitstop. A pummel's own
/// freeze frames would otherwise buy the captor time it did not earn.
/// The set [`tick_capture_holds`] runs in — **published so a consumer can order
/// against a PHASE instead of against this function's identity.**
///
/// ⭐⭐ IT EXISTS BECAUSE A CONSUMER WAS NAMING THE SYSTEM.
/// `ambition_platformer2d_actor` listed this function by name inside its
/// `BeforeIntegrate` chain, which is one crate asserting the position of another
/// crate's private system — the private cross-domain ordering authority the
/// architecture program refuses. It did so because there was nothing else to name.
///
/// ⛔ THE MEMBERSHIP IS THE INSTALLER'S TO DECLARE. This crate publishes the
/// vocabulary; whoever composes the schedule decides which phase it sits in and
/// what shares it. That split is why this is a bare marker with no
/// `configure_sets` beside it, matching [`BodyHurtboxesResolved`].
///
/// ⚠ IT COVERS THIS SYSTEM ALONE, NOT THE CHAIN IT SITS IN. The installer chains
/// capture holds with mount steering, moving platforms and the contact snapshot
/// because *"these operations have real same-tick dependencies"* — that chain is
/// the installer's contract and stays the installer's. Widening this marker to
/// cover the neighbours would silently promote every consumer's edge to mean more
/// than it did.
///
/// ⚠ ONE MEMBER TODAY, so `.after(CaptureHoldsTicked)` is exactly
/// `.after(tick_capture_holds)` — the point rather than a caveat: the consumer
/// keeps the guarantee it had, in vocabulary this crate can widen later without
/// rewriting a single consumer.
#[derive(bevy::prelude::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CaptureHoldsTicked;

pub fn tick_capture_holds(
    mut commands: Commands,
    time: Res<ambition_time::WorldTime>,
    mut captives: Query<(
        Entity,
        &CapturedBy,
        //  the clock and the escape are the RULESET's, so this system asks
        // for them explicitly. A hold with no `SmashHoldState` is one this
        // ruleset does not time out or let anybody mash out of — which is the
        // correct behaviour for a game that constrains bodies under different
        // rules, and is why the query REQUIRES it rather than treating absence
        // as zero and releasing everybody on the first tick.
        &mut ambition_characters::smash_hold_state::SmashHoldState,
        Option<&mut ambition_platformer2d_core::BodyGroundState>,
        Option<&mut ambition_characters::control::ControlHolds>,
        Option<&ae::BodyKinematics>,
    )>,
    mut animation: Query<&mut ambition_characters::actor::BodyAnimFacts>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut sfx: ambition_sfx::BodySfxWriter,
    mut captors: Query<(
        Option<&mut ambition_characters::control::ActorControl>,
        Option<&mut ae::BodyActionBuffer>,
        Option<&mut crate::moveset::MovePlayback>,
    )>,
) {
    let dt = time.sim_dt();
    for (victim, held, mut state, ground, holds, body) in &mut captives {
        state.held_for += dt * freeze.scale_of(victim);
        if !state.escaped() {
            continue;
        }
        // The press belongs to the hold. Combat reads it later this tick,
        // when the same press would start a free attack.
        if let Ok((control, buffer, playback)) = captors.get_mut(held.captor) {
            if let Some(mut control) = control {
                control.0.melee_pressed = false;
            }
            if let Some(mut buffer) = buffer {
                buffer.attack = 0.0;
            }
            if let Some(mut playback) = playback {
                use ambition_entity_catalog::smash_capture::{CAPTURE_PUMMEL, CAPTURE_THROW};
                // Stop the throw or pummel before its contact cue. Keep
                // recovery on the initial grab and on independent moves.
                if playback.spec.events.iter().any(|event| matches!(
                    &event.kind, ambition_entity_catalog::MoveEventKind::Effect(effect)
                        if matches!(effect.key.as_str(), CAPTURE_PUMMEL | CAPTURE_THROW)
                )) {
                    crate::moveset::cancel_move_playback(
                        &mut commands, held.captor, &mut playback, crate::moveset::MoveEnd::Interrupted,
                    );
                }
            }
        }
        // A throw or an interrupted hold also clears the relation. Only
        // the escape clock can give the captive the breakaway sound.
        if let Some(body) = body {
            sfx.in_space(ambition_vfx::sfx_space(rooms.of(victim))).write_for(
                victim,
                ambition_sfx::SfxMessage::Play {
                    id: ambition_sfx::SfxId::from_static("fighter.grab.escape"),
                    emitter: body.pos.into(),
                },
            );
        }
        use ambition_characters::actor::body::CaptureReaction;
        for (body, beat) in [(victim, CaptureReaction::Escape), (held.captor, CaptureReaction::Release)] {
            if let Ok(mut facts) = animation.get_mut(body) {
                facts.capture_reaction = Some((beat, 0.0));
            }
        }
        release_capture(
            &mut commands,
            victim,
            ground.map(|ground| ground.into_inner()),
            holds.map(|holds| holds.into_inner()),
        );
    }
}

/// A captive is DRAWN as held.
///
///  a mirror, not a latch, and that is the whole implementation note. It
/// writes `held` for EVERY body with animation facts, from that body's own
/// `CapturedBy` — so a released body is drawn free on the next frame without
/// anybody remembering to clear it. Writing `true` on captives alone would leave
/// the last-held body stuck in the pose forever, which is the shape
/// `release_interrupted_captures` would then have had to know about.
///
///  and it is why the anim layer does not query `CapturedBy` itself. The
/// relation belongs to combat and the pose to presentation; a render system
/// reaching across for a gameplay component is how the two stop agreeing about
/// when a hold ended. The sim publishes the fact here, and every picker — the
/// controlled road and the actor road alike — reads the same one.
pub fn mirror_capture_into_anim_facts(
    targets: CaptureTargets,
    positions: Query<&ae::BodyKinematics>,
    holds: Query<(
        &CapturedBy,
        Option<&ambition_characters::smash_hold_state::SmashHoldState>,
        Option<&ae::BodyKinematics>,
    )>,
    mut bodies: Query<(
        Entity,
        &mut ambition_characters::actor::BodyAnimFacts,
        Option<&CapturedBy>,
        Option<&ae::BodyKinematics>,
        Option<&crate::moveset::MovePlayback>,
        Option<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
) {
    let captors: Vec<_> = holds.iter().collect();
    let occupancy = std::cell::OnceCell::new();
    for (entity, mut anim, held, kin, playback, frame, room) in &mut bodies {
        let capture = captors.iter().copied().find(|(hold, ..)| hold.captor == entity);
        let tether = kin.and_then(|kin| {
            use ambition_characters::actor::body::{GrabLine, GrabLinePhase};
            let basis = frame.map(|f| f.basis()).unwrap_or(ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR));
            let at = |p: ae::Vec2, facing: f32| kin.pos + basis.to_world(ae::Vec2::new(p.x * facing, p.y));
            if let Some((_, state, captive)) = capture {
                let state = state?;
                return (state.reel_delta != ae::Vec2::ZERO && state.held_for < crate::moveset::REEL_SECONDS)
                    .then_some(GrabLine {
                        grip: at(state.reel_grip, kin.facing),
                        tip: captive?.pos,
                        phase: GrabLinePhase::Reel(state.held_for / crate::moveset::REEL_SECONDS),
                    });
            }
            let pb = playback?;
            let (line, attempt) = pb.tether_line(entity)?;
            let socket = at(line.grip, pb.facing);
            let tip = at(line.tip, pb.facing);
            let mut end = clear_tip(&targets.collision, room, entity, kin.pos, tip);
            if matches!(line.phase, GrabLinePhase::Cast(_)) {
                let occupied = occupancy.get_or_init(|| super::CaptureOccupancy::committed(&targets.captives));
                if let Some(victim) = targets.select(&attempt, occupied, |_, _| false) {
                    // Aim at the same point that starts the pull. A body
                    // at the edge of the box cannot extend the cable.
                    let offset = targets.participants.get(victim).ok()?.kin.pos - socket;
                    end = socket + offset.clamp_length_max(socket.distance(end));
                }
            }
            // A wall can lie between the body and the extended hand.
            ((end - socket).dot(tip - socket) > 0.0).then_some(GrabLine {
                grip: socket,
                tip: end,
                phase: line.phase,
            })
        });
        if anim.tether != tether {
            anim.tether = tether;
        }
        let roll = held.and_then(|hold| {
            let (_, state, _) = holds.get(entity).ok()?;
            let captor = positions.get(hold.captor).ok()?;
            Some(state?.roll_degrees.to_radians() * captor.facing)
        }).unwrap_or_default();
        if anim.capture_roll != roll {
            anim.capture_roll = roll;
        }
        let now = held.is_some();
        //  `is_changed()` writes must be idempotent under rollback, so only
        // touch the component when the answer actually moved.
        if anim.held != now {
            anim.held = now;
        }
        let holding = capture.is_some();
        if anim.holding != holding {
            anim.holding = holding;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_core::BodyShieldState;

    /// A body standing on the floor that is a complete [`CaptureParticipant`].
    ///
    ///  complete on purpose. Acquisition requires the body role the whole
    /// lifecycle needs, so a fixture that spawned half a body would be refused —
    /// and a fixture that was refused for a reason the test did not name is how
    /// the end-to-end acceptance came to be misdiagnosed. A test that wants an
    /// INCOMPLETE body removes what it means to remove, by name.
    fn grounded_body(app: &mut App, id: &str, pos: ae::Vec2) -> Entity {
        app.world_mut()
            .spawn((
                ae::BodyKinematics {
                    pos,
                    facing: 1.0,
                    canonical_size: ae::Vec2::new(16.0, 24.0),
                    ..Default::default()
                },
                crate::components::CenteredAabb::new(pos, ae::Vec2::new(8.0, 12.0)),
                ambition_characters::actor::ActorFaction::Enemy,
                ambition_platformer2d_core::BodyGroundState {
                    head_contact: false,
                    on_ground: true,
                    contact_initialized: true,
                },
                ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health {
                    current: 100,
                    max: 100,
                    invulnerable: Default::default(),
                }),
                ambition_characters::actor::BodyCombat::default(),
                ae::BodyFlightState::default(),
                surface_state(1.0),
                // The movement columns every integrated body carries from
                // spawn. `MotionModel`'s own doc says absence is not a policy,
                // and the throw reads the air budget off it — a fixture without
                // them is not a body the throw system can see.
                ae::BodyAbilities::default(),
                ae::BodyDashState::default(),
                ae::BodyJumpState::default(),
                ae::BodyDodgeState::default(),
                ae::MotionModel::axis_swept(ae::AxisSweptParams::default()),
                SimId::placement(id),
            ))
            .id()
    }

    /// A floor-clinging surface state at `gravity_scale`. There is no `Default`
    /// on purpose — a surface normal has no sensible neutral, so a fixture states
    /// the floor explicitly.
    fn surface_state(gravity_scale: f32) -> ae::ActorSurfaceState {
        ae::ActorSurfaceState {
            surface_normal: ae::Vec2::new(0.0, -1.0),
            gravity_scale,
        }
    }

    /// A hold built the way `acquire_captures` builds one, for a fixture that
    /// hands a body its relation directly.  NOT `SmashHoldState::default()`:
    /// that row's `escape_seconds` is `0.0`, which is a hold already over.
    fn fresh_hold() -> ambition_characters::smash_hold_state::SmashHoldState {
        ambition_characters::smash_hold_state::SmashHoldState::lasting(
            crate::rules::ResolvedCombatTuning::default().grab_hold_seconds(0),
        )
    }


    fn capture_app() -> App {
        let mut app = App::new();
        app.add_message::<CaptureAttemptRequested>();
        app.add_message::<GrabsParried>();
        app.add_message::<crate::hitbox::ResolvedBodyHit>();
        app.add_systems(Update, (acquire_captures, rebound_from_parried_grabs).chain());
        app
    }

    fn attempt(captor: Entity) -> CaptureAttemptRequested {
        CaptureAttemptRequested {
            tether: false,
            captor,
            offset: ae::Vec2::new(16.0, 0.0),
            half_extents: ae::Vec2::new(12.0, 14.0),
            hold_offset: ae::Vec2::new(18.0, 0.0),
            move_instance: None,
            target: None,
            replaces_reaction: false,
        }
    }

    /// In a world with no ruleset a grab holds a body up to twice its captor's
    /// height, and nothing taller.
    #[test]
    fn a_giant_is_too_tall_to_hold() {
        let holds = |times: f32| {
            let mut app = capture_app();
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let foe = grounded_body(&mut app, "foe", ae::Vec2::new(16.0, 0.0));
            *app.world_mut().get_mut::<ambition_characters::actor::ActorFaction>(captor).unwrap() =
                ambition_characters::actor::ActorFaction::Player;
            app.world_mut().get_mut::<ae::BodyKinematics>(foe).unwrap().canonical_size.y *= times;
            app.world_mut().write_message(attempt(captor));
            app.update();
            app.world().get::<CapturedBy>(foe).is_some()
        };
        assert!(holds(1.0) && holds(1.9), "a person, and a large one");
        assert!(!holds(2.1), "a giant");
    }

    #[test]
    fn a_personal_grudge_allows_only_the_challenger_to_be_grabbed() {
        use crate::components::{ActorAggression, AggressionMode, Grudge};
        let mut app = capture_app();
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let ally = grounded_body(&mut app, "ally", ae::Vec2::new(16.0, 0.0));
        let rival = grounded_body(&mut app, "rival", ae::Vec2::new(25.0, 0.0));
        app.world_mut().entity_mut(captor).insert(ActorAggression {
            mode: AggressionMode::Hostile,
            target: Some(rival),
            strikes: 0,
            grudge: Some(Grudge::Body(rival)),
        });
        app.world_mut().write_message(attempt(captor));
        app.update();
        assert!(app.world().get::<CapturedBy>(ally).is_none());
        assert_eq!(app.world().get::<CapturedBy>(rival).unwrap().captor, captor);
    }

    #[test]
    fn a_tether_cast_passes_an_ally_and_loses_aim_when_the_challenger_leaves_the_floor() {
        use ambition_characters::actor::BodyAnimFacts;
        use ambition_entity_catalog::smash_capture::{CaptureAttemptParams, author_standing_grab};
        let mut app = App::new();
        app.add_systems(Update, mirror_capture_into_anim_facts);
        let owner = grounded_body(&mut app, "owner", ae::Vec2::ZERO);
        grounded_body(&mut app, "ally", ae::Vec2::new(40.0, 0.0));
        let target = grounded_body(&mut app, "target", ae::Vec2::new(74.0, -4.0));
        app.world_mut().entity_mut(target).insert(ambition_characters::actor::ActorFaction::Player);
        let spec = author_standing_grab(
            ambition_characters::moveset_prefabs::simple_melee(&ambition_characters::moveset_prefabs::SimpleMeleeParams {
                windup_s: 0.12,
                ..Default::default()
            }),
            CaptureAttemptParams {
                tether: true,
                offset: (60.0, 0.0),
                half_extents: (48.0, 16.0),
                hold_offset: (24.0, 0.0),
            },
        );
        let mut playback = crate::moveset::MovePlayback::new(std::sync::Arc::new(spec), 1.0);
        playback.t = 0.06;
        app.world_mut().entity_mut(owner).insert((playback, BodyAnimFacts::default()));
        let tip = |app: &App| app.world().get::<BodyAnimFacts>(owner).unwrap().tether.unwrap().tip;
        app.update();
        assert_eq!(tip(&app), ae::Vec2::new(74.0, -4.0));
        assert!(app.world().get::<CapturedBy>(target).is_none());
        app.world_mut().get_mut::<ae::BodyGroundState>(target).unwrap().on_ground = false;
        app.update();
        assert_eq!(tip(&app), ae::Vec2::new(108.0, 0.0));
    }

    #[test]
    fn capture_uses_control_allegiance_at_both_ends() {
        use ambition_characters::{actor::ActorFaction, control::{DrivingParticipant, PlayerSlot}};
        for (captor_driven, victim_driven, expected) in [
            (false, false, false),
            (true, false, true),
            (false, true, true),
            (true, true, false),
        ] {
            let mut app = capture_app();
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            for (body, driven, slot) in [(captor, captor_driven, 0), (victim, victim_driven, 1)] {
                if driven {
                    app.world_mut().entity_mut(body).insert(DrivingParticipant(PlayerSlot(slot)));
                }
            }
            app.world_mut().write_message(attempt(captor));
            app.update();
            assert_eq!(app.world().get::<CapturedBy>(victim).is_some(), expected,
                "captor driven={captor_driven}, victim driven={victim_driven}");
            assert_eq!(app.world().get::<ActorFaction>(captor), Some(&ActorFaction::Enemy));
            assert_eq!(app.world().get::<ActorFaction>(victim), Some(&ActorFaction::Enemy));
        }
    }

    /// A named attempt (a strike that seizes what it struck) catches that one
    /// body without the reach test: not a nearer body in the box, and the
    /// named one even outside it. Every other grab rule still judges it: a
    /// named body in the air is not caught.
    #[test]
    fn a_named_attempt_catches_its_target_and_only_it() {
        use ambition_characters::actor::ActorFaction;
        let mut app = capture_app();
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let near = grounded_body(&mut app, "near", ae::Vec2::new(16.0, 0.0));
        let named = grounded_body(&mut app, "named", ae::Vec2::new(90.0, 0.0));
        for body in [near, named] {
            app.world_mut().entity_mut(body).insert(ActorFaction::Player);
        }
        app.world_mut().write_message(CaptureAttemptRequested { target: Some(named), ..attempt(captor) });
        app.update();
        assert_eq!(app.world().get::<CapturedBy>(named).map(|by| by.captor), Some(captor), "the named body was not caught");
        assert!(app.world().get::<CapturedBy>(near).is_none(), "a body in the reach was caught instead of the named one");

        let mut app = capture_app();
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let named = grounded_body(&mut app, "named", ae::Vec2::new(16.0, 0.0));
        app.world_mut().entity_mut(named).insert(ActorFaction::Player);
        app.world_mut().get_mut::<ae::BodyGroundState>(named).unwrap().on_ground = false;
        app.world_mut().write_message(CaptureAttemptRequested { target: Some(named), ..attempt(captor) });
        app.update();
        assert!(app.world().get::<CapturedBy>(named).is_none(), "a named body in the air was caught");
    }

    /// ⭐ A GRAB THAT CATCHES HAS CONNECTED: the catch marks the grab's own
    /// move use `landed_hit`, as a throw marks its. Before this nothing did
    /// (the capture box writes no `LandedBodyHit`), so a grab that caught,
    /// pummelled and threw still read as a whiff to the brain and the report.
    /// Another use of the move (a stale instance) is left alone.
    #[test]
    fn a_solid_stops_a_tether_before_it_catches() {
        let mut app = capture_app();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            ae::RoomGeometry(ae::World::new(
                "wall", ae::Vec2::splat(500.0), ae::Vec2::splat(50.0),
                vec![ae::Block::solid("wall", ae::Vec2::new(95.0, 0.0), ae::Vec2::new(8.0, 100.0))],
            )),
        );
        let captor = grounded_body(&mut app, "captor", ae::Vec2::splat(50.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(170.0, 50.0));
        app.world_mut().entity_mut(victim).insert(ambition_characters::actor::ActorFaction::Player);
        app.world_mut().write_message(CaptureAttemptRequested {
            tether: true,
            offset: ae::Vec2::new(86.0, 0.0),
            half_extents: ae::Vec2::new(64.0, 10.0),
            ..attempt(captor)
        });
        app.update();
        assert!(app.world().get::<CapturedBy>(victim).is_none());
    }

    #[test]
    fn a_tether_draws_the_captive_to_the_grip_over_the_hold_clock() {
        use ambition_characters::smash_hold_state::SmashHoldState;
        let mut app = capture_app();
        app.add_systems(Update, maintain_existing_capture_pose.after(acquire_captures));
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(120.0, 0.0));
        app.world_mut().entity_mut(victim).insert(ambition_characters::actor::ActorFaction::Player);
        app.world_mut().write_message(CaptureAttemptRequested {
            tether: true,
            offset: ae::Vec2::new(86.0, 0.0),
            half_extents: ae::Vec2::new(64.0, 10.0),
            ..attempt(captor)
        });
        app.update();
        let x = |app: &App| app.world().get::<ae::BodyKinematics>(victim).unwrap().pos.x;
        assert_eq!(x(&app), 120.0);
        for (phase, expected) in [(0.5, 69.0), (1.0, 18.0)] {
            app.world_mut().get_mut::<SmashHoldState>(victim).unwrap().held_for =
                phase * crate::moveset::REEL_SECONDS;
            app.update();
            assert_eq!(x(&app), expected);
        }
    }

    #[test]
    fn a_grab_that_catches_marks_its_move_use_as_connected() {
        for (claims, expect) in [(true, true), (false, false)] {
            let mut app = capture_app();
            let captor = grounded_body(&mut app, "captor", ae::Vec2::new(0.0, 0.0));
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            app.world_mut()
                .entity_mut(victim)
                .insert(ambition_characters::actor::ActorFaction::Player);
            let mut spec = ambition_characters::moveset_prefabs::simple_melee(&Default::default());
            spec.id = "collar".to_string();
            let mut playback = crate::moveset::MovePlayback::new(std::sync::Arc::new(spec), 1.0);
            playback.instance = 7;
            app.world_mut().entity_mut(captor).insert(playback);
            let mut request = attempt(captor);
            request.move_instance = Some(if claims { 7 } else { 8 });
            app.world_mut().write_message(request);
            app.update();

            assert!(
                app.world().get::<CapturedBy>(victim).is_some(),
                "no capture was established, so this measured nothing"
            );
            let landed = app
                .world()
                .get::<crate::moveset::MovePlayback>(captor)
                .expect("the captor's grab is still playing")
                .landed_hit;
            assert_eq!(
                landed, expect,
                "claims the playing use = {claims}: a catch marks exactly the use that asked for it"
            );
        }
    }

    /// ⭐ THE CATCH GIVES THE CAPTIVE ITS AIR RECOVERY BACK, AND THE CATCH IS
    /// WHERE THE RULE LIVES.
    ///
    /// Being grabbed re-seats a body: the hold suspends its gravity, pins it to
    /// the captor, and what it is released into is a fresh airtime. The genre
    /// hands back the double jump and the air dodge for that.
    ///
    /// ⛔⛔ IT USED TO ARRIVE VIA THE THROW, as a side effect of the throw
    /// calling the shared hit reaction with a whole-air-budget refresh. Two
    /// things were wrong with that. A captive that MASHES OUT instead of being
    /// thrown was grabbed just the same and got nothing; and it made "a hit
    /// refreshes the air budget" look like a rule, which is how an ordinary
    /// edge-guard hit came to hand back a double jump it has no business
    /// touching.
    ///
    /// The restore waits for the hold's first admitted pose, in the same tick
    /// (AC3), so the catch is acquisition and that pose together.

    #[test]
    fn being_caught_restores_the_captives_double_jump_and_air_dodge() {
        let mut app = capture_app();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        app.add_systems(Update, finalize_new_capture_pose.after(acquire_captures));
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        // Opposed sides, or friendly fire refuses the grab.
        app.world_mut()
            .entity_mut(victim)
            .insert(ambition_characters::actor::ActorFaction::Player);
        {
            let mut victim_mut = app.world_mut().entity_mut(victim);
            // ⭐ GRANTED, not assumed. `BodyAbilities::default()` authors no
            // double jump at all, so every assertion below would hold for a body
            // that never had one — the shape of a test that cannot fail.
            victim_mut
                .get_mut::<ae::BodyAbilities>()
                .unwrap()
                .abilities
                .double_jump = true;
            victim_mut
                .get_mut::<ae::BodyJumpState>()
                .unwrap()
                .air_jumps_available = 0;
            victim_mut
                .get_mut::<ae::BodyDodgeState>()
                .unwrap()
                .air_dodge_spent = true;
        }
        let authored = {
            let world = app.world();
            world
                .get::<ae::BodyAbilities>(victim)
                .unwrap()
                .abilities
                .air_jump_count(world.get::<ae::MotionModel>(victim).unwrap().air_jumps())
        };
        assert!(
            authored > 0,
            "the fixture grants no air jump, so the restore restores nothing and \
             this test cannot fail"
        );

        app.world_mut().write_message(attempt(captor));
        app.update();

        assert!(
            app.world().get::<CapturedBy>(victim).is_some(),
            "the fixture never caught anybody, so nothing was measured"
        );
        assert_eq!(
            app.world()
                .get::<ae::BodyJumpState>(victim)
                .unwrap()
                .air_jumps_available,
            authored,
            "the catch did not give the captive its double jump back"
        );
        assert!(
            !app.world()
                .get::<ae::BodyDodgeState>(victim)
                .unwrap()
                .air_dodge_spent,
            "the catch did not give the captive its air dodge back"
        );
    }


    /// BOTH ENDS OF A HOLD ARE DRAWN, AND BOTH ARE RELEASED.
    ///
    ///  the mirror is what lets the anim layer stay out of `CapturedBy`, so the
    /// captor half has to come from the same pass — the relation lives on the
    /// CAPTIVE and names its captor, so nothing on the captor's own row says it
    /// is holding anybody.  and the release half is the assertion that matters:
    /// a `holding` flag set on acquisition and never cleared would leave the last
    /// captor stuck in the hold pose for the rest of the match, which is exactly
    /// the latch shape this system was written as a mirror to avoid.
    #[test]
    fn a_hold_draws_the_captor_as_well_as_the_captive() {
        let mut app = App::new();
        app.add_systems(Update, mirror_capture_into_anim_facts);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        for body in [captor, victim] {
            app.world_mut()
                .entity_mut(body)
                .insert(ambition_characters::actor::BodyAnimFacts::default());
        }
        app.world_mut().entity_mut(victim).insert(CapturedBy {
            captor,
            hold_offset_local: ae::Vec2::new(18.0, 0.0),
            hold_point: None,
        });

        app.update();

        let facts = |app: &App, body: Entity| {
            let f = app
                .world()
                .get::<ambition_characters::actor::BodyAnimFacts>(body)
                .expect("the body kept its anim facts");
            (f.held, f.holding)
        };
        assert_eq!(facts(&app, victim), (true, false), "the captive");
        assert_eq!(facts(&app, captor), (false, true), "the captor");

        app.world_mut().entity_mut(victim).remove::<CapturedBy>();
        app.update();

        assert_eq!(facts(&app, victim), (false, false), "the freed body");
        assert_eq!(
            facts(&app, captor),
            (false, false),
            "the captor kept the hold pose after letting go"
        );
    }

    /// A HURT CAPTIVE IS HELD LONGER, AND THE HOLD DOES NOT GROW UNDER IT.
    #[test]
    fn a_hold_is_measured_from_the_damage_the_captive_had_when_it_was_caught() {
        let rules = crate::rules::ResolvedCombatTuning {
            grab_hold_base_seconds: 1.0,
            grab_hold_per_damage: 0.02,
            grab_hold_max_seconds: 10.0,
            ..Default::default()
        };
        let deadline = |damage: i32| {
            let mut app = capture_app();
            app.insert_resource(rules);
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            //  a DIFFERENT faction: `grounded_body` makes everybody an enemy,
            // and a captor may not grab its own side with friendly fire off.
            app.world_mut()
                .entity_mut(victim)
                .insert(ambition_characters::actor::ActorFaction::Player);
            app.world_mut().entity_mut(victim).insert(
                ambition_characters::actor::BodyHealth::restored(
                    ambition_characters::actor::Health {
                        current: 100,
                        max: 100,
                        invulnerable: Default::default(),
                    },
                    damage,
                    Default::default(),
                ),
            );
            app.world_mut().write_message(attempt(captor));
            app.update();
            assert!(
                app.world().get::<CapturedBy>(victim).is_some(),
                "no capture was established, so this measured nothing"
            );
            let held = *app
                .world()
                .get::<ambition_characters::smash_hold_state::SmashHoldState>(victim)
                .expect("a held body carries the ruleset's hold state");
            (app, victim, held.escape_seconds)
        };

        let (_, _, fresh) = deadline(0);
        let (mut app, victim, hurt) = deadline(50);
        assert_eq!(fresh, 1.0);
        assert_eq!(hurt, 2.0, "the captive's damage did not lengthen the hold");

        //  and now hurt it FURTHER, mid-hold. The deadline must not move.
        app.world_mut()
            .get_mut::<ambition_characters::actor::BodyHealth>(victim)
            .expect("the captive kept its health")
            .damage(40);
        app.update();
        assert_eq!(
            app.world()
                .get::<ambition_characters::smash_hold_state::SmashHoldState>(victim)
                .expect("still held")
                .escape_seconds,
            hurt,
            "damage dealt DURING the hold extended it — a pummel is supposed to \
             cost the captor its throw window, not buy more of one"
        );
    }

    ///  A SHIELD DOES NOT STOP A GRAB — the third leg of the triangle.
    ///
    /// attack beats grab, grab beats shield, shield beats attack. If a capture
    /// ever consults `BodyShieldState`, that cycle collapses into "shield beats
    /// everything" and the whole neutral game goes with it. This is the test
    /// that would go red the day somebody adds the defensive check that looks
    /// obviously correct from inside the hit path.
    #[test]
    fn a_shielding_body_is_captured_anyway() {
        let mut app = capture_app();
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(0.0, 0.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        app.world_mut()
            .entity_mut(victim)
            .insert(BodyShieldState::default());
        app.world_mut()
            .entity_mut(victim)
            .insert(ambition_characters::actor::ActorFaction::Player);
        app.world_mut().write_message(attempt(captor));
        app.update();
        assert!(
            app.world().get::<CapturedBy>(victim).is_some(),
            "a raised shield stopped a grab — the rock-paper-scissors triangle \
             has no third leg if a guard beats a capture too"
        );
    }

    /// ACT3's capture policy: an evade beats a grab as it beats a strike (a
    /// dodge's i-frames, a getup's invulnerability), and a body lying in a
    /// knockdown is out of a standing grab's reach. A getup whose
    /// invulnerability has run out is caught.
    #[test]
    fn an_evading_or_lying_body_is_not_captured() {
        let open_getup = ae::BodyMotionFacts {
            getup: Some(ae::movement::knockdown::FloorRecovery::default()),
            ..Default::default()
        };
        let cases = [
            ("dodging", ae::BodyMotionFacts { evade_invulnerable: true, ..Default::default() }, false),
            ("getup invulnerable", ae::BodyMotionFacts { getup_invulnerable: true, ..open_getup }, false),
            ("lying", ae::BodyMotionFacts { knocked_down: true, ..Default::default() }, false),
            ("getup tail", open_getup, true),
        ];
        for (case, facts, caught) in cases {
            let mut app = capture_app();
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            app.world_mut()
                .entity_mut(victim)
                .insert((facts, ambition_characters::actor::ActorFaction::Player));
            app.world_mut().write_message(attempt(captor));
            app.update();
            assert_eq!(app.world().get::<CapturedBy>(victim).is_some(), caught, "{case}");
        }
    }

    ///  A FREED BODY STOPS ACCUMULATING ESCAPE PROGRESS.
    ///
    /// `release_capture` removes the RELATION and leaves `SmashHoldState` on the
    /// body — which is fine, because a fresh capture overwrites it. What is not
    /// fine is a sampler that reads the ruleset's half without asking whether
    /// the body is actually held: every body that has ever been captured would
    /// then keep crediting escape presses from ordinary play, forever, writing
    /// ROLLBACK STATE every tick for a hold that ended.
    #[test]
    fn a_freed_body_stops_crediting_escape_presses() {
        let mut app = capture_app();
        app.add_systems(bevy::prelude::Update, sample_capture_escape);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(0.0, 0.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        app.world_mut()
            .entity_mut(victim)
            .insert(ambition_characters::actor::ActorFaction::Player);
        app.world_mut()
            .entity_mut(victim)
            .insert(ambition_characters::control::ActorControl(
                ambition_characters::actor::control::ActorControlFrame::neutral(),
            ));
        app.world_mut().write_message(attempt(captor));
        app.update();
        assert!(
            app.world().get::<CapturedBy>(victim).is_some(),
            "no capture was established, so this measured nothing"
        );

        // Mash while HELD: progress accrues.
        app.world_mut()
            .get_mut::<ambition_characters::control::ActorControl>(victim)
            .expect("the captive carries a control frame")
            .0
            .melee_pressed = true;
        app.update();
        let while_held = app
            .world()
            .get::<ambition_characters::smash_hold_state::SmashHoldState>(victim)
            .expect("a held body carries the ruleset's hold state")
            .mash_credit;
        assert!(
            while_held > 0.0,
            "mashing while held credited nothing, so the sampler is not running"
        );

        // Free the body, keep mashing: progress must not move.
        app.world_mut().entity_mut(victim).remove::<CapturedBy>();
        for _ in 0..10 {
            app.update();
        }
        let after_release = app
            .world()
            .get::<ambition_characters::smash_hold_state::SmashHoldState>(victim)
            .expect("the state stays on the body, and that is fine")
            .mash_credit;
        assert_eq!(
            after_release, while_held,
            "a body nobody is holding kept accumulating escape progress — the \
             sampler is reading the ruleset's half without asking whether there \
             is a hold, and writing rollback state every tick for it"
        );
    }

    ///  A HOLD IS TWO COMPONENTS, AND ACQUIRING ONE INSERTS BOTH.
    ///
    /// A body carrying only the first is held by somebody with no clock and nothing to mash out
    /// of: `tick_capture_holds` requires the state, so such a hold would never time out, and
    /// `sample_capture_escape` would never credit a press.
    ///
    ///  pinned because the pairing is a convention, not a type. Nothing
    /// stops a future site inserting the relation alone, and there is exactly
    /// ONE production site that establishes a hold — precisely the situation
    /// where a second one lands later and nobody notices.
    #[test]
    fn acquiring_a_capture_inserts_both_halves_of_the_hold() {
        let mut app = capture_app();
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(0.0, 0.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        app.world_mut()
            .entity_mut(victim)
            .insert(ambition_characters::actor::ActorFaction::Player);
        app.world_mut().write_message(attempt(captor));
        app.update();

        //  the zero floor: no capture at all would satisfy "no unpaired hold"
        // by having no hold, which is the vacuous pass this must not take.
        assert!(
            app.world().get::<CapturedBy>(victim).is_some(),
            "no capture was established, so this measured nothing"
        );
        assert!(
            app.world()
                .get::<ambition_characters::smash_hold_state::SmashHoldState>(victim)
                .is_some(),
            "the relation was inserted without this ruleset's half — the captive \
             has no hold clock and no escape accumulator, so the grab would last \
             forever and no mash could end it"
        );
    }

    /// ⭐⭐ TWO BODIES THAT GRAB EACH OTHER ON ONE TICK PARRY: NO HOLD, AND
    /// BOTH REBOUND (S0.2).
    ///
    /// ⛔ TWO HOLDS IS THE DEADLOCK this file once had. Its inserts go through
    /// `Commands`, so a grant earlier in one pass was invisible to the next, and
    /// each body became captor AND captive of the other. Measured before that
    /// fix, `npc_pirate_admiral` rung 9 mirror, 3600 ticks: 40 captures, 2028
    /// capture-ticks, ZERO pummels and ZERO throws.
    ///
    /// ⛔ ONE HOLD, by the lower `SimId`, was the next rule, and it treated two
    /// mirrored bodies differently on a symmetric stage (Q49). A mutual grab is
    /// a tie, as a clank is, and it ends the same way: both grabs end, and both
    /// bodies are pushed apart at the clank rebound speed and locked.
    ///
    /// Both spawn orders and both message orders: the outcome is a property of
    /// the world, not of the mailbox.
    #[test]
    fn two_bodies_grabbing_each_other_on_one_tick_parry_and_rebound() {
        for west_first in [false, true] {
            let (held, east_vel, west_vel, locked) = a_mutual_grab(west_first);
            assert_eq!(held, 0, "west_first={west_first}: a mutual grab made {held} hold(s)");
            assert!(
                east_vel.x < 0.0 && west_vel.x > 0.0 && (east_vel + west_vel).length() < 1e-3,
                "west_first={west_first}: the two bodies were not pushed apart, mirrored: \
                 east {east_vel:?}, west {west_vel:?}"
            );
            assert!(locked, "west_first={west_first}: a parried body can act through the rebound");
        }
    }

    /// `east` and `west` grab each other on one tick, with `west` spawned (and
    /// its message written) first or second: how many holds came out of it, the
    /// two velocities after, and whether both bodies are in the rebound lock.
    fn a_mutual_grab(west_first: bool) -> (usize, ae::Vec2, ae::Vec2, bool) {
        let mut app = capture_app();
        app.insert_resource(crate::rules::ResolvedCombatTuning {
            clank_rebound_speed: 190.0,
            ..Default::default()
        });
        let (east, west) = if west_first {
            let west = grounded_body(&mut app, "west", ae::Vec2::new(16.0, 0.0));
            (grounded_body(&mut app, "east", ae::Vec2::new(0.0, 0.0)), west)
        } else {
            let east = grounded_body(&mut app, "east", ae::Vec2::new(0.0, 0.0));
            (east, grounded_body(&mut app, "west", ae::Vec2::new(16.0, 0.0)))
        };
        // Hostile to each other, so neither grab is refused by friendly fire.
        app.world_mut()
            .entity_mut(west)
            .insert(ambition_characters::actor::ActorFaction::Player);
        // Facing each other, so each one's grab volume reaches the other.
        app.world_mut()
            .entity_mut(west)
            .get_mut::<ae::BodyKinematics>()
            .expect("the fixture body has kinematics")
            .facing = -1.0;

        let (first, second) = if west_first { (west, east) } else { (east, west) };
        app.world_mut().write_message(attempt(first));
        app.world_mut().write_message(attempt(second));
        app.update();

        let held = [east, west]
            .into_iter()
            .filter(|body| app.world().get::<CapturedBy>(*body).is_some())
            .count();
        let vel = |body: Entity| app.world().get::<ae::BodyKinematics>(body).unwrap().vel;
        let locked = [east, west].into_iter().all(|body| {
            app.world()
                .get::<ambition_characters::actor::BodyCombat>(body)
                .unwrap()
                .recoil_lock_timer
                > 0.0
        });
        (held, vel(east), vel(west), locked)
    }

    /// ⭐ A HIT BEATS A GRAB (S0.2): a body a hit is moving neither grabs nor
    /// is grabbed. The installer runs acquisition after damage resolves
    /// (`CapturesAcquired`), so a hit that lands on the tick of the grab is
    /// already in the hitstun this reads. The control is
    /// `a_grab_that_nobody_returns_holds`: the same grab, nobody knocked.
    #[test]
    fn a_body_a_hit_is_moving_neither_grabs_nor_is_grabbed() {
        for knocked_is_captor in [true, false] {
            let mut app = capture_app();
            let east = grounded_body(&mut app, "east", ae::Vec2::new(0.0, 0.0));
            let west = grounded_body(&mut app, "west", ae::Vec2::new(16.0, 0.0));
            app.world_mut()
                .entity_mut(west)
                .insert(ambition_characters::actor::ActorFaction::Player);
            let knocked = if knocked_is_captor { east } else { west };
            app.world_mut()
                .get_mut::<ambition_characters::actor::BodyCombat>(knocked)
                .expect("the fixture body has combat state")
                .hitstun_timer = 0.2;
            app.world_mut().write_message(attempt(east));
            app.update();
            assert_eq!(
                app.world().get::<CapturedBy>(west).map(|hold| hold.captor),
                None,
                "a grab took hold although the {} was in hitstun",
                if knocked_is_captor { "captor" } else { "victim" }
            );
        }
    }

    /// The control: one body grabs the other and nobody grabs back. One hold,
    /// and no rebound.
    #[test]
    fn a_grab_that_nobody_returns_holds() {
        let mut app = capture_app();
        app.insert_resource(crate::rules::ResolvedCombatTuning {
            clank_rebound_speed: 190.0,
            ..Default::default()
        });
        let east = grounded_body(&mut app, "east", ae::Vec2::new(0.0, 0.0));
        let west = grounded_body(&mut app, "west", ae::Vec2::new(16.0, 0.0));
        app.world_mut()
            .entity_mut(west)
            .insert(ambition_characters::actor::ActorFaction::Player);
        app.world_mut().write_message(attempt(east));
        app.update();
        assert_eq!(app.world().get::<CapturedBy>(west).map(|hold| hold.captor), Some(east));
        assert_eq!(app.world().get::<ae::BodyKinematics>(east).unwrap().vel, ae::Vec2::ZERO);
    }

    /// ⛔⛔ NO BODY IS EVER BOTH A CAPTOR AND A CAPTIVE, and the accepted
    /// captures do not depend on which message the reader visited first.
    ///
    /// This replaces a test that wrote ONE message order and asserted only two
    /// of the three bodies. It passed while `B→C` then `A→B` left B captive of A
    /// AND captor of C — the exact contradictory state the mutual-pair rule
    /// existed to prevent, reached by a shape the pair rule never looked at.
    /// The accept condition rejected a victim already TAKEN this pass, but
    /// never one already HOLDING.
    ///
    /// ⭐ BOTH ORDERS, AND THE WHOLE RELATIONSHIP SET. An arbitration that
    /// depends on the mailbox produces different sets from the same world, so
    /// the two orders are compared against each OTHER as well as against the
    /// invariant.
    #[test]
    fn a_chain_of_grabs_on_one_tick_never_makes_a_body_both_roles() {
        // A -> B -> C, each within its neighbour's reach and facing it.
        let build = || {
            let mut app = capture_app();
            let a = grounded_body(&mut app, "a", ae::Vec2::new(0.0, 0.0));
            let b = grounded_body(&mut app, "b", ae::Vec2::new(16.0, 0.0));
            let c = grounded_body(&mut app, "c", ae::Vec2::new(32.0, 0.0));
            // ⛔⛔ ALTERNATING FACTIONS, because friendly fire is OFF and the
            // grab asks `damage_lands_between`. The version this replaces made
            // B and C allies, so B→C was refused at resolution and the "chain"
            // it claimed to test never existed — which is also why it could
            // assert nothing about C.
            app.world_mut()
                .entity_mut(a)
                .insert(ambition_characters::actor::ActorFaction::Enemy);
            app.world_mut()
                .entity_mut(b)
                .insert(ambition_characters::actor::ActorFaction::Player);
            app.world_mut()
                .entity_mut(c)
                .insert(ambition_characters::actor::ActorFaction::Enemy);
            (app, a, b, c)
        };

        let run = |forward: bool| -> Vec<(usize, Option<usize>)> {
            let (mut app, a, b, c) = build();
            if forward {
                app.world_mut().write_message(attempt(a));
                app.world_mut().write_message(attempt(b));
            } else {
                app.world_mut().write_message(attempt(b));
                app.world_mut().write_message(attempt(a));
            }
            app.update();
            let index = |e: Entity| [a, b, c].iter().position(|x| *x == e).unwrap();
            [a, b, c]
                .iter()
                .enumerate()
                .map(|(i, body)| {
                    (
                        i,
                        app.world()
                            .get::<CapturedBy>(*body)
                            .map(|h| index(h.captor)),
                    )
                })
                .collect()
        };

        let forward = run(true);
        let reversed = run(false);
        assert_eq!(
            forward, reversed,
            "the accepted captures changed with the MESSAGE ORDER, so the \
             arbitration is a property of the mailbox rather than of the world"
        );

        for set in [&forward, &reversed] {
            let captives: Vec<usize> = set.iter().filter_map(|(i, by)| by.map(|_| *i)).collect();
            let captors: Vec<usize> = set.iter().filter_map(|(_, by)| *by).collect();
            for body in &captives {
                assert!(
                    !captors.contains(body),
                    "body {body} is both a captive and a captor in {set:?} — the \
                     contradictory state the whole arbitration exists to refuse"
                );
            }
            assert!(
                !captives.is_empty(),
                "no grab landed at all, so this measured nothing: {set:?}"
            );
        }

        // ⭐ AND THE SPECIFIC OUTCOME, so a rule that refuses EVERYTHING also
        // fails: A holds B, and C — B's target — walks away free.
        assert_eq!(
            forward,
            vec![(0, None), (1, Some(0)), (2, None)],
            "expected A holding B with C free"
        );
    }

    /// ⛔⛔ TWO CAPTORS REACHING ONE VICTIM: EXACTLY ONE GETS THE HOLD.
    ///
    /// ⭐ THIS IS THE TOPOLOGY THAT EXERCISES THE VICTIM CHECK, and the chain
    /// test above does NOT — I poisoned it by deleting `spent.contains(&victim)`
    /// and it stayed green, because a chain's second edge is refused by the
    /// CAPTOR check instead. A guard that is green for the wrong reason is worth
    /// less than no guard, so the topology that isolates the clause lives here.
    ///
    /// Both message orders, because "whichever attempt the reader visited first"
    /// is not a rule.
    #[test]
    fn two_captors_reaching_one_victim_yield_exactly_one_hold() {
        let build = || {
            let mut app = capture_app();
            let a = grounded_body(&mut app, "a", ae::Vec2::new(0.0, 0.0));
            let c = grounded_body(&mut app, "c", ae::Vec2::new(16.0, 0.0));
            let b = grounded_body(&mut app, "b", ae::Vec2::new(32.0, 0.0));
            // B reaches LEFT, so both A and B name C and nobody names each other.
            app.world_mut()
                .entity_mut(b)
                .get_mut::<ae::BodyKinematics>()
                .expect("the fixture body carries kinematics")
                .facing = -1.0;
            app.world_mut()
                .entity_mut(c)
                .insert(ambition_characters::actor::ActorFaction::Player);
            (app, a, b, c)
        };

        let run = |forward: bool| -> (usize, Option<usize>, Option<usize>) {
            let (mut app, a, b, c) = build();
            if forward {
                app.world_mut().write_message(attempt(a));
                app.world_mut().write_message(attempt(b));
            } else {
                app.world_mut().write_message(attempt(b));
                app.world_mut().write_message(attempt(a));
            }
            app.update();
            let index = |e: Entity| [a, b, c].iter().position(|x| *x == e).unwrap();
            let held: usize = [a, b, c]
                .iter()
                .filter(|body| app.world().get::<CapturedBy>(**body).is_some())
                .count();
            (
                held,
                app.world().get::<CapturedBy>(c).map(|h| index(h.captor)),
                app.world().get::<CapturedBy>(a).map(|h| index(h.captor)),
            )
        };

        let forward = run(true);
        let reversed = run(false);
        assert_eq!(
            forward, reversed,
            "which captor won changed with the MESSAGE ORDER"
        );
        assert_eq!(
            forward.0, 1,
            "expected exactly one body held; got {} — two captors both took the \
             same victim, or the contest refused both",
            forward.0
        );
        assert_eq!(forward.1, Some(0), "C is held, and by A (the lower SimId)");
        assert_eq!(forward.2, None, "a captor became a captive");
    }

    /// Standing grabs require both bodies on the ground.
    /// A tether attack in the air uses a hit volume.
    #[test]
    fn an_airborne_victim_is_out_of_reach_of_a_standing_grab() {
        let mut app = capture_app();
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(0.0, 0.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        app.world_mut()
            .entity_mut(victim)
            .insert(ambition_characters::actor::ActorFaction::Player);
        app.world_mut()
            .entity_mut(victim)
            .insert(ambition_platformer2d_core::BodyGroundState {
                head_contact: false,
                on_ground: false,
                contact_initialized: true,
            });
        app.world_mut().write_message(attempt(captor));
        app.update();
        assert!(app.world().get::<CapturedBy>(victim).is_none());
    }

    /// THE CAPTIVE IS HELD AT THE CAPTOR'S ANCHOR, MIRRORED BY ITS FACING.
    ///
    /// The anchor is captor-body-local, so a captor that turns around swings its
    /// captive across rather than leaving it behind — which is what makes a
    /// forward throw point where the player is looking.
    #[test]
    fn a_denied_hold_releases_the_captive_at_its_accepted_pose() {
        use ambition_characters::control::{ControlHold, ControlHolds};
        use ambition_platformer2d_shared_tangle::frame_env::CarriedAcceleration;
        let mut app = App::new();
        app.add_systems(Update, maintain_existing_capture_pose);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(100.0, 50.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(400.0, 400.0));
        let before = *app.world().get::<ae::BodyKinematics>(victim).unwrap();
        let history = ae::SweepSample::at_tick_end(before, ae::Vec2::Y);
        let held = CapturedBy { captor, hold_offset_local: ae::Vec2::ZERO, hold_point: None };
        app.world_mut().entity_mut(victim).insert((held.clone(), history,
            ControlHolds::only(ControlHold::Relationship), CarriedAcceleration(ae::Vec2::splat(f32::NAN))));
        app.update();
        assert_eq!(*app.world().get::<ae::BodyKinematics>(victim).unwrap(), before);
        assert_eq!(*app.world().get::<ae::SweepSample>(victim).unwrap(), history);
        assert_eq!(app.world().get::<ae::CenteredAabb>(victim).unwrap().center, before.pos);
        assert!(app.world().get::<CapturedBy>(victim).is_none());
        assert!(!app.world().get::<ControlHolds>(victim).is_some_and(|holds| holds.holds(ControlHold::Relationship)));
        app.world_mut().entity_mut(victim).remove::<CarriedAcceleration>();
        app.world_mut().entity_mut(victim).insert(held);
        app.update();
        assert_eq!(app.world().get::<ae::BodyKinematics>(victim).unwrap().pos, ae::Vec2::new(100.0, 50.0));
    }

    #[test]
    fn a_captive_is_posed_at_its_captors_hold_anchor() {
        let mut app = App::new();
        app.add_systems(Update, maintain_existing_capture_pose);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(100.0, 50.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(400.0, 400.0));
        app.world_mut()
            .entity_mut(victim)
            .insert(surface_state(1.0));
        //  a hold is TWO components: the relation, and this ruleset's half.
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(20.0, -4.0),
                hold_point: None,
            },
            fresh_hold(),
        ));
        app.update();
        let kin = app.world().get::<ae::BodyKinematics>(victim).unwrap();
        assert_eq!(
            kin.pos,
            ae::Vec2::new(120.0, 46.0),
            "facing +1: anchor adds"
        );
        let aabb = app
            .world()
            .get::<crate::components::CenteredAabb>(victim)
            .unwrap();
        assert_eq!(
            aabb.center, kin.pos,
            "the coarse-box mirror was left where the body was grabbed, so a \
             strike aimed at the floor could still reach a captive held overhead"
        );

        // Turn the captor around: the captive swings to the other side.
        app.world_mut()
            .get_mut::<ae::BodyKinematics>(captor)
            .unwrap()
            .facing = -1.0;
        app.update();
        assert_eq!(
            app.world().get::<ae::BodyKinematics>(victim).unwrap().pos,
            ae::Vec2::new(80.0, 46.0),
            "the hold anchor did not mirror with the captor's facing"
        );
    }

    /// ⛔⛔ **A HELD BODY'S CONTACT BASELINE IS STATED, NOT JUST ITS FLAG.**
    ///
    /// Jon, 2026-08-22: *"Grabbing a character still pushes them into the ground
    /// causing sfx to play repeatedly."* This system used to write
    /// `on_ground = false` beside the pose, which does not say *"carried"* — it
    /// says **"airborne last tick"**. The kernel then samples support at the
    /// forced pose, reads `false -> true`, and reports a LANDING: an
    /// `SfxMessage::Land` and a dust puff at the feet, EVERY TICK.
    ///
    /// The 08-22 fix invalidated the baseline instead, which the kernel
    /// resolves at the hold pose: a few px off the floor, so airborne, and the
    /// step still landed the captive every tick in a Smash grab (MEASURED
    /// 2026-10-30: 46 landings in 47 held frames). The baseline now follows
    /// the captor's support. The behavioural half of the first fix is
    /// `movement::tests::contacts::a_carrier_that_clears_the_ground_flag_does_not_re_land_the_body_each_tick`
    /// in the core; this one pins the WIRING that test cannot see.
    #[test]
    fn a_held_bodys_contact_baseline_follows_its_captor_every_tick() {
        let mut app = App::new();
        app.add_systems(Update, maintain_existing_capture_pose);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(100.0, 50.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(400.0, 400.0));
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(20.0, -4.0),
                hold_point: None,
            },
            fresh_hold(),
        ));

        // The fixture starts with a settled, believed baseline — exactly what a
        // body that was standing when it got grabbed carries in.
        assert!(
            app.world()
                .get::<ambition_platformer2d_core::BodyGroundState>(victim)
                .unwrap()
                .contact_initialized,
            "the fixture must start with a real baseline or this measures nothing"
        );

        for tick in 0..3 {
            app.update();
            let ground = app
                .world()
                .get::<ambition_platformer2d_core::BodyGroundState>(victim)
                .unwrap();
            // A STATED baseline, grounded with its grounded captor: an unknown
            // one is resolved at the hold pose, which is a few px off the
            // floor, and the step that follows lands the captive (MEASURED:
            // 46 landings in 47 held frames, `the_sounds_of_a_grab`).
            assert!(
                ground.contact_initialized && ground.on_ground,
                "tick {tick}: a captive held by a grounded captor must enter the \
                 next step grounded, or the step reads airborne -> grounded and \
                 voices a landing",
            );
            // Put the baseline back, as a kernel step would.
            app.world_mut()
                .get_mut::<ambition_platformer2d_core::BodyGroundState>(victim)
                .unwrap()
                .contact_initialized = true;
        }
    }

    /// ⭐⭐ **A RELEASED BODY RE-ENTERS PLAY AIRBORNE, WITH A BELIEVED BASELINE.**
    ///
    /// `apply_capture_throws` says so in writing — *"a thrown body is AIRBORNE by
    /// construction"* — and until 2026-08-22 that held by ACCIDENT: the hold
    /// wrote `on_ground = false` and left the baseline standing, so the fact was
    /// a residue of how the constraint spelled itself.
    ///
    /// ⛔⛔ the hold states the captive's baseline every tick (grounded with a
    /// grounded captor) — otherwise the kernel manufactures a landing every
    /// tick. Before that it `invalidate()`d, and an invalidated baseline is
    /// RE-SAMPLED at the hold pose, which sits at the captor's own height and is
    /// therefore usually on the floor. A throw off a grounded captor came out
    /// GROUNDED, and a ground launch is not a launch:
    /// `the_stage_kills::a_team_victory_names_the_team_and_not_its_last_survivor`
    /// went red because two fighters thrown at 4800px/s never left the stage.
    #[test]
    fn a_released_body_re_enters_play_airborne() {
        let mut app = App::new();
        app.add_systems(
            Update,
            (maintain_existing_capture_pose, release_interrupted_captures).chain(),
        );
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(100.0, 50.0));
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(400.0, 400.0));
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(20.0, -4.0),
                hold_point: None,
            },
            fresh_hold(),
        ));
        app.update();

        // Held by a grounded captor: the baseline is stated grounded, which is
        // the landing-loop fix (`a_held_bodys_contact_baseline_follows_its_captor_every_tick`).
        let ground = app
            .world()
            .get::<ambition_platformer2d_core::BodyGroundState>(victim)
            .unwrap();
        assert!(
            ground.contact_initialized && ground.on_ground,
            "a body held by a grounded captor is held grounded"
        );

        // Now end the hold the way a real interruption does — despawn the
        // captor, which `release_interrupted_captures` treats as captor-gone.
        app.world_mut().entity_mut(captor).despawn();
        app.update();

        assert!(
            app.world().get::<CapturedBy>(victim).is_none(),
            "the fixture did not actually release the body, so this measured nothing"
        );
        let ground = app
            .world()
            .get::<ambition_platformer2d_core::BodyGroundState>(victim)
            .unwrap();
        assert!(
            !ground.on_ground,
            "a released body must re-enter play AIRBORNE — a throw off a grounded \
             captor is a launch, not a step"
        );
        assert!(
            ground.contact_initialized,
            "and it must BELIEVE that, or the next kernel step re-samples the \
             hold pose it was let go from and reads the floor it was held over"
        );
    }

    /// A CAPTOR KEEPS ITS ATTACK PRESS AND LOSES EVERYTHING ELSE.
    ///
    /// Both halves matter and they fail in opposite directions: strip the attack
    /// and a captor can hold a body and do nothing to it forever; keep the rest
    /// and a captor walks off with somebody in its hands.
    #[test]
    fn a_captor_is_restricted_but_can_still_press_attack() {
        let mut app = App::new();
        app.add_systems(Update, restrict_captor_control);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.facing = -1.0;
        frame.locomotion = -ae::LocalAxes::X;
        frame.jump_pressed = true;
        frame.special_pressed = true;
        frame.shield_held = true;
        frame.melee_pressed = true;
        frame.attack_axis = -ae::LocalAxes::X;
        app.world_mut()
            .entity_mut(captor)
            .insert(ambition_characters::control::ActorControl(frame));
        //  a hold is TWO components: the relation, and this ruleset's half.
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            fresh_hold(),
        ));
        app.update();
        let held = &app
            .world()
            .get::<ambition_characters::control::ActorControl>(captor)
            .unwrap()
            .0;
        assert_eq!(held.facing, 0.0, "a back throw turned the captor");
        assert_eq!(held.locomotion, ae::LocalAxes::ZERO, "a captor walked away");
        assert!(!held.jump_pressed && !held.special_pressed && !held.shield_held);
        assert!(
            held.melee_pressed && held.attack_axis == -ae::LocalAxes::X,
            "the attack press was stripped, so this captor can hold a body and \
             never pummel or throw it"
        );
    }

    /// ⛔⛔ A CARRY RESTRICTS **LESS**, AND ONLY IN ONE CHANNEL. The whole move
    /// is "the captor may walk", so a test that merely proved locomotion
    /// survived would pass against a carry that also handed back the jump, the
    /// shield and the special — which is not a cargo carry, it is a captor with
    /// no downside holding a body that cannot act.
    #[test]
    fn a_carrying_captor_may_walk_and_still_may_do_nothing_else() {
        let mut app = App::new();
        app.add_systems(Update, restrict_captor_control);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.locomotion = ae::LocalAxes::X;
        frame.jump_pressed = true;
        frame.special_pressed = true;
        frame.shield_held = true;
        frame.grab_pressed = true;
        app.world_mut()
            .entity_mut(captor)
            .insert(ambition_characters::control::ActorControl(frame));
        let mut hold = fresh_hold();
        hold.carrying = true;
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(6.0, -18.0),
                hold_point: None,
            },
            hold,
        ));
        app.update();
        let held = &app
            .world()
            .get::<ambition_characters::control::ActorControl>(captor)
            .unwrap()
            .0;
        assert_eq!(
            held.locomotion,
            ae::LocalAxes::X,
            "a carrying captor could not walk, which is the whole move"
        );
        assert!(
            !held.jump_pressed,
            "a carrying captor jumped — carrying is a WALK to the ledge, not a leap"
        );
        assert!(
            !held.special_pressed && !held.shield_held && !held.grab_pressed,
            "a carry handed back more than locomotion"
        );

        // The back input must not turn a rooted throw during the lift.
        let mut spec = ambition_characters::moveset_prefabs::simple_melee(&Default::default());
        spec.gates.roots_steering = true;
        frame.facing = -1.0;
        frame.locomotion = ae::LocalAxes::new(-1.0, 0.0);
        app.world_mut().entity_mut(captor).insert((
            ambition_characters::control::ActorControl(frame),
            crate::moveset::MovePlayback::new(std::sync::Arc::new(spec), 1.0),
        ));
        app.update();
        let held = &app.world().get::<ambition_characters::control::ActorControl>(captor).unwrap().0;
        assert_eq!(held.locomotion, ae::LocalAxes::ZERO);
        assert_eq!(held.facing, 0.0);
    }

    /// ⛔ A HOLD WITH NO RULESET ROW PINS ITS CAPTOR, unchanged. `carrying` lives
    /// on the ruleset's half, so a game that constrains bodies without a throw
    /// vocabulary carries no row and must behave exactly as it did before the
    /// carry existed.
    #[test]
    fn a_hold_without_the_rulesets_half_still_pins_its_captor() {
        let mut app = App::new();
        app.add_systems(Update, restrict_captor_control);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        let mut frame = ambition_characters::actor::control::ActorControlFrame::neutral();
        frame.locomotion = ae::LocalAxes::X;
        app.world_mut()
            .entity_mut(captor)
            .insert(ambition_characters::control::ActorControl(frame));
        // ⛔ The relation ALONE — no `SmashHoldState`.
        app.world_mut().entity_mut(victim).insert(CapturedBy {
            captor,
            hold_offset_local: ae::Vec2::new(16.0, 0.0),
            hold_point: None,
        });
        app.update();
        assert_eq!(
            app.world()
                .get::<ambition_characters::control::ActorControl>(captor)
                .unwrap()
                .0
                .locomotion,
            ae::LocalAxes::ZERO,
            "a hold with no ruleset opinion let its captor walk"
        );
    }

    /// ⭐ THE CARRY TAKES THE WEIGHT AND KEEPS THE HOLD. The failure it guards
    /// against is the obvious one: implementing a carry by copying the throw and
    /// forgetting to delete the release.
    #[test]
    fn a_carry_moves_the_captive_and_does_not_release_it() {
        let mut app = App::new();
        app.add_message::<crate::capture::CaptureCarryRequested>();
        app.add_systems(Update, apply_capture_carries);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            fresh_hold(),
        ));
        app.world_mut()
            .write_message(crate::capture::CaptureCarryRequested {
                roll_degrees: 90.0,
                captor,
                hold_offset: ae::Vec2::new(6.0, -18.0),
                hold_point: None,
            });
        app.update();
        let held = app
            .world()
            .get::<CapturedBy>(victim)
            .expect("the carry must NOT release the captive");
        assert_eq!(held.hold_offset_local, ae::Vec2::new(6.0, -18.0), "hoisted");
        let hold = app.world()
            .get::<ambition_characters::smash_hold_state::SmashHoldState>(victim)
            .unwrap();
        assert!(hold.carrying, "the hold did not become a carry");
        assert_eq!(hold.roll_degrees, 90.0);
    }

    /// A HIT ON EITHER BODY ENDS THE HOLD, AND LEAVES ITS GRAVITY AS AUTHORED.
    ///
    /// This captive floats at `0.25`. The hold suspends its gravity through
    /// the frame resolver, so the release has nothing to give back and must not
    /// write a constant over the authored scale.
    #[test]
    fn a_hit_captor_drops_its_captive_and_leaves_its_gravity_alone() {
        let mut app = App::new();
        app.add_systems(Update, release_interrupted_captures);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        for body in [captor, victim] {
            app.world_mut()
                .entity_mut(body)
                .insert(ambition_characters::actor::BodyCombat::default());
        }
        app.world_mut()
            .entity_mut(victim)
            .insert(surface_state(0.25));
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            ambition_characters::control::ControlHolds::only(
                ambition_characters::control::ControlHold::Relationship,
            ),
        ));

        app.update();
        assert!(
            app.world().get::<CapturedBy>(victim).is_some(),
            "the fixture is wrong: nobody has been hit, so the hold must survive"
        );

        app.world_mut()
            .get_mut::<ambition_characters::actor::BodyCombat>(captor)
            .unwrap()
            .hitstun_timer = 0.2;
        app.update();

        assert!(
            app.world().get::<CapturedBy>(victim).is_none(),
            "still held"
        );
        assert!(
            app.world()
                .get::<ambition_characters::control::ControlHolds>(victim)
                .is_none(),
            "the captive is free and still cannot move — the control projection \
             outlived the relationship it projects"
        );
        assert_eq!(
            app.world()
                .get::<ae::ActorSurfaceState>(victim)
                .unwrap()
                .gravity_scale,
            0.25,
            "the release wrote over the captive's authored gravity scale"
        );
    }

    ///  AN EXISTING CAPTOR MISSING COMBAT STATE IS NOT A DESPAWNED ONE.
    ///
    /// The invariant, not the fix. The interruption rule asked `combat.get(captor).is_err()`
    /// and read the answer as *"the captor is gone"*. That misreading is what kept the
    /// end-to-end acceptance red, and what got it diagnosed wrong.
    ///
    ///  built by hand ON PURPOSE. Acquisition now refuses such a captor
    /// outright, so a grab press can no longer reach this state — which is
    /// exactly why the guard must construct it. The rule is *existence is asked
    /// of the world, never inferred from a component*, and it has to hold for
    /// any hold however established: an escape, a scripted capture, a future
    /// carry relationship.
    #[test]
    fn an_existing_captor_without_combat_state_is_not_a_despawned_one() {
        let mut app = App::new();
        app.add_systems(Update, release_interrupted_captures);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        // The one difference from a healthy pair, stated rather than implied.
        app.world_mut()
            .entity_mut(captor)
            .remove::<ambition_characters::actor::BodyCombat>();
        //  a hold is TWO components: the relation, and this ruleset's half.
        app.world_mut().entity_mut(victim).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            fresh_hold(),
        ));

        app.update();

        assert!(
            app.world().get::<CapturedBy>(victim).is_some(),
            "a captor that is alive but carries no combat state was read as \
             DESPAWNED, and its hold was released underneath it"
        );
    }

    /// A captor that really is gone frees its captive.
    ///
    /// The other direction of the same predicate, and the reason the guard above
    /// is not vacuous: after teaching the rule to stop treating a missing
    /// component as a missing entity, a rule that had stopped noticing genuinely
    /// despawned captors would pass that guard just as happily — and leave every
    /// captive of a KO'd fighter frozen in mid-air with gravity suspended.
    #[test]
    fn a_despawned_captor_frees_its_captive() {
        let mut app = App::new();
        app.add_systems(Update, release_interrupted_captures);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        app.world_mut().entity_mut(victim).insert((
            surface_state(1.0),
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            //  the ruleset's half of the hold: without it there is no
            // clock and nothing to mash out of.
            fresh_hold(),
        ));
        app.world_mut().entity_mut(captor).despawn();

        app.update();

        assert!(
            app.world().get::<CapturedBy>(victim).is_none(),
            "the captor is gone and the hold outlived it"
        );
    }

    ///  NOBODY IS HELD FOREVER, AND STRUGGLING BEATS NOT STRUGGLING.
    ///
    /// An unbounded relationship is a gameplay bug rather than a missing feature.
    ///
    ///  the two halves are one test on purpose. A hold that ended on its
    /// clock but ignored the captive would pass a mash test that only asserted
    /// "it ends"; a hold that freed anybody who touched a button would pass a
    /// timeout test that only asserted "it ends". Measuring BOTH escapes against
    /// each other is what pins that the captive's input did the work.
    #[test]
    fn a_hold_ends_on_its_own_clock_and_sooner_when_the_captive_struggles() {
        let mut ticks_to_free = Vec::new();
        for struggling in [false, true] {
            let mut app = App::new();
            let mut time = ambition_time::WorldTime::default();
            time.set_sim_dt(1.0 / 60.0);
            time.set_wall_dt(1.0 / 60.0);
            app.insert_resource(time);
            app.add_message::<ambition_sfx::OwnedSfxMessage>();
            app.add_systems(Update, (sample_capture_escape, tick_capture_holds).chain());
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            app.world_mut().entity_mut(victim).insert((
                ambition_characters::control::ControlHolds::only(
                    ambition_characters::control::ControlHold::Relationship,
                ),
                ambition_characters::control::ActorControl(
                    ambition_characters::actor::control::ActorControlFrame::neutral(),
                ),
                CapturedBy {
                    captor,
                    hold_offset_local: ae::Vec2::new(16.0, 0.0),
                    hold_point: None,
                },
                //  the ruleset's half of the hold: without it there is no
                // clock and nothing to mash out of.  built the way acquisition
                // builds it — this app installs no `ResolvedCombatTuning`, so
                // the deadline is the undeclared world's flat hold.
                ambition_characters::smash_hold_state::SmashHoldState::lasting(
                    crate::rules::ResolvedCombatTuning::default().grab_hold_seconds(0),
                ),
            ));

            let mut ticks = 0;
            while app.world().get::<CapturedBy>(victim).is_some() {
                if struggling {
                    // A press this tick. In production the pipeline consumes an
                    // edge once; here the sampler is the only reader, so writing
                    // it fresh each tick IS the mash.
                    app.world_mut()
                        .get_mut::<ambition_characters::control::ActorControl>(victim)
                        .unwrap()
                        .0
                        .melee_pressed = true;
                }
                app.update();
                ticks += 1;
                assert!(
                    ticks < 60 * 30,
                    "thirty seconds in and the hold has not ended — a capture \
                     with no clock is a body taken out of the match"
                );
            }
            assert!(
                app.world()
                    .get::<ambition_characters::control::ControlHolds>(victim)
                    .is_none(),
                "freed and still unable to move: the release did not go through \
                 the one that gives the control claim back"
            );
            ticks_to_free.push(ticks);
        }
        let [waited, struggled] = ticks_to_free[..] else {
            unreachable!()
        };
        assert!(
            struggled < waited,
            "mashing did not shorten the hold at all ({struggled} ticks vs \
             {waited}) — the captive's input never reached the relationship, \
             which is the whole claim the restricted channel makes"
        );
        //  this app installs no `ResolvedCombatTuning`, so the ceiling is the
        // undeclared world's — asked of the same value the system asks, rather
        // than of a constant a reader would have to trust still matches it.
        let ceiling = crate::rules::ResolvedCombatTuning::default().grab_hold_max_seconds;
        assert!(
            waited <= (ceiling * 60.0).ceil() as i32 + 1,
            "the hold outlived its own stated ceiling"
        );
    }

    /// Releasing a capture removes only the relationship hold. Other concurrent
    /// control holds (round break, countdown, KO presentation, etc.) must remain.
    /// The test covers both with and without an additional hold.
    #[test]
    fn a_release_ends_this_holds_claim_and_leaves_the_others() {
        use ambition_characters::control::{ControlHold, ControlHolds};

        for also_held_by_the_stage in [true, false] {
            let mut app = App::new();
            app.add_systems(Update, release_interrupted_captures);
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            let mut holds = ControlHolds::only(ControlHold::Relationship);
            if also_held_by_the_stage {
                holds.claim(ControlHold::Interlude);
            }
            app.world_mut().entity_mut(victim).insert((
                holds,
                surface_state(1.0),
                CapturedBy {
                    captor,
                    hold_offset_local: ae::Vec2::new(16.0, 0.0),
                    hold_point: None,
                },
                //  the ruleset's half of the hold: without it there is no
                // clock and nothing to mash out of.
                fresh_hold(),
            ));
            // The interruption: the captor is hit.
            app.world_mut()
                .get_mut::<ambition_characters::actor::BodyCombat>(captor)
                .unwrap()
                .hitstun_timer = 0.2;

            app.update();

            assert!(
                app.world().get::<CapturedBy>(victim).is_none(),
                "the interrupted capture did not end"
            );
            let still_held = app.world().get::<ControlHolds>(victim).is_some();
            assert_eq!(
                still_held, also_held_by_the_stage,
                "released while the stage was holding it: {also_held_by_the_stage}. \
                 A capture ending must free the body when it was the last \
                 authority, and must NOT free it when another one is still \
                 holding — those are the two halves of releasing only your own \
                 claim."
            );
            assert_eq!(
                app.world().get::<ControlHolds>(victim).copied(),
                also_held_by_the_stage.then(|| ControlHolds::only(ControlHold::Interlude)),
                "the surviving claim set is not what the other authority left"
            );
        }
    }

    ///  A BODY THE REST OF THE LIFECYCLE COULD NOT OPERATE ON IS NOT
    /// CAPTURED.
    #[test]
    fn a_body_the_lifecycle_could_not_operate_on_is_never_captured() {
        for (label, strip_captor) in [("captor", true), ("victim", false)] {
            let mut app = capture_app();
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            app.world_mut()
                .entity_mut(victim)
                .insert(ambition_characters::actor::ActorFaction::Player);
            // Health, because a pummel and a throw both spend it, and a body
            // without it is one no beat after the first could touch.
            let stripped = if strip_captor { captor } else { victim };
            app.world_mut()
                .entity_mut(stripped)
                .remove::<ambition_characters::actor::BodyHealth>();

            app.world_mut().write_message(attempt(captor));
            app.update();

            assert!(
                app.world().get::<CapturedBy>(victim).is_none(),
                "a capture was established with a {label} the lifecycle cannot \
                 operate on — it would be stranded on its first pummel"
            );
        }
    }

    /// A PUMMEL THAT LANDS IS A USE THAT CONNECTED: it marks the move use
    /// that asked for it, and only that one.
    #[test]
    fn a_pummel_that_lands_marks_its_move_use_as_connected() {
        for (claims, expect) in [(true, true), (false, false)] {
            let mut app = App::new();
            app.add_message::<crate::capture::CapturePummelRequested>();
            app.add_message::<crate::HitEvent>();
            app.add_systems(Update, apply_capture_pummels);
            let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            app.world_mut().entity_mut(victim).insert((
                ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health {
                    current: 100,
                    max: 100,
                    invulnerable: Default::default(),
                }).with_policy(ambition_characters::actor::body::DeathPolicy::Unbounded),
                CapturedBy {
                    captor,
                    hold_offset_local: ae::Vec2::new(16.0, 0.0),
                    hold_point: None,
                },
                fresh_hold(),
            ));
            let mut spec = ambition_characters::moveset_prefabs::simple_melee(&Default::default());
            spec.id = "pummel".to_string();
            let mut playback = crate::moveset::MovePlayback::new(std::sync::Arc::new(spec), 1.0);
            playback.instance = 4;
            app.world_mut().entity_mut(captor).insert(playback);
            app.world_mut().write_message(crate::capture::CapturePummelRequested {
                captor,
                damage: 2,
                move_instance: Some(if claims { 4 } else { 5 }),
            });
            app.update();
            let landed = app
                .world()
                .get::<crate::moveset::MovePlayback>(captor)
                .expect("the pummel is still playing")
                .landed_hit;
            assert_eq!(
                landed, expect,
                "claims the playing use = {claims}: a landed pummel marks exactly the use that asked for it"
            );
        }
    }

    ///  A PUMMEL DAMAGES ITS CAPTIVE AND DOES NOT BREAK THE HOLD.
    ///
    /// The one that would catch the whole category error. If a pummel were
    /// routed through the ordinary hit path it would arm `hitstun_timer`,
    /// `release_interrupted_captures` would fire on the next tick, and the
    /// pummel would release the grab it belongs to — a mechanic that destroys
    /// itself on its own first beat. So this runs BOTH systems and asserts the
    /// hold survives, which is the property the shortcut breaks.
    #[test]
    fn a_pummel_damages_the_captive_and_leaves_the_hold_standing() {
        let mut app = App::new();
        app.add_message::<crate::capture::CapturePummelRequested>();
        app.add_message::<crate::HitEvent>();
        app.add_systems(
            Update,
            (apply_capture_pummels, release_interrupted_captures).chain(),
        );
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        for body in [captor, victim] {
            app.world_mut()
                .entity_mut(body)
                .insert(ambition_characters::actor::BodyCombat::default());
        }
        app.world_mut().entity_mut(victim).insert((
            ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health {
                current: 100,
                max: 100,
                invulnerable: Default::default(),
            }).with_policy(ambition_characters::actor::body::DeathPolicy::Unbounded),
            surface_state(1.0),
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            //  the ruleset's half of the hold: without it there is no
            // clock and nothing to mash out of.
            fresh_hold(),
        ));

        for _ in 0..2 {
            app.world_mut()
                .write_message(crate::capture::CapturePummelRequested {
                    captor,
                    damage: 3,
                    move_instance: None,
                });
            app.update();
        }

        // the RELATION survives the pummel, and the COUNT is the ruleset's.
        app.world()
            .get::<CapturedBy>(victim)
            .expect("the pummel released the grab it belongs to");
        let state = app
            .world()
            .get::<ambition_characters::smash_hold_state::SmashHoldState>(victim)
            .expect("a held body carries this ruleset's hold state");
        assert_eq!(
            state.pummels_landed, 2,
            "the hold did not count its pummels"
        );
        assert_eq!(
            app.world()
                .get::<ambition_characters::actor::BodyHealth>(victim)
                .unwrap()
                .damage_taken(),
            6,
            "the percent meter did not advance, so a pummel is free"
        );
        let combat = app
            .world()
            .get::<ambition_characters::actor::BodyCombat>(victim)
            .unwrap();
        assert_eq!(
            (combat.hitstun_timer, combat.recoil_lock_timer),
            (0.0, 0.0),
            "a pummel armed a hit reaction — that is the ordinary hit path, and \
             it is what makes the grab release itself one tick later"
        );
    }

    fn throw_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_message::<crate::capture::CaptureThrowRequested>();
        app.add_message::<crate::HitEvent>();
        app.add_systems(Update, apply_capture_throws);
        let captor = grounded_body(&mut app, "captor", ae::Vec2::ZERO);
        let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
        app.world_mut().entity_mut(victim).insert((
            ae::BodyFlightState::default(),
            ambition_characters::actor::BodyCombat::default(),
            ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health {
                current: 100,
                max: 100,
                invulnerable: Default::default(),
            }).with_policy(ambition_characters::actor::body::DeathPolicy::Unbounded),
            surface_state(1.0),
            ambition_characters::control::ControlHolds::only(
                ambition_characters::control::ControlHold::Relationship,
            ),
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(16.0, 0.0),
                hold_point: None,
            },
            //  the ruleset's half of the hold: without it there is no
            // clock and nothing to mash out of.
            fresh_hold(),
        ));
        (app, captor, victim)
    }

    #[test]
    fn escape_during_windup_stops_the_throw_and_its_repeat_press() {
        use ambition_characters::control::ActorControl;
        use ambition_characters::smash_hold_state::SmashHoldState;
        use ambition_entity_catalog::smash_capture::{author_throw, capture_beat, CaptureThrowParams};
        use crate::moveset::MovePlayback;

        let (mut app, captor, victim) = throw_app();
        app.init_resource::<ambition_time::WorldTime>()
            .add_message::<ambition_sfx::OwnedSfxMessage>()
            .add_systems(Update, tick_capture_holds.before(apply_capture_throws));
        let spec = author_throw(capture_beat("throw", "throw", 0.3), 0.15, CaptureThrowParams {
            damage: 8, knockback: 100.0, knockback_growth: 0.0, launch_dir: (1.0, -1.0),
        });
        let mut press = ambition_characters::actor::control::ActorControlFrame::neutral();
        press.melee_pressed = true;
        app.world_mut().entity_mut(captor).insert((
            MovePlayback::new(spec, 1.0),
            ActorControl(press),
            ae::BodyActionBuffer { attack: 0.1, ..Default::default() },
        ));
        let mut hold = app.world_mut().get_mut::<SmashHoldState>(victim).unwrap();
        hold.mash_credit = hold.escape_seconds;
        app.update();

        let world = app.world();
        assert!(world.get::<CapturedBy>(victim).is_none());
        assert!(world.get::<MovePlayback>(captor).is_none());
        assert!(!world.get::<ActorControl>(captor).unwrap().0.melee_pressed);
        assert_eq!(world.get::<ae::BodyActionBuffer>(captor).unwrap().attack, 0.0);
    }

    fn throw(captor: Entity, growth: f32) -> crate::capture::CaptureThrowRequested {
        crate::capture::CaptureThrowRequested {
            captor,
            damage: 9,
            knockback: 100.0,
            knockback_growth: growth,
            launch_dir: ae::Vec2::new(1.0, -1.0),
            move_instance: None,
        }
    }

    /// A THROW ENDS THE HOLD, HURTS, AND LAUNCHES — in that order.
    ///
    /// All three at once because the order is the mechanic: the damage has to
    /// land before the launch reads the meter, and the release has to land
    /// before the launch arms hitstun (or the interruption rule would do the
    /// releasing a tick later, by accident, through a different path).
    #[test]
    fn a_throw_releases_damages_and_launches_its_captive() {
        let (mut app, captor, victim) = throw_app();
        app.world_mut().write_message(throw(captor, 0.0));
        app.update();

        assert!(
            app.world().get::<CapturedBy>(victim).is_none(),
            "the captive is still held after its own throw"
        );
        assert!(
            app.world()
                .get::<ambition_characters::control::ControlHolds>(victim)
                .is_none(),
            "thrown and still unable to move"
        );
        assert_eq!(
            app.world()
                .get::<ae::ActorSurfaceState>(victim)
                .unwrap()
                .gravity_scale,
            1.0,
            "a throw wrote the captive's authored gravity scale"
        );
        assert_eq!(
            app.world()
                .get::<ambition_characters::actor::BodyHealth>(victim)
                .unwrap()
                .damage_taken(),
            9
        );
        let vel = app.world().get::<ae::BodyKinematics>(victim).unwrap().vel;
        assert!(
            vel.length() > 1.0,
            "the throw did not launch anybody: {vel:?}"
        );
        assert!(
            vel.x > 0.0,
            "the throw sent its victim BEHIND the captor, which is a forward \
             throw pointing the wrong way: {vel:?}"
        );
    }

    /// A THROW IS ON THE AXES OF THE CAPTOR, NOT OF THE CAPTIVE.
    ///
    /// `CaptureThrowRequested::launch_dir` is captor-local: +x the way the
    /// captor faces, +y toward the captor's feet. The throw lowers it with
    /// the captor's facing and frame, and the captive's own frame is not
    /// asked. Each pair of the four gravity directions is an arm, with each
    /// facing. In the 12 pairs that differ, a throw that reads the vector on
    /// the captive's axes fails.
    #[test]
    fn a_throw_launches_on_the_axes_of_the_captor_whatever_the_frame_of_the_captive() {
        const CARDINALS: [ae::Vec2; 4] = [
            ae::Vec2::new(0.0, 1.0),
            ae::Vec2::new(1.0, 0.0),
            ae::Vec2::new(0.0, -1.0),
            ae::Vec2::new(-1.0, 0.0),
        ];
        let framed = |down: ae::Vec2| {
            let mut frame = ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame::default();
            frame.publish_resolved_frame(ae::MotionFrame::from_direction(down, 900.0));
            frame
        };
        let authored = ae::Vec2::new(0.6, -0.8);
        for captor_down in CARDINALS {
            let captor_frame = ae::AccelerationFrame::new(captor_down);
            for captive_down in CARDINALS {
                for facing in [1.0, -1.0] {
                    let (mut app, captor, victim) = throw_app();
                    app.world_mut().entity_mut(captor).insert(framed(captor_down));
                    app.world_mut().entity_mut(victim).insert(framed(captive_down));
                    app.world_mut().get_mut::<ae::BodyKinematics>(captor).unwrap().facing = facing;
                    app.world_mut().write_message(crate::capture::CaptureThrowRequested {
                        launch_dir: authored,
                        ..throw(captor, 0.0)
                    });
                    app.update();
                    let vel = app.world().get::<ae::BodyKinematics>(victim).unwrap().vel;
                    assert!(vel.length() > 1.0, "the fixture threw nobody: {vel:?}");
                    let expected = captor_frame.side * (authored.x * facing) + captor_frame.down * authored.y;
                    assert!(
                        (vel.normalize() - expected).length() < 1e-3,
                        "captor down {captor_down:?} facing {facing}, captive down {captive_down:?}: \
                         thrown along {:?}, the captor's axes give {expected:?}",
                        vel.normalize()
                    );
                }
            }
        }
    }

    /// A THROW GETS THE PERCENT SCALING EVERY OTHER LAUNCHER GETS.
    ///
    /// The proof that this rides the shared knockback law rather than a second
    /// launch engine: the same throw on a hurt body sends it farther. If throws
    /// ever grow their own velocity path, the two numbers become equal and this
    /// goes red.
    #[test]
    fn a_throw_launches_a_damaged_body_farther() {
        let launch_at = |accumulated: i32| {
            let (mut app, captor, victim) = throw_app();
            app.world_mut()
                .get_mut::<ambition_characters::actor::BodyHealth>(victim)
                .unwrap()
                .damage(accumulated);
            app.world_mut().write_message(throw(captor, 4.0));
            app.update();
            app.world()
                .get::<ae::BodyKinematics>(victim)
                .unwrap()
                .vel
                .length()
        };
        let fresh = launch_at(0);
        let hurt = launch_at(80);
        assert!(
            hurt > fresh * 1.2,
            "percent scaling did not reach the throw: fresh {fresh}, hurt {hurt}"
        );
    }

    /// THE RULESET'S PERCENT SCALE REACHES A THROW, AND MOVES ONLY THE PERCENT
    /// TERM.
    ///
    /// `apply_capture_throws` calls the launch law ITSELF rather than going
    /// through the hitbox resolver, so a ruleset knob wired only into the
    /// resolver would silently leave throws on the old curve — and "a throw at
    /// high percent is a kill move" is the sentence that system's own doc
    /// comment leads with. Two readings pin both halves of the law.
    ///
    /// ⛔ THE ZERO-PERCENT READING NEEDS A `damage: 0` THROW. A throw banks its
    /// own damage BEFORE the launch reads the meter, so the ordinary fixture's
    /// victim is already at 9 when the launch law runs and the percent term
    /// is not zero there. Asserting invariance on the ordinary throw would be
    /// asserting something false that happens to be nearly true.
    #[test]
    fn the_ruleset_percent_scale_reaches_a_throw_and_moves_only_the_percent_term() {
        // ⛔ THE REQUEST IS BUILT INSIDE, FROM THIS APP'S OWN CAPTOR. Carrying an
        // `Entity` in from another `App` relies on both worlds handing out the
        // same id, and when they stop doing so `apply_capture_throws` finds no
        // captor, skips the request, and BOTH launches read 0.0 — which passes
        // the equality below vacuously rather than failing.
        let launch = |scale: f32, damage: i32| {
            let (mut app, captor, victim) = throw_app();
            app.insert_resource(crate::rules::ResolvedCombatTuning {
                victim_percent_knockback_scale: scale,
                ..Default::default()
            });
            app.world_mut()
                .write_message(crate::capture::CaptureThrowRequested {
                    damage,
                    ..throw(captor, 4.0)
                });
            app.update();
            app.world()
                .get::<ae::BodyKinematics>(victim)
                .unwrap()
                .vel
                .length()
        };

        // A body with NO accumulated percent: the term the scale multiplies is
        // already zero, so no ruleset can make this throw stronger.
        let flat_at_zero = launch(1.0, 0);
        let steep_at_zero = launch(3.0, 0);
        assert!(
            flat_at_zero > 0.0,
            "the fixture threw nobody, so the equality below would hold for the \
             wrong reason"
        );
        assert_eq!(
            flat_at_zero, steep_at_zero,
            "a percent scale moved a 0% throw — it is scaling the BASE, not the \
             percent term, which makes every poke in the game lethal"
        );

        // The same throw on a body the throw's own damage has put on the meter:
        // now there is a percent term for the scale to ride.
        let flat_when_hurt = launch(1.0, 9);
        let steep_when_hurt = launch(3.0, 9);
        assert!(
            steep_when_hurt > flat_when_hurt,
            "the ruleset's percent scale never reached the throw path: flat \
             {flat_when_hurt}, steep {steep_when_hurt}"
        );
    }

    /// Three throws through `apply_capture_throws`, each one a new use of one
    /// throw move (`MovePlayback::instance` 1, 2, 3). The victim is held again
    /// before each throw, still and with a fresh meter, so only the captor's
    /// stale queue differs between throws. `claims` says whether each request
    /// names the playing use. Returns the damage each throw dealt, the launch
    /// speed after each, and the queue's count for the move at the end.
    fn three_throws_of_one_move(
        rules: crate::rules::ResolvedCombatTuning,
        growth: f32,
        claims: bool,
    ) -> (Vec<i32>, Vec<f32>, u32) {
        let (mut app, captor, victim) = throw_app();
        app.insert_resource(rules);
        let mut spec = ambition_characters::moveset_prefabs::simple_melee(&Default::default());
        spec.id = "throw".to_string();
        let spec = std::sync::Arc::new(spec);
        app.world_mut()
            .entity_mut(captor)
            .insert(crate::stale::BodyStaleMoves::default());
        let (mut dealt, mut launched) = (Vec::new(), Vec::new());
        for instance in 1..=3u32 {
            let mut playback = crate::moveset::MovePlayback::new(spec.clone(), 1.0);
            playback.instance = instance;
            app.world_mut().entity_mut(captor).insert(playback);
            let mut entity = app.world_mut().entity_mut(victim);
            entity.insert((
                CapturedBy {
                    captor,
                    hold_offset_local: ae::Vec2::new(16.0, 0.0),
                    hold_point: None,
                },
                fresh_hold(),
                ambition_characters::actor::BodyCombat::default(),
                ae::BodyFlightState::default(),
                ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health {
                    current: 100,
                    max: 100,
                    invulnerable: Default::default(),
                }).with_policy(ambition_characters::actor::body::DeathPolicy::Unbounded),
            ));
            entity.get_mut::<ae::BodyKinematics>().unwrap().vel = ae::Vec2::ZERO;
            app.world_mut()
                .write_message(crate::capture::CaptureThrowRequested {
                    move_instance: claims.then_some(instance),
                    ..throw(captor, growth)
                });
            app.update();
            dealt.push(
                app.world()
                    .get::<ambition_characters::actor::BodyHealth>(victim)
                    .unwrap()
                    .damage_taken(),
            );
            launched.push(app.world().get::<ae::BodyKinematics>(victim).unwrap().vel.length());
        }
        let recorded = app
            .world()
            .get::<crate::stale::BodyStaleMoves>(captor)
            .unwrap()
            .occurrences(crate::stale::stale_move_hash("throw"));
        (dealt, launched, recorded)
    }

    fn staling() -> crate::rules::ResolvedCombatTuning {
        crate::rules::ResolvedCombatTuning {
            stale_step: 0.1,
            stale_floor: 0.5,
            stale_knockback_influence: 1.0,
            ..Default::default()
        }
    }

    /// A SET THROW STALES ITS DAMAGE AND NOT ITS LAUNCH.
    ///
    /// Q133: set knockback keeps set-knockback semantics. Staling reaches a
    /// launch only through the percent term, and a set throw (growth `0.0`)
    /// has none. Its damage still stales: 9, then 9 x 0.9 = 8.1 -> 8, then
    /// 9 x 0.8 = 7.2 -> 7.
    #[test]
    fn a_set_throw_stales_its_damage_and_not_its_launch() {
        let (stale_dealt, stale_launch, recorded) = three_throws_of_one_move(staling(), 0.0, true);
        let (neutral_dealt, neutral_launch, _) =
            three_throws_of_one_move(Default::default(), 0.0, true);
        assert_eq!(recorded, 3, "the throw road did not record each use");
        assert_eq!(neutral_dealt, vec![9, 9, 9]);
        assert_eq!(stale_dealt, vec![9, 8, 7], "a repeated set throw did not stale its damage");
        assert!(neutral_launch[0] > 0.0, "the fixture threw nobody");
        assert_eq!(
            stale_launch, neutral_launch,
            "staling moved a SET throw's launch, which no percent term can reach"
        );
    }

    /// A THROW THAT NO PLAYING USE CLAIMS IS NOT STALED AND NOT RECORDED.
    ///
    /// The control for the claim. A request without a `move_instance` (a throw
    /// no move authored) must not be charged to the move that happens to be
    /// playing: that re-read is the defect `ActorActionMessage::move_instance`
    /// exists to prevent.
    #[test]
    fn a_throw_that_no_playing_use_claims_is_not_staled_or_recorded() {
        let (dealt, _, recorded) = three_throws_of_one_move(staling(), 4.0, false);
        assert_eq!(recorded, 0, "an unclaimed throw was recorded against the playing move");
        assert_eq!(dealt, vec![9, 9, 9], "an unclaimed throw was staled");
    }

    /// A HURT CAPTOR THROWS FARTHER, AND A SET THROW IS IMMUNE TO IT.
    ///
    /// ⭐ RULED 2026-09-19: for the Smash-like game, follow Smash. An ordinary
    /// scaling throw participates in rage — the victim's percent already
    /// scaled that launch, so without it the fighter behind on stocks is
    /// punished twice by its own damage — and set knockback keeps set-knockback
    /// semantics as in Ultimate.
    ///
    /// ⛔ THE SET ARM IS THE ONE THAT CATCHES THE LAZY FIX. Multiplying the
    /// resolved throw by `rage_scale` unconditionally passes the first
    /// assertion and reintroduces percent dependence into the one launch
    /// authored to have none; only reading BOTH arms off the same ruleset can
    /// tell the two apart.
    ///
    /// ⛔ AND THE CAPTOR IS THE BODY WHOSE METER IS MOVED, not the captive.
    /// Damaging the victim would move the percent term instead and the reading
    /// would be green for the mechanic that already worked.
    #[test]
    fn a_hurt_captor_throws_farther_and_a_set_throw_is_immune() {
        let launch = |captor_damage: i32, growth: f32| {
            let (mut app, captor, victim) = throw_app();
            app.insert_resource(crate::rules::ResolvedCombatTuning {
                rage_per_damage: 0.01,
                rage_max_scale: 2.0,
                ..Default::default()
            });
            app.world_mut()
                .get_mut::<ambition_characters::actor::BodyHealth>(captor)
                .unwrap()
                .damage(captor_damage);
            app.world_mut().write_message(throw(captor, growth));
            app.update();
            app.world()
                .get::<ae::BodyKinematics>(victim)
                .unwrap()
                .vel
                .length()
        };

        let fresh = launch(0, 4.0);
        let raging = launch(60, 4.0);
        assert!(
            fresh > 0.0,
            "the fixture threw nobody, so both arms below would read zero and \
             agree for the wrong reason"
        );
        assert!(
            raging > fresh * 1.5,
            "a captor at 60% threw no harder than a fresh one: fresh {fresh}, \
             raging {raging} — rage never reached the throw road"
        );

        let set_fresh = launch(0, 0.0);
        let set_raging = launch(60, 0.0);
        assert_eq!(
            set_fresh, set_raging,
            "rage moved a SET throw, which is the one launch authored to be the \
             same at every percent on both sides"
        );
    }

    /// A CAPTOR ALREADY HOLDING SOMEBODY TAKES NOBODY ELSE.
    ///
    /// Half of the "one captor, one captive" invariant. Without it a grab whose
    /// window is still live would keep acquiring, and `captive_of` — which
    /// assumes at most one — would start returning whichever the scan reached
    /// first.
    #[test]
    fn a_captor_that_already_holds_somebody_acquires_nobody() {
        let mut app = capture_app();
        let captor = grounded_body(&mut app, "captor", ae::Vec2::new(0.0, 0.0));
        let first = grounded_body(&mut app, "first", ae::Vec2::new(16.0, 0.0));
        let second = grounded_body(&mut app, "second", ae::Vec2::new(17.0, 0.0));
        for body in [first, second] {
            app.world_mut()
                .entity_mut(body)
                .insert(ambition_characters::actor::ActorFaction::Player);
        }
        //  a hold is TWO components: the relation, and this ruleset's half.
        app.world_mut().entity_mut(first).insert((
            CapturedBy {
                captor,
                hold_offset_local: ae::Vec2::new(18.0, 0.0),
                hold_point: None,
            },
            fresh_hold(),
        ));
        app.world_mut().write_message(attempt(captor));
        app.update();
        assert!(
            app.world().get::<CapturedBy>(second).is_none(),
            "a captor holding one body grabbed a second one"
        );
    }

    /// A grab reaches only the captor's own live room (OW1). Two live rooms
    /// share one local frame, so a body at the same place in the other room
    /// is not in reach. Control: the same body in the captor's room is caught.
    #[test]
    fn a_grab_does_not_reach_into_another_live_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
        };
        let caught = |victim_room: LiveRoomInstance| {
            let mut app = capture_app();
            let first = LiveRoomInstance::ACTIVATION;
            app.world_mut().spawn((RoomInstanceRoot, first));
            app.world_mut().spawn((RoomInstanceRoot, first.next()));
            let captor = grounded_body(&mut app, "captor", ae::Vec2::new(0.0, 0.0));
            let victim = grounded_body(&mut app, "victim", ae::Vec2::new(16.0, 0.0));
            app.world_mut().entity_mut(captor).insert(InRoomInstance(first));
            app.world_mut()
                .entity_mut(victim)
                .insert((ambition_characters::actor::ActorFaction::Player, InRoomInstance(victim_room)));
            app.world_mut().write_message(attempt(captor));
            app.update();
            app.world().get::<CapturedBy>(victim).is_some()
        };
        let first = LiveRoomInstance::ACTIVATION;
        assert_eq!(
            (caught(first), caught(first.next())),
            (true, false),
            "(caught in the captor's room, caught in the other live room)"
        );
    }
}

/// A CAPTIVE IS POSED AT TWO POINTS IN A TICK, and they are two different
/// operations: [`maintain_existing_capture_pose`] puts a held body back after
/// integration moved it, and [`finalize_new_capture_pose`] gives a body caught
/// THIS TICK its pose before the tick ends. This is the one rule both apply.
///
/// The same physical mechanism the saddle pin uses —
/// [`constrain_body_pose`](ae::movement::constrain_body_pose) — and deliberately
/// NOT the mount relationship. A rider steers its mount and a captive does not
/// steer its captor; unifying them would make one of those two false.
///
///  velocity follows the CAPTOR's, not `ZERO`. A body released or
/// interrupted mid-carry then inherits the motion of the thing that was carrying
/// it, which is what a person expects to see. Zeroing it would make every
/// release look like the captive hit an invisible wall.
/// A captor, as the hold rule reads it: where it is and faces, its frame, and
/// its rig's pose and feet when a hold rides one of its attachments.
type CaptorPoses<'w, 's> = Query<
    'w,
    's,
    (
        &'static ae::BodyKinematics,
        Option<&'static ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
        Option<&'static crate::body_rig::BodyRigPose>,
        Option<&'static crate::body_rig::RigFeetOffset>,
        Option<&'static ambition_platformer2d_core::BodyGroundState>,
        Option<&'static crate::body_rig::BodyRig>,
    ),
    Without<CapturedBy>,
>;

/// The captives whose pose was admitted, and those whose hold it released.
/// A captive in neither was left where it is: its captor is gone or has no
/// pose of the named point this tick, and its hold stands.
#[derive(Default)]
struct PosedCaptives {
    admitted: Vec<(Entity, Entity, ae::Vec2)>,
    released: Vec<Entity>,
}

fn pose_captives(
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    commands: &mut Commands,
    mut holds: Query<&mut ambition_characters::control::ControlHolds>,
    //  `Without<CapturedBy>` is a SEMANTIC claim, not a borrow trick — though
    // Bevy asking for it is what made the claim explicit. A captive can never be
    // a captor: acquisition refuses a captor already under `ControlHolds`, and
    // every captive carries it, so a chain A-holds-B-holds-C cannot form. The two
    // queries are disjoint because the relationship says they are, and if that
    // ever stops being true this line is where it should be re-argued rather than
    // relaxed into a `ParamSet`.
    captors: CaptorPoses,
    mut captives: Query<(
        Entity,
        &mut CapturedBy,
        &mut ae::BodyKinematics,
        &mut ambition_platformer2d_core::BodyGroundState,
        Option<&mut crate::components::CenteredAabb>,
        Option<&mut ae::SweepSample>,
        Option<&ambition_characters::smash_hold_state::SmashHoldState>,
    )>,
) -> PosedCaptives {
    let mut posed = PosedCaptives::default();
    for (entity, mut held, mut kin, mut ground, aabb, mut sweep, state) in &mut captives {
        let Ok((captor_kin, captor_frame, captor_pose, captor_feet, captor_ground, captor_rig)) = captors.get(held.captor) else {
            // The captor is gone. Releasing is the RELEASE path's job, not this
            // one's — a constraint system that also dissolved relationships
            // would be a second authority on when a capture ends.
            continue;
        };
        let frame = captor_frame
            .map(|f| f.basis())
            .unwrap_or(ae::AccelerationFrame::new(ae::DEFAULT_GRAVITY_DIR));
        // Two parts in two declared bases (body anchors, A1):
        //
        // - the ANCHOR, a point of the captor's body: the attachment its rig
        //   draws THIS tick (its jaw), placed through the captor's own map
        //   (`rig_point_in_world`: rig feet, facing, then its physical scale,
        //   turn and parity, once), as its hurt parts are; with no pose to
        //   ask, the captor's root;
        // - the hold OFFSET from it, gravity-relative by declaration
        //   (`CapturedBy::hold_offset_local`): mirrored by the captor's
        //   facing, then turned into its gravity frame, and never through the
        //   material again.
        //
        // The captive's own anchor is its root, so its root is that point.
        //
        // A NAMED POINT IS NEVER QUIETLY ANOTHER POINT (A2): its slot is used
        // while it still carries the name, rebound when the rig moved it, and
        // a rig that no longer states it (or no rig) ends the hold. With no
        // pose of it this tick the captive is left where it is, rather than
        // put at the captor's root or at last tick's point.
        let anchor = match held.hold_point {
            None => Ok(captor_kin.pos),
            Some(point) => {
                let Some(bound) = captor_rig.and_then(|rig| point.in_rig(&rig.0)) else {
                    release_capture(commands, entity, Some(&mut ground), holds.get_mut(entity).ok().as_deref_mut());
                    posed.released.push(entity);
                    continue;
                };
                if bound != point {
                    held.hold_point = Some(bound);
                }
                // A pose solved from a rig this one replaced is not this
                // tick's pose of it.
                let Some(at) = captor_pose
                    .filter(|pose| captor_rig.is_some_and(|rig| pose.resolved_for(&rig.0)))
                    .and_then(|pose| pose.attachments.get(usize::from(bound.slot)).copied()) else {
                    continue;
                };
                crate::body_landmarks::rig_point_in_world(at, captor_feet, captor_kin)
            }
        };
        let mut offset = held.hold_offset_local;
        if let Some(state) = state.filter(|s| !s.carrying && s.held_for < crate::moveset::REEL_SECONDS) {
            offset += state.reel_delta * (1.0 - state.held_for / crate::moveset::REEL_SECONDS);
        }
        offset.x *= captor_kin.facing;
        let refused = match anchor {
            Ok(anchor) => {
                let desired = ae::BodyKinematics { pos: anchor + frame.to_world(offset), vel: captor_kin.vel, ..*kin };
                poses.constrain(entity, &mut kin, sweep.as_deref_mut(), desired).is_err()
            }
            // A captor whose map cannot be evaluated refuses the hold, as the
            // pose authority's own refusal does.
            Err(_) => true,
        };
        let pos = kin.pos;
        if refused {
            release_capture(commands, entity, Some(&mut ground), holds.get_mut(entity).ok().as_deref_mut());
            posed.released.push(entity);
            continue;
        }
        // Gravity is not written here: the frame resolver reads `CapturedBy`
        // and gives a held body no pull.
        // ⛔⛔ **THE CAPTIVE IS SUPPORTED WHERE ITS CAPTOR IS, AND SAYS SO.** A
        // hold writes the captive's pose every tick, so its contact baseline is
        // reset every tick. `on_ground = false` alone (before 2026-08-22) said
        // "airborne last tick"; `invalidate()` (since) said "unknown", and the
        // kernel resolves unknown by sampling support at the hold pose, which
        // a hold offset lifts a few px off the floor: airborne. The step then
        // put the body on the floor and the kernel reported a LANDING, one
        // `SfxMessage::Land` and one dust puff a tick for the whole grab
        // (MEASURED, app_it smash_reaction_poses::the_sounds_of_a_grab: 46
        // landings in 47 held frames). The baseline is stated: grounded with a
        // grounded captor, airborne with one in the air.
        ground.invalidate();
        if captor_ground.is_some_and(|support| support.on_ground) {
            ground.on_ground = true;
            ground.contact_initialized = true;
        }
        //  the coarse-box mirror moves in the SAME tick, exactly as the mount's
        // does: combat and presentation both read it, and a captive whose damage
        // box stayed where it was grabbed could be hit in mid-air by a strike
        // aimed at the floor.
        if let Some(mut aabb) = aabb {
            aabb.center = pos;
        }
        posed.admitted.push((entity, held.captor, pos));
    }
    posed
}

/// A body ALREADY in somebody's hands, put back after it moved.
///
/// Runs after the bodies integrate, for the reason the mount's own note gives:
/// integration has just moved the captive under its own velocity, and this is
/// the external constraint that gets the last word.
///
/// ⛔ THIS IS NOT THE SAME OPERATION AS [`finalize_new_capture_pose`], and for
/// a long time it was the same *system* registered twice — once here and once
/// after acquisition — with the scheduler asked to hold two indistinguishable
/// instances of one function and idempotence asked to make that mean something.
/// It also made the name unusable as an ordering subject: Bevy refuses to order
/// against a `SystemTypeSet` carrying more than one instance, so every host
/// that installed both panicked on schedule build.
pub fn maintain_existing_capture_pose(
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    commands: Commands,
    holds: Query<&mut ambition_characters::control::ControlHolds>,
    captors: CaptorPoses,
    captives: Query<(
        Entity,
        &mut CapturedBy,
        &mut ae::BodyKinematics,
        &mut ambition_platformer2d_core::BodyGroundState,
        Option<&mut crate::components::CenteredAabb>,
        Option<&mut ae::SweepSample>,
        Option<&ambition_characters::smash_hold_state::SmashHoldState>,
    )>,
) {
    let mut commands = commands;
    pose_captives(poses, &mut commands, holds, captors, captives);
}

/// A body caught THIS TICK, given its pose on the tick it was caught.
///
/// Runs at the end of the capture loop — after acquisition creates the
/// relationship, after the pummel that lands with it, and after the throw, so a
/// body that has just LEFT a hold is not snapped back into it.
///
/// ⭐ Without this the maintenance pass above is the first thing to pose a new
/// captive, and it already ran earlier in this tick: a body grabbed now would
/// hang where it stood until the next frame, one visible frame of a captive
/// standing free inside somebody's grab animation.
pub fn finalize_new_capture_pose(
    poses: ambition_platformer2d_shared_tangle::body::pose::BodyPoseAdmission,
    commands: Commands,
    holds: Query<&mut ambition_characters::control::ControlHolds>,
    captors: CaptorPoses,
    captives: Query<(
        Entity,
        &mut CapturedBy,
        &mut ae::BodyKinematics,
        &mut ambition_platformer2d_core::BodyGroundState,
        Option<&mut crate::components::CenteredAabb>,
        Option<&mut ae::SweepSample>,
        Option<&ambition_characters::smash_hold_state::SmashHoldState>,
    )>,
    caught: Query<(Entity, &CaughtThisTick)>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut sfx: ambition_sfx::BodySfxWriter,
    mut playbacks: Query<&mut crate::moveset::MovePlayback>,
) {
    let mut commands = commands;
    let posed = pose_captives(poses, &mut commands, holds, captors, captives);
    // A catch settles only now, with its first pose admitted (AC3). A refused
    // pose released the hold, and a captor gone or with no pose this tick has
    // not placed it: the captive's budgets, and a hit's launch, hitstun and
    // recoil, stand.
    for (victim, catch) in &caught {
        let mut entity = commands.entity(victim);
        entity.remove::<CaughtThisTick>();
        if let Some(&(_, captor, pos)) = posed.admitted.iter().find(|(body, ..)| *body == victim) {
            // Only the first accepted hold pose makes a grip sound.
            sfx.in_space(ambition_vfx::sfx_space(rooms.of(captor))).write_for(
                captor,
                ambition_sfx::SfxMessage::Play {
                    id: ambition_sfx::ids::PLAYER_LEDGE_GRAB,
                    emitter: pos.into(),
                },
            );
            entity.queue_silenced(settle_admitted_catch(catch.replaces_reaction));
        }
        // The captive's move ends with any hold that stands, posed or left
        // where it is; a hold its pose released never interrupted it.
        if catch.ends_move && !posed.released.contains(&victim) {
            if let Ok(mut playback) = playbacks.get_mut(victim) {
                crate::moveset::cancel_move_playback(&mut commands, victim, &mut playback, crate::moveset::MoveEnd::Interrupted);
            }
        }
    }
}

/// A captor is restricted, not blanked.
///
/// While holding somebody a body may not walk, jump, dodge, shield, blink,
/// special, or shoot — but it MUST still be able to feed an attack press and its
/// direction, because that is how a pummel and a throw are chosen.
///
///  deliberately not `ControlHolds`. A hold means *"normal input
/// does not drive this body"*, and it is what the CAPTIVE gets. A captor still
/// has meaningful agency; it is in a restricted action context, which is a
/// different thing and stays a different thing.
///
///  a future carry relationship may permit locomotion — cargo throws exist in
/// the genre. That is a property of the RELATIONSHIP, so it belongs on whatever
/// component expresses it, not baked in here.
/// Take the weight: turn an ordinary hold into a carry.
///
/// ⛔⛔ IT DOES NOT RELEASE, and that is the entire difference between this and
/// `apply_capture_throws` beside it. The relationship survives; two of its terms
/// change — where the captive rides, and whether its captor may walk.
///
/// ⚠ A CARRY REQUEST WITH NO HOLD DOES NOTHING, silently. The move that emits it
/// is only reachable from inside a capture (it is a throw-slot beat), so
/// "captor holds nobody" here means the hold ended on the same tick the beat
/// fired — a race the release path already won, and the honest resolution is
/// that the release wins.
pub fn apply_capture_carries(
    mut requests: ReplayMessageReader<crate::capture::CaptureCarryRequested>,
    mut captives: Query<(&mut CapturedBy, &mut ambition_characters::smash_hold_state::SmashHoldState)>,
) {
    for request in requests.read() {
        for (mut held, mut hold) in &mut captives {
            if held.captor != request.captor {
                continue;
            }
            held.hold_offset_local = request.hold_offset;
            held.hold_point = request.hold_point;
            hold.carrying = true;
            hold.roll_degrees = request.roll_degrees;
        }
    }
}

pub fn restrict_captor_control(
    captives: Query<(
        &CapturedBy,
        Option<&ambition_characters::smash_hold_state::SmashHoldState>,
    )>,
    mut captors: Query<(Entity, &mut ambition_characters::control::ActorControl, Option<&crate::moveset::MovePlayback>)>,
) {
    // ⭐⭐ TWO SETS, NOT ONE, because a carry is a hold that restricts LESS. The
    // generic relation says nothing about locomotion; the ruleset's half does,
    // and a hold with no ruleset row (a game with no throw vocabulary) is
    // correctly absent from the carrying set and pins its captor as before.
    let mut holding: std::collections::BTreeSet<Entity> = std::collections::BTreeSet::new();
    let mut carrying: std::collections::BTreeSet<Entity> = std::collections::BTreeSet::new();
    for (held, hold) in &captives {
        holding.insert(held.captor);
        if hold.is_some_and(|hold| hold.carrying) {
            carrying.insert(held.captor);
        }
    }
    if holding.is_empty() {
        return;
    }
    for (entity, mut control, playback) in &mut captors {
        if !holding.contains(&entity) {
            continue;
        }
        let frame = &mut control.0;
        // ⛔ THE ONE THING A CARRY BUYS, and it is deliberately only walking.
        // Every other channel below is still stripped — a carrying captor may
        // not jump, shield, special or grab again. ⇒ Carrying somebody off the
        // stage is therefore a WALK to the ledge and not a leap, which keeps the
        // move a repositioning tool rather than an instant KO, and turning the
        // jump back on later is one line here rather than a redesign.
        if !carrying.contains(&entity) || playback.is_some_and(|p| p.motion_scale_now() == 0.0) {
            // A back throw uses the direction opposite the grip. A turn
            // would move the captive across the body before release.
            frame.facing = 0.0;
            frame.locomotion = ae::LocalAxes::ZERO;
            frame.velocity_target = ae::WorldVec2(ae::Vec2::ZERO);
        }
        frame.jump_pressed = false;
        frame.jump_held = false;
        frame.jump_released = false;
        frame.burst_pressed = false;
        frame.blink_pressed = false;
        frame.blink_held = false;
        frame.blink_released = false;
        frame.special_pressed = false;
        frame.shield_held = false;
        frame.fire = None;
        frame.projectile_pressed = false;
        frame.projectile_held = false;
        frame.projectile_released = false;
        frame.fly_toggle_pressed = false;
        frame.fast_fall_pressed = false;
        frame.interact_pressed = false;
        //  a second grab while already holding somebody is not a thing.
        frame.grab_pressed = false;
        //  PRESERVED: `melee_pressed`, `melee_held`, `melee_released` and
        // `attack_axis`. Those four ARE the capture-context vocabulary — strip
        // them and a captor can hold a body and do nothing to it forever.
    }
}

/// THE one release. Every path out of a capture goes through it.
///
/// Making that impossible is the entire reason this is a function rather than three lines
/// repeated at each exit.
///
///  this is also what makes escape cheap. Mash-to-escape, when it lands,
/// is another caller: it decides WHEN, and this decides what release means.
pub fn release_capture(
    commands: &mut Commands,
    victim: Entity,
    ground: Option<&mut ambition_platformer2d_core::BodyGroundState>,
    holds: Option<&mut ambition_characters::control::ControlHolds>,
) {
    commands.entity(victim).try_remove::<(CapturedBy, CaughtThisTick)>();
    //  ONLY the hold this relationship claimed. The body may be held by a
    // ruleset's KO freeze at the same time — the throw that ends the grab does
    // not end the fight's hold on the fighter it just threw.
    ambition_characters::control::release_control_hold(
        commands,
        victim,
        holds,
        ambition_characters::control::ControlHold::Relationship,
    );
    // Only capture's pose claim: a ride or a transit holding the same body
    // keeps its own.
    ae::release_pose_hold(commands, victim, ae::PoseHold::Capture);
    // ⭐ GRAVITY NEEDS NO RESTORE. The hold never wrote the captive's scale:
    // the frame resolver gives a body with `CapturedBy` no pull, so removing
    // the relation above is what gives gravity back, at the body's own
    // authored scale.
    // ⭐⭐ **A RELEASED BODY RE-ENTERS PLAY AIRBORNE**, and `apply_capture_throws`
    // depends on it in writing: *"a thrown body is AIRBORNE by construction — the
    // hold suspended its gravity and the release hands it back"*.
    //
    // ⛔⛔ that used to hold BY ACCIDENT. The hold wrote `on_ground = false` and
    // left the contact baseline standing, so a released body inherited "airborne"
    // as a believed fact. The hold now `invalidate()`s instead — it must, or the
    // kernel manufactures a landing every tick — and an invalidated baseline is
    // re-sampled at the hold POSE, which is at the captor's own height and
    // therefore usually ON THE FLOOR. A throw off a grounded captor came out
    // GROUNDED, and a ground launch is not a launch.
    //
    // So the fact the throw needs is stated where the body re-enters play, rather
    // than left as a residue of how the hold spelled its constraint. Its landing
    // is then a REAL one — a single transition when it comes down, which is the
    // whole difference from the per-tick loop.
    if let Some(ground) = ground {
        ground.on_ground = false;
        ground.contact_initialized = true;
    }
}

/// Release each hold whose captor and captive a crossing separates (REL3):
/// one end is in `members`, the other stays. A hold does not reach between
/// rooms, and capture carries no custody edge, so the crossing's own
/// accepted cut ends it through [`release_capture`], the one release.
/// Release `victim` from `captor` once this system's earlier commands have
/// applied (REL5): a hold granted by the same pass is a queued relation and a
/// queued control claim, which a release that reads the current world misses.
/// It does nothing if the victim is not then held by that captor.
pub fn release_capture_when_applied(commands: &mut Commands, captor: Entity, victim: Entity) {
    commands.queue(move |world: &mut World| {
        if world.get::<CapturedBy>(victim).is_none_or(|held| held.captor != captor) {
            return;
        }
        let mut state = bevy::ecs::system::SystemState::<(
            Commands,
            Query<&mut ambition_platformer2d_core::BodyGroundState>,
            Query<&mut ambition_characters::control::ControlHolds>,
        )>::new(world);
        let (mut commands, mut grounds, mut holds) = state.get_mut(world).expect("release readers are installed");
        let mut ground = grounds.get_mut(victim).ok();
        let mut held = holds.get_mut(victim).ok();
        release_capture(&mut commands, victim, ground.as_deref_mut(), held.as_deref_mut());
        state.apply(world);
    });
}

pub fn release_separated_captures(world: &mut World, members: &std::collections::BTreeSet<Entity>) {
    let split: Vec<Entity> = world
        .query::<(Entity, &CapturedBy)>()
        .iter(world)
        .filter(|(victim, held)| members.contains(victim) != members.contains(&held.captor))
        .map(|(victim, _)| victim)
        .collect();
    if split.is_empty() { return; }
    let mut state = bevy::ecs::system::SystemState::<(
        Commands,
        Query<&mut ambition_platformer2d_core::BodyGroundState>,
        Query<&mut ambition_characters::control::ControlHolds>,
    )>::new(world);
    let (mut commands, mut grounds, mut holds) = state.get_mut(world).expect("release readers are installed");
    for victim in split {
        let mut ground = grounds.get_mut(victim).ok();
        let mut held = holds.get_mut(victim).ok();
        release_capture(&mut commands, victim, ground.as_deref_mut(), held.as_deref_mut());
    }
    state.apply(world);
}

/// A capture ends when either body takes a real hit, or the captor stops
/// existing.
///
/// The interruption is the hit reaction the engine already agreed happened.
///
///  hitstop alone does NOT break it. A pummel may deliberately produce a
/// little hitstop while preserving the hold; breaking on that would make the
/// mechanic destroy itself on its own second beat.
///
///  EXISTENCE IS ASKED OF THE WORLD, NEVER INFERRED FROM A COMPONENT. This read
/// `combat.get(captor).is_err()` and called that "the captor is gone". It is not: it is "the
/// captor has no combat state", and the two answers differ for every body that is alive without
/// one. `bodies` answers only the existence question, and answers nothing else.
pub fn release_interrupted_captures(
    mut commands: Commands,
    captives: Query<(Entity, &CapturedBy)>,
    bodies: Query<Option<&ambition_characters::actor::BodyHealth>>,
    combat: Query<&ambition_characters::actor::BodyCombat>,
    mut grounds: Query<&mut ambition_platformer2d_core::BodyGroundState>,
    mut holds: Query<&mut ambition_characters::control::ControlHolds>,
) {
    let reacted = |body: Entity| combat.get(body).is_ok_and(|c| c.is_knocked());
    for (victim, held) in &captives {
        // A lethal pummel has no knockback. Death still ends the hold.
        let gone = |body| !bodies.get(body).is_ok_and(|health| health.is_none_or(|h| h.alive()));
        if !(gone(held.captor) || gone(victim) || reacted(victim) || reacted(held.captor)) {
            continue;
        }
        let mut ground = grounds.get_mut(victim).ok();
        let mut held_by = holds.get_mut(victim).ok();
        release_capture(
            &mut commands,
            victim,
            ground.as_deref_mut(),
            held_by.as_deref_mut(),
        );
    }
}

/// Return the meter for this launch. A percent match has no HP loss.
/// In an HP fight, the receiver owns damage limits and death. Use a copy
/// to include this throw in the launch before the receiver runs.
fn capture_damage(
    hits: &mut MessageWriter<crate::HitEvent>,
    damaged: &mut Option<MessageWriter<super::CaptureDamaged>>,
    captor: Entity,
    victim: Entity,
    kin: &ae::BodyKinematics,
    health: &mut ambition_characters::actor::BodyHealth,
    damage: i32,
    instance: Option<u32>,
) -> i32 {
    if !health.policy().kills_at_max() {
        let before = health.damage_taken();
        health.damage(damage);
        let dealt = health.damage_taken() - before;
        if let Some(damaged) = damaged.as_mut().filter(|_| dealt > 0) {
            damaged.write(super::CaptureDamaged { captor, victim, damage: dealt });
        }
        return health.damage_taken();
    }
    hits.write(crate::HitEvent {
        origin: None,
        properties: Default::default(),
        contact: None,
        volume: kin.aabb().into(),
        pieces: vec![],
        damage,
        source: crate::HitSource::Melee,
        attacker: Some(captor),
        room: None,
        target: crate::HitTarget::Body(victim),
        mode: crate::HitMode::Capture,
        knockback: None,
        status: None,
        ignored_targets: vec![],
        strike_sfx: None,
        attacker_move_instance: instance,
    });
    let mut projected = *health;
    projected.damage(damage);
    projected.damage_taken()
}

/// A pummel keeps the hold until release, interruption, or death.
pub fn apply_capture_pummels(
    mut hits: MessageWriter<crate::HitEvent>,
    mut damaged: Option<MessageWriter<super::CaptureDamaged>>,
    mut requests: ReplayMessageReader<crate::capture::CapturePummelRequested>,
    mut captives: Query<(
        &CapturedBy,
        Entity,
        &ae::BodyKinematics,
        &mut ambition_characters::smash_hold_state::SmashHoldState,
        &mut ambition_characters::actor::BodyHealth,
        Option<&mut ambition_characters::actor::BodyAnimFacts>,
    )>,
    // The captor's own move use, so a pummel that lands is a use that
    // CONNECTED — the same flag a strike, a catch and a throw set. Without it
    // every pummel read as a whiff to the brain's own `landed` (which then
    // refused the pummel for its refusal window) and to `match-report`.
    mut playbacks: Query<&mut crate::moveset::MovePlayback>,
) {
    for request in requests.read() {
        // The captor names itself; the victim comes from the relationship. A
        // pummel cannot miss, because acquisition already decided who it hits.
        let Some((_, victim, kin, mut state, mut health, anim)) = captives
            .iter_mut()
            .find(|(held, ..)| held.captor == request.captor)
        else {
            continue;
        };
        if let Some(mut facts) = anim {
            facts.capture_reaction = Some((ambition_characters::actor::body::CaptureReaction::Pummel, 0.0));
        }
        capture_damage(
            &mut hits, &mut damaged, request.captor, victim, kin, &mut health, request.damage, request.move_instance,
        );
        // Saturating: a hold long enough to overflow a u8 has other problems,
        // and wrapping to zero would tell a CPU policy the hold just started.
        //
        //  the count is the RULESET's, not the relation's: "how many pummels"
        // is a question only a game with pummels can ask.
        state.pummels_landed = state.pummels_landed.saturating_add(1);
        if let (Ok(mut pb), Some(instance)) =
            (playbacks.get_mut(request.captor), request.move_instance)
        {
            if pb.instance == instance {
                pb.landed_hit = true;
            }
        }
    }
}

/// Apply an authored throw in dependency order: damage, release, then launch.
/// Damage contributes to the launch's percent scaling; release must happen before
/// hitstun is armed. The launch uses the ordinary `HitKnockback` reaction path so
/// throws inherit weight, DI, gravity, carried momentum, hitstun, and hitstop.
pub fn apply_capture_throws(
    mut hits: MessageWriter<crate::HitEvent>,
    mut commands: Commands,
    mut damaged: Option<MessageWriter<super::CaptureDamaged>>,
    mut requests: ReplayMessageReader<crate::capture::CaptureThrowRequested>,
    // ⭐ THE CAPTOR'S OWN METER, FOR RAGE. A throw is the one launch in the
    // game whose attacker is not reachable from a hitbox entity, so the health
    // it rages from has to be queried beside the facing it throws along.
    // Optional because a composition can throw without a health pool.
    //
    // The captor's playing move and its stale queue, for STALING: the throw
    // stales the throw move, as a landing stales the move that landed.
    mut captors: Query<
        (
            &ae::BodyKinematics,
            Option<&ambition_characters::actor::BodyHealth>,
            Option<&mut crate::moveset::MovePlayback>,
            Option<&mut crate::stale::BodyStaleMoves>,
        ),
        Without<CapturedBy>,
    >,
    mut captives: Query<(
        Entity,
        &CapturedBy,
        &mut ae::BodyKinematics,
        &mut ae::BodyFlightState,
        &mut ambition_characters::actor::BodyCombat,
        &mut ambition_characters::actor::BodyHealth,
        &mut ambition_platformer2d_core::BodyGroundState,
        Option<&crate::components::CombatTuning>,
        Option<&mut ambition_characters::control::ControlHolds>,
        // ⭐ THE AIR BUDGET A THROW GIVES BACK. A thrown fighter is airborne by
        // construction and has to recover from where the captor put it, so it
        // owes the same refresh any other hit does — see `AirBudget` and D203.
        &mut ae::BodyDodgeState,
    )>,
    gravity: Query<&ambition_platformer2d_shared_tangle::frame_env::ResolvedMotionFrame>,
    feel: Option<Res<crate::feel::FeelTuning>>,
    // ⭐ A THROW OBEYS THE SAME PERCENT CURVE AS A SWING. This road calls
    // `ambition_entity_catalog::launch::launch_speed` itself rather than going
    // through the hitbox resolver, so a ruleset knob wired only into the
    // resolver would leave throws on the OLD curve — and "a throw at high percent is a kill move" is the one
    // sentence this system's own doc comment leads with. Optional because a
    // composition without the rules projection still throws. The rules of the
    // captor's own live room.
    room_rules: crate::rules::CombatTuningOf,
) {
    let feel = feel.map(|f| *f).unwrap_or_default();
    // `1.0` is the law as first written, and also exactly what
    // `ResolvedCombatTuning::default()` carries — an undeclared world is flat
    // anyway, so the percent term is zero there whatever this says.
    // ⛔ THE WHOLE RESOLVED TUNING IS KEPT, NOT JUST THE PERCENT KNOB. Rage
    // needs `rage_per_damage` and `rage_max_scale` too, and projecting one
    // field out here is how the percent curve came to be wired into the
    // resolver and not into throws in the first place.
    // The holds this pass has already ended (REL5). `release_capture` only
    // queues the relation's removal, so a second throw of one hold in the same
    // invocation still reads the committed `CapturedBy`, and it damaged and
    // launched the captive again. A hold is taken once.
    let mut ended = std::collections::BTreeSet::new();
    for request in requests.read() {
        let rules = room_rules.of(request.captor).unwrap_or_default();
        let percent_scale = rules.victim_percent_knockback_scale;
        let Some((
            victim,
            _,
            mut kin,
            mut flight,
            mut combat,
            mut health,
            mut ground,
            tuning,
            mut holds,
            mut dodge,
        )) = captives
            .iter_mut()
            .find(|(captive, held, ..)| held.captor == request.captor && !ended.contains(captive))
        else {
            continue;
        };
        let Ok((captor_kin, captor_health, playback, queue)) = captors.get_mut(request.captor) else {
            continue;
        };
        ended.insert(victim);
        let captor_kin = *captor_kin;
        let captor_damage_taken = captor_health.map(|h| h.damage_taken()).unwrap_or(0);

        // 0. STALING. The throw is a use of the move that asked for it, so it
        //    reads and records that move's stale count, by the same law and on
        //    the same edge as a landing on the hitbox road. The playback must
        //    still be the use that asked (`move_instance`); a throw that no
        //    move authored, or whose move has ended, stales nothing.
        let mut stale = 1.0;
        if let (Some(mut pb), Some(instance)) = (playback, request.move_instance) {
            if pb.instance == instance {
                let hash = crate::stale::stale_move_hash(&pb.spec.id);
                if let Some(mut queue) = queue {
                    stale = rules.stale_scale(queue.occurrences(hash));
                    if !pb.landed_hit {
                        queue.record(hash);
                    }
                }
                // A throw that executes is a use that connected.
                pb.landed_hit = true;
            }
        }
        let damage = crate::hitbox::staled_damage(request.damage, stale);

        // 1. Damage first: the meter this throw adds counts toward its own
        //    launch, which is what makes a throw at high percent a kill move.
        let victim_damage = capture_damage(
            &mut hits, &mut damaged, request.captor, victim, &kin, &mut health, damage, request.move_instance,
        );

        // 2. The hold ends. Through the ONE release, so gravity and the control
        //    projection come back with it.
        release_capture(
            &mut commands,
            victim,
            Some(&mut ground),
            holds.as_deref_mut(),
        );

        // 3. An ordinary launch on a body that is now ordinary.
        let weight = tuning.map(|t| t.weight).unwrap_or(1.0);
        // ⭐⭐ A THROW RAGES LIKE A SWING — RULED 2026-09-19, and it is the same
        // mirror argument the hitbox road's rage comment makes: the victim's
        // percent already scaled this launch, so without rage the fighter
        // behind on stocks is punished twice by its own damage. ⛔ EXCEPT A SET
        // THROW, which declines rage for the reason any set launch does — the
        // law below short-circuits on the authored growth and hands back the
        // base untouched.
        //
        // ⛔⛤ **AND THE GROWTH-BASE CURVE IS `IDENTITY` HERE, WHICH IS A
        // DIVERGENCE FROM THE SWING ROAD AND IS STATED RATHER THAN HIDDEN.**
        // This road never applied it: before the shared law it simply did not
        // multiply, and the omission looked like an absence of code rather than
        // a decision. A declared `GrowthBaseCurve` steepens a big-`base`
        // VOLUME's percent term and leaves a big-`base` THROW's alone.
        //
        // ⚠ THE DIVERGENCE IS LATENT, NOT LIVE: no shipped ruleset declares a
        // curve today (the smash stage ran `48 / 0.25 / 1.40` and retired it),
        // so every world resolves this argument to identity anyway and passing
        // the constant keeps today's numbers to the byte. What it costs is a
        // trap for whoever declares the next one — which is why the question
        // is in the signature rather than in an absence of code.
        let magnitude = ambition_entity_catalog::launch::launch_speed(
            request.knockback,
            // ⭐ ALWAYS `Some`, BECAUSE A THROW'S GROWTH IS NOT OPTIONAL.
            // `CaptureThrowParams::knockback_growth` is a bare `f32` — every
            // throw in the game states its own — so the ruleset's fallback
            // road does not exist here and `0.0` means FIXED, exactly as it
            // does for a volume that authors `Some(0.0)`.
            Some(request.knockback_growth),
            ambition_entity_catalog::launch::LaunchConditions {
                victim_damage,
                victim_weight: weight,
                // A stale throw keeps its base and loses part of its percent
                // term, as a stale landing does on the hitbox road.
                growth_scale: percent_scale * rules.knockback_stale_scale(stale),
                growth_base: ambition_entity_catalog::launch::GrowthBaseCurve::IDENTITY,
                // Unreachable for the same reason: the fallback only applies
                // to an authoring that declines to state a growth.
                ruleset_growth: 0.0,
                rage: rules.rage_scale(captor_damage_taken),
                // A throw is a hit, and is thrown as hard as one.
                base_scale: rules.base_knockback_scale,
            },
        );
        let knockback = ae::hit_response::HitKnockback {
            // A throw is a hit: it stuns.
            reaction: ae::hit_response::HitReaction::Strike,
            // The captor's facing decides which way "forward" points, exactly as
            // it does for the hold anchor — a throw follows the hands.
            dir: captor_kin.facing,
            magnitude: ae::hit_response::HitKnockbackMagnitude::LaunchSpeed(magnitude),
            source_pos: captor_kin.pos,
            impact_pos: kin.pos,
            // The throw is written on the CAPTOR's axes, and it is lowered
            // here, where the captor is: its facing and its own frame. The
            // captive's frame is not asked. A captor and a captive in two
            // gravity frames did not agree about "up" when the captive's
            // reaction read this vector on the captive's axes.
            launch_dir: Some(ae::hit_response::WorldLaunchDir::from_source_local(
                request.launch_dir,
                captor_kin.facing,
                gravity
                    .get(request.captor)
                    .map(|frame| frame.down())
                    .unwrap_or(ae::DEFAULT_GRAVITY_DIR),
            )),
            follow: None,
            guard: Default::default(),
        };
        let gravity_dir = gravity
            .get(victim)
            .map(|frame| frame.down())
            .unwrap_or(ae::DEFAULT_GRAVITY_DIR);
        let pos = kin.pos;
        let facing = kin.facing;
        let material = kin.material;
        crate::hit_reaction::apply_body_hit_reaction(
            &mut kin.vel,
            &mut flight,
            &mut combat,
            pos,
            facing,
            gravity_dir,
            false,
            Some(&knockback),
            // The throw's own damage, which is the term the freeze is computed
            // from — the same value applied to the meter above.
            damage, Default::default(), None,
            //  no DI on a throw's release frame: the captive had no control to
            // hold. Smash DI on throws is a real mechanic and it belongs with
            // the escape work, where a captive's restricted input channel exists.
            ae::Vec2::ZERO,
            //  a thrown body is AIRBORNE by construction — the hold suspended
            // its gravity and the release hands it back — so a downward throw is
            // eligible for the meteor lock exactly like a spike is.  and it is
            // not crouching: a captive has no stance of its own, and letting a
            // thrown body crouch-cancel its own throw would refund the captor
            // the only beat a grab is paid for. Its launch is in its own units.
            crate::hit_reaction::VictimStance { material, ..Default::default() },
            // ⛔ THE JUMP IS NOT THE THROW'S TO GIVE — the CATCH already gave
            // it, at `acquire_captures`. A throw hands over what an ordinary hit
            // hands over, and nothing more.
            Some(&mut dodge),
            // ⛔ NO JUMP STATE THREADED HERE, and the reason is the same as the
            // comment above: the CATCH already re-seated this body. A captive
            // cannot be mid-recovery, so there is no helpless episode for the
            // throw to end.
            None,
            // A captive is not holding an edge: the hold suspended its gravity
            // and pinned it to the captor.
            None,
            feel,
        );
    }
}


// ---------------------------------------------------------------------------
// AUTHORED CAPTURE EFFECTS -> TYPED CAPTURE REQUESTS
//
// ⛔⛔ **THIS LIVED IN `ambition_demo_smash` AND THE MECHANIC DOES NOT.** Measured
// 2026-09-10 while answering GPT review #9, by state and behaviour ownership
// rather than by where the request types happened to sit:
//
//   * STATE — `CapturedBy`, the component holding who has whom: this crate.
//   * BEHAVIOUR — acquire, escape sampling, throw edge, hold ticking, pose,
//     carries, captor control restriction, release, interruption, pummels:
//     TWELVE systems, all in `crate::capture::systems`.
//   * VOCABULARY — `CAPTURE_ATTEMPT`/`_CARRY`/`_PUMMEL`/`_THROW` and their param
//     structs: `ambition_entity_catalog::smash_capture`, also engine-side.
//   * TRANSLATION — one function, in the game.
//
// ⚠ THE OLD MODULE ARGUED FOR THE SPLIT and the argument does not survive its
// own premises. It said "a ruleset knows what its own authored strings mean, and
// a body runtime knows how to hold and launch a body" — but the strings are
// ENGINE CONSTANTS, and every arm of this function is a field-for-field
// `hydrate -> write` with no ruleset policy in it at all. There is no Smash
// decision here to protect.
//
// ⭐ WHAT IT COST TO LEAVE IT THERE: `mary_o` authors `smash.capture_*` on her
// grab, pummel and four throws. Any composition that does NOT mount the Smash
// demo installed no translator, so those six moves played and did nothing —
// silently, until A11's admission pass refused them. Moving the translation is
// what makes them work everywhere combat is composed, rather than everywhere
// Smash happens to be.
// ---------------------------------------------------------------------------
/// Translate this tick's authored capture effects into typed runtime requests.
pub fn translate_authored_capture_effects(
    mut actions: ReplayMessageReader<ambition_characters::brain::ActorActionMessage>,
    mut attempts: MessageWriter<super::CaptureAttemptRequested>,
    mut pummels: MessageWriter<super::CapturePummelRequested>,
    mut throws: MessageWriter<super::CaptureThrowRequested>,
    mut carries: MessageWriter<super::CaptureCarryRequested>,
) {
    for message in actions.read() {
        let ambition_characters::brain::action_set::ActionRequest::Special { spec, params } = &message.request else {
            continue;
        };
        // irrefutable today, and destructured anyway. `SpecialActionSpec`
        // has exactly one variant since the per-boss variants collapsed onto the
        // keyed effect seam. Naming it means the day a second variant arrives,
        // this becomes a compile error at the one place that has to decide
        // whether the new kind can carry a capture — rather than a silent
        // fall-through that stops recognising grabs.
        let ambition_characters::brain::action_set::SpecialActionSpec::Special(key) = spec;
        match key.as_str() {
            ambition_entity_catalog::smash_capture::CAPTURE_ATTEMPT => {
                // This hydration error is reported at use time. The
                // `ParamSchemaRegistry` is not installed by the shipped
                // host, so do not assume invalid capture params were
                // rejected during startup.
                match params.hydrate::<ambition_entity_catalog::smash_capture::CaptureAttemptParams>() {
                    Ok(p) => attempts.write(CaptureAttemptRequested::from_params(
                        message.actor, message.move_instance, p,
                    )),
                    Err(err) => {
                        warn!("smash capture attempt params did not hydrate: {err}");
                        continue;
                    }
                };
            }
            ambition_entity_catalog::smash_capture::CAPTURE_PUMMEL => match params.hydrate::<ambition_entity_catalog::smash_capture::CapturePummelParams>() {
                Ok(p) => {
                    pummels.write(super::CapturePummelRequested {
                        captor: message.actor,
                        damage: p.damage,
                        move_instance: message.move_instance,
                    });
                }
                Err(err) => warn!("smash pummel params did not hydrate: {err}"),
            },
            ambition_entity_catalog::smash_capture::CAPTURE_THROW => match params.hydrate::<ambition_entity_catalog::smash_capture::CaptureThrowParams>() {
                Ok(p) => {
                    throws.write(super::CaptureThrowRequested {
                        captor: message.actor,
                        damage: p.damage,
                        knockback: p.knockback,
                        knockback_growth: p.knockback_growth,
                        launch_dir: ambition_platformer2d_core::Vec2::new(p.launch_dir.0, p.launch_dir.1),
                        move_instance: message.move_instance,
                    });
                }
                Err(err) => warn!("smash throw params did not hydrate: {err}"),
            },
            ambition_entity_catalog::smash_capture::CAPTURE_CARRY => match params.hydrate::<ambition_entity_catalog::smash_capture::CaptureCarryParams>() {
                Ok(p) => {
                    carries.write(super::CaptureCarryRequested {
                        roll_degrees: p.roll_degrees,
                        captor: message.actor,
                        hold_offset: ambition_platformer2d_core::Vec2::new(p.hold_offset.0, p.hold_offset.1),
                        // A fighter's carry authors its hold from its position.
                        hold_point: None,
                    });
                }
                Err(err) => warn!("smash carry params did not hydrate: {err}"),
            },
            _ => continue,
        }
    }
}


