//! Catalog parsing for the character catalog.
//!
//! This crate owns the catalog schema, parser, and resolver; experience
//! providers own the roster data they register in each Bevy `App`.

use super::entry::CharacterCatalogData;

/// Parse a catalog RON string without panicking.
///
/// Provider registration is a transactional build-time boundary.
pub fn try_parse_catalog(ron_text: &str) -> Result<CharacterCatalogData, String> {
    ron::from_str(ron_text).map_err(|error| error.to_string())
}

/// Parse a trusted embedded catalog RON string.
///
/// Tests and narrow fixtures that intentionally embed one known catalog may use
/// this convenience wrapper. Provider-facing registration uses
/// [`try_parse_catalog`] so malformed fragments remain ordinary errors.
pub fn parse_catalog(ron_text: &str) -> CharacterCatalogData {
    try_parse_catalog(ron_text).expect("character catalog RON should parse")
}

/// Ambition's shipped cast, read from its source files: the shared presets and
/// each character's file, merged as the content pack merges them. For tests
/// that need real authored characters without the content crate.
#[cfg(any(test, feature = "test-support"))]
pub fn shipped_catalog_for_test() -> CharacterCatalogData {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game/ambition_content/assets/data");
    let read = |path: &std::path::Path| {
        let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        try_parse_catalog(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    };
    let mut cast = read(&data.join("character_catalog.ron"));
    let mut files: Vec<_> = std::fs::read_dir(data.join("characters"))
        .expect("the shipped characters are readable")
        .map(|file| file.expect("a character file").path())
        .collect();
    files.sort();
    for file in files {
        let twice = cast.merge(read(&file));
        assert!(twice.is_empty(), "{} states again {twice:?}", file.display());
    }
    let refused = cast.resolve_heights();
    assert!(refused.is_empty(), "{refused:?}");
    cast
}
