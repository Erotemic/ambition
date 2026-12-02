use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_STATIC_CONTENT").is_some() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("library.json");
        ambition_content_pack::embed::embed_library(
            &manifest,
            &[ambition_sprite_part_format::compile_metadata],
        );
    }
}
