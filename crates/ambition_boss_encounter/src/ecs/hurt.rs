//! Where a boss is hurt this tick, stated for the one hurt-volume publication.

use ambition_characters::brain::BossAttackState;
use ambition_combat::components::HurtSilhouette;

use crate::attack_geometry::{BossAnimationFrameSample, BossVolumeContext};
use crate::{ActiveSessionBosses, BossClusterRef, BossEncounterPhase};

/// State each boss's [`HurtSilhouette`]: its parts sampled from the frame it
/// is drawn at, or withdrawn while it sleeps until a predecessor falls.
/// (sim, before each damage-facing volume publication)
///
/// A successor that sleeps until its predecessor falls is not in the fight
/// yet: blows and shots go through it. The sleeping Inugami lies in
/// Wolfenstein's body, and each shot at him stopped on it and was swallowed
/// (Jon, 2026-10-21: "the robot's projectile doesn't seem to do damage
/// anymore").
///
/// The parts are read from the running session's catalog, not the App's: a
/// reload publishes the App's catalog before its session is activated, and a
/// resimulated frame must not read it. With no session, nothing is restated.
pub fn state_boss_hurt_silhouettes(
    generation: Option<bevy::prelude::Res<ActiveSessionBosses>>,
    mut bosses: bevy::prelude::Query<(
        BossClusterRef,
        &BossAttackState,
        Option<&BossAnimationFrameSample>,
        bevy::prelude::Has<ambition_combat::hurtbox_resolution::ResolvedHurtboxes>,
        &mut HurtSilhouette,
    )>,
) {
    let Some(generation) = generation else {
        return;
    };
    for (feature, attack_state, animation_frame, authored, mut silhouette) in &mut bosses {
        let boss = feature.as_boss_ref();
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
