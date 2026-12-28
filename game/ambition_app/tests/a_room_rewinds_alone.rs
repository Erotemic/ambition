//! SIMULATION-ISLANDS ISL-2b, first witness: one room rewinds and replays
//! while the other room keeps its state.
//!
//! A hosted world (one App, no rollback session) has two live rooms: Alice in
//! the hub, Bob in `switch_lab`. At frame N the hub's entities are saved
//! through the registered rows ([`RoomSnapshotRows`]) with the clock. Both
//! rooms run on. Then the hub alone goes back to N and replays Alice's inputs:
//! Bob's room is hidden for the replay (`Disabled`, which every default query
//! skips), so nothing in it advances. Afterwards the hub must stand as it
//! stood after the first run, and Bob's room as it stood before the replay.
//!
//! A divergence names the state the replay could not keep to one room. The
//! owner is `docs/systems/hosted-multiplayer.md`.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use bevy::ecs::system::RunSystemOnce;
use std::collections::BTreeMap;

use ambition_app::{AmbitionSim as _, Platformer2dSimHarness};
use ambition_platformer2d::engine_core::{BodyKinematics, ControlFrame};
use ambition_platformer2d::platformer::projectile::ProjectileGameplay;
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d::platformer::sim_id::SimId;
use ambition_platformer2d::rollback::RoomSnapshotRows;
use ambition_platformer2d::time::{ClockState, DayClock, GameplayElapsed, SimTick, WorldTime};
use bevy::ecs::entity_disabling::Disabled;
use bevy::prelude::{Entity, World};

use crate::common::fixed_60hz_room_options;
use crate::hosted_world::{alice_leaves, alice_on_the_hub_door, bodies};
use crate::two_players_two_live_rooms::{bob_beside_alice, where_they_are, ROOM};

/// Frames between the save and the rewind.
const WINDOW: i32 = 60;

/// Alice walks right, then left, and jumps once: motion, no attack (an attack
/// would spawn what the snapshot cannot yet despawn).
fn alices_walk(frame: i32) -> ControlFrame {
    ControlFrame {
        axis_x: if frame < 30 { 1.0 } else { -1.0 },
        buttons: ControlButtons::NONE.press_if(ControlButton::JUMP, frame == 20).hold_if(ControlButton::JUMP, (20..32).contains(&frame)),
        ..Default::default()
    }
}

fn bobs_walk(_frame: i32) -> ControlFrame {
    ControlFrame { axis_x: 1.0, ..Default::default() }
}

/// Every entity in `room`, and the room's own root.
pub(crate) use ambition_platformer2d::platformer::lifecycle::room_scope_members as of_room;

/// The shared clock: the tick, the frame's time, the day, the scale, and the
/// session's elapsed seconds (`GameplayElapsed`, on the session root, which a
/// brain's timers read).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Clock(pub(crate) SimTick, WorldTime, DayClock, ClockState, GameplayElapsed);

pub(crate) fn clock(world: &World) -> Clock {
    Clock(
        *world.resource::<SimTick>(),
        *world.resource::<WorldTime>(),
        *world.resource::<DayClock>(),
        *world.resource::<ClockState>(),
        *ambition_platformer2d::platformer::lifecycle::session_world_component::<GameplayElapsed>(world)
            .expect("the session root carries the clock"),
    )
}

pub(crate) fn set_clock(world: &mut World, clock: Clock) {
    world.insert_resource(clock.0);
    world.insert_resource(clock.1);
    world.insert_resource(clock.2);
    world.insert_resource(clock.3);
    *ambition_platformer2d::platformer::lifecycle::session_world_component_mut::<GameplayElapsed>(world)
        .expect("the session root carries the clock") = clock.4;
}

fn differences(label: &str, expected: &BTreeMap<SimId, [f32; 5]>, got: &BTreeMap<SimId, [f32; 5]>) -> Vec<String> {
    let mut out = Vec::new();
    for (id, want) in expected {
        match got.get(id) {
            Some(have) if have == want => {}
            Some(have) => out.push(format!("{label} {id:?}: {want:?} then, {have:?} now")),
            None => out.push(format!("{label} {id:?}: gone")),
        }
    }
    for id in got.keys().filter(|id| !expected.contains_key(*id)) {
        out.push(format!("{label} {id:?}: new"));
    }
    out
}

/// Alice fires a shot to her right: at frame 10 one that ends inside the
/// window, at frame 30 one still in flight when it closes. The same shots in
/// the first run and the replay, so the replay must spawn them again.
fn alice_fires(sim: &mut Platformer2dSimHarness, frame: i32) {
    use ambition_platformer2d::projectiles::{ProjectileSpawnRequest, ProjectileStart};
    let lifetime = match frame {
        10 => 0.3,
        30 => 1.0,
        _ => return,
    };
    let world = sim.world_mut();
    let (alice, at) = world
        .query_filtered::<(Entity, &BodyKinematics), bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
        .single(world)
        .map(|(entity, body)| (entity, body.pos))
        .expect("Alice has a body");
    world.run_system_once_with(|bevy::prelude::In(request), mut writer: ambition_platformer2d::projectiles::ProjectileWriter| writer.write(request), ProjectileSpawnRequest::open(
        alice,
        ambition_platformer2d::projectiles::ProjectileSpawn {
            reply: None,
            properties: Default::default(),
            guard: Default::default(),
            origin: at + bevy::math::Vec2::new(24.0, 0.0),
            dir: bevy::math::Vec2::new(1.0, 0.0),
            speed: 240.0,
            damage: 1,
            max_lifetime: lifetime,
            half_extent: bevy::math::Vec2::new(6.0, 6.0),
            gravity: 0.0,
            visual_id: String::new(),
            bounces: 0,
            bounce_on_world_contact: false,
            boomerang_return_s: None,
            splash_half_extent: 0.0,
        },
        ProjectileStart::StepThisTick,
    )).unwrap();
}

/// The hub's shots in flight: age and position, in order.
fn shots_in(world: &mut World, room: LiveRoomInstance) -> Vec<[f32; 3]> {
    let mut shots: Vec<[f32; 3]> = world
        .query::<(&ProjectileGameplay, &BodyKinematics, &InRoomInstance)>()
        .iter(world)
        .filter(|(_, _, at)| at.0 == room)
        .map(|(shot, body, _)| [shot.age, body.pos.x, body.pos.y])
        .collect();
    shots.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    shots
}

/// What an entity is, independent of its `Entity` id: its `SimId`, else the
/// rows it carries.
fn describe(world: &World, rows: &RoomSnapshotRows, entity: Entity) -> String {
    match world.get::<SimId>(entity) {
        Some(id) => format!("{id:?}"),
        None => format!("{:?}", rows.carried(world, &[entity]).into_iter().take(6).collect::<Vec<_>>()),
    }
}

/// The room's entities, described, sorted: two runs that built the same
/// entities give the same list whatever ids the entities got.
fn census(world: &World, rows: &RoomSnapshotRows, entities: &[Entity]) -> Vec<String> {
    let mut out: Vec<String> = entities.iter().map(|entity| describe(world, rows, *entity)).collect();
    out.sort();
    out
}

/// What Alice does in the window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Window {
    /// She walks: no entity is spawned or taken.
    Walks,
    /// She fires her shots ([`alice_fires`]).
    Fires,
    /// She fires them at an enemy standing in her way, which they hurt.
    FiresAtAnEnemy,
}

/// An enemy that stands still, to Alice's right in the hub.
const TARGET: &str = "isl2c_target";

fn an_enemy_in_alices_way(sim: &mut Platformer2dSimHarness, hub: LiveRoomInstance) {
    let at = {
        let world = sim.world_mut();
        world
            .query_filtered::<&BodyKinematics, bevy::prelude::With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .single(world)
            .expect("Alice has a body")
            .pos
    };
    sim.spawn_enemy_character_at(
        TARGET,
        "Target",
        (at.x + 72.0, at.y),
        (12.0, 16.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
        "npc_puppy_slug",
    );
    let world = sim.world_mut();
    let target = world
        .query::<(Entity, &ambition_platformer2d::combat::components::FeatureId)>()
        .iter(world)
        .find(|(_, id)| id.0 == TARGET)
        .expect("the enemy was spawned")
        .0;
    world.entity_mut(target).insert(InRoomInstance(hub));
}

/// Each body's health in `room`, by peer-stable id.
fn healths_in(world: &mut World, room: LiveRoomInstance) -> BTreeMap<SimId, String> {
    world
        .query::<(&SimId, &ambition_platformer2d::characters::actor::BodyHealth, &InRoomInstance)>()
        .iter(world)
        .filter(|(_, _, at)| at.0 == room)
        .map(|(id, health, _)| (id.clone(), format!("{health:?}")))
        .collect()
}

/// Rewind the hub to N and replay it, hiding Bob's room for the replay when
/// `hide_the_lab`, with Alice doing `window` in it. Returns what differs from
/// the first run. When she only walks, an entity spawned in or taken from the
/// hub in the window fails the premise; when she fires, the replay has to
/// build the same entities again.
fn rewind_the_hub(hide_the_lab: bool, window: Window) -> Vec<String> {
    let shots = window != Window::Walks;
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(ROOM)).expect("the room boots");
    bob_beside_alice(&mut sim, ROOM, Some(ambition_platformer2d::characters::control::PlayerSlot(1)));
    alice_on_the_hub_door(&mut sim);
    for frame in 1..=120 {
        sim.drive_seat(0, alice_leaves(frame));
        sim.drive_seat(1, ControlFrame::default());
        sim.app_mut().update();
    }
    let (hub, lab) = where_they_are(&mut sim);
    let (hub, lab) = (hub.expect("Alice has a room"), lab.flatten().expect("Bob has a room"));
    assert_ne!(hub, lab, "premise: Alice and Bob are in two live rooms");
    if window == Window::FiresAtAnEnemy {
        an_enemy_in_alices_way(&mut sim, hub);
    }
    let health_at_n = healths_in(sim.world_mut(), hub);

    // Frame N: save the hub and the clock.
    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let hub_entities = of_room(sim.world_mut(), hub);
    let mut saved = rows.save(sim.world(), &hub_entities);
    let at_n = clock(sim.world());
    let hub_at_n = bodies(&mut sim, Some(hub));
    let lab_at_n = bodies(&mut sim, Some(lab));
    println!("[rewind] hub: {} entities, {} rows saved; lab bodies {}", hub_entities.len(), saved.rows(), lab_at_n.len());

    // Both rooms run on.
    for frame in 1..=WINDOW {
        if shots {
            alice_fires(&mut sim, frame);
        }
        sim.drive_seat(0, alices_walk(frame));
        sim.drive_seat(1, bobs_walk(frame));
        sim.app_mut().update();
    }
    let at_end = clock(sim.world());
    let shots_at_end = shots_in(sim.world_mut(), hub);
    let hub_at_end = bodies(&mut sim, Some(hub));
    let lab_at_end = bodies(&mut sim, Some(lab));
    let health_at_end = healths_in(sim.world_mut(), hub);
    if window == Window::FiresAtAnEnemy {
        assert_ne!(health_at_n, health_at_end, "premise: a shot hurt the enemy in the window");
    }
    assert_ne!(hub_at_n, hub_at_end, "premise: the hub changed in the window");
    assert_ne!(lab_at_n, lab_at_end, "premise: Bob's room changed in the window");
    let hub_entities_at_end = of_room(sim.world_mut(), hub);
    let first_census = census(sim.world(), &rows, &hub_entities_at_end);
    let mut spawned_or_gone = Vec::new();
    for entity in hub_entities_at_end.iter().filter(|entity| !hub_entities.contains(entity)) {
        spawned_or_gone.push(format!("spawned in the window: {entity:?} {}", describe(sim.world(), &rows, *entity)));
    }
    for entity in hub_entities.iter().filter(|entity| !hub_entities_at_end.contains(entity)) {
        spawned_or_gone.push(format!("gone in the window: {entity:?}"));
    }
    if !shots {
        assert!(spawned_or_gone.is_empty(), "premise: no entity was spawned in or taken from the hub in the window: {spawned_or_gone:?}");
    }

    // The hub alone goes back to N and replays; Bob's room is hidden.
    let hidden = if hide_the_lab { of_room(sim.world_mut(), lab) } else { Vec::new() };
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let restored = rows.restore(sim.world_mut(), &mut saved, &hub_entities_at_end);
    println!("[rewind] the restore despawned {} and re-created {}", restored.despawned.len(), restored.recreated.len());
    set_clock(sim.world_mut(), at_n);
    assert_eq!(bodies(&mut sim, Some(hub)), hub_at_n, "premise: the restore put the hub back at N");
    assert_eq!(healths_in(sim.world_mut(), hub), health_at_n, "premise: the restore put the hub's health back at N");
    for frame in 1..=WINDOW {
        if shots {
            alice_fires(&mut sim, frame);
        }
        sim.drive_seat(0, alices_walk(frame));
        sim.drive_seat(1, ControlFrame::default());
        sim.app_mut().update();
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    let replayed = clock(sim.world());
    sim.world_mut().insert_resource(rows);

    for line in &spawned_or_gone {
        println!("[rewind] {line}");
    }
    let mut wrong = Vec::new();
    let after_replay = of_room(sim.world_mut(), hub);
    let replayed_census = census(sim.world(), sim.world().resource::<RoomSnapshotRows>(), &after_replay);
    if replayed_census != first_census {
        for line in replayed_census.iter().filter(|line| !first_census.contains(line)) {
            wrong.push(format!("in the hub after the replay only: {line}"));
        }
        for line in first_census.iter().filter(|line| !replayed_census.contains(line)) {
            wrong.push(format!("in the hub after the first run only: {line}"));
        }
        if replayed_census.len() != first_census.len() {
            wrong.push(format!("the hub holds {} entities after the first run, {} after the replay", first_census.len(), replayed_census.len()));
        }
    }
    wrong.extend(differences("hub", &hub_at_end, &bodies(&mut sim, Some(hub))));
    let health_after = healths_in(sim.world_mut(), hub);
    for (id, want) in &health_at_end {
        if health_after.get(id) != Some(want) {
            wrong.push(format!("health {id:?}: {want} after the first run, {:?} after the replay", health_after.get(id)));
        }
    }
    if window == Window::Fires {
        assert_eq!(shots_at_end.len(), 1, "premise: one shot is in flight when the window closes: {shots_at_end:?}");
        assert!(!spawned_or_gone.is_empty(), "premise: the shots were spawned in the hub");
    }
    let shots_after = shots_in(sim.world_mut(), hub);
    if shots_after != shots_at_end {
        wrong.push(format!("shots: {shots_at_end:?} after the first run, {shots_after:?} after the replay"));
    }
    wrong.extend(differences("lab", &lab_at_end, &bodies(&mut sim, Some(lab))));
    if replayed.0 != at_end.0 {
        wrong.push(format!("clock: tick {:?} after the first run, {:?} after the replay", at_end.0, replayed.0));
    }
    for line in &wrong {
        println!("[rewind] {line}");
    }
    wrong
}

#[test]
fn a_room_rewinds_and_replays_while_the_other_room_keeps_its_state() {
    let wrong = rewind_the_hub(true, Window::Walks);
    assert!(wrong.is_empty(), "the replayed hub or the hidden room differs: {} differences", wrong.len());
}

/// The control: the same replay with Bob's room left in the world runs Bob's
/// room on (his seat is idle in the replay), so hiding it is what keeps it.
/// Run it beside the witness when the rewind changes; it is not a suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the rewind changes"]
fn without_hiding_the_other_room_the_replay_moves_it_too() {
    let wrong = rewind_the_hub(false, Window::Walks);
    assert!(wrong.iter().any(|line| line.starts_with("lab ")), "the replay left Bob's room as it was although it ran: {wrong:?}");
    assert!(!wrong.iter().any(|line| line.starts_with("hub ")), "the hub replayed differently: {wrong:?}");
}

/// ISL-2c: a shot that ended inside the window and one still in flight are
/// spawned after the save. The restore despawns them, and the replay fires
/// them again: the hub ends with the same shot where it was.
#[test]
fn a_rewound_room_fires_its_shots_again() {
    let wrong = rewind_the_hub(true, Window::Fires);
    assert!(wrong.is_empty(), "the replay with shots differs: {wrong:?}");
}

/// ISL-2c: the shots hurt an enemy in the window. The restore gives it back
/// its health, and the replay hurts it again by as much.
#[test]
fn a_rewound_room_hurts_its_enemy_again() {
    let wrong = rewind_the_hub(true, Window::FiresAtAnEnemy);
    assert!(wrong.is_empty(), "the replay with a hurt enemy differs: {wrong:?}");
}

/// What one coin run reads: (wallet, grants since the checkpoint, the save's
/// debug length) at frame N, after the pickup, and after the replay; and the
/// wallet just after the restore.
struct CoinRun {
    at_n: (i32, usize, usize),
    after_pickup: (i32, usize, usize),
    restored_wallet: i32,
    after_replay: (i32, usize, usize),
}

/// ISL-2d: a world write made in the window. Alice takes the coin in
/// `basement_treasure` while Bob stays in the hub; the coin room rewinds to
/// before the pickup and replays it. Her wallet is on her body and rewinds
/// with the room; the grant record (`RewardGrantsSinceCheckpoint`) and the
/// save belong to the world. With `retract`, the rewind announces itself
/// (`retract_room_writes`), as the room rollback host will.
fn a_coin_taken_in_a_rewound_window(retract: bool) -> CoinRun {
    use crate::pickup_regrowth_across_rooms::{alices_balance, collect, COIN, COIN_ROOM, HUB};
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        COIN_ROOM,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::breakable_respawn_across_rooms::cross_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    let grants = |sim: &Platformer2dSimHarness| {
        sim.world().resource::<ambition_platformer2d::item_runtime::pickup::RewardGrantsSinceCheckpoint>().grants().len()
    };
    let saved_flags = |sim: &Platformer2dSimHarness| {
        format!("{:?}", sim.world().resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data()).len()
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_reading = (alices_balance(&mut sim), grants(&sim), saved_flags(&sim));

    collect(&mut sim, COIN);
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let after_pickup = (alices_balance(&mut sim), grants(&sim), saved_flags(&sim));

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    let restored_wallet = alices_balance(&mut sim);
    collect(&mut sim, COIN);
    for _ in 0..10 {
        sim.app_mut().update();
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    let after_replay = (alices_balance(&mut sim), grants(&sim), saved_flags(&sim));
    sim.world_mut().insert_resource(rows);
    CoinRun { at_n: at_n_reading, after_pickup, restored_wallet, after_replay }
}

/// ISL-2d probe, the control: the same rewind with no retraction. Prints what
/// each store says (measured 2026-11-10: the replay records a second grant).
#[test]
#[ignore = "probe: prints what a world write in a rewound window does; run with --ignored --nocapture"]
fn probe_a_coin_taken_in_a_rewound_window() {
    let run = a_coin_taken_in_a_rewound_window(false);
    println!(
        "[coin] wallet: {} at N, {} after the pickup, {} restored, {} after the replay",
        run.at_n.0, run.after_pickup.0, run.restored_wallet, run.after_replay.0
    );
    println!("[coin] grants since the checkpoint: {} at N, {} after the pickup, {} after the replay", run.at_n.1, run.after_pickup.1, run.after_replay.1);
    println!("[coin] save (debug length): {} at N, {} after the pickup, {} after the replay", run.at_n.2, run.after_pickup.2, run.after_replay.2);
}

/// ISL-2d (review 2026-11-10, finding 7): a room that rewinds takes back the
/// grants it wrote after the tick it was saved at, so the replay's pickup is
/// recorded once. Without the retraction (the probe above) it is recorded
/// twice, and a death restore would take back two grants for one coin.
#[test]
fn a_rewound_room_takes_back_the_grant_its_replay_writes_again() {
    let run = a_coin_taken_in_a_rewound_window(true);
    assert_eq!(run.after_pickup.1, run.at_n.1 + 1, "premise: the pickup records one grant");
    assert_eq!(run.restored_wallet, run.at_n.0, "premise: the restore gives back the wallet of frame N");
    assert_eq!(run.after_replay.0, run.after_pickup.0, "the replay's wallet is not the first run's");
    assert_eq!(run.after_replay.1, run.after_pickup.1, "the replayed pickup's grant is recorded twice");
}

/// What the ledgers say of the one-time heart: (its occurrence row, whether
/// the record of consumptions since the checkpoint names it).
type HeartRows = (Option<String>, bool);

/// ISL-2d, a keyed store: Alice takes the one-time heart (authored `Never`)
/// in `basement_breakables` while Bob stays in the hub, so the occurrence
/// ledger writes it `Consumed` and the record of consumptions names it. The
/// room rewinds to before the pickup and replays WITHOUT taking it: the
/// corrected input differs, as a late input's does. Returns the rows at N,
/// after the pickup, and after the replay.
fn a_heart_taken_only_before_the_rewind(retract: bool) -> [HeartRows; 3] {
    use crate::pickup_regrowth_across_rooms::{collect, HUB, PLAIN, ROOM as HEART_ROOM};
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        HEART_ROOM,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::breakable_respawn_across_rooms::cross_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    let heart = {
        let world = sim.world_mut();
        world
            .query::<(&ambition_platformer2d::combat::components::FeatureName, &SimId)>()
            .iter(world)
            .find(|(name, _)| name.0.as_str() == PLAIN)
            .map(|(_, sim_id)| sim_id.clone())
            .expect("the room authors the one-time heart")
    };
    let read = |sim: &Platformer2dSimHarness| -> HeartRows {
        let world = sim.world();
        (
            world
                .resource::<ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences>()
                .whereabouts(&heart)
                .map(|row| format!("{row:?}")),
            world
                .resource::<ambition_platformer2d::item_runtime::pickups::ConsumedSinceCheckpoint>()
                .owners(&heart)
                .is_some(),
        )
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_rows = read(&sim);

    collect(&mut sim, PLAIN);
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let after_pickup = read(&sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    // The replay: Alice stands still, away from the heart.
    for _ in 0..20 {
        sim.app_mut().update();
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    let after_replay = read(&sim);
    sim.world_mut().insert_resource(rows);
    [at_n_rows, after_pickup, after_replay]
}

/// ISL-2d: a room that rewinds puts back the terminal rows it wrote after the
/// tick it was saved at, so a pickup taken only in the mispredicted future is
/// not remembered taken. Its control is the same run without the retraction.
#[test]
fn a_rewound_room_untakes_the_heart_its_replay_does_not_take() {
    let [at_n, after_pickup, after_replay] = a_heart_taken_only_before_the_rewind(true);
    assert_eq!(at_n, (None, false), "premise: the heart is untaken at N");
    assert_eq!(after_pickup, (Some("Consumed".into()), true), "premise: the pickup writes both ledgers");
    assert_eq!(after_replay, (None, false), "the replay did not take the heart, and the ledgers still say it did");
}

/// The control: without the retraction the rows written in the window stay,
/// although the replay did not take the heart. Run it beside the witness when
/// the retraction changes; it is not a suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the retraction changes"]
fn without_the_retraction_the_untaken_heart_stays_taken() {
    let [_, _, after_replay] = a_heart_taken_only_before_the_rewind(false);
    assert_eq!(after_replay, (Some("Consumed".into()), true), "the rows went without the retraction");
}

/// What the bag says of the thrown item: (its count in the bag, the spends
/// since the checkpoint, the occurrence ledger's rows).
/// The occurrence ledger as the two rooms of these arms (the hub and
/// `basement_breakables`) see it. Hobford's residents walk rooms nobody has
/// loaded and keep `Placed` rows there that move every tick; no arm here
/// writes them.
fn rows_of_the_played_rooms(
    world: &World,
) -> impl Iterator<
    Item = (
        &ambition_platformer2d::platformer::sim_id::SimId,
        &ambition_platformer2d::platformer::lifecycle::OccurrenceWhereabouts,
    ),
> {
    use crate::pickup_regrowth_across_rooms::{HUB, ROOM};
    world
        .resource::<ambition_platformer2d::platformer::lifecycle::AuthoredOccurrences>()
        .rows()
        .filter(|(_, row)| match row {
            ambition_platformer2d::platformer::lifecycle::OccurrenceWhereabouts::Placed { room, .. } => {
                room == HUB || room == ROOM
            }
            _ => true,
        })
}

type BagReading = (u32, usize, Vec<String>);

/// ISL-2d, the shared bag: Alice holds a gun sword out of the bag in
/// `basement_breakables` while Bob stays in the hub, and throws it in the
/// window, which spends one from the bag and mints an object. The room
/// rewinds to before the throw and replays WITHOUT it. Returns the readings
/// at N, after the throw, and after the replay.
fn a_throw_made_only_before_the_rewind(retract: bool) -> [BagReading; 3] {
    use crate::pickup_regrowth_across_rooms::{HUB, ROOM as THROW_ROOM};
    use ambition_platformer2d::item::{Item, OwnedItems};
    use bevy::ecs::system::RunSystemOnce;
    fn item() -> Item { ambition_platformer2d::items::test_item("gunsword") }
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        THROW_ROOM,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::breakable_respawn_across_rooms::cross_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    sim.world_mut()
        .run_system_once(
            move |mut commands: bevy::prelude::Commands,
                  items: ambition_platformer2d::items::ItemCatalogRead,
                  mut bodies: bevy::prelude::Query<
                (Entity, ambition_platformer2d::combat::hand::RepertoireQuery),
                ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
            >| {
                let (player, mut repertoire) = bodies.single_mut().expect("one primary body");
                let spec = ambition_platformer2d::held_items::held_spec_for_item(items.get(), ambition_platformer2d::characters::held_items::test_held_items(), item())
                    .expect("the item is a wired weapon with a held spec");
                ambition_platformer2d::held_items::equip_held_spec(&mut commands, player, &mut repertoire, ambition_platformer2d::combat::held_items::HeldItem::stored(spec));
            },
        )
        .expect("the equip verb runs");
    for _ in 0..4 {
        sim.step(crate::common::base());
    }
    let read = |sim: &Platformer2dSimHarness| -> BagReading {
        let world = sim.world();
        (
            world.resource::<OwnedItems>().count(item()),
            world.resource::<ambition_platformer2d::held_items::BagSpendsSinceCheckpoint>().spends().len(),
            rows_of_the_played_rooms(world).map(|(id, row)| format!("{id} {row:?}")).collect(),
        )
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_reading = read(&sim);

    sim.step_frame(ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK).hold(ControlButton::SHIELD), ..ControlFrame::default() });
    for _ in 0..30 {
        sim.step(crate::common::base());
    }
    let after_throw = read(&sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    // The replay: Alice holds the sword and does not throw it.
    for _ in 0..30 {
        sim.step(crate::common::base());
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    let after_replay = read(&sim);
    sim.world_mut().insert_resource(rows);
    [at_n_reading, after_throw, after_replay]
}

/// ISL-2d, the shared bag: a room that rewinds puts back in the bag what it
/// threw after the tick it was saved at, and takes the thrown object out of
/// the occurrence ledger. Without the ledger half, the replay found the
/// object's `Placed` row with no object and wrote it `Consumed`: a mint that
/// never existed, remembered ended.
#[test]
fn a_rewound_room_puts_back_the_throw_its_replay_does_not_make() {
    let [at_n, after_throw, after_replay] = a_throw_made_only_before_the_rewind(true);
    assert_eq!((at_n.0, at_n.1, at_n.2.len()), (1, 0, 0), "premise: one in the bag, nothing spent, no rows at N");
    assert_eq!((after_throw.0, after_throw.1, after_throw.2.len()), (0, 1, 1), "premise: the throw spends one and places a mint");
    assert_eq!(after_replay, at_n, "the replay did not throw, and the bag, the spends or the ledger say it did");
}

/// The control: without the retraction the bag stays spent. Run it beside the
/// witness when the retraction changes; it is not a suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the retraction changes"]
fn without_the_retraction_the_throw_stays_spent() {
    let [_, _, after_replay] = a_throw_made_only_before_the_rewind(false);
    assert_eq!((after_replay.0, after_replay.1), (0, 1), "the bag came back without the retraction");
    assert_eq!(after_replay.2.len(), 1, "the mint's row went without the retraction: {:?}", after_replay.2);
}

/// What the world says of the boss: (its save row cleared, alive, defeats
/// since the checkpoint, the occurrence ledger's rows, the room save writes
/// held).
type BossReading = (bool, Option<bool>, usize, usize, usize);

/// CW3, a boss defeat: a mockingbird in Alice's room (`basement_breakables`,
/// Bob in the hub, rooms rewinding alone) is killed in the window, while the
/// host has confirmed no tick of it. The kill records the defeat and holds
/// its save row, which the room reads meanwhile, so the boss stays down. The
/// room rewinds to before the kill and replays WITHOUT it; then the boundary
/// confirms every tick. Returns the readings at N, after the kill, and after
/// the replay and the confirmation.
fn a_boss_killed_only_before_the_rewind(retract: bool) -> [BossReading; 3] {
    use crate::boss_lifecycle::{boss_alive, boss_cleared, force_kill_boss, spawn_mockingbird};
    use crate::pickup_regrowth_across_rooms::{HUB, ROOM as BOSS_ROOM};
    const BOSS: &str = "alices_rewound_boss";
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        BOSS_ROOM,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::breakable_respawn_across_rooms::cross_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    spawn_mockingbird(&mut sim, BOSS);
    sim.step(crate::common::base());
    {
        let world = sim.world_mut();
        let boss = world
            .query::<(Entity, &ambition_platformer2d::boss_encounter::BossConfig)>()
            .iter(world)
            .find(|(_, config)| config.id == BOSS)
            .map(|(entity, _)| entity)
            .expect("the boss reached the world");
        world.entity_mut(boss).insert(InRoomInstance(room));
    }
    for _ in 0..15 {
        sim.step(crate::common::base());
    }
    let read = |sim: &mut Platformer2dSimHarness| -> BossReading {
        (
            boss_cleared(sim, BOSS),
            boss_alive(sim.world_mut(), BOSS),
            sim.world().resource::<ambition_platformer2d::combat::defeats_since_checkpoint::BossDefeatsSinceCheckpoint>().defeats().count(),
            rows_of_the_played_rooms(sim.world()).count(),
            sim.world().resource::<ambition_platformer2d::platformer::lifecycle::HeldSaveWrites>().len(),
        )
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_reading = read(&mut sim);
    // Rooms rewind alone from here, and nothing after N is confirmed.
    let tick_n = at_n.0 .0 as i32;
    sim.world_mut().insert_resource(ambition_platformer2d::platformer::lifecycle::SimulationIslands);
    sim.world_mut().insert_resource(ambition_platformer2d::engine_core::ConfirmedFrameBoundary {
        current: tick_n, confirmed: tick_n, session: 0,
    });

    force_kill_boss(&mut sim, BOSS);
    for _ in 0..120 {
        sim.step(crate::common::base());
    }
    let after_kill = read(&mut sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    // The replay: nobody kills the boss.
    for _ in 0..30 {
        sim.step(crate::common::base());
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    // Every tick is confirmed now: what is still held settles.
    sim.world_mut().remove_resource::<ambition_platformer2d::engine_core::ConfirmedFrameBoundary>();
    for _ in 0..3 {
        sim.step(crate::common::base());
    }
    let after_replay = read(&mut sim);
    sim.world_mut().insert_resource(rows);
    [at_n_reading, after_kill, after_replay]
}

/// CW3: a room that rewinds alone holds a boss defeat's save row until its
/// tick is confirmed, and reads it meanwhile, so the boss stays down. A
/// rewind before then drops it with the defeat's record: the row never
/// reaches the save, and no other room could have read it.
#[test]
fn a_rewound_room_takes_back_the_boss_defeat_its_replay_does_not_make() {
    let [at_n, after_kill, after_replay] = a_boss_killed_only_before_the_rewind(true);
    assert_eq!(at_n, (false, Some(true), 0, 0, 0), "premise: the boss is alive and uncleared at N");
    assert_eq!(
        (after_kill.0, after_kill.1, after_kill.2, after_kill.4),
        (false, Some(false), 1, 1),
        "premise: the kill records the defeat and holds its row, and the boss stays down"
    );
    assert_eq!(after_replay, at_n, "the replay did not kill the boss, and the world says it did");
}

/// The control: without the retraction the held row settles once its tick is
/// confirmed. Run it beside the witness when the hold changes; it is not a
/// suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the hold changes"]
fn without_the_retraction_the_boss_stays_defeated() {
    let [_, _, after_replay] = a_boss_killed_only_before_the_rewind(false);
    assert_eq!((after_replay.0, after_replay.2, after_replay.4), (true, 1, 0), "the held defeat did not settle");
}

/// ISL-2d, the world-time schedule: (the regrowing heart's due time, the
/// clock at its collection in the window, the clock at its collection in the
/// replay). The window takes it late; the replay takes it on its first steps.
fn a_regrowth_taken_at_another_time_in_the_replay(retract: bool) -> (Option<f32>, f32, f32) {
    use crate::pickup_regrowth_across_rooms::{collect, HEART, HUB, ROOM as HEART_ROOM};
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        HEART_ROOM,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::breakable_respawn_across_rooms::cross_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());

    for _ in 0..40 {
        sim.step(crate::common::base());
    }
    let taken_in_window = collect(&mut sim, HEART);
    for _ in 0..5 {
        sim.step(crate::common::base());
    }

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    let taken_in_replay = collect(&mut sim, HEART);
    for _ in 0..5 {
        sim.step(crate::common::base());
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    let feature = heart_feature(&mut sim);
    let due = ambition_platformer2d::platformer::lifecycle::session_world_component::<
        ambition_platformer2d::world_returns::WorldTimeSchedule,
    >(sim.world())
    .expect("the session root carries the schedule")
    .due(HEART_ROOM, &feature);
    sim.world_mut().insert_resource(rows);
    (due, taken_in_window, taken_in_replay)
}

/// The authored id of the regrowing heart, the schedule's key.
fn heart_feature(sim: &mut Platformer2dSimHarness) -> String {
    let world = sim.world_mut();
    world
        .query::<(&ambition_platformer2d::combat::components::FeatureName, &ambition_platformer2d::combat::components::FeatureId)>()
        .iter(world)
        .find(|(name, _)| name.0.as_str() == crate::pickup_regrowth_across_rooms::HEART)
        .map(|(_, id)| id.as_str().to_string())
        .expect("the room authors the regrowing heart")
}

/// ISL-2d: a room that rewinds puts back the due times it wrote after the
/// tick it was saved at. The replay takes the regrowing heart (4 s) at
/// another time than the window did, on its first steps, before the mirror
/// could forget the window's record; without the retraction (the control)
/// the record keeps the window's due time, measured 2026-11-10: 6.22 s for a
/// heart the replay took at 1.57 s.
#[test]
fn a_rewound_room_keeps_the_regrowth_time_of_its_replay() {
    let (due, window, replay) = a_regrowth_taken_at_another_time_in_the_replay(true);
    assert!(window - replay > 0.3, "premise: the replay takes the heart earlier than the window: {replay} against {window}");
    let due = due.expect("the replay's take schedules a regrowth");
    assert!((due - replay - 4.0).abs() < 0.1, "the regrowth is due at {due}, not 4 s after the replay's take at {replay}");
}

/// The control: without the retraction the window's due time stays. Run it
/// beside the witness when the retraction changes; it is not a suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the retraction changes"]
fn without_the_retraction_the_window_s_regrowth_time_stays() {
    let (due, window, _) = a_regrowth_taken_at_another_time_in_the_replay(false);
    let due = due.expect("a regrowth is scheduled");
    assert!((due - window - 4.0).abs() < 0.1, "the window's due time went without the retraction: {due} for a take at {window}");
}

/// ⭐ CW2: THE SHARED BAG DECIDES EACH CELL ONCE, WHEN NO REPLAY CAN TAKE ITS
/// TICK BACK. On a host that rewinds guest rooms, Alice (hub) and Bob (lab)
/// share the bag. A grant or a cell use from either room is a proposal the
/// bag decides when its tick is confirmed:
///
/// 1. A grant Alice's room may still rewind is not in the bag, so Bob's use
///    cannot spend it. Her late input rewinds her room, the replay does not
///    grant, and Bob's use is refused. Nothing was minted to repair it.
/// 2. A confirmed grant gives one cell, and two uses on one tick compete for
///    it: one body is healed, the other refused.
/// 3. A use whose body the cell does nothing for at its cut (no health)
///    returns the cell when the cut is confirmed.
/// 4. A rewind of Bob's room across the cut where his cell was spent heals
///    him again in the replay without taking a second cell; the cell is
///    consumed once the cut is confirmed.
///
/// The follow-up (authority under pressure):
///
/// 5. Alice's predicted room spends its proposal credits; one more grant is
///    refused, not held and not given now. Bob's room keeps all its credits.
///    Her rewind takes the grants back, and Bob's use finds no cell.
/// 6. With Bob's credits spent, his use of a committed cell is refused: the
///    bag and his health are as they were.
/// 7. A cell allocated to a body it does nothing for stays out of the bag
///    while its cut is unconfirmed, with Bob's credits spent. A rewind of his
///    room over the cut disposes of it again, and it returns once.
#[test]
fn the_shared_bag_decides_each_cell_once_its_tick_is_confirmed() {
    use ambition_hosted_world::bevy_replicon::prelude::{ClientId, FromClient, RepliconPlugins, ServerPlugin};
    use ambition_hosted_world::{GuestInput, GuestSeat, HostedRole, HostedWorldPlugin, RewindsGuestRooms, RoomRollbackStats};
    use ambition_platformer2d::characters::actor::BodyHealth;
    use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
    use ambition_platformer2d::item::{Item, ItemGrantRequested, OwnedItems};
    use ambition_platformer2d::item_runtime::committed_bag::{
        cell_takes_effect, proposing_room, HeldBagOperations, PROPOSAL_CREDITS_PER_ROOM,
    };
    use ambition_platformer2d::items::ItemUseRequested;
    use bevy::app::PluginGroup as _;

    let mut host = Platformer2dSimHarness::build(fixed_60hz_room_options(ROOM), |app, options| {
        ambition_app::rl_sim::ambition_sim_composition(app, options)?;
        app.add_plugins((RepliconPlugins.set(ServerPlugin::new(bevy::prelude::PostUpdate)), HostedWorldPlugin { role: HostedRole::Host }));
        app.finish();
        app.cleanup();
        Ok(())
    })
    .expect("the room boots");
    bob_beside_alice(&mut host, ROOM, Some(PlayerSlot(1)));
    for _ in 0..20 {
        host.drive_seat(0, ControlFrame::default());
        host.drive_seat(1, ControlFrame::default());
        host.app_mut().update();
    }
    alice_on_the_hub_door(&mut host);
    for frame in 1..=60 {
        host.drive_seat(0, alice_leaves(frame));
        host.drive_seat(1, ControlFrame::default());
        host.app_mut().update();
    }
    let (hub, lab) = where_they_are(&mut host);
    assert!(hub.is_some() && lab.flatten().is_some() && hub != lab.flatten(), "the premise: two rooms");

    host.world_mut().insert_resource(RewindsGuestRooms);
    let clients = [0, 1].map(|seat| host.world_mut().spawn(GuestSeat(PlayerSlot(seat))).id());
    let send = |host: &mut Platformer2dSimHarness, seat: usize, tick: u64, frame: ControlFrame| {
        host.world_mut().write_message(FromClient {
            client_id: ClientId::Client(clients[seat]),
            message: GuestInput { sequence: tick, tick, frame },
        });
    };
    let next = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0 + 1;
    let quiet = ControlFrame::default;
    let step = || ControlFrame { axis_x: 1.0, ..Default::default() };
    let both = |host: &mut Platformer2dSimHarness, ticks: usize| {
        for _ in 0..ticks {
            let tick = next(host);
            send(host, 0, tick, quiet());
            send(host, 1, tick, quiet());
            host.app_mut().update();
        }
    };
    let only = |host: &mut Platformer2dSimHarness, seat: usize, ticks: usize| {
        for _ in 0..ticks {
            let tick = next(host);
            send(host, seat, tick, quiet());
            host.app_mut().update();
        }
    };
    let body = |host: &mut Platformer2dSimHarness, seat: u8| {
        let world = host.world_mut();
        world.query::<(Entity, &DrivingParticipant)>().iter(world).find(|(_, driver)| driver.0 == PlayerSlot(seat)).unwrap().0
    };
    let (alice, bob) = (body(&mut host, 0), body(&mut host, 1));
    let hp = |host: &Platformer2dSimHarness, body: Entity| host.world().get::<BodyHealth>(body).map(|health| health.health.current);
    let hurt = |host: &mut Platformer2dSimHarness, body: Entity| host.world_mut().get_mut::<BodyHealth>(body).unwrap().health.current = 1;
    let cells = |host: &Platformer2dSimHarness| host.world().resource::<OwnedItems>().count(ambition_platformer2d::items::test_item("healthcell"));
    let held = |host: &Platformer2dSimHarness| host.world().resource::<HeldBagOperations>().len();
    let outcomes = |host: &Platformer2dSimHarness| -> Vec<&'static str> {
        host.world().resource::<HeldBagOperations>().decisions().iter().map(|row| row.outcome).collect()
    };
    let rewinds = |host: &Platformer2dSimHarness| host.world().resource::<RoomRollbackStats>().rewinds;
    let grant_from = |host: &mut Platformer2dSimHarness, seat: u8, item: Item| {
        host.world_mut().write_message(ItemGrantRequested { item, count: 1, participant: Some(PlayerSlot(seat)) });
    };
    let grant = |host: &mut Platformer2dSimHarness| grant_from(host, 0, ambition_platformer2d::items::test_item("healthcell"));
    let use_cell = |host: &mut Platformer2dSimHarness, seat: u8| {
        host.world_mut().write_message(ItemUseRequested { participant: PlayerSlot(seat), item: ambition_platformer2d::items::test_item("healthcell") });
    };

    let all = cells(&host);
    host.world_mut().resource_mut::<OwnedItems>().take(ambition_platformer2d::items::test_item("healthcell"), all);
    hurt(&mut host, alice);
    hurt(&mut host, bob);
    both(&mut host, 5);
    assert_eq!((cells(&host), hp(&host, alice), hp(&host, bob)), (0, Some(1), Some(1)), "the premise: an empty bag, two hurt bodies");

    // 1. Alice's input stops arriving. Her conversation's grant waits for
    //    it: the bag does not show the grant. Bob's use waits only for his
    //    own room's history (ISL-3b/CW4), so it is decided while her grant is
    //    held, against a bag without the grant: Bob is not healed.
    let alices_gap = next(&host);
    only(&mut host, 1, 3);
    grant(&mut host);
    only(&mut host, 1, 1);
    use_cell(&mut host, 1);
    only(&mut host, 1, 1);
    assert_eq!(held(&host), 2, "the premise: the use's tick is not yet confirmed in Bob's room");
    let mut waited = 0;
    while held(&host) == 2 && waited < 10 {
        only(&mut host, 1, 1);
        waited += 1;
    }
    assert_eq!(held(&host), 1, "Bob's use waited for Alice's input in another room");
    assert!(waited <= 1, "Bob's use waited {waited} more ticks than its own input needs");
    assert_eq!(outcomes(&host), vec!["bag_empty"], "Bob's use found a bag without the held grant");
    assert_eq!((cells(&host), hp(&host, bob)), (0, Some(1)), "a grant a replay may take back is not in the bag");
    // Her late input differs from the prediction: her room rewinds to before
    // the grant, and the replay does not grant.
    let before = rewinds(&host);
    let now = next(&host);
    send(&mut host, 0, alices_gap, step());
    for tick in alices_gap + 1..=now {
        send(&mut host, 0, tick, quiet());
    }
    send(&mut host, 1, now, quiet());
    host.app_mut().update();
    assert!(rewinds(&host) > before, "the premise: Alice's late input rewinds her room");
    both(&mut host, 3);
    assert_eq!(held(&host), 0);
    assert_eq!(outcomes(&host), vec!["bag_empty"], "the grant never was");
    assert_eq!((cells(&host), hp(&host, bob)), (0, Some(1)), "nothing minted, nothing healed");

    // 2. A confirmed grant gives one cell; two uses on one tick compete.
    grant(&mut host);
    both(&mut host, 3);
    assert_eq!(cells(&host), 1, "the confirmed grant is in the bag");
    use_cell(&mut host, 0);
    use_cell(&mut host, 1);
    both(&mut host, 3);
    assert_eq!(&outcomes(&host)[1..], ["granted", "allocated", "bag_empty", "consumed"]);
    let healed = [hp(&host, alice), hp(&host, bob)].iter().filter(|hp| **hp > Some(1)).count();
    assert_eq!((cells(&host), healed), (0, 1), "one cell, one heal");

    // 3. A body the cell does nothing for at its cut leaves the cell unused,
    //    and the cell returns.
    grant(&mut host);
    both(&mut host, 3);
    hurt(&mut host, alice);
    hurt(&mut host, bob);
    use_cell(&mut host, 1);
    let health = host.world_mut().entity_mut(bob).take::<BodyHealth>().expect("Bob has health");
    both(&mut host, 4);
    assert_eq!(&outcomes(&host)[5..], ["granted", "allocated", "returned"]);
    assert_eq!(cells(&host), 1, "the refused heal lost no cell");
    host.world_mut().entity_mut(bob).insert(health);
    both(&mut host, 2);

    // 4. Bob's use is decided while his room is still predicted: his input
    //    stops after the use, and the late input rewinds across the cut.
    let alices_gap = next(&host);
    use_cell(&mut host, 1);
    only(&mut host, 1, 2);
    let bobs_gap = next(&host);
    for _ in 0..4 {
        host.app_mut().update();
    }
    let now = next(&host);
    for tick in alices_gap..=now {
        send(&mut host, 0, tick, quiet());
    }
    host.app_mut().update();
    assert_eq!(&outcomes(&host)[8..], ["allocated"], "the use is decided once its tick is confirmed");
    let after_heal = hp(&host, bob);
    assert!(after_heal > Some(1), "the allocated cell heals Bob at its cut");
    // Bob's late input rewinds his room to before the cut, and the replay
    // spends the allocation again.
    let before = rewinds(&host);
    let now = next(&host);
    send(&mut host, 1, bobs_gap, step());
    for tick in bobs_gap + 1..=now {
        send(&mut host, 1, tick, quiet());
    }
    send(&mut host, 0, now, quiet());
    host.app_mut().update();
    assert!(rewinds(&host) > before, "the premise: Bob's late input rewinds his room");
    both(&mut host, 3);
    assert_eq!(&outcomes(&host)[8..], ["allocated", "consumed"], "the replay decides nothing again; the cut settles once");
    assert_eq!((cells(&host), hp(&host, bob)), (0, after_heal), "one cell spent, Bob healed once, in the replay as before it");

    let room_of = |host: &Platformer2dSimHarness, body: Entity| proposing_room(host.world(), body).expect("a room that rewinds alone");
    let credits = |host: &Platformer2dSimHarness, room, tick| host.world().resource::<HeldBagOperations>().credits(room, tick);
    let tick_now = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0;
    let (alice_room, bob_room) = (room_of(&host, alice), room_of(&host, bob));
    let late = |host: &mut Platformer2dSimHarness, seat: usize, gap: u64| {
        let before = rewinds(host);
        let now = next(host);
        send(host, seat, gap, step());
        for tick in gap + 1..=now {
            send(host, seat, tick, quiet());
        }
        send(host, 1 - seat, now, quiet());
        host.app_mut().update();
        assert!(rewinds(host) > before, "the premise: the late input rewinds seat {seat}'s room");
    };

    // 5. Alice's room spends its credits; one more grant is refused.
    let decided = outcomes(&host).len();
    let alices_gap = next(&host);
    only(&mut host, 1, 1);
    for _ in 0..PROPOSAL_CREDITS_PER_ROOM {
        grant(&mut host);
    }
    only(&mut host, 1, 1);
    let filled_at = tick_now(&host);
    assert_eq!(credits(&host, alice_room, filled_at), 0, "Alice's room spent its credits");
    assert_eq!(credits(&host, bob_room, filled_at), PROPOSAL_CREDITS_PER_ROOM, "another room's queue spends none of Bob's");
    grant(&mut host);
    only(&mut host, 1, 1);
    assert_eq!(held(&host), PROPOSAL_CREDITS_PER_ROOM, "the grant past her credits is refused, not held");
    assert_eq!(cells(&host), 0, "and not given now either");
    use_cell(&mut host, 1);
    only(&mut host, 1, 1);
    late(&mut host, 0, alices_gap);
    both(&mut host, 3);
    assert_eq!(held(&host), 0);
    assert_eq!(&outcomes(&host)[decided..], ["bag_empty"], "no grant a rewind took back funded Bob's use");
    assert_eq!(cells(&host), 0);

    // 6. With Bob's credits spent, his use of a committed cell is refused.
    grant(&mut host);
    both(&mut host, 3);
    assert_eq!(cells(&host), 1, "the premise: one committed cell");
    hurt(&mut host, bob);
    both(&mut host, 1);
    let decided = outcomes(&host).len();
    let bobs_gap = next(&host);
    only(&mut host, 0, 1);
    for _ in 0..PROPOSAL_CREDITS_PER_ROOM {
        grant_from(&mut host, 1, ambition_platformer2d::items::test_item("healthcell"));
    }
    only(&mut host, 0, 1);
    assert_eq!(credits(&host, bob_room, tick_now(&host)), 0, "Bob's room spent its credits");
    use_cell(&mut host, 1);
    only(&mut host, 0, 1);
    assert_eq!(held(&host), PROPOSAL_CREDITS_PER_ROOM, "the use is refused, not held");
    assert_eq!((cells(&host), hp(&host, bob)), (1, Some(1)), "the refused use took no cell and healed no one");
    late(&mut host, 1, bobs_gap);
    both(&mut host, 3);
    assert_eq!((held(&host), outcomes(&host).len()), (0, decided), "his rewind took the grants back; nothing was decided");
    assert_eq!((cells(&host), hp(&host, bob)), (1, Some(1)));

    // 7. A Mana Cell allocated to Bob, who holds no Mana, stays out of the
    //    bag until its cut is confirmed, then returns once.
    assert!(!cell_takes_effect(host.world(), bob, ambition_platformer2d::items::test_item("manacell")), "the premise: a Mana Cell does nothing for Bob");
    grant_from(&mut host, 0, ambition_platformer2d::items::test_item("manacell"));
    both(&mut host, 3);
    let manas = |host: &Platformer2dSimHarness| host.world().resource::<OwnedItems>().count(ambition_platformer2d::items::test_item("manacell"));
    let committed = manas(&host);
    assert!(committed >= 1, "the premise: a committed Mana Cell");
    let decided = outcomes(&host).len();
    let alices_gap = next(&host);
    host.world_mut().write_message(ItemUseRequested { participant: PlayerSlot(1), item: ambition_platformer2d::items::test_item("manacell") });
    only(&mut host, 1, 2);
    let bobs_gap = next(&host);
    for _ in 0..4 {
        host.app_mut().update();
    }
    let now = next(&host);
    for tick in alices_gap..=now {
        send(&mut host, 0, tick, quiet());
    }
    host.app_mut().update();
    assert_eq!(&outcomes(&host)[decided..], ["allocated"], "the use is decided while Bob's room is predicted");
    for _ in 0..PROPOSAL_CREDITS_PER_ROOM {
        grant_from(&mut host, 1, ambition_platformer2d::items::test_item("healthcell"));
    }
    host.app_mut().update();
    assert_eq!(credits(&host, bob_room, tick_now(&host)), 0, "the premise: Bob's credits are spent");
    assert_eq!(manas(&host), committed - 1, "the unused cell is not refunded before its cut is confirmed");
    assert_eq!(host.world().resource::<HeldBagOperations>().open_allocations(), 1);
    // His late input rewinds his room over the cut and confirms it in the
    // same update: the replay disposes of the cell again, and it settles once.
    late(&mut host, 1, bobs_gap);
    assert_eq!(&outcomes(&host)[decided..], ["allocated", "returned"], "one debit, one settlement");
    both(&mut host, 3);
    assert_eq!(&outcomes(&host)[decided..], ["allocated", "returned"], "a settled allocation does not settle again");
    assert_eq!((manas(&host), host.world().resource::<HeldBagOperations>().open_allocations()), (committed, 0));

    // 8. A use that enters as a stamped host intent, as a menu's does, is
    //    admitted again by the replay that takes it back: Bob's late input
    //    rewinds his room across the use, the replay makes the same
    //    proposal, and it is decided once. (The injected requests above are
    //    messages a replay does not repeat.)
    assert_eq!((cells(&host), hp(&host, bob)), (1, Some(1)), "the premise: one committed cell, Bob hurt");
    let decided = outcomes(&host).len();
    let bobs_gap = next(&host);
    only(&mut host, 0, 1);
    ambition_platformer2d::platformer::host_intents::write_host_intent(
        host.world_mut(),
        ItemUseRequested { participant: PlayerSlot(1), item: ambition_platformer2d::items::test_item("healthcell") },
    );
    only(&mut host, 0, 1);
    assert_eq!(held(&host), 1, "the premise: the stamped use is held");
    late(&mut host, 1, bobs_gap);
    both(&mut host, 3);
    assert_eq!(&outcomes(&host)[decided..], ["allocated", "consumed"], "the replayed admission is decided once");
    assert_eq!(cells(&host), 0, "one cell spent");
    assert!(hp(&host, bob) > Some(1), "Bob healed by the use his replay admitted");

    // 9. A recipient whose room retires before the cut gets nothing, and the
    //    cell returns once. Bob presses his room's door to Alice's room and
    //    then uses a cell. A crossing commits at a confirmed frame, so both
    //    inputs arrive up to the tick before the use, and Bob's then stops:
    //    Bob's crossing commits and his room, which nobody holds now, retires
    //    while the use's tick is still unconfirmed.
    use crate::two_players_two_live_rooms::{door_of, live_rooms, put_bob_at};
    use ambition_platformer2d::engine_core::AabbExt as _;
    grant(&mut host);
    both(&mut host, 3);
    hurt(&mut host, bob);
    both(&mut host, 1);
    assert_eq!((cells(&host), hp(&host, bob)), (1, Some(1)), "the premise: one committed cell, Bob hurt");
    crate::common::doors_cross_at_once(&mut host);
    let hub_id = live_rooms(&mut host).into_iter().find(|(room, _)| Some(*room) == hub).expect("Alice's room is live").1;
    let door = door_of(&mut host, ROOM, &hub_id).aabb.center();
    put_bob_at(&mut host, door);
    both(&mut host, 1);
    let decided = outcomes(&host).len();
    let alices_gap = next(&host);
    let press = ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::INTERACT).hold(ControlButton::INTERACT), ..Default::default() };
    for _ in 0..3 {
        let tick = next(&host);
        send(&mut host, 1, tick, press);
        host.app_mut().update();
    }
    let use_tick = next(&host);
    use_cell(&mut host, 1);
    only(&mut host, 1, 1);
    assert_eq!(held(&host), 1, "the premise: the use is held");
    assert_eq!(live_rooms(&mut host).len(), 2, "the premise: the crossing waits for its frame to be confirmed");
    for tick in alices_gap..use_tick {
        send(&mut host, 0, tick, quiet());
    }
    for _ in 0..6 {
        host.app_mut().update();
    }
    assert_eq!(
        (live_rooms(&mut host).len(), where_they_are(&mut host).1),
        (1, Some(hub)),
        "the premise: Bob joined Alice's room and his own retired"
    );
    assert_eq!((held(&host), cells(&host)), (1, 1), "the premise: the use still waits for its cut, and debits nothing before it");
    let now = next(&host);
    for tick in use_tick..=now {
        send(&mut host, 0, tick, quiet());
        if tick > use_tick {
            send(&mut host, 1, tick, quiet());
        }
    }
    host.app_mut().update();
    assert_eq!(&outcomes(&host)[decided..], ["allocated"], "the use is decided at its cut");
    assert_eq!((cells(&host), hp(&host, bob)), (0, Some(1)), "the allocation leaves the bag and heals no one at another address");
    both(&mut host, 1);
    assert_eq!(&outcomes(&host)[decided..], ["allocated", "returned"], "the recipient's retired room settled the cell unused");
    assert_eq!(host.world().resource::<HeldBagOperations>().open_allocations(), 0);
    both(&mut host, 3);
    assert_eq!(&outcomes(&host)[decided..], ["allocated", "returned"], "a settled allocation does not settle again");
    assert_eq!((cells(&host), hp(&host, bob)), (1, Some(1)), "the cell came back once and healed no one");

    // 10. CW3: Bob buys a cell from a merchant while his room is predicted.
    //     The deal is decided once its tick is confirmed: his room pays at
    //     the cut, and the bag receives the cell only at settlement. His late
    //     input rewinds his room across the cut; the replay pays again from
    //     the restored wallet, and the deal settles once.
    use ambition_platformer2d::characters::actor::BodyWallet;
    use ambition_platformer2d::item::shop::{ShopSide, ShopTransactionRequested};
    let bob = body(&mut host, 1);
    host.world_mut().entity_mut(bob).insert(BodyWallet { balance: 30 });
    let purse = |host: &Platformer2dSimHarness| host.world().get::<BodyWallet>(bob).map(|wallet| wallet.balance);
    both(&mut host, 2);
    let (decided, before) = (outcomes(&host).len(), cells(&host));
    let alices_gap = next(&host);
    host.world_mut().write_message(ShopTransactionRequested {
        participant: Some(PlayerSlot(1)),
        item: ambition_platformer2d::items::test_item("healthcell"),
        price: 10,
        side: ShopSide::Buy,
    });
    only(&mut host, 1, 2);
    assert_eq!((held(&host), purse(&host), cells(&host)), (1, Some(30), before), "a proposed deal changes neither the wallet nor the bag");
    let bobs_gap = next(&host);
    for _ in 0..4 {
        host.app_mut().update();
    }
    let now = next(&host);
    for tick in alices_gap..=now {
        send(&mut host, 0, tick, quiet());
    }
    host.app_mut().update();
    assert_eq!(&outcomes(&host)[decided..], ["allocated"], "the deal is decided while Bob's room is predicted");
    assert_eq!((purse(&host), cells(&host)), (Some(20), before), "his room pays at the cut; the bag has not received yet");
    late(&mut host, 1, bobs_gap);
    both(&mut host, 3);
    assert_eq!(&outcomes(&host)[decided..], ["allocated", "consumed"], "the replay decides nothing again; the deal settles once");
    assert_eq!((purse(&host), cells(&host)), (Some(20), before + 1), "one payment, in the replay as before it; one cell received");
}

/// A host that rewinds guest rooms, with both seats as guests: Alice in the
/// hub, Bob in `switch_lab`. Returns the host, the hub, the lab, the two
/// guest clients and Alice's body, after five ticks of on-time input.
fn guests_in_two_rooms() -> (Platformer2dSimHarness, LiveRoomInstance, LiveRoomInstance, [Entity; 2], Entity) {
    guests_in_two_rooms_with(|_| {})
}

/// [`guests_in_two_rooms`], in an App that `extend` adds to.
pub(crate) fn guests_in_two_rooms_with(
    extend: impl Fn(&mut bevy::prelude::App),
) -> (Platformer2dSimHarness, LiveRoomInstance, LiveRoomInstance, [Entity; 2], Entity) {
    use ambition_hosted_world::bevy_replicon::prelude::{RepliconPlugins, ServerPlugin};
    use ambition_hosted_world::{GuestSeat, HostedRole, HostedWorldPlugin, RewindsGuestRooms};
    use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
    use bevy::app::PluginGroup as _;

    let mut host = Platformer2dSimHarness::build(fixed_60hz_room_options(ROOM), |app, options| {
        ambition_app::rl_sim::ambition_sim_composition(app, options)?;
        app.add_plugins((RepliconPlugins.set(ServerPlugin::new(bevy::prelude::PostUpdate)), HostedWorldPlugin { role: HostedRole::Host }));
        extend(app);
        app.finish();
        app.cleanup();
        Ok(())
    })
    .expect("the room boots");
    bob_beside_alice(&mut host, ROOM, Some(PlayerSlot(1)));
    for _ in 0..20 {
        host.drive_seat(0, ControlFrame::default());
        host.drive_seat(1, ControlFrame::default());
        host.app_mut().update();
    }
    alice_on_the_hub_door(&mut host);
    for frame in 1..=60 {
        host.drive_seat(0, alice_leaves(frame));
        host.drive_seat(1, ControlFrame::default());
        host.app_mut().update();
    }
    let (hub, lab) = where_they_are(&mut host);
    let (hub, lab) = (hub.expect("Alice has a room"), lab.flatten().expect("Bob has a room"));
    assert_ne!(hub, lab, "the premise: two rooms");
    let alice = {
        let world = host.world_mut();
        world.query::<(Entity, &DrivingParticipant)>().iter(world).find(|(_, driver)| driver.0 == PlayerSlot(0)).unwrap().0
    };
    host.world_mut().insert_resource(RewindsGuestRooms);
    let clients = [0, 1].map(|seat| host.world_mut().spawn(GuestSeat(PlayerSlot(seat))).id());
    for _ in 0..5 {
        let tick = host.world().resource::<SimTick>().0 + 1;
        guest_sends(&mut host, clients, 0, tick, ControlFrame::default());
        guest_sends(&mut host, clients, 1, tick, ControlFrame::default());
        host.app_mut().update();
    }
    (host, hub, lab, clients, alice)
}

/// Guest `seat`'s input for `tick` reaches the host.
pub(crate) fn guest_sends(host: &mut Platformer2dSimHarness, clients: [Entity; 2], seat: usize, tick: u64, frame: ControlFrame) {
    use ambition_hosted_world::bevy_replicon::prelude::{ClientId, FromClient};
    use ambition_hosted_world::GuestInput;
    host.world_mut().write_message(FromClient { client_id: ClientId::Client(clients[seat]), message: GuestInput { sequence: tick, tick, frame } });
}

/// CW3: A ROOM THAT REPLAYS A TICK BEFORE ANOTHER ROOM'S FLAG SETTLED READS
/// THE FLAG AS IT READ IT LIVE. On a host that rewinds guest rooms, a flag
/// written from Bob's room (lab) is held until his room confirms its tick,
/// then settles while Alice's input still lags. Her late input then rewinds
/// her room (hub) across the settlement. Every replayed hub tick up to it
/// reads the flag clear, as it did live (a flag is read from the tick after
/// it settles), and every later tick reads it set. The save holds the flag
/// throughout.
#[test]
fn a_room_replaying_before_another_rooms_flag_settled_reads_what_it_read_live() {
    use ambition_hosted_world::RoomRollbackStats;
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::platformer::lifecycle::{HeldSaveWrites, RoomReplay, RoomWrite};
    use ambition_platformer2d::platformer::schedule::{GameplaySimulationRoot, Platformer2dSimulationPhase, SimScheduleExt};
    use bevy::prelude::{IntoScheduleConfigs as _, Resource};

    const FLAG: &str = "cw3_witness_flag_from_the_lab";

    /// Each tick of Alice's room, live or replayed: the tick, whether it was
    /// a replay, and whether the flag read set.
    #[derive(Resource, Default)]
    struct Read(Vec<(u64, bool, bool)>, Option<Entity>);
    fn record(world: &mut World) {
        let Some(alice) = world.resource::<Read>().1 else { return };
        let room = world.get::<InRoomInstance>(alice).map(|stamp| stamp.0);
        let replay = world.get_resource::<RoomReplay>().copied();
        if replay.is_some_and(|replay| !replay.allows(room)) {
            return;
        }
        let set = world.resource::<AmbitionGameSave>().data().flag(FLAG);
        let tick = world.resource::<SimTick>().0;
        world.resource_mut::<Read>().0.push((tick, replay.is_some(), set));
    }

    let (mut host, _, lab, clients, alice) = guests_in_two_rooms();
    host.world_mut().insert_resource(Read(Vec::new(), Some(alice)));
    let sim = host.app_mut().sim_schedule();
    host.app_mut().add_systems(
        sim,
        record.in_set(GameplaySimulationRoot).after(Platformer2dSimulationPhase::PlayerInput).before(Platformer2dSimulationPhase::WorldPrep),
    );
    let send = |host: &mut Platformer2dSimHarness, seat: usize, tick: u64, frame: ControlFrame| guest_sends(host, clients, seat, tick, frame);
    let next = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0 + 1;
    let flag = |host: &Platformer2dSimHarness| host.world().resource::<AmbitionGameSave>().data().flag(FLAG);
    let held = |host: &Platformer2dSimHarness| host.world().resource::<HeldSaveWrites>().len();

    // Alice's input stops arriving. Bob's room sets the flag; his input for
    // the next tick is late, so the write is held.
    let alices_gap = next(&host);
    for _ in 0..3 {
        let tick = next(&host);
        send(&mut host, 1, tick, ControlFrame::default());
        host.app_mut().update();
    }
    let written = next(&host);
    host.world_mut().write_message(ambition_platformer2d::combat::events::SetFlagsRequested {
        changes: vec![(FLAG.to_string(), true)],
        reply: None,
        written: Some(RoomWrite { room: lab, tick: written }),
    });
    send(&mut host, 1, written, ControlFrame::default());
    host.app_mut().update();
    host.app_mut().update();
    assert_eq!((held(&host), flag(&host)), (1, false), "the premise: the flag waits for Bob's input");
    // Bob's input arrives: his room confirms the writing tick, and the flag
    // settles though Alice's input has still not come.
    let now = next(&host);
    for tick in written + 1..=now {
        send(&mut host, 1, tick, ControlFrame::default());
    }
    host.app_mut().update();
    let settled_at = host.world().resource::<SimTick>().0;
    assert_eq!((held(&host), flag(&host)), (0, true), "the flag waited for Alice's input in another room");
    for _ in 0..3 {
        let tick = next(&host);
        send(&mut host, 1, tick, ControlFrame::default());
        host.app_mut().update();
    }

    // Alice's late input: she stepped where the host predicted her standing.
    // Her room rewinds to before the settlement and replays.
    let rewinds = host.world().resource::<RoomRollbackStats>().rewinds;
    host.world_mut().resource_mut::<Read>().0.clear();
    let now = next(&host);
    send(&mut host, 0, alices_gap, ControlFrame { axis_x: 1.0, ..Default::default() });
    for tick in alices_gap + 1..=now {
        send(&mut host, 0, tick, ControlFrame::default());
    }
    send(&mut host, 1, now, ControlFrame::default());
    host.app_mut().update();
    assert!(host.world().resource::<RoomRollbackStats>().rewinds > rewinds, "the premise: Alice's late input rewinds her room");
    let replayed: Vec<_> = host.world().resource::<Read>().0.iter().filter(|(_, replay, _)| *replay).copied().collect();
    assert!(replayed.iter().any(|(tick, ..)| *tick <= settled_at), "the premise: the replay ran a tick before the flag settled: {replayed:?}");
    assert!(replayed.iter().any(|(tick, ..)| *tick > settled_at), "the premise: the replay ran a tick after the flag settled: {replayed:?}");
    for (tick, _, set) in &replayed {
        assert_eq!(*set, *tick > settled_at, "tick {tick} (settled at {settled_at}) reads what it read live: {replayed:?}");
    }
    assert!(flag(&host), "the save holds the flag after the replay");
}

/// CW3: A SWITCH PRESS IN A ROOM THAT REWINDS ALONE IS HELD, AND ITS OWN ROOM
/// READS IT. Bob presses a toggling switch in his room (lab) while his input
/// is late. The save does not change, the lab reads the switch on and the
/// hub reads it off. A second press toggles the first: the lab reads it off
/// again. Both settle once his input confirms them, and the save ends off.
/// A single press then settles on. A press his rewind takes back (his late
/// input differs from the prediction) never reaches the save.
#[test]
fn a_switch_press_is_held_and_its_own_room_reads_it() {
    use ambition_platformer2d::interaction_runtime::switches::{SwitchActivated, SwitchActivation};
    use ambition_platformer2d::persistence::save::AmbitionGameSave;
    use ambition_platformer2d::platformer::lifecycle::{HeldSaveWrites, SaveBit};
    use ambition_hosted_world::RoomRollbackStats;

    const SWITCH: &str = "cw3_witness_switch";
    let (mut host, hub, lab, clients, _) = guests_in_two_rooms();
    let send = |host: &mut Platformer2dSimHarness, seat: usize, tick: u64, frame: ControlFrame| guest_sends(host, clients, seat, tick, frame);
    let next = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0 + 1;
    let press = |host: &mut Platformer2dSimHarness| {
        host.world_mut().write_message(SwitchActivated {
            subject: None,
            activation: SwitchActivation { id: SWITCH.into(), action: "ToggleFlag".into(), target_encounter: String::new() },
            pos: ambition_platformer2d::engine_core::Vec2::ZERO,
            room: Some(lab),
        });
        // The press is queued on its tick and drained on the next.
        host.app_mut().update();
        host.app_mut().update();
    };
    // (the save's value, as the lab reads it, as the hub reads it, whether
    // anything is held: a press also holds the flags it sets)
    let reading = |host: &Platformer2dSimHarness| {
        let saved = host.world().resource::<AmbitionGameSave>().data().switch(SWITCH);
        let held = host.world().resource::<HeldSaveWrites>();
        let bit = SaveBit::Switch(SWITCH.into());
        let read_in = |room| held.own(room, &bit).unwrap_or(saved);
        (saved, read_in(lab), read_in(hub), !held.is_empty())
    };
    // Both seats on time up to `until`.
    let catch_up = |host: &mut Platformer2dSimHarness, from: u64| {
        let now = next(host);
        for tick in from..=now {
            send(host, 0, tick, ControlFrame::default());
            send(host, 1, tick, ControlFrame::default());
        }
        host.app_mut().update();
        for _ in 0..3 {
            let tick = next(host);
            send(host, 0, tick, ControlFrame::default());
            send(host, 1, tick, ControlFrame::default());
            host.app_mut().update();
        }
    };

    // Two presses while Bob's input is late.
    let gap = next(&host);
    press(&mut host);
    assert_eq!(reading(&host), (false, true, false, true), "the press is held, and only its own room reads it");
    press(&mut host);
    assert_eq!(reading(&host), (false, false, false, true), "the second press toggles the first, as its room reads it");
    catch_up(&mut host, gap);
    assert_eq!(reading(&host), (false, false, false, false), "both settled, in the order pressed");

    // One press settles on.
    let gap = next(&host);
    press(&mut host);
    assert_eq!(reading(&host), (false, true, false, true));
    catch_up(&mut host, gap);
    assert_eq!(reading(&host), (true, true, true, false), "the press settled");

    // A press Bob's rewind takes back: his late input differs from the
    // prediction, and the replay does not press again.
    let gap = next(&host);
    for _ in 0..2 {
        host.app_mut().update();
    }
    press(&mut host);
    assert_eq!(reading(&host), (true, false, true, true), "the premise: the press off is held");
    let rewinds = host.world().resource::<RoomRollbackStats>().rewinds;
    send(&mut host, 1, gap, ControlFrame { axis_x: 1.0, ..Default::default() });
    catch_up(&mut host, gap + 1);
    assert!(host.world().resource::<RoomRollbackStats>().rewinds > rewinds, "the premise: Bob's late input rewinds his room");
    assert_eq!(reading(&host), (true, true, true, false), "the press the rewind took back never reached the save");
}

/// Not a shipped flag: the world sets no flag of this name.
const WITNESS_FLAG: &str = "isl2d_a_room_rewinds_alone_flag";
/// A quest whose first step waits on [`WITNESS_FLAG`].
const WITNESS_QUEST: &str = "isl2d_a_room_rewinds_alone_quest";

/// What the save and the quests say of the witness flag: (the flag, the
/// quest's step, the save's record of it, the room flag writes held).
type FlagReading = (bool, u8, u8, usize);

/// CW3, the save's flags and the quests they move: Alice (in
/// `basement_breakables`, Bob in the hub, rooms rewinding alone) takes a
/// story-flag pickup in the window, while the host has confirmed no tick of
/// it. The room rewinds to before the take and replays WITHOUT it; then the
/// boundary confirms every tick. Returns the readings at N, after the take,
/// and after the replay and the confirmation.
fn a_flag_set_only_before_the_rewind(retract: bool) -> [FlagReading; 3] {
    use crate::pickup_regrowth_across_rooms::{collect, HUB, PLAIN, ROOM as FLAG_ROOM};
    use ambition_platformer2d::persistence::quest::{QuestRegistry, QuestSpec, QuestStepCondition, QuestStepSpec};
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        FLAG_ROOM,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::breakable_respawn_across_rooms::cross_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    // The one-time heart becomes a story flag, and a quest waits on it.
    {
        let world = sim.world_mut();
        let mut pickups = world.query::<(
            &ambition_platformer2d::combat::components::FeatureName,
            &mut ambition_platformer2d::item_runtime::pickups::PickupFeature,
        )>();
        let (_, mut pickup) = pickups
            .iter_mut(world)
            .find(|(name, _)| name.0.as_str() == PLAIN)
            .expect("the room authors the one-time heart");
        pickup.pickup.kind = ambition_platformer2d::interaction::PickupKind::StoryFlag { flag: WITNESS_FLAG.into() };
        let mut quests = world.resource_mut::<QuestRegistry>();
        quests.ensure(QuestSpec::new(
            WITNESS_QUEST,
            "Witness",
            "a quest a room's flag moves",
            vec![
                QuestStepSpec::new("Take it.", QuestStepCondition::FlagSet(WITNESS_FLAG.into())),
                QuestStepSpec::new("Then nothing.", QuestStepCondition::FlagSet("isl2d_never_set".into())),
            ],
        ));
        quests.start(WITNESS_QUEST);
    }
    let read = |sim: &Platformer2dSimHarness| -> FlagReading {
        let world = sim.world();
        let save = world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
        (
            save.data().flag(WITNESS_FLAG),
            world.resource::<QuestRegistry>().get(WITNESS_QUEST).expect("ensured above").step,
            save.data().quest(WITNESS_QUEST).1,
            world.resource::<ambition_platformer2d::platformer::lifecycle::HeldSaveWrites>().len(),
        )
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_reading = read(&sim);
    // Rooms rewind alone from here, and nothing after N is confirmed.
    let tick_n = at_n.0 .0 as i32;
    sim.world_mut().insert_resource(ambition_platformer2d::platformer::lifecycle::SimulationIslands);
    sim.world_mut().insert_resource(ambition_platformer2d::engine_core::ConfirmedFrameBoundary {
        current: tick_n, confirmed: tick_n, session: 0,
    });

    collect(&mut sim, PLAIN);
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let after_take = read(&sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    // The replay: Alice stands still, away from the pickup.
    for _ in 0..20 {
        sim.app_mut().update();
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    // Every tick is confirmed now: what is still held settles.
    sim.world_mut().remove_resource::<ambition_platformer2d::engine_core::ConfirmedFrameBoundary>();
    for _ in 0..3 {
        sim.app_mut().update();
    }
    let after_replay = read(&sim);
    sim.world_mut().insert_resource(rows);
    [at_n_reading, after_take, after_replay]
}

/// CW3: a room that rewinds alone holds the flags it writes until their tick
/// is confirmed, so a rewind before then drops the write: neither the flag
/// nor the quest step it would move reaches the save, and no other room
/// could have read it.
#[test]
fn a_rewound_room_drops_the_flag_its_replay_does_not_set_before_any_room_reads_it() {
    let [at_n, after_take, after_replay] = a_flag_set_only_before_the_rewind(true);
    assert_eq!(at_n, (false, 0, 0, 0), "premise: the flag is clear and the quest at its first step at N");
    assert_eq!(after_take, (false, 0, 0, 1), "premise: the take is held, and the save and the quest do not see it yet");
    assert_eq!(after_replay, (false, 0, 0, 0), "the replay did not take the pickup, and its held write settled anyway");
}

/// The control: without the retraction the held write settles once its tick
/// is confirmed. Run it beside the witness when the hold changes; it is not
/// a suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the hold changes"]
fn without_the_retraction_the_held_flag_settles() {
    let [_, _, after_replay] = a_flag_set_only_before_the_rewind(false);
    assert_eq!(after_replay, (true, 1, 1, 0), "the held write did not settle");
}

/// A quest whose first step waits on the goblin wave's clear.
const CLEAR_QUEST: &str = "isl2d_a_room_rewinds_alone_clear_quest";

/// What the save and the quests say of the goblin wave: (its linked switches
/// that are on in the save, of how many; the quest's step; whether the arena
/// room reads the wave armed; the room save writes held).
type ClearReading = (usize, usize, u8, bool, usize);

/// CW3, a wave encounter's clear: Alice (in `goblin_encounter`, Bob in the
/// hub, rooms rewinding alone) clears the goblin wave in the window, while
/// the host has confirmed no tick of it. The clear greens the wave's linked
/// switches and moves a quest's step; both are held, and the arena reads its
/// own greens meanwhile. The clear is the encounter's `Completed` event,
/// written as the reducer would: its effects on the shared stores are what
/// is under test. The room rewinds to before it and replays WITHOUT it; then
/// the boundary confirms every tick. Returns the readings at N, after the
/// clear, and after the replay and the confirmation.
fn a_wave_cleared_only_before_the_rewind(retract: bool) -> [ClearReading; 3] {
    use crate::pickup_regrowth_across_rooms::HUB;
    use ambition_platformer2d::persistence::quest::{QuestRegistry, QuestSpec, QuestStepCondition, QuestStepSpec};
    const ARENA: &str = "goblin_encounter";
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        ARENA,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::common::walk_through_the_door_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    {
        let mut quests = sim.world_mut().resource_mut::<QuestRegistry>();
        quests.ensure(QuestSpec::new(
            CLEAR_QUEST,
            "Witness",
            "a quest a room's clear moves",
            vec![
                QuestStepSpec::new("Clear it.", QuestStepCondition::EncounterCleared(ARENA.into())),
                QuestStepSpec::new("Then nothing.", QuestStepCondition::FlagSet("isl2d_never_set".into())),
            ],
        ));
        quests.start(CLEAR_QUEST);
    }
    let read = |sim: &Platformer2dSimHarness| -> ClearReading {
        let world = sim.world();
        let index = world.resource::<ambition_platformer2d::interaction_runtime::switches::EncounterSwitchIndex>();
        let mut switches = index.switch_ids_for_encounter(ARENA);
        switches.sort();
        switches.dedup();
        let save = world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>();
        (
            switches.iter().filter(|switch| save.data().switch(switch)).count(),
            switches.len(),
            world.resource::<QuestRegistry>().get(CLEAR_QUEST).expect("ensured above").step,
            index.encounter_armed_in(Some(room), ARENA),
            world.resource::<ambition_platformer2d::platformer::lifecycle::HeldSaveWrites>().len(),
        )
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_reading = read(&sim);
    // Rooms rewind alone from here, and nothing after N is confirmed.
    let tick_n = at_n.0 .0 as i32;
    sim.world_mut().insert_resource(ambition_platformer2d::platformer::lifecycle::SimulationIslands);
    sim.world_mut().insert_resource(ambition_platformer2d::engine_core::ConfirmedFrameBoundary {
        current: tick_n, confirmed: tick_n, session: 0,
    });

    sim.world_mut().write_message(ambition_platformer2d::encounter::EncounterEventMsg {
        encounter: ARENA.into(),
        attempt: 1,
        room: Some(room),
        event: ambition_platformer2d::encounter::EncounterEvent::Completed,
    });
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let after_clear = read(&sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    for _ in 0..20 {
        sim.app_mut().update();
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    // Every tick is confirmed now: what is still held settles.
    sim.world_mut().remove_resource::<ambition_platformer2d::engine_core::ConfirmedFrameBoundary>();
    for _ in 0..3 {
        sim.app_mut().update();
    }
    let after_replay = read(&sim);
    sim.world_mut().insert_resource(rows);
    [at_n_reading, after_clear, after_replay]
}

/// CW3: a room that rewinds alone holds the switch greens and the quest
/// event of its clear until their tick is confirmed, and reads its own
/// greens meanwhile, so the clear does not re-arm its fight. A rewind before
/// then drops them: no switch and no quest step it would move reaches the
/// save, and no other room could have read them.
#[test]
fn a_rewound_room_drops_the_wave_clear_its_replay_does_not_make() {
    let [at_n, after_clear, after_replay] = a_wave_cleared_only_before_the_rewind(true);
    let linked = at_n.1;
    assert!(linked > 0, "premise: the goblin wave has linked switches ({at_n:?})");
    assert_eq!(at_n, (0, linked, 0, true, 0), "premise: no switch on, the wave armed, the quest at its first step at N");
    assert_eq!(
        after_clear,
        (0, linked, 0, false, linked),
        "premise: the clear is held, the save and the quest do not see it, and the arena reads its own greens"
    );
    assert_eq!(after_replay, (0, linked, 0, true, 0), "the replay did not clear the wave, and its held writes settled anyway");
}

/// The control: without the retraction the held clear settles once its tick
/// is confirmed. Run it beside the witness when the hold changes; it is not a
/// suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the hold changes"]
fn without_the_retraction_the_held_wave_clear_settles() {
    let [at_n, _, after_replay] = a_wave_cleared_only_before_the_rewind(false);
    assert_eq!(after_replay, (at_n.1, at_n.1, 1, false, 0), "the held clear did not settle");
}

/// A quest whose first step waits on the one-time heart's collection.
const COLLECT_QUEST: &str = "isl2d_a_room_rewinds_alone_collect_quest";

/// CW3, a quest event that is not a flag: Alice (in `basement_breakables`,
/// Bob in the hub, rooms rewinding alone) takes the one-time heart in the
/// window, which queues its `ItemCollected`, while nothing after N is
/// confirmed. The room rewinds to before the take and replays WITHOUT it;
/// then every tick is confirmed. Returns the quest's step, and the save's
/// record of it, at N, after the take, and after the replay.
fn an_item_collected_only_before_the_rewind(retract: bool) -> [(u8, u8); 3] {
    use crate::pickup_regrowth_across_rooms::{collect, HUB, PLAIN, ROOM as HEART_ROOM};
    use ambition_platformer2d::persistence::quest::{QuestRegistry, QuestSpec, QuestStepCondition, QuestStepSpec};
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_in(
        HUB,
        HEART_ROOM,
        Some(ambition_platformer2d::characters::control::PlayerSlot(1)),
        crate::breakable_respawn_across_rooms::cross_to,
    );
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    {
        let world = sim.world_mut();
        let id = world
            .query::<(
                &ambition_platformer2d::combat::components::FeatureName,
                &ambition_platformer2d::item_runtime::pickups::PickupFeature,
            )>()
            .iter(world)
            .find(|(name, _)| name.0.as_str() == PLAIN)
            .map(|(_, pickup)| pickup.pickup.id.clone())
            .expect("the room authors the one-time heart");
        let mut quests = world.resource_mut::<QuestRegistry>();
        quests.ensure(QuestSpec::new(
            COLLECT_QUEST,
            "Witness",
            "a quest a room's pickup moves",
            vec![
                QuestStepSpec::new("Take it.", QuestStepCondition::ItemCollected(id)),
                QuestStepSpec::new("Then nothing.", QuestStepCondition::FlagSet("isl2d_never_set".into())),
            ],
        ));
        quests.start(COLLECT_QUEST);
    }
    let read = |sim: &Platformer2dSimHarness| -> (u8, u8) {
        let world = sim.world();
        (
            world.resource::<QuestRegistry>().get(COLLECT_QUEST).expect("ensured above").step,
            world.resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>().data().quest(COLLECT_QUEST).1,
        )
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_reading = read(&sim);
    // Rooms rewind alone from here, and nothing after N is confirmed.
    let tick_n = at_n.0 .0 as i32;
    sim.world_mut().insert_resource(ambition_platformer2d::platformer::lifecycle::SimulationIslands);
    sim.world_mut().insert_resource(ambition_platformer2d::engine_core::ConfirmedFrameBoundary {
        current: tick_n, confirmed: tick_n, session: 0,
    });

    collect(&mut sim, PLAIN);
    for _ in 0..10 {
        sim.app_mut().update();
    }
    let after_take = read(&sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    // The replay: Alice stands still, away from the heart.
    for _ in 0..20 {
        sim.app_mut().update();
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    // Every tick is confirmed now: what is still held settles.
    sim.world_mut().remove_resource::<ambition_platformer2d::engine_core::ConfirmedFrameBoundary>();
    for _ in 0..3 {
        sim.app_mut().update();
    }
    let after_replay = read(&sim);
    sim.world_mut().insert_resource(rows);
    [at_n_reading, after_take, after_replay]
}

/// CW3: a room that rewinds alone holds its pickups' quest events until
/// their tick is confirmed, so a rewind before then drops them and the quest
/// never moves.
#[test]
fn a_rewound_room_drops_the_quest_event_of_the_pickup_its_replay_does_not_take() {
    let [at_n, after_take, after_replay] = an_item_collected_only_before_the_rewind(true);
    assert_eq!(at_n.0, 0, "premise: the quest is at its first step at N");
    assert_eq!(after_take, (0, 0), "premise: the take's event is held, unconfirmed");
    assert_eq!(after_replay, (0, 0), "the replay did not take the heart, and its held event settled anyway");
}

/// The control: without the retraction the held event settles once its tick
/// is confirmed. Run it beside the witness when the hold changes; it is not a
/// suite member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the hold changes"]
fn without_the_retraction_the_held_quest_event_settles() {
    let [_, _, after_replay] = an_item_collected_only_before_the_rewind(false);
    assert_eq!(after_replay, (1, 1), "the held event did not settle");
}

/// What the life ledger has booked of the lab's bench, summed over hours.
fn bench_hours(world: &World) -> f32 {
    world
        .resource::<ambition_platformer2d::lives::life::LifeLedger>()
        .bookings
        .iter()
        .filter(|((_, thing, _), _)| thing == "workbench")
        .map(|(_, hours)| *hours)
        .sum()
}

/// ISL-2c, an NPC life that writes the ledger: in `eureka_coil_lab` from
/// five past ten, the room is saved while a scientist holds the bench; the
/// hold ends in the window and is booked in the ledger. The room rewinds to
/// the save and replays the same hold. Returns the bench's booked hours at
/// N, after the window, and after the replay.
fn a_hold_booked_in_a_rewound_window(retract: bool) -> [f32; 3] {
    use ambition_platformer2d::lives::life::Life;
    use ambition_platformer2d::time::DayCycle;
    let mut sim = Platformer2dSimHarness::new_with_options(fixed_60hz_room_options("eureka_coil_lab")).expect("the lab boots");
    sim.step(crate::common::base());
    {
        let world = sim.world_mut();
        let cycle = *world.resource::<DayCycle>();
        *world.resource_mut::<DayClock>() = DayClock::at_hour(&cycle, 10.05);
    }
    let holder = |sim: &mut Platformer2dSimHarness| {
        let world = sim.world_mut();
        world
            .query::<(Entity, &Life, &InRoomInstance)>()
            .iter(world)
            .find(|(_, life, _)| life.claim.as_deref() == Some("workbench"))
            .map(|(body, _, room)| (body, room.0))
    };
    let mut held = None;
    for _ in 0..20_000 {
        sim.step(crate::common::base());
        held = holder(&mut sim);
        if held.is_some() {
            break;
        }
    }
    let (body, room) = held.expect("premise: a scientist takes the bench");

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_hours = bench_hours(sim.world());

    // The window: until the hold ends and is booked.
    let mut window = 0;
    while bench_hours(sim.world()) <= at_n_hours + 1e-4 && window < 20_000 {
        sim.step(crate::common::base());
        window += 1;
    }
    let after_window = bench_hours(sim.world());
    assert!(
        sim.world().get::<Life>(body).is_some_and(|life| life.claim.as_deref() != Some("workbench")) || window < 20_000,
        "premise: the hold ends in the window"
    );

    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    // The replay: the same ticks, the same hold.
    for _ in 0..window {
        sim.step(crate::common::base());
    }
    let after_replay = bench_hours(sim.world());
    sim.world_mut().insert_resource(rows);
    [at_n_hours, after_window, after_replay]
}

/// ISL-2c: a room that rewinds takes back the bookings its lives made after
/// the tick it was saved at, so the replayed hold is booked once.
#[test]
fn a_rewound_room_books_its_replayed_hold_once() {
    let [at_n, after_window, after_replay] = a_hold_booked_in_a_rewound_window(true);
    assert!(after_window > at_n, "premise: the hold is booked in the window ({at_n} -> {after_window})");
    assert!(
        (after_replay - after_window).abs() < 1e-3,
        "the replay booked the hold again on top of the window's: {at_n} -> {after_window} -> {after_replay}"
    );
}

/// The control: without the retraction the replayed hold is booked twice.
/// Run it beside the witness when the retraction changes; it is not a suite
/// member.
#[test]
#[ignore = "control for the witness above; run with --ignored when the retraction changes"]
fn without_the_retraction_the_replayed_hold_is_booked_twice() {
    let [at_n, after_window, after_replay] = a_hold_booked_in_a_rewound_window(false);
    assert!(
        after_replay - at_n > (after_window - at_n) * 1.5,
        "the hold was booked once without the retraction: {at_n} -> {after_window} -> {after_replay}"
    );
}

/// What the world says of Alice's talk with the hub's dog: (a conversation is
/// live, the save's `met_any_hub_npc` flag).
type TalkReading = (bool, bool);

/// What Alice does in the window, and in the replay of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Talk {
    /// She talks to the dog in the window; the replay stands still.
    OpensInTheWindow,
    /// She talks before the save and walks away in the window, which breaks
    /// the conversation; the replay stands still beside the dog.
    EndsInTheWindow,
}

/// ISL-1b, the one conversation: Alice (in the hub, Bob in `switch_lab`)
/// changes the conversation in the window, and the hub rewinds to before it
/// and replays without the change. Returns the readings at N, after the
/// window, straight after the rewind (before a replayed frame, so the
/// continuity rule cannot stand in for the retraction), and after the replay.
fn a_talk_changed_only_before_the_rewind(talk: Talk, retract: bool) -> [TalkReading; 4] {
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_for_a_replay();
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    let read = |sim: &Platformer2dSimHarness| -> TalkReading {
        let world = sim.world();
        (
            world
                .get_resource::<ambition_platformer2d::conversation::ActiveConversation>()
                .is_some_and(|conversation| conversation.is_live()),
            world
                .resource::<ambition_platformer2d::persistence::save::AmbitionGameSave>()
                .data()
                .flag("met_any_hub_npc"),
        )
    };
    if talk == Talk::EndsInTheWindow {
        assert!(crate::two_players_two_live_rooms::alice_talks_to_the_dog(&mut sim), "premise: Alice talks to the dog");
    }

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_reading = read(&sim);
    // Rooms rewind alone from here, and nothing after N is confirmed: a flag
    // the talk writes is held (CW3).
    let tick_n = at_n.0 .0 as i32;
    sim.world_mut().insert_resource(ambition_platformer2d::platformer::lifecycle::SimulationIslands);
    sim.world_mut().insert_resource(ambition_platformer2d::engine_core::ConfirmedFrameBoundary {
        current: tick_n, confirmed: tick_n, session: 0,
    });

    sim.world_mut().insert_resource(rows);
    match talk {
        Talk::OpensInTheWindow => {
            assert!(crate::two_players_two_live_rooms::alice_talks_to_the_dog(&mut sim), "premise: Alice talks to the dog");
        }
        Talk::EndsInTheWindow => {
            for _ in 0..60 {
                sim.step(ambition_app::AgentAction { move_x: -1.0, left_pressed: true, ..crate::common::base() });
            }
        }
    }
    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let after_window = read(&sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    let after_rewind = read(&sim);
    // The replay: Alice stands where she stood at N and presses nothing.
    for _ in 0..20 {
        sim.step(crate::common::base());
    }
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    let after_replay = read(&sim);
    sim.world_mut().insert_resource(rows);
    [at_n_reading, after_window, after_rewind, after_replay]
}

/// ISL-1b: a room that rewinds to before a talk its replay does not make
/// takes the conversation back at the rewind; the flag the talk wrote was
/// held, unconfirmed, and never reached the save (CW3).
#[test]
fn a_rewound_room_takes_back_the_conversation_its_replay_does_not_open() {
    let [at_n, after_talk, after_rewind, after_replay] = a_talk_changed_only_before_the_rewind(Talk::OpensInTheWindow, true);
    assert_eq!(at_n, (false, false), "premise: no conversation and no hub talk at N");
    assert_eq!(after_talk, (true, false), "premise: the talk opens a conversation, and its flag waits for its tick to be confirmed");
    assert_eq!(after_rewind, (false, false), "the rewind left the window's conversation open");
    assert_eq!(after_replay, (false, false), "the replay did not talk, and the world says it did");
}

/// ISL-1b: a room that rewinds to before a conversation ended, and replays
/// without leaving, is still talking.
#[test]
fn a_rewound_room_puts_back_the_conversation_its_replay_does_not_leave() {
    let [at_n, after_leaving, after_rewind, after_replay] = a_talk_changed_only_before_the_rewind(Talk::EndsInTheWindow, true);
    assert_eq!(at_n, (true, true), "premise: Alice is talking to the dog at N");
    assert_eq!(after_leaving.0, false, "premise: walking away breaks the conversation");
    assert_eq!(after_rewind.0, true, "the rewind did not put back the conversation it had at N");
    assert_eq!(after_replay.0, true, "the replay stood beside the dog, and the conversation is over");
}

/// The control: without the retraction the window's changes stand at the
/// rewind (the opened talk is open, the ended one ended). Run it beside the
/// witnesses when the retraction changes; it is not a suite member.
#[test]
#[ignore = "control for the witnesses above; run with --ignored when the retraction changes"]
fn without_the_retraction_the_conversation_keeps_the_window_s_change() {
    let [_, after_talk, after_rewind, _] = a_talk_changed_only_before_the_rewind(Talk::OpensInTheWindow, false);
    assert_eq!(after_rewind, after_talk, "the opened conversation went without the retraction");
    let [_, after_leaving, after_rewind, after_replay] = a_talk_changed_only_before_the_rewind(Talk::EndsInTheWindow, false);
    assert_eq!(after_rewind.0, after_leaving.0, "the ended conversation came back without the retraction");
    assert!(!after_replay.0, "the ended conversation came back in the replay without the retraction");
}

/// ISL-1b, the one cutscene: a cutscene plays for Alice's hub (Bob in
/// `switch_lab`) at N and runs on through the window. The hub rewinds to N.
/// Returns how far the cutscene had played at N, after the window, and
/// straight after the rewind (before a replayed frame).
fn a_cutscene_played_on_in_a_rewound_window(retract: bool) -> [Option<f32>; 3] {
    use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneBeat, CutsceneRuntime, CutsceneScript};
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_for_a_replay();
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    sim.world_mut().insert_resource(ActiveCutscene::playing(
        CutsceneRuntime::new(CutsceneScript::new("isl1b_rewind_probe", vec![CutsceneBeat::Wait { seconds: 30.0 }])),
        Some(room.ordinal()),
    ));
    for _ in 0..10 {
        sim.step(crate::common::base());
    }
    let played = |sim: &Platformer2dSimHarness| {
        sim.world().resource::<ActiveCutscene>().iter().next().map(|playing| playing.runtime.elapsed)
    };

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    let at_n_played = played(&sim);

    for _ in 0..30 {
        sim.step(crate::common::base());
    }
    let after_window = played(&sim);

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    if retract {
        ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    }
    let after_rewind = played(&sim);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    sim.world_mut().insert_resource(rows);
    [at_n_played, after_window, after_rewind]
}

/// ISL-1b: a room that rewinds puts its cutscene back where it had played to
/// at the save.
#[test]
fn a_rewound_room_puts_back_its_cutscene() {
    let [at_n, after_window, after_rewind] = a_cutscene_played_on_in_a_rewound_window(true);
    assert!(at_n.is_some_and(|played| played > 0.0), "premise: the cutscene plays at N ({at_n:?})");
    assert!(after_window > at_n, "premise: the cutscene plays on through the window ({at_n:?} -> {after_window:?})");
    assert_eq!(after_rewind, at_n, "the rewound room kept the window's cutscene");
}

/// SIMULATION-ISLANDS N4: Alice's hub and Bob's `switch_lab` each play a
/// cutscene at once, each at its room's pace. The hub rewinds to N: Alice's
/// cutscene goes back to where it was at N, and Bob's keeps the window's
/// progress.
#[test]
fn two_rooms_play_their_cutscenes_at_once_and_a_rewind_puts_back_only_its_own() {
    use ambition_platformer2d::cutscene::{ActiveCutscene, CutsceneBeat, CutsceneRuntime, CutsceneScript, PlayingCutscene};
    let (mut sim, _) = crate::two_players_two_live_rooms::alice_leaves_bob_for_a_replay();
    let (room, bobs) = where_they_are(&mut sim);
    let (room, bobs) = (room.expect("Alice has a room"), bobs.flatten().expect("Bob has a room"));
    assert_ne!(room, bobs, "premise: Alice and Bob are in two live rooms");
    let scene = |id: &str| CutsceneRuntime::new(CutsceneScript::new(id, vec![CutsceneBeat::Wait { seconds: 30.0 }]));
    let mut active = ActiveCutscene::playing(scene("alices_scene"), Some(room.ordinal()));
    active.start(PlayingCutscene::new(scene("bobs_scene"), Some(bobs.ordinal())));
    sim.world_mut().insert_resource(active);
    for _ in 0..10 {
        sim.step(crate::common::base());
    }
    let played = |sim: &Platformer2dSimHarness, id: &str| {
        sim.world().resource::<ActiveCutscene>().iter().find(|playing| playing.script_id() == id).map(|playing| playing.runtime.elapsed)
    };
    let (alice_at_n, bob_at_n) = (played(&sim, "alices_scene"), played(&sim, "bobs_scene"));
    assert!(alice_at_n.is_some_and(|t| t > 0.0) && bob_at_n.is_some_and(|t| t > 0.0), "both rooms' cutscenes play at once ({alice_at_n:?}, {bob_at_n:?})");

    let rows = sim.world_mut().remove_resource::<RoomSnapshotRows>().expect("the host keeps the room rows");
    let entities = of_room(sim.world_mut(), room);
    let mut saved = rows.save(sim.world(), &entities);
    let at_n = clock(sim.world());
    for _ in 0..30 {
        sim.step(crate::common::base());
    }
    let bob_after_window = played(&sim, "bobs_scene");
    assert!(bob_after_window > bob_at_n, "premise: Bob's cutscene plays on through the window");

    let hidden = of_room(sim.world_mut(), bobs);
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).insert(Disabled);
    }
    let now = of_room(sim.world_mut(), room);
    rows.restore(sim.world_mut(), &mut saved, &now);
    set_clock(sim.world_mut(), at_n);
    ambition_platformer2d::platformer::lifecycle::retract_room_writes(sim.world_mut(), room, at_n.0 .0);
    assert_eq!(played(&sim, "alices_scene"), alice_at_n, "the hub's rewind kept the window's cutscene");
    assert_eq!(played(&sim, "bobs_scene"), bob_after_window, "the hub's rewind took back Bob's room's cutscene");
    for entity in &hidden {
        sim.world_mut().entity_mut(*entity).remove::<Disabled>();
    }
    sim.world_mut().insert_resource(rows);
}

/// The control: without the retraction the cutscene keeps the window's
/// progress.
#[test]
#[ignore = "control for the witness above; run with --ignored when the retraction changes"]
fn without_the_retraction_the_cutscene_keeps_the_window_s_progress() {
    let [_, after_window, after_rewind] = a_cutscene_played_on_in_a_rewound_window(false);
    assert_eq!(after_rewind, after_window, "the cutscene went back without the retraction");
}

/// ISL-4 MEASUREMENT: TWO GUEST ISLANDS, THEN ONE. Both seats are guests and
/// their inputs arrive `LATE` ticks late; each changes direction every 13
/// ticks, so a late input differs from the prediction about one tick in
/// thirteen and rewinds its seat's room. First Alice (hub) and Bob (lab) are
/// in two rooms; then Bob goes through his door into the hub and both drive
/// one room. Prints, per phase: rewinds and replayed ticks, the host's update
/// time with and without a rewind (debug build: compare phases, not
/// absolutes), and what the host retains of each room's history. A guest
/// sends its input to the host only, and the host relays no guest's input to
/// another, so an island's input reaches no peer outside it.
#[test]
#[ignore = "measurement (ISL-4); run with --ignored --nocapture"]
fn two_guest_islands_then_one_measured() {
    use ambition_hosted_world::{retained_room_history, RoomRollbackStats};
    use crate::two_players_two_live_rooms::{door_of, live_rooms, put_bob_at};
    use ambition_platformer2d::engine_core::AabbExt as _;

    const LATE: u64 = 3;
    const FRAMES: usize = 240;
    let (mut host, hub, lab, clients, _) = guests_in_two_rooms();
    let frame_for = |seat: usize, tick: u64| ControlFrame { axis_x: if (tick / 13 + seat as u64) % 2 == 0 { 1.0 } else { -1.0 }, ..Default::default() };
    let next = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0 + 1;

    let phase = |host: &mut Platformer2dSimHarness, name: &str| {
        let before = *host.world().resource::<RoomRollbackStats>();
        let (mut quiet, mut rewinding) = (Vec::new(), Vec::new());
        let start = next(host);
        for _ in 0..FRAMES {
            let tick = next(host);
            for seat in 0..2 {
                if tick >= start + LATE {
                    guest_sends(host, clients, seat, tick - LATE, frame_for(seat, tick - LATE));
                }
            }
            let rewinds = host.world().resource::<RoomRollbackStats>().rewinds;
            let began = std::time::Instant::now();
            host.app_mut().update();
            let spent = began.elapsed().as_secs_f64() * 1000.0;
            if host.world().resource::<RoomRollbackStats>().rewinds > rewinds { rewinding.push(spent) } else { quiet.push(spent) }
        }
        // Catch up, so the phase ends with every input on time.
        let now = next(host);
        for seat in 0..2 {
            for tick in now.saturating_sub(LATE)..=now {
                guest_sends(host, clients, seat, tick, frame_for(seat, tick));
            }
        }
        host.app_mut().update();
        let after = *host.world().resource::<RoomRollbackStats>();
        let stat = |mut times: Vec<f64>| {
            times.sort_by(|a, b| a.total_cmp(b));
            let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
            let p95 = times.get(times.len() * 95 / 100).copied().unwrap_or(0.0);
            format!("{} frames, mean {mean:.1} ms, p95 {p95:.1} ms", times.len())
        };
        eprintln!("ISL-4 [{name}] rewinds {}, replayed {} ticks, not rewound {}", after.rewinds - before.rewinds, after.replayed - before.replayed, after.not_rewound - before.not_rewound);
        eprintln!("ISL-4 [{name}] update without a rewind: {}", stat(quiet));
        eprintln!("ISL-4 [{name}] update with a rewind:    {}", stat(rewinding));
        for (room, saves, entities, rows) in retained_room_history(host.world()) {
            let which = if room == hub { "hub" } else if room == lab { "lab" } else { "other" };
            eprintln!("ISL-4 [{name}] retained {which}: {saves} saved ticks, {entities} entities and {rows} rows in the newest");
        }
    };

    phase(&mut host, "two rooms");

    // Bob goes through his door into the hub, on time.
    crate::common::doors_cross_at_once(&mut host);
    let hub_id = live_rooms(&mut host).into_iter().find(|(room, _)| *room == hub).expect("Alice's room is live").1;
    let door = door_of(&mut host, ROOM, &hub_id).aabb.center();
    put_bob_at(&mut host, door);
    let press = ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::INTERACT).hold(ControlButton::INTERACT), ..Default::default() };
    for step in 0..40 {
        let tick = next(&host);
        guest_sends(&mut host, clients, 0, tick, ControlFrame::default());
        guest_sends(&mut host, clients, 1, tick, if step < 3 { press } else { ControlFrame::default() });
        host.app_mut().update();
    }
    assert_eq!((live_rooms(&mut host).len(), where_they_are(&mut host).1), (1, Some(Some(hub))), "the premise: Bob joined Alice's room");

    phase(&mut host, "one room");
}

/// ISL acceptance: A WHOLE-SESSION CHECKPOINT KEEPS ITS OWN BARRIER. Both
/// seats are guests in two rooms, and their inputs arrive 3 ticks late and
/// rewind their rooms. A checkpoint commit is the world's agreement on every
/// room at once: on its tick the host drops every room's history, so the late
/// inputs dated before it apply forward (not rewound) and no rewind reaches
/// back past it. After the commit each room's history grows again and rewinds
/// resume. A restore to the checkpoint retires every history at its cut in
/// the same way. Prints the commit and restore frames' cost beside the quiet
/// and rewinding frames (debug build: compare, do not read absolutes).
#[test]
fn a_checkpoint_commit_and_a_restore_each_retire_every_guest_history() {
    use ambition_hosted_world::{retained_room_history, RoomRollbackStats};
    use ambition_platformer2d::platformer::lifecycle::CheckpointCommitted;

    const LATE: u64 = 3;
    let (mut host, _, _, clients, _) = guests_in_two_rooms();
    let frame_for = |seat: usize, tick: u64| ControlFrame { axis_x: if (tick / 13 + seat as u64) % 2 == 0 { 1.0 } else { -1.0 }, ..Default::default() };
    let next = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0 + 1;
    let start = next(&host);
    let timed = |host: &mut Platformer2dSimHarness, commit: bool| {
        let tick = next(host);
        for seat in 0..2 {
            if tick >= start + LATE {
                guest_sends(host, clients, seat, tick - LATE, frame_for(seat, tick - LATE));
            }
        }
        if commit {
            host.world_mut().write_message(CheckpointCommitted);
        }
        let began = std::time::Instant::now();
        host.app_mut().update();
        began.elapsed().as_secs_f64() * 1000.0
    };
    let stats = |host: &Platformer2dSimHarness| *host.world().resource::<RoomRollbackStats>();
    let saves = |host: &Platformer2dSimHarness| retained_room_history(host.world()).iter().map(|(_, saves, ..)| *saves).max().unwrap_or(0);

    // Commit two ticks after a change of direction, so the late inputs dated
    // just before the commit differ from what the host predicted.
    let mut before_times = Vec::new();
    while before_times.len() < 90 || (next(&host) - 2) % 13 != 0 {
        before_times.push(timed(&mut host, false));
    }
    let before = stats(&host);
    assert!(before.rewinds > 0, "premise: late inputs rewind the guest rooms before the commit");
    assert!(saves(&host) > 30, "premise: the rooms keep a history ({} saves)", saves(&host));

    let commit_tick = next(&host);
    let commit_time = timed(&mut host, true);
    assert!(saves(&host) <= 1, "the commit dropped every room's history ({} saves after it)", saves(&host));

    let mut after_times = Vec::new();
    for _ in 0..90 {
        after_times.push(timed(&mut host, false));
    }
    let after = stats(&host);
    assert!(after.not_rewound > before.not_rewound, "the late inputs dated before the commit applied forward");
    assert!(after.rewinds > before.rewinds, "rewinds resume after the commit");
    assert!(
        after.last_rewound_from.is_some_and(|from| from >= commit_tick),
        "no rewind reached back past the commit at {commit_tick} (last from {:?})",
        after.last_rewound_from
    );
    assert!(saves(&host) > 30, "the history grows again after the commit ({} saves)", saves(&host));

    // A restore to the checkpoint (a forced rebuild of the session) is a
    // lifecycle operation over every room: at its cut every history is
    // retired, so no later rewind replays across it. It is asked mid-run,
    // where no late input differs from the prediction: this test writes the
    // request from outside the simulation, and a replay of the tick it was
    // recorded on takes back an undecided operation the corrected inputs do
    // not make again (a death in the room makes it again).
    while (next(&host) + 6) % 13 != 0 {
        timed(&mut host, false);
    }
    let restored = stats(&host);
    let reset_tick = next(&host);
    host.world_mut().write_message(ambition_platformer2d::platformer::lifecycle::ResetToCheckpoint);
    let reset_time = timed(&mut host, false);
    let mut reset_saves = Vec::new();
    let mut earliest = u64::MAX;
    for _ in 0..60 {
        let rewinds = stats(&host).rewinds;
        timed(&mut host, false);
        reset_saves.push(saves(&host));
        if stats(&host).rewinds > rewinds {
            earliest = earliest.min(stats(&host).last_rewound_from.unwrap_or(u64::MAX));
        }
    }
    eprintln!("ISL checkpoint restore at {reset_tick}: earliest rewind from {earliest}");
    let dropped = reset_saves.iter().position(|saves| *saves <= 2);
    assert!(dropped.is_some(), "the restore's cut retired every room's history (saves {reset_saves:?})");
    let after_reset = stats(&host);
    eprintln!(
        "ISL checkpoint restore: frame {reset_time:.1} ms; rewinds after {}, from {:?}; not rewound {}; saves {:?}",
        after_reset.rewinds - restored.rewinds,
        after_reset.last_rewound_from,
        after_reset.not_rewound - restored.not_rewound,
        &reset_saves[..8],
    );
    assert!(earliest >= reset_tick, "no rewind reached back past the restore at {reset_tick} (earliest from {earliest})");

    let mean = |times: &[f64]| times.iter().sum::<f64>() / times.len().max(1) as f64;
    eprintln!(
        "ISL checkpoint: commit frame {commit_time:.1} ms; frames before {:.1} ms, after {:.1} ms (mean); \
         rewinds {} before, {} after; not rewound at the commit {}",
        mean(&before_times),
        mean(&after_times),
        before.rewinds,
        after.rewinds - before.rewinds,
        after.not_rewound - before.not_rewound,
    );
}

/// What [`an_npc_arrives_while_bob_lags`] saw.
struct ImportRun {
    /// The tick the NPC's crossing into Bob's room was made on.
    arrived: u64,
    /// Rewinds and inputs that could not rewind, at Bob's late input.
    rewinds: u32,
    not_rewound: u32,
    /// Copies of the NPC, and the room of each, at the end.
    rooms: Vec<Option<LiveRoomInstance>>,
    /// Where the NPC and Bob stand at the end.
    npc: [f32; 2],
    bob: [f32; 2],
    /// Each tick of Bob's room: the tick, whether it was a replay, and where
    /// the NPC stood in it (`None`: not in view).
    seen: Vec<(u64, bool, Option<[f32; 2]>)>,
}

const IMPORT: &str = "xr4_import";

/// XR4: an NPC goes through a zone of Alice's room into Bob's room while
/// Bob's input lags past the rewind horizon, so the crossing is confirmed
/// before his input comes. His input then arrives for the ticks around the
/// arrival: stepping right (`steps`) or standing as the host predicted.
fn an_npc_arrives_while_bob_lags(steps: bool) -> ImportRun {
    use ambition_hosted_world::RoomRollbackStats;
    use ambition_platformer2d::actors::body::direction::Leaving;
    use ambition_platformer2d::actors::body::visit::Visit;
    use ambition_platformer2d::characters::brain::Brain;
    use ambition_platformer2d::combat::components::FeatureId;
    use ambition_platformer2d::platformer::lifecycle::RoomReplay;
    use ambition_platformer2d::platformer::schedule::{GameplaySimulationRoot, Platformer2dSimulationPhase, SimScheduleExt};
    use ambition_platformer2d::world::rooms::RoomSet;
    use bevy::math::bounding::BoundingVolume as _;
    use bevy::prelude::{IntoScheduleConfigs as _, Resource};

    #[derive(Resource)]
    struct Seen(Vec<(u64, bool, Option<[f32; 2]>)>, LiveRoomInstance);
    fn record(world: &mut World) {
        let lab = world.resource::<Seen>().1;
        if world.get_resource::<RoomReplay>().is_some_and(|replay| !replay.allows(Some(lab))) {
            return;
        }
        let replay = world.contains_resource::<RoomReplay>();
        let at = world
            .query::<(&FeatureId, &BodyKinematics)>()
            .iter(world)
            .find(|(feature, _)| feature.as_str() == IMPORT)
            .map(|(_, body)| [body.pos.x, body.pos.y]);
        let tick = world.resource::<SimTick>().0;
        world.resource_mut::<Seen>().0.push((tick, replay, at));
    }
    fn npc(host: &mut Platformer2dSimHarness) -> Vec<(Entity, Option<LiveRoomInstance>, [f32; 2])> {
        let world = host.world_mut();
        world
            .query::<(Entity, &FeatureId, &BodyKinematics, Option<&InRoomInstance>)>()
            .iter(world)
            .filter(|(_, feature, ..)| feature.as_str() == IMPORT)
            .map(|(entity, _, body, room)| (entity, room.map(|room| room.0), [body.pos.x, body.pos.y]))
            .collect()
    }

    let (mut host, hub, lab, clients, alice) = guests_in_two_rooms();
    let next = |host: &Platformer2dSimHarness| host.world().resource::<SimTick>().0 + 1;
    // Alice's input comes on time throughout; Bob's stops.
    let alice_on_time = |host: &mut Platformer2dSimHarness| {
        let tick = host.world().resource::<SimTick>().0 + 1;
        guest_sends(host, clients, 0, tick, ControlFrame::default());
        host.app_mut().update();
    };

    // An NPC beside Alice in her room, and the zone back to Bob's room put
    // under it.
    let hub_id = crate::two_players_two_live_rooms::live_rooms(&mut host)
        .into_iter()
        .find(|(room, _)| *room == hub)
        .map(|(_, id)| id)
        .expect("Alice's room is live");
    let beside = host.world().get::<BodyKinematics>(alice).expect("Alice's body").pos + ambition_platformer2d::engine_core::Vec2::new(48.0, -8.0);
    host.spawn_enemy_character_at(
        IMPORT,
        "Pirate Raider",
        (beside.x, beside.y),
        (11.0, 19.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
        "npc_pirate_raider",
    );
    for _ in 0..10 {
        alice_on_time(&mut host);
    }
    let (body, ..) = npc(&mut host).into_iter().next().expect("the NPC spawned");
    host.world_mut().entity_mut(body).insert((InRoomInstance(hub), Brain::stand_still()));
    for _ in 0..10 {
        alice_on_time(&mut host);
    }
    let at = host.world().get::<BodyKinematics>(body).expect("the NPC's body").pos;
    let zone = {
        let world = host.world_mut();
        let mut sets = world.query::<&mut RoomSet>();
        let mut set = sets.iter_mut(world).next().expect("a room set");
        let from = set.definition_by_id(&hub_id).expect("Alice's room is authored");
        let zone = set
            .spec(&from)
            .loading_zones
            .iter()
            .find(|zone| set.transition_through(&from, &zone.id).is_some_and(|to| to.target.id() == ROOM))
            .map(|zone| zone.id.clone())
            .expect("a zone of Alice's room leads to Bob's");
        let set = bevy::ecs::change_detection::DetectChangesMut::bypass_change_detection(&mut set);
        set.edit_room(&hub_id, |room| {
            let zone = room.loading_zones.iter_mut().find(|edited| edited.id == zone).expect("the zone");
            zone.aabb = ambition_platformer2d::engine_core::Aabb::new(at, zone.aabb.half_size());
        })
        .expect("Alice's room is authored");
        zone
    };
    crate::common::reseat_quietly(host.world_mut());
    host.world_mut().insert_resource(Seen(Vec::new(), lab));
    let sim = host.app_mut().sim_schedule();
    host.app_mut().add_systems(
        sim,
        record.in_set(GameplaySimulationRoot).after(Platformer2dSimulationPhase::PlayerInput).before(Platformer2dSimulationPhase::WorldPrep),
    );

    // Bob's input stops; the NPC is sent through the zone. The crossing waits
    // for its tick to be confirmed, which it is once Bob's silence passes
    // the rewind horizon.
    host.world_mut().entity_mut(body).insert((Visit::to(at), Leaving::through(zone)));
    let mut arrived = None;
    for _ in 0..120 {
        alice_on_time(&mut host);
        if npc(&mut host).first().is_some_and(|(_, room, _)| *room == Some(lab)) {
            arrived = Some(host.world().resource::<SimTick>().0);
            break;
        }
    }
    let arrived = arrived.expect("the NPC never came into Bob's room");
    for _ in 0..5 {
        alice_on_time(&mut host);
    }

    // Bob's input comes, from three ticks before the arrival.
    let stats = host.world().resource::<RoomRollbackStats>().clone();
    let now = next(&host);
    for tick in arrived - 3..=now {
        let walk = steps && tick < arrived;
        guest_sends(&mut host, clients, 1, tick, ControlFrame { axis_x: if walk { 1.0 } else { 0.0 }, ..Default::default() });
    }
    guest_sends(&mut host, clients, 0, now, ControlFrame::default());
    host.app_mut().update();
    let after = host.world().resource::<RoomRollbackStats>().clone();
    for _ in 0..10 {
        let tick = next(&host);
        guest_sends(&mut host, clients, 1, tick, ControlFrame::default());
        alice_on_time(&mut host);
    }
    let copies = npc(&mut host);
    let bob = {
        let world = host.world_mut();
        world
            .query::<(&ambition_platformer2d::characters::control::DrivingParticipant, &BodyKinematics)>()
            .iter(world)
            .find(|(driver, _)| driver.0 == ambition_platformer2d::characters::control::PlayerSlot(1))
            .map(|(_, body)| [body.pos.x, body.pos.y])
            .expect("Bob's body")
    };
    ImportRun {
        arrived,
        rewinds: after.rewinds - stats.rewinds,
        not_rewound: after.not_rewound - stats.not_rewound,
        rooms: copies.iter().map(|(_, room, _)| *room).collect(),
        npc: copies.first().map(|(.., at)| *at).unwrap_or_default(),
        bob,
        seen: host.world_mut().remove_resource::<Seen>().map(|seen| seen.0).unwrap_or_default(),
    }
}

/// XR4: A ROOM KEEPS ITS HISTORY ACROSS AN NPC'S ARRIVAL. An NPC crosses
/// from Alice's room into Bob's while Bob's input lags; his input then comes
/// for ticks before the arrival and differs from what the host predicted.
/// Bob's room rewinds (before, the crossing retired its history and the
/// input drove him from the next tick). The replay runs without the NPC up
/// to its arrival, then with it as it arrived, where it stood live; one NPC
/// stands in Bob's room after, where it stands when Bob's input matched the
/// prediction, and Bob stands elsewhere: he stepped.
#[test]
fn a_room_keeps_its_history_across_an_npcs_arrival() {
    let predicted = an_npc_arrives_while_bob_lags(false);
    let stepped = an_npc_arrives_while_bob_lags(true);
    let lab = stepped.rooms.first().copied().flatten();
    assert_eq!((predicted.rewinds, predicted.not_rewound), (0, 0), "the premise: input as predicted rewinds nothing");
    assert_eq!(stepped.arrived, predicted.arrived, "the premise: both runs cross on one tick");
    assert_eq!((stepped.rewinds, stepped.not_rewound), (1, 0), "Bob's room rewinds across the arrival");
    assert_eq!(stepped.rooms, predicted.rooms, "one NPC, in Bob's room");
    assert!(lab.is_some() && stepped.rooms.len() == 1, "one NPC, in Bob's room: {:?}", stepped.rooms);
    assert_ne!(stepped.bob, predicted.bob, "the premise: Bob's late step moved him");
    assert_eq!(stepped.npc, predicted.npc, "the NPC ends where it ends without the rewind");

    let live: BTreeMap<u64, Option<[f32; 2]>> =
        stepped.seen.iter().filter(|(_, replay, _)| !replay).map(|(tick, _, at)| (*tick, *at)).collect();
    let replayed: Vec<_> = stepped.seen.iter().filter(|(_, replay, _)| *replay).collect();
    assert!(replayed.iter().any(|(tick, ..)| *tick <= stepped.arrived), "the premise: the replay ran from before the arrival: {replayed:?}");
    for (tick, _, at) in &replayed {
        if *tick <= stepped.arrived {
            assert_eq!(*at, None, "tick {tick}: the NPC is not in Bob's room before it arrived ({})", stepped.arrived);
        } else {
            assert_eq!(*at, live.get(tick).copied().flatten(), "tick {tick}: the replay runs the NPC from its arrival as it ran live");
        }
    }
}
