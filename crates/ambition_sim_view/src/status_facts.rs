//! Which statuses a body holds, for presentation.

use ambition_combat::extension::status::BodyStatuses;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

#[derive(SystemParam)]
pub struct BodyStatusFacts<'w, 's>(Query<'w, 's, &'static BodyStatuses>);

impl BodyStatusFacts<'_, '_> {
    /// Whether `body`, a body of the simulation, holds the status `kind`.
    pub fn holds(&self, body: Entity, kind: &str) -> bool {
        self.0.get(body).is_ok_and(|held| held.holds(kind))
    }
}
