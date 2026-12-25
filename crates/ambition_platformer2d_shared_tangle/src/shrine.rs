//! Shared presentation pulse state for save/heal shrines.

use ambition_platformer2d_core::{Aabb, AabbExt as _};
use bevy::prelude::Resource;

use crate::lifecycle::LiveRoomInstance;

/// The rests that show now. Each one belongs to the shrine it was made at: the
/// one in its live room that the resting body touched.
#[derive(Resource, Default)]
pub struct ShrineActivationPulse {
    pulses: Vec<RestPulse>,
}

struct RestPulse {
    room: Option<LiveRoomInstance>,
    /// Where the body rested.
    body: Aabb,
    remaining: f32,
}

impl ShrineActivationPulse {
    /// A body at `body` in `room` rested: its shrine shows it for `seconds`.
    pub fn raise(&mut self, room: Option<LiveRoomInstance>, body: Aabb, seconds: f32) {
        self.pulses.push(RestPulse { room, body, remaining: seconds });
    }

    pub fn is_showing(&self) -> bool {
        !self.pulses.is_empty()
    }

    pub fn tick(&mut self, dt: f32) {
        self.pulses.retain_mut(|pulse| {
            pulse.remaining -= dt;
            pulse.remaining > 0.0
        });
    }

    /// Whether the shrine that stands at `shrine` in `room` shows a rest.
    pub fn shows_at(&self, room: Option<LiveRoomInstance>, shrine: Aabb) -> bool {
        self.pulses.iter().any(|pulse| pulse.room == room && pulse.body.strict_intersects(shrine))
    }
}
