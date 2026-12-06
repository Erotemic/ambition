//! Process-global state that mirrors one live session, declared by its owner.
//!
//! A resource that holds one session's state is dangerous only if the next
//! session can read what the last one left in it. The plugin that installs
//! such a resource says so with [`reset_with_each_session`], beside its
//! `init_resource`, so a composition without that plugin has neither the
//! resource nor its reset, and the session lifecycle names no capability's
//! state.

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
pub fn reset_with_each_session<T>(app: &mut App)
where
    T: Resource + Component<Mutability = Mutable> + Default,
{
    // A composition with no session lifecycle has neither edge. Its readers
    // then read empty channels.
    app.add_message::<SessionScopeActivated>();
    app.add_message::<SessionScopeRetired>();
    app.add_systems(
        Update,
        (
            reset_session_mirror::<T>
                .run_if(on_message::<SessionScopeActivated>)
                .in_set(SessionScopeSet::Activate),
            reset_session_mirror::<T>
                .run_if(the_live_session_retired)
                .in_set(SessionScopeSet::Cleanup),
        ),
    );
}
