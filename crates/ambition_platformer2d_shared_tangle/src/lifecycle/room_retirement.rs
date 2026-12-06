//! The retirement step of a room replacement: each domain moves what must
//! outlive a resident before the resident goes.
//!
//! The publication replaces rooms at its accepted cut. A domain can hold live
//! state on a resident that the session still owes after the room is gone (a
//! running return timer is a deadline the dormant room must keep). The
//! publication runs [`RoomRetirement`] with [`RetiringResidents`] installed,
//! and a domain's system there moves that state to where it survives. The
//! publication names no domain.

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::{Entity, Resource};

/// The schedule the publication runs once at its accepted cut, before the
/// residents of the rooms it replaces are retired. A refused publication
/// never runs it, and nothing else may: its systems write session state as
/// part of that commit (`check_commit_only_schedules_have_one_runner.py`).
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RoomRetirement;

/// The residents about to be retired. Present only while [`RoomRetirement`]
/// runs; each is still in the world, with its room.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct RetiringResidents(pub Vec<Entity>);

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::{App, Res, ResMut};

    #[derive(Resource, Default)]
    struct Seen(Vec<Entity>);

    #[test]
    fn a_domain_reads_the_residents_the_step_was_given() {
        let mut app = App::new();
        app.init_resource::<Seen>();
        app.add_systems(RoomRetirement, |retiring: Res<RetiringResidents>, mut seen: ResMut<Seen>| {
            seen.0.extend(retiring.0.iter().copied());
        });
        let resident = app.world_mut().spawn_empty().id();
        app.insert_resource(RetiringResidents(vec![resident]));
        app.world_mut().run_schedule(RoomRetirement);
        assert_eq!(app.world().resource::<Seen>().0, vec![resident]);
    }
}
