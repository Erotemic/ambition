//! The direction of a blow. A side changes only the horizontal sign of a normal hit.

use ambition_extension_sdk::script::ScriptValue;
use ambition_extension_sdk::structure::{CaseShape, Field, Shape, put, read, record_fields};
use ambition_extension_sdk::wire::{WireError, WireReader};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Launch {
    #[default]
    Away,
    World([f32; 2]),
    AwayFrom([f32; 2]),
    Ahead([f32; 2]),
    Side(f32),
}

impl Field<Launch> for Launch {
    fn shape() -> Shape {
        Shape::Choice(vec![
            CaseShape {
                name: "default",
                payload: None,
                script: "()",
            },
            CaseShape {
                name: "world",
                payload: Some(Shape::Vec2),
                script: "[x, y]",
            },
            CaseShape {
                name: "away",
                payload: Some(Shape::Vec2),
                script: "#{away: [x, y]}",
            },
            CaseShape {
                name: "ahead",
                payload: Some(Shape::Vec2),
                script: "#{ahead: [x, y]}",
            },
            CaseShape {
                name: "side",
                payload: Some(f32::shape()),
                script: "#{side: -1.0}",
            },
        ])
    }

    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::World(at) => {
                out.push(0);
                put(at, out);
            }
            Self::AwayFrom(at) => {
                out.push(1);
                put(at, out);
            }
            Self::Ahead(at) => {
                out.push(2);
                put(at, out);
            }
            Self::Side(side) => {
                out.push(3);
                put(side, out);
            }
            Self::Away => out.push(4),
        }
    }

    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::World(read(r)?),
            1 => Self::AwayFrom(read(r)?),
            2 => Self::Ahead(read(r)?),
            3 => Self::Side(read(r)?),
            4 => Self::Away,
            tag => return Err(WireError::BadTag(tag)),
        })
    }

    fn to_script(v: &Self) -> ScriptValue {
        match v {
            Self::Away => ScriptValue::Unit,
            Self::World(at) => ScriptValue::vec2(*at),
            Self::AwayFrom(at) => ScriptValue::map([("away", ScriptValue::vec2(*at))]),
            Self::Ahead(at) => ScriptValue::map([("ahead", ScriptValue::vec2(*at))]),
            Self::Side(side) => ScriptValue::map([("side", f32::to_script(side))]),
        }
    }

    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        match v {
            ScriptValue::Unit => Ok(Self::Away),
            ScriptValue::List(_) => <[f32; 2]>::from_script(v).map(Self::World),
            _ => {
                let [(key, value)] = record_fields(v, &["away", "ahead", "side"])? else {
                    return Err("select one launch direction".into());
                };
                match key.as_str() {
                    "away" => <[f32; 2]>::from_script(value).map(Self::AwayFrom),
                    "ahead" => <[f32; 2]>::from_script(value).map(Self::Ahead),
                    "side" => f32::from_script(value).map(Self::Side),
                    _ => unreachable!(),
                }
            }
        }
    }
}
