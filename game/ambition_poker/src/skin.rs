//! The saloon skin: the table's look in Ambition.
//!
//! The art is drawn by `art/make_saloon_art.py` into `assets/saloon/` and
//! compiled into the crate, so the table needs no asset files at run time.
//! Names and numbers use Rye, a Western display face (OFL, in
//! `assets/fonts/`); the rest uses Ambition's product font.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy_poker::skin::{placeholder_skin, CardFaces, ChipArt, Palette};

use ambition_platformer2d::render::ui_fonts::PRODUCT_FAMILY;

macro_rules! saloon_png {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/saloon/", $name))
    };
}

fn png(images: &mut Assets<Image>, bytes: &[u8]) -> Handle<Image> {
    let image = Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the saloon art is PNG");
    images.add(image)
}

pub(crate) fn install_skin(mut commands: Commands, images: Option<ResMut<Assets<Image>>>, fonts: Option<ResMut<Assets<Font>>>) {
    // A headless app draws nothing, and needs no skin.
    let (Some(mut images), Some(mut fonts)) = (images, fonts) else { return };
    // The plain skin supplies the glow and the panel, which are shapes.
    let mut skin = placeholder_skin(&mut images);
    let rye = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/Rye-Regular.ttf").to_vec()));
    skin.font = FontSource::Family(PRODUCT_FAMILY.into());
    skin.display_font = FontSource::Handle(rye);

    skin.faces = CardFaces::Atlas { image: png(&mut images, saloon_png!("cards.png")), cell: UVec2::new(250, 350), gap: UVec2::splat(4) };
    skin.back = png(&mut images, saloon_png!("card_back.png"));
    let chips: [(u32, &[u8]); 6] = [
        (1000, saloon_png!("chip_1000.png")),
        (500, saloon_png!("chip_500.png")),
        (100, saloon_png!("chip_100.png")),
        (25, saloon_png!("chip_25.png")),
        (5, saloon_png!("chip_5.png")),
        (1, saloon_png!("chip_1.png")),
    ];
    skin.chips = ChipArt {
        image: skin.chips.image.clone(),
        coloured: chips.iter().map(|(_, bytes)| png(&mut images, bytes)).collect(),
        denominations: chips.iter().map(|(value, _)| (*value, Color::WHITE)).collect(),
        size: Vec2::new(48.0, 38.0),
        rise: 5.0,
    };
    skin.table = png(&mut images, saloon_png!("table.png"));
    skin.table_size = Vec2::new(2000.0, 760.0);
    skin.rail_front = Some(png(&mut images, saloon_png!("rail_front.png")));
    skin.backdrop = Some(png(&mut images, saloon_png!("room.png")));
    skin.backdrop_size = Vec2::new(2400.0, 1400.0);
    skin.backdrop_color = Color::srgb(0.1, 0.05, 0.03);
    skin.dealer_button = png(&mut images, saloon_png!("dealer_button.png"));
    skin.dealer_button_size = Vec2::new(70.0, 55.0);
    skin.dealer_button_label = None;
    skin.palette = Palette { felt_text: Color::srgba(0.97, 0.93, 0.8, 0.95), ..Palette::default() };
    commands.insert_resource(skin);
}
