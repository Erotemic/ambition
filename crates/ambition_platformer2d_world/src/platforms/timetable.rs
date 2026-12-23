//! Trains that several rooms show: each room has its own copy of the cars, and
//! the copies agree on where the train is.

use std::collections::BTreeMap;

use ambition_platformer2d_core as ae;

use super::MovingPlatformState;

/// Where each timetabled car was when a room last showed it, by the car's
/// name, and the timetable's time then. A story stop, a closed section or a
/// change of the clock puts a live train off its timetable; the next room that
/// shows the train goes on from here, so a rider keeps it across the edge.
#[derive(bevy_ecs::prelude::Resource, Clone, Debug, Default, PartialEq)]
pub struct TrainsSeen(BTreeMap<String, (ae::PathPhase, f64)>);

impl TrainsSeen {
    /// One number for the session checksum.
    pub fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(format!("{:?}", self.0).as_bytes())
    }

    /// Put each car of `cars` that has not yet taken its place where a room
    /// last showed it and what it has gone since, or where the timetable has
    /// it after `seconds`.
    pub fn place(&mut self, cars: &mut [MovingPlatformState], seconds: f64) {
        for car in cars.iter_mut().filter(|car| car.timetable_due()) {
            match self.0.get(&car.name) {
                // A clock that was set back has no time in between.
                Some((phase, at)) => car.go_on_from(*phase, (seconds - at).max(0.0)),
                None => car.keep_timetable(seconds),
            }
            if let Some(phase) = car.path_phase() {
                self.0.insert(car.name.clone(), (phase, seconds));
            }
        }
    }

    /// Record where the live cars are at `seconds`.
    pub fn see<'a>(&mut self, cars: impl Iterator<Item = &'a MovingPlatformState>, seconds: f64) {
        if self.0.is_empty() {
            return;
        }
        // Two live rooms can show one car: the lesser place, whatever their order.
        let mut now: BTreeMap<&str, ae::PathPhase> = BTreeMap::new();
        for car in cars.filter(|car| self.0.contains_key(&car.name)) {
            let Some(phase) = car.path_phase() else { continue };
            now.entry(&car.name).and_modify(|held| if phase.0 < held.0 { *held = phase }).or_insert(phase);
        }
        for (name, phase) in now {
            self.0.insert(name.to_owned(), (phase, seconds));
        }
    }
}
