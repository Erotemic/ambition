//! Look data and source selection for ignition presentation.

use std::collections::BTreeMap;

use crate::ignition_art::{FireDepth, IgnitionRegions};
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
    /// Back along the body's flight, as the tail of a comet. A slow body burns
    /// as [`Self::GravityUp`].
    Wake,
}

/// The shape of a power aura. A character's own aura is one of these in the
/// character's own colours.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum AuraStyle {
    /// Broad spikes thrown up and out round a clear bowl, with dashes and
    /// lightning before the body.
    #[default]
    Burst,
    /// The same ring at rest: plain even spikes round a white light.
    Corona,
    /// One teardrop of large curved spikes to a point over the head, flat on the ground.
    Surge,
    /// The same teardrop for a body in the air: it closes under the feet.
    Soar,
    /// A dark painted mass with a bright inner cloud, and motes.
    Shroud,
    /// A tall column close to the body, white at the skin.
    Instinct,
    /// A body that flies: a bow wave, bands that turn about the line of
    /// flight, and a tail. For [`FlameDirection::Wake`].
    Drill,
    /// The same flight, with blocks that are flattened onto its line.
    Null,
}

/// What burns.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum FlameForm {
    /// Many tongues over coals.
    #[default]
    Fire,
    /// One still flame on a wick.
    Candle,
    /// Power round a whole body, in the authored frames of this style.
    /// `reach` is its size (0.55 as drawn), `flow_speed` its pace, `body_glow`
    /// how much of it is over the body, `rim_strength` how strong it is (below
    /// 1 it is a wash) and `embers` how much of its sparks.
    Aura(AuraStyle),
}

/// Shape and timing of the flames on one visible occurrence.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct IgnitionLook {
    pub palette: FlamePalette,
    /// The colour of an aura's sparks.
    pub spark: [f32; 3],
    pub direction: FlameDirection,
    pub reach: f32,
    /// Flame height in room units. It replaces `reach`, which is a share of
    /// the body's height and so changes with the art that burns.
    pub height: Option<f32>,
    /// The width of one tongue against its height.
    pub tongue: f32,
    /// How far the fire falls away from its middle to its ends: 0 is level,
    /// 1 a cone.
    pub crown: f32,
    pub embers: f32,
    pub form: FlameForm,
    /// How much a fire bed lights the room round it. For an aura, how much of
    /// its core colour shows: the light inside the corona, the highlights of
    /// the burst.
    pub light: f32,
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
        spark: [0.45, 0.95, 1.0],
        direction: FlameDirection::GravityUp,
        reach: 0.42,
        height: None,
        tongue: 0.74,
        crown: 0.0,
        embers: 1.0,
        form: FlameForm::Fire,
        light: 1.0,
        lean: 0.0,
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
        let palette_ok = [self.palette.edge, self.palette.middle, self.palette.core, self.spark]
            .into_iter()
            .flatten()
            .all(|value| (0.0..=1.0).contains(&value));
        let ranges = [
            ("reach", self.reach, 0.05..=0.6),
            ("height", self.height.unwrap_or(1.0), 1.0..=400.0),
            ("tongue", self.tongue, 0.2..=2.0),
            ("crown", self.crown, 0.0..=1.0),
            ("embers", self.embers, 0.0..=2.0),
            ("light", self.light, 0.0..=2.0),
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
    pub air_velocity: [f32; 2],
    #[serde(deserialize_with = "unique_map")]
    pub room_air_velocity: BTreeMap<String, [f32; 2]>,
    #[serde(deserialize_with = "unique_map")]
    pub looks: BTreeMap<String, IgnitionLook>,
    #[serde(deserialize_with = "unique_map")]
    pub characters: BTreeMap<String, IgnitionBinding>,
    #[serde(deserialize_with = "unique_map")]
    pub props: BTreeMap<String, IgnitionBinding>,
    #[serde(deserialize_with = "unique_map")]
    pub prop_placements: BTreeMap<String, IgnitionBinding>,
}

impl IgnitionLooks {
    /// How one placement of a prop burns: its own binding, or its kind's.
    pub fn prop_binding(&self, id: &str, kind: &str) -> Option<&IgnitionBinding> {
        self.prop_placements.get(id).or_else(|| self.props.get(kind))
    }

    pub fn resolve(&self, name: Option<&str>) -> Option<IgnitionLook> {
        let name = name.or(self.default.as_deref()).unwrap_or(DEFAULT_LOOK);
        self.looks.get(name).copied().or_else(|| match name {
            DEFAULT_LOOK => Some(IgnitionLook::FIRE),
            COLD_LOOK => Some(IgnitionLook::COLD_FIRE),
            _ => None,
        })
    }
}

/// An animation row that lights a character's fire.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BurnRow {
    pub row: String,
    /// The frame at which the fire starts to go out. `None`: the whole row.
    #[serde(default)]
    pub until: Option<usize>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct IgnitionBinding {
    pub look: Option<String>,
    pub intensity: f32,
    /// The animation rows of a character that light the fire, by name. Empty:
    /// it always burns.
    pub during: Vec<BurnRow>,
    pub regions: IgnitionRegions,
    /// Beds burn at the depth of their own art unless this says otherwise;
    /// other fire is drawn in front.
    pub depth: Option<FireDepth>,
    /// The prop's fire is laid but not lit until a scene lights it
    /// (`fire.light`).
    pub unlit: bool,
}

impl IgnitionBinding {
    /// Whether the body burns while it is drawn from `playing`, a row and its
    /// frame.
    pub fn burns_during(&self, playing: Option<(&str, usize)>) -> bool {
        self.during.is_empty()
            || playing.is_some_and(|(row, frame)| {
                self.during.iter().any(|lit| lit.row == row && lit.until.is_none_or(|until| frame < until))
            })
    }

    pub fn fire_depth(&self) -> FireDepth {
        self.depth.unwrap_or(match self.regions {
            IgnitionRegions::Beds(_) => FireDepth::Own,
            _ => FireDepth::Front,
        })
    }
}

impl Default for IgnitionBinding {
    fn default() -> Self {
        Self {
            look: None,
            intensity: 1.0,
            during: Vec::new(),
            regions: IgnitionRegions::Generic,
            depth: None,
            unlit: false,
        }
    }
}

fn unique_map<'de, D, T>(deserializer: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    use serde::de::{Error, MapAccess, Visitor};
    use std::{fmt, marker::PhantomData};

    struct Unique<T>(PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for Unique<T> {
        type Value = BTreeMap<String, T>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a map with unique names")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Self::Value, A::Error> {
            let mut result = BTreeMap::new();
            while let Some((name, value)) = entries.next_entry::<String, T>()? {
                match result.entry(name) {
                    std::collections::btree_map::Entry::Vacant(slot) => {
                        slot.insert(value);
                    }
                    std::collections::btree_map::Entry::Occupied(slot) => {
                        return Err(A::Error::custom(format!(
                            "Duplicate ignition name '{}'.",
                            slot.key()
                        )));
                    }
                }
            }
            Ok(result)
        }
    }

    deserializer.deserialize_map(Unique(PhantomData))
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
    for (scope, velocity) in std::iter::once(("default", &looks.air_velocity))
        .chain(looks.room_air_velocity.iter().map(|(room, velocity)| (room.as_str(), velocity)))
    {
        if !velocity.iter().all(|value| (-1200.0..=1200.0).contains(value)) {
            problems.push(format!("Ignition air velocity for '{scope}' must be between -1200 and 1200 on each axis."));
        }
    }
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
    for (subject, binding) in looks.characters.iter().chain(&looks.props).chain(&looks.prop_placements) {
        if !valid_intensity(binding.intensity) {
            problems.push(format!("Invalid 'intensity' for ignition on '{subject}'."));
        }
        if let Some(problem) = binding.regions.problem() {
            problems.push(format!("Ignition regions on '{subject}': {problem}"));
        }
        if let Some(name) = binding
            .look
            .as_ref()
            .filter(|name| looks.resolve(Some(name)).is_none())
        {
            problems.push(format!(
                "Unknown ignition look '{name}' in the binding for '{subject}'."
            ));
        }
    }
    for (character, binding) in &looks.characters {
        if matches!(binding.regions, IgnitionRegions::Beds(_)) {
            problems.push(format!("Character '{character}' moves in its picture, so it has no fire beds."));
        }
        if binding.unlit {
            problems.push(format!("Character '{character}' cannot be 'unlit': only a prop's fire is lit by a scene."));
        }
    }
    for (prop, binding) in looks.props.iter().chain(&looks.prop_placements) {
        if !binding.during.is_empty() {
            problems.push(format!("Prop '{prop}' plays no character row, so 'during' never lights it."));
        }
        if matches!(binding.regions, IgnitionRegions::Mixed { .. }) {
            problems.push(format!(
                "Prop '{prop}' has no rig tracks for mixed ignition."
            ));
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

impl IgnitionSource {
    pub fn priority(
        &self,
        intensity: f32,
        other: &Self,
        other_intensity: f32,
    ) -> std::cmp::Ordering {
        intensity
            .total_cmp(&other_intensity)
            .then_with(|| other.cmp(self))
    }
}

/// Desired inputs for one occurrence, at the presentation cut.
#[derive(Component, Clone, Debug, Default)]
pub struct IgnitionSources(
    BTreeMap<IgnitionSource, (std::borrow::Cow<'static, str>, IgnitionIntent)>,
);

impl IgnitionSources {
    /// Change one source. Invalid requests leave its previous input in place.
    pub fn set(&mut self, source: IgnitionSource, intent: IgnitionIntent) -> bool {
        self.set_named(source, "native", intent)
    }

    pub fn set_named(
        &mut self,
        source: IgnitionSource,
        name: impl Into<std::borrow::Cow<'static, str>>,
        intent: IgnitionIntent,
    ) -> bool {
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
        self.0.insert(source, (name.into(), intent));
        true
    }

    pub fn winner(&self) -> Option<(&IgnitionSource, IgnitionIntent)> {
        self.named_winner()
            .map(|(source, _, intent)| (source, intent))
    }

    pub fn named_winner(&self) -> Option<(&IgnitionSource, &str, IgnitionIntent)> {
        self.0
            .iter()
            .max_by(|(left, (_, a)), (right, (_, b))| {
                left.priority(a.intensity, right, b.intensity)
            })
            .map(|(source, (name, intent))| (source, name.as_ref(), *intent))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_lights_a_character_until_its_frame() {
        let lit = |until| IgnitionBinding {
            during: vec![BurnRow { row: "dash".into(), until }],
            ..Default::default()
        };
        assert!(IgnitionBinding::default().burns_during(None), "with no rows it always burns");
        assert!(lit(None).burns_during(Some(("dash", 16))));
        assert!(!lit(None).burns_during(Some(("idle", 0))) && !lit(None).burns_during(None));
        assert!(lit(Some(11)).burns_during(Some(("dash", 10))) && !lit(Some(11)).burns_during(Some(("dash", 11))));
    }
}
