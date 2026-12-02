//! Embed the pack in a build that has no source tree: the list is
//! `assets/pack.ron` itself (`ambition_content_pack::embed`).

#[path = "../ambition_content_library/embed_pack.rs"]
mod shared_library;

fn main() {
    shared_library::embed_pack("assets");
}
