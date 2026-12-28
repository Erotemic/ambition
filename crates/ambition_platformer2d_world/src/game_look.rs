//! How one game looks and feels, for the rooms it governs.
//!
//! One process can host several games, so a look is not a global resource: a
//! game states its [`GameLook`] for its [`RulesScope`], each field becomes a
//! [`DeclaredRules`] of its type, and a system reads it with [`Look`] for the
//! room that it draws. A field that a game leaves out is the engine's default,
//! and never the look of another game.
//!
//! The authored form is the `game_look` schema (registered in
//! `ambition_engine_schemas`: this crate does not link the content pack).

use ambition_platformer2d_shared_tangle::camera_ease::{CameraEaseTuning, CameraShakeTuning, FinishZoomTuning};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Deserializer};

use crate::governing_rules::{CurrentRoom, LiveRuleRooms};
use crate::scoped_rules::{ActiveRoom, DeclaredRules, RulesScope};

/// The authored FILE kind.
pub const GAME_LOOK_SCHEMA: &str = "game_look";

/// A field that the file states, as itself and not in a `Some`.
fn stated<'de, D: Deserializer<'de>, T: Deserialize<'de>>(field: D) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

/// How one game looks. Each field is optional.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GameLook {
    pub camera: CameraLook,
    /// How a change of room is covered.
    #[serde(deserialize_with = "stated")]
    pub transition: Option<TransitionLook>,
    /// The shadow on the ground under a body.
    #[serde(deserialize_with = "stated")]
    pub ground_shadows: Option<GroundShadowLook>,
}

/// How the camera of one game moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CameraLook {
    /// How fast it goes to a wider or a closer view.
    #[serde(deserialize_with = "stated")]
    pub ease: Option<CameraEaseTuning>,
    /// The most that it shakes, and how fast it is still again.
    #[serde(deserialize_with = "stated")]
    pub shake: Option<CameraShakeTuning>,
    /// The close view of a last blow.
    #[serde(deserialize_with = "stated")]
    pub finish_zoom: Option<FinishZoomTuning>,
}

/// How a change of room is covered. A colour is sRGB, each part from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum TransitionLook {
    /// To a colour in `out_s` seconds, and back in `in_s`.
    Fade { color: [f32; 3], out_s: f32, in_s: f32 },
    /// The colour is there at once and gone at once.
    Cut { color: [f32; 3] },
    /// The colour comes in from one side and goes off to the other.
    Wipe { color: [f32; 3], from: WipeFrom, seconds: f32 },
}

impl Default for TransitionLook {
    fn default() -> Self {
        Self::Fade { color: [0.0; 3], out_s: 0.18, in_s: 0.26 }
    }
}

/// The side that a wipe comes in from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum WipeFrom {
    Left,
    Right,
    Top,
    Bottom,
}

/// The shadow on the ground under a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum GroundShadowLook {
    #[default]
    None,
    /// The shadow that the theme of the room has.
    OfTheTheme,
}

/// Each value that cannot be drawn, named by its field.
pub fn game_look_problems(look: &GameLook) -> Vec<String> {
    let mut amounts: Vec<(&str, f32)> = Vec::new();
    let mut parts: Vec<(&str, f32)> = Vec::new();
    if let Some(ease) = &look.camera.ease {
        amounts.extend([
            ("camera.ease.zoom_out_rate", ease.zoom_out_rate),
            ("camera.ease.zoom_in_rate", ease.zoom_in_rate),
            ("camera.ease.snap_epsilon", ease.snap_epsilon),
        ]);
    }
    if let Some(shake) = &look.camera.shake {
        amounts.extend([
            ("camera.shake.max_amplitude_px", shake.max_amplitude_px),
            ("camera.shake.decay_px_per_s", shake.decay_px_per_s),
        ]);
    }
    if let Some(zoom) = &look.camera.finish_zoom {
        amounts.extend([
            ("camera.finish_zoom.hold_secs", zoom.hold_secs),
            ("camera.finish_zoom.release_per_s", zoom.release_per_s),
        ]);
        parts.push(("camera.finish_zoom.max_close_fraction", zoom.max_close_fraction));
    }
    match &look.transition {
        Some(TransitionLook::Fade { color, out_s, in_s }) => {
            amounts.extend([("transition.out_s", *out_s), ("transition.in_s", *in_s)]);
            parts.extend(color.map(|part| ("transition.color", part)));
        }
        Some(TransitionLook::Cut { color }) => parts.extend(color.map(|part| ("transition.color", part))),
        Some(TransitionLook::Wipe { color, seconds, .. }) => {
            amounts.push(("transition.seconds", *seconds));
            parts.extend(color.map(|part| ("transition.color", part)));
        }
        None => {}
    }
    let mut problems: Vec<String> = amounts
        .into_iter()
        .filter(|(_, value)| !(value.is_finite() && *value >= 0.0))
        .map(|(field, value)| format!("`{field}` is {value}; it is finite and not negative"))
        .collect();
    problems.extend(
        parts
            .into_iter()
            .filter(|(_, value)| !(0.0..=1.0).contains(value))
            .map(|(field, value)| format!("`{field}` is {value}; it is from 0 to 1")),
    );
    problems
}

/// State each field of `look` for the rooms of `scope`, in place of what the
/// scope stated before. A field that is absent is withdrawn. The game that a
/// pack belongs to states it as its plugin builds, and again at each reload.
pub fn state_game_look(world: &mut World, scope: RulesScope, look: Option<&GameLook>) {
    fn state<T: std::fmt::Debug + Send + Sync + 'static>(world: &mut World, scope: RulesScope, look: Option<T>) {
        world.get_resource_or_insert_with(DeclaredRules::<T>::default).restate(scope, look);
    }
    // Exhaustive, so that a new field is stated here too.
    let GameLook {
        camera: CameraLook { ease, shake, finish_zoom },
        transition,
        ground_shadows,
    } = look.cloned().unwrap_or_default();
    state(world, scope, ease);
    state(world, scope, shake);
    state(world, scope, finish_zoom);
    state(world, scope, transition);
    state(world, scope, ground_shadows);
}

/// One part of the look, for the room that a system draws.
#[derive(bevy_ecs::system::SystemParam)]
pub struct Look<'w, 's, T: std::fmt::Debug + Send + Sync + 'static> {
    declared: Option<Res<'w, DeclaredRules<T>>>,
    rooms: LiveRuleRooms<'w, 's>,
    sole: CurrentRoom<'w, 's>,
}

impl<T: std::fmt::Debug + Clone + Default + Send + Sync + 'static> Look<'_, '_, T> {
    /// The look of the game of `room`. `None` is a thing of the whole screen:
    /// the look of the only live room.
    pub fn of_room(&self, room: impl Into<Option<LiveRoomInstance>>) -> T {
        self.stated_in(room).cloned().unwrap_or_default()
    }

    /// What the game of `room` states, if it states anything.
    pub fn stated_in(&self, room: impl Into<Option<LiveRoomInstance>>) -> Option<&T> {
        let declared = self.declared.as_deref()?;
        match room.into() {
            Some(room) => declared.governing(self.rooms.of(room)),
            None => declared.governing(self.sole.get()),
        }
    }
}

/// [`Look::of_room`] for a room that is not live yet, by the mode on its spec.
pub fn look_of_mode<T: std::fmt::Debug + Clone + Default>(declared: Option<&DeclaredRules<T>>, mode: Option<&str>) -> T {
    declared.and_then(|declared| declared.governing(ActiveRoom::live(mode))).cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_states_one_number_and_the_rest_is_the_engines() {
        let look: GameLook = ron::from_str(
            "(camera: (shake: (max_amplitude_px: 3.0)), transition: Wipe(color: (1.0, 1.0, 1.0), from: Left, seconds: 0.3))",
        )
        .expect("the file parses");
        assert!(game_look_problems(&look).is_empty());
        assert_eq!(look.camera.shake, Some(CameraShakeTuning { max_amplitude_px: 3.0, ..Default::default() }));
        assert_eq!((look.camera.ease, look.ground_shadows), (None, None));

        assert!(ron::from_str::<GameLook>("(camera: (shake: (amplitude: 3.0)))").is_err(), "a wrong name is refused");
        let bad: GameLook = ron::from_str("(camera: (shake: (max_amplitude_px: -1.0)), transition: Cut(color: (2.0, 0.0, 0.0)))").unwrap();
        let problems = game_look_problems(&bad).join("\n");
        assert!(problems.contains("`camera.shake.max_amplitude_px` is -1") && problems.contains("`transition.color` is 2"), "{problems}");
    }
}
