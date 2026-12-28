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
