//! A participant leaves the session: membership ends and its body retires.
//!
//! The lifetime policy: the participant's player bodies are despawned, and
//! every object one of them holds is put down where that body stood. The bag
//! (`OwnedItems`) belongs to the session, so nothing in it moves. No room is
//! reset. The leave runs in simulation from a stamped host intent, so a rewind
//! across it restores the membership and the body, and replays the leave on
//! the same tick.
//!
//! The primary participant does not leave this way: it owns the session's
//! one-per-session facts (the checkpoint subject, the primary live room).
//! Quitting to the title is its leave.

use bevy::prelude::*;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use ambition_characters::control::{DrivingParticipant, PlayerSlot};
use ambition_platformer2d_shared_tangle::lifecycle::{ActiveSessionScope, SessionRoot, SessionScopedEntity};
use ambition_platformer2d_shared_tangle::markers::PlayerEntity;

use crate::participants::SessionParticipants;

/// Ask the simulation to remove a participant from the session (host intent).
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParticipantLeaveRequested {
    pub participant: PlayerSlot,
}

/// Retire each participant whose leave was released this tick.
///
/// Requests for the primary seat, or for a seat that is not a member, change
/// nothing. Each leave is one operation, applied where this system's commands
/// apply: the domains' prepare step (`lifecycle::ParticipantLeavePrepare`,
/// where the item domain puts down what the bodies hold), then, unless a
/// domain refused, its staged effects, the end of the membership and the
/// bodies' retirement.
#[allow(clippy::type_complexity)]
pub fn retire_leaving_participants(
    mut requests: ReplayMessageReader<ParticipantLeaveRequested>,
    mut commands: Commands,
    active: Option<Res<ActiveSessionScope>>,
    roots: Query<(Entity, &SessionRoot, &SessionParticipants)>,
    bodies: Query<(Entity, &DrivingParticipant, Option<&SessionScopedEntity>), With<PlayerEntity>>,
    possession: Option<Res<ambition_platformer2d_actor::control::possession::PossessionState>>,
    homes: Query<Option<&SessionScopedEntity>, With<PlayerEntity>>,
) {
    let leaving: Vec<PlayerSlot> = requests.read().map(|request| request.participant).collect();
    if leaving.is_empty() {
        return;
    }
    let Some(session) = active.as_deref().and_then(ActiveSessionScope::current) else {
        return;
    };
    let Some((root, _, members)) = roots.iter().find(|(_, root, _)| root.0 == session) else {
        return;
    };
    for seat in leaving {
        if seat == PlayerSlot(0) || !members.contains(seat) {
            info!(target: "ambition_platformer2d::session", "seat {} cannot leave: it is the primary or not a member", seat.0);
            continue;
        }
        let retiring: Vec<Entity> = bodies
            .iter()
            .filter(|(_, driver, scope)| driver.0 == seat && scope.is_some_and(|scope| scope.0 == session))
            .map(|(body, ..)| body)
            .collect();
        // A seat that possesses another body drives that one, and its home
        // body has no driver. The home body is the one that leaves.
        let home = possession.as_deref().and_then(|state| state.get(seat).home).filter(|home| {
            homes.get(*home).is_ok_and(|scope| scope.is_some_and(|scope| scope.0 == session))
        });
        let retiring: Vec<Entity> = retiring.into_iter().chain(home).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        commands.queue(move |world: &mut World| {
            let staged = match ambition_platformer2d_shared_tangle::lifecycle::prepare_participant_leave(world, retiring.clone()) {
                Ok(staged) => staged,
                Err(why) => { warn!(target: "ambition_platformer2d::session", "seat {} leave refused: {why}", seat.0); return; }
            };
            for effect in staged {
                effect(world);
            }
            // The possessed body gets its own brain back before its driver goes.
            if let Some(home) = home {
                ambition_platformer2d_actor::control::authority::admit_possession(world, seat, home, None);
            }
            if let Some(mut members) = world.get_mut::<SessionParticipants>(root) {
                members.remove(seat);
            }
            for &body in &retiring {
                if let Ok(entity) = world.get_entity_mut(body) {
                    entity.despawn();
                }
            }
            info!(target: "ambition_platformer2d::session", "seat {} left; retired {} bodies", seat.0, retiring.len());
        });
    }
}
