//! Process-global state that mirrors one live session, declared by its owner.
//!
//! A resource that holds one session's state is dangerous only if the next
//! session can read what the last one left in it. Its domain says so in its
//! declaration (`DomainDeclaration::session`), and each plugin that installs
//! the domain's state calls [`declare_session`], so a composition without
//! those plugins has neither the resource nor its reset, and the session
//! lifecycle names no capability's state. A resource whose presence itself
//! means "a session runs" is declared absent outside a session the same way.

use ambition_platformer2d_core::snapshot::{DomainDeclaration, SessionRegistrar};
use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use super::{
    ActiveSessionScope, SessionScopeActivated, SessionScopeId, SessionScopeRetired, SessionScopeSet,
};

/// Whether a batch of retirements ends the live session: one of them is the
/// current scope, or no scope is current now (a quit to the title). A
/// retirement that arrives while a different scope is live belongs to a dead
/// session, and must not clear the live one's state.
pub fn retirement_ends_the_live_session(
    retiring: &[SessionScopeId],
    live: Option<SessionScopeId>,
) -> bool {
    !retiring.is_empty() && !retiring.iter().all(|scope| live.is_some_and(|current| current != *scope))
}

/// Run condition of a retirement-edge reset: see
/// [`retirement_ends_the_live_session`].
pub fn the_live_session_retired(
    mut retired: MessageReader<SessionScopeRetired>,
    active: Option<Res<ActiveSessionScope>>,
) -> bool {
    let retiring: Vec<SessionScopeId> = retired.read().map(|event| event.0).collect();
    retirement_ends_the_live_session(&retiring, active.and_then(|active| active.current()))
}

/// The resources already declared with [`reset_with_each_session`].
#[derive(Resource, Default)]
struct SessionMirrors(std::collections::HashSet<std::any::TypeId>);

/// The two edges of a session that reset its mirrors. Each edge is asked for
/// all of the mirrors one time a frame.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum MirrorReset {
    Activated,
    Retired,
}

/// Install [`MirrorReset`]; again is nothing.
pub(super) fn install_reset_sets(app: &mut App) {
    if app.world().contains_resource::<SessionMirrors>() {
        return;
    }
    // A composition with no session lifecycle has neither edge. Its readers
    // then read empty channels.
    app.init_resource::<SessionMirrors>();
    app.add_message::<SessionScopeActivated>();
    app.add_message::<SessionScopeRetired>();
    app.configure_sets(
        Update,
        (
            MirrorReset::Activated.run_if(on_message::<SessionScopeActivated>).in_set(SessionScopeSet::Activate),
            MirrorReset::Retired.run_if(the_live_session_retired).in_set(SessionScopeSet::Cleanup),
        ),
    );
}

fn reset_session_mirror<T>(mirror: Option<ResMut<T>>)
where
    T: Resource + Component<Mutability = Mutable> + Default,
{
    if let Some(mut mirror) = mirror {
        *mirror = T::default();
    }
}

/// Declare that `T` mirrors one live session. It returns to its default in
/// [`SessionScopeSet::Activate`], before any provider builds the next
/// session's world, which is what makes that session safe; and in
/// [`SessionScopeSet::Cleanup`] when the live session retires, so a dead
/// session's state does not sit in memory through the frontend visit.
///
/// Every plugin that installs `T` may declare it; the reset is registered
/// once, so two installers do not reset it twice a frame.
fn reset_with_each_session<T>(app: &mut App)
where
    T: Resource + Component<Mutability = Mutable> + Default,
{
    install_reset_sets(app);
    if app.world_mut().resource_mut::<SessionMirrors>().0.insert(std::any::TypeId::of::<T>()) {
        app.add_systems(
            Update,
            (
                reset_session_mirror::<T>.in_set(MirrorReset::Activated),
                reset_session_mirror::<T>.in_set(MirrorReset::Retired),
            ),
        );
    }
}

/// The domains whose session part is already declared.
#[derive(Resource, Default)]
struct SessionDomains(std::collections::HashSet<std::any::TypeId>);

/// The session lifecycle's [`SessionRegistrar`]: what a domain's declaration
/// asks of the session, installed into `App`.
pub struct SessionDeclarations<'a>(&'a mut App);

impl SessionRegistrar for SessionDeclarations<'_> {
    fn reset_with_each_session<T>(&mut self) -> &mut Self
    where
        T: Resource + Component<Mutability = Mutable> + Default,
    {
        reset_with_each_session::<T>(self.0);
        self
    }

    fn absent_outside_a_session<T: Resource>(&mut self) -> &mut Self {
        absent_outside_a_session::<T>(self.0);
        self
    }

    fn pin_on_restore<M>(
        &mut self,
        systems: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        self.0.add_systems(super::CheckpointDomainPin, systems);
        self
    }

    fn prepare_participant_leave<M>(
        &mut self,
        systems: impl IntoScheduleConfigs<bevy::ecs::system::ScheduleSystem, M>,
    ) -> &mut Self {
        self.0.add_systems(super::ParticipantLeavePrepare, systems);
        self
    }
}

/// Declare domain `D`'s part in the session ([`DomainDeclaration::session`]).
///
/// Each plugin that installs some of the domain's state calls this, so a
/// composition without any of them has neither the state nor its session
/// part. The part is installed once, however many plugins ask.
pub fn declare_session<D: DomainDeclaration + 'static>(app: &mut App) {
    if app
        .world_mut()
        .get_resource_or_init::<SessionDomains>()
        .0
        .insert(std::any::TypeId::of::<D>())
    {
        D::session(&mut SessionDeclarations(app));
    }
}

fn remove_with_the_session<T: Resource>(mut commands: Commands) {
    commands.remove_resource::<T>();
}

/// Declare that `T` is present exactly while a session runs: its readers take
/// its presence as "a session runs", so a default left behind would still
/// answer for a session that is gone. It is removed in
/// [`SessionScopeSet::Cleanup`] when the live session retires. Whoever
/// installs `T` at a session's activation declares it.
fn absent_outside_a_session<T: Resource>(app: &mut App) {
    app.add_message::<SessionScopeRetired>();
    app.add_systems(
        Update,
        remove_with_the_session::<T>
            .run_if(the_live_session_retired)
            .in_set(SessionScopeSet::Cleanup),
    );
}
