//! A visit: a body asked from outside to go to a place in its room.
//!
//! The sibling of an [`Errand`](super::errand::Errand), which fetches an item.
//! A planner's "go to the bench" is a visit: the navigation advisor answers it
//! with the same sight it gives an errand (`ErrandSight::At`, the feet point
//! under the place on a surface the body can get to), a navigating brain goes
//! there with the body's own movement, and [`settle_visits`] ends the visit
//! when the body stands at the place, or refuses it when no route gets there.
//!
//! In-room only: a place in another room is a journey (`body/journey.rs`),
//! which gives the body one visit for each leg.
//!
//! Rollback state: where a body was sent, and how that ended, are facts that
//! a rewind restores.

use ambition_platformer2d_core as ae;
use ae::navigation::{ErrandSight, NavNext, NavigationTask};
use bevy::prelude::{Commands, Component, Entity, Query, Res};

use super::navigation::NavigationAdvice;

/// Go to `place` (a world point in the body's live room).
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Visit {
    pub place: ae::Vec2,
    pub outcome: VisitOutcome,
    /// Who sent the body. Only that owner reads the outcome as its own
    /// result or takes the visit away: two requests to one place are still
    /// two requests.
    pub owner: VisitOwner,
    /// The body ends beside those who stand at the place, and not on them. A
    /// place for one body alone (a seat, a mark in a scene) is not shared.
    pub shares: bool,
    /// A speed limit for a walk on level ground. Jumps keep their run-up.
    pub walk_limit: Option<f32>,
    /// The owner can pause a leg without losing its place or its action ticket.
    pub paused: bool,
    /// The caller's action ticket, settled when the visit ends
    /// ([`settle_visits`]) or is replaced (`errand::cancel_replaced`).
    pub reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>,
}

/// The authority a [`Visit`] was admitted for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VisitOwner {
    /// No owner settles it (a test, a tool).
    #[default]
    Unowned,
    /// A life's `go_to` step, in the plan of this revision.
    Life { revision: u32 },
    /// A scene's or script's direction (`actor.walk_to` and its kin). It
    /// takes the body over from its life until `actor.release` ends it.
    Direction,
    /// A leg of the body's journey (`body/journey.rs`): only the journey
    /// reads its outcome, and a failed leg is the journey's setback.
    Journey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitOutcome {
    Pending,
    /// The body stands at the place.
    Arrived,
    /// The place is over no surface the body gets to with its own movement.
    NoRoute,
    /// The actor could not complete the route after its permitted retries.
    ExecutionFailed,
}

impl Visit {
    pub fn to(place: ae::Vec2) -> Self {
        Self::owned(place, VisitOwner::Unowned)
    }

    pub fn owned(place: ae::Vec2, owner: VisitOwner) -> Self {
        Self { place, outcome: VisitOutcome::Pending, owner, shares: false, walk_limit: None, paused: false, reply: None }
    }

    /// This visit, to a place that others can stand at.
    pub fn shared(mut self) -> Self {
        self.shares = true;
        self
    }

    /// This visit, answering `reply` when it ends.
    pub fn answering(mut self, reply: Option<ambition_platformer2d_shared_tangle::action_results::ActionReply>) -> Self {
        self.reply = reply;
        self
    }

    /// The body stands where a scene sent it. A life's own walk arriving is
    /// that life's result and answers no scene.
    pub fn arrived_for_direction(&self) -> bool {
        self.outcome == VisitOutcome::Arrived && !matches!(self.owner, VisitOwner::Life { .. } | VisitOwner::Journey)
    }

    /// One number for the visit, for the rollback probe: a restore that
    /// brought back another place, or another outcome, is a mismatch.
    pub fn probe(&self) -> u64 {
        let outcome = match self.outcome {
            VisitOutcome::Pending => 0,
            VisitOutcome::Arrived => 1,
            VisitOutcome::NoRoute => 2,
            VisitOutcome::ExecutionFailed => 3,
        };
        let owner = match self.owner {
            VisitOwner::Unowned => 0,
            VisitOwner::Life { revision } => 1 | (u64::from(revision) << 2),
            VisitOwner::Direction => 2,
            VisitOwner::Journey => 3,
        };
        let place = (u64::from(self.place.x.to_bits()) << 32) | u64::from(self.place.y.to_bits());
        let pace = self.walk_limit.map_or(0, |speed| ae::navigation::mix(u64::from(speed.to_bits())));
        ae::navigation::mix(place ^ pace ^ (u64::from(self.paused) << 63) ^ (u64::from(self.shares) << 62) ^ outcome ^ ae::navigation::mix(owner << 2))
    }
}

impl VisitOutcome {
    /// The stage and code a caller's action result carries for an ended visit.
    fn result(self) -> Option<(ambition_extension_sdk::action::ActionStage, &'static str)> {
        use ambition_extension_sdk::action::ActionStage;
        match self {
            Self::Pending => None,
            Self::Arrived => Some((ActionStage::Applied, "arrived")),
            Self::NoRoute => Some((ActionStage::Failed, "no_route")),
            Self::ExecutionFailed => Some((ActionStage::Failed, "execution_failed")),
        }
    }
}

/// End each pending visit the advisor answered this tick: arrived when the
/// advice for the body's goal is that it stands there, refused when no route
/// gets to the place. A visit that asked for a result settles its caller's
/// ticket here, once.
pub fn settle_visits(advice: Res<NavigationAdvice>, mut commands: Commands, mut bodies: Query<(Entity, &mut Visit)>) {
    for (body, mut visit) in &mut bodies {
        if visit.outcome != VisitOutcome::Pending {
            continue;
        }
        let advice = advice.of(body);
        if advice.task != Some(NavigationTask::Visit) {
            continue;
        }
        match advice.errand {
            ErrandSight::NoRoute => visit.outcome = VisitOutcome::NoRoute,
            ErrandSight::ExecutionFailed => visit.outcome = VisitOutcome::ExecutionFailed,
            // The brain's goal is the place the advisor gave; its arrival is
            // the advisor's word for that goal.
            ErrandSight::At(place) if advice.goal == Some(place) && advice.next == NavNext::Arrived => {
                visit.outcome = VisitOutcome::Arrived;
            }
            // Not looked at (in the air, not stepped yet), or on the way.
            _ => {}
        }
        let Some((stage, code)) = visit.outcome.result() else { continue };
        let Some(reply) = visit.reply.take() else { continue };
        commands.queue(move |world: &mut bevy::prelude::World| {
            ambition_platformer2d_shared_tangle::action_results::publish_action_result(
                world, Some(&reply), stage, true, code, "", Vec::new());
        });
    }
}
