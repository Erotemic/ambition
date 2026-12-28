//! Build one sprite generation from explicitly selected libraries.

use ambition_asset_manager::content_library::{ContentLibraries, LibrarySnapshot, LibraryFileData};
use ambition_platformer2d_core::room_metadata::BackdropLayers;
use crate::{baked_sheet_rons::SheetTexts, baked_part_flipbooks::BakedPartFlipbook, published_tree::kept};
use std::collections::BTreeMap;

fn product_key(library: &str, logical: &str, suffix: &str) -> String {
    let stem = logical.strip_suffix(suffix).expect("suffix checked");
    let mut path = stem.to_owned();
    for (folder, marker) in crate::sprite_tree::TIERS {
        if let Some(rest) = stem.strip_prefix(&format!("{folder}/")) {
            path = format!("sprites/full/{rest}.{marker}");
            break;
        }
    }
    format!("content://{library}/{path}")
}

impl crate::game_assets::RoomThemes {
    /// Read backdrop recipes and room art settings from the selected libraries.
    pub fn from_snapshot(snapshot: &LibrarySnapshot) -> Result<Self, String> {
        let mut result = Self::default();
        let mut variants = BTreeMap::new();
        for (key, file) in snapshot.files.iter() {
            if !matches!(file.logical.as_str(), "data/room_themes.json" | "data/scenery_backdrops.json" | "data/backdrop_variants.json")
                || *key != format!("content://{}/{}", file.library, file.logical) {
                continue;
            }
            let bytes = file.read()?;
            // `scenery_backdrops.json` is written by `ambition_ldtk_tools
            // scenery apply`: the backdrops of rooms dressed by a composition.
            if file.logical != "data/backdrop_variants.json" {
                let themes = serde_json::from_slice(&bytes).map_err(|error| format!("{key}: {error}"))?;
                result.merge(themes)?;
            } else {
                let choices: BTreeMap<String, Vec<BackdropLayers>> =
                    serde_json::from_slice(&bytes).map_err(|error| format!("{key}: {error}"))?;
                for (recipe, choices) in choices {
                    if variants.insert(recipe.clone(), choices).is_some() {
                        return Err(format!("Two libraries define variants for backdrop recipe {recipe:?}"));
                    }
                }
            }
        }
        result.set_backdrop_variants(variants)?;
        Ok(result)
    }
}

impl SheetTexts {
    pub fn from_libraries(libraries: &ContentLibraries) -> Result<Self, String> {
        Self::from_snapshot(&libraries.snapshot()?, None)
    }

    pub fn from_snapshot(snapshot: &LibrarySnapshot, previous: Option<&crate::SpriteContent>) -> Result<Self, String> {
        let libraries = &snapshot.libraries;
        let all_files = &snapshot.files;
        let mut old = bevy::platform::collections::HashMap::new();
        if let Some(content) = previous {
            let generation = crate::baked_sheet_rons::current(content);
            for (kind, table) in [("sheet", generation.rons()), ("rig", generation.body_rigs()), ("portrait", generation.portrait_rons()), ("pack", generation.pack_catalog_texts())] {
                old.extend(table.iter().map(|(key, text)| (format!("{kind}:{key}"), (*key, text.clone()))));
            }
            old.extend(generation.part_tables().rows().iter().map(|(key, table, _)| (format!("part:{key}"), (*key, match table {
                BakedPartFlipbook::Ron(text) => text.clone(), _ => std::sync::Arc::from(""),
            }))));
        }
        let mut texts = Self { room_themes: crate::game_assets::RoomThemes::from_snapshot(snapshot)?,
            scenery_shapes: crate::scenery_shapes::SceneryShapes::from_snapshot(snapshot)?, ..Self::default() };
        let mut pending = Vec::new();
        for library in libraries.iter() {
            let prefix = format!("content://{}/", library.manifest.id);
            for (_, file) in all_files.iter().filter(|(key, file)| key.strip_prefix(&prefix) == Some(file.logical.as_str())) {
                let logical = &file.logical;
                let address = format!("content://{}/{}", library.manifest.id, logical);
                if logical.ends_with(".png") {
                    let immutable = file.asset_path().to_owned();
                    texts.image_paths.insert(address.clone(), immutable.clone());
                    if all_files.get(logical).is_some_and(|candidate| candidate.library == library.manifest.id) {
                        texts.image_paths.insert(logical.clone(), immutable);
                    }
                    continue;
                }
                let suffix = ["_spritesheet.ron", "_body_rig.ron", "_parts.ron", "_portraits.ron"]
                    .into_iter().find(|suffix| logical.ends_with(suffix));
                let pack = logical.starts_with("sprite_packs/") && logical.ends_with("/ultrapack.json");
                if suffix.is_none() && !pack { continue; }
                let kind = match suffix { Some("_spritesheet.ron") => "sheet", Some("_body_rig.ron") => "rig", Some("_parts.ron") => "part", Some("_portraits.ron") => "portrait", _ => "pack" };
                let key = match suffix {
                    Some("_portraits.ron") => address.clone(),
                    Some(suffix) => product_key(&library.manifest.id, logical, suffix),
                    None => format!("content://{}/{}", library.manifest.id, logical.split('/').nth(1).unwrap()),
                };
                let held = old.get(&format!("{kind}:{key}")).cloned();
                let key = held.as_ref().map(|row| row.0).unwrap_or_else(|| kept(key));
                if kind == "part" {
                    let compiled = ambition_sprite_part_format::compiled_path(logical).expect("part table");
                    let address = format!("content://{}/{compiled}", library.manifest.id);
                    if let Some(binary) = all_files.get(&address) {
                        let bytes = binary.read()?;
                        texts.part_flipbooks.push((key, BakedPartFlipbook::Encoded(bytes.into()), kept(address)));
                        continue;
                    }
                }
                if kind == "part" && file.generation.is_some() {
                    if let LibraryFileData::Native(path) = &file.data {
                        let path = kept(path.to_string_lossy().into_owned());
                        texts.part_flipbooks.push((key, BakedPartFlipbook::File(path), path));
                        continue;
                    }
                }
                let (source, held) = match &file.data {
                    LibraryFileData::Native(path) => (Source::Native { path: path.clone(), digest: file.sha256.clone() }, held.map(|row| row.1)),
                    LibraryFileData::Embedded(Some(bytes)) => (Source::Ready(std::sync::Arc::from(std::str::from_utf8(bytes).map_err(|error| format!("{address}: {error}"))?)), None),
                    LibraryFileData::Embedded(None) => return Err(format!("Library metadata is not embedded: {address}")),
                };
                pending.push(Pending { kind, key, address, source, held });
            }
        }
        let read = read_texts(&pending)?;
        for (item, text) in pending.into_iter().zip(read) {
            let text = match item.held { Some(previous) if *previous == *text => previous, _ => text };
            let key = item.key;
            match item.kind {
                "sheet" => texts.sheets.push((key, text)),
                "rig" => texts.body_rigs.push((key, text)),
                "portrait" => texts.portraits.push((key, text)),
                "part" => texts.part_flipbooks.push((key, BakedPartFlipbook::Ron(text), kept(item.address))),
                _ => texts.pack_catalogs.push((key, text)),
            }
        }
        texts.sheets.sort_by_key(|row| row.0);
        texts.body_rigs.sort_by_key(|row| row.0);
        texts.part_flipbooks.sort_by_key(|row| row.0);
        texts.portraits.sort_by_key(|row| row.0);
        texts.pack_catalogs.sort_by_key(|row| row.0);
        Ok(texts)
    }
}

/// Where the text of one metadata file comes from.
enum Source {
    /// A file on disk, and the digest that its publication records, if any.
    Native { path: std::path::PathBuf, digest: Option<String> },
    /// Text that is already in memory.
    Ready(std::sync::Arc<str>),
}

/// One metadata file that a generation reads.
struct Pending {
    kind: &'static str,
    key: &'static str,
    address: String,
    source: Source,
    /// The text of the current generation for this key.
    held: Option<std::sync::Arc<str>>,
}

/// The most threads that read metadata files at one time.
const READERS: usize = 6;

/// The text of each pending file, in the same order.
///
/// An app reads thousands of small files when it starts. On a virtual or
/// network file system each open waits, so the files are read on some
/// threads.
///
/// A file whose publication records its sha256 is read once in a process,
/// because that digest identifies the content. Each test builds its own app,
/// and the second app reads none of these files. A file without a digest
/// (an authored tree) is read each time, because it can change.
///
/// "Once" holds when apps start together too: test threads begin at the same
/// moment, and without [`READING`] each would miss the empty cache and read the
/// whole published tree itself, every one of them waiting on the same file
/// system. The first reads; the rest wait for it and find their texts cached.
///
/// Across processes, the first app of a process reads the published texts from
/// one pack that an earlier process kept on the temporary disk
/// ([`crate::published_cache::packed_texts`]), and opens only the files whose
/// digests no pack holds.
fn read_texts(pending: &[Pending]) -> Result<Vec<std::sync::Arc<str>>, String> {
    use std::sync::{Arc, Mutex, PoisonError};
    /// Held while published files are read into [`PUBLISHED`].
    static READING: Mutex<()> = Mutex::new(());

    let mut texts: Vec<Option<Result<Arc<str>, String>>> = pending.iter().map(|_| None).collect();
    let digest_of = |index: usize| match &pending[index].source {
        Source::Native { digest: Some(digest), .. } => Some(digest),
        _ => None,
    };
    for (index, item) in pending.iter().enumerate() {
        if let Source::Ready(text) = &item.source {
            texts[index] = Some(Ok(text.clone()));
        }
    }
    let (authored, mut published): (Vec<usize>, Vec<usize>) = (0..pending.len())
        .filter(|&index| texts[index].is_none())
        .partition(|&index| digest_of(index).is_none());
    let take_cached = |texts: &mut Vec<Option<Result<Arc<str>, String>>>, published: &mut Vec<usize>| {
        let cache = PUBLISHED.lock().unwrap_or_else(PoisonError::into_inner);
        published.retain(|&index| match cache.get(digest_of(index).expect("published")) {
            Some(text) => {
                texts[index] = Some(Ok(text.clone()));
                false
            }
            None => true,
        });
    };
    take_cached(&mut texts, &mut published);
    for (index, result) in read_files(pending, &authored) {
        texts[index] = Some(result);
    }
    if !published.is_empty() {
        let _reading = READING.lock().unwrap_or_else(PoisonError::into_inner);
        // What another app read while this one waited.
        take_cached(&mut texts, &mut published);
        // What an earlier process read: one pack on the temporary disk.
        let mut digests: Vec<&str> = published.iter().map(|&index| digest_of(index).expect("published").as_str()).collect();
        digests.sort_unstable();
        digests.dedup();
        let dir = crate::published_cache::dir();
        let (packed, whole) = crate::published_cache::packed_texts(&dir, &digests);
        let mut cache = PUBLISHED.lock().unwrap_or_else(PoisonError::into_inner);
        cache.extend(packed);
        drop(cache);
        take_cached(&mut texts, &mut published);
        let read = read_files(pending, &published);
        let mut cache = PUBLISHED.lock().unwrap_or_else(PoisonError::into_inner);
        for (index, result) in read {
            if let Ok(text) = &result {
                cache.insert(digest_of(index).expect("published").clone(), text.clone());
            }
            texts[index] = Some(result);
        }
        if !whole {
            let kept: Option<Vec<(&str, &str)>> = digests.iter()
                .map(|&digest| cache.get(digest).map(|text| (digest, &**text)))
                .collect();
            if let Some(kept) = kept {
                crate::published_cache::keep_texts(&dir, &kept);
            }
        }
    }
    texts.into_iter().map(|text| text.expect("each pending file has a text")).collect()
}

/// Texts of the process's published files, by the sha256 their publication records.
static PUBLISHED: std::sync::Mutex<std::collections::BTreeMap<String, std::sync::Arc<str>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Read the files on disk at `indices` of `pending`, on up to [`READERS`] threads.
fn read_files(pending: &[Pending], indices: &[usize]) -> Vec<(usize, Result<std::sync::Arc<str>, String>)> {
    let read = |index: usize| -> Result<std::sync::Arc<str>, String> {
        let Source::Native { path, .. } = &pending[index].source else { unreachable!("only a file on disk is read") };
        std::fs::read_to_string(path).map(std::sync::Arc::from).map_err(|error| format!("{}: {error}", path.display()))
    };
    let workers = READERS.min(indices.len().div_ceil(64)).max(1);
    let chunk = indices.len().div_ceil(workers).max(1);
    if workers == 1 {
        return indices.iter().map(|&index| (index, read(index))).collect();
    }
    std::thread::scope(|scope| {
        let handles: Vec<_> = indices.chunks(chunk)
            .map(|part| scope.spawn(move || part.iter().map(|&index| (index, read(index))).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|handle| handle.join().expect("a metadata reader panicked")).collect()
    })
}

/// Keep the source of a metadata reference when it names an image.
pub(crate) fn image_in(source: &str, image: &str) -> String {
    if image.contains("://") { return image.to_owned(); }
    let Some((scheme, rest)) = source.split_once("://") else { return image.to_owned() };
    if !image.contains('/') {
        let directory = source.rsplit_once('/').map(|(directory, _)| directory).unwrap_or(source);
        return format!("{directory}/{image}");
    }
    if scheme == "content" {
        let Some((library, _)) = rest.split_once('/') else { return image.to_owned() };
        format!("content://{library}/{image}")
    } else {
        format!("{scheme}://{image}")
    }
}

#[cfg(test)]
mod tests {
    use super::image_in;

    #[test]
    fn an_image_keeps_its_metadata_source_or_its_explicit_owner() {
        for source in ["game://sprites/full/body.ron", "content://shared/sprites/full/body.ron"] {
            assert_eq!(image_in(source, "body.png"), source.replace(".ron", ".png"));
            assert_eq!(image_in(source, "content://other/art/body.png"), "content://other/art/body.png");
        }
        assert_eq!(image_in("game://sprites/full/body.ron", "sprites/full/body.png"), "game://sprites/full/body.png");
        assert_eq!(image_in("content://shared/sprites/full/body.ron", "sprites/full/body.png"), "content://shared/sprites/full/body.png");
    }
}

#[cfg(test)]
mod compiled_metadata_tests {
    use super::*;
    use ambition_asset_manager::content_library::{ContentLibrary, EmbeddedLibrary, EmbeddedLibraryFile};

    const PARTS: &str = r#"(
        schema_version: 1, target: "fixture", pages: ["fixture_parts.png"],
        frame_size: (20, 30), feet_pixel: (10.0, 29.0),
        parts: [(name: "body", page: 0, rect: (0, 0, 4, 5), pivot: (2.0, 2.5))],
        clips: {"idle": (frame_duration_s: 0.1, frames: [
            [(part: 0, at: (-1.0, -20.0), rotation: 0.5, scale: (1.0, 0.9))],
            [(part: 0, at: (2.0, -21.0), rotation: 0.0, scale: (1.0, 1.0))],
        ])},
    )"#;

    #[test]
    fn a_served_library_prepares_parts_without_reading_ron_at_startup() {
        let logical = "sprites/full/fixture_parts.ron";
        let (path, bytes) = ambition_sprite_part_format::compile_metadata(logical, PARTS.as_bytes()).unwrap().unwrap();
        let path = kept(path);
        let files = Box::leak(vec![
            EmbeddedLibraryFile { path: logical, address: logical, png_digest: None, bytes: None },
            EmbeddedLibraryFile { path, address: path, png_digest: None, bytes: Some(Box::leak(bytes.into_boxed_slice())) },
        ].into_boxed_slice());
        let embedded = Box::leak(Box::new(EmbeddedLibrary {
            manifest: r#"{"schema":"ambition.content_library.v1","id":"fixture","version":"1","asset_roots":{"generated":"runtime"}}"#,
            catalog: r#"{"entries":{}}"#, files,
        }));
        let mut libraries = ContentLibraries::default();
        libraries.insert(ContentLibrary::from_embedded(embedded).unwrap()).unwrap();
        let texts = SheetTexts::from_libraries(&libraries).unwrap();
        let actual = texts.part_flipbooks[0].1.decode().unwrap();
        let expected = crate::character::rigged::RiggedSpriteAsset::from_published_ron(PARTS).unwrap();
        assert_eq!(actual.frame("idle", 0), expected.frame("idle", 0));
        assert_eq!(actual.frame("idle", 1), expected.frame("idle", 1));
        assert_eq!(actual.parts[0].rect, expected.parts[0].rect);
        crate::SpriteContent::from_texts(texts).expect("the compiled tables pass normal generation preparation");
    }

    #[test]
    fn malformed_part_source_is_reported_at_build_time() {
        let error = ambition_sprite_part_format::compile_metadata("sprites/full/broken_parts.ron", b"not a table").unwrap_err();
        assert!(error.contains("sprites/full/broken_parts.ron"));
    }
}
