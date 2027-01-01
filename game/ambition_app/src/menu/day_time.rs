//! The game's day clock, as the menus show it and as a developer moves it.

pub(crate) use ambition_dev_ui::day_time::DayTime;
use ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction;
use ambition_platformer2d::platformer::host_intents::HostIntentWriter;
use ambition_platformer2d::time::ClockAdvanceRequest;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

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
