//! Integration tests for the encounter module: the wave adapter flow over the
//! generic lifecycle (start/wave/complete/fail/reset), multi-wave + delayed
//! sub-spawn timing, switch arming, LDtk loading of the `goblin_encounter`
//! fixture, reward-chest placement, and lock-wall sync.

use crate::*;
use ambition_platformer2d_interaction::switches::{EncounterSwitchIndex, EncounterSwitchLink};
use ambition_encounter::{
    ENCOUNTER_INTER_WAVE_DELAY_SECONDS, Encounter, EncounterCommandKind,
    EncounterEvent, EncounterLifecycle, EncounterMobSpec, EncounterParticipant,
    EncounterParticipants, EncounterPhase, EncounterRole, EncounterSpec,
    EncounterWaveSpec, EncounterWaves, LockWallSpec, WAVES_EXHAUSTED_SIGNAL, active_encounter_camera_zoom, encounter_reward_chest_pos,
};
use ambition_entity_catalog::placements::PlacementSchema;
use ambition_persistence::save_data::PersistedEncounterState;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;
use ambition_platformer2d_ldtk::LdtkProject;
use ambition_platformer2d_world::rooms::InteractionKindSpec;
use ambition_world_items::containers::ChestFeature;
use bevy::math::bounding::IntersectsVolume;

/// The sandbox world these tests read, as a plain value. No install, no
/// process global: each test names the manifest it loads through.
fn test_world_manifest() -> ambition_platformer2d_world::world_manifest::WorldManifest {
    use ambition_asset_manager::AssetId;
    use ambition_platformer2d_world::world_manifest::{WorldManifest, WorldSource};
    let worlds_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../game/ambition_content/assets/worlds");
    WorldManifest {
        entry_room: "central_hub_complex".to_string(),
        ron_rooms: Vec::new(),
        object_templates: Default::default(),
        worlds: vec![WorldSource {
            id: AssetId::new("world.sandbox_ldtk"),
            map_title: None, map_place: None, map_when_found: false, map_art: None,
            asset_path: "game://worlds/sandbox.ldtk".to_string(),
            loose_path: Some(worlds_dir.join("sandbox.ldtk")),
            embedded_text: None,
            embedded_scenery: None,
            embedded_bevy_path: Some("ambition_content/worlds/sandbox.ldtk"),
            required: true,
        }],
    }
}

/// A wave encounter's live authority set, as `project_live_encounter_occurrences`
/// spawns it (lifecycle + wave policy + objective + participants).
struct WaveEncounter {
    lifecycle: EncounterLifecycle,
    waves: EncounterWaves,
    parts: EncounterParticipants,
}

impl WaveEncounter {
    fn new(spec: EncounterSpec) -> Self {
        let lifecycle =
            EncounterLifecycle::from_persisted(spec.intro_seconds, PersistedEncounterState::Untouched,
        );
        Self {
            lifecycle,
            waves: EncounterWaves::new(spec),
            parts: EncounterParticipants::default(),
        }
    }

    /// Emit the Start command the trigger adapter writes on player entry.
    fn start(&mut self) -> Vec<EncounterEvent> {
        self.parts.members.clear();
        let objective = self.waves.objective();
        self.lifecycle.reduce(
            0.0,
            [&EncounterCommandKind::Start],
            &self.parts,
            Some(&objective),
        )
    }

    /// One adapter+reducer tick: director cadence while Active (publishing the
    /// exhaustion signal through the command ingress), then the generic
    /// reducer with the wave objective — exactly the shape
    /// `drive_wave_encounters` + `reduce_encounter_lifecycles` run per frame.
    fn tick(&mut self, dt: f32) -> Vec<EncounterEvent> {
        let mut events = Vec::new();
        let mut commands = Vec::new();
        if matches!(self.lifecycle.phase(), EncounterPhase::Active)
            && self.waves.tick_active(dt, &mut self.parts, &mut events)
        {
            commands.push(EncounterCommandKind::Signal(
                WAVES_EXHAUSTED_SIGNAL.to_string(),
            ));
        }
        let objective = self.waves.objective();
        events.extend(
            self.lifecycle
                .reduce(dt, commands.iter(), &self.parts, Some(&objective)),
        );
        events
    }
}

/// Mimic the host's liveness refresh reporting every live minion dead (the
/// director reads `participant.alive`, which the host sets from the runtime).
fn kill_all(parts: &mut EncounterParticipants) {
    for m in &mut parts.members {
        m.alive = false;
    }
}

fn lab_spec() -> EncounterSpec {
    EncounterSpec {
        id: "goblin_encounter".into(),
        room_id: "goblin_encounter".into(),
        waves: vec![
            EncounterWaveSpec {
                reinforce_after: None,
                label: "wave 1".into(),
                mobs: vec![EncounterMobSpec::new("dummy", [100.0, 100.0])],
            },
            EncounterWaveSpec {
                reinforce_after: None,
                label: "wave 2".into(),
                mobs: vec![
                    EncounterMobSpec::new("dummy", [120.0, 100.0]),
                    EncounterMobSpec::new("dummy", [180.0, 100.0]),
                ],
            },
        ],
        trigger_min: [0.0, 0.0],
        trigger_size: [400.0, 200.0],
        camera_zoom: 1.5,
        lock_wall: None,
        // Tests want immediate spawn on entry — skip the intro delay so the
        // first tick after Start can check the Active state.
        intro_seconds: 0.0,
        music_track: String::new(),
        reward: ambition_encounter::spec::default_encounter_reward(),
    }
}

/// The trigger-entry AABB test the adapter runs against the player body.
fn player_hits_trigger(spec: &EncounterSpec, pos: ae::Vec2, size: ae::Vec2) -> bool {
    let player_aabb = ae::aabb_from_min_size(
        ae::Vec2::new(pos.x - size.x * 0.5, pos.y - size.y * 0.5),
        size,
    );
    spec.trigger_aabb().intersects(&player_aabb)
}

#[test]
fn encounter_reward_defaults_to_small_heal_and_is_authorable() {
    use ambition_interaction::PickupKind;
    // Back-compat: the default reward stays the legacy small heal, so
    // specs that don't set `reward` behave exactly as before.
    assert_eq!(
        ambition_encounter::spec::default_encounter_reward(),
        PickupKind::Health { amount: 2 }
    );
    // Per-encounter authoring: a fight can now grant something else, and
    // it survives a serde roundtrip (data-authorable, not hardcoded at
    // the chest spawn site).
    let mut spec = lab_spec();
    spec.reward = PickupKind::Currency { amount: 25 };
    let ron = ron::to_string(&spec).expect("EncounterSpec should serialize");
    let back: EncounterSpec = ron::from_str(&ron).expect("EncounterSpec should deserialize");
    assert_eq!(back.reward, PickupKind::Currency { amount: 25 });
}

#[test]
fn entering_trigger_starts_first_wave() {
    let spec = lab_spec();
    // The adapter's trigger test: inside fires, and the Start command drives
    // the generic lifecycle into the first wave.
    assert!(player_hits_trigger(
        &spec,
        ae::Vec2::new(50.0, 50.0),
        ae::Vec2::new(20.0, 30.0)
    ));
    let mut enc = WaveEncounter::new(spec);
    let events = enc.start();
    assert!(enc.lifecycle.phase().locks_exits());
    assert!(events.contains(&EncounterEvent::Started));
    assert!(events.contains(&EncounterEvent::LockChanged { locked: true }));
    // First Active tick arms wave 0 and spawns its single mob.
    enc.tick(0.001);
    assert_eq!(enc.lifecycle.phase(), EncounterPhase::Active);
    assert_eq!(enc.waves.run.wave_index, Some(0));
    assert_eq!(enc.waves.remaining_mobs(&enc.parts), 1);
}

#[test]
fn standing_outside_trigger_does_not_start() {
    let spec = lab_spec();
    assert!(
        !player_hits_trigger(
            &spec,
            ae::Vec2::new(2000.0, 50.0),
            ae::Vec2::new(20.0, 30.0)
        ),
        "the adapter only writes Start when the player AABB hits the trigger"
    );
}

#[test]
fn defeating_all_mobs_clears_each_wave_and_then_encounter() {
    let mut enc = WaveEncounter::new(lab_spec());
    enc.start();
    // First tick spawns wave 1's single mob (delay 0).
    enc.tick(0.001);
    // Wave 1's mob is reported dead → wave advances to wave 2.
    kill_all(&mut enc.parts);
    enc.tick(0.001);
    assert_eq!(enc.waves.run.wave_index, Some(1), "wave 2 armed");
    assert_eq!(
        enc.lifecycle.phase(),
        EncounterPhase::Active,
        "no completion between waves (exhaustion signal not yet fired)"
    );
    // Wave 2 has 2 mobs; tick past the 0.70s inter-wave delay so both
    // pending entries spawn.
    enc.tick(ENCOUNTER_INTER_WAVE_DELAY_SECONDS + 0.01);
    // Both wave-2 mobs reported dead → the encounter completes through the
    // generic objective (exhaustion signal + all minions defeated).
    kill_all(&mut enc.parts);
    let events = enc.tick(0.001);
    assert_eq!(enc.lifecycle.phase(), EncounterPhase::Completed);
    assert!(events.contains(&EncounterEvent::Completed));
    assert!(events.contains(&EncounterEvent::LockChanged { locked: false }));
}

#[test]
fn player_death_fails_then_resets_for_a_fresh_attempt() {
    // The death adapter writes Fail + Reset in one command batch; the reducer
    // applies them in order — the trace sees the loss, and the next trigger
    // entry starts fresh.
    let mut enc = WaveEncounter::new(lab_spec());
    enc.start();
    enc.tick(0.001);
    let objective = enc.waves.objective();
    let events = enc.lifecycle.reduce(
        0.0,
        [&EncounterCommandKind::Fail, &EncounterCommandKind::Reset],
        &enc.parts,
        Some(&objective),
    );
    assert!(events.contains(&EncounterEvent::Failed));
    assert_eq!(enc.lifecycle.phase(), EncounterPhase::Inactive);
    assert!(!enc.lifecycle.phase().locks_exits());
}

#[test]
fn lock_active_truthy_during_active_phase() {
    let mut enc = WaveEncounter::new(lab_spec());
    enc.start();
    assert!(enc.lifecycle.phase().locks_exits());
    enc.tick(0.001);
    assert!(enc.lifecycle.phase().locks_exits());
}

#[test]
fn hud_summary_shows_wave_progress() {
    let mut enc = WaveEncounter::new(lab_spec());
    enc.start();
    enc.tick(0.001);
    let summary = enc.waves.hud_summary(enc.lifecycle.phase(), &enc.parts);
    assert!(summary.contains("WAVE 1/2"), "got: {summary}");
    assert!(summary.contains("1 left"), "got: {summary}");
}

#[test]
fn active_camera_zoom_picks_active_encounter() {
    let mut spec = lab_spec();
    spec.camera_zoom = 1.6;
    let mut enc = WaveEncounter::new(spec);
    enc.start();
    assert_eq!(
        active_encounter_camera_zoom([(enc.lifecycle.phase(), enc.waves.spec.camera_zoom)]),
        1.6
    );
}

#[test]
fn active_camera_zoom_falls_back_to_one_when_inactive() {
    let mut spec = lab_spec();
    spec.camera_zoom = 1.6;
    let enc = WaveEncounter::new(spec);
    // Phase still Inactive — no zoom applied.
    assert_eq!(
        active_encounter_camera_zoom([(enc.lifecycle.phase(), enc.waves.spec.camera_zoom)]),
        1.0
    );
}

#[test]
fn a_lifecycle_built_from_a_cleared_save_keeps_the_lock_off() {
    let mut enc = WaveEncounter::new(lab_spec());
    enc.lifecycle =
        EncounterLifecycle::from_persisted(0.0, PersistedEncounterState::Cleared);
    assert_eq!(enc.lifecycle.phase(), EncounterPhase::Completed);
    assert!(!enc.lifecycle.phase().locks_exits());
}

#[test]
fn to_persisted_collapses_active_to_untouched() {
    let mut enc = WaveEncounter::new(lab_spec());
    enc.start();
    assert_eq!(
        enc.lifecycle.to_persisted(),
        PersistedEncounterState::Untouched
    );
}

// ── Encounter loader ───────────────────────────────────────────
//
// So they still load the shipped sandbox world and CONVERT it, which means a converter that
// stopped emitting a trigger fails here rather than at runtime.

/// The shipped sandbox world, converted through the real room pipeline.
fn sandbox_rooms() -> Vec<ambition_platformer2d_world::rooms::RoomSpec> {
    let manifest = test_world_manifest();
    let project = LdtkProject::load_default_for_dev(&manifest).expect("sandbox LDtk should load");
    project
        .to_room_set(
            &manifest,
            &ambition_platformer2d_ldtk::LdtkVocabulary::engine(),
        )
        .unwrap_or_else(|errors| panic!("sandbox converts to rooms: {errors:?}"))
        .into_rooms()
}

#[test]
fn load_encounter_specs_picks_up_goblin_encounter() {
    let rooms = sandbox_rooms();
    let save = ambition_persistence::save_data::AmbitionGameSaveData::default();
    let entries = load_encounter_specs_from_rooms(&rooms, &save, None);
    let goblin_encounter = entries
        .iter()
        .find(|(id, _, _)| id == "goblin_encounter")
        .expect("goblin_encounter encounter should be loadable");
    assert!(!goblin_encounter.1.waves.is_empty());
    assert!(goblin_encounter.1.camera_zoom > 1.0);
    assert_eq!(goblin_encounter.2, PersistedEncounterState::Untouched);
}

/// Each trigger of a room is an encounter of its own, with its own saved outcome.
#[test]
fn a_room_with_two_triggers_has_two_encounters() {
    let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "deck",
        ae::World::new("deck", ae::Vec2::new(1600.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new()),
    );
    for id in ["first", "second"] {
        room.encounter_triggers.push(ambition_platformer2d_world::rooms::EncounterTriggerSpec {
            id: id.into(),
            min: ae::Vec2::ZERO,
            size: ae::Vec2::new(32.0, 32.0),
            camera_zoom: None,
            reward: None,
        });
    }
    let mut save = ambition_persistence::save_data::AmbitionGameSaveData::default();
    save.set_encounter("second", PersistedEncounterState::Cleared);
    let found: Vec<_> = load_encounter_specs_from_rooms(&[room], &save, None).into_iter().map(|(id, _, state)| (id, state)).collect();
    assert_eq!(found, [("first".to_string(), PersistedEncounterState::Untouched), ("second".to_string(), PersistedEncounterState::Cleared)]);
}

#[test]
fn load_encounter_specs_respects_persisted_cleared() {
    let rooms = sandbox_rooms();
    let mut save = ambition_persistence::save_data::AmbitionGameSaveData::default();
    save.set_encounter("goblin_encounter", PersistedEncounterState::Cleared);
    let entries = load_encounter_specs_from_rooms(&rooms, &save, None);
    let (_, _, state) = entries
        .iter()
        .find(|(id, _, _)| id == "goblin_encounter")
        .expect("goblin_encounter encounter should be loadable");
    assert_eq!(*state, PersistedEncounterState::Cleared);
}

#[test]
fn ldtk_switch_runtime_id_matches_activation_payload() {
    let manifest = test_world_manifest();
    let project = LdtkProject::load_default_for_dev(&manifest).expect("sandbox LDtk should load");
    let room_set = project
        .to_room_set(
            &manifest,
            &ambition_platformer2d_ldtk::LdtkVocabulary::engine(),
        )
        .expect("goblin_encounter world composes");
    let goblin_encounter = room_set
        .rooms()
        .iter()
        .find(|r| r.id == "goblin_encounter")
        .expect("goblin_encounter room");
    // Interactables lower through the single `placements` channel (fable audit
    // F9.2); the switch is authored as an `Interactable` placement record.
    let switch_object = goblin_encounter
        .placements
        .iter()
        .find(|record| matches!(
            &record.schema,
            PlacementSchema::Interactable(spec)
                if matches!(&spec.kind, InteractionKindSpec::Custom(s) if s.starts_with("switch:"))
        ))
        .expect("goblin_encounter has a switch interactable placement");
    let payload = match &switch_object.schema {
        PlacementSchema::Interactable(spec) => match &spec.kind {
            InteractionKindSpec::Custom(s) => s.clone(),
            _ => panic!("switch kind"),
        },
        _ => panic!("switch placement schema"),
    };
    let activation = ambition_platformer2d_interaction::switches::SwitchActivation::parse_custom(&payload).expect("parse");
    assert_eq!(
        switch_object.id.as_str(),
        activation.id,
        "Authored switch id must equal the SwitchActivation.id so set_switch_on works"
    );
}

#[test]
fn goblin_encounter_loaded_spec_has_three_waves_lockwall_and_intro() {
    let rooms = sandbox_rooms();
    let save = ambition_persistence::save_data::AmbitionGameSaveData::default();
    let entries = load_encounter_specs_from_rooms(&rooms, &save, None);
    let (_, spec, _) = entries
        .iter()
        .find(|(id, _, _)| id == "goblin_encounter")
        .expect("goblin_encounter encounter should be loadable");
    assert_eq!(
        spec.waves.len(),
        3,
        "expected 3 waves; got {}",
        spec.waves.len()
    );
    assert_eq!(spec.waves[0].mobs.len(), 2);
    assert_eq!(spec.waves[1].mobs.len(), 3, "wave 2 = 2 goblins + 1 big");
    assert_eq!(spec.waves[2].mobs.len(), 2, "wave 3 = 2 big goblins");
    // Wave 2's third mob should have a delay > 0 (the timer-based
    // big-goblin reinforcement).
    assert!(
        spec.waves[1].mobs.iter().any(|m| m.delay > 0.0),
        "wave 2 should have at least one delayed sub-spawn"
    );
    assert!(
        spec.lock_wall.is_some(),
        "goblin_encounter spec should pick up the LockWall marker"
    );
    assert!(spec.intro_seconds > 0.0);
    // goblin_encounter is driven by generated_music.rs (intro → adaptive
    // stem loops → outro), so its EncounterSpec deliberately has
    // an empty `music_track` — the encounter system must NOT claim
    // `EncounterMusicRequest` on entry. See the conditional in
    // `load_encounter_specs_from_rooms`.
    assert_eq!(spec.music_track, "");
}

// ── Multi-wave spawning behavior ───────────────────────────────

#[test]
fn intro_delays_first_wave_spawn_until_elapsed() {
    let mut spec = lab_spec();
    spec.intro_seconds = 1.5;
    let mut enc = WaveEncounter::new(spec);
    enc.start();
    // Halfway through the intro: still Starting, no spawns yet (the director
    // only runs while Active).
    let evs = enc.tick(0.5);
    assert!(matches!(
        enc.lifecycle.phase(),
        EncounterPhase::Starting { .. }
    ));
    assert!(!evs
        .iter()
        .any(|e| matches!(e, EncounterEvent::SpawnCommand { .. })));
    // After the rest of the intro: Active; the NEXT tick spawns (the adapter
    // reads the reducer's phase, one frame behind at most).
    enc.tick(1.2);
    assert_eq!(enc.lifecycle.phase(), EncounterPhase::Active);
    let evs = enc.tick(0.001);
    assert!(evs
        .iter()
        .any(|e| matches!(e, EncounterEvent::SpawnCommand { .. })));
}

#[test]
fn delayed_sub_spawn_holds_then_fires() {
    let mut spec = lab_spec();
    spec.intro_seconds = 0.0;
    // One immediate, one delayed-by-2s.
    spec.waves = vec![EncounterWaveSpec {
        reinforce_after: None,
        label: "wave 1".into(),
        mobs: vec![
            EncounterMobSpec::new("medium_striker", [100.0, 100.0]),
            EncounterMobSpec::new("large_brute", [200.0, 100.0]).with_delay(2.0),
        ],
    }];
    let mut enc = WaveEncounter::new(spec);
    enc.start();
    // First Active tick: wave 1 starts, immediate mob spawns.
    let evs = enc.tick(0.5);
    let immediate_spawns = evs
        .iter()
        .filter(|e| matches!(e, EncounterEvent::SpawnCommand { .. }))
        .count();
    assert_eq!(immediate_spawns, 1);
    // Tick to 1.0s wave-elapsed: still nothing new.
    let evs = enc.tick(0.5);
    assert_eq!(
        evs.iter()
            .filter(|e| matches!(e, EncounterEvent::SpawnCommand { .. }))
            .count(),
        0
    );
    // Tick past 2.0s: delayed mob fires.
    let evs = enc.tick(1.5);
    assert_eq!(
        evs.iter()
            .filter(|e| matches!(e, EncounterEvent::SpawnCommand { .. }))
            .count(),
        1
    );
}

#[test]
fn wave_clears_only_when_all_pending_and_alive_are_resolved() {
    let mut spec = lab_spec();
    spec.intro_seconds = 0.0;
    spec.waves = vec![
        EncounterWaveSpec {
            reinforce_after: None,
            label: "wave 1".into(),
            mobs: vec![
                EncounterMobSpec::new("medium_striker", [100.0, 100.0]),
                EncounterMobSpec::new("medium_striker", [200.0, 100.0]).with_delay(1.0),
            ],
        },
        EncounterWaveSpec {
            reinforce_after: None,
            label: "wave 2".into(),
            mobs: vec![EncounterMobSpec::new("large_brute", [150.0, 100.0])],
        },
    ];
    let mut enc = WaveEncounter::new(spec);
    enc.start();
    // First Active tick: wave 0 armed; immediate mob spawned (alive).
    enc.tick(0.001);
    // 0.5s elapsed: alive mob marked dead, but the delayed mob hasn't fired
    // yet → wave still pending, no advance.
    kill_all(&mut enc.parts);
    enc.tick(0.5);
    assert_eq!(enc.waves.run.wave_index, Some(0));
    // 1.001s wave-elapsed: delayed mob spawns (appended alive AFTER the
    // refresh, so it survives this tick).
    kill_all(&mut enc.parts);
    enc.tick(0.5);
    assert_eq!(
        enc.waves.run.wave_index,
        Some(0),
        "wave 1 should hold while the just-spawned mob is alive"
    );
    // Next tick: refresh reports the just-spawned mob dead → wave clears,
    // wave 2 starts.
    kill_all(&mut enc.parts);
    enc.tick(0.001);
    assert_eq!(
        enc.waves.run.wave_index,
        Some(1),
        "expected wave 2 active, got {:?}",
        enc.waves.run
    );
}

#[test]
fn just_spawned_mob_survives_one_tick_before_liveness_refresh() {
    // The adapter refreshes `alive` BEFORE the director tick and fresh spawns append `alive = true`
    // after, so the wave (and the generic objective) hold for at least one frame.
    let mut spec = lab_spec();
    spec.intro_seconds = 0.0;
    spec.waves = vec![EncounterWaveSpec {
        reinforce_after: None,
        label: "wave 1".into(),
        mobs: vec![EncounterMobSpec::new("medium_striker", [100.0, 100.0])],
    }];
    let mut enc = WaveEncounter::new(spec);
    enc.start();
    kill_all(&mut enc.parts);
    enc.tick(0.001);
    assert_eq!(
        enc.lifecycle.phase(),
        EncounterPhase::Active,
        "just-spawned mob must survive the first tick"
    );
    assert_eq!(enc.waves.remaining_mobs(&enc.parts), 1);
}

// ── Switch arming gate ─────────────────────────────────────────

fn switch_index(links: &[(&str, &str, bool)]) -> EncounterSwitchIndex {
    EncounterSwitchIndex {
        links: links
            .iter()
            .map(|(switch_id, target, on)| EncounterSwitchLink {
                room: None,
                switch_id: switch_id.to_string(),
                target_encounter: target.to_string(),
                on: *on,
            })
            .collect(),
    }
}

#[test]
fn encounter_armed_when_no_linked_switch() {
    assert!(switch_index(&[]).encounter_armed("goblin_encounter"));
}

#[test]
fn encounter_armed_when_linked_switch_off() {
    let index = switch_index(&[("goblin_encounter_reset_switch", "goblin_encounter", false)]);
    assert!(index.encounter_armed("goblin_encounter"));
}

#[test]
fn encounter_disarmed_when_linked_switch_on() {
    let index = switch_index(&[("goblin_encounter_reset_switch", "goblin_encounter", true)]);
    assert!(!index.encounter_armed("goblin_encounter"));
}

#[test]
fn unrelated_switches_dont_arm_other_encounters() {
    let index = switch_index(&[("boss_reset_switch", "boss_room", true)]);
    assert!(index.encounter_armed("goblin_encounter"));
    assert!(!index.encounter_armed("boss_room"));
}

#[test]
fn switch_ids_for_encounter_finds_linked_switches() {
    let index = switch_index(&[
        ("other_switch", "other_room", false),
        ("goblin_encounter_reset_switch", "goblin_encounter", false),
    ]);
    assert_eq!(
        index.switch_ids_for_encounter("goblin_encounter"),
        vec!["goblin_encounter_reset_switch".to_string()]
    );
    assert!(index.switch_ids_for_encounter("nonexistent").is_empty());
}

// ── Chest spawn position ───────────────────────────────────────

#[test]
fn encounter_reward_chest_pos_sits_on_trigger_floor() {
    let spec = lab_spec(); // trigger_min [0,0], trigger_size [400,200]
    let trigger = spec.trigger_aabb();
    let chest_size = ae::Vec2::new(28.0, 28.0);
    let chest_pos = encounter_reward_chest_pos(&spec, chest_size);
    let chest_bottom = chest_pos.y + chest_size.y * 0.5;
    assert!(
        (chest_bottom - trigger.max.y).abs() < 1e-3,
        "chest bottom ({chest_bottom}) must rest on trigger floor ({})",
        trigger.max.y
    );
    assert!((chest_pos.x - trigger.center().x).abs() < 1e-3);
}

// ── Lock wall sync ─────────────────────────────────────────────

#[test]
fn lock_wall_is_derived_while_active_and_dropped_when_inactive() {
    use crate::lock_walls::desired_lock_wall_blocks;
    let wall = LockWallSpec {
        min: [100.0, 100.0],
        size: [32.0, 200.0],
    };
    let mut enc = WaveEncounter::new(lab_spec());
    enc.start();
    // In-flight phase → the gate solid is derived this frame. Generic (E12):
    // the derivation reads the LIFECYCLE + the authored wall, never the kind.
    let blocks = desired_lock_wall_blocks([("goblin_encounter", enc.lifecycle.phase(), &wall)]);
    assert!(blocks.iter().any(|b| b.name == "lockwall:goblin_encounter"));
    // Reset back to Inactive — the overlay clears each frame, so "removal" is
    // simply the wall no longer being derived (no reconcile against a base).
    enc.lifecycle
        .reduce(0.0, [&EncounterCommandKind::Reset], &enc.parts, None);
    let blocks = desired_lock_wall_blocks([("goblin_encounter", enc.lifecycle.phase(), &wall)]);
    assert!(!blocks.iter().any(|b| b.name == "lockwall:goblin_encounter"));
}

// ── Staging is generic over the lifecycle (E12) ────────────────

/// E12 exit pin: a NON-wave encounter (no `EncounterWaves` anywhere) stages
/// exactly like an arena — the lock/camera consumers read the generic
/// lifecycle + authored staging policy, never the encounter kind. (The ECS
/// queries enforce the same at compile time: neither consumer names
/// `EncounterWaves` anymore.)
#[test]
fn a_non_wave_encounter_stages_the_same_lock_and_zoom() {
    use crate::lock_walls::desired_lock_wall_blocks;
    let mut lifecycle = EncounterLifecycle::default();
    lifecycle.reduce(
        0.0,
        [&EncounterCommandKind::Start],
        &EncounterParticipants::default(),
        None,
    );
    let wall = LockWallSpec {
        min: [0.0, 0.0],
        size: [16.0, 64.0],
    };
    let blocks = desired_lock_wall_blocks([("signal_puzzle", lifecycle.phase(), &wall)]);
    assert!(blocks.iter().any(|b| b.name == "lockwall:signal_puzzle"));
    assert_eq!(
        active_encounter_camera_zoom([(lifecycle.phase(), 1.4)]),
        1.4,
        "zoom derives from the staging policy, not the wave component"
    );
}

// ── Ownership-driven cleanup (E10) ─────────────────────────────

mod cleanup {
    use super::*;
    use crate::apply_encounter_cleanup;
    use ambition_encounter::{
        EncounterCleanupPolicy, EncounterCommand,
        EncounterCommandKind, EncounterEventMsg, EncounterLifecycle, Ownership, SpawnedCleanup, reduce_encounter_lifecycles,
    };
    use bevy::prelude::*;

    /// Minimal-plugin App running the REAL reducer + cleanup adapter, chained
    /// exactly as the sim registers them.
    fn cleanup_app() -> App {
        let mut app = App::new();
        app.init_resource::<ambition_platformer2d_shared_tangle::time::SimDt>();
        app.add_message::<EncounterCommand>();
        app.add_message::<EncounterEventMsg>();
        app.add_message::<ambition_encounter::EncounterRelease>();
        app.init_resource::<ambition_time::SimTick>();
        app.add_message::<ambition_combat::events::SetFlagsRequested>();
        app.add_systems(
            Update,
            (reduce_encounter_lifecycles, apply_encounter_cleanup).chain(),
        );
        app
    }

    /// An encounter with one SPAWNED and one ADOPTED participant, both
    /// resolved to live entities. Returns (spawned_entity, adopted_entity).
    fn spawn_mixed_encounter(
        app: &mut App,
        policy: Option<EncounterCleanupPolicy>,
    ) -> (Entity, Entity) {
        let spawned = app.world_mut().spawn_empty().id();
        let adopted = app.world_mut().spawn_empty().id();
        let mut spawned_member =
            EncounterParticipant::spawned("mob_1", Some(spawned), EncounterRole::Minion);
        spawned_member.alive = true;
        let adopted_member =
            EncounterParticipant::adopted("npc_1", adopted, EncounterRole::Protected);
        let mut entity = app.world_mut().spawn((
            Encounter::new("arena"),
            EncounterLifecycle::default(),
            EncounterParticipants::new(vec![spawned_member, adopted_member]),
        ));
        if let Some(policy) = policy {
            entity.insert(policy);
        }
        app.world_mut()
            .write_message(EncounterCommand::new("arena", EncounterCommandKind::Start));
        app.update();
        (spawned, adopted)
    }

    fn members_of(app: &mut App) -> Vec<(String, Ownership)> {
        let mut q = app.world_mut().query::<&EncounterParticipants>();
        q.iter(app.world())
            .next()
            .expect("encounter exists")
            .members
            .iter()
            .map(|m| (m.id.clone(), m.ownership))
            .collect()
    }

    /// E10 exit: a spawned-owned actor must NOT leak when the encounter ends
    /// under the (default) DespawnOnEnd policy — and the adopted actor must
    /// NOT be despawned by the same cleanup.
    #[test]
    fn end_despawns_spawned_participants_and_never_adopted_ones() {
        let mut app = cleanup_app();
        let (spawned, adopted) = spawn_mixed_encounter(&mut app, None);
        assert!(app.world().get_entity(spawned).is_ok());

        app.world_mut()
            .write_message(EncounterCommand::new("arena", EncounterCommandKind::Fail));
        app.update();

        assert!(
            app.world().get_entity(spawned).is_err(),
            "a spawned-owned participant leaked past its encounter's end"
        );
        assert!(
            app.world().get_entity(adopted).is_ok(),
            "an ADOPTED participant was despawned by encounter cleanup"
        );
        // The relation records follow the entities: spawned rows leave the
        // list, adopted rows survive.
        assert_eq!(
            members_of(&mut app),
            vec![("npc_1".into(), Ownership::Adopted)]
        );
    }

    /// Reset (re-arm / area exit) is an end too: spawned participants follow
    /// the cleanup rule, adopted survive.
    #[test]
    fn reset_applies_the_same_ownership_rule() {
        let mut app = cleanup_app();
        let (spawned, adopted) = spawn_mixed_encounter(&mut app, None);
        app.world_mut()
            .write_message(EncounterCommand::new("arena", EncounterCommandKind::Reset));
        app.update();
        assert!(app.world().get_entity(spawned).is_err());
        assert!(app.world().get_entity(adopted).is_ok());
    }

    /// An authored `Keep` policy hands spawned participants to the room —
    /// cleanup consults the POLICY, not just the ownership enum. `Keep` is an
    /// explicit ownership RELEASE, not a silently still-owned leftover: the
    /// ended encounter drops its spawned relations while the bodies live on
    /// as ordinary unowned actors.
    #[test]
    fn keep_policy_releases_spawned_participants_but_leaves_them_alive() {
        let mut app = cleanup_app();
        let (spawned, adopted) = spawn_mixed_encounter(
            &mut app,
            Some(EncounterCleanupPolicy {
                spawned: SpawnedCleanup::Keep,
            }),
        );
        app.world_mut().write_message(EncounterCommand::new(
            "arena",
            EncounterCommandKind::Complete,
        ));
        app.update();
        assert!(
            app.world().get_entity(spawned).is_ok(),
            "Keep policy must leave spawned participants alive in the world"
        );
        assert!(app.world().get_entity(adopted).is_ok());
        assert_eq!(
            members_of(&mut app),
            vec![("npc_1".into(), Ownership::Adopted)],
            "an ended encounter owns nothing it spawned — Keep releases the relation"
        );
    }

    /// The generic durable-id → live-entity resolution: cleanup despawns a
    /// spawned participant whose entity CACHE is nulled (exactly a snapshot
    /// restore's participants) by resolving `SimId::placement(member.id)` —
    /// canonical simulation identity, not a type-specific marker query
    /// .
    #[test]
    fn cleanup_resolves_a_nulled_participant_cache_through_sim_identity() {
        let mut app = cleanup_app();
        let (spawned, adopted) = spawn_mixed_encounter(&mut app, None);
        // The body carries its canonical identity; the relation's cache is
        // nulled, as a restored world's would be.
        app.world_mut()
            .entity_mut(spawned)
            .insert(ambition_platformer2d_shared_tangle::sim_id::SimId::placement("mob_1"));
        {
            let mut q = app.world_mut().query::<&mut EncounterParticipants>();
            let mut parts = q.iter_mut(app.world_mut()).next().expect("encounter");
            parts.members[0].entity = None;
        }
        app.world_mut()
            .write_message(EncounterCommand::new("arena", EncounterCommandKind::Fail));
        app.update();
        assert!(
            app.world().get_entity(spawned).is_err(),
            "a spawned participant with a nulled cache must still clean up, \
             resolved by its canonical SimId"
        );
        assert!(app.world().get_entity(adopted).is_ok());
    }
}

/// A death-reset must NOT retire the reward. Only a deliberate switch re-arm does.
///
/// ⛔ THE RULE THIS PINS, and it is a game rule rather than a plumbing one:
/// *dying and re-running an encounter does not re-pay its reward; deliberately
/// re-arming it does.* [`apply_encounter_cleanup`] reacts to
/// `Completed | Failed | Reset` and releases or despawns the encounter's spawned
/// PARTICIPANTS. It must never touch the reward chest, because the death road
/// resets an encounter without any switch toggle — and the switch-off path is
/// the only thing that clears the chest and the `reward_looted` flag.
///
/// ⚠ WRITTEN BECAUSE THE OBVIOUS REFACTOR IS WRONG. Retiring the reward looks
/// like it belongs beside this cleanup: both react to the encounter ending, and
/// moving it here would free the last kernel seam in the encounter adapter. It
/// would also clear the flag on every death, so a player who dies after looting
/// could re-clear the encounter and be paid again. This test fails the moment
/// someone makes that move.
#[test]
fn a_reset_does_not_retire_the_reward_chest() {
    use ambition_combat::components::{EncounterRewardChest, FeatureId};
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_message::<ambition_encounter::EncounterEventMsg>();
    app.add_message::<ambition_combat::events::SetFlagsRequested>();

    app.world_mut().spawn((
        Encounter {
            id: "goblin_encounter".into(),
        },
        EncounterParticipants::default(),
    ));
    let chest = app
        .world_mut()
        .spawn((
            ChestFeature::new(ambition_interaction::Chest::new(
                "encounter_chest_goblin_encounter",
                None,
            )),
            EncounterRewardChest {
                encounter_id: "goblin_encounter".into(),
            },
            FeatureId("encounter_chest_goblin_encounter".into()),
        ))
        .id();

    app.world_mut()
        .resource_mut::<Messages<ambition_encounter::EncounterEventMsg>>()
        .write(ambition_encounter::EncounterEventMsg::new(
            "goblin_encounter",
            1,
            EncounterEvent::Reset,
        ));

    app.add_systems(Update, crate::apply_encounter_cleanup);
    app.update();

    assert!(
        app.world().get_entity(chest).is_ok(),
        "a Reset must leave the reward chest standing — the death road resets an \
         encounter with no switch toggle, and only a deliberate re-arm retires \
         the reward. Despawning it here would pay the encounter out twice."
    );
}

/// ⛔⛔ THE PRODUCTION SEAM THE MULTI-SWITCH REPAIR WAS ABOUT, end to end.
///
/// The two halves of the switch gate disagreed: `encounter_armed` arms on ANY
/// red link, while completion asked `switch_id_for_encounter` for the FIRST
/// link only and greened that one. On a two-switch arena the encounter
/// therefore completed, greened one switch, stayed armed on the other — and the
/// driver re-started the fight the player had just finished, under them.
///
/// ⚠ The unit tests either side of this one establish the ARMING rule and the
/// INDEX lookup separately, and both passed throughout the defect. What was
/// missing is the sequence that actually failed: complete a real wave encounter
/// through `apply_wave_encounter_effects`, persist, rebuild the index from the
/// save, and ask whether it re-arms. A cross-system defect needs the
/// cross-system test; two green halves are what let this ship.
#[test]
fn completing_a_two_switch_encounter_greens_both_and_leaves_it_disarmed() {
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_message::<ambition_encounter::EncounterEventMsg>();
    app.add_message::<ambition_combat::events::SetFlagsRequested>();
    app.add_message::<ambition_combat::events::GameplayBannerRequested>();
    app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
    app.init_resource::<ambition_gameplay_trace::GameplayTraceBuffer>();
    app.init_resource::<ambition_persistence::quest::QuestRegistry>();

    // TWO links, both red: the shape the first-link-only completion mishandled.
    app.insert_resource(switch_index(&[
        ("arena_switch_north", "twin_switch_arena", false),
        ("arena_switch_south", "twin_switch_arena", false),
    ]));

    // A live session, or the system's own guard returns before any effect.
    let mut active =
        ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope::default();
    let scope = active.begin();
    app.insert_resource(active);
    // ⛔⛔ THE SESSION ROOT MUST CARRY `EncounterMusicRequest`. The system takes
    // it as `SessionWorldMut<EncounterMusicRequest>` — a `Single` — and Bevy
    // SKIPS a system whose `Single` does not match exactly one entity. Silently:
    // no panic, no warning, the system simply never runs. A harness that omits
    // it gets a green "nothing happened" and would have made this acceptance
    // test pass for the wrong reason if it asserted absence instead of presence.
    app.world_mut().spawn((
        ambition_platformer2d_shared_tangle::lifecycle::SessionRoot(scope),
        ambition_encounter::EncounterMusicRequest::default(),
        ambition_platformer2d_shared_tangle::camera_ease::RoomZoomRequests::default(),
    ));

    // A wave encounter — completion effects apply only to encounters carrying
    // the wave policy.
    app.world_mut().spawn((
        Encounter {
            id: "twin_switch_arena".into(),
        },
        EncounterLifecycle::default(),
        // A real wave policy: completion effects apply only to encounters
        // that carry one, which is the branch this test must reach.
        EncounterWaves::new(lab_spec()),
        EncounterParticipants::default(),
    ));

    // A player body, or the system returns before the completion effects.
    app.world_mut().spawn((
        ambition_platformer2d_core::BodyKinematics::default(),
        ambition_platformer2d_shared_tangle::markers::PlayerEntity,
    ));

    app.world_mut()
        .resource_mut::<Messages<ambition_encounter::EncounterEventMsg>>()
        .write(ambition_encounter::EncounterEventMsg::new(
            "twin_switch_arena",
            1,
            EncounterEvent::Completed,
        ));

    app.add_systems(Update, crate::apply_wave_encounter_effects);
    // One frame to settle message buffers, then the completion event.
    app.update();
    app.world_mut()
        .resource_mut::<Messages<ambition_encounter::EncounterEventMsg>>()
        .write(ambition_encounter::EncounterEventMsg::new(
            "twin_switch_arena",
            1,
            EncounterEvent::Completed,
        ));
    app.update();

    // 1. BOTH switches persisted green, not just the first.
    let save = app
        .world()
        .resource::<ambition_persistence::save::AmbitionGameSave>();
    for switch_id in ["arena_switch_north", "arena_switch_south"] {
        assert!(
            save.data().switch(switch_id),
            "completion must green EVERY linked switch; `{switch_id}` is still red, \
             which is what left the arena armed after the player cleared it"
        );
    }

    // 2. Rebuild the index from what was persisted — the production road back
    //    into the arming gate — and confirm the encounter does not re-arm.
    let rebuilt = switch_index(&[
        (
            "arena_switch_north",
            "twin_switch_arena",
            save.data().switch("arena_switch_north"),
        ),
        (
            "arena_switch_south",
            "twin_switch_arena",
            save.data().switch("arena_switch_south"),
        ),
    ]);
    assert!(
        !rebuilt.encounter_armed("twin_switch_arena"),
        "a cleared arena must stay cleared: one red link re-arms it and the wave \
         driver restarts the fight under the player"
    );
}


/// ⛔⛔ THE ENCOUNTER'S MUSIC CLEARS WITH NO PLAYER BODY — a death and a room
/// transition are both frames where there is none.
///
/// `base_track` is documented as "written every frame — including `None`", and
/// that is what makes it safe for `desired_track()` to rank it below
/// `priority_track`. But the write sat BELOW `if player_body_q.is_empty() {
/// return; }`, so on exactly the frames a body is absent it was not written at
/// all — and those are the frames an encounter stops being in flight. The track
/// LATCHED at its last value and kept playing into the next room.
///
/// ⭐ THE GUARD WAS NEVER PROTECTING THIS PROJECTION. It reads only `staged`;
/// nothing between the guard and the write touches the player body. The guard was
/// sequencing, and the music projection had been filed after it.
///
/// Jon 2026-09-06: "the music changes in a way I was not expecting and seems to
/// get into some sort of stuck state."
#[test]
fn the_encounter_track_clears_even_on_a_frame_with_no_player_body() {
    use bevy::prelude::*;

    let mut app = App::new();
    app.add_message::<ambition_encounter::EncounterEventMsg>();
    app.add_message::<ambition_combat::events::SetFlagsRequested>();
    app.add_message::<ambition_combat::events::GameplayBannerRequested>();
    app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
    app.init_resource::<ambition_gameplay_trace::GameplayTraceBuffer>();
    app.init_resource::<ambition_persistence::quest::QuestRegistry>();
    app.insert_resource(switch_index(&[]));

    let mut active =
        ambition_platformer2d_shared_tangle::lifecycle::ActiveSessionScope::default();
    let scope = active.begin();
    app.insert_resource(active);
    let root = app
        .world_mut()
        .spawn((
            ambition_platformer2d_shared_tangle::lifecycle::SessionRoot(scope),
            ambition_encounter::EncounterMusicRequest::default(),
            ambition_platformer2d_shared_tangle::camera_ease::RoomZoomRequests::default(),
        ))
        .id();

    // An encounter that is NOT in flight — so the correct base track is `None`.
    app.world_mut().spawn((
        Encounter {
            id: "quiet_arena".into(),
        },
        EncounterLifecycle::default(),
        EncounterWaves::new(lab_spec()),
        EncounterParticipants::default(),
    ));

    // ⚠ DELIBERATELY NO PLAYER BODY. That is the state under test.

    // What a previous in-flight frame left behind.
    app.world_mut()
        .entity_mut(root)
        .get_mut::<ambition_encounter::EncounterMusicRequest>()
        .unwrap()
        .claim_base(None, ambition_encounter::MusicSource::instance("encounter", "old"), "first_goblin_tune_v2", 0);

    app.add_systems(Update, crate::publish_encounter_music);
    app.update();

    assert_eq!(
        app.world()
            .entity(root)
            .get::<ambition_encounter::EncounterMusicRequest>()
            .expect("the session root carries the request")
            .base_track(None),
        None,
        "the encounter track survived a frame with no player body, so it latches \
         through a death and a room transition and plays on into the next room"
    );
}

/// OW1 cut 7c: the wave driver runs every live room's encounter.
///
/// Live room #0 is room `hall`, and #1 is room `goblin_encounter`, which
/// authors the encounter. The subject: a player in #1 inside the trigger
/// starts it. The control: the same player at the same place in #0 starts
/// nothing, because #0 is another room. When the driver read the sole live
/// room, it did not run while two rooms were live, and nothing started.
#[test]
fn a_player_in_either_live_room_starts_only_that_rooms_encounter() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
    };
    use bevy::prelude::*;

    let first = LiveRoomInstance::ACTIVATION;
    let second = first.next();
    let room = |id: &str| {
        ambition_platformer2d_world::rooms::RoomSpec::new(
            id,
            ae::World::new(id, ae::Vec2::new(800.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new(),
            ),
        )
    };
    let started = |player_room: LiveRoomInstance| {
        let mut app = App::new();
        app.add_message::<ambition_combat::death_rules::ActorDiedMessage>();
        app.add_message::<ambition_encounter::EncounterCommand>();
        app.add_message::<ambition_encounter::EncounterEventMsg>();
        app.add_message::<ambition_combat::events::SetFlagsRequested>();
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.init_resource::<ambition_platformer2d_interaction::switches::ResolvedSwitchActivations>();
        app.insert_resource(switch_index(&[]));
        app.init_resource::<ambition_persistence::quest::QuestRegistry>();
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                "hall",
                vec![room("hall"), room("goblin_encounter")],
                Vec::new(),
            ),
        );
        let encounter_room = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
            ambition_platformer2d_world::rooms::RoomSet,
        >(app.world())
        .and_then(|rooms| rooms.definition_by_id("goblin_encounter"))
        .expect("the set has the encounter's room");
        app.world_mut().spawn((RoomInstanceRoot, second, encounter_room));
        app.world_mut().spawn((
            Encounter {
                id: "goblin_encounter".into(),
            },
            EncounterLifecycle::default(),
            EncounterWaves::new(lab_spec()),
            EncounterParticipants::default(),
            // The occurrence of #1, as the projection stamps it.
            InRoomInstance(second),
        ));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ambition_platformer2d_core::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(20.0, 40.0),
                facing: 1.0,
            },
            InRoomInstance(player_room),
        ));
        app.add_systems(Update, crate::drive_wave_encounters);
        app.update();
        let started = app
            .world()
            .resource::<Messages<ambition_encounter::EncounterCommand>>()
            .iter_current_update_messages()
            .any(|command| command.kind == EncounterCommandKind::Start);
        started
    };
    assert!(!started(first), "control: a player in another live room started the encounter");
    assert!(started(second), "a player in the encounter's live room did not start it");
}

/// OW1 cut 7f: a player's death fails only the encounter of the room the
/// player died in.
///
/// Live room #0 is room `hall`, and #1 is room `goblin_encounter`, whose
/// encounter is in flight. The subject: a player in #1 dies, and the
/// encounter fails. The control: a player in #0 dies, and the encounter in #1
/// goes on, because it is the other player's fight. When any death failed
/// every in-flight encounter, a death in #0 ended the fight in #1.
#[test]
fn a_death_fails_only_the_encounter_of_its_own_live_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
    };
    use bevy::prelude::*;

    let first = LiveRoomInstance::ACTIVATION;
    let second = first.next();
    let room = |id: &str| {
        ambition_platformer2d_world::rooms::RoomSpec::new(
            id,
            ae::World::new(id, ae::Vec2::new(800.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new(),
            ),
        )
    };
    let fails = |died_in: LiveRoomInstance| {
        let mut app = App::new();
        app.add_message::<ambition_combat::death_rules::ActorDiedMessage>();
        app.add_message::<ambition_encounter::EncounterCommand>();
        app.add_message::<ambition_encounter::EncounterEventMsg>();
        app.add_message::<ambition_combat::events::SetFlagsRequested>();
        app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
        app.init_resource::<ambition_platformer2d_interaction::switches::ResolvedSwitchActivations>();
        app.insert_resource(switch_index(&[]));
        app.init_resource::<ambition_persistence::quest::QuestRegistry>();
        ambition_platformer2d_world::rooms::insert_room_set(
            app.world_mut(),
            ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
                "hall",
                vec![room("hall"), room("goblin_encounter")],
                Vec::new(),
            ),
        );
        let encounter_room = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
            ambition_platformer2d_world::rooms::RoomSet,
        >(app.world())
        .and_then(|rooms| rooms.definition_by_id("goblin_encounter"))
        .expect("the set has the encounter's room");
        app.world_mut().spawn((RoomInstanceRoot, second, encounter_room));
        let mut fight = WaveEncounter::new(lab_spec());
        fight.start();
        assert!(fight.lifecycle.phase().in_flight(), "precondition: the encounter is not in flight");
        app.world_mut().spawn((
            Encounter {
                id: "goblin_encounter".into(),
            },
            fight.lifecycle,
            fight.waves,
            fight.parts,
            // The occurrence of #1, as the projection stamps it.
            InRoomInstance(second),
        ));
        let player = app
            .world_mut()
            .spawn((
                ambition_platformer2d_shared_tangle::markers::PlayerEntity,
                ambition_platformer2d_core::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::new(100.0, 100.0),
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(20.0, 40.0),
                    facing: 1.0,
                },
                InRoomInstance(died_in),
            ))
            .id();
        app.world_mut().write_message(ambition_combat::death_rules::ActorDiedMessage {
            victim: player,
            pos: ae::Vec2::new(100.0, 100.0),
            cause: ambition_combat::death_rules::DeathCause {
                source: ambition_combat::HitSource::Melee,
                attacker: None,
            },
        });
        app.add_systems(Update, crate::drive_wave_encounters);
        app.update();
        let failed = app
            .world()
            .resource::<Messages<ambition_encounter::EncounterCommand>>()
            .iter_current_update_messages()
            .any(|command| command.kind == EncounterCommandKind::Fail);
        failed
    };
    assert!(!fails(first), "control: a death in another live room failed the encounter");
    assert!(fails(second), "a death in the encounter's live room did not fail it");
}

/// GPT review of OW1 cut 7c: two live rooms of ONE room each run their own
/// occurrence of its encounter, through the real projection, driver and
/// reducer.
///
/// Live rooms #1 and #2 both instantiate `goblin_encounter` (#0 is `hall`).
/// The projection builds two occurrences of the one authored encounter, one
/// stamped into each room. Alice in #1 starts #1's only; Bob in #2 then starts
/// #2's; Alice dies, and #1's resets while #2's fight goes on; #2's waves ask
/// for mobs in #2 only, and #1's asks for none. Before, one entity per
/// authored id served both rooms: Alice's entry started the fight "in both",
/// her death ended Bob's, and a spawn request named no room.
#[test]
fn two_live_rooms_of_one_room_run_their_encounters_apart() {
    use ambition_encounter::{EncounterCommand, EncounterEvent, EncounterEventMsg};
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
    };
    use bevy::prelude::*;

    let (hall, first, second) = {
        let first = LiveRoomInstance::ACTIVATION.next();
        (LiveRoomInstance::ACTIVATION, first, first.next())
    };
    let mut goblin_room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "goblin_encounter",
        ae::World::new("goblin_encounter", ae::Vec2::new(1600.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new(),
        ),
    );
    goblin_room.encounter_triggers.push(ambition_platformer2d_world::rooms::EncounterTriggerSpec {
        id: "goblin_encounter".into(),
        min: ae::Vec2::new(0.0, 0.0),
        size: ae::Vec2::new(400.0, 200.0),
        camera_zoom: None,
        reward: None,
    });
    let hall_room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "hall",
        ae::World::new("hall", ae::Vec2::new(800.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new(),
        ),
    );

    let mut app = App::new();
    app.add_message::<ambition_combat::death_rules::ActorDiedMessage>();
    app.add_message::<EncounterCommand>();
    app.add_message::<EncounterEventMsg>();
    app.add_message::<ambition_encounter::EncounterRelease>();
    app.init_resource::<ambition_time::SimTick>();
    app.add_message::<ambition_combat::events::SetFlagsRequested>();
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.insert_resource(ambition_platformer2d_shared_tangle::time::SimDt { dt: 1.0 / 60.0 });
    app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
    app.init_resource::<ambition_platformer2d_interaction::switches::ResolvedSwitchActivations>();
    app.insert_resource(switch_index(&[]));
    app.init_resource::<ambition_persistence::quest::QuestRegistry>();
    ambition_platformer2d_world::rooms::insert_room_set(
        app.world_mut(),
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            "hall",
            vec![hall_room, goblin_room],
            Vec::new(),
        ),
    );
    let goblin = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
        ambition_platformer2d_world::rooms::RoomSet,
    >(app.world())
    .and_then(|rooms| rooms.definition_by_id("goblin_encounter"))
    .expect("the set has the encounter's room");
    for room in [first, second] {
        app.world_mut().spawn((RoomInstanceRoot, room, goblin.clone()));
    }
    let player = |app: &mut App, room: LiveRoomInstance| {
        app.world_mut()
            .spawn((
                ambition_platformer2d_shared_tangle::markers::PlayerEntity,
                ambition_platformer2d_core::BodyKinematics { material: Default::default(),
                    pos: ae::Vec2::new(100.0, 100.0),
                    vel: ae::Vec2::ZERO,
                    canonical_size: ae::Vec2::new(20.0, 40.0),
                    facing: 1.0,
                },
                InRoomInstance(room),
            ))
            .id()
    };
    app.add_systems(
        Update,
        (
            crate::project_live_encounter_occurrences,
            crate::drive_wave_encounters,
            ambition_encounter::reduce_encounter_lifecycles,
        )
            .chain(),
    );

    // Each tick's spawn requests, by the room they name.
    let spawn_rooms = |app: &App| -> Vec<Option<LiveRoomInstance>> {
        app.world()
            .resource::<Messages<EncounterEventMsg>>()
            .iter_current_update_messages()
            .filter(|msg| matches!(msg.event, EncounterEvent::SpawnCommand { .. }))
            .map(|msg| msg.room)
            .collect()
    };
    let phases = |app: &mut App| -> Vec<(Option<LiveRoomInstance>, bool)> {
        let world = app.world_mut();
        let mut query = world.query::<(&Encounter, &EncounterLifecycle, Option<&InRoomInstance>)>();
        let mut phases: Vec<_> = query
            .iter(world)
            .map(|(encounter, lifecycle, room)| {
                assert_eq!(encounter.id, "goblin_encounter");
                (room.map(|room| room.0), lifecycle.phase().in_flight())
            })
            .collect();
        phases.sort();
        phases
    };

    let alice = player(&mut app, first);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(
        phases(&mut app),
        vec![(Some(first), true), (Some(second), false)],
        "the projection did not build one occurrence per live room of the room, or Alice's \
         entry into #1 started #2's"
    );
    assert!(!phases(&mut app).iter().any(|(room, _)| *room == Some(hall)), "the hall authors no encounter");

    let _bob = player(&mut app, second);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(phases(&mut app), vec![(Some(first), true), (Some(second), true)], "Bob's entry did not start #2's");

    // Alice dies, and leaves #1's trigger so it does not start again.
    app.world_mut().write_message(ambition_combat::death_rules::ActorDiedMessage {
        victim: alice,
        pos: ae::Vec2::new(100.0, 100.0),
        cause: ambition_combat::death_rules::DeathCause {
            source: ambition_combat::HitSource::Melee,
            attacker: None,
        },
    });
    app.world_mut().get_mut::<ambition_platformer2d_core::BodyKinematics>(alice).unwrap().pos =
        ae::Vec2::new(1200.0, 500.0);
    app.update();
    app.update();
    assert_eq!(
        phases(&mut app),
        vec![(Some(first), false), (Some(second), true)],
        "Alice's death in #1 did not end only #1's fight"
    );

    let mut requested = Vec::new();
    for _ in 0..400 {
        app.update();
        requested.extend(spawn_rooms(&app));
    }
    assert!(!requested.is_empty(), "control: #2's waves never asked for a mob, so the rooms of requests say nothing");
    assert!(
        requested.iter().all(|room| *room == Some(second)),
        "a spawn request of #2's fight did not name #2: {requested:?}"
    );
}

/// OW1: an occurrence reads the liveness of its OWN room's mobs.
///
/// Live rooms #1 and #2 both instantiate `goblin_encounter`, and Alice and
/// Bob enter on one tick, so the two occurrences ask for mobs of the same ids
/// at once. This test serves each request into the room it names, with the
/// mobs of `dead` killed and the other room's alive, and returns the liveness
/// each occurrence then holds for the served ids, by room. Two occurrences
/// mint the same mob ids, so a lookup by id alone reads one room's mob for
/// both.
fn liveness_by_room(dead: usize,
) -> Vec<(Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, Vec<bool>,
)> {
    use ambition_encounter::{EncounterCommand, EncounterEvent, EncounterEventMsg};
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot,
    };
    use bevy::prelude::*;

    let rooms = [LiveRoomInstance::ACTIVATION.next(), LiveRoomInstance::ACTIVATION.next().next(),
    ];
    let mut goblin_room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "goblin_encounter",
        ae::World::new("goblin_encounter", ae::Vec2::new(1600.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new(),
        ),
    );
    goblin_room.encounter_triggers.push(ambition_platformer2d_world::rooms::EncounterTriggerSpec {
        id: "goblin_encounter".into(),
        min: ae::Vec2::new(0.0, 0.0),
        size: ae::Vec2::new(400.0, 200.0),
        camera_zoom: None,
        reward: None,
    });
    let hall_room = ambition_platformer2d_world::rooms::RoomSpec::new(
        "hall",
        ae::World::new("hall", ae::Vec2::new(800.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new(),
        ),
    );
    let mut app = App::new();
    app.add_message::<ambition_combat::death_rules::ActorDiedMessage>();
    app.add_message::<EncounterCommand>();
    app.add_message::<EncounterEventMsg>();
    app.add_message::<ambition_encounter::EncounterRelease>();
    app.init_resource::<ambition_time::SimTick>();
    app.add_message::<ambition_combat::events::SetFlagsRequested>();
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.insert_resource(ambition_platformer2d_shared_tangle::time::SimDt { dt: 1.0 / 60.0 });
    app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
    app.init_resource::<ambition_platformer2d_interaction::switches::ResolvedSwitchActivations>();
    app.insert_resource(switch_index(&[]));
    app.init_resource::<ambition_persistence::quest::QuestRegistry>();
    ambition_platformer2d_world::rooms::insert_room_set(
        app.world_mut(),
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic("hall", vec![hall_room, goblin_room], Vec::new(),
        ),
    );
    let goblin = ambition_platformer2d_shared_tangle::lifecycle::session_world_component::<
        ambition_platformer2d_world::rooms::RoomSet,
    >(app.world())
    .and_then(|set| set.definition_by_id("goblin_encounter"))
    .expect("the set has the encounter's room");
    for room in rooms {
        app.world_mut().spawn((RoomInstanceRoot, room, goblin.clone()));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::markers::PlayerEntity,
            ambition_platformer2d_core::BodyKinematics { material: Default::default(),
                pos: ae::Vec2::new(100.0, 100.0),
                vel: ae::Vec2::ZERO,
                canonical_size: ae::Vec2::new(20.0, 40.0),
                facing: 1.0,
            },
            InRoomInstance(room),
        ));
    }
    app.add_systems(
        Update,
        (
            crate::project_live_encounter_occurrences,
            crate::drive_wave_encounters,
            ambition_encounter::reduce_encounter_lifecycles,
        )
            .chain(),
    );

    // The first requests of both rooms, as (room, mob id).
    let mut requested: Vec<(Option<LiveRoomInstance>, String)> = Vec::new();
    for _ in 0..400 {
        app.update();
        requested.extend(
            app.world()
                .resource::<Messages<EncounterEventMsg>>()
                .iter_current_update_messages()
                .filter_map(|msg| match &msg.event {
                    EncounterEvent::SpawnCommand { id, .. } => Some((msg.room, id.clone())),
                    _ => None,
                }),
        );
        if rooms.iter().all(|room| requested.iter().any(|(asked, _)| *asked == Some(*room))) {
            break;
        }
    }
    for room in rooms {
        let ids: Vec<&String> = requested.iter().filter(|(asked, _)| *asked == Some(room)).map(|(_, id)| id).collect();
        assert!(!ids.is_empty(), "precondition: #{room:?} asked for no mob in 400 ticks");
    }
    // Served in room order, so #2's mobs are the later entities.
    for (index, room) in rooms.into_iter().enumerate() {
        for (_, id) in requested.iter().filter(|(asked, _)| *asked == Some(room)) {
            let current = if index == dead { 0 } else { 3 };
            app.world_mut().spawn((
                ambition_combat::components::EncounterMob::new("goblin_encounter"),
                ambition_combat::components::FeatureId(id.clone()),
                ambition_characters::actor::BodyHealth::new(ambition_characters::actor::Health {
                    current,
                    max: 3,
                    invulnerable: Default::default(),
                }),
                InRoomInstance(room),
            ));
        }
    }
    app.update();
    let world = app.world_mut();
    let mut query = world.query::<(&ambition_encounter::EncounterParticipants, Option<&InRoomInstance>,
    )>();
    let mut liveness: Vec<_> = query
        .iter(world)
        .map(|(participants, room)| {
            let room = room.map(|room| room.0);
            let served: Vec<bool> = participants
                .members
                .iter()
                .filter(|member| {
                    requested.iter().any(|(asked, id)| *asked == room && *id == member.id)
                })
                .map(|member| member.alive)
                .collect();
            (room, served)
        })
        .collect();
    liveness.sort();
    liveness
}

/// Each occurrence holds the liveness of its own room's mobs, whichever room
/// the dead mobs are in. Before, the lookup took the mobs of the encounter id
/// in every room, so one room's mob answered for the other's of the same id.
#[test]
fn an_occurrence_reads_the_liveness_of_its_own_rooms_mobs() {
    for dead in [0, 1] {
        let liveness = liveness_by_room(dead);
        assert_eq!(liveness.len(), 2, "two occurrences, one in each room: {liveness:?}");
        for (index, (_, alive)) in liveness.iter().enumerate() {
            assert!(!alive.is_empty(), "precondition: occurrence {index} holds no served member");
            assert!(
                alive.iter().all(|alive| *alive == (index != dead)),
                "with the mobs of room {dead} dead, occurrence {index} read another room's mobs: {liveness:?}"
            );
        }
    }
}

/// ISL-2d: a switch's quest flags are its room's writes. The first press
/// dates each flag it turns on in the switch's live room, at this tick, so a
/// rewind of that room takes them back; a press that changes no flag dates
/// nothing (the log keeps only what a rewind must put back).
#[test]
fn a_switch_dates_the_flags_it_turns_on_in_its_own_room() {
    use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, RoomWrite};
    use bevy::prelude::*;

    let room = LiveRoomInstance::ACTIVATION.next();
    let mut app = App::new();
    app.add_message::<ambition_combat::death_rules::ActorDiedMessage>();
    app.add_message::<ambition_encounter::EncounterCommand>();
    app.add_message::<ambition_encounter::EncounterEventMsg>();
    app.add_message::<ambition_combat::events::SetFlagsRequested>();
    app.insert_resource(ambition_time::WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
    app.insert_resource(ambition_time::SimTick(42));
    app.init_resource::<ambition_persistence::save::AmbitionGameSave>();
    app.insert_resource(ambition_platformer2d_interaction::switches::ResolvedSwitchActivations(vec![
        ambition_platformer2d_interaction::switches::ResolvedSwitchActivation {
            subject: None,
            id: "lever".into(),
            action: ambition_platformer2d_interaction::switches::SwitchAction::ToggleFlag,
            target_encounter: String::new(),
            room: Some(room),
            on: true,
        },
    ]));
    app.insert_resource(switch_index(&[]));
    app.init_resource::<ambition_persistence::quest::QuestRegistry>();
    // A session with a room set: the driver is gated on one.
    ambition_platformer2d_world::rooms::insert_room_set(
        app.world_mut(),
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            "hall",
            vec![ambition_platformer2d_world::rooms::RoomSpec::new(
                "hall",
                ae::World::new("hall", ae::Vec2::new(800.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new()),
            )],
            Vec::new(),
        ),
    );
    // The driver runs only with a player body.
    app.world_mut().spawn((
        ambition_platformer2d_shared_tangle::markers::PlayerEntity,
        ambition_platformer2d_core::BodyKinematics { material: Default::default(),
            pos: ae::Vec2::new(100.0, 100.0),
            vel: ae::Vec2::ZERO,
            canonical_size: ae::Vec2::new(20.0, 40.0),
            facing: 1.0,
        },
    ));
    app.add_systems(Update, crate::drive_wave_encounters);
    let written = |app: &App| -> Vec<(String, Option<RoomWrite>)> {
        app.world()
            .resource::<Messages<ambition_combat::events::SetFlagsRequested>>()
            .iter_current_update_messages()
            .flat_map(|write| write.changes.iter().map(move |(id, _)| (id.clone(), write.written)))
            .collect()
    };
    app.update();
    let dated = Some(RoomWrite { room, tick: 42 });
    assert_eq!(
        written(&app),
        [
            ("test_switch_toggled".to_string(), dated),
            (ambition_platformer2d_interaction::switches::switch_used_flag("lever"), dated),
        ],
        "the switch's flags are not its room's writes"
    );
    // Both flags already on: a second press asks again and dates nothing.
    {
        let mut save = app.world_mut().resource_mut::<ambition_persistence::save::AmbitionGameSave>();
        save.data_mut().set_flag("test_switch_toggled", true);
        save.data_mut().set_flag(ambition_platformer2d_interaction::switches::switch_used_flag("lever"), true);
    }
    app.update();
    assert!(written(&app).iter().all(|(_, written)| written.is_none()), "{:?}", written(&app));
}

/// The chest of a cleared encounter holds what its trigger authors, and the
/// small heal when it authors nothing.
#[test]
fn an_encounter_trigger_authors_what_its_chest_holds() {
    use ambition_platformer2d_world::rooms::PickupKind;
    let held = |reward: Option<PickupKind>| {
        let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
            "ring",
            ae::World::new("ring", ae::Vec2::new(800.0, 600.0), ae::Vec2::new(16.0, 16.0), Vec::new()),
        );
        room.encounter_triggers.push(ambition_platformer2d_world::rooms::EncounterTriggerSpec {
            id: "ring".into(),
            min: ae::Vec2::ZERO,
            size: ae::Vec2::new(400.0, 200.0),
            camera_zoom: None,
            reward,
        });
        crate::loading::prepare_room_encounters(&room, None).remove(0).reward
    };
    let star = PickupKind::Item { item_id: "shuriken".into() };
    assert_eq!(held(Some(star.clone())), star);
    assert_eq!(held(None), ambition_encounter::spec::default_encounter_reward());
}
