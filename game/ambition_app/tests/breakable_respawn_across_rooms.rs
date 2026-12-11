//! OW5: a broken breakable's respawn is a scheduled logical event on the
//! session clock (`GameplayElapsed`), kept when its room retires.
//!
//! `basement_breakables` authors "respawning breakable platform"
//! (`AfterSeconds:3.0`). Broken, then left: a player who comes back before its
//! three seconds are up finds it still broken, with the time that remains; one
//! who comes back later finds it whole. Before this, the countdown died with
//! the room and the platform was whole on any return. A replay of the room is
//! a fresh attempt: the platform is whole.

#![cfg(feature = "rl_sim")]

use ambition_app::{AgentAction, AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::breakables::BreakableFeature;
use ambition_platformer2d::world_returns::RespawnTimer;
use ambition_platformer2d::combat::components::{ FeatureName, };
use ambition_platformer2d::time::GameplayElapsed;

use crate::common::{base, fixed_60hz_room_sim, zone_to};

const ROOM: &str = "basement_breakables";
const HUB: &str = "central_hub_complex";
const PLATFORM: &str = "respawning breakable platform";
const RESPAWN_S: f32 = 3.0;

fn now(sim: &Platformer2dSimHarness) -> f32 {
    ambition_platformer2d::platformer::lifecycle::session_world_component::<GameplayElapsed>(sim.world(),
    )
        .expect("the session root carries the clock")
        .0
}

/// (broken, the time its respawn still needs) of the platform, or `None` when
/// its room is not built.
fn platform(sim: &mut Platformer2dSimHarness) -> Option<(bool, Option<f32>)> {
    let world = sim.world_mut();
    let mut q = world.query::<(&FeatureName, &BreakableFeature, Option<&RespawnTimer>)>();
    q.iter(world)
        .find(|(name, _, _)| name.0.as_str() == PLATFORM)
        .map(|(_, feature, timer)| (feature.broken(), timer.map(|timer| timer.0)))
}

/// Break the platform as its own break road does: zero health, and the
/// respawn timer its `AfterSeconds` asks for. Returns the clock at the break.
fn break_the_platform(sim: &mut Platformer2dSimHarness) -> f32 {
    break_the_platform_for(sim, RESPAWN_S)
}

/// [`break_the_platform`], with a respawn after `respawn_s` seconds.
fn break_the_platform_for(sim: &mut Platformer2dSimHarness, respawn_s: f32) -> f32 {
    let world = sim.world_mut();
    let mut q = world.query::<(bevy::prelude::Entity, &FeatureName, &mut BreakableFeature)>();
    let entity = q
        .iter_mut(world)
        .find(|(_, name, _)| name.0.as_str() == PLATFORM)
        .map(|(entity, _, mut feature)| {
            let mut state = feature.state().clone();
            let max = state.health.max;
            assert!(state.apply_damage(max).is_some_and(|hit| hit.broke()), "the platform breaks");
            *feature = BreakableFeature::new(state);
            entity
        })
        .expect("the room authors the respawning platform");
    world.entity_mut(entity).insert(RespawnTimer(respawn_s));
    now(sim)
}

/// Stand in the zone to `target` (holding interact, for a door) until the
/// room changes. Returns the room arrived in.
pub(crate) fn cross_to(sim: &mut Platformer2dSimHarness, target: &str) -> String {
    use ambition_platformer2d::engine_core::AabbExt as _;
    // It holds the body in the zone every tick, and its callers count session
    // seconds across a round trip: the crossing is their setup, and a door's
    // passage would both fight the hold and spend the seconds.
    crate::common::doors_cross_at_once(sim);
    let before = sim.observation().active_room.clone();
    let at = zone_to(sim, target).aabb.center();
    for _ in 0..240 {
        {
            let world = sim.world_mut();
            let mut q = world.query_filtered::<
                &mut ambition_platformer2d::engine_core::BodyKinematics,
                bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>,
            >();
            if let Ok(mut kin) = q.single_mut(world) {
                kin.pos = at;
                kin.vel = ambition_platformer2d::engine_core::Vec2::ZERO;
            }
        }
        let room = sim
            .step(AgentAction {
                interact: true,
                interact_held: true,
                ..base()
            })
            .active_room;
        if room != before {
            return room;
        }
    }
    panic!(
        "stood in the zone of '{before}' to '{target}' for 240 frames and the room never changed"
    );
}

fn settle(sim: &mut Platformer2dSimHarness, frames: usize) {
    for _ in 0..frames {
        sim.step(base());
    }
}

fn broken_room() -> (Platformer2dSimHarness, f32) {
    let mut sim = fixed_60hz_room_sim(ROOM);
    settle(&mut sim, 30);
    assert_eq!(
        platform(&mut sim),
        Some((false, None)),
        "precondition: the platform starts whole"
    );
    let broke_at = break_the_platform(&mut sim);
    settle(&mut sim, 2);
    (sim, broke_at)
}

/// Back before the three seconds are up: still broken, for what remains.
#[test]
fn a_platform_broken_before_leaving_is_still_broken_on_a_quick_return() {
    let (mut sim, broke_at) = broken_room();
    assert_eq!(cross_to(&mut sim, HUB), HUB);
    assert_eq!(cross_to(&mut sim, ROOM), ROOM);
    let away = now(&sim) - broke_at;
    assert!(
        away < RESPAWN_S,
        "precondition: the round trip took {away:.2} s of the session clock, inside the {RESPAWN_S} s respawn"
    );
    let (broken, remaining) = platform(&mut sim).expect("the platform's room is built again");
    let remaining = remaining.unwrap_or(0.0);
    assert!(
        broken && (remaining - (RESPAWN_S - away)).abs() <= 2.0 / 60.0,
        "after {away:.3} s away: (broken, remaining) = ({broken}, {remaining:.3}); the respawn must still need {:.3} s",
        RESPAWN_S - away
    );
}

/// Back after the three seconds: whole, and its record is gone.
#[test]
fn a_platform_whose_respawn_fell_due_while_away_is_whole_on_return() {
    let (mut sim, broke_at) = broken_room();
    assert_eq!(cross_to(&mut sim, HUB), HUB);
    settle(&mut sim, 240);
    assert_eq!(cross_to(&mut sim, ROOM), ROOM);
    assert!(
        now(&sim) - broke_at > RESPAWN_S,
        "precondition: the respawn fell due while away"
    );
    settle(&mut sim, 2);
    let schedule = ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::world_returns::WorldTimeSchedule,
    >(sim.world())
        .expect("the session root carries the schedule");
    let records = schedule.records().count();
    assert_eq!(
        (platform(&mut sim), records),
        (Some((false, None)), 0),
        "(the platform, the schedule's records) after the respawn fell due away from the room"
    );
}

/// A replay is a fresh attempt at the room: the platform is whole.
#[test]
fn a_replay_rebuilds_a_broken_platform_whole() {
    let (mut sim, _) = broken_room();
    sim.world_mut().write_message(
        ambition_platformer2d::session::reset::RoomReplayRequested::manual());
    settle(&mut sim, 30);
    assert_eq!(
        platform(&mut sim),
        Some((false, None)),
        "the platform after a replay of its room"
    );
}

/// (broken, the schedule's records) after Alice banks a checkpoint, the
/// platform is broken, and Alice dies. With `bob_holds_it`, Bob holds the
/// platform's room and Alice is in the hub; else Alice is alone in it.
fn platform_after_alices_death(bob_holds_it: bool) -> (bool, usize) {
    // Longer than the death's interlude, so only the death can make it whole.
    const LONG_S: f32 = 30.0;
    let mut sim = if bob_holds_it {
        crate::two_players_two_live_rooms::alice_leaves_bob_in(
            ROOM,
            HUB,
            Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
            cross_to,
        )
        .0
    } else {
        let mut sim = fixed_60hz_room_sim(ROOM);
        settle(&mut sim, 30);
        sim
    };
    crate::death_restores_the_checkpoint::commit_a_checkpoint(&mut sim);
    break_the_platform_for(&mut sim, LONG_S);
    settle(&mut sim, 2);
    let records = |sim: &Platformer2dSimHarness| {
        ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::world_returns::WorldTimeSchedule,
        >(sim.world())
        .expect("the session root carries the schedule")
            .records()
            .count()
    };
    assert_eq!(
        (platform(&mut sim).map(|(broken, _)| broken), records(&sim)),
        (Some(true), 1),
        "precondition: the platform is broken and its respawn is scheduled"
    );
    crate::death_restores_the_checkpoint::die(&mut sim);
    let broken = platform(&mut sim).is_some_and(|(broken, _)| broken);
    (broken, records(&sim))
}

/// Q151: a death is local to its participant and room. A platform Bob broke
/// in his live room after the checkpoint stays broken when Alice dies in hers,
/// and its respawn record stays, so a rebuild of his room after he leaves
/// still builds it broken for the time that remains. The control is Alice
/// alone in the room: her restore rebuilds it, so the platform is whole and
/// the record is gone.
///
/// ⚠ THE LIVE TIMER SERVES THIS, NOT THE RESTORE. Measured 2026-10-03 with a
/// probe: `forget_scheduled_returns_on_restore` does forget Bob's record, and
/// on the next tick `mirror_breakable_respawns` records it again from his
/// platform's running timer, with the same due time. While a room is live its
/// timers are the authority and the schedule mirrors them. A room Bob has
/// already left keeps his record by its owners
/// (`a_death_keeps_the_respawn_of_a_platform_another_player_broke_in_a_room_he_left`).
#[test]
fn a_death_keeps_the_respawn_of_a_platform_in_another_players_room() {
    assert_eq!(
        platform_after_alices_death(false),
        (false, 0),
        "control: a death in the platform's own room rebuilds it whole and forgets its respawn"
    );
    assert_eq!(
        platform_after_alices_death(true),
        (true, 1),
        "Alice's death in the hub took back the respawn of the platform Bob broke in his live room"
    );
}

/// (the platform's respawn record, live rooms) after Alice dies in the hub,
/// when the platform was broken after the checkpoint in a room that has since
/// retired. With `bobs`, Bob broke it in his room and then walked to the hub;
/// else Alice broke it alone and walked to the hub.
fn a_dormant_record_after_alices_death(bobs: bool) -> (Option<f32>, usize) {
    use crate::two_players_two_live_rooms::{bob_goes_from, live_rooms};
    const LONG_S: f32 = 30.0;
    // The schedule is keyed by the room and the platform's authored id; the
    // room has one record, the platform's.
    let schedule_due = |sim: &Platformer2dSimHarness| {
        ambition_platformer2d::platformer::lifecycle::session_world_component::<ambition_platformer2d::world_returns::WorldTimeSchedule,
        >(sim.world())
        .expect("the session root carries the schedule")
            .records()
            .find(|((room, _), _)| room == ROOM)
            .map(|(_, due)| due)
    };
    let mut sim = if bobs {
        let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
            ROOM,
            HUB,
            Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
            cross_to,
        );
        crate::death_restores_the_checkpoint::commit_a_checkpoint(&mut sim);
        break_the_platform_for(&mut sim, LONG_S);
        settle(&mut sim, 2);
        let hub = live_rooms(&mut sim)
            .into_iter()
            .find(|(_, id)| id == HUB)
            .map(|(room, _)| room)
            .expect("precondition: Alice holds the hub");
        bob_goes_from(&mut sim, ROOM, HUB, hub);
        sim
    } else {
        let mut sim = fixed_60hz_room_sim(ROOM);
        settle(&mut sim, 30);
        crate::death_restores_the_checkpoint::commit_a_checkpoint(&mut sim);
        break_the_platform_for(&mut sim, LONG_S);
        settle(&mut sim, 2);
        assert_eq!(cross_to(&mut sim, HUB), HUB);
        settle(&mut sim, 30);
        sim
    };
    let before = schedule_due(&sim);
    assert!(
        before.is_some() && !live_rooms(&mut sim).iter().any(|(_, id)| id == ROOM),
        "precondition: the platform's room retired and its respawn is recorded ({before:?})"
    );
    crate::death_restores_the_checkpoint::die(&mut sim);
    let after = schedule_due(&sim);
    assert!(after.is_none() || after == before, "the record kept a different due time: {before:?} -> {after:?}");
    (after, live_rooms(&mut sim).len())
}

/// Q151 for a room that is no longer live: the respawn of a platform Bob broke
/// after the checkpoint is his consequence, so it stays when Alice dies
/// elsewhere after his room retired, with its due time. The control is the
/// same break by Alice alone: her death takes it back. A record owns the
/// participants who were in its room when it was made, and a restore takes
/// out only the dying one; before, the restore forgot every record of a room
/// that was not live.
#[test]
fn a_death_keeps_the_respawn_of_a_platform_another_player_broke_in_a_room_he_left() {
    assert_eq!(
        a_dormant_record_after_alices_death(false).0,
        None,
        "control: Alice's death takes back the respawn of the platform she broke"
    );
    assert!(
        a_dormant_record_after_alices_death(true).0.is_some(),
        "Alice's death in the hub took back the respawn of the platform Bob broke in a room he left"
    );
}

/// What [`a_paced_platform_left_by_bob`] read: the schedule's due time after
/// the room retired, the clock plus live remainder after the pace was
/// released, the first record's due time (break + respawn), and the
/// platform's (broken, remaining) once Alice rebuilt the room, against the
/// due time less the clock then.
struct PacedReturn {
    due: f32,
    live_due: f32,
    first_due: f32,
    rebuilt: (bool, f32),
    rebuilt_expected: f32,
}

/// OW5 acceptance with a room hold. Bob breaks the platform in his live
/// room while Alice holds the hub, so the session clock runs on. With
/// `paced`, Bob's room is held for a second, as a connect's impact hold
/// holds it (a set clock scale would ease back: only Player 1's bullet time
/// slows a room, and Alice is in the hub). Bob walks to the hub, which
/// retires his room, and Alice crosses back, which rebuilds it.
fn a_paced_platform_left_by_bob(paced: bool) -> PacedReturn {
    a_paced_platform_left_by_bob_in(paced, false).0
}

/// [`a_paced_platform_left_by_bob`], under a GGRS sync test when
/// `rolled_back`: every frame is rolled back and resimulated, across the
/// commit that retires the room and the one that rebuilds it. The break, the
/// hold and Bob's move to the door are setup, so each is rebased into the
/// rollback baseline. Returns the rollback's health and load count too.
fn a_paced_platform_left_by_bob_in(paced: bool, rolled_back: bool) -> (PacedReturn, Result<(), String>, u64) {
    use crate::two_players_two_live_rooms::{bob_goes_from, live_rooms};
    use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, RoomPace};
    const LONG_S: f32 = 6.0;
    let mut options = crate::common::fixed_60hz_room_options(ROOM);
    if rolled_back {
        options = options.with_sync_test_rollback_settings(4, 10).with_rollback_players(2);
    }
    // `cross_to` writes Alice's body every frame, which a sync test would
    // resimulate away; the door walk rebases its one placement.
    let cross: fn(&mut Platformer2dSimHarness, &str) -> String =
        if rolled_back { crate::common::walk_through_the_door_to } else { cross_to };
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_with(
        Platformer2dSimHarness::new_with_options(options).expect("the room boots"),
        ROOM,
        HUB,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        cross,
    );
    let rooms = live_rooms(&mut sim);
    let room_of = |id: &str| rooms.iter().find(|(_, at)| at == id).map(|(room, _)| *room)
        .unwrap_or_else(|| panic!("precondition: {id} is live"));
    let (bobs, hub) = (room_of(ROOM), room_of(HUB));
    let broke_at = break_the_platform_for(&mut sim, LONG_S);
    sim.rebase_rollback_history().expect("the rollback history rebases");
    settle(&mut sim, 2);
    let set_pace = |sim: &mut Platformer2dSimHarness, pace: RoomPace| {
        let world = sim.world_mut();
        let root = world.query::<(bevy::prelude::Entity, &LiveRoomInstance)>().iter(world)
            .find(|(_, room)| **room == bobs).map(|(root, _)| root).expect("Bob's room has a root");
        world.entity_mut(root).insert(pace);
    };
    if paced {
        let now = sim.world().resource::<ambition_platformer2d::time::SimTick>().0;
        set_pace(&mut sim, RoomPace { held_until: now + 60, clock_scale: 1.0 });
        sim.rebase_rollback_history().expect("the rollback history rebases");
        settle(&mut sim, 90);
    }
    let (broken, remaining) = platform(&mut sim).expect("Bob's room is live");
    assert!(broken, "precondition: the platform is still broken in Bob's room");
    // From here both clocks run at one pace until the room retires, so their
    // sum is what the retirement must keep.
    let live_due = now(&sim) + remaining.expect("a broken platform keeps its timer");
    bob_goes_from(&mut sim, ROOM, HUB, hub);
    assert!(!live_rooms(&mut sim).iter().any(|(_, id)| id == ROOM), "precondition: Bob's room retired");
    let due = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world_returns::WorldTimeSchedule,
    >(sim.world())
    .expect("the session root carries the schedule")
    .records()
    .find(|((room, _), _)| room == ROOM)
    .map(|(_, due)| due)
    .expect("the retired room keeps the platform's return");
    assert_eq!(cross(&mut sim, ROOM), ROOM);
    let (broken, remaining) = platform(&mut sim).expect("Alice rebuilt the room");
    let run = PacedReturn {
        due,
        live_due,
        first_due: broke_at + LONG_S,
        rebuilt: (broken, remaining.unwrap_or(0.0)),
        rebuilt_expected: due - now(&sim),
    };
    let loads = sim.rollback_execution_stats().map_or(0, |stats| stats.lifetime_load_runs);
    (run, sim.rollback_health(), loads)
}

/// OW5: a room's hold does not shorten the return of a platform
/// broken there when the room retires. The live timer ran at the room's
/// pace while the session clock ran on, so at retirement the schedule must
/// take the live remainder, not the first record's due time, and the rebuilt
/// room must find the platform broken for that remainder. The control runs
/// at the shared pace, where the two agree.
#[test]
fn a_held_room_keeps_its_platforms_return_across_retirement() {
    const FRAME: f32 = 2.0 / 60.0;
    for paced in [false, true] {
        let run = a_paced_platform_left_by_bob(paced);
        let drift = run.live_due - run.first_due;
        if paced {
            assert!(drift > 0.9, "premise: the paced room's timer fell behind the session clock (drift {drift:.3} s)");
        } else {
            assert!(drift.abs() <= FRAME, "control: at the shared pace the live timer and the first record agree (drift {drift:.3} s)");
        }
        assert!(
            (run.due - run.live_due).abs() <= FRAME,
            "paced {paced}: the retired room's return is due at {:.3}, the live remainder said {:.3} (first record {:.3})",
            run.due, run.live_due, run.first_due,
        );
        let (broken, remaining) = run.rebuilt;
        assert!(
            broken && (remaining - run.rebuilt_expected).abs() <= FRAME,
            "paced {paced}: rebuilt (broken, remaining) = ({broken}, {remaining:.3}); the return still needs {:.3} s",
            run.rebuilt_expected,
        );
    }
}

/// OW5, the rewind across the replacement: the held room's retirement and
/// rebuild under a GGRS sync test, which rolls back and resimulates every
/// frame across the commit that moves the live remainder into the schedule
/// and the one that rebuilds the room. The resimulation reaches the same
/// world and the same return. The control that a rollback ran is the load
/// count.
#[test]
fn a_held_rooms_return_resimulates_across_its_retirement() {
    let (run, health, loads) = a_paced_platform_left_by_bob_in(true, true);
    assert!(loads > 0, "control: the sync test never rolled back, so it checked nothing");
    assert_eq!(health, Ok(()), "the held room's retirement and rebuild did not resimulate to one world");
    let (broken, remaining) = run.rebuilt;
    assert!(
        run.live_due - run.first_due > 0.9
            && (run.due - run.live_due).abs() <= 2.0 / 60.0
            && broken
            && (remaining - run.rebuilt_expected).abs() <= 2.0 / 60.0,
        "under rollback: due {:.3}, live remainder said {:.3}, first record {:.3}; rebuilt ({broken}, {remaining:.3}) against {:.3}",
        run.due, run.live_due, run.first_due, run.rebuilt_expected,
    );
}
