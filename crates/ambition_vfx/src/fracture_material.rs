//! Authored response profiles for fracture effects.

use std::collections::BTreeMap;

use crate::fracture_pattern::FracturePattern;

use ambition_entity_catalog::placements::{FractureProfileId, FractureStyle};
use ambition_sfx::{SfxId, ids};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FragmentTuning {
    pub dust: (u8, u8, u8),
    pub bounce: f32,
    pub spin: f32,
    pub drive: f32,
    pub drag: f32,
    pub gravity_scale: f32,
    pub dust_count: u32,
    pub chip_count: u32,
    /// For a cut through separate authored parts (grass): the fraction of the
    /// source's height, from its roots, left standing. A cut then mows the
    /// whole tuft at that height wherever the blade met it. `0` cuts at the
    /// contact.
    pub stubble: f32,
    /// How much a piece drifts like a leaf as it falls: tossed up from a cut,
    /// sliding from side to side and rocking. `0` falls as a rigid shard.
    pub flutter: f32,
    /// When positive, pieces drift without collision and shrink to zero in
    /// this many seconds. Zero selects normal physical debris.
    pub dissolve_seconds: f32,
}

impl Default for FragmentTuning {
    fn default() -> Self {
        Self { dust: (166, 160, 148), bounce: 0.22, spin: 5.0, drive: 1.0, drag: 0.15, gravity_scale: 1.0, dust_count: 8, chip_count: 3, stubble: 0.0, flutter: 0.0, dissolve_seconds: 0.0 }
    }
}

impl FragmentTuning {
    pub fn dust_color(self) -> [f32; 4] {
        let (r, g, b) = self.dust;
        [f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 0.63]
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FractureProfile {
    tuning: FragmentTuning,
    light: Option<String>,
    heavy: Option<String>,
    destroyed: Option<String>,
    cut: Option<String>,
    landing: Option<String>,
    #[serde(default)]
    destroyed_alternates: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ResolvedFractureMaterial {
    pub tuning: FragmentTuning,
    pub light: Option<SfxId>,
    pub heavy: Option<SfxId>,
    pub destroyed: Option<SfxId>,
    pub cut: Option<SfxId>,
    pub landing: Option<SfxId>,
}

impl FractureProfile {
    fn resolve(&self, sound_seed: u64) -> ResolvedFractureMaterial {
        let variant = (sound_seed % (self.destroyed_alternates.len() as u64 + 1)) as usize;
        let destroyed = variant.checked_sub(1)
            .and_then(|index| self.destroyed_alternates.get(index)).or(self.destroyed.as_ref());
        ResolvedFractureMaterial {
            tuning: self.tuning,
            light: self.light.as_deref().map(SfxId::new),
            heavy: self.heavy.as_deref().map(SfxId::new),
            destroyed: destroyed.map(|name| SfxId::new(name)),
            cut: self.cut.as_deref().map(SfxId::new),
            landing: self.landing.as_deref().map(SfxId::new),
        }
    }
}

/// The profiles and look defaults installed by a room's provider.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FractureMaterials {
    profiles: BTreeMap<FractureProfileId, FractureProfile>,
    #[serde(default)]
    look_defaults: BTreeMap<String, FractureProfileId>,
    #[serde(default)]
    look_styles: BTreeMap<String, FractureStyle>,
    #[serde(default)]
    look_patterns: BTreeMap<String, FracturePattern>,
}

pub const SCHEMA: &str = "fracture_materials";

impl FractureMaterials {
    pub fn has_profile(&self, profile: &FractureProfileId) -> bool {
        self.profiles.contains_key(profile)
    }

    pub fn pattern_for_look(&self, look: Option<&str>) -> Option<&FracturePattern> {
        self.look_patterns.get(look?)
    }

    pub fn style_for_look(&self, look: Option<&str>) -> Option<FractureStyle> {
        self.look_styles.get(look?).copied()
    }

    pub fn resolve(
        &self,
        profile: Option<&FractureProfileId>,
        look: Option<&str>,
        sound_seed: u64,
    ) -> Option<ResolvedFractureMaterial> {
        let profile = profile.or_else(|| self.look_defaults.get(look?))?;
        self.profiles.get(profile).map(|profile| profile.resolve(sound_seed))
    }
}

pub fn problems(materials: &FractureMaterials) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, row) in &materials.profiles {
        if !id.is_valid() {
            problems.push(format!("Invalid fracture profile ID '{}'.", id.as_str()));
        }
        if !(0.0..=1.0).contains(&row.tuning.bounce) || !(0.0..=20.0).contains(&row.tuning.spin) {
            problems.push(format!("Fracture profile '{}' has bounce or spin outside its range.", id.as_str()));
        }
        if !(0.0..=2.0).contains(&row.tuning.drive) || !(0.0..=8.0).contains(&row.tuning.drag)
            || !(0.0..=2.0).contains(&row.tuning.gravity_scale) || row.tuning.dust_count > 20 || row.tuning.chip_count > 12
        {
            problems.push(format!("Fracture profile '{}' has invalid drive, drag, gravity scale, or particle counts.", id.as_str()));
        }
        if !(0.0..=0.8).contains(&row.tuning.stubble) || !(0.0..=3.0).contains(&row.tuning.flutter) {
            problems.push(format!("Fracture profile '{}' has stubble outside 0..0.8 or flutter outside 0..3.", id.as_str()));
        }
        if !(0.0..=3.0).contains(&row.tuning.dissolve_seconds) {
            problems.push(format!("Fracture profile '{}' has dissolve_seconds outside 0..3.", id.as_str()));
        }
        for cue in [&row.light, &row.heavy, &row.destroyed, &row.cut, &row.landing].into_iter().flatten()
            .chain(&row.destroyed_alternates)
        {
            if cue.is_empty() || cue.len() > 128 || cue.bytes().any(|b| {
                !(b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
            }) {
                problems.push(format!("Fracture profile '{}' has invalid sound ID '{cue}'.", id.as_str()));
            }
        }
    }
    for (look, profile) in &materials.look_defaults {
        if look.is_empty() || !materials.profiles.contains_key(profile) {
            problems.push(format!("Look '{look}' names unknown fracture profile '{}'.", profile.as_str()));
        }
    }
    if materials.look_styles.keys().any(|look| look.is_empty()) {
        problems.push("A fracture style requires a look ID.".into());
    }
    for (look, style) in &materials.look_styles {
        if *style == FractureStyle::AuthoredCuts
            && !materials.look_patterns.get(look).is_some_and(FracturePattern::has_cuts)
        {
            problems.push(format!("Look '{look}' requires authored fracture cuts."));
        }
    }
    for (look, pattern) in &materials.look_patterns {
        if look.is_empty() {
            problems.push("A fracture pattern requires a look ID.".into());
        } else if let Err(error) = pattern.problems() {
            problems.push(format!("Fracture pattern for '{look}'. {error}"));
        }
    }
    problems
}

pub const DEFAULT_DESTROYED: SfxId = ids::HIT_IMPACT_HEAVY;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dissolve_is_opt_in_and_validated() {
        assert_eq!(FragmentTuning::default().dissolve_seconds, 0.0);
        let materials = FractureMaterials {
            profiles: BTreeMap::from([(FractureProfileId("cellular".into()), FractureProfile {
                tuning: FragmentTuning { dissolve_seconds: 0.85, ..Default::default() },
                light: None, heavy: None, destroyed: None, cut: None, landing: None,
                destroyed_alternates: Vec::new(),
            })]),
            ..Default::default()
        };
        assert!(problems(&materials).is_empty());
        let mut invalid = materials;
        invalid.profiles.values_mut().next().unwrap().tuning.dissolve_seconds = -0.1;
        assert!(problems(&invalid).iter().any(|problem| problem.contains("dissolve_seconds")));
    }
}
