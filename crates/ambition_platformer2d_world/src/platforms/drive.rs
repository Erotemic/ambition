//! A trip to one position in a live room. The platform owns the trip and its reply.

use super::{MovingPlatformMotion, MovingPlatformState, ae};
use crate::collision::MovingPlatformSet;
use ambition_platformer2d_shared_tangle::{
    action_results::{ActionOutcome, ActionReply, ActionStage, publish_outcome},
    lifecycle::LiveRoomInstance,
};
use bevy_ecs::prelude::*;

pub const ARRIVED: ActionOutcome = ActionOutcome::ends("arrived", ActionStage::Applied, "the platform reached its destination");
pub const REPLACED: ActionOutcome = ActionOutcome::ends("replaced", ActionStage::Canceled, "another trip took over");
pub const GONE: ActionOutcome = ActionOutcome::ends("gone", ActionStage::Canceled, "the lift left the room");

pub fn find_platform<'w>(world: &'w mut World, room: LiveRoomInstance, id: &str) -> Option<&'w mut MovingPlatformState> {
    let mut rooms = world.query::<(&LiveRoomInstance, &mut MovingPlatformSet)>();
    let (_, set) = rooms.iter_mut(world).into_iter().find(|(live, _)| **live == room)?;
    let index = set.0.iter().position(|platform| platform.id == id)?;
    set.into_inner().0.get_mut(index)
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Drive {
    pub(super) from: ae::Vec2,
    pub(super) to: ae::Vec2,
    pub(super) seconds: f32,
    pub(super) elapsed: f32,
    smooth: bool,
    reply: Option<ActionReply>,
}

impl Drive {
    pub(super) fn step(&mut self, dt: f32) -> ae::Vec2 {
        self.elapsed = (self.elapsed + dt).min(self.seconds);
        if self.elapsed >= self.seconds {
            return self.to;
        }
        let t = self.elapsed / self.seconds;
        let phase = if self.smooth { t * t * (3.0 - 2.0 * t) } else { t };
        self.from.lerp(self.to, phase)
    }
}

impl MovingPlatformState {
    /// Start at the actual position, including any delay at an obstruction.
    pub fn drive_to(&mut self, to: ae::Vec2, speed: f32, smooth: bool, reply: Option<ActionReply>)
        -> Result<Option<ActionReply>, &'static str>
    {
        let seconds = self.pos.distance(to) / speed;
        if !speed.is_finite() || speed <= 0.0 || !seconds.is_finite() {
            return Err("invalid_trip");
        }
        let old = self.take_drive_reply();
        self.motion = MovingPlatformMotion::Driven(Box::new(Drive {
            from: self.pos, to, seconds, elapsed: 0.0, smooth, reply,
        }));
        Ok(old)
    }

    pub(super) fn take_drive_reply(&mut self) -> Option<ActionReply> {
        let MovingPlatformMotion::Driven(trip) = &mut self.motion else { return None };
        trip.reply.take()
    }

    /// Only the accepted step can finish a trip. The stall probe can reach
    /// the destination and then give part of the step back.
    pub(super) fn answer_if_arrived(&mut self, commands: &mut Commands) {
        let MovingPlatformMotion::Driven(trip) = &mut self.motion else { return };
        if trip.elapsed < trip.seconds {
            return;
        }
        if let Some(reply) = trip.reply.take() {
            commands.queue(move |world: &mut World| {
                publish_outcome(world, Some(&reply), &ARRIVED, Vec::new());
            });
        }
    }
}
