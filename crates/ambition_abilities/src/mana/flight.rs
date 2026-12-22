//! Flight fuel (story mechanics SM21): a driven body pays Mana while it
//! glides or flies, and an empty pool withholds both.
//!
//! The pool is the body's Mana, so a station's rest refills it and god
//! mode's Full Mana keeps it full. A composition that inserts no
//! [`FlightFuel`] makes flight free. The rates are each game's own: a game
//! states them, as Ambition does in `ambition_rules.ron` (`flight_fuel`).
//!
//! The limit is an authored access limit in the body's
//! `AbilityContributions`, so the developer's All Abilities row lifts it.
//! It is derived each tick from the pool alone: below [`FlightFuel::reserve`]
//! the body cannot glide or fly. With the pool's own refill, an empty body
//! sputters: it takes off again for a moment each time the pool passes the
//! reserve.

use bevy::prelude::*;

use ambition_platformer2d_core::{
    AbilityContribution, AbilityContributions, AbilitySet, BodyMotionFacts,
};

/// This source's key in a body's `AbilityContributions`.
pub const FLIGHT_FUEL: &str = "mana.flight_fuel";

/// What flight costs, in Mana.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct FlightFuel {
    /// Mana a second while the body glides.
    pub glide_per_sec: f32,
    /// Mana a second while toggled free flight is on.
    pub fly_per_sec: f32,
    /// Below this much Mana the body cannot glide or fly.
    pub reserve: f32,
}

impl FlightFuel {
    /// The Mana a second that a body pays now.
    pub fn rate(&self, gliding: bool, flying: bool) -> f32 {
        let mut rate = 0.0;
        if gliding {
            rate += self.glide_per_sec;
        }
        if flying {
            rate += self.fly_per_sec;
        }
        rate
    }
}

/// The verbs an empty pool withholds.
pub fn grounded_ceiling() -> AbilitySet {
    let mut ceiling = AbilitySet::ALL;
    ceiling.glide = false;
    ceiling.fly = false;
    ceiling.fly_toggle = false;
    ceiling
}

/// Each tick, before integration: a driven body pays for the flight it
/// flew last tick, and holds the flight limit while its pool is below the
/// reserve. A body that no participant drives, or that holds no Mana, is
/// not touched.
pub fn burn_flight_fuel(
    time: Res<ambition_time::WorldTime>,
    fuel: Option<Res<FlightFuel>>,
    driven: ambition_platformer2d_interaction::DrivenBodies,
    mut bodies: Query<(
        &mut ambition_platformer2d_core::resources::ActorResources,
        &BodyMotionFacts,
        &ambition_platformer2d_core::body_clusters::BodyFlightState,
        &mut AbilityContributions,
    )>,
    freeze: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
) {
    let Some(fuel) = fuel else { return };
    let dt = time.sim_dt();
    for body in driven.entities() {
        let Ok((mut bank, facts, flight, mut contributions)) = bodies.get_mut(body) else {
            continue;
        };
        let Some(mana) = bank.level_of_mut(&super::MANA) else {
            continue;
        };
        let cost = fuel.rate(facts.gliding, flight.fly_enabled) * dt * freeze.scale_of(body);
        if cost > 0.0 {
            mana.current = (mana.current - cost).max(0.0);
        }
        let empty = mana.current < fuel.reserve;
        let term = AbilityContribution::AccessCeiling(grounded_ceiling());
        if empty {
            if contributions.get(FLIGHT_FUEL) != Some(term) {
                contributions.set(FLIGHT_FUEL, term);
            }
        } else if contributions.get(FLIGHT_FUEL).is_some() {
            contributions.clear(FLIGHT_FUEL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flight_costs_by_what_the_body_does() {
        let fuel = FlightFuel { glide_per_sec: 20.0, fly_per_sec: 30.0, reserve: 5.0 };
        assert_eq!(fuel.rate(false, false), 0.0);
        assert_eq!(fuel.rate(true, false), 20.0);
        assert_eq!(fuel.rate(true, true), 50.0);
        let ceiling = grounded_ceiling();
        assert!(!ceiling.glide && !ceiling.fly && ceiling.jump);
    }
}
