//! The body of a script call. A room or a detached module entity has none.
use crate::Verb;
use ambition_extension_sdk::{
    Port, PortKey, PortRole, port_record, script_port,
    structure::{put, read},
    wire::{WireError, WireReader},
};

#[derive(Clone, Debug, PartialEq)]
pub struct BodyPoint {
    pub name: String,
    pub at: [f32; 2],
}
port_record! { BodyPoint {
    name:String,
    /// Offset from the centre in body axes, before the facing mirror.
    at:[f32;2],
} }

#[derive(Clone, Debug, PartialEq)]
pub struct PlayingMove {
    pub id: String,
    pub occurrence: u32,
    pub aim: Option<[f32; 2]>,
}
port_record! { PlayingMove { id:String, occurrence:u32, aim:Option<[f32;2]> } }

#[derive(Clone, Debug, PartialEq)]
pub struct BodyNow {
    pub id: Option<String>,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub size: [f32; 2],
    pub facing: f32,
    pub down: [f32; 2],
    pub on_ground: bool,
    pub tumbling: bool,
    pub in_play: bool,
    pub driven: bool,
    pub pressed: Vec<Verb>,
    pub r#move: Option<PlayingMove>,
    pub points: Vec<BodyPoint>,
    pub room: Option<[f32; 2]>,
}
port_record! { BodyNow {
    id:Option<String>, position:[f32;2], velocity:[f32;2], size:[f32;2], facing:f32, down:[f32;2],
    on_ground:bool, tumbling:bool, in_play:bool, driven:bool, pressed:Vec<Verb>, r#move:Option<PlayingMove>,
    points:Vec<BodyPoint>, room:Option<[f32;2]>,
} }

pub struct BodyPort;
impl Port for BodyPort {
    const KEY: PortKey = PortKey::new("ambition.body.now", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = Option<BodyNow>;
    fn encode(v: &Self::Value, out: &mut Vec<u8>) {
        put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        read(r)
    }
}
script_port!(BodyPort);
