//! Build a mechanism from parts of different native domains in one request:
//! lifts the platform domain moves, doors that stand in the gate road, and
//! switches that send a lift or open a door. A switch names its part by the
//! part's local key in the same request, so the binding is complete when the
//! batch commits.

use ambition_extension_sdk::{
    action::ReplyTo,
    wire::{WireError, WireReader},
    Port, PortKey, PortRole,
};

#[derive(Clone, Debug, PartialEq)]
pub struct LiftNode {
    pub key: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub rise: f32,
    pub speed: f32,
}
ambition_extension_sdk::port_record! {
    LiftNode {
        /// Unique key within this request; switches name the lift by it.
        key: String,
        /// Centre of the lift at its first stop, in the caller's room chart, +Y down.
        at: [f32; 2],
        /// Full width and height, both positive.
        size: [f32; 2] = [96.0, 16.0],
        /// The signed distance to its second stop (negative travels UP).
        rise: f32,
        /// Travel speed, px/s.
        speed: f32 = 120.0,
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct DoorNode {
    pub key: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub open: bool,
    pub close_if_clear: bool,
}
ambition_extension_sdk::port_record! {
    DoorNode {
        /// Unique key within this request; switches name the door by it.
        key: String,
        /// Centre in the caller's room chart, +Y down.
        at: [f32; 2],
        /// Full width and height, both positive.
        size: [f32; 2] = [16.0, 64.0],
        /// Whether it starts open. A shut door is a wall.
        open: bool = false,
        /// For a door that starts shut: refuse the whole mechanism while a
        /// body is in its space, rather than stand the wall over it.
        close_if_clear: bool = false,
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchNode {
    pub key: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub prompt: String,
    pub sends: crate::object_target::ObjectTarget,
    pub close_if_clear: bool,
}
ambition_extension_sdk::port_record! {
    SwitchNode {
        /// Unique key within this request.
        key: String,
        /// Centre in the caller's room chart, +Y down.
        at: [f32; 2],
        size: [f32; 2] = [24.0, 32.0],
        prompt: String = "Use".to_string(),
        /// The part a press works: `#{local: "key"}` names a lift of this
        /// request, which goes to its other stop, or a door, which opens or
        /// shuts.
        sends: crate::object_target::ObjectTarget,
        /// For a switch that works a door: shut it only when no body is in
        /// its space, else leave it open (a later press asks again).
        close_if_clear: bool = false,
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct CreateMechanism {
    pub reply: ReplyTo,
    pub lifts: Vec<LiftNode>,
    pub doors: Vec<DoorNode>,
    pub switches: Vec<SwitchNode>,
}
ambition_extension_sdk::port_record! {
    CreateMechanism {
        reply: ReplyTo,
        lifts: Vec<LiftNode> = Vec::new(),
        doors: Vec<DoorNode> = Vec::new(),
        switches: Vec<SwitchNode> = Vec::new(),
    }
}
pub struct CreateMechanismPort;
impl Port for CreateMechanismPort {
    const KEY: PortKey = PortKey::new("ambition.world.create_mechanism", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = CreateMechanism;
    fn action(value: &Self::Value) -> Option<ambition_extension_sdk::action::ActionSubmission<'_>> {
        Some(ambition_extension_sdk::action::ActionSubmission::encoded::<Self>(value, "world.create_mechanism", &value.reply))
    }
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(CreateMechanismPort);

/// Stand a mechanism door as asked (W4): `open`, or shut. A shut asked with
/// `close_if_clear` (the default) is refused while a body is in the door's
/// space, and the door stays open; without it the wall stands over
/// whatever is there. The answer is terminal: `door_opened`, `door_shut`,
/// `door_unchanged` (it already stood so), or a refusal (`door_occupied`,
/// `unknown_object`, `not_a_door`). A refusal holds no pending close: ask
/// again later.
#[derive(Clone, Debug, PartialEq)]
pub struct SetDoor {
    pub reply: Option<ReplyTo>,
    pub door: ambition_extension_sdk::ObjectRef,
    pub open: bool,
    pub close_if_clear: bool,
}
ambition_extension_sdk::port_record! {
    SetDoor {
        /// Optional correlated reply.
        reply: Option<ReplyTo> = None,
        /// The door: an object `create_mechanism` answered.
        door: ambition_extension_sdk::ObjectRef,
        /// Open it, or shut it.
        open: bool,
        /// Shut it only when no body is in its space.
        close_if_clear: bool = true,
    }
}
pub const SET_DOOR_DOMAIN: &str = "world.set_door";
pub struct SetDoorPort;
impl Port for SetDoorPort {
    const KEY: PortKey = PortKey::new("ambition.world.set_door", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = SetDoor;
    fn action(value: &Self::Value) -> Option<ambition_extension_sdk::action::ActionSubmission<'_>> {
        Some(ambition_extension_sdk::action::ActionSubmission::encoded::<Self>(value, SET_DOOR_DOMAIN, value.reply.as_ref()?))
    }
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(SetDoorPort);

/// A platform id in the caller's room or the occurrence of a lift.
#[derive(Clone, Debug, PartialEq)]
pub struct DrivePlatform {
    pub reply: Option<ReplyTo>,
    pub platform: crate::object_target::ObjectTarget,
    pub to: [f32; 2],
    pub speed: f32,
    pub ease: String,
}

ambition_extension_sdk::port_record! {
    DrivePlatform {
        /// Receive one terminal result.
        reply: Option<ReplyTo> = None,
        /// The platform id or a lift from create_mechanism.
        platform: crate::object_target::ObjectTarget,
        /// Centre at the destination, in room coordinates.
        to: [f32; 2],
        /// Average speed in pixels per second.
        speed: f32 = 120.0,
        /// Use smooth to start and end at rest, or linear for constant speed.
        ease: String = "smooth".to_owned(),
    }
}
pub const DRIVE_PLATFORM_DOMAIN: &str = "world.drive_platform";
pub struct DrivePlatformPort;
impl Port for DrivePlatformPort {
    const KEY: PortKey = PortKey::new("ambition.world.drive_platform", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = DrivePlatform;
    fn action(value: &Self::Value) -> Option<ambition_extension_sdk::action::ActionSubmission<'_>> {
        Some(ambition_extension_sdk::action::ActionSubmission::encoded::<Self>(value, DRIVE_PLATFORM_DOMAIN, value.reply.as_ref()?))
    }
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(value, out);
    }
    fn decode(reader: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(DrivePlatformPort);
