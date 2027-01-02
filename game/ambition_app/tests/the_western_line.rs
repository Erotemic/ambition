#![cfg(feature = "rl_sim")]
//! The Frontier's passenger line (`generators/frontier/rail_line.py`): a
//! traveler with the base kit boards at Halfway Siding, rides to Dry Dock,
//! gets off on its platform, and walks back by the road. The belt is one room,
//! so a rider can jump off between two stations, too.

use crate::common::walk::{stand_at_the_arrival, the_base_kit, walk_to, Pad};
use ambition_platformer2d::engine_core as ae;
use crate::common::{base, fixed_60hz_room_sim};
use ambition_app::{AgentAction, Platformer2dSimHarness};
use ambition_platformer2d::world::collision::MovingPlatformSet;

/// The room that the belt is (`rail_belt.STAGE`).
pub(crate) const STAGE: &str = "frontier_belt";
/// A stretch of the stage: its arrival, and its place from the west end.
pub(crate) type Stretch = (&'static str, usize);
pub(crate) const CINDER: Stretch = ("frontier_belt_cinder_reach", 1);
pub(crate) const DRY_DOCK: Stretch = ("frontier_belt_dry_dock_platform", 2);
pub(crate) const SAGE: Stretch = ("frontier_belt_sage_basin", 3);
pub(crate) const GLASS: Stretch = ("frontier_belt_glass_flats", 4);
pub(crate) const MESA: Stretch = ("frontier_belt_red_mesa", 5);
pub(crate) const RAIL_CUT: Stretch = ("frontier_capital_rail_cut", 6);
pub(crate) const DUNES: Stretch = ("frontier_belt_east_dunes", 9);
pub(crate) const FREIGHT: Stretch = ("frontier_belt_capital_freight", 8);
pub(crate) const SALT: Stretch = ("frontier_belt_outer_salt", 11);
pub(crate) const SPEEDWAY: Stretch = ("frontier_belt_west_salt", 12);
pub(crate) const PLATFORM: f32 = 620.0;
pub(crate) const ROAD: f32 = 1408.0;

pub(crate) const LINE: &str = "frontier_siding_line";
pub(crate) const MESA_LINE: &str = "frontier_mesa_line";

/// The x on the stage of a place `x` px into `stretch`.
pub(crate) fn along((_, nth): Stretch, x: f32) -> f32 {
    nth as f32 * 4096.0 + x
}

/// The stage with the player at the arrival of `stretch`.
pub(crate) fn stage_at((arrival, _): Stretch) -> Platformer2dSimHarness {
    let mut sim = fixed_60hz_room_sim(STAGE);
    stand_at_the_arrival(sim.world_mut(), arrival);
    sim
}

/// The middle and the travel this tick of one surface of the train of `line`.
pub(crate) fn car(sim: &mut Platformer2dSimHarness, line: &str, name: &str) -> ((f32, f32), f32) {
    let id = format!("{line}_{name}");
    let world = sim.world_mut();
    let mut rooms = world.query::<&MovingPlatformSet>();
    let car = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == id)).expect("the stage has the train");
    ((car.pos.x, car.pos.y), car.last_delta().x)
}

pub(crate) fn feet(sim: &mut Platformer2dSimHarness) -> f32 {
    let seen = sim.observation();
    seen.player_pos.1 + seen.player_size.1 / 2.0
}

/// Hold the stick to `axis` until `done`, or fail after `frames`.
pub(crate) fn hold(sim: &mut Platformer2dSimHarness, axis: f32, frames: usize, what: &str, mut done: impl FnMut(&mut Platformer2dSimHarness) -> bool) {
    for _ in 0..frames {
        if done(sim) {
            return;
        }
        sim.step(AgentAction { move_x: axis, ..base() });
    }
    let seen = sim.observation();
    panic!("{what}: at {:?} in {}, on ground {}", seen.player_pos, seen.active_room, seen.on_ground);
}

/// Wait for the train of `line` to stand with its first coach at `x`.
pub(crate) fn wait_for_the_train(sim: &mut Platformer2dSimHarness, line: &str, x: f32) {
    for _ in 0..60 * 140 {
        let (at, moved) = car(sim, line, "coach_1");
        if (at.0 - x).abs() < 1.0 && moved == 0.0 {
            return;
        }
        sim.step(base());
    }
    panic!("the train did not come to {x}: {:?}", car(sim, line, "coach_1"));
}

fn in_coach(sim: &mut Platformer2dSimHarness, number: u8) -> bool {
    let world = sim.world_mut();
    let player = crate::common::walk::the_player(world);
    world.get::<ambition_platformer2d::world::cabins::InCabin>(player)
        .is_some_and(|place| place.inside() == Some(format!("{LINE}_coach_{number}_inside").as_str()))
}

/// Make a short jump to the gangway. A full jump reaches the brake wheel.
pub(crate) fn board_at_the_siding(sim: &mut Platformer2dSimHarness) {
    hold(sim, 1.0, 600, "she walks to the gangway", |sim| sim.observation().player_pos.0 > 1362.0);
    crate::story_mechanics_land::run_line(sim, "world.wait_for_train frontier_siding_line");
    // Skip the first part of the stop. The player still boards on foot.
    crate::story_mechanics_land::run_line(sim, "world.wait 0.60");
    wait_for_the_train(sim, LINE, 790.0 + 280.0);
    sim.step(AgentAction { jump: true, jump_held: true, ..base() });
    sim.step(AgentAction { jump_released: true, ..base() });
    sim.step_n(base(), 45);
    assert!((feet(sim) - 608.0).abs() < 2.0, "she stands on the gangway at {:?}, feet {}", sim.observation().player_pos, feet(sim));
    hold(sim, -1.0, 130, "she enters through the east door", |sim| {
        sim.observation().player_pos.0 - car(sim, LINE, "coach_1").0.0 < 45.0
    });
    sim.step_n(base(), 15);
    assert!(in_coach(sim, 1), "she entered the coach at {:?}", sim.observation().player_pos);
}

fn leave_by_the_gangway(sim: &mut Platformer2dSimHarness) {
    hold(sim, 1.0, 150, "she walks out onto the gangway", |sim| {
        sim.observation().player_pos.0 >= car(sim, LINE, "coach_1_gangway").0.0 - 10.0
    });
    sim.step_n(base(), 10);
    assert!(!in_coach(sim, 1) && !in_coach(sim, 2));
    assert!((feet(sim) - 608.0).abs() < 2.0);
}

/// The same gangway serves both doors. Dropping from above either car
/// leaves the traveler on the station platform in front of the train.
#[test]
fn a_gangway_admits_both_coaches_but_the_roof_does_not() {
    let mut sim = fixed_60hz_room_sim(STAGE);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    board_at_the_siding(&mut sim);
    leave_by_the_gangway(&mut sim);
    hold(&mut sim, 1.0, 50, "she enters the second coach", |sim| in_coach(sim, 2));
    hold(&mut sim, -1.0, 50, "she returns to the gangway", |sim| {
        sim.observation().player_pos.0 < car(sim, LINE, "coach_1_gangway").0.0 + 8.0
    });
    sim.step_n(base(), 12);
    assert!(!in_coach(&mut sim, 2));

    sim.step(AgentAction { jump: true, jump_held: true, ..base() });
    sim.step_n(AgentAction { jump_held: true, ..base() }, 45);
    assert!((feet(&mut sim) - 526.0).abs() < 2.0, "she reaches the brake wheel");
    sim.step(AgentAction { move_x: -1.0, jump: true, jump_held: true, ..base() });
    sim.step_n(AgentAction { move_x: -1.0, jump_held: true, ..base() }, 40);
    sim.step_n(base(), 15);
    assert!((feet(&mut sim) - 480.0).abs() < 2.0, "she stands on the roof");
    sim.step(AgentAction { move_y: 1.0, jump: true, jump_held: true, ..base() });
    for _ in 0..50 {
        sim.step(base());
        assert!(!in_coach(&mut sim, 1));
    }
    assert!((feet(&mut sim) - PLATFORM).abs() < 2.0, "she lands at the station");
}

/// Stand still in the coach until `there`, and give the room and her place in
/// the coach at each tick. She keeps her place, and no room changes.
pub(crate) fn ride(sim: &mut Platformer2dSimHarness, there: impl Fn(f32, f32) -> bool) {
    let seat = |sim: &mut Platformer2dSimHarness| sim.observation().player_pos.0 - car(sim, LINE, "coach_1").0 .0;
    let boarded = seat(sim);
    for _ in 0..60 * 90 {
        let seen = sim.step(base());
        assert_eq!(seen.active_room, STAGE, "no room changes on the ride");
        let seat = seat(sim);
        assert!((seat - boarded).abs() < 24.0, "she keeps her place in the coach: {boarded} to {seat} at {:?}", seen.player_pos);
        let ((x, _), moved) = car(sim, LINE, "coach_1");
        if there(x, moved) {
            return;
        }
    }
    panic!("the ride does not get there: she is at {:?}", sim.observation().player_pos);
}

#[test]
fn a_traveler_rides_from_halfway_siding_to_dry_dock_and_walks_back() {
    let mut sim = fixed_60hz_room_sim(STAGE);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    assert!((feet(&mut sim) - PLATFORM).abs() < 2.0, "she starts on the platform: {}", feet(&mut sim));
    board_at_the_siding(&mut sim);
    ride(&mut sim, |x, moved| (x - along(DRY_DOCK, 214.0 + 280.0)).abs() < 1.0 && moved == 0.0);

    leave_by_the_gangway(&mut sim);
    sim.step(AgentAction { move_y: 1.0, jump: true, jump_held: true, ..base() });
    sim.step_n(base(), 30);
    assert!((feet(&mut sim) - PLATFORM).abs() < 2.0, "she stands on Dry Dock's platform: feet {} at {:?}", feet(&mut sim), sim.observation().player_pos);

    // The stair to the road, and the road back.
    // She walks off its foot: a traveler who turns round on the stair goes up it.
    hold(&mut sim, 1.0, 60 * 30, "the stair goes down to the road", |sim| {
        (feet(sim) - ROAD).abs() < 2.0 && sim.observation().player_pos.0 > along(DRY_DOCK, 3740.0)
    });
    hold(&mut sim, -1.0, 60 * 60, "the road goes back west", |sim| sim.observation().player_pos.0 < along(DRY_DOCK, -100.0));
    assert!((feet(&mut sim) - ROAD).abs() < 40.0, "she is on the road in Cinder Reach: feet {}", feet(&mut sim));
}

/// A jump in a coach at speed is a jump on still ground: she comes down where
/// she jumped, and the stick moves her in the coach as it does in a room.
#[test]
fn a_rider_who_jumps_in_a_coach_at_speed_stays_with_it() {
    let mut sim = fixed_60hz_room_sim(STAGE);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    board_at_the_siding(&mut sim);
    ride(&mut sim, |_, moved| moved > 6.0);
    let seat = |sim: &mut Platformer2dSimHarness| sim.observation().player_pos.0 - car(sim, LINE, "coach_1").0 .0;
    let mut hop = |axis: f32| {
        let (from, floor) = (seat(&mut sim), feet(&mut sim));
        sim.step(AgentAction { move_x: axis, jump: true, jump_held: true, ..base() });
        let mut high = floor;
        for _ in 0..90 {
            high = high.min(feet(&mut sim));
            if sim.observation().on_ground { break; }
            sim.step(AgentAction { move_x: axis, jump_held: true, ..base() });
        }
        assert!((feet(&mut sim) - floor).abs() < 2.0, "she comes down on the coach's floor: {floor} to {}", feet(&mut sim));
        assert!(floor - high > 60.0, "she jumped: {}", floor - high);
        let went = seat(&mut sim) - from;
        sim.step_n(base(), 20);
        went
    };
    for _ in 0..3 {
        let went = hop(0.0);
        assert!(went.abs() < 8.0, "she comes down {went} px from where she jumped");
    }
    let (east, west) = (hop(1.0), hop(-1.0));
    assert!((60.0..200.0).contains(&east) && (east + west).abs() < 16.0, "the stick moves her the same way each way: {east} and {west}");
}

/// What she lets go of on the moving train has the train's motion: a shot goes
/// as fast from her to the east as to the west, and a dropped gun lies where
/// she stood.
#[test]
fn a_shot_and_a_dropped_item_keep_the_motion_of_the_train() {
    use ambition_platformer2d::{combat::held_items::HeldItem, held_items};
    use ambition_platformer2d::{engine_core::ControlFrame, sim::{ControlButton, ControlButtons}};
    use bevy::ecs::system::RunSystemOnce;
    let mut sim = fixed_60hz_room_sim(STAGE);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    board_at_the_siding(&mut sim);
    // Clear the passengers so the muzzle is free on both sides.
    hold(&mut sim, -1.0, 100, "she walks past the seats", |sim| {
        sim.observation().player_pos.0 - car(sim, LINE, "coach_1").0.0 < -100.0
    });
    sim.step_n(base(), 20);
    sim.world_mut()
        .run_system_once(
            |mut commands: bevy::prelude::Commands,
             catalog: ambition_platformer2d::characters::held_items::HeldItems,
             mut bodies: bevy::prelude::Query<
                (bevy::prelude::Entity, ambition_platformer2d::combat::hand::RepertoireQuery),
                ambition_platformer2d::platformer::markers::PrimaryPlayerOnly,
            >| {
                let (player, mut hand) = bodies.single_mut().expect("one primary body");
                let spec = catalog.get("gun_sword").expect("the shipped gun").clone();
                held_items::equip_held_spec(&mut commands, player, &mut hand, HeldItem::own(spec));
            },
        )
        .expect("she has the gun");
    ride(&mut sim, |_, moved| moved > 6.0);
    let mut shot = |axis: f32| {
        sim.step(AgentAction { move_x: axis, ..base() });
        sim.step_n(base(), 20);
        let player = crate::common::walk::the_player(sim.world_mut());
        assert!(sim.world().get::<HeldItem>(player).is_some(), "she holds the gun");
        sim.step_frame(ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::ATTACK), ..ControlFrame::default() });
        for _ in 0..40 {
            let world = sim.world_mut();
            let mut shots = world.query_filtered::<(&ae::BodyKinematics, Option<&ambition_platformer2d::world::cabins::InCabin>), bevy::prelude::With<ambition_platformer2d::projectiles::ProjectileGameplay>>();
            if let Some((kin, place)) = shots.iter(world).next() {
                assert_eq!(place.and_then(|p| p.inside()), Some("frontier_siding_line_coach_1_inside"));
                let went = kin.vel.x;
                let run = car(&mut sim, LINE, "coach_1").1 * 60.0;
                sim.step_n(base(), 60);
                return went - run;
            }
            sim.step(base());
        }
        panic!("the gun did not fire at {axis} from {:?}", sim.observation().player_pos);
    };
    let (east, west) = (shot(1.0), shot(-1.0));
    assert!(east > 100.0 && (east + west).abs() < 20.0, "the shot leaves her at one speed each way: {east} and {west}");

    let coach = |sim: &mut Platformer2dSimHarness| car(sim, LINE, "coach_1").0 .0;
    let stood = sim.observation().player_pos.0 - coach(&mut sim);
    sim.step_frame(ControlFrame { buttons: ControlButtons::NONE.press(ControlButton::GRAB), ..ControlFrame::default() });
    sim.step_n(base(), 60);
    let at = coach(&mut sim);
    let world = sim.world_mut();
    let mut items = world.query::<(&held_items::GroundItem, &ae::BodyKinematics, &ambition_platformer2d::world::cabins::InCabin)>();
    let near = items.iter(world)
        .filter(|(_, kin, place)| place.inside() == Some("frontier_siding_line_coach_1_inside") && (kin.aabb().max.y - 608.0).abs() < 2.0)
        .map(|(_, kin, _)| (kin.pos.x - at - stood).abs()).fold(f32::MAX, f32::min);
    assert!(near < 24.0, "the gun lies where she let it go: {near} px off");
}

/// Between two stations, past where one room ended and the next began: she
/// drops through the coach's floor and the track, lands in the country under
/// the train, and walks to a station.
#[test]
fn a_rider_jumps_off_between_stations_and_walks_to_one() {
    let mut sim = fixed_60hz_room_sim(STAGE);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    board_at_the_siding(&mut sim);
    // The train covers part of the gap while she walks from her seat to the door.
    ride(&mut sim, |x, moved| moved > 0.0 && x > along(DRY_DOCK, -1500.0));

    leave_by_the_gangway(&mut sim);
    // Down through each floor she stands on, until she is off the viaduct.
    let off = sim.observation().player_pos.0;
    for frame in 0..60 * 6 {
        if feet(&mut sim) > 740.0 {
            break;
        }
        let press = frame % 20 == 0;
        sim.step(AgentAction { move_y: 1.0, jump: press, jump_held: press, ..base() });
    }
    hold(&mut sim, 0.0, 60 * 6, "she lands", |sim| sim.observation().on_ground);
    let landed = sim.observation();
    eprintln!("she got off at {off} and landed at {:?}, feet {}", landed.player_pos, feet(&mut sim));
    assert_eq!(landed.active_room, STAGE);
    assert!(feet(&mut sim) > 1000.0, "she is in the country under the track: feet {}", feet(&mut sim));
    assert!((landed.player_pos.0 - off).abs() < 1200.0, "under where she jumped: {off} to {}", landed.player_pos.0);
    assert!(sim.observation().hp_fraction() > 0.0);

    // Out of the cut she fell in, by the road to the foot of a station's
    // stair. She holds up to step onto it (its boarding is `up`), which the
    // surface graph has no leg for: the stick takes her up from there.
    walk_to(&mut Pad::new(&mut sim), ae::Vec2::new(along(DRY_DOCK, 3760.0), ROAD)).expect("to the foot of Dry Dock's stair");
    for _ in 0..60 * 30 {
        if sim.observation().player_pos.0 < along(DRY_DOCK, 1400.0) {
            break;
        }
        sim.step(AgentAction { move_x: -1.0, move_y: -1.0, ..base() });
    }
    sim.step_n(base(), 30);
    assert!((feet(&mut sim) - PLATFORM).abs() < 2.0, "she is on Dry Dock's platform: feet {} at {:?}", feet(&mut sim), sim.observation().player_pos);
}

/// Climb from Dry Dock's platform to a coach's roof while the mesa line's
/// train stands there, ride into Sage Basin as `rides` says, and return her
/// feet past its low bridge, with her place along the coach before and after.
pub(crate) fn ride_the_roof_under_the_low_bridge(rides: AgentAction) -> (f32, f32, f32) {
    let bridge = along(SAGE, 1480.0);
    let mut sim = stage_at(DRY_DOCK);
    sim.step_n(base(), 30);
    the_base_kit(&mut Pad::new(&mut sim));
    hold(&mut sim, 1.0, 600, "she walks to the platform's end", |sim| sim.observation().player_pos.0 > along(DRY_DOCK, 1395.0));
    let on_the_roof = (0..3).any(|_| {
        wait_for_the_train(&mut sim, MESA_LINE, along(DRY_DOCK, 494.0));
        for (axis, x, top) in [(1.0, along(DRY_DOCK, 1480.0), 544.0), (-1.0, along(DRY_DOCK, 1330.0), 480.0)] {
            sim.step(AgentAction { move_x: axis, jump: true, jump_held: true, ..base() });
            for _ in 0..70 {
                let short = (x - sim.observation().player_pos.0) * axis > 0.0;
                sim.step(AgentAction { move_x: if short { axis } else { 0.0 }, jump_held: true, ..base() });
            }
            if (feet(&mut sim) - top).abs() > 2.0 {
                eprintln!("she missed the step at {top}: feet {} at {:?}", feet(&mut sim), sim.observation().player_pos);
                return false;
            }
        }
        true
    });
    assert!(on_the_roof, "she climbs by the trunk to the coach's roof");

    let mut before = None;
    for _ in 0..60 * 60 {
        let seen = sim.observation();
        let warned = seen.player_pos.0 > bridge - 620.0;
        if warned && before.is_none() {
            let coach = car(&mut sim, MESA_LINE, "coach_2_roof").0.0;
            before = Some(seen.player_pos.0 - coach);
        }
        let ((tail, _), _) = car(&mut sim, MESA_LINE, "coach_1");
        if tail > bridge + 500.0 { break; }
        sim.step(if warned { rides.clone() } else { base() });
    }
    let coach = car(&mut sim, MESA_LINE, "coach_2_roof").0.0;
    (feet(&mut sim), before.expect("she rode as far as the ropes"), sim.observation().player_pos.0 - coach)
}

#[test]
fn a_low_bridge_sweeps_a_rider_off_the_roof_unless_she_crouches() {
    let (feet, before, after) = ride_the_roof_under_the_low_bridge(AgentAction { move_y: 1.0, ..base() });
    assert!((feet - 480.0).abs() < 2.0 && (after - before).abs() < 8.0, "crouched, she stays: feet {feet}, {before} to {after}");
    let (feet, before, after) = ride_the_roof_under_the_low_bridge(base());
    assert!(before - after > 100.0, "standing, she is swept back: feet {feet}, {before} to {after}");
}

/// `world.set_train_speed` on one line's train: its cars keep their places in
/// the train and its passengers keep their seats at each speed, the other
/// lines' trains go on, and a rider keeps her place on a roof.
#[test]
fn one_train_changes_its_speed_and_keeps_its_cars_its_people_and_its_rider() {
    use crate::story_mechanics_land::run_line;
    const CARS: [&str; 5] = ["coach_1", "coach_2", "flat", "box", "loco"];
    let mut sim = stage_at(DRY_DOCK);
    the_base_kit(&mut Pad::new(&mut sim));
    let west_ends = |sim: &mut Platformer2dSimHarness| CARS.map(|name| car(sim, MESA_LINE, name).0 .0);
    let speed = |sim: &mut Platformer2dSimHarness, line: &str| {
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        let found = rooms.iter(world).find_map(|set| set.0.iter().find(|platform| platform.id == format!("{line}_coach_1"))).expect("the train");
        found.speed_fraction()
    };
    // It has left Dry Dock for the east.
    for _ in 0..60 * 140 {
        let ((x, _), moved) = car(&mut sim, MESA_LINE, "coach_1");
        if moved > 9.0 && x < along(DRY_DOCK, 1100.0) {
            break;
        }
        sim.step(base());
    }
    let train = west_ends(&mut sim);

    // The rider, on the first coach's roof. She crouches for the low bridges.
    let crouched = AgentAction { move_y: 1.0, ..base() };
    let ((roof, top), _) = car(&mut sim, MESA_LINE, "coach_1_roof");
    crate::common::walk::put_feet_on(sim.world_mut(), ae::Vec2::new(roof, top - 8.0));
    sim.step_n(crouched.clone(), 5);
    let place = |sim: &mut Platformer2dSimHarness| sim.observation().player_pos.0 - car(sim, MESA_LINE, "coach_1_roof").0 .0;
    let stood = place(&mut sim);

    for fraction in [0.0, 0.5, 1.0, 2.0] {
        run_line(&mut sim, &format!("world.set_train_speed {MESA_LINE} {fraction}"));
        sim.step_n(crouched.clone(), 90);
        let now = west_ends(&mut sim);
        for n in 1..CARS.len() {
            let (was, is) = (train[n] - train[0], now[n] - now[0]);
            assert!((was - is).abs() < 1.0, "at {fraction} the {} is {is} from the last car, not {was}", CARS[n]);
        }
        assert_eq!([LINE, "frontier_salt_line"].map(|line| speed(&mut sim, line)), [1.0, 1.0], "the other trains go on");
        assert_eq!(speed(&mut sim, MESA_LINE), fraction);
        the_passengers_are_seated(&mut sim, &format!("at speed {fraction}"));
        let stands = place(&mut sim);
        assert!((stands - stood).abs() < 2.0, "at {fraction} the rider is at {stands} on the roof, not {stood}");
    }
}

/// The mesa line's two passengers are in their seats on the coach's floor.
pub(crate) fn the_passengers_are_seated(sim: &mut Platformer2dSimHarness, when: &str) {
    let ((coach, floor), _) = car(sim, MESA_LINE, "coach_1");
    let world = sim.world_mut();
    let mut bodies = world.query::<(&ambition_platformer2d::characters::actor::CharacterForm, &ae::BodyKinematics)>();
    for (who, seat) in [("npc_frontier_schoolteacher", 44.0), ("npc_frontier_shearer", 97.0)] {
        let kin = bodies.iter(world).find(|(form, _)| form.id() == who).unwrap_or_else(|| panic!("{who} is in the room")).1;
        let (along, feet) = (kin.pos.x - coach, kin.pos.y + kin.size().y * 0.5);
        assert!((along - seat).abs() < 30.0 && (feet - (floor - 8.0)).abs() < 2.0, "{who} {when}: {along} along the coach, feet {feet}");
    }
}

/// The people in the coach are where the timetable has it.
#[test]
fn the_passengers_ride_in_their_coach() {
    let mut sim = stage_at(GLASS);
    for wait in [2, 60 * 30, 60 * 60] {
        sim.step_n(base(), wait);
        the_passengers_are_seated(&mut sim, &format!("after {wait} ticks"));
    }
}

/// A locomotive answers a traveler on the rails while they are on their feet,
/// and not while they are a train. The train is held, and stood up by hand: a
/// stop comes once in two minutes.
#[test]
fn a_locomotive_talks_only_while_they_stand() {
    use ambition_platformer2d::interaction_runtime::{InteractOperation, InteractSelection};
    use ambition_platformer2d::world::{placements::VoiceOf, platforms::{FormRiders, MovingPlatformState, PlatformForm}};
    fn train(sim: &mut Platformer2dSimHarness, change: impl Fn(&mut MovingPlatformState)) {
        let world = sim.world_mut();
        for mut set in world.query::<&mut MovingPlatformSet>().iter_mut(world) {
            set.0.iter_mut().filter(|car| car.id.starts_with(LINE)).for_each(&change);
        }
    }
    fn offered(sim: &mut Platformer2dSimHarness) -> bool {
        sim.step_n(base(), 3);
        let world = sim.world_mut();
        let voices: Vec<_> = world.query::<(bevy::prelude::Entity, &VoiceOf)>().iter(world)
            .filter(|(_, voice)| voice.ride.platform == format!("{LINE}_loco")).map(|(body, _)| body).collect();
        let [voice] = voices[..] else { panic!("Tomas has one voice: {voices:?}") };
        world.resource::<InteractSelection>().0.values()
            .any(|chosen| chosen.operation == InteractOperation::Talk && chosen.target == Some(voice))
    }
    let mut sim = stage_at(DRY_DOCK);
    train(&mut sim, |car| car.set_throttle(0.0));
    sim.step_n(base(), 5);
    let ((x, _), _) = car(&mut sim, LINE, "loco");
    sim.teleport_player((x, 690.0));
    assert!(!offered(&mut sim), "a train does not talk");
    let stand = |car: &mut MovingPlatformState| car.change_form(Some(PlatformForm { row: "robot_idle".into(), seconds: 0.0, left: 0.0, riders: FormRiders::Wait }));
    train(&mut sim, stand);
    assert!(offered(&mut sim), "he answers on his feet");
    sim.step(AgentAction { interact: true, interact_held: true, ..base() });
    sim.step_n(base(), 2);
    let mut dialog = sim.world_mut().resource_mut::<ambition_platformer2d::dialog::DialogState>();
    assert!(dialog.active(), "the press opens his conversation");
    dialog.close();
    sim.step_n(base(), 5);
    train(&mut sim, |car| car.change_form(None));
    assert!(!offered(&mut sim), "he is a train again");
}

#[test]
fn the_siding_engine_clears_the_roofs_and_folds_before_both_departures() {
    use ambition_platformer2d::sprite_sheet::prop_sheets::lowered_platform_looks;
    let mut sim = stage_at(DRY_DOCK);
    sim.step_n(base(), 2);
    let world = sim.world_mut();
    let mut engine = world.query::<&MovingPlatformSet>().iter(world)
        .flat_map(|set| set.0.iter()).find(|car| car.id == format!("{LINE}_loco")).unwrap().clone();
    let look = &lowered_platform_looks(ambition_content::pack::shipped()).unwrap()["frontier_loco_tomas"];
    let flight = look.flies.as_ref().unwrap();
    let scale = engine.size.x / (look.span_px[1] - look.span_px[0]);
    engine.set_throttle(1.);
    engine.set_line(1.);
    let mut directions = std::collections::BTreeSet::new();
    let mut landed = false;
    let mut folded = 0;
    let mut departures = 0;
    for _ in 0..60 * 300 {
        engine.stand_up_at_stop(false);
        engine.update(1. / 60.);
        if let Some(gone) = engine.walked(engine.pos.x) {
            assert!(!engine.is_footing());
            let row = engine.walks().unwrap();
            let shoes = flight.shoes.as_ref().unwrap();
            let (pose, phase) = shoes.row(row, gone);
            assert!((0.0..=1.).contains(&phase));
            if (0.2..=0.8).contains(&gone) {
                directions.insert(engine.last_delta().x.is_sign_positive());
                assert_eq!(pose, row);
                let height = flight.lift(gone, scale) + flight.hover_px * scale;
                assert!(height >= 240. + 60.);
            }
            landed = gone > 0.9;
            folded = 0;
        } else if landed && engine.form().is_none() {
            if engine.last_delta().x.abs() > 0.01 {
                assert!(folded >= 30, "only {folded} ticks before departure");
                landed = false;
                departures += 1;
            } else {
                folded += 1;
            }
        }
        if directions.len() == 2 && departures >= 2 { break; }
    }
    assert_eq!(directions.len(), 2);
    assert!(departures >= 2);
}

/// An attack covers both bodies in the side view. The car wall protects
/// the body on the station platform.
#[test]
fn a_swing_in_a_coach_reaches_only_the_other_passenger() {
    use ambition_platformer2d::{actor::{BodyHealth, Health}, combat, platformer::lifecycle::InRoomInstance};
    use ambition_platformer2d::entity_catalog::placements::CharacterBrain;
    use bevy::prelude::Entity;
    let mut sim = fixed_60hz_room_sim(STAGE);
    sim.step_n(base(), 30);
    board_at_the_siding(&mut sim);
    let x = sim.observation().player_pos.0;
    for (id, dx, floor) in [("aboard", -48.0, 608.0), ("outside", 48.0, PLATFORM)] {
        sim.spawn_enemy_character_at(id, id, (x + dx, floor - 16.0), (12.0, 16.0), CharacterBrain::Passive, "npc_puppy_slug");
    }
    sim.step_n(base(), 8);
    let world = sim.world_mut();
    let source = crate::common::walk::the_player(world);
    let room = *world.get::<InRoomInstance>(source).unwrap();
    let [aboard, outside] = ["aboard", "outside"].map(|id| {
        let body = world.query::<(Entity, &combat::components::FeatureId)>().iter(world)
            .find(|(_, feature)| feature.0 == id).expect("the target body").0;
        world.entity_mut(body).insert((room, combat::components::ActiveCombatant, BodyHealth::new(Health::new(100))));
        body
    });
    world.spawn((
        combat::strike::Hitbox { status: None, properties: Default::default(),
            owner: source, source: combat::strike::HitSide::Player,
            anchor: combat::strike::HitboxAnchor::FollowOwner { local_offset: ae::Vec2::ZERO },
            half_extent: ae::Vec2::new(96.0, 96.0), shape: None, facing: 1.0,
            damage: 1, knockback: combat::strike::HitboxKnockback::FeelScale(0.0),
            launch_dir: None, frame_down: ae::DEFAULT_GRAVITY_DIR,
            reaction: None, strike_sfx: None, guard: Default::default(),
        },
        combat::strike::HitboxHits::default(),
        combat::strike::HitboxLifetime { remaining_s: 0.1 },
        room,
    ));
    sim.step_n(base(), 2);
    let damage = |body| sim.world().get::<BodyHealth>(body).unwrap().damage_taken();
    assert!(damage(aboard) > 0);
    assert_eq!(damage(outside), 0);
}

/// Ten minutes of each train of the belt, with nobody at the controls. While a
/// train goes, all its cars go together, and the one engine that works, which
/// has the smoke and the headlight, is at its front and faces the way it goes.
#[test]
fn the_engine_that_works_is_at_the_front_all_the_way_round() {
    use std::collections::BTreeMap;
    const DT: f32 = 1.0 / 60.0;
    for stage in [STAGE, "frontier_high_belt"] {
        let mut sim = fixed_60hz_room_sim(stage);
        let world = sim.world_mut();
        let mut rooms = world.query::<&MovingPlatformSet>();
        let set = rooms.iter(world).next().expect("the stage has its platforms").0.clone();
        let mut trains: BTreeMap<String, Vec<_>> = BTreeMap::new();
        for platform in set {
            let Some((line, _)) = platform.id.split_once("_coach_").or_else(|| platform.id.split_once("_west_loco")).or_else(|| platform.id.split_once("_loco"))
                .or_else(|| platform.id.split_once("_flat")).or_else(|| platform.id.split_once("_box")) else { continue };
            trains.entry(line.to_owned()).or_default().push(platform);
        }
        assert!(!trains.is_empty(), "{stage} has trains");
        let mut wrong = Vec::new();
        for (line, cars) in &mut trains {
            let mut went = [0usize; 2];
            for tick in 0..36_000u32 {
                for car in cars.iter_mut() {
                    car.stand_up_at_stop(false);
                    car.update(DT);
                }
                // One that walks to the other end goes by itself while the cars stand.
                let Some(way) = cars.iter().find(|car| !car.id.contains("loco")).map(|car| car.last_delta().x).filter(|way| way.abs() > 0.5) else { continue };
                went[usize::from(way > 0.0)] += 1;
                let engines: Vec<_> = cars.iter().filter(|car| car.id == format!("{line}_loco") || car.id == format!("{line}_west_loco")).collect();
                let (low, high) = cars.iter().filter(|car| !car.id.contains("loco")).fold((f32::MAX, f32::MIN), |(low, high), car| (low.min(car.pos.x), high.max(car.pos.x)));
                let working: Vec<_> = engines.iter().filter(|engine| {
                    let east = engine.id.contains("west_loco") == engine.turned_to().is_some_and(|way| way < 0.0);
                    engine.working_way(4.5).is_some_and(|to| (to.x > 0.0) == east)
                }).collect();
                let ok = working.len() == 1 && if way > 0.0 { working[0].pos.x > high } else { working[0].pos.x < low };
                let together = cars.iter().all(|car| (car.last_delta().x - way).abs() < 0.01);
                if !(ok && together) && wrong.len() < 12 {
                    wrong.push(format!("{line} at {:.1} s goes {way:.1}: {:?} work, cars {low:.0} to {high:.0}, together {together}", tick as f32 * DT,
                        working.iter().map(|engine| (engine.id.as_str(), engine.pos.x)).collect::<Vec<_>>()));
                }
            }
            println!("{stage} {line}: {went:?} ticks west and east, {} cars", cars.len());
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
