//! An explicit shared-library fixture for corpus tests.

pub fn shared_sprites() -> crate::SpriteContent {
    static CONTENT: std::sync::OnceLock<crate::SpriteContent> = std::sync::OnceLock::new();
    CONTENT.get_or_init(|| {
        let libraries = shared_libraries();
        crate::SpriteContent::from_texts(crate::baked_sheet_rons::SheetTexts::from_libraries(&libraries).expect("Generate the shared art before corpus tests")).expect("shared metadata fixture")
    }).clone()
}

/// Select the shared library for a corpus test.
pub fn shared_libraries() -> ambition_asset_manager::content_library::ContentLibraries {
    use ambition_asset_manager::content_library::{ContentLibraries, ContentLibrary};
    let mut libraries = ContentLibraries::default();
    let path = std::env::var_os("AMBITION_CONTENT_LIBRARY").map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../game/ambition_content_library/library.json")));
    libraries.insert(ContentLibrary::read(path).expect("shared library fixture")).unwrap();
    libraries
}
