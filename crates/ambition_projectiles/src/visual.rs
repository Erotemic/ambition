//! Projectile visual identity — an open, content-owned art registry.
//!
//! This is the single art-selection seam shared by every projectile, player and
//! enemy alike. A projectile entity carries a [`ProjectileVisualId`] component (an
//! open string set at spawn); the renderer resolves it through the
//! [`ProjectileVisualCatalog`] to the data [`ProjectileArt`] descriptor and draws
//! the generic `source` / `size` / `rotation` axes it reports. The renderer never
//! matches on a named identity — so adding a new projectile look is *one
//! registration in a content crate* with no render-system edit (the
//! engine-for-other-games test).
//!
//! The reusable crate owns the generic art VOCABULARY and an empty-by-default
//! catalog; it names no projectile. A game registers each named look
//! (`"fireball"`, `"apple"`, `"lasersword"`, …) from its content crate via
//! [`ProjectileVisualAppExt::register_projectile_visual`]. An unregistered id
//! resolves to the engine's generic hostile shot ([`ProjectileArt::generic`]) so
//! the model still draws something before any content registers — the same
//! "generic fallback stays in-engine" shape as the dialogue voice catalog.

use std::collections::BTreeMap;

use bevy::prelude::{App, Component, Resource};

/// Open visual identity carried by every projectile entity (player + enemy),
/// stamped at the fire site. Resolved to a [`ProjectileArt`] through the
/// [`ProjectileVisualCatalog`]. An empty id (or any unregistered id) reads as the
/// generic hostile shot.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ProjectileVisualId(pub String);

impl ProjectileVisualId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How to draw the pixels for a projectile. Generic render primitives — the
/// renderer matches on THESE, not on any named identity.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ProjectileArtSource {
    /// A moving stroke drawn by the shared line renderer, behind the shot's head.
    Line { look: String, length: f32 },
    /// The shared "energy ball" texture, tinted `rgba`. Falls back to a flat
    /// colored quad of the same tint when the texture is missing. (Player kit.)
    EnergyTinted { rgba: [f32; 4] },
    /// A flat colored quad — no texture.
    SolidColor { rgba: [f32; 4] },
    /// A single standalone image at `path` (relative to the asset root, e.g.
    /// `"sprites/.../foo.png"`). Not a spritesheet.
    Image { path: String },
    /// One row of a registered spritesheet (looked up by `target` in the
    /// `SheetRegistry`; the image path comes from the sheet's own manifest).
    /// `animate` cycles the row's frames on the row's authored cadence;
    /// otherwise the renderer clips the first frame statically.
    Sheet {
        target: String,
        animation: String,
        animate: bool,
    },
}

/// How big to render the projectile sprite.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ProjectileRenderSize {
    /// Scale to the projectile body hitbox (each axis clamped to `min` px),
    /// times `scale`.
    Body { min: f32, scale: f32 },
    FixedWidth(f32),
    /// As wide as the projectile body times `scale`, and as tall as the shape
    /// of the art makes it. For art that is not the shape of the body (a
    /// comet with a tail) on a shot whose body changes size (a charged shot).
    BodyWidth { scale: f32 },
}

/// How the sprite is oriented each frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum ProjectileRotation {
    /// Mirror horizontally to face travel direction (energy balls, rocks).
    FlipToTravel,
    /// Rotate to align the sprite with its velocity vector (thrown blade).
    /// A `"pommel"` anchor in the sheet frame, if present, becomes the pivot.
    VelocityAligned,
    /// Stay upright relative to local gravity (apple, glider) — identity under
    /// normal gravity, rotates under sideways / inverted gravity.
    GravityUpright,
}

/// Position-free description of an authored effect a projectile shows where an
/// outcome of its flight happens: it expires, it lands, a guard turns it. The
/// sim stepper stamps the live position via [`Self::request`]; the effect
/// sounds its own cue (`vfx.<family>.<row>`).
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileExpiryBurst {
    /// The effect, by its authored row name (`classic_burst`).
    #[serde(deserialize_with = "fx_by_name")]
    pub fx: ambition_vfx::FxId,
    pub scale: f32,
}

/// An authored effect is named by its row (`classic_burst`), as a `Vfx`
/// effect is; the id is the hash of the name.
fn fx_by_name<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<ambition_vfx::FxId, D::Error> {
    let name = <String as serde::Deserialize>::deserialize(deserializer)?;
    Ok(ambition_vfx::FxId::new(&name))
}

impl ProjectileExpiryBurst {
    /// The effect at `pos`, in the live room `room`.
    pub fn request(
        self,
        room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
        pos: ambition_platformer2d_core::Vec2,
    ) -> ambition_vfx::vfx::FxRequest {
        let mut request = ambition_vfx::vfx::FxRequest::new(room, pos, self.fx);
        request.scale = self.scale;
        request
    }
}

/// The complete authored description of a projectile look — the SINGLE source of
/// truth per registered id. Everything the presentation + sim layers need (live
/// art + debug placeholder color + trace label + custom expiry FX) lives in one
/// record, built from orthogonal, reusable axes: a `source` (how to get pixels) ×
/// `size` × `rotation`. The renderer matches on each AXIS independently, so a new
/// look that reuses existing axis values needs zero render-system changes.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileArt {
    pub source: ProjectileArtSource,
    pub size: ProjectileRenderSize,
    pub rotation: ProjectileRotation,
    /// Representative flat color for the debug placeholder overlay (keyed by the
    /// visual id, frame-agnostic — never by who fired the shot).
    pub debug_tint: [f32; 4],
    /// Short stable identifier for traces / debug entity names.
    pub label: String,
    /// Custom VFX emitted when this projectile expires: its time ends, a wall
    /// or a floor puts it out. `None` uses the sim stepper's generic impact
    /// fallback.
    pub expiry_vfx: Option<ProjectileExpiryBurst>,
    /// The effect where it lands on a body or a boss that takes the hit.
    /// `None`: the struck body's own reaction alone.
    #[serde(default)]
    pub hit_vfx: Option<ProjectileExpiryBurst>,
    /// The effect where a guard turns it: a boss whose hull turns blows.
    /// `None`: the boss's own clang alone.
    #[serde(default)]
    pub deflect_vfx: Option<ProjectileExpiryBurst>,
}

impl ProjectileArt {
    /// Rotation axis of the generic fallback look (used by [`Self::generic`] and
    /// the catalog's borrow-only [`ProjectileVisualCatalog::rotation`] accessor,
    /// so the two cannot drift).
    pub const GENERIC_ROTATION: ProjectileRotation = ProjectileRotation::FlipToTravel;
    /// Debug placeholder tint of the generic fallback look (see
    /// [`Self::GENERIC_ROTATION`] for why this is a const).
    pub const GENERIC_DEBUG_TINT: [f32; 4] = [1.0, 0.45, 0.18, 1.0];

    /// The engine's generic hostile-shot look — an orange-red quad. Used for any
    /// projectile whose visual id is unregistered (the content-free fallback: the
    /// reusable crate never names a projectile, but the model still draws
    /// something and stays playable before any content registers).
    pub fn generic() -> Self {
        Self {
            source: ProjectileArtSource::SolidColor {
                rgba: [1.0, 0.45, 0.18, 0.95],
            },
            size: ProjectileRenderSize::Body {
                min: 8.0,
                scale: 1.0,
            },
            rotation: Self::GENERIC_ROTATION,
            debug_tint: Self::GENERIC_DEBUG_TINT,
            label: "projectile".to_string(),
            expiry_vfx: None,
            hit_vfx: None,
            deflect_vfx: None,
        }
    }
}

/// Open, content-populated registry: projectile visual id → authored art.
///
/// Empty by default; a game's content crate fills it via
/// [`ProjectileVisualAppExt::register_projectile_visual`]. Render + sim resolve a
/// [`ProjectileVisualId`] through [`Self::resolve`], which falls back to
/// [`ProjectileArt::generic`] for unregistered ids.
#[derive(Resource, Clone, Debug, Default)]
pub struct ProjectileVisualCatalog {
    arts: BTreeMap<String, ProjectileArt>,
    /// The ids each content provider stated ([`Self::state`]), so a
    /// provider's next statement replaces exactly its own looks.
    stated: BTreeMap<String, Vec<String>>,
}

impl ProjectileVisualCatalog {
    /// The registered art for `id`, or `None` if unregistered.
    pub fn get(&self, id: &str) -> Option<&ProjectileArt> {
        self.arts.get(id)
    }

    /// Every registered `(id, art)`, in id order.
    ///
    /// Read-only, and here so a WHOLE-REGISTRY check is expressible: `resolve`
    /// falls back to the generic shot for an unregistered id, which is right at
    /// runtime and means a declared image that names no file is indistinguishable
    /// from a shot nobody skinned. A test can tell them apart only if it can
    /// enumerate what was declared.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ProjectileArt)> {
        self.arts.iter().map(|(id, art)| (id.as_str(), art))
    }

    /// Resolve `id` → art, falling back to the generic hostile shot when the id
    /// is unregistered. The empty id is the id of a shot that names no look: a
    /// game registers a look under it to say what such a shot looks like, and
    /// with none registered it is the generic shot too. Returns an owned art so callers needn't hold
    /// the resource borrow across the frame. Clones the record — use the
    /// per-axis accessors ([`Self::rotation`], [`Self::debug_tint`]) on
    /// per-frame per-projectile paths instead.
    pub fn resolve(&self, id: &str) -> ProjectileArt {
        self.arts
            .get(id)
            .cloned()
            .unwrap_or_else(ProjectileArt::generic)
    }

    /// The rotation axis for `id`, generic fallback for unregistered ids.
    /// Borrow-only (no art clone): the per-frame rotation refresh reads this
    /// for every in-flight projectile.
    pub fn rotation(&self, id: &str) -> ProjectileRotation {
        self.get(id)
            .map_or(ProjectileArt::GENERIC_ROTATION, |art| art.rotation)
    }

    /// The debug placeholder tint for `id`, generic fallback for unregistered
    /// ids. Borrow-only (no art clone) for the placeholder-overlay refresh.
    pub fn debug_tint(&self, id: &str) -> [f32; 4] {
        self.get(id)
            .map_or(ProjectileArt::GENERIC_DEBUG_TINT, |art| art.debug_tint)
    }

    /// State `provider`'s looks: they replace what it stated before, an id it
    /// no longer states is withdrawn, and the others take their new art. The
    /// catalog remembers which ids are `provider`'s, so the provider keeps no
    /// list of its own. A look whose id another provider (or a plain
    /// registration) holds is refused and nothing changes: two owners for one
    /// id is a composition mistake.
    pub fn state(&mut self, provider: &str, looks: &BTreeMap<String, ProjectileArt>) -> Result<(), String> {
        let previous = self.stated.get(provider).cloned().unwrap_or_default();
        let taken: Vec<&String> = looks
            .keys()
            .filter(|id| self.arts.contains_key(id.as_str()) && !previous.contains(id))
            .collect();
        if !taken.is_empty() {
            return Err(format!("projectile visual id(s) {taken:?} belong to another provider"));
        }
        for id in &previous {
            self.arts.remove(id);
        }
        self.arts.extend(looks.iter().map(|(id, art)| (id.clone(), art.clone())));
        self.stated.insert(provider.to_string(), looks.keys().cloned().collect());
        Ok(())
    }

    /// Register a named look. Idempotent for identical (id, art); panics on a
    /// conflicting re-registration so a content authoring mistake is loud at
    /// startup, matching the dialogue/wielded-item catalogs.
    fn register(&mut self, id: impl Into<String>, art: ProjectileArt) {
        let id = id.into();
        match self.arts.get(&id) {
            Some(existing) if *existing == art => {}
            Some(_) => panic!(
                "projectile visual id {id:?} already registered with a different art descriptor"
            ),
            None => {
                self.arts.insert(id, art);
            }
        }
    }
}

/// Composition-time sugar for registering a named projectile look from a content
/// crate, mirroring `register_wielded_item_visual`.
pub trait ProjectileVisualAppExt {
    fn register_projectile_visual(
        &mut self,
        id: impl Into<String>,
        art: ProjectileArt,
    ) -> &mut Self;

    /// State a content provider's looks as the app is built
    /// ([`ProjectileVisualCatalog::state`]). Another provider's id is a
    /// composition mistake, and here it panics.
    fn state_projectile_looks(&mut self, provider: &str, looks: &BTreeMap<String, ProjectileArt>) -> &mut Self;
}

impl ProjectileVisualAppExt for App {
    fn register_projectile_visual(
        &mut self,
        id: impl Into<String>,
        art: ProjectileArt,
    ) -> &mut Self {
        self.init_resource::<ProjectileVisualCatalog>();
        self.world_mut()
            .resource_mut::<ProjectileVisualCatalog>()
            .register(id, art);
        self
    }

    fn state_projectile_looks(&mut self, provider: &str, looks: &BTreeMap<String, ProjectileArt>) -> &mut Self {
        self.init_resource::<ProjectileVisualCatalog>();
        if let Err(problem) = self.world_mut().resource_mut::<ProjectileVisualCatalog>().state(provider, looks) {
            panic!("`{provider}`'s projectile looks: {problem}");
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_art(label: &str) -> ProjectileArt {
        ProjectileArt {
            source: ProjectileArtSource::SolidColor {
                rgba: [0.1, 0.2, 0.3, 1.0],
            },
            size: ProjectileRenderSize::FixedWidth(20.0),
            rotation: ProjectileRotation::GravityUpright,
            debug_tint: [0.1, 0.2, 0.3, 1.0],
            label: label.to_string(),
            expiry_vfx: None,
            hit_vfx: None,
            deflect_vfx: None,
        }
    }

    #[test]
    fn unregistered_id_resolves_to_the_generic_shot() {
        let catalog = ProjectileVisualCatalog::default();
        assert!(catalog.get("nope").is_none());
        assert_eq!(catalog.resolve("nope"), ProjectileArt::generic());
        // Empty id (the enemy default channel) also reads as generic.
        assert_eq!(catalog.resolve(""), ProjectileArt::generic());
    }

    #[test]
    fn registered_id_resolves_to_its_art() {
        let mut catalog = ProjectileVisualCatalog::default();
        catalog.register("apple", sample_art("apple"));
        assert_eq!(catalog.resolve("apple"), sample_art("apple"));
    }

    #[test]
    fn identical_reregistration_is_idempotent() {
        let mut catalog = ProjectileVisualCatalog::default();
        catalog.register("apple", sample_art("apple"));
        catalog.register("apple", sample_art("apple"));
        assert_eq!(catalog.resolve("apple"), sample_art("apple"));
    }

    #[test]
    #[should_panic(expected = "already registered")]
    fn conflicting_reregistration_panics() {
        let mut catalog = ProjectileVisualCatalog::default();
        catalog.register("apple", sample_art("apple"));
        catalog.register("apple", sample_art("different"));
    }
}
