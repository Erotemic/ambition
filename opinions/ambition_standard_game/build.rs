fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "static_content")]
    ambition_content_pack::embed::embed_library(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("library/library.json"),
        &[ambition_sprite_part_format::compile_metadata],
    );
}
