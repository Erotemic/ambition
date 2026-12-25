//! What a boss's encounter says about how its body takes a hit, stated in the
//! body's own vocabularies for the common passes to read.

use ambition_characters::actor::{BodyHealth, Invulnerability};
use ambition_characters::brain::BossAttackState;
use ambition_combat::components::{HealthFloor, HurtSilhouette, PlaytestShotFloor, TurnsBlows};

use crate::attack_geometry::{BossAnimationFrameSample, BossVolumeContext};
use crate::{ActiveSessionBosses, BossClusterRef, BossEncounterPhase};

/// State each boss body's reception facts from its encounter. (sim, before
/// each damage-facing volume publication)
///
/// - Its [`HurtSilhouette`]: its parts sampled from the frame it is drawn at,
///   or withdrawn while it sleeps until a predecessor falls. The sleeping
///   Inugami lies in Wolfenstein's body, and each shot at him stopped on it and
///   was swallowed (Jon, 2026-10-21: "the robot's projectile doesn't seem to
///   do damage anymore").
/// - Its [`Invulnerability::ENCOUNTER`] reason: held between beats (the intro,
///   a transition, the tell before one, an escort).
/// - Its [`HealthFloor`]: the conductor's (`ambition.boss.health_floor`).
/// - Whether it [`TurnsBlows`]: a puzzle boss whose only kill is its trap
///   turns them visibly; a guarded hull turns them unmarked.
/// - Its [`PlaytestShotFloor`] while god mode's phase-skipping shots are on
///   ([`crate::playtest`]): what takes it to its next phase boundary.
///
/// The parts are read from the running session's catalog, not the App's: a
/// reload publishes the App's catalog before its session is activated, and a
/// resimulated frame must not read it. With no session, the silhouette is not
/// restated.
pub fn state_boss_reception_facts(
    generation: Option<bevy::prelude::Res<ActiveSessionBosses>>,
    powers: Option<bevy::prelude::Res<ambition_platformer2d_core::DeveloperPowers>>,
    mut bosses: bevy::prelude::Query<(
        BossClusterRef,
        &BossAttackState,
        Option<&BossAnimationFrameSample>,
        bevy::prelude::Has<ambition_combat::hurtbox_resolution::ResolvedHurtboxes>,
        &mut HurtSilhouette,
        &mut BodyHealth,
        &mut HealthFloor,
        &mut TurnsBlows,
        &mut PlaytestShotFloor,
    )>,
) {
    let aid = powers.is_some_and(|powers| powers.phase_skipping_shots);
    for (feature, attack_state, animation_frame, authored, mut silhouette, mut health, mut floor, mut turns, mut shot_floor) in &mut bosses {
        let boss = feature.as_boss_ref();
        let between_beats = boss.status.encounter.as_ref().is_some_and(|phase| phase.boss_invulnerable());
        if health.health.invulnerable.holds(Invulnerability::ENCOUNTER) != between_beats {
            health.health.invulnerable.set(Invulnerability::ENCOUNTER, between_beats);
        }
        let held = HealthFloor(boss.status.health_floor.max(0));
        if *floor != held {
            *floor = held;
        }
        let turned = if boss.config.behavior.environmental_kill_only && !boss.status.guarded {
            TurnsBlows::Visibly
        } else if boss.status.guarded {
            TurnsBlows::Unmarked
        } else {
            TurnsBlows::Never
        };
        if *turns != turned {
            *turns = turned;
        }
        let shots = PlaytestShotFloor(match (aid, boss.status.encounter.as_ref()) {
            (true, Some(phase)) => crate::playtest::damage_to_next_phase(phase, health.current(), health.max()),
            _ => 0,
        });
        if *shot_floor != shots {
            *shot_floor = shots;
        }
        let Some(generation) = generation.as_deref() else {
            continue;
        };
        let stated = if boss.config.wakes_after.is_some() && boss.status.encounter_phase() == BossEncounterPhase::Dormant {
            HurtSilhouette::Withdrawn
        } else if authored {
            // Authored hurtboxes outrank sampled parts; sample nothing.
            HurtSilhouette::Unstated
        } else {
            let ctx = BossVolumeContext::from_ref(&generation.0, boss, attack_state).with_animation_frame(animation_frame);
            HurtSilhouette::Parts(ambition_combat::body_geometry::canonical_damageable_volumes(&ctx))
        };
        if *silhouette != stated {
            *silhouette = stated;
        }
    }
}
