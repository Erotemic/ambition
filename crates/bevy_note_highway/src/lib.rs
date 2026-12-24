//! A note highway: the scrolling track of a rhythm game, as lit 3D geometry.
//!
//! Spawn a [`Highway`] in a 3D scene. The plugin builds the track under it,
//! plays the [`Performer`]'s notes as the [`HighwayClock`] moves, and tells
//! each result in a [`HighwayEvent`]. The host moves the clock with its music
//! and supplies the camera and the lights.
//!
//! The track lies in the entity's own space: the notes come from -Z to the
//! fret targets at Z = 0, +Y is up from the track, and one lane is one unit
//! wide. Place, tilt and scale it with the entity's `Transform`.
//!
//! ```ignore
//! app.add_plugins(NoteHighwayPlugin);
//! let highway = commands.spawn(Highway::new(chart)).id();
//! // Each frame, before `HighwaySystems::Play`:
//! clock.0 = song_seconds;
//! ```

mod geometry;
mod kit;
mod look;
mod scene;
mod textures;

use std::sync::Arc;

use bevy::prelude::*;
pub use bevy_note_highway_core as core;
use bevy_note_highway_core::{Chart, Performer, Run, RunEvent};

pub use look::{HighwayLook, NoteStyle};

/// A track, and the run on it.
#[derive(Component)]
#[require(HighwayClock, HighwayLook, HighwayPerformer, Transform, Visibility)]
pub struct Highway {
    pub run: Run,
}

impl Highway {
    pub fn new(chart: Arc<Chart>) -> Self {
        Self { run: Run::new(chart) }
    }

    pub fn starting_at(chart: Arc<Chart>, seconds: f64) -> Self {
        Self { run: Run::starting_at(chart, seconds) }
    }
}

/// The song time that the track shows, in seconds. It can go backward.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct HighwayClock(pub f64);

/// Who plays the track's notes.
#[derive(Component, Clone, Debug, Default)]
pub struct HighwayPerformer(pub Performer);

/// A player's hands on the track, in place of the [`HighwayPerformer`]. The
/// host writes them each frame before [`HighwaySystems::Play`]. Bit `i` is
/// lane `i`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct HighwayHands {
    /// The buttons that went down in this frame.
    pub pressed: u8,
    /// The buttons that are down.
    pub down: u8,
}

/// The host plays the run and writes it to the [`Highway`], with the events:
/// a run that a simulation owns. The track only shows it.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct HighwayFollows;

/// Seconds that each frame stands for in the track's fires and buttons, in
/// place of the frame's real time: for a recording.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct HighwayStep(pub Option<f32>);

impl HighwayStep {
    pub(crate) fn seconds(&self, time: &Time) -> f32 {
        self.0.unwrap_or_else(|| time.delta_secs())
    }
}

/// A drawn part of a track, the child of its [`Highway`]. A host that orders
/// its own transparent pass finds the parts by this.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct HighwayPart;

/// Something happened in a highway's run.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct HighwayEvent {
    pub highway: Entity,
    pub event: RunEvent,
}

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighwaySystems {
    /// The runs go on to their clocks' times.
    Play,
    /// The tracks show their runs.
    Draw,
}

pub struct NoteHighwayPlugin;

impl Plugin for NoteHighwayPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HighwayStep>()
            .add_message::<HighwayEvent>()
            .configure_sets(Update, (HighwaySystems::Play, HighwaySystems::Draw).chain())
            .add_systems(Update, play.in_set(HighwaySystems::Play));
        scene::build(app);
    }
}

#[allow(clippy::type_complexity)]
fn play(mut highways: Query<(Entity, &mut Highway, &HighwayClock, &HighwayPerformer, Option<&HighwayHands>), Without<HighwayFollows>>, mut events: MessageWriter<HighwayEvent>) {
    for (entity, mut highway, clock, performer, hands) in &mut highways {
        let happened = match hands {
            Some(hands) => highway.run.play(clock.0, hands.pressed, hands.down),
            None => highway.run.advance(clock.0, &performer.0),
        };
        events.write_batch(happened.into_iter().map(|event| HighwayEvent { highway: entity, event }));
    }
}

#[cfg(test)]
mod tests;
