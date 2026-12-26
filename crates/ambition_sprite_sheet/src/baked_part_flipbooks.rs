//! The table of every published part-flipbook draw table, sorted by key:
//! `<target>` for the full-resolution table, `<target>.<tier>` for a quality
//! tier's, from the `assets/sprites*` trees. The table is empty on a checkout
//! that never published a flipbook.
//!
//! Where there is no source tree (`static_content`, wasm, Android), `build.rs`
//! parses each `<target>_parts.ron` and embeds it as bincode of the same
//! schema (`character::rigged::published`), so the game decodes a table and
//! does not parse its text.
//!
//! Publication prepares and retains every full-resolution and quality table.
//! A realization reads the admitted table without file IO or decoding. Native
//! file preparation uses the development cache (`published_cache`).

use ambition_sprite_part_format::parts::Published;

use crate::character::rigged::{RiggedSpriteAsset, RiggedSpriteError};

/// One embedded table, as `build.rs` could read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BakedPartFlipbook {
    /// Read at build time and embedded as bincode.
    Encoded(std::sync::Arc<[u8]>),
    /// The published RON text: a table `build.rs` could not read (the game
    /// then refuses it with the error the RON gives).
    Ron(std::sync::Arc<str>),
    /// The published RON file, by its path: a development build's table. It
    /// is read when it is decoded.
    File(&'static str),
}

impl BakedPartFlipbook {
    /// The table as published. A look is not joined with its base.
    pub(crate) fn published(&self) -> Result<Published, RiggedSpriteError> {
        let parse = |text: &str| ambition_sprite_part_format::read_ron(text)
            .map_err(|error| RiggedSpriteError::Parse(error.to_string()));
        match self {
            Self::Encoded(bytes) => bincode::deserialize(bytes).map_err(|error| RiggedSpriteError::Parse(error.to_string())),
            Self::Ron(text) => parse(text),
            Self::File(path) => read_published_file(path),
        }
    }

    /// The flipbook, checked. A look needs its base: [`decode_row`].
    pub fn decode(&self) -> Result<RiggedSpriteAsset, RiggedSpriteError> {
        RiggedSpriteAsset::from_published(self.published()?)
    }
}

/// The table of the published file `path`, through the development cache.
pub(crate) fn read_published_file(path: &str) -> Result<Published, RiggedSpriteError> {
    let file = std::path::Path::new(path);
    let cached = crate::published_cache::derived(
        "part-table",
        &[PUBLISHED_SCHEMA_SOURCE],
        &[file],
        |bytes| bincode::deserialize(bytes).ok(),
        || {
            let text = std::fs::read_to_string(file).ok()?;
            let published = ambition_sprite_part_format::read_ron(&text).ok()?;
            bincode::serialize(&published).ok()
        },
    );
    match cached {
        Some(published) => Ok(published),
        // The file does not read: the RON road gives the error that says why.
        None => {
            let text = std::fs::read_to_string(file).map_err(|error| RiggedSpriteError::Parse(format!("{path}: {error}")))?;
            ambition_sprite_part_format::read_ron(&text).map_err(|error| RiggedSpriteError::Parse(error.to_string()))
        }
    }
}

/// The key of the base table `base` for the look under `key`: the same
/// directory and the same quality tier.
pub(crate) fn base_key(key: &str, base: &str) -> String {
    let directory = key.rfind('/').map_or("", |at| &key[..=at]);
    match crate::quality_variant_marker(key) {
        Some(marker) => format!("{directory}{base}.{marker}"),
        None => format!("{directory}{base}"),
    }
}

/// One table as a generation holds it.
#[derive(Clone)]
pub(crate) struct DecodedRow {
    pub(crate) asset: RiggedSpriteAsset,
    /// The key of the table that this one is joined with.
    base: Option<String>,
    landmarks: RowLandmarks,
}

/// Where the landmark table of a row comes from.
#[derive(Clone)]
enum RowLandmarks {
    /// Its own tracks, as bincode. `None` for a quality tier, and for a table
    /// that tracks no landmark.
    Own(Option<std::sync::Arc<[u8]>>),
    /// A look moves as its base does: it has the landmarks of the base.
    OfTheBase,
}

/// The flipbook of one row of `rows`, checked. A look and a character that
/// draws from a wardrobe are joined with their base here, so no other code sees
/// a table without its base parts.
pub(crate) fn decode_row(rows: &[PartFlipbookRow], row: &PartFlipbookRow) -> Result<DecodedRow, RiggedSpriteError> {
    let own = |published: &Published| {
        RowLandmarks::Own(
            (crate::quality_variant_marker(row.0).is_none())
                .then(|| crate::sprite_tree::landmarks_of(published))
                .flatten()
                .and_then(|table| bincode::serialize(&table).ok())
                .map(Into::into),
        )
    };
    let published = row.1.published()?;
    let worn = published.worn.as_ref().map(|worn| worn.base.as_str());
    let Some(base) = worn.or(published.over.as_ref().map(|over| over.base.as_str())) else {
        let landmarks = own(&published);
        return Ok(DecodedRow { asset: RiggedSpriteAsset::from_published(published)?, base: None, landmarks });
    };
    let dressed = worn.is_some();
    let base = base_key(row.0, base);
    let index = rows.binary_search_by(|(key, ..)| (*key).cmp(base.as_str()))
        .map_err(|_| RiggedSpriteError::Look(format!("its base `{base}` is not published")))?;
    let shared = rows[index].1.published()?;
    let whole = if dressed { published.dressed(&shared) } else { published.over(shared) }.map_err(RiggedSpriteError::Look)?;
    // The shared tracks of a wardrobe hold the hands and feet of who wears it.
    let landmarks = if dressed { own(&whole) } else { RowLandmarks::OfTheBase };
    Ok(DecodedRow { asset: RiggedSpriteAsset::from_published(whole)?, base: Some(base), landmarks })
}

/// An embedded build has no file to read: `build.rs` writes no such row.


/// The source of the structures a table's bincode is written with: a part of
/// the cache key, so that a build with another structure reads no old bytes.
pub(crate) const PUBLISHED_SCHEMA_SOURCE: &str = ambition_sprite_part_format::SCHEMA_SOURCE;



/// One published flipbook: `(key, table, file)`.
pub type PartFlipbookRow = (&'static str, BakedPartFlipbook, &'static str);

/// Every published flipbook as `(key, table, file)`, sorted by key. `file` is
/// the published file on the host that built (or runs) the game. A part of
/// the current sheet generation ([`crate::baked_sheet_rons::current`]).
pub fn part_flipbooks(content: &crate::SpriteContent) -> &[PartFlipbookRow] {
    crate::baked_sheet_rons::current(&content).part_tables().rows()
}

/// The suffix of a part flipbook file after its key.
pub const PART_FLIPBOOK_SUFFIX: &str = "_parts.ron";

/// The modification time of a development build's flipbook file; `None` for
/// an embedded table, which cannot change.
fn modified(table: &BakedPartFlipbook) -> Option<std::time::SystemTime> {
    match table {
        BakedPartFlipbook::File(path) => std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok(),
        BakedPartFlipbook::Encoded(_) | BakedPartFlipbook::Ron(_) => None,
    }
}

/// The landmark tables of a generation: `(target, bincode)` sorted by target,
/// and their digest.
pub(crate) type Landmarks = (Vec<(&'static str, std::sync::Arc<[u8]>)>, String);

#[derive(Clone)]
struct Decoded {
    row: DecodedRow,
    /// The modification time of the file before it was read.
    seen: Option<std::time::SystemTime>,
}

/// The part flipbooks of one sheet generation, and what is derived from
/// them: each decoded table and the landmark tables.
pub struct PartTables {
    rows: Vec<PartFlipbookRow>,
    aliases: bevy::platform::collections::HashMap<String, String>,
    /// Each decoded table.
    parsed: bevy::platform::collections::HashMap<String, Decoded>,
    landmarks: Landmarks,
    decoded_landmarks: std::sync::OnceLock<Vec<std::sync::OnceLock<std::sync::Arc<ambition_characters::actor::landmarks::BodyLandmarkTable>>>>,
}

/// `tables`, sorted by target as the rows are, with their digest.
fn digested(tables: Vec<(&'static str, std::sync::Arc<[u8]>)>) -> Landmarks {
    let digest = crate::character::landmarks_published::landmark_tables_digest(tables.iter().map(|(key, bytes)| (*key, &**bytes)));
    (tables, digest)
}

impl PartTables {
    /// An empty preparation result for these sources.
    pub(crate) fn new(rows: Vec<PartFlipbookRow>) -> Self {
        let aliases = crate::library_aliases(rows.iter().map(|(key, ..)| *key));
        Self { rows, aliases, parsed: Default::default(), landmarks: digested(Vec::new()), decoded_landmarks: Default::default() }
    }

    /// Every flipbook, as `(key, table, file)` sorted by key.
    pub fn rows(&self) -> &[PartFlipbookRow] {
        &self.rows
    }

    pub(crate) fn canonical_key<'a>(&'a self, key: &'a str) -> &'a str {
        self.aliases.get(key).map(String::as_str).unwrap_or(key)
    }

    /// Decode and retain every table before publication. Reuse a table only
    /// when its source and file stamp, and those of its base, are unchanged. Refuse the generation if any table fails.
    pub(crate) fn prepared(rows: Vec<PartFlipbookRow>, previous: &Self) -> Result<Self, Vec<(String, String)>> {
        let mut tables = Self::new(rows);
        let old = &previous.parsed;
        let mut parsed = bevy::platform::collections::HashMap::new();
        let mut failed = Vec::new();
        // Each table decodes on its own (2026-12-08: 17.2% of a launch's main
        // thread), so the decodes run in parallel and merge in key order.
        let unchanged = |(key, table, _): &PartFlipbookRow, seen: Option<std::time::SystemTime>| {
            let same_source = previous.rows.binary_search_by_key(key, |row| row.0).ok()
                .is_some_and(|index| previous.rows[index].1 == *table);
            let stamp_available = !matches!(table, BakedPartFlipbook::File(_)) || seen.is_some();
            stamp_available && same_source && old.get(*key).is_some_and(|held| held.seen == seen)
        };
        let outcomes = crate::parallel_map(&tables.rows, |row| {
            let seen = modified(&row.1);
            let base_kept = || old.get(row.0).and_then(|held| held.row.base.as_deref()).is_none_or(|base| {
                tables.rows.binary_search_by(|(key, ..)| (*key).cmp(base)).ok()
                    .is_some_and(|index| unchanged(&tables.rows[index], modified(&tables.rows[index].1)))
            });
            if unchanged(row, seen) && base_kept() { (seen, None) } else { (seen, Some(decode_row(&tables.rows, row))) }
        });
        for ((key, _, file), (seen, outcome)) in tables.rows.iter().zip(outcomes) {
            match outcome {
                None => {
                    parsed.insert((*key).to_owned(), old[*key].clone());
                }
                Some(Ok(row)) => {
                    parsed.insert((*key).to_owned(), Decoded { row, seen });
                }
                Some(Err(error)) => {
                    let source = if crate::quality_variant_marker(key).is_some() {
                        file.split_once("/assets/").map_or(*file, |(_, under)| under)
                    } else {
                        file.rsplit('/').next().unwrap_or(file)
                    };
                    failed.push((source.to_owned(), error.to_string()));
                }
            }
        }
        if !failed.is_empty() {
            return Err(failed);
        }
        let own = |key: &str| match &parsed.get(key)?.row.landmarks {
            RowLandmarks::Own(table) => table.clone(),
            RowLandmarks::OfTheBase => None,
        };
        tables.landmarks = digested(tables.rows.iter().filter(|(key, ..)| crate::quality_variant_marker(key).is_none()).filter_map(|(key, ..)| {
            let row = &parsed.get(*key)?.row;
            let table = match row.landmarks {
                RowLandmarks::Own(_) => own(key),
                RowLandmarks::OfTheBase => own(row.base.as_deref()?),
            };
            Some((*key, table?))
        }).collect());
        tables.parsed = parsed;
        Ok(tables)
    }

    /// The table admitted with this immutable generation.
    pub(crate) fn decoded(&self, target: &str) -> Option<RiggedSpriteAsset> {
        self.parsed.get(self.canonical_key(target)).map(|held| held.row.asset.clone())
    }

    pub(crate) fn landmarks(&self) -> &Landmarks {
        &self.landmarks
    }

    /// One decode slot for each landmark table of [`Self::landmarks`].
    pub(crate) fn decoded_landmarks(&self) -> &[std::sync::OnceLock<std::sync::Arc<ambition_characters::actor::landmarks::BodyLandmarkTable>>] {
        self.decoded_landmarks.get_or_init(|| self.landmarks().0.iter().map(|_| std::sync::OnceLock::new()).collect())
    }
}

/// The published part flipbook under `key` (`<target>` or `<target>.<tier>`).
pub fn baked_part_flipbook(content: &crate::SpriteContent, key: &str) -> Option<BakedPartFlipbook> {
    let key = crate::baked_sheet_rons::current(content).part_tables().canonical_key(key);
    let tables = part_flipbooks(&content);
    tables.binary_search_by(|(name, _, _)| (*name).cmp(key)).ok().map(|index| tables[index].1.clone())
}

/// The RON text a table was built from, read from its file on the BUILDING
/// host: for tests that publish a variant of a shipped table. `None` when the
/// key is unpublished or the file is gone.
#[doc(hidden)]
pub fn published_ron_on_build_host(content: &crate::SpriteContent, key: &str) -> Option<String> {
    let key = crate::baked_sheet_rons::current(content).part_tables().canonical_key(key);
    let tables = part_flipbooks(&content);
    let index = tables.binary_search_by(|(name, _, _)| (*name).cmp(key)).ok()?;
    std::fs::read_to_string(tables[index].2).ok()
}

/// Every target that publishes a full-resolution part flipbook.
pub fn baked_part_flipbook_targets(content: &crate::SpriteContent) -> impl Iterator<Item = &'static str> + '_ {
    part_flipbooks(&content)
        .iter()
        .map(|(name, _, _)| *name)
        .filter(|name| crate::quality_variant_marker(name).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"(schema_version: 4, target: "bird", pages: ["bird_parts.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        parts: [(name: "head", page: 0, rect: (0, 0, 2, 2), pivot: (0.0, 0.0)), (name: "crest", page: 0, rect: (2, 0, 2, 2), pivot: (0.0, 0.0))],
        tracks: ["head", "crest"],
        clips: {"idle": (frame_duration_s: 0.1, frames: [[
            (part: 0, at: (0.0, -6.0), rotation: 0.0, scale: (1.0, 1.0), track: 0),
            (part: 1, at: (0.0, -7.0), rotation: 0.0, scale: (1.0, 1.0), track: 1)]])})"#;
    const HOOD: &str = r#"(schema_version: 9, target: "bird_hooded", pages: ["bird_hooded_parts.png"], frame_size: (8, 8), feet_pixel: (4.0, 8.0),
        parts: [(name: "hood", page: 0, rect: (0, 0, 3, 3), pivot: (0.0, 0.0))], tracks: ["hood"],
        over: (base: "bird", without: ["crest"], anchors: ["head"], after: {"idle": [[0]]}),
        clips: {"idle": (frame_duration_s: 0.1, frames: [[(part: 0, at: (1.0, -6.0), rotation: 0.0, scale: (1.0, 1.0), track: 0)]])})"#;
    const KEYS: [&str; 2] = ["content://art/sprites/full/bird", "content://art/sprites/full/bird_hooded"];

    fn rows(body: &str) -> Vec<PartFlipbookRow> {
        [body, HOOD].into_iter().zip(KEYS).map(|(text, key)| (key, BakedPartFlipbook::Ron(text.into()), key)).collect()
    }

    fn prepared(body: &str, previous: &PartTables) -> PartTables {
        PartTables::prepared(rows(body), previous).unwrap_or_else(|failed| panic!("{failed:?}"))
    }

    #[test]
    fn a_look_is_admitted_joined_with_its_base_and_follows_it() {
        let first = prepared(BODY, &PartTables::new(Vec::new()));
        let hooded = first.decoded(KEYS[1]).unwrap();
        assert_eq!(hooded.pages, ["bird_parts.png", "bird_hooded_parts.png"]);
        assert_eq!(hooded.frame("idle", 0).unwrap().iter().map(|draw| draw.part).collect::<Vec<_>>(), [0, 2]);
        let landmarks = &first.landmarks().0;
        assert_eq!(landmarks.iter().map(|(key, _)| *key).collect::<Vec<_>>(), KEYS);
        assert_eq!(landmarks[0].1, landmarks[1].1);

        // An edit of the base alone changes the look too.
        let second = prepared(&BODY.replace("(0.0, -6.0)", "(3.0, -6.0)"), &first);
        assert_eq!(second.decoded(KEYS[1]).unwrap().frame("idle", 0).unwrap()[0].at.x, 3.0);
        assert_eq!(second.landmarks().0[0].1, second.landmarks().0[1].1);
        assert_ne!(second.landmarks().0[1].1, first.landmarks().0[1].1);
    }

    /// A generation that changes one table makes the landmarks of that one again.
    /// The tables are those of a first preparation, and a row that left is not kept.
    #[test]
    fn a_changed_table_gives_the_landmarks_of_a_first_preparation() {
        let other = (KEYS[0].replace("bird", "cat"), BODY.replace("bird", "cat"));
        let three = |body: &str| {
            let mut three = rows(body);
            three.push((crate::published_tree::kept(other.0.clone()), BakedPartFlipbook::Ron(other.1.as_str().into()), "cat"));
            three
        };
        let first = PartTables::prepared(three(BODY), &PartTables::new(Vec::new())).unwrap();
        let edited = BODY.replace("(0.0, -6.0)", "(3.0, -6.0)");
        let next = PartTables::prepared(three(&edited), &first).unwrap();
        assert_ne!(next.landmarks(), first.landmarks());
        assert_eq!(*next.landmarks(), *PartTables::prepared(next.rows.clone(), &PartTables::new(Vec::new())).unwrap().landmarks());
        let without = PartTables::prepared(rows(&edited), &next).unwrap();
        assert_eq!(*without.landmarks(), *PartTables::prepared(without.rows.clone(), &PartTables::new(Vec::new())).unwrap().landmarks());
        assert_eq!(without.landmarks().0.len(), 2);
    }

    #[test]
    fn a_look_without_its_base_is_refused() {
        let mut only = rows(BODY);
        only.remove(0);
        assert!(PartTables::prepared(only, &PartTables::new(Vec::new())).is_err());
        assert_eq!(base_key("content://art/sprites/full/bird_hooded.0_25x", "bird"), "content://art/sprites/full/bird.0_25x");
    }
}
