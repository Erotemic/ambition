//! NA-3 in production: a guest that predicts its own body
//! (`ambition_hosted_world::PredictsOwnBody`).
//!
//! Both Apps build `switch_lab` with Bob beside Alice. Bob is driven only on
//! the guest; the host (which rewinds guest rooms, as the visible app's host
//! does) drives Alice. Every message between them, both ways, arrives
//! [`LATENCY`] frames after it was sent. The predicting guest must move Bob on
//! the frame his input changes, agree with the host's rows for every tick it
//! is told of once its run-ahead has settled while nothing else touches Bob,
//! and, with Alice striking him, be corrected by replays and end where the
//! host ends. The control is the sleeping guest, which shows Bob only where
//! the host's rows put him: a round trip late.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use std::collections::VecDeque;

use ambition_app::Platformer2dSimHarness;
use ambition_hosted_world::bevy_replicon::prelude::*;
use ambition_hosted_world::bevy_replicon::test_app::{ServerTestAppExt as _, TestClientEntity};
use ambition_hosted_world::{GuestPredictionStats, HostedRole, HostedWorldPlugin, LocalSeat, PredictsOwnBody};
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core::ControlFrame;
use bevy::prelude::{PluginGroup as _, PostUpdate};

use crate::hosted_world::simulate_nothing_but_room_changes;
use crate::common::fixed_60hz_room_options;
use crate::hosted_world::{alice_fights, bobs, LATENCY};
use crate::two_players_two_live_rooms::{alice_leaves_bob_with, bob_beside_alice, HUB, ROOM};

/// Frames Bob is driven, and frames after for the link to drain.
const DRIVEN: i32 = 180;
const FRAMES: i32 = 240;

const BOB: PlayerSlot = PlayerSlot(1);
/// The frame Bob's input first turns (`bobs`).
const FIRST_TURN: i32 = 13;

/// With `fixed_tick`, the App hosts its simulation in `FixedUpdate`, as the
/// visible app's fixed 60 Hz host does, so an update can run no tick. With
/// `two_rooms`, Alice then goes through the door to the hub and Bob's room
/// is one of two live rooms.
fn booted(role: HostedRole, module: Option<&std::path::Path>, fixed_tick: bool, two_rooms: bool) -> Platformer2dSimHarness {
    let mut options = fixed_60hz_room_options(ROOM).with_fixed_tick(fixed_tick);
    if let Some(module) = module {
        options = options.with_extension_module_files(vec![module.to_path_buf()]);
    }
    let mut sim = Platformer2dSimHarness::build(options, |app, options| {
        ambition_app::rl_sim::ambition_sim_composition(app, options)?;
        app.add_plugins((RepliconPlugins.set(ServerPlugin::new(PostUpdate)), HostedWorldPlugin { role }));
        app.finish();
        app.cleanup();
        Ok(())
    })
    .expect("the room boots");
    if two_rooms {
        return alice_leaves_bob_with(sim, ROOM, HUB, Some(BOB), crate::common::walk_through_the_door_to).0;
    }
    bob_beside_alice(&mut sim, ROOM, Some(BOB));
    sim
}

/// Bob's row on `sim`: place, velocity, facing.
fn bob(sim: &mut Platformer2dSimHarness) -> [f32; 5] {
    let world = sim.world_mut();
    world
        .query::<(&ambition_platformer2d::engine_core::BodyKinematics, &ambition_platformer2d::characters::control::DrivingParticipant)>()
        .iter(world)
        .find(|(_, driver)| driver.0 == BOB)
        .map(|(body, _)| [body.pos.x, body.pos.y, body.vel.x, body.vel.y, body.facing])
        .expect("Bob stands")
}

struct Run {
    /// After the run has settled (its second half of driving), and at the end.
    settled: GuestPredictionStats,
    stats: GuestPredictionStats,
    /// At the end of `HostEvents::observed_at`.
    observed: GuestPredictionStats,
    /// The frames from each turn of Bob's input to his turn on the guest.
    turn_delays: Vec<i32>,
    /// Bob on the host and on the guest after the link drained.
    on_host: [f32; 5],
    on_guest: [f32; 5],
    host: Platformer2dSimHarness,
    guest: Platformer2dSimHarness,
}

fn run(alice: fn(i32) -> ControlFrame, predicts: bool) -> Run {
    run_with(alice, bobs, predicts, None, HostEvents::default())
}

/// What happens on the host that the guest cannot predict.
#[derive(Clone, Copy, Default)]
struct HostEvents {
    /// The host delivers a hit on Bob before this frame's update
    /// ([`strike_bob`]).
    struck_at: Option<i32>,
    /// Every message the guest sends in frames `from..until` is held on the
    /// link and arrives together, for the host's update of frame `until`.
    /// The host's simulation is then in `FixedUpdate`, and that update runs
    /// no fixed step: the host rewinds for the late inputs and publishes
    /// again at the tick it last published.
    late_inputs: Option<(i32, i32)>,
    /// From this frame on, the guest's messages take this many frames more
    /// to reach the host: its inputs arrive later than its lead allows, and
    /// the host's reports raise the lead.
    slower_up_from: Option<(i32, i32)>,
    /// Both Apps lay this platform with Bob on it ([`lay_a_platform_under_bob`]),
    /// and the host runs this many ticks before the guest connects: its
    /// platform is further along than the guest's own.
    platform: Option<(fn() -> ambition_platformer2d::world::platforms::MovingPlatformState, u32)>,
    /// The host holds two live rooms: Alice goes to the hub before the
    /// guest connects. The guest holds Bob's room alone.
    two_rooms: bool,
    /// Before this frame's host update, the host gives Bob's room a pace
    /// ([`pace_bobs_room`]): a hold of this many ticks and this clock scale.
    paced: Option<(i32, u64, f32)>,
    /// In guest frames `from..until`, no room of the guest may replay alone
    /// (a room replay refusal, as a match registers).
    refused: Option<(i32, i32)>,
    /// Every message the host sends in frames `from..until` is held on the
    /// link and arrives together, for the guest's frame `until`.
    stalled_down: Option<(i32, i32)>,
    /// From this frame on, the host's messages take this many frames more
    /// to reach the guest.
    slower_down_from: Option<(i32, i32)>,
    /// The frame whose end the run's `observed` stats are taken at.
    observed_at: Option<i32>,
    /// Run on the host after it boots, before the guest connects.
    host_setup: Option<fn(&mut Platformer2dSimHarness)>,
    /// Run on both Apps after they boot.
    both_setup: Option<fn(&mut Platformer2dSimHarness)>,
    /// Before this frame's host update, run this on the host.
    host_event: Option<(i32, fn(&mut Platformer2dSimHarness))>,
    /// At the end of this frame, check the host and the guest.
    checked_at: Option<(i32, fn(&mut Platformer2dSimHarness, &mut Platformer2dSimHarness))>,
    /// A second check, at the end of a later frame.
    checked_again_at: Option<(i32, fn(&mut Platformer2dSimHarness, &mut Platformer2dSimHarness))>,
    /// At the end of each frame, run this on the host and the guest.
    watched: Option<fn(i32, &mut Platformer2dSimHarness, &mut Platformer2dSimHarness)>,
}

/// While present, the guest's rooms may not replay alone.
#[derive(bevy::prelude::Resource)]
struct RefusedReplays;

/// With `module`, both Apps load it and Bob carries its status.
fn run_with(
    alice: fn(i32) -> ControlFrame,
    bob_input: fn(i32) -> ControlFrame,
    predicts: bool,
    module: Option<(&std::path::Path, &str)>,
    events: HostEvents,
) -> Run {
    let mut host = booted(HostedRole::Host, module.map(|(path, _)| path), events.late_inputs.is_some(), events.two_rooms);
    let mut guest = booted(HostedRole::Guest, module.map(|(path, _)| path), false, false);
    if let Some((_, status)) = module {
        for sim in [&mut host, &mut guest] {
            let body = bob_entity(sim);
            sim.world_mut()
                .entity_mut(body)
                .insert(ambition_platformer2d::combat::extension::status::BodyStatuses(vec![status.into()]));
        }
    }
    if let Some(setup) = events.both_setup {
        setup(&mut host);
        setup(&mut guest);
    }
    if events.paced.is_some() {
        no_ease_back(&mut host);
        no_ease_back(&mut guest);
    }
    if let Some((platform, head_start)) = events.platform {
        for sim in [&mut host, &mut guest] {
            lay_a_platform_under_bob(sim, platform());
        }
        for _ in 0..head_start {
            host.app_mut().update();
        }
        assert_ne!(platform_pos(&mut host), platform_pos(&mut guest), "premise: the host's platform is no further along than the guest's");
    }
    if let Some(setup) = events.host_setup {
        setup(&mut host);
    }
    host.world_mut().insert_resource(ambition_hosted_world::RewindsGuestRooms);
    if predicts {
        guest.world_mut().insert_resource(PredictsOwnBody);
    } else {
        simulate_nothing_but_room_changes(&mut guest);
    }
    guest.world_mut().insert_resource(LocalSeat(BOB));
    if events.refused.is_some() {
        ambition_platformer2d::platformer::lifecycle::register_room_replay_refusal(guest.app_mut(), "the test's refusal", |world| {
            world.contains_resource::<RefusedReplays>()
        });
    }
    let mut observed = GuestPredictionStats::default();
    host.app_mut().connect_client(guest.app_mut());
    let client = **guest.world().resource::<TestClientEntity>();
    host.world_mut().entity_mut(client).insert(ambition_hosted_world::GuestSeat(BOB));
    // Messages on their way, each with the frame it arrives on.
    let mut up = VecDeque::new();
    let mut down = VecDeque::new();
    let mut settled = GuestPredictionStats::default();

    let (mut turn_delays, mut turned_at, mut facing) = (Vec::new(), None, None::<bool>);
    for frame in 1..=FRAMES {
        let input = if frame <= DRIVEN { bob_input(frame) } else { ControlFrame::default() };
        // From the second turn on: the first comes while the host's first
        // rows are still on their way to the guest.
        if frame > FIRST_TURN && frame <= DRIVEN && (input.axis_x > 0.0) != (bob_input(frame - 1).axis_x > 0.0) {
            turned_at = Some(frame);
        }
        guest.drive_seat(BOB.0, input);
        match events.refused {
            Some((from, _)) if from == frame => guest.world_mut().insert_resource(RefusedReplays),
            Some((_, until)) if until == frame => {
                guest.world_mut().remove_resource::<RefusedReplays>();
            }
            _ => {}
        }
        guest.app_mut().update();
        host.drive_seat(0, alice(frame));
        if events.struck_at == Some(frame) {
            strike_bob(&mut host);
        }
        if let Some((_, event)) = events.host_event.filter(|(at, _)| *at == frame) {
            event(&mut host);
        }
        if let Some((_, hold, scale)) = events.paced.filter(|(at, ..)| *at == frame) {
            pace_bobs_room(&mut host, hold, scale);
        }
        let no_step = events.late_inputs.is_some_and(|(_, until)| until == frame);
        let tick_before = host.world().resource::<ambition_platformer2d::time::SimTick>().0;
        let step = no_step.then(|| {
            let world = host.world_mut();
            let kept = world.remove_resource::<bevy::time::TimeUpdateStrategy>().expect("the harness steps time by hand");
            world.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::ZERO));
            kept
        });
        host.app_mut().update();
        if let Some(kept) = step {
            host.world_mut().insert_resource(kept);
            let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0;
            assert_eq!(tick, tick_before, "premise: the host's update with no time ran a tick");
        }
        // The link: what each App sent this frame leaves now and arrives
        // `LATENCY` frames on.
        let slower = events.slower_up_from.filter(|(from, _)| frame >= *from).map_or(0, |(_, extra)| extra);
        let due = match events.late_inputs {
            Some((from, until)) if (from..until).contains(&frame) => until - 1,
            _ => frame + LATENCY + slower,
        };
        for (channel, message) in guest.world_mut().resource_mut::<ClientMessages>().drain_sent() {
            up.push_back((due, channel, message));
        }
        host.world_mut().resource_mut::<ServerMessages>().retain_sent(|(to, channel, message)| {
            if *to == client {
                let slower = events.slower_down_from.filter(|(from, _)| frame >= *from).map_or(0, |(_, extra)| extra);
                let due = match events.stalled_down {
                    Some((from, until)) if (from..until).contains(&frame) => until,
                    _ => frame + LATENCY + slower,
                };
                down.push_back((due, *channel, message.clone()));
                false
            } else {
                true
            }
        });
        while up.front().is_some_and(|(due, ..)| *due <= frame) {
            let (_, channel, message) = up.pop_front().expect("checked");
            host.world_mut().resource_mut::<ServerMessages>().insert_received(client, channel, message);
        }
        while down.front().is_some_and(|(due, ..)| *due <= frame) {
            let (_, channel, message) = down.pop_front().expect("checked");
            guest.world_mut().resource_mut::<ClientMessages>().insert_received(channel, message);
        }
        let right = bob(&mut guest)[2] > 0.0;
        if facing.is_some_and(|was| was != right) {
            if let Some(at) = turned_at.take() {
                turn_delays.push(frame - at);
            }
        }
        facing = Some(right);

        for (at, check) in [events.checked_at, events.checked_again_at].into_iter().flatten() {
            if at == frame {
                check(&mut host, &mut guest);
            }
        }
        if let Some(watch) = events.watched {
            watch(frame, &mut host, &mut guest);
        }
        if events.observed_at == Some(frame) {
            observed = guest.world().get_resource::<GuestPredictionStats>().copied().unwrap_or_default();
        }
        if frame == DRIVEN / 2 {
            settled = guest.world().get_resource::<GuestPredictionStats>().copied().unwrap_or_default();
        }
    }
    let stats = guest.world().get_resource::<GuestPredictionStats>().copied().unwrap_or_default();
    let since = |later: u32, earlier: u32| later - earlier;
    let settled = GuestPredictionStats {
        compared: since(stats.compared, settled.compared),
        corrected: since(stats.corrected, settled.corrected),
        replayed: since(stats.replayed, settled.replayed),
        not_corrected: since(stats.not_corrected, settled.not_corrected),
        correction_sum: stats.correction_sum - settled.correction_sum,
        largest_correction: stats.largest_correction,
        corrected_in_place: since(stats.corrected_in_place, settled.corrected_in_place),
        republished: since(stats.republished, settled.republished),
        caught_up: since(stats.caught_up, settled.caught_up),
        last_difference: stats.last_difference,
        jumps: since(stats.jumps, settled.jumps),
        admitted: since(stats.admitted, settled.admitted),
        unsupported: since(stats.unsupported, settled.unsupported),
        construction_differs: since(stats.construction_differs, settled.construction_differs),
        suspended: since(stats.suspended, settled.suspended),
        resumed: since(stats.resumed, settled.resumed),
        waited: since(stats.waited, settled.waited),
        superseded: since(stats.superseded, settled.superseded),
        reanchored: since(stats.reanchored, settled.reanchored),
    };
    let (on_host, on_guest) = (bob(&mut host), bob(&mut guest));
    Run { settled, stats, observed, turn_delays, on_host, on_guest, host, guest }
}

/// The root of the live room Bob is in.
fn bobs_root(sim: &mut Platformer2dSimHarness) -> bevy::prelude::Entity {
    use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    let body = bob_entity(sim);
    let world = sim.world_mut();
    let room = world.get::<InRoomInstance>(body).expect("Bob is in a live room").0;
    world
        .query_filtered::<(bevy::prelude::Entity, &LiveRoomInstance), bevy::prelude::With<RoomInstanceRoot>>()
        .iter(world)
        .find(|(_, at)| **at == room)
        .map(|(root, _)| root)
        .expect("Bob's room has a root")
}

/// Give Bob's room on `sim` a pace: a hold of `hold` ticks from now and the
/// clock scale `scale`, which nothing eases back (the run's ramp is 0 on
/// both Apps: [`no_ease_back`]). It stands for a connect's hold and for the
/// host's first player slowing a room.
fn pace_bobs_room(sim: &mut Platformer2dSimHarness, hold: u64, scale: f32) {
    let root = bobs_root(sim);
    let now = sim.world().resource::<ambition_platformer2d::time::SimTick>().0;
    sim.world_mut().entity_mut(root).insert(ambition_platformer2d::platformer::lifecycle::RoomPace {
        held_until: now + hold,
        clock_scale: scale,
    });
}

/// A slowed room stays slowed: its clock eases back at 0. Both Apps run one
/// feel, as a host and a guest of one content do, so a guest eases the pace
/// it admits as the host eases it.
fn no_ease_back(sim: &mut Platformer2dSimHarness) {
    sim.world_mut().resource_mut::<ambition_platformer2d::combat::feel::FeelTuning>().time_ramp_up_rate = 0.0;
}

/// The number of live rooms on `sim`.
fn live_rooms(sim: &mut Platformer2dSimHarness) -> usize {
    crate::two_players_two_live_rooms::live_rooms(sim).len()
}

fn bob_entity(sim: &mut Platformer2dSimHarness) -> bevy::prelude::Entity {
    let world = sim.world_mut();
    world
        .query::<(bevy::prelude::Entity, &ambition_platformer2d::characters::control::DrivingParticipant)>()
        .iter(world)
        .find(|(_, driver)| driver.0 == BOB)
        .map(|(body, _)| body)
        .expect("Bob stands")
}

/// The test platform's id, where it starts and its size.
const PLATFORM_ID: &str = "hp4_platform";
const PLATFORM_AT: (f32, f32) = (580.0, 260.0);
const PLATFORM_SIZE: (f32, f32) = (96.0, 16.0);

/// A platform that sweeps 120 left of where it starts and back, at 60.
fn a_sweep() -> ambition_platformer2d::world::platforms::MovingPlatformState {
    use ambition_platformer2d::engine_core::Vec2;
    let ((x, y), (w, h)) = (PLATFORM_AT, PLATFORM_SIZE);
    ambition_platformer2d::world::platforms::MovingPlatformState::from_sweep(PLATFORM_ID, "Sweep", Vec2::new(x, y), Vec2::new(w, h), -120.0, 60.0)
}

/// A lift that rises 150 at 60 once a body rides it, and parks there.
fn a_lift() -> ambition_platformer2d::world::platforms::MovingPlatformState {
    use ambition_platformer2d::engine_core::Vec2;
    let ((x, y), (w, h)) = (PLATFORM_AT, PLATFORM_SIZE);
    ambition_platformer2d::world::platforms::MovingPlatformState::lift(PLATFORM_ID, "Lift", Vec2::new(x, y), Vec2::new(w, h), -150.0, 60.0)
}

/// Lay `platform` in Bob's room, put Bob above it and let him land on it.
fn lay_a_platform_under_bob(sim: &mut Platformer2dSimHarness, platform: ambition_platformer2d::world::platforms::MovingPlatformState) {
    use ambition_platformer2d::engine_core::Vec2;
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    {
        let world = sim.world_mut();
        let mut rooms = world.query::<&mut MovingPlatformSet>();
        for mut set in rooms.iter_mut(world) {
            set.0.push(platform.clone());
        }
    }
    let (x, y) = PLATFORM_AT;
    crate::two_players_two_live_rooms::put_bob_at(sim, Vec2::new(x + 10.0, y - 40.0));
    for _ in 0..30 {
        sim.app_mut().update();
    }
}

/// The test platform as `sim` has it.
fn platform_of(sim: &mut Platformer2dSimHarness) -> ambition_platformer2d::world::platforms::MovingPlatformState {
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    let world = sim.world_mut();
    let mut rooms = world.query::<&MovingPlatformSet>();
    rooms
        .iter(world)
        .find_map(|set| set.0.iter().find(|platform| platform.id == PLATFORM_ID).cloned())
        .expect("the room keeps the platform")
}

fn platform_pos(sim: &mut Platformer2dSimHarness) -> (f32, f32) {
    let pos = platform_of(sim).pos;
    (pos.x, pos.y)
}

/// What the hit deals.
const STRIKE_DAMAGE: i32 = 1;

/// Deliver, on `host`, a hit on Bob that launches nothing: damage and no
/// knockback, from Alice, written as a strike writes one. Bob is an actor
/// body driven by a seat, so the actor hit road resolves it in this frame's
/// simulation: an accepted hit of the host's history only.
fn strike_bob(host: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    let body = bob_entity(host);
    let alice = {
        let world = host.world_mut();
        world
            .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .iter(world)
            .next()
    };
    let volume = host.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(body).expect("Bob stands").aabb();
    host.world_mut().write_message(HitEvent {
        status: None,
        origin: None,
        properties: Default::default(),
        contact: None,
        pieces: Vec::new(),
        strike_sfx: None,
        volume: volume.into(),
        damage: STRIKE_DAMAGE,
        source: HitSource::Contact,
        attacker: alice,
        room: None,
        target: HitTarget::Body(body),
        mode: HitMode::Knockback,
        knockback: None,
        ignored_targets: Vec::new(),
        attacker_move_instance: None,
    });
}

fn report(name: &str, run: &Run) {
    let s = &run.settled;
    println!(
        "[predict] {name}: Bob turns on the guest {:?} frames after his input; over the run {:?}; after settling: {} compared, {} corrected (mean {:.3}), {} ticks replayed, {} not corrected, {} jumps; end host {:?} guest {:?}",
        run.turn_delays,
        run.stats,
        s.compared,
        s.corrected,
        s.correction_sum / s.corrected.max(1) as f32,
        s.replayed,
        s.not_corrected,
        s.jumps,
        run.on_host,
        run.on_guest,
    );
}

fn agree(a: &[f32; 5], b: &[f32; 5]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 1e-4)
}

/// With nothing touching Bob but his own input, the predicting guest moves
/// him on the frame the input turns, and once its run-ahead has settled every
/// row the host sends of him is where the guest predicted him for that tick.
/// The control (the sleeping guest) turns him a round trip late.
#[test]
fn a_guest_predicts_its_own_body_with_no_correction_while_nothing_touches_it() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let predicted = run(still, true);
    let asleep = run(still, false);
    report("Alice still, predicting", &predicted);
    report("Alice still, asleep", &asleep);
    assert!(!predicted.turn_delays.is_empty() && !asleep.turn_delays.is_empty(), "premise: Bob turns");
    assert!(predicted.turn_delays.iter().all(|delay| *delay <= 1), "the predicting guest turned Bob late: {:?}", predicted.turn_delays);
    assert!(
        asleep.turn_delays.iter().all(|delay| *delay >= 2 * LATENCY),
        "the control: the sleeping guest turned Bob sooner than a round trip, so the link is not late: {:?}",
        asleep.turn_delays
    );
    assert!(predicted.settled.compared > 30, "the guest compared too few rows: {:?}", predicted.settled);
    assert_eq!(predicted.settled.corrected + predicted.settled.not_corrected, 0, "a prediction differed with nothing touching Bob: {:?}", predicted.settled);
    assert!(agree(&predicted.on_host, &predicted.on_guest), "the guest ended elsewhere than the host");
}

/// With Alice striking Bob on the host (which the guest cannot predict: it
/// does not have her input), the host's rows differ from the guest's
/// prediction, each is corrected by a replay, and once the link has drained
/// the guest's Bob is where the host's is.
#[test]
fn a_guest_corrects_its_own_body_by_replaying_when_another_body_strikes_it() {
    let predicted = run(alice_fights, true);
    report("Alice fights, predicting", &predicted);
    assert!(predicted.settled.corrected > 0, "premise: Alice's strikes never moved Bob off his prediction: {:?}", predicted.settled);
    assert_eq!(predicted.settled.not_corrected, 0, "a difference could not replay: {:?}", predicted.settled);
    assert!(predicted.settled.replayed >= predicted.settled.corrected, "a correction replayed nothing: {:?}", predicted.settled);
    assert!(agree(&predicted.on_host, &predicted.on_guest), "the guest ended elsewhere than the host: {:?} against {:?}", predicted.on_guest, predicted.on_host);
}


/// HP1: a predicting guest runs the script that asks for a world write, but
/// the host, executing the same input, settles it. Bob's script counts his
/// crossing of a line and makes two compare-and-sets against one revision
/// (`ISLAND_SOURCE`). The host decides each and tells its writer; the guest
/// applies nothing and queues no change, and its writer is admitted, then
/// hears the host's decision on each, sent over the link.
#[test]
fn a_predicting_guest_settles_no_world_write_its_script_asks_for() {
    use ambition_platformer2d::extension::sdk::{FieldRef, SchemaKey, Value};
    use ambition_platformer2d::runtime::world_values::{world_values, HeldWorldWrites};
    use ambition_platformer2d::extension::BodyRecords;
    let dir = std::env::temp_dir().join(format!("ambition_guest_world_write_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("count.rhai");
    std::fs::write(&path, crate::scripted_world_values::ISLAND_SOURCE).unwrap();
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    // Bob walks right for a second, across the line, then stands.
    let walks: fn(i32) -> ControlFrame = |frame| ControlFrame { axis_x: if frame <= 60 { 1.0 } else { 0.0 }, ..Default::default() };
    let mut predicted = run_with(still, walks, true, Some((&path, "world_island_probe.go")), HostEvents::default());
    let crossings = |sim: &Platformer2dSimHarness| {
        world_values(sim.world()).values.into_iter().find(|row| row.key == "crossings").map(|row| row.value)
    };
    let root = |sim: &mut Platformer2dSimHarness| {
        let body = bob_entity(sim);
        sim.world().get::<BodyRecords>(body)
            .and_then(|records| records.get(&SchemaKey::new("world_island_probe", "root", 1)).cloned())
            .expect("Bob's script ran")
    };
    let (host_root, guest_root) = (root(&mut predicted.host), root(&mut predicted.guest));
    let text = |record: &ambition_platformer2d::extension::sdk::Record, field| match record.get(FieldRef(field)).unwrap() {
        Value::Text(text) => text.clone(),
        other => panic!("a code is text: {other:?}"),
    };
    let count = |record: &ambition_platformer2d::extension::sdk::Record, field| match record.get(FieldRef(field)).unwrap() {
        Value::U32(n) => *n,
        other => panic!("a count: {other:?}"),
    };
    assert_eq!(count(&guest_root, 2), 1, "premise: the guest predicted Bob crossing the line");
    assert_eq!(crossings(&predicted.host), Some(ambition_platformer2d::extension::sdk::script::ScriptValue::Int(1)), "the host counts the crossing once");
    assert_eq!(text(&host_root, 3), "world_count_added", "and tells its writer");
    assert_eq!(crossings(&predicted.guest), None, "the guest settled the write itself");
    assert!(count(&guest_root, 4) >= 1, "the guest's writer was admitted");
    for (field, what) in [(3, "the count"), (5, "the first compare-and-set"), (6, "the second")] {
        assert_ne!(text(&host_root, field), "", "premise: the host decided {what}");
        assert_eq!(text(&guest_root, field), text(&host_root, field), "the guest's writer hears the host's decision on {what}");
    }
    assert_eq!(
        predicted.guest.world().resource::<HeldWorldWrites>().len(),
        0,
        "each held write took the host's decision"
    );
}


/// HP2: an accepted hit that launches nothing still changes how Bob
/// continues. The host delivers a hit with no knockback from Alice to Bob (a
/// puppy slug driven by the guest's seat) while he stands still. It is
/// accepted (his struck count rises) and it provokes him: his driver's
/// policy, and with it his crawl pace, change, and he holds a grudge against
/// Alice. His place, velocity and facing stay as they were,
/// so a compare of his row alone finds no difference. The predicting guest
/// compares his whole continuation, corrects it by a replay, and ends with
/// the host's continuation of him.
#[test]
fn a_guest_takes_from_the_host_a_hit_that_moved_nothing() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let mut calm = run_with(still, still, true, None, HostEvents::default());
    let mut struck = run_with(still, still, true, None, HostEvents { struck_at: Some(DRIVEN), ..Default::default() });
    report("Bob still, struck on the host", &struck);
    let struck_count = |sim: &mut Platformer2dSimHarness| {
        let body = bob_entity(sim);
        sim.world().get::<ambition_platformer2d::characters::actor::BodyCombat>(body).expect("Bob fights").struck_occurrence
    };
    assert!(struck_count(&mut struck.host) > struck_count(&mut calm.host), "premise: the host did not accept the hit on Bob");
    assert!(agree(&struck.on_host, &calm.on_host), "premise: the hit moved Bob: {:?} against {:?}", struck.on_host, calm.on_host);
    let s = &struck.settled;
    assert!(s.corrected_in_place > 0, "no correction while Bob's row agreed: the hit was not corrected from his continuation: {s:?}");
    assert_eq!(s.not_corrected, 0, "a difference could not replay: {s:?}");
    // One correction, not one a tick: every continuation compared after it
    // (the guest runs ahead of the host, so the two are compared tick by
    // tick, not at the end) is the one the guest predicted for that tick.
    assert_eq!(s.corrected, 1, "the guest kept correcting Bob after the hit: {s:?}");
    let policy = |sim: &mut Platformer2dSimHarness| {
        let body = bob_entity(sim);
        let world = sim.world();
        (
            world.get::<ambition_platformer2d::actor::ActorPolicy>(body).copied(),
            world.get::<ambition_platformer2d::combat::components::ActorDisposition>(body).copied(),
        )
    };
    assert_ne!(policy(&mut calm.host), policy(&mut struck.host), "premise: the hit did not provoke Bob on the host");
    assert_eq!(policy(&mut struck.guest), policy(&mut struck.host), "the guest's Bob is not provoked as the host's is");
    // The provocation's grudge names Alice. Each App holds its own Alice, so
    // the guest's Bob holds his grudge against the guest's Alice: the body
    // of the same identity.
    let grudge = |sim: &mut Platformer2dSimHarness| {
        let body = bob_entity(sim);
        let world = sim.world();
        let against = world.get::<ambition_platformer2d::combat::components::ActorAggression>(body)?.grudge?.body()?;
        world.get::<ambition_platformer2d::platformer::sim_id::SimId>(against).cloned()
    };
    let (on_host, on_guest) = (grudge(&mut struck.host), grudge(&mut struck.guest));
    assert!(on_host.is_some(), "premise: the hit gave the host's Bob no grudge against a body");
    assert_eq!(on_guest, on_host, "the guest's Bob holds no grudge against the body the host's does");
}

/// HP3: the host can publish a tick again. Bob's inputs across one of his
/// turns are held on the link and arrive late together, in a host update
/// that runs no fixed step. The host rewinds his room for them and publishes
/// his continuation again at the tick it had already published. The guest
/// compared that tick's first publication; it must admit the second (it is
/// a newer revision), not reject it for naming a tick already compared. The
/// run ends with the guest's Bob where the host's is.
#[test]
fn a_guest_admits_a_host_revision_of_a_tick_it_compared() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    // Bob turns at frame 117; his inputs from frame 110 arrive for frame 124.
    let revised = run_with(still, bobs, true, None, HostEvents { late_inputs: Some((110, 124)), ..Default::default() });
    report("Bob's inputs late, predicting", &revised);
    let rewinds = *revised.host.world().resource::<ambition_hosted_world::RoomRollbackStats>();
    println!("[predict] host rewinds: {rewinds:?}");
    let s = &revised.settled;
    assert!(s.republished > 0, "the guest compared no second publication of a tick: {s:?}");
    assert_eq!(s.not_corrected, 0, "a difference could not replay: {s:?}");
    assert!(agree(&revised.on_host, &revised.on_guest), "the guest ended elsewhere than the host: {:?} against {:?}", revised.on_guest, revised.on_host);
}

/// HP3: a guest whose lead grows runs the ticks it skips. Bob walks right
/// and holds it. From frame 100 the guest's messages take four frames more
/// to reach the host, so its inputs arrive later than its lead allows, and
/// the host's reports raise the lead. The guest then wants a tick ahead of
/// the one it would run next. It runs the missing ticks with Bob's held
/// walk and sends that input stamped with each. Every continuation the host
/// publishes after is the guest's prediction for its tick, so nothing is
/// corrected. A guest that relabeled its state with the wanted tick would
/// hold Bob where the skipped ticks would have walked him from.
#[test]
fn a_guest_runs_the_ticks_its_lead_skips() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let walks: fn(i32) -> ControlFrame = |_| ControlFrame { axis_x: 1.0, ..Default::default() };
    let slower = run_with(still, walks, true, None, HostEvents { slower_up_from: Some((100, 4)), ..Default::default() });
    report("Bob walks, the link slows, predicting", &slower);
    let s = &slower.settled;
    assert!(s.jumps > 0 && s.caught_up > 0, "premise: the guest's lead did not grow, or it ran no tick to catch up: {s:?}");
    assert!(s.compared > 30, "the guest compared too few continuations: {s:?}");
    assert_eq!(s.corrected + s.not_corrected, 0, "a continuation differed after the lead grew: {s:?}");
    // The start cut: the guest's first predicted tick takes Bob's
    // continuation at the host's tick and runs on from it, so with a held
    // walk not even the run's first compares differ.
    assert_eq!(slower.stats.corrected + slower.stats.not_corrected, 0, "a continuation differed in the whole run: {:?}", slower.stats);
    assert!(agree(&slower.on_host, &slower.on_guest), "the guest ended elsewhere than the host: {:?} against {:?}", slower.on_guest, slower.on_host);
}

/// HP4: Bob rides a platform the host moved before the guest joined. Both
/// Apps lay the same sweeping platform under him, and the host runs it
/// ahead before the guest connects, so the guest's own platform is behind.
/// The guest's start takes the platform's phase with Bob's continuation,
/// and every compare after it agrees while he is carried. A hit with no
/// knockback then forces one correction while he rides: the replay starts
/// from the host's platform as well as his body, and the compares after it
/// agree again.
#[test]
fn a_guest_takes_its_platforms_phase_with_its_body() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let mut riding = run_with(
        still,
        still,
        true,
        None,
        HostEvents { platform: Some((a_sweep, 30)), struck_at: Some(DRIVEN), ..Default::default() },
    );
    report("Bob rides a platform, struck on the host", &riding);
    let carried = (riding.on_host[0] - (PLATFORM_AT.0 + 10.0)).abs();
    assert!(carried > 1.0, "premise: the platform did not carry Bob: {:?}", riding.on_host);
    let s = riding.stats;
    assert_eq!(s.not_corrected, 0, "a difference could not replay: {s:?}");
    assert_eq!(s.corrected, 1, "the guest corrected more than the hit: the platform's phase differed: {s:?}");
    assert!(riding.settled.compared > 30, "the guest compared too few continuations: {:?}", riding.settled);
    // The guest runs ahead of the host by its lead, and a carried Bob moves,
    // so the two are not compared at the end: each compare above was at one
    // tick on both.
    assert_ne!(platform_pos(&mut riding.host), platform_pos(&mut riding.guest), "premise: the guest's platform is not ahead of the host's");
}

/// HP4: a lift Bob's weight sends. The body's support starts the lift, and
/// the lift then carries the body: one feedback loop. Both Apps lay the lift
/// and Bob lands on it, and the host's lift is further along when the guest
/// connects. The guest's start takes the lift's stage and height with Bob's
/// continuation, and every compare after it agrees through the lift's run
/// (up, parked, back). A hit with no knockback while he rides forces the
/// run's one correction; the replay carries the lift and Bob on together.
#[test]
fn a_guest_takes_the_lift_its_body_sends() {
    use ambition_platformer2d::world::platforms::LiftStage;
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let mut riding = run_with(
        still,
        still,
        true,
        None,
        HostEvents { platform: Some((a_lift, 20)), struck_at: Some(40), ..Default::default() },
    );
    report("Bob rides a lift, struck on the host", &riding);
    let s = riding.stats;
    assert_ne!(platform_of(&mut riding.host).lift_stage(), Some(LiftStage::Resting), "premise: Bob's weight did not send the lift");
    assert!(riding.on_host[1] < PLATFORM_AT.1 - 40.0, "premise: the lift did not carry Bob up: {:?}", riding.on_host);
    assert_eq!(s.not_corrected, 0, "a difference could not replay: {s:?}");
    assert_eq!(s.corrected, 1, "the guest corrected more than the hit: the lift's run differed: {s:?}");
    assert!(riding.settled.compared > 30, "the guest compared too few continuations: {:?}", riding.settled);
}

/// HP4's clock law: Alice holds the hub and Bob holds `switch_lab` on the
/// host, while the guest holds Bob's room alone. The host's rooms each keep
/// their own clock; the guest's one room would read its pace from the shared
/// clock. The host holds Bob's room for 20 ticks while he walks. The guest
/// takes the hold with his continuation and replays it: one correction, the
/// one the hold makes.
#[test]
fn a_guest_takes_its_rooms_hold_from_a_host_of_two_rooms() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let walks: fn(i32) -> ControlFrame = |_| ControlFrame { axis_x: 1.0, ..Default::default() };
    let mut held = run_with(still, walks, true, None, HostEvents { two_rooms: true, paced: Some((100, 20, 1.0)), ..Default::default() });
    report("Bob walks, his room held on a host of two rooms", &held);
    assert_eq!(live_rooms(&mut held.host), 2, "premise: the host does not hold two live rooms");
    assert_eq!(live_rooms(&mut held.guest), 1, "premise: the guest does not hold one live room");
    assert_eq!(held.stats.not_corrected, 0, "a correction could not replay: {:?}", held.stats);
    assert_eq!(held.stats.corrected, 1, "the guest did not take the hold as one correction: {:?}", held.stats);
}

/// HP4's clock law with a slow-down: from frame 100 the host runs Bob's room
/// at half pace, on its own clock (the host holds two rooms). The guest, with
/// one room, runs its room at the pace the host sends, not at its shared
/// clock's: one correction, the one the slow-down makes.
#[test]
fn a_guest_runs_its_room_at_the_pace_a_host_of_two_rooms_gives_it() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let walks: fn(i32) -> ControlFrame = |_| ControlFrame { axis_x: 1.0, ..Default::default() };
    let mut slowed = run_with(still, walks, true, None, HostEvents { two_rooms: true, paced: Some((100, 0, 0.5)), ..Default::default() });
    report("Bob walks, his room at half pace on a host of two rooms", &slowed);
    assert_eq!(live_rooms(&mut slowed.host), 2, "premise: the host does not hold two live rooms");
    assert_eq!(slowed.stats.not_corrected, 0, "a correction could not replay: {:?}", slowed.stats);
    assert_eq!(slowed.stats.corrected, 1, "the guest did not take the slow-down as one correction: {:?}", slowed.stats);
}

/// HP4's clock law on a host of one room. Bob rides a sweeping platform,
/// and at frame 100 the host slows its one live room to half pace. With one
/// room, the host's shared clock is the room's, so owners that read the
/// shared clock alone (the platforms) slow with it. The guest runs the
/// admitted pace as its room's own clock. The platform's rows still agree:
/// the guest corrects once, for the pace, and nothing after. The premise is
/// a control run with no slow-down, whose host platform ends elsewhere.
#[test]
fn a_guest_keeps_its_platform_when_a_host_of_one_room_slows_it() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let mut control = run_with(still, still, true, None, HostEvents { platform: Some((a_sweep, 30)), ..Default::default() });
    let mut slowed =
        run_with(still, still, true, None, HostEvents { platform: Some((a_sweep, 30)), paced: Some((100, 0, 0.5)), ..Default::default() });
    report("Bob rides a platform, his host's one room at half pace", &slowed);
    assert_eq!(live_rooms(&mut slowed.host), 1, "premise: the host holds more than one live room");
    assert_ne!(platform_pos(&mut control.host), platform_pos(&mut slowed.host), "premise: the slow-down did not reach the host's platform");
    let s = slowed.stats;
    assert_eq!(s.not_corrected, 0, "a correction could not replay: {s:?}");
    assert_eq!((s.corrected, s.last_difference), (1, Some("room.pace")), "the guest corrected more than the pace: {s:?}");
}

/// HP4's clock law through a ramp. At frame 100 the host's Bob's room is
/// set to half pace with no hold, and it eases back to its target, 1, at
/// the feel's ramp rate over a few ticks. Measured before the change: the
/// guest held the last pace it was sent, so each tick of the ramp differed
/// and corrected (3 corrections, with one room and with two). The pace row
/// now carries the scale the room eases to, and the guest eases its admitted
/// pace toward it at the same rates: the slow-down is the one correction.
#[test]
fn a_guest_eases_its_room_as_the_host_does() {
    thread_local! {
        static EASED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    fn half_pace(host: &mut Platformer2dSimHarness) {
        let root = bobs_root(host);
        host.world_mut().entity_mut(root).insert(ambition_platformer2d::platformer::lifecycle::RoomPace { held_until: 0, clock_scale: 0.5 });
    }
    fn watch_the_ramp(_: i32, host: &mut Platformer2dSimHarness, _: &mut Platformer2dSimHarness) {
        let root = bobs_root(host);
        let scale = ambition_platformer2d::platformer::lifecycle::effective_room_pace(host.world_mut(), root).clock_scale;
        if scale > 0.5 && scale < 1.0 {
            EASED.with(|eased| eased.set(true));
        }
    }
    let walks: fn(i32) -> ControlFrame = |_| ControlFrame { axis_x: 1.0, ..Default::default() };
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for two_rooms in [false, true] {
        EASED.with(|eased| eased.set(false));
        let events = HostEvents { two_rooms, host_event: Some((100, half_pace)), watched: Some(watch_the_ramp), ..Default::default() };
        let run = run_with(still, walks, true, None, events);
        report(&format!("Bob walks through a ramp, two rooms {two_rooms}"), &run);
        assert!(EASED.with(std::cell::Cell::get), "premise: the host's pace did not ease through a ramp (two rooms {two_rooms})");
        assert_eq!(run.stats.not_corrected, 0, "a correction could not replay: {:?}", run.stats);
        assert_eq!(run.stats.corrected, 1, "the guest corrected more than the slow-down (two rooms {two_rooms}): {:?}", run.stats);
    }
}

/// HP3's dispositions: a correction that cannot replay waits, unconsumed.
/// Alice strikes Bob on the host at frame 100; from frame 95 to 140 the
/// guest's rooms may not replay, and from frame 125 to 170 nothing the host
/// sends reaches the guest. The hit's publication arrives while the guest
/// refuses. It waits, and it applies when the refusal ends, with no newer
/// publication: by frame 160 the guest has corrected. Consumed on arrival,
/// it would leave Bob uncorrected until the link opens at frame 170.
#[test]
fn a_correction_the_guest_cannot_replay_yet_waits_for_its_replay() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let events = HostEvents {
        struck_at: Some(100),
        refused: Some((95, 140)),
        stalled_down: Some((125, 170)),
        observed_at: Some(160),
        ..Default::default()
    };
    let waited = run_with(still, still, true, None, events);
    report("Bob still, struck while the guest refuses replays", &waited);
    let at = &waited.observed;
    assert!(at.waited >= 1, "premise: no correction waited for the refusal to end: {at:?}");
    assert_eq!(at.reanchored, 0, "a waiting correction started the prediction again: {at:?}");
    assert_eq!(at.corrected, 1, "the waiting correction did not apply when the refusal ended: {at:?}");
    assert_eq!(waited.stats.corrected, 1, "the run corrected more than the hit: {:?}", waited.stats);
    assert!(agree(&waited.on_host, &waited.on_guest), "the guest ends elsewhere: {:?} against {:?}", waited.on_guest, waited.on_host);
}

/// HP5's first proof: the host's seat possesses a body, and the guest adopts
/// the driven occurrence through its own control owner, without changing
/// the body's construction. Only the host stages Carl, a puppy slug beside
/// Alice, and Alice possesses him (Down+Interact) before the guest connects:
/// the guest builds Carl from his spawn row, as the actor he is. While she
/// possesses him, on both Apps seat 0 drives Carl and not Alice, and the
/// guest's possession record names Carl. At frame 150 she releases him, and
/// on both Apps seat 0 drives Alice again, and the predicting guest corrects
/// once. Run with a sleeping and with a predicting guest.
#[test]
fn a_guest_adopts_the_hosts_possession_and_its_release() {
    use ambition_platformer2d::actors::control::possession::PossessionState;
    use ambition_platformer2d::characters::control::DrivingParticipant;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::platformer::markers::{PlayerEntity, PrimaryPlayer};
    use bevy::prelude::{Entity, With};

    const CARL: &str = "hp5_carl";
    fn carl(sim: &mut Platformer2dSimHarness) -> Option<Entity> {
        let world = sim.world_mut();
        world.query::<(Entity, &FeatureId)>().iter(world).find(|(_, id)| id.0 == CARL).map(|(body, _)| body)
    }
    fn alice(sim: &mut Platformer2dSimHarness) -> Entity {
        let world = sim.world_mut();
        world.query_filtered::<Entity, (With<PlayerEntity>, With<PrimaryPlayer>)>().single(world).expect("Alice stands")
    }
    fn possessed(sim: &Platformer2dSimHarness) -> Option<Entity> {
        sim.world().resource::<PossessionState>().get(PlayerSlot::PRIMARY).possessed
    }
    fn driver(sim: &Platformer2dSimHarness, body: Entity) -> Option<PlayerSlot> {
        sim.world().get::<DrivingParticipant>(body).map(|driver| driver.0)
    }
    fn alice_possesses_carl(host: &mut Platformer2dSimHarness) {
        let at = {
            let body = alice(host);
            host.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(body).expect("Alice's body").pos
        };
        // Beside Alice, on the side away from Bob.
        let side = if bob(host)[0] > at.x { -1.0 } else { 1.0 };
        host.spawn_enemy_character_at(
            CARL,
            "Carl",
            (at.x + side * 30.0, at.y),
            (12.0, 16.0),
            ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
            "npc_puppy_slug",
        );
        let carl = carl(host).expect("setup: Carl reached the host's world");
        for i in 0..900 {
            host.step(ambition_app::AgentAction { move_y: 1.0, interact: i == 0, interact_held: true, ..crate::common::base() });
            if possessed(host) == Some(carl) {
                break;
            }
        }
        assert_eq!(possessed(host), Some(carl), "setup: Alice never possessed Carl");
        for _ in 0..10 {
            host.step(crate::common::base());
        }
    }
    fn possessing(host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        for (app, sim) in [("host", &mut *host), ("guest", &mut *guest)] {
            let carl = carl(sim).unwrap_or_else(|| panic!("the {app} holds no Carl"));
            let alice = alice(sim);
            assert_eq!(driver(sim, carl), Some(PlayerSlot::PRIMARY), "on the {app}, seat 0 does not drive Carl");
            assert_eq!(driver(sim, alice), None, "on the {app}, Alice is still driven while she possesses Carl");
            assert_eq!(possessed(sim), Some(carl), "on the {app}, the possession record does not name Carl");
            assert!(sim.world().get::<PlayerEntity>(carl).is_none(), "on the {app}, Carl was built as a home body");
            assert!(
                sim.world().get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(carl).is_some(),
                "on the {app}, Carl is in no live room"
            );
        }
    }
    let alice_releases: fn(i32) -> ControlFrame = |frame| {
        if frame == 150 {
            ControlFrame { axis_y: 1.0, buttons: ControlButtons::NONE.press(ControlButton::INTERACT).hold(ControlButton::INTERACT), ..Default::default() }
        } else {
            ControlFrame::default()
        }
    };
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for predicts in [false, true] {
        let events = HostEvents { host_setup: Some(alice_possesses_carl), checked_at: Some((100, possessing)), ..Default::default() };
        let mut run = run_with(alice_releases, still, predicts, None, events);
        report(if predicts { "Alice possesses Carl, predicting" } else { "Alice possesses Carl, asleep" }, &run);
        for (app, sim) in [("host", &mut run.host), ("guest", &mut run.guest)] {
            let (carl, alice) = (carl(sim).expect("Carl stands"), alice(sim));
            assert_eq!(possessed(sim), None, "on the {app} (predicting: {predicts}), Alice did not release Carl");
            assert_eq!(driver(sim, alice), Some(PlayerSlot::PRIMARY), "on the {app} (predicting: {predicts}), seat 0 does not drive Alice again");
            assert_eq!(driver(sim, carl), None, "on the {app} (predicting: {predicts}), Carl is still driven");
        }
        if predicts {
            assert_eq!(run.stats.not_corrected, 0, "a correction could not replay: {:?}", run.stats);
            // The release is Alice's input, which only the host has: one
            // correction. A replay that ran the former possession again
            // corrected on every frame after it.
            assert_eq!(run.stats.corrected, 1, "the guest did not take the release as one correction: {:?}", run.stats);
        }
    }
}

/// HP3's gap policy: from frame 60 the host's messages take 70 frames more
/// to reach the guest, longer than its history (the rewind horizon, 60
/// ticks). The host's word then names ticks the guest can no longer replay.
/// Prediction becomes unavailable instead of starting again on every such
/// word: it is suspended once, never starts again from the host's word,
/// and the guest's inputs still reach the host, whose Bob walks on.
#[test]
fn a_guest_whose_host_word_outlives_its_history_stops_predicting() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let walks: fn(i32) -> ControlFrame = |_| ControlFrame { axis_x: 1.0, ..Default::default() };
    let events = HostEvents { slower_down_from: Some((60, 70)), observed_at: Some(59), ..Default::default() };
    let mut slow = run_with(still, walks, true, None, events);
    report("Bob walks, the host's word arrives 70 frames late", &slow);
    let (before, after) = (slow.observed, slow.stats);
    assert_eq!(before.suspended, 0, "premise: prediction was unavailable before the link slowed: {before:?}");
    assert_eq!(after.suspended, 1, "prediction did not become unavailable once: {after:?}");
    assert_eq!(after.reanchored, before.reanchored, "the guest started again from word older than its history: {after:?}");
    assert_eq!(after.resumed, 0, "premise: the word became recent again: {after:?}");
    let host_bob = bob(&mut slow.host);
    assert!(host_bob[0] > 700.0, "the guest's inputs stopped reaching the host: Bob at {host_bob:?}");
}

/// HP3's admission record: the host gives Bob's seat to another body. Only
/// the host stages Dora, a puppy slug left of Bob; the guest builds her from
/// her spawn row. At frame 100 the host's seat 1 drives Dora instead of Bob
/// (an assignment with no possession behind it). The host's record of the
/// seat breaks its segment; the guest takes Dora as its seat's body once and
/// starts its prediction again from her continuation. Moving the driver by
/// hand is a fixture write, not a native operation: on both Apps the given
/// body takes no stick from the seat, so the test does not ask her to walk.
#[test]
fn a_guest_follows_the_body_the_host_gives_its_seat() {
    use ambition_platformer2d::characters::control::DrivingParticipant;
    use ambition_platformer2d::combat::components::FeatureId;
    use bevy::prelude::Entity;

    const DORA: &str = "hp3_dora";
    fn dora(sim: &mut Platformer2dSimHarness) -> Option<Entity> {
        let world = sim.world_mut();
        world.query::<(Entity, &FeatureId)>().iter(world).find(|(_, id)| id.0 == DORA).map(|(body, _)| body)
    }
    fn x_of(sim: &Platformer2dSimHarness, body: Entity) -> f32 {
        sim.world().get::<ambition_platformer2d::engine_core::BodyKinematics>(body).expect("a body").pos.x
    }
    fn stage_dora(host: &mut Platformer2dSimHarness) {
        let at = bob(host);
        host.spawn_enemy_character_at(
            DORA,
            "Dora",
            (at[0] - 50.0, at[1]),
            (12.0, 16.0),
            ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
            "npc_puppy_slug",
        );
        for _ in 0..8 {
            host.step(crate::common::base());
        }
        assert!(dora(host).is_some(), "setup: Dora reached the host's world");
    }
    fn give_the_seat_to_dora(host: &mut Platformer2dSimHarness) {
        let (bob, dora) = (bob_entity(host), dora(host).expect("Dora stands"));
        let world = host.world_mut();
        world.entity_mut(bob).remove::<DrivingParticipant>();
        world.entity_mut(dora).insert(DrivingParticipant(BOB));
    }
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let walks: fn(i32) -> ControlFrame = |_| ControlFrame { axis_x: 1.0, ..Default::default() };
    let events = HostEvents { host_setup: Some(stage_dora), host_event: Some((100, give_the_seat_to_dora)), ..Default::default() };
    let mut given = run_with(still, walks, true, None, events);
    let stats = given.stats;
    println!("[predict] the host gives Bob's seat to Dora: {stats:?}");
    for (app, sim) in [("host", &mut given.host), ("guest", &mut given.guest)] {
        let dora = dora(sim).unwrap_or_else(|| panic!("the {app} holds no Dora"));
        let driver = sim.world().get::<DrivingParticipant>(dora).map(|driver| driver.0);
        assert_eq!(driver, Some(BOB), "on the {app}, seat 1 does not drive Dora");
        let drivers = {
            let world = sim.world_mut();
            world.query::<&DrivingParticipant>().iter(world).filter(|driver| driver.0 == BOB).count()
        };
        assert_eq!(drivers, 1, "on the {app}, seat 1 drives more than one body");
    }
    assert_eq!(stats.admitted, 1, "the guest did not take the host's subject once: {stats:?}");
    assert_eq!(stats.not_corrected, 0, "a correction could not replay: {stats:?}");
    let (on_host, on_guest) = (dora(&mut given.host).expect("Dora"), dora(&mut given.guest).expect("Dora"));
    let (host_x, guest_x) = (x_of(&given.host, on_host), x_of(&given.guest, on_guest));
    assert!((host_x - guest_x).abs() < 1e-3, "the guest's Dora ends elsewhere: {guest_x} against {host_x}");
}

/// The live shots on `sim`: their `SimId`, their owner's `SimId`, where they
/// are, and whether they are in a live room.
fn shots(sim: &mut Platformer2dSimHarness) -> Vec<(String, Option<String>, Option<bevy::math::Vec2>, bool)> {
    use ambition_platformer2d::platformer::sim_id::SimId;
    use ambition_platformer2d::projectiles::{LiveProjectile, ProjectileOwner};
    let world = sim.world_mut();
    let found: Vec<_> = world
        .query_filtered::<(&SimId, Option<&ProjectileOwner>, Option<&ambition_platformer2d::engine_core::BodyKinematics>, Option<&ambition_platformer2d::platformer::lifecycle::InRoomInstance>), bevy::prelude::With<LiveProjectile>>()
        .iter(world)
        .map(|(id, owner, body, room)| (id.as_str().to_owned(), owner.map(|owner| owner.0), body.map(|body| body.pos), room.is_some()))
        .collect();
    found
        .into_iter()
        .map(|(id, owner, at, roomed)| (id, owner.and_then(|owner| world.get::<SimId>(owner)).map(|id| id.as_str().to_owned()), at, roomed))
        .collect()
}

/// Alice fires on the host only, through the native projectile writer: one
/// second of flight, leftward from beside her.
fn alice_fires(host: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::projectiles::{ProjectileSpawnRequest, ProjectileStart};
    let world = host.world_mut();
    let (alice, at) = world
        .query_filtered::<(bevy::prelude::Entity, &ambition_platformer2d::engine_core::BodyKinematics), bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
        .single(world)
        .map(|(entity, body)| (entity, body.pos))
        .expect("Alice has a body");
    use bevy::ecs::system::RunSystemOnce as _;
    world
        .run_system_once_with(
            |bevy::prelude::In(request), mut writer: ambition_platformer2d::projectiles::ProjectileWriter| writer.write(request),
            ProjectileSpawnRequest::open(
                alice,
                ambition_platformer2d::projectiles::ProjectileSpawn {
                    reply: None,
                    properties: Default::default(),
                    guard: Default::default(),
                    origin: at + bevy::math::Vec2::new(-24.0, -40.0),
                    dir: bevy::math::Vec2::new(-1.0, 0.0),
                    speed: 120.0,
                    damage: 1,
                    max_lifetime: 1.0,
                    half_extent: bevy::math::Vec2::new(6.0, 6.0),
                    gravity: 0.0,
                    visual_id: String::new(),
                    bounces: 0,
                    bounce_on_world_contact: false,
                    boomerang_return_s: None,
                    splash_half_extent: 0.0,
                },
                ProjectileStart::StepThisTick,
            ),
        )
        .expect("the writer runs");
}

/// What [`watch_a_host_shot`] saw at each frame's end: the guest's shots'
/// places, whether the host held its shot, and the guest's corrections.
type HostShotFrames = Vec<(i32, Vec<bevy::math::Vec2>, bool, u32)>;

thread_local! {
    static HOST_SHOT_FRAMES: std::cell::RefCell<HostShotFrames> = const { std::cell::RefCell::new(Vec::new()) };
}

fn watch_a_host_shot(frame: i32, host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
    let on_guest = shots(guest).into_iter().filter_map(|shot| shot.2).collect();
    let held = !shots(host).is_empty();
    let corrected = guest.world().resource::<GuestPredictionStats>().corrected;
    HOST_SHOT_FRAMES.with(|frames| frames.borrow_mut().push((frame, on_guest, held, corrected)));
}

/// HP5: an occupant across a correction. Alice fires on the host only at
/// frame 100, and the host strikes Bob soon after. The predicting guest
/// builds Alice's shot from its recipe at its own tick of arrival, which is
/// later than the cut the strike's correction restores. Measured before the
/// change: the restore despawned the shot with its transport, and the guest
/// lost it for the rest of its flight.
///
/// A body built from the host's word after the save is not in the guest's
/// history: the restore leaves it and the replay hides it. From its build
/// until the host's shot ends, the guest holds one shot, and its flight
/// never runs back. At the end, neither App holds a shot or a transport.
#[test]
fn a_guest_keeps_a_host_shot_through_a_correction_from_before_it() {
    fn spent(host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        assert!(shots(host).is_empty(), "premise: the host's shot is still in flight");
        assert!(shots(guest).is_empty(), "the guest's shot outlived the host's: {:?}", shots(guest));
        let world = guest.world_mut();
        let transports = world.query::<&ambition_hosted_world::RowRecipe>().iter(world).count();
        assert_eq!(transports, 0, "the guest still holds a transport of the host's shot");
    }
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for struck in [101, 105] {
        HOST_SHOT_FRAMES.with(|frames| frames.borrow_mut().clear());
        let events = HostEvents {
            host_event: Some((100, alice_fires)),
            struck_at: Some(struck),
            watched: Some(watch_a_host_shot),
            checked_at: Some((FRAMES, spent)),
            ..Default::default()
        };
        let run = run_with(still, still, true, None, events);
        report(&format!("Alice fires, Bob struck at {struck}"), &run);
        assert_eq!(run.stats.corrected, 1, "premise: the strike did not correct the guest once: {:?}", run.stats);
        assert!(run.stats.replayed > 0, "premise: the correction replayed nothing: {:?}", run.stats);
        HOST_SHOT_FRAMES.with(|frames| {
            let frames = frames.borrow();
            let built = frames.iter().position(|(_, on_guest, ..)| !on_guest.is_empty()).expect("the guest never built Alice's shot");
            let corrected_at = frames.iter().position(|(.., corrected)| *corrected > 0).expect("checked above");
            assert!(corrected_at >= built, "premise: the correction came before the shot was built (frame {})", frames[corrected_at].0);
            let ended = frames.iter().rposition(|(_, _, held, _)| *held).expect("premise: the host never held its shot");
            let mut last_x = f32::INFINITY;
            for (frame, on_guest, ..) in &frames[built..=ended] {
                assert_eq!(on_guest.len(), 1, "at frame {frame} the guest holds {} shots (struck at {struck})", on_guest.len());
                // Alice's shot flies left.
                assert!(on_guest[0].x < last_x, "at frame {frame} the guest's shot ran back to {:?} from x {last_x} (struck at {struck})", on_guest[0]);
                last_x = on_guest[0].x;
            }
        });
        assert_eq!(run.guest.world().resource::<ambition_hosted_world::GuestRecipeStats>().built, 1, "the guest did not build the shot once");
    }
}

/// HP5: a host body the host retired, across a correction. Alice fires on
/// the host only at frame 100, and at the end of frame 114 the host removes
/// the shot for a reason the guest does not simulate. The guest drops its
/// copy with the transport. Then the host strikes Bob, and the guest's
/// correction restores a save that still held the shot. Measured before the
/// change: the restore made the shot again as a stand-in with no transport,
/// which flew on to the wall (4 frames with the strike at 118).
///
/// The guest records each body built from the host's word when it goes, and
/// a restore does not make one of them again. Once the guest dropped the
/// shot, it never holds one again, and at the end neither App holds a shot or
/// a transport.
#[test]
fn a_correction_does_not_make_again_a_host_body_the_host_retired() {
    fn retire(host: &mut Platformer2dSimHarness, _: &mut Platformer2dSimHarness) {
        let world = host.world_mut();
        let found: Vec<bevy::prelude::Entity> = world
            .query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ambition_platformer2d::projectiles::LiveProjectile>>()
            .iter(world)
            .collect();
        assert_eq!(found.len(), 1, "premise: the host does not hold Alice's shot to retire");
        for shot in found {
            world.despawn(shot);
        }
    }
    fn spent(host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        assert!(shots(host).is_empty(), "premise: the host holds a shot");
        assert!(shots(guest).is_empty(), "the guest holds a shot: {:?}", shots(guest));
        let world = guest.world_mut();
        let transports = world.query::<&ambition_hosted_world::RowRecipe>().iter(world).count();
        assert_eq!(transports, 0, "the guest still holds a transport of the host's shot");
    }
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for struck in [118, 121] {
        HOST_SHOT_FRAMES.with(|frames| frames.borrow_mut().clear());
        let events = HostEvents {
            host_event: Some((100, alice_fires)),
            struck_at: Some(struck),
            checked_at: Some((114, retire)),
            checked_again_at: Some((FRAMES, spent)),
            watched: Some(watch_a_host_shot),
            ..Default::default()
        };
        let run = run_with(still, still, true, None, events);
        report(&format!("Alice's shot retired, Bob struck at {struck}"), &run);
        assert_eq!(run.stats.corrected, 1, "premise: the strike did not correct the guest once: {:?}", run.stats);
        HOST_SHOT_FRAMES.with(|frames| {
            let frames = frames.borrow();
            let built = frames.iter().position(|(_, on_guest, ..)| !on_guest.is_empty()).expect("the guest never built Alice's shot");
            let dropped = built + frames[built..].iter().position(|(_, on_guest, ..)| on_guest.is_empty()).expect("the guest never dropped the shot");
            let corrected_at = frames.iter().position(|(.., corrected)| *corrected > 0).expect("checked above");
            assert!(corrected_at > dropped, "premise: the correction (frame {}) came before the guest dropped the shot (frame {})", frames[corrected_at].0, frames[dropped].0);
            for (frame, on_guest, ..) in &frames[dropped..] {
                assert!(on_guest.is_empty(), "at frame {frame} the guest holds the retired shot again: {on_guest:?} (struck at {struck})");
            }
        });
    }
}

/// HP3's admission profile. The host's composition holds one row more than
/// the guest's (Bob's kinematics, registered again under a second name), so
/// each continuation it sends names a row the guest does not import.
/// Before the change, by the code: the guest could neither apply nor refuse
/// such a continuation (`admits` fails, so the disposition is `Waits`), so
/// every publication waited and the guest went on predicting from a
/// composition it could not correct.
///
/// The host's record names its continuation profile, and the guest's
/// prediction is unavailable while the profiles differ: it becomes so once
/// (`unsupported`), it compares and corrects nothing, its seat's input still
/// reaches the host (the host's Bob walks), and its Bob stands where the
/// host's rows put him.
#[test]
fn a_guest_whose_host_means_another_continuation_does_not_predict() {
    fn another_composition(host: &mut Platformer2dSimHarness) {
        ambition_platformer2d::runtime::rollback::room_snapshot::record_codec_row::<ambition_platformer2d::engine_core::BodyKinematics>(
            host.app_mut(),
            "test.kinematics_again",
        );
    }
    thread_local! {
        static HOST_BOB_X: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((f32::INFINITY, f32::NEG_INFINITY)) };
    }
    fn watch_host_bob(_: i32, host: &mut Platformer2dSimHarness, _: &mut Platformer2dSimHarness) {
        let x = bob(host)[0];
        HOST_BOB_X.with(|range| range.set((range.get().0.min(x), range.get().1.max(x))));
    }
    let events = HostEvents { host_setup: Some(another_composition), watched: Some(watch_host_bob), ..Default::default() };
    let run = run_with(alice_fights, bobs, true, None, events);
    report("another composition", &run);
    assert_eq!(run.stats.unsupported, 1, "the guest's prediction did not become unavailable once: {:?}", run.stats);
    assert_eq!((run.stats.compared, run.stats.corrected, run.stats.waited), (0, 0, 0), "the guest compared the host's word: {:?}", run.stats);
    let (least, most) = HOST_BOB_X.with(std::cell::Cell::get);
    assert!(most - least > 16.0, "the guest's input did not walk the host's Bob: x from {least} to {most}");
    for (axis, (h, g)) in run.on_host.iter().zip(run.on_guest.iter()).enumerate().take(2) {
        assert!((h - g).abs() < 1e-3, "the guest's Bob is not where the host's rows put him (axis {axis}): host {:?} guest {:?}", run.on_host, run.on_guest);
    }
}

/// HP3's capability outside the rows. At frame 80 the host's Bob alone
/// gains the charging shot (`ChargesProjectiles`, a marker whose value is
/// cloned, not carried in a continuation), as a character change grants it.
/// Before the change the guest's correction imported the rows and left the
/// marker as it was, so the guest went on predicting a body without the
/// host's capability. Now the host publishes which cloned rows its body
/// carries: the guest's prediction becomes unavailable once and compares
/// nothing while the bodies differ. At frame 150 the guest's Bob gains the
/// marker too, and the prediction starts again from the host's word and
/// compares on, with no correction after the change.
#[test]
fn a_guest_does_not_predict_a_body_whose_capability_it_lacks() {
    fn charges(sim: &mut Platformer2dSimHarness) {
        let body = bob_entity(sim);
        sim.world_mut().entity_mut(body).insert((
            ambition_platformer2d::characters::brain::ChargesProjectiles,
            ambition_platformer2d::projectiles::PlayerProjectileState::default(),
        ));
    }
    fn guest_gains_it(_: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        charges(guest);
    }
    thread_local! {
        static COMPARED: std::cell::RefCell<Vec<(i32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn watch_compares(frame: i32, _: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        let compared = guest.world().resource::<GuestPredictionStats>().compared;
        COMPARED.with(|seen| seen.borrow_mut().push((frame, compared)));
    }
    let events = HostEvents {
        host_event: Some((80, charges)),
        checked_at: Some((150, guest_gains_it)),
        watched: Some(watch_compares),
        ..Default::default()
    };
    let run = run_with(alice_fights, bobs, true, None, events);
    report("the host's Bob gains a capability, then the guest's", &run);
    assert_eq!(run.stats.construction_differs, 1, "the guest's prediction did not become unavailable once: {:?}", run.stats);
    assert_eq!(run.stats.unsupported, 0, "the profiles agree throughout: {:?}", run.stats);
    assert_eq!(run.settled.corrected, 0, "the guest corrected after the capability changed: {:?}", run.settled);
    COMPARED.with(|seen| {
        let seen = seen.borrow();
        let at = |frame: i32| seen.iter().find(|(at, _)| *at == frame).map(|(_, compared)| *compared).unwrap();
        assert_eq!(at(140), at(95), "the guest compared while its body lacked the host's capability");
        assert!(at(seen.last().unwrap().0) > at(160), "the guest did not compare again once its body agreed");
    });
}

/// HP3's admission profile names the content a session runs. At frame 80
/// the host alone takes another generation of its extension modules (the
/// step a module reload takes once it publishes them,
/// `remint_session_content`), so its content's fingerprint is not the
/// guest's. The guest's prediction becomes unavailable once and compares
/// nothing while the contents differ. At frame 150 the guest takes the same
/// generation, and its prediction starts again from the host's word and
/// compares on, with no correction after the change.
#[test]
fn a_guest_predicts_again_once_it_runs_the_hosts_content() {
    fn other_modules(sim: &mut Platformer2dSimHarness) {
        sim.world_mut().insert_resource(ambition_platformer2d::extension::ExtensionGeneration("hp3-other-modules".into()));
        ambition_platformer2d::runtime::extension_composition::remint_session_content(sim.world_mut());
    }
    fn guest_takes_them(_: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        other_modules(guest);
    }
    thread_local! {
        static COMPARED: std::cell::RefCell<Vec<(i32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    fn watch_compares(frame: i32, _: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        let compared = guest.world().resource::<GuestPredictionStats>().compared;
        COMPARED.with(|seen| seen.borrow_mut().push((frame, compared)));
    }
    let events = HostEvents {
        host_event: Some((80, other_modules)),
        checked_at: Some((150, guest_takes_them)),
        watched: Some(watch_compares),
        ..Default::default()
    };
    let run = run_with(alice_fights, bobs, true, None, events);
    report("the host's content changes, then the guest's", &run);
    assert_eq!(run.stats.unsupported, 1, "the guest's prediction did not become unavailable once: {:?}", run.stats);
    // Alice's fight corrects the guest early on; from the change on, nothing does.
    assert_eq!(run.settled.corrected, 0, "the guest corrected after the contents changed: {:?}", run.settled);
    COMPARED.with(|seen| {
        let seen = seen.borrow();
        let at = |frame: i32| seen.iter().find(|(at, _)| *at == frame).map(|(_, compared)| *compared).expect("a watched frame");
        assert!(at(79) > 0, "premise: the guest did not predict before the host's content changed");
        assert_eq!(at(100), at(150), "the guest compared while the contents differed");
        assert!(at(FRAMES) > at(150), "the guest did not predict again once it ran the host's content: {:?}", run.stats);
    });
}

/// What [`watch_shots`] saw of the shots on both Apps in one run.
#[derive(Default)]
struct ShotWatch {
    /// Each App's shot positions by the tick they were seen at.
    host: std::collections::BTreeMap<u64, Vec<bevy::math::Vec2>>,
    guest: std::collections::BTreeMap<u64, Vec<bevy::math::Vec2>>,
    /// The most shots the guest held at a frame's end.
    most_on_guest: usize,
    /// Whether the guest's own shot took the host's recipe: replication
    /// joined the host's entity to it.
    joined: bool,
}

thread_local! {
    static SHOT_WATCH: std::cell::RefCell<ShotWatch> = std::cell::RefCell::new(ShotWatch::default());
}

fn watch_shots(_: i32, host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
    let tick = |sim: &Platformer2dSimHarness| sim.world().resource::<ambition_platformer2d::time::SimTick>().0;
    let (on_host, on_guest) = (shots(host), shots(guest));
    let joined = {
        let world = guest.world_mut();
        world
            .query_filtered::<(), (
                bevy::prelude::With<ambition_platformer2d::projectiles::LiveProjectile>,
                bevy::prelude::With<ambition_hosted_world::RowRecipe>,
            )>()
            .iter(world)
            .next()
            .is_some()
    };
    let (host_tick, guest_tick) = (tick(host), tick(guest));
    SHOT_WATCH.with(|watch| {
        let mut watch = watch.borrow_mut();
        watch.host.insert(host_tick, on_host.iter().filter_map(|shot| shot.2).collect());
        watch.guest.insert(guest_tick, on_guest.iter().filter_map(|shot| shot.2).collect());
        watch.most_on_guest = watch.most_on_guest.max(on_guest.len());
        watch.joined |= joined;
    });
}

/// HP5's adoption control: a shot the predicting guest proposed. Bob carries
/// the charging shot (both Apps), and at frame 100 his own input fires it: the
/// guest fires it in its prediction, the host when the input arrives, and each
/// mints it with one `SimId` (Bob's first). The guest holds one occurrence at
/// each frame's end and never builds the host's from its recipe.
///
/// - Aimed up, the shot bounces for its whole second of flight. The host's
///   copy arrives while the guest's lives, and replication joins it to the
///   guest's shot; the host's rows of it are older than the guest's
///   prediction and do not move it. At every tick both Apps saw the shot, it
///   is at one place on both.
/// - Fired right, the shot meets the wall 9 ticks after its birth, before the
///   host's copy reaches the guest. The guest does not build the copy of an
///   occurrence its own simulation ended (`concluded`).
///
/// At the end, after the host's shot ended, neither App holds a shot or a
/// transport of one, and the guest corrected nothing.
#[test]
fn a_guest_adopts_the_host_shot_it_predicted() {
    fn bob_fires(frame: i32) -> ControlFrame {
        ControlFrame { buttons: ControlButtons::NONE
     .press_if(ControlButton::PROJECTILE, frame == 100)
     .hold_if(ControlButton::PROJECTILE, frame == 100)
     .release_if(ControlButton::PROJECTILE, frame == 101), ..Default::default() }
    }
    fn bob_fires_up(frame: i32) -> ControlFrame {
        ControlFrame { aim_y: if (98..102).contains(&frame) { -1.0 } else { 0.0 }, ..bob_fires(frame) }
    }
    fn bob_charges(sim: &mut Platformer2dSimHarness) {
        let body = bob_entity(sim);
        sim.world_mut().entity_mut(body).insert((
            ambition_platformer2d::characters::brain::ChargesProjectiles,
            ambition_platformer2d::projectiles::PlayerProjectileState::default(),
        ));
        sim.rebase_rollback_history().expect("the rollback history rebases over Bob's charge");
    }
    fn spent(host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        assert!(shots(host).is_empty(), "premise: the host's shot is still in flight");
        assert!(shots(guest).is_empty(), "the guest's shot outlived the host's: {:?}", shots(guest));
        let world = guest.world_mut();
        let transports = world.query::<&ambition_hosted_world::RowRecipe>().iter(world).count();
        assert_eq!(transports, 0, "the guest still holds a transport of the host's shot");
    }
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for (name, input, joins) in [("up", bob_fires_up as fn(i32) -> ControlFrame, true), ("right", bob_fires, false)] {
        SHOT_WATCH.with(|watch| *watch.borrow_mut() = ShotWatch::default());
        let events = HostEvents { both_setup: Some(bob_charges), watched: Some(watch_shots), checked_at: Some((FRAMES, spent)), ..Default::default() };
        let run = run_with(still, input, true, None, events);
        report(&format!("Bob fires {name}"), &run);
        let recipes = *run.guest.world().resource::<ambition_hosted_world::GuestRecipeStats>();
        SHOT_WATCH.with(|watch| {
            let watch = watch.borrow();
            let seen_on_host = watch.host.values().filter(|shots| !shots.is_empty()).count();
            assert!(seen_on_host > 0, "premise ({name}): the host never held Bob's shot");
            assert_eq!(watch.most_on_guest, 1, "the guest held {} shots at once ({name})", watch.most_on_guest);
            assert_eq!(watch.joined, joins, "the host's copy joined the guest's shot: {} ({name})", watch.joined);
            let both: Vec<_> = watch
                .host
                .iter()
                .filter_map(|(tick, on_host)| Some((tick, on_host, watch.guest.get(tick)?)))
                .filter(|(_, on_host, on_guest)| !on_host.is_empty() && !on_guest.is_empty())
                .collect();
            if joins {
                assert!(!both.is_empty(), "premise ({name}): no tick saw the shot on both Apps");
            }
            for (tick, on_host, on_guest) in both {
                assert!((on_host[0] - on_guest[0]).length() < 1e-3, "at tick {tick} the guest's shot is at {:?}, the host's at {:?} ({name})", on_guest[0], on_host[0]);
            }
        });
        assert_eq!(recipes.built, 0, "the guest built a shot it predicted from the host's recipe ({name})");
        assert_eq!(recipes.concluded, u32::from(!joins), "the guest's conclusions of the host's copy ({name}): {recipes:?}");
        assert_eq!(run.stats.corrected, 0, "the guest corrected ({name}): {:?}", run.stats);
    }
}

/// HP5: a proposal the host refuses. Bob carries the charging shot on both
/// Apps, and at frame 100 his own input fires it upward (a second of bouncing
/// flight). The guest fires it in its prediction. The host refuses it: Bob's
/// shot is taken out at its birth there (`refuse_bobs_shots`), so the host
/// never publishes it. Once the host's word has passed the shot's birth tick
/// with no copy of it, the guest retires its own shot: it outlives the host's
/// refusal by a few ticks at most, not its whole flight.
#[test]
fn a_guest_retires_a_shot_the_host_refused() {
    fn bob_fires_up(frame: i32) -> ControlFrame {
        ControlFrame {
            aim_y: if (98..102).contains(&frame) { -1.0 } else { 0.0 },
            buttons: ControlButtons::NONE
                .press_if(ControlButton::PROJECTILE, frame == 100)
                .hold_if(ControlButton::PROJECTILE, frame == 100)
                .release_if(ControlButton::PROJECTILE, frame == 101),
            ..Default::default()
        }
    }
    fn bob_charges(sim: &mut Platformer2dSimHarness) {
        let body = bob_entity(sim);
        sim.world_mut().entity_mut(body).insert((
            ambition_platformer2d::characters::brain::ChargesProjectiles,
            ambition_platformer2d::projectiles::PlayerProjectileState::default(),
        ));
        sim.rebase_rollback_history().expect("the rollback history rebases over Bob's charge");
    }
    fn refuse_bobs_shots(sim: &mut Platformer2dSimHarness) {
        use ambition_hosted_world::bevy_replicon::prelude::ServerSystems;
        use ambition_platformer2d::platformer::sim_id::SimId;
        use bevy::prelude::IntoScheduleConfigs as _;
        // Before anything is sent: the host never publishes the shot.
        fn refuse(
            shots: bevy::prelude::Query<(bevy::prelude::Entity, &SimId), bevy::prelude::With<ambition_platformer2d::projectiles::LiveProjectile>>,
            drivers: bevy::prelude::Query<(&ambition_platformer2d::characters::control::DrivingParticipant, &SimId)>,
            mut commands: bevy::prelude::Commands,
        ) {
            for (shot, id) in &shots {
                if drivers.iter().any(|(driver, bob)| driver.0 == BOB && id.spawned_by(bob)) {
                    commands.entity(shot).despawn();
                }
            }
        }
        sim.app_mut().add_systems(bevy::prelude::PostUpdate, refuse.before(ServerSystems::Send));
    }
    thread_local! {
        /// (the first frame the guest held a shot, the last)
        static HELD: std::cell::Cell<(Option<i32>, Option<i32>)> = const { std::cell::Cell::new((None, None)) };
        static ON_HOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    fn watch(frame: i32, host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        // The host's simulation runs in its update; its refusal runs before
        // the send, so at a frame's end the host holds no shot of Bob's.
        if !shots(host).is_empty() {
            ON_HOST.with(|seen| seen.set(true));
        }
        if !shots(guest).is_empty() {
            HELD.with(|held| {
                let (first, _) = held.get();
                held.set((first.or(Some(frame)), Some(frame)));
            });
        }
    }
    HELD.with(|held| held.set((None, None)));
    ON_HOST.with(|seen| seen.set(false));
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let events = HostEvents { host_setup: Some(refuse_bobs_shots), both_setup: Some(bob_charges), watched: Some(watch), ..Default::default() };
    let run = run_with(still, bob_fires_up, true, None, events);
    report("the host refuses Bob's shot", &run);
    assert!(!ON_HOST.with(std::cell::Cell::get), "premise: the host held Bob's shot");
    let (first, last) = HELD.with(std::cell::Cell::get);
    let (first, last) = (first.expect("premise: the guest never predicted Bob's shot"), last.unwrap());
    let recipes = *run.guest.world().resource::<ambition_hosted_world::GuestRecipeStats>();
    eprintln!("the guest held its refused shot from frame {first} to {last}: {recipes:?}");
    assert!(last - first <= LATENCY + 8, "the guest's refused shot lived {} frames, past the host's word on it", last - first);
    assert_eq!(recipes.refused_proposals, 1, "the guest did not retire its proposal once: {recipes:?}");
}

/// HP5's population proof: a real host shot the guest did not predict. At
/// frame 100 Alice fires on the host only, through the native projectile
/// writer (one second of flight). The guest builds the shot from the host's
/// recipe of its rows: one live shot with the host's `SimId`, its owner
/// Alice by identity, in the guest's room, on the host's shot's line within
/// the link's delay. When
/// the host's shot ends, the guest's is gone too. Run with a sleeping and
/// with a predicting guest.
#[test]
fn a_guest_builds_and_retires_a_host_shot_it_did_not_predict() {
    fn in_flight(host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        let (on_host, on_guest) = (shots(host), shots(guest));
        assert_eq!(on_host.len(), 1, "premise: the host does not hold one shot in flight: {on_host:?}");
        assert_eq!(on_guest.len(), 1, "the guest does not hold the host's shot: {on_guest:?} against {on_host:?}");
        let (host_shot, guest_shot) = (&on_host[0], &on_guest[0]);
        assert_eq!(guest_shot.0, host_shot.0, "the guest's shot is not the host's occurrence");
        assert!(host_shot.1.is_some(), "premise: the host's shot has no owner");
        assert_eq!(guest_shot.1, host_shot.1, "the guest's shot does not name the host's owner");
        assert!(guest_shot.3, "the guest's shot is in no live room");
        let (h, g) = (host_shot.2.expect("a host shot body"), guest_shot.2.expect("a guest shot body"));
        // The guest's rows are a link's delay old, and a predicting guest
        // steps the shot on from them: same line, within the delay's travel
        // (2 units a tick) of the host's.
        let delay_travel = 2.0 * (LATENCY as f32 + 12.0);
        assert!((h.y - g.y).abs() < 1e-3 && (h.x - g.x).abs() <= delay_travel, "the guest's shot is not on the host's: {g:?} against {h:?}");
        assert_eq!(guest.world().resource::<ambition_hosted_world::GuestRecipeStats>().built, 1, "the guest did not build the shot from its recipe once");
    }
    fn spent(host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        assert!(shots(host).is_empty(), "premise: the host's shot is still in flight");
        assert!(shots(guest).is_empty(), "the guest's shot outlived the host's: {:?}", shots(guest));
    }
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for predicts in [false, true] {
        let events = HostEvents {
            host_event: Some((100, alice_fires)),
            checked_at: Some((120, in_flight)),
            checked_again_at: Some((200, spent)),
            ..Default::default()
        };
        let run = run_with(still, still, predicts, None, events);
        report(if predicts { "Alice fires, predicting" } else { "Alice fires, asleep" }, &run);
        if predicts {
            assert_eq!(run.stats.not_corrected, 0, "a correction could not replay: {:?}", run.stats);
        }
    }
}


/// Each App's live shots at each frame's end, by `SimId`.
type ShotIds = Vec<(i32, Vec<String>, Vec<String>)>;

thread_local! {
    static SPAWNER_SHOTS: std::cell::RefCell<ShotIds> = const { std::cell::RefCell::new(Vec::new()) };
}

fn watch_shot_ids(frame: i32, host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
    let ids = |sim: &mut Platformer2dSimHarness| shots(sim).into_iter().map(|shot| shot.0).collect();
    let (on_host, on_guest) = (ids(host), ids(guest));
    SPAWNER_SHOTS.with(|frames| frames.borrow_mut().push((frame, on_host, on_guest)));
}

/// A robot of the player's kit, hostile, on the host only: it fires at Bob
/// on its own.
fn a_robot_beside_bob(host: &mut Platformer2dSimHarness) {
    let at = bob(host);
    host.spawn_enemy_character_at(
        "hp5_robot",
        "Robot",
        (at[0] - 160.0, at[1]),
        (14.0, 23.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Custom("player_robot".to_string()),
        "player_robot_v2",
    );
}

/// HP5: a non-subject spawner's issue on a predicting guest. A robot the host
/// stages beside Bob fires at him on its own. The guest builds the robot from
/// its spawn row and, predicting, simulates it with the room; its rows are
/// the host's. Measured before the change: the guest's own simulation of the
/// robot fired too, and the guest held its own shot beside the host's copy
/// (two bodies with one `SimId`), and shots the host never fired.
///
/// A body the guest mints for a spawner it does not predict is now taken out
/// at its birth, and the host's shots are built from their recipes, as on a
/// sleeping guest. At every frame's end the guest holds each shot once, and
/// each was the host's.
#[test]
fn a_guest_takes_a_non_subject_spawners_shots_from_the_host() {
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for predicts in [false, true] {
        SPAWNER_SHOTS.with(|frames| frames.borrow_mut().clear());
        let events = HostEvents { host_setup: Some(a_robot_beside_bob), watched: Some(watch_shot_ids), ..Default::default() };
        let run = run_with(still, still, predicts, None, events);
        report(if predicts { "a robot fires, predicting" } else { "a robot fires, asleep" }, &run);
        let recipes = *run.guest.world().resource::<ambition_hosted_world::GuestRecipeStats>();
        assert!(recipes.built > 0, "premise (predicting: {predicts}): the guest built no host shot: {recipes:?}");
        assert_eq!(recipes.withheld > 0, predicts, "the guest's own mints for the robot (predicting: {predicts}): {recipes:?}");
        SPAWNER_SHOTS.with(|frames| {
            let frames = frames.borrow();
            let fired: std::collections::BTreeSet<&String> = frames.iter().flat_map(|(_, on_host, _)| on_host).collect();
            for (frame, _, on_guest) in frames.iter() {
                let mut held = on_guest.clone();
                held.sort();
                held.dedup();
                assert_eq!(held.len(), on_guest.len(), "at frame {frame} the guest held a shot twice (predicting: {predicts}): {on_guest:?}");
                for id in on_guest {
                    assert!(fired.contains(id), "at frame {frame} the guest held {id}, which the host never fired (predicting: {predicts})");
                }
            }
        });
        assert_eq!(run.stats.not_corrected, 0, "a correction could not replay: {:?}", run.stats);
    }
}


/// Put Alice's body at `at`, at rest.
fn put_alice_at(sim: &mut Platformer2dSimHarness, at: ambition_platformer2d::engine_core::Vec2) {
    let world = sim.world_mut();
    let mut alice = world.query_filtered::<(
        ambition_platformer2d::engine_core::BodyClusterQueryData,
        &mut ambition_platformer2d::actor::MotionModel,
    ), bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>();
    let (mut clusters, mut model) = alice.single_mut(world).expect("Alice has a body");
    let mut clusters = clusters.as_clusters_mut();
    ambition_platformer2d::engine_core::movement::transit_body(
        &mut model,
        &mut clusters,
        at,
        ambition_platformer2d::engine_core::movement::TransitVelocity::Zero,
    );
}

/// Lay the lift in Bob's room with Alice above it. Bob stands beside it.
fn a_lift_under_alice(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    {
        let world = sim.world_mut();
        let mut rooms = world.query::<&mut MovingPlatformSet>();
        for mut set in rooms.iter_mut(world) {
            set.0.push(a_lift());
        }
    }
    let (x, y) = PLATFORM_AT;
    put_alice_at(sim, ambition_platformer2d::engine_core::Vec2::new(x, y - 40.0));
    sim.rebase_rollback_history().expect("the rollback history rebases over the lift");
}

/// HP4's foreign rider: Alice, not Bob, rides the lift in Bob's room, and
/// Bob stands beside it. On the guest Alice is the host's body: the guest
/// holds a proxy of her from the host's last row, a few ticks older than its
/// own tick. Measured before the change: the guest's lift sensed that proxy
/// as its rider, and the proxy fell off the lift as the lift rose ahead of
/// it. The lift's `ridden` differed from the host's at nearly every compare
/// once the lift turned back: 85 corrections, all on the platform set.
///
/// A body the guest does not predict is now an external occupant: a lift
/// does not sense it. The lifts such bodies ride are a forecast taken at each
/// import of the host's word, where their rows and the lift are of one tick.
/// The prediction starts before Alice lands, so the forecast is replaced
/// once, when she does: one correction, and none after it through the lift's
/// run.
#[test]
fn a_guest_takes_a_foreign_riders_lift_as_a_forecast() {
    use ambition_platformer2d::world::platforms::LiftStage;
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    let events = HostEvents { both_setup: Some(a_lift_under_alice), ..Default::default() };
    let mut run = run_with(still, still, true, None, events);
    report("Alice rides a lift beside Bob", &run);
    let s = run.stats;
    assert_ne!(platform_of(&mut run.host).lift_stage(), Some(LiftStage::Resting), "premise: Alice's weight did not send the lift");
    let (x, _) = PLATFORM_AT;
    assert!(run.on_host[0] > x + PLATFORM_SIZE.0 / 2.0 + 8.0, "premise: Bob stands on the lift: {:?}", run.on_host);
    assert_eq!(s.not_corrected, 0, "a difference could not replay: {s:?}");
    assert_eq!(s.corrected, 1, "the guest corrected more than Alice's landing: the lift's rider differed: {s:?}");
    assert!(run.settled.compared > 30, "the guest compared too few continuations: {:?}", run.settled);
}


const OWN_CARL: &str = "hp5_carl_own";

/// Bob as his seat's home body, and a puppy slug, Carl, beside him, on
/// both Apps.
fn bob_at_home_beside_carl(sim: &mut Platformer2dSimHarness) {
    let body = bob_entity(sim);
    sim.world_mut().entity_mut(body).insert(ambition_platformer2d::platformer::markers::PlayerEntity);
    let at = bob(sim);
    sim.spawn_enemy_character_at(
        OWN_CARL,
        "Carl",
        (at[0] - 30.0, at[1]),
        (12.0, 16.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
        "npc_puppy_slug",
    );
    sim.rebase_rollback_history().expect("the rollback history rebases over Carl");
}

thread_local! {
    /// Whether seat 1 possesses a body on the host and on the guest, at each
    /// frame's end.
    static OWN_POSSESSION: std::cell::RefCell<Vec<(i32, bool, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn watch_own_possession(frame: i32, host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::actors::control::possession::PossessionState;
    let possesses = |sim: &Platformer2dSimHarness| sim.world().resource::<PossessionState>().get(BOB).possessed.is_some();
    OWN_POSSESSION.with(|frames| frames.borrow_mut().push((frame, possesses(host), possesses(guest))));
}

/// HP5: a guest seat's own possession. Bob is his seat's home body, and his
/// own input holds Down+Interact beside Carl until he possesses him, then
/// presses it again to release him. Measured before the change, with a
/// predicting guest: the guest predicted the possession 5 frames before the
/// host's, then the host's row of the former assignment took it back for 8
/// frames, and the predicted release left a correction the guest could not
/// replay, then corrections with about 106 px of error.
///
/// The guest's own seat's possession is now the host's decision: the guest's
/// trigger proposes nothing for it (`PossessionDecidedElsewhere`), and the
/// guest admits the host's row for it as for any other seat. The guest takes
/// the possession and the release after the host does, once each; the
/// prediction follows the body the seat drives, from the host's continuation
/// of it, with no position error and no correction it cannot replay.
#[test]
fn a_guest_takes_its_own_seats_possession_from_the_host() {
    use ambition_platformer2d::characters::control::DrivingParticipant;
    use ambition_platformer2d::combat::components::FeatureId;
    use bevy::prelude::Entity;
    fn named(sim: &mut Platformer2dSimHarness, name: &str) -> Entity {
        let world = sim.world_mut();
        world.query::<(Entity, &FeatureId)>().iter(world).find(|(_, id)| id.0 == name).map(|(body, _)| body).expect("the body stands")
    }
    fn carl(sim: &mut Platformer2dSimHarness) -> Entity {
        named(sim, OWN_CARL)
    }
    // Bob by name: `bob_entity` is the body his seat drives, which is Carl
    // while he possesses him.
    fn home(sim: &mut Platformer2dSimHarness) -> Entity {
        named(sim, "ow1_bob")
    }
    fn driver(sim: &Platformer2dSimHarness, body: Entity) -> Option<PlayerSlot> {
        sim.world().get::<DrivingParticipant>(body).map(|driver| driver.0)
    }
    fn bob_possesses_and_releases(frame: i32) -> ControlFrame {
        let press = frame == 30 || frame == 172;
        let held = (30..160).contains(&frame) || (172..176).contains(&frame);
        ControlFrame { axis_y: if held { 1.0 } else { 0.0 }, buttons: ControlButtons::NONE.press_if(ControlButton::INTERACT, press).hold_if(ControlButton::INTERACT, held), ..Default::default() }
    }
    fn carl_is_driven(host: &mut Platformer2dSimHarness, guest: &mut Platformer2dSimHarness) {
        for (app, sim) in [("host", host), ("guest", guest)] {
            let (carl, bob) = (carl(sim), home(sim));
            assert_eq!(driver(sim, carl), Some(BOB), "on the {app}, seat 1 does not drive Carl");
            assert_eq!(driver(sim, bob), None, "on the {app}, Bob is still driven while he possesses Carl");
        }
    }
    let still: fn(i32) -> ControlFrame = |_| ControlFrame::default();
    for predicts in [false, true] {
        OWN_POSSESSION.with(|frames| frames.borrow_mut().clear());
        let events = HostEvents {
            both_setup: Some(bob_at_home_beside_carl),
            watched: Some(watch_own_possession),
            checked_at: Some((168, carl_is_driven)),
            ..Default::default()
        };
        let mut run = run_with(still, bob_possesses_and_releases, predicts, None, events);
        report(if predicts { "Bob possesses Carl, predicting" } else { "Bob possesses Carl, asleep" }, &run);
        for (app, sim) in [("host", &mut run.host), ("guest", &mut run.guest)] {
            let (carl, bob) = (carl(sim), home(sim));
            assert_eq!(driver(sim, bob), Some(BOB), "on the {app} (predicting: {predicts}), seat 1 does not drive Bob again");
            assert_eq!(driver(sim, carl), None, "on the {app} (predicting: {predicts}), Carl is still driven");
        }
        OWN_POSSESSION.with(|frames| {
            let frames = frames.borrow();
            let changes = |of: fn(&(i32, bool, bool)) -> bool| -> Vec<i32> {
                frames.windows(2).filter(|pair| of(&pair[0]) != of(&pair[1])).map(|pair| pair[1].0).collect()
            };
            let (host, guest) = (changes(|frame| frame.1), changes(|frame| frame.2));
            assert_eq!(host.len(), 2, "premise (predicting: {predicts}): the host did not possess and release once each: {host:?}");
            assert_eq!(guest.len(), 2, "the guest's possession changed other than once each way (predicting: {predicts}): {guest:?}");
            assert!(guest[0] >= host[0] && guest[1] >= host[1], "the guest changed its possession before the host (predicting: {predicts}): host {host:?}, guest {guest:?}");
        });
        if predicts {
            let s = run.stats;
            assert_eq!(s.not_corrected, 0, "a correction could not replay: {s:?}");
            assert_eq!(s.correction_sum, 0.0, "a correction moved the body: {s:?}");
            assert!(s.corrected <= 2, "the guest corrected more than once per handoff: {s:?}");
        }
    }
}
