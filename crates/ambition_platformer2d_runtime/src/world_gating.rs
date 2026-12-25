//! The core's writers of `gate_solids`, registered in one place.
//!
//! Each derives seal walls onto the collision overlay's `gate_solids` in
//! `WorldPrep`, after the feature overlay is rebuilt and before any collision
//! consumer reads it: one from an authored condition, one from a scripted
//! door's own state. Any other writer does the same from its own plugin, in
//! `FeatureWorldOverlayContributions` and `WorldPrep` (the wave encounter
//! domain's lock walls do).

use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use bevy::prelude::IntoScheduleConfigs;

/// Schedules every writer of `gate_solids`.
pub struct WorldGatingSchedulePlugin;

impl bevy::prelude::Plugin for WorldGatingSchedulePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        // ⛔⛔ THE CACHE EXISTS FROM THE START, NOT FROM ITS FIRST USE. A
        // resource is an entity (Bevy 0.19), and `sync_authored_gated_lock_walls`
        // minted this one lazily (`get_resource_or_insert_with`) on the first
        // tick a room was live — which fell before the fighters' spawn in
        // some processes and after it in others, shifting every later entity
        // id by one. Measured 2026-10-30 (rung 5 pair, seed 0, pinned clock,
        // eight fresh processes): seats `1706/1707` in one class of matches
        // and `1707/1708` in the other, with the cache's `IsResource` entity
        // the only difference in the window. Two machines must mint the same
        // ids; a lazily created resource is the one kind of spawn no schedule
        // orders.
        app.init_resource::<ambition_platformer2d_world::gated_lock_walls::GatedLockWallCache>();
        let sim = app.sim_schedule();
        app.add_systems(
            sim,
            (
                // Authored condition → the overlay's `gate_solids`.
                ambition_platformer2d_world::gated_lock_walls::sync_authored_gated_lock_walls,
                // A scripted door's own state → its own room's overlay.
                ambition_platformer2d_world::mechanism_doors::contribute_mechanism_doors
                    .run_if(bevy::prelude::any_with_component::<ambition_platformer2d_world::mechanism_doors::MechanismDoor>),
            )
                .in_set(ambition_platformer2d_shared_tangle::schedule::FeatureWorldOverlayContributions)
                .before(ambition_combat::hazards::HazardTickSet)
                .in_set(
                    ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase::WorldPrep,
                ),
        );
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::schedule::{NodeId, Schedules, SystemKey, SystemSet as _};
    use bevy::prelude::App;

    use ambition_platformer2d_shared_tangle::schedule::{
        FeatureWorldOverlayContributions, Platformer2dSimulationPhase, SimScheduleExt as _,
    };

    /// Every writer of `gate_solids` is an overlay contributor.
    ///
    /// ⛔ THE INVARIANT IS THE SET OF WRITERS, not any one system. Each derives seal walls
    /// onto an overlay field that `rebuild_feature_ecs_world_overlay` clears
    /// every frame. `FeatureWorldOverlayContributions` runs after that rebuild
    /// and before every body that collides with the overlay, so a writer
    /// outside the set would write into a list about to be cleared, or after a
    /// body already moved against last frame's walls. And a writer that fell
    /// out of the plugin entirely would take its road with it, which is the
    /// accident this plugin exists to prevent.
    ///
    /// The set's own edges are stated once, in the actor kernel, and checked in
    /// the shipped composition by `collision_overlay_order` (app_it).
    ///
    /// ⚠ The existing `gated_lock_walls` tests register that system into their
    /// own app, so they prove the SYSTEM and say nothing about the wiring. This
    /// is the wiring.
    #[test]
    fn the_gate_solids_writers_are_overlay_contributors() {
        let mut app = App::new();
        app.add_plugins(super::WorldGatingSchedulePlugin);
        let sim = app.sim_schedule();
        let schedules = app.world().resource::<Schedules>();
        let schedule = schedules
            .get(sim)
            .expect("the plugin creates the sim schedule");
        let graph = schedule.graph();

        // BY SHAPE, NEVER BY NAME: `system.name()` is the placeholder
        // `<Enable the debug feature to see the name>` unless the build graph
        // happens to unify `bevy_ecs/debug` on, so a name-keyed lookup passes
        // under one `-p` and fails under another. The plugin schedules exactly
        // the writers and nothing else, so "every system it scheduled" IS the writers.
        let systems: Vec<SystemKey> = graph.systems.iter().map(|(key, _, _)| key).collect();
        assert_eq!(
            systems.len(),
            2,
            "WorldGatingSchedulePlugin schedules the two gate_solids writers and nothing else; \
             a writer that fell out took its road with it"
        );

        let contributions = graph
            .system_sets
            .get_key(FeatureWorldOverlayContributions.intern())
            .expect("FeatureWorldOverlayContributions must be a registered SystemSet");
        let world_prep = graph
            .system_sets
            .get_key(Platformer2dSimulationPhase::WorldPrep.intern())
            .expect("WorldPrep must be a registered SystemSet");

        for system in systems {
            assert!(
                graph
                    .hierarchy()
                    .graph()
                    .contains_edge(NodeId::Set(contributions), NodeId::System(system)),
                "every gate_solids writer must be in FeatureWorldOverlayContributions — it \
                 writes gate_solids, which the overlay rebuild clears every frame and \
                 bodies collide with"
            );
            assert!(
                graph
                    .hierarchy()
                    .graph()
                    .contains_edge(NodeId::Set(world_prep), NodeId::System(system)),
                "every gate_solids writer must be a member of WorldPrep, where collision \
                 consumers read it"
            );
        }
    }
}
