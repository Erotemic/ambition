//! The words for a place and a direction that several ports share.

use ambition_extension_sdk::script::ScriptValue;
use ambition_extension_sdk::structure::{CaseShape, Field, FieldShape, Shape};
use ambition_extension_sdk::wire::{self, WireError, WireReader};

/// A direction. Its length has no meaning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toward {
    /// World axes, +Y down.
    World([f32; 2]),
    /// The body's own frame: x the way it faces, y toward its feet.
    Ahead([f32; 2]),
    /// Where the body aims now, or the way it faces when it aims nowhere.
    Aim,
    /// From the body to its target, as far as its brain knows it.
    Target,
}

impl Field<Toward> for Toward {
    fn shape() -> Shape {
        let ahead = FieldShape { name: "ahead", shape: Shape::Vec2, doc: "", default: None };
        Shape::Choice(vec![
            CaseShape { name: "world", payload: Some(Shape::Vec2), script: "[x, y]: world axes, +Y down" },
            CaseShape {
                name: "ahead",
                payload: Some(Shape::Record(vec![ahead])),
                script: "#{ahead: [x, y]}: x the way the body faces, y toward its feet",
            },
            CaseShape { name: "aim", payload: None, script: "\"aim\"" },
            CaseShape { name: "target", payload: None, script: "\"target\"" },
        ])
    }

    fn put(v: &Toward, out: &mut Vec<u8>) {
        match v {
            Toward::World(to) => {
                wire::put_u8(out, 0);
                wire::put_vec2(out, *to);
            }
            Toward::Ahead(to) => {
                wire::put_u8(out, 1);
                wire::put_vec2(out, *to);
            }
            Toward::Aim => wire::put_u8(out, 2),
            Toward::Target => wire::put_u8(out, 3),
        }
    }

    fn read(r: &mut WireReader<'_>) -> Result<Toward, WireError> {
        Ok(match r.u8()? {
            0 => Toward::World(r.vec2()?),
            1 => Toward::Ahead(r.vec2()?),
            2 => Toward::Aim,
            3 => Toward::Target,
            tag => return Err(WireError::BadTag(tag)),
        })
    }

    fn to_script(v: &Toward) -> ScriptValue {
        let point = |at: &[f32; 2]| <[f32; 2] as Field<[f32; 2]>>::to_script(at);
        match v {
            Toward::World(to) => point(to),
            Toward::Ahead(to) => ScriptValue::Map(vec![("ahead".into(), point(to))]),
            Toward::Aim => ScriptValue::Text("aim".into()),
            Toward::Target => ScriptValue::Text("target".into()),
        }
    }

    fn from_script(v: &ScriptValue) -> Result<Toward, String> {
        let point = |v: &ScriptValue| <[f32; 2] as Field<[f32; 2]>>::from_script(v);
        match v {
            ScriptValue::List(_) => point(v).map(Toward::World),
            ScriptValue::Map(fields) => match fields.as_slice() {
                [(name, to)] if name == "ahead" => point(to).map(Toward::Ahead),
                _ => Err("write `#{ahead: [x, y]}`".into()),
            },
            ScriptValue::Text(word) if word == "aim" => Ok(Toward::Aim),
            ScriptValue::Text(word) if word == "target" => Ok(Toward::Target),
            _ => Err("a direction is `[x, y]`, `#{ahead: [x, y]}`, \"aim\" or \"target\"".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_keeps_its_case_in_a_script_and_on_the_wire() {
        for toward in [Toward::World([1.0, -2.0]), Toward::Ahead([1.0, 0.0]), Toward::Aim, Toward::Target] {
            assert_eq!(Toward::from_script(&Toward::to_script(&toward)), Ok(toward));
            let mut bytes = Vec::new();
            Toward::put(&toward, &mut bytes);
            assert_eq!(wire::decode_all(&bytes, Toward::read).unwrap(), toward);
        }
        assert!(Toward::from_script(&ScriptValue::Text("up".into())).is_err());
    }
}

use ambition_extension_sdk::structure::{put, read, record_fields};
use crate::PartSpot;

/// A position at the time the engine applies a request.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Where {
    #[default]
    Body,
    World([f32; 2]),
    Offset([f32; 2]),
    Ahead([f32; 2]),
    Point(String),
    Part(PartSpot),
}

impl Field<Where> for Where {
    fn shape() -> Shape {
        Shape::Choice(vec![
            CaseShape { name: "body", payload: None, script: "()" },
            CaseShape { name: "world", payload: Some(Shape::Vec2), script: "[x, y]" },
            CaseShape { name: "offset", payload: Some(Shape::Vec2), script: "#{offset: [x, y]} on world axes" },
            CaseShape { name: "ahead", payload: Some(Shape::Vec2), script: "#{ahead: [x, y]} toward the face and feet" },
            CaseShape { name: "point", payload: Some(String::shape()), script: "#{point: name} on the rig" },
            CaseShape { name: "part", payload: Some(PartSpot::shape()), script: "#{part: spec} on an animation row" },
        ])
    }

    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Body => out.push(0),
            Self::World(at) => { out.push(1); put(at, out); }
            Self::Offset(at) => { out.push(2); put(at, out); }
            Self::Ahead(at) => { out.push(3); put(at, out); }
            Self::Point(name) => { out.push(4); put(name, out); }
            Self::Part(part) => { out.push(5); put(part, out); }
        }
    }

    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::Body,
            1 => Self::World(read(r)?),
            2 => Self::Offset(read(r)?),
            3 => Self::Ahead(read(r)?),
            4 => Self::Point(read(r)?),
            5 => Self::Part(read(r)?),
            tag => return Err(WireError::BadTag(tag)),
        })
    }

    fn to_script(v: &Self) -> ScriptValue {
        match v {
            Self::Body => ScriptValue::Unit,
            Self::World(at) => ScriptValue::vec2(*at),
            Self::Offset(at) => ScriptValue::map([("offset", ScriptValue::vec2(*at))]),
            Self::Ahead(at) => ScriptValue::map([("ahead", ScriptValue::vec2(*at))]),
            Self::Point(name) => ScriptValue::map([("point", ScriptValue::Text(name.clone()))]),
            Self::Part(part) => ScriptValue::map([("part", PartSpot::to_script(part))]),
        }
    }

    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        match v {
            ScriptValue::Unit => Ok(Self::Body),
            ScriptValue::List(_) => <[f32; 2]>::from_script(v).map(Self::World),
            _ => {
                let [(name, value)] = record_fields(v, &["offset", "ahead", "point", "part"])? else {
                    return Err("give one offset, ahead, point or part".into());
                };
                match name.as_str() {
                    "offset" => <[f32; 2]>::from_script(value).map(Self::Offset),
                    "ahead" => <[f32; 2]>::from_script(value).map(Self::Ahead),
                    "point" => String::from_script(value).map(Self::Point),
                    "part" => PartSpot::from_script(value).map(Self::Part),
                    _ => unreachable!(),
                }
            }
        }
    }
}

/// A body in the same live room as the caller.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Who {
    #[default]
    Own,
    Target,
    Mount,
    Id(String),
}

impl Field<Who> for Who {
    fn shape() -> Shape {
        Shape::Choice(vec![
            CaseShape { name: "self", payload: None, script: "\"self\"" },
            CaseShape { name: "target", payload: None, script: "\"target\"" },
            CaseShape { name: "mount", payload: None, script: "\"mount\"" },
            CaseShape { name: "id", payload: Some(String::shape()), script: "#{id: name}" },
        ])
    }

    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Own => out.push(0),
            Self::Target => out.push(1),
            Self::Mount => out.push(2),
            Self::Id(id) => { out.push(3); put(id, out); }
        }
    }

    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::Own,
            1 => Self::Target,
            2 => Self::Mount,
            3 => Self::Id(read(r)?),
            tag => return Err(WireError::BadTag(tag)),
        })
    }

    fn to_script(v: &Self) -> ScriptValue {
        match v {
            Self::Own => ScriptValue::Text("self".into()),
            Self::Target => ScriptValue::Text("target".into()),
            Self::Mount => ScriptValue::Text("mount".into()),
            Self::Id(id) => ScriptValue::map([("id", ScriptValue::Text(id.clone()))]),
        }
    }

    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        if let ScriptValue::Text(name) = v {
            return match name.as_str() {
                "self" => Ok(Self::Own),
                "target" => Ok(Self::Target),
                "mount" => Ok(Self::Mount),
                _ => Err("use self, target, mount or #{id: name}".into()),
            };
        }
        let [(_, id)] = record_fields(v, &["id"])? else { return Err("missing body id".into()) };
        String::from_script(id).map(Self::Id)
    }
}
