use std::path::Path;

#[derive(serde::Deserialize)]
struct Selection {
    schema: String,
    files: std::collections::BTreeSet<String>,
}

fn main() {
    println!("cargo:rerun-if-env-changed=AMBITION_SLICE_INPUTS");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_STATIC_CONTENT").is_some() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("library.json");
        let selected = std::env::var_os("AMBITION_SLICE_INPUTS").map(|path| {
            let path = Path::new(&path);
            println!("cargo:rerun-if-changed={}", path.display());
            let selection: Selection =
                serde_json::from_slice(&std::fs::read(path).expect("slice inputs"))
                    .expect("slice selection");
            assert_eq!(selection.schema, "ambition.slice.inputs.v1");
            selection.files
        });
        ambition_content_pack::embed::embed_library_selection(
            &manifest,
            &[ambition_sprite_part_format::compile_metadata],
            selected.as_ref(),
        );
    }
}
