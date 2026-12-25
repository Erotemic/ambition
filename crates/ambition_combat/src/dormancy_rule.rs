//! How near an observer must be for a hostile's brain to keep thinking: one
//! game's rule for its own rooms (`room_rules`, fields `hostile_wake_radius` and
//! `wanderer_wake_radius`).
//! The actor crate applies it (`body::dormancy`); which bodies may
//! sleep is the engine's decision, not the game's.

/// One game's dormancy rule, declared for the rooms it governs with
/// [`DeclareRulesExt::declare_rules`](ambition_platformer2d_world::scoped_rules::DeclareRulesExt::declare_rules).
/// In a room that no game gave a rule, no brain sleeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DormancyRule {
    /// A hostile's brain sleeps while every observer is farther than this, in
    /// world units.
    ///
    /// One number, not a rectangle: the wake test is a distance from a point,
    /// and a screen-shaped region would bake the camera's aspect into the
    /// simulation.
    pub hostile_wake_radius: f32,
    /// The same for a peaceful body that only wanders: an animal of a herd, a
    /// townsperson with no errand. `None`: such a body never sleeps.
    pub wanderer_wake_radius: Option<f32>,
}
