//! The seated characters: their sheets, drawn by `art/render_seated.py`
//! from each character's own rig.
//!
//! A sheet is cut to what shows above the table. The scale here makes the
//! characters agree in size with each other at the table: Scout stays small
//! (it is a small robot), the card shark stays big.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy_poker::{PuppetLibrary, PuppetSheet};

macro_rules! seated {
    ($id:literal) => {
        (
            $id,
            include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/seated/", $id, ".png")).as_slice(),
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/seated/", $id, ".ron")),
        )
    };
}

/// Each character's sheet and its scale (canvas units per sheet pixel).
const SHEETS: [(&str, &[u8], &str, f32); 4] = {
    let galwah = seated!("npc_galwah");
    let fia = seated!("npc_fia");
    let scout = seated!("player_robot_v3");
    let shark = seated!("card_shark");
    [
        (galwah.0, galwah.1, galwah.2, 0.99),
        (fia.0, fia.1, fia.2, 0.97),
        (scout.0, scout.1, scout.2, 1.12),
        (shark.0, shark.1, shark.2, 1.0),
    ]
};

pub(crate) fn install_puppets(mut commands: Commands, images: Option<ResMut<Assets<Image>>>) {
    // A headless app draws nothing, and needs no sheets.
    let Some(mut images) = images else { return };
    let mut library = PuppetLibrary::default();
    for (id, png, ron, scale) in SHEETS {
        let image = Image::from_buffer(
            png,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::linear(),
            RenderAssetUsages::RENDER_WORLD,
        )
        .expect("a seated sheet is PNG");
        let sheet = PuppetSheet::from_ron(images.add(image), ron, scale).expect("a seated sheet's RON parses");
        library.0.insert(id.to_owned(), sheet);
    }
    commands.insert_resource(library);
}
