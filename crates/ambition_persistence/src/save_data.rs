//! Pure save-game data shapes (`AmbitionGameSaveData`, `PersistedEncounter`,
//! `PersistedSwitch`, ability/quest flags) — the vocabulary the save format
//! is built from.
//!
//! These types are pure data + `serde`: no Bevy, file paths, autosave timing,
//! or LDtk. The Bevy-side disk shim that loads/saves them lives in the sibling
//! `crate::save` module. Keeping the shapes I/O-free gives reusable
//! mechanics (encounter defeat, switch latch, ability flags) one canonical form
//! shared across sandbox and any future story / editor tooling.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};


/// The suffix every `OnRest` death flag ends with.
pub const DEAD_UNTIL_REST_SUFFIX: &str = "_dead_until_rest";

/// A room keeps its renewal request until its last live instance closes.
pub const RENEW_ROOM_PREFIX: &str = "room.renew:";

pub fn renew_room_flag(room: &str) -> String {
    format!("{RENEW_ROOM_PREFIX}{room}")
}

/// The prefix of the flag an opened chest that renews on a rest writes
/// ([`chest_renews_on_rest_flag`]); the rest takes them all
/// ([`AmbitionGameSaveData::take_chests_renewed_by_rest`]).
pub const CHEST_RENEWS_ON_REST_PREFIX: &str = "chest_renews_on_rest:";

/// The save flag an opened chest that renews on a rest writes: the chest's
/// authored id, whose spent row the rest takes back so the chest is built
/// closed and full again.
pub fn chest_renews_on_rest_flag(placement: &str) -> String {
    format!("{CHEST_RENEWS_ON_REST_PREFIX}{placement}")
}

// The save owns the spellings of a body's durable fate. The death writer, the
// room construction that reads a fate back, and the rest that clears one must
// use the same id. If two crates each wrote a `format!`, a rename in one would
// make the reader look for a flag the writer no longer writes, and every test
// would stay green.

/// The save flag that a death under a forever-remembered respawn policy
/// writes.
pub fn enemy_dead_flag(id: &str) -> String {
    format!("enemy_{id}_dead")
}

/// The prefix of every erasure flag ([`erased_flag`]).
pub const ERASED_PREFIX: &str = "erased_";

/// The save flag that records that a placement was erased: removed from the
/// world, which is neither a defeat nor a death. Room construction does not
/// build an erased placement; an authored restore clears the flag and the
/// placement is built again (`body/erasure.rs`).
pub fn erased_flag(id: &str) -> String {
    format!("{ERASED_PREFIX}{id}")
}

/// The save flag that a death under an until-rest respawn policy writes. A
/// rest clears it ([`AmbitionGameSaveData::clear_dead_until_rest_flags`]).
pub fn enemy_dead_until_rest_flag(id: &str) -> String {
    format!("enemy_{id}{DEAD_UNTIL_REST_SUFFIX}")
}

/// The save flag that records that this NPC was provoked and stays hostile to
/// the player.
///
/// The flag holds no faction. Room construction rebuilds the person with a
/// grudge against the player, so only a provocation that the player caused can
/// set it.
pub fn npc_hostile_flag(id: &str) -> String {
    format!("npc_{id}_hostile")
}

/// One persisted encounter (e.g. goblin encounter) entry. Only the terminal /
/// in-progress states matter for save reconstruction; `Inactive`
/// reconstructs to "fresh attempt available" without needing an entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedEncounter {
    pub id: String,
    pub state: PersistedEncounterState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersistedEncounterState {
    /// Default for an encounter that has never been triggered, or one
    /// that was reset via a switch. Not usually written to disk —
    /// missing entries reconstruct to this value.
    #[default]
    Untouched,
    /// Cleared all waves. Surviving terminal state.
    Cleared,
    /// Player died. Resets back to `Untouched` on switch reset; written
    /// so a save mid-attempt restores meaningfully.
    Failed,
}

impl PersistedEncounter {
    pub fn new(id: impl Into<String>, state: PersistedEncounterState) -> Self {
        Self {
            id: id.into(),
            state,
        }
    }
}

/// One latched switch entry. Today the sandbox uses these to track
/// "encounter reset switch outside the room"; future puzzle / door
/// switches reuse the same shape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedSwitch {
    pub id: String,
    pub on: bool,
}

impl PersistedSwitch {
    pub fn new(id: impl Into<String>, on: bool) -> Self {
        Self { id: id.into(), on }
    }
}

/// One persisted boss defeat record.
///
/// The terminal state is the same vocabulary as encounters
/// (`Cleared`/`Failed`) so save UIs can render bosses and encounters
/// uniformly. A "phase reached" snapshot would be a separate type;
/// today we only persist the terminal outcome to keep the schema
/// flat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedBossDefeat {
    pub id: String,
    pub state: PersistedEncounterState,
}

impl PersistedBossDefeat {
    pub fn new(id: impl Into<String>, state: PersistedEncounterState) -> Self {
        Self {
            id: id.into(),
            state,
        }
    }
}

/// Persisted progress for a single quest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedQuest {
    pub id: String,
    pub state: PersistedQuestState,
    /// Index of the active step (0-based). Ignored for `NotStarted` /
    /// `Completed` / `Failed` but kept on the wire so the save can
    /// remember mid-quest progress.
    #[serde(default)]
    pub step: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersistedQuestState {
    #[default]
    NotStarted,
    InProgress,
    Completed,
    Failed,
}

impl PersistedQuest {
    pub fn new(id: impl Into<String>, state: PersistedQuestState, step: u8) -> Self {
        Self {
            id: id.into(),
            state,
            step,
        }
    }
}

/// A named on/off world flag. Used for "cutscene_X_seen",
/// "npc_Y_hostile", "tutorial_Z_complete" and other one-shot facts
/// that don't fit the encounter / switch / quest vocabularies.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedFlag {
    pub id: String,
    pub on: bool,
}

impl PersistedFlag {
    pub fn new(id: impl Into<String>, on: bool) -> Self {
        Self { id: id.into(), on }
    }
}

/// Per-dialogue visit counter, one per seat. Incremented every time the
/// sandbox's dialog runner enters the named node. Read by the Yarn binding
/// `visit_count(npc_id)` so authored dialogue can branch on first-time vs.
/// repeat encounters without a per-NPC flag.
///
/// Dialogue history, not a world fact (Q134): Alice may have spoken to an
/// NPC three times and Bob never, and a death does not take a visit back,
/// because what was seen is not what it gave.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedDialogVisit {
    pub id: String,
    pub count: u32,
    /// The seat that had the conversation. A save written before visits
    /// had seats reads as the primary seat's.
    #[serde(default, skip_serializing_if = "is_primary_seat")]
    pub seat: u8,
}

fn is_primary_seat(seat: &u8) -> bool {
    *seat == 0
}

impl PersistedDialogVisit {
    /// The primary seat's visits.
    pub fn new(id: impl Into<String>, count: u32) -> Self {
        Self {
            id: id.into(),
            count,
            seat: 0,
        }
    }
}

/// One owned catalog item, keyed by its stable lowercase `dialog_id` (not the
/// grid index) so the save survives catalog reordering.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedItem {
    pub id: String,
    pub count: u32,
}

impl PersistedItem {
    pub fn new(id: impl Into<String>, count: u32) -> Self {
        Self {
            id: id.into(),
            count,
        }
    }
}

/// Where one runtime occurrence is, as a save file can say it.
///
/// It uses the same vocabulary as the checkpoint horizon: the durable horizon is
/// a serialization of the value that the checkpoint horizon copies.
///
/// It holds no components, velocity, or archetype. A row says where an
/// occurrence is. What it is comes from the authored record, or, for a runtime
/// mint, from [`PersistedMintedItem`]. Component snapshots would tie the save
/// format to ECS layout; that is the job of rollback.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersistedWhereabouts {
    /// In somebody's hands. [`PersistedCustody`] records whose. "Somebody has
    /// it" is enough to stop a room minting a second one.
    InCustody,
    /// Lying in `room`, at integer world pixels.
    ///
    /// Integer pixels, for the same reason as [`PersistedCheckpoint`]: a float
    /// removes the `Eq` derive on `AmbitionGameSaveData`, and a NaN would make
    /// the value-comparing autosave rewrite the file every frame. The live
    /// ledger republishes the exact position when the room loads.
    Placed { room: String, x: i32, y: i32 },
    /// Gone for good, and the world is supposed to remember that.
    ///
    /// Written for a taken pickup authored `Never` (Q154). The format must
    /// express it: otherwise a save silently undoes a terminal disposition.
    /// `a_consumed_occurrence_is_not_resurrected_by_a_load` guards this.
    Consumed,
    /// Where its record puts it, and used up: an opened chest (Q63). Its room
    /// builds it opened, so a load does not close it and re-arm its reward.
    Spent,
}

/// One occurrence's whereabouts, keyed by its `SimId` as a string.
///
/// Absence is the default. A save holds a row only for an occurrence that a
/// system had a reason to write. No row means "author it from the record". The
/// save is not a registry of every occurrence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedOccurrence {
    pub id: String,
    pub whereabouts: PersistedWhereabouts,
    /// Whether this occurrence is a RUNTIME MINT (no authored record builds it).
    /// Provenance, beside the row: an ended mint's `Consumed` row is dropped at
    /// the next checkpoint commit, an authored occurrence's never is. A file
    /// written before this field existed reads `false`, which keeps every row it
    /// had; and an unmarked row serializes exactly as it did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mint: bool,
    /// The address of the room whose authored record makes this occurrence,
    /// when it was noted (it left that room): the room it lies in resolves
    /// that one record. Provenance, beside the row, as `mint` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

impl PersistedOccurrence {
    pub fn new(id: impl Into<String>, whereabouts: PersistedWhereabouts) -> Self {
        Self {
            id: id.into(),
            whereabouts,
            mint: false,
            origin: None,
        }
    }

    /// This row, with the room address its record lives in.
    pub fn from_origin(mut self, origin: Option<String>) -> Self {
        self.origin = origin;
        self
    }

    /// This row, marked as a runtime mint.
    pub fn minted(mut self, mint: bool) -> Self {
        self.mint = mint;
        self
    }
}

/// Which body was carrying which occurrence, both sides by `SimId` string.
///
/// The disk form of
/// `ambition_platformer2d::platformer::lifecycle::CustodyBaseline`. It is
/// separate from [`PersistedOccurrence`] because the two have different owners,
/// and a merged form would let every "was this suppressed?" reader reach a
/// body's inventory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedCustody {
    pub occurrence: String,
    pub custodian: String,
}

impl PersistedCustody {
    pub fn new(occurrence: impl Into<String>, custodian: impl Into<String>) -> Self {
        Self {
            occurrence: occurrence.into(),
            custodian: custodian.into(),
        }
    }
}

/// How to rebuild one instance the SIMULATION minted, which no authored
/// record anywhere can describe.
///
/// ```text
/// identity     occurrence      the occurrence's own SimId
/// provenance   parent+sequence SpawnOrigin::Dynamic — what makes it re-mintable AGAIN
/// definition   held_item       the item spec's authored id — a REFERENCE, not a copy
/// ```
///
/// The provenance lets the next capture find the instance again. Without it,
/// the instance survives one load and is then lost.
///
/// `held_item` is a reference, not a copy of the spec. A copy would override
/// later content edits in every older save.
///
/// There is no position: these rows are held items, and the hand gives the place.
///
/// See the module note on `session::durable_horizon`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedMintedItem {
    pub occurrence: String,
    pub parent: String,
    pub sequence: u64,
    pub held_item: String,
    /// The canonical half extent its mint chose, as exact `f32` bit words
    /// (v12). `None` is a row from an older build, which never stored it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_extent: Option<[u32; 2]>,
}

/// Where the player resumes: the last checkpoint they touched.
///
/// It holds the room, position and physical material at rest.
///
/// Position uses integer world pixels. Material uses validated integer words.
/// Both values have exact equality for save change detection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedCheckpoint {
    pub room_id: String,
    pub x: i32,
    pub y: i32,
    #[serde(default)]
    pub material: ambition_platformer2d_core::frame::BodyMaterialRecord,
}

impl PersistedCheckpoint {
    pub fn new(room_id: impl Into<String>, x: i32, y: i32) -> Self {
        Self {
            room_id: room_id.into(),
            x,
            y,
            material: Default::default(),
        }
    }

    pub fn with_material(mut self, material: ambition_platformer2d_core::frame::BodyMaterial) -> Self {
        self.material = material.record();
        self
    }
}

pub use crate::durable_section::{
    declare_durable_section, CanonicalEncoding, DurableSection, DurableSections, SavedSection, SectionOwner,
    SectionRead, SectionReader, SectionRefusal, UnreadableSection,
};

/// The most recent distinct rooms and the rooms still in use.
/// Keep the active set with the history so that replay sees the same arrivals.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomVisits {
    active: Vec<String>,
    recent: Vec<String>,
}

impl RoomVisits {
    pub fn active(&self) -> &[String] { &self.active }
    pub fn recent(&self) -> &[String] { &self.recent }

    pub fn enter(&mut self, active: Vec<String>) {
        for id in &active {
            if self.active.binary_search(id).is_ok() { continue; }
            self.recent.retain(|old| old != id);
            self.recent.insert(0, id.clone());
        }
        self.recent.truncate(6 + active.len());
        self.active = active;
    }
}

/// Top-level sandbox save. Versioned so a future schema change can
/// migrate or refuse to load gracefully.
///
/// Designed to be open-set / extensible: every collection takes
/// `#[serde(default)]` so older saves load against newer schemas with
/// missing fields filling in as empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmbitionGameSaveData {
    #[serde(default = "default_save_version")]
    pub(crate) version: u32,
    #[serde(default)]
    pub(crate) encounters: Vec<PersistedEncounter>,
    #[serde(default)]
    pub(crate) switches: Vec<PersistedSwitch>,
    #[serde(default)]
    pub(crate) bosses: Vec<PersistedBossDefeat>,
    #[serde(default)]
    pub(crate) quests: Vec<PersistedQuest>,
    #[serde(default)]
    pub room_visits: RoomVisits,
    #[serde(default)]
    pub(crate) flags: Vec<PersistedFlag>,
    /// Per-dialogue-id visit counters. `#[serde(default)]` keeps
    /// older saves loadable: missing field → empty Vec.
    #[serde(default)]
    pub(crate) dialog_visits: Vec<PersistedDialogVisit>,
    /// Owned catalog items (the OoT inventory), keyed by `dialog_id`.
    #[serde(default)]
    pub(crate) items: Vec<PersistedItem>,
    /// Player wallet balance.
    #[serde(default)]
    pub(crate) wallet: i32,
    /// Set once the inventory has been persisted at least once, so a restore can
    /// tell a genuinely-saved-but-empty inventory (sold everything) from a fresh
    /// save (keep the starter set).
    #[serde(default)]
    pub(crate) inventory_saved: bool,
    /// The last checkpoint the player touched, if any. `None` is a fresh run.
    #[serde(default)]
    pub(crate) checkpoint: Option<PersistedCheckpoint>,
    /// What became of each runtime occurrence the world remembers anything
    /// about — the durable half of the whereabouts ledger.
    ///
    /// Sparse: only occurrences that were moved, carried, or ended appear.
    /// All others reconstruct from their authored record.
    ///
    /// ⭐ `Arc`-SHARED (M2): the rows of every room that is not live, so they
    /// grow with the world. A rollback snapshot clones the save each frame;
    /// sharing the rows makes that clone copy a pointer while they are
    /// unchanged, and lets the checksum keep their hash (see
    /// `AmbitionGameSave::checksum`). A setter replaces the whole `Arc`.
    #[serde(default)]
    pub(crate) occurrences: Arc<Vec<PersistedOccurrence>>,
    /// Which body was holding which occurrence when this save was written.
    /// Empty hands is a real answer and writes an empty list.
    #[serde(default)]
    pub(crate) custody: Vec<PersistedCustody>,
    /// How to remake the runtime-minted instances that were in a hand. See
    /// [`PersistedMintedItem`].
    /// `Arc`-shared, for the reason `occurrences` is.
    #[serde(default)]
    pub(crate) minted_items: Arc<Vec<PersistedMintedItem>>,
    /// The session records of extension modules whose schemas the durable
    /// save keeps (`SaveEligibility::Durable`), in key order. See
    /// [`PersistedModuleRecord`].
    #[serde(default)]
    pub(crate) module_records: Vec<PersistedModuleRecord>,
    /// The body records of extension modules whose schemas the durable save
    /// keeps, under each body's durable identity, in (body, key) order. They
    /// outlive the live body: a body built again with that identity takes
    /// them back. See [`PersistedBodyModuleRecord`].
    #[serde(default)]
    pub(crate) body_module_records: Vec<PersistedBodyModuleRecord>,
    /// Each authored NPC life as its body last lived it, so a body built after
    /// a load catches up from what it had done. See [`PersistedLife`].
    #[serde(default)]
    pub(crate) lives: Vec<PersistedLife>,
    /// Each native domain's durable section ([`DurableSection`]), by key: the
    /// version of its shape and the RON text of its value.
    #[serde(default, rename = "durable_sections", skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) sections: BTreeMap<String, SavedSection>,
    /// A v13 save's sections, bare text with no version, read only so that the
    /// v14 migration gives each version 1. Never written.
    #[serde(default, rename = "sections", skip_serializing)]
    pub(crate) legacy_sections: BTreeMap<String, String>,
    /// A v12 save's day clock, read only so that the v13 migration moves it
    /// into its section (`time.day_clock`). Never written.
    #[serde(default, rename = "day_clock", skip_serializing)]
    pub(crate) legacy_day_clock: Option<LegacyDayClock>,
    /// The hours NPC lives booked of each thing at each place, so a body
    /// that catches up after a load does not use a thing another body
    /// already took in that hour. See [`PersistedBooking`].
    #[serde(default)]
    pub(crate) bookings: Vec<PersistedBooking>,
    /// The world's named values, written through the committed world road
    /// (`set_world_value`), in key order. See [`PersistedWorldValue`].
    #[serde(default)]
    pub(crate) world_values: Vec<PersistedWorldValue>,
}

/// One named world value: its key, its value as the extension host encodes
/// it (this crate does not decode it), and its revision, which rises with
/// each write from 1.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersistedWorldValue {
    pub key: String,
    pub value: Vec<u8>,
    pub revision: u64,
}

/// One booking of a thing by NPC lives (`body::life::LifeLedger::bookings`):
/// the place (a room's definition id), the thing, the hour (day * 24 + hour)
/// and how much of it is taken, in thousandths of an hour. Thousandths, for
/// the reason the day clock's section keeps whole seconds: a float removes
/// the `Eq` derive.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersistedBooking {
    pub place: String,
    pub thing: String,
    pub hour: i64,
    pub taken_thousandths: u32,
}

/// The day clock as v7 to v12 kept it, as its own field; read only by the
/// v13 migration. The day clock's section has the same shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LegacyDayClock {
    day: u32,
    seconds: u32,
}

/// One character's life as its body last lived it (`body::life::LifeLedger`):
/// its facts, as the planner's RON text (this crate does not read them), and
/// the (day, hour) it last planned in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersistedLife {
    pub character: String,
    pub facts: String,
    #[serde(default)]
    pub planned_in: Option<(u32, i64)>,
}

/// One extension module record the durable save keeps: the schema it was
/// written under and its values, each in the module ABI's exact wire
/// encoding, with the schema key as text for a reader. A load after the
/// module changed its fields migrates the record by field tag, so the row
/// carries its own schema. A row of a module that is not loaded stays in the
/// save. The extension host reads and writes these bytes
/// (`ambition_extension_host::save`); this crate does not decode them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersistedModuleRecord {
    pub key: String,
    pub schema: Vec<u8>,
    pub record: Vec<u8>,
}

/// One extension module record of a body, kept by the durable save under
/// the body's durable identity (`body`: the `SimId` of an authored or
/// provider-staged occurrence, which the save already names occurrences
/// by). The other fields are a [`PersistedModuleRecord`]'s.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersistedBodyModuleRecord {
    pub body: String,
    pub key: String,
    pub schema: Vec<u8>,
    pub record: Vec<u8>,
}

/// v4 adds `occurrences`, `custody` and `minted_items` — the durable horizon.
/// v5 adds `module_records`. v6 adds `lives`. v7 adds `day_clock`. v8 adds
/// `bookings`. v9 adds checkpoint material. v10 adds `body_module_records`.
/// v11 adds `world_values`. v12 adds each minted item's canonical extent.
/// v13 adds the native domains' durable `sections` and moves `day_clock` into
/// its section; a new section needs no bump (see [`DurableSection`]). v14 gives
/// each section the version of its shape (`durable_sections`).
///
/// The bump is on an additive change. With `#[serde(default)]`, a v4 file loads
/// with an empty list, which is the correct reading. The bump makes a v5 file
/// `FromTheFuture` to a v4 build, so that build does not overwrite it and drop
/// the records it cannot read.
pub const CURRENT_SAVE_VERSION: u32 = 14;

/// What a file with no `version` field actually is: written by a build from
/// before the field existed, i.e. v1.
pub const PRE_VERSIONING_SAVE_VERSION: u32 = 1;

fn default_save_version() -> u32 {
    PRE_VERSIONING_SAVE_VERSION
}

/// What loading a file concluded about its format.
///
/// It is returned, not logged: for an incompatible file the caller must not
/// write over the bytes, and it needs the verdict to know that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveCompatibility {
    /// Already at [`CURRENT_SAVE_VERSION`].
    Current,
    /// Upgraded from an older version, which is named so a log line can say it.
    Migrated { from: u32 },
    /// Written by a newer build. The parsed data is usable, but writing over it
    /// destroys what the newer build knew. The player must not lose that save.
    FromTheFuture { found: u32 },
    /// The file names a schema version with no migration path, including
    /// historical `version: 0` files. Callers must preserve the file and
    /// continue from defaults.
    Unsupported { found: u32 },
}

impl SaveCompatibility {
    /// May this build commit its own state over the file it read?
    pub fn is_writable(self) -> bool {
        !matches!(self, Self::FromTheFuture { .. } | Self::Unsupported { .. })
    }
}

/// A fresh save stamped with the current version. `Default` delegates here so a
/// missing/corrupt file (`load_save`) and a reset (`session::reset`) both produce
/// a `CURRENT_SAVE_VERSION` save, not the `u32::default()` (0) a derive would give.
impl Default for AmbitionGameSaveData {
    fn default() -> Self {
        Self::new()
    }
}

impl AmbitionGameSaveData {
    pub fn new() -> Self {
        Self {
            version: CURRENT_SAVE_VERSION,
            encounters: Vec::new(),
            switches: Vec::new(),
            bosses: Vec::new(),
            quests: Vec::new(),
            room_visits: RoomVisits::default(),
            flags: Vec::new(),
            dialog_visits: Vec::new(),
            items: Vec::new(),
            wallet: 0,
            inventory_saved: false,
            checkpoint: None,
            occurrences: Arc::default(),
            custody: Vec::new(),
            minted_items: Arc::default(),
            module_records: Vec::new(),
            body_module_records: Vec::new(),
            lives: Vec::new(),
            sections: BTreeMap::new(),
            legacy_sections: BTreeMap::new(),
            legacy_day_clock: None,
            bookings: Vec::new(),
            world_values: Vec::new(),
        }
    }

    /// Look up an encounter's state. Missing entries reconstruct to
    /// `Untouched`, matching the wire format default.
    pub fn encounter(&self, id: &str) -> PersistedEncounterState {
        self.encounters
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.state)
            .unwrap_or_default()
    }

    /// Set an encounter's state. Inserts a new entry if needed; replaces existing.
    pub fn set_encounter(&mut self, id: impl Into<String>, state: PersistedEncounterState) {
        let id = id.into();
        if matches!(state, PersistedEncounterState::Untouched) {
            self.encounters.retain(|e| e.id != id);
            return;
        }
        if let Some(existing) = self.encounters.iter_mut().find(|e| e.id == id) {
            existing.state = state;
        } else {
            self.encounters.push(PersistedEncounter { id, state });
        }
    }

    pub fn switch(&self, id: &str) -> bool {
        self.switches
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.on)
            .unwrap_or(false)
    }

    pub fn set_switch(&mut self, id: impl Into<String>, on: bool) {
        let id = id.into();
        if let Some(existing) = self.switches.iter_mut().find(|s| s.id == id) {
            existing.on = on;
        } else {
            self.switches.push(PersistedSwitch { id, on });
        }
    }

    pub fn boss(&self, id: &str) -> PersistedEncounterState {
        self.bosses
            .iter()
            .find(|b| b.id == id)
            .map(|b| b.state)
            .unwrap_or_default()
    }

    /// Whether the boss placement `id` is recorded `Cleared`: the one
    /// predicate for whoever builds a placement or opens a gate on it. A
    /// cleared boss is built defeated.
    pub fn boss_is_cleared(&self, id: &str) -> bool {
        matches!(self.boss(id), PersistedEncounterState::Cleared)
    }

    /// Set a boss's terminal state. `Untouched` removes the entry to
    /// keep the save file compact, mirroring `set_encounter`.
    pub fn set_boss(&mut self, id: impl Into<String>, state: PersistedEncounterState) {
        let id = id.into();
        if matches!(state, PersistedEncounterState::Untouched) {
            self.bosses.retain(|b| b.id != id);
            return;
        }
        if let Some(existing) = self.bosses.iter_mut().find(|b| b.id == id) {
            existing.state = state;
        } else {
            self.bosses.push(PersistedBossDefeat { id, state });
        }
    }

    /// Every recorded quest row. A READER only, as [`Self::flags`] is: quests
    /// are written one at a time through [`Self::set_quest`].
    pub fn quests(&self) -> &[PersistedQuest] {
        &self.quests
    }

    pub fn quest(&self, id: &str) -> (PersistedQuestState, u8) {
        self.quests
            .iter()
            .find(|q| q.id == id)
            .map(|q| (q.state, q.step))
            // An unrecorded quest is in its default state by definition.
            .unwrap_or_default()
    }

    pub fn set_quest(&mut self, id: impl Into<String>, state: PersistedQuestState, step: u8) {
        let id = id.into();
        if matches!(state, PersistedQuestState::NotStarted) {
            self.quests.retain(|q| q.id != id);
            return;
        }
        if let Some(existing) = self.quests.iter_mut().find(|q| q.id == id) {
            existing.state = state;
            existing.step = step;
        } else {
            self.quests.push(PersistedQuest { id, state, step });
        }
    }

    /// The owned-item rows (the OoT inventory).
    pub fn items(&self) -> &[PersistedItem] {
        &self.items
    }

    /// The wallet balance.
    pub fn wallet(&self) -> i32 {
        self.wallet
    }

    /// Whether the inventory has been persisted at least once -- the bit that
    /// separates "sold everything" from "fresh save".
    pub fn inventory_saved(&self) -> bool {
        self.inventory_saved
    }

    /// Replace the inventory triple. The three fields are one fact: items
    /// without `inventory_saved` read as a fresh save on the next load.
    pub fn set_inventory(&mut self, items: Vec<PersistedItem>, wallet: i32) {
        self.items = items;
        self.wallet = wallet;
        self.inventory_saved = true;
    }

    /// The last checkpoint the player touched. `None` is a fresh run.
    pub fn checkpoint(&self) -> Option<&PersistedCheckpoint> {
        self.checkpoint.as_ref()
    }

    /// Record the checkpoint the player just touched.
    pub fn set_checkpoint(&mut self, checkpoint: PersistedCheckpoint) {
        self.checkpoint = Some(checkpoint);
    }

    /// The durable whereabouts rows -- sparse by construction.
    pub fn occurrences(&self) -> &[PersistedOccurrence] {
        &self.occurrences
    }

    /// The durable whereabouts rows as the allocation they are shared in.
    /// Two reads that return one allocation (`Arc::ptr_eq`) read the same rows:
    /// a setter replaces the whole `Arc`, and a shared `Arc` is not written in
    /// place.
    pub fn occurrences_shared(&self) -> &Arc<Vec<PersistedOccurrence>> {
        &self.occurrences
    }

    /// Whether the two saves differ only in what goes on with time: the pixels
    /// of `Placed` rows, and the sections `goes_on` names. The same rows are
    /// `Placed` in the same rooms, and the same sections are there.
    pub fn same_but_for_time(&self, other: &Self, goes_on: impl Fn(&str) -> bool) -> bool {
        let same_row = |a: &PersistedOccurrence, b: &PersistedOccurrence| {
            use PersistedWhereabouts::Placed;
            a == b
                || a.id == b.id && a.mint == b.mint && a.origin == b.origin
                    && matches!((&a.whereabouts, &b.whereabouts), (Placed { room, .. }, Placed { room: other, .. }) if room == other)
        };
        let rows = self.occurrences.len() == other.occurrences.len()
            && self.occurrences.iter().zip(other.occurrences.iter()).all(|(a, b)| same_row(a, b));
        if !rows || !self.sections.keys().eq(other.sections.keys()) {
            return false;
        }
        let mut other = other.clone();
        other.occurrences = self.occurrences.clone();
        for (key, section) in &mut other.sections {
            if goes_on(key) {
                section.clone_from(&self.sections[key]);
            }
        }
        *self == other
    }

    /// This save with each named `Placed` row at a newer position: the
    /// live pose of an object lying in a live room, which the simulation's save
    /// holds only as of its last cut (IR3/IR4). A row is changed only where it
    /// is `Placed` in the room named beside its position. `None` when no row
    /// changes, so the caller writes the save as it is.
    pub fn with_placed_positions(
        &self,
        positions: &std::collections::BTreeMap<String, (String, i32, i32)>,
    ) -> Option<Self> {
        if positions.is_empty() {
            return None;
        }
        let mut changed = false;
        let rows: Vec<PersistedOccurrence> = self
            .occurrences
            .iter()
            .map(|row| match (&row.whereabouts, positions.get(&row.id)) {
                (PersistedWhereabouts::Placed { room, x, y }, Some((at_room, at_x, at_y)))
                    if room == at_room && (x, y) != (at_x, at_y) =>
                {
                    changed = true;
                    PersistedOccurrence {
                        whereabouts: PersistedWhereabouts::Placed { room: room.clone(), x: *at_x, y: *at_y },
                        ..row.clone()
                    }
                }
                _ => row.clone(),
            })
            .collect();
        changed.then(|| {
            let mut joined = self.clone();
            joined.occurrences = Arc::new(rows);
            joined
        })
    }

    /// Who was holding what when this save was written.
    pub fn custody(&self) -> &[PersistedCustody] {
        &self.custody
    }

    /// Replace the durable horizon: the whereabouts rows, who holds what, and
    /// how to remake the runtime mints. One write, because a custody row and a
    /// minted row are keyed by an occurrence. A minted row naming an occurrence
    /// `occurrences` does not hold describes nothing a load could place, and is
    /// not kept.
    pub fn set_durable_horizon(
        &mut self,
        occurrences: Vec<PersistedOccurrence>,
        custody: Vec<PersistedCustody>,
        mut minted_items: Vec<PersistedMintedItem>,
    ) {
        let known: std::collections::BTreeSet<&str> = occurrences.iter().map(|row| row.id.as_str()).collect();
        minted_items.retain(|row| known.contains(row.occurrence.as_str()));
        self.occurrences = Arc::new(occurrences);
        self.custody = custody;
        self.minted_items = Arc::new(minted_items);
    }

    /// How to remake the runtime-minted instances that were in a hand.
    pub fn minted_items(&self) -> &[PersistedMintedItem] {
        &self.minted_items
    }

    /// The minted-item recipes as the allocation they are shared in; see
    /// [`Self::occurrences_shared`].
    pub fn minted_items_shared(&self) -> &Arc<Vec<PersistedMintedItem>> {
        &self.minted_items
    }

    /// The extension module records the durable save keeps.
    pub fn module_records(&self) -> &[PersistedModuleRecord] {
        &self.module_records
    }

    /// Replace the extension module records.
    pub fn set_module_records(&mut self, module_records: Vec<PersistedModuleRecord>) {
        self.module_records = module_records;
    }

    /// The extension module body records the durable save keeps, in
    /// (body, key) order.
    pub fn body_module_records(&self) -> &[PersistedBodyModuleRecord] {
        &self.body_module_records
    }

    /// Replace the extension module body records.
    pub fn set_body_module_records(&mut self, body_module_records: Vec<PersistedBodyModuleRecord>) {
        self.body_module_records = body_module_records;
    }

    /// The NPC lives the save keeps, in character order.
    pub fn lives(&self) -> &[PersistedLife] {
        &self.lives
    }

    /// Replace the NPC lives.
    pub fn set_lives(&mut self, lives: Vec<PersistedLife>) {
        self.lives = lives;
    }

    /// The bookings of NPC lives the save keeps, in key order.
    pub fn bookings(&self) -> &[PersistedBooking] {
        &self.bookings
    }

    /// Replace the bookings of NPC lives.
    pub fn set_bookings(&mut self, bookings: Vec<PersistedBooking>) {
        self.bookings = bookings;
    }

    /// The world's named values, in key order.
    pub fn world_values(&self) -> &[PersistedWorldValue] {
        &self.world_values
    }

    /// The world value named `key`, if one was written.
    pub fn world_value(&self, key: &str) -> Option<&PersistedWorldValue> {
        self.world_values.binary_search_by(|row| row.key.as_str().cmp(key)).ok().map(|at| &self.world_values[at])
    }

    /// Write the world value `key` and return its new revision.
    pub fn put_world_value(&mut self, key: &str, value: Vec<u8>) -> u64 {
        match self.world_values.binary_search_by(|row| row.key.as_str().cmp(key)) {
            Ok(at) => {
                let row = &mut self.world_values[at];
                row.value = value;
                row.revision += 1;
                row.revision
            }
            Err(at) => {
                self.world_values.insert(at, PersistedWorldValue {key: key.to_owned(), value, revision: 1});
                1
            }
        }
    }

    /// Which durable fact families differ between two saves, by name.
    ///
    /// The exhaustive destructure of both sides is the guard. Do not replace it
    /// with field access: it makes the compiler force a decision for each new
    /// family. `version` is excluded because it is schema metadata.
    pub fn families_that_differ(&self, other: &Self) -> Vec<&'static str> {
        let Self {
            version: _,
            encounters,
            switches,
            bosses,
            quests,
            flags,
            room_visits,
            dialog_visits,
            items,
            wallet,
            inventory_saved,
            checkpoint,
            occurrences,
            custody,
            minted_items,
            module_records,
            body_module_records,
            lives,
            sections,
            legacy_sections: _,
            legacy_day_clock: _,
            bookings,
            world_values,
        } = self;
        let Self {
            version: _,
            encounters: o_encounters,
            switches: o_switches,
            bosses: o_bosses,
            quests: o_quests,
            flags: o_flags,
            room_visits: o_room_visits,
            dialog_visits: o_dialog_visits,
            items: o_items,
            wallet: o_wallet,
            inventory_saved: o_inventory_saved,
            checkpoint: o_checkpoint,
            occurrences: o_occurrences,
            custody: o_custody,
            minted_items: o_minted_items,
            module_records: o_module_records,
            body_module_records: o_body_module_records,
            lives: o_lives,
            sections: o_sections,
            legacy_sections: _,
            legacy_day_clock: _,
            bookings: o_bookings,
            world_values: o_world_values,
        } = other;
        let mut differ = Vec::new();
        let mut check = |name: &'static str, same: bool| {
            if !same {
                differ.push(name);
            }
        };
        check("encounters", encounters == o_encounters);
        check("switches", switches == o_switches);
        check("bosses", bosses == o_bosses);
        check("quests", quests == o_quests);
        check("room_visits", room_visits == o_room_visits);
        check("flags", flags == o_flags);
        check("dialog_visits", dialog_visits == o_dialog_visits);
        check("items", items == o_items);
        check("wallet", wallet == o_wallet);
        check("inventory_saved", inventory_saved == o_inventory_saved);
        check("checkpoint", checkpoint == o_checkpoint);
        check("occurrences", occurrences == o_occurrences);
        check("custody", custody == o_custody);
        check("minted_items", minted_items == o_minted_items);
        check("module_records", module_records == o_module_records);
        check("body_module_records", body_module_records == o_body_module_records);
        check("lives", lives == o_lives);
        check("sections", sections == o_sections);
        check("bookings", bookings == o_bookings);
        check("world_values", world_values == o_world_values);
        differ
    }

    /// Every recorded dialogue-visit row. A READER only: counts are advanced
    /// one at a time through [`Self::increment_dialog_visit`].
    pub fn dialog_visits(&self) -> &[PersistedDialogVisit] {
        &self.dialog_visits
    }

    /// Every recorded flag row. A READER only: flags are written one at a time
    /// through [`Self::set_flag`], which is what keeps "who wrote this flag"
    /// answerable. Callers that want one flag should ask [`Self::flag`].
    pub fn flags(&self) -> &[PersistedFlag] {
        &self.flags
    }

    /// Read a family of flags in one pass.
    pub fn active_flags(&self) -> impl Iterator<Item = &str> {
        self.flags.iter().filter(|flag| flag.on).map(|flag| flag.id.as_str())
    }

    pub fn flag(&self, id: &str) -> bool {
        self.flags
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.on)
            .unwrap_or(false)
    }

    pub fn set_flag(&mut self, id: impl Into<String>, on: bool) {
        let id = id.into();
        if !on {
            // Off is the default, so drop the entry. Same as `set_encounter`.
            self.flags.retain(|f| f.id != id);
            return;
        }
        if let Some(existing) = self.flags.iter_mut().find(|f| f.id == id) {
            existing.on = on;
        } else {
            self.flags.push(PersistedFlag { id, on });
        }
    }

    /// How many times the named dialogue has been entered. `0` for
    /// never-visited nodes. Used by Yarn's `visit_count(id)` binding
    /// to drive first-vs-repeat dialogue variants.
    pub fn dialog_visit_count(&self, seat: u8, id: &str) -> u32 {
        self.dialog_visits
            .iter()
            .find(|v| v.seat == seat && v.id == id)
            .map(|v| v.count)
            .unwrap_or(0)
    }

    /// Increment `seat`'s visit counter of the named dialogue (saturating at
    /// `u32::MAX`). It is counted once per conversation, so
    /// `visit_count(id) == 1` means "first visit".
    pub fn increment_dialog_visit(&mut self, seat: u8, id: impl Into<String>) {
        let id = id.into();
        if let Some(existing) = self.dialog_visits.iter_mut().find(|v| v.seat == seat && v.id == id) {
            existing.count = existing.count.saturating_add(1);
        } else {
            self.dialog_visits.push(PersistedDialogVisit { id, count: 1, seat });
        }
    }

    /// Clear every flag whose id ends with [`DEAD_UNTIL_REST_SUFFIX`] — the rest
    /// mechanic reviving the bodies whose policy is `OnRest`. Returns how many
    /// were dropped.
    ///
    /// This is the rest mechanic for `OnRest`. Without a caller, `OnRest`
    /// behaves the same as `DeadStaysDead`.
    pub fn clear_dead_until_rest_flags(&mut self) -> usize {
        self.clear_deaths_where(|_| true)
    }

    pub fn clear_deaths_where(&mut self, includes: impl Fn(&str) -> bool) -> usize {
        let before = self.flags.len();
        self.flags
            .retain(|f| !f.id.strip_suffix(DEAD_UNTIL_REST_SUFFIX).is_some_and(|key| includes(key.strip_prefix("enemy_").unwrap_or(key))));
        before - self.flags.len()
    }

    /// Take every [`chest_renews_on_rest_flag`] that is set, and return the
    /// authored ids of their chests: the rest renews them.
    pub fn take_chests_renewed_by_rest(&mut self) -> Vec<String> {
        self.take_renewing_chests_where(|_| true)
    }

    pub fn take_renewing_chests_where(&mut self, includes: impl Fn(&str) -> bool) -> Vec<String> {
        let mut renewed = Vec::new();
        self.flags.retain(|f| match f.id.strip_prefix(CHEST_RENEWS_ON_REST_PREFIX) {
            Some(sim_id) if includes(sim_id) => {
                if f.on {
                    renewed.push(sim_id.to_owned());
                }
                false
            }
            _ => true,
        });
        renewed
    }

    /// Bring a just-deserialized save up to [`CURRENT_SAVE_VERSION`], reporting
    /// what it found.
    ///
    /// Each step goes from `n` to `n + 1`. The v1 → v2 step is empty but kept,
    /// so that the migration mechanism already exists when a real step is needed.
    #[must_use]
    pub fn migrate(&mut self) -> SaveCompatibility {
        if self.version > CURRENT_SAVE_VERSION {
            return SaveCompatibility::FromTheFuture {
                found: self.version,
            };
        }
        if self.version < PRE_VERSIONING_SAVE_VERSION {
            return SaveCompatibility::Unsupported {
                found: self.version,
            };
        }
        if self.version == CURRENT_SAVE_VERSION {
            return SaveCompatibility::Current;
        }
        let from = self.version;
        while self.version < CURRENT_SAVE_VERSION {
            match self.version {
                // v1 → v2: the added fields are all `#[serde(default)]`, so the
                // upgrade is the version stamp.
                1 => {}
                // v2 → v3: additive; `None` is correct for a v2 file.
                2 => {}
                // v3 → v4: additive; three empty lists is correct for a v3 file.
                3 => {}
                // v4 → v5: additive; no module records is correct for a v4 file.
                4 => {}
                // v5 → v6: additive; no lives is correct for a v5 file (each
                // body starts its life from the book).
                5 => {}
                // v6 → v7: additive; no clock is correct for a v6 file (the
                // session's clock starts at the cycle's start hour).
                6 => {}
                // v7 → v8: additive; no bookings is correct for a v7 file (a
                // body catching up after the load books from an empty hour).
                7 => {}
                // v8 has no checkpoint material. The identity default is its state.
                8 => {}
                // v9 → v10: additive; no body module records is correct for a
                // v9 file (each body's kept records start from their initial
                // values).
                9 => {}
                // v10 → v11: additive; no world values is correct for a v10 file.
                10 => {}
                // v11 → v12: additive. A v11 minted row names no extent; it was
                // rebuilt at the default minted extent, which it keeps.
                11 => {}
                // v12 → v13: the day clock's own field becomes its section.
                12 => {
                    if let Some(clock) = self.legacy_day_clock.take() {
                        if let Ok(text) = ron::ser::to_string(&clock) {
                            self.legacy_sections.insert("time.day_clock".to_owned(), text);
                        }
                    }
                }
                // v13 → v14: each section was its value's text; it becomes
                // version 1 of its shape, the only shape v13 wrote.
                13 => {
                    for (key, text) in std::mem::take(&mut self.legacy_sections) {
                        self.sections.entry(key).or_insert(SavedSection { version: 1, text });
                    }
                }
                // A version bump without a migration step is an incompatibility,
                // not a panic. The caller preserves the bytes and uses defaults.
                other => {
                    return SaveCompatibility::Unsupported { found: other };
                }
            }
            self.version += 1;
        }
        SaveCompatibility::Migrated { from }
    }

    /// Clear all gameplay state while preserving the current schema version.
    pub fn reset_all(&mut self) {
        let Self {
            // Kept: the schema is still the current schema after a reset.
            version: _,
            encounters,
            switches,
            bosses,
            quests,
            flags,
            room_visits,
            dialog_visits,
            items,
            wallet,
            inventory_saved,
            checkpoint,
            occurrences,
            custody,
            minted_items,
            module_records,
            body_module_records,
            lives,
            sections,
            legacy_sections,
            legacy_day_clock,
            bookings,
            world_values,
        } = self;
        encounters.clear();
        switches.clear();
        bosses.clear();
        quests.clear();
        *room_visits = RoomVisits::default();
        flags.clear();
        dialog_visits.clear();
        items.clear();
        *wallet = 0;
        *inventory_saved = false;
        *checkpoint = None;
        *occurrences = Arc::default();
        custody.clear();
        *minted_items = Arc::default();
        module_records.clear();
        body_module_records.clear();
        lives.clear();
        sections.clear();
        legacy_sections.clear();
        *legacy_day_clock = None;
        bookings.clear();
        world_values.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A section a test declares, as a domain would.
    struct TestSection;
    impl DurableSection for TestSection {
        const KEY: &'static str = "test.count";
        type Value = u32;
    }

    /// A SECTION IS THE DOMAIN'S, AND THE SAVE CARRIES ONE IT DOES NOT KNOW.
    /// A section round-trips through the save's RON; a key no build declares
    /// is kept and written back; a v12 file's day clock and a v13 file's bare
    /// sections become version 1 sections.
    #[test]
    fn a_section_round_trips_an_unknown_one_is_kept_and_older_saves_become_versioned_sections() {
        let mut data = AmbitionGameSaveData::new();
        data.write_owned_section(&DurableSections::default().declare::<TestSection>().unwrap(), &7).unwrap();
        data.sections.insert("future.domain".into(), SavedSection { version: 4, text: "(level: 3)".into() });
        let text = ron::ser::to_string(&data).unwrap();
        let back: AmbitionGameSaveData = ron::from_str(&text).unwrap();
        assert_eq!(back.section::<TestSection>(), SectionRead::Read(7));
        assert_eq!(back.section_keys().collect::<Vec<_>>(), ["future.domain", "test.count"]);
        assert_eq!(back, data);

        let version_one = |text: &str| Some(SavedSection { version: 1, text: text.into() });
        let mut v12: AmbitionGameSaveData =
            ron::from_str("(version: 12, day_clock: Some((day: 2, seconds: 30)))").unwrap();
        assert_eq!(v12.migrate(), SaveCompatibility::Migrated { from: 12 });
        assert_eq!(v12.sections.get("time.day_clock").cloned(), version_one("(day:2,seconds:30)"));
        assert!(v12.legacy_day_clock.is_none() && v12.legacy_sections.is_empty());
        let written = ron::ser::to_string(&v12).unwrap();
        assert!(!written.contains("day_clock:") && !written.contains("(sections:"), "old fields are never written");

        let mut v13: AmbitionGameSaveData =
            ron::from_str(r#"(version: 13, sections: {"test.count": "5"})"#).unwrap();
        assert_eq!(v13.migrate(), SaveCompatibility::Migrated { from: 13 });
        assert_eq!(v13.section::<TestSection>(), SectionRead::Read(5));
    }

    #[test]
    fn a_checkpoint_file_keeps_material_without_float_equality() {
        use ambition_platformer2d_core::{frame::BodyMaterial, Vec2};
        let material = BodyMaterial::new(0.5, bevy::math::Mat2::from_cols(-Vec2::X, Vec2::Y)).unwrap();
        let checkpoint = PersistedCheckpoint::new("room", 12, 34).with_material(material);
        let saved = ron::ser::to_string(&checkpoint).unwrap();
        let restored: PersistedCheckpoint = ron::from_str(&saved).unwrap();
        assert_eq!(restored, checkpoint);
        assert_eq!(restored.material.material().record(), material.record());
        let original: PersistedCheckpoint = ron::from_str("(room_id:\"room\",x:12,y:34)").unwrap();
        assert_eq!(original.material, BodyMaterial::IDENTITY.record());
    }

    /// Each arm of `families_that_differ` is checked by name. The exhaustive
    /// destructure catches a missing family but not a swapped pair, such as
    /// `check("bosses", quests == o_quests)`.
    #[test]
    fn every_durable_family_is_reported_under_its_own_name() {
        use std::collections::BTreeSet;
        // (name(s) the mutation should produce, how to make it)
        let cases: Vec<(Vec<&str>, fn(&mut AmbitionGameSaveData))> = vec![
            (vec!["encounters"], |d| {
                d.set_encounter("e", PersistedEncounterState::Cleared)
            }),
            (vec!["switches"], |d| d.set_switch("s", true)),
            (vec!["bosses"], |d| {
                d.set_boss("b", PersistedEncounterState::Cleared)
            }),
            (vec!["quests"], |d| {
                d.set_quest("q", PersistedQuestState::InProgress, 1)
            }),
            (vec!["flags"], |d| d.set_flag("f", true)),
            (vec!["room_visits"], |d| d.room_visits.enter(vec!["home".into()])),
            (vec!["dialog_visits"], |d| d.increment_dialog_visit(0, "dv")),
            (vec!["checkpoint"], |d| {
                d.set_checkpoint(PersistedCheckpoint::new("room", 1, 2))
            }),
            (vec!["module_records"], |d| {
                d.set_module_records(vec![PersistedModuleRecord {
                    key: "test::k@1".into(),
                    schema: vec![1],
                    record: vec![2],
                }])
            }),
            (vec!["body_module_records"], |d| {
                d.set_body_module_records(vec![PersistedBodyModuleRecord {
                    body: "placement:p".into(),
                    key: "test::k@1".into(),
                    schema: vec![1],
                    record: vec![2],
                }])
            }),
            (vec!["sections"], |d| d.write_owned_section(&DurableSections::default().declare::<TestSection>().unwrap(), &7).unwrap()),
            (vec!["world_values"], |d| { d.put_world_value("bridge", vec![1]); }),
            (vec!["bookings"], |d| {
                d.set_bookings(vec![PersistedBooking {
                    place: "room".into(),
                    thing: "bench".into(),
                    hour: 33,
                    taken_thousandths: 250,
                }])
            }),
            (vec!["lives"], |d| {
                d.set_lives(vec![PersistedLife {
                    character: "c".into(),
                    facts: "{}".into(),
                    planned_in: Some((1, 9)),
                }])
            }),
            // These setters write fields that are one fact, so the
            // expectation names every family they touch.
            (vec!["items", "wallet", "inventory_saved"], |d| {
                d.set_inventory(vec![PersistedItem::new("i", 1)], 7)
            }),
            (vec!["occurrences", "custody", "minted_items"], |d| {
                d.set_durable_horizon(
                    vec![PersistedOccurrence::new(
                        "occ",
                        PersistedWhereabouts::InCustody,
                    )],
                    vec![PersistedCustody::new("occ", "slot:0")],
                    vec![PersistedMintedItem {
                        occurrence: "occ".into(),
                        parent: "p".into(),
                        sequence: 0,
                        held_item: "h".into(),
                        half_extent: None,
                    }],
                )
            }),
        ];

        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (expected, mutate) in cases {
            let base = AmbitionGameSaveData::new();
            let mut changed = base.clone();
            mutate(&mut changed);
            let differ = base.families_that_differ(&changed);
            let mut want = expected.clone();
            want.sort_unstable();
            let mut got = differ.clone();
            got.sort_unstable();
            assert_eq!(
                got, want,
                "mutating {expected:?} must report exactly those families; got {differ:?}"
            );
            // ...and the comparison is symmetric.
            let mut back = changed.families_that_differ(&base);
            back.sort_unstable();
            assert_eq!(
                back, want,
                "the difference must not depend on argument order"
            );
            seen.extend(expected);
        }

        // Anti-vacuity: the cases must cover every family the function reports.
        // `version` is excluded in the function itself.
        let all: BTreeSet<&str> = [
            "encounters",
            "switches",
            "bosses",
            "quests",
            "flags",
            "room_visits",
            "dialog_visits",
            "items",
            "wallet",
            "inventory_saved",
            "checkpoint",
            "occurrences",
            "custody",
            "minted_items",
            "module_records",
            "body_module_records",
            "lives",
            "sections",
            "bookings",
            "world_values",
        ]
        .into_iter()
        .collect();
        assert_eq!(seen, all, "a durable family has no case in this test");

        // An unchanged pair reports nothing.
        let a = AmbitionGameSaveData::new();
        assert!(a.families_that_differ(&a.clone()).is_empty());
    }

    #[test]
    fn missing_encounter_reads_untouched() {
        let s = AmbitionGameSaveData::default();
        assert_eq!(
            s.encounter("goblin_encounter"),
            PersistedEncounterState::Untouched
        );
    }

    #[test]
    fn setting_encounter_round_trips() {
        let mut s = AmbitionGameSaveData::new();
        s.set_encounter("goblin_encounter", PersistedEncounterState::Cleared);
        assert_eq!(
            s.encounter("goblin_encounter"),
            PersistedEncounterState::Cleared
        );
        // Resetting to untouched removes the entry to keep the save compact.
        s.set_encounter("goblin_encounter", PersistedEncounterState::Untouched);
        assert!(s.encounters.is_empty());
    }

    #[test]
    fn switch_defaults_to_off() {
        let s = AmbitionGameSaveData::default();
        assert!(!s.switch("reset_switch"));
    }

    #[test]
    fn setting_switch_round_trips() {
        let mut s = AmbitionGameSaveData::new();
        s.set_switch("reset_switch", true);
        assert!(s.switch("reset_switch"));
        s.set_switch("reset_switch", false);
        assert!(!s.switch("reset_switch"));
        assert_eq!(s.switches.len(), 1);
    }

    #[test]
    fn serde_round_trip_preserves_fields() {
        let mut s = AmbitionGameSaveData::new();
        s.set_encounter("goblin_encounter", PersistedEncounterState::Cleared);
        s.set_encounter("boss_room", PersistedEncounterState::Failed);
        s.set_switch("reset_switch", true);
        let serialized = serde_json::to_string(&s).expect("serialize");
        let restored: AmbitionGameSaveData =
            serde_json::from_str(&serialized).expect("deserialize");
        assert_eq!(s, restored);
    }

    /// Every whereabouts variant survives the wire, including `Consumed`,
    /// which has no live producer yet and so no world-side test.
    #[test]
    fn every_whereabouts_variant_round_trips_including_the_terminal_one() {
        let mut s = AmbitionGameSaveData::new();
        s.occurrences = Arc::new(vec![
            PersistedOccurrence::new("placement:carried", PersistedWhereabouts::InCustody),
            PersistedOccurrence::new(
                "placement:dropped",
                PersistedWhereabouts::Placed {
                    room: "portal_bridge".into(),
                    x: -48,
                    y: 96,
                },
            ),
            PersistedOccurrence::new("placement:eaten", PersistedWhereabouts::Consumed),
        ]);
        s.custody = vec![PersistedCustody::new("placement:carried", "player:0")];
        s.minted_items = Arc::new(vec![PersistedMintedItem {
            occurrence: "player:0/3".into(),
            parent: "player:0".into(),
            sequence: 3,
            held_item: "javelin".into(),
            half_extent: None,
        }]);

        let text = ron::ser::to_string_pretty(&s, ron::ser::PrettyConfig::default())
            .expect("serialize as the writer does");
        let restored: AmbitionGameSaveData = ron::from_str(&text).expect("deserialize");
        assert_eq!(
            restored, s,
            "a whereabouts row that does not survive RON is an object the player \
             left somewhere and will not find there"
        );
    }

    /// A v3 file loads with three empty lists and migrates up.
    #[test]
    fn a_v3_save_migrates_up_with_no_occurrence_rows() {
        let json = r#"{"version":3,"wallet":42,"inventory_saved":true}"#;
        let mut s: AmbitionGameSaveData = serde_json::from_str(json).expect("parse");
        assert_eq!(s.migrate(), SaveCompatibility::Migrated { from: 3 });
        assert_eq!(s.version, CURRENT_SAVE_VERSION);
        assert_eq!(s.wallet, 42, "the migration costs the player nothing");
        assert!(s.occurrences.is_empty());
        assert!(s.custody.is_empty());
        assert!(s.minted_items.is_empty());
    }

    /// Without a version field, the file is treated as v1.
    #[test]
    fn a_file_with_no_version_field_is_the_version_from_before_the_field() {
        let json = r#"{"encounters":[],"switches":[]}"#;
        let s: AmbitionGameSaveData = serde_json::from_str(json).expect("parse");
        assert_eq!(s.version, PRE_VERSIONING_SAVE_VERSION);
    }

    #[test]
    fn a_fresh_save_is_stamped_current_and_needs_no_migration() {
        let mut s = AmbitionGameSaveData::new();
        assert_eq!(s.version, CURRENT_SAVE_VERSION);
        assert_eq!(s.migrate(), SaveCompatibility::Current);
    }

    /// The whole point: an old file becomes a current one, and says where it
    /// came from so the log can too.
    #[test]
    fn an_old_save_migrates_up_to_the_current_version() {
        let json = r#"{"version":1,"encounters":[{"id":"goblin_encounter","state":"Cleared"}],"switches":[]}"#;
        let mut s: AmbitionGameSaveData = serde_json::from_str(json).expect("parse");
        assert_eq!(s.migrate(), SaveCompatibility::Migrated { from: 1 });
        assert_eq!(s.version, CURRENT_SAVE_VERSION);
        // Migrating must not cost the player anything it was carrying.
        assert_eq!(
            s.encounter("goblin_encounter"),
            PersistedEncounterState::Cleared
        );
    }

    /// There has never been a defined v0 schema. Treat `version: 0` as
    /// incompatible, not as v1, and do not panic.
    #[test]
    fn an_unsupported_old_version_is_refused_without_mutating_it() {
        let mut s = AmbitionGameSaveData::new();
        s.version = 0;
        s.set_flag("old_progress", true);

        let verdict = s.migrate();
        assert_eq!(verdict, SaveCompatibility::Unsupported { found: 0 });
        assert!(!verdict.is_writable());
        assert_eq!(
            s.version, 0,
            "refusing a schema must not relabel it current"
        );
        assert!(
            s.flag("old_progress"),
            "classification must not erase parsed data"
        );
    }

    /// A file from a newer build must be reported, not adopted, because the
    /// older build writes back what it adopts.
    #[test]
    fn a_save_from_a_newer_build_is_refused_rather_than_adopted() {
        let mut s = AmbitionGameSaveData::new();
        s.version = CURRENT_SAVE_VERSION + 7;
        assert_eq!(
            s.migrate(),
            SaveCompatibility::FromTheFuture {
                found: CURRENT_SAVE_VERSION + 7
            }
        );
        assert!(!s.migrate().is_writable());
        // And it did NOT quietly stamp itself current on the way past.
        assert_eq!(s.version, CURRENT_SAVE_VERSION + 7);
    }

    /// A migration is only worth having if it is total.
    #[test]
    fn every_version_in_range_migrates_to_current() {
        for version in PRE_VERSIONING_SAVE_VERSION..=CURRENT_SAVE_VERSION {
            let mut s = AmbitionGameSaveData::new();
            s.version = version;
            let verdict = s.migrate();
            assert_eq!(
                s.version, CURRENT_SAVE_VERSION,
                "version {version} did not reach the current version: {verdict:?}"
            );
        }
    }

    #[test]
    fn boss_round_trip_and_untouched_removes_entry() {
        let mut s = AmbitionGameSaveData::new();
        s.set_boss("gradient_sentinel", PersistedEncounterState::Cleared);
        assert_eq!(
            s.boss("gradient_sentinel"),
            PersistedEncounterState::Cleared
        );
        s.set_boss("gradient_sentinel", PersistedEncounterState::Untouched);
        assert!(s.bosses.is_empty());
    }

    #[test]
    fn quest_round_trip_and_not_started_removes_entry() {
        let mut s = AmbitionGameSaveData::new();
        s.set_quest("first_steps", PersistedQuestState::InProgress, 1);
        assert_eq!(s.quest("first_steps"), (PersistedQuestState::InProgress, 1));
        s.set_quest("first_steps", PersistedQuestState::Completed, 3);
        assert_eq!(s.quest("first_steps"), (PersistedQuestState::Completed, 3));
        s.set_quest("first_steps", PersistedQuestState::NotStarted, 0);
        assert!(s.quests.is_empty());
    }

    #[test]
    fn flag_round_trip_and_off_removes_entry() {
        let mut s = AmbitionGameSaveData::new();
        assert!(!s.flag("seen_intro_cutscene"));
        s.set_flag("seen_intro_cutscene", true);
        assert!(s.flag("seen_intro_cutscene"));
        s.set_flag("seen_intro_cutscene", false);
        assert!(s.flags.is_empty());
    }

    #[test]
    fn deserialize_v1_save_loads_with_empty_new_collections() {
        // A v1-style save (no bosses/quests/flags fields) must still load,
        // because each collection is `#[serde(default)]`.
        let json = r#"{"version":1,"encounters":[{"id":"goblin_encounter","state":"Cleared"}],"switches":[]}"#;
        let s: AmbitionGameSaveData = serde_json::from_str(json).expect("parse");
        assert_eq!(
            s.encounter("goblin_encounter"),
            PersistedEncounterState::Cleared
        );
        assert!(s.bosses.is_empty());
        assert!(s.quests.is_empty());
        assert!(s.flags.is_empty());
    }

    /// A reset leaves NOTHING behind but the schema version.
    #[test]
    fn reset_all_clears_every_collection() {
        let mut s = AmbitionGameSaveData::new();
        s.set_encounter("a", PersistedEncounterState::Cleared);
        s.set_switch("b", true);
        s.set_boss("c", PersistedEncounterState::Cleared);
        s.set_quest("d", PersistedQuestState::InProgress, 2);
        s.set_flag("e", true);
        s.dialog_visits.push(PersistedDialogVisit::new("f", 3));
        s.items.push(PersistedItem {
            id: "g".to_string(),
            count: 2,
        });
        s.wallet = 400;
        s.inventory_saved = true;
        Arc::make_mut(&mut s.occurrences).push(PersistedOccurrence::new(
            "placement:h",
            PersistedWhereabouts::Placed {
                room: "portal_bridge".into(),
                x: 4,
                y: 5,
            },
        ));
        s.custody
            .push(PersistedCustody::new("placement:h", "player:0"));
        Arc::make_mut(&mut s.minted_items).push(PersistedMintedItem {
            occurrence: "player:0/0".into(),
            parent: "player:0".into(),
            sequence: 0,
            held_item: "javelin".into(),
            half_extent: None,
        });

        s.reset_all();

        assert_eq!(
            s,
            AmbitionGameSaveData::new(),
            "a wholesale reset must leave exactly a fresh save. Anything surviving \
             here is progress a player asked to erase and did not — the original \
             offenders were the wallet, the item list, and the flag that suppresses \
             the starter inventory"
        );
        assert_eq!(s.version, CURRENT_SAVE_VERSION);
    }

    /// No minted-item row names an occurrence the save does not hold, by
    /// construction: the one setter keeps only minted rows whose occurrence it is
    /// handed.
    #[test]
    fn no_minted_row_names_an_occurrence_the_save_does_not_hold() {
        let mut save = AmbitionGameSaveData::new();
        let minted = |occurrence: &str| PersistedMintedItem {
            occurrence: occurrence.to_owned(),
            parent: "placement:parent".to_owned(),
            sequence: 1,
            held_item: "torch".to_owned(),
            half_extent: None,
        };
        save.set_durable_horizon(
            vec![PersistedOccurrence::new(
                "placement:carried",
                // `InCustody` does not say whose; `PersistedCustody` does.
                PersistedWhereabouts::InCustody,
            )],
            vec![PersistedCustody::new("placement:carried", "player:0")],
            vec![minted("placement:carried"), minted("placement:gone")],
        );
        let kept: Vec<&str> = save.minted_items().iter().map(|row| row.occurrence.as_str()).collect();
        assert_eq!(kept, vec!["placement:carried"], "a minted row outlived its occurrence");
    }

    /// Every durable family states whether an admitted ROOM REPLAY retracts it.
    ///
    ///
    /// The replay path has no durable-fact policy of its own. A room replay
    /// changes no durable family by itself; each retraction is a content system.
    /// There is one today: `reset_cut_rope_attempt_on_replay`, which clears a
    /// persisted `cleared` record for cut-rope placements.
    ///
    /// The destructure has no `..`, so a new field fails to compile (E0027) here.
    /// Its author must then decide whether a replay retracts it.
    ///
    /// Current answers:
    /// * `bosses`: retracted for cut-rope placements only. Other `BossSpawn`
    ///   defeats survive a replay (decision 56, open question).
    /// * `encounters`, `switches`, `quests`, `flags`, `dialog_visits`,
    ///   `occurrences`, `custody`, `minted_items`, `items`, `wallet`,
    ///   `checkpoint`, `inventory_saved`: survive. A replay is not a load.
    /// * `version`: schema metadata, not a world fact.
    ///
    /// This is one of three exhaustive destructures over this type
    /// (`families_that_differ`, the clearing path, this one). Do not merge them:
    /// each asks a different question.
    ///
    /// Entity-shaped state needs no answer here, because the rebuild respawns it.
    /// Resource-shaped per-attempt state uses `AttemptScoped`.
    #[test]
    fn every_durable_family_says_whether_a_replay_retracts_it() {
        let data = AmbitionGameSaveData::new();
        // No `..`: this is the whole type, on purpose.
        let AmbitionGameSaveData {
            version,
            encounters,
            switches,
            bosses,
            quests,
            flags,
            room_visits,
            dialog_visits,
            items,
            wallet,
            inventory_saved,
            checkpoint,
            occurrences,
            custody,
            minted_items,
            module_records,
            body_module_records,
            lives,
            sections,
            legacy_sections,
            legacy_day_clock,
            bookings,
            world_values,
        } = &data;

        // Anti-vacuity: a fresh save must hold no durable facts.
        assert_eq!(*version, CURRENT_SAVE_VERSION);
        assert!(
            encounters.is_empty()
                && switches.is_empty()
                && bosses.is_empty()
                && quests.is_empty()
                && flags.is_empty()
                && room_visits.recent().is_empty()
                && dialog_visits.is_empty()
                && occurrences.is_empty()
                && custody.is_empty()
                && minted_items.is_empty()
                && module_records.is_empty()
                && body_module_records.is_empty()
                && lives.is_empty()
                && sections.is_empty()
                && legacy_sections.is_empty()
                && legacy_day_clock.is_none()
                && bookings.is_empty()
                && world_values.is_empty(),
            "a new save carries no durable world facts to retract"
        );
        assert!(
            checkpoint.is_none() && !*inventory_saved && *wallet == 0,
            "and no checkpoint, no saved inventory, no money"
        );
        // `items` is not asserted empty: `new()` seeds a starter inventory.
        let _ = items;
    }
}

/// The saved flag for a dialogue that an interaction has started.
pub fn npc_talked_flag(dialogue_id: &str) -> String {
    format!("npc_{dialogue_id}_talked")
}
