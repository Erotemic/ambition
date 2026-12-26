//! Authored payload for placing a temporary spring on the stage.
//! The spring is a ruleset-owned world actuator that can launch any body that reaches it.

use serde::{Deserialize, Serialize};

use crate::{EffectRef, MoveEvent, MoveEventKind, MoveSpec, ParamValue};

/// The authored effect key. Namespaced like every other smash technique.
pub const PLACE_SPRING: &str = "smash.place_spring";

/// Authored parameters of one placed spring.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceSpringParams {
    /// How hard it throws, in world px per second. Upward is negative `y`, and
    /// the launch is authored as a vector so a plate can be angled.
    pub launch: (f32, f32),
    /// The plate's size on the floor.
    pub half_extents: (f32, f32),
    /// Seconds before the spring is removed. The finite lifetime keeps this move-created actuator separate from stage geometry.
    pub lifetime_s: f32,
    /// Number of launches before the spring is spent. This limit is independent of its lifetime.
    pub uses: u8,
    /// Where it lands, body-local (`+x` toward facing, `+y` gravity-down).
    pub offset: (f32, f32),
    /// Effect row emitted when the spring is placed and when it fires. It is required because the spring has no persistent sprite of its own.
    pub vfx: String,
    /// Seconds after it lands before it throws anybody. The plate lands under
    /// the dropper's feet, so without this delay he throws himself.
    pub arm_s: f32,
    /// Seconds after a launch before it throws again. A launch does not move
    /// the body out of the plate on the same frame, so without this delay one
    /// touch spends every use.
    pub rearm_s: f32,
}

impl PlaceSpringParams {
    /// Each value that makes the plate useless.
    pub fn problems(&self) -> Vec<String> {
        let delay = |field: &str, value: f32| {
            (value.is_finite() && value >= 0.0, format!("{field} {value} is not a delay: it is finite and not negative"))
        };
        crate::broken_rules([
            delay("arm_s", self.arm_s),
            delay("rearm_s", self.rearm_s),
            (self.lifetime_s > 0.0, format!("`lifetime_s` is {}, so the plate is gone when it drops", self.lifetime_s)),
            (self.uses > 0, "`uses` is 0, so the plate throws nobody".to_owned()),
            (
                self.launch.0.abs() + self.launch.1.abs() > 0.0,
                "`launch` is zero, so the plate throws nobody anywhere".to_owned(),
            ),
            (
                self.half_extents.0 > 0.0 && self.half_extents.1 > 0.0,
                format!("`half_extents` {:?} give a plate that nobody can step on", self.half_extents),
            ),
            (
                !self.vfx.trim().is_empty(),
                "`vfx` is empty: a plate draws no sprite of its own, so no player would see it".to_owned(),
            ),
        ])
    }
}

/// The domain rule for a spring's params, not only "serde can build it".
pub fn check_place_spring_params(params: &ParamValue) -> Result<(), String> {
    crate::check_params(params, PlaceSpringParams::problems)
}

/// Author a spring placement on a move timeline.
///
/// # Panics
///
/// Panics if the event is outside the move, the spring is invisible, has no uses, or has zero launch velocity.
pub fn author_place_spring(mut spec: MoveSpec, at_s: f32, params: PlaceSpringParams) -> MoveSpec {
    assert!(
        at_s <= spec.duration_s,
        "move `{}` drops its plate at {at_s}s but only lasts {}s, so the plate \
         would never appear and the move would spend a recovery to do nothing",
        spec.id,
        spec.duration_s,
    );
    // A plate has no persistent sprite, so placement needs an authored cue.
    let problems = params.problems();
    assert!(problems.is_empty(), "move `{}` drops an unusable plate: {}", spec.id, problems.join("; "));
    spec.events.push(MoveEvent {
        at_s,
        kind: MoveEventKind::Effect(EffectRef {
            key: PLACE_SPRING.to_string(),
            params: ParamValue::from_typed(&params).expect("place-spring params serialize"),
        }),
    });
    spec
}
