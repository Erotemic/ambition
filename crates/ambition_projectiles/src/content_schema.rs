//! The `projectile_visuals` schema: a game's named projectile looks, as data
//! in its pack. Also `motion_techniques`, the gestures a shot is fired with
//! (see the end of this file).
//!
//! The file is a map from the visual id a projectile carries to its
//! [`ProjectileArt`]. The render and the sim resolve the id through the
//! [`ProjectileVisualCatalog`](crate::visual::ProjectileVisualCatalog), so a
//! look edited here is drawn at the next start, or after a content reload,
//! with no Rust build.

use std::collections::BTreeMap;

use ambition_content_pack::{lowered_rules, rules_schema, rules_schema_of_rows, PreparedContentPack, SchemaRegistration};

use crate::visual::{ProjectileArt, ProjectileArtSource, ProjectileRenderSize};

/// The capability that owns this schema.
pub const PROJECTILES_CAPABILITY: &str = "projectiles";

/// The authored FILE kind: a game's projectile looks.
pub const PROJECTILE_VISUALS_SCHEMA: &str = "projectile_visuals";
/// One look, which a shot names (`ambition_characters` refers to this kind).
pub const PROJECTILE_VISUAL_SCHEMA: &str = "projectile_visual";

/// A game's projectile looks, by visual id.
pub type ProjectileLooks = BTreeMap<String, ProjectileArt>;

/// A look's id as a message names it: the empty id is the look of a shot that
/// names none.
fn named(id: &str) -> String {
    if id.is_empty() { "the empty id (a shot that names no look)".to_string() } else { format!("`{id}`") }
}

/// The problem with `value` at `field`, unless it is finite and in range.
fn out_of_range(id: &str, field: &str, value: f32, zero_allowed: bool) -> Option<String> {
    let in_range = value.is_finite() && if zero_allowed { value >= 0.0 } else { value > 0.0 };
    (!in_range).then(|| {
        let range = if zero_allowed { "not negative" } else { "more than 0" };
        format!("{}: `{field}` is {value}; it is finite and {range}", named(id))
    })
}

/// Each look the renderer cannot draw, named by its id and field.
fn problems(looks: &ProjectileLooks) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, art) in looks {
        if let ProjectileArtSource::Line { look, length } = &art.source {
            problems.extend(out_of_range(id, "source.length", *length, false));
            if ambition_vfx::line::LineLook::named(look).is_none() {
                problems.push(format!("{}: `source.look` is unknown: {look:?}", named(id)));
            }
        }
        let sizes: Vec<(&str, f32, bool)> = match art.size {
            // `min` 0 is no clamp.
            ProjectileRenderSize::Body { min, scale } => vec![("size.min", min, true), ("size.scale", scale, false)],
            ProjectileRenderSize::FixedWidth(width) => vec![("size", width, false)],
            ProjectileRenderSize::BodyWidth { scale } => vec![("size.scale", scale, false)],
        };
        let burst = [
            art.expiry_vfx.map(|burst| ("expiry_vfx.scale", burst.scale, false)),
            art.hit_vfx.map(|burst| ("hit_vfx.scale", burst.scale, false)),
            art.deflect_vfx.map(|burst| ("deflect_vfx.scale", burst.scale, false)),
        ]
        .into_iter()
        .flatten();
        problems.extend(
            sizes
                .into_iter()
                .chain(burst)
                .filter_map(|(field, value, zero_allowed)| out_of_range(id, field, value, zero_allowed)),
        );
        let tints = match &art.source {
            ProjectileArtSource::EnergyTinted { rgba } | ProjectileArtSource::SolidColor { rgba } => vec![("source.rgba", *rgba)],
            _ => Vec::new(),
        };
        for (field, rgba) in tints.into_iter().chain([("debug_tint", art.debug_tint)]) {
            if rgba.iter().any(|channel| !(0.0..=1.0).contains(channel)) {
                problems.push(format!("{}: `{field}` is {rgba:?}; each channel is from 0 to 1", named(id)));
            }
        }
        let names_a_file = match &art.source {
            ProjectileArtSource::Line { look, .. } => !look.trim().is_empty(),
            ProjectileArtSource::Image { path } => !path.trim().is_empty(),
            ProjectileArtSource::Sheet { target, animation, .. } => !target.trim().is_empty() && !animation.trim().is_empty(),
            _ => true,
        };
        if !names_a_file {
            problems.push(format!("{}: the `source` names no image or sheet row", named(id)));
        }
        if art.label.trim().is_empty() {
            problems.push(format!("{}: the `label` is empty; traces and debug names read it", named(id)));
        }
    }
    problems
}

/// The schema.
pub fn projectile_visuals_schema() -> SchemaRegistration {
    rules_schema_of_rows::<ProjectileLooks>(
        PROJECTILE_VISUALS_SCHEMA,
        1,
        PROJECTILES_CAPABILITY,
        "A game's projectile looks, by the visual id a projectile carries: the \
         source of the pixels, the size, the rotation, the debug tint, the trace \
         label and the effect at expiry.",
        problems,
        PROJECTILE_VISUAL_SCHEMA,
        |looks| looks.iter().map(|(id, art)| (id.clone(), format!("{art:?}"))).collect(),
    )
}

/// The looks the pack states, or `None` when it has no `projectile_visuals`
/// source.
pub fn lowered_projectile_looks(pack: &PreparedContentPack) -> Option<&ProjectileLooks> {
    lowered_rules::<ProjectileLooks>(pack, PROJECTILE_VISUALS_SCHEMA)
}

/// The authored FILE kind: a game's named motion techniques (the gestures a
/// fire system asks for by id: a quarter-circle, a half-circle).
pub const MOTION_TECHNIQUES_SCHEMA: &str = "motion_techniques";

/// A game's motion techniques, by id.
pub type MotionTechniques = BTreeMap<String, crate::MotionTechnique>;

/// Each technique no input can fire, named by its id.
fn technique_problems(techniques: &MotionTechniques) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, technique) in techniques {
        if technique.patterns.is_empty() {
            problems.push(format!("`{id}` has no patterns; no input fires it"));
        }
        for (index, pattern) in technique.patterns.iter().enumerate() {
            if pattern.is_empty() {
                problems.push(format!("`{id}.patterns[{index}]` is empty; it matches no buffer"));
            }
        }
    }
    problems
}

/// The schema.
pub fn motion_techniques_schema() -> SchemaRegistration {
    rules_schema::<MotionTechniques>(
        MOTION_TECHNIQUES_SCHEMA,
        1,
        PROJECTILES_CAPABILITY,
        "A game's motion techniques, by the id a fire system asks for: the \
         direction patterns that fire it (any one matches) and whether it fires \
         against the facing it ends on.",
        technique_problems,
    )
}

/// The techniques the pack states, or `None` when it has no
/// `motion_techniques` source.
pub fn lowered_motion_techniques(pack: &PreparedContentPack) -> Option<&MotionTechniques> {
    lowered_rules::<MotionTechniques>(pack, MOTION_TECHNIQUES_SCHEMA)
}

#[cfg(test)]
mod motion_technique_tests {
    use super::*;
    use crate::MotionDirection::{Down, DownRight, Right};

    #[test]
    fn a_line_look_is_validated_before_publication() {
        let mut art = ProjectileArt::generic();
        art.source = ProjectileArtSource::Line { look: "force".into(), length: 96.0 };
        let mut looks = ProjectileLooks::from([("bolt".into(), art)]);
        assert!(problems(&looks).is_empty());
        looks.get_mut("bolt").unwrap().source = ProjectileArtSource::Line { look: "missing".into(), length: f32::NAN };
        let errors = problems(&looks);
        assert!(errors.iter().any(|error| error.contains("source.look")));
        assert!(errors.iter().any(|error| error.contains("source.length")));
    }

    #[test]
    fn a_technique_no_input_can_fire_is_named_by_its_id() {
        let fires = crate::MotionTechnique { patterns: vec![vec![Down, DownRight, Right]], invert_facing: false };
        let mut techniques: MotionTechniques = [("qcf".to_string(), fires)].into();
        assert!(technique_problems(&techniques).is_empty(), "{:?}", technique_problems(&techniques));
        techniques.insert("none".to_string(), crate::MotionTechnique { patterns: vec![], invert_facing: false });
        techniques.insert("blank".to_string(), crate::MotionTechnique { patterns: vec![vec![]], invert_facing: false });
        let problems = technique_problems(&techniques);
        assert!(problems.iter().any(|problem| problem.starts_with("`none` has no patterns")), "{problems:?}");
        assert!(problems.iter().any(|problem| problem.starts_with("`blank.patterns[0]` is empty")), "{problems:?}");
        assert_eq!(problems.len(), 2, "{problems:?}");
    }
}
