//! Look data and source selection for ignition presentation.

use std::collections::BTreeMap;

use bevy::prelude::Component;
use serde::Deserialize;

pub const SCHEMA: &str = "ignition_looks";
pub const DEFAULT_LOOK: &str = "fire";
pub const COLD_LOOK: &str = "cold_fire";
pub const MAX_INTENSITY: f32 = 2.0;
pub const MAX_SOURCES_PER_SUBJECT: usize = 8;

/// Linear RGB, from the flame tip to its base.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct FlamePalette {
    pub edge: [f32; 3],
    pub middle: [f32; 3],
    pub core: [f32; 3],
}

impl FlamePalette {
    pub const WARM: Self = Self {
        edge: [0.62, 0.03, 0.01],
        middle: [1.0, 0.36, 0.03],
        core: [1.0, 0.84, 0.34],
    };
    pub const COLD: Self = Self {
        edge: [0.02, 0.05, 0.55],
        middle: [0.05, 0.36, 1.0],
        core: [0.42, 0.86, 1.0],
    };
}

impl Default for FlamePalette {
    fn default() -> Self {
        Self::WARM
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum FlameDirection {
    #[default]
    GravityUp,
    WorldUp,
    BodyUp,
}

/// Shape and timing of the flames on one visible occurrence.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct IgnitionLook {
    pub palette: FlamePalette,
    pub direction: FlameDirection,
    pub reach: f32,
    pub lean: f32,
    pub flow_speed: f32,
    pub rim_strength: f32,
    pub body_glow: f32,
    pub rise_s: f32,
    pub fade_s: f32,
}

impl IgnitionLook {
    pub const FIRE: Self = Self {
        palette: FlamePalette::WARM,
        direction: FlameDirection::GravityUp,
        reach: 0.42,
        lean: -0.85,
        flow_speed: 1.0,
        rim_strength: 1.0,
        body_glow: 1.0,
        rise_s: 0.625,
        fade_s: 0.625,
    };
    pub const COLD_FIRE: Self = Self {
        palette: FlamePalette::COLD,
        ..Self::FIRE
    };

    pub fn problems(&self) -> impl Iterator<Item = &'static str> + '_ {
        let palette_ok = [self.palette.edge, self.palette.middle, self.palette.core]
            .into_iter()
            .flatten()
            .all(|value| (0.0..=1.0).contains(&value));
        let ranges = [
            ("reach", self.reach, 0.05..=0.6),
            ("lean", self.lean, -1.5..=1.5),
            ("flow_speed", self.flow_speed, 0.0..=4.0),
            ("rim_strength", self.rim_strength, 0.0..=2.0),
            ("body_glow", self.body_glow, 0.0..=2.0),
            ("rise_s", self.rise_s, 0.0..=2.0),
            ("fade_s", self.fade_s, 0.0..=2.0),
        ];
        (!palette_ok).then_some("palette").into_iter().chain(
            ranges
                .into_iter()
                .filter_map(|(key, value, range)| (!range.contains(&value)).then_some(key)),
        )
    }
}

impl Default for IgnitionLook {
    fn default() -> Self {
        Self::FIRE
    }
}

/// Named looks installed by one content generation.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IgnitionLooks {
    pub default: Option<String>,
    pub looks: BTreeMap<String, IgnitionLook>,
}

impl IgnitionLooks {
    pub fn resolve(&self, name: Option<&str>) -> Option<IgnitionLook> {
        let name = name.or(self.default.as_deref()).unwrap_or(DEFAULT_LOOK);
        self.looks.get(name).copied().or_else(|| match name {
            DEFAULT_LOOK => Some(IgnitionLook::FIRE),
            COLD_LOOK => Some(IgnitionLook::COLD_FIRE),
            _ => None,
        })
    }
}

pub fn valid_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
}

pub fn valid_intensity(value: f32) -> bool {
    (0.0..=MAX_INTENSITY).contains(&value)
}

pub fn problems(looks: &IgnitionLooks) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, look) in &looks.looks {
        if !valid_key(name) {
            problems.push(format!("Invalid ignition look ID '{name}'."));
        }
        for field in look.problems() {
            problems.push(format!(
                "Ignition look '{name}' has an invalid '{field}' value."
            ));
        }
    }
    if let Some(name) = &looks.default {
        if looks.resolve(Some(name)).is_none() {
            problems.push(format!("Unknown default ignition look '{name}'."));
        }
    }
    problems
}

/// One source's resolved input. Zero removes this source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IgnitionIntent {
    pub look: IgnitionLook,
    pub intensity: f32,
}

/// One source key in its producer's scope.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct IgnitionSource {
    pub producer: String,
    pub key: String,
}

/// Desired inputs for one occurrence, at the presentation cut.
#[derive(Component, Clone, Debug, Default)]
pub struct IgnitionSources(BTreeMap<IgnitionSource, IgnitionIntent>);

impl IgnitionSources {
    /// Change one source. Invalid requests leave its previous input in place.
    pub fn set(&mut self, source: IgnitionSource, intent: IgnitionIntent) -> bool {
        if !valid_key(&source.key) || !valid_intensity(intent.intensity) {
            return false;
        }
        if intent.intensity == 0.0 {
            self.0.remove(&source);
            return true;
        }
        if intent.look.problems().next().is_some()
            || (self.0.len() >= MAX_SOURCES_PER_SUBJECT && !self.0.contains_key(&source))
        {
            return false;
        }
        self.0.insert(source, intent);
        true
    }

    pub fn winner(&self) -> Option<(&IgnitionSource, IgnitionIntent)> {
        self.0
            .iter()
            .max_by(|(left, a), (right, b)| {
                a.intensity
                    .total_cmp(&b.intensity)
                    .then_with(|| right.cmp(left))
            })
            .map(|(source, &intent)| (source, intent))
    }
}
