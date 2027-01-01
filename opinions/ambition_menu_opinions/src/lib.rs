//! Optional pages for the basic pause menu.

#[cfg(feature = "rebind")]
mod rebind;
#[cfg(feature = "rebind")]
pub use rebind::RebindPausePage;

#[cfg(feature = "video")]
mod video;
#[cfg(feature = "video")]
pub use video::{VideoMenuOption, VideoPausePage};

#[cfg(all(test, any(feature = "video", feature = "rebind")))]
mod tests;

/// Install the common pause pages. Only a windowed game saves settings.
#[cfg(all(feature = "video", feature = "rebind"))]
pub fn install_standalone(
    app: &mut bevy::prelude::App,
    settings_dir: Option<&str>,
    frame_pacing: bool,
) {
    use ambition_persistence::{
        settings::platform_paths::data_dir_root, PersistenceRoot, UserSettingsPersistencePlugin,
    };
    if let Some(dir) = settings_dir {
        app.insert_resource(PersistenceRoot::at(data_dir_root().join(dir)))
            .add_plugins(UserSettingsPersistencePlugin);
    }
    install_pages(app, frame_pacing);
}

/// Offer only the video controls that the host can apply.
#[cfg(all(feature = "video", feature = "rebind"))]
pub fn install_pages(app: &mut bevy::prelude::App, frame_pacing: bool) {
    let mut options = vec![VideoMenuOption::ViewShape];
    if !cfg!(target_arch = "wasm32") {
        options.push(VideoMenuOption::Vsync);
        if frame_pacing {
            options.push(VideoMenuOption::FramePacing);
        }
    }
    app.add_plugins((VideoPausePage(options), RebindPausePage));
}
