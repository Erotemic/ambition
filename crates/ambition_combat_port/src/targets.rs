//! A module sees valid combat targets in order of distance, then simulation identity.
use ambition_extension_sdk::{
    Port, PortKey, PortRole, port_record, script_port,
    structure::{put, read},
    wire::{WireError, WireReader},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Foe {
    pub id: Option<String>,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub size: [f32; 2],
    pub driven: bool,
}
port_record! { Foe {
    /// An anonymous body can be hit but cannot be tracked across ticks.
    id:Option<String>,position:[f32;2],velocity:[f32;2],size:[f32;2],driven:bool,
} }

pub struct FoesPort;
impl Port for FoesPort {
    const KEY: PortKey = PortKey::new("ambition.combat.foes", 3);
    const ROLE: PortRole = PortRole::Observation;
    type Value = Vec<Foe>;
    fn encode(v: &Self::Value, out: &mut Vec<u8>) {
        put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<Self::Value, WireError> {
        read(r)
    }
}
script_port!(FoesPort);
ambition_extension_sdk::port_choices! {
    /// The shared targeting relation, independent of friendly-fire policy.
    pub enum TargetRelation {
        Foe = 1 => "foe",
        Ally = 2 => "ally",
        Neutral = 3 => "neutral",
    }
}
