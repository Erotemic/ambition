//! Bend a held picture around its grip during a swing.

use ambition_characters::moveset_prefabs::ItemSwingDir;
use ambition_sim_view::ItemSwingFact;
use bevy::prelude::*;
use std::f32::consts::PI;

const PIECES: usize = 8;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Strip {
    pub rect: Rect,
    pub width: f32,
    pub middle: f32,
    index: usize,
}

impl Strip {
    /// Attach a light to only the strip that contains its lens.
    pub fn holds(self, lens: f32) -> bool {
        self.index == ((lens * PIECES as f32) as usize).min(PIECES - 1)
    }
}

/// The free end trails the hand. It bends back once as the hand stops.
pub(super) fn turn(swing: ItemSwingFact, degrees: f32) -> f32 {
    let sign = match swing.dir {
        ItemSwingDir::Forward | ItemSwingDir::Down => 1.0,
        ItemSwingDir::Up | ItemSwingDir::Back => -1.0,
    };
    let lag = (swing.strike * PI).sin();
    let rebound = (swing.settle * PI * 2.0).sin() * (1.0 - swing.settle);
    sign * degrees.to_radians() * (lag - 0.55 * rebound)
}

/// Follow a circular arc of the same length as the picture. Its tangent
/// at the grip is the direction of the hand. Overlap adjacent cuts by
/// the width of the wedge at the outer edge of the bend.
pub(super) fn strips(
    pose: Transform,
    size: Vec2,
    pixels: Vec2,
    grip: f32,
    mirror: Vec2,
    angle: f32,
    max_angle: f32,
) -> impl Iterator<Item = (Strip, Transform)> {
    let n = PIECES as f32;
    let overlap = (0.5 * size.y * (0.5 * max_angle / n).tan() / size.x).min(0.5 / n);
    (0..PIECES).map(move |index| {
        let start = (index as f32 / n - overlap).max(0.0);
        let end = ((index + 1) as f32 / n + overlap).min(1.0);
        let middle = (start + end) * 0.5;
        let strip = Strip {
            index,
            middle,
            rect: Rect::new(start * pixels.x, 0.0, end * pixels.x, pixels.y),
            width: (end - start) * size.x,
        };
        let a = (middle - grip) * angle;
        let offset = Vec2::new(grip - 0.5 + a.sin() / angle, (1.0 - a.cos()) / angle);
        let center = pose.transform_point((offset * mirror * size.x).extend(0.0));
        let rotation = pose.rotation * Quat::from_rotation_z(a * mirror.x * mirror.y);
        (
            strip,
            Transform {
                translation: center,
                rotation,
                ..pose
            },
        )
    })
}
