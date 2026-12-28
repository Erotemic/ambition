//! A value that a script shows on the HUD.

use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

use crate::SpecialParam;

/// The request port marker for a value of a script on the HUD.
///
/// Port card:
///
/// * **Operation** — a slot of `hud.ron` that names `script.<key>` shows
///   `value` from now on. `()` takes it back. It draws nothing by itself.
/// * **Owner** — `ambition_platformer2d_runtime::hud_values`.
/// * **Scope** — kept beside the records of the entry: on its body, its room
///   or the session. It rewinds with them and goes when they go, or when no
///   module has the entry's name any more.
/// * **Read model** — a view shows the value of the body that it follows, else
///   the one of that body's room, else the one of the session.
/// * **Time** — each body phase.
pub struct HudValuePort;

/// The most bytes of a key or a text.
pub const HUD_VALUE_BYTES: usize = 96;

#[derive(Clone, Debug, PartialEq)]
pub struct HudValueRequest {
    pub key: String,
    pub value: Option<SpecialParam>,
}

impl Port for HudValuePort {
    const KEY: PortKey = PortKey::new("ambition.hud.value", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = HudValueRequest;

    fn encode(v: &HudValueRequest, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<HudValueRequest, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    HudValueRequest {
        /// The name after `script.` in `hud.ron`.
        key: String,
        /// What it says now; `()` takes it back.
        value: Option<SpecialParam>,
    }
}

ambition_extension_sdk::script_port!(HudValuePort);
