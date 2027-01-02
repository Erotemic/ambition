//! A force field acts for one tick in the room of the caller.
use crate::Where;
use ambition_extension_sdk::{
    Port, PortKey, PortRole, port_record, script_port,
    structure::{put, read},
    wire::{WireError, WireReader},
};
pub struct ForceFieldPort;

#[derive(Clone, Debug, PartialEq)]
pub struct ForceField {
    pub at: Where,
    pub size: [f32; 2],
    pub lift: f32,
    pub force: [f32; 2],
    pub pull: Option<GravityWell>,
}
port_record! { ForceField {
 at:Where,
 size:[f32;2],
 /// The fraction of gravity to cancel for each body.
 lift:f32=0.0,
 force:[f32;2]=[0.0,0.0],
 pull:Option<GravityWell> = None,
} }

#[derive(Clone, Debug, PartialEq)]
pub struct GravityWell {
    pub at: Where,
    pub strength: f32,
    pub near: f32,
}
port_record! {GravityWell{at:Where,strength:f32,near:f32,}}
impl GravityWell {
    /// The acceleration is constant inside the near radius.
    pub fn acceleration(&self, at: [f32; 2], from: [f32; 2]) -> [f32; 2] {
        let (dx, dy) = (at[0] - from[0], at[1] - from[1]);
        let r = (dx * dx + dy * dy).sqrt();
        if r < 1e-3 {
            return [0.0, 0.0];
        }
        let a = self.strength * (self.near.max(0.0) / r).min(1.0);
        [dx / r * a, dy / r * a]
    }
}

impl Port for ForceFieldPort {
    const KEY: PortKey = PortKey::new("ambition.world.force_field", 1);
    const ROLE: PortRole = PortRole::Request;
    type Value = ForceField;
    fn encode(v: &ForceField, out: &mut Vec<u8>) {
        put(v, out)
    }
    fn decode(r: &mut WireReader<'_>) -> Result<ForceField, WireError> {
        read(r)
    }
}
script_port!(ForceFieldPort);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_well_pulls_toward_its_point_and_less_far_from_it() {
        let well = GravityWell {
            at: Where::Body,
            strength: 2000.0,
            near: 100.0,
        };
        let at = [2.0, 3.0];
        assert_eq!(well.acceleration(at, [-48.0, 3.0]), [2000.0, 0.0]);
        assert_eq!(well.acceleration(at, [2.0, -397.0]), [0.0, 500.0]);
        assert_eq!(well.acceleration(at, at), [0.0, 0.0]);
    }
}
