//! Which participant is acting THROUGH this body — and what did they press?
//!
//! it reads [`DrivingParticipant`], which is the fact by itself. A seat
//! that possessed an actor and walked it up to a chest holds that body's
//! authority, which is why this needs to know nothing about possession to get
//! possession right — the same reason `DialogueDispatch::driving_slot` gives for
//! attributing a conversation.
//!
//! What moved is the DEPENDENCY: this asks who is driving, and it never has to know how the answer
//! is spelled.
//!
//! this is not a new participant model. It is the one place the two
//! interaction systems agree on the question, so the primary-seat fallback below
//! is stated ONCE instead of being re-decided at four call sites.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::control::DrivingParticipant;
use crate::control::PlayerSlot;
use crate::control::{SlotGestures, SlotInteractionState};

/// The controller gestures that answer for a given body.
#[derive(SystemParam)]
pub struct ActingParticipant<'w, 's> {
    gestures: ResMut<'w, SlotInteractionState>,
    drivers: Query<'w, 's, &'static DrivingParticipant>,
}

impl ActingParticipant<'_, '_> {
    /// Which controller slot drives this body, or `None` for a body no
    /// participant is driving (a CPU actor, a prop, a body whose seat has not
    /// been attached yet).
    pub fn driving_slot(&self, body: Entity) -> Option<PlayerSlot> {
        self.drivers.get(body).ok().map(|driver| driver.0)
    }

    /// The slot whose gestures answer for this body.
    ///
    /// the fallback is the STARTUP frame, and it is stated here so the call
    /// sites do not each invent one. The controlled subject resolves from the
    /// seat, so a subject without one is a world that has not finished being
    /// built; answering `PRIMARY` there preserves the behaviour every existing
    /// single-player fixture depends on. It is NOT a claim that a body with no
    /// participant may consume the primary seat's input during play — a body
    /// nobody drives never becomes the controlled subject in the first place.
    pub fn acting_slot(&self, body: Entity) -> PlayerSlot {
        self.driving_slot(body).unwrap_or(PlayerSlot::PRIMARY)
    }

    /// This body's driver's gesture state.
    pub fn gestures(&self, body: Entity) -> SlotGestures {
        self.gestures.get(self.acting_slot(body))
    }

    /// Is this body's driver holding a live buffered interact?
    pub fn buffered_interact(&self, body: Entity) -> bool {
        self.gestures(body).buffered()
    }

    /// Spend this body's driver's buffered interact.
    ///
    /// an interaction consumes the press of the seat that MADE it, so a
    /// second participant standing at the same door still has theirs.
    pub fn consume_interact(&mut self, body: Entity) {
        let slot = self.acting_slot(body);
        if let Some(gestures) = self.gestures.get_mut(slot) {
            gestures.clear();
        }
    }
}

/// [`ActingParticipant::consume_interact`] from a command that holds the
/// world: an answer decided at its write cut (a mount's board) spends the
/// press only when it is admitted. Same seat rule as the param.
pub fn consume_interact_in(world: &mut World, body: Entity) {
    let slot = world.get::<DrivingParticipant>(body).map_or(PlayerSlot::PRIMARY, |driver| driver.0);
    if let Some(mut state) = world.get_resource_mut::<SlotInteractionState>() {
        if let Some(gestures) = state.get_mut(slot) {
            gestures.clear();
        }
    }
}
