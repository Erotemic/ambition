//! SIMULATION-ISLANDS, production: the hosted world's room rollback host
//! (`ambition_hosted_world::room_rollback`).
//!
//! Alice (the host's seat 0) leaves for the hub; Bob, a guest at seat 1,
//! stays in `switch_lab`. Bob's stamped inputs reach the host [`LATENCY`]
//! frames after the tick they name. With `RewindsGuestRooms` the host
//! predicts them and rewinds Bob's room when one arrives different; the run
//! must end where the run with his inputs on time ends. The control is the
//! same late run without it: each input drives his seat when it arrives.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use std::collections::{BTreeMap, VecDeque};

use ambition_app::Platformer2dSimHarness;
use ambition_hosted_world::bevy_replicon::prelude::{ClientId, FromClient, RepliconPlugins, ServerPlugin};
use ambition_hosted_world::{GuestInput, GuestSeat, HostedRole, HostedWorldPlugin, RewindsGuestRooms, RoomRollbackStats};
use ambition_platformer2d::characters::control::PlayerSlot;
use ambition_platformer2d::engine_core::{ConfirmedFrameBoundary, ControlFrame};
use ambition_platformer2d::platformer::sim_id::SimId;
use bevy::prelude::{Messages, PluginGroup as _, PostUpdate};

use crate::common::fixed_60hz_room_options;
use crate::hosted_world::{alice_fights, alice_leaves, alice_on_the_hub_door, bobs, bodies, LATENCY};
use crate::two_players_two_live_rooms::{bob_beside_alice, where_they_are, ROOM};

/// Frames after the rooms part.
const FRAMES: i32 = 150;

/// When Bob's input reaches the host.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arrival {
    OnTime,
    Late,
}

struct Run {
    ending: BTreeMap<SimId, [f32; 5]>,
    stats: RoomRollbackStats,
    apart: bool,
    /// The most ticks the published boundary trailed the live tick, and the
    /// rewinds that replayed from a tick it had already confirmed.
    widest_lag: i32,
    rewound_confirmed: u32,
}

/// Where Alice plays while Bob's inputs arrive.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alice {
    /// In the hub, standing: Bob's room holds only guests.
    Apart,
    /// Beside Bob, fighting: his room holds a host seat.
    Beside,
}

fn boot_host(room: &str) -> Platformer2dSimHarness {
    boot_host_with(fixed_60hz_room_options(room))
}

fn boot_host_with(options: ambition_app::Platformer2dSimHarnessOptions) -> Platformer2dSimHarness {
    Platformer2dSimHarness::build(options, |app, options| {
        ambition_app::rl_sim::ambition_sim_composition(app, options)?;
        app.add_plugins((RepliconPlugins.set(ServerPlugin::new(PostUpdate)), HostedWorldPlugin { role: HostedRole::Host }));
        app.finish();
        app.cleanup();
        Ok(())
    })
    .expect("the room boots")
}

pub(crate) fn host_with_rooms(alice: Alice) -> (Platformer2dSimHarness, bool) {
    host_with_rooms_from(boot_host(ROOM), alice)
}

fn host_with_rooms_from(mut host: Platformer2dSimHarness, alice: Alice) -> (Platformer2dSimHarness, bool) {
    bob_beside_alice(&mut host, ROOM, Some(PlayerSlot(1)));
    if alice == Alice::Apart {
        alice_on_the_hub_door(&mut host);
        for frame in 1..=60 {
            host.drive_seat(0, alice_leaves(frame));
            host.drive_seat(1, ControlFrame::default());
            host.app_mut().update();
        }
    }
    let (hub, lab) = where_they_are(&mut host);
    let apart = hub.is_some() && lab.flatten().is_some() && hub != lab.flatten();
    (host, apart)
}

fn run(alice: Alice, arrival: Arrival, rewinds: bool) -> Run {
    let (mut host, apart) = host_with_rooms(alice);
    let client = host.world_mut().spawn(GuestSeat(PlayerSlot(1))).id();
    if rewinds {
        host.world_mut().insert_resource(RewindsGuestRooms);
    }
    let rewinds_on = rewinds;
    let (mut confirmed, mut widest_lag, mut rewound_confirmed) = (i32::MIN, 0, 0);
    let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
    let deliver = |host: &mut Platformer2dSimHarness, input: GuestInput| {
        host.world_mut()
            .resource_mut::<Messages<FromClient<GuestInput>>>()
            .write(FromClient { client_id: ClientId::Client(client), message: input });
    };
    for frame in 1..=FRAMES {
        let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
        in_flight.push_back((frame, GuestInput { sequence: tick, tick, frame: bobs(frame) }));
        let due = match arrival {
            Arrival::OnTime => frame,
            Arrival::Late => frame - LATENCY,
        };
        while in_flight.front().is_some_and(|(sent, _)| *sent <= due) {
            let (_, input) = in_flight.pop_front().expect("checked");
            deliver(&mut host, input);
        }
        host.drive_seat(0, if alice == Alice::Beside { alice_fights(frame) } else { ControlFrame::default() });
        let rewinds = host.world().get_resource::<RoomRollbackStats>().map_or(0, |stats| stats.rewinds);
        host.app_mut().update();
        let stats = host.world().get_resource::<RoomRollbackStats>().copied().unwrap_or_default();
        if stats.rewinds > rewinds && stats.last_rewound_from.is_some_and(|from| from as i32 <= confirmed) {
            rewound_confirmed += 1;
        }
        if rewinds_on {
            let boundary = *host.world().get_resource::<ConfirmedFrameBoundary>().expect("a host that rewinds publishes a boundary");
            widest_lag = widest_lag.max(boundary.current - boundary.confirmed);
            confirmed = confirmed.max(boundary.confirmed);
        }
    }
    // The last inputs arrive after the last frame; one more frame takes them
    // in, on time and late alike.
    for (_, input) in in_flight.drain(..) {
        deliver(&mut host, input);
    }
    host.drive_seat(0, ControlFrame::default());
    host.app_mut().update();
    let stats = host.world().get_resource::<RoomRollbackStats>().copied().unwrap_or_default();
    Run { ending: bodies(&mut host, None), stats, apart, widest_lag, rewound_confirmed }
}

fn differing(expected: &BTreeMap<SimId, [f32; 5]>, got: &BTreeMap<SimId, [f32; 5]>) -> Vec<String> {
    expected
        .iter()
        .filter(|(id, state)| got.get(*id) != Some(*state))
        .map(|(id, state)| format!("{id:?}: on time {state:?}, late {:?}", got.get(id)))
        .collect()
}

/// One scene's three runs: on time, late with rewinds, late applied on
/// arrival. Returns the late run's stats and the bodies each late run gets
/// wrong.
fn scene(alice: Alice) -> (Run, Run, Vec<String>, Vec<String>) {
    let on_time = run(alice, Arrival::OnTime, true);
    let late = run(alice, Arrival::Late, true);
    let control = run(alice, Arrival::Late, false);
    let wrong = differing(&on_time.ending, &late.ending);
    let control_wrong = differing(&on_time.ending, &control.ending);
    println!(
        "[room rollback host] {}: rewinds {}, ticks replayed {}, not rewound {}; {} of {} bodies differ from on time (control: {}); on time rewinds {}",
        if alice == Alice::Apart { "Alice in the hub" } else { "Alice beside Bob" },
        late.stats.rewinds,
        late.stats.replayed,
        late.stats.not_rewound,
        wrong.len(),
        on_time.ending.len(),
        control_wrong.len(),
        on_time.stats.rewinds
    );
    println!(
        "[room rollback host]   the boundary trailed the live tick by at most {} on time and {} late; rewinds from a confirmed tick: {} and {}",
        on_time.widest_lag, late.widest_lag, on_time.rewound_confirmed, late.rewound_confirmed
    );
    for line in wrong.iter().take(4) {
        println!("[room rollback host]   {line}");
    }
    assert_eq!(on_time.stats.rewinds, 0, "premise: inputs on time rewind nothing");
    assert!(late.stats.rewinds > 0, "premise: the late inputs were rewound for");
    // The live tick waits for the input after it; late inputs hold the line
    // back by their lateness, and no rewind reopens a tick it confirmed.
    assert_eq!(on_time.widest_lag, 1, "inputs stamped for the next tick confirm every tick before it");
    assert!(late.widest_lag > 1, "premise: late inputs hold the confirmed line back");
    assert_eq!(late.rewound_confirmed, 0, "a rewind replayed a tick the host had published as confirmed");
    (on_time, late, wrong, control_wrong)
}

/// A host that rewinds a guest's room ends where the host that had the
/// guest's inputs on time ends, while the host's player plays in another
/// room; without it the late inputs move Bob elsewhere.
#[test]
fn a_guests_late_input_rewinds_only_its_room_on_the_host() {
    let (on_time, late, wrong, control_wrong) = scene(Alice::Apart);
    assert!(on_time.apart && late.apart, "premise: Alice and Bob are in two rooms");
    assert!(wrong.is_empty(), "the rewinding host does not end where the on-time host ends: {wrong:?}");
    assert!(!control_wrong.is_empty(), "the control: late inputs applied on arrival ended where on-time ones do");
}

/// The same with the host's player in the guest's room, fighting: the replay
/// gives her seat what her devices gave each tick, and the room ends where
/// the on-time run ends.
#[test]
fn a_guests_late_input_rewinds_a_room_the_host_shares() {
    let (on_time, _, wrong, control_wrong) = scene(Alice::Beside);
    assert!(!on_time.apart, "premise: Alice and Bob share a room");
    assert!(wrong.is_empty(), "the rewinding host does not end where the on-time host ends: {wrong:?}");
    assert!(!control_wrong.is_empty(), "the control: late inputs applied on arrival ended where on-time ones do");
}


/// Two guest rooms receive their changed past input in the same host update.
#[test]
fn two_guest_rooms_keep_their_histories_when_both_rewind() {
    let run = |late: bool| {
        let (mut host, apart) = host_with_rooms(Alice::Apart);
        assert!(apart);
        host.world_mut().insert_resource(RewindsGuestRooms);
        let clients = [0, 1].map(|seat| host.world_mut().spawn(GuestSeat(PlayerSlot(seat))).id());
        let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 2;
        for frame in 1..=12 {
            if frame == if late { 6 } else { 2 } {
                for (seat, client) in clients.iter().enumerate() {
                    host.world_mut().write_message(FromClient {
                        client_id: ClientId::Client(*client),
                        message: GuestInput { sequence: tick, tick, frame: ControlFrame {
                            axis_x: if seat == 0 { 1.0 } else { -1.0 },
                            ..Default::default()
                        } },
                    });
                }
            }
            host.app_mut().update();
        }
        (bodies(&mut host, None), *host.world().resource::<RoomRollbackStats>())
    };
    let (on_time, normal_stats) = run(false);
    let (late, stats) = run(true);
    assert_eq!(normal_stats.rewinds, 0);
    assert_eq!(stats.rewinds, 2, "each guest room has its own saved tick");
    assert_eq!(stats.not_rewound, 0);
    assert!(differing(&on_time, &late).is_empty(), "both rooms must reach the on-time result");
}

/// A corrected completion retracts only its room's pending release.
#[test]
fn a_room_replay_retracts_its_music_release_and_preserves_the_other_room() {
    use ambition_platformer2d::encounter::{
        Encounter, EncounterCommand, EncounterCommandKind, EncounterLifecycle,
        EncounterLifecycleSet, EncounterParticipants, EncounterRelease, EncounterReleaseReason,
    };
    use ambition_platformer2d::platformer::lifecycle::{
        live_session_scope, InRoomInstance, RoomReplay, SessionScopedEntity,
    };
    use ambition_platformer2d::platformer::schedule::{GameplaySimulationRoot, PlayerInputSet, SimScheduleExt};
    use ambition_platformer2d::characters::control::SlotControls;
    use ambition_platformer2d::time::SimTick;
    use bevy::ecs::message::MessageCursor;
    use bevy::prelude::*;

    #[derive(Resource)]
    struct CompleteAt(u64);
    fn complete(
        at: Res<CompleteAt>, tick: Res<SimTick>, controls: Res<SlotControls>,
        replay: Option<Res<RoomReplay>>, encounters: Query<(&Encounter, &InRoomInstance)>,
        mut commands: MessageWriter<EncounterCommand>,
    ) {
        if tick.0 != at.0 { return; }
        for (encounter, room) in &encounters {
            if !encounter.id.starts_with("music_release_")
                || replay.as_ref().is_some_and(|replay| !replay.allows(Some(room.0)))
                || (encounter.id == "music_release_a" && controls.get(PlayerSlot(0)).axis_x != 0.0)
            {
                continue;
            }
            commands.write(EncounterCommand::new(&encounter.id, EncounterCommandKind::Complete).in_room(Some(room.0)));
        }
    }

    let (mut host, apart) = host_with_rooms(Alice::Apart);
    assert!(apart);
    let (first, second) = where_they_are(&mut host);
    let rooms = [first.unwrap(), second.flatten().unwrap()];
    let session = live_session_scope(host.world()).unwrap();
    let sources = ["music_release_a", "music_release_b"].map(SimId::encounter);
    for ((name, source), room) in ["music_release_a", "music_release_b"].into_iter().zip(&sources).zip(rooms) {
        let mut lifecycle = EncounterLifecycle::default();
        lifecycle.reduce(0.0, [&EncounterCommandKind::Start], &EncounterParticipants::default(), None);
        host.world_mut().spawn((Encounter::new(name), lifecycle, source.clone(), InRoomInstance(room), SessionScopedEntity(session)));
    }
    host.world_mut().insert_resource(RewindsGuestRooms);
    let client = host.world_mut().spawn(GuestSeat(PlayerSlot(0))).id();
    let tick = host.world().resource::<SimTick>().0 + 2;
    host.world_mut().insert_resource(CompleteAt(tick));
    let sim = host.app_mut().sim_schedule();
    host.app_mut().add_systems(sim, complete.in_set(GameplaySimulationRoot)
        .after(PlayerInputSet::Device).before(EncounterLifecycleSet));
    let mut reader = MessageCursor::<EncounterRelease>::default();
    for _ in 0..5 { host.app_mut().update(); }
    assert_eq!(reader.read(host.world().resource::<Messages<EncounterRelease>>()).count(), 0,
        "predicted completions must wait for confirmation");

    let send = |host: &mut Platformer2dSimHarness, tick| {
        host.world_mut().write_message(FromClient {
            client_id: ClientId::Client(client),
            message: GuestInput { sequence: tick, tick, frame: ControlFrame { axis_x: 1.0, ..Default::default() } },
        });
    };
    let live = EncounterRelease {
        source: SimId::encounter("music_release_live"), session, room: Some(rooms[1]),
        attempt: 7, tick: tick - 1, reason: EncounterReleaseReason::Failed,
    };
    host.world_mut().write_message(live.clone());
    send(&mut host, tick);
    host.app_mut().update();
    assert_eq!(host.world().resource::<RoomRollbackStats>().rewinds, 1);
    assert_eq!(reader.read(host.world().resource::<Messages<EncounterRelease>>()).cloned().collect::<Vec<_>>(), [live],
        "the live stream and its reader must survive replay");
    let next = host.world().resource::<SimTick>().0 + 1;
    send(&mut host, next);
    let mut released = Vec::new();
    for _ in 0..3 {
        host.app_mut().update();
        released.extend(reader.read(host.world().resource::<Messages<EncounterRelease>>()).cloned());
    }
    assert_eq!(released, [EncounterRelease {
        source: sources[1].clone(), session, room: Some(rooms[1]), attempt: 1, tick,
        reason: EncounterReleaseReason::Completed,
    }]);
}

/// A pending heal in the other room must survive a guest room's replay.
#[test]
fn a_room_rewind_preserves_another_rooms_pending_heal() {
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::damage::healing::BodyHealRequested;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::characters::actor::Health;
    let (mut host, apart) = host_with_rooms(Alice::Apart);
    assert!(apart);
    host.world_mut().insert_resource(RewindsGuestRooms);
    let client = host.world_mut().spawn(GuestSeat(PlayerSlot(0))).id();
    for _ in 0..8 {
        host.app_mut().update();
    }
    let bob = {
        let world = host.world_mut();
        world.query::<(bevy::prelude::Entity, &FeatureId)>().iter(world)
            .find(|(_, id)| id.0 == "ow1_bob").unwrap().0
    };
    host.world_mut().entity_mut(bob).insert(BodyHealth::new(Health { current: 1, max: 10, invulnerable: Default::default() }));
    host.world_mut().write_message(BodyHealRequested::new(3, bob));
    let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 - 3;
    host.world_mut().write_message(FromClient {
        client_id: ClientId::Client(client),
        message: GuestInput { sequence: tick, tick, frame: ControlFrame { axis_x: 1.0, ..Default::default() } },
    });
    host.app_mut().update();
    assert_eq!(host.world().resource::<RoomRollbackStats>().rewinds, 1);
    assert_eq!(host.world().get::<BodyHealth>(bob).unwrap().current(), 4);
    host.world_mut().write_message(BodyHealRequested::new(3, bob));
    let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 - 2;
    host.world_mut().write_message(FromClient {
        client_id: ClientId::Client(client),
        message: GuestInput { sequence: tick, tick, frame: ControlFrame { axis_x: -1.0, ..Default::default() } },
    });
    host.app_mut().update();
    assert_eq!(host.world().resource::<RoomRollbackStats>().rewinds, 2);
    assert_eq!(host.world().get::<BodyHealth>(bob).unwrap().current(), 7,
        "restoring a stream must also preserve its reader's cursor");
}

/// The other room's narrative takes one normal step, with no replay steps.
#[test]
fn a_guest_room_replay_does_not_advance_or_close_another_rooms_narrative() {
    use ambition_platformer2d::conversation::{ActiveConversation, LiveConversation};
    use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneBeat, CutsceneRuntime, CutsceneScript};
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::engine_core::{AabbExt as _, BodyKinematics};
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    let run = |late: bool, queued: bool| {
        let (mut host, apart) = host_with_rooms(Alice::Beside);
        assert!(!apart);
        let bob = {
            let world = host.world_mut();
            world.query::<(bevy::prelude::Entity, &FeatureId)>().iter(world)
                .find(|(_, id)| id.0 == "ow1_bob").unwrap().0
        };
        let room = host.world().get::<InRoomInstance>(bob).unwrap().0;
        let pos = host.world().get::<BodyKinematics>(bob).unwrap().aabb().center();
        host.spawn_enemy_character_at("review_initiator", "Initiator", (pos.x, pos.y), (12.0, 16.0),
            ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive, "sandbag_infinite");
        host.spawn_enemy_character_at("review_talker", "Talker", (pos.x + 8.0, pos.y), (12.0, 16.0),
            ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive, "sandbag_infinite");
        for _ in 0..4 { host.app_mut().update(); }
        let bob = {
            let world = host.world_mut();
            world.query::<(bevy::prelude::Entity, &FeatureId)>().iter(world)
                .find(|(_, id)| id.0 == "review_initiator").unwrap().0
        };
        let talker = {
            let world = host.world_mut();
            world.query::<(bevy::prelude::Entity, &FeatureId)>().iter(world)
                .find(|(_, id)| id.0 == "review_talker").unwrap().0
        };
        alice_on_the_hub_door(&mut host);
        for frame in 1..=60 {
            host.drive_seat(0, alice_leaves(frame));
            host.drive_seat(1, ControlFrame::default());
            host.app_mut().update();
        }
        let (alice_room, bob_room) = where_they_are(&mut host);
        assert_ne!(alice_room, bob_room.flatten());
        host.world_mut().insert_resource(RewindsGuestRooms);
        let client = host.world_mut().spawn(GuestSeat(PlayerSlot(0))).id();
        for _ in 0..8 { host.app_mut().update(); }
        for body in [bob, talker] {
            assert!(host.world().get::<ambition_platformer2d::engine_core::CenteredAabb>(body).is_some(), "a conversation member needs its footprint");
        }
        host.world_mut().resource_mut::<ActiveConversation>().open(LiveConversation::for_test(
            Some(bob), Some(talker), "review_room_b", ambition_platformer2d::input::InputOwner::AllParticipants,
        ));
        let conversation = host.world().resource::<ActiveConversation>().clone();
        let script = CutsceneScript::new("review_room_b", vec![
            CutsceneBeat::Wait { seconds: 0.05 },
            CutsceneBeat::SetFlag { id: "review_room_b_advanced".into(), on: true },
            CutsceneBeat::Wait { seconds: 10.0 },
        ]);
        if queued {
            host.world_mut().resource_mut::<ambition_platformer2d::cutscene::CutsceneLibrary>().insert(script);
            host.world_mut().resource_mut::<ambition_platformer2d::cutscene::CutsceneTriggerQueue>()
                .request_in("review_room_b", room.ordinal());
        } else {
            host.world_mut().insert_resource(ActiveCutscene::playing(CutsceneRuntime::new(script), Some(room.ordinal())));
        }
        if late {
            let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 - 3;
            host.world_mut().write_message(FromClient {
                client_id: ClientId::Client(client),
                message: GuestInput { sequence: tick, tick, frame: ControlFrame { axis_x: 1.0, ..Default::default() } },
            });
        }
        host.app_mut().update();
        assert_eq!(*host.world().resource::<ActiveConversation>(), conversation,
            "the other room's conversation must keep its members and authority (late={late})");
        let scene = &host.world().resource::<ActiveCutscene>().iter().next().unwrap().runtime;
        let flag = host.world().resource::<ambition_platformer2d::session::AmbitionGameSave>().data().flag("review_room_b_advanced");
        ((scene.beat_index, scene.elapsed, flag), host.world().resource::<RoomRollbackStats>().rewinds)
    };
    for queued in [false, true] {
        let (normal, no_rewinds) = run(false, queued);
        let (replayed, rewinds) = run(true, queued);
        assert_eq!(no_rewinds, 0);
        assert_eq!(rewinds, 1);
        assert!(normal.1 > 0.0 && !normal.2, "the scene advances one normal tick");
        assert_eq!(replayed, normal, "a foreign room's replay must not advance dialogue or story effects (queued={queued})");
    }
}

/// A new connection starts its own input history on a reused seat.
#[test]
fn a_reconnected_guest_joins_without_the_previous_owners_held_input() {
    use ambition_platformer2d::characters::control::SlotControls;
    use ambition_platformer2d::session::participants::SessionParticipants;
    use ambition_platformer2d::platformer::lifecycle::session_world_component;
    let mut host = boot_host("central_hub_complex");
    crate::a_second_seat_joins_the_session::join(&mut host, 240).expect("seat 1 joins");
    host.drive_seat(1, ControlFrame::default());
    for _ in 0..3 { host.app_mut().update(); }
    host.world_mut().insert_resource(RewindsGuestRooms);
    let old = host.world_mut().spawn(GuestSeat(PlayerSlot(1))).id();
    host.app_mut().update();
    let send = |host: &mut Platformer2dSimHarness, client, sequence, frame| {
        let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
        host.world_mut().write_message(FromClient {
            client_id: ClientId::Client(client), message: GuestInput { sequence, tick, frame },
        });
    };
    send(&mut host, old, 200, ControlFrame { axis_x: 1.0, ..Default::default() });
    host.app_mut().update();
    assert_eq!(host.world().resource::<SlotControls>().get(PlayerSlot(1)).axis_x, 1.0);
    host.world_mut().despawn(old);
    for _ in 0..5 { host.app_mut().update(); }
    assert!(!session_world_component::<SessionParticipants>(host.world()).unwrap().contains(PlayerSlot(1)));
    assert_eq!(host.world().resource::<SlotControls>().get(PlayerSlot(1)).axis_x, 0.0);
    let new = host.world_mut().spawn(GuestSeat(PlayerSlot(1))).id();
    assert_ne!(old, new);
    host.app_mut().update();
    send(&mut host, new, 1, ControlFrame { start_pressed: true, ..Default::default() });
    for _ in 0..30 { host.app_mut().update(); }
    assert!(session_world_component::<SessionParticipants>(host.world()).unwrap().contains(PlayerSlot(1)),
        "the new owner's sequence and join press must be accepted");
    assert_eq!(host.world().resource::<SlotControls>().get(PlayerSlot(1)).axis_x, 0.0);
}

/// A UDP relay on loopback that holds each datagram `delay` before passing
/// it on, both ways: a guest joins the relay's address and the host answers
/// through it, so the link has a round trip of twice `delay`.
struct Relay {
    address: std::net::SocketAddr,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Relay {
    fn to(host: std::net::SocketAddr, delay: std::time::Duration) -> Relay {
        use std::net::UdpSocket;
        use std::sync::atomic::Ordering;
        use std::time::Instant;
        let front = UdpSocket::bind("127.0.0.1:0").expect("the relay's guest side binds");
        let back = UdpSocket::bind("127.0.0.1:0").expect("the relay's host side binds");
        front.set_nonblocking(true).expect("nonblocking");
        back.set_nonblocking(true).expect("nonblocking");
        let address = front.local_addr().expect("an address");
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopping = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut guest = None;
            let mut up: VecDeque<(Instant, Vec<u8>)> = VecDeque::new();
            let mut down: VecDeque<(Instant, Vec<u8>)> = VecDeque::new();
            let mut buffer = [0u8; 2048];
            while !stopping.load(Ordering::Relaxed) {
                while let Ok((size, from)) = front.recv_from(&mut buffer) {
                    guest = Some(from);
                    up.push_back((Instant::now() + delay, buffer[..size].to_vec()));
                }
                while let Ok((size, _)) = back.recv_from(&mut buffer) {
                    down.push_back((Instant::now() + delay, buffer[..size].to_vec()));
                }
                let now = Instant::now();
                while up.front().is_some_and(|(due, _)| *due <= now) {
                    let (_, packet) = up.pop_front().expect("checked");
                    let _ = back.send_to(&packet, host);
                }
                while let Some(guest) = guest.filter(|_| down.front().is_some_and(|(due, _)| *due <= now)) {
                    let (_, packet) = down.pop_front().expect("checked");
                    let _ = front.send_to(&packet, guest);
                }
                std::thread::sleep(std::time::Duration::from_micros(100));
            }
        });
        Relay { address, stop, thread: Some(thread) }
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The host and guest Apps of a run over a real link.
fn boot_over_udp(room: &str, role: HostedRole) -> Platformer2dSimHarness {
    Platformer2dSimHarness::build(fixed_60hz_room_options(room), |app, options| {
        ambition_app::rl_sim::ambition_sim_composition(app, options)?;
        app.add_plugins((
            RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
            ambition_hosted_world::udp::RepliconRenetPlugins,
            HostedWorldPlugin { role },
        ));
        app.finish();
        app.cleanup();
        Ok(())
    })
    .expect("the room boots")
}

/// What one paced run over a real link measured.
struct LinkRun {
    stats: RoomRollbackStats,
    /// Host update times of frames with no rewind and with one, in ms.
    plain: Vec<f64>,
    rewound: Vec<f64>,
    bob_moved: bool,
    /// The guest's run-ahead at the end, in ticks.
    lead: Option<u64>,
    /// Frames after which the host's boundary was fully confirmed.
    confirmed_frames: u32,
}

/// The guest drives Bob over UDP through a relay of `delay` each way, both
/// Apps paced at 60 Hz of wall time; the host predicts Bob and rewinds his
/// room when his stamped input arrives and differs.
fn over_a_real_link(alice: Alice, delay: std::time::Duration) -> LinkRun {
    use ambition_hosted_world::bevy_replicon::prelude::{ClientState, ConnectedClient};
    use ambition_hosted_world::udp;
    use std::time::{Duration, Instant};
    let bob = PlayerSlot(1);
    let mut host = boot_over_udp(ROOM, HostedRole::Host);
    bob_beside_alice(&mut host, ROOM, Some(bob));
    if alice == Alice::Apart {
        alice_on_the_hub_door(&mut host);
        for frame in 1..=60 {
            host.drive_seat(0, alice_leaves(frame));
            host.drive_seat(1, ControlFrame::default());
            host.app_mut().update();
        }
    }
    host.world_mut().insert_resource(RewindsGuestRooms);
    let mut guest = boot_over_udp(ROOM, HostedRole::Guest);
    bob_beside_alice(&mut guest, ROOM, Some(bob));
    crate::hosted_world::simulate_nothing(&mut guest);
    guest.world_mut().insert_resource(ambition_hosted_world::LocalSeat(bob));

    let socket = std::net::UdpSocket::bind("127.0.0.1:0").expect("the host binds");
    let bound = socket.local_addr().expect("an address");
    let relay = Relay::to(bound, delay);
    udp::host_on(host.world_mut(), socket, vec![relay.address], 1).expect("the host opens its socket");
    udp::join(guest.world_mut(), relay.address, 1).expect("the guest opens its socket");
    let step = Duration::from_secs_f64(1.0 / 60.0);
    let mut connected = false;
    for _ in 0..600 {
        let started = Instant::now();
        host.drive_seat(0, ControlFrame::default());
        host.app_mut().update();
        guest.app_mut().update();
        if *guest.world().resource::<bevy::state::state::State<ClientState>>() == ClientState::Connected {
            connected = true;
            break;
        }
        std::thread::sleep(step.saturating_sub(started.elapsed()));
    }
    assert!(connected, "the guest joined the host through the relay within 600 frames");
    let client = {
        let world = host.world_mut();
        world.query_filtered::<bevy::prelude::Entity, bevy::prelude::With<ConnectedClient>>().single(world).expect("one guest")
    };
    host.world_mut().entity_mut(client).insert(GuestSeat(bob));
    let bob_at = |host: &mut Platformer2dSimHarness| {
        let world = host.world_mut();
        world
            .query::<(&ambition_platformer2d::characters::control::DrivingParticipant, &ambition_platformer2d::engine_core::BodyKinematics)>()
            .iter(world)
            .find(|(driver, _)| driver.0 == bob)
            .map(|(_, body)| body.pos)
    };
    let start = bob_at(&mut host);
    let mut plain = Vec::new();
    let mut rewound = Vec::new();
    let mut confirmed_frames = 0;
    for frame in 1..=600 {
        let started = Instant::now();
        guest.drive_seat(1, bobs(frame));
        guest.app_mut().update();
        host.drive_seat(0, if alice == Alice::Beside { alice_fights(frame) } else { ControlFrame::default() });
        let before = host.world().get_resource::<RoomRollbackStats>().copied().unwrap_or_default();
        let update = Instant::now();
        host.app_mut().update();
        let ms = update.elapsed().as_secs_f64() * 1e3;
        let after = host.world().get_resource::<RoomRollbackStats>().copied().unwrap_or_default();
        if after.rewinds > before.rewinds { rewound.push(ms) } else { plain.push(ms) }
        if host.world().get_resource::<ConfirmedFrameBoundary>().is_some_and(ConfirmedFrameBoundary::fully_confirmed) {
            confirmed_frames += 1;
        }
        std::thread::sleep(step.saturating_sub(started.elapsed()));
    }
    let stats = host.world().get_resource::<RoomRollbackStats>().copied().unwrap_or_default();
    let bob_moved = bob_at(&mut host) != start;
    let lead = ambition_hosted_world::guest_run_ahead(guest.world());
    drop(relay);
    LinkRun { stats, plain, rewound, bob_moved, lead, confirmed_frames }
}

fn spread(times: &[f64]) -> String {
    if times.is_empty() {
        return "none".into();
    }
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    let mean = sorted.iter().sum::<f64>() / sorted.len() as f64;
    format!("{} frames, mean {mean:.2}, p50 {:.2}, p95 {:.2}, max {:.2} ms", sorted.len(), at(0.5), at(0.95), at(1.0))
}

/// SIMULATION-ISLANDS: what a room rewind costs over a real link. The guest
/// drives Bob over UDP through a relay that delays each datagram, both Apps
/// paced at 60 Hz of wall time, and the host's update is timed on the frames
/// that rewind and on the frames that do not. Run it in release for the
/// cost a player pays; a debug build measures the debug build. The guest
/// runs ahead (`input_clock`): once its lead settles its inputs arrive
/// before the ticks they name, so the rewinds left are the ones before it
/// settled and the link's jitter. The lateness is read from the ticks a
/// rewind replays: renet's own round trip is timed on the App's clock, which
/// the harness steps, not on the wall.
#[test]
#[ignore = "a measurement over wall-clock time: run with --ignored --nocapture, in release for the cost"]
fn a_guests_room_rewinds_over_a_real_link() {
    let profile = if cfg!(debug_assertions) { "debug" } else { "release" };
    for alice in [Alice::Apart, Alice::Beside] {
        for one_way in [0, 25, 50] {
            let run = over_a_real_link(alice, std::time::Duration::from_millis(one_way));
            let per_rewind = f64::from(run.stats.replayed) / f64::from(run.stats.rewinds.max(1));
            println!(
                "[room rewind over udp] {profile}, {}, {one_way} ms each way: guest run-ahead {:?} ticks; boundary fully confirmed after {} of 600 frames; rewinds {}, ticks replayed {} ({per_rewind:.1} a rewind), not rewound {}; host update without a rewind: {}; with one: {}",
                if alice == Alice::Apart { "Alice in the hub" } else { "Alice beside Bob" },
                run.lead,
                run.confirmed_frames,
                run.stats.rewinds,
                run.stats.replayed,
                run.stats.not_rewound,
                spread(&run.plain),
                spread(&run.rewound),
            );
            assert!(run.bob_moved, "premise: the guest's input moved Bob on the host");
        }
    }
}

/// A door of `room` that leads to neither `room` nor any of `not`: its
/// centre and the room it reaches.
fn door_elsewhere(sim: &mut Platformer2dSimHarness, room: &str, not: &[&str]) -> ((f32, f32), String) {
    use ambition_platformer2d::engine_core::AabbExt as _;
    let world = sim.world_mut();
    let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world::rooms::RoomSet,
    >(world)
    .expect("the session keeps its room set");
    let definition = rooms.definition_by_id(room).expect("the room is authored");
    rooms
        .spec(&definition)
        .loading_zones
        .iter()
        .filter(|zone| zone.activation == ambition_platformer2d::world::rooms::LoadingZoneActivation::Door)
        .find_map(|zone| {
            let to = rooms
                .transition_for_player(&definition, zone.aabb, ambition_platformer2d::engine_core::Vec2::ZERO, true)
                .map(|transition| transition.target.id().to_string())?;
            (to != room && !not.contains(&to.as_str())).then(|| ((zone.aabb.center().x, zone.aabb.center().y), to))
        })
        .unwrap_or_else(|| panic!("'{room}' has no door to a third room"))
}

fn a_crossing_is_pending(host: &Platformer2dSimHarness) -> bool {
    host.world()
        .resource::<ambition_platformer2d::session::lifecycle_commit::PendingLifecycleCommit>()
        .peek()
        .is_some()
}

/// ISL-3a: a crossing's footprint is its own rooms. Alice (the host's seat)
/// leaves the hub through a door to a third room while Bob's late inputs keep
/// arriving in `switch_lab`, which the crossing does not touch. Bob's room
/// rewinds through the whole crossing and ends where the run with his inputs
/// on time ends. Before, any crossing refused every room's rewind and dropped
/// every room's history, so Bob's turn applied late. An armed two-seat
/// recorder records through the crossing's cut what the on-time host records
/// (IN1).
#[test]
fn an_unrelated_room_rewinds_while_another_room_crosses() {
    let run = |arrival: Arrival| {
        let (mut host, apart) = host_with_rooms(Alice::Apart);
        assert!(apart, "premise: Alice and Bob are in two rooms");
        let (hub, lab) = where_they_are(&mut host);
        let lab = lab.flatten().expect("Bob is in his room");
        let (door, _) = door_elsewhere(&mut host, "central_hub_complex", &[ROOM]);
        host.teleport_player(door);
        let client = host.world_mut().spawn(GuestSeat(PlayerSlot(1))).id();
        host.world_mut().insert_resource(RewindsGuestRooms);
        host.world_mut().resource_mut::<ambition_platformer2d::runtime::InputStreamRecorder>().arm(60, 2);
        let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
        let deliver = |host: &mut Platformer2dSimHarness, input: GuestInput| {
            host.world_mut()
                .resource_mut::<Messages<FromClient<GuestInput>>>()
                .write(FromClient { client_id: ClientId::Client(client), message: input });
        };
        let mut during = 0;
        for frame in 1..=90 {
            let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
            in_flight.push_back((frame, GuestInput { sequence: tick, tick, frame: bobs(frame) }));
            let due = if arrival == Arrival::OnTime { frame } else { frame - LATENCY };
            while in_flight.front().is_some_and(|(sent, _)| *sent <= due) {
                let (_, input) = in_flight.pop_front().expect("checked");
                deliver(&mut host, input);
            }
            // Alice presses interact on the door just before Bob turns, so his
            // turn arrives while her crossing waits for it.
            host.drive_seat(0, ControlFrame {
                buttons: ControlButtons::NONE.press_if(ControlButton::INTERACT, frame == 11).hold_if(ControlButton::INTERACT, (11..14).contains(&frame)),
                ..Default::default()
            });
            let crossing = a_crossing_is_pending(&host);
            let before = host.world().get_resource::<RoomRollbackStats>().map_or(0, |stats| stats.rewinds);
            host.app_mut().update();
            if crossing && host.world().resource::<RoomRollbackStats>().rewinds > before {
                during += 1;
            }
        }
        for (_, input) in in_flight.drain(..) {
            deliver(&mut host, input);
        }
        host.drive_seat(0, ControlFrame::default());
        host.app_mut().update();
        let alice_now = where_they_are(&mut host).0;
        let stats = *host.world().resource::<RoomRollbackStats>();
        let recorded = host.world_mut().resource_mut::<ambition_platformer2d::runtime::InputStreamRecorder>().finish();
        (bodies(&mut host, Some(lab)), stats, during, hub, alice_now, recorded.expect("the recorder was armed"))
    };
    let (on_time, _, _, hub, alice_on_time, on_time_recording) = run(Arrival::OnTime);
    let (late, stats, during, _, alice_late, late_recording) = run(Arrival::Late);
    println!("[ISL-3a] late: {stats:?}, rewinds while Alice's crossing was pending: {during}");
    assert!(alice_on_time != hub && alice_late != hub, "premise: Alice crossed in both runs");
    assert!(during > 0, "premise: Bob's room rewound while Alice's crossing was pending");
    assert_eq!(stats.not_rewound, 0, "a crossing that is not Bob's refused his room's rewind");
    assert!(differing(&on_time, &late).is_empty(), "Bob's room did not end where it ends on time: {:?}",
        differing(&on_time, &late));
    let wrong: Vec<_> = on_time_recording
        .frames
        .iter()
        .zip(&late_recording.frames)
        .filter(|(on_time, late)| on_time != late)
        .map(|(on_time, late)| format!("tick {}: on time {:?}, late {:?}", on_time.tick, on_time.slots, late.slots))
        .take(4)
        .collect();
    assert!(wrong.is_empty(), "the recording through the crossing is not the on-time recording: {wrong:?}");
    assert_eq!(late_recording, on_time_recording, "the recordings differ in length, rate or version");
}

/// ISL-3a: the cut. Both seats are guests; Bob (seat 1) goes through his
/// room's door into Alice's live hub while his inputs arrive ten ticks late.
/// The crossing waits for his press to be confirmed, so it is decided by a
/// replay of his room, never by a guess. At the cut his body moves rooms, and
/// his samples that name a tick before it arrive after it: they belong to the
/// history the crossing retired and are dropped, never run in the hub. The hub
/// keeps one Bob, and no rewind of it reaches back past the cut.
#[test]
fn a_seat_joins_a_live_room_at_one_cut() {
    use ambition_platformer2d::engine_core::AabbExt as _;
    const LATE: i32 = 10;
    let (mut host, apart) = host_with_rooms(Alice::Apart);
    assert!(apart, "premise: Alice and Bob are in two rooms");
    let (hub, lab) = where_they_are(&mut host);
    let (hub, lab) = (hub.expect("Alice is in the hub"), lab.flatten().expect("Bob is in his room"));
    let door = crate::two_players_two_live_rooms::door_of(&mut host, ROOM, "central_hub_complex").aabb.center();
    crate::two_players_two_live_rooms::put_bob_at(&mut host, door);
    host.world_mut().insert_resource(RewindsGuestRooms);
    let clients = [0, 1].map(|seat| host.world_mut().spawn(GuestSeat(PlayerSlot(seat))).id());
    let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
    let (mut cut, mut reached_back) = (None, Vec::new());
    for frame in 1..=120 {
        let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
        // Alice stands, on time; Bob presses interact on the door, then jumps.
        host.world_mut().write_message(FromClient {
            client_id: ClientId::Client(clients[0]),
            message: GuestInput { sequence: tick, tick, frame: ControlFrame::default() },
        });
        let bob = ControlFrame {
            buttons: ControlButtons::NONE
                .press_if(ControlButton::INTERACT, frame == 5)
                .hold_if(ControlButton::INTERACT, (5..8).contains(&frame))
                .press_if(ControlButton::JUMP, frame % 7 == 0)
                .hold_if(ControlButton::JUMP, frame % 7 < 3),
            ..Default::default()
        };
        in_flight.push_back((frame, GuestInput { sequence: tick, tick, frame: bob }));
        while in_flight.front().is_some_and(|(sent, _)| *sent <= frame - LATE) {
            let (_, input) = in_flight.pop_front().expect("checked");
            host.world_mut().write_message(FromClient { client_id: ClientId::Client(clients[1]), message: input });
        }
        let before = host.world().get_resource::<RoomRollbackStats>().copied().unwrap_or_default();
        host.app_mut().update();
        let after = *host.world().resource::<RoomRollbackStats>();
        // A rewind in an update after the one that published the cut.
        if let (Some(cut), true) = (cut, after.rewinds > before.rewinds) {
            if after.last_rewound_from.is_some_and(|from| from <= cut) {
                reached_back.push(after.last_rewound_from);
            }
        }
        if cut.is_none() && where_they_are(&mut host).1.flatten() == Some(hub) {
            cut = Some(host.world().resource::<ambition_platformer2d::time::SimTick>().0);
        }
    }
    let stats = *host.world().resource::<RoomRollbackStats>();
    println!("[ISL-3a] join: cut at {cut:?}, {stats:?}");
    let bobs_bodies = {
        let world = host.world_mut();
        world
            .query::<&ambition_platformer2d::combat::components::FeatureId>()
            .iter(world)
            .filter(|feature| feature.0 == "ow1_bob")
            .count()
    };
    assert!(cut.is_some(), "Bob never joined the hub");
    assert_eq!(where_they_are(&mut host), (Some(hub), Some(Some(hub))), "Bob joined Alice's live hub");
    assert!(crate::two_players_two_live_rooms::live_rooms(&mut host).iter().all(|(room, _)| *room != lab),
        "Bob's old room, which nobody holds, retired");
    assert_eq!(bobs_bodies, 1, "one Bob after the crossing");
    assert!(stats.before_the_cut > 0, "premise: Bob's samples from before the cut arrived after it");
    assert!(reached_back.is_empty(), "a rewind of the hub reached back past the cut: {reached_back:?}");
}

/// ISL-3a: a late correction withdraws the crossing's own trigger. Alice is a
/// guest whose inputs arrive late. She steps toward a walk-in exit of the hub
/// for one tick and stops; the host, predicting her held direction, walks her
/// into the exit and records a crossing it has not confirmed. Her stop arrives,
/// the hub replays, the guessed crossing is taken back, and the replay does
/// not make it again: she never leaves. Only the corrected decision may change
/// rooms.
#[test]
fn a_late_correction_takes_back_a_crossing_the_host_guessed() {
    use ambition_platformer2d::engine_core::AabbExt as _;
    const LATE: i32 = 30;
    let (mut host, apart) = host_with_rooms(Alice::Apart);
    assert!(apart, "premise: Alice and Bob are in two rooms");
    let hub = where_they_are(&mut host).0.expect("Alice is in the hub");
    let (exit, toward) = {
        let world = host.world_mut();
        let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
            ambition_platformer2d::world::rooms::RoomSet,
        >(world)
        .expect("the session keeps its room set");
        let definition = rooms.definition_by_id("central_hub_complex").expect("the hub is authored");
        let spec = rooms.spec(&definition);
        let zones: Vec<_> = spec.loading_zones.iter().map(|zone| (zone.activation, zone.aabb)).collect();
        let exit = spec
            .loading_zones
            .iter()
            .find(|zone| zone.activation != ambition_platformer2d::world::rooms::LoadingZoneActivation::Door)
            .unwrap_or_else(|| panic!("the hub has no walk-in exit: {zones:?}"));
        let toward = if exit.aabb.center().x < spec.world.size.x * 0.5 { -1.0 } else { 1.0 };
        (exit.aabb, toward)
    };
    let start = (exit.center().x - toward * ((exit.max.x - exit.min.x) * 0.5 + 48.0), exit.center().y);
    let run = |late: bool| {
        let (mut host, _) = host_with_rooms(Alice::Apart);
        host.teleport_player(start);
        for _ in 0..30 {
            host.app_mut().update();
        }
        host.world_mut().insert_resource(RewindsGuestRooms);
        let clients = [0, 1].map(|seat| host.world_mut().spawn(GuestSeat(PlayerSlot(seat))).id());
        let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
        let mut guessed = false;
        for frame in 1..=90 {
            let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
            host.world_mut().write_message(FromClient {
                client_id: ClientId::Client(clients[1]),
                message: GuestInput { sequence: tick, tick, frame: ControlFrame::default() },
            });
            let alice = ControlFrame { axis_x: if frame <= 2 { toward } else { 0.0 }, ..Default::default() };
            in_flight.push_back((frame, GuestInput { sequence: tick, tick, frame: alice }));
            let due = if late { frame - LATE } else { frame };
            while in_flight.front().is_some_and(|(sent, _)| *sent <= due) {
                let (_, input) = in_flight.pop_front().expect("checked");
                host.world_mut().write_message(FromClient { client_id: ClientId::Client(clients[0]), message: input });
            }
            host.app_mut().update();
            guessed |= a_crossing_is_pending(&host);
        }
        let stats = host.world().get_resource::<RoomRollbackStats>().copied().unwrap_or_default();
        (where_they_are(&mut host).0, guessed, stats)
    };
    let (on_time_room, on_time_guessed, _) = run(false);
    let (late_room, late_guessed, stats) = run(true);
    println!("[ISL-3a] guessed crossing: {stats:?}");
    assert!(!on_time_guessed && on_time_room == Some(hub), "premise: on time, Alice stops short of the exit");
    assert!(late_guessed, "premise: the host's prediction walked Alice into the exit");
    assert!(stats.crossings_retracted > 0, "the corrected replay did not take the guessed crossing back");
    assert_eq!(late_room, Some(hub), "a crossing the corrected inputs do not make changed Alice's room");
}

/// A held well must keep its lifetime, script record, and target still while
/// the other room takes a normal step. Rewind from the hold into the resume.
#[test]
fn module_entities_use_their_room_step_during_hosted_replay() {
    use ambition_platformer2d::platformer::lifecycle::{LiveRoomInstance, RoomPace};
    use ambition_platformer2d::time::{ProperTimeScale, SimTick, WorldTime};

    let (mut host, apart) = host_with_rooms(Alice::Apart);
    assert!(apart);
    let (hub, lab) = where_they_are(&mut host);
    let slow_room = hub.unwrap();
    let other_room = lab.flatten().unwrap();
    let slow = RoomModuleProbe::spawn(&mut host, slow_room, "slow");
    let other = RoomModuleProbe::spawn(&mut host, other_room, "other");
    host.world_mut().entity_mut(slow.target).insert(ProperTimeScale(0.5));
    let start = host.world().resource::<SimTick>().0;
    let until = start + 4;
    seed_room_pace(&mut host, slow.root, until);
    host.world_mut().insert_resource(RewindsGuestRooms);
    let client = host.world_mut().spawn(GuestSeat(PlayerSlot(0))).id();

    let initial = slow.read(&host);
    assert!(initial.cadence.is_none() && initial.well.is_none());
    let before_other = other.read(&host);
    host.app_mut().update();
    assert_eq!(slow.read(&host), initial, "the held room must age, invoke, and pull by zero");
    let first_other_step = host.world().resource::<WorldTime>().sim_dt();
    let pull_per_second = before_other.pull_fraction(other.read(&host)) / first_other_step;
    assert!(pull_per_second > 0.0, "the well in the other room must pull");
    assert_module_step(before_other, other.read(&host), first_other_step, pull_per_second);

    for _ in 0..2 {
        host.app_mut().update();
        assert_eq!(slow.read(&host), initial);
    }
    let rewind_from = host.world().resource::<SimTick>().0;
    assert_eq!(rewind_from + 1, until);
    host.app_mut().update();
    let after_resume = slow.read(&host);
    host.app_mut().update();
    let slow_before = slow.read(&host);
    let other_before = other.read(&host);
    assert!(slow_before.sentry_age > 0.0 && slow_before.sentry_age < other_before.sentry_age);
    assert!(slow_before.cadence.is_some() && slow_before.well.is_some());
    assert!(slow_before.target_x < initial.target_x);
    let pace = host.world().get::<RoomPace>(slow.root).unwrap().clock_scale;
    assert!(pace > 0.0 && pace < 1.0);
    let dt = host.world().resource::<WorldTime>().sim_dt();
    assert_module_step(after_resume, slow_before, dt * pace, pull_per_second);

    // The late stick input changes the real guest's prediction. The target
    // and modules are away from the guest, so they have the same inputs.
    host.world_mut().write_message(FromClient {
        client_id: ClientId::Client(client),
        message: GuestInput { sequence: rewind_from, tick: rewind_from, frame: ControlFrame {
            axis_x: -1.0,
            ..Default::default()
        } },
    });
    host.app_mut().update();
    let stats = host.world().resource::<RoomRollbackStats>();
    assert_eq!(stats.rewinds, 1);
    assert_eq!(stats.last_rewound_from, Some(rewind_from));
    assert!(stats.replayed >= 2);
    let dt = host.world().resource::<WorldTime>().sim_dt();
    assert_module_step(slow_before, slow.read(&host), dt * pace, pull_per_second);
    assert_module_step(other_before, other.read(&host), dt, pull_per_second);

    drop(host);
    // In a single room the shared clock carries the slowdown.
    let mut host = boot_host(ROOM);
    let only = RoomModuleProbe::spawn(&mut host, LiveRoomInstance::ACTIVATION, "only");
    seed_room_pace(&mut host, only.root, 0);
    host.app_mut().update();
    let before = only.read(&host);
    host.app_mut().update();
    let time = host.world().resource::<WorldTime>();
    assert!(time.sim_dt() > 0.0 && time.sim_dt() < time.wall_dt());
    assert_module_step(before, only.read(&host), time.sim_dt(), pull_per_second);
}

const MODULE_PROBE_X: f32 = 1200.0;

struct RoomModuleProbe {
    root: bevy::prelude::Entity,
    sentry: bevy::prelude::Entity,
    vortex: bevy::prelude::Entity,
    target: bevy::prelude::Entity,
}

impl RoomModuleProbe {
    fn spawn(
        host: &mut Platformer2dSimHarness,
        room: ambition_platformer2d::platformer::lifecycle::LiveRoomInstance,
        name: &str,
    ) -> Self {
        use ambition_platformer2d::abilities::module_entity::{ModuleEntity, Spawner, spawn_module_entity};
        use ambition_platformer2d::actor::ActorFaction;
        use ambition_platformer2d::engine_core::{BodyKinematics, CenteredAabb, Vec2};
        use ambition_platformer2d::platformer::lifecycle::{
            FeatureSimEntity, InRoomInstance, LiveRoomInstance, RoomInstanceRoot, SessionScopedEntity, SessionSpawnScope,
            live_session_scope,
        };
        use bevy::prelude::{Entity, With};

        let world = host.world_mut();
        let session = live_session_scope(world).unwrap();
        let root = world.query_filtered::<(Entity, &LiveRoomInstance), With<RoomInstanceRoot>>().iter(world)
            .find(|(_, at)| **at == room).unwrap().0;
        let center = Vec2::new(MODULE_PROBE_X, -400.0);
        let pos = center + Vec2::new(100.0, 0.0);
        let target = world.spawn((
            FeatureSimEntity, ActorFaction::Enemy, BodyKinematics { pos, ..Default::default() },
            CenteredAabb { center: pos, half_size: Vec2::splat(12.0) },
            SimId::placement(&format!("{name}_pull_target")),
            InRoomInstance(room), SessionScopedEntity(session),
        )).id();
        let mut commands = world.commands();
        let mut spawn = |kind| spawn_module_entity(&mut commands, ModuleEntity::point(kind, center, 1.0), Spawner {
            scope: SessionSpawnScope::new(Some(session)).in_room(Some(room)),
            side: ActorFaction::Player,
            team: None,
            presentation: None,
            id: SimId::placement(&format!("{name}_{kind}")),
        });
        let (sentry, vortex) = (spawn("sentry"), spawn("vortex"));
        world.flush();
        Self { root, sentry, vortex, target }
    }

    fn read(&self, host: &Platformer2dSimHarness) -> ModuleProbeState {
        use ambition_platformer2d::abilities::module_entity::ModuleEntity;
        use ambition_platformer2d::engine_core::BodyKinematics;
        use ambition_platformer2d::extension::{BodyRecords, sdk::{FieldRef, SchemaKey, Value}};
        const CADENCE: SchemaKey = SchemaKey::new("ambition", "sentry.cadence", 1);
        const WELL: SchemaKey = SchemaKey::new("ambition", "vortex.well", 1);

        let world = host.world();
        let clock = |entity, key| {
            let record = world.get::<BodyRecords>(entity)?.get(key)?;
            let Value::F32(seconds) = record.get(FieldRef(1)).unwrap() else { panic!("expected a timer") };
            Some(*seconds)
        };
        let sentry = world.get::<ModuleEntity>(self.sentry).unwrap();
        let vortex = world.get::<ModuleEntity>(self.vortex).unwrap();
        ModuleProbeState {
            sentry_age: sentry.age_s,
            sentry_left: sentry.remaining_s,
            cadence: clock(self.sentry, &CADENCE),
            vortex_age: vortex.age_s,
            vortex_left: vortex.remaining_s,
            well: clock(self.vortex, &WELL),
            target_x: world.get::<BodyKinematics>(self.target).unwrap().pos.x,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ModuleProbeState {
    sentry_age: f32,
    sentry_left: f32,
    cadence: Option<f32>,
    vortex_age: f32,
    vortex_left: f32,
    well: Option<f32>,
    target_x: f32,
}

impl ModuleProbeState {
    fn pull_fraction(self, after: Self) -> f32 {
        (self.target_x - after.target_x) / (self.target_x - MODULE_PROBE_X)
    }
}

fn seed_room_pace(
    host: &mut Platformer2dSimHarness,
    root: bevy::prelude::Entity,
    held_until: u64,
) {
    use ambition_platformer2d::combat::feel::FeelTuning;
    use ambition_platformer2d::platformer::lifecycle::RoomPace;

    let world = host.world_mut();
    world.entity_mut(root).insert(RoomPace { held_until, clock_scale: 0.25 });
    world.resource_mut::<FeelTuning>().time_ramp_up_rate = 0.0;
}

fn assert_module_step(before: ModuleProbeState, after: ModuleProbeState, dt: f32, pull_per_second: f32) {
    for (what, elapsed) in [
        ("sentry age", after.sentry_age - before.sentry_age),
        ("sentry lifetime", before.sentry_left - after.sentry_left),
        ("vortex age", after.vortex_age - before.vortex_age),
        ("vortex lifetime", before.vortex_left - after.vortex_left),
    ] {
        assert!((elapsed - dt).abs() < 1e-6, "{what}: expected {dt}, advanced {elapsed}");
    }
    if let Some(before) = before.cadence {
        assert!((before - after.cadence.unwrap() - dt).abs() < 1e-6, "sentry cadence");
    }
    if let Some(before) = before.well {
        assert!((before - after.well.unwrap() - dt).abs() < 1e-6, "vortex script timer");
    }
    assert!((before.pull_fraction(after) - pull_per_second * dt).abs() < 1e-5, "vortex pull");
}

/// IN1 follow-through: an armed two-seat recorder on a host that rewinds a
/// guest's room records what the on-time host records, and the recording is
/// sufficient. Alice (the host's seat, in the hub) turns and jumps on her own
/// rhythm; Bob's inputs arrive late in `switch_lab`. A replay of his room
/// re-records only his column; hers keeps the values and edges her live ticks
/// admitted. The recorder is armed after the run starts, so the first rewinds
/// replay ticks it does not hold, and leave the recording as it is. The
/// decoded recording, driven through the seats from the same start, ends
/// where the on-time run ends.
#[test]
fn a_recording_through_room_rewinds_is_the_on_time_recording() {
    use ambition_platformer2d::engine_core::InputStream;
    use ambition_platformer2d::runtime::InputStreamRecorder;
    /// The frame the recorder is armed on: before Bob's first late inputs.
    const ARMED: i32 = 2;
    fn alices(frame: i32) -> ControlFrame {
        ControlFrame {
            axis_x: if (frame / 9) % 2 == 0 { -1.0 } else { 1.0 },
            buttons: ControlButtons::NONE
                .press_if(ControlButton::JUMP, frame % 17 == 0)
                .hold_if(ControlButton::JUMP, frame % 17 < 4)
                .press_if(ControlButton::ATTACK, frame % 23 == 0),
            ..Default::default()
        }
    }
    let record = |arrival: Arrival| {
        let (mut host, apart) = host_with_rooms(Alice::Apart);
        assert!(apart, "premise: Alice and Bob are in two rooms");
        let client = host.world_mut().spawn(GuestSeat(PlayerSlot(1))).id();
        host.world_mut().insert_resource(RewindsGuestRooms);
        let deliver = |host: &mut Platformer2dSimHarness, input: GuestInput| {
            host.world_mut()
                .resource_mut::<Messages<FromClient<GuestInput>>>()
                .write(FromClient { client_id: ClientId::Client(client), message: input });
        };
        let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
        let (mut armed_on, mut before_the_recording) = (u64::MAX, 0);
        for frame in 1..=FRAMES {
            let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
            if frame == ARMED {
                host.world_mut().resource_mut::<InputStreamRecorder>().arm(60, 2);
                armed_on = tick;
            }
            in_flight.push_back((frame, GuestInput { sequence: tick, tick, frame: bobs(frame) }));
            let due = if arrival == Arrival::OnTime { frame } else { frame - LATENCY };
            while in_flight.front().is_some_and(|(sent, _)| *sent <= due) {
                let (_, input) = in_flight.pop_front().expect("checked");
                deliver(&mut host, input);
            }
            host.drive_seat(0, alices(frame));
            let rewinds = host.world().get_resource::<RoomRollbackStats>().map_or(0, |stats| stats.rewinds);
            host.app_mut().update();
            let stats = host.world().resource::<RoomRollbackStats>();
            if stats.rewinds > rewinds && stats.last_rewound_from.is_some_and(|from| from < armed_on) {
                before_the_recording += 1;
            }
        }
        for (_, input) in in_flight.drain(..) {
            deliver(&mut host, input);
        }
        host.drive_seat(0, ControlFrame::default());
        host.app_mut().update();
        let stats = *host.world().resource::<RoomRollbackStats>();
        let stream = host.world_mut().resource_mut::<InputStreamRecorder>().finish().expect("the recorder was armed");
        (stream, bodies(&mut host, None), where_they_are(&mut host), stats, armed_on, before_the_recording)
    };
    let (on_time, on_time_ending, on_time_rooms, _, armed_on, _) = record(Arrival::OnTime);
    let (late, late_ending, _, stats, _, before_the_recording) = record(Arrival::Late);
    println!("[IN1] late recording: {stats:?}, {before_the_recording} rewinds from before it was armed; {} ticks", late.len());
    assert!(stats.rewinds > 0, "premise: Bob's room rewound");
    assert!(before_the_recording > 0, "premise: a rewind replayed ticks from before the recording");
    assert_eq!(late.start_tick(), Some(armed_on), "a replay from before the recording restarted it");
    for seat in [0u8, 1] {
        let column: Vec<ControlFrame> = (0..late.len() as u64).map(|at| late.control(armed_on + at, seat)).collect();
        assert!(column.iter().any(|frame| frame.pressed(ControlButton::JUMP)), "premise: seat {seat} recorded a press edge");
        assert!(column.iter().any(|frame| frame.axis_x > 0.0) && column.iter().any(|frame| frame.axis_x < 0.0),
            "premise: seat {seat} recorded both held directions");
    }
    let wrong: Vec<_> = on_time
        .frames
        .iter()
        .zip(&late.frames)
        .filter(|(on_time, late)| on_time != late)
        .map(|(on_time, late)| format!("tick {}: on time {:?}, late {:?}", on_time.tick, on_time.slots, late.slots))
        .take(4)
        .collect();
    assert!(wrong.is_empty(), "the late recording is not the on-time recording: {wrong:?}");
    assert_eq!(late, on_time, "the recordings differ in length, rate or version");
    assert!(differing(&on_time_ending, &late_ending).is_empty(), "premise: the late host ends where the on-time host ends");

    // The artifact, decoded and driven through both seats from the same start.
    let decoded: InputStream = serde_json::from_str(&serde_json::to_string(&late).expect("the stream encodes")).expect("and decodes");
    assert_eq!(decoded, late);
    let (mut replay, _) = host_with_rooms(Alice::Apart);
    for frame in 1..ARMED {
        replay.drive_seat(0, alices(frame));
        replay.drive_seat(1, bobs(frame));
        replay.app_mut().update();
    }
    replay.world_mut().resource_mut::<InputStreamRecorder>().arm(60, 2);
    for recorded in &decoded.frames {
        assert_eq!(replay.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1, recorded.tick, "the replay runs the recorded tick");
        replay.drive_seat(0, recorded.slots[0]);
        replay.drive_seat(1, recorded.slots[1]);
        replay.app_mut().update();
    }
    let rerecorded = replay.world_mut().resource_mut::<InputStreamRecorder>().finish().expect("armed");
    assert_eq!(rerecorded, decoded, "the seats admitted other input than the recording drove");
    let replayed = bodies(&mut replay, None);
    let wrong = differing(&on_time_ending, &replayed);
    assert!(wrong.is_empty(), "the decoded recording does not end where the on-time run ends: {wrong:?}");
    assert_eq!(where_they_are(&mut replay), on_time_rooms, "the decoded recording left the players in other rooms");
}

/// IN1 follow-through: a host seat driven by fixed autoplay through the
/// autopilot's Press orders is sampled once per new tick, and a room replay
/// gives it the frame its live tick admitted. Bob's inputs arrive late; Alice
/// is either beside him (her seat replays with his room) or in the hub (a
/// correction in a foreign room). The recorder re-records a replayed seat's
/// column from what the host retained, so a late recording equal to the
/// on-time one is the retained rows equal to the admitted ones; the sample
/// counts show a replay asks the source nothing.
/// IN1 follow-through, on the production fixed-tick hosted composition
/// (`compose_hosted_world` selects `Fixed60Hz`): a host seat driven by fixed
/// autoplay through the autopilot's Press orders is sampled once per new
/// tick, and a room replay gives it the frame its live tick admitted. Bob's
/// inputs arrive late; Alice is either beside him (her seat replays with his
/// room) or in the hub (a correction in a foreign room). The recorder
/// re-records a replayed seat's column from what the host retained, so a late
/// recording equal to the on-time one is the retained rows equal to the
/// admitted ones; the sample counts show a replay asks the source nothing.
#[test]
fn a_host_seats_autoplay_is_sampled_once_through_room_rewinds() {
    use ambition_platformer2d::autopilot::AutopilotOrder;
    use ambition_platformer2d::runtime::input_sampling::LocalInputClock;
    use ambition_platformer2d::runtime::InputStreamRecorder;
    use ambition_platformer2d::scripted_input::{install_autoplay, ScriptedControlsObserved};
    /// Never neutral, so every sample is counted: Alice turns every eleven
    /// frames, and presses, holds and releases jump on her own rhythm.
    fn alices(frame: i32) -> ControlFrame {
        let beat = frame % 19;
        ControlFrame {
            axis_x: if (frame / 11) % 2 == 0 { 1.0 } else { -1.0 },
            buttons: ControlButtons::NONE
                .press_if(ControlButton::JUMP, beat == 0)
                .hold_if(ControlButton::JUMP, beat < 5)
                .release_if(ControlButton::JUMP, beat == 5),
            ..Default::default()
        }
    }
    /// A new order only when it changes, so the autopilot passes its edges.
    fn order(host: &mut Platformer2dSimHarness, frame: ControlFrame) {
        let mut order = host.world_mut().resource_mut::<AutopilotOrder>();
        if *order != AutopilotOrder::Press(frame) {
            *order = AutopilotOrder::Press(frame);
        }
    }
    let run = |alice: Alice, arrival: Arrival| {
        let mut host = Platformer2dSimHarness::build(fixed_60hz_room_options(ROOM), |app, options| {
            use ambition_platformer2d::runtime::SimulationHostAppExt as _;
            app.set_simulation_host(ambition_platformer2d::runtime::SimulationHost::Fixed60Hz);
            ambition_app::rl_sim::ambition_sim_composition(app, options)?;
            app.add_plugins((RepliconPlugins.set(ServerPlugin::new(PostUpdate)), HostedWorldPlugin { role: HostedRole::Host }));
            app.finish();
            app.cleanup();
            Ok(())
        })
        .expect("the room boots");
        install_autoplay(host.app_mut(), "in1_witness");
        bob_beside_alice(&mut host, ROOM, Some(PlayerSlot(1)));
        if alice == Alice::Apart {
            alice_on_the_hub_door(&mut host);
            for frame in 1..=60 {
                order(&mut host, alice_leaves(frame));
                host.drive_seat(1, ControlFrame::default());
                host.app_mut().update();
            }
        }
        let (hub, lab) = where_they_are(&mut host);
        assert_eq!(hub.is_some() && hub != lab.flatten(), alice == Alice::Apart, "premise: Alice is where the case puts her");
        let client = host.world_mut().spawn(GuestSeat(PlayerSlot(1))).id();
        host.world_mut().insert_resource(RewindsGuestRooms);
        host.world_mut().resource_mut::<InputStreamRecorder>().arm(60, 2);
        let deliver = |host: &mut Platformer2dSimHarness, input: GuestInput| {
            host.world_mut()
                .resource_mut::<Messages<FromClient<GuestInput>>>()
                .write(FromClient { client_id: ClientId::Client(client), message: input });
        };
        let samples = |host: &Platformer2dSimHarness| {
            (host.world().resource::<ScriptedControlsObserved>().requested, host.world().resource::<LocalInputClock>().now)
        };
        let before = samples(&host);
        let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
        for frame in 1..=FRAMES {
            let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
            in_flight.push_back((frame, GuestInput { sequence: tick, tick, frame: bobs(frame) }));
            let due = if arrival == Arrival::OnTime { frame } else { frame - LATENCY };
            while in_flight.front().is_some_and(|(sent, _)| *sent <= due) {
                let (_, input) = in_flight.pop_front().expect("checked");
                deliver(&mut host, input);
            }
            order(&mut host, alices(frame));
            host.app_mut().update();
        }
        for (_, input) in in_flight.drain(..) {
            deliver(&mut host, input);
        }
        order(&mut host, alices(FRAMES + 1));
        host.app_mut().update();
        let after = samples(&host);
        let stats = *host.world().resource::<RoomRollbackStats>();
        let stream = host.world_mut().resource_mut::<InputStreamRecorder>().finish().expect("the recorder was armed");
        (stream, bodies(&mut host, None), stats, (after.0 - before.0, after.1 - before.1))
    };
    for alice in [Alice::Beside, Alice::Apart] {
        let case = if alice == Alice::Beside { "beside Bob" } else { "in the hub" };
        let (on_time, on_time_ending, _, on_time_sampled) = run(alice, Arrival::OnTime);
        let (late, late_ending, stats, late_sampled) = run(alice, Arrival::Late);
        println!("[IN1] autoplay {case}: {stats:?}; samples on time {on_time_sampled:?}, late {late_sampled:?}");
        assert!(stats.rewinds > 0, "premise ({case}): Bob's room rewound");
        let column: Vec<ControlFrame> = late.frames.iter().map(|frame| frame.slots[0]).collect();
        assert!(column.iter().any(|frame| frame.pressed(ControlButton::JUMP)) && column.iter().any(|frame| frame.released(ControlButton::JUMP)),
            "premise ({case}): Alice's admitted column has her press and release edges");
        assert_eq!(on_time_sampled.0, FRAMES as u32 + 1, "premise ({case}): autoplay is sampled once a live tick on time");
        assert_eq!(late_sampled, on_time_sampled, "({case}) a replay sampled the external source or advanced its clock");
        let wrong: Vec<_> = on_time
            .frames
            .iter()
            .zip(&late.frames)
            .filter(|(on_time, late)| on_time != late)
            .map(|(on_time, late)| format!("tick {}: on time {:?}, late {:?}", on_time.tick, on_time.slots, late.slots))
            .take(4)
            .collect();
        assert!(wrong.is_empty(), "({case}) the host replayed other rows than its live ticks admitted: {wrong:?}");
        assert_eq!(late, on_time);
        let wrong = differing(&on_time_ending, &late_ending);
        assert!(wrong.is_empty(), "({case}) the late host does not end where the on-time host ends: {wrong:?}");
    }
}

/// Two lifts made by a room script in Bob's room, the first retired.
const LIFT_YARD: &str = r#"
fn declare() {
    #{provider: "lift_probe", key: "lab", schemas: [
        #{key: "memory", fields: [
            #{tag: 1, name: "sent", kind: "bool"},
            #{tag: 2, name: "first_lift", kind: "opt object"},
            #{tag: 3, name: "retired", kind: "bool"},
            #{tag: 4, name: "retire_code", kind: "text 64"},
        ]},
    ], entries: [
        #{key: "tick", phase: "actor_think", trigger: #{port: "story_tick", selector: "switch_lab"},
          writes: ["memory"], requests: ["create_mechanism", "retire_creation"], limit: 4},
        #{key: "result", phase: "actor_think", trigger: #{port: "action_result", selector: "result"}, writes: ["memory"]},
    ]}
}
fn lift(request, x, floor) {
    #{reply: #{request: request, selector: "lift_probe::lab/result"},
      lifts: [#{key: "lift", at: [x, floor - 8.0], size: [96.0, 16.0], rise: -160.0, speed: 600.0}]}
}
fn tick() {
    if this.trigger.flags.contains("lift_probe_retire") && !this.state.memory.retired {
        this.state.memory.retired = true;
        this.requests.push(request("retire_creation", #{object: this.state.memory.first_lift,
            reply: #{request: 3, selector: "lift_probe::lab/result"}}));
        return;
    }
    if !this.trigger.flags.contains("lift_probe_begin") || this.state.memory.sent { return; }
    this.state.memory.sent = true;
    let p = this.trigger.bodies[0].position;
    this.requests.push(request("create_mechanism", lift(1, p[0] - 250.0, p[1] + 24.0)));
    this.requests.push(request("create_mechanism", lift(2, p[0] + 250.0, p[1] + 24.0)));
}
fn result() {
    if !this.trigger.terminal { return; }
    if this.trigger.code == "mechanism_created" && this.trigger.ticket.request == 1 {
        this.state.memory.first_lift = this.trigger.subjects[0].object;
    }
    if this.trigger.ticket.request == 3 { this.state.memory.retire_code = this.trigger.code; }
}
"#;

/// The lift continuation after a destructive restore
/// (`docs/planning/engine/construction-and-reconstitution.md`, "Native
/// continuation after destructive restore"). A room script in Bob's room
/// makes two lifts through `create_mechanism` and retires the first through
/// `retire_creation`; its occurrence is despawned and its platform row
/// leaves. A late input from before the retirement rewinds the room: the
/// restore recreates the lift's occurrence from its saved rows, and the
/// replay retires it again. It must take its row with it, which it can only
/// if the restore gave it back the `MechanismLift` key that names the row.
/// A second late input for the same tick restores the snapshot the replay
/// saved, and a third, after the retirement, restores the sibling in place.
/// The hub, which advances alone, and the lab's platforms end as in the run
/// with no late input.
#[test]
fn a_lift_recreated_by_a_room_restore_takes_its_row_when_retired() {
    use ambition_platformer2d::world::collision::MovingPlatformSet;
    use ambition_platformer2d::world::platforms::MechanismLift;
    let dir = std::env::temp_dir().join(format!("ambition_lift_restore_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lift_yard.rhai");
    std::fs::write(&file, LIFT_YARD).unwrap();
    /// Every platform row of `room`, by id, with where it stands.
    fn rows(host: &mut Platformer2dSimHarness, room: ambition_platformer2d::platformer::lifecycle::LiveRoomInstance) -> BTreeMap<String, [f32; 2]> {
        let world = host.world_mut();
        world
            .query::<(&MovingPlatformSet, &ambition_platformer2d::platformer::lifecycle::LiveRoomInstance)>()
            .iter(world)
            .filter(|(_, at)| **at == room)
            .flat_map(|(set, _)| set.0.iter().map(|row| (row.id.clone(), [row.pos.x, row.pos.y])))
            .collect()
    }
    fn lifts(host: &mut Platformer2dSimHarness) -> Vec<String> {
        let world = host.world_mut();
        let mut lifts: Vec<String> = world.query::<&MechanismLift>().iter(world).map(|lift| lift.platform.clone()).collect();
        lifts.sort();
        lifts
    }
    /// The lift occurrences a room replay retired, by the row their
    /// `MechanismLift` key names as it is removed. A recreated occurrence
    /// names its row only if the restore gave it back its key.
    #[derive(bevy::prelude::Resource, Default)]
    struct ReplayedLifts {
        removed: Vec<String>,
    }
    fn watch_replayed_lifts(host: &mut Platformer2dSimHarness) {
        use ambition_platformer2d::platformer::lifecycle::RoomReplay;
        use bevy::prelude::{On, Query, Remove, Res, ResMut};
        host.world_mut().init_resource::<ReplayedLifts>();
        host.app_mut()
            .add_observer(|removed: On<Remove, MechanismLift>, lifts: Query<&MechanismLift>, replay: Option<Res<RoomReplay>>, mut seen: ResMut<ReplayedLifts>| {
                if let (Some(_), Ok(lift)) = (replay, lifts.get(removed.entity)) {
                    seen.removed.push(lift.platform.clone());
                }
            });
    }
    fn flag(host: &mut Platformer2dSimHarness, name: &str) {
        host.world_mut().resource_mut::<ambition_platformer2d::session::AmbitionGameSave>().data_mut().set_flag(name, true);
    }
    /// The frame the script is told to retire the first lift; Bob's late
    /// directions are two frames before it (tick T, before the retirement)
    /// and four after (T2, after it).
    const RETIRE: i32 = 20;
    const LATE: i32 = 10;
    // `late`: Bob's inputs reach the host LATE frames after their tick, and
    // tick T's has a second sample one update after its first. Otherwise they
    // arrive on time, with T's final value.
    let run = |late: bool| {
        let (mut host, apart) = host_with_rooms_from(
            boot_host_with(fixed_60hz_room_options(ROOM).with_extension_module_files(vec![file.clone()])),
            Alice::Apart,
        );
        assert!(apart, "premise: Alice and Bob are in two rooms");
        let (hub, lab) = where_they_are(&mut host);
        let (hub, lab) = (hub.expect("Alice is in the hub"), lab.flatten().expect("Bob is in his room"));
        let client = host.world_mut().spawn(GuestSeat(PlayerSlot(1))).id();
        host.world_mut().insert_resource(RewindsGuestRooms);
        watch_replayed_lifts(&mut host);
        let platforms_before = rows(&mut host, lab).len();
        flag(&mut host, "lift_probe_begin");
        let bob = |frame: i32| ControlFrame {
            axis_x: match frame - RETIRE {
                -2 => if late { 1.0 } else { -1.0 },
                4 => 1.0,
                _ => 0.0,
            },
            ..Default::default()
        };
        let lag = if late { LATE } else { 0 };
        let mut in_flight: VecDeque<(i32, u64, ControlFrame)> = VecDeque::new();
        let mut sequence = 0;
        let (mut made, mut first, mut second, mut retired_on, mut t) = (Vec::new(), String::new(), String::new(), None, 0);
        let mut rewinds = Vec::new();
        for frame in 1..=RETIRE + 2 * LATE {
            let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
            in_flight.push_back((frame + lag, tick, bob(frame)));
            if frame == RETIRE - 2 {
                t = tick;
                if late {
                    // T's second sample, one update after its first.
                    in_flight.push_back((frame + lag + 1, tick, ControlFrame { axis_x: -1.0, ..Default::default() }));
                    in_flight.make_contiguous().sort_by_key(|(due, ..)| *due);
                }
            }
            if frame == RETIRE {
                assert_eq!(made.len(), 2, "the script made its two lifts before the retirement");
                flag(&mut host, "lift_probe_retire");
            }
            while in_flight.front().is_some_and(|(due, ..)| *due <= frame) {
                let (_, tick, input) = in_flight.pop_front().expect("checked");
                sequence += 1;
                host.world_mut()
                    .resource_mut::<Messages<FromClient<GuestInput>>>()
                    .write(FromClient { client_id: ClientId::Client(client), message: GuestInput { sequence, tick, frame: input } });
            }
            let before = host.world().resource::<RoomRollbackStats>().rewinds;
            host.app_mut().update();
            if made.len() < 2 {
                made = lifts(&mut host);
                if made.len() == 2 {
                    assert_eq!(rows(&mut host, lab).len(), platforms_before + 2, "each lift has its row in Bob's room");
                    let at = rows(&mut host, lab);
                    first = made.iter().min_by(|a, b| at[*a][0].total_cmp(&at[*b][0])).cloned().expect("two lifts");
                    second = made.iter().find(|id| **id != first).cloned().expect("two lifts");
                }
            }
            if retired_on.is_none() && frame >= RETIRE && !rows(&mut host, lab).contains_key(&first) {
                retired_on = Some(tick);
                assert_eq!(lifts(&mut host), vec![second.clone()], "only the retired lift's occurrence left");
            }
            let stats = *host.world().resource::<RoomRollbackStats>();
            if stats.rewinds > before {
                let at = rows(&mut host, lab);
                let from = stats.last_rewound_from.expect("a rewind names its tick");
                let seen = std::mem::take(&mut *host.world_mut().resource_mut::<ReplayedLifts>());
                rewinds.push((from, lifts(&mut host), at.contains_key(&first), at.contains_key(&second), seen.removed));
            }
        }
        let lab_rows = rows(&mut host, lab);
        let hub_bodies = bodies(&mut host, Some(hub));
        let retired_on = retired_on.expect("the first lift was retired live");
        (first, second, t, retired_on, rewinds, lifts(&mut host), lab_rows, hub_bodies)
    };
    let (first, second, _, _, control_rewinds, control_lifts, control_rows, control_hub) = run(false);
    let (_, _, t, retired_on, rewinds, late_lifts, late_rows, late_hub) = run(true);
    println!("[lift restore] T {t}, retired on {retired_on}; after each rewind (from, occurrences, first row, second row): {rewinds:?}");
    assert!(control_rewinds.is_empty(), "premise: the forward-only run rewinds nothing");
    let froms: Vec<u64> = rewinds.iter().map(|(from, ..)| *from).collect();
    assert!(froms.iter().filter(|from| **from == t).count() >= 2 && t < retired_on,
        "premise: two rewinds from tick {t}, before the retirement on {retired_on}: {froms:?}");
    assert!(froms.iter().any(|from| *from > retired_on), "premise: a rewind from after the retirement restores in place: {froms:?}");
    for (from, occurrences, first_row, second_row, removed) in &rewinds {
        // A rewind from before the retirement recreates the retired lift, and
        // its replay retires it again: the occurrence it removes names the
        // retired lift's row, so the restore gave it back its key.
        if *from < retired_on {
            assert_eq!(removed, &vec![first.clone()], "the replay from {from} did not retire a recreated lift naming its row");
        } else {
            assert!(removed.is_empty(), "the rewind from {from}, after the retirement, retired a lift: {removed:?}");
        }
        assert_eq!(occurrences, &vec![second.clone()], "after the rewind from {from}, the occurrences are not the sibling alone");
        assert!(!first_row, "after the rewind from {from}, the retired lift's row stayed in the room");
        assert!(second_row, "after the rewind from {from}, the sibling's row left");
    }
    assert!(!control_rows.contains_key(&first) && control_rows.contains_key(&second), "premise: the forward-only run retired the first lift");
    assert_eq!(late_lifts, control_lifts, "the occurrences differ from the forward-only run");
    assert_eq!(late_rows, control_rows, "Bob's room's platforms differ from the forward-only run");
    assert!(differing(&control_hub, &late_hub).is_empty(), "the hub, which advanced alone, differs from the forward-only run: {:?}",
        differing(&control_hub, &late_hub));
}

/// REL3 / ISL-3a, the hosted split-capture witness. Bob keeps
/// `vertical_shaft`; its enemy seizes Alice, and a walk-in exit under her
/// takes her to the hub with no press. Both seats are guests and Bob's inputs
/// reach the host ten frames late, changing every three, so the shaft
/// rewinds while the crossing waits for confirmation and again after it.
/// While the crossing is held, the hold stands: a held or retracted crossing
/// ends nothing. At the cut it ends once: Alice arrives free, her control
/// back, the captor a member of the shaft holding nobody. No later rewind of
/// either room brings the pair back, and her next input moves her.
#[test]
fn a_captive_crossing_from_a_kept_room_ends_its_hold_once_through_rewinds() {
    use ambition_platformer2d::characters::control::{ControlHold, ControlHolds};
    use ambition_platformer2d::combat::capture::CapturedBy;
    use ambition_platformer2d::engine_core::{Aabb, BodyKinematics, Vec2};
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
    use ambition_platformer2d::world::rooms::{LoadingZoneActivation, RoomSet};
    use crate::carried_item_crosses_rooms::{body_room, door_for_body, make_invulnerable, the_authored_enemy};
    use ambition_platformer2d::engine_core::AabbExt as _;
    const HOME: &str = "vertical_shaft";
    const AWAY: &str = "central_hub_complex";
    const LATE: i32 = 10;

    let mut host = boot_host(HOME);
    crate::common::doors_cross_at_once(&mut host);
    let shaft = bob_beside_alice(&mut host, HOME, Some(PlayerSlot(1)));
    let (captor, _) = the_authored_enemy(&mut host);
    let alice = {
        let world = host.world_mut();
        world.query_filtered::<bevy::prelude::Entity, PrimaryPlayerOnly>().single(world).expect("one body for Alice")
    };
    make_invulnerable(&mut host, captor);
    make_invulnerable(&mut host, alice);
    {
        let world = host.world_mut();
        let mut state = bevy::ecs::system::SystemState::<bevy::prelude::Commands>::new(world);
        let mut commands = state.get_mut(world).expect("commands");
        ambition_platformer2d::combat::capture::systems::begin_capture(
            &mut commands, captor, alice, Vec2::new(24.0, 0.0), None, 60.0,
            ambition_platformer2d::combat::capture::systems::CaptiveMoveEnd::AtGrant(None), false,
        );
        state.apply(world);
    }
    for _ in 0..4 {
        host.step(crate::common::base());
    }
    let held = |host: &Platformer2dSimHarness| host.world().get::<CapturedBy>(alice).map(|held| held.captor);
    let controlled = |host: &Platformer2dSimHarness| {
        !host.world().get::<ControlHolds>(alice).is_some_and(|holds| holds.holds(ControlHold::Relationship))
    };
    let captor_holds = |host: &mut Platformer2dSimHarness| {
        let world = host.world_mut();
        world.query::<&CapturedBy>().iter(world).any(|held| held.captor == captor)
    };
    assert_eq!(held(&host), Some(captor), "setup: the shaft's enemy never took hold of Alice");

    // The door to the hub, turned into a walk-in exit under the captive.
    let at = host.world().get::<BodyKinematics>(alice).expect("Alice has kinematics").pos;
    let door = door_for_body(&host, alice, AWAY);
    {
        let world = host.world_mut();
        let mut q = world.query::<&mut RoomSet>();
        let mut set = q.iter_mut(world).next().expect("a room set");
        // Without change detection: a changed `RoomSet` reloads its rooms.
        let set = bevy::ecs::change_detection::DetectChangesMut::bypass_change_detection(&mut set);
        let under = Aabb::new(at, Vec2::splat(120.0));
        set.edit_room(HOME, |home| {
            for zone in home.loading_zones.iter_mut() {
                if zone.id == door.id {
                    zone.activation = LoadingZoneActivation::Walk;
                    zone.aabb = Aabb::new(at, zone.aabb.half_size());
                } else if zone.aabb.min.x < under.max.x
                    && zone.aabb.max.x > under.min.x
                    && zone.aabb.min.y < under.max.y
                    && zone.aabb.max.y > under.min.y
                {
                    zone.aabb = Aabb::new(Vec2::splat(-100_000.0), zone.aabb.half_size());
                }
            }
        })
        .expect("the shaft's spec");
    }
    crate::common::reseat_quietly(host.world_mut());

    host.world_mut().insert_resource(RewindsGuestRooms);
    let clients = [0, 1].map(|seat| host.world_mut().spawn(GuestSeat(PlayerSlot(seat))).id());
    let mut in_flight: VecDeque<(i32, GuestInput)> = VecDeque::new();
    let room = |host: &Platformer2dSimHarness, body: bevy::prelude::Entity| host.world().get::<InRoomInstance>(body).map(|at| at.0);
    let (mut crossed, mut arrived_at) = (None::<i32>, Vec2::ZERO);
    let (mut held_while_pending, mut rewinds_while_pending, mut ended_before_the_cut) = (0, 0, Vec::new());
    let (mut rewinds_after, mut recreated) = (0, Vec::new());
    for frame in 1..=120 {
        let tick = host.world().resource::<ambition_platformer2d::time::SimTick>().0 + 1;
        // Alice, on time: still until she has arrived, then walking.
        let alice_walks = crossed.is_some();
        host.world_mut().write_message(FromClient {
            client_id: ClientId::Client(clients[0]),
            message: GuestInput { sequence: tick, tick, frame: ControlFrame { axis_x: if alice_walks { 1.0 } else { 0.0 }, ..Default::default() } },
        });
        let bob = ControlFrame { axis_x: if (frame / 3) % 2 == 0 { 1.0 } else { -1.0 }, ..Default::default() };
        in_flight.push_back((frame, GuestInput { sequence: tick, tick, frame: bob }));
        while in_flight.front().is_some_and(|(sent, _)| *sent <= frame - LATE) {
            let (_, input) = in_flight.pop_front().expect("checked");
            host.world_mut().write_message(FromClient { client_id: ClientId::Client(clients[1]), message: input });
        }
        let before = host.world().resource::<RoomRollbackStats>().rewinds;
        host.app_mut().update();
        let rewound = host.world().resource::<RoomRollbackStats>().rewinds > before;
        let pending = a_crossing_is_pending(&host);
        match crossed {
            None if body_room(&host, alice) == AWAY => {
                crossed = Some(frame);
                arrived_at = host.world().get::<BodyKinematics>(alice).expect("Alice").pos;
                assert_eq!(held(&host), None, "Alice arrived in '{AWAY}' still held by a body in '{HOME}'");
                assert!(controlled(&host), "the hold ended but Alice's control is still claimed by it");
                assert_eq!(room(&host, captor), Some(shaft), "the captor left the shaft with the body it no longer holds");
                assert!(!captor_holds(&mut host), "the captor still holds somebody after the cut");
            }
            None => {
                if pending {
                    held_while_pending += 1;
                    rewinds_while_pending += u32::from(rewound);
                }
                if held(&host) != Some(captor) {
                    ended_before_the_cut.push((frame, pending));
                }
            }
            Some(_) => {
                rewinds_after += u32::from(rewound);
                if held(&host).is_some() || captor_holds(&mut host) || !controlled(&host) {
                    recreated.push(frame);
                }
            }
        }
    }
    let stats = *host.world().resource::<RoomRollbackStats>();
    let alices = {
        let world = host.world_mut();
        world.query_filtered::<bevy::prelude::Entity, PrimaryPlayerOnly>().iter(world).count()
    };
    let now = host.world().get::<BodyKinematics>(alice).expect("Alice").pos;
    println!(
        "[split capture] crossed on frame {crossed:?}; pending {held_while_pending} frames with {rewinds_while_pending} rewinds; \
         {rewinds_after} rewinds after the cut; {stats:?}; Alice moved {:.1} px after arriving",
        now.x - arrived_at.x
    );
    let crossed = crossed.expect("the captive never crossed the walk-in exit to the hub");
    assert!(held_while_pending > 0 && rewinds_while_pending > 0, "premise: the shaft rewound while the crossing waited");
    assert!(stats.crossings_retracted > 0, "premise: a rewind took back the crossing it had guessed, which the replay made again");
    assert!(rewinds_after > 0, "premise: a room rewound after the cut");
    assert!(ended_before_the_cut.is_empty(), "the hold ended before the cut (frame, pending): {ended_before_the_cut:?}");
    assert!(recreated.is_empty(), "a rewind after the cut on frame {crossed} brought the pair back on frames {recreated:?}");
    assert_eq!(alices, 1, "one Alice after the crossing");
    assert_eq!(body_room(&host, alice), AWAY, "Alice did not stay in the hub");
    assert_eq!(room(&host, captor), Some(shaft), "the captor is not a member of the shaft Bob keeps");
    assert!(now.x - arrived_at.x > 32.0, "Alice's input after the cut did not move her: {arrived_at:?} -> {now:?}");
}
