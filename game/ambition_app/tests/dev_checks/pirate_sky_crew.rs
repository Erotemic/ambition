//! The cove's sky lookout (`pirate_sky_lookout`): a crew on flying sharks, and
//! parrots. What a player standing in it should see, measured.
//!
//! Before (MEASURED by `room_census`): three raiders posted high never saw a
//! player on the floor and hung motionless for the whole fight, while Iron Mary
//! was pushed by her own shark into the ceiling — buried 97% of the fight and
//! sounding a landing on every tick.

use crate::common::fixed_60hz_room_sim;
use ambition_platformer2d::characters::actor::{BodyHealth, CharacterForm};
use ambition_platformer2d::characters::control::ActorControl;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::mount::RidingOn;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use bevy::prelude::Entity;
use std::collections::BTreeMap;

const ROOM: &str = "pirate_sky_lookout";

#[derive(Default, Debug)]
struct Rider {
    who: String,
    alive_ticks: usize,
    shots: usize,
    buried: usize,
    /// Player y minus rider y, each live tick: how far above the player it rides.
    above_player: Vec<f32>,
}

/// A player standing still on the floor for twenty seconds: every rider of the
/// crew joins the fight at the player's level — not pinned under the ceiling
/// by its own shark (MEASURED with that push restored: every rider ~630 px
/// above the player, against 170-215 px) — and none rides inside solid.
#[test]
#[ignore = "dev check: change the cove's sky lookout or its crew"]
fn the_cove_crew_fights_together_and_nobody_rides_inside_the_ceiling() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    let solids: Vec<ae::Aabb> = {
        let world = sim.world_mut();
        let mut rooms = world.query::<&ae::RoomGeometry>();
        let room = rooms.iter(world).next().expect("the lookout has its geometry");
        room.0
            .blocks
            .iter()
            .filter(|block| matches!(block.kind, ae::BlockKind::Solid))
            .map(|block| block.aabb)
            .collect()
    };
    let inside_solid = |pos: ae::Vec2, size: ae::Vec2| {
        let (min, max) = (pos - size * 0.5, pos + size * 0.5);
        solids.iter().any(|b| b.min.x < max.x - 1.0 && b.max.x > min.x + 1.0 && b.min.y < max.y - 1.0 && b.max.y > min.y + 1.0)
    };
    let mut riders: BTreeMap<Entity, Rider> = BTreeMap::new();
    for _ in 0..20 * 60 {
        sim.step(ambition_app::AgentAction::default());
        let world = sim.world_mut();
        let mut players = world.query_filtered::<&ae::BodyKinematics, PrimaryPlayerOnly>();
        let player_y = players.iter(world).next().expect("a player stands in the room").pos.y;
        let mut query = world.query::<(Entity, &CharacterForm, &ae::BodyKinematics, &BodyHealth, &ActorControl, &RidingOn)>();
        for (entity, worn, kin, health, control, _) in query.iter(world) {
            let rider = riders.entry(entity).or_insert_with(|| Rider { who: worn.0.to_string(), ..Default::default() });
            if !health.alive() {
                continue;
            }
            rider.alive_ticks += 1;
            rider.shots += usize::from(control.0.fire.is_some());
            rider.buried += usize::from(inside_solid(kin.pos, kin.size()));
            rider.above_player.push(player_y - kin.pos.y);
        }
    }
    let raiders: Vec<&Rider> = riders.values().filter(|r| r.who == "npc_pirate_raider").collect();
    assert_eq!(raiders.len(), 3, "the lookout posts three raiders on sharks: {riders:?}");
    assert!(riders.len() >= 4, "and Iron Mary: {riders:?}");
    for rider in riders.values() {
        assert!(rider.alive_ticks > 0, "{} never lived in the fight: {riders:?}", rider.who);
        // Posted high, a raider cannot SEE a player on the floor; the crew calls
        // the sighting, and every one of them comes and fires.
        assert!(rider.shots > 0, "{} never fired at a player standing in the room: {riders:?}", rider.who);
        let buried = rider.buried as f32 / rider.alive_ticks as f32;
        assert!(buried < 0.10, "{} rode inside solid {:.0}% of the fight: {riders:?}", rider.who, buried * 100.0);
        // A skirmisher orbits at most ~0.65 of its standoff above its target
        // (<= ~270 px for this crew); pinned under the ceiling is ~630.
        let mut above = rider.above_player.clone();
        above.sort_by(f32::total_cmp);
        let median = above[above.len() / 2];
        assert!(median < 400.0, "{} rode a median {median:.0} px above the player: pinned high, not fighting", rider.who);
    }
}

/// Every enemy body in the room: id, entity, alive, riding something.
fn crew(sim: &mut ambition_app::Platformer2dSimHarness) -> BTreeMap<String, (Entity, bool, bool)> {
    use ambition_platformer2d::combat::components::ActorIdentity;
    let world = sim.world_mut();
    let mut q = world.query::<(Entity, &ActorIdentity, &BodyHealth, Option<&RidingOn>)>();
    q.iter(world)
        .filter(|(_, identity, ..)| identity.id.starts_with("EnemySpawn"))
        .map(|(entity, identity, health, riding)| (identity.id.clone(), (entity, health.alive(), riding.is_some())))
        .collect()
}

/// Defeat every body in `ids` through the real damage channel (a hand-zeroed
/// health bar skips the death pass that records a fate).
fn defeat(sim: &mut ambition_app::Platformer2dSimHarness, bodies: &[(Entity, ae::Vec2)]) {
    use ambition_platformer2d::combat::events::{HitEvent, HitMode, HitSource, HitTarget};
    for (entity, pos) in bodies {
        let volume: ae::CombatVolume = ae::Aabb::new(*pos, ae::Vec2::new(48.0, 48.0)).into();
        sim.world_mut().write_message(HitEvent { status: None,
            origin: None,
            properties: Default::default(),
            contact: None,
            pieces: Vec::new(),
            strike_sfx: None,
            volume,
            damage: 9_999,
            source: HitSource::Projectile,
            attacker: None,
            room: None,
            target: HitTarget::Body(*entity),
            mode: HitMode::Knockback,
            knockback: None,
            ignored_targets: Vec::new(),
            attacker_move_instance: None,
        });
    }
}

/// Defeat the whole crew, leave, come back: they are ALL back — the riders on
/// their sharks with the sharks and the parrots.
///
/// Jon: "only the sharks and parrots respawn, the riders don't". It was
/// authored so — the riders `OnRest`, the rest `OnRoomReenter`, placement by
/// placement. The room now authors its enemy ZONE's policy once
/// (`enemy_respawn: OnRoomReenter`); a placement may still state its own.
#[test]
#[ignore = "dev check: change the cove's sky lookout or its crew"]
fn defeat_the_crew_leave_and_come_back_and_riders_and_mounts_are_all_back() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(crate::common::base(), 60);
    let before = crew(&mut sim);
    let riders: Vec<&String> = before.iter().filter(|(_, (_, _, riding))| *riding).map(|(id, _)| id).collect();
    assert_eq!(before.len(), 10, "the premise: the crew is four riders, four sharks and two parrots: {before:?}");
    assert_eq!(riders.len(), 4, "the premise: four of them ride: {before:?}");
    assert!(before.values().all(|(_, alive, _)| *alive), "the premise: all alive on entry");
    {
        let world = sim.world_mut();
        let mut q = world.query::<(&ambition_platformer2d::combat::components::ActorIdentity, &ambition_platformer2d::actor::ActorConfig)>();
        for (identity, config) in q.iter(world).filter(|(identity, _)| identity.id.starts_with("EnemySpawn")) {
            assert!(
                matches!(config.tuning.respawn, ambition_platformer2d::entity_catalog::placements::RespawnPolicy::OnRoomReenter),
                "{} is built {:?}: the zone's policy did not reach it",
                identity.id,
                config.tuning.respawn
            );
        }
    }

    let bodies: Vec<(Entity, ae::Vec2)> = {
        let world = sim.world_mut();
        let mut q = world.query::<(Entity, &ambition_platformer2d::combat::components::ActorIdentity, &ae::BodyKinematics)>();
        q.iter(world)
            .filter(|(_, identity, _)| identity.id.starts_with("EnemySpawn"))
            .map(|(entity, _, kin)| (entity, kin.pos))
            .collect()
    };
    defeat(&mut sim, &bodies);
    for _ in 0..120 {
        sim.step(crate::common::base());
        if crew(&mut sim).values().all(|(_, alive, _)| !*alive) {
            break;
        }
    }
    assert!(crew(&mut sim).values().all(|(_, alive, _)| !*alive), "the premise: the whole crew is down");

    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, "pirate_cove"), "pirate_cove");
    assert_eq!(crate::common::walk_through_the_door_to(&mut sim, ROOM), ROOM);
    sim.step_n(crate::common::base(), 60);
    let after = crew(&mut sim);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>(),
        "the same crew comes back"
    );
    for (id, (_, alive, riding)) in &after {
        assert!(*alive, "{id} did not come back");
        assert_eq!(*riding, before[id].2, "{id} came back {} its mount", if *riding { "on" } else { "off" });
    }
}

/// Each rider STANDS in its shark's saddle: its soles on the seat drawn on the
/// shark's back, not on the top of the shark's box (which rises to the dorsal
/// fin's tip) nor inside its body.
///
/// The margin is a share of the shark's own height, not a distance: a literal
/// 25 wu was the old art's fin height and failed the redrawn shark's correct
/// seat (17.8 wu under a 56 wu box's top).
///
/// Jon: the riders "are more floating on top of them". A mount's seat is where
/// a rider's soles rest (`Mountable::seat`), so any rider stands on it on its own
/// feet; the shark's row authors its drawn saddle, ~7 wu above its centre.
#[test]
#[ignore = "dev check: change the cove's sky lookout or its crew"]
fn every_rider_stands_in_its_sharks_saddle() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    sim.step_n(crate::common::base(), 30);
    let world = sim.world_mut();
    let mounts: BTreeMap<Entity, ae::BodyKinematics> = world
        .query::<(Entity, &ae::BodyKinematics, &ambition_platformer2d::mount::Mountable)>()
        .iter(world)
        .map(|(entity, kin, _)| (entity, kin.clone()))
        .collect();
    let riders: Vec<(ae::BodyKinematics, Entity)> = world
        .query::<(&ae::BodyKinematics, &RidingOn)>()
        .iter(world)
        .map(|(kin, riding)| (kin.clone(), riding.mount))
        .collect();
    assert_eq!(riders.len(), 4, "the premise: four riders mounted");
    for (rider, mount) in riders {
        let shark = &mounts[&mount];
        let soles = rider.pos.y + rider.size().y * 0.5;
        let box_top = shark.pos.y - shark.size().y * 0.5;
        assert!(
            soles - box_top > shark.size().y * 0.25 && soles < shark.pos.y,
            "a rider stands in the saddle on the shark's back (soles {soles:.1}), not on its box top \
             ({box_top:.1}, fins included) nor inside its body (centre {:.1})",
            shark.pos.y
        );
    }
}

/// A ride holds its rider without writing the rider's gravity. The saddle owns
/// the rider's pose, so the frame resolves no pull for it; the rider's authored
/// scale (a raider walks: 1.0) stays as authored for the whole ride, so a
/// dismount has nothing to restore.
#[test]
#[ignore = "dev check: change the cove's sky lookout or its crew"]
fn a_ride_holds_its_rider_without_writing_its_gravity() {
    use ambition_platformer2d::platformer::frame_env::ResolvedMotionFrame;
    let mut sim = fixed_60hz_room_sim(ROOM);
    let mut held_ticks = 0;
    for _ in 0..3 * 60 {
        sim.step(ambition_app::AgentAction::default());
        let world = sim.world_mut();
        let mut riders = world.query::<(
            &CharacterForm,
            &ae::ActorSurfaceState,
            &ResolvedMotionFrame,
            &RidingOn,
            bevy::prelude::Has<ae::PoseOwnedExternally>,
        )>();
        for (worn, surface, frame, _, held) in riders.iter(world) {
            if worn.0.to_string() != "npc_pirate_raider" || !held {
                continue;
            }
            held_ticks += 1;
            assert_eq!(
                surface.gravity_scale, 1.0,
                "the ride wrote a raider's authored gravity scale"
            );
            assert_eq!(
                frame.get().acceleration(),
                ae::Vec2::ZERO,
                "a raider held in the saddle still resolved a pull"
            );
        }
    }
    assert!(held_ticks > 0, "the premise: raiders ride held in the lookout");
}

/// A rider steers in flight because its MOUNT flies. A raider walks (its
/// authored scale is 1.0), and the ride no longer writes that scale, so a brain
/// that asked the rider about itself would think the pair walks. A Skirmisher
/// that thinks it walks stands still while it has nobody to fight; one on a
/// shark sweeps. MEASURED with the rider asked about itself: one raider hung
/// still for 60 of its first 120 ticks. A raider that has just seen its foe
/// hangs a beat on purpose (its notice, as a flyer's is): those ticks are its
/// look, not a rider that thinks it walks. The beat's last tick reads as over
/// once the brain has counted it down, so a tick after one that was noticing
/// is the look too.
#[test]
#[ignore = "dev check: change the cove's sky lookout or its crew"]
fn a_rider_on_a_flying_mount_steers_in_flight_from_the_first_tick() {
    let mut sim = fixed_60hz_room_sim(ROOM);
    let mut still: BTreeMap<Entity, (String, usize)> = BTreeMap::new();
    let mut was_noticing: std::collections::BTreeSet<Entity> = Default::default();
    for _ in 0..2 * 60 {
        sim.step(ambition_app::AgentAction::default());
        let world = sim.world_mut();
        let mut riders = world.query::<(
            Entity,
            &CharacterForm,
            &ActorControl,
            &RidingOn,
            &BodyHealth,
            Option<&ambition_platformer2d::characters::brain::Brain>,
        )>();
        for (entity, worn, control, _, health, brain) in riders.iter(world) {
            let row = still.entry(entity).or_insert_with(|| (worn.0.to_string(), 0));
            let noticing = brain.is_some_and(ambition_platformer2d::characters::brain::Brain::is_noticing);
            let looking = noticing || was_noticing.contains(&entity);
            if noticing {
                was_noticing.insert(entity);
            } else {
                was_noticing.remove(&entity);
            }
            if health.alive() && !looking && control.0.velocity_target.vec().length() <= 1e-3 {
                row.1 += 1;
            }
        }
    }
    assert_eq!(still.len(), 4, "the premise: four riders on sharks: {still:?}");
    for (who, ticks) in still.values() {
        assert_eq!(*ticks, 0, "{who} hung still in the saddle of a flying shark: {still:?}");
    }
}

/// Knock a raider out of the saddle and its shark is the protagonist's to take:
/// the prompt offers the ride and the press boards it. The cove's crew is the
/// shipped road to a riderless shark (MOUNT-RIDER-CUSTOMER).
#[test]
#[ignore = "dev check: change the cove's sky lookout or its crew"]
fn a_raider_s_shark_is_the_protagonist_s_once_the_raider_is_down() {
    use ambition_app::AgentAction;
    use ambition_platformer2d::sim_view::affordances::{InteractVariant, NearestInteractable};
    let mut sim = fixed_60hz_room_sim(ROOM);
    for _ in 0..10 {
        sim.step(AgentAction::default());
    }
    let world = sim.world_mut();
    let mut riders = world.query::<(Entity, &RidingOn, &BodyHealth)>();
    let (rider, shark) = riders
        .iter(world)
        .find(|(_, _, health)| health.alive())
        .map(|(rider, riding, _)| (rider, riding.mount))
        .expect("the crew rides");
    let rider_pos = world.get::<ae::BodyKinematics>(rider).expect("a body").pos;
    defeat(&mut sim, &[(rider, rider_pos)]);
    // Long enough for the blow's hitstop to pass with the shark still flying.
    for _ in 0..30 {
        sim.step(AgentAction::default());
    }
    assert!(!sim.world().get::<BodyHealth>(rider).expect("rider").alive(), "premise: the raider is down");
    assert!(sim.world().get::<BodyHealth>(shark).expect("shark").alive(), "premise: its shark lives");

    let home = {
        let world = sim.world_mut();
        world.query_filtered::<Entity, PrimaryPlayerOnly>().single(world).expect("a protagonist")
    };
    let beside_the_shark = |sim: &mut ambition_app::Platformer2dSimHarness| {
        let at = sim.world().get::<ae::BodyKinematics>(shark).expect("shark").pos;
        let mut kin = sim.world_mut().get_mut::<ae::BodyKinematics>(home).expect("protagonist");
        kin.pos = at + ae::Vec2::new(-40.0, 0.0);
        kin.vel = ae::Vec2::ZERO;
    };
    beside_the_shark(&mut sim);
    sim.step(AgentAction::default());
    assert!(
        matches!(
            sim.world().resource::<NearestInteractable>().for_body(home),
            InteractVariant::Ride(_)
        ),
        "beside a riderless shark the prompt offers {:?}",
        sim.world().resource::<NearestInteractable>().for_body(home)
    );
    beside_the_shark(&mut sim);
    sim.step(AgentAction { interact: true, ..AgentAction::default() });
    for _ in 0..3 {
        sim.step(AgentAction::default());
    }
    assert_eq!(
        sim.world().get::<RidingOn>(home).map(|riding| riding.mount),
        Some(shark),
        "the press did not board the raider's shark"
    );
}

/// The lookout's way up, with the base kit: the ladder to the captain's perch,
/// the walk in the rigging, and the crow's nest.
#[test]
#[ignore = "dev check: change the cove's sky lookout or its crew"]
fn the_lookouts_rigging_goes_from_the_deck_to_the_crows_nest() {
    use crate::common::{walk, world};
    let mut app = world::a_session_in(ROOM);
    walk::the_base_kit(&mut walk::Keys::new(&mut app));
    world::clear_the_foes(&mut app);
    world::go_to(&mut app, ae::Vec2::new(220.0, 456.0), "the captain's perch");
    world::go_to(&mut app, ae::Vec2::new(1110.0, 360.0), "the crow's nest");
    world::go(&mut app, "pirate_cove", None);
}
