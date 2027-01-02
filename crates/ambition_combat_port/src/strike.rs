//! A single strike or a volume the entry renews each tick.

use crate::{Launch, Where};
use ambition_extension_sdk::{
    Port, PortKey, PortRole, port_record,
    script::ScriptValue,
    script_port,
    structure::{CaseShape, Field, Shape as Kind, put, read, record_fields},
    wire::{WireError, WireReader},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Box([f32; 2]),
    Circle(f32),
    Span { to: Where, width: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knockback {
    Feel(f32),
    Speed { speed: f32, growth: Option<f32> },
}

struct Span {
    to: Where,
    width: f32,
}
port_record! { Span { to: Where, width: f32 } }

struct Speed {
    speed: f32,
    growth: Option<f32>,
}
port_record! { Speed { speed: f32, growth: Option<f32> = None } }

impl Field<Shape> for Shape {
    fn shape() -> Kind {
        Kind::Choice(vec![
            CaseShape {
                name: "box",
                payload: Some(Kind::Vec2),
                script: "#{box: [width, height]}",
            },
            CaseShape {
                name: "circle",
                payload: Some(Kind::F32),
                script: "#{circle: radius}",
            },
            CaseShape {
                name: "span",
                payload: Some(Span::shape()),
                script: "#{span: #{to: place, width: pixels}}",
            },
        ])
    }
    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Box(size) => {
                out.push(0);
                put(size, out);
            }
            Self::Circle(radius) => {
                out.push(1);
                put(radius, out);
            }
            Self::Span { to, width } => {
                out.push(2);
                put(to, out);
                put(width, out);
            }
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::Box(read(r)?),
            1 => Self::Circle(read(r)?),
            2 => Self::Span {
                to: read(r)?,
                width: read(r)?,
            },
            tag => return Err(WireError::BadTag(tag)),
        })
    }
    fn to_script(v: &Self) -> ScriptValue {
        match v {
            Self::Box(size) => ScriptValue::map([("box", ScriptValue::vec2(*size))]),
            Self::Circle(radius) => ScriptValue::map([("circle", f32::to_script(radius))]),
            Self::Span { to, width } => ScriptValue::map([(
                "span",
                Span::to_script(&Span {
                    to: to.clone(),
                    width: *width,
                }),
            )]),
        }
    }
    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        let [(name, value)] = record_fields(v, &["box", "circle", "span"])? else {
            return Err("select one strike shape".into());
        };
        match name.as_str() {
            "box" => <[f32; 2]>::from_script(value).map(Self::Box),
            "circle" => f32::from_script(value).map(Self::Circle),
            _ => Span::from_script(value).map(|Span { to, width }| Self::Span { to, width }),
        }
    }
}

impl Field<Knockback> for Knockback {
    fn shape() -> Kind {
        Kind::Choice(vec![
            CaseShape {
                name: "feel",
                payload: Some(Kind::F32),
                script: "a multiple of a normal hit",
            },
            CaseShape {
                name: "speed",
                payload: Some(Speed::shape()),
                script: "#{speed: pixels_per_second, growth: 0.0}",
            },
        ])
    }
    fn put(v: &Self, out: &mut Vec<u8>) {
        match v {
            Self::Feel(n) => {
                out.push(0);
                put(n, out);
            }
            Self::Speed { speed, growth } => {
                out.push(1);
                put(speed, out);
                put(growth, out);
            }
        }
    }
    fn read(r: &mut WireReader<'_>) -> Result<Self, WireError> {
        Ok(match r.u8()? {
            0 => Self::Feel(read(r)?),
            1 => Self::Speed {
                speed: read(r)?,
                growth: read(r)?,
            },
            tag => return Err(WireError::BadTag(tag)),
        })
    }
    fn to_script(v: &Self) -> ScriptValue {
        match *v {
            Self::Feel(n) => f32::to_script(&n),
            Self::Speed { speed, growth } => Speed::to_script(&Speed { speed, growth }),
        }
    }
    fn from_script(v: &ScriptValue) -> Result<Self, String> {
        if let ScriptValue::Map(_) = v {
            Speed::from_script(v).map(|Speed { speed, growth }| Self::Speed { speed, growth })
        } else {
            f32::from_script(v).map(Self::Feel)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strike {
    pub at: Where,
    pub shape: Shape,
    pub damage: i32,
    pub knockback: Knockback,
    pub launch: Launch,
    pub seconds: f32,
    pub slot: Option<u32>,
    pub generation: u32,
    pub sound: Option<String>,
    pub name: Option<String>,
    pub shown_by_body: bool,
}

port_record! {
    Strike {
        /// A body point follows the owner. A world point stays fixed.
        at: Where = Where::Body,
        shape: Shape,
        damage: i32,
        knockback: Knockback = Knockback::Feel(1.0),
        launch: Launch = Launch::Away,
        /// Zero gives one tick, or each tick that renews a slot.
        seconds: f32 = 0.0,
        /// Use the same slot and generation to keep the hit history.
        slot: Option<u32> = None,
        generation: u32 = 0,
        sound: Option<String> = None,
        name: Option<String> = None,
        shown_by_body: bool = false,
    }
}

pub struct StrikePort;
impl Port for StrikePort {
    const KEY: PortKey = PortKey::new("ambition.combat.strike", 2);
    const ROLE: PortRole = PortRole::Request;
    type Value = Strike;
    fn encode(v: &Strike, out: &mut Vec<u8>) {
        put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<Strike, WireError> {
        read(r)
    }
}
script_port!(StrikePort);

#[test]
fn a_held_strike_keeps_fixed_growth_distinct_from_rule_growth() {
    for growth in [None, Some(0.0), Some(0.4)] {
        let hit = Strike {
            at: Where::Ahead([30.0, 0.0]),
            shape: Shape::Span {
                to: Where::Body,
                width: 22.0,
            },
            damage: 3,
            knockback: Knockback::Speed {
                speed: 150.0,
                growth,
            },
            launch: Launch::AwayFrom([1.0, -0.3]),
            seconds: 0.0,
            slot: Some(0),
            generation: 4,
            name: None,
            sound: Some("player.slash".into()),
            shown_by_body: true,
        };
        let mut bytes = Vec::new();
        StrikePort::encode(&hit, &mut bytes);
        assert_eq!(
            StrikePort::decode(&mut WireReader::new(&bytes)).unwrap(),
            hit
        );
        assert_eq!(Strike::from_script(&Strike::to_script(&hit)).unwrap(), hit);
    }
}

impl Shape {
    pub fn from_half_extent([x, y]: [f32; 2]) -> Self {
        Self::Box([2.0 * x, 2.0 * y])
    }
}

impl Strike {
    pub fn new(at: Where, shape: Shape, damage: i32) -> Self {
        Self {
            at,
            shape,
            damage,
            knockback: Knockback::Feel(1.0),
            launch: Launch::Away,
            seconds: 0.0,
            slot: None,
            generation: 0,
            name: None,
            sound: None,
            shown_by_body: false,
        }
    }
}
