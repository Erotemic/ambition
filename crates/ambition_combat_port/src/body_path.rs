//! Move a body along a sequence of places in its live room.

use crate::place::{Where, Who};
use ambition_extension_sdk::{
    action::{ActionSubmission, ReplyTo},
    structure,
    wire::{WireError, WireReader},
    Port, PortKey, PortRole,
};

pub const DOMAIN: &str = "motion.body_path";
pub struct BodyPathPort;

#[derive(Clone, Debug, PartialEq)]
pub struct BodyPathRequest {
    pub who: Who,
    pub points: Vec<Where>,
    pub seconds: f32,
    pub ease: String,
    pub through_walls: bool,
    pub leave_velocity: [f32; 2],
    pub reply: Option<ReplyTo>,
}

ambition_extension_sdk::port_record! {
    BodyPathRequest {
        /// The body to carry. Each point is relative to this body at departure.
        who: Who = Who::Own,
        /// Visit these places in order. The start is implicit.
        points: Vec<Where>,
        /// Duration of the full trip.
        seconds: f32,
        /// Use linear for steady speed or smooth to start and stop at rest.
        ease: String = "smooth".to_owned(),
        through_walls: bool = false,
        /// Velocity in world axes after arrival.
        leave_velocity: [f32; 2] = [0.0, 0.0],
        reply: Option<ReplyTo> = None,
    }
}

impl Port for BodyPathPort {
    const KEY: PortKey = PortKey::new("ambition.motion.body_path", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BodyPathRequest;
    fn action(value: &Self::Value) -> Option<ActionSubmission<'_>> {
        Some(ActionSubmission::encoded::<Self>(value, DOMAIN, value.reply.as_ref()?))
    }
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(BodyPathPort);
