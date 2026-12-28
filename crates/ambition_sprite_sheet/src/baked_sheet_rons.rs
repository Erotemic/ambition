//! Immutable sprite metadata selected by one App.

use std::sync::{Arc, OnceLock};

/// A body rig as admitted: its file read once and its rig prepared once. The
/// renderer binds its parts to `prepared`; the simulation scales `published`.
#[derive(Debug)]
pub struct AdmittedBodyRig {
    pub published: ambition_characters::actor::PublishedBodyRig,
    pub prepared: ambition_characters::actor::PreparedBodyRig,
}

impl AdmittedBodyRig {
    fn admit(text: &str) -> Result<Arc<Self>, String> {
        let published = ambition_characters::actor::PublishedBodyRig::from_ron(text)?;
        let prepared = published.definition.prepare().map_err(|error| format!("{error:?}"))?;
        Ok(Arc::new(Self { published, prepared }))
    }
}

/// One rig's admission. A preparation fills it; the unchecked first table
/// fills it on first demand. A later generation holding the same text shares
/// the cell, so an unchanged rig is read and prepared once per process.
type RigCell = Arc<OnceLock<Result<Arc<AdmittedBodyRig>, String>>>;



/// The sheet table and the records parsed from it.
pub struct SheetGeneration {
    /// 0 for the table the process read first; each publication adds 1.
    id: u64,
    rons: Vec<(&'static str, Arc<str>)>,
    /// `(target, ron_text)` sorted by target.
    body_rigs: Vec<(&'static str, Arc<str>)>,
    body_rig_aliases: bevy::platform::collections::HashMap<String, String>,
    /// Aligned with `body_rigs`.
    admitted_rigs: Vec<RigCell>,
    part_tables: crate::baked_part_flipbooks::PartTables,
    /// `(asset path, ron_text)` sorted by path.
    portrait_rons: Vec<(&'static str, Arc<str>)>,
    portraits: OnceLock<crate::portrait::PortraitSheetRegistry>,
    /// `(tier, json_text)` sorted by tier.
    pack_catalog_texts: Vec<(&'static str, Arc<str>)>,
    pack_catalogs: OnceLock<bevy::platform::collections::HashMap<&'static str, crate::SpritePackCatalog>>,
    fx_sheets: OnceLock<Vec<crate::fx::FxSheet>>,
    authored_effects: OnceLock<std::collections::BTreeMap<&'static str, crate::fx::AuthoredEffect>>,
    /// Keyed by file root ([`crate::index_baked_table`]); its map is the
    /// record index.
    registry: crate::SheetRegistry,
    /// The records of each sheet file, by file root: the next preparation
    /// takes a file whose text did not change from here.
    parsed_files: bevy::platform::collections::HashMap<String, Vec<crate::SheetRecord>>,
    digest: OnceLock<String>,
    /// Whether each body rig of this generation was parsed and prepared. The
    /// first table is not checked, so a later preparation checks again a rig
    /// it holds unchanged.
    rigs_checked: bool,
    image_paths: std::collections::BTreeMap<String, String>,
    room_themes: crate::game_assets::RoomThemes,
    scenery_shapes: crate::scenery_shapes::SceneryShapes,
    effect_ids: OnceLock<bevy::platform::collections::HashMap<ambition_vfx::FxId, &'static str>>,
}

impl SheetGeneration {
    /// The empty generation before the first publication.
    fn empty() -> Self {
        let id = 0;
        let texts = SheetTexts::default();
        let (parsed_files, failed, _) = crate::parse_sheet_files(&text_pairs(&texts.sheets), None);
        let registry = crate::SheetRegistry::from_index(crate::index_parsed(&text_pairs(&texts.sheets), &parsed_files, failed));
        let part_tables = crate::baked_part_flipbooks::PartTables::new(texts.part_flipbooks);
        Self {
            id,
            rons: texts.sheets,
            body_rig_aliases: crate::library_aliases(texts.body_rigs.iter().map(|(key, _)| *key)),
            admitted_rigs: texts.body_rigs.iter().map(|_| RigCell::default()).collect(),
            body_rigs: texts.body_rigs,
            part_tables,
            portrait_rons: texts.portraits,
            portraits: OnceLock::new(),
            pack_catalog_texts: texts.pack_catalogs,
            pack_catalogs: OnceLock::new(),
            fx_sheets: OnceLock::new(),
            authored_effects: OnceLock::new(),
            registry,
            parsed_files,
            digest: OnceLock::new(),
            rigs_checked: false,
            image_paths: texts.image_paths,
            room_themes: texts.room_themes,
            scenery_shapes: texts.scenery_shapes,
            effect_ids: OnceLock::new(),
        }
    }

    fn of(id: u64, prepared: PreparedSheetTable) -> Self {
        Self {
            id,
            rons: prepared.texts.sheets,
            body_rig_aliases: crate::library_aliases(prepared.texts.body_rigs.iter().map(|(key, _)| *key)),
            body_rigs: prepared.texts.body_rigs,
            admitted_rigs: prepared.admitted_rigs,
            part_tables: prepared.part_tables,
            portrait_rons: prepared.texts.portraits,
            portraits: OnceLock::from(prepared.portraits),
            pack_catalog_texts: prepared.texts.pack_catalogs,
            pack_catalogs: OnceLock::from(prepared.pack_catalogs),
            fx_sheets: OnceLock::new(),
            authored_effects: OnceLock::new(),
            registry: prepared.registry,
            parsed_files: prepared.parsed_files,
            digest: OnceLock::new(),
            rigs_checked: true,
            image_paths: prepared.texts.image_paths,
            room_themes: prepared.texts.room_themes,
            scenery_shapes: prepared.texts.scenery_shapes,
            effect_ids: OnceLock::new(),
        }
    }


    pub fn effect_by_id(&self, id: ambition_vfx::FxId) -> Option<&crate::fx::AuthoredEffect> {
        let key = self.effect_ids.get_or_init(|| self.authored_effects().keys()
            .map(|key| (ambition_vfx::FxId::new(key), *key)).collect()).get(&id)?;
        self.authored_effects().get(key)
    }

    pub fn room_themes(&self) -> &crate::game_assets::RoomThemes { &self.room_themes }

    pub fn scenery_shapes(&self) -> &crate::scenery_shapes::SceneryShapes { &self.scenery_shapes }

    pub fn image_path(&self, logical: &str) -> Option<&str> {
        self.image_paths.get(logical).map(String::as_str)
    }

    /// Which generation this is: 0 for the table the process read first.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Every sheet manifest, as `(key, ron_text)` sorted by key.
    pub fn rons(&self) -> &[(&'static str, Arc<str>)] {
        &self.rons
    }

    /// Every body rig, as `(target, ron_text)` sorted by target.
    pub fn body_rigs(&self) -> &[(&'static str, Arc<str>)] {
        &self.body_rigs
    }

    pub(crate) fn body_rig(&self, target: &str) -> Option<&str> {
        self.body_rig_index(target).map(|index| self.body_rigs[index].1.as_ref())
    }

    fn body_rig_index(&self, target: &str) -> Option<usize> {
        let key = self.body_rig_aliases.get(target).map(String::as_str).unwrap_or(target);
        self.body_rigs.binary_search_by(|(name, _)| (*name).cmp(key)).ok()
    }

    /// `target`'s rig, read and prepared once for this and every later
    /// generation that holds the same text. `Err` names why the published file
    /// does not admit (only the unchecked first table can hold such a file).
    pub fn admitted_body_rig(&self, target: &str) -> Option<Result<&Arc<AdmittedBodyRig>, &str>> {
        let index = self.body_rig_index(target)?;
        let text = &self.body_rigs[index].1;
        Some(self.admitted_rigs[index].get_or_init(|| AdmittedBodyRig::admit(text)).as_ref().map_err(String::as_str))
    }

    /// Every portrait manifest, as `(asset path, ron_text)` sorted by path.
    pub fn portrait_rons(&self) -> &[(&'static str, Arc<str>)] {
        &self.portrait_rons
    }

    /// The portrait manifests, parsed on the first ask.
    pub fn portraits(&self) -> &crate::portrait::PortraitSheetRegistry {
        self.portraits.get_or_init(|| crate::portrait::PortraitSheetRegistry::from_baked_table(&self.portrait_rons))
    }

    /// Each sprite pack tier's catalog, as `(tier, json_text)` sorted by tier.
    pub fn pack_catalog_texts(&self) -> &[(&'static str, Arc<str>)] {
        &self.pack_catalog_texts
    }

    /// The sprite pack catalogs, keyed by tier, parsed on the first ask. A
    /// tier that does not parse or validate is disabled.
    pub fn pack_catalogs(&self) -> &bevy::platform::collections::HashMap<&'static str, crate::SpritePackCatalog> {
        self.pack_catalogs.get_or_init(|| crate::sprite_packs::catalogs_of(&self.pack_catalog_texts))
    }

    /// The effect sheets of this generation's records, built on the first ask.
    pub fn fx_sheets(&self) -> &[crate::fx::FxSheet] {
        self.fx_sheets.get_or_init(|| crate::fx::fx_sheets_of(&self.registry.sheets))
    }

    /// The authored effects of this generation's records, built on the first
    /// ask.
    pub fn authored_effects(&self) -> & std::collections::BTreeMap<&'static str, crate::fx::AuthoredEffect> {
        self.authored_effects.get_or_init(|| crate::fx::authored_effects_of(self.fx_sheets(), &self.registry.sheets))
    }

    /// The part flipbooks and what is derived from them.
    pub fn part_tables(&self) -> &crate::baked_part_flipbooks::PartTables {
        &self.part_tables
    }

    /// The records, keyed by file root.
    pub fn registry(&self) -> &crate::SheetRegistry {
        &self.registry
    }

    /// The digest of the mechanical projection of every record, in key
    /// order. Computed on the first ask.
    pub fn mechanics_digest(&self) -> &str {
        self.digest.get_or_init(|| mechanics_of(&self.registry, &self.body_rigs, &self.admitted_rigs, &self.part_tables, self.portraits()))
    }
}

/// The immutable sprite content selected by one App.
#[derive(bevy::prelude::Resource, Clone)]
pub struct SpriteContent {
    generation: Arc<SheetGeneration>,
    /// The sheets that a game registered itself. They have priority over the
    /// records of the libraries, and a new generation keeps them.
    registered: Arc<crate::character::sheets::AuthoredSheets>,
}

impl PartialEq for SpriteContent {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.generation, &other.generation) && Arc::ptr_eq(&self.registered, &other.registered)
    }
}
impl Eq for SpriteContent {}

impl std::fmt::Debug for SpriteContent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SpriteContent").field("generation", &self.generation.id).finish()
    }
}

impl Default for SpriteContent {
    fn default() -> Self {
        static EMPTY: OnceLock<SpriteContent> = OnceLock::new();
        EMPTY.get_or_init(|| Self { generation: Arc::new(SheetGeneration::empty()), registered: Arc::default() }).clone()
    }
}

impl SpriteContent {
    pub fn from_texts(texts: SheetTexts) -> Result<Self, SheetTableRefused> {
        let mut content = Self::default();
        let prepared = prepare_sheet_table(&content, texts)?;
        publish_prepared_sheet_table(&mut content, prepared);
        Ok(content)
    }

    /// This content with the sheets that a game registered itself.
    pub fn set_registered(&mut self, sheets: &crate::character::sheets::AuthoredSheets) {
        self.registered = Arc::new(sheets.clone());
    }

    /// The keys of the sheets that a game registered itself.
    pub fn registered_keys(&self) -> impl Iterator<Item = &str> {
        self.registered.keys()
    }

    /// Whether the picture at `path` is drawn with sharp pixels.
    pub fn is_pixel_art(&self, path: &str) -> bool {
        self.registered.is_pixel_art(path)
    }

    /// The record of `key`: a registered sheet, else a sheet of a library.
    pub fn record(&self, key: &str) -> Option<&crate::SheetRecord> {
        self.registered.get(key).or_else(|| self.generation.registry().get(key))
    }
}

pub fn current(content: &SpriteContent) -> &SheetGeneration { &content.generation }

pub fn sheet_rons(content: &SpriteContent) -> &[(&'static str, Arc<str>)] {
    current(content).rons()
}

/// The texts of one sheet generation.
#[derive(Clone, Debug, Default)]
pub struct SheetTexts {
    /// Every sheet manifest, as `(key, ron_text)` sorted by key.
    pub sheets: Vec<(&'static str, Arc<str>)>,
    /// Every body rig, as `(target, ron_text)` sorted by target.
    pub body_rigs: Vec<(&'static str, Arc<str>)>,
    /// Every part flipbook, sorted by key. Named, not read: a flipbook is
    /// read where it is decoded.
    pub part_flipbooks: Vec<crate::baked_part_flipbooks::PartFlipbookRow>,
    /// Every portrait manifest, as `(asset path, ron_text)` sorted by path.
    pub portraits: Vec<(&'static str, Arc<str>)>,
    /// Each sprite pack tier's catalog, as `(tier, json_text)` sorted by tier.
    pub pack_catalogs: Vec<(&'static str, Arc<str>)>,
    pub image_paths: std::collections::BTreeMap<String, String>,
    pub room_themes: crate::game_assets::RoomThemes,
    pub scenery_shapes: crate::scenery_shapes::SceneryShapes,
}

impl SheetTexts {
    /// The texts of the current generation, to edit.
    pub fn current(content: &SpriteContent) -> Self {
        let generation = current(content);
        Self {
            sheets: generation.rons().to_vec(),
            body_rigs: generation.body_rigs().to_vec(),
            part_flipbooks: generation.part_tables().rows().to_vec(),
            portraits: generation.portrait_rons().to_vec(),
            pack_catalogs: generation.pack_catalog_texts().to_vec(),
            image_paths: generation.image_paths.clone(),
            room_themes: generation.room_themes.clone(),
            scenery_shapes: generation.scenery_shapes.clone(),
        }
    }
}

/// Why a sheet table was not published: each file that does not parse, and
/// each key that two files give, with its error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetTableRefused(pub Vec<(String, String)>);

impl std::fmt::Display for SheetTableRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} sheet file(s) are refused:", self.0.len())?;
        for (file, error) in &self.0 {
            write!(f, "\n  {file}: {error}")?;
        }
        Ok(())
    }
}

/// A sheet table parsed and checked, ready to publish. Parsing the whole
/// table costs about a second in a debug build, so a caller can prepare it
/// off the frame and publish it later.
pub struct PreparedSheetTable {
    texts: SheetTexts,
    /// Aligned with `texts.body_rigs`.
    admitted_rigs: Vec<RigCell>,
    registry: crate::SheetRegistry,
    parsed_files: bevy::platform::collections::HashMap<String, Vec<crate::SheetRecord>>,
    parsed_now: usize,
    part_tables: crate::baked_part_flipbooks::PartTables,
    portraits: crate::portrait::PortraitSheetRegistry,
    pack_catalogs: bevy::platform::collections::HashMap<&'static str, crate::SpritePackCatalog>,
}

impl PreparedSheetTable {
    pub fn registry(&self) -> &crate::SheetRegistry { &self.registry }

    /// The sheet files this preparation parsed: each file whose text the
    /// current generation does not hold for its root.
    pub fn parsed_now(&self) -> usize {
        self.parsed_now
    }

    /// Whether this table changes a fact that simulation or a cast reads
    /// from `live`: the mechanical projection of a record (body boxes,
    /// hurtboxes, attack volumes, frame timing, tuning; see
    /// [`crate::sheet_mechanics`]), the landmarks, a body rig, or a portrait
    /// manifest (a cast is prepared against the portrait names). A table that
    /// changes none of them changes only where frames are drawn from (pages,
    /// rects, pixels) and the pack catalogs.
    pub fn changes_mechanics_of(&self, live: &SheetGeneration) -> bool {
        mechanics_of(&self.registry, &self.texts.body_rigs, &self.admitted_rigs, &self.part_tables, &self.portraits) != live.mechanics_digest()
    }
}

/// Parse and check `texts`. A table with a sheet that does not parse, a body
/// rig that does not parse or prepare, or a part flipbook at any quality that
/// does not decode, is refused with each such file named. Each flipbook is
/// retained and its landmarks are projected before publication. Unchanged
/// sources reuse their admitted tables.
pub fn prepare_sheet_table(content: &SpriteContent, mut texts: SheetTexts) -> Result<PreparedSheetTable, SheetTableRefused> {
    texts.sheets.sort_by_key(|row| row.0);
    texts.body_rigs.sort_by_key(|row| row.0);
    texts.part_flipbooks.sort_by_key(|row| row.0);
    texts.portraits.sort_by_key(|row| row.0);
    texts.pack_catalogs.sort_by_key(|row| row.0);
    let mut duplicates = Vec::new();
    for (kind, keys) in [
        ("sheet", texts.sheets.iter().map(|row| row.0).collect::<Vec<_>>()),
        ("rig", texts.body_rigs.iter().map(|row| row.0).collect()),
        ("part", texts.part_flipbooks.iter().map(|row| row.0).collect()),
        ("portrait", texts.portraits.iter().map(|row| row.0).collect()),
        ("pack", texts.pack_catalogs.iter().map(|row| row.0).collect()),
    ] {
        duplicates.extend(keys.windows(2).filter(|pair| pair[0] == pair[1])
            .map(|pair| (pair[0].to_owned(), format!("Duplicate {kind} identity: {}", pair[0]))));
    }
    if !duplicates.is_empty() { return Err(SheetTableRefused(duplicates)); }
    let previous = current(content);
    let (parsed_files, mut failed, parsed_now) = crate::parse_sheet_files(&text_pairs(&texts.sheets), Some((previous.rons(), &previous.parsed_files)));
    let admitted_rigs = crate::parallel_map(&texts.body_rigs, |(target, text)| {
        // The current generation's cell for this same text, when it holds one.
        let held = previous.body_rigs.binary_search_by(|(name, _)| (*name).cmp(target)).ok()
            .filter(|&at| previous.body_rigs[at].1 == *text)
            .map(|at| &previous.admitted_rigs[at]);
        let admitted_ok = held.is_some_and(|cell| matches!(cell.get(), Some(Ok(_))));
        if !admitted_ok && rig_needs_check(previous.body_rigs(), previous.rigs_checked, target, text) {
            let cell = RigCell::default();
            let refused = cell.get_or_init(|| AdmittedBodyRig::admit(text)).as_ref().err()
                .map(|error| (format!("{target}_body_rig.ron"), error.clone()));
            (cell, refused)
        } else {
            (held.cloned().unwrap_or_default(), None)
        }
    });
    let (admitted_rigs, refused): (Vec<_>, Vec<_>) = admitted_rigs.into_iter().unzip();
    failed.extend(refused.into_iter().flatten());
    let portraits = crate::portrait::PortraitSheetRegistry::checked(&texts.portraits).map_err(|mut refused| failed.append(&mut refused));
    let pack_catalogs = crate::sprite_packs::checked_catalogs(&texts.pack_catalogs).map_err(|mut refused| failed.append(&mut refused));
    let (Ok(portraits), Ok(pack_catalogs), true) = (portraits, pack_catalogs, failed.is_empty()) else {
        return Err(SheetTableRefused(failed));
    };
    let part_tables = crate::baked_part_flipbooks::PartTables::prepared(texts.part_flipbooks.clone(), current(content).part_tables())
        .map_err(SheetTableRefused)?;
    let index = crate::index_parsed(&text_pairs(&texts.sheets), &parsed_files, Vec::new());
    if !index.failed.is_empty() { return Err(SheetTableRefused(index.failed)); }
    let registry = crate::SheetRegistry::from_index(index);
    Ok(PreparedSheetTable { texts, admitted_rigs, registry, parsed_files, parsed_now, part_tables, portraits, pack_catalogs })
}

/// Whether a preparation must parse and prepare the rig `text` of `target`.
/// Not when the current generation holds the same text AND checked it: the
/// first generation was not checked, so the same text there is no proof
/// (found in review, 2026-10-17).
fn rig_needs_check<T: AsRef<str>>(current: &[(&str, T)], current_checked: bool, target: &str, text: &str) -> bool {
    let unchanged = current.binary_search_by(|(name, _)| (*name).cmp(target)).is_ok_and(|at| current[at].1.as_ref() == text);
    !(unchanged && current_checked)
}

/// Make `prepared` the sheet table every reader reads, with the records
/// parsed from it, and return the new generation's id.
///
/// The records feed simulation too (body sizes, hurtboxes, attack volumes,
/// a boss's size), so the caller publishes only where no session is live.
/// A session retains its accepted records through a `SpriteContent` clone.
pub fn publish_prepared_sheet_table(content: &mut SpriteContent, prepared: PreparedSheetTable) -> u64 {
    let generation = Arc::new(SheetGeneration::of(content.generation.id + 1, prepared));
    let id = generation.id;
    content.generation = generation;
    id
}

pub fn publish_sheet_generation(content: &mut SpriteContent, texts: SheetTexts) -> Result<u64, SheetTableRefused> {
    let prepared = prepare_sheet_table(content, texts)?;
    Ok(publish_prepared_sheet_table(content, prepared))
}

#[cfg(test)]
mod tests {
    use super::rig_needs_check;

    #[test]
    fn a_retired_generation_lives_until_its_last_consumer_releases_it() {
        let mut content = super::SpriteContent::from_texts(super::SheetTexts::default()).unwrap();
        let retired = std::sync::Arc::downgrade(&content.generation);
        let session = content.clone();
        super::publish_sheet_generation(&mut content, super::SheetTexts::default()).unwrap();
        assert!(retired.upgrade().is_some());
        drop(session);
        assert!(retired.upgrade().is_none());
    }

    /// A rig is taken without a check only from a generation that checked it:
    /// an unchanged rig of the unchecked first table is checked again. The
    /// control: an unchanged rig of a checked generation is not.
    #[test]
    fn an_unchanged_rig_is_taken_only_from_a_checked_generation() {
        let current = [("alice", "rig a"), ("bob", "rig b")];
        assert!(!rig_needs_check(&current, true, "bob", "rig b"), "control: an unchanged rig of a checked generation");
        assert!(rig_needs_check(&current, false, "bob", "rig b"), "an unchanged rig of the unchecked first table was not checked");
        assert!(rig_needs_check(&current, true, "bob", "rig b2"), "a changed rig");
        assert!(rig_needs_check(&current, true, "carol", "rig c"), "a new rig");
    }
}

fn text_pairs<'a>(texts: &'a [(&'static str, Arc<str>)]) -> Vec<(&'static str, &'a str)> {
    texts.iter().map(|(key, text)| (*key, text.as_ref())).collect()
}

fn mechanics_of(
    registry: &crate::SheetRegistry,
    rigs: &[(&'static str, Arc<str>)],
    admitted: &[RigCell],
    parts: &crate::baked_part_flipbooks::PartTables,
    portraits: &crate::portrait::PortraitSheetRegistry,
) -> String {
    let mut hash = blake3::Hasher::new();
    let mut piece = |label: &str, bytes: &[u8]| {
        hash.update(&(label.len() as u64).to_le_bytes());
        hash.update(label.as_bytes());
        hash.update(&(bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    };
    piece("sheets", crate::character::sheets::mechanics_digest_of(&registry.sheets).as_bytes());
    for ((key, text), cell) in rigs.iter().zip(admitted).filter(|((key, _), _)| crate::quality_variant_marker(key).is_none()) {
        let rig = &cell.get_or_init(|| AdmittedBodyRig::admit(text)).as_ref()
            .expect("An admitted generation has valid rigs").published.definition;
        piece("rig-key", key.as_bytes());
        piece("rig", &bincode::serialize(rig).expect("Rig schema serialization"));
    }
    piece("landmarks", parts.landmarks().1.as_bytes());
    for target in portraits.available_targets() { piece("portrait", target.as_bytes()); }
    hash.finalize().to_hex().to_string()
}
