//! Provider-contributed art declarations for inventory/held items (the ground
//! pickup + in-hand icon of a `HeldItem`: an axe, a javelin, a gun-sword, a
//! wielded-gauntlet ability prop).
//!
//! A held item is identified by its spec id (`"axe"`, `"gun_sword"`,
//! `"shockwave"`, …). The render layer draws that id as a real sprite through its
//! `HeldItemArt` handle map — but a gameplay PROVIDER crate (which owns the asset
//! knowledge: "the axe is `sprites/full/props/axe.png`") must not depend on the
//! renderer. So the contribution is split, exactly like the world-item /
//! audio / character catalog fragments:
//!
//! - the game contributes pure DATA here ([`HeldItemArtEntry`]: id → path + size),
//!   registered on the `App` at plugin-build time via [`HeldItemArtAppExt`];
//! - the render layer resolves each path string into a loaded image handle at
//!   startup, filling its `HeldItemArt` resource.
//!
//! Because the manifest is a MERGE target (contributors extend it), a multi-game
//! host that composes several providers unions their held-item art rather than one
//! provider's `insert_resource` clobbering another's.

use ambition_platformer2d_core as ae;
use bevy::prelude::{App, Resource};

use crate::binding::{Namespace, Ref, Resolver};

/// The held/inventory item art ids every provider registered.
pub struct HeldItemSprite;

impl Namespace for HeldItemSprite {
    const NAME: &'static str = "held item art";
}

/// An authored held-item art reference.
pub type HeldItemSpriteRef = Ref<HeldItemSprite>;

/// The beam of a lamp a hand holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldItemLight {
    /// From the lens, in world units.
    pub reach: f32,
    /// Where the lens is along the picture, from 0 (its near end) to 1.
    pub lens: f32,
    /// sRGB, `0..=1`.
    pub color: [f32; 3],
}

/// One game's declaration of art for a held/inventory item: the held-item spec
/// id → the asset path to draw and its on-screen size. Pure data (no render
/// types), so a provider crate contributes it without a render dependency.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldItemArtEntry {
    /// The held-item spec id (the render lookup key, e.g. `"axe"`, `"gun_sword"`).
    pub item_id: String,
    /// Asset-server path to the image (e.g. `sprites/full/props/axe.png`).
    pub asset_path: String,
    /// On-screen display size, world units.
    pub size: ae::Vec2,
    /// Where the hand holds the item along its picture, from 0 (its near
    /// end) to 1 (its far end), or `None` for an item held by its middle. An
    /// item with a grip points out of the hand, and it turns about the grip
    /// when it is swung.
    pub grip: Option<f32>,
    /// It points where its holder aims, as a ranged weapon does, though it
    /// grants no ranged verb.
    pub aims: bool,
    /// The light it gives in a hand, for a lit lamp.
    pub light: Option<HeldItemLight>,
    /// The sRGB color of a trail of bubbles when the item strikes.
    pub bubble_trail: Option<[f32; 3]>,
    /// Maximum change in direction along the picture during a swing, in degrees.
    pub flex_degrees: f32,
}

impl HeldItemArtEntry {
    /// Declare `item_id` draws `asset_path` at `size`.
    pub fn new(item_id: impl Into<String>, asset_path: impl Into<String>, size: ae::Vec2) -> Self {
        Self {
            item_id: item_id.into(),
            asset_path: asset_path.into(),
            size,
            grip: None,
            aims: false,
            light: None,
            bubble_trail: None,
            flex_degrees: 0.0,
        }
    }

    /// This item is a lit lamp.
    pub fn lit(mut self, light: HeldItemLight) -> Self {
        self.light = Some(light);
        self
    }

    /// This item points where its holder aims.
    pub fn aiming(mut self) -> Self {
        self.aims = true;
        self
    }

    /// The hand holds this item at `grip` of its length from its near end.
    pub fn gripped_at(mut self, grip: f32) -> Self {
        self.grip = Some(grip.clamp(0.0, 1.0));
        self
    }
}

/// Accumulates every provider's [`HeldItemArtEntry`] before the render layer
/// resolves them into loaded handles. Contributors EXTEND it (never replace), so
/// composing several games unions their held-item art. If two contributions name
/// the same `item_id`, the LAST-registered entry wins at resolution (the resolver
/// folds the `Vec` in registration order), which is deterministic plugin-add order.
#[derive(Resource, Clone, Default, Debug)]
pub struct HeldItemArtManifest(crate::provided_entries::ProvidedEntries<HeldItemArtEntry>);

impl HeldItemArtManifest {
    /// The entries that actually bind: one per `item_id`, the LAST registration
    /// winning (the documented merge rule above), ordered by id. Resolve and load
    /// from THIS list so a binding's `slot()` indexes the art that won.
    pub fn effective(&self) -> Vec<&HeldItemArtEntry> {
        let mut winners: std::collections::BTreeMap<&str, &HeldItemArtEntry> =
            std::collections::BTreeMap::new();
        for entry in self.0.iter() {
            winners.insert(entry.item_id.as_str(), entry);
        }
        winners.into_values().collect()
    }

    /// State `provider`'s entries, as a content reload does: they replace
    /// exactly what it stated before, in the place its first statement took.
    /// An id it no longer states is withdrawn, but another provider's entry
    /// or a registered one for the same id stays, and a reload does not move
    /// the provider ahead of one that registered after it.
    pub fn state(&mut self, provider: &str, entries: impl IntoIterator<Item = HeldItemArtEntry>) {
        self.0.state(provider, entries);
    }

    /// Contribute entries no provider owns, after every earlier contribution.
    pub fn register(&mut self, entries: impl IntoIterator<Item = HeldItemArtEntry>) {
        self.0.register(entries);
    }

    /// Every entry, in contribution order, including ones a later entry for
    /// the same id overrides.
    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &HeldItemArtEntry> {
        self.0.iter()
    }

    /// Whether `provider` has stated entries into this manifest.
    pub fn states(&self, provider: &str) -> bool {
        self.0.states(provider)
    }

    /// The art ids this manifest binds. Slots index [`Self::effective`].
    pub fn item_ids(&self) -> Resolver<HeldItemSprite> {
        Resolver::new(
            self.effective()
                .into_iter()
                .map(|entry| entry.item_id.as_str()),
        )
    }
}

/// Register a game's held/inventory item art (data only). The render layer's
/// startup loader turns these into real image handles; a headless app simply
/// never reads the manifest. Idempotent resource init; each call appends.
pub trait HeldItemArtAppExt {
    /// Contribute art declarations for this game's held items.
    fn register_held_item_art(
        &mut self,
        entries: impl IntoIterator<Item = HeldItemArtEntry>,
    ) -> &mut Self;

    /// State `provider`'s held item art as the app is built ([`HeldItemArtManifest::state`]).
    fn state_held_item_art(&mut self, provider: &str, entries: impl IntoIterator<Item = HeldItemArtEntry>) -> &mut Self;
}

impl HeldItemArtAppExt for App {
    fn register_held_item_art(
        &mut self,
        entries: impl IntoIterator<Item = HeldItemArtEntry>,
    ) -> &mut Self {
        self.init_resource::<HeldItemArtManifest>();
        self.world_mut()
            .resource_mut::<HeldItemArtManifest>().register(entries);
        self
    }

    fn state_held_item_art(&mut self, provider: &str, entries: impl IntoIterator<Item = HeldItemArtEntry>) -> &mut Self {
        self.init_resource::<HeldItemArtManifest>();
        self.world_mut().resource_mut::<HeldItemArtManifest>().state(provider, entries);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two providers registering their own held-item art UNION into one manifest —
    /// the second's contribution does not clobber the first's (the multi-game host
    /// invariant this seam exists to hold).
    #[test]
    fn registering_two_providers_unions_their_art() {
        let mut app = App::new();
        app.register_held_item_art([HeldItemArtEntry::new(
            "axe",
            "sprites/full/props/axe.png",
            ae::Vec2::new(40.0, 18.0),
        )]);
        app.register_held_item_art([HeldItemArtEntry::new(
            "hammer",
            "sprites/full/props/hammer.png",
            ae::Vec2::new(30.0, 30.0),
        )]);

        let manifest = app.world().resource::<HeldItemArtManifest>();
        assert_eq!(manifest.entries().count(), 2, "both providers' entries survive");
        assert!(manifest.entries().any(|e| e.item_id == "axe"));
        assert!(manifest.entries().any(|e| e.item_id == "hammer"));
    }
}
