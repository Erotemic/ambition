use ambition_platformer2d::menu::map::browser::MapTime;
use ambition_platformer2d::time::{DayClock, DayCycle, DayPhase};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// The day clock, to read.
#[derive(SystemParam)]
pub struct DayTime<'w> {
    clock: Option<Res<'w, DayClock>>,
    cycle: Option<Res<'w, DayCycle>>,
}

impl DayTime<'_> {
    /// The game's day, time and phase. None in a game with no days, and before
    /// its first day begins.
    pub fn now(&self) -> Option<(MapTime, DayPhase)> {
        let (clock, cycle) = (self.clock.as_ref()?, self.cycle.as_ref()?);
        (clock.day > 0).then(|| (MapTime::at(clock.day, clock.hour(cycle)), clock.phase(cycle)))
    }

    /// The hour and minute of a time that is a count of the clock's seconds
    /// since day 0.
    pub fn hour_at(&self, seconds: f64) -> Option<(u32, u32)> {
        let day = f64::from(self.cycle.as_ref()?.day_length_s);
        let minutes = (day > 0.0).then(|| seconds.rem_euclid(day) / day * 24.0 * 60.0)? as u32;
        Some((minutes / 60, minutes % 60))
    }
}
