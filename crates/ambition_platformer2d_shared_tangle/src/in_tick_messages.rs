//! The in-tick contract of a rollback-cleared message channel, checked
//! ([`ambition_platformer2d_core::replay_messages::InTickWindow`]).
//!
//! A message channel registered with `clear_message_on_rollback` is not in the
//! snapshot: a rewind clears it. So a message must be written and read inside
//! one simulation tick. A writer that runs LATER in the tick than its reader
//! leaves the message for the next tick, and a rewind to that tick loses it
//! (a heal in 2026-09 and a thrown item's hit in 2026-11 desynced the GGRS
//! sync test this way; each was found by a census, long after it was
//! written). Bevy does not expose a built schedule's system access, so the
//! order cannot be read from the graph; it is read from the message ids. The
//! registrar installs this for every rollback-cleared channel, and every
//! `ReplayMessageReader` and the authored-command runner keep it: a message
//! of an earlier tick is dropped, so a run reads what its resimulation reads,
//! and one a writer left after its reader is reported.

use bevy::ecs::message::Message;
use bevy::prelude::*;

pub use ambition_platformer2d_core::replay_messages::{held_message_ids, InTickWindow};

use crate::schedule::{GameplaySimulationRoot, Platformer2dSimulationPhase};

/// Check `M`'s in-tick contract in the sim schedule: mark each tick's head
/// (before the core phases) and tail (after the last sim-side phase). A
/// composition that has not chosen its sim schedule yet is left alone, so
/// this never seals the schedule early.
pub fn watch_in_tick_message<M: Message>(app: &mut App) {
    if app.world().contains_resource::<InTickWindow<M>>()
        || !app.world().contains_resource::<ambition_sim_schedule::SimSchedule>()
    {
        return;
    }
    app.init_resource::<InTickWindow<M>>();
    let sim = ambition_sim_schedule::SimScheduleExt::sim_schedule(app);
    app.add_systems(
        sim,
        ambition_platformer2d_core::replay_messages::mark_in_tick_head::<M>
            .in_set(GameplaySimulationRoot)
            .before(Platformer2dSimulationPhase::CoreSimulation),
    );
    app.add_systems(
        sim,
        ambition_platformer2d_core::replay_messages::mark_in_tick_tail::<M>
            .in_set(GameplaySimulationRoot)
            .after(Platformer2dSimulationPhase::FeatureViewSync),
    );
    if std::env::var("AMBITION_STRICT_IN_TICK").as_deref() == Ok("report") {
        mark_phase_boundaries::<M>(app, sim);
    }
}

/// Report mode: mark the channel's next id between each pair of consecutive
/// phases, so a breach names the phase its late writer runs in.
fn mark_phase_boundaries<M: Message>(app: &mut App, sim: bevy::ecs::schedule::InternedScheduleLabel) {
    use crate::schedule::CombatSet;
    use Platformer2dSimulationPhase as P;
    use ambition_platformer2d_core::replay_messages::mark_in_tick_segment;
    macro_rules! boundary {
        ($before:expr, $after:expr, $name:literal) => {
            app.add_systems(
                sim,
                mark_in_tick_segment::<M>($name).in_set(GameplaySimulationRoot).after($before).before($after),
            );
        };
    }
    boundary!(P::PlayerInput, P::WorldPrep, "PlayerInput");
    boundary!(P::WorldPrep, P::PlayerSimulation, "WorldPrep");
    boundary!(P::PlayerSimulation, P::RoomTransition, "PlayerSimulation");
    boundary!(P::RoomTransition, P::Combat, "RoomTransition");
    boundary!(CombatSet::Trigger, CombatSet::Playback, "Combat::Trigger");
    boundary!(CombatSet::Playback, CombatSet::Materialize, "Combat::Playback");
    boundary!(CombatSet::Materialize, CombatSet::Resolve, "Combat::Materialize");
    boundary!(CombatSet::Resolve, CombatSet::ContentFlavor, "Combat::Resolve");
    boundary!(CombatSet::ContentFlavor, CombatSet::Settle, "Combat::ContentFlavor");
    boundary!(P::Combat, P::PresentationSync, "Combat");
    boundary!(P::CoreSimulation, P::FeatureCollection, "CoreSimulation");
    boundary!(P::FeatureCollection, P::FeatureInteraction, "FeatureCollection");
    boundary!(P::FeatureInteraction, P::LdtkRuntimeSpine, "FeatureInteraction");
    boundary!(P::LdtkRuntimeSpine, P::EncounterSimulation, "LdtkRuntimeSpine");
    boundary!(P::EncounterSimulation, P::Cutscene, "EncounterSimulation");
    boundary!(P::Cutscene, P::GameplayEffects, "Cutscene");
    boundary!(P::GameplayEffects, P::Progression, "GameplayEffects");
    boundary!(P::Progression, P::ResetProcessing, "Progression");
    boundary!(P::ResetProcessing, P::FeatureViewSync, "ResetProcessing");
}

/// The reader that drains `M` (a drained channel has one) is about to take the
/// messages `ids`: how many of the oldest it drops (see
/// [`InTickWindow::admit_drained`]). Without the contract installed, none.
pub fn admit_drained<M: Message>(world: &mut World, reader: &str, ids: std::ops::Range<usize>) -> usize {
    world.get_resource_mut::<InTickWindow<M>>().map_or(0, |mut window| window.admit_drained(&reader, ids))
}
