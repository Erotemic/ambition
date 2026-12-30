//! The per-frame boss tick: the pattern's situation before brains decide, the
//! fire intent after, and the main ECS boss update (`update_ecs_bosses`).

// Named imports, not a glob, so the dependencies are visible to grep.
use ambition_combat::components::BossPhase;
use ambition_platformer2d_core as ae;
use ambition_time::WorldTime;
use bevy::prelude::{Query, Res, With};

use ambition_characters::brain::{BossAttackIntent, BossAttackState, Brain, StateMachineCfg};
use ambition_platformer2d_core::AabbExt;
use ambition_platformer2d_shared_tangle::lifecycle::FeatureSimEntity;
use bevy::prelude::{Commands, Entity, Has};
use crate::clusters::ConductedSequence;

/// Start the moveset entry named by the boss's current attack intent.
///
/// Geometry and special strikes both use the shared moveset runtime: geometry
/// moves publish hit volumes, while sustained effect windows dispatch content
/// techniques. `Without<MovePlayback>` prevents retrigger during the authored
/// window. A driven boss is not here: its presses start its moves through
/// `trigger_moveset_moves` (`bind_possessed_verbs`), and its attacks carry the
/// possessor's effective faction.
pub fn trigger_boss_attack_moves(
    mut commands: Commands,
    world_time: Res<WorldTime>,
    // At each boss's own room's pace (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    // A separate query, not a column in `bosses` (like
    // `trigger_moveset_moves`): `MoveOccurrence` is in no other query here, so
    // a read-only lookup cannot alias, and `bosses` is near the engine's tuple
    // width limit.
    occurrences: Query<&ambition_combat::moveset::MoveOccurrence>,
    // The body's reaction and guard locks (ACT1), read by entity for the same
    // reason as the occurrence above.
    locks: Query<(
        &ambition_characters::actor::BodyCombat,
        Option<&ambition_platformer2d_core::BodyShieldState>,
    )>,
    mut bosses: Query<
        (
            Entity,
            &BossAttackIntent,
            &ambition_combat::moveset::ActorMoveset,
            (
                &ambition_platformer2d_core::BodyKinematics,
                Has<ambition_platformer2d_core::Unmirrored>,
            ),
            // Mutable, so an interrupted windup goes through the one teardown
            // path below and "cancel this move" has one meaning.
            Option<&mut ambition_combat::moveset::MovePlayback>,
        ),
        (
            With<FeatureSimEntity>,
            bevy::prelude::Without<ambition_characters::control::DrivingParticipant>,
            bevy::prelude::Without<ConductedSequence>,
        ),
    >,
) {
    use ambition_characters::brain::BossAttackProfile;
    for (entity, attack_intent, moveset, (kin, unmirrored), playback) in &mut bosses {
        // A held clock (a hit's freeze) decides nothing: the brain states no
        // intent on such a tick, which is not a windup given up. Read as one,
        // each hit that landed in a tell started the tell again.
        if world_time.sim_dt() * freeze.scale_of(entity) <= 0.0 {
            continue;
        }
        // This frame's intent, written by the boss pattern before the combat
        // phase. A Telegraph step starts the move at its windup (`t0 = 0`). A
        // Strike step with no telegraph starts at the strike (`t0 = tel`).
        let intent: Option<(&BossAttackProfile, bool)> = attack_intent
            .telegraph_profile
            .as_ref()
            .map(|p| (p, true))
            .or_else(|| attack_intent.active_profile.as_ref().map(|p| (p, false)));

        // An interrupted windup must not strike. A move already in its Active
        // window is committed and runs to completion. The cancel frees the
        // body, so this tick's intent starts below on the same tick.
        if let Some(mut pb) = playback {
            let move_profile = BossAttackProfile::from_move_id(&pb.spec.id);
            let in_windup = pb.t < pb.spec.strike_start_s();
            let intent_wants_this = intent.is_some_and(|(p, _)| *p == move_profile);
            if !(in_windup && !intent_wants_this) {
                continue;
            }
            ambition_combat::moveset::cancel_move_playback(
                &mut commands,
                entity,
                &mut pb,
                ambition_combat::moveset::MoveEnd::Interrupted,
            );
        }

        let Some((profile, from_telegraph)) = intent else {
            continue;
        };
        // ACT1: a boss asks the body's locks as every other start does (a
        // paralysis, a burial, landing lag). Its intent is untouched, so the
        // move starts on the first tick the lock is over. The boss keeps its
        // own execution policy otherwise: no button, buffer or affordability.
        if locks.get(entity).is_ok_and(|(combat, shield)| match shield {
            Some(shield) => ambition_combat::attack_support::body_action_lock_timer(combat, shield) > 0.0,
            None => combat.hard_lock_timer() > 0.0,
        }) {
            continue;
        }
        // The move baked for this step's beat; the profile's first beat when
        // the step names no other (a `Cycle` boss).
        let beat = ambition_characters::brain::boss_pattern::beat_move_id(
            profile,
            attack_intent.telegraph_s,
            attack_intent.strike_s,
        );
        if let Some(spec) = moveset
            .0
            .move_by_id(&beat)
            .or_else(|| moveset.0.move_by_id(&profile.move_id()))
        {
            // Telegraph edge: `t0 = 0` plays the windup through the move, so
            // the projected telegraph read-model and a bound clip follow one
            // timeline. Strike edge: `t0 = tel` starts at the strike, so the
            // hitbox is live the same frame.
            let t0 = if from_telegraph { 0.0 } else { spec.strike_start_s() };
            // Mint the occurrence from the body's counter.
            // `MovePlayback::new_at` leaves `instance` at 0, so without this
            // every boss move would reuse occurrence 0.
            //
            // This does not go through `start_move`, which is the player
            // acceptance authority (action buffer, affordability, gesture,
            // recovery and meter rules). Only the body's counter is shared.
            let occurrence =
                ambition_combat::moveset::MoveOccurrence::next(occurrences.get(entity).ok());
            commands
                .entity(entity)
                .insert(ambition_combat::moveset::MoveOccurrence(occurrence));
            commands.entity(entity).insert(
                // The move's volumes mirror with the drawn body, so by its side.
                ambition_combat::moveset::MovePlayback::new_at(
                    spec.clone(),
                    ambition_platformer2d_core::mirror_side(kin.facing, unmirrored),
                    t0,
                )
                    .at_occurrence(occurrence),
            );
        }
    }
}

/// Project [`BossAttackState`] from the live boss [`MovePlayback`].
/// `BossAttackState` is the boss telegraph/strike read-model
/// (`telegraph_profile` / `active_profile` and their remaining/elapsed).
/// A conducted sequence publishes this state from its cursor.
/// [`interrupt_boss_windups_on_phase_change`] applies the projection again after
/// a phase change. While a boss move plays, the
/// read-model is derived from the move (the shared move runtime is the
/// authority); with no move playing, it is cleared. The boss brain publishes
/// a `BossAttackIntent`, the trigger starts a move from it, and this projects
/// that move.
///
/// The move is the whole telegraph→strike timeline: clock `t` in `[0, tel)`
/// is the windup and `[tel, tel+strike)` the strike, so
/// `telegraph_elapsed == t` and `active_elapsed == t`. A resting boss (no
/// `MovePlayback`) or a boss with no `ActorMoveset` has no move, so the state
/// is cleared. Runs after `advance_move_playback` so `t` is current, and
/// before the hurtbox/damage consumers (`apply_feature_hit_events`) so they
/// read this frame's value.
pub fn project_boss_attack_state_from_move(
    mut bosses: Query<
        (
            Option<&ambition_combat::moveset::MovePlayback>,
            &mut BossAttackState,
        ),
        (With<FeatureSimEntity>, bevy::prelude::Without<ConductedSequence>),
    >,
) {
    for (playback, mut attack_state) in &mut bosses {
        project_boss_attack_state(playback, &mut attack_state);
    }
}

/// A phase change interrupts the boss move that is still in its windup.
///
/// The boss chose that move from the old phase's pattern earlier in the tick,
/// and this tick's damage then ended the phase. The next tick's pattern does
/// not want the move, but systems that run before the trigger (the GNU-ton
/// conductor, in `WorldPrep`) would read the old phase's telegraph first. A
/// move in its strike window is committed and runs to its end.
///
/// The read model is projected again here, from no move, because this tick's
/// projection ran in the combat phase, before the phase changed.
pub fn interrupt_boss_windups_on_phase_change(
    mut commands: Commands,
    mut changes: ambition_platformer2d_core::replay_messages::ReplayMessageReader<crate::BossPhaseChanged>,
    mut bosses: Query<
        (
            &mut ambition_combat::moveset::MovePlayback,
            &mut BossAttackState,
        ),
        (With<FeatureSimEntity>, bevy::prelude::Without<ConductedSequence>),
    >,
) {
    for change in changes.read() {
        let Ok((mut playback, mut attack_state)) = bosses.get_mut(change.boss) else {
            continue;
        };
        if playback.t >= playback.spec.strike_start_s() {
            continue;
        }
        ambition_combat::moveset::cancel_move_playback(
            &mut commands,
            change.boss,
            &mut playback,
            ambition_combat::moveset::MoveEnd::Interrupted,
        );
        project_boss_attack_state(None, &mut attack_state);
    }
}

/// The projection of one boss: its read model from its live move, or cleared
/// when no move plays.
fn project_boss_attack_state(
    playback: Option<&ambition_combat::moveset::MovePlayback>,
    attack_state: &mut BossAttackState,
) {
    use ambition_characters::brain::BossAttackProfile;
    attack_state.warnings.clear();
    let Some(playback) = playback else {
        attack_state.clear();
        return;
    };
    let t = playback.t;
    let Some(active) = playback
        .spec
        .windows
        .iter()
        .find(|w| matches!(w.tag, ambition_entity_catalog::WindowTag::Active))
    else {
        // A move with no Active window projects no strike state.
        attack_state.clear();
        return;
    };
    let profile = BossAttackProfile::from_move_id(&playback.spec.id);
    if t < active.start_s {
        // Windup: the move is playing its telegraph (no hitbox yet).
        attack_state.telegraph_profile = Some(profile);
        attack_state.telegraph_remaining = (active.start_s - t).max(0.0);
        attack_state.telegraph_elapsed = t;
        attack_state.active_profile = None;
        attack_state.active_remaining = 0.0;
        attack_state.active_elapsed = 0.0;
    } else if t < active.end_s {
        // Strike: the hitbox is live; active_elapsed folds in the telegraph.
        attack_state.telegraph_profile = None;
        attack_state.telegraph_remaining = 0.0;
        attack_state.telegraph_elapsed = 0.0;
        attack_state.active_profile = Some(profile);
        attack_state.active_remaining = (active.end_s - t).max(0.0);
        attack_state.active_elapsed = t;
    } else {
        // Spent tail (t >= end; the move is about to be removed): no live strike.
        attack_state.clear();
    }
}

/// Drive each boss's animation frame and publish the per-frame
/// [`crate::attack_geometry::BossAnimationFrameSample`] that boss geometry
/// reads. The simulation owns the cursor: it picks the anim from the
/// projected `BossAttackState`, advances the frame, and writes the sample. The
/// renderer mirrors that cursor into its draw-only
/// [`BossAnimator`](ambition_sprite_sheet::boss::BossAnimator).
pub fn drive_boss_animators(
    mut commands: Commands,
    // The running session's catalog, not the App's: a reload publishes the
    // App's before its session is activated, and a resimulated frame must
    // pick the rows and samples its session was prepared against.
    boss_catalog: crate::SessionBosses,
    world_time: Res<WorldTime>,
    ecs_bosses: Query<(
        Entity,
        &ambition_combat::components::FeatureId,
        crate::BossClusterRef,
        &ambition_characters::actor::BodyHealth,
        &BossAttackState,
        &Brain,
    )>,
    mut frames: Query<(
        Entity,
        &ambition_combat::components::FeatureId,
        &mut ambition_sprite_sheet::boss::BossAnimFrame,
        Option<&ambition_time::ProperTimeScale>,
    )>,
    // A connect's room holds its boss's frames too (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let Some(boss_catalog) = boss_catalog.get() else {
        return;
    };
    for (entity, feature_id, mut frame, scale) in &mut frames {
        let dt = world_time.entity_dt(ambition_time::ProperTimeScale::or_default(scale)) * freeze.scale_of(entity);
        // Both helpers belong to `crate::anim`; call them there.
        let Some((_, state)) =
            crate::anim::ecs_boss_anim_state_and_entity(boss_catalog, feature_id.as_str(), &ecs_bosses)
        else {
            continue;
        };
        let anim = ambition_sprite_sheet::boss::pick_boss_anim(state);
        frame.request_for_phase(anim, state.drive_phase());
        frame.tick(dt);
        match crate::anim::ecs_boss_animation_frame_sample(
            boss_catalog,
            feature_id.as_str(),
            &ecs_bosses,
            anim,
            frame.frame,
        ) {
            Some((sample_entity, sample)) => {
                commands.entity(sample_entity).insert(sample);
            }
            None => {
                commands
                    .entity(entity)
                    .remove::<crate::attack_geometry::BossAnimationFrameSample>();
            }
        }
    }
}

/// State what each boss's `BossPattern` brain reads beyond the shared
/// snapshot ([`PatternSituation`]), before brains decide.
///
/// The brain itself is ticked by the common brain tick, as every body's is:
/// it reads the body's `ActorTarget` (a boss knows the fight, so its target is
/// the global one `select_actor_targets` keeps), and a possessed boss is driven
/// from its seat by the participant input like any driven body.
///
/// [`PatternSituation`]: ambition_characters::brain::boss_pattern::PatternSituation
pub fn state_boss_pattern_situations(
    time: Res<WorldTime>,
    // The composed collision read-API: a boss's walls are its live room's.
    collision: ambition_platformer2d_world::collision::CollisionWorld,
    mut bosses: Query<
        (
            crate::BossClusterRef,
            &ambition_characters::actor::BodyHealth,
            &Brain,
            &ambition_combat::components::ActorTarget,
            // The projected live-move read-model (last frame's; the projection
            // runs after the brain). The pattern observes its own playing move
            // through it.
            Option<&mut BossAttackState>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            &mut ambition_characters::brain::boss_pattern::PatternSituation,
            Option<&mut ConductedSequence>,
        ),
        With<FeatureSimEntity>,
    >,
    // A target's collision extent (`BodyKinematics::size`), not its
    // `CenteredAabb`: a contact chase asks whether two bodies touch.
    target_bodies: Query<&ambition_platformer2d_core::BodyKinematics>,
) {
    for (feature, health, brain, target, mut attack_state, room, mut situation, sequence) in &mut bosses {
        let boss = feature.as_boss_ref();
        let cfg = match (&sequence, brain) {
            (Some(sequence), _) => &sequence.cfg,
            (None, Brain::StateMachine(StateMachineCfg::BossPattern { cfg, .. })) => cfg,
            _ => continue,
        };
        let feature_world = collision.room(room).and_then(|room| room.solids());
        let next = ambition_characters::brain::boss_pattern::PatternSituation {
            encounter_phase: boss.status.encounter_phase(),
            target_body_size: target
                .entity
                .and_then(|entity| target_bodies.get(entity).ok())
                .map_or(ae::Vec2::ZERO, |kin| kin.size()),
            world_size: feature_world.as_ref().map_or(ae::Vec2::ZERO, |world| world.size),
            front_wall_clearance: feature_world.as_ref().and_then(|world| {
                boss_front_wall_clearance(world, &boss, target.pos, cfg.macro_tuning.front_wall_standoff)
            }),
            hp_current: health.current(),
            hp_max: health.max(),
            // Telegraphing is `striking: false`, striking is `striking: true`,
            // no move is `None`.
            live_attack: attack_state.as_deref().and_then(|s| {
                if let Some(profile) = &s.active_profile {
                    Some(ambition_characters::brain::LiveBossAttack { profile: profile.clone(), striking: true })
                } else {
                    s.telegraph_profile.as_ref().map(|profile| ambition_characters::brain::LiveBossAttack {
                        profile: profile.clone(),
                        striking: false,
                    })
                }
            }),
        };
        if let (Some(mut sequence), Some(observed)) = (sequence, attack_state.as_deref_mut()) {
            let sequence = &mut *sequence;
            let ctx = ambition_characters::brain::boss_pattern::BossPatternContext {
                encounter_phase: next.encounter_phase,
                actor_pos: boss.kin.pos,
                actor_facing: boss.kin.facing,
                actor_half_width: boss.kin.half_extent().x,
                target_pos: target.pos,
                target_body_size: next.target_body_size,
                world_size: next.world_size,
                front_wall_clearance: next.front_wall_clearance,
                dt: time.sim_dt(),
                hp_current: next.hp_current,
                hp_max: next.hp_max,
                ..Default::default()
            };
            ambition_characters::brain::boss_pattern::advance_conducted_sequence(&sequence.cfg, &mut sequence.cursor, &ctx, observed);
        }
        if *situation != next {
            *situation = next;
        }
    }
}

/// Publish each boss's fire intent (`BossAttackIntent`), which the move
/// trigger reads, after brains decide and control is published.
///
/// An autonomous boss fires the profile its pattern requested this tick
/// (kept on the pattern state, so the common control frame stays
/// boss-agnostic). A driven boss publishes none: its seat's presses go through
/// the common trigger like any body's. A dead boss, or one whose brain is not a
/// pattern, publishes nothing either.
pub fn publish_boss_attack_intents(
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    mut bosses: Query<
        (
            &ambition_characters::actor::BodyHealth,
            &Brain,
            &crate::BossConfig,
            Has<ambition_characters::control::DrivingParticipant>,
            &mut BossAttackIntent,
        ),
        With<FeatureSimEntity>,
    >,
) {
    for (health, brain, config, driven, mut intent) in &mut bosses {
        if !health.alive() || driven {
            intent.clear();
            continue;
        }
        match brain {
            Brain::StateMachine(StateMachineCfg::BossPattern { state, .. }) => {
                // Suppress the move at both edges. The pattern clock still runs,
                // so a disabled move gives the opponent time to attack.
                use ambition_characters::brain::BossAttackProfile::{Special, Strike};
                let next = &state.attack_intent;
                let disabled = !config.practice && next.telegraph_profile.as_ref()
                    .or(next.active_profile.as_ref())
                    .and_then(|move_id| match move_id {
                        Strike(key) | Special(key) => config.behavior.disabled_by.get(key),
                    })
                    .is_some_and(|flag| save.data().flag(flag));
                if disabled {
                    intent.clear();
                } else if *intent != state.attack_intent {
                    intent.clone_from(&state.attack_intent);
                }
            }
            _ => intent.clear(),
        }
    }
}

pub(crate) fn boss_front_wall_clearance(
    world: &ae::World,
    boss: &crate::BossRef<'_>,
    target_pos: ae::Vec2,
    standoff: f32,
) -> Option<f32> {
    if standoff <= 0.0 {
        return None;
    }
    let dx = target_pos.x - boss.kin.pos.x;
    if dx.abs() <= 1.0 {
        return None;
    }
    let dir_x = dx.signum();
    let probe_distance = dx.abs().max(standoff + 1.0).min(1_024.0);
    let body = boss.aabb();
    horizontal_front_wall_clearance(world, body, dir_x, probe_distance)
}

pub(crate) fn horizontal_front_wall_clearance(
    world: &ae::World,
    body: ae::Aabb,
    dir_x: f32,
    probe_distance: f32,
) -> Option<f32> {
    if dir_x.abs() <= f32::EPSILON || probe_distance <= 0.0 {
        return None;
    }
    let dir_x = dir_x.signum();
    // Probe the vertical lane the boss body would actually sweep through.
    // Use only a small skin instead of a large percentage inset: low side
    // walls should still stop the behemoth, but a floor tile that merely
    // touches the boss's feet (or overlaps by a pixel due to integration
    // tolerance) must not be misclassified as a front wall.
    let vertical_skin = 4.0_f32.min(body.height() * 0.10);
    let lane_top = body.top() + vertical_skin;
    let lane_bottom = body.bottom() - vertical_skin;
    let (lane_top, lane_bottom) = if lane_top < lane_bottom {
        (lane_top, lane_bottom)
    } else {
        let center_y = body.center().y;
        (
            center_y - body.height() * 0.25,
            center_y + body.height() * 0.25,
        )
    };

    let mut best: Option<f32> = None;
    for block in &world.blocks {
        if !ae::collision_semantics::is_full_collision_surface(block.kind) {
            continue;
        }
        let vertical_overlap =
            lane_bottom.min(block.aabb.bottom()) - lane_top.max(block.aabb.top());
        if vertical_overlap <= 1.0 {
            continue;
        }
        let clearance = if dir_x > 0.0 {
            block.aabb.left() - body.right()
        } else {
            body.left() - block.aabb.right()
        };
        if clearance < -1.0 || clearance > probe_distance {
            continue;
        }
        let clearance = clearance.max(0.0);
        if best.is_none_or(|b| clearance < b) {
            best = Some(clearance);
        }
    }
    best
}

/// Publish the boss phase from its body's current liveness.
/// Body integration and reaction clocks use the common body phases.
pub fn update_ecs_bosses(
    mut bosses: Query<(&ambition_characters::actor::BodyHealth, &mut BossPhase)>,
) {
    for (health, mut phase) in &mut bosses {
        *phase = BossPhase::from_alive(health.alive());
    }
}

#[cfg(test)]
mod attack_moveset_tests;
#[cfg(test)]
mod possession_verb_map_tests;
