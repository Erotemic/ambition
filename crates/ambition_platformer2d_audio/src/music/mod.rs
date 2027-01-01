//! Game facts select one owned music goal.
mod intent;
#[cfg(test)]
mod tests;
pub use intent::{compute_music_intent, release_narrative_music_with_its_source};

/// Select the phase for a room track. Before activation the new session has
/// no clock. The first simulation step starts at the hour in the day cycle.
pub fn room_phase(
    cycle: Option<&ambition_time::DayCycle>,
    clock: Option<&ambition_time::DayClock>,
) -> Option<&'static str> {
    let cycle = cycle.filter(|cycle| cycle.day_length_s > 0.)?;
    let phase = match clock.filter(|day| day.day > 0) {
        Some(day) => day.phase(cycle),
        None => cycle.phase_at(cycle.start_hour),
    };
    Some(phase.key())
}
