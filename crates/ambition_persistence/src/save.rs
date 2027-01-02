//! Sandbox save game I/O + autosave.
//!
//! The data shape lives in `crate::save_data` (`AmbitionGameSaveData`,
//! `PersistedEncounter`, `PersistedSwitch`). This module is the
//! Bevy-side shim (`AmbitionGameSave` resource) that loads/saves to disk and
//! coordinates autosave.
//!
//! Convention: the save file lives next to `settings.ron` under the
//! OS-conventional data dir. One slot currently stores the mob-lab defeat state
//! and reset-switch position so a session is continuous across restarts.
//!
//! All I/O is non-fatal: a missing file means "fresh sandbox", a
//! corrupt file logs a warning and falls back to defaults. Save writes
//! go through a temp + rename so a crash mid-write can't corrupt the
//! live file.

// ⭐ THE NATIVE ROAD ONLY: `install_save`'s temp-file dance and the tests.
// The browser road goes through `crate::store`, which has no filesystem.
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::path::{Path, PathBuf};

use bevy::log::{info, warn};
use bevy::prelude::*;

use std::sync::Arc;

use crate::save_data::{
    AmbitionGameSaveData, SaveCompatibility, CURRENT_SAVE_VERSION, PRE_VERSIONING_SAVE_VERSION,
};

pub const SANDBOX_SAVE_FILE: &str = "ambition/sandbox_save.ron";

/// The experience whose save is [`SANDBOX_SAVE_FILE`]: its first directory.
/// `ambition_content` asserts that it is Ambition's experience id.
pub const SANDBOX_SAVE_OWNER: &str = "ambition";

/// The save file's name inside its experience's directory.
const SAVE_FILE_NAME: &str = "sandbox_save.ron";

/// Bevy resource holding the live save state. Mutated by the encounter
/// + switch systems; written to disk by `autosave_sandbox_save`.
#[derive(Resource, Clone, Debug, Default)]
pub struct AmbitionGameSave(pub AmbitionGameSaveData, bool);

/// Which boss placements the save records Cleared, as a system parameter, so
/// a spawner that builds a cleared placement defeated reads the save's own
/// answer and names nothing else of it.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ClearedBossPlacements<'w> {
    save: bevy::prelude::Res<'w, AmbitionGameSave>,
}

impl ClearedBossPlacements<'_> {
    pub fn is_cleared(&self, placement_id: &str) -> bool {
        self.save.data().boss_is_cleared(placement_id)
    }
}

impl AmbitionGameSave {
    /// A host can supply a save without a writable file.
    pub fn opened(data: AmbitionGameSaveData) -> Self {
        Self(data, true)
    }

    /// The session can install a checkpoint even for a new game.
    pub fn was_opened(&self) -> bool {
        self.1
    }

    /// Canonical projection of the whole save, for the session checksum.
    ///
    /// It hashes the serde form, not a hand-written field list. The save is an open
    /// set (every collection is `#[serde(default)]`), and a hand list would miss
    /// the next new field. The serde form is also the on-disk form.
    ///
    /// Deterministic: `AmbitionGameSaveData` derives `Eq`, so it holds no floats,
    /// and every collection is an ordered `Vec`.
    ///
    /// RON serialization does not fail. If it did, hashing the error text (not a
    /// fixed `0`) keeps peers that fail differently distinguishable.
    ///
    /// ⭐ THE DORMANT-RECORD ROWS ARE HASHED ONCE PER VERSION (M2). The
    /// occurrence and minted rows grow with every room that is not live, and
    /// serializing them on each rollback frame cost 29 ms with 10,000 of them.
    /// So the checksum is the fold of three hashes: the rest of the save, and
    /// each of the two row sets. A row set's hash is kept with the `Arc` it
    /// was computed from ([`RowsChecksum`]), and is computed again for any
    /// other `Arc`. It is still the hash of the rows' serde form, so two peers
    /// with the same rows agree whatever their memo holds.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::StateHasher;
        let mut rest = self.0.clone();
        let occurrences = std::mem::take(&mut rest.occurrences);
        let minted = std::mem::take(&mut rest.minted_items);
        let mut hasher = StateHasher::default();
        if self.was_opened() { hasher.write(&[1]); }
        for part in [
            serde_checksum(&rest),
            OCCURRENCE_ROWS_CHECKSUM.of(&occurrences),
            MINTED_ROWS_CHECKSUM.of(&minted),
        ] {
            hasher.write(&part.to_le_bytes());
        }
        hasher.finish()
    }

    pub fn data(&self) -> &AmbitionGameSaveData {
        &self.0
    }

    pub fn data_mut(&mut self) -> &mut AmbitionGameSaveData {
        &mut self.0
    }
}

/// The checksum of a value's RON form; a serialization error hashes its text.
fn serde_checksum<T: serde::Serialize>(value: &T) -> u64 {
    use ambition_platformer2d_core::snapshot::checksum_bytes;
    match ron::ser::to_string(value) {
        Ok(text) => checksum_bytes(text.as_bytes()),
        Err(error) => checksum_bytes(error.to_string().as_bytes()),
    }
}

/// The checksum of one `Arc`-shared row set, kept with the `Arc` it was
/// computed from. DERIVED STORAGE, NOT STATE: it holds a clone of that `Arc`,
/// so the allocation is not freed and cannot be written in place
/// (`Arc::make_mut` copies a shared `Arc`). An `Arc` that is the same
/// allocation therefore holds the same rows, and any other `Arc` is hashed
/// again. One slot: the live save and its snapshots share one `Arc` while the
/// rows are unchanged.
struct RowsChecksum<T>(std::sync::Mutex<Option<(Arc<Vec<T>>, u64)>>);

impl<T: serde::Serialize> RowsChecksum<T> {
    const fn new() -> Self {
        Self(std::sync::Mutex::new(None))
    }

    fn of(&self, rows: &Arc<Vec<T>>) -> u64 {
        // No rows costs nothing to hash, and leaves the slot to a row set
        // that does.
        if rows.is_empty() {
            return serde_checksum(&**rows);
        }
        let mut slot = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((held, checksum)) = slot.as_ref() {
            if Arc::ptr_eq(held, rows) {
                return *checksum;
            }
        }
        let checksum = serde_checksum(&**rows);
        *slot = Some((rows.clone(), checksum));
        checksum
    }
}

static OCCURRENCE_ROWS_CHECKSUM: RowsChecksum<crate::save_data::PersistedOccurrence> = RowsChecksum::new();
static MINTED_ROWS_CHECKSUM: RowsChecksum<crate::save_data::PersistedMintedItem> = RowsChecksum::new();

/// Where the sandbox save lives. Reuses the same data-dir resolution
/// as the settings persistence module so both files end up alongside
/// each other.
pub fn save_path() -> PathBuf {
    save_path_under(&crate::settings::platform_paths::data_dir_root())
}

pub fn save_path_under(root: &Path) -> PathBuf {
    root.join(SANDBOX_SAVE_FILE)
}

/// Where experience `owner` keeps its save under `root`: `<owner>/sandbox_save.ron`,
/// which is [`SANDBOX_SAVE_FILE`] for [`SANDBOX_SAVE_OWNER`]. `None` for an id
/// that is not one plain path segment; that experience keeps its save in memory
/// only.
pub fn save_path_for(root: &Path, owner: &str) -> Option<PathBuf> {
    let plain = !owner.is_empty()
        && owner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    plain.then(|| root.join(owner).join(SAVE_FILE_NAME))
}

/// Which experience the live save belongs to, and the saves of the other
/// experiences this process has played.
///
/// One process can host several experiences (the shell launches Ambition,
/// Sanic and Mary-O), and [`AmbitionGameSave`] is one resource. Without an
/// owner, each experience wrote its progress into the save of the one before
/// it. Measured 2026-10-03: a host that had played Sanic and Mary-O reached
/// Ambition with `room_visited_sanic_speedway` and `room_visited_mary_o_1_1`
/// in its save. That save differed from a fresh host's in the peer checksum
/// (Q129), and the autosave wrote those flags into Ambition's file.
///
/// The save is durable data admitted into a session (Q132), so the session
/// activation gives it to its experience: [`hand_the_save_to`].
#[derive(Resource, Debug)]
pub struct SaveOwner {
    current: String,
    parked: std::collections::BTreeMap<String, ParkedSave>,
}

impl Default for SaveOwner {
    /// The startup load reads [`SANDBOX_SAVE_FILE`], so the live save starts
    /// as its owner's.
    fn default() -> Self {
        Self {
            current: SANDBOX_SAVE_OWNER.to_owned(),
            parked: Default::default(),
        }
    }
}

impl SaveOwner {
    /// The experience the live save belongs to.
    pub fn current(&self) -> &str {
        &self.current
    }
}

/// A save put aside while another experience plays, with its file state.
#[derive(Debug)]
struct ParkedSave {
    save: AmbitionGameSave,
    last: LastPersistedSave,
    writable: bool,
}

impl ParkedSave {
    /// The save of an experience that this process has not played: its own
    /// file, or a new save when it has no file. With no `root` (an App that
    /// persists nothing), no file is read.
    fn read(owner: &str, root: Option<&Path>) -> Self {
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        if let Some(path) = root.and_then(|root| save_path_for(root, owner)) {
            adopt_loaded_save(load_save(&path), &path, &mut save, &mut last, &mut writable);
        }
        Self {
            save,
            last,
            writable: writable.0,
        }
    }
}

/// The save that experience `owner` gets when the live save is next given to
/// it. Changes no ownership.
///
/// A session is built before its activation, and the activation is what gives
/// the live save to its experience ([`hand_the_save_to`]). So while a session
/// of another experience is built, the live save is not its save. Measured
/// 2026-10-04: an Ambition session that was built while Sanic played had, for
/// its first 3 frames, an item that Ambition's save says is gone for good.
///
/// The file of `owner` is read one time at most. It is put aside for `owner`,
/// so [`hand_the_save_to`] gives it the same value that its session was built
/// from. If the session is refused, the live save and its owner are as they
/// were.
///
/// When `owner` has the live save, the answer is the live save as it is now.
/// The session that plays can change it before the new session is adopted, so
/// the builder keeps the value and asks [`the_save_of`] again at the
/// activation.
pub fn prepare_the_save_of<'a>(
    owner: &str,
    ownership: &'a mut SaveOwner,
    live: &'a AmbitionGameSave,
    root: Option<&Path>,
) -> &'a AmbitionGameSaveData {
    if ownership.current == owner {
        return &live.0;
    }
    &ownership
        .parked
        .entry(owner.to_owned())
        .or_insert_with(|| ParkedSave::read(owner, root))
        .save.0
}

/// The save that experience `owner` gets at its activation, as it is now.
/// Reads no file and changes nothing.
///
/// `None` when `owner` does not have the live save and no save was prepared
/// for it ([`prepare_the_save_of`]).
///
/// A session of the experience that plays (a restart) is built from the live
/// save some frames before its activation. Its activation gives the save to
/// nobody, so the live save at the activation is the save of the new session.
/// The builder compares that value with the one it built from. Measured
/// 2026-10-05: a save that changed in those frames gave a world built from
/// the earlier save beside the later save.
pub fn the_save_of<'a>(
    owner: &str,
    ownership: &'a SaveOwner,
    live: &'a AmbitionGameSave,
) -> Option<&'a AmbitionGameSaveData> {
    if ownership.current == owner {
        return Some(&live.0);
    }
    ownership.parked.get(owner).map(|parked| &parked.save.0)
}

/// Give the live save to experience `owner`. Returns whether it changed hands.
///
/// The current owner's save is put aside with its file state. `owner` gets
/// back the save it had earlier in this process; if it had none, it gets its
/// own file, or a new save when it has no file. The same experience again
/// keeps the live save as it is, so a single-experience App and a fixture
/// save are not touched. With no `root` (an App that persists nothing), no
/// file is read.
pub fn hand_the_save_to(
    owner: &str,
    ownership: &mut SaveOwner,
    save: &mut AmbitionGameSave,
    last: &mut LastPersistedSave,
    writable: &mut SaveFileWritable,
    root: Option<&Path>,
) -> bool {
    if ownership.current == owner {
        return false;
    }
    let leaving = std::mem::replace(&mut ownership.current, owner.to_owned());
    ownership.parked.insert(
        leaving,
        ParkedSave {
            save: AmbitionGameSave::opened(std::mem::take(&mut save.0)),
            last: std::mem::take(last),
            writable: writable.0,
        },
    );
    let arriving = ownership
        .parked
        .remove(owner)
        .unwrap_or_else(|| ParkedSave::read(owner, root));
    *save = arriving.save;
    *last = arriving.last;
    writable.0 = arriving.writable;
    true
}

/// A save read from disk, together with whether this build may write over it.
///
/// The second field matters most.
#[derive(Clone, Debug)]
pub struct LoadedSave {
    pub data: AmbitionGameSaveData,
    /// False when the file on disk holds something this build must not replace:
    /// a save from an incompatible schema, or bytes it could not parse at all.
    pub writable: bool,
    /// The caller must NOT record it as the persisted shadow — see [`load_save_at_startup`],
    /// where doing exactly that left upgraded files un-upgraded on disk.
    pub upgraded: bool,
    /// Whether the store held a document at this address at all.
    ///
    /// Use this field; do not check `path.exists()` first. That checks the
    /// native filesystem, which on the browser build says "no" for a save in
    /// `localStorage`, so a reload starts fresh and the first autosave
    /// overwrites the player's progress.
    pub present: bool,
}

impl LoadedSave {
    /// A save that came from nowhere (no document yet) — fresh, and writable.
    fn fresh() -> Self {
        Self {
            data: AmbitionGameSaveData::default(),
            writable: true,
            upgraded: false,
            present: false,
        }
    }

    /// A document exists and this build cannot safely replace it.
    fn preserve() -> Self {
        Self {
            data: AmbitionGameSaveData::default(),
            writable: false,
            upgraded: false,
            present: true,
        }
    }
}

/// With no file there, the copy that `install_save` moved aside is read: a
/// stop between its two moves leaves the player's save only in that copy.
pub fn load_save(path: &Path) -> LoadedSave {
    let read = match crate::store::read(path) {
        Err(missing) if missing.kind() == std::io::ErrorKind::NotFound =>
            crate::store::read(&path.with_extension("ron.bak")).map_err(|_| missing),
        read => read,
    };
    interpret_save(path, read)
}

/// [`load_save`] with the read already done, so a test can drive the KEY/VALUE
/// road instead of a temporary directory.
///
/// On native the two stores are the same store, so filesystem tests cannot see
/// browser defects. `a_stored_browser_save_survives_a_reload` uses this to
/// drive the same policy code with a map.
pub fn interpret_save(path: &Path, read: std::io::Result<String>) -> LoadedSave {
    let bytes = match read {
        Ok(s) => s,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return LoadedSave::fresh();
        }
        Err(error) => {
            // The file EXISTS and could not be read (permissions, a bad mount, a transient I/O
            // error).
            warn!(
                target: "ambition_platformer2d::save",
                "could not read save file {}: {error}; playing on a fresh sandbox \
                 and NOT writing over the existing file",
                path.display()
            );
            return LoadedSave::preserve();
        }
    };
    match ron::from_str::<AmbitionGameSaveData>(&bytes) {
        Ok(mut save) => match save.migrate() {
            SaveCompatibility::Current => LoadedSave {
                data: save,
                writable: true,
                upgraded: false,
                present: true,
            },
            SaveCompatibility::Migrated { from } => {
                info!(
                    target: "ambition_platformer2d::save",
                    "migrated save file {} from version {from} to {CURRENT_SAVE_VERSION}",
                    path.display(),
                );
                LoadedSave {
                    data: save,
                    writable: true,
                    // Saying so is what gets them rewritten.
                    upgraded: true,
                    present: true,
                }
            }
            SaveCompatibility::FromTheFuture { found } => {
                // A player who launches an older build must not lose the save
                // from the newer one. It stays on disk; it is not loaded.
                warn!(
                    target: "ambition_platformer2d::save",
                    "save file {} is version {found}, newer than this build's \
                     {CURRENT_SAVE_VERSION}; playing on a fresh sandbox and \
                     leaving the file untouched",
                    path.display(),
                );
                LoadedSave::preserve()
            }
            SaveCompatibility::Unsupported { found } => {
                // A parsed file is not always a known schema. Historical files
                // can contain `version: 0`; the first defined schema is v1.
                // Preserve those bytes, as for a future-version save.
                warn!(
                    target: "ambition_platformer2d::save",
                    "save file {} declares unsupported version {found}; this build \
                     supports save versions {PRE_VERSIONING_SAVE_VERSION} through \
                     {CURRENT_SAVE_VERSION}. Starting with a fresh sandbox and \
                     leaving the file untouched. Rename or delete {} and restart \
                     to allow saving again",
                    path.display(),
                    path.display(),
                );
                LoadedSave::preserve()
            }
        },
        Err(error) => {
            warn!(
                target: "ambition_platformer2d::save",
                "could not parse save file {}: {error}; playing on a fresh sandbox \
                 and NOT writing over the existing file",
                path.display()
            );
            LoadedSave::preserve()
        }
    }
}

/// Write the save, replacing whatever is there.
///
/// A failed save must leave either the old or the new state intact, never
/// neither. Each platform keeps this rule in its own whole function, not with
/// `#[cfg]` on single statements.
pub fn write_save(path: &Path, save: &AmbitionGameSaveData) -> std::io::Result<()> {
    let body = ron::ser::to_string_pretty(save, ron::ser::PrettyConfig::default())
        .map_err(|error| std::io::Error::other(format!("ron serialize: {error}")))?;
    install_save(path, &body)
}

/// Key/value store: a `localStorage` set is one synchronous call. It replaces
/// the value or returns an error and keeps the old one, so no backup is needed.
#[cfg(target_arch = "wasm32")]
fn install_save(path: &Path, body: &str) -> std::io::Result<()> {
    crate::store::write(path, body)
}

/// Filesystem: a write is many syscalls, and a crash between them truncates the
/// file. Write to a temp name, then rename into place. If the rename cannot
/// replace the destination, move the old file aside first and restore it if
/// the install fails.
#[cfg(not(target_arch = "wasm32"))]
fn install_save(path: &Path, body: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("ron.tmp");
    fs::write(&tmp, body)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(_) if path.exists() => {
            let backup = path.with_extension("ron.bak");
            let _ = fs::remove_file(&backup);
            fs::rename(path, &backup)?;
            match fs::rename(&tmp, path) {
                Ok(()) => {
                    let _ = fs::remove_file(&backup);
                    Ok(())
                }
                Err(error) => {
                    // Put the player's save back. Losing the new state is a
                    // recoverable annoyance; losing the old state is not.
                    let _ = fs::rename(&backup, path);
                    Err(error)
                }
            }
        }
        Err(error) => Err(error),
    }
}

/// Whether this session may commit its save to disk.
///
/// Default true, so an app that never loads a file (test fixtures, headless
/// harnesses) keeps saving. Only [`load_save_at_startup`] clears it, when it
/// finds something on disk that it must not destroy.
#[derive(Resource, Clone, Copy, Debug)]
pub struct SaveFileWritable(pub bool);

impl Default for SaveFileWritable {
    fn default() -> Self {
        Self(true)
    }
}

/// A save that the host asks this run to begin with, in place of the file. The
/// run does not write to the file, so it does not replace the player's save.
#[derive(Resource, Clone, Debug)]
pub struct StartingSave(pub AmbitionGameSaveData);

pub fn load_save_at_startup(
    starting: Option<Res<StartingSave>>,
    mut save: ResMut<AmbitionGameSave>,
    mut last: ResMut<LastPersistedSave>,
    mut writable: ResMut<SaveFileWritable>,
    root: Res<crate::PersistenceRoot>,
) {
    let path = save_path_under(&root.0);
    let injected = starting.is_some();
    let loaded = match starting {
        Some(starting) => LoadedSave { data: starting.0.clone(), writable: false, upgraded: false, present: true },
        None => load_save(&path),
    };
    adopt_loaded_save(loaded, &path, &mut save, &mut last, &mut writable);
    if injected { save.1 = true; }
}

/// What startup DOES with what it read.
///
/// It is a free function so the regression test drives the real decision with
/// a [`LoadedSave`] from a key/value map, not a copy of the policy.
pub fn adopt_loaded_save(
    loaded: LoadedSave,
    path: &Path,
    save: &mut AmbitionGameSave,
    last: &mut LastPersistedSave,
    writable: &mut SaveFileWritable,
) {
    // Nothing stored yet. Leave every resource at its default. Keep the shadow
    // empty, so the first autosave commits the opening state.
    if !loaded.present {
        return;
    }
    let upgraded = loaded.upgraded;
    // Preserve an unreadable file. Its fallback starts a new game.
    *save = AmbitionGameSave(loaded.data, loaded.writable);
    writable.0 = loaded.writable;
    // The shadow represents stored state. After an in-memory migration, leave it
    // empty so the first autosave commits the upgraded schema.
    last.persisted = if upgraded { None } else { Some(save.0.clone()) };
    if loaded.writable {
        info!(
            target: "ambition_platformer2d::save",
            "loaded sandbox save from {}",
            path.display()
        );
    } else {
        // The `warn!` in `load_save` says why; this says what it costs the player
        // for the rest of the session.
        warn!(
            target: "ambition_platformer2d::save",
            "this session will not write to {} — progress made now is NOT being saved",
            path.display()
        );
    }
}

/// What was last committed to disk. The autosave compares against this
/// instead of asking Bevy whether the resource was touched.
///
/// Change detection is the wrong throttle under a rollback host. GGRS restore
/// writes `AmbitionGameSave` on every rewind, so `is_changed()` is almost always
/// true. Also, a system that runs and declines to write consumes the change, so
/// a real change can be lost. A value comparison asks the right question: is
/// what is on disk still correct?
#[derive(Resource, Clone, Debug, Default)]
//  see `LastPersistedSettings`: the type is platform-identical because the wasm
// no-op systems take it as a parameter; only the native writer reads the value.
pub struct LastPersistedSave {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    persisted: Option<AmbitionGameSaveData>,
    /// The value that the store refused, so it is not retried forever.
    ///
    /// The shadow advances only on success. Without this, one refusal (full
    /// disk, blocked browser site data) makes the system re-write and re-warn
    /// every frame. With it, there is one attempt per distinct state, and a
    /// transient failure retries when anything changes.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    refused: Option<(AmbitionGameSaveData, PlacedPositions)>,
    /// The live poses joined into the last write (IR4): the file holds
    /// `persisted` with these positions. A change to them alone is pose-only
    /// output, which waits for [`POSE_ONLY_OUTPUT_INTERVAL`].
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    positions: PlacedPositions,
    /// When the last write landed, in monotonic host time. `None` before the
    /// first write, so pose-only output is never held back from a file that
    /// was not written in this process.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    written_at: Option<std::time::Duration>,
}

/// The live position of each object lying in a live room, by occurrence id:
/// the room its row names and its pixels. What the file joins into the
/// simulation's save, whose `Placed` rows hold the last cut (IR3).
pub type PlacedPositions = std::collections::BTreeMap<String, (String, i32, i32)>;

/// The longest a pose-only change waits for the disk (IR4): a disclosed
/// crash-resume freshness tradeoff, not a measured optimum and not a gameplay
/// clock. A change to anything else in the save is written at the first
/// confirmed opportunity, with the current poses.
pub const POSE_ONLY_OUTPUT_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

/// Where the objects the live save places in a live room are now (IR4),
/// published host-side from the latest confirmed world by the domain that owns
/// them. Not rollback state and not in any checksum: it decides only what the
/// file says, never which simulation facts exist.
///
/// It names the save owner whose world it was read from, so a value left from
/// the experience that played is never joined into another's save.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct DurablePoseOverlay {
    owner: String,
    positions: PlacedPositions,
}

impl DurablePoseOverlay {
    pub fn new(owner: &str, positions: PlacedPositions) -> Self {
        Self { owner: owner.to_owned(), positions }
    }

    /// The positions to join into `owner`'s save: none for another owner.
    pub fn positions_for(&self, owner: &str) -> &PlacedPositions {
        static NONE: PlacedPositions = PlacedPositions::new();
        if self.owner == owner {
            &self.positions
        } else {
            &NONE
        }
    }
}

/// The autosave of this frame is written, or it had nothing to write. A domain
/// that adds to the save publishes it before.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SaveWritten;

/// The confirmation gate matters most. A rollback host advances frames on a
/// guess at what a remote peer did, so the world can hold state that will be
/// rewound. A save file outlives the session, so writing that state records a
/// guess as history.
///
/// Under a rollback session the autosave waits for a moment with no
/// outstanding predictions. If that moment never comes, not saving is correct.
///
/// ⭐ WHAT IS WRITTEN WHEN (IR4). A change to the save itself (progress,
/// custody, a disposition, a checkpoint, a room retirement's cut) is written at
/// the first confirmed opportunity. A change only to where objects lie in a
/// live room ([`DurablePoseOverlay`]), or to what goes on with time
/// ([`AmbitionGameSaveData::same_but_for_time`]), is written at most once per
/// [`POSE_ONLY_OUTPUT_INTERVAL`]: a maximum interval, not a debounce, so
/// continuous motion still reaches the disk. Every write joins the current
/// poses, so a prompt write satisfies a pending pose write too.
pub fn autosave_sandbox_save(
    save: Res<AmbitionGameSave>,
    mut last: ResMut<LastPersistedSave>,
    writable: Res<SaveFileWritable>,
    root: Res<crate::PersistenceRoot>,
    owner: Res<SaveOwner>,
    overlay: Option<Res<DurablePoseOverlay>>,
    time: Option<Res<bevy::time::Time<bevy::time::Real>>>,
    sections: Option<Res<crate::durable_section::DurableSections>>,
    // How the save was other than the file at the last look. The whole
    // save is compared, so it is looked at again only after a write to either.
    mut unsaved: Local<Option<Unsaved>>,
) {
    // Startup found a file this build must not replace (newer build, or
    // unparseable bytes). Without this check, the first write destroys it.
    if !writable.0 {
        return;
    }
    let positions = overlay.as_deref().map_or(&EMPTY_POSITIONS, |overlay| overlay.positions_for(owner.current()));
    let change = match *unsaved {
        Some(unsaved) if !save.is_changed() && !last.is_changed() => unsaved,
        _ => match &last.persisted {
            Some(file) if *file == save.0 => Unsaved::Nothing,
            Some(file) if file.same_but_for_time(&save.0, |key| {
                sections.as_ref().is_some_and(|sections| sections.goes_on_with_time(key))
            }) => Unsaved::Time,
            _ => Unsaved::Progress,
        },
    };
    *unsaved = Some(change);
    if change == Unsaved::Nothing && last.positions == *positions {
        return;
    }
    let now = time.as_deref().map(|time| time.elapsed());
    // Only poses and time moved: wait for the interval since the last write.
    if change != Unsaved::Progress {
        if let (Some(now), Some(written)) = (now, last.written_at) {
            if now < written + POSE_ONLY_OUTPUT_INTERVAL {
                return;
            }
        }
    }
    // Already tried this exact state and the store said no. Saying so again
    // every frame neither persists it nor tells the player anything new.
    if last.refused.as_ref().is_some_and(|(data, at)| data == &save.0 && at == positions) {
        return;
    }
    // The live save's own file, not Ambition's: see `SaveOwner`.
    let Some(path) = save_path_for(&root.0, owner.current()) else {
        return;
    };
    let positions = positions.clone();
    write_the_cut(&path, &save.0, positions, &mut last, now);
    *unsaved = None;
}

/// How the live save is other than its file.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsaved {
    Nothing,
    /// Only in what goes on with time.
    Time,
    Progress,
}

static EMPTY_POSITIONS: PlacedPositions = PlacedPositions::new();

/// Write `save` with `positions` joined, and record what the file now holds.
fn write_the_cut(
    path: &Path,
    save: &AmbitionGameSaveData,
    positions: PlacedPositions,
    last: &mut LastPersistedSave,
    now: Option<std::time::Duration>,
) -> bool {
    let joined = save.with_placed_positions(&positions);
    match write_save(path, joined.as_ref().unwrap_or(save)) {
        Ok(()) => {
            last.persisted = Some(save.clone());
            last.positions = positions;
            last.written_at = now;
            last.refused = None;
            true
        }
        Err(error) => {
            last.refused = Some((save.clone(), positions));
            warn!(
                target: "ambition_platformer2d::save",
                "failed to write save file {}: {error}",
                path.display()
            );
            false
        }
    }
}

/// Write the live save's latest cut now, whatever the interval (IR4): the
/// graceful end of its owner's play, a switch to another experience or a
/// quit. Writes nothing when the file already holds it, when this build must
/// not replace the file, or with no root. A crash or an abrupt browser close
/// gets no flush; the interval bounds what it loses.
///
/// The caller decides that the world is confirmed: a speculative cut is never
/// written, at a deadline or at a quit.
pub fn flush_the_save(
    save: &AmbitionGameSave,
    last: &mut LastPersistedSave,
    writable: &SaveFileWritable,
    root: Option<&Path>,
    owner: &SaveOwner,
    overlay: Option<&DurablePoseOverlay>,
    now: Option<std::time::Duration>,
) {
    let positions = overlay.map_or(&EMPTY_POSITIONS, |overlay| overlay.positions_for(owner.current()));
    if !writable.0 || (last.persisted.as_ref() == Some(&save.0) && last.positions == *positions) {
        return;
    }
    let Some(path) = root.and_then(|root| save_path_for(root, owner.current())) else {
        return;
    };
    write_the_cut(&path, &save.0, positions.clone(), last, now);
}

/// Give the live save to `owner` after writing the outgoing owner's latest
/// cut (IR4). The outgoing save is parked with its poses joined, so the
/// experience gets them back if it plays again in this process. `confirmed`
/// is false while the world holds a prediction: then nothing is written and
/// the save is parked as the simulation holds it.
#[allow(clippy::too_many_arguments)]
pub fn hand_over_the_save(
    owner: &str,
    ownership: &mut SaveOwner,
    save: &mut AmbitionGameSave,
    last: &mut LastPersistedSave,
    writable: &mut SaveFileWritable,
    root: Option<&Path>,
    overlay: Option<&DurablePoseOverlay>,
    confirmed: bool,
    now: Option<std::time::Duration>,
) -> bool {
    if ownership.current == owner {
        return false;
    }
    if confirmed {
        flush_the_save(save, last, writable, root, ownership, overlay, now);
        let positions = overlay.map_or(&EMPTY_POSITIONS, |overlay| overlay.positions_for(ownership.current()));
        if let Some(joined) = save.0.with_placed_positions(positions) {
            // The file holds exactly this when the flush wrote it (or had).
            let on_disk = last.persisted.as_ref() == Some(&save.0) && last.positions == *positions;
            save.0 = joined;
            if on_disk {
                last.persisted = Some(save.0.clone());
                last.positions = PlacedPositions::new();
            }
        }
    }
    hand_the_save_to(owner, ownership, save, last, writable, root)
}

/// Everything a host needs to give the live save to another experience,
/// with the outgoing owner's flush (IR4): one parameter, so a host names no
/// persistence internals and no confirmation type.
#[derive(bevy::ecs::system::SystemParam)]
pub struct SaveHandover<'w> {
    ownership: ResMut<'w, SaveOwner>,
    save: ResMut<'w, AmbitionGameSave>,
    last: ResMut<'w, LastPersistedSave>,
    writable: ResMut<'w, SaveFileWritable>,
    /// Absent in an App that persists nothing: no file is read or written.
    root: Option<Res<'w, crate::PersistenceRoot>>,
    overlay: Option<Res<'w, DurablePoseOverlay>>,
    boundary: Option<Res<'w, ambition_platformer2d_core::ConfirmedFrameBoundary>>,
    time: Option<Res<'w, bevy::time::Time<bevy::time::Real>>>,
}

impl SaveHandover<'_> {
    /// [`hand_over_the_save`] to `owner`. Returns whether it changed hands.
    pub fn hand_to(&mut self, owner: &str) -> bool {
        let confirmed = self.boundary.as_deref().is_none_or(|boundary| boundary.fully_confirmed());
        let now = self.time.as_deref().map(|time| time.elapsed());
        hand_over_the_save(
            owner,
            &mut self.ownership,
            &mut self.save,
            &mut self.last,
            &mut self.writable,
            self.root.as_deref().map(|root| root.0.as_path()),
            self.overlay.as_deref(),
            confirmed,
            now,
        )
    }
}

/// The quit's flush (IR4): `AppExit` was written this frame, so the last
/// confirmed cut, with its poses, reaches the live owner's file before the
/// process ends.
pub fn flush_the_save_on_exit(
    save: Res<AmbitionGameSave>,
    mut last: ResMut<LastPersistedSave>,
    writable: Res<SaveFileWritable>,
    root: Res<crate::PersistenceRoot>,
    owner: Res<SaveOwner>,
    overlay: Option<Res<DurablePoseOverlay>>,
    time: Option<Res<bevy::time::Time<bevy::time::Real>>>,
) {
    flush_the_save(
        &save,
        &mut last,
        &writable,
        Some(root.0.as_path()),
        &owner,
        overlay.as_deref(),
        time.as_deref().map(|time| time.elapsed()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_data::PersistedEncounterState;

    fn temp_root(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("ambition_save_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    /// A save with one axe lying in `hall` at (0, 0), as the simulation holds
    /// its row, and an overlay that places it at `x` now.
    fn axe_save() -> AmbitionGameSave {
        use crate::save_data::{PersistedOccurrence, PersistedWhereabouts};
        let mut save = AmbitionGameSave::default();
        save.0.set_durable_horizon(
            vec![PersistedOccurrence::new("axe", PersistedWhereabouts::Placed { room: "hall".into(), x: 0, y: 0 })],
            Vec::new(),
            Vec::new(),
        );
        save
    }

    fn axe_at(x: i32) -> DurablePoseOverlay {
        DurablePoseOverlay::new(SANDBOX_SAVE_OWNER, [("axe".to_owned(), ("hall".to_owned(), x, 0))].into_iter().collect())
    }

    fn axe_x_in(path: &Path) -> Option<i32> {
        use crate::save_data::PersistedWhereabouts;
        load_save(path).data.occurrences().iter().find(|row| row.id == "axe").and_then(|row| match row.whereabouts {
            PersistedWhereabouts::Placed { x, .. } => Some(x),
            _ => None,
        })
    }

    /// IR4: a pose-only change waits for the interval; a change to the save
    /// itself is written at once, with the current poses joined.
    ///
    /// The axe moves to x=5 0.2 s after the first write: the file keeps x=0.
    /// At 1.1 s, the interval has passed: the file says x=5. It moves to x=9
    /// and a flag is set at 1.2 s: the flag is a semantic change, so the file
    /// says x=9 at once, although the pose interval has not passed again.
    #[test]
    fn a_pose_only_change_waits_for_the_interval_and_a_semantic_change_does_not() {
        let root = temp_root("ir4_interval");
        let path = save_path_under(&root);
        let start = std::time::Instant::now();
        let mut app = App::new();
        app.insert_resource(crate::PersistenceRoot::at(root.clone()))
            .insert_resource(axe_save())
            .insert_resource(LastPersistedSave::default())
            .insert_resource(SaveFileWritable::default())
            .insert_resource(SaveOwner::default())
            .insert_resource(axe_at(0))
            .insert_resource(bevy::time::Time::<bevy::time::Real>::new(start))
            .add_systems(Update, autosave_sandbox_save);
        let at = |app: &mut App, seconds: f32| {
            app.world_mut()
                .resource_mut::<bevy::time::Time<bevy::time::Real>>()
                .update_with_instant(start + std::time::Duration::from_secs_f32(seconds));
        };
        at(&mut app, 0.0);
        app.update();
        assert_eq!(axe_x_in(&path), Some(0), "premise: the first write lands");
        app.insert_resource(axe_at(5));
        at(&mut app, 0.2);
        app.update();
        assert_eq!(axe_x_in(&path), Some(0), "a pose-only change was written before its interval");
        at(&mut app, 1.1);
        app.update();
        assert_eq!(axe_x_in(&path), Some(5), "a pose-only change never reached the file after its interval");
        app.insert_resource(axe_at(9));
        app.world_mut().resource_mut::<AmbitionGameSave>().0.set_flag("lever", true);
        at(&mut app, 1.2);
        app.update();
        let file = load_save(&path).data;
        assert!(file.flag("lever"), "a semantic change waited for the pose interval");
        assert_eq!(axe_x_in(&path), Some(9), "a semantic write did not carry the current poses");
        let _ = fs::remove_dir_all(&root);
    }

    /// A section that goes on with time waits for the interval alone, and the
    /// file has it as soon as progress is written.
    #[test]
    fn what_goes_on_with_time_waits_for_the_interval() {
        use crate::durable_section::{DurableSection, SectionRead};
        struct Walked;
        impl DurableSection for Walked {
            const KEY: &'static str = "test.walked";
            const GOES_ON_WITH_TIME: bool = true;
            type Value = u32;
        }
        let root = temp_root("goes_on_with_time");
        let path = save_path_under(&root);
        let start = std::time::Instant::now();
        let mut app = App::new();
        let owner = crate::durable_section::declare_durable_section::<Walked>(&mut app);
        app.insert_resource(crate::PersistenceRoot::at(root.clone()))
            .init_resource::<AmbitionGameSave>()
            .init_resource::<LastPersistedSave>()
            .init_resource::<SaveFileWritable>()
            .init_resource::<SaveOwner>()
            .insert_resource(bevy::time::Time::<bevy::time::Real>::new(start))
            .add_systems(Update, autosave_sandbox_save);
        let mut walk = |seconds: f32, walked: u32, flag: bool| {
            let world = app.world_mut();
            world.resource_mut::<bevy::time::Time<bevy::time::Real>>()
                .update_with_instant(start + std::time::Duration::from_secs_f32(seconds));
            let mut save = world.resource_mut::<AmbitionGameSave>();
            save.0.write_owned_section(&owner, &walked).unwrap();
            if flag {
                save.0.set_flag("lever", true);
            }
            app.update();
            match load_save(&path).data.section::<Walked>() {
                SectionRead::Read(walked) => Some(walked),
                _ => None,
            }
        };
        assert_eq!(walk(0.0, 1, false), Some(1), "premise: the first write lands");
        assert_eq!(walk(0.2, 2, false), Some(1));
        assert_eq!(walk(1.1, 3, false), Some(3));
        assert_eq!(walk(1.2, 4, true), Some(4));
        let _ = fs::remove_dir_all(&root);
    }

    /// IR4: a switch to another experience writes the outgoing owner's
    /// pending pose and parks the save with it; the arriving owner's file is
    /// not touched by it.
    #[test]
    fn a_switch_writes_the_outgoing_pose_and_parks_it() {
        let root = temp_root("ir4_switch");
        let path = save_path_under(&root);
        let mut ownership = SaveOwner::default();
        let mut save = axe_save();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        let overlay = axe_at(0);
        flush_the_save(&save, &mut last, &writable, Some(&root), &ownership, Some(&overlay), Some(std::time::Duration::ZERO));
        assert_eq!(axe_x_in(&path), Some(0), "premise: the first write lands");
        let overlay = axe_at(7);
        assert!(hand_over_the_save(
            "sanic", &mut ownership, &mut save, &mut last, &mut writable, Some(&root), Some(&overlay), true,
            Some(std::time::Duration::from_millis(100)),
        ));
        assert_eq!(axe_x_in(&path), Some(7), "the switch lost the pose the interval was holding");
        // Back again in this process: the parked save carries the pose.
        hand_the_save_to(SANDBOX_SAVE_OWNER, &mut ownership, &mut save, &mut last, &mut writable, Some(&root));
        let row = save.0.occurrences().iter().find(|row| row.id == "axe").map(|row| row.whereabouts.clone());
        assert_eq!(
            row,
            Some(crate::save_data::PersistedWhereabouts::Placed { room: "hall".into(), x: 7, y: 0 }),
            "the parked save lost the pose it was written with"
        );
        // Control: an unconfirmed world writes nothing at the switch.
        let mut last = LastPersistedSave::default();
        let mut ownership = SaveOwner::default();
        let mut save = axe_save();
        let _ = fs::remove_dir_all(&root);
        hand_over_the_save("sanic", &mut ownership, &mut save, &mut last, &mut writable, Some(&root), Some(&overlay), false, None);
        assert_eq!(axe_x_in(&path), None, "a speculative cut was written at a switch");
        let _ = fs::remove_dir_all(&root);
    }

    /// A browser reload must not replace the player's save with defaults.
    ///
    /// A `path.exists()` preflight in front of `store::read` checks the native
    /// filesystem, which has no file on the browser build. Startup then keeps
    /// defaults, and the first autosave overwrites real progress.
    ///
    /// This drives the key/value road. On native the preflight and the read use
    /// the same store, so filesystem tests cannot see this defect.
    #[test]
    fn a_stored_browser_save_survives_a_reload() {
        let store = crate::store::tests::MapStore::default();
        let path = Path::new("/browser/ambition/sandbox_save.ron");

        // Session one: a player clears an encounter and it reaches the store.
        let mut progress = AmbitionGameSaveData::default();
        progress.set_encounter("goblin_encounter", PersistedEncounterState::Cleared);
        let body = ron::ser::to_string_pretty(&progress, ron::ser::PrettyConfig::default())
            .expect("the save serializes");
        crate::store::write_into(&store, path, &body).expect("the store accepted it");

        // Reload: the same startup policy, over the same store.
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        adopt_loaded_save(
            interpret_save(path, crate::store::read_from(&store, path)),
            path,
            &mut save,
            &mut last,
            &mut writable,
        );

        assert_eq!(
            save.0.encounter("goblin_encounter"),
            PersistedEncounterState::Cleared,
            "the stored save must reach the live resource; a startup that cannot \
             see it starts the player over"
        );
        // This equality is the early return in `autosave_sandbox_save`. The
        // shadow must equal the live save, not only be non-empty, so the first
        // autosave does not write.
        assert_eq!(
            last.persisted.as_ref(),
            Some(&save.0),
            "the shadow must equal what was loaded, or the first autosave writes \
             the fresh session over the stored save"
        );
    }

    /// Premise guard: the arm above must not pass by loading everything always.
    ///
    /// A first run keeps the opposite contract: the shadow stays empty so the
    /// first autosave commits. Deleting the `present` check passes the reload
    /// test and fails this one.
    #[test]
    fn a_first_run_leaves_the_shadow_empty_so_the_first_autosave_commits() {
        let store = crate::store::tests::MapStore::default();
        let path = Path::new("/browser/ambition/sandbox_save.ron");
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        adopt_loaded_save(
            interpret_save(path, crate::store::read_from(&store, path)),
            path,
            &mut save,
            &mut last,
            &mut writable,
        );
        assert!(
            last.persisted.is_none(),
            "nothing is stored, so nothing is the persisted shadow"
        );
        assert!(writable.0, "and a first run is writable");
    }

    /// A store that REFUSES the read must not license a write over it.
    ///
    /// This is the `Ok(None)` versus `Err` distinction in `store::read_from`,
    /// carried all the way to the resource that gates the autosave.
    #[test]
    fn a_blocked_store_leaves_the_session_unwritable() {
        let store = crate::store::tests::MapStore {
            refuse: true,
            ..Default::default()
        };
        let path = Path::new("/browser/ambition/sandbox_save.ron");
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        adopt_loaded_save(
            interpret_save(path, crate::store::read_from(&store, path)),
            path,
            &mut save,
            &mut last,
            &mut writable,
        );
        assert!(
            !writable.0,
            "storage said no, not 'nothing there'; a save may exist behind that \
             refusal and this session must not write over it"
        );
    }

    #[test]
    fn missing_file_returns_default_save() {
        let _g = crate::lock_data_dir();
        let root = temp_root("missing");
        let path = save_path_under(&root);
        let s = load_save(&path);
        assert_eq!(s.data, AmbitionGameSaveData::default());
        assert!(s.writable, "no file at all means a fresh, writable sandbox");
    }

    #[test]
    fn save_then_load_preserves_encounter_and_switch() {
        let _g = crate::lock_data_dir();
        let root = temp_root("round_trip");
        let path = save_path_under(&root);
        let mut save = AmbitionGameSaveData::default();
        save.set_encounter("goblin_encounter", PersistedEncounterState::Cleared);
        save.set_switch("reset_switch", true);
        write_save(&path, &save).unwrap();
        let restored = load_save(&path).data;
        assert_eq!(
            restored.encounter("goblin_encounter"),
            PersistedEncounterState::Cleared
        );
        assert!(restored.switch("reset_switch"));
        let _ = fs::remove_dir_all(&root);
    }

    /// Runs the REAL plugin against a scratch data dir, so the confirmation
    /// gate and the value comparison are exercised exactly as they ship.
    fn autosave_app(root: &Path) -> App {
        std::env::set_var("AMBITION_DATA_DIR", root);
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>()
            .init_resource::<crate::settings::UserSettings>()
            .add_plugins(crate::PersistenceSchedulePlugin);
        // Run startup and the first autosave, which commits the default save as
        // the shipping app does. Then clear the file, so each assertion below
        // asks "did this update write?".
        app.update();
        let _ = fs::remove_file(save_path_under(root));
        app
    }

    fn speculating(app: &mut App, current: i32, confirmed: i32) {
        app.insert_resource(ambition_platformer2d_core::ConfirmedFrameBoundary {
            current,
            confirmed,
            session: 0,
        });
    }

    fn touch_save(app: &mut App, flag: &str) {
        app.world_mut()
            .resource_mut::<AmbitionGameSave>()
            .data_mut()
            .set_flag(flag, true);
    }

    /// The core hazard: a rollback host advances frames on a guess, so the
    /// world may hold state that is about to be rewound. A save file outlives
    /// the session, so committing a guess writes it into history.
    #[test]
    fn a_predicted_world_is_never_committed_to_disk() {
        let _g = crate::lock_data_dir();
        let root = temp_root("predicted");
        let mut app = autosave_app(&root);

        speculating(&mut app, 10, 6);
        touch_save(&mut app, "reached_the_vault");
        app.update();

        assert!(
            !save_path_under(&root).exists(),
            "the world still holds four predicted frames; nothing may be written yet"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// A guard in front of an `is_changed()` system consumes the change. A
    /// value comparison keeps the pending write until confirmation arrives.
    #[test]
    fn a_change_made_while_predicting_is_written_once_it_confirms() {
        let _g = crate::lock_data_dir();
        let root = temp_root("deferred");
        let mut app = autosave_app(&root);

        speculating(&mut app, 10, 6);
        touch_save(&mut app, "reached_the_vault");
        for _ in 0..5 {
            app.update();
        }
        assert!(!save_path_under(&root).exists());

        // The peer's real input arrives and everything settles.
        speculating(&mut app, 10, 10);
        app.update();

        let written = load_save(&save_path_under(&root)).data;
        assert!(
            written.flag("reached_the_vault"),
            "the change made during the predicted window must not be lost"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// GGRS writes `AmbitionGameSave` on every restore. Delete the file and
    /// check that it does not come back: an exact "no write happened" probe.
    #[test]
    fn a_restore_that_changes_nothing_does_not_rewrite_the_file() {
        let _g = crate::lock_data_dir();
        let root = temp_root("no_churn");
        let mut app = autosave_app(&root);

        speculating(&mut app, 4, 4);
        touch_save(&mut app, "reached_the_vault");
        app.update();
        assert!(save_path_under(&root).exists(), "the first commit happens");

        fs::remove_file(save_path_under(&root)).unwrap();
        // A rewind restores the same value: Bevy marks it changed, but nothing
        // about it is actually different.
        let restored = app.world().resource::<AmbitionGameSave>().0.clone();
        app.world_mut().resource_mut::<AmbitionGameSave>().0 = restored;
        app.update();

        assert!(
            !save_path_under(&root).exists(),
            "an identical save was rewritten — the autosave is still keying on \
             change detection rather than on what is on disk"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// No rollback host: the absent boundary must mean "write normally", or
    /// every fixed-tick and headless game silently stops saving.
    #[test]
    fn without_a_rollback_host_the_save_is_written_immediately() {
        let _g = crate::lock_data_dir();
        let root = temp_root("no_host");
        let mut app = autosave_app(&root);

        touch_save(&mut app, "reached_the_vault");
        app.update();

        assert!(
            load_save(&save_path_under(&root))
                .data
                .flag("reached_the_vault"),
            "a game that never speculates must save exactly as it always did"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// A save written by a NEWER build survives being opened by an older one.
    ///
    /// Playing on a fresh sandbox is fine. Committing that sandbox is not.
    #[test]
    fn an_older_build_never_writes_over_a_newer_builds_save() {
        let _g = crate::lock_data_dir();
        let root = temp_root("from_the_future");
        let path = save_path_under(&root);
        let mut future = AmbitionGameSaveData::default();
        future.version = crate::save_data::CURRENT_SAVE_VERSION + 1;
        future.set_flag("beat_the_final_boss", true);
        write_save(&path, &future).unwrap();
        let on_disk_before = fs::read_to_string(&path).unwrap();

        std::env::set_var("AMBITION_DATA_DIR", &root);
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>()
            .init_resource::<crate::settings::UserSettings>()
            .add_plugins(crate::PersistenceSchedulePlugin);
        app.update();
        // The session is playable, and playable means changes happen.
        touch_save(&mut app, "wandered_around");
        for _ in 0..3 {
            app.update();
        }

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            on_disk_before,
            "an older build overwrote a save it could not understand — the \
             player's progress in the newer build is gone"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// A valid file with an unsupported schema must not abort startup. The
    /// session gets a fresh save, the bytes stay untouched, and writes stay
    /// disabled until the user moves the file.
    #[test]
    fn an_unsupported_save_never_blocks_startup_or_gets_overwritten() {
        let _g = crate::lock_data_dir();
        let root = temp_root("unsupported_version");
        let path = save_path_under(&root);
        let mut unsupported = AmbitionGameSaveData::default();
        unsupported.version = 0;
        unsupported.set_flag("old_progress", true);
        write_save(&path, &unsupported).unwrap();
        let on_disk_before = fs::read_to_string(&path).unwrap();

        std::env::set_var("AMBITION_DATA_DIR", &root);
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>()
            .init_resource::<crate::settings::UserSettings>()
            .add_plugins(crate::PersistenceSchedulePlugin);

        app.update();

        assert_eq!(
            app.world().resource::<AmbitionGameSave>().data(),
            &AmbitionGameSaveData::default(),
            "an unsupported save should yield a playable fresh session"
        );
        assert!(
            !app.world().resource::<SaveFileWritable>().0,
            "the fresh fallback must not overwrite bytes from an unknown schema"
        );

        touch_save(&mut app, "wandered_around");
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            on_disk_before,
            "the unsupported save was overwritten after startup fallback"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// The same protection for bytes that are not a save. A session that
    /// cannot read a file must not replace it.
    #[test]
    fn an_unreadable_save_is_left_on_disk_rather_than_replaced() {
        let _g = crate::lock_data_dir();
        let root = temp_root("keep_corrupt");
        let path = save_path_under(&root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"garbage not ron").unwrap();

        std::env::set_var("AMBITION_DATA_DIR", &root);
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>()
            .init_resource::<crate::settings::UserSettings>()
            .add_plugins(crate::PersistenceSchedulePlugin);
        app.update();
        touch_save(&mut app, "wandered_around");
        for _ in 0..3 {
            app.update();
        }

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "garbage not ron",
            "the unreadable file was replaced; whatever it was is now unrecoverable"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// A migrated save is committed to disk without requiring a gameplay change.
    #[test]
    fn a_migration_is_committed_without_waiting_for_unrelated_gameplay() {
        let _g = crate::lock_data_dir();
        let root = temp_root("migrate_commits");
        let path = save_path_under(&root);
        let mut old = AmbitionGameSaveData::default();
        old.version = 1;
        old.set_flag("found_the_shrine", true);
        write_save(&path, &old).unwrap();

        std::env::set_var("AMBITION_DATA_DIR", &root);
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>()
            .init_resource::<crate::settings::UserSettings>()
            .add_plugins(crate::PersistenceSchedulePlugin);
        app.update();

        let on_disk = load_save(&path);
        assert!(
            !on_disk.upgraded,
            "the file on disk is STILL the old version: the migration lives only \
             in memory and will run again on every startup"
        );
        assert_eq!(on_disk.data.version, crate::save_data::CURRENT_SAVE_VERSION);
        assert!(on_disk.data.flag("found_the_shrine"));
        let _ = fs::remove_dir_all(&root);
    }

    /// Saving twice must work. `fs::rename` replaces the destination on Unix
    /// but not on Windows.
    #[test]
    fn writing_the_save_repeatedly_replaces_the_previous_file() {
        let _g = crate::lock_data_dir();
        let root = temp_root("repeat_write");
        let path = save_path_under(&root);
        for round in 0..4 {
            let mut save = AmbitionGameSaveData::default();
            save.set_flag(&format!("round_{round}"), true);
            write_save(&path, &save)
                .unwrap_or_else(|error| panic!("save #{round} failed to commit: {error}"));
            let reread = load_save(&path);
            assert!(
                reread.data.flag(&format!("round_{round}")),
                "save #{round} did not reach the file"
            );
        }
        assert!(
            !path.with_extension("ron.bak").exists(),
            "the replacement fallback left its backup behind"
        );
        let _ = fs::remove_dir_all(&root);
    }

    /// A stop between the two moves of an install leaves the save only in its
    /// backup, and the next start reads it from there.
    #[test]
    fn a_save_left_only_in_its_backup_is_read() {
        let _g = crate::lock_data_dir();
        let root = temp_root("backup_only");
        let path = save_path_under(&root);
        assert!(!load_save(&path).present, "the control: no save at all");
        let mut save = AmbitionGameSaveData::default();
        save.set_flag("kept", true);
        write_save(&path, &save).unwrap();
        fs::rename(&path, path.with_extension("ron.bak")).unwrap();
        let loaded = load_save(&path);
        assert!(loaded.present && loaded.writable && loaded.data.flag("kept"));
        let _ = fs::remove_dir_all(&root);
    }

    /// An old file is migrated on load and written back at the current version,
    /// so the tag on disk matches the shape on disk.
    #[test]
    fn a_migrated_save_is_written_back_at_the_current_version() {
        let _g = crate::lock_data_dir();
        let root = temp_root("migrate_write_back");
        let path = save_path_under(&root);
        let mut old = AmbitionGameSaveData::default();
        old.version = 1;
        old.set_flag("found_the_shrine", true);
        write_save(&path, &old).unwrap();

        std::env::set_var("AMBITION_DATA_DIR", &root);
        let mut app = App::new();
        app.init_resource::<AmbitionGameSave>()
            .init_resource::<crate::settings::UserSettings>()
            .add_plugins(crate::PersistenceSchedulePlugin);
        app.update();
        touch_save(&mut app, "kept_going");
        for _ in 0..3 {
            app.update();
        }

        let reread = load_save(&path);
        assert!(reread.writable);
        assert_eq!(reread.data.version, crate::save_data::CURRENT_SAVE_VERSION);
        assert!(
            reread.data.flag("found_the_shrine"),
            "the migration must not cost the player what the old file held"
        );
        assert!(reread.data.flag("kept_going"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_save_falls_back_to_default() {
        let _g = crate::lock_data_dir();
        let root = temp_root("corrupt");
        let path = save_path_under(&root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"garbage not ron").unwrap();
        let s = load_save(&path);
        assert_eq!(s.data, AmbitionGameSaveData::default());
        let _ = fs::remove_dir_all(&root);
    }

    /// Q129: one experience's progress does not reach another's save. Ambition
    /// gives the save to Sanic, which writes a visit; Ambition gets its own save
    /// back without that visit, and Sanic gets its visit back on its return.
    /// The control is the same experience asked twice: the live save is kept.
    #[test]
    fn each_experience_gets_its_own_save_back() {
        let _g = crate::lock_data_dir();
        let root = temp_root("save_owner_round_trip");
        let mut ownership = SaveOwner::default();
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        save.0.set_flag("room_visited_central_hub_complex", true);

        assert!(
            !hand_the_save_to(SANDBOX_SAVE_OWNER, &mut ownership, &mut save, &mut last, &mut writable, Some(&root)),
            "control: the owner asked again changed hands"
        );
        assert!(save.0.flag("room_visited_central_hub_complex"), "control: the owner's save was not kept");

        assert!(hand_the_save_to("sanic", &mut ownership, &mut save, &mut last, &mut writable, Some(&root)));
        assert_eq!(ownership.current(), "sanic");
        assert!(
            !save.0.flag("room_visited_central_hub_complex"),
            "Sanic was given Ambition's save"
        );
        save.0.set_flag("room_visited_sanic_speedway", true);

        hand_the_save_to(SANDBOX_SAVE_OWNER, &mut ownership, &mut save, &mut last, &mut writable, Some(&root));
        assert!(save.0.flag("room_visited_central_hub_complex"), "Ambition lost its own save");
        assert!(
            !save.0.flag("room_visited_sanic_speedway"),
            "Sanic's visit reached Ambition's save"
        );

        hand_the_save_to("sanic", &mut ownership, &mut save, &mut last, &mut writable, Some(&root));
        assert!(save.0.flag("room_visited_sanic_speedway"), "Sanic lost its own save");
        let _ = fs::remove_dir_all(&root);
    }

    /// The autosave writes the live save to its owner's file. While Sanic owns
    /// it, Ambition's file is not written. A new owner with a file of its own
    /// starts from that file.
    #[test]
    fn the_autosave_writes_the_owners_file() {
        let _g = crate::lock_data_dir();
        let root = temp_root("save_owner_autosave");
        let sanic_path = save_path_for(&root, "sanic").expect("a plain id has a path");
        assert_eq!(
            save_path_for(&root, SANDBOX_SAVE_OWNER),
            Some(save_path_under(&root)),
            "Ambition's file moved"
        );
        assert_eq!(save_path_for(&root, "../ambition"), None, "an id that is not one path segment has a path");

        let mut ownership = SaveOwner::default();
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        hand_the_save_to("sanic", &mut ownership, &mut save, &mut last, &mut writable, Some(&root));
        save.0.set_flag("room_visited_sanic_speedway", true);
        let mut app = App::new();
        app.insert_resource(crate::PersistenceRoot::at(root.clone()))
            .insert_resource(save)
            .insert_resource(last)
            .insert_resource(writable)
            .insert_resource(ownership)
            .add_systems(Update, autosave_sandbox_save);
        app.update();
        assert!(load_save(&sanic_path).data.flag("room_visited_sanic_speedway"), "Sanic's file was not written");
        assert!(!load_save(&save_path_under(&root)).present, "Sanic's save was written to Ambition's file");

        // A later process: Sanic's file is read when Sanic takes the save.
        let mut ownership = SaveOwner::default();
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        hand_the_save_to("sanic", &mut ownership, &mut save, &mut last, &mut writable, Some(&root));
        assert!(save.0.flag("room_visited_sanic_speedway"), "Sanic's own file was not read");
        let _ = fs::remove_dir_all(&root);
    }

    /// A session is built before its experience has the live save. The save
    /// prepared for it is that experience's own, the preparation changes no
    /// ownership, and the hand-over gives the value that was prepared.
    #[test]
    fn a_prepared_save_is_the_save_its_owner_is_then_given() {
        let _g = crate::lock_data_dir();
        let root = temp_root("save_owner_prepared");
        let sanic_path = save_path_for(&root, "sanic").expect("a plain id has a path");
        let mut on_file = AmbitionGameSaveData::default();
        on_file.set_flag("room_visited_sanic_speedway", true);
        write_save(&sanic_path, &on_file).expect("the file was written");

        let mut ownership = SaveOwner::default();
        let mut save = AmbitionGameSave::default();
        let mut last = LastPersistedSave::default();
        let mut writable = SaveFileWritable::default();
        save.0.set_flag("room_visited_central_hub_complex", true);
        let ambition = save.0.clone();

        assert_eq!(
            prepare_the_save_of(SANDBOX_SAVE_OWNER, &mut ownership, &save, Some(&root)),
            &ambition,
            "control: the owner of the live save is not built from the live save"
        );
        assert_eq!(
            the_save_of("sanic", &ownership, &save),
            None,
            "a save is known for an experience that no session was prepared for"
        );
        let prepared = prepare_the_save_of("sanic", &mut ownership, &save, Some(&root)).clone();
        assert_eq!(prepared, on_file, "Sanic was not prepared from its own file");
        assert_eq!(the_save_of("sanic", &ownership, &save), Some(&prepared));
        assert_eq!(
            the_save_of(SANDBOX_SAVE_OWNER, &ownership, &save),
            Some(&ambition),
            "the owner of the live save does not get the live save"
        );
        assert_eq!(ownership.current(), SANDBOX_SAVE_OWNER, "a preparation changed the owner");
        assert_eq!(save.0, ambition, "a preparation changed the live save");

        // The file changes after the preparation. The read is not done again,
        // so the hand-over gives what the session was built from.
        let mut later = on_file.clone();
        later.set_flag("room_visited_sanic_later", true);
        write_save(&sanic_path, &later).expect("the file was written");
        assert_eq!(
            prepare_the_save_of("sanic", &mut ownership, &save, Some(&root)),
            &prepared,
            "the file was read a second time"
        );
        assert!(hand_the_save_to("sanic", &mut ownership, &mut save, &mut last, &mut writable, Some(&root)));
        assert_eq!(save.0, prepared, "Sanic was given a save other than the one prepared for it");

        // A save put aside is prepared from where it was put.
        assert_eq!(
            prepare_the_save_of(SANDBOX_SAVE_OWNER, &mut ownership, &save, Some(&root)),
            &ambition,
            "Ambition was not prepared from its save that was put aside"
        );
        assert_eq!(ownership.current(), "sanic");
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod save_checksum_tests {
    use super::AmbitionGameSave;
    use crate::save_data::PersistedFlag;

    /// Positive control for `track_room_visits`. Its `Local` edge detector does
    /// not rewind, so a resimulation can skip the save write. A lost
    /// `room_visited_*` flag must move the session checksum so the sync test
    /// reports it.
    #[test]
    fn a_lost_room_visited_flag_moves_the_checksum() {
        let base = AmbitionGameSave::default();
        let mut visited = base.clone();
        visited
            .data_mut()
            .flags
            .push(PersistedFlag::new("room_visited_hall", true));
        assert_ne!(
            base.checksum(),
            visited.checksum(),
            "a dropped visited-room flag must be visible to the session checksum"
        );
    }

    /// ⛔ The arm that would catch a checksum that never agrees.
    #[test]
    fn equal_saves_agree() {
        let mut a = AmbitionGameSave::default();
        a.data_mut()
            .flags
            .push(PersistedFlag::new("room_visited_hall", true));
        let b = a.clone();
        assert_eq!(a.checksum(), b.checksum());
    }

    use crate::save_data::{PersistedMintedItem, PersistedOccurrence, PersistedWhereabouts};

    /// A save holding `n` dormant mints: `n` placed occurrence rows and `n`
    /// minted rows, each row set in a fresh `Arc`. `shift` moves every row.
    fn dormant_save(n: usize, shift: i32) -> AmbitionGameSave {
        let mut save = AmbitionGameSave::default();
        save.data_mut().set_durable_horizon(
            (0..n)
                .map(|i| {
                    PersistedOccurrence::new(
                        format!("dormant/{i}"),
                        PersistedWhereabouts::Placed { room: "elsewhere".into(), x: i as i32 + shift, y: 0 },
                    )
                })
                .collect(),
            Vec::new(),
            (0..n)
                .map(|i| PersistedMintedItem {
                    occurrence: format!("dormant/{i}"),
                    parent: "boss".into(),
                    sequence: i as u64,
                    held_item: "gauntlet".into(),
                    half_extent: None,
                })
                .collect(),
        );
        save
    }

    /// M2: the checksum is of the rows, not of which `Arc` holds them. Two
    /// saves with equal rows in separate `Arc`s agree, and agree with the
    /// first save after the second was hashed (the memo now holds the
    /// second's `Arc`).
    #[test]
    fn equal_rows_in_separate_arcs_have_one_checksum() {
        let (first, second) = (dormant_save(50, 0), dormant_save(50, 0));
        let a = first.checksum();
        assert_eq!(second.checksum(), a, "equal rows in another Arc hashed differently");
        assert_eq!(first.checksum(), a, "the first save changed its checksum");
        assert_ne!(dormant_save(0, 0).checksum(), a, "control: no rows hashed as 50 rows");
    }

    /// M2: a restore that changes the rows changes the checksum, and a
    /// restore back gives the first checksum again. The memo is the failure
    /// to look for: one that answered for any `Arc` would give the moved
    /// rows the first rows' checksum.
    #[test]
    fn a_restore_that_changes_the_rows_changes_the_checksum() {
        let mut live = dormant_save(50, 0);
        let snapshot = live.clone();
        let before = live.checksum();
        let moved = dormant_save(50, 7);
        live.data_mut().set_durable_horizon(
            moved.data().occurrences().to_vec(),
            Vec::new(),
            moved.data().minted_items().to_vec(),
        );
        let after = live.checksum();
        assert_ne!(after, before, "moved rows kept the checksum of the rows they replaced");
        let live = snapshot.clone();
        assert_eq!(live.checksum(), before, "the restored rows did not give their checksum back");
    }

    /// M2: an unchanged save with 10,000 dormant mints costs a checksum
    /// about what an empty save costs. Before, the checksum serialized every
    /// row on each call: 29 ms against 6 us.
    #[test]
    fn dormant_rows_add_little_to_a_repeated_checksum() {
        let median = |save: &AmbitionGameSave| {
            save.checksum();
            let mut times: Vec<std::time::Duration> = (0..21)
                .map(|_| {
                    let start = std::time::Instant::now();
                    std::hint::black_box(save.checksum());
                    start.elapsed()
                })
                .collect();
            times.sort();
            times[10]
        };
        let (empty, full) = (dormant_save(0, 0), dormant_save(10_000, 0));
        let (empty, full) = (median(&empty), median(&full));
        assert!(
            full < empty * 3 + std::time::Duration::from_micros(100),
            "a repeated checksum with 10,000 dormant rows took {full:?}, against {empty:?} with none"
        );
    }
}
