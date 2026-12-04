//! REL7, native: two licensed autonomous riders whose in-place revivals end
//! on one step compete for the one empty saddle they both rode
//! (`docs/planning/engine/relationship-endpoints-and-transitions.md`, REL7).
//!
//! The first pirate boards the arena's giant and dies to a hit; its saddle is
//! freed and it keeps its reset association (`RidingOn`). The second boards
//! the freed saddle and dies too. Their authored in-place intervals end on
//! one step. The board law admits one revival per empty saddle: the
//! candidate with the least `SimId`. Only it is given `Mounted`, the Ride
//! pose hold and the seat; the other is refused as a taken saddle is, and
//! its next step is free of the ride.

use crate::common::{base, fixed_60hz_room_options};
use ambition_app::rl_sim::AmbitionSim as _;
use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::mount::{MountSlot, Mounted, RidingOn};
use bevy::prelude::Entity;

const ARENA: &str = "gnu_ton_arena";

fn health_alive(sim: &Platformer2dSimHarness, body: Entity) -> bool {
    sim.world().get::<ambition_platformer2d::characters::actor::BodyHealth>(body).is_some_and(|health| health.alive())
}

fn timer(sim: &Platformer2dSimHarness, body: Entity) -> f32 {
    sim.world().get::<ambition_platformer2d::characters::actor::ai::ActorStatus>(body).map_or(-1.0, |status| status.respawn_timer)
}

/// The arena's giant with its saddle emptied (GNU-ton is set down). With
/// `hosted`, on the room rollback host, with Bob a guest in the arena.
fn arena(hosted: bool) -> (Platformer2dSimHarness, Entity) {
    use ambition_hosted_world::bevy_replicon::prelude::{RepliconPlugins, ServerPlugin};
    use ambition_hosted_world::{HostedRole, HostedWorldPlugin};
    use bevy::prelude::PluginGroup as _;
    let mut sim = if hosted {
        Platformer2dSimHarness::build(fixed_60hz_room_options(ARENA), |app, options| {
            ambition_app::rl_sim::ambition_sim_composition(app, options)?;
            app.add_plugins((RepliconPlugins.set(ServerPlugin::new(bevy::prelude::PostUpdate)), HostedWorldPlugin { role: HostedRole::Host }));
            app.finish();
            app.cleanup();
            Ok(())
        })
        .expect("the arena boots")
    } else {
        Platformer2dSimHarness::new_with_options(fixed_60hz_room_options(ARENA)).expect("the arena boots")
    };
    if hosted {
        use ambition_platformer2d::characters::control::PlayerSlot;
        crate::two_players_two_live_rooms::bob_beside_alice(&mut sim, ARENA, Some(PlayerSlot(1)));
        sim.world_mut().spawn(ambition_hosted_world::GuestSeat(PlayerSlot(1)));
        sim.world_mut().insert_resource(ambition_hosted_world::RewindsGuestRooms);
    }
    sim.step_n(base(), 10);
    let (gnu_ton, mount) = {
        let world = sim.world_mut();
        let mut q = world.query::<(Entity, &RidingOn)>();
        q.iter(world).next().map(|(entity, riding)| (entity, riding.mount)).expect("the arena authors a rider on a mount")
    };
    sim.world_mut().entity_mut(gnu_ton).remove::<RidingOn>();
    sim.world_mut().get_mut::<MountSlot>(mount).expect("a saddle").rider = None;
    (sim, mount)
}

/// A passive pirate on the giant's seat, licensed for it, who comes back in
/// place `seconds` after a death.
fn rider(sim: &mut Platformer2dSimHarness, mount: Entity, name: &str, seconds: f32) -> Entity {
    use ambition_platformer2d::characters::brain::Brain;
    let seat = sim.world().get::<ae::BodyKinematics>(mount).expect("a mount body").pos + ae::Vec2::new(0.0, -500.0);
    sim.spawn_enemy_character_at(
        name,
        "Pirate Raider",
        (seat.x, seat.y),
        (22.0, 39.0),
        ambition_platformer2d::entity_catalog::placements::CharacterBrain::Passive,
        "npc_pirate_raider",
    );
    let rider = {
        let world = sim.world_mut();
        world
            .query::<(Entity, &ambition_platformer2d::combat::components::FeatureId)>()
            .iter(world)
            .find(|(_, feature)| feature.as_str() == name)
            .map(|(entity, _)| entity)
            .expect("the pirate spawned")
    };
    let room = sim.world().get::<ambition_platformer2d::platformer::lifecycle::InRoomInstance>(mount).copied().expect("the giant is the arena's");
    let class = sim.world().get::<ambition_platformer2d::mount::Mountable>(mount).expect("a mount").class.clone();
    sim.world_mut().entity_mut(rider).insert((room, Brain::stand_still(), ambition_platformer2d::mount::CanPilot { classes: vec![class] }));
    sim.world_mut()
        .get_mut::<ambition_platformer2d::combat::actor_tuning::ActorConfig>(rider)
        .expect("an actor's config")
        .tuning
        .respawn = ambition_platformer2d::entity_catalog::placements::RespawnPolicy::InPlace(seconds);
    rider
}

/// A lethal hit, as a strike delivers one.
fn kill(sim: &mut Platformer2dSimHarness, body: Entity) {
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    let volume = sim.world().get::<ae::BodyKinematics>(body).expect("a body").aabb().into();
    sim.world_mut().write_message(HitEvent {
        status: None,
        origin: None,
        properties: Default::default(),
        contact: None,
        pieces: Vec::new(),
        strike_sfx: None,
        volume,
        damage: 999,
        source: HitSource::Contact,
        attacker: None,
        room: None,
        target: HitTarget::Body(body),
        mode: HitMode::Knockback,
        knockback: None,
        ignored_targets: Vec::new(),
        attacker_move_instance: None,
    });
}

fn board(sim: &mut Platformer2dSimHarness, rider: Entity, mount: Entity) {
    assert_eq!(ambition_platformer2d::mount::BoardCase::in_world(sim.world(), rider, mount).refusal(), None, "setup: the giant refuses {rider:?}");
    assert!(ambition_platformer2d::mount::board(sim.world_mut(), rider, mount), "setup: {rider:?} boards the giant");
    sim.step_n(base(), 5);
    assert_eq!(ambition_platformer2d::mount::active_mount_in(sim.world(), rider), Some(mount), "setup: {rider:?} rides the giant");
}


const DT: f32 = 1.0 / 60.0;
/// The first rider's interval; the second's is chosen to end on its step.
const FIRST: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Case {
    /// Both revivals are admitted: the least `SimId` takes the saddle.
    Contest,
    /// The least `SimId` has lost its licence: the other is the only
    /// admitted candidate.
    Unlicensed,
    /// A third rider boarded the empty saddle before the revivals: both are
    /// refused, and the saddle stays its.
    Occupied,
}

fn ride_hold(sim: &Platformer2dSimHarness, body: Entity) -> bool {
    sim.world().get::<ae::PoseOwnedExternally>(body).is_some_and(|held| held.holds(ae::PoseHold::Ride))
}

fn sim_id(sim: &Platformer2dSimHarness, body: Entity) -> ambition_platformer2d::platformer::sim_id::SimId {
    sim.world().get::<ambition_platformer2d::platformer::sim_id::SimId>(body).cloned().expect("a rider has a SimId")
}

/// The first rider dead and its saddle freed, the second boarded and then
/// killed with `second` seconds to come back: the riders in boarding order.
fn two_dead_riders(sim: &mut Platformer2dSimHarness, mount: Entity, names: [&str; 2], second: f32) -> [Entity; 2] {
    let first = rider(sim, mount, names[0], FIRST - DT * 0.5);
    let other = rider(sim, mount, names[1], second);
    board(sim, first, mount);
    kill(sim, first);
    for _ in 0..10 {
        sim.step(base());
        if !health_alive(sim, first) {
            break;
        }
    }
    assert!(!health_alive(sim, first), "setup: the hit killed the first rider");
    assert_eq!(sim.world().get::<RidingOn>(first).map(|riding| riding.mount), Some(mount), "setup: a dead rider keeps its reset association");
    assert_eq!(sim.world().get::<MountSlot>(mount).and_then(|slot| slot.rider), None, "setup: a dead rider's saddle is freed");
    sim.step_n(base(), 3);
    board(sim, other, mount);
    kill(sim, other);
    sim.step(base());
    assert!(!health_alive(sim, other), "setup: the hit killed the second rider");
    [first, other]
}

/// How many ticks the first rider's countdown has run when the second's
/// starts, measured once on the same deterministic setup.
fn lead_ticks(hosted: bool) -> f32 {
    let (mut sim, mount) = arena(hosted);
    let [first, other] = two_dead_riders(&mut sim, mount, ["rel7_a", "rel7_b"], 1.0);
    for _ in 0..120 {
        if timer(&sim, other) < 1.0 {
            break;
        }
        sim.step(base());
    }
    let ran = |start: f32, now: f32| ((start - now) / DT).round();
    ran(FIRST - DT * 0.5, timer(&sim, first)) - ran(1.0, timer(&sim, other))
}

struct Revival {
    case: Case,
    /// Boarding order.
    riders: [Entity; 2],
    winner: Option<Entity>,
    seat: Option<Entity>,
    mounted: [bool; 2],
    ride_held: [bool; 2],
    riding: [bool; 2],
    ride_held_next: [bool; 2],
    rides_next: [Option<Entity>; 2],
}

/// With `hosted`, Bob's input for the tick two before the revival arrives
/// after it, different from the one the host predicted: the arena rewinds
/// across the rearm cut and replays it, and the revival is read after.
fn revive(case: Case, names: [&str; 2], lead: f32, hosted: bool) -> Revival {
    let (mut sim, mount) = arena(hosted);
    let second = FIRST - lead * DT - DT * 0.5;
    let riders = two_dead_riders(&mut sim, mount, names, second);
    let least = if sim_id(&sim, riders[0]) < sim_id(&sim, riders[1]) { riders[0] } else { riders[1] };
    let other = if least == riders[0] { riders[1] } else { riders[0] };
    let winner = match case {
        Case::Contest => Some(least),
        Case::Unlicensed => {
            sim.world_mut().entity_mut(least).remove::<ambition_platformer2d::mount::CanPilot>();
            Some(other)
        }
        Case::Occupied => {
            let third = rider(&mut sim, mount, "rel7_third", 60.0);
            board(&mut sim, third, mount);
            None
        }
    };
    let mut revived = None;
    for _ in 0..400 {
        sim.step(base());
        let alive = riders.map(|rider| health_alive(&sim, rider));
        assert_eq!(alive[0], alive[1], "premise: the two revivals end on one step ({case:?})");
        if alive[0] {
            revived = Some(sim.world().resource::<ambition_platformer2d::time::SimTick>().0);
            break;
        }
    }
    let revived = revived.expect("premise: the riders came back");
    if hosted {
        use ambition_hosted_world::bevy_replicon::prelude::{ClientId, FromClient};
        use ambition_hosted_world::{GuestInput, GuestSeat, RoomRollbackStats};
        let client = {
            let world = sim.world_mut();
            world.query_filtered::<Entity, bevy::prelude::With<GuestSeat>>().single(world).expect("Bob's seat")
        };
        let before = *sim.world().resource::<RoomRollbackStats>();
        let tick = revived - 2;
        sim.world_mut().write_message(FromClient {
            client_id: ClientId::Client(client),
            message: GuestInput { sequence: 1, tick, frame: ae::ControlFrame { axis_x: 1.0, ..Default::default() } },
        });
        sim.app_mut().update();
        let stats = *sim.world().resource::<RoomRollbackStats>();
        println!("[REL7] rewound across the rearm cut on tick {revived}: {stats:?}");
        assert_eq!(stats.rewinds, before.rewinds + 1, "premise: Bob's late input rewound the arena");
        assert!(stats.last_rewound_from.is_some_and(|from| from < revived), "premise: the rewind reached back before the revival");
    }
    let mounted = riders.map(|rider| sim.world().get::<Mounted>(rider).is_some());
    let ride_held = riders.map(|rider| ride_hold(&sim, rider));
    let riding = riders.map(|rider| sim.world().get::<RidingOn>(rider).is_some());
    let seat = sim.world().get::<MountSlot>(mount).and_then(|slot| slot.rider);
    sim.step(base());
    let ride_held_next = riders.map(|rider| ride_hold(&sim, rider));
    let rides_next = riders.map(|rider| ambition_platformer2d::mount::active_mount_in(sim.world(), rider));
    Revival { case, riders, winner, seat, mounted, ride_held, riding, ride_held_next, rides_next }
}

fn check(revival: &Revival, mount_seat_is_winner: bool) {
    let Revival { case, riders, winner, seat, mounted, ride_held, riding, ride_held_next, rides_next } = revival;
    println!(
        "[REL7] {case:?}: winner {winner:?} of {riders:?}; seat {seat:?}; Mounted {mounted:?}; Ride hold {ride_held:?}, next step {ride_held_next:?}; RidingOn {riding:?}; rides next {rides_next:?}"
    );
    for (index, rider) in riders.iter().enumerate() {
        let won = Some(*rider) == *winner;
        assert_eq!(mounted[index], won, "({case:?}) {rider:?} Mounted, winner {winner:?}");
        assert_eq!(ride_held[index], won, "({case:?}) {rider:?} holds the Ride pose on the revival step, winner {winner:?}");
        assert_eq!(ride_held_next[index], won, "({case:?}) {rider:?} holds the Ride pose on the next step, winner {winner:?}");
        assert_eq!(riding[index], won, "({case:?}) a refused rearm keeps no reset association, an admitted one keeps its ride");
        assert_eq!(rides_next[index].is_some(), won, "({case:?}) {rider:?} rides on the next step, winner {winner:?}");
    }
    if mount_seat_is_winner {
        assert_eq!(*seat, *winner, "({case:?}) the saddle is not the winner's");
    }
}

/// The contest in both orders of identity: the first to board has the
/// least `SimId`, then the second does. Either way the least wins, alone.
#[test]
fn two_revivals_onto_one_saddle_rearm_only_the_admitted_rider() {
    let lead = lead_ticks(false);
    for names in [["rel7_a", "rel7_b"], ["rel7_b", "rel7_a"]] {
        check(&revive(Case::Contest, names, lead, false), true);
    }
    // The least `SimId` refused by the board law: the other is admitted.
    check(&revive(Case::Unlicensed, ["rel7_a", "rel7_b"], lead, false), true);
    // A saddle taken before the revivals: both are refused, and it stays taken.
    let occupied = revive(Case::Occupied, ["rel7_a", "rel7_b"], lead, false);
    check(&occupied, false);
    assert!(occupied.seat.is_some() && !occupied.riders.contains(&occupied.seat.unwrap()), "the third rider lost the saddle it held");
}

/// The same contest on the room rollback host: a late guest input rewinds
/// the arena to before the revival, and the replay of the rearm cut admits
/// the same rider alone.
#[test]
fn a_rearm_contest_is_the_same_when_restored_across_its_cut() {
    let lead = lead_ticks(true);
    check(&revive(Case::Contest, ["rel7_a", "rel7_b"], lead, true), true);
}
