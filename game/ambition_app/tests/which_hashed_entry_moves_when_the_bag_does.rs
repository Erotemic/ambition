//! ROLLBACK-BAG-DESYNC — the per-entry attribution the row says is owed.
//!
//! The row establishes that granting an item once per tick desyncs a GGRS
//! sync test within six ticks, by either road, while `OwnedItems` itself was
//! `resource-clone` and **not hashed** — so the bag could not be the value the
//! two passes disagreed about. Something hashed derived from it. (The bag is
//! hashed by its own value since schema 327, Q129.) Three candidates were
//! eliminated by measurement and the row's own next step is:
//!
//! > *"The registry already knows every entry that feeds the peer checksum, so
//! > the direct route is a per-entry checksum dump at the mismatching frames
//! > rather than another hypothesis — the three above were each cheap and each
//! > wrong, which is the argument for instrumenting instead of guessing a fourth
//! > time."*
//!
//! ⭐⭐ **THAT INSTRUMENT ALREADY EXISTS AND IS ALREADY RUNNING UNDER ANOTHER
//! NAME.** `RollbackRestoreAudit` + `record_saved_census` take a per-type census
//! at every save and COMPARE it when GGRS saves the same frame twice — which is
//! exactly what a resimulation is. Its own doc says so: *"the cheapest possible
//! place to answer 'the aggregate says frames 149-151 differ — differ in WHAT':
//! no second run, no bisection, just the census already being taken."* Five
//! existing arms turn it on; none of them turns it on over a world whose bag is
//! moving.
//!
//! ⇒ So this file adds no instrument. It points the existing one at the repro.

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{
    AgentAction, Platformer2dSimHarness, TimestepMode,
};

type OwnedItems = ambition_platformer2d::item::OwnedItems;
type Item = ambition_platformer2d::item::Item;

/// The room the other rollback arms use.
const ROOM: &str = "combat_calibration_lab";

/// ⚠ THE WINDOW IS FRAMES 0–6, NOT 240. The mismatch is reported at frames
/// `[2, 3, 4]` and the session dies at step 6; everything after that is a frozen
/// world agreeing with itself. A probe that ran 240 steps and printed the end
/// state would report on the freeze and not on the divergence.
const LIVE_STEPS: usize = 8;

fn grant_each_tick(mut owned: bevy::prelude::ResMut<OwnedItems>) {
    owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("healthcell"), 1);
}

/// ⛔ THE CONTROL, and it is the same one the row used to separate the VALUE from
/// the system: identical `ResMut<OwnedItems>`, identical schedule position,
/// identical change detection, and it grants ZERO. If the audit reports the same
/// divergences here, they are not about the bag.
fn touch_the_bag_each_tick(mut owned: bevy::prelude::ResMut<OwnedItems>) {
    owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("healthcell"), 0);
}

fn sim_composed_with<M>(
    system: impl bevy::prelude::IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>
        + Clone
        + Send
        + Sync
        + 'static,
) -> Platformer2dSimHarness {
    use ambition_platformer2d::sim::SimScheduleExt;
    Platformer2dSimHarness::build(
        crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room(ROOM)
            .with_sync_test_rollback_settings(4, 10),
        |app, options| {
            ambition_app::rl_sim::ambition_sim_composition(app, options)?;
            let label = app.sim_schedule();
            app.add_systems(label, system.clone());
            Ok(())
        },
    )
    .expect("the sync-test harness builds with a grant inside the tick")
}

/// ⛔ THE WHOLE HASHED VALUE, NOT ONE FIELD OF IT. `AmbitionGameSave::checksum`
/// serialises the ENTIRE save to RON and hashes the bytes, so every field is in
/// the peer-visible value. Sampling one field and concluding "the save is not
/// changing" is a claim about that field.
fn save_checksum(sim: &Platformer2dSimHarness) -> u64 {
    sim.world()
        .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .checksum()
}

/// ⛔ THE SAME LIST BY QUANTITY. `PersistedItem` is `{ id, count }`, so granting
/// the same item repeatedly moves a `count` and leaves the ROW COUNT alone.
fn mirrored_quantity(sim: &Platformer2dSimHarness) -> u32 {
    sim.world()
        .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
        .data()
        .items()
        .iter()
        .map(|item| item.count)
        .sum()
}

/// ⛔⛤ **THE ATTRIBUTION, PINNED — exactly one hashed entry diverges, and it is
/// the save mirror.**
///
/// This is the answer ROLLBACK-BAG-DESYNC asked for, asserted rather than
/// printed, so that a fix, a second diverging entry, or a regression all report
/// instead of needing the probe re-read.
///
/// ⚠ **THE GRANT MUST BE PER-TICK AND SUSTAINED.** Measured by CalculexAmbition:
/// a `SimTick`-gated grant firing ONCE at tick 20 runs 240 steps clean, health
/// `Ok`, with the bag moving 3 → 4. Only the sustained per-tick change
/// reproduces. ⇒ An arm rewritten to grant once would report an empty divergence
/// set, which this arm's own assertion reads as "the repair landed" — so the
/// cadence is load-bearing and both audits are floored on `resimulations > 0`
/// before either result is read.
///
/// ✅ **REPAIRED 2026-09-16, AND THIS ARM NOW GUARDS THE REPAIR RATHER THAN THE
/// DEFECT.** The three live→save mirrors moved into the sim schedule, so a replay
/// re-derives them and the divergence set went from
/// `["ambition_persistence::save::AmbitionGameSave"]` to EMPTY.
///
/// ⛔⛤ ITS DOC SAID *"delete this arm and close the row"* AND IT IS CONVERTED
/// INSTEAD, deliberately: an empty divergence set is the whole content of the
/// repair, so the assertion that was evidence of the defect is exactly the
/// assertion that should now hold forever. Deleting it would retire the only arm
/// that can notice the mirrors drifting back out of the rewind window.
///
/// ⛔ **AND AN EMPTY SET IS THE EASIEST VACUOUS PASS IN THIS FILE**, which is why
/// the premises below it are not optional. "Nothing diverged" is also what a run
/// that compared nothing, mirrored nothing, or held the save constant would
/// report. This arm therefore requires, before reading the silence: both audits
/// resimulated, the live bag moved, AND the save's own census took MANY values
/// across the compared frames. The last one is the point of the repair — the
/// save is now genuinely being compared and agreeing, rather than agreeing
/// because it cannot differ.
///
/// ⚠ **WHICH FAILURE DIRECTION IS WHICH NOW.** A NON-empty set is a regression:
/// the named type is writing hashed state from outside the rewinding schedule. A
/// failing PREMISE is not a regression in the save at all — it means this arm
/// stopped exercising the thing it claims to, and the number it reports should be
/// believed about the instrument rather than about the world.
#[test]
fn no_hashed_entry_disagrees_with_its_replay_when_the_bag_moves() {
    let mut granting = sim_composed_with(grant_each_tick);
    granting
        .world_mut()
        .insert_resource(ambition_platformer2d::rollback::RollbackRestoreAudit::enabled());
    let mut control = sim_composed_with(touch_the_bag_each_tick);
    control
        .world_mut()
        .insert_resource(ambition_platformer2d::rollback::RollbackRestoreAudit::enabled());
    for _ in 0..LIVE_STEPS {
        granting.step(AgentAction::default());
        control.step(AgentAction::default());
    }

    let granting_audit = granting
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackRestoreAudit>();
    // ⛔ FLOOR BOTH SIDES, NOT JUST THE CONTROL. An audit that saw no
    // resimulation reports no divergence, and on THIS side that reads as "the
    // repair landed" rather than as "the instrument saw nothing".
    assert!(
        granting_audit.resimulations > 0,
        "the granting audit saw no resimulation ({}), so the divergence set below \
         is a reading about the audit and not about the world",
        granting_audit.coverage()
    );
    let diverging: std::collections::BTreeSet<&str> = granting_audit
        .divergences
        .iter()
        .map(|divergence| divergence.type_name)
        .collect();

    // ⛔ COVERAGE BEFORE THE CONTROL'S SILENCE IS READ. An audit that compared
    // nothing reports no divergence, which reads exactly like a clean world.
    let control_audit = control
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackRestoreAudit>();
    assert!(
        control_audit.resimulations > 0,
        "the control audit saw no resimulation ({}), so its silence is a reading \
         about the audit and not about the world",
        control_audit.coverage()
    );
    let control_diverging: std::collections::BTreeSet<&str> = control_audit
        .divergences
        .iter()
        .map(|divergence| divergence.type_name)
        .collect();
    assert!(
        control_diverging.is_empty(),
        "the CONTROL diverges too ({control_diverging:?}), so the cause is not the \
         bag's value moving — it is the system's presence in the schedule, and \
         every elimination in ROLLBACK-BAG-DESYNC needs redoing"
    );

    // ⛔ THE PREMISE THAT STOPS AN EMPTY SET BEING A FREE PASS. A save whose
    // hashed projection is PINNED agrees with its replay trivially — that was
    // this repository's state before the repair, at 1 distinct census while its
    // busiest neighbours took 238. Requiring the projection to vary is what makes
    // the silence below a statement about the world.
    type Save = ambition_platformer2d::persistence::save::AmbitionGameSave;
    let tracked = granting_audit.distinct_censuses_across_compared_frames_of::<Save>();
    assert!(
        tracked > 1,
        "the save's hashed projection took {tracked} value(s) across the frames \
         this audit compared, so it is pinned and agreeing with its replay costs \
         it nothing. The empty divergence set below would be vacuous. See \
         `the_saves_hashed_snapshot_tracks_the_frames_it_is_compared_at`."
    );

    assert!(
        diverging.is_empty(),
        "these hashed entries disagree with themselves across a resimulation: \
         {diverging:?}. Each is writing rollback-registered state that feeds the \
         peer checksum from a schedule the rewind does not replay — the defect \
         ROLLBACK-BAG-DESYNC repaired for the three save mirrors, returning."
    );
}

/// ⛔⛤ **THE PINNING, ASSERTED — AND THIS ARM IS PINNED TO A LIVE DEFECT ON
/// PURPOSE, SO ITS MESSAGE SAYS WHICH FAILURE DIRECTION IS THE GOOD ONE.**
///
/// `AmbitionGameSave` is `resource-clone-custom-checksum`: it is INSIDE the
/// session checksum, projected through `AmbitionGameSave::checksum`, which
/// serialises the whole save. Measured 2026-09-16, over a run whose live save
/// reaches 247 mirrored items: across every frame GGRS saved twice, that
/// projection takes **exactly one value**, the early-game one.
///
/// ⇒ So the save is in the peer contract by registration and out of it in
/// effect. A clean divergence report about it is not evidence it is compared
/// correctly; it is evidence that what is compared is frozen. `Q129` is decided
/// (2026-10-03): the peer protocol compares the canonical semantic durable
/// state. This arm exists so the measurement cannot quietly stop being true.
///
/// ⚠ **THE NUMBER THIS ARM PINS IS THE IDLE ONE, AND SAYING SO IS NOT A HEDGE.**
/// It steps with `AgentAction::default()`. Re-measured with an ACTING agent over
/// the same 236 compared frames, the save's census takes **2** values rather than
/// 1 — so the entry is not literally frozen, it is effectively frozen, and the
/// comparison that carries the finding is against its neighbours in the same run:
/// ten hashed entries take **238** distinct values there
/// (`how_much_of_the_peer_checksum_actually_varies.rs`). The idle number is the
/// reproducible one, which is why it is the one asserted.
///
/// ✅ **THE GOOD FAILURE ARRIVED 2026-09-16 AND THIS ARM IS INVERTED, NOT
/// DELETED.** Its doc said `distinct > 1` means the snapshot started tracking and
/// to delete it. It did — **236 values across 236 compared frames**, from 1 —
/// when the three live→save mirrors moved into the sim schedule.
///
/// ⛔⛤ **DELETING IT WOULD HAVE THROWN AWAY THE ACCEPTANCE CRITERION.** The
/// 2026-09-16 merged-state review refused to accept the repair on the repro
/// alone: acceptance must show a representative in-simulation save mutation is
/// *"genuinely being compared across repeated snapshots, rather than the checksum
/// becoming accidentally pinned and therefore incapable of disagreement."* That
/// is this measurement, standing. A checksum that cannot disagree looks exactly
/// like a checksum that agrees, and nothing else in the tree can tell them apart.
///
/// ⚠ **THE FLOOR IS 50 AND NOT `> 1` ON PURPOSE.** The pinned regime read 1
/// idle and 2 with an acting agent, so `> 1` would accept the effectively-frozen
/// state this arm exists to refuse. The repaired regime reads 236 against
/// neighbours' 238 — essentially every compared frame — so 50 sits an order of
/// magnitude above the defect and far below the measurement, and distinguishes
/// the two regimes without being brittle.
/// ⛔ The bad failure is a CONTROL going empty: that means nothing moved at all
/// and this arm is reporting on a dead run.
#[test]
fn the_saves_hashed_snapshot_tracks_the_frames_it_is_compared_at() {
    fn grant_each_tick_from_four(
        tick: bevy::prelude::Res<ambition_platformer2d::time::SimTick>,
        mut owned: bevy::prelude::ResMut<OwnedItems>,
    ) {
        if tick.0 >= 4 {
            owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("healthcell"), 1);
        }
    }
    type Save = ambition_platformer2d::persistence::save::AmbitionGameSave;

    let mut sim = sim_composed_with(grant_each_tick_from_four);
    sim.world_mut()
        .insert_resource(ambition_platformer2d::rollback::RollbackRestoreAudit::enabled());
    for _ in 0..240 {
        sim.step(AgentAction::default());
    }
    let mirrored = mirrored_quantity(&sim);
    let live = save_checksum(&sim);
    let audit = sim
        .world()
        .resource::<ambition_platformer2d::rollback::RollbackRestoreAudit>();

    // ⛔ THE CONTROL FIRST, AND IT IS THE ABSENCE OF THE SUBJECT: other types'
    // censuses must have moved at the same instants, or "the save never moved"
    // is a reading about the audit rather than about the save.
    let moved = audit.types_whose_census_moved_across_compared_frames();
    assert!(
        moved.len() >= 5,
        "only {} type(s) moved across the compared frames, so the audit was \
         recording a near-static world and the save holding one value says \
         nothing. Measured 2026-09-16: 13 moved, nine of them taking 238 \
         distinct values across 236 compared frames",
        moved.len()
    );
    assert!(
        audit.resimulations > 0,
        "GGRS never saved the same frame twice, so nothing was compared ({})",
        audit.coverage()
    );
    // ⛔ AND THE PREMISE: the live save must actually have moved, or a frozen
    // snapshot is the correct snapshot of a frozen value.
    assert!(
        mirrored > 1,
        "the run mirrored {mirrored} item(s) into the save, so the live value \
         barely moved and a constant snapshot of it would be correct"
    );

    let distinct = audit.distinct_censuses_across_compared_frames_of::<Save>();
    assert!(
        distinct >= 50,
        "the save's hashed projection took only {distinct} value(s) across the \
         frames this audit compared, while the live save reached {mirrored} items \
         and checksum {live:#018x}. ⛔ A PINNED PROJECTION AGREES WITH ITS REPLAY \
         BECAUSE IT CANNOT DIFFER, so every peer-checksum result about the save \
         becomes vacuous — including the empty divergence set asserted by \
         `no_hashed_entry_disagrees_with_its_replay_when_the_bag_moves`. Measured \
         2026-09-16: 1 value before the mirrors moved into the sim schedule, 236 \
         after, against 238 for the busiest neighbours. Below 50 means the save \
         has drifted back out of the rewind window, or its projection has \
         narrowed to something that no longer tracks the state it covers."
    );
}

/// ⭐ Q129: THE BAG IS COMPARED BY ITS OWN VALUE. While a grant moves the bag
/// every tick, the audit's census of `OwnedItems` takes more than one value
/// across the compared frames, and the bag agrees with its replay. A
/// presence-probed resource takes one census value whatever it holds, so
/// before the bag was in the peer checksum this read 1. The control is the
/// same system granting nothing: the bag does not move, and neither does its
/// census.
#[test]
fn the_bag_is_compared_by_its_own_value() {
    let censuses = |sim: &mut Platformer2dSimHarness| {
        sim.world_mut()
            .insert_resource(ambition_platformer2d::rollback::RollbackRestoreAudit::enabled());
        for _ in 0..LIVE_STEPS {
            sim.step(AgentAction::default());
        }
        let audit = sim
            .world()
            .resource::<ambition_platformer2d::rollback::RollbackRestoreAudit>();
        assert!(
            audit.resimulations > 0,
            "the audit saw no resimulation ({}), so its census says nothing",
            audit.coverage()
        );
        let bag_diverged = audit
            .divergences
            .iter()
            .any(|divergence| divergence.type_name.ends_with("OwnedItems"));
        (audit.distinct_censuses_across_compared_frames_of::<OwnedItems>(), bag_diverged)
    };
    let (moving, moving_diverged) = censuses(&mut sim_composed_with(grant_each_tick));
    let (still, _) = censuses(&mut sim_composed_with(touch_the_bag_each_tick));
    assert!(
        moving > 1 && !moving_diverged,
        "a moving bag took {moving} census value(s) across the compared frames \
         (diverged: {moving_diverged}); the peer checksum does not see the bag"
    );
    assert_eq!(still, 1, "control: a bag that does not move keeps one census value");
}
