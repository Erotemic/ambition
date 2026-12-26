//! Scout's ship from the Western's road to the little moon, and back
//! (`docs/planning/game/unbroken-space-flight.md`, step 0): the ship is never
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
