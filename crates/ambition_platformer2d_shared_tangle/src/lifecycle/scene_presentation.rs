//! What the playing scenes ask the presentation to show (L3,
//! `docs/planning/engine/capability-linking-and-prepared-facets.md`).
//!
//! Cutscene playback publishes this after its tick: each live room's camera
//! direction and each playing scene's line, with the seat that answers it.
//! The camera and the dialogue box read it in their own words and do not
//! know how playback decides which scene directs a room or which seat
//! answers a line. A composition without playback has no scene to show.

use bevy::prelude::*;

/// A scene's direction of one view: pan from `from` to `to` (`None` at an
/// end is the view's own follow), `progress` of the way (`0.0..=1.0`), and
/// the zoom it asks for (`None` for the view's own).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneCamera {
    pub from: Option<[f32; 2]>,
    pub to: Option<[f32; 2]>,
    pub progress: f32,
    pub zoom: Option<f32>,
}

impl SceneCamera {
    /// The point to frame, given where the view's follow would put it.
    /// Smoothstep-eased.
    pub fn center(&self, follow: [f32; 2]) -> [f32; 2] {
        let from = self.from.unwrap_or(follow);
        let to = self.to.unwrap_or(follow);
        let t = self.progress.clamp(0.0, 1.0);
        let t = t * t * (3.0 - 2.0 * t);
        [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]
    }
}

/// A playing scene's line, in the order the scenes play.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneLine {
    /// The live room the scene plays in, or `None` for a scene of the whole
    /// world.
    pub room: Option<u32>,
    pub script_id: String,
    /// The speaker's name as the line gives it; empty to name the speaking
    /// character instead.
    pub speaker: String,
    pub speaker_character_id: String,
    pub text: String,
    /// Seconds the scene has played, for the text reveal.
    pub elapsed: f32,
    /// The seat that answers the line (its number): the scene's tick reads
    /// this seat's input, and the box names this seat's controls.
    pub answering_seat: u8,
}

/// See the module doc.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ScenePresentation {
    /// `(live room ordinal, direction)`, for each room a scene directs.
    pub cameras: Vec<(u32, SceneCamera)>,
    pub lines: Vec<SceneLine>,
}

impl ScenePresentation {
    /// The direction of the view of live room `room`, if a scene directs it.
    pub fn camera_in(&self, room: u32) -> Option<SceneCamera> {
        self.cameras.iter().find(|(at, _)| *at == room).map(|(_, camera)| *camera)
    }
}
