//! A transit moves a body in the carry step. The actor keeps its speed by default.
use crate::Where;
use ambition_extension_sdk::{
    Port, PortKey, PortRole,
    action::{ActionSubmission, ReplyTo},
    script::ScriptValue,
    structure::{self, CaseShape, Field, Shape},
    wire::{WireError, WireReader},
};
pub const DOMAIN: &str = "motion.transit";

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Arrival {
    #[default]
    Keep,
    Stop,
    Set([f32; 2]),
}

impl Field<Self> for Arrival {
    fn shape() -> Shape {
        Shape::Choice(vec![
            CaseShape {
                name: "keep",
                payload: None,
                script: "\"keep\"",
            },
            CaseShape {
                name: "stop",
                payload: None,
                script: "\"stop\"",
            },
            CaseShape {
                name: "set",
                payload: Some(Shape::Vec2),
                script: "[x, y]",
            },
        ])
    }
    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Keep => out.push(0),
            Self::Stop => out.push(1),
            Self::Set(velocity) => {
                out.push(2);
                structure::put(velocity, out);
            }
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::Keep,
            1 => Self::Stop,
            2 => Self::Set(r.vec2()?),
            tag => return Err(WireError::BadTag(tag)),
        })
    }
    fn to_script(v: &Self) -> ScriptValue {
        match v {
            Self::Keep => ScriptValue::Text("keep".into()),
            Self::Stop => ScriptValue::Text("stop".into()),
            Self::Set(v) => ScriptValue::vec2(*v),
        }
    }
    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        match v {
            ScriptValue::Text(word) if word == "keep" => Ok(Self::Keep),
            ScriptValue::Text(word) if word == "stop" => Ok(Self::Stop),
            _ => <[f32; 2]>::from_script(v).map(Self::Set),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Transit {
    pub to: Where,
    pub through_walls: bool,
    pub face: Option<f32>,
    pub velocity: Arrival,
    pub reply: Option<ReplyTo>,
}

impl Transit {
    pub fn along(direction: [f32; 2], distance: f32, face: Option<f32>) -> Self {
        Self {
            to: Where::Offset(direction.map(|v| v * distance)),
            face,
            ..Self::default()
        }
    }
}

ambition_extension_sdk::port_record! {
    Transit {
        /// Resolve the place when the body moves.
        to: Where,
        /// Permit a direct move to a known clear point.
        through_walls: bool = false,
        face: Option<f32> = None,
        velocity: Arrival = Arrival::Keep,
        reply: Option<ReplyTo> = None,
    }
}

pub struct TransitPort;
impl Port for TransitPort {
    const KEY: PortKey = PortKey::new("ambition.motion.transit", 4);
    const ROLE: PortRole = PortRole::Request;
    type Value = Transit;
    fn action(value: &Transit) -> Option<ActionSubmission<'_>> {
        Some(ActionSubmission::encoded::<Self>(value, DOMAIN, value.reply.as_ref()?))
    }
    fn encode(v: &Transit, out: &mut Vec<u8>) {
        structure::put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<Transit, WireError> {
        structure::read(r)
    }
}
ambition_extension_sdk::script_port!(TransitPort);
