//! Content encounter customers on the GENERIC lifecycle (E13).
//!
//! A signal encounter is a signal-driven, NO-ACTOR puzzle the pack's rules
//! declare (`signal_encounters` in `ambition_rules.ron`, by encounter id):
//! the Noether attunement in the symmetry room (the Noether Chamber) is one.
//! Flip the chamber's gravity through all four kernel faces and it completes:
//! every symmetry visited, every conservation law honored.
//!
//! The generic encounter contract this module proves (docs/systems/boss-encounter-architecture.md): content
//! adds rules WITHOUT adding another lifecycle, objective evaluator, cleanup
//! path, or presentation authority. Everything here is either generic
//! vocabulary (the authority components at spawn) or an effect CONSUMER (the
//! celebration off the generic `Completed` event). The engine names none of
//! it; the lifecycle reducer decides everything. No puzzle is named here
//! either: its id, signals, banner and flag are the pack's.
//!
//! The commands are in the level: each kernel switch's `on_activate` line
//! signals the attunement, and the chamber's `while_live` line starts it.

use bevy::prelude::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use ambition_encounter::{
    Encounter, EncounterEvent, EncounterEventMsg, EncounterLifecycle, EncounterObjective,
    EncounterParticipants, Objective,
};
use ambition_persistence::save_data::PersistedEncounterState;
use ambition_platformer2d_shared_tangle::schedule::{
    Platformer2dSimulationPhase, SimScheduleExt,
};

/// Spawn each declared signal encounter's authority once: the generic
/// component set and nothing else (no waves, no participants, no bespoke
/// state). A save that holds its flag builds it completed.
///
/// SESSION-SCOPED, like every encounter authority: the session that activated
/// the puzzle owns it, so retirement tears it down and the next session's
/// spawn cannot mint a duplicate `SimId:encounter`. A shell host at a
/// non-gameplay route sleeps; a headless app without session lifecycle gets
/// the unscoped legacy mode.
pub fn spawn_signal_encounters(
    mut commands: ambition_platformer2d_shared_tangle::lifecycle::SessionCommands,
    existing: Query<&Encounter>,
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    tuning: Res<crate::tuning::AmbitionTuning>,
) {
    let Some(scope) = commands.spawn_scope() else {
        return;
    };
    for (id, puzzle) in &tuning.0.signal_encounters {
        if existing.iter().any(|encounter| encounter.id == *id) {
            continue;
        }
        // `Untouched` maps to `Inactive`, which is `default()`'s phase.
        let lifecycle = EncounterLifecycle::from_persisted(
            0.0,
            if save.data().flag(&puzzle.flag) {
                PersistedEncounterState::Cleared
            } else {
                PersistedEncounterState::Untouched
            },
        );
        let mut entity = commands.spawn((
            Encounter::new(id.clone()),
            ambition_platformer2d_shared_tangle::sim_id::SimId::encounter(id),
            lifecycle,
            EncounterObjective::win(Objective::All(
                puzzle.signals.iter().map(|signal| Objective::ReceiveSignal(signal.clone())).collect(),
            )),
            EncounterParticipants::default(),
        ));
        scope.apply_to(&mut entity);
    }
}

/// Effect CONSUMER: the generic `Completed` event pays a signal encounter
/// out: its banner and its save flag. No lifecycle authority here; the
/// reducer already decided.
pub fn celebrate_signal_encounters(
    mut events: ReplayMessageReader<EncounterEventMsg>,
    mut banners: MessageWriter<
        ambition_combat::events::GameplayBannerRequested,
    >,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
    tuning: Res<crate::tuning::AmbitionTuning>,
    // The flag is the room's act: held where rooms rewind alone, until its
    // tick is confirmed (CW3).
    mut quests: ResMut<ambition_persistence::quest::QuestRegistry>,
    mut hold: ambition_platformer2d_shared_tangle::lifecycle::SaveWriteHold,
    tick: Option<Res<ambition_time::SimTick>>,
) {
    let now = tick.map_or(0, |tick| tick.0);
    for msg in events.read() {
        if !matches!(msg.event, EncounterEvent::Completed) {
            continue;
        }
        let Some(puzzle) = tuning.0.signal_encounters.get(&msg.encounter) else {
            continue;
        };
        banners.write(
            ambition_combat::events::GameplayBannerRequested::in_room(
                msg.room,
                puzzle.banner.clone(),
                puzzle.banner_seconds,
            ),
        );
        let written = msg.room.map(|room| ambition_platformer2d_shared_tangle::lifecycle::RoomWrite { room, tick: now });
        ambition_platformer2d::runtime::effect_bus::write_flag(
            &mut save,
            &mut quests,
            &mut hold,
            puzzle.flag.clone(),
            true,
            written,
        );
    }
}

/// The content encounter customers' plugin: emitters before the generic
/// reducer, the celebration after it. Added by `AmbitionContentPlugin`.
pub struct AmbitionEncounterContentPlugin;

impl Plugin for AmbitionEncounterContentPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d::runtime::ScopedSystemsAppExt as _;
        let sim = app.sim_schedule();
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            // A room starts its puzzle in data: `symmetry_room`'s
            // `while_live` line is `encounter.start encounter:symmetry_attunement`.
            spawn_signal_encounters
                .in_set(Platformer2dSimulationPhase::GameplayEffects),
        );
        app.add_scoped_systems(
            sim,
            crate::AMBITION_RULES,
            celebrate_signal_encounters
                .run_if(ambition_platformer2d_core::a_message_waits::<EncounterEventMsg>)
                .in_set(Platformer2dSimulationPhase::Progression)
                .after(ambition_encounter::EncounterLifecycleSet),
        );
    }
}

#[cfg(test)]
mod tests;
