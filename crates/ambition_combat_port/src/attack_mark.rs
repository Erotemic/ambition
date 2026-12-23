//! The attack-mark port: a module shows where a blow will land, as light in
//! its body's room.

use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{structure, Port, PortKey, PortRole};

/// The colour of a mark that states none (linear RGBA): ember.
pub const EMBER: [f32; 4] = [1.0, 0.34, 0.07, 1.0];

/// Show where a blow will land in the body's room, from a boss's conductor
/// or its technique. Submit again to keep it visible, or give it a `hold_s`. Each entry and body has its own slots.
pub struct AttackMarkPort;

#[derive(Clone, Debug, PartialEq)]
pub struct AttackMark {
    pub slot: u32,
    pub center: [f32; 2],
    pub half_extent: [f32; 2],
    pub progress: f32,
    pub active: bool,
    pub shape: String,
    pub angle: f32,
    pub color: [f32; 4],
    pub hold_s: f32,
}

ambition_extension_sdk::port_record! {
    AttackMark {
        slot: u32,
        /// World center in world units, with +Y down.
        center: [f32; 2],
        half_extent: [f32; 2],
        /// Progress within the warning or strike, from zero to one.
        progress: f32,
        /// Show the strike treatment when true. This has no effect on damage.
        active: bool,
        /// How the light lies: "ground" wells up from the box's lower edge,
        /// "band" is a streak along the box (a beam, a sweep), "round" is a
        /// halo as wide as the box. Another word is refused and logged.
        shape: String = "ground".to_string(),
        /// The turn of a band about its center, in radians.
        angle: f32 = 0.0,
        /// The light's colour, linear RGBA: alpha is its strength.
        color: [f32; 4] = EMBER,
        /// Seconds the mark stays once it is not submitted again: for a hazard
        /// that outlasts the move that made it.
        hold_s: f32 = 0.0,
    }
}

impl Port for AttackMarkPort {
    const KEY: PortKey = PortKey::new("ambition.feedback.attack_mark", 3);
    const ROLE: PortRole = PortRole::Request;
    type Value = AttackMark;

    fn encode(value: &AttackMark, out: &mut Vec<u8>) {
        structure::put(value, out);
    }

    fn decode(reader: &mut WireReader<'_>) -> Result<AttackMark, WireError> {
        structure::read(reader)
    }
}
ambition_extension_sdk::script_port!(AttackMarkPort);
