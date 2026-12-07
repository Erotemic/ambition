//! What an experience puts into its own session while the engine builds it.
//!
//! An experience can own facts that no platformer has in general: a session
//! root that is a spacetime, a home body that is also a light emitter, a cast
//! that is not a room placement. It states them in one function, declared with
//! [`PlatformerExperienceAuthoring::with_session_contents`]. The engine runs
//! that function inside the transaction that builds the session root and the
//! home body, before the candidate session is admitted, so the session is
//! published whole.
//!
//! ⛔ The alternative is a system that finds a root without these facts and
//! adds them. That is a construction repair: for at least one tick the session
//! is something else, and a rebuild depends on the system noticing again.
//!
//! [`PlatformerExperienceAuthoring::with_session_contents`]:
//! crate::PlatformerExperienceAuthoring::with_session_contents

use std::collections::BTreeMap;

use ambition_platformer2d_actor_spawn::SpawnActorRequest;
use ambition_platformer2d_shared_tangle::lifecycle::{SessionSpawnScope, SpawnSessionScopedExt};
use bevy::ecs::system::EntityCommands;
use bevy::prelude::{Bundle, Commands, Entity, Resource};

/// An experience's session contents. See the module documentation.
///
/// A plain function, not a closure: the contents are the same for every
/// session of the experience, and they may read nothing but the session being
/// built.
pub type SessionContentsFn = fn(&mut SessionContents);

/// The declared contents, by experience id.
#[derive(Resource, Default)]
pub struct SessionContentsCatalog {
    by_experience: BTreeMap<String, SessionContentsFn>,
}

impl SessionContentsCatalog {
    /// Declare `contents` for `experience_id`.
    ///
    /// # Panics
    /// When the experience already declared its contents. Two declarations
    /// are two answers to one question, and neither can be chosen.
    pub fn declare(&mut self, experience_id: &str, contents: SessionContentsFn) {
        let previous = self.by_experience.insert(experience_id.to_owned(), contents);
        assert!(
            previous.is_none(),
            "experience `{experience_id}` declared its session contents twice"
        );
    }

    /// The contents `experience_id` declared, if it declared any.
    pub fn get(&self, experience_id: &str) -> Option<SessionContentsFn> {
        self.by_experience.get(experience_id).copied()
    }
}

/// The session being built, as its experience sees it.
///
/// Everything spawned here is owned by the session and is hidden with the rest
/// of the candidate until the engine admits it.
pub struct SessionContents<'a, 'w, 's> {
    pub(crate) commands: &'a mut Commands<'w, 's>,
    pub(crate) scope: SessionSpawnScope,
    pub(crate) root: Entity,
    pub(crate) home_body: Option<Entity>,
    pub(crate) actors: StagedActorAuthorities<'a>,
}

/// What construction reads to build a staged actor into the session being
/// built: the generation's frozen services, the candidate's own save, and the
/// room the session opens in.
pub(crate) struct StagedActorAuthorities<'a> {
    pub(crate) experience: &'a str,
    pub(crate) registry: &'a ambition_platformer2d_construction::ActorConstructionRegistry,
    pub(crate) services: ambition_platformer2d_construction::ActorConstructionServices,
    pub(crate) binding: ambition_platformer2d_shared_tangle::construction::ContentBinding,
    pub(crate) facts: ambition_platformer2d_construction::PersistedFates,
    pub(crate) room: &'a ambition_platformer2d_world::rooms::RoomSpec,
    /// `None` in a composition without the boss domain.
    pub(crate) bosses: Option<&'a dyn ambition_platformer2d_construction::RoleRowPlanner>,
}

impl<'w, 's> SessionContents<'_, 'w, 's> {
    /// The session root.
    pub fn root(&mut self) -> EntityCommands<'_> {
        self.commands.entity(self.root)
    }

    /// The session's home body, when the experience declared one.
    pub fn home_body(&mut self) -> Option<EntityCommands<'_>> {
        self.home_body.map(|body| self.commands.entity(body))
    }

    /// Spawn an entity the session owns.
    pub fn spawn(&mut self, bundle: impl Bundle) -> EntityCommands<'_> {
        self.commands.spawn_session_scoped(self.scope, bundle)
    }

    /// Build an actor through construction, as the row a stager plans for
    /// `request` (a limbed host with its hands, a boss with its facet), and give
    /// back its body to add to. It is owned by the session, not a room.
    ///
    /// `None` when construction refuses the request; the refusal is reported.
    pub fn stage_actor(&mut self, request: &SpawnActorRequest) -> Option<EntityCommands<'_>> {
        let actors = &self.actors;
        let built = ambition_platformer2d_construction::staged_actor_requests(
            &actors.room.id,
            &format!("session-contents:{}", actors.experience),
            std::slice::from_ref(request),
            Some(&actors.services.context.prepared),
            actors.bosses,
        )
        .map_err(|error| error.to_string())
        .and_then(|rows| {
            ambition_platformer2d_construction::runtime::construct_in_session_candidate(
                self.commands,
                self.scope,
                actors.binding,
                actors.registry,
                &actors.services,
                &actors.facts,
                actors.room,
                rows,
            )
        });
        let host = ambition_platformer2d_shared_tangle::sim_id::SimId::placement(&request.id);
        match built {
            Ok(bodies) => {
                let entity = bodies.into_iter().find(|(id, _)| *id == host).map(|(_, entity)| entity)?;
                Some(self.commands.entity(entity))
            }
            Err(error) => {
                bevy::log::error!("session contents could not stage actor `{}`: {error}", request.id);
                None
            }
        }
    }
}
