//! Build one sprite generation from explicitly selected libraries.

use ambition_asset_manager::content_library::{ContentLibraries, LibrarySnapshot, LibraryFileData};
use crate::{baked_sheet_rons::SheetTexts, baked_part_flipbooks::BakedPartFlipbook, published_tree::kept};

fn product_key(library: &str, logical: &str, suffix: &str) -> String {
    let stem = logical.strip_suffix(suffix).expect("suffix checked");
    let mut path = stem.to_owned();
    for (folder, marker) in crate::sprite_tree::TIERS {
        if let Some(rest) = stem.strip_prefix(&format!("{folder}/")) {
            path = format!("sprites/{rest}.{marker}");
            break;
        }
    }
    format!("content://{library}/{path}")
}

impl crate::game_assets::RoomThemes {
    /// Read backdrop recipes and room art settings from the selected libraries.
    pub fn from_snapshot(snapshot: &LibrarySnapshot) -> Result<Self, String> {
        let mut result = Self::default();
        for (key, file) in snapshot.files.iter() {
            if file.logical != "data/room_themes.json"
                || *key != format!("content://{}/{}", file.library, file.logical) {
                continue;
            }
            let themes = serde_json::from_slice(&file.read()?).map_err(|error| format!("{key}: {error}"))?;
            result.merge(themes)?;
        }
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
        let mut old = std::collections::HashMap::new();
        if let Some(content) = previous {
            let generation = crate::baked_sheet_rons::current(content);
            for (kind, table) in [("sheet", generation.rons()), ("rig", generation.body_rigs()), ("portrait", generation.portrait_rons()), ("pack", generation.pack_catalog_texts())] {
                old.extend(table.iter().map(|(key, text)| (format!("{kind}:{key}"), (*key, text.clone()))));
            }
            old.extend(generation.part_tables().rows().iter().map(|(key, table, _)| (format!("part:{key}"), (*key, match table {
                BakedPartFlipbook::Ron(text) => text.clone(), _ => std::sync::Arc::from(""),
            }))));
        }
        let mut texts = Self { room_themes: crate::game_assets::RoomThemes::from_snapshot(snapshot)?, ..Self::default() };
        for library in libraries.iter() {
            let prefix = format!("content://{}/", library.manifest.id);
            for (_, file) in all_files.iter().filter(|(key, file)| key.strip_prefix(&prefix) == Some(file.logical.as_str())) {
                let logical = &file.logical;
                let address = format!("content://{}/{}", library.manifest.id, logical);
                if logical == "data/room_themes.json" {
                    continue;
                }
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
                let text = match &file.data {
                    LibraryFileData::Native(path) => {
                        let text = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
                        match held { Some((_, previous)) if previous.as_ref() == text => previous, _ => std::sync::Arc::from(text) }
                    },
                    LibraryFileData::Embedded(Some(bytes)) => std::sync::Arc::from(std::str::from_utf8(bytes).map_err(|error| format!("{address}: {error}"))?),
                    LibraryFileData::Embedded(None) => return Err(format!("Library metadata is not embedded: {address}")),
                };
                match kind {
                    "sheet" => texts.sheets.push((key, text)),
                    "rig" => texts.body_rigs.push((key, text)),
                    "portrait" => texts.portraits.push((key, text)),
                    "part" => texts.part_flipbooks.push((key, BakedPartFlipbook::Ron(text), kept(address))),
                    _ => texts.pack_catalogs.push((key, text)),
                }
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
        for source in ["game://sprites/body.ron", "content://shared/sprites/body.ron"] {
            assert_eq!(image_in(source, "body.png"), source.replace(".ron", ".png"));
            assert_eq!(image_in(source, "content://other/art/body.png"), "content://other/art/body.png");
        }
        assert_eq!(image_in("game://sprites/body.ron", "sprites/body.png"), "game://sprites/body.png");
        assert_eq!(image_in("content://shared/sprites/body.ron", "sprites/body.png"), "content://shared/sprites/body.png");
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
        let logical = "sprites/fixture_parts.ron";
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
        let error = ambition_sprite_part_format::compile_metadata("sprites/broken_parts.ron", b"not a table").unwrap_err();
        assert!(error.contains("sprites/broken_parts.ron"));
    }
}
