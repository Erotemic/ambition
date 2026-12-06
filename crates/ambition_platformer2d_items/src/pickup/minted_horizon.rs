//! Durable description for runtime-minted item instances.
//!
//! Authored placements can be rebuilt from room content; dynamically minted items
//! cannot. [`MintedItemDescription`] stores the occurrence's dynamic [`SpawnOrigin`]
//! and authored item-spec id so checkpoint/save restoration can mint the same kind of
//! instance again. Custody or whereabouts decide whether/where it should exist; this
//! description only answers how to reconstruct it.

use std::collections::BTreeMap;
use bevy::ecs::change_detection::DetectChanges;
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;

use bevy::prelude::{
    App, Commands, Component, Entity, IntoScheduleConfigs, Plugin, Query, Res, ResMut,
    Resource, Vec2, With,
};

use ambition_persistence::save_data::{AmbitionGameSaveData, PersistedMintedItem};
use ambition_platformer2d_core::snapshot::RollbackRegistrar;

use ambition_platformer2d_shared_tangle::construction::SpawnOrigin;
use ambition_platformer2d_shared_tangle::lifecycle::{
    require_on_session_root, CheckpointCapture, CheckpointCommitted, RoomScopedEntity,
    SessionWorldMut,
};
use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt;
use ambition_platformer2d_shared_tangle::sim_id::SimId;

use super::{GroundItem, ItemCustody};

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
    /// resolved by [`held_spec_by_id`](super::held_spec_by_id) at restore time.
    pub held_item: String,
    /// The canonical half extent its mint chose ([`GroundItem::half_extent`]).
    pub half_extent: Vec2,
}

impl MintedItemDescription {
    /// The persisted words of [`Self::half_extent`]: exact `f32` bits, so a
    /// save compares equal to the value it was written from.
    pub fn half_extent_words(&self) -> [u32; 2] {
        [self.half_extent.x.to_bits(), self.half_extent.y.to_bits()]
    }

    /// The row's extent words: `None` for the default minted extent, which is
    /// what `None` reads back as. So a row loaded from an older save, rebuilt
    /// at the default, writes back the row it was read from, and loading a save
    /// does not change it.
    pub fn persisted_half_extent(&self) -> Option<[u32; 2]> {
        (self.half_extent != ambition_held_items::MINTED_ITEM_HALF_EXTENT).then(|| self.half_extent_words())
    }

    /// The extent a persisted row names. A row written before v12 names none:
    /// such a build rebuilt every mint at [`MINTED_ITEM_HALF_EXTENT`], and the
    /// mint's own extent was never stored, so that is the value it keeps.
    pub fn half_extent_of_row(words: Option<[u32; 2]>) -> Vec2 {
        words.map_or(ambition_held_items::MINTED_ITEM_HALF_EXTENT, |[x, y]| {
            Vec2::new(f32::from_bits(x), f32::from_bits(y))
        })
    }
}

/// How to rebuild each runtime-minted instance remembered at the last
/// committed checkpoint, keyed by the occurrence's own identity.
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
    /// How to rebuild `occurrence`, if the checkpoint saw it as a runtime mint.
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

    /// Every description, in identity order — for the writer that puts this
    /// value on disk.
    pub fn rows(&self) -> impl Iterator<Item = (&SimId, &MintedItemDescription)> {
        self.minted.rows.iter()
    }

    /// Adopt a set of descriptions — the one road that writes this outside a
    /// [`CheckpointCommitted`].
    ///
    /// its single caller is a durable LOAD. A fresh process has no
    /// checkpoint history, so what the save file described IS what a first death
    /// can rebuild; without this the shipped restore would find a custody row it
    /// has no recipe for and warn instead of putting the object back.
    ///
    /// whole-value, and still not a registry. Adopting a file's rows is
    /// the same snapshot semantics the capture has — the map is replaced, never
    /// accumulated.
    pub fn adopt(&mut self, minted: BTreeMap<SimId, MintedItemDescription>) {
        if self.minted.rows != minted {
            *self = Self::from_rows(minted);
        }
    }

    fn from_rows(rows: BTreeMap<SimId, MintedItemDescription>) -> Self {
        Self { minted: std::sync::Arc::new(Recipes { rows, checksum: std::sync::OnceLock::new() }) }
    }

    /// The same allocation: a cache key that costs nothing on a quiet tick.
    pub fn shares(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.minted, &other.minted)
    }

    /// The desync checksum — identities, a canonical provenance rendering,
    /// and an authored id. No `Entity` appears in any of them, so this is
    /// comparable between peers without a mapping pass.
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
/// The item owner's own record, so a dormant mint's recipe no longer lives
/// only in the save's rows: room preparation, the checkpoint capture and a
/// retracted boss defeat read this, and the durable save exports it. The
/// save codec is read once, at adoption, into the checkpoint baseline, and
/// [`retain_mint_recipes`] takes those recipes from there.
///
/// Rollback state on the session root. It is derived each tick only from
/// state a restore brings back with it: the live mints, the ledger, the
/// checkpoint baseline and its own previous value.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct RetainedMintRecipes(MintedItemBaseline);

/// A composition or fixture that states the retained recipes directly.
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

/// Keep the session's mint recipes: each live mint's, and each earlier or
/// checkpoint recipe of a mint the ledger has not ended or forgotten.
///
/// The checkpoint's recipes join the earlier ones, so a load (which adopts
/// the save's rows into the checkpoint baseline) and a restore (whose ledger
/// places a mint again that was taken up after the checkpoint) find their
/// recipes without a second writer.
///
/// ⭐ Rebuilt only when an input changed: the live mints by value, the
/// ledger, the baseline and this value by allocation first (FI9). A rewind
/// that restores an older value is a different allocation and rebuilds.
pub fn retain_mint_recipes(
    live: Query<(&SimId, &SpawnOrigin, &GroundItem, &ItemCustody), With<RoomScopedEntity>>,
    ledger: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    checkpoint: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<MintedItemBaseline>>,
    retained: Option<SessionWorldMut<RetainedMintRecipes>>,
    mut retained_with: bevy::prelude::Local<Option<RetainKey>>,
) {
    let Some(mut retained) = retained else {
        return;
    };
    let checkpoint = checkpoint.map(|baseline| MintedItemBaseline::clone(&baseline)).unwrap_or_default();
    let key_now = RetainKey {
        live: live_minted_descriptions(&live),
        ledger: ledger.as_deref().cloned(),
        checkpoint,
        retained: retained.0.clone(),
    };
    if retained_with.as_ref() == Some(&key_now) {
        return;
    }
    let mut earlier = key_now.retained.minted.rows.clone();
    for (occurrence, description) in key_now.checkpoint.rows() {
        earlier.entry(occurrence.clone()).or_insert_with(|| description.clone());
    }
    let described = with_dormant_mints(key_now.live.clone(), earlier, key_now.ledger.as_ref());
    if retained.0.minted.rows != described {
        retained.0 = MintedItemBaseline::from_rows(described);
    }
    *retained_with = Some(RetainKey { retained: retained.0.clone(), ..key_now });
}

/// The inputs [`retain_mint_recipes`] last built from: a cache of rollback
/// inputs, not state.
pub struct RetainKey {
    live: BTreeMap<SimId, MintedItemDescription>,
    ledger: Option<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
    checkpoint: MintedItemBaseline,
    retained: MintedItemBaseline,
}

impl PartialEq for RetainKey {
    fn eq(&self, other: &Self) -> bool {
        self.retained.shares(&other.retained)
            && self.checkpoint.shares(&other.checkpoint)
            && self.ledger == other.ledger
            && self.live == other.live
    }
}

/// Record how to remake what the simulation minted, at the instant a
/// checkpoint commits.
///
/// The population is the retained one at that cut (IR2): every live mint
/// and every dormant mint the ledger still has. Only
/// `SpawnOrigin::Dynamic`, because an authored occurrence is rebuilt by its
/// record and a second description of it here would be a competing
/// authority. A dormant mint is in it because a restore can place it again
/// after it was taken up: the checkpoint is then the one record of its recipe.
///
/// it reads [`ItemCustody`], the item domain's own authority, rather than
/// the [`InCustodyOf`](ambition_platformer2d_shared_tangle::lifecycle::InCustodyOf)
/// projection the custody capture reads. Each domain captures from what it
/// owns. The projection drops a row for a room-fixture hand, so this map can
/// carry a description the custody baseline has no row for; a surplus
/// description is never consulted, whereas a missing one would lose an object.
pub fn capture_minted_item_baseline(
    mut commits: ReplayMessageReader<CheckpointCommitted>,
    carried: Query<(&SimId, &SpawnOrigin, &GroundItem, &ItemCustody), With<RoomScopedEntity>>,
    ledger: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    retained: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<RetainedMintRecipes>>,
    baseline: Option<SessionWorldMut<MintedItemBaseline>>,
) {
    // Drained unconditionally, like every other reader of this channel: a commit
    // seen during a load must not be re-read against a world that has moved on.
    let committed = commits.read().count() > 0;
    let (true, Some(mut baseline)) = (committed, baseline) else {
        return;
    };
    let earlier = retained.map(|retained| retained.into_inner().0.minted.rows.clone()).unwrap_or_default();
    let minted = with_dormant_mints(live_minted_descriptions(&carried), earlier, ledger.as_deref());
    baseline.adopt(minted);
}

/// Start each spawner's counter past every sequence a remembered mint of it
/// holds: the mints the checkpoint or the loaded save describes.
///
/// A spawner's [`SimIdCounter`](ambition_platformer2d_shared_tangle::sim_id::SimIdCounter) is a component and no save family carries it,
/// so a body built by a load (or built again in the session) counts from zero.
/// A gun-sword the save rebuilt as `slot:0/0` was then followed by a second
/// `slot:0/0` at the next throw: two live occurrences behind one identity, and
/// a reference that named the first one now named either.
///
/// Raising, never lowering, so it is idempotent: it runs when a spawner's
/// counter is new or the remembered mints changed, and running again changes
/// nothing.
///
/// ⛔ Only the REMEMBERED mints, never the live ones. This runs in the
/// rewinding schedule, and a restore can hold for a moment a descendant from a
/// later frame; raising past it made the resimulation's next mint a different
/// id (a GGRS sync-test checksum mismatch in the coconut swallows). The
/// descriptions are rollback state captured only at a commit or a load, so in a
/// restored world they never stand ahead of the counter restored with them: the
/// raise does nothing except after a load, the one place a counter starts
/// behind them.
///
/// A creator materialized again (its counter is new) also starts past the
/// mints the session retains of it ([`RetainedMintRecipes`], the horizon room
/// construction rebuilds them from). A possessed authored body that threw a
/// bag item after the last checkpoint, then was retired with its room and
/// rebuilt, counted from zero and gave its next throw the surviving child's
/// identity. The retained recipes are read as they stood at the end of the
/// previous tick (they are written late in the tick), the value a restore
/// brings back; only a new counter reads them, so a live or restored one keeps
/// its own authority.
pub fn start_counters_past_remembered_mints(
    baselines: Query<bevy::prelude::Ref<MintedItemBaseline>>,
    retained: Query<&RetainedMintRecipes>,
    mut spawners: Query<(&SimId, bevy::prelude::Mut<ambition_platformer2d_shared_tangle::sim_id::SimIdCounter>)>,
) {
    let remembered_changed = baselines.iter().any(|baseline| baseline.is_changed());
    let materialized = spawners.iter().any(|(_, counter)| counter.is_added());
    if !remembered_changed && !materialized {
        return;
    }
    fn raise<'a>(next: &mut BTreeMap<&'a SimId, u64>, origins: impl Iterator<Item = &'a SpawnOrigin>) {
        for origin in origins {
            if let SpawnOrigin::Dynamic { parent, sequence } = origin {
                let after = next.entry(parent).or_default();
                *after = (*after).max(sequence.saturating_add(1));
            }
        }
    }
    let mut next: BTreeMap<&SimId, u64> = BTreeMap::new();
    raise(&mut next, baselines.iter().flat_map(|baseline| baseline.into_inner().minted.rows.values().map(|description| &description.origin)));
    let mut kept: BTreeMap<&SimId, u64> = BTreeMap::new();
    if materialized {
        raise(&mut kept, retained.iter().flat_map(|recipes| recipes.0.minted.rows.values().map(|description| &description.origin)));
    }
    for (id, mut counter) in &mut spawners {
        let remembered = next.get(id).copied().unwrap_or(0);
        let after = if counter.is_added() { remembered.max(kept.get(id).copied().unwrap_or(0)) } else { remembered };
        if counter.0 < after {
            counter.0 = after;
        }
    }
}

/// WHAT THE PLAYER WAS ENTITLED TO AT THE LAST COMMITTED CHECKPOINT.
///
/// rollback state with a real VALUE, exactly like its three siblings.
/// Nothing republishes it, and a commit happens mid-frame at a shrine, so a
/// rewind across the commit must restore it or the world keeps an entitlement
/// from a future that was un-happened.
///
/// The purse is in it too: the bag and the primary body's wallet are one
/// decision, as a purchase moves both, so a death that put back only one of them
/// lost the goods or the coins. It is the PRIMARY body's balance, the one a
/// death restores and the one the save holds; another participant's wallet is
/// not rewound by this player's death (Q151).
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct OwnedItemsBaseline {
    bag: ambition_items::OwnedItems,
    purse: i32,
}

impl OwnedItemsBaseline {
    /// `None` is not expressible: a checkpoint always saw SOME bag, and an empty one is a real
    /// answer.
    pub fn remembered(&self) -> &ambition_items::OwnedItems {
        &self.bag
    }

    /// The primary body's wallet balance at the last committed checkpoint.
    pub fn purse(&self) -> i32 {
        self.purse
    }

    /// Adopt a bag as the baseline — the road a durable LOAD takes, mirroring
    /// `OccurrenceBaseline::adopt`.
    pub fn adopt(&mut self, owned: ambition_items::OwnedItems) {
        self.bag = owned;
    }

    /// Adopt a wallet balance as the baseline purse, on the same load road.
    pub fn adopt_purse(&mut self, balance: i32) {
        self.purse = balance;
    }

    /// Entity-free VALUE projection, like its three siblings: two peers that
    /// disagree about what the player was entitled to at the last checkpoint
    /// have diverged, and a checksum is how they find out.
    ///
    /// the EQUIPPED slot is deliberately outside it. The baseline restores
    /// stored quantities only — the hand is `restore_custody_to_checkpoint`'s —
    /// so hashing a field this resource does not own would make the projection
    /// disagree with what it actually puts back.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u64};
        // The STORED quantities (`count`, the view the save writes), which
        // leave out the equipped projection for the same reason this checksum
        // must. Each slot is keyed by its grid index: a checksum has no world
        // to ask for a catalog, and the index is the same in every process, so
        // two peers hash the same bag to the same bytes whatever content each
        // installed.
        let rows: Vec<(ambition_items::Item, u32)> = ambition_items::Item::ALL
            .into_iter()
            .map(|item| (item, self.bag.count(item)))
            .filter(|(_, count)| *count > 0)
            .collect();
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.purse as u32 as u64);
        put_u64(&mut bytes, rows.len() as u64);
        for (item, count) in rows {
            put_u64(&mut bytes, item.index() as u64);
            put_u64(&mut bytes, u64::from(count));
        }
        checksum_bytes(&bytes)
    }
}

pub fn capture_owned_items_baseline(
    mut commits: ReplayMessageReader<CheckpointCommitted>,
    owned: Option<Res<ambition_items::OwnedItems>>,
    wallets: Query<
        &ambition_characters::actor::BodyWallet,
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
    baseline: Option<SessionWorldMut<OwnedItemsBaseline>>,
) {
    // Drained unconditionally, like every other reader of this channel.
    let committed = commits.read().count() > 0;
    let (Some(owned), Some(mut baseline)) = (owned, baseline) else {
        return;
    };
    if !committed {
        return;
    }
    if baseline.bag != *owned {
        baseline.bag = owned.clone();
    }
    // No primary body means no purse to remember: keep the last one rather
    // than write a zero nobody had.
    if let Ok(wallet) = wallets.single() {
        if baseline.purse != wallet.balance {
            baseline.purse = wallet.balance;
        }
    }
}

/// Put the entitlements back on a reset — so a death that retracts a
/// minted-after-the-checkpoint instance restores the quantity it was minted
/// from, instead of annihilating it.
/// The item domain's pinned inputs for one committed restore.
///
/// ⛔ INSTALLED FOR THE DURATION OF `CheckpointDomainApply` AND REMOVED AFTER,
/// exactly as the lifecycle layer's are. It is a SIBLING of
/// `CheckpointRestoreInputs`, not a member of it: mint recipes and entitlement
/// quantities are this domain's, and putting them in the shared value would make
/// `shared_tangle` the checkpoint coordinator.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct ItemCheckpointRestoreInputs {
    /// How to remake the runtime mints the restored custody rows name.
    pub minted: MintedItemBaseline,
    /// The stored quantities. The hand is not in it — custody is
    /// `restore_custody_to_checkpoint`'s.
    pub owned: OwnedItemsBaseline,
    /// The grants since the checkpoint that the restore keeps in `owned`, each
    /// owned only by the participants the restore spares (Q151). They stay
    /// recorded, so that the next restore of the same checkpoint keeps them
    /// again. A record the restore forgets is a reward the next death loses.
    pub grants: RewardGrantsSinceCheckpoint,
    /// The bag spends since the checkpoint that the restore keeps taken from
    /// `owned`, for the same reason. A spend the restore forgets is a
    /// quantity the next death puts back while its object stays.
    pub spends: ambition_held_items::BagSpendsSinceCheckpoint,
    /// Inventory changes whose retention authority survives the restore.
    pub changes: BagChangesSinceCheckpoint,
}

/// ⛔⛔ IT RUNS ONLY FROM THE COMMIT, AND READS ONLY WHAT THE COMMIT INSTALLED.
/// This once read `ResetToCheckpoint`, so a reset the lifecycle slot refused
/// still rolled the bag back — measured, and the entitlement was one of three
/// values a refused reset spent.
pub fn restore_owned_items_to_checkpoint(
    inputs: Option<Res<ItemCheckpointRestoreInputs>>,
    owned: Option<ResMut<ambition_items::OwnedItems>>,
    mut wallets: Query<
        &mut ambition_characters::actor::BodyWallet,
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
) {
    let (Some(inputs), Some(mut owned)) = (inputs, owned) else {
        return;
    };
    // The bag and the purse the restore was accepted with: the checkpoint's,
    // and what the grants it keeps gave (Q151; pinned by
    // `restore_pin::pin_item_restore_inputs` with `kept_by_restore`), so the
    // verification of the bag reads the same value.
    reduce_owned_items_to_baseline(inputs.owned.remembered(), &mut owned);
    if let Ok(mut wallet) = wallets.single_mut() {
        let balance = inputs.owned.purse();
        if wallet.balance != balance {
            wallet.balance = balance;
        }
    }
}

/// The entitlement domain's reducer.
///
/// The bag only. The hand is not in it (I1): custody is restored by
/// `restore_custody_to_checkpoint`, which re-equips what the hand held, and the
/// bag no longer carries a field that could fight it.
pub fn reduce_owned_items_to_baseline(
    baseline: &ambition_items::OwnedItems,
    owned: &mut ambition_items::OwnedItems,
) {
    *owned = baseline.clone();
}

/// The item domain starts a new run. (fresh-run reducer)
///
/// The bag itself is put back by [`restore_owned_items_to_checkpoint`] from the
/// pinned starter bag, as a death puts back a checkpoint's bag. This adds what a
/// death does not do: the pinned values become the item baselines, so a later
/// death returns to the starter bag and not to the old run's checkpoint, and the
/// wallet goes back to zero.
///
/// ⚠ **FRESH-RUN, NOT EMPTY.** The wallet is `BodyWallet::default()`: no
/// character definition authors a starting balance (checked 2026-09-13), so
/// zero is that value. If one ever does, this owes the definition and not a
/// constant.
pub fn start_the_item_domain_fresh(
    fresh: Option<Res<ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore>>,
    inputs: Option<Res<ItemCheckpointRestoreInputs>>,
    // The baselines are the session root's. A world with no root still resets
    // the wallet: the fresh run is a fact about the body, not the root.
    minted: Option<SessionWorldMut<MintedItemBaseline>>,
    owned: Option<SessionWorldMut<OwnedItemsBaseline>>,
    mut wallets: Query<
        &mut ambition_characters::actor::BodyWallet,
        ambition_platformer2d_shared_tangle::markers::PrimaryPlayerOnly,
    >,
) {
    if fresh.is_none() {
        return;
    }
    if let Ok(mut wallet) = wallets.single_mut() {
        *wallet = ambition_characters::actor::BodyWallet::default();
    }
    let Some(inputs) = inputs else {
        return;
    };
    if let Some(mut minted) = minted {
        if **minted != inputs.minted {
            **minted = inputs.minted.clone();
        }
    }
    if let Some(mut owned) = owned {
        if **owned != inputs.owned {
            **owned = inputs.owned.clone();
        }
    }
}

/// What one granted pickup added: coins to its collector's wallet, and items
/// to the bag. Returned by `grant_pickup`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PickupGranted {
    pub coins: i32,
    pub item: Option<(ambition_items::Item, u32)>,
}

impl PickupGranted {
    pub fn is_empty(&self) -> bool {
        self.coins == 0 && self.item.is_none()
    }
}

/// Where a granted reward came from, as a retracted boss defeat names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrantSource {
    /// A collected mint, by the occurrence it fell out of
    /// (`SpawnOrigin::Dynamic { parent }`).
    Mint { parent: SimId },
    /// An opened boss reward chest, by its boss placement.
    BossChest { placement: String },
    /// A reward that goes back with its room source. This includes a placed
    /// pickup, an ordinary chest, and a breakable's pickup. The participants
    /// in its live room when it was taken own the grant. A restore keeps the
    /// grant while it spares one of these owners.
    Authored {
        owners: Vec<ambition_characters::control::PlayerSlot>,
    },
}

/// One grant of a collected pickup or an opened chest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewardGrant {
    pub source: GrantSource,
    /// The body that collected it.
    pub collector: SimId,
    pub granted: PickupGranted,
    /// The room it was taken in and the tick: a rewind of that room to
    /// before the tick takes the grant back (ISL-2d). `None` for a grant
    /// written outside a live room.
    pub written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
}

/// The grants of the mints collected and the boss reward chests opened since
/// the last committed checkpoint (BOSS-REPLAY-RETRACTION). A collected mint is
/// gone and an opened chest grants nothing again, so this is the only record of
/// what they gave, and a retracted boss defeat takes back the grants of its
/// mints and its chest.
///
/// Rollback state with a real value: a collection writes it on a tick.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct RewardGrantsSinceCheckpoint {
    grants: Vec<RewardGrant>,
}

impl RewardGrantsSinceCheckpoint {
    /// Record a grant. A grant that added nothing is not recorded.
    pub fn record(&mut self, grant: RewardGrant) {
        if !grant.granted.is_empty() {
            self.grants.push(grant);
        }
    }

    /// `room` rewinds to `saved_at`: take out the grants it wrote after that
    /// tick, and return them, so what they put in the bag comes out. Its
    /// replay records again what it takes again.
    pub fn retract_room(
        &mut self,
        room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
        saved_at: u64,
    ) -> Vec<RewardGrant> {
        let retracted = |grant: &RewardGrant| grant.written.is_some_and(|written| written.retracted_by(room, saved_at));
        if !self.grants.iter().any(retracted) {
            return Vec::new();
        }
        let (taken, kept) = std::mem::take(&mut self.grants).into_iter().partition(retracted);
        self.grants = kept;
        taken
    }

    /// Take out the grants of the mints of `bosses` and of the reward chests
    /// of `placements`, in the order they were made.
    pub fn take_for(
        &mut self,
        bosses: &std::collections::BTreeSet<SimId>,
        placements: &std::collections::BTreeSet<String>,
    ) -> Vec<RewardGrant> {
        let retracted = |grant: &RewardGrant| match &grant.source {
            GrantSource::Mint { parent } => bosses.contains(parent),
            GrantSource::BossChest { placement } => placements.contains(placement),
            // A boss defeat does not own what a room authored.
            GrantSource::Authored { .. } => false,
        };
        if !self.grants.iter().any(retracted) {
            return Vec::new();
        }
        let (taken, kept) = std::mem::take(&mut self.grants).into_iter().partition(retracted);
        self.grants = kept;
        taken
    }

    /// The grants a checkpoint restore keeps (Q151): those of a defeat the
    /// restore does not retract (`bosses` and `placements` name the ones it
    /// does), and those of an authored source that a spared participant owns
    /// (`spared_participants`).
    ///
    /// An authored source with no spared owner was taken only by the dying
    /// participant. Its room is built again from the checkpoint, either at
    /// once or when somebody comes back, so the source is there again and its
    /// grant goes back with it.
    ///
    /// ⚠ This keeps a grant also when the restore could put its source back,
    /// so it relies on two measured facts (2026-10-04). A collected bag
    /// pickup mint has no ledger row (the warden's `markrecall` has no
    /// `SimId` and no minted save row), so no restore builds it again. An
    /// opened chest stays opened, because its looted flag is not rewound. If
    /// either becomes false, that grant must go back with its source, or the
    /// reward exists twice.
    pub fn kept_by_restore<'a>(
        &'a self,
        bosses: &'a std::collections::BTreeSet<SimId>,
        placements: &'a std::collections::BTreeSet<String>,
        spared_participants: &'a [ambition_characters::control::PlayerSlot],
    ) -> impl Iterator<Item = &'a RewardGrant> + 'a {
        self.grants.iter().filter(move |grant| match &grant.source {
            GrantSource::Mint { parent } => !bosses.contains(parent),
            GrantSource::BossChest { placement } => !placements.contains(placement),
            GrantSource::Authored { owners } => owners.iter().any(|owner| spared_participants.contains(owner)),
        })
    }

    /// The grants a checkpoint restore keeps ([`Self::kept_by_restore`]), as
    /// the record that stays after it. An authored source stays owned only by
    /// its spared owners: the restore rewound the horizons of the others, so
    /// they own the grant no longer. A boss defeat that a restore keeps
    /// shrinks its participants in the same way.
    pub fn after_restore(
        &self,
        bosses: &std::collections::BTreeSet<SimId>,
        placements: &std::collections::BTreeSet<String>,
        spared_participants: &[ambition_characters::control::PlayerSlot],
    ) -> Self {
        let grants = self
            .kept_by_restore(bosses, placements, spared_participants)
            .map(|grant| {
                let mut grant = grant.clone();
                if let GrantSource::Authored { owners } = &mut grant.source {
                    owners.retain(|owner| spared_participants.contains(owner));
                }
                grant
            })
            .collect();
        Self { grants }
    }

    /// Every grant, in the order they were made.
    pub fn grants(&self) -> &[RewardGrant] {
        &self.grants
    }

    /// Forget every grant: a checkpoint commit makes them part of the
    /// baseline. A restore keeps the ones it keeps
    /// ([`keep_the_bag_records_the_restore_keeps`]).
    pub fn forget_all(&mut self) {
        if !self.grants.is_empty() {
            self.grants.clear();
        }
    }

    /// Entity-free value projection: two peers that disagree about what a
    /// retraction would take back have diverged.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.grants.len() as u64);
        for grant in &self.grants {
            match &grant.source {
                GrantSource::Mint { parent } => {
                    put_u64(&mut bytes, 0);
                    put_str(&mut bytes, parent.as_str());
                }
                GrantSource::BossChest { placement } => {
                    put_u64(&mut bytes, 1);
                    put_str(&mut bytes, placement);
                }
                GrantSource::Authored { owners } => {
                    put_u64(&mut bytes, 2);
                    put_u64(&mut bytes, owners.len() as u64);
                    for owner in owners {
                        put_u64(&mut bytes, u64::from(owner.0));
                    }
                }
            }
            put_str(&mut bytes, grant.collector.as_str());
            put_u64(&mut bytes, u64::from(grant.granted.coins as u32));
            match grant.granted.item {
                Some((item, n)) => {
                    put_u64(&mut bytes, item.index() as u64 + 1);
                    put_u64(&mut bytes, u64::from(n));
                }
                None => put_u64(&mut bytes, 0),
            }
        }
        checksum_bytes(&bytes)
    }
}

/// What must survive for a bag change to survive checkpoint restoration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BagChangeRetention {
    NarrativeFacts,
    RoomOwners(Vec<ambition_characters::control::PlayerSlot>),
}

/// One applied bag and wallet change, with its lifetime authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BagChange {
    pub item: Option<ambition_items::Item>,
    pub gained: u32,
    pub gave: u32,
    pub payer: Option<SimId>,
    pub coins: i32,
    pub written: Option<ambition_platformer2d_shared_tangle::lifecycle::RoomWrite>,
    pub retention: BagChangeRetention,
}

/// Applied inventory changes since the last committed checkpoint.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct BagChangesSinceCheckpoint {
    moves: Vec<BagChange>,
}
impl BagChangesSinceCheckpoint {
    pub fn record(&mut self, change: BagChange) {
        if change.gained > 0 || change.gave > 0 || change.coins != 0 { self.moves.push(change); }
    }
    pub fn retract_room(&mut self, room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, saved_at: u64) {
        self.moves.retain(|change| !change.written.is_some_and(|written| written.retracted_by(room, saved_at)));
    }
    pub fn moves(&self) -> &[BagChange] { &self.moves }
    pub fn after_restore(&self, spared: &[ambition_characters::control::PlayerSlot], keep_facts: bool) -> Self {
        let moves = self.moves.iter().filter_map(|change| {
            let mut change = change.clone();
            match &mut change.retention {
                BagChangeRetention::NarrativeFacts if !keep_facts => return None,
                BagChangeRetention::RoomOwners(owners) => {
                    owners.retain(|owner| spared.contains(owner));
                    if owners.is_empty() { return None; }
                }
                _ => {}
            }
            Some(change)
        }).collect();
        Self { moves }
    }
    pub fn apply_to(&self, bag: &mut ambition_items::OwnedItems, purse: &mut i32, subject: &SimId, items: &ambition_items::ItemCatalog) {
        for change in &self.moves {
            if let Some(item) = change.item {
                if change.gave > 0 { bag.take(item, change.gave); }
                if change.gained > 0 { bag.grant(items, item, change.gained); }
            }
            if change.payer.as_ref() == Some(subject) { *purse = purse.saturating_add(change.coins); }
        }
    }
    pub fn forget_all(&mut self) { self.moves.clear(); }
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_str, put_u64, put_bool};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.moves.len() as u64);
        for change in &self.moves {
            put_bool(&mut bytes, change.item.is_some());
            if let Some(item) = change.item { put_u64(&mut bytes, item.index() as u64); }
            put_u64(&mut bytes, u64::from(change.gained));
            put_u64(&mut bytes, u64::from(change.gave));
            put_str(&mut bytes, change.payer.as_ref().map_or("", |payer| payer.as_str()));
            put_u64(&mut bytes, u64::from(change.coins as u32));
            put_bool(&mut bytes, change.written.is_some());
            if let Some(written) = change.written { put_u64(&mut bytes, u64::from(written.room.ordinal())); put_u64(&mut bytes, written.tick); }
            match &change.retention {
                BagChangeRetention::NarrativeFacts => put_bool(&mut bytes, false),
                BagChangeRetention::RoomOwners(owners) => {
                    put_bool(&mut bytes, true); put_u64(&mut bytes, owners.len() as u64);
                    for owner in owners { put_u64(&mut bytes, u64::from(owner.0)); }
                }
            }
        }
        checksum_bytes(&bytes)
    }
}

/// A committed checkpoint makes every grant, every bag spend and every
/// conversation's move since the last one part of the baseline.
pub fn forget_bag_records_at_checkpoint(
    mut commits: ReplayMessageReader<CheckpointCommitted>,
    mut grants: ResMut<RewardGrantsSinceCheckpoint>,
    mut spends: ResMut<ambition_held_items::BagSpendsSinceCheckpoint>,
    mut conversations: ResMut<BagChangesSinceCheckpoint>,
) {
    // Drained unconditionally, like every other reader of this channel.
    if commits.read().count() > 0 {
        grants.forget_all();
        spends.forget_all();
        conversations.forget_all();
    }
}

/// A checkpoint restore keeps recorded the grants and the bag spends that it
/// keeps (pinned by `restore_pin::pin_item_restore_inputs`), and forgets the others:
/// the restore put their quantities back. A fresh run keeps none.
/// (checkpoint reducer, in `CheckpointDomainApply`)
pub fn keep_the_bag_records_the_restore_keeps(
    inputs: Option<Res<ItemCheckpointRestoreInputs>>,
    mut grants: ResMut<RewardGrantsSinceCheckpoint>,
    mut spends: ResMut<ambition_held_items::BagSpendsSinceCheckpoint>,
    mut conversations: ResMut<BagChangesSinceCheckpoint>,
) {
    let Some(inputs) = inputs else {
        return;
    };
    if *grants != inputs.grants {
        *grants = inputs.grants.clone();
    }
    if *spends != inputs.spends {
        *spends = inputs.spends.clone();
    }
    if *conversations != inputs.changes {
        *conversations = inputs.changes.clone();
    }
}

/// BOSS-REPLAY-RETRACTION (Q51): the mints of a boss defeat that a replay
/// retracted go with it. "If you roll back to before the defeat, you do not
/// have the item."
///
/// A mint names the boss it fell out of (`SpawnOrigin::Dynamic { parent }`).
/// Every live mint of a retracted boss is despawned, and a held one leaves
/// its holder's hand first. The ledger rows of those mints, and of the
/// dormant mints [`RetainedMintRecipes`] describes in a room that is not live, are retracted,
/// so no room build puts one back and the save mirrors drop their rows.
///
/// What a collected mint or the opened reward chest gave is taken back too:
/// its coins leave the wallet of the body that collected them (down to zero,
/// if they were spent), and its item leaves the bag
/// ([`RewardGrantsSinceCheckpoint`]).
#[allow(clippy::too_many_arguments)]
pub fn retract_mints_of_retracted_boss_defeats(
    mut commands: Commands,
    mut retracted: bevy::prelude::MessageReader<ambition_boss_encounter::BossDefeatRetracted>,
    mints: Query<(Entity, &SimId, &SpawnOrigin, Option<&GroundItem>, Option<&ItemCustody>)>,
    mut hands: Query<ambition_combat::hand::RepertoireQuery>,
    retained: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<RetainedMintRecipes>>,
    occurrences: Option<ResMut<ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>>,
    mut grants: ResMut<RewardGrantsSinceCheckpoint>,
    mut wallets: Query<(&SimId, &mut ambition_characters::actor::BodyWallet)>,
    owned: Option<ResMut<ambition_items::OwnedItems>>,
) {
    let (mut bosses, mut placements) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for retracted in retracted.read() {
        bosses.extend(retracted.boss.clone());
        placements.insert(retracted.placement.clone());
    }
    if placements.is_empty() {
        return;
    }
    let mut owned = owned;
    for grant in grants.take_for(&bosses, &placements) {
        if grant.granted.coins != 0 {
            if let Some((_, mut wallet)) = wallets.iter_mut().find(|(id, _)| **id == grant.collector) {
                wallet.add(-grant.granted.coins);
            }
        }
        if let (Some((item, n)), Some(owned)) = (grant.granted.item, owned.as_deref_mut()) {
            owned.take(item, n);
        }
    }
    let fell_out_of_a_retracted_boss =
        |origin: &SpawnOrigin| matches!(origin, SpawnOrigin::Dynamic { parent, .. } if bosses.contains(parent));
    let mut ids: std::collections::BTreeSet<SimId> = std::collections::BTreeSet::new();
    for (entity, sim_id, origin, ground, custody) in &mints {
        if !fell_out_of_a_retracted_boss(origin) {
            continue;
        }
        if let (Some(ItemCustody::Held { holder }), Some(ground)) = (custody, ground) {
            if let Ok(mut repertoire) = hands.get_mut(*holder) {
                if repertoire.held.is_some_and(|held| held.id() == ground.spec.id.as_str()) {
                    ambition_held_items::unequip_held(&mut commands, *holder, &mut repertoire);
                }
            }
        }
        ambition_platformer2d_shared_tangle::lifecycle::despawn_scoped_entity(&mut commands, entity);
        ids.insert(sim_id.clone());
    }
    if let Some(retained) = retained {
        ids.extend(
            retained
                .into_inner()
                .recipes()
                .rows()
                .filter(|(_, description)| fell_out_of_a_retracted_boss(&description.origin))
                .map(|(occurrence, _)| occurrence.clone()),
        );
    }
    if let Some(mut occurrences) = occurrences {
        if ids.iter().any(|sim_id| occurrences.remembers(sim_id)) {
            let _ = occurrences.retract(&ids);
        }
    }
}

/// The item domain's checkpoint contribution: its two private baseline values,
/// their captures, and the item-specific restore of the generic custody
/// relation.
///
/// The host composes this plugin without naming `MintedItemBaseline`,
/// `OwnedItemsBaseline`, or any of these systems. That is the migration's
/// deletion gate: the concrete item census lives with the item domain.
pub struct ItemCheckpointHorizonPlugin;

impl Plugin for ItemCheckpointHorizonPlugin {
    fn build(&self, app: &mut App) {
        let sim = app.sim_schedule();
        // A room rewound takes back the grants it wrote after the tick it
        // was saved at, and the throws it spent from the bag (ISL-2d). The
        // bag is shared: Bob's pickup in another room in the window stays,
        // so the room's own writes are inverted, not the bag restored. The
        // coins are not: the wallet is on the collector's body, which the
        // room's snapshot rewound.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.reward_grants_since_checkpoint",
            // This plugin installs the record (below), so it is always there.
            |world, room, saved_at| {
                let taken = world.resource_mut::<RewardGrantsSinceCheckpoint>().retract_room(room, saved_at);
                if let Some(mut bag) = world.get_resource_mut::<ambition_items::OwnedItems>() {
                    for (item, n) in taken.into_iter().filter_map(|grant| grant.granted.item) {
                        bag.take(item, n);
                    }
                }
            },
        );
        // The bag's side of a conversation's rewind is `BagUsesInRooms`'s;
        // this drops only the record.
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.bag_changes_since_checkpoint",
            // This plugin installs the record (below), so it is always there.
            |world, room, saved_at| {
                world.resource_mut::<BagChangesSinceCheckpoint>().retract_room(room, saved_at);
            },
        );
        ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
            app,
            "resource.bag_spends_since_checkpoint",
            // This plugin installs the record (below), so it is always there.
            |world, room, saved_at| {
                let taken = world.resource_mut::<ambition_held_items::BagSpendsSinceCheckpoint>().retract_room(room, saved_at);
                if let Some(mut bag) = world.get_resource_mut::<ambition_items::OwnedItems>() {
                    for spend in taken {
                        match spend.exchange {
                            ambition_held_items::BagExchange::Spent => bag.put_back(spend.item, 1),
                            ambition_held_items::BagExchange::Pocketed => {
                                bag.take(spend.item, 1);
                            }
                        }
                    }
                }
            },
        );
        // ⭐ THE BASELINES ARE THE SESSION ROOT'S (C03), like the lifecycle
        // pair: a new session is born with an empty checkpoint.
        require_on_session_root::<MintedItemBaseline>(app);
        require_on_session_root::<RetainedMintRecipes>(app);
        require_on_session_root::<OwnedItemsBaseline>(app);
        // Keeping the edge here makes the contribution carry its own scheduling obligation
        // instead of making the host know which item set produces the facts.
        app.configure_sets(
            sim,
            CheckpointCapture.after(super::ItemPickupSet::CoreHeldItems),
        )
        .add_systems(
            sim,
            // Each takes its baseline on a commit.
            (
                capture_minted_item_baseline.run_if(ambition_platformer2d_core::a_message_waits::<CheckpointCommitted>),
                capture_owned_items_baseline.run_if(ambition_platformer2d_core::a_message_waits::<CheckpointCommitted>),
            )
                .in_set(CheckpointCapture),
        )
        // Before anything in the tick mints: a spawner built this tick, or a
        // save adopted this tick, must not hand out a remembered sequence.
        .add_systems(
            sim,
            start_counters_past_remembered_mints.before(super::ItemPickupSet::CoreHeldItems),
        )
        // The mints of a boss defeat a replay retracted, in the replay
        // chain's content slot, after the boss road retracts the defeat. A
        // host can omit the boss plugin, so this plugin also registers the
        // message it reads (registration is idempotent).
        .add_message::<ambition_boss_encounter::BossDefeatRetracted>()
        .add_systems(
            sim,
            retract_mints_of_retracted_boss_defeats
                .run_if(ambition_platformer2d_core::a_message_waits::<ambition_boss_encounter::BossDefeatRetracted>)
                .in_set(ambition_platformer2d_shared_tangle::lifecycle::ContentRoomReplayResetSet)
                .after(ambition_boss_encounter::BossDefeatRetraction),
        )
        .add_systems(
            ambition_combat::events::RestoreConsequences,
            retract_mints_of_retracted_boss_defeats
                .in_set(ambition_combat::events::RestoreConsequenceSet::ReplayContent)
                .after(ambition_boss_encounter::BossDefeatRetraction),
        )
        // What a restore will put back is pinned when it is accepted.
        .add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainPin,
            super::restore_pin::pin_item_restore_inputs,
        )
        .init_resource::<RewardGrantsSinceCheckpoint>()
        .init_resource::<ambition_held_items::BagSpendsSinceCheckpoint>()
        .init_resource::<BagChangesSinceCheckpoint>();
    // The next session's file is its baseline, so a retraction there must
    // take back none of this session's grants, spends or bag moves.
    ambition_platformer2d_shared_tangle::lifecycle::reset_with_each_session::<RewardGrantsSinceCheckpoint>(app);
    ambition_platformer2d_shared_tangle::lifecycle::reset_with_each_session::<ambition_held_items::BagSpendsSinceCheckpoint>(app);
    ambition_platformer2d_shared_tangle::lifecycle::reset_with_each_session::<BagChangesSinceCheckpoint>(app);
    app
        // All checkpoint readers must consume the commit in its simulation frame.
        // LoadWorld clears messages before a replay of the next frame.
        .add_systems(sim, forget_bag_records_at_checkpoint
            .in_set(CheckpointCapture)
            .run_if(ambition_platformer2d_core::a_message_waits::<CheckpointCommitted>))
        // ⭐ INTO THE COMMIT EXECUTOR'S SCHEDULE, not the simulation. Custody
        // materializes and despawns; doing that on a speculative frame for an
        // unconfirmed request is what the confirmed-frame lifecycle exists to
        // prevent. `.chain()` because the entitlement bag and the hand are one
        // decision: the bag is restored first, then custody re-equips out of it.
        //
        // The custody projection runs again after the custody restore. The
        // restore's verification reads `InCustodyOf`, and the restore writes
        // only `ItemCustody`; an object it builds again into a hand has no
        // `InCustodyOf` until the projection runs. In the simulation the
        // projection runs later in the tick, but the verification runs first.
        .add_systems(
            ambition_platformer2d_shared_tangle::lifecycle::CheckpointDomainApply,
            (
                restore_owned_items_to_checkpoint,
                super::restore_custody_to_checkpoint,
                ambition_held_items::project_custody_onto_residency,
                start_the_item_domain_fresh,
                keep_the_bag_records_the_restore_keeps,
                super::clear_item_residue_on_fresh_run.run_if(bevy::prelude::resource_exists::<
                    ambition_platformer2d_shared_tangle::lifecycle::FreshRunRestore,
                >),
            )
                .chain(),
        );
    }
}

/// Adopt every item-domain checkpoint baseline from a loaded file, after
/// `OwnedItems` itself has been restored.
///
/// This is intentionally one function. `OwnedItemsBaseline` once joined capture,
/// restore and rollback but silently missed durable adoption; keeping the item
/// baselines together here makes that omission local to the domain rather than a
/// fifth cross-crate census.
/// The minted descriptions a candidate's construction needs, as a VALUE.
///
/// ⛔⛤ **REVIEW FINDING 2, 2026-09-15: CANDIDATE CONSTRUCTION WAS READING THE
/// LIVE SESSION'S MINTED BASELINE.** `OccurrenceContinuity` needs two descriptors
/// to rebuild a runtime-minted occurrence — the ledger row saying WHERE it is,
/// and the minted description saying WHAT it is. The candidate carried its own
/// ledger and then read A's `MintedItemBaseline` for the second half, so it
/// planned from a MIXED durable horizon: B's whereabouts with A's descriptions.
/// A row of B's that A has never seen cannot be described, so B's first room
/// verifies against a world that is not B's saved world — and the correction
/// arrives after A has been retired, which is post-publication recovery.
pub fn minted_baseline_from_save(data: &AmbitionGameSaveData) -> MintedItemBaseline {
    let mut baseline = MintedItemBaseline::default();
    adopt_checkpoint_baselines_from_save(data, &ambition_items::OwnedItems::default(), 0, Some(&mut baseline), None);
    baseline
}

pub fn adopt_checkpoint_baselines_from_save(
    data: &AmbitionGameSaveData,
    owned: &ambition_items::OwnedItems,
    // The primary body's balance after the load applied the save's.
    purse: i32,
    minted_baseline: Option<&mut MintedItemBaseline>,
    owned_baseline: Option<&mut OwnedItemsBaseline>,
) {
    if let Some(baseline) = minted_baseline {
        let minted = data
            .minted_items()
            .iter()
            .map(|row| {
                (
                    SimId::from_snapshot(row.occurrence.clone()),
                    MintedItemDescription {
                        origin: SpawnOrigin::Dynamic {
                            parent: SimId::from_snapshot(row.parent.clone()),
                            sequence: row.sequence,
                        },
                        held_item: row.held_item.clone(),
                        half_extent: MintedItemDescription::half_extent_of_row(row.half_extent),
                    },
                )
            })
            .collect();
        baseline.adopt(minted);
    }
    if let Some(baseline) = owned_baseline {
        baseline.adopt(owned.clone());
        baseline.adopt_purse(purse);
    }
}

/// The descriptions of every runtime mint that exists, as the durable save's
/// minted rows: the live ones, and the dormant ones (OW3).
///
/// The item domain owns what a minted description means; the session's
/// durable-horizon writer asks this for the rows and writes them in the same
/// call as the occurrence rows they are keyed by, so the save cannot hold a
/// minted row for an occurrence it does not hold.
///
/// An export of [`RetainedMintRecipes`] and nothing else (IR2). The rows were
/// once also the one record of a dormant mint's recipe, read back each time
/// they were rebuilt; no simulation reader reads them now.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MintedItemRows<'w, 's> {
    retained: Option<ambition_platformer2d_shared_tangle::lifecycle::SessionWorldRef<'w, 's, RetainedMintRecipes>>,
    // The recipes the rows were last encoded from, and the rows: a cache of
    // rollback state, not state.
    built: bevy::prelude::Local<'s, Option<(MintedItemBaseline, std::sync::Arc<Vec<PersistedMintedItem>>)>>,
}

impl MintedItemRows<'_, '_> {
    /// The minted rows of the retained recipes.
    ///
    /// ⭐ ENCODED ONLY WHEN THE RECIPES CHANGED (FI9), matched by allocation.
    /// A tick that moves an item but mints or retires none reuses the rows.
    pub fn rows(&mut self) -> std::sync::Arc<Vec<PersistedMintedItem>> {
        let recipes = self.retained.as_ref().map(|retained| retained.recipes().clone()).unwrap_or_default();
        if let Some((built_from, rows)) = self.built.as_ref() {
            if built_from.shares(&recipes) {
                return rows.clone();
            }
        }
        let rows: Vec<PersistedMintedItem> = recipes
            .rows()
            .filter_map(|(occurrence, description)| {
                let SpawnOrigin::Dynamic { parent, sequence } = &description.origin else {
                    return None;
                };
                Some(PersistedMintedItem {
                    occurrence: occurrence.as_str().to_string(),
                    parent: parent.as_str().to_string(),
                    sequence: *sequence,
                    held_item: description.held_item.clone(),
                    half_extent: description.persisted_half_extent(),
                })
            })
            .collect();
        let rows = std::sync::Arc::new(rows);
        *self.built = Some((recipes, rows.clone()));
        rows
    }
}

/// Rollback facet of the item checkpoint contribution.
pub(crate) fn register_checkpoint_rollback_state<R>(registrar: &mut R)
where
    R: RollbackRegistrar,
{
    const OWNER: &str = env!("CARGO_PKG_NAME");

    registrar.rollback_component_clone_checksum::<MintedItemBaseline>(
        OWNER,
        "resource.minted_item_baseline",
        "entity-free minted-instance-description checksum projection",
        MintedItemBaseline::checksum,
    );
    registrar.rollback_component_clone_checksum::<RetainedMintRecipes>(
        OWNER,
        "resource.retained_mint_recipes",
        "entity-free recipe checksum of every live and dormant runtime mint",
        RetainedMintRecipes::checksum,
    );
    registrar.rollback_component_clone_checksum::<OwnedItemsBaseline>(
        OWNER,
        "resource.owned_items_baseline",
        "entity-free stored-quantity and checkpoint purse checksum projection",
        OwnedItemsBaseline::checksum,
    );
    // A collection writes it on a tick, so a rewind across that tick takes
    // the grant back out of the record with the coins out of the wallet.
    registrar.rollback_resource_clone_checksum::<RewardGrantsSinceCheckpoint>(
        OWNER,
        "resource.reward_grants_since_checkpoint",
        "the grants of the pickups collected and the chests opened since the last checkpoint: a retracted boss defeat takes back a mint's and its reward chest's, and a death keeps a placed source's while one of its owners is spared",
        RewardGrantsSinceCheckpoint::checksum,
    );
    // A conversation writes it on a tick.
    registrar.rollback_resource_clone_checksum::<BagChangesSinceCheckpoint>(
        OWNER,
        "resource.bag_changes_since_checkpoint",
        "applied inventory changes and their room, payer and checkpoint retention authority",
        BagChangesSinceCheckpoint::checksum,
    );
    // A throw writes it on a tick, so a rewind across that tick takes the
    // spend back out of the record with the quantity back into the bag.
    registrar.rollback_resource_clone_checksum::<ambition_held_items::BagSpendsSinceCheckpoint>(
        OWNER,
        "resource.bag_spends_since_checkpoint",
        "the quantities of the shared bag that throws made into objects since the last checkpoint: a death keeps the spend of each object it keeps",
        ambition_held_items::BagSpendsSinceCheckpoint::checksum,
    );
}

/// The live descriptions, and each earlier description of a mint that is not
/// live but that the occurrence ledger still has: a dormant mint, placed in a
/// room that is not live or carried by a body that is not.
///
/// The ledger decides how long a dormant description lives (IR2). It goes
/// when the ledger ends the occurrence (consumed, spent) or forgets it
/// (retracted by a checkpoint restore). A carried mint keeps its recipe while
/// its holder is away, so the hand that comes back can be filled again. A
/// composition with no ledger has no dormant mints.
pub fn with_dormant_mints(
    live: BTreeMap<SimId, MintedItemDescription>,
    earlier: BTreeMap<SimId, MintedItemDescription>,
    ledger: Option<&ambition_platformer2d_shared_tangle::lifecycle::AuthoredOccurrences>,
) -> BTreeMap<SimId, MintedItemDescription> {
    let mut described = live;
    let Some(ledger) = ledger else {
        return described;
    };
    use ambition_platformer2d_shared_tangle::lifecycle::OccurrenceWhereabouts;
    for (occurrence, description) in earlier {
        let retained = matches!(
            ledger.whereabouts(&occurrence),
            Some(OccurrenceWhereabouts::Placed { .. } | OccurrenceWhereabouts::InCustody)
        );
        if retained {
            described.entry(occurrence).or_insert(description);
        }
    }
    described
}

/// How to remake every runtime mint that exists RIGHT NOW — in a hand or
/// lying where somebody dropped it.
///
/// The population rule — `SpawnOrigin::Dynamic` — is stated once, so a second describer cannot
/// start describing authored occurrences by accident.
///
/// the two halves are exact complements, which is why the filter read as
/// correct for a year. An in-custody mint is DESCRIBED and unplaced, because
/// the hand supplies where it is. An in-world mint is PLACED and, until now,
/// undescribed. Neither half ever covered the other's case.
///
/// this widens a POPULATION, not a format. `MintedItemDescription` is unchanged, so the
/// baseline's codec, the three rollback baselines and the save version are all untouched by it
/// — the reason recorded cause (*"the description remembers no position"*) mattered is that it
/// implied the opposite.
pub fn live_minted_descriptions(
    carried: &Query<(&SimId, &SpawnOrigin, &GroundItem, &ItemCustody), With<RoomScopedEntity>>,
) -> BTreeMap<SimId, MintedItemDescription> {
    carried
        .iter()
        .filter_map(|(occurrence, origin, ground, _)| {
            // the DISCRIMINATOR IS THE PROVENANCE COMPONENT, never the shape
            // of the id string. `SimId::as_str`'s doc is explicit that the
            // spelling is a legibility convenience and that nothing may recover
            // a fact from it — provenance is `SpawnOrigin` precisely so a change
            // to the id grammar cannot silently change reconstruction.
            matches!(origin, SpawnOrigin::Dynamic { .. }).then(|| {
                (
                    occurrence.clone(),
                    MintedItemDescription {
                        origin: origin.clone(),
                        held_item: ground.spec.id.clone(),
                        half_extent: ground.half_extent,
                    },
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;

    fn horizon_world() -> App {
        let mut app = App::new();
        app.add_message::<CheckpointCommitted>()
            .add_systems(Update, capture_minted_item_baseline);
        ambition_platformer2d_shared_tangle::lifecycle::insert_session_world_component(
            app.world_mut(),
            MintedItemBaseline::default(),
        );
        app
    }

    /// IR2: the item owner retains a dormant mint's recipe without the save,
    /// keeps it while a body that is not live carries it, drops it when the
    /// ledger ends it, and takes it back from the checkpoint when a restore
    /// places it again.
    #[test]
    fn a_dormant_recipe_is_retained_by_its_owner_and_returned_by_its_checkpoint() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            insert_session_world_component, session_world_component, session_world_component_mut,
            AuthoredOccurrences, OccurrenceWhereabouts,
        };
        let mint = SimId::placement("dormant-coconut");
        let recipe = MintedItemDescription {
            origin: SpawnOrigin::Dynamic { parent: SimId::placement("palm"), sequence: 3 },
            held_item: "coconut".into(),
            half_extent: Vec2::new(7.0, 5.5),
        };
        let placed = |ledger: &mut AuthoredOccurrences| {
            ledger.adopt_rows(
                [(mint.clone(), OccurrenceWhereabouts::Placed { room: "trailhead".into(), at: Vec2::new(40.0, 8.0) })]
                    .into_iter()
                    .collect(),
            )
        };
        let mut app = App::new();
        app.init_resource::<AuthoredOccurrences>().add_systems(Update, retain_mint_recipes);
        let mut checkpoint = MintedItemBaseline::default();
        checkpoint.adopt([(mint.clone(), recipe.clone())].into_iter().collect());
        insert_session_world_component(app.world_mut(), (checkpoint, RetainedMintRecipes::default()));
        placed(&mut app.world_mut().resource_mut::<AuthoredOccurrences>());
        let retained = |app: &App| {
            session_world_component::<RetainedMintRecipes>(app.world()).unwrap().recipes().description_of(&mint).cloned()
        };

        app.update();
        assert_eq!(retained(&app), Some(recipe.clone()), "a loaded dormant mint has no retained recipe");

        // Carried by a body that is not live: the hand that comes back needs it.
        *session_world_component_mut::<MintedItemBaseline>(app.world_mut()).unwrap() = MintedItemBaseline::default();
        app.world_mut().resource_mut::<AuthoredOccurrences>().republish_custody([mint.clone()].into_iter().collect());
        app.update();
        assert_eq!(retained(&app), Some(recipe.clone()), "a carried dormant mint lost its recipe");

        // Put down after the checkpoint and ended where it lay: the recipe goes.
        placed(&mut app.world_mut().resource_mut::<AuthoredOccurrences>());
        app.world_mut().resource_mut::<AuthoredOccurrences>().end([mint.clone()]);
        app.update();
        assert_eq!(retained(&app), None, "an ended mint kept its recipe");

        // A restore to a checkpoint that saw it lying there places it again.
        let mut checkpoint = MintedItemBaseline::default();
        checkpoint.adopt([(mint.clone(), recipe.clone())].into_iter().collect());
        *session_world_component_mut::<MintedItemBaseline>(app.world_mut()).unwrap() = checkpoint;
        placed(&mut app.world_mut().resource_mut::<AuthoredOccurrences>());
        app.update();
        assert_eq!(retained(&app), Some(recipe), "the restored placement found no recipe to rebuild from");
    }

    fn minted_baseline(app: &App) -> &MintedItemBaseline {
        ambition_platformer2d_shared_tangle::lifecycle::session_world_component(app.world())
            .expect("the horizon world has a session root with a baseline")
    }

    fn ground(spec_id: &str) -> impl Bundle {
        GroundItem::at_rest(
            ambition_characters::brain::HeldItemSpec {
                id: spec_id.into(),
                melee: None,
                ranged: None,
                use_behavior: ambition_characters::brain::HeldUseBehavior::ThrowOnUse,
            },
            Vec2::new(11.0, 22.0),
            Vec2::splat(18.0),
        )
    }

    fn carried(app: &mut App, occurrence: SimId, origin: SpawnOrigin, spec_id: &str) -> Entity {
        let holder = app.world_mut().spawn_empty().id();
        app.world_mut()
            .spawn((
                occurrence,
                origin,
                ground(spec_id),
                ItemCustody::Held { holder },
                RoomScopedEntity,
            ))
            .id()
    }

    /// A carried runtime mint is described; a carried AUTHORED occurrence is
    /// not.
    ///
    /// both terms are observed, because the failure that matters is a capture
    /// that describes everything: an authored occurrence with a row here would be
    /// rebuilt from a snapshot's copy of its spec instead of from the record that
    /// owns it, and a content edit would stop taking effect.
    #[test]
    fn the_capture_describes_the_minted_and_ignores_the_authored() {
        let mut app = horizon_world();
        let thrower = SimId::player_slot(0);
        let mint = SimId::spawned(&thrower, 0);
        carried(
            &mut app,
            mint.clone(),
            SpawnOrigin::Dynamic {
                parent: thrower.clone(),
                sequence: 0,
            },
            "javelin",
        );
        carried(
            &mut app,
            SimId::placement("ground_axe"),
            SpawnOrigin::Authored {
                source: "hub".into(),
                instance: "ground_axe".into(),
            },
            "axe",
        );

        app.world_mut().write_message(CheckpointCommitted);
        app.update();

        let baseline = minted_baseline(&app);
        assert_eq!(
            baseline.len(),
            1,
            "only the runtime mint owes a description"
        );
        assert_eq!(
            baseline.description_of(&mint),
            Some(&MintedItemDescription {
                origin: SpawnOrigin::Dynamic {
                    parent: thrower,
                    sequence: 0,
                },
                held_item: "javelin".into(),
                half_extent: Vec2::splat(18.0),
            }),
        );
        assert!(baseline
            .description_of(&SimId::placement("ground_axe"))
            .is_none());
    }

    /// IR1: the extent a mint chose is part of its description, and survives
    /// the persisted row. A regrown coconut is a 7 × 5.5 half extent; before,
    /// the capture kept only provenance and spec, and every rebuild made a
    /// 36 × 36 body. A row that names no extent (pre-v12) keeps the default
    /// the old build rebuilt it at.
    #[test]
    fn a_mint_keeps_the_extent_it_was_made_at() {
        let mut app = horizon_world();
        let tree = SimId::placement("palm");
        let coconut = SimId::spawned(&tree, 3);
        let holder = app.world_mut().spawn_empty().id();
        let spec = ambition_characters::brain::HeldItemSpec {
            id: "coconut".into(), melee: None, ranged: None,
            use_behavior: ambition_characters::brain::HeldUseBehavior::ThrowOnUse,
        };
        app.world_mut().spawn((
            coconut.clone(),
            SpawnOrigin::Dynamic { parent: tree, sequence: 3 },
            GroundItem::at_rest(spec, Vec2::new(4.0, 9.0), Vec2::new(7.0, 5.5)),
            ItemCustody::Held { holder },
            RoomScopedEntity,
        ));
        app.world_mut().write_message(CheckpointCommitted);
        app.update();
        let described = minted_baseline(&app).description_of(&coconut).unwrap().clone();
        assert_eq!(described.half_extent, Vec2::new(7.0, 5.5), "the capture keeps the mint's extent");
        let words = described.half_extent_words();
        assert_eq!(MintedItemDescription::half_extent_of_row(Some(words)), described.half_extent,
            "the persisted words are the exact extent");
        assert_eq!(MintedItemDescription::half_extent_of_row(None), ambition_held_items::MINTED_ITEM_HALF_EXTENT,
            "a row that names no extent keeps the default it was rebuilt at");
        assert_eq!(described.persisted_half_extent(), Some(words), "a non-default extent is written");
        let default = MintedItemDescription { half_extent: ambition_held_items::MINTED_ITEM_HALF_EXTENT, ..described };
        assert_eq!(default.persisted_half_extent(), None,
            "the default writes the row an older save holds, so a load does not change the save");
    }

    /// A mint that appears AFTER the commit is not in the baseline.
    ///
    /// Such a map grows forever, and it would describe an object the checkpoint never saw.
    #[test]
    fn a_mint_after_the_commit_has_no_row() {
        let mut app = horizon_world();
        app.world_mut().write_message(CheckpointCommitted);
        app.update();
        assert!(minted_baseline(&app).is_empty());

        let thrower = SimId::player_slot(0);
        let late = SimId::spawned(&thrower, 0);
        carried(
            &mut app,
            late.clone(),
            SpawnOrigin::Dynamic {
                parent: thrower,
                sequence: 0,
            },
            "javelin",
        );
        app.update();

        assert!(
            minted_baseline(&app)
                .description_of(&late)
                .is_none(),
            "nothing was committed after the mint, so the checkpoint cannot know about it"
        );
    }

    /// A later commit with nothing minted overwrites an earlier one's rows.
    ///
    /// Dropping is now correctly a no-op for this row: the object still exists and still has to be
    /// describable. So the fixture states the case the test is actually about — the occurrence
    /// CEASING TO EXIST — and the claim it was written for is unchanged.
    #[test]
    fn committing_with_nothing_minted_clears_the_earlier_rows() {
        let mut app = horizon_world();
        let thrower = SimId::player_slot(0);
        let mint = SimId::spawned(&thrower, 0);
        let item = carried(
            &mut app,
            mint,
            SpawnOrigin::Dynamic {
                parent: thrower,
                sequence: 0,
            },
            "javelin",
        );
        app.world_mut().write_message(CheckpointCommitted);
        app.update();
        assert!(!minted_baseline(&app).is_empty());

        app.world_mut().entity_mut(item).despawn();
        app.world_mut().write_message(CheckpointCommitted);
        app.update();
        assert!(
            minted_baseline(&app).is_empty(),
            "the second checkpoint saw no mint at all and must say so"
        );
    }

    /// A runtime mint lying in the world, dropped rather than carried.
    fn dropped(app: &mut App, occurrence: SimId, origin: SpawnOrigin, spec_id: &str) -> Entity {
        app.world_mut()
            .spawn((
                occurrence,
                origin,
                ground(spec_id),
                ItemCustody::InWorld,
                RoomScopedEntity,
            ))
            .id()
    }

    /// The capture refused anything `InWorld`, and no authored record can describe a thing the
    /// simulation invented, so a minted item put down in a room was lost at the save horizon.
    ///
    /// A unique dropped weapon must persist where it fell.
    #[test]
    fn the_capture_describes_a_dropped_mint_as_well_as_a_carried_one() {
        let mut app = horizon_world();
        let thrower = SimId::player_slot(0);
        let carried_mint = SimId::spawned(&thrower, 0);
        let dropped_mint = SimId::spawned(&thrower, 1);
        carried(
            &mut app,
            carried_mint.clone(),
            SpawnOrigin::Dynamic {
                parent: thrower.clone(),
                sequence: 0,
            },
            "spark_bomb",
        );
        dropped(
            &mut app,
            dropped_mint.clone(),
            SpawnOrigin::Dynamic {
                parent: thrower.clone(),
                sequence: 1,
            },
            "cinder_beacon",
        );
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<CheckpointCommitted>>()
            .write(CheckpointCommitted::default());
        app.update();

        let baseline = minted_baseline(&app);
        assert!(
            baseline.description_of(&carried_mint).is_some(),
            "the carried mint stopped being described, so widening the population \
             traded one case for the other"
        );
        let dropped_row = baseline.description_of(&dropped_mint).expect(
            "a mint lying in a room is described by NOBODY else — no authored \
             record can describe what the simulation invented",
        );
        assert_eq!(dropped_row.held_item, "cinder_beacon");
    }
}

#[cfg(test)]
mod bag_change_tests {
    use super::*;
    use ambition_characters::control::PlayerSlot;
    #[test]
    fn retained_inventory_changes_follow_their_own_authority_and_preserve_currency_only_changes() {
        let payer = SimId::placement("collector");
        let mut history = BagChangesSinceCheckpoint::default();
        for (coins, retention) in [
            (1, BagChangeRetention::NarrativeFacts),
            (2, BagChangeRetention::RoomOwners(vec![PlayerSlot(0)])),
            (4, BagChangeRetention::RoomOwners(vec![PlayerSlot(1)])),
        ] {
            history.record(BagChange { item: None, gained: 0, gave: 0, payer: Some(payer.clone()), coins, written: None, retention });
        }
        let mut bag = ambition_items::OwnedItems::default();
        let mut purse = 0;
        let retained = history.after_restore(&[PlayerSlot(1)], false);
        retained.apply_to(&mut bag, &mut purse, &payer, ambition_items::test_item_catalog());
        assert_eq!(purse, 4);
        assert_eq!(retained.moves().len(), 1);
        let mut purse = 0;
        history.after_restore(&[PlayerSlot(1)], true).apply_to(&mut bag, &mut purse, &payer, ambition_items::test_item_catalog());
        assert_eq!(purse, 5);
        assert!(history.after_restore(&[], false).moves().is_empty());
    }
}
