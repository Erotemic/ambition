//! Embed Ambition's pack in a build that has no source tree: the list is
//! `assets/pack.ron` itself (`ambition_content_pack::embed`). Under
//! `static_map`, embed each world file the pack's `data/worlds.ron` lists:
//! that file is the one list of the worlds.

use std::path::Path;

#[path = "../ambition_content_library/embed_pack.rs"]
mod shared_library;

#[path = "../ambition_content_schemas/src/slice.rs"]
mod slice;
#[path = "../ambition_content_schemas/src/slice_worlds.rs"]
mod slice_worlds;

fn main() {
    shared_library::embed_pack("assets");
    println!("cargo:rerun-if-env-changed=AMBITION_SLICE");
    println!("cargo:rerun-if-env-changed=AMBITION_SLICE_INPUTS");
    println!("cargo:rustc-check-cfg=cfg(ambition_slice)");
    let selected = std::env::var("AMBITION_SLICE").ok().or_else(|| {
        (std::env::var("PROFILE").as_deref() == Ok("release")).then(|| "story".to_owned())
    });
    if let Some(name) = selected.filter(|name| name != "development") {
        let path = slice::named(Path::new("slices"), &name).unwrap();
        let watch = |p: &Path| println!("cargo:rerun-if-changed={}", p.display());
        let spec = slice::Slice::read(&path, watch).unwrap();
        let selected = slice_worlds::select(Path::new("assets"), &spec, watch).unwrap();
        let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("slice");
        std::fs::create_dir_all(&out).unwrap();
        let mut code = String::from("&[\n");
        let entry_track = selected.files.values()
            .flat_map(|doc| doc["levels"].as_array().into_iter().flatten())
            .find(|level| slice_worlds::room(level) == spec.entry_room)
            .and_then(|level| slice_worlds::field(level, "music_track"))
            .map(str::to_owned);
        for (file, doc) in selected.files {
            let path = out.join(&file);
            std::fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
            code.push_str(&format!("    ({file:?}, include_str!({path:?})),\n"));
        }
        code.push_str("]\n");
        std::fs::write(out.join("../worlds_embedded.rs"), code).unwrap();
        let items = std::env::var_os("AMBITION_SLICE_INPUTS").map(|inputs| {
            println!("cargo:rerun-if-changed={}", Path::new(&inputs).display());
            let report: serde_json::Value = serde_json::from_slice(&std::fs::read(inputs).unwrap()).unwrap();
            assert_eq!(report["entry_room"], spec.entry_room);
            report["items"].as_object().expect("slice items").keys().cloned().collect()
        });
        let distribution = slice::Distribution {
            items, spec, entry_track, primary: selected.primary, rooms: selected.rooms,
            zones: selected.zones, closed: selected.closed,
        };
        std::fs::write(out.join("selection.ron"), ron::to_string(&distribution).unwrap()).unwrap();
        println!("cargo:rustc-cfg=ambition_slice");
    } else {
        embed_worlds();
    }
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
        let source = Path::new(&crate_dir).join("assets/worlds").join(&world.file);
        println!("cargo:rerun-if-changed={}", source.display());
        assert!(source.is_file(), "{} is not readable", source.display());
        code.push_str(&format!("    ({:?}, include_str!({:?})),\n", world.file, source.display().to_string()));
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
