//! Progression-phase schedule plugin.
//!
//! Boss-encounter advance, quest event
//! pumping, room-metadata/music/portal sync, map-menu visit tracking,
//! and the populate-from-LDtk-and-save registry refreshers all run in
//! `Platformer2dSimulationPhase::Progression`.
//!
//! Extracted from `app/plugins.rs` (ecs-cleanup-plan #8) so the top-level
//! simulation orchestration reads as a list of named domain plugins.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
use ambition_platformer2d_shared_tangle::schedule::ProgressionSet;
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;

/// Schedules the `Platformer2dSimulationPhase::Progression` system chain plus the
/// registry-populate systems that share the same set.
pub struct ProgressionSchedulePlugin;

impl Plugin for ProgressionSchedulePlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        // R5 encounter-script messages: the named gate (rope cut / hazard impact
        // / cues) + the on-death payload-release signal.
        // ADR 0020 / Q19: mount dissolution. Written in the `Combat` set (earlier
        // this frame) by `enforce_mount_rider_link`; it now has TWO readers —
        // `rebuild_dismounted_rider_brains`, chained straight behind the writer,
        // and `notify_bosses_on_mount_death` at the head of the boss chain below,
        // which turns it into a rider boss's `mount_died` external phase.
        app.add_message::<ambition_platformer2d_shared_tangle::body::MountDied>();
        // P0.2: the phase machine's own transition edge. Written by `update_boss_encounters` in
        // `BossAdvance` where the swap is committed, consumed by
        // `boss_phase_transition_feedback` in `BossHazards` — the next set in the same chain,
        // so delivery is same-frame by construction.
        //
        // ⛔ BOTH OF THESE ARE `clear_message_on_rollback`, and the registrations
        // say why: a same-frame handshake still leaves a READER CURSOR behind,
        // and a rewind that does not reset it replays an abandoned branch's
        // messages. `BossPhaseChanged` is registered in
        // `ambition_boss_encounter::rollback_registration`, `MountDied` in
        // `shared_tangle`. Never crossing a frame boundary is what makes them
        // in-tick channels; it is NOT a reason to leave them out of the sweep,
        // and the next message added here owes the same registration.
        app.configure_sets(
            sim,
            (
                ProgressionSet::BossAdvance,
                ProgressionSet::BossHazards,
                ProgressionSet::Quest,
                ProgressionSet::WorldSync,
                ProgressionSet::Map,
            )
                .chain()
                .in_set(Platformer2dSimulationPhase::Progression),
        );
        // ⭐ THE EIGHT BOSS SYSTEMS THAT STOOD HERE NOW INSTALL THEMSELVES.
        // `ambition_boss_encounter::BossEncounterSimulationPlugin` owns them,
        // their three messages and their two resources, and names
        // `ProgressionSet::BossAdvance` / `BossHazards` — the vocabulary this
        // file still configures. The composition keeps the ORDERING; the
        // capability keeps its systems. See
        // `docs/planning/engine/architecture.md` (decomposition doctrine).
        app.add_systems(
            sim,
            (
                // Not during a room replay: only the replayed room is live
                // then, so its memory of the live rooms would shrink to that
                // one and the others would be entered again after it.
                crate::quest::push_room_entered_quest_events.run_if(bevy::ecs::schedule::common_conditions::not(
                    bevy::ecs::schedule::common_conditions::resource_exists::<
                        ambition_platformer2d_shared_tangle::lifecycle::RoomReplay,
                    >,
                )),
                // Only with an event to apply: it took the registry mutably
                // each tick, so the registry read as changed each tick.
                ambition_persistence::quest::apply_quest_advance_events.run_if(
                    |registry: bevy::prelude::Res<ambition_persistence::quest::QuestRegistry>| {
                        registry.has_pending_events()
                    },
                ),
            )
                .chain()
                .in_set(ProgressionSet::Quest),
        );
        app.add_systems(
            sim,
            // Portal lifecycle: advance every registered portal's phase from its
            // switch state + per-phase timers.
            ambition_platformer2d_session::rooms::tick_portal_phases_system
                .in_set(ProgressionSet::WorldSync),
        );
        // Door locks: ask each lock's condition, then move its bars or chains
        // toward it. Only while a game has locks.
        app.add_systems(
            sim,
            (
                ambition_platformer2d_world::rooms::ask_door_lock_conditions,
                ambition_platformer2d_session::rooms::tick_door_lock_phases_system,
            )
                .chain()
                .run_if(|locks: bevy::prelude::Res<ambition_platformer2d_world::rooms::DoorLockRegistry>| {
                    locks.iter().next().is_some()
                })
                .after(ambition_encounter::switches::SwitchActivationDrained)
                .in_set(ProgressionSet::WorldSync),
        );
        // The terminal's requests: the channel is the host-intent ledger's
        // (`HostIntentPlugin`); it is named here too so a composition without
        // the ledger still builds this system. `add_message` is idempotent.
        app.add_message::<ambition_platformer2d_world::rooms::GateTerminalIntent>();
        // What a dial taught, for a game's own record of known addresses.
        app.add_message::<ambition_platformer2d_world::rooms::GateAddressLearned>();
        // The gate network: a terminal opens at its switch's press, a dial
        // opens a link, and the link commands its rings' portal phases. After
        // the switch drain (it reads the press) and before the portal tick (it
        // reads the links), so a dial boots its ring on the tick it is made.
        app.add_systems(
            sim,
            // Off room replays (ISL-2d): a link joins two rooms and runs out on
            // world time, which a replay's ticks would count a second time.
            // Its dials are the host's intents, read on live ticks.
            ambition_platformer2d_session::rooms::gate_network::run_gate_network
                .run_if(ambition_platformer2d_session::rooms::gate_network::the_gate_network_has_work)
                .run_if(not(resource_exists::<ambition_platformer2d_shared_tangle::lifecycle::RoomReplay>))
                .after(ambition_encounter::switches::SwitchActivationDrained)
                .before(ambition_platformer2d_session::rooms::tick_portal_phases_system)
                .in_set(ProgressionSet::WorldSync),
        );
        // ⭐ THE MAP OWNS ITS SIMULATION HALF, completing the split its input/view half
        // already had: this composition named both private systems and their phase.
        // ⚠ Deliberately a SEPARATE installer from `install_map_menu_systems` — that one
        // requires a windowed host's input stack and this one requires nothing, so a
        // headless simulation can keep its map facts true without supplying input it has
        // no use for.
        #[cfg(feature = "map")]
        ambition_menu::map::install_map_simulation_systems(app, sim);

        // ⛔⛤ **THE DEV-TOOLS INSPECTOR MIRROR LEFT THIS SCHEDULE, 2026-09-14.**
        // It is a body→panel presentation copy and now runs in `Update`; ordering
        // it inside the simulation's Progression phase would have been configuring
        // a set with no members here, which reads exactly like a live edge. Its
        // set keeps its name for any composition that wants to order against it —
        // in `Update`. See `DevToolsSimPlugin`.
        // The generic encounter lifecycle reducer (E8 — a DOMAIN set, its
        // system lives in `EncounterRegistryPlugin`): runs after the boss wrap
        // + participant-liveness refresh (`update_encounter_progress`) so this
        // frame's commands and liveness reduce this frame; the wave/boss
        // EFFECT adapters order themselves `.after(EncounterLifecycleSet)`.
        app.configure_sets(
            sim,
            ambition_encounter::EncounterLifecycleSet
                .after(ProgressionSet::BossAdvance)
                .before(ProgressionSet::BossHazards),
        );

        // Anchor the content slots into the engine chain at their exact former
        // positions. Content plugins register `.in_set(the slot)`; ordering is
        // preserved byte-for-byte because each slot pins the SAME `.after`/
        // `.before` engine neighbors the wedged system had.
        use ambition_boss_encounter::{ContentEncounterVictorySet, ContentQuestRewardSet};
        app.configure_sets(
            sim,
            ContentEncounterVictorySet
                .after(ProgressionSet::BossHazards)
                .before(ProgressionSet::Quest),
        );
        app.configure_sets(
            sim,
            ContentQuestRewardSet
                .after(ProgressionSet::Quest)
                .before(ProgressionSet::WorldSync),
        );

        // The wave encounters are built per live room, every tick a live room lacks its
        // occurrences: a new room gets them the tick after its commit, and a fresh run's
        // empty save rebuilds them. (The boss registry's population is the boss plugin's.)
        app.add_systems(
            sim,
            ambition_encounter_features::project_live_encounter_occurrences
                .in_set(Platformer2dSimulationPhase::Progression)
                .in_set(ambition_platformer2d_shared_tangle::capability::CapabilitySet(
                    ambition_platformer2d_shared_tangle::capability::Capability::Encounters,
                )),
        );
    }
}
