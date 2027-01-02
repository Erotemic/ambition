//! Orders for any body in the live room.
use crate::Who;
use ambition_extension_sdk::{
    Port, PortKey, PortRole,
    action::{ActionSubmission, ReplyTo},
    structure,
    wire::{WireError, WireReader},
};

pub const WALK_DOMAIN: &str = "motion.walk_to";
pub struct WalkToPort;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct WalkTo {
    pub who: Who,
    pub x: f32,
    pub speed: f32,
    pub reply: Option<ReplyTo>,
}

ambition_extension_sdk::port_record! {
    WalkTo {
        who:Who=Who::Own,
        x:f32,
        /// Zero ends the current walk.
        speed:f32,
        reply:Option<ReplyTo> = None,
    }
}
impl Port for WalkToPort {
    const KEY: PortKey = PortKey::new("ambition.motion.walk_to", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = WalkTo;
    fn encode(v: &WalkTo, out: &mut Vec<u8>) {
        structure::put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<WalkTo, WireError> {
        structure::read(r)
    }
    fn action(v: &WalkTo) -> Option<ActionSubmission<'_>> {
        Some(ActionSubmission::encoded::<Self>(v, WALK_DOMAIN, v.reply.as_ref()?))
    }
}
ambition_extension_sdk::script_port!(WalkToPort);

pub struct LaunchPort;

#[derive(Clone, Debug, PartialEq)]
pub struct BodyLaunch {
    pub who: Who,
    pub velocity: [f32; 2],
    pub flinchless: bool,
}
ambition_extension_sdk::port_record! {
    BodyLaunch {
        who:Who,
        velocity:[f32;2],
        /// Keep the current move when the body takes the launch.
        flinchless:bool=false,
    }
}
impl Port for LaunchPort {
    const KEY: PortKey = PortKey::new("ambition.motion.launch", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BodyLaunch;
    fn encode(v: &BodyLaunch, out: &mut Vec<u8>) {
        structure::put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<BodyLaunch, WireError> {
        structure::read(r)
    }
}
ambition_extension_sdk::script_port!(LaunchPort);
