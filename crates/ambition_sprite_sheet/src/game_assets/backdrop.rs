//! Select and share the source images of a room backdrop.

use super::{load_sheet_image, parallax_layer_asset_id, ParallaxLayerAsset, ParallaxTheme, RoomThemes};
use ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog;
use ambition_persistence::settings::VisualQualityBudget;
use ambition_platformer2d_core::room_metadata::{BackdropLayers, RoomMetadata};
use bevy::prelude::*;
use bevy::platform::collections::HashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A recipe refers to source art, not to another recipe. The base supplies
/// each slot that has no override. No new images belong to a recipe.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackdropRecipe {
    pub base: String,
    #[serde(default)]
    pub layers: BackdropLayers,
    /// Layer overrides from the library's separate variant file.
    #[serde(skip)]
    variants: Vec<BackdropLayers>,
    #[serde(default)]
    pub spatial: BTreeMap<String, BackdropPlacement>,
    /// Layers at infinity: drawn from the view, with no parallax, so what is
    /// painted on them (a sky, a planet, a moon) keeps its place and size on
    /// screen however the camera moves.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub at_infinity: BTreeSet<String>,
}

/// Room-center coordinates in render units. Positive Y points up.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackdropPlacement {
    pub center: [f32; 2],
    pub extent: [f32; 2],
    /// Positive depth puts the card behind the play plane.
    pub depth: f32,
}

fn source_name(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}

impl BackdropRecipe {
    fn variant(&self, index: Option<&str>) -> Option<&BackdropLayers> {
        let digits = index.filter(|digits| !digits.is_empty() && !self.variants.is_empty())?;
        let count = self.variants.len();
        let index = digits.bytes().try_fold(0, |index, digit| {
            digit.is_ascii_digit().then(|| (index * 10 + usize::from(digit - b'0')) % count)
        })?;
        self.variants.get(index)
    }

    pub(super) fn validate(&self, key: &str) -> Result<(), String> {
        if !source_name(key) || key == "none" || !source_name(&self.base) || self.base == "none" {
            return Err(format!("Invalid backdrop recipe {key:?}"));
        }
        for (i, layers) in std::iter::once(&self.layers).chain(&self.variants).enumerate() {
            for &slot in ParallaxLayerAsset::STACK {
                if let Some(source) = override_for(layers, slot) {
                    if !source_name(source) {
                        let field = if i == 0 { "layers".into() } else { format!("variants[{}]", i - 1) };
                        return Err(format!("Invalid source {source:?} for {key:?}.{field}.{}", slot.key()));
                    }
                }
            }
        }
        for slot in &self.at_infinity {
            if !ParallaxLayerAsset::STACK.iter().any(|layer| layer.key() == slot) || self.spatial.contains_key(slot) {
                return Err(format!("Invalid layer at infinity for backdrop {key:?}.{slot}"));
            }
        }
        for (slot, place) in &self.spatial {
            if !ParallaxLayerAsset::STACK.iter().any(|layer| layer.key() == slot)
                || !place.center.iter().all(|value| value.is_finite())
                || !place.extent.iter().all(|value| value.is_finite() && *value > 0.0)
                || !place.depth.is_finite()
            {
                return Err(format!("Invalid spatial placement for backdrop {key:?}.{slot}"));
            }
        }
        Ok(())
    }
}

fn override_for(layers: &BackdropLayers, slot: ParallaxLayerAsset) -> Option<&str> {
    use ParallaxLayerAsset::*;
    match slot {
        Sky => layers.sky.as_deref(),
        FarBackplate => layers.far_backplate.as_deref(),
        NearBackground => layers.near_background.as_deref(),
        ForegroundAtmosphere => layers.foreground_atmosphere.as_deref(),
        Foreground => layers.foreground.as_deref(),
        Flat => None,
    }
    .map(str::trim).filter(|value| !value.is_empty())
}

/// The resolved source for each slot. Two rooms with the same selection
/// share the same image handles, irrespective of their recipe names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BackdropComposition {
    stack: [Option<ParallaxTheme>; 5],
    flat: Option<ParallaxTheme>,
}

impl BackdropComposition {
    pub fn from_theme(theme: ParallaxTheme) -> Self {
        Self { stack: [Some(theme); 5], flat: Some(theme) }
    }

    fn resolve(theme: ParallaxTheme, recipe: Option<&BackdropRecipe>, variant: Option<&BackdropLayers>, overrides: &BackdropLayers) -> Self {
        let base = recipe.and_then(|recipe| ParallaxTheme::from_key(&recipe.base)).unwrap_or(theme);
        let mut composition = Self::from_theme(base);
        for (i, &slot) in ParallaxLayerAsset::STACK.iter().enumerate() {
            let source = override_for(overrides, slot)
                .or_else(|| variant.and_then(|layers| override_for(layers, slot)))
                .or_else(|| recipe.and_then(|recipe| override_for(&recipe.layers, slot)));
            if let Some(source) = source {
                composition.stack[i] = if source == "none" { None } else { ParallaxTheme::from_key(source) };
            }
        }
        // The base flat image is valid only for the unmodified stack.
        if composition.stack != [Some(base); 5] {
            composition.flat = None;
        }
        composition
    }

    /// Source ids for the cache, and for residency and authoring tools.
    pub fn source_layers(self) -> impl Iterator<Item = (ParallaxTheme, ParallaxLayerAsset)> {
        let flat = self.flat.map(|source| (source, ParallaxLayerAsset::Flat));
        ParallaxLayerAsset::STACK.iter().copied().zip(self.stack)
            .filter_map(|(slot, source)| source.map(|source| (source, slot)))
            .chain(flat)
    }

    pub fn has_flat(self) -> bool { self.flat.is_some() }

    fn requested(self, flat: bool) -> impl Iterator<Item = (ParallaxTheme, ParallaxLayerAsset)> {
        self.source_layers().filter(move |&(_, slot)| {
            if flat && self.has_flat() {
                slot == ParallaxLayerAsset::Flat
            } else if flat {
                slot != ParallaxLayerAsset::Flat && slot != ParallaxLayerAsset::Foreground
            } else {
                slot != ParallaxLayerAsset::Flat
            }
        })
    }
}

impl RoomThemes {
    pub(crate) fn set_backdrop_variants(&mut self, variants: BTreeMap<String, Vec<BackdropLayers>>) -> Result<(), String> {
        for (key, variants) in variants {
            let recipe = self.backdrops.get_mut(&key)
                .ok_or_else(|| format!("Backdrop variants for {key:?} require a recipe of the same name"))?;
            recipe.variants = variants;
            recipe.validate(&key)?;
        }
        Ok(())
    }

    /// Whether the backdrop draws `layer` at infinity ([`BackdropRecipe::at_infinity`]).
    pub fn backdrop_at_infinity(&self, theme: ParallaxTheme, layer: ParallaxLayerAsset) -> bool {
        self.backdrops.get(theme.key()).is_some_and(|recipe| recipe.at_infinity.contains(layer.key()))
    }

    pub fn backdrop_placement(&self, theme: ParallaxTheme, layer: ParallaxLayerAsset) -> Option<BackdropPlacement> {
        self.backdrops.get(theme.key())?.spatial.get(layer.key()).copied()
    }

    /// Resolve both states of a room. Explicit room overrides apply to each.
    /// If either state needs a stack at low quality, both use stacks.
    pub fn backdrops_for_room(&self, metadata: &RoomMetadata) -> Vec<(ParallaxTheme, BackdropComposition)> {
        let theme = ParallaxTheme::backdrop_of_room(metadata);
        let profile = &metadata.visual_profile;
        let mut result: Vec<_> = std::iter::once(theme).chain(self.alternate(theme)).map(|theme| {
            let recipe = self.backdrops.get(theme.key());
            let variant = recipe.and_then(|recipe| recipe.variant(profile.backdrop_variant_index.as_deref()));
            (theme, BackdropComposition::resolve(theme, recipe, variant, &profile.backdrop_layers))
        }).collect();
        if result.iter().any(|(_, composition)| !composition.has_flat()) {
            for (_, composition) in &mut result { composition.flat = None; }
        }
        result
    }

    /// Include each variant's images in the authored room's asset scope.
    pub fn backdrop_source_paths(&self, metadata: &RoomMetadata) -> BTreeSet<String> {
        let mut paths = BTreeSet::new();
        for (theme, selected) in self.backdrops_for_room(metadata) {
            paths.extend(selected.source_layers().map(|(source, layer)| layer.relative_path(source)));
            if let Some(recipe) = self.backdrops.get(theme.key()) {
                for variant in &recipe.variants {
                    let composition = BackdropComposition::resolve(theme, Some(recipe), Some(variant), &metadata.visual_profile.backdrop_layers);
                    paths.extend(composition.source_layers().map(|(source, layer)| layer.relative_path(source)));
                }
            }
        }
        paths
    }
}

/// Images bound to the depth slots of one backdrop.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParallaxThemeLayers(Arc<HashMap<ParallaxLayerAsset, Handle<Image>>>);

impl ParallaxThemeLayers {
    pub fn get(&self, layer: ParallaxLayerAsset) -> Option<&Handle<Image>> { self.0.get(&layer) }
    pub fn images(&self) -> impl Iterator<Item = &Handle<Image>> { self.0.values() }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct BackgroundRequest {
    variant: Option<&'static str>,
    prefer_scaled: bool,
    flat: bool,
}

impl BackgroundRequest {
    fn from_quality(quality: Option<&VisualQualityBudget>) -> Self {
        Self {
            variant: quality.and_then(|q| q.backgrounds.resolution_scale.asset_id_suffix()),
            prefer_scaled: quality.is_some_and(|q| q.backgrounds.prefer_scaled_variants),
            flat: quality.is_some_and(|q| !q.parallax.enabled),
        }
    }
}

/// Cache each source once per quality. None records an attempted missing
/// image. Compositions hold references to these images, not pixel copies.
#[derive(Default, Clone)]
pub struct ParallaxLayerSet {
    request: Option<BackgroundRequest>,
    sources: HashMap<(ParallaxTheme, ParallaxLayerAsset), Option<Handle<Image>>>,
    compositions: HashMap<BackdropComposition, ParallaxThemeLayers>,
}

impl ParallaxLayerSet {
    pub fn get(&self, theme: ParallaxTheme, layer: ParallaxLayerAsset) -> Option<&Handle<Image>> {
        self.sources.get(&(theme, layer))?.as_ref()
    }

    /// Whether `image` is a layer of a resident backdrop.
    pub fn holds(&self, image: bevy::asset::AssetId<Image>) -> bool {
        self.sources.values().flatten().any(|layer| layer.id() == image)
    }

    pub fn requested_layers(&self, theme: ParallaxTheme, quality: Option<&VisualQualityBudget>) -> Option<&ParallaxThemeLayers> {
        self.requested_composition(BackdropComposition::from_theme(theme), quality)
    }

    pub fn requested_composition(&self, composition: BackdropComposition, quality: Option<&VisualQualityBudget>) -> Option<&ParallaxThemeLayers> {
        self.compositions.get(&composition).filter(|_| self.request == Some(BackgroundRequest::from_quality(quality)))
    }

    pub fn loaded_composition(&self, composition: BackdropComposition) -> Option<&ParallaxThemeLayers> {
        self.compositions.get(&composition)
    }

    pub fn ensure_theme_loaded(&mut self, catalog: &Platformer2dAssetCatalog, asset_server: &AssetServer,
        theme: ParallaxTheme, quality: Option<&VisualQualityBudget>) -> usize {
        self.ensure_composition_loaded(catalog, asset_server, BackdropComposition::from_theme(theme), quality)
    }

    pub fn ensure_composition_loaded(&mut self, catalog: &Platformer2dAssetCatalog, asset_server: &AssetServer,
        composition: BackdropComposition, quality: Option<&VisualQualityBudget>) -> usize {
        let request = BackgroundRequest::from_quality(quality);
        if self.request != Some(request) {
            self.sources.clear();
            self.compositions.clear();
            self.request = Some(request);
        }
        if self.compositions.contains_key(&composition) { return 0; }
        let mut added = 0;
        let mut layers = HashMap::new();
        for (source, slot) in composition.requested(request.flat) {
            let handle = self.sources.entry((source, slot)).or_insert_with(|| {
                let id = parallax_layer_asset_id(source, slot);
                let path = catalog.try_quality_path_for_load(&id, request.variant, request.prefer_scaled)?;
                added += 1;
                Some(load_sheet_image(None, asset_server, "parallax", path))
            });
            if let Some(handle) = handle {
                layers.insert(slot, handle.clone());
            }
        }
        self.compositions.insert(composition, ParallaxThemeLayers(Arc::new(layers)));
        added
    }

    /// Remove selections that refer to retired sources, then drop the source
    /// handles. A presented room can hold its old handles until replacement.
    pub fn retain_themes(&mut self, keep: impl Fn(ParallaxTheme) -> bool) -> usize {
        let before = self.len();
        self.compositions.retain(|composition, _| composition.source_layers().all(|(source, _)| keep(source)));
        self.sources.retain(|(source, _), _| keep(*source));
        before - self.len()
    }

    pub fn resident_themes(&self) -> Vec<ParallaxTheme> {
        self.sources.iter().filter_map(|((source, _), handle)| handle.as_ref().map(|_| *source))
            .collect::<BTreeSet<_>>().into_iter().collect()
    }

    pub fn len(&self) -> usize { self.sources.values().filter(|handle| handle.is_some()).count() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ParallaxLayerAsset::*;

    #[test]
    fn a_recipe_and_room_overrides_resolve_without_copying_art() {
        let themes: RoomThemes = serde_json::from_str(r#"{"backdrops":{"grove":{"base":"forest","layers":{"near_background":"bamboo","foreground":"none"}}}}"#).unwrap();
        let mut metadata = RoomMetadata::default();
        metadata.visual_profile.parallax_theme = Some("forest".into());
        metadata.visual_profile.backdrop = Some("grove".into());
        metadata.visual_profile.backdrop_layers.sky = Some("dusk".into());
        let (_, composition) = themes.backdrops_for_room(&metadata)[0];
        let key = |name| ParallaxTheme::new(name);
        assert_eq!(composition.source_layers().collect::<Vec<_>>(), vec![
            (key("dusk"), Sky), (key("forest"), FarBackplate),
            (key("bamboo"), NearBackground), (key("forest"), ForegroundAtmosphere),
        ]);
        assert!(!composition.has_flat());
        assert_eq!(composition.requested(true).count(), 4);
        assert_eq!(ParallaxTheme::named_by_room_metadata(&metadata), Some(key("forest")));
    }

    #[test]
    fn only_a_matching_unmodified_stack_can_use_the_flat_picture() {
        let theme = ParallaxTheme::new("forest");
        let legacy = BackdropComposition::from_theme(theme);
        assert_eq!(legacy.requested(true).collect::<Vec<_>>(), vec![(theme, Flat)]);
        assert_eq!(legacy.requested(false).count(), 5);
        let overrides = BackdropLayers { foreground: Some("none".into()), ..Default::default() };
        let mixed = BackdropComposition::resolve(theme, None, None, &overrides);
        assert_eq!(mixed.requested(true).count(), 4);
        assert!(mixed.requested(true).all(|(_, slot)| slot != Flat && slot != Foreground));
    }

    #[test]
    fn authored_variants_wrap_and_preserve_room_overrides() {
        let mut themes: RoomThemes = serde_json::from_str(r#"{
            "backdrops": {"grove": {
                "base": "forest",
                "layers": {"near_background": "bamboo"}
            }}
        }"#).unwrap();
        themes.set_backdrop_variants(serde_json::from_str(r#"{
            "grove": [{}, {"sky": "dusk", "foreground": "branches"}]
        }"#).unwrap()).unwrap();
        let mut room = RoomMetadata::default();
        room.visual_profile.backdrop = Some("grove".into());
        room.visual_profile.backdrop_layers.foreground = Some("none".into());
        let dusk = Sky.relative_path(ParallaxTheme::new("dusk"));
        let selected = |room: &RoomMetadata| themes.backdrops_for_room(room)[0].1
            .source_layers().map(|(source, layer)| layer.relative_path(source)).collect::<BTreeSet<_>>();

        assert!(!selected(&room).contains(&dusk));
        assert!(themes.backdrop_source_paths(&room).contains(&dusk));

        room.visual_profile.backdrop_variant_index = Some(format!("{}1", "2".repeat(4095)));
        let distant = selected(&room);
        assert!(distant.contains(&dusk));
        assert!(distant.contains(&NearBackground.relative_path(ParallaxTheme::new("bamboo"))));
        assert!(!distant.contains(&Foreground.relative_path(ParallaxTheme::new("branches"))));

        room.visual_profile.backdrop_variant_index = Some("1".into());
        assert_eq!(selected(&room), distant);
        room.visual_profile.backdrop_variant_index = Some("-1".into());
        assert!(!selected(&room).contains(&dusk));
    }
}
