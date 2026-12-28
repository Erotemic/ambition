//! Trains that several rooms show: each room has its own copy of the cars, and
//! the copies agree on where the train is.

use std::collections::BTreeMap;

use ambition_platformer2d_core as ae;

use super::MovingPlatformState;

/// Where each timetabled car was when a room last showed it, by the car's
/// name, and the timetable's time then. A story stop, a closed section or a
/// change of the clock puts a live train off its timetable; the next room that
/// shows the train goes on from here, so a rider keeps it across the edge. The
/// train is on time again from its line's first station, which it leaves with
/// the timetable.
#[derive(bevy_ecs::prelude::Resource, Clone, Debug, Default, PartialEq)]
pub struct TrainsSeen(BTreeMap<String, (ae::PathPhase, f64)>);

/// A closed line's train that no room has shown for this time is back at its
/// line's first station.
const BACK_AT_THE_START_SECONDS: f64 = 60.0;

impl TrainsSeen {
    /// One number for the session checksum.
    pub fn probe(&self) -> u64 {
        ae::snapshot::checksum_bytes(format!("{:?}", self.0).as_bytes())
    }

    /// Put each car of `cars` that has not yet taken its place where a room
    /// last showed it and what it has gone since, or where the timetable has
    /// it after `seconds`. `limit` is the fraction of its speed that a car's
    /// line allows; at 0 the line is closed, and its train stands.
    pub fn place(&mut self, cars: &mut [MovingPlatformState], seconds: f64, limit: impl Fn(&str) -> f32) {
        for car in cars.iter_mut().filter(|car| car.timetable_due()) {
            let limit = f64::from(limit(&car.id));
            // A clock that was set back has no time in between.
            let seen = self.0.get(&car.name).map(|(phase, at)| (*phase, (seconds - at).max(0.0)));
            match seen {
                Some((phase, unseen)) if limit > 0.0 => {
                    // One that stood at the start, or has come to it since,
                    // has left with the timetable.
                    if car.stands_at_the_start_in(phase) || car.seconds_to_the_start(phase) <= unseen * limit {
                        car.keep_timetable(seconds);
                    } else {
                        car.go_on_from(phase, unseen * limit);
                    }
                }
                Some((phase, unseen)) if unseen < BACK_AT_THE_START_SECONDS => car.go_on_from(phase, 0.0),
                None if limit > 0.0 => car.keep_timetable(seconds),
                _ => car.stand_at_the_start(),
            }
            if let Some(phase) = car.path_phase() {
                self.0.insert(car.name.clone(), (phase, seconds));
            }
        }
    }

    /// Whether `car` is a train of the timetable. Most platforms of a railway
    /// are still floors: they are told apart by their speed, before the name.
    fn has(&self, car: &MovingPlatformState) -> bool {
        car.can_travel() && self.0.contains_key(&car.name)
    }

    /// Bring each live car that is off its timetable back to it, at its line's
    /// first station.
    pub fn rejoin(&self, cars: &mut [MovingPlatformState], seconds: f64) {
        for car in cars.iter_mut() {
            // The place on its own path, before the name.
            if car.path_phase().is_some_and(|phase| car.stands_at_the_start_in(phase)) && self.has(car) {
                car.rejoin_timetable(seconds);
            }
        }
    }

    /// Every car of `rooms` is due to take its place from the timetable again,
    /// late or not: time has passed in a cut. A platform with no timetable
    /// stays where it is.
    pub fn take_new_places<'a>(&mut self, rooms: impl Iterator<Item = &'a mut MovingPlatformState>) {
        for car in rooms.filter(|car| self.0.contains_key(&car.name)) {
            car.timetable_due = true;
        }
        self.0.clear();
    }

    /// Record where the live cars are at `seconds`.
    pub fn see<'a>(&mut self, cars: impl Iterator<Item = &'a MovingPlatformState>, seconds: f64) {
        if self.0.is_empty() {
            return;
        }
        // Two live rooms can show one car: the lesser place, whatever their order.
        let mut now: BTreeMap<&str, ae::PathPhase> = BTreeMap::new();
        for car in cars.filter(|car| self.has(car)) {
            let Some(phase) = car.path_phase() else { continue };
            now.entry(&car.name).and_modify(|held| if phase.0 < held.0 { *held = phase }).or_insert(phase);
        }
        for (name, phase) in now {
            if let Some(place) = self.0.get_mut(name) {
                *place = (phase, seconds);
            }
        }
    }
}
