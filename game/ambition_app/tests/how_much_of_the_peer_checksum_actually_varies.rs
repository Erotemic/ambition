//! Measure how many peer-checksummed rollback entries change during play.
//!
//! Join checksum-feeding registrations against the rollback restore
//! audit by exact Rust type name. Assert the join is nonempty; a failed
//! join must not look like constant state. Constant entries are not
//! necessarily defects. A moving live value with a constant projection
//! requires a separate test.
//!
//! The input cadence must be per test instance, not process-global, so
//! concurrent test hosts do not alter one another's input streams.
//! See `docs/planning/triage/a-composition-acceptance-that-only-fails-in-company.md`.

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{
    AgentAction, Platformer2dSimHarness, TimestepMode,
};

type OwnedItems = ambition_platformer2d::item::OwnedItems;
type Item = ambition_platformer2d::item::Item;

const ROOM: &str = "combat_calibration_lab";

/// ⚠ FROM TICK 4. A per-tick grant starting at tick 1 kills the session at step
/// 6, and everything after that is a frozen world agreeing with itself — which
/// would make every entry here read as constant for a reason that has nothing to
/// do with the checksum. Measured by CalculexAmbition: gated to tick 4 the same
/// grant runs 240 steps clean.
fn grant_each_tick_from_four(
    tick: bevy::prelude::Res<ambition_platformer2d::time::SimTick>,
    mut owned: bevy::prelude::ResMut<OwnedItems>,
) {
    if tick.0 >= 4 {
        owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("healthcell"), 1);
    }
}

/// Move, jump and press attack on an edge — the cadence measured to actually
/// arm state in this composition (`does_a_presence_probed_row_move_when_its_value_does.rs`
/// found that holding attack moves nothing and only a LANDING moves
/// `BodyAnimFacts`).
fn playing() -> impl FnMut() -> AgentAction {
    let mut n = 0usize;
    move || {
        let phase = n;
        n += 1;
        AgentAction {
            move_x: if (phase / 30) % 2 == 0 { 1.0 } else { -1.0 },
            right_pressed: (phase / 30) % 2 == 0,
            left_pressed: (phase / 30) % 2 == 1,
            jump: phase % 8 == 0,
            jump_held: phase % 8 < 3,
            attack: phase % 12 == 0,
            ..AgentAction::default()
        }
    }
}

fn run_with(mut action: impl FnMut() -> AgentAction) -> Platformer2dSimHarness {
    use ambition_platformer2d::sim::SimScheduleExt;
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ROOM)
            .with_sync_test_rollback_settings(4, 10),
        |app, options| {
            ambition_app::rl_sim::ambition_sim_composition(app, options)?;
            let label = app.sim_schedule();
            app.add_systems(label, grant_each_tick_from_four);
            Ok(())
        },
    )
    .expect("the sync-test harness builds with a gated grant inside the tick");
    sim.world_mut()
        .insert_resource(ambition_platformer2d::rollback::RollbackRestoreAudit::enabled());
    for _ in 0..240 {
        sim.step(action());
    }
    sim
}

/// The same composition with the grant moved OUT of the rewinding schedule —
/// the synthetic subject the detector is asserted against.
///
/// ⭐⭐ **THE POISON IS THE FIXTURE, WHICH IS WHY IT CANNOT DIE OF SUCCESS.**
/// `no_registered_type_is_written_outside_the_rewinding_schedule` used
/// `AmbitionGameSave` as its positive control because production was writing it
/// from `Update`; ROLLBACK-BAG-DESYNC's P0 repair moved it into the schedule and
/// the control went with it. A control that is a live defect has a lifetime
/// bounded by the defect. This one reproduces the defect DELIBERATELY in a
/// fixture nothing else uses, so the detector keeps a subject no repair can take
/// away.
///
/// ⚠ THE SUBJECT IS THE SAME SYSTEM, ONE SCHEDULE OVER, and that is the point:
/// `run_with` adds `grant_each_tick_from_four` to `app.sim_schedule()` and this
/// adds it to `Update`. The only difference between the two runs is WHERE the
/// write happens, so a detector that reports the same answer for both is
/// reporting on something else.
///
/// ⛔⛤ **AND THAT SENTENCE WAS FALSE UNTIL 2026-09-16: THE TWO RUNS ALSO GOT
/// DIFFERENT INPUTS.** `playing` kept its cadence phase in a `static
/// AtomicUsize`, because `run_with` took a bare `fn() -> AgentAction` and a `fn`
/// pointer cannot carry state. Every caller in this file drew from that one
/// counter, so the "controlled" pair compared 240 steps at phases 0..239 against
/// 240 steps at phases 240..479 — a different input sequence with the schedule
/// change. `playing()` builds a fresh cadence per call now and `run_with` takes
/// `impl FnMut()`. Same root cause as
/// `does_a_presence_probed_row_move_when_its_value_does`'s flake, found by
/// censusing the interior-mutable `static`s in `tests/`.
fn run_with_a_writer_outside_the_schedule() -> Platformer2dSimHarness {
    let mut sim = Platformer2dSimHarness::build(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ROOM)
            .with_sync_test_rollback_settings(4, 10),
        |app, options| {
            ambition_app::rl_sim::ambition_sim_composition(app, options)?;
            app.add_systems(bevy::prelude::Update, grant_each_tick_from_four);
            Ok(())
        },
    )
    .expect("the sync-test harness builds with the grant outside the tick");
    sim.world_mut()
        .insert_resource(ambition_platformer2d::rollback::RollbackRestoreAudit::enabled());
    let mut action = playing();
    // The writer outside the schedule desyncs the sync test (measured: frames
    // 3 and 4). That writer is this fixture's subject, so it steps on over
    // the unhealthy session.
    for _ in 0..240 {
        sim.step_over_an_unhealthy_session(action());
    }
    sim
}

/// `(hashed type names, hashed names that also carry a probe)`.
fn hashed_types(sim: &Platformer2dSimHarness) -> (Vec<String>, Vec<String>) {
    let probed: std::collections::BTreeSet<&str> = sim
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackChecksumProbes>()
        .type_names()
        .into_iter()
        .collect();
    let registry = sim
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackRegistry>();
    let mut hashed: Vec<String> = registry
        .descriptors()
        .filter(|d| d.kind.feeds_peer_checksum())
        .map(|d| d.type_name.clone())
        .collect();
    hashed.sort();
    hashed.dedup();
    let with_probe = hashed
        .iter()
        .filter(|name| probed.contains(name.as_str()))
        .cloned()
        .collect();
    (hashed, with_probe)
}

// ---------------------------------------------------------------------------
// S8's four `Update`-WRITTEN HASHED ENTRIES, ASKED THE ONLY QUESTION THAT
// SEPARATES "QUIET" FROM "FROZEN".
//
// ⛔⛤ S8 measured `CustodyBaseline` and `OccurrenceBaseline` "clean" and STATED
// its own limit: the audit reports which entries DIVERGED, not whether the
// system that writes them ran at all. The paired census above closes half of
// that — all three of `CustodyBaseline`, `OccurrenceBaseline` and the New Game
// latch (deleted 2026-09-29) were CONSTANT under both idle and play, so their
// clean verdict had nothing to disagree about.
//
// ⚠ AND CONSTANT IS NOT FROZEN. A baseline nobody re-checkpoints in this room is
// legitimately quiet, and that is indistinguishable from a snapshot that stopped
// tracking — which is exactly the trap `AmbitionGameSave` sprang. The
// discriminator is the LIVE value: read it at the start and at the end of the
// same run. Live MOVED + census constant is the save's defect; live constant is a
// quiet subject and says nothing.

// ---------------------------------------------------------------------------
// S8's POPULATION, MEASURED RATHER THAN READ OFF EIGHT SYSTEMS' SCHEDULES.
//
// ⛔⛤ S8 found its four by reading `add_systems` calls and registrations —
// careful work that a forwarder, a set, or a `cfg` can hide from. The GGRS
// advance runs in `PreUpdate` (`run_ggrs_schedules`), so at the END of a frame
// the live world is the last saved frame PLUS whatever ran outside the rewinding
// schedule. `record_live_census` compares the two, and what it names is that
// population directly.
//
// ⚠ IT NAMES A POPULATION, NOT A DEFECT. Presentation state is legitimately
// written there. What makes an entry dangerous is that it ALSO feeds the peer
// checksum — the registry knows that and the audit does not, so the JOIN is the
// finding and it is done here.

/// ⛔⛤ **S8'S POPULATION, ASSERTED: EXACTLY ONE REGISTERED TYPE IS WRITTEN
/// OUTSIDE THE REWINDING SCHEDULE, AND IT IS THE SAVE.**
///
/// S8 found four `Update`-written hashed entries by reading `add_systems` calls.
/// Measured over 240 frames by comparing the world at the end of the GGRS advance
/// with the world at the end of the frame, the answer is **one**:
/// `AmbitionGameSave`. The other three are explained by this instrument's two
/// stated blind spots rather than by disagreement — the New Game latch (deleted
/// 2026-09-29) was put back within the frame, and `CustodyBaseline` / `OccurrenceBaseline` are
/// measured EMPTY for the whole run (`probe_whether_s8s_baselines_are_quiet_or_frozen`).
///
/// ⚠ **THE POPULATION IS "TYPES WHOSE PROBE CAN SEE A VALUE CHANGE", NOT "ALL
/// STATE".** A presence probe counts carriers and is blind to a value, and a type
/// that is not rollback-registered at all cannot appear here however it is
/// written — `SeatControlFrameModes` and `PlayerDamagePolicy` are both written
/// outside the simulation, read by sim systems, and invisible to this arm
/// because neither is registered. `PlayerDamagePolicy` changes only at an
/// admitted rebase (`Q120`), so no resimulated frame reads a new value.
///
/// ⛔⛤ **THE POSITIVE CONTROL DIED OF SUCCESS ON 2026-09-16 AND THIS ARM IS
/// WEAKER FOR IT — SAID OUT LOUD BECAUSE A GUARD CHANGED BY THE WORK IT WAS
/// WATCHING IS THE ONE TO DISTRUST.** The control was `AmbitionGameSave` MUST
/// appear, established independently by reading its registration and by the
/// pinned-snapshot measurement. It does not appear any more: the three
/// live→save mirrors moved into the sim schedule (ROLLBACK-BAG-DESYNC's P0
/// repair), so the set this arm measures is now genuinely EMPTY and the arm's
/// own control was the defect.
///
/// ⛔ **SO AN EMPTY SET NO LONGER DISTINGUISHES A CLEAN WORLD FROM A BLIND
/// INSTRUMENT, and the floors below do not fully close that.** They prove the
/// audit ran and that the world was moving; they do NOT prove the
/// outside-the-schedule DETECTOR still has power, because nothing in the tree
/// exercises it any more.
/// ⇒ **THE SYNTHETIC POSITIVE CONTROL** (2026-10-08):
/// `the_outside_the_schedule_detector_names_a_hashed_resource_written_from_update`
/// writes the hashed bag from `Update` and asserts the detector names it. It is a
/// poison kept as a fixture, not a live defect, so it cannot die of success the
/// way this one did.
/// (YardratAmbition's arm and their framing: a control pinned to a live defect
/// dies when the defect is fixed.)
#[test]
fn no_registered_type_is_written_outside_the_rewinding_schedule() {
    let sim = run_with(playing());
    let (hashed, _) = hashed_types(&sim);
    let hashed: std::collections::BTreeSet<String> = hashed.into_iter().collect();
    let audit = sim
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackRestoreAudit>();
    assert!(
        audit.live_comparisons > 0,
        "the live census never ran or never had a post-advance baseline to \
         compare against, so the empty set below would be a reading about the \
         instrument ({})",
        audit.coverage()
    );
    // ⛔ THE WORLD MUST HAVE BEEN MOVING. This does not replace the positive
    // control the repair removed — see this arm's doc — but it does refuse the
    // cheapest way for the set below to be empty: a run in which nothing
    // happened at all.
    let moved = audit.types_whose_census_moved_across_compared_frames();
    assert!(
        moved.len() >= 5,
        "only {} type(s) moved across the compared frames, so this was a \
         near-static world and an empty set below says nothing about where \
         writes happen",
        moved.len()
    );
    let outside: Vec<&str> = audit.written_outside_the_rewinding_schedule();
    assert_eq!(
        outside,
        Vec::<&str>::new(),
        "a registered type other than the save is being written outside the \
         rewinding schedule. ⇒ THAT IS THE GOOD FAILURE IF IT IS NEW WORK and the \
         bad one if it is a regression: check whether the new entry also feeds \
         the peer checksum, because that is what turns this population into a \
         desync candidate. Of the {} entries that feed it, the save was the only \
         member of this set on 2026-09-16.",
        hashed.len()
    );
}


/// ⭐ THE POSITIVE CONTROL OF
/// `no_registered_type_is_written_outside_the_rewinding_schedule`: a hashed
/// resource written from `Update` is named by the detector.
///
/// This fixture adds the same grant system to `Update` instead of
/// `app.sim_schedule()`, so `OwnedItems` (registered, inside the peer
/// checksum) is written outside the rewinding schedule on every tick from the
/// fourth. The detector compares each type's census at the end of the GGRS
/// advance with its census at the end of the frame, so it sees only a type
/// whose probe reads its value.
///
/// Until 2026-10-08 the bag had a presence probe (`(count: 1, xor: 0)`
/// whatever its value), and this arm recorded that the detector could not see
/// this write. Q129 hashes the bag by its own value
/// (`OwnedItems::checksum`), so the fixture is now the control the arm above
/// was owed: a poison kept as a fixture, which cannot be fixed away the way a
/// live defect can.
///
/// The other clone-registered resources still have presence probes, so an
/// `Update` write to one of them is still invisible to the detector
/// (`RollbackChecksumProbes::presence_only_type_names`).
#[test]
fn the_outside_the_schedule_detector_names_a_hashed_resource_written_from_update() {
    let sim = run_with_a_writer_outside_the_schedule();
    let subject = std::any::type_name::<OwnedItems>();
    let audit = sim
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackRestoreAudit>();
    // The premise: the comparison happened, so an empty set below would be
    // about the detector and not about the audit.
    assert!(
        audit.live_comparisons > 0,
        "the live census never ran, so this says nothing about the detector ({})",
        audit.coverage()
    );
    let probes = sim
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackChecksumProbes>();
    assert!(
        !probes.presence_only_type_names().contains(&subject),
        "precondition: `{subject}` has a presence probe again, so the detector \
         cannot see its value change and this control measures nothing"
    );
    let outside: Vec<&str> = audit.written_outside_the_rewinding_schedule();
    assert!(
        outside.contains(&subject),
        "the fixture writes `{subject}` from `Update` on every tick, and the \
         detector did not name it over {} live comparison(s): it is blind. \
         Named: {outside:?}",
        audit.live_comparisons
    );
}


