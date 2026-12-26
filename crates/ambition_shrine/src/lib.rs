//! Heal/save shrines: the rest a body takes at one.
//!
//! One `Interact` at a placed [`HealShrine`] heals the body to full (health
//! and mana) and establishes a checkpoint there. The shrine itself is a world
//! placement; coming back to a checkpoint, and committing one, is the
//! session's ([`RestCheckpoints`]). This crate owns the interaction, and a
//! composition that wants rest points installs [`ShrinePlugin`].

use bevy::prelude::*;

use ambition_characters::actor::BodyHealth;
use ambition_characters::control::ActorControl;
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_core::{self as ae, AabbExt};
use ambition_platformer2d_session::checkpoint::{RestCheckpoint, RestCheckpoints};
use ambition_platformer2d_shared_tangle::lifecycle::CheckpointEstablish;
use ambition_platformer2d_shared_tangle::schedule::{
    GameplayGated, HeldItemStep, ItemPickupSet, SimScheduleExt as _,
};
use ambition_platformer2d_world::rest_points::HealShrine;

/// The set that holds [`heal_save_shrine_system`]. A system that must see this
/// tick's rest (the heal, the revived deaths) orders after the set, not after
/// the function.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShrineRest;

/// Rest points: a body that interacts at a [`HealShrine`] heals and saves.
pub struct ShrinePlugin;

impl Plugin for ShrinePlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        app.configure_sets(sim, ShrineRest.in_set(CheckpointEstablish));
        // The rest runs before any hand changes this tick.
        app.add_systems(
            sim,
            heal_save_shrine_system
                .in_set(ShrineRest)
                .in_set(GameplayGated)
                .in_set(ItemPickupSet::CoreHeldItems)
                .before(HeldItemStep::Release),
        );
    }
}

/// `Interact` while overlapping a [`HealShrine`] heals the body to full
/// (health and mana) and establishes a checkpoint. `interact_pressed` is an
/// edge, so one press is one rest.
///
/// Every driven body rests for itself: a possessed vessel at a shrine heals
/// the vessel, not the home avatar it left. The heal is per body; the
/// checkpoint is one fact a tick, written for the first body (in the driven
/// bodies' rewind-stable order) that rests, and it is where that body stood.
pub fn heal_save_shrine_system(
    driven: ambition_platformer2d_interaction::DrivenBodies,
    mut bodies: Query<(
        &ActorControl,
        &BodyKinematics,
        &mut BodyHealth,
        Option<&mut ambition_platformer2d_core::resources::ActorResources>,
        Option<&ambition_characters::control::DrivingParticipant>,
        Option<&ae::DepthPlane>,
    )>,
    // The subject on the startup frame, before a seat is attached.
    primary: Query<Entity, ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly>,
    shrines: Query<(Entity, &HealShrine)>,
    // A body rests only at a shrine in its own live room.
    live_rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
    mut checkpoints: RestCheckpoints,
    mut sfx: ambition_sfx::SfxWriter,
    // The bag a rest restocks; optional for a fixture with no items.
    (mut owned, items): (Option<ResMut<ambition_items::OwnedItems>>, Option<Res<ambition_items::ItemCatalog>>),
) {
    let mut subjects = driven.entities();
    if subjects.is_empty() {
        subjects.extend(primary.single().ok());
    }
    let mut checkpoint_written = false;
    for subject in subjects {
        let Ok((control, kin, mut health, mut bank, driver, plane)) = bodies.get_mut(subject) else {
            continue;
        };
        if !control.0.interact_pressed() {
            continue;
        }
        // Inside a vehicle, the press is for getting out.
        if plane.is_some_and(|plane| !plane.is_playable()) {
            continue;
        }
        let player_aabb = kin.aabb();
        let room = live_rooms.of(subject);
        let touching = shrines
            .iter()
            .filter(|(shrine, _)| live_rooms.of(*shrine) == room)
            .any(|(_, s)| player_aabb.strict_intersects(ae::Aabb::new(s.pos, s.half_extent)));
        if !touching {
            continue;
        }
        health.reset();
        if let Some(mana) = bank
            .as_deref_mut()
            .and_then(|bank| bank.level_of_mut(&ambition_abilities::mana::MANA))
        {
            mana.refill(mana.max);
        }
        if checkpoint_written {
            continue;
        }
        checkpoint_written = true;
        let seat = driver.map(|driver| driver.0.0);
        let committed = checkpoints.establish(subject, kin, seat) == RestCheckpoint::Committed;
        // A rest refills the field charges; a fast charge never moves story
        // time, so nothing here touches the clock.
        if committed {
            if let (Some(owned), Some(items)) = (owned.as_deref_mut(), items.as_deref()) {
                owned.restock_at_rest(items);
            }
        }
        if committed {
            sfx.write(ambition_sfx::SfxMessage::Play {
                id: ambition_sfx::ids::WORLD_HEALTH_COLLECT,
                emitter: (kin.pos).into(),
            });
            bevy::log::info!(
                target: "ambition_platformer2d::shrine",
                "shrine: healed to full + checkpoint recorded"
            );
        }
    }
}

#[cfg(test)]
mod tests;
