//! Admitted session participants, independent of devices and controlled bodies.

use ambition_characters::control::PlayerSlot;
use bevy::prelude::*;
pub use ambition_characters::control::SessionParticipants;

/// Admit a participant to the exact session that owns this construction.
pub fn admit_participant(
    commands: &mut Commands,
    scope: ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope,
    slot: PlayerSlot,
) {
    admit_with_home(commands, scope, slot, None);
}

pub(crate) fn admit_with_home(
    commands: &mut Commands,
    scope: ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope,
    slot: PlayerSlot,
    home: Option<ambition_entity_catalog::CharacterId>,
) {
    let Some(scope) = scope.id() else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let root =
            ambition_platformer2d_shared_tangle::lifecycle::session_root_for_scope(world, scope)
                .expect("participant admission requires the owning session root");
        let mut entity = world.entity_mut(root);
        let mut members = entity.entry::<SessionParticipants>().or_default().into_mut();
        members.admit_as(slot, home);
    });
}

pub fn require_participants_on_session_root(app: &mut App) {
    ambition_platformer2d_shared_tangle::lifecycle::require_on_session_root::<SessionParticipants>(
        app,
    );
}
