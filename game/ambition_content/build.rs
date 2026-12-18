//! Embed Ambition's pack in a build that has no source tree: the list is
//! `assets/pack.ron` itself (`ambition_content_pack::embed`). Under
//! `static_map`, embed each world file the pack's `data/worlds.ron` lists:
//! that file is the one list of the worlds.

use std::path::Path;

#[path = "../ambition_content_library/embed_pack.rs"]
mod shared_library;

#[path = "../../crates/ambition_asset_manager/src/editor_art_refs.rs"]
mod editor_art_refs;

fn main() {
    shared_library::embed_pack("assets");
    embed_worlds();
}

/// Only the file names: the pack's own compile checks the rest.
#[derive(serde::Deserialize)]
struct Worlds {
    worlds: Vec<World>,
}

#[derive(serde::Deserialize)]
struct World {
    file: String,
}

fn embed_worlds() {
    if std::env::var_os("CARGO_FEATURE_STATIC_MAP").is_none() {
        return;
    }
    let crate_dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let list = Path::new(&crate_dir).join("assets/data/worlds.ron");
    println!("cargo:rerun-if-changed={}", list.display());
    let text = std::fs::read_to_string(&list).unwrap_or_else(|error| panic!("{} is not readable: {error}", list.display()));
    let worlds: Worlds = ron::from_str(&text)
        .unwrap_or_else(|error| panic!("{} does not parse: {error}", list.display()));
    let mut code = String::from("&[\n");
    for world in &worlds.worlds {
        // The embedded copy has the LDtk editor's picture references cleared,
        // as the asset reader clears them from a loose world.
        let source = Path::new(&crate_dir).join("assets/worlds").join(&world.file);
        println!("cargo:rerun-if-changed={}", source.display());
        let text = std::fs::read_to_string(&source).unwrap_or_else(|error| panic!("{} is not readable: {error}", source.display()));
        let embedded = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join(&world.file);
        std::fs::write(&embedded, editor_art_refs::without_editor_art(&text).as_bytes())
            .unwrap_or_else(|error| panic!("{} is not writable: {error}", embedded.display()));
        code.push_str(&format!("    ({:?}, include_str!({:?})),\n", world.file, embedded.display().to_string()));
        // The world's card file (`<world>.scenery.json`), beside the world's
        // real file in the map repository, under its own name.
        let world_path = Path::new(&crate_dir).join("assets/worlds").join(&world.file);
        let name = format!("{}.scenery.json", world.file.strip_suffix(".ldtk").unwrap_or(&world.file));
        if let Some(dir) = std::fs::canonicalize(&world_path).ok().and_then(|real| real.parent().map(Path::to_path_buf)) {
            // A card file that appears later is a change to this list.
            println!("cargo:rerun-if-changed={}", dir.display());
        }
        if let Some(cards) = std::fs::canonicalize(&world_path).ok().map(|real| real.with_file_name(&name)).filter(|path| path.is_file()) {
            println!("cargo:rerun-if-changed={}", cards.display());
            code.push_str(&format!("    ({name:?}, include_str!({:?})),\n", cards.display().to_string()));
        }
    }
    code.push_str("]\n");
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("worlds_embedded.rs");
    std::fs::write(&out, code).unwrap_or_else(|error| panic!("{} is not writable: {error}", out.display()));
}
