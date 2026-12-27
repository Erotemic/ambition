//! The render sub-app's schedules run on the single-threaded executor.
//!
//! Extraction runs while both worlds wait for it. Each asset extraction takes
//! the main world mutably, so most of its systems cannot run beside another
//! one. The systems of the `Render` schedule are many and small. In both, a
//! multi-threaded executor adds the dispatch to other threads and buys little.
//! The render thread still runs beside the main one.
//!
//! MEASURED (calculex, profiling build, tour comparison 20261227T195821Z,
//! against Bevy's executors): frame time -8.7% on the railway, -9.9% in a
//! four-fighter Smash match, -12.5% in Mary-O.

use bevy::ecs::schedule::{Schedule, SingleThreadedExecutor};
use bevy::prelude::{App, Plugin};
use bevy::render::{ExtractSchedule, Render, RenderApp};

/// Apple systems create a window surface on the main thread only. Bevy marks
/// that system of the `Render` schedule as not `Send`, and only the
/// multi-threaded executor sends such a system from the render thread to the
/// main one.
const RENDER_NEEDS_MAIN_THREAD: bool = cfg!(any(target_os = "macos", target_os = "ios"));

pub struct RenderExecutorsPlugin;

impl Plugin for RenderExecutorsPlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render.edit_schedule(ExtractSchedule, |schedule| {
            serialize_extraction(schedule);
        });
        if !RENDER_NEEDS_MAIN_THREAD {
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
