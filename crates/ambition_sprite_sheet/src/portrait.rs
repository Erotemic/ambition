//! Runtime vocabulary for separately published dialogue portrait sheets.
//!
//! Portrait sheets are presentation products, not gameplay animation sheets:
//! they have named clips, a required default clip, and no collision or actor
//! geometry. The tool that produced the raster is outside this schema.

use bevy::prelude::Rect;
use serde::{Deserialize, Serialize};
use bevy::platform::collections::HashMap;
use std::collections::BTreeMap;
use tracing::{info, warn};

/// The clip that holds a character's face alone, square.
pub const FACE_CLIP: &str = "face";

/// One rectangular portrait frame within the portrait image page.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PortraitFrameRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl From<PortraitFrameRect> for Rect {
    /// The sub-rectangle an `ImageNode` draws. Use this instead of a
    /// hand-written conversion, which can be off by a width.
    fn from(frame: PortraitFrameRect) -> Self {
        Rect::new(
            frame.x as f32,
            frame.y as f32,
            (frame.x + frame.w) as f32,
            (frame.y + frame.h) as f32,
        )
    }
}

/// Named static or animated portrait clip.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PortraitClipRecord {
    /// Milliseconds per frame. Static one-frame clips normally use zero.
    #[serde(default)]
    pub duration_ms: u32,
    /// Whether playback wraps after the final frame.
    #[serde(default)]
    pub looping: bool,
    pub frames: Vec<PortraitFrameRect>,
}

/// Manifest emitted next to `<target>_portraits.png`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PortraitSheetManifest {
    pub target: String,
    pub image: String,
    pub frame_width: u32,
    pub frame_height: u32,
    pub default_clip: String,
    /// The clip a still consumer draws, if this target names one.
    ///
    /// `default_clip` is the clip that plays; for a looping idle its first frame
    /// is wherever the loop starts. Empty means no separate still, and a still
    /// request uses `default_clip`'s first frame.
    #[serde(default)]
    pub still_clip: String,
    pub clips: BTreeMap<String, PortraitClipRecord>,
}

impl PortraitSheetManifest {
    /// Validate the structural contract shared by authoring and runtime code.
    pub fn validate(&self) -> Result<(), String> {
        if self.target.trim().is_empty() {
            return Err("portrait manifest target is empty".to_string());
        }
        if self.image.trim().is_empty() {
            return Err(format!(
                "portrait manifest '{}' has an empty image path",
                self.target
            ));
        }
        if self.frame_width == 0 || self.frame_height == 0 {
            return Err(format!(
                "portrait manifest '{}' has a zero-sized logical frame",
                self.target
            ));
        }
        let Some(default) = self.clips.get(&self.default_clip) else {
            return Err(format!(
                "portrait manifest '{}' default clip '{}' is missing",
                self.target, self.default_clip
            ));
        };
        if default.frames.is_empty() {
            return Err(format!(
                "portrait manifest '{}' default clip '{}' has no frames",
                self.target, self.default_clip
            ));
        }
        if !self.still_clip.trim().is_empty() && !self.clips.contains_key(&self.still_clip) {
            return Err(format!(
                "portrait manifest '{}' still clip '{}' is missing",
                self.target, self.still_clip
            ));
        }
        for (name, clip) in &self.clips {
            if name.trim().is_empty() {
                return Err(format!(
                    "portrait manifest '{}' has an empty clip name",
                    self.target
                ));
            }
            if clip.frames.is_empty() {
                return Err(format!(
                    "portrait manifest '{}' clip '{}' has no frames",
                    self.target, name
                ));
            }
            if clip.frames.len() > 1 && clip.duration_ms == 0 {
                return Err(format!(
                    "portrait manifest '{}' animated clip '{}' has zero duration",
                    self.target, name
                ));
            }
            if let Some(frame) = clip
                .frames
                .iter()
                .find(|frame| frame.w == 0 || frame.h == 0)
            {
                return Err(format!(
                    "portrait manifest '{}' clip '{}' has a zero-sized frame at ({}, {})",
                    self.target, name, frame.x, frame.y
                ));
            }
        }
        Ok(())
    }
}

/// Runtime index of baked portrait manifests, keyed by the same asset-relative
/// manifest path stored in character-catalog rows.
#[derive(Clone, Debug, Default)]
pub struct PortraitSheetRegistry {
    manifests: HashMap<String, PortraitSheetManifest>,
    /// `target` → the manifest path it is indexed under. A second map, not a
    /// second copy: the manifest is owned once.
    by_target: BTreeMap<String, String>,
    path_aliases: HashMap<String, String>,
    target_aliases: HashMap<String, String>,
}

impl PortraitSheetRegistry {
    pub fn from_baked_table<T: AsRef<str> + Sync>(table: &[(&str, T)]) -> Self {
        let (registry, failed) = Self::indexed(table);
        for (asset_path, error) in failed {
            warn!("PortraitSheetRegistry: failed to parse baked {asset_path}: {error}");
        }
        registry
    }

    /// Parse and index every manifest once: the registry of those that
    /// parsed, and each one that did not, with its error.
    fn indexed<T: AsRef<str> + Sync>(table: &[(&str, T)]) -> (Self, Vec<(String, String)>) {
        let mut registry = Self::default();
        let mut failed = Vec::new();
        let mut loaded = 0usize;
        let parsed = crate::parallel_map(table, |(_, text)| parse_portrait_manifest(text.as_ref()));
        for ((asset_path, _), parsed) in table.iter().zip(parsed) {
            match parsed {
                Ok(manifest) => {
                    let path = normalize_manifest_path(asset_path);
                    let target = if path.contains("://") {
                        crate::library::image_in(&path, manifest.target.trim())
                    } else { manifest.target.trim().to_string() };
                    // A quality tier's manifest is the same target's cheaper
                    // product, found by its path (`tier_portrait`), not a
                    // second claim on the target.
                    if !target.is_empty() && tier_dir_of(&path).is_none() {
                        // Refused, not last-writer-wins, like
                        // `AuthoredSheets::insert_ron`.
                        if let Some(existing) = registry.by_target.get(&target) {
                            warn!(
                                "PortraitSheetRegistry: target '{target}' is claimed by \
                                 both '{existing}' and '{path}'; keeping '{existing}'"
                            );
                        } else {
                            registry.by_target.insert(target, path.clone());
                        }
                    }
                    registry.manifests.insert(path, manifest);
                    loaded += 1;
                }
                Err(error) => failed.push(((*asset_path).to_owned(), error)),
            }
        }
        registry.path_aliases = crate::library_aliases(registry.manifests.keys().map(String::as_str));
        registry.target_aliases = crate::library_aliases(registry.by_target.keys().map(String::as_str));
        info!("PortraitSheetRegistry: loaded {loaded} baked portrait manifests");
        (registry, failed)
    }

    /// [`Self::from_baked_table`], or each manifest that does not parse,
    /// with its error.
    pub(crate) fn checked<T: AsRef<str> + Sync>(table: &[(&str, T)]) -> Result<Self, Vec<(String, String)>> {
        let (registry, failed) = Self::indexed(table);
        if failed.is_empty() { Ok(registry) } else { Err(failed) }
    }

    pub fn get(&self, manifest_path: &str) -> Option<&PortraitSheetManifest> {
        let path = normalize_manifest_path(manifest_path);
        self.manifests.get(self.path_aliases.get(&path).unwrap_or(&path))
    }

    /// A portrait target's manifest, and its path.
    ///
    /// The manifest's `image` field is a bare filename
    /// (`"alice_portraits.png"`), but loaders use asset-relative paths
    /// (`"sprites/full/alice_portraits.png"`). Without the path, the caller gets a
    /// filename that resolves to nothing (see `declared_art_resolves.rs`).
    pub fn manifest_for_target(&self, target: &str) -> Option<(&str, &PortraitSheetManifest)> {
        let target = self.target_aliases.get(target.trim()).map_or(target.trim(), String::as_str);
        let path = self.by_target.get(target)?;
        Some((path.as_str(), self.manifests.get(path)?))
    }

    /// Every portrait target this registry can name, in stable order.
    /// `BTreeMap`, so a "did you mean" list is the same on every machine.
    pub fn available_targets(&self) -> impl Iterator<Item = &str> {
        self.by_target.keys().chain(self.target_aliases.keys()).map(String::as_str).collect::<std::collections::BTreeSet<_>>().into_iter()
    }

    /// One frame to draw, for a consumer that wants a still portrait.
    ///
    /// The caller says whether it wants a still or an animation. Selection
    /// order: requested key, the catalog's still override, the manifest's
    /// `still_clip`, its `default_clip`, then `default`. The chosen clip's first
    /// frame is the still. A target that wants a different still names one.
    pub fn resolve_still(
        &self,
        manifest_path: &str,
        requested: Option<&str>,
        catalog_still: Option<&str>,
    ) -> Option<(&str, PortraitFrameRect)> {
        let manifest = self.get(manifest_path)?;
        let (name, clip) = select_clip(
            manifest,
            [
                requested,
                catalog_still,
                Some(manifest.still_clip.as_str()),
                Some(manifest.default_clip.as_str()),
                Some("default"),
            ],
        )?;
        Some((name, *clip.frames.first()?))
    }

    /// The face alone, for a small square: a select-screen cell or a match
    /// panel. A sheet that publishes no [`FACE_CLIP`] gives the top square of
    /// its still.
    pub fn resolve_face(&self, manifest_path: &str, catalog_still: Option<&str>) -> Option<PortraitFrameRect> {
        let (name, frame) = self.resolve_still(manifest_path, Some(FACE_CLIP), catalog_still)?;
        if name == FACE_CLIP {
            return Some(frame);
        }
        let side = frame.w.min(frame.h);
        Some(PortraitFrameRect { x: frame.x + (frame.w - side) / 2, y: frame.y, w: side, h: side })
    }

    /// A clip to play, for a consumer that animates.
    ///
    /// Selection order: requested key, the catalog's declared default, the
    /// manifest default, then `default`. A one-frame clip is returned unchanged:
    /// a held still is a valid animation for a character with no motion.
    pub fn resolve_animated<'a>(
        &'a self,
        manifest_path: &str,
        requested: Option<&str>,
        catalog_default: Option<&str>,
    ) -> Option<(&'a str, &'a PortraitClipRecord)> {
        let manifest = self.get(manifest_path)?;
        select_clip(
            manifest,
            [
                requested,
                catalog_default,
                Some(manifest.default_clip.as_str()),
                Some("default"),
                None,
            ],
        )
    }

    /// The portrait product that `scale` loads: the manifest and the image of
    /// that quality tier (`sprites/half/x_portraits.ron` for
    /// `sprites/full/x_portraits.ron`). Q84: each tier publishes a portrait sized
    /// from the dialogue box, so it is the cheaper product that still fills
    /// the box.
    ///
    /// `None` for `Full`, for a path outside `sprites/`, and when the tier did
    /// not publish this portrait; the caller then draws the full product, as a
    /// character sheet does when its tier is missing.
    pub fn tier_portrait(
        &self,
        manifest_path: &str,
        image_path: &str,
        scale: ambition_persistence::settings::TextureResolutionScale,
    ) -> Option<(String, String)> {
        let suffix = scale.asset_id_suffix()?;
        let (tier_dir, _) = crate::sprite_tree::TIERS.iter().find(|(_, marker)| *marker == suffix)?;
        let in_tier = |path: &str| {
            let normalized = normalize_manifest_path(path);
            let (prefix, logical) = normalized.split_once("://").and_then(|(_, rest)| rest.split_once('/'))
                .map_or((String::new(), normalized.as_str()), |(library, logical)| (format!("content://{library}/"), logical));
            logical.strip_prefix("sprites/full/").map(|rest| format!("{prefix}{tier_dir}/{rest}"))
        };
        let manifest = in_tier(manifest_path)?;
        self.manifests.contains_key(&manifest).then_some((manifest, in_tier(image_path)?))
    }

    pub fn len(&self) -> usize {
        self.manifests.len()
    }

    pub fn is_empty(&self) -> bool {
        self.manifests.is_empty()
    }
}

/// First candidate naming a clip this manifest actually carries, with its key.
///
/// Blank candidates are skipped: an unset override and an empty string mean
/// the same thing, and a clip name is never empty (`validate` refuses one).
fn select_clip<'a>(
    manifest: &'a PortraitSheetManifest,
    candidates: [Option<&str>; 5],
) -> Option<(&'a str, &'a PortraitClipRecord)> {
    candidates
        .into_iter()
        .flatten()
        .filter(|name| !name.trim().is_empty())
        .find_map(|name| {
            manifest
                .clips
                .get_key_value(name)
                .map(|(name, clip)| (name.as_str(), clip))
        })
}

/// The quality-tier folder a manifest path is in, if it is in one.
fn tier_dir_of(path: &str) -> Option<&'static str> {
    let path = path.split_once("://").and_then(|(_, rest)| rest.split_once('/')).map_or(path, |(_, path)| path);
    crate::sprite_tree::TIERS
        .iter()
        .map(|(dir, _)| *dir)
        .find(|dir| path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/')))
}

fn normalize_manifest_path(path: &str) -> String {
    path.trim_start_matches("./").replace('\\', "/")
}

/// The portrait registry of the current sheet generation.
pub fn baked_portrait_registry(content: &crate::SpriteContent) -> PortraitSheetRegistry {
    crate::baked_sheet_rons::current(&content).portraits().clone()
}

/// Every baked portrait target, sorted: the vocabulary a character's
/// `portrait` reference resolves against at preparation. The twin of
/// `character::sheets::available_targets`. The vocabulary is baked, so a
/// provider need not supply it to get a typo caught.
///
/// Read from the current sheet generation, which parses its portraits once.
pub fn available_portrait_targets(content: &crate::SpriteContent) -> Vec<&str> {
    // Sorted: the targets are the keys of a `BTreeMap`.
    crate::baked_sheet_rons::current(&content).portraits().available_targets().collect()
}

/// Parse and validate one portrait manifest.
pub fn parse_portrait_manifest(text: &str) -> Result<PortraitSheetManifest, String> {
    let manifest: PortraitSheetManifest =
        ron::from_str(text).map_err(|err| format!("portrait manifest parse failed: {err}"))?;
    manifest.validate()?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_portrait_manifest_round_trips() {
        let manifest = parse_portrait_manifest(
            r#"(
                target: "alice",
                image: "alice_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "default",
                clips: {
                    "default": (
                        duration_ms: 0,
                        looping: false,
                        frames: [(x: 0, y: 0, w: 256, h: 320)],
                    ),
                },
            )"#,
        )
        .expect("renderer portrait shape should parse");
        assert_eq!(manifest.target, "alice");
        assert_eq!(manifest.default_clip, "default");
        assert_eq!(manifest.clips["default"].frames[0].h, 320);
    }

    /// A target whose default moves and which names its own still.
    fn animated_registry() -> PortraitSheetRegistry {
        PortraitSheetRegistry::from_baked_table(&[(
            "sprites/full/alice_portraits.ron",
            r#"(
                target: "alice",
                image: "alice_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "idle",
                still_clip: "hero",
                clips: {
                    "idle": (
                        duration_ms: 140,
                        looping: true,
                        frames: [
                            (x: 0, y: 0, w: 256, h: 320),
                            (x: 256, y: 0, w: 256, h: 320),
                        ],
                    ),
                    "hero": (frames: [(x: 512, y: 0, w: 256, h: 320)]),
                    "speaking": (
                        duration_ms: 90,
                        looping: true,
                        frames: [(x: 768, y: 0, w: 256, h: 320)],
                    ),
                },
            )"#,
        )])
    }

    #[test]
    fn baked_registry_resolves_named_clips_and_falls_back_to_default() {
        let registry = PortraitSheetRegistry::from_baked_table(&[(
            "sprites/full/alice_portraits.ron",
            r#"(
                target: "alice",
                image: "alice_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "calm",
                clips: {
                    "calm": (frames: [(x: 0, y: 0, w: 256, h: 320)]),
                    "speaking": (
                        duration_ms: 90,
                        looping: true,
                        frames: [(x: 256, y: 0, w: 256, h: 320)],
                    ),
                },
            )"#,
        )]);
        let (name, clip) = registry
            .resolve_animated("sprites\\full\\alice_portraits.ron", Some("speaking"), Some("calm"))
            .expect("named clip resolves");
        assert_eq!(name, "speaking");
        assert!(clip.looping);

        let (name, _) = registry
            .resolve_animated("sprites/full/alice_portraits.ron", Some("missing"), Some("calm"))
            .expect("missing expression falls back");
        assert_eq!(name, "calm");
    }

    /// One sheet, two requests, two answers.
    #[test]
    fn a_still_request_and_an_animated_request_disagree_on_purpose() {
        let registry = animated_registry();

        let (still_name, frame) = registry
            .resolve_still("sprites/full/alice_portraits.ron", None, None)
            .expect("a still resolves");
        assert_eq!(still_name, "hero", "a declared still outranks the playing default");
        assert_eq!(frame.x, 512);

        let (clip_name, clip) = registry
            .resolve_animated("sprites/full/alice_portraits.ron", None, None)
            .expect("an animation resolves");
        assert_eq!(clip_name, "idle");
        assert_eq!(clip.frames.len(), 2, "the animated road keeps every frame");
    }

    /// A still request gets the first frame of the moving clip.
    #[test]
    fn a_still_of_an_animated_clip_is_its_first_frame() {
        let registry = animated_registry();
        let (name, frame) = registry
            .resolve_still("sprites/full/alice_portraits.ron", Some("speaking"), None)
            .expect("an animated clip still yields a still");
        assert_eq!(name, "speaking");
        assert_eq!(frame.x, 768);
    }

    /// A character with no authored motion still answers a play request.
    #[test]
    fn an_animated_request_holds_a_one_frame_clip() {
        let registry = animated_registry();
        let (name, clip) = registry
            .resolve_animated("sprites/full/alice_portraits.ron", Some("hero"), None)
            .expect("a still clip is a held animation");
        assert_eq!(name, "hero");
        assert_eq!(clip.frames.len(), 1);
        assert!(!clip.looping);
    }

    /// Without a declared still, the still road lands on the default's frame 0.
    #[test]
    fn an_undeclared_still_falls_through_to_the_default_clip() {
        let registry = PortraitSheetRegistry::from_baked_table(&[(
            "sprites/full/victor_portraits.ron",
            r#"(
                target: "victor",
                image: "victor_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "idle",
                clips: {
                    "idle": (
                        duration_ms: 140,
                        looping: true,
                        frames: [
                            (x: 0, y: 0, w: 256, h: 320),
                            (x: 256, y: 0, w: 256, h: 320),
                        ],
                    ),
                },
            )"#,
        )]);
        let (name, frame) = registry
            .resolve_still("sprites/full/victor_portraits.ron", None, None)
            .expect("a still resolves without a declared one");
        assert_eq!(name, "idle");
        assert_eq!(frame.x, 0);
    }

    #[test]
    fn a_still_clip_naming_nothing_is_rejected() {
        let error = parse_portrait_manifest(
            r#"(
                target: "alice",
                image: "alice_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "default",
                still_clip: "hero",
                clips: {
                    "default": (frames: [(x: 0, y: 0, w: 256, h: 320)]),
                },
            )"#,
        )
        .expect_err("a declared still must name a clip that exists");
        assert!(error.contains("still clip 'hero' is missing"));
    }

    #[test]
    fn animated_clip_requires_positive_frame_duration() {
        let error = parse_portrait_manifest(
            r#"(
                target: "alice",
                image: "alice_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "default",
                clips: {
                    "default": (frames: [(x: 0, y: 0, w: 256, h: 320)]),
                    "speaking": (
                        frames: [
                            (x: 256, y: 0, w: 256, h: 320),
                            (x: 512, y: 0, w: 256, h: 320),
                        ],
                    ),
                },
            )"#,
        )
        .expect_err("multi-frame clips need a playback duration");
        assert!(error.contains("animated clip 'speaking' has zero duration"));
    }



    #[test]
    fn missing_default_clip_is_rejected() {
        let error = parse_portrait_manifest(
            r#"(
                target: "alice",
                image: "alice_portraits.png",
                frame_width: 256,
                frame_height: 320,
                default_clip: "default",
                clips: {},
            )"#,
        )
        .expect_err("default clip is required");
        assert!(error.contains("default clip 'default' is missing"));
    }
}
