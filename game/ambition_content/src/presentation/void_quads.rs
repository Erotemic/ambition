//! The void's quad, a WGSL library (`ambition_content::void_quads`) that
//! Fia's aura and the void look of a body's trail import: a black quad with
//! a glowing white edge that loses rank and is gone. See
//! `shaders/void_quads.wgsl`.

use bevy::prelude::*;

const LIBRARY: &str = "embedded://ambition_content/presentation/shaders/void_quads.wgsl";

#[derive(Resource)]
struct VoidQuadsLibrary;

/// Serve the library and keep it loaded. A library is imported, never named
/// by a material, so a held handle keeps it (as `load_shader_library!`
/// does). Idempotent.
pub(super) fn install_library(app: &mut App) {
    if app.world().contains_resource::<VoidQuadsLibrary>() {
        return;
    }
    app.insert_resource(VoidQuadsLibrary);
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/void_quads.wgsl");
    if app.world().contains_resource::<AssetServer>() {
        let library: Handle<bevy::shader::Shader> =
            app.world().resource::<AssetServer>().load(LIBRARY);
        core::mem::forget(library);
    }
}
