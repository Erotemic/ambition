//! Which executor runs the render sub-app's schedules.
//!
//! Extraction runs while both worlds wait for it. Each asset extraction takes
//! the main world mutably, so most of its systems cannot run beside another
//! one, and they are small. A multi-threaded executor only adds the dispatch to
//! other threads. The single-threaded one runs them in an order that the
//! declared constraints allow.

use bevy::ecs::schedule::{Schedule, SingleThreadedExecutor};
use bevy::prelude::{App, Plugin};
use bevy::render::{ExtractSchedule, Render, RenderApp};

/// Selects the executors for a comparison in one build: `bevy` keeps Bevy's own,
/// `extract` (the default) serializes extraction, `all` also the `Render` schedule.
pub const RENDER_EXECUTORS_ENV: &str = "AMBITION_RENDER_EXECUTORS";

pub struct RenderExecutorsPlugin;

impl Plugin for RenderExecutorsPlugin {
    fn build(&self, app: &mut App) {
        let choice = std::env::var(RENDER_EXECUTORS_ENV).unwrap_or_default();
        if choice == "bevy" {
            return;
        }
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render.edit_schedule(ExtractSchedule, |schedule| {
            serialize_extraction(schedule);
        });
        if choice == "all" {
            render.edit_schedule(Render, |schedule| {
                schedule.set_executor(SingleThreadedExecutor::new());
            });
        }
    }
}

/// The commands of extraction are applied in the `Render` schedule, when the
/// main world runs again. A new executor applies them at the end of its own
/// run, so state the rule again.
fn serialize_extraction(schedule: &mut Schedule) {
    schedule
        .set_executor(SingleThreadedExecutor::new())
        .set_apply_final_deferred(false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::{Commands, Resource, World};

    #[derive(Resource)]
    struct Extracted;

    #[test]
    fn serial_extraction_leaves_its_commands_for_the_render_schedule() {
        let mut world = World::new();
        let mut schedule = Schedule::new(ExtractSchedule);
        schedule.add_systems(|mut commands: Commands| commands.insert_resource(Extracted));
        serialize_extraction(&mut schedule);
        schedule.run(&mut world);
        assert!(!world.contains_resource::<Extracted>(), "extraction applied its own commands");
        schedule.apply_deferred(&mut world);
        assert!(world.contains_resource::<Extracted>(), "control: the command was there");
    }
}
