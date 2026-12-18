//! Mana regeneration for the driven bodies.

use bevy::prelude::*;
use ambition_platformer2d_shared_tangle::markers::{PlayerEntity, PrimaryPlayer};
use super::ManaRegen;

/// Refill declared Mana at the composition's rate in simulation time, or to
/// full while god mode's full-mana power is on.
pub fn regenerate_driven_mana(
    time: Res<ambition_time::WorldTime>,
    driven: ambition_platformer2d_interaction::DrivenBodies,
    mut banks: Query<&mut ambition_platformer2d_core::resources::ActorResources>,
    primary: Query<Entity, (With<PlayerEntity>, With<PrimaryPlayer>)>,
    policy: Option<Res<ManaRegen>>,
    powers: Option<Res<ambition_platformer2d_core::DeveloperPowers>>,
    // Each body refills at its room's pace (ISL-1b).
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let full = powers.is_some_and(|powers| powers.full_mana);
    let dt = time.sim_dt();
    if dt <= 0.0 && !full {
        return;
    }
    // The composition's rate; a composition that states none refills nothing.
    let per_second = policy.map_or(0.0, |p| p.0);
    if per_second <= 0.0 && !full {
        return;
    }
    // Use the home body while the driving projection is unavailable.
    let mut subjects = driven.entities();
    if subjects.is_empty() {
        subjects.extend(primary.single().ok());
    }
    for subject in subjects {
        if let Some(mana) = banks
            .get_mut(subject)
            .ok()
            .and_then(|bank| bank.into_inner().level_of_mut(&super::MANA))
        {
            if full {
                let missing = mana.max - mana.current;
                if missing > 0.0 {
                    mana.refill(missing);
                }
            } else {
                mana.refill(per_second * dt * freeze.scale_of(subject));
            }
        }
    }
}

#[cfg(test)]
mod tests;
