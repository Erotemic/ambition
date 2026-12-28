//! What is near a body: walls, gaps, the floor and the ceiling.

use ambition_extension_sdk::wire::{WireError, WireReader};
use ambition_extension_sdk::{Port, PortKey, PortRole};

/// How far [`SurroundingsPort`] looks.
pub const SURROUNDINGS_REACH: f32 = 400.0;

/// The observation port marker for what is near a body.
///
/// Port card:
///
/// * **Operation** — short rays through the walls of the body's own live room,
///   from its box as it stands. A gate or a barrier counts as it does for
///   this body. Other bodies are not seen.
/// * **Owner** — `ambition_combat::extension::surroundings`.
/// * **Time** — `actor_think`, `technique_execution` and `boss_conduct`; it is
///   computed only for an entry that reads it.
/// * **Read model** — world units in the body's own frame: its down is where
///   its gravity pulls, and right and left are across it (world right and left
///   in normal gravity). They do not follow the way the body faces.
pub struct SurroundingsPort;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surroundings {
    pub right: Side,
    pub left: Side,
    pub floor: Option<f32>,
    pub ceiling: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    pub wall: Option<f32>,
    pub gap: Option<Gap>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gap {
    pub distance: f32,
    pub width: Option<f32>,
    pub rise: f32,
}

impl Port for SurroundingsPort {
    const KEY: PortKey = PortKey::new("ambition.body.surroundings", 1);
    const ROLE: PortRole = PortRole::Observation;
    type Value = Surroundings;

    fn encode(v: &Surroundings, out: &mut Vec<u8>) {
        ambition_extension_sdk::structure::put(v, out)
    }

    fn decode(r: &mut WireReader<'_>) -> Result<Surroundings, WireError> {
        ambition_extension_sdk::structure::read(r)
    }
}

ambition_extension_sdk::port_record! {
    Surroundings {
        right: Side,
        left: Side,
        /// From the feet down to the floor, or `()` when there is none in 400.
        floor: Option<f32>,
        /// From the head up to a ceiling, or `()`.
        ceiling: Option<f32>,
    }
}

ambition_extension_sdk::port_record! {
    Side {
        /// From the side of the box to the first wall, at the feet, the knees
        /// or the head, or `()` when there is none in 400. A one-way floor is no wall.
        wall: Option<f32>,
        /// The first gap in the floor, or `()`. A body in the air has none.
        gap: Option<Gap>,
    }
}

ambition_extension_sdk::port_record! {
    Gap {
        /// From the side of the box to the edge, in steps of 16. A floor more
        /// than 72 below the feet is a gap.
        distance: f32,
        /// From the edge to the next floor, or `()` when there is none in reach.
        width: Option<f32>,
        /// How much higher that floor is; below zero it is lower.
        rise: f32,
    }
}

ambition_extension_sdk::script_port!(SurroundingsPort);
