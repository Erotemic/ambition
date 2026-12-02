//! Link the shared library when a provider pack declares its manifest.

use ambition_content_pack::embed::{self, LibraryLink};
use std::path::Path;

pub fn embed_pack(root: &str) {
    let shared = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ambition_content_library");
    println!(
        "cargo:rerun-if-changed={}",
        shared.join("embed_pack.rs").display()
    );
    let manifest = shared.join("library.json");
    let symbol = if std::env::var_os("CARGO_FEATURE_SERVED_CONTENT").is_some() {
        "ambition_content_library::SERVED"
    } else {
        "ambition_content_library::EMBEDDED"
    };
    embed::embed_pack(
        root,
        &[ambition_sprite_part_format::compile_metadata],
        &[LibraryLink {
            manifest: &manifest,
            symbol,
        }],
    );
}
