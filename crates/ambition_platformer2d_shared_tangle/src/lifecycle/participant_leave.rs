//! The prepare step of a participant's leave: each domain stages what it does
//! before the leaving bodies go, or refuses the leave.
//!
//! The session decides which bodies retire, installs [`LeavingBodies`] and runs
//! [`ParticipantLeavePrepare`]. A domain's system there reads the bodies and
//! either stages its effect (an object a body holds is put down where the body
//! stands) or refuses (the object has nowhere to go). A refused leave changes
//! nothing: the staged effects are dropped. An accepted one applies them in
//! the order they were staged, then the session ends the membership and
//! retires the bodies. The session names no domain.

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::{Entity, Resource, World};

/// The schedule the session runs for one leaving participant, with
/// [`LeavingBodies`] installed. A system here stages or refuses and changes
/// nothing else.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParticipantLeavePrepare;

/// One staged effect of an accepted leave.
pub type StagedLeaveEffect = Box<dyn FnOnce(&mut World) + Send + Sync>;

/// The bodies of a leaving participant, with what the domains staged for them
/// and the first refusal. Present only while [`ParticipantLeavePrepare`] runs.
#[derive(Resource)]
pub struct LeavingBodies {
    bodies: Vec<Entity>,
    refusal: Option<String>,
    staged: Vec<StagedLeaveEffect>,
}

impl LeavingBodies {
    /// The bodies about to retire, each still in the world.
    pub fn bodies(&self) -> &[Entity] {
        &self.bodies
    }

    /// Refuse the leave. The first refusal is the one the session reports.
    pub fn refuse(&mut self, why: impl Into<String>) {
        if self.refusal.is_none() {
            self.refusal = Some(why.into());
        }
    }

    /// Stage an effect the accepted leave applies before the bodies go.
    pub fn stage(&mut self, effect: impl FnOnce(&mut World) + Send + Sync + 'static) {
        self.staged.push(Box::new(effect));
    }
}

/// Run the prepare step for `bodies`: the staged effects in the order they
/// were staged, or the first refusal. A composition with no contributor
/// stages nothing.
pub fn prepare_participant_leave(world: &mut World, bodies: Vec<Entity>) -> Result<Vec<StagedLeaveEffect>, String> {
    world.insert_resource(LeavingBodies { bodies, refusal: None, staged: Vec::new() });
    let _ = world.try_run_schedule(ParticipantLeavePrepare);
    let leaving = world.remove_resource::<LeavingBodies>().expect("installed above, and only this function removes it");
    match leaving.refusal {
        Some(why) => Err(why),
        None => Ok(leaving.staged),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::{App, ResMut};

    #[derive(Resource, Default)]
    struct Applied(u32);

    /// A refusal drops what another domain staged; an accepted leave applies it.
    #[test]
    fn a_refused_leave_applies_nothing_and_an_accepted_one_applies_what_was_staged() {
        for refuse in [true, false] {
            let mut app = App::new();
            app.init_resource::<Applied>();
            app.add_systems(ParticipantLeavePrepare, move |mut leaving: ResMut<LeavingBodies>| {
                leaving.stage(|world| world.resource_mut::<Applied>().0 += 1);
                if refuse {
                    leaving.refuse("nowhere to put it");
                }
            });
            let body = app.world_mut().spawn_empty().id();
            match prepare_participant_leave(app.world_mut(), vec![body]) {
                Ok(staged) => staged.into_iter().for_each(|effect| effect(app.world_mut())),
                Err(why) => assert_eq!(why, "nowhere to put it"),
            }
            assert_eq!(app.world().resource::<Applied>().0, u32::from(!refuse));
            assert!(!app.world().contains_resource::<LeavingBodies>());
        }
    }
}
