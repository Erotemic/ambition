//! A named line of sight in the caller's room.
use crate::{Toward, Where};
use ambition_extension_sdk::{
    Port, PortKey, PortRole, port_choices, port_record,
    script::QueryPort,
    script_port,
    structure::{Field, TextMap},
    wire::{WireError, WireReader},
};

port_choices! {
    pub enum RayTarget {
        Wall = 0 => "wall",
        Body = 1 => "body",
        Item = 2 => "item",
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RaySpec {
    pub name: String,
    pub from: Where,
    pub toward: Toward,
    pub reach: f32,
    pub hits: Vec<RayTarget>,
}
port_record! {RaySpec {
    name:String, from:Where=Where::Body, toward:Toward, reach:f32, hits:Vec<RayTarget>,
}}

#[derive(Clone, Debug, PartialEq)]
pub struct RayHit {
    pub what: RayTarget,
    pub at: [f32; 2],
    pub distance: f32,
    pub normal: [f32; 2],
    pub toward: [f32; 2],
    pub id: Option<String>,
}
port_record! {RayHit {
    what:RayTarget, at:[f32;2], distance:f32, normal:[f32;2], toward:[f32;2], id:Option<String>,
}}
type Hits = TextMap<Option<RayHit>>;

pub struct RaysPort;
impl Port for RaysPort {
    const KEY: PortKey = PortKey::new("ambition.combat.rays", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = Vec<(String, Option<RayHit>)>;
    fn encode(value: &Self::Value, out: &mut Vec<u8>) {
        Hits::put(value, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        Hits::read(r)
    }
}
script_port!(RaysPort as Hits);
impl QueryPort for RaysPort {
    type Settings = Vec<RaySpec>;
    fn check_settings(rays: &Self::Settings) -> Result<(), String> {
        if rays.is_empty() || rays.len() > 8 {
            return Err("declare one to eight rays".into());
        }
        for (index, ray) in rays.iter().enumerate() {
            if ray.name.is_empty() || rays[..index].iter().any(|other| other.name == ray.name) {
                return Err(format!("ray {index} needs a unique name"));
            }
            if !(ray.reach > 0.0 && ray.reach <= 800.0) || ray.hits.is_empty() {
                return Err(format!(
                    "{} needs at least one hit type and a reach in (0,800]",
                    ray.name
                ));
            }
        }
        Ok(())
    }
}
