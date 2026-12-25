//! How to remake each runtime-minted occurrence: a continuity input beside the
//! occurrence ledger.
//!
//! Authored placements are rebuilt from room content; a runtime mint is not.
//! Its recipe (provenance, spec reference, extent) is what a room build reads
//! to make it again, so room preparation, construction and a restore read it
//! here, in lifecycle's vocabulary. The item domain captures and retains the
//! recipes; nothing below it names the item crate to read them.

use std::collections::BTreeMap;

use bevy::prelude::{Component, Vec2};

use crate::construction::SpawnOrigin;
use crate::sim_id::SimId;

/// Everything a restore needs to make one runtime-minted instance again, and
/// deliberately nothing more: its provenance, its spec reference, and the
/// canonical extent its mint chose (IR1). Without the extent a regrown 14 × 11
/// coconut came back as a 36 × 36 body; the spec does not carry it, because
/// two roads mint one spec at different sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct MintedItemDescription {
    /// Where it came from — carried forward verbatim so the rebuilt occurrence
    /// states the same spawner the original did.
    pub origin: SpawnOrigin,
    /// The authored id of the item's spec: a reference into the item catalog,
    /// resolved at restore time.
    pub held_item: String,
    /// The canonical half extent its mint chose.
    pub half_extent: Vec2,
}

impl MintedItemDescription {
    /// The extent a recipe that names none is rebuilt at: a save row written
    /// before v12 names none, and such a build rebuilt every mint here.
    pub const DEFAULT_HALF_EXTENT: Vec2 = Vec2::splat(18.0);

    /// The exact `f32` bits of [`Self::half_extent`], so a save compares equal
    /// to the value it was written from.
    pub fn half_extent_words(&self) -> [u32; 2] {
        [self.half_extent.x.to_bits(), self.half_extent.y.to_bits()]
    }

    /// The row's extent words: `None` for the default extent, which is what
    /// `None` reads back as. So a row loaded from an older save, rebuilt at the
    /// default, writes back the row it was read from, and loading a save does
    /// not change it.
    pub fn persisted_half_extent(&self) -> Option<[u32; 2]> {
        (self.half_extent != Self::DEFAULT_HALF_EXTENT).then(|| self.half_extent_words())
    }

    /// The extent a persisted row names, or the default for a row that names
    /// none.
    pub fn half_extent_of_row(words: Option<[u32; 2]>) -> Vec2 {
        words.map_or(Self::DEFAULT_HALF_EXTENT, |[x, y]| Vec2::new(f32::from_bits(x), f32::from_bits(y)))
    }
}

/// How to rebuild each runtime-minted instance, keyed by the occurrence's own
/// identity: the last committed checkpoint's recipes on the session root, and
/// the value [`RetainedMintRecipes`] and a pinned restore carry.
///
/// The map is shared: a checkpoint's pinned restore inputs, a room's prepared
/// inputs and each rollback snapshot clone the allocation, not the rows. Its
/// checksum is kept with the allocation, so a quiet frame hashes no row.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct MintedItemBaseline {
    minted: std::sync::Arc<Recipes>,
}

/// occurrence → how to make it again, with the checksum of exactly these rows.
#[derive(Debug, Default)]
struct Recipes {
    rows: BTreeMap<SimId, MintedItemDescription>,
    /// DERIVED, computed once per allocation. Every clone of the `Arc` holds
    /// the same rows, so every clone may read it; a change makes a new `Arc`.
    checksum: std::sync::OnceLock<u64>,
}

impl PartialEq for Recipes {
    fn eq(&self, other: &Self) -> bool {
        self.rows == other.rows
    }
}

impl MintedItemBaseline {
    /// These recipes, as one new allocation.
    pub fn from_rows(rows: BTreeMap<SimId, MintedItemDescription>) -> Self {
        Self { minted: std::sync::Arc::new(Recipes { rows, checksum: std::sync::OnceLock::new() }) }
    }

    /// How to rebuild `occurrence`, if it is a runtime mint these recipes know.
    ///
    /// `None` is the ordinary answer for an authored occurrence, whose record is
    /// the thing that rebuilds it.
    pub fn description_of(&self, occurrence: &SimId) -> Option<&MintedItemDescription> {
        self.minted.rows.get(occurrence)
    }

    pub fn is_empty(&self) -> bool {
        self.minted.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.minted.rows.len()
    }

    /// Every description, in identity order.
    pub fn rows(&self) -> impl Iterator<Item = (&SimId, &MintedItemDescription)> {
        self.minted.rows.iter()
    }

    /// The rows as a map.
    pub fn row_map(&self) -> &BTreeMap<SimId, MintedItemDescription> {
        &self.minted.rows
    }

    /// Adopt a set of descriptions — the one road that writes the checkpoint's
    /// recipes outside a checkpoint commit: a durable LOAD. A fresh process has
    /// no checkpoint history, so what the save file described IS what a first
    /// death can rebuild. Whole-value: the map is replaced, never accumulated.
    pub fn adopt(&mut self, minted: BTreeMap<SimId, MintedItemDescription>) {
        if self.minted.rows != minted {
            *self = Self::from_rows(minted);
        }
    }

    /// The same allocation: a cache key that costs nothing on a quiet tick.
    pub fn shares(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.minted, &other.minted)
    }

    /// The desync checksum — identities, a canonical provenance rendering,
    /// an authored id and the extent words. No `Entity` appears in any of
    /// them, so this is comparable between peers without a mapping pass.
    pub fn checksum(&self) -> u64 {
        *self.minted.checksum.get_or_init(|| self.rows_checksum())
    }

    fn rows_checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.minted.rows.len() as u64);
        // `BTreeMap`, so this walk is ordered by identity on every peer.
        for (occurrence, description) in self.minted.rows.iter() {
            put_str(&mut bytes, occurrence.as_str());
            // The compatibility rendering, not `Debug`: `canonical_summary` is
            // the spelling the plan dumps and snapshot blobs already use.
            put_str(&mut bytes, &description.origin.canonical_summary());
            put_str(&mut bytes, &description.held_item);
            for word in description.half_extent_words() {
                put_u64(&mut bytes, u64::from(word));
            }
        }
        checksum_bytes(&bytes)
    }
}

/// How to remake every runtime mint the session still retains: the live
/// ones, in a hand or lying in a live room, and the dormant ones the
/// occurrence ledger still has, placed in a room that is not live or carried
/// by a body that is not (IR2).
///
/// The item domain keeps it each tick (`retain_mint_recipes`); room
/// preparation, the checkpoint capture and a retracted boss defeat read it,
/// and the durable save exports it. Rollback state on the session root.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct RetainedMintRecipes(MintedItemBaseline);

/// A composition or fixture that states the retained recipes directly, and the
/// keeper's write.
impl From<MintedItemBaseline> for RetainedMintRecipes {
    fn from(recipes: MintedItemBaseline) -> Self {
        Self(recipes)
    }
}

impl RetainedMintRecipes {
    pub fn recipes(&self) -> &MintedItemBaseline {
        &self.0
    }

    pub fn checksum(&self) -> u64 {
        self.0.checksum()
    }
}
