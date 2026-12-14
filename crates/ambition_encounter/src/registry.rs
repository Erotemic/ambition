//! The encounter domain's plugin.

/// The encounter DOMAIN's plugin (track 6, decision #9): the crate owns its
/// `id -> Entity` index, the generic
/// command/event ingress, and the lifecycle reducer (registered into the
/// public [`EncounterLifecycleSet`](crate::EncounterLifecycleSet), which the
/// sim assembly positions). Live encounter state stays on the encounter
/// ENTITIES.
pub struct EncounterRegistryPlugin;

impl bevy::prelude::Plugin for EncounterRegistryPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
        use bevy::prelude::IntoScheduleConfigs;
        // The generic clock mirror the reducer reads (the host overwrites it
        // each frame; init never clobbers a pre-inserted resource).
        app.init_resource::<ambition_platformer2d_shared_tangle::time::SimDt>();
        app.init_resource::<ambition_time::SimTick>();
        app.add_message::<crate::lifecycle::EncounterCommand>();
        app.add_message::<crate::events::EncounterEventMsg>();
        app.add_message::<crate::events::EncounterRelease>();
        // this domain's authored VERB, published beside the message it writes.
        // Adding it edited no central enum — see `authored_commands`.
        crate::authored_commands::publish_authored_commands(app);
        let sim = app.sim_schedule();
        app.init_resource::<crate::rewards::ClearedEncounters>();
        // Every session root carries the encounters' music request: its
        // writers are `Single`s on the root, and a new root starts with none.
        ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root::<crate::EncounterMusicRequest>(app);
        app.add_systems(
            sim,
            // The publisher is CHAINED after the reducer and inside the same
            // set, so anything ordering `.after(EncounterLifecycleSet)` reads a
            // cleared list that agrees with the phases it can observe. It is
            // this domain answering "which encounters owe a reward" instead of
            // the actor kernel reading our phase representation to work it out.
            (
                crate::lifecycle::reduce_encounter_lifecycles,
                crate::rewards::publish_cleared_encounters,
            )
                .chain()
                .in_set(crate::EncounterLifecycleSet)
                // The slot the host orders in the progression chain, after
                // the bosses advance and before what their encounters do.
                .in_set(ambition_platformer2d_shared_tangle::schedule::ProgressionSet::Encounters)
                // Asleep where the active room's game uses no encounters.
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                    ambition_platformer2d_shared_tangle::capability::Capability::Encounters,
                )),
        );
    }
}
