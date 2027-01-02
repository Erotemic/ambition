//! A capture follows the body or a rig point until the victim escapes.
use crate::{Knockback, Launch, Where};
use ambition_extension_sdk::{
    Port, PortKey, PortRole,
    action::{ActionSubmission, ReplyTo},
    port_record,
    script::ScriptValue,
    script_port,
    structure::{CaseShape, Field, Shape, put, read, record_fields},
    wire::{WireError, WireReader},
};
pub const DOMAIN: &str = "combat.hold_body";
pub struct BodyHoldPort;
#[derive(Clone, Debug, PartialEq)]
pub struct BodyHold {
    pub act: Act,
    pub reply: Option<ReplyTo>,
}
impl From<Act> for BodyHold {
    fn from(act: Act) -> Self {
        Self { act, reply: None }
    }
}
port_record! {BodyHold{act:Act,reply:Option<ReplyTo> = None,}}
impl Port for BodyHoldPort {
    const KEY: PortKey = PortKey::new("ambition.combat.hold_body", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = BodyHold;
    fn encode(v: &BodyHold, out: &mut Vec<u8>) {
        put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<BodyHold, WireError> {
        read(r)
    }
    fn action(v: &BodyHold) -> Option<ActionSubmission<'_>> {
        Some(ActionSubmission::encoded::<Self>(
            v,
            DOMAIN,
            v.reply.as_ref()?,
        ))
    }
}
script_port!(BodyHoldPort);

#[derive(Clone, Debug, PartialEq)]
pub struct Seize {
    pub at: Where,
    pub size: [f32; 2],
    pub seconds: f32,
    pub hold_at: Where,
}
port_record! {Seize{at:Where,size:[f32;2],seconds:f32,hold_at:Where,}}
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    pub hold_at: Where,
}
port_record! {Carry{hold_at:Where,}}
#[derive(Clone, Debug, PartialEq)]
pub struct Pummel {
    pub damage: i32,
}
port_record! {Pummel{damage:i32,}}
#[derive(Clone, Debug, PartialEq)]
pub struct Fling {
    pub damage: i32,
    pub knockback: Knockback,
    pub launch: Launch,
}
port_record! {Fling{damage:i32,knockback:Knockback,launch:Launch,}}
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Seize(Seize),
    Carry(Carry),
    Pummel(Pummel),
    Fling(Fling),
    Release,
}
impl Field<Self> for Act {
    fn shape() -> Shape {
        Shape::Choice(vec![
            CaseShape {
                name: "seize",
                payload: Some(Seize::shape()),
                script: "#{seize: params}",
            },
            CaseShape {
                name: "carry",
                payload: Some(Carry::shape()),
                script: "#{carry: params}",
            },
            CaseShape {
                name: "pummel",
                payload: Some(Pummel::shape()),
                script: "#{pummel: params}",
            },
            CaseShape {
                name: "fling",
                payload: Some(Fling::shape()),
                script: "#{fling: params}",
            },
            CaseShape {
                name: "release",
                payload: None,
                script: r#""release""#,
            },
        ])
    }
    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Seize(a) => {
                out.push(0);
                put(a, out)
            }
            Self::Carry(a) => {
                out.push(1);
                put(a, out)
            }
            Self::Pummel(a) => {
                out.push(2);
                put(a, out)
            }
            Self::Fling(a) => {
                out.push(3);
                put(a, out)
            }
            Self::Release => out.push(4),
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::Seize(read(r)?),
            1 => Self::Carry(read(r)?),
            2 => Self::Pummel(read(r)?),
            3 => Self::Fling(read(r)?),
            4 => Self::Release,
            tag => return Err(WireError::BadTag(tag)),
        })
    }
    fn to_script(v: &Self) -> ScriptValue {
        match v {
            Self::Seize(a) => ScriptValue::map([("seize", Seize::to_script(a))]),
            Self::Carry(a) => ScriptValue::map([("carry", Carry::to_script(a))]),
            Self::Pummel(a) => ScriptValue::map([("pummel", Pummel::to_script(a))]),
            Self::Fling(a) => ScriptValue::map([("fling", Fling::to_script(a))]),
            Self::Release => ScriptValue::Text("release".into()),
        }
    }
    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        if matches!(v,ScriptValue::Text(t) if t=="release") {
            return Ok(Self::Release);
        }
        let [(word, value)] = record_fields(v, &["seize", "carry", "pummel", "fling"])? else {
            return Err("select one hold action".into());
        };
        match word.as_str() {
            "seize" => Seize::from_script(value).map(Self::Seize),
            "carry" => Carry::from_script(value).map(Self::Carry),
            "pummel" => Pummel::from_script(value).map(Self::Pummel),
            "fling" => Fling::from_script(value).map(Self::Fling),
            _ => Err("unknown hold action".into()),
        }
    }
}
