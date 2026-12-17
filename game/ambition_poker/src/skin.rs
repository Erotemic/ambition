//! The saloon skin: the table's look in Ambition.
//!
//! Until the saloon art is published this is the plugin's plain skin with
//! Ambition's fonts and a warm room colour.

use bevy::prelude::*;
use bevy::text::FontSource;
use bevy_poker::skin::placeholder_skin;

use ambition_platformer2d::render::ui_fonts::PRODUCT_FAMILY;

pub(crate) fn install_skin(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut skin = placeholder_skin(&mut images);
    skin.font = FontSource::Family(PRODUCT_FAMILY.into());
    skin.display_font = FontSource::Family(PRODUCT_FAMILY.into());
    skin.backdrop_color = Color::srgb(0.17, 0.09, 0.05);
    commands.insert_resource(skin);
}
