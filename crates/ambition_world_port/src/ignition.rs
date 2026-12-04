//! Visual ignition requests on the body that invokes the entry.

use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

pub struct IgnitionPort;

#[derive(Clone, Debug, PartialEq)]
pub struct IgnitionRequest {
    pub key: String,
    pub intensity: f32,
    pub look: Option<String>,
}

impl Port for IgnitionPort {
    const KEY: PortKey = PortKey::new("ambition.feedback.ignition", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = IgnitionRequest;

    fn encode(request: &IgnitionRequest, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(request, out)
    }

    fn decode(reader: &mut WireReader<'_>) -> Result<IgnitionRequest, WireError> {
        ambition_extension_sdk::structure::read(reader)
    }
}

ambition_extension_sdk::port_record! {
    IgnitionRequest {
        key: String,
        intensity: f32,
        look: Option<String> = None,
    }
}
ambition_extension_sdk::script_port!(IgnitionPort);
