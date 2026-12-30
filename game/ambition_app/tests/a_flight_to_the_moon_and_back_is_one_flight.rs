//! Scout's ship from the Western's road to the little moon, and back
//! (`docs/planning/engine/continuous-space-travel-spike.md`): the ship is never
//! stopped at the edge of a room, keeps its speed in the picture and its
//! course. (`the_western_sky_leads_to_space_and_back` flies under a session
//! that rewinds; this whole flight does too, in four minutes.)

#![cfg(feature = "rl_sim")]

use ambition_app::rl_sim::{AmbitionSim as _, Platformer2dSimHarness, TimestepMode};
use ambition_content::imagination_ship::SHIP;
use ambition_content::sky::{round_factor, Planet, GROUND_Y, PLANETS, SPACE};
use ambition_platformer2d::characters::actor::CharacterForm;
use ambition_platformer2d::engine_core as ae;
use ambition_platformer2d::platformer::frame_env::ResolvedMotionFrame;
use ambition_platformer2d::platformer::markers::PrimaryPlayerOnly;
use ambition_sim_harness::AgentAction;
use bevy::prelude::Entity;

use crate::common::base;
use crate::the_ship_of_the_imagination::{board_the_ship, warping};

/// The ship on one tick.
#[derive(Clone, Debug)]
struct Tick {
    room: String,
    pos: ae::Vec2,
    vel: ae::Vec2,
    /// How many times faster warp makes it fly.
    warp: f32,
}

impl Tick {
    /// Its velocity as the picture has it, in the axes of a room under a sky
    /// (`turned: false`) or in those of space.
    fn seen(&self, turned: bool) -> ae::Vec2 {
        let Some(planet) = Planet::with_sky(&self.room) else { return self.vel };
        let seen = ae::Vec2::new(self.vel.x * round_factor(planet, GROUND_Y - self.pos.y), self.vel.y);
        let lean = if turned { (self.pos.x - planet.home_x()) / planet.radius() } else { 0.0 };
        seen.rotate(ae::Vec2::from_angle(lean))
    }
}

fn ship(sim: &mut Platformer2dSimHarness, room: &str) -> Tick {
    let world = sim.world_mut();
    let mut ships = world.query::<(&CharacterForm, &ae::BodyKinematics, &ae::BodyEffects)>();
    let (_, body, effects) = ships.iter(world).find(|(form, ..)| form.id() == SHIP).expect("a ship");
    Tick { room: room.to_owned(), pos: body.pos, vel: body.vel, warp: ambition_content::sky::warp::warp_of(effects) }
}

/// The way down of the pilot, which the stick is in the frame of.
fn down(sim: &mut Platformer2dSimHarness) -> ae::Vec2 {
    let world = sim.world_mut();
    let body = world.query_filtered::<Entity, PrimaryPlayerOnly>().iter(world).next().expect("a primary body");
    world.get::<ResolvedMotionFrame>(body).expect("the body has a frame").down()
}

/// The stick, in the way that `room` asks of a ship at `pos` that goes from
/// `from` to `to`.
fn steer(from: &Planet, to: &Planet, room: &str, pos: ae::Vec2, down: ae::Vec2) -> ae::Vec2 {
    let way = to.at() - from.at();
    let side = from.home_x() + way.x.atan2(-way.y) * from.radius();
    if room == SPACE {
        let way = (to.at() - pos).normalize();
        ae::Vec2::new(way.dot(ae::Vec2::new(down.y, -down.x)), way.dot(down))
    } else if room == to.sky {
        ae::Vec2::Y
    } else if room == from.sky && (pos.x - side).abs() > from.ring * 0.05 {
        ae::Vec2::new((side - pos.x).signum(), 0.0)
    } else {
        ae::Vec2::NEG_Y
    }
}

/// Every tick of the flight to the moon and back, from the first in the ship.
fn fly() -> Vec<Tick> {
    let options =
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room("frontier_belt");
    let mut sim = Platformer2dSimHarness::new_with_options(options).expect("the sandbox builds in the Western");
    for _ in 0..60 {
        sim.try_step(base()).expect("a tick");
    }
    board_the_ship(&mut sim);
    let (west, moon) = (&PLANETS[0], &PLANETS[2]);
    let mut flight = Vec::new();
    let mut act = base();
    for (from, to, lands) in [(west, moon, "alien_moon_"), (moon, west, "frontier_")] {
        let leg = flight.len();
        loop {
            let seen = sim.try_step(act).unwrap_or_else(|refusal| panic!("{refusal}"));
            let tick = ship(&mut sim, &seen.active_room);
            assert!(flight.len() - leg < 7200, "it does not get to {lands}: {tick:?}");
            flight.push(tick.clone());
            let away = flight[leg..].iter().any(|tick| tick.room == to.sky);
            if away && tick.room.starts_with(lands) {
                break;
            }
            let down = down(&mut sim);
            let stick = steer(from, to, &tick.room, tick.pos, down);
            act = AgentAction { move_x: stick.x, move_y: stick.y, ..base() };
            // One press of the ship's Warp button.
            act.dash = !warping(&mut sim) && flight.len() % 8 == 0;
        }
    }
    flight
}

fn rooms(flight: &[Tick]) -> Vec<&str> {
    let mut rooms: Vec<&str> = flight.iter().map(|tick| tick.room.as_str()).collect();
    rooms.dedup();
    rooms
}

#[test]
fn a_flight_to_the_moon_and_back_is_one_flight() {
    let flight = fly();
    let rooms = rooms(&flight);
    assert_eq!(rooms.len(), 9, "out, over, down, and the same way back: {rooms:?}");
    for (at, pair) in flight.windows(2).enumerate().filter(|(_, pair)| pair[0].room != pair[1].room) {
        let still = flight[..=at].windows(2).rev().take_while(|pair| pair[0].pos == pair[1].pos).count();
        let space = pair.iter().any(|tick| tick.room == SPACE);
        let (left, came) = (pair[0].seen(space), pair[1].seen(space));
        let edge = format!("{} to {}: {:?} then {:?}", pair[0].room, pair[1].room, pair[0], pair[1]);
        assert!(still <= 6, "the ship stands still for {still} ticks at {edge}");
        assert!((came.length() / left.length() - 1.0).abs() < 0.05, "its speed jumps at {edge}");
        assert!(left.angle_to(came).abs() < 0.09, "its course bends at {edge}");
        assert!(pair[1].warp > 1.5, "it falls out of warp at {edge}");
    }
}

/// The pilot selects a destination at the surface and holds the course control.
/// No knowledge of the chart or the rotation of the view is necessary.
#[test]
fn a_held_course_flies_to_the_moon_and_back() {
    guided_trip(false);
}

#[test]
fn a_manual_climb_keeps_the_destination_in_space() {
    guided_trip(true);
}

fn guided_trip(mut manual: bool) {
    let options =
        crate::common::sandbox_options().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room("frontier_belt");
    let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
    for _ in 0..60 {
        sim.try_step(base()).unwrap();
    }
    board_the_ship(&mut sim);
    let mut room = "frontier_belt".to_string();
    let mut route = vec![room.clone()];
    for (land, presses) in [("alien_moon_", 0), ("frontier_", 2)] {
        let mut held = false;
        for tick in 0..2400 {
            manual &= room != SPACE;
            let guide = !manual && tick >= 6 * presses + 6;
            let input = AgentAction {
                move_y: if manual { -1.0 } else { 0.0 },
                projectile: tick % 6 == 3 && tick < 6 * presses,
                attack: guide && !held,
                attack_held: guide,
                dash: !warping(&mut sim) && tick % 8 == 0,
                ..base()
            };
            held = guide;
            room = sim.try_step(input).unwrap().active_room;
            if route.last() != Some(&room) {
                route.push(room.clone());
            }
            if room.starts_with(land) {
                let entry = ship(&mut sim, &room).pos.y;
                for _ in 0..55 {
                    room = sim.try_step(AgentAction { attack_held: true, ..base() }).unwrap().active_room;
                }
                assert!(room.starts_with(land));
                assert!(ship(&mut sim, &room).pos.y > entry + 200.0, "the ship stopped in the cloud");
                break;
            }
            assert!(tick < 2399, "{route:?}: {:?}", ship(&mut sim, &room));
        }
    }
    assert_eq!(route.len(), 9, "{route:?}");
}

#[test]
fn the_air_slows_the_ship_and_the_same_climb_rewinds() {
    let climb = |distance| {
        // Keep the input delay and the session clock the same in both runs.
        let options = crate::common::sandbox_options()
            .with_timestep(TimestepMode::fixed_60hz())
            .with_required_start_room("frontier_belt")
            .with_sync_test_rollback_settings(distance, 10);
        let mut sim = Platformer2dSimHarness::new_with_options(options).unwrap();
        for _ in 0..60 {
            sim.try_step(base()).unwrap();
        }
        board_the_ship(&mut sim);
        let mut path = Vec::new();
        let mut speeds = [0.0f32; 3];
        for _ in 0..720 {
            let seen = sim.try_step(AgentAction { move_y: -1.0, ..base() }).unwrap();
            let tick = ship(&mut sim, &seen.active_room);
            // The room loader can wait at either boundary. Compare the
            // simulation steps inside the atmosphere from the first arrival.
            if tick.room == PLANETS[0].sky && path.last() != Some(&tick.pos) {
                path.push(tick.pos);
            }
            if tick.room == SPACE {
                assert!(speeds[0] > 400.0 && speeds[0] < 500.0, "{speeds:?}");
                assert!(speeds[1] > speeds[0] && speeds[1] < speeds[2], "{speeds:?}");
                assert!(speeds[2] > 780.0, "{speeds:?}");
                sim.rollback_health().unwrap();
                return path;
            }
            let band = if tick.room != PLANETS[0].sky { 0 } else if tick.pos.y > 1150.0 { 1 } else { 2 };
            speeds[band] = speeds[band].max(tick.seen(false).length());
        }
        panic!("no arrival in space at {speeds:?}");
    };
    let straight = climb(0);
    let replayed = climb(4);
    assert!(straight.len() > 100);
    for (step, (a, b)) in straight.iter().zip(&replayed).enumerate() {
        assert_eq!(a, b, "climb tick {step}");
    }
    assert_eq!(straight.len(), replayed.len());
}
