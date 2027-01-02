//! A timed condition on one body or an area in its room.
use crate::{Shape, Where, Who};
use ambition_extension_sdk::{
    Port, PortKey, PortRole, port_choices, port_record,
    script::ScriptValue,
    script_port,
    structure::{CaseShape, Field, Shape as Kind, put, read, record_fields},
    wire::{WireError, WireReader},
};
port_choices! {pub enum Side { Foes=0=>"foes", Others=1=>"others", }}
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub shape: Shape,
    pub at: Where,
    pub side: Side,
}
port_record! { Area {shape:Shape,at:Where=Where::Body,side:Side=Side::Foes,} }

#[derive(Clone, Debug, PartialEq)]
pub enum On {
    Body(Who),
    Area(Area),
}
impl Field<Self> for On {
    fn shape() -> Kind {
        let Kind::Choice(mut cases) = Who::shape() else {
            unreachable!()
        };
        cases.push(CaseShape {
            name: "area",
            payload: Some(Area::shape()),
            script: "#{shape, at, side}",
        });
        Kind::Choice(cases)
    }
    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Body(w) => {
                out.push(0);
                put(w, out)
            }
            Self::Area(a) => {
                out.push(1);
                put(a, out)
            }
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        match r.u8()? {
            0 => read(r).map(Self::Body),
            1 => read(r).map(Self::Area),
            tag => Err(WireError::BadTag(tag)),
        }
    }
    fn to_script(v: &Self) -> ScriptValue {
        match v {
            Self::Body(w) => Who::to_script(w),
            Self::Area(a) => Area::to_script(a),
        }
    }
    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        if let Ok(w) = Who::from_script(v) {
            Ok(Self::Body(w))
        } else {
            Area::from_script(v).map(Self::Area)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Sleep,
    Stun,
    Freeze,
    Slow(f32),
}
impl Field<Self> for Effect {
    fn shape() -> Kind {
        Kind::Choice(vec![
            CaseShape {
                name: "sleep",
                payload: None,
                script: r#""sleep""#,
            },
            CaseShape {
                name: "stun",
                payload: None,
                script: r#""stun""#,
            },
            CaseShape {
                name: "freeze",
                payload: None,
                script: r#""freeze""#,
            },
            CaseShape {
                name: "slow",
                payload: Some(Kind::F32),
                script: "#{slow: fraction}",
            },
        ])
    }
    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Sleep => out.push(0),
            Self::Stun => out.push(1),
            Self::Freeze => out.push(2),
            Self::Slow(f) => {
                out.push(3);
                put(f, out)
            }
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::Sleep,
            1 => Self::Stun,
            2 => Self::Freeze,
            3 => Self::Slow(read(r)?),
            tag => return Err(WireError::BadTag(tag)),
        })
    }
    fn to_script(v: &Self) -> ScriptValue {
        let word = match v {
            Self::Sleep => "sleep",
            Self::Stun => "stun",
            Self::Freeze => "freeze",
            Self::Slow(f) => return ScriptValue::map([("slow", f32::to_script(f))]),
        };
        ScriptValue::Text(word.into())
    }
    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        if let ScriptValue::Text(word) = v {
            return match word.as_str() {
                "sleep" => Ok(Self::Sleep),
                "stun" => Ok(Self::Stun),
                "freeze" => Ok(Self::Freeze),
                _ => Err("unknown effect".into()),
            };
        }
        let [(_, f)] = record_fields(v, &["slow"])? else {
            return Err("give the speed fraction".into());
        };
        f32::from_script(f).map(Self::Slow)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Afflict {
    pub on: On,
    pub effect: Effect,
    pub seconds: f32,
}
port_record! {Afflict{on:On,effect:Effect,seconds:f32,}}
pub struct AfflictPort;
impl Port for AfflictPort {
    const KEY: PortKey = PortKey::new("ambition.combat.afflict", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = Afflict;
    fn encode(v: &Afflict, out: &mut Vec<u8>) {
        put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<Afflict, WireError> {
        read(r)
    }
}
script_port!(AfflictPort);
