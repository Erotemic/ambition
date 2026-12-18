//! Every body whose presses are somebody's: the population a press-gated
//! action (a pickup, a throw, a rest, a chest) acts on.

use bevy::prelude::*;

/// EVERY BODY WHOSE PRESSES ARE SOMEBODY'S — the population a press-gated item
/// action acts on.
///
/// ⭐⭐ ONE ANSWER FOR EVERY ITEM VERB, because three of them asked the same
/// question separately and all three got it wrong the same way. Pickup, throw and
/// held-weapon fire each read `ControlledSubject`, which is ONE entity — correct
/// for the adventure game, where you drive one body, and wrong for a Smash stage
/// with two people on the couch. The second seat could not pick anything up, and
/// what it looked like from the sofa is a bomb that ignores you
///.
///
/// ⛔ IT IS A UNION, NOT A REPLACEMENT. `ControlledSubject` is still the answer
/// for a possessed body in a room with no match around it, and `DrivingParticipant`
/// is the answer for a seat. Dropping either would move the defect rather than
/// fix it.
///
/// ⛔⛔ ORDERED BY STABLE IDENTITY, NEVER BY QUERY ORDER. Two bodies standing on
/// one bomb is exactly the case this population exists for, and Bevy iteration
/// order is not a fact a resimulation reproduces — bevy_ggrs destroys and
/// recreates rollback entities, so the raw id a rewind sees is not the one the
/// confirmed timeline saw (ADR 0023). Whoever gets the bomb has to be decided by
/// something both timelines agree on.
#[derive(bevy::ecs::system::SystemParam)]
pub struct DrivenBodies<'w, 's> {
    /// ⚠ `Option`: a composition with no possession road registers no
    /// `ControlledSubject`, and "nobody is driving a possessed body here" is an
    /// ordinary answer rather than a reason to panic the app. The seat half
    /// below still answers on its own.
    controlled: Option<Res<'w, ambition_platformer2d_shared_tangle::markers::ControlledSubject>>,
    seats: Query<
        'w,
        's,
        (
            Entity,
            Option<&'static ambition_platformer2d_shared_tangle::sim_id::SimId>,
        ),
        With<ambition_characters::control::DrivingParticipant>,
    >,
}

impl DrivenBodies<'_, '_> {
    /// The driven bodies, deduplicated, in an order a rewind reproduces.
    pub fn entities(&self) -> Vec<Entity> {
        let mut seated: Vec<(Option<String>, Entity)> = self
            .seats
            .iter()
            .map(|(entity, sim)| (sim.map(|id| id.as_str().to_string()), entity))
            .collect();
        seated.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out: Vec<Entity> = Vec::with_capacity(seated.len() + 1);
        // The possessed subject first: a body somebody is DRIVING outranks a
        // seat it may also occupy, and putting it first keeps the single-subject
        // adventure road byte-identical to what it was.
        if let Some(subject) = self.controlled.as_deref().and_then(|held| held.0) {
            out.push(subject);
        }
        for (_, entity) in seated {
            if !out.contains(&entity) {
                out.push(entity);
            }
        }
        out
    }
}
