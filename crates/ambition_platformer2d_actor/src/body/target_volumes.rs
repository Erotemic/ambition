//! Publish damageable regions for live bodies.

use super::*;
use ambition_combat::components::{CenteredAabb, DamageableVolumes, HurtSilhouette};

/// Publish current damageable volumes for every live body.
///
/// Disposition does not affect hittability: player, peaceful NPC, hostile and
/// boss bodies use the same rule. A body is hurt where its owner's
/// [`HurtSilhouette`] withdraws it or, else, where its authored hurtboxes say,
/// its owner's stated parts, or its body box, in that order. Publish before
/// world and item contacts, then update the sample after movement for combat.
pub fn refresh_body_damageable_volumes(
    mut bodies: Query<
        (
            Entity,
            &CenteredAabb,
            Option<&ambition_characters::actor::BodyHealth>,
            bevy::prelude::Has<ambition_combat::death_rules::OutOfPlay>,
            Option<&ambition_platformer2d_core::DepthPlane>,
            bevy::prelude::Has<ambition_combat::hurtbox_resolution::ResolvedHurtboxes>,
            Option<&ambition_platformer2d_core::BodyKinematics>,
            Option<&ambition_combat::actor_tuning::ActorPolicy>,
            Option<&HurtSilhouette>,
            &mut DamageableVolumes,
        ),
        // A world object (a breakable) is not a body: its owner publishes
        // its volumes.
        Without<ambition_combat::components::VolumesPublishedByOwner>,
    >,
    fades: Query<(
        ambition_combat::moveset::MeleeSwingQuery,
        Option<&ambition_characters::actor::BodyCombat>,
    )>,
    authored: Query<(
        &ambition_combat::hurtbox_resolution::ResolvedHurtboxes,
        bevy::prelude::Has<ambition_platformer2d_core::Unmirrored>,
    )>,
) {
    for (entity, aabb, health, out_of_play, plane, has_hurtboxes, kin, policy, silhouette, mut damageable) in &mut bodies {
        // Dead, out-of-play and backdrop bodies publish no target volume;
        // disposition does not affect tangibility. Nor does a faded body, nor
        // one its owner withdrew from the fight.
        if ambition_combat::util::body_is_untouchable(health, out_of_play, plane)
            || matches!(silhouette, Some(HurtSilhouette::Withdrawn))
            || policy.is_some_and(|policy| {
                policy.0.tactics.fades && fades.get(entity).is_ok_and(|(swing, combat)| {
                    ambition_combat::fade::faded(Some(policy), swing.swing().as_ref(), combat)
                })
            })
        {
            DamageableVolumes::clear_if_needed(&mut damageable);
            continue;
        }
        let volumes = has_hurtboxes
            .then(|| authored.get(entity).ok())
            .flatten()
            .and_then(|(hurtboxes, unmirrored)| authored_body_volumes(Some(hurtboxes), kin, unmirrored));
        match (volumes, silhouette) {
            (Some(volumes), _) => damageable.replace_body_volumes(volumes),
            (None, Some(HurtSilhouette::Parts(parts))) => damageable.replace_body_volumes(parts.iter().cloned()),
            (None, _) => DamageableVolumes::refresh_box(&mut damageable, kin, aabb),
        }
    }
}

/// A body's authored hurtbox silhouette in world space.
///
/// `None` permits the physical body-box fallback.
/// `Some(vec![])` is an explicit intangible window and must remain empty.
/// Keep the authored shape in canonical body coordinates.
fn authored_body_volumes<'a>(
    hurtboxes: Option<&'a ambition_combat::hurtbox_resolution::ResolvedHurtboxes>,
    kin: Option<&ambition_platformer2d_core::BodyKinematics>,
    unmirrored: bool,
) -> Option<impl Iterator<Item = ambition_platformer2d_core::CombatVolume> + 'a> {
    let (resolved, kin) = hurtboxes.zip(kin)?;
    let side = ambition_platformer2d_core::mirror_side(kin.facing, unmirrored);
    resolved.canonical_volumes(side)
}
