//! Wave POLICY: the spawn-cadence director for wave/arena encounters.
//!
//! Generic lifecycle state lives in [`EncounterLifecycle`](crate::EncounterLifecycle);
//! this module owns only wave-specific spawn cadence. Completion is not decided
//! here: the director publishes the
//! [`WAVES_EXHAUSTED_SIGNAL`] once the last wave has fully spawned, and the
//! authored objective ("that signal received AND every minion defeated")
//! completes through the generic reducer like any other encounter.

use bevy::prelude::Component;

use crate::objective::{EncounterObjective, Objective};
use crate::participants::{EncounterParticipant, EncounterParticipants, EncounterRole};
use crate::{EncounterEvent, EncounterMobSpec, EncounterPhase, EncounterSpec};

/// Stable signal the wave director publishes when every authored wave has
/// fully spawned (content publishes facts; generic objectives consume them).
pub const WAVES_EXHAUSTED_SIGNAL: &str = "waves_exhausted";

/// Extra breathing room between waves after the previous wave is fully defeated.
///
/// This is intentionally short: long enough for the player and the adaptive
/// music to register that the fight escalated, but not long enough to make the
/// encounter feel idle.
pub const ENCOUNTER_INTER_WAVE_DELAY_SECONDS: f32 = 0.70;

fn add_inter_wave_delay(mobs: &[EncounterMobSpec]) -> Vec<EncounterMobSpec> {
    mobs.iter()
        .cloned()
        .map(|mut mob| {
            mob.delay += ENCOUNTER_INTER_WAVE_DELAY_SECONDS;
            mob
        })
        .collect()
}

/// Per-activation run state of the wave director. Reset when the lifecycle
/// returns to `Inactive` (fresh attempt).
#[derive(Clone, Debug, Default)]
pub struct EncounterRun {
    /// The wave currently spawning/fighting; `None` until the first Active
    /// tick arms wave 0.
    pub wave_index: Option<usize>,
    /// MobSpecs the active wave hasn't spawned yet (entries drop out when
    /// their delay elapses).
    pub pending: Vec<EncounterMobSpec>,
    /// Seconds since the active wave started.
    pub wave_elapsed: f32,
    /// Whether [`WAVES_EXHAUSTED_SIGNAL`] was already published this
    /// activation.
    pub exhausted_signaled: bool,
    /// Each position follows its current occupant by participant ID.
    formation: Vec<(String, EncounterMobSpec)>,
    escort: Vec<(String, EncounterMobSpec)>,
    defeats: usize,
}

/// The wave policy COMPONENT: the authored spec plus the live spawn-cadence
/// run. Lives beside the generic lifecycle on a wave encounter entity;
/// a boss wrap or signal-driven encounter simply has no `EncounterWaves`.
#[derive(Component, Clone, Debug)]
pub struct EncounterWaves {
    pub spec: EncounterSpec,
    pub run: EncounterRun,
    /// Bumped each time a unique mob id needs to be generated. Lets
    /// successive encounter attempts produce non-colliding ids. Deliberately
    /// NOT reset per activation.
    pub spawn_counter: u32,
}

impl EncounterWaves {
    pub fn new(spec: EncounterSpec) -> Self {
        Self {
            spec,
            run: EncounterRun::default(),
            spawn_counter: 0,
        }
    }

    /// The generic objective this wave spec completes through: every authored
    /// wave fully spawned (the director's signal) and every minion defeated.
    /// A spec with no waves completes on the signal alone (nothing to defeat).
    pub fn objective(&self) -> EncounterObjective {
        let exhausted = Objective::ReceiveSignal(WAVES_EXHAUSTED_SIGNAL.to_string());
        let win = if self.spec.waves.is_empty() {
            exhausted
        } else {
            Objective::All(vec![
                exhausted,
                Objective::AllWithRoleDefeated(EncounterRole::Minion),
            ])
        };
        EncounterObjective::win(win)
    }

    /// Live minions still standing (dead members are retained for the
    /// objective, so this filters on `alive`).
    pub fn alive_minions(participants: &EncounterParticipants) -> usize {
        participants
            .with_role(EncounterRole::Minion)
            .filter(|m| m.alive)
            .count()
    }

    /// Mobs the HUD should report as remaining: not-yet-spawned plus alive.
    pub fn remaining_mobs(&self, participants: &EncounterParticipants) -> usize {
        self.run.pending.len() + Self::alive_minions(participants)
    }

    /// Whether the current wave's reinforcements have arrived: the wave
    /// authors at least one mob with a positive `delay`, and every mob of
    /// the wave has spawned. The answer follows the authored delays, so a
    /// reader (the adaptive music's reinforced state) needs no timing of its
    /// own.
    pub fn reinforcements_arrived(&self) -> bool {
        let Some(wave) = self.run.wave_index.and_then(|index| self.spec.waves.get(index)) else {
            return false;
        };
        wave.mobs.iter().any(|mob| mob.delay > 0.0) && self.run.pending.is_empty()
    }

    /// Fresh attempt — called by the adapter when the lifecycle returns to
    /// `Inactive`. (`spawn_counter` survives so mob ids never collide.)
    pub fn reset_run(&mut self) {
        self.run = EncounterRun::default();
    }

    fn spawn(
        counter: &mut u32,
        encounter: &str,
        wave_index: usize,
        mob: &EncounterMobSpec,
        participants: &mut EncounterParticipants,
        events: &mut Vec<EncounterEvent>,
    ) -> String {
        *counter = counter.saturating_add(1);
        let id = format!(
            "encounter:{}:w{}:{}",
            encounter, wave_index, counter
        );
        events.push(EncounterEvent::EnemySpawned {
            kind: mob.kind.clone(),
        });
        events.push(EncounterEvent::SpawnCommand {
            id: id.clone(),
            character: mob.character.clone(),
            kind: mob.kind.clone(),
            pos: mob.spawn,
            size: mob.size,
        });
        participants.members.push(EncounterParticipant::spawned(
            id.clone(),
            None,
            EncounterRole::Minion,
        ));
        id
    }

    /// Advance the spawn cadence one `Active` tick. Appends spawned `Minion`
    /// participants, emits `WaveStarted`/`EnemySpawned`/`SpawnCommand` events,
    /// and returns `true` when [`WAVES_EXHAUSTED_SIGNAL`] should be published
    /// this tick (once per activation). Pure — the ECS adapter applies the
    /// spawn commands and routes the signal through the command ingress.
    pub fn tick_active(
        &mut self,
        dt: f32,
        participants: &mut EncounterParticipants,
        events: &mut Vec<EncounterEvent>,
    ) -> bool {
        // Arm wave 0 on the first Active tick of this activation.
        if self.run.wave_index.is_none() {
            if self.spec.waves.is_empty() {
                return self.mark_exhausted();
            }
            self.run.wave_index = Some(0);
            self.run.pending = self.spec.waves[0].mobs.clone();
            self.run.wave_elapsed = 0.0;
            events.push(EncounterEvent::WaveStarted {
                wave_index: 0,
                label: self.spec.waves[0].label.clone(),
            });
        }
        let Some(wave_index) = self.run.wave_index else {
            return false;
        };
        self.run.wave_elapsed += dt;

        let next_wave = wave_index + 1;
        let threshold = self.spec.waves.get(next_wave).and_then(|wave| wave.reinforce_after);
        let alive = |members: &EncounterParticipants, id: &str| {
            members.members.iter().rev().any(|m| m.id == id && m.alive)
        };
        if self.run.formation.iter().any(|(id, _)| !alive(participants, id)) {
            // A simultaneous loss must not send a new escort into a retreat.
            self.run.escort.clear();
            if threshold.is_none() {
                self.run.formation.clear();
            }
        }
        let mut spawn = |index, mob: &EncounterMobSpec, members: &mut EncounterParticipants| {
            Self::spawn(&mut self.spawn_counter, &self.spec.id, index, mob, members, events)
        };
        for (index, slots) in [
            (wave_index.saturating_sub(1), &mut self.run.escort),
            (wave_index, &mut self.run.formation),
        ] {
            for (id, mob) in slots {
                if !alive(participants, id) {
                    *id = spawn(index, mob, participants);
                    if index == wave_index {
                        self.run.defeats += 1;
                    }
                }
            }
        }

        // Spawn pending mobs whose delay has elapsed → a `SpawnCommand` the
        // adapter applies + a live `Minion` participant (spawned + owned).
        let mut still_pending = Vec::with_capacity(self.run.pending.len());
        for mob in std::mem::take(&mut self.run.pending) {
            if mob.delay <= self.run.wave_elapsed {
                let id = spawn(wave_index, &mob, participants);
                if threshold.is_some() || !self.run.escort.is_empty() {
                    self.run.formation.push((id, mob));
                }
            } else {
                still_pending.push(mob);
            }
        }
        self.run.pending = still_pending;

        let advance = match threshold {
            Some(n) => self.run.defeats >= n,
            None => self.run.pending.is_empty() && Self::alive_minions(participants) == 0,
        };
        if self.run.pending.is_empty() && advance {
            if let Some(next) = self.spec.waves.get(next_wave) {
                self.run.wave_index = Some(next_wave);
                self.run.pending = if threshold.is_some() {
                    self.run.escort = std::mem::take(&mut self.run.formation);
                    next.mobs.clone()
                } else {
                    add_inter_wave_delay(&next.mobs)
                };
                self.run.defeats = 0;
                self.run.wave_elapsed = 0.0;
                events.push(EncounterEvent::WaveStarted {
                    wave_index: next_wave,
                    label: next.label.clone(),
                });
                return false;
            }
        }

        // Every authored wave has fully spawned → publish the exhaustion
        // signal (the objective then completes when the last minion falls).
        if self.run.pending.is_empty()
            && self.run.escort.is_empty()
            && self.run.wave_index == Some(self.spec.waves.len().saturating_sub(1))
        {
            return self.mark_exhausted();
        }
        false
    }

    fn mark_exhausted(&mut self) -> bool {
        if self.run.exhausted_signaled {
            return false;
        }
        self.run.exhausted_signaled = true;
        true
    }

    pub fn hud_summary(
        &self,
        phase: EncounterPhase,
        participants: &EncounterParticipants,
    ) -> String {
        let id = self.spec.id.as_str();
        match phase {
            EncounterPhase::Inactive => format!("[{id}] inactive"),
            EncounterPhase::Starting { remaining } => {
                let bar = countdown_bar(remaining, 3.0);
                format!("[{id}] LOCKED IN — wave 1 in {remaining:.1}s {bar}")
            }
            EncounterPhase::Active => {
                let wave_index = self.run.wave_index.unwrap_or(0);
                let total = self.spec.waves.len();
                let label = self
                    .spec
                    .waves
                    .get(wave_index)
                    .map(|w| w.label.as_str())
                    .unwrap_or("wave");
                let remaining = self.remaining_mobs(participants);
                format!(
                    "[{id}] WAVE {}/{} :: {label} :: {} left",
                    wave_index + 1,
                    total,
                    remaining
                )
            }
            EncounterPhase::Completed => format!("[{id}] CLEARED"),
            EncounterPhase::Failed => format!("[{id}] FAILED — reset to retry"),
        }
    }
}

/// The camera zoom the active encounters want this frame: the max authored
/// [`EncounterCameraZoom`](crate::EncounterCameraZoom) over every in-flight
/// encounter (`1.0` if none). `max` (not first) so the
/// result is order-independent — the encounter entities are queried, and
/// query order is not stable. Generic over the LIFECYCLE (E12): never asks
/// what kind of encounter wants the zoom.
pub fn active_encounter_camera_zoom(
    states: impl IntoIterator<Item = (EncounterPhase, f32)>,
) -> f32 {
    let mut zoom = 1.0_f32;
    for (phase, camera_zoom) in states {
        if phase.in_flight() {
            zoom = zoom.max(camera_zoom);
        }
    }
    zoom
}

/// The zoom each live room's in-flight encounters want: what the encounter
/// domain publishes to the camera
/// (`ambition_platformer2d_shared_tangle::camera_ease::RoomZoomRequests`)
/// each tick. An encounter zooms the views of its own room only.
pub fn encounter_room_zooms(
    states: impl IntoIterator<
        Item = (
            Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
            EncounterPhase,
            f32,
        ),
    >,
) -> Vec<(Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, f32)> {
    let mut by_room: std::collections::BTreeMap<_, Vec<(EncounterPhase, f32)>> =
        std::collections::BTreeMap::new();
    for (room, phase, zoom) in states {
        by_room.entry(room).or_default().push((phase, zoom));
    }
    by_room.into_iter().map(|(room, states)| (room, active_encounter_camera_zoom(states))).collect()
}

fn countdown_bar(remaining: f32, total: f32) -> String {
    if total <= 0.0 {
        return String::new();
    }
    let ratio = (1.0 - (remaining / total).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let filled = (ratio * 8.0).round() as usize;
    let empty = 8usize.saturating_sub(filled);
    format!("[{}{}]", "#".repeat(filled), ".".repeat(empty))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifecycle::{EncounterCommandKind, EncounterLifecycle};
    use crate::spec::{EncounterMobSpec, EncounterSpec, EncounterWaveSpec};
    use ambition_interaction::PickupKind;

    fn wave(label: &str, mob_count: usize) -> EncounterWaveSpec {
        EncounterWaveSpec {
            reinforce_after: None,
            label: label.into(),
            mobs: (0..mob_count)
                .map(|i| EncounterMobSpec::new(format!("mob_{i}"), [0.0, 0.0]))
                .collect(),
        }
    }

    fn spec(waves: Vec<EncounterWaveSpec>) -> EncounterSpec {
        EncounterSpec {
            id: "test_enc".into(),
            room_id: "test_enc".into(),
            waves,
            trigger_min: [0.0, 0.0],
            trigger_size: [100.0, 100.0],
            camera_zoom: 1.2,
            lock_wall: None,
            intro_seconds: 0.0,
            music_track: String::new(),
            reward: PickupKind::Health { amount: 2 },
        }
    }

    /// Drive one wave-encounter tick the way the ECS adapter does: director
    /// cadence, then the generic reducer with the director's objective.
    fn drive(
        waves: &mut EncounterWaves,
        lifecycle: &mut EncounterLifecycle,
        participants: &mut EncounterParticipants,
        dt: f32,
    ) -> Vec<EncounterEvent> {
        let mut events = Vec::new();
        let mut commands = Vec::new();
        if lifecycle.phase == EncounterPhase::Active
            && waves.tick_active(dt, participants, &mut events)
        {
            commands.push(EncounterCommandKind::Signal(
                WAVES_EXHAUSTED_SIGNAL.to_string(),
            ));
        }
        let objective = waves.objective();
        events.extend(lifecycle.reduce(dt, commands.iter(), participants, Some(&objective)));
        events
    }

    fn kill_all(participants: &mut EncounterParticipants) {
        for m in &mut participants.members {
            m.alive = false;
        }
    }

    #[test]
    fn a_reinforced_line_replaces_losses_until_a_leader_falls() {
        let mut leaders = wave("leaders", 2);
        leaders.reinforce_after = Some(2);
        let mut waves = EncounterWaves::new(spec(vec![wave("line", 2), leaders]));
        let mut members = EncounterParticipants::default();
        let tick = |waves: &mut EncounterWaves, members: &mut EncounterParticipants| {
            waves.tick_active(1.0 / 60.0, members, &mut Vec::new())
        };
        tick(&mut waves, &mut members);
        members.members[0].alive = false;
        tick(&mut waves, &mut members);
        assert_eq!(EncounterWaves::alive_minions(&members), 2);
        assert_eq!(waves.run.wave_index, Some(0));
        members.members[2].alive = false;
        tick(&mut waves, &mut members);
        tick(&mut waves, &mut members);
        assert_eq!(EncounterWaves::alive_minions(&members), 4);
        members.members[1].alive = false;
        assert!(!tick(&mut waves, &mut members));
        assert_eq!(EncounterWaves::alive_minions(&members), 4);
        // A leader and a member of the line fall on the same tick.
        members.members[4].alive = false;
        members.members[3].alive = false;
        assert!(tick(&mut waves, &mut members));
        assert_eq!(EncounterWaves::alive_minions(&members), 2);
        kill_all(&mut members);
        assert!(!tick(&mut waves, &mut members));
        assert_eq!(EncounterWaves::alive_minions(&members), 0);
    }

    #[test]
    fn defeating_the_last_mob_of_the_last_wave_completes_through_the_objective() {
        let mut waves = EncounterWaves::new(spec(vec![wave("only", 1)]));
        let mut lc = EncounterLifecycle::default();
        let mut parts = EncounterParticipants::default();
        lc.reduce(0.0, [&EncounterCommandKind::Start], &parts, None);
        assert_eq!(lc.phase, EncounterPhase::Active);

        // First Active tick: wave 0 arms + its mob spawns + exhaustion signals
        // (single wave, fully spawned) — but the minion is alive, so the
        // encounter stays Active.
        let events = drive(&mut waves, &mut lc, &mut parts, 0.1);
        assert!(events
            .iter()
            .any(|e| matches!(e, EncounterEvent::WaveStarted { wave_index: 0, .. })));
        assert!(events
            .iter()
            .any(|e| matches!(e, EncounterEvent::SpawnCommand { .. })));
        assert_eq!(lc.phase, EncounterPhase::Active, "minion still alive");

        // The minion dies → the generic objective completes the lifecycle.
        kill_all(&mut parts);
        let events = drive(&mut waves, &mut lc, &mut parts, 0.1);
        assert_eq!(lc.phase, EncounterPhase::Completed);
        assert!(events.contains(&EncounterEvent::Completed));
        assert!(events.contains(&EncounterEvent::LockChanged { locked: false }));
    }

    #[test]
    fn defeating_a_wave_advances_to_the_next_and_does_not_complete_early() {
        let mut waves = EncounterWaves::new(spec(vec![wave("first", 1), wave("second", 2)]));
        let mut lc = EncounterLifecycle::default();
        let mut parts = EncounterParticipants::default();
        lc.reduce(0.0, [&EncounterCommandKind::Start], &parts, None);

        drive(&mut waves, &mut lc, &mut parts, 0.1); // arm + spawn wave 0
        kill_all(&mut parts);
        let events = drive(&mut waves, &mut lc, &mut parts, 0.1);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, EncounterEvent::WaveStarted { wave_index: 1, .. })),
            "advanced to the second wave"
        );
        assert_eq!(
            lc.phase,
            EncounterPhase::Active,
            "wave-1 mobs dead but wave 2 pending — the exhaustion signal has \
             not fired, so the objective must NOT complete between waves"
        );

        // Let the inter-wave delay elapse so wave 2 spawns, then kill them.
        let mut guard = 0;
        while EncounterWaves::alive_minions(&parts) == 0 {
            drive(&mut waves, &mut lc, &mut parts, 0.5);
            guard += 1;
            assert!(guard < 10, "wave 2 must spawn");
        }
        kill_all(&mut parts);
        drive(&mut waves, &mut lc, &mut parts, 0.1);
        assert_eq!(lc.phase, EncounterPhase::Completed);
    }

    #[test]
    fn an_encounter_with_no_waves_completes_on_the_exhaustion_signal_alone() {
        let mut waves = EncounterWaves::new(spec(vec![]));
        let mut lc = EncounterLifecycle::default();
        let mut parts = EncounterParticipants::default();
        lc.reduce(0.0, [&EncounterCommandKind::Start], &parts, None);
        drive(&mut waves, &mut lc, &mut parts, 0.1);
        assert_eq!(lc.phase, EncounterPhase::Completed);
    }

    #[test]
    fn delayed_mobs_spawn_when_their_delay_elapses() {
        let mut delayed = wave("delayed", 2);
        delayed.mobs[1].delay = 1.0;
        let mut waves = EncounterWaves::new(spec(vec![delayed]));
        let mut lc = EncounterLifecycle::default();
        let mut parts = EncounterParticipants::default();
        lc.reduce(0.0, [&EncounterCommandKind::Start], &parts, None);

        let events = drive(&mut waves, &mut lc, &mut parts, 0.1);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, EncounterEvent::SpawnCommand { .. }))
                .count(),
            1,
            "only the undelayed mob spawns on the first tick"
        );
        assert!(!waves.run.exhausted_signaled, "a mob is still pending");

        let events = drive(&mut waves, &mut lc, &mut parts, 1.5);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, EncounterEvent::SpawnCommand { .. }))
                .count(),
            1,
            "the delayed mob spawns once its delay elapses"
        );
        assert!(waves.run.exhausted_signaled);
    }

    /// The reinforced state follows the authored delay, not a reader's own
    /// timing: it holds once the delayed mob has spawned, and never for a
    /// wave that authors no delay.
    #[test]
    fn reinforcements_arrive_when_the_delayed_mobs_have_spawned() {
        let mut delayed = wave("delayed", 2);
        delayed.mobs[1].delay = 1.0;
        let mut waves = EncounterWaves::new(spec(vec![delayed]));
        let mut lc = EncounterLifecycle::default();
        let mut parts = EncounterParticipants::default();
        lc.reduce(0.0, [&EncounterCommandKind::Start], &parts, None);
        drive(&mut waves, &mut lc, &mut parts, 0.1);
        assert!(!waves.reinforcements_arrived(), "the delayed mob is still pending");
        drive(&mut waves, &mut lc, &mut parts, 1.5);
        assert!(waves.reinforcements_arrived());

        let mut plain = EncounterWaves::new(spec(vec![wave("plain", 2)]));
        let mut lc = EncounterLifecycle::default();
        let mut parts = EncounterParticipants::default();
        lc.reduce(0.0, [&EncounterCommandKind::Start], &parts, None);
        drive(&mut plain, &mut lc, &mut parts, 0.1);
        assert!(!plain.reinforcements_arrived(), "a wave with no delayed mob has no reinforcements");
    }

    #[test]
    fn reset_run_arms_a_fresh_attempt_with_non_colliding_ids() {
        let mut waves = EncounterWaves::new(spec(vec![wave("only", 1)]));
        let mut parts = EncounterParticipants::default();
        let mut events = Vec::new();
        waves.tick_active(0.1, &mut parts, &mut events);
        let first_ids: Vec<String> = parts.members.iter().map(|m| m.id.clone()).collect();

        waves.reset_run();
        parts.members.clear();
        assert!(waves.run.wave_index.is_none());
        assert!(!waves.run.exhausted_signaled);
        let mut events = Vec::new();
        waves.tick_active(0.1, &mut parts, &mut events);
        for m in &parts.members {
            assert!(
                !first_ids.contains(&m.id),
                "spawn_counter survives reset so ids never collide"
            );
        }
    }

    #[test]
    fn remaining_mobs_counts_pending_plus_alive() {
        let mut delayed = wave("w", 2);
        delayed.mobs[1].delay = 5.0;
        let mut waves = EncounterWaves::new(spec(vec![delayed]));
        let mut parts = EncounterParticipants::default();
        let mut events = Vec::new();
        waves.tick_active(0.1, &mut parts, &mut events);
        assert_eq!(waves.remaining_mobs(&parts), 2, "1 pending + 1 alive");
        kill_all(&mut parts);
        assert_eq!(waves.remaining_mobs(&parts), 1, "1 pending + 0 alive");
    }

    /// An encounter zooms only the views of its own live room. The first
    /// room has an active encounter that wants 1.2; the second has one that
    /// is not in flight (1.5), so it is asked for scale.
    #[test]
    fn an_encounter_zooms_only_its_own_live_room() {
        use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
        let first = Some(LiveRoomInstance::ACTIVATION.next());
        let second = first.map(LiveRoomInstance::next);
        assert_eq!(
            encounter_room_zooms([
                (first, EncounterPhase::Active, 1.2),
                (second, EncounterPhase::Inactive, 1.5),
            ]),
            vec![(first, 1.2), (second, 1.0)],
        );
    }

    #[test]
    fn camera_zoom_reads_in_flight_encounters_only() {
        assert_eq!(
            active_encounter_camera_zoom([(EncounterPhase::Active, 1.2)]),
            1.2
        );
        assert_eq!(
            active_encounter_camera_zoom([(EncounterPhase::Completed, 1.2)]),
            1.0
        );
    }
}
