//! Prepare room assets and covers for visible platformer hosts.

mod first_room_art;
mod first_room_cover;
pub use first_room_cover::OpeningResume;
mod parallax_residency;
#[cfg(feature = "audio")]
mod music_preparation;
#[cfg(feature = "audio")]
pub use music_preparation::TitleRoomMusic;
#[cfg(feature = "audio")]
mod room_alert;
mod room_transition_assets;
mod room_transition_presentation;
mod transition_surfaces;

pub use room_transition_assets::{
    build_loaded_room_asset_manifest, demand_room_character_sheets, inspect_demanded_characters,
    inspect_room_asset_manifest, room_character_tokens, first_room_staged_names,
    room_encounter_characters, release_prefetched_art, RoomAssetManifest,
    RoomAssetReadiness, RoomResidencyOwners,
};
pub use room_transition_presentation::{RoomArtReadinessSet, RoomTransitionCoverSet};

/// Install the asset barrier and cover for each visible session.
pub struct RoomLoadingPresentationPlugin;

impl bevy::prelude::Plugin for RoomLoadingPresentationPlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        app.add_plugins(crate::load::AmbitionLoadPlugin);
        app.add_plugins(crate::render::rendering::room_transition_cover::RoomTransitionCoverPlugin);
        if !app.is_plugin_added::<crate::load_presentation::AmbitionLoadPresentationPlugin>() {
            app.add_plugins(crate::load_presentation::MinimalLoadPresentationPlugins);
        }
        room_transition_presentation::install_room_transition_presentation(app);
        #[cfg(feature = "audio")]
        app.add_systems(bevy::prelude::PostStartup, music_preparation::prepare_title_music);
    }
}

/// Count the room preparations made by the neighbor cache.
pub fn prefetch_preparations(world: &bevy::prelude::World) -> u64 {
    world.get_resource::<room_transition_assets::RoomPreparationPrefetchState>()
        .map_or(0, |cache| cache.preparations)
}
