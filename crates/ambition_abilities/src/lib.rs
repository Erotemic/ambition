//! The wielded ability kit, split from the actor kernel (D33).
//!
//! * [`ranged`]: the bomb
//! * [`extension`] and [`module_entity`]: the extension adapters of the
//!   wielded abilities that are procedural modules (shockwave, beam, volley,
//!   meteor, sentry, vortex, blink, dive, mark/recall, grapple)
//! * [`ride`]: the extension adapters of a summoned ride
//! * [`thrown`]: the gravity grenade, and the puppy-slug gun (a summon of a
//!   companion through `ambition_characters::summon::SummonRequest`)
//! * [`traversal`]: the blink rule, the mark of mark/recall
//! * [`ability_cooldown`]: the shared cooldown
//!
//! Not here on purpose: `possession`, `teleport`, `trapdoor`, and `flyline`.
//! `possession` is in the kernel's `control/` directory and the others are in
//! its `abilities/traversal/`. They are control authority:
//! `ambition_platformer2d_runtime` registers their systems, and `body_custody`, `control::authority`, `body::dormancy`, and
//! `control::input_systems` use them. Moving them here would rename the
//! coupling, not reduce it. See
//! `docs/planning/engine/actor-monolith-decomposition.md`.
//!
//! Schedule: [`AbilitySimulationPlugin`] configures
//! `ItemPickupSet::ThrownItemEffects` and `ItemPickupSet::WieldedAbilities`
//! (nested in `PlayerSimulation`) and registers all their members. It does
//! not configure `ItemPickupSet::CoreHeldItems` (owned by
//! `ambition_held_items`) or the three-set `.chain()`, which orders sets from
//! two other crates and so belongs to the kernel. This plugin alone is right
//! for a unit fixture; the game also installs the kernel.

pub mod ability_cooldown;
pub mod body_conditions;
pub mod extension;
pub mod feedback;
pub mod group;
pub mod mana;
pub mod module_entity;
pub mod observer_slow;
pub mod pending_transit;
mod orders;
pub mod body_path;
pub mod ranged;
pub mod ride;
pub mod thrown;
pub mod traversal;
pub mod whereabouts;
mod view_rows;

#[cfg(any(test, feature = "test-support"))]
// Test-only. `any(test, feature)`, not the feature alone: this crate's own
// tests use `crate::test_support`, so feature-only gating breaks
// `cargo test -p ambition_abilities`, while workspace feature unification
// hides that. It writes `ControlledSubject`, so ungated it would look like a
// production control authority.
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

use bevy::prelude::*;
use ambition_platformer2d_shared_tangle::schedule::{GameplayGated, ItemPickupSet, SimScheduleExt};

/// Registers the wielded-ability half of the item schedule.
pub struct AbilitySimulationPlugin;

impl Plugin for AbilitySimulationPlugin {
    fn build(&self, app: &mut App) {
        // Its rows in the core's read models.
        view_rows::install(app);
        let sim = app.sim_schedule();
        // Both variants nest in the player phase. Their order relative to
        // `CoreHeldItems` is the kernel's; see the module header.
        app.configure_sets(
            sim,
            (ItemPickupSet::ThrownItemEffects, ItemPickupSet::WieldedAbilities)
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::PlayerSimulation,
                )
                // Thrown-item effects and wielded abilities (with the wielded
                // extension phases in that set) are held use: they sleep where
                // the active room's game uses no held items.
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                    ambition_platformer2d_shared_tangle::capability::Capability::HeldUse,
                )),
        );

        // A New Game forgets the recall mark of the run that ended, so a
        // recall after it cannot go to a position from before the room was
        // rebuilt.
        app.add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply,
            forget_recall_marks_on_fresh_run
                .run_if(resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>),
        );

        // Bombs and gravity grenades run after the held-item throw/physics group.
        app.add_systems(
            sim,
            (
                ranged::bomb::arm_thrown_bombs.in_set(GameplayGated),
                // The fuse passes visit lit fuses; the arming passes visit every
                // ground item, so they stay awake.
                ranged::bomb::tick_bomb_fuses.run_if(any_with_component::<ranged::bomb::BombFuse>).in_set(GameplayGated),
                thrown::gravity_grenade::arm_thrown_gravity_grenades.in_set(GameplayGated),
                thrown::gravity_grenade::tick_gravity_grenade_fuses.run_if(any_with_component::<thrown::gravity_grenade::GravityGrenadeFuse>).in_set(GameplayGated),
                ambition_platformer2d_shared_tangle::gravity::tick_temporary_zones
                    .run_if(any_with_component::<ambition_platformer2d_shared_tangle::gravity::TemporaryZone>)
                    .in_set(GameplayGated),
            )
                .chain()
                .in_set(ItemPickupSet::ThrownItemEffects),
        );

        // A bomb's body is given in the item step BEFORE the physics step, so
        // a bomb thrown this tick moves as a bomb on its first step.
        app.add_systems(
            sim,
            ranged::bomb::weigh_bombs
                .run_if(any_with_component::<ambition_held_items::GroundItem>)
                .in_set(GameplayGated)
                .in_set(ambition_platformer2d_shared_tangle::schedule::HeldItemStep::Settle),
        );

        // A room's withheld verbs, written before integration, where
        // `project_body_abilities` folds every source into the effective set.
        app.add_systems(
            sim,
            room_ceiling::withhold_the_rooms_verbs
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );
        // The verbs a worn row withholds (a lower level of an ability), folded
        // the same way.
        app.add_systems(
            sim,
            equipment_ceiling::withhold_the_worn_verbs
                .in_set(ambition_platformer2d_shared_tangle::schedule::WorldPrepSet::BeforeIntegrate),
        );

        // Wielded movement/combat items have their own group, to stay under
        // the chained tuple arity cap of the core held-item group.
        app.add_systems(
            sim,
            (
                ability_cooldown::tick_ability_cooldown,
                // After the whole held-item chain: nothing in it moves, arms or
                // takes the summoner's hand on a plain Attack, and Shield+Attack
                // (the throw) is refused by the gun itself.
                thrown::puppy_slug_gun::fire_puppy_slug_gun_system.in_set(GameplayGated),
            )
                .in_set(ItemPickupSet::WieldedAbilities),
        );
    }
}

pub mod room_ceiling;

pub mod equipment_ceiling;

/// The recall mark's fresh-run reducer. (`CheckpointDomainApply`)
fn forget_recall_marks_on_fresh_run(
    mut commands: Commands,
    marked: Query<
        Entity,
        (
            With<traversal::mark_recall::PlayerMark>,
            With<ambition_platformer2d_shared_tangle::markers::PlayerEntity>,
        ),
    >,
) {
    for body in &marked {
        commands.entity(body).remove::<traversal::mark_recall::PlayerMark>();
    }
}

#[cfg(test)]
mod schedule_tests;

mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_platformer2d_core::snapshot::DomainDeclaration)).
pub struct AbilitiesDomain;

impl ambition_platformer2d_core::snapshot::DomainDeclaration for AbilitiesDomain {
    fn rollback_rows<R: ambition_platformer2d_core::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
}
