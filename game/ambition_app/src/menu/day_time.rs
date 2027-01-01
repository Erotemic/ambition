//! The game's day clock, as the menus show it and as a developer moves it.

use ambition_platformer2d::menu::map::browser::MapTime;
use ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction;
use ambition_platformer2d::platformer::host_intents::HostIntentWriter;
use ambition_platformer2d::time::{ClockAdvanceRequest, DayClock, DayCycle, DayPhase};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// The day clock, to read.
#[derive(SystemParam)]
pub(crate) struct DayTime<'w> {
    clock: Option<Res<'w, DayClock>>,
    cycle: Option<Res<'w, DayCycle>>,
}

impl DayTime<'_> {
    /// The game's day, time and phase. None in a game with no days, and before
    /// its first day begins.
    pub(crate) fn now(&self) -> Option<(MapTime, DayPhase)> {
        let (clock, cycle) = (self.clock.as_ref()?, self.cycle.as_ref()?);
        (clock.day > 0).then(|| (MapTime::at(clock.day, clock.hour(cycle)), clock.phase(cycle)))
    }

    /// The hour and minute of a time that is a count of the clock's seconds
    /// since day 0.
    pub(crate) fn hour_at(&self, seconds: f64) -> Option<(u32, u32)> {
        let day = f64::from(self.cycle.as_ref()?.day_length_s);
        let minutes = (day > 0.0).then(|| seconds.rem_euclid(day) / day * 24.0 * 60.0)? as u32;
        Some((minutes / 60, minutes % 60))
    }
}

/// The developer's hand on the day clock: a host intent, which the simulation
/// applies on its stamped tick.
///
/// The intent stays on this machine. With another machine in the session the
/// clock is not this one's to move, so the ask is refused.
#[derive(SystemParam)]
pub(crate) struct ClockAdvance<'w, 's> {
    // Optional: a menu fixture has no simulation to ask.
    requests: Option<HostIntentWriter<'w, 's, ClockAdvanceRequest>>,
    rollback: Option<Res<'w, ambition_platformer2d::rollback::RollbackSessionOwnership>>,
    network: Option<Res<'w, ambition_platformer2d::platformer::lifecycle::NetworkMenuPause>>,
}

impl ClockAdvance<'_, '_> {
    pub(crate) fn ask(&mut self, request: ClockAdvanceRequest) {
        if self.network.is_some() || self.rollback.as_ref().is_some_and(|owner| owner.has_remote_peers()) {
            warn!(target: "ambition::day_time", "the day clock is shared with another machine; it is not advanced");
            return;
        }
        if let Some(requests) = self.requests.as_mut() {
            requests.write(request);
        }
    }
}

/// The developer keys that move the day clock.
pub(crate) fn advance_day_clock_by_key(mut actions: MessageReader<DeveloperAction>, mut clock: ClockAdvance) {
    for action in actions.read() {
        match action {
            DeveloperAction::AdvanceHour => clock.ask(ClockAdvanceRequest::Hours(1)),
            DeveloperAction::AdvanceDayPhase => clock.ask(ClockAdvanceRequest::NextPhase),
            _ => {}
        }
    }
}
