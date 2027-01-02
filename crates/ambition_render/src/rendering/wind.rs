//! The wind on the plants of a room.
//!
//! How far a plant leans is on its prop sheet (`sways`), and how strong the
//! wind is comes from the weather over the room. The scenery cards of the 2.5D
//! view bend in their shader (`card_view/scenery_card.wgsl`, `blown`); a plant
//! that is a prop turns a little about its foot, in each view. Both ask the
//! same gust, so a gust that crosses a field moves them together.

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;

use super::rain::{RoomSkies, RoomSky};

/// There is always a little air.
const CALM: f32 = 0.4;

/// The strength of the wind (0 to 1) and the side it blows to (-1 or 1).
pub(super) fn wind_of(sky: Option<&RoomSky>) -> (f32, f32) {
    sky.map_or((CALM, 1.0), |sky| ((CALM + 0.2 * sky.sky.rain + 0.4 * sky.sky.storm + 0.8 * sky.sky.dust).min(1.0), sky.wind))
}

/// How much of its lean a plant at `x` (render units) has at `seconds`, for a
/// full wind to `side`. `blown` in `scenery_card.wgsl` is the same.
fn gust(x: f32, side: f32, seconds: f32) -> f32 {
    let along = x * 0.006 * side;
    let gust = 0.5 + 0.5 * (seconds * 0.55 - along).sin();
    let flutter = (seconds * 2.3 - along * 5.0).sin() * 0.30 + (seconds * 3.9 - along * 9.0).sin() * 0.12;
    0.25 + 0.75 * gust + flutter
}

/// A prop that the wind turns about its foot.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct SwayingProp {
    /// Its transform in still air.
    pub still: Transform,
    /// Where the wind put it last. When it is elsewhere, something moved it
    /// (a hit, a tool), and it stands there now.
    pub blown_to: Vec3,
    /// Its height, in render units.
    pub height: f32,
    pub sways: f32,
}

impl SwayingProp {
    /// Its place when its top has gone `lean` parts of its height.
    fn leaning(&self, lean: f32) -> Transform {
        let turn = Quat::from_rotation_z(-lean);
        let up = self.still.rotation * Vec3::Y * self.height * 0.5;
        let foot = self.still.translation - up;
        Transform { translation: foot + turn * up, rotation: turn * self.still.rotation, ..self.still }
    }
}

/// Blow on the plants that a view shows.
pub(super) fn sway_the_props(
    time: Option<Res<Time>>,
    skies: Option<Res<RoomSkies>>,
    sights: Option<Res<super::per_view::ViewSights>>,
    mut plants: Query<(&mut SwayingProp, &mut Transform, Option<&InRoomInstance>)>,
) {
    let Some(time) = time else { return };
    let seconds = time.elapsed_secs_wrapped();
    for (mut plant, mut place, room) in &mut plants {
        if place.translation != plant.blown_to && place.translation != plant.still.translation {
            plant.still.translation = place.translation;
        }
        let at = plant.still.translation.truncate();
        let seen = sights.as_ref().is_none_or(|sights| sights.sights().any(|sight| sight.bounds().inflate(plant.height).contains(at)));
        if !seen {
            continue;
        }
        let (strength, side) = wind_of(room.and_then(|room| skies.as_ref()?.open.get(&room.0)));
        let blown = plant.leaning(plant.sways * side * strength * gust(at.x, side, seconds));
        plant.blown_to = blown.translation;
        place.set_if_neq(blown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plant_that_leans_keeps_its_foot_in_the_ground() {
        let still = Transform::from_xyz(40.0, 90.0, 2.0);
        let plant = SwayingProp { still, blown_to: still.translation, height: 80.0, sways: 0.09 };
        let foot = |place: Transform| place.transform_point(Vec3::new(0.0, -40.0, 0.0));
        let leaning = plant.leaning(0.09);
        assert!(foot(leaning).distance(foot(still)) < 1e-3);
        let top = leaning.transform_point(Vec3::new(0.0, 40.0, 0.0)) - still.transform_point(Vec3::new(0.0, 40.0, 0.0));
        assert!((top.x - 7.2).abs() < 0.1, "its top goes with the wind: {top}");
        assert_eq!(plant.leaning(0.0), still);
    }
}
