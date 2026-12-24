//! Flight between the planets (`docs/planning/engine/continuous-space-travel-spike.md`,
//! S5). There is no button: a body that flies toward a planet, far from any
//! pull, goes faster and faster until it comes near to that planet's pull,
//! and is at its own speed when the pull begins. To turn away ends it. The
//! destination is the arrow that the player flies at.
//!
//! Between the planets nothing pulls, so a body whose flight is off drifts.
//!
//! Both are timed effects on the body, so they rewind and end with its others.

use ambition_platformer2d::world::rooms::LiveRoomDefinition;
use ambition_platformer2d_core::effects::{BodyEffects, EffectSource, NumericAttribute, NumericOp};
use ambition_platformer2d_core::{self as ae, BodyFlightState, BodyKinematics};
use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
use bevy::prelude::*;

use super::{Planet, PLANETS, SPACE};

/// The effect source of warp: its term is how many times faster the body flies.
pub const WARP: EffectSource = EffectSource::named("ambition.warp");
/// The effect source of the free fall between the planets.
const ADRIFT: EffectSource = EffectSource::named("ambition.adrift");

/// The most that warp multiplies the speed of flight.
pub const FASTEST: f32 = 10.0;
/// How long it takes to get there from rest.
const SECONDS_TO_FASTEST: f32 = 2.5;
/// How far from the pull each more of the body's own speed is allowed: it
/// slows as it comes in.
const SLOWING: f32 = 900.0;
/// A body this slow is not going anywhere.
const UNDER_WAY: f32 = 500.0;
/// How near its way must be to the way to the planet (cosine).
const TOWARD: f32 = 0.9;
/// How long an effect stays when nothing renews it.
const HOLD: f32 = 0.1;

/// How far `at` is from the pull of the nearest planet: 0 in it.
fn from_pull(at: ae::Vec2) -> f32 {
    PLANETS.iter().map(|planet| out_of(planet, at)).fold(f32::INFINITY, f32::min)
}

fn out_of(planet: &Planet, at: ae::Vec2) -> f32 {
    (planet.at().distance(at) - planet.pull()).max(0.0)
}

/// The planet that a body at `at` with velocity `vel` flies toward.
pub fn bound_for(at: ae::Vec2, vel: ae::Vec2) -> Option<&'static Planet> {
    let way = vel.try_normalize()?;
    let along = |planet: &Planet| (planet.at() - at).normalize_or_zero().dot(way);
    PLANETS.iter().max_by(|a, b| along(a).total_cmp(&along(b))).filter(|planet| along(planet) >= TOWARD)
}

/// How many times faster the body flies now, from how much faster it did.
fn warp(at: ae::Vec2, vel: ae::Vec2, before: f32, dt: f32) -> f32 {
    if from_pull(at) <= 0.0 || vel.length() < UNDER_WAY {
        return 1.0;
    }
    let Some(planet) = bound_for(at, vel) else { return 1.0 };
    let faster = before + (FASTEST - 1.0) * dt / SECONDS_TO_FASTEST;
    faster.min(FASTEST).min(1.0 + out_of(planet, at) / SLOWING)
}

/// How many times faster `effects` make the body fly.
pub fn warp_of(effects: &BodyEffects) -> f32 {
    effects
        .iter()
        .filter(|application| application.source == WARP)
        .flat_map(|application| &application.terms)
        .find_map(|(_, op)| if let NumericOp::Mul(times) = op { Some(*times) } else { None })
        .unwrap_or(1.0)
}

/// Warp and free fall for each body in space.
fn fly_between_planets(
    time: Res<ambition_time::WorldTime>,
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition)>,
    mut bodies: Query<(&InRoomInstance, &BodyKinematics, &BodyFlightState, &mut BodyEffects)>,
) {
    let dt = time.sim_dt();
    if dt <= 0.0 {
        return;
    }
    for (room, _) in rooms.iter().filter(|(_, definition)| definition.id() == SPACE) {
        for (stamp, body, flight, mut effects) in &mut bodies {
            if stamp.0 != *room {
                continue;
            }
            if from_pull(body.pos) > 0.0 {
                effects.grant(ADRIFT, &[(NumericAttribute::Gravity, NumericOp::Mul(0.0))], HOLD);
            }
            let before = warp_of(&effects);
            let times = if flight.fly_enabled { warp(body.pos, body.vel, before, dt) } else { 1.0 };
            if times > 1.0 {
                effects.grant(WARP, &[(NumericAttribute::Flight, NumericOp::Mul(times))], HOLD);
            } else if before > 1.0 {
                effects.end(WARP);
            }
        }
    }
}

pub(crate) fn install(app: &mut App) {
    use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
    let sim = app.sim_schedule();
    app.add_systems(sim, fly_between_planets.in_set(ambition_platformer2d_shared_tangle::schedule::GameplayGated));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From the edge of one planet's pull to the edge of the other's: warp is
    /// much shorter than flight, and the body is at its own speed at the end.
    #[test]
    fn a_leg_is_short_and_ends_at_flight_speed() {
        const OWN: f32 = 760.0;
        const DT: f32 = 1.0 / 60.0;
        let (from, to) = (&PLANETS[0], &PLANETS[1]);
        let way = (to.at() - from.at()).normalize();
        let mut at = from.at() + way * (from.pull() + 1.0);
        let leg = out_of(to, at);
        let (mut times, mut seconds, mut most) = (1.0f32, 0.0, 1.0f32);
        while out_of(to, at) > 0.0 {
            times = warp(at, way * OWN * times, times, DT);
            most = most.max(times);
            at += way * OWN * times * DT;
            seconds += DT;
            assert!(seconds < 60.0, "it does not get there");
        }
        assert_eq!(most, FASTEST);
        assert!(times < 1.1, "it comes in at {times} times its speed");
        assert!(seconds < leg / OWN * 0.35, "{seconds} s, and {} s without warp", leg / OWN);
    }

    #[test]
    fn a_body_that_turns_away_or_is_near_a_planet_does_not_warp() {
        let (from, to) = (&PLANETS[0], &PLANETS[1]);
        let way = (to.at() - from.at()).normalize();
        let between = from.at() + way * (from.pull() + 9000.0);
        assert!(warp(between, way * 760.0, 4.0, 0.1) > 4.0);
        assert_eq!(warp(between, -way.perp() * 760.0, 4.0, 0.1), 1.0);
        assert_eq!(warp(between, way * 100.0, 4.0, 0.1), 1.0);
        assert_eq!(warp(from.at() + way * 3000.0, way * 760.0, 4.0, 0.1), 1.0);
    }
}
