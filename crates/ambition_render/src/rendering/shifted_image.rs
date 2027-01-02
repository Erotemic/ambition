//! A UI image in other colours: a portrait of a recoloured look.
//!
//! An `ImageNode` with a [`CharacterColorShift`] is drawn by a shader that turns
//! its colours as the body's shader does. The node keeps its picture and its
//! layout: take the shift off and it draws as before. So one picture serves
//! each look, and a look's catalog row (`color_shift`) is all that it needs.

use ambition_sprite_sheet::character::{color_shift::ColorSwapRows, CharacterColorShift};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
pub struct ShiftedImage {
    #[uniform(0)]
    shift: Vec4,
    /// Texels; all zero is the whole picture.
    #[uniform(1)]
    rect: Vec4,
    #[texture(2)]
    #[sampler(3)]
    picture: Handle<Image>,
    #[uniform(4)]
    swaps: ColorSwapRows,
}

impl UiMaterial for ShiftedImage {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/shifted_image.wgsl".into()
    }
}

pub struct ShiftedImagePlugin;

impl Plugin for ShiftedImagePlugin {
    fn build(&self, app: &mut App) {
        if app.get_sub_app(bevy::render::RenderApp).is_none() {
            return;
        }
        super::character_color_shift::install_shader(app);
        bevy::asset::embedded_asset!(app, "shifted_image.wgsl");
        app.add_plugins(UiMaterialPlugin::<ShiftedImage>::default());
        let shifted = bevy_system_sleep::any::<(With<CharacterColorShift>, With<ImageNode>)>();
        bevy_system_sleep::sleep_until(app, &[], shifted, |app| {
            app.add_systems(PostUpdate, shift_ui_images.before(bevy::ui::UiSystems::Layout));
        });
    }
}

/// Draw each shifted node through the shader, and hide its plain picture.
fn shift_ui_images(
    mut commands: Commands,
    mut materials: ResMut<Assets<ShiftedImage>>,
    mut nodes: Query<
        (Entity, &mut ImageNode, &CharacterColorShift, Option<&MaterialNode<ShiftedImage>>),
        Or<(Changed<ImageNode>, Changed<CharacterColorShift>)>,
    >,
    mut plain: Query<&mut ImageNode, Without<CharacterColorShift>>,
    mut taken_off: RemovedComponents<CharacterColorShift>,
) {
    for node in taken_off.read() {
        if let Ok(mut image) = plain.get_mut(node) {
            image.color = Color::WHITE;
            commands.entity(node).try_remove::<MaterialNode<ShiftedImage>>();
        }
    }
    for (node, mut image, shift, drawn) in &mut nodes {
        let rect = image.rect.unwrap_or_default();
        let wanted = ShiftedImage {
            shift: shift.as_uniform(),
            swaps: shift.swap_rows(),
            rect: Vec4::new(rect.min.x, rect.min.y, rect.max.x, rect.max.y),
            picture: image.image.clone(),
        };
        if image.color != Color::NONE {
            image.color = Color::NONE;
        }
        if drawn.and_then(|drawn| materials.get(&drawn.0)) != Some(&wanted) {
            commands.entity(node).try_insert(MaterialNode(materials.add(wanted)));
        }
    }
}
