//! What a card shows: a material that the cards of one picture share, and the
//! colour of this card in its [`MeshTag`].
//!
//! A change of a material builds its buffer and its bind group again. A fade
//! or a flash changes the colour of a card each frame, so the colour is not in
//! the material.

use bevy::asset::{Assets, Handle};
use bevy::ecs::query::QueryData;
use bevy::image::Image;
use bevy::mesh::MeshTag;
use bevy::prelude::{
    AlphaMode, Bundle, Color, ColorToComponents, ColorToPacked, DetectChangesMut, LinearRgba, MeshMaterial3d, Srgba,
};

use super::super::actors::rigged::painted::{PartColours, PartPaintUniform};
use super::{sprite_material, CardMeshes, FlatCardMaterial, RecentAsset};

/// The mode of a solid part of a backdrop. The pass of the masks comes after
/// the opaque one, whose draws have no order of depth: so the ground and the
/// solid scenery hide the backdrop before the GPU shades it.
const SOLID_BACKDROP: AlphaMode = AlphaMode::Mask(0.0);

/// The skin of one card. It is a bundle, and [`CardSkinMut::show`] changes it.
#[derive(Bundle, Clone, Debug, PartialEq)]
pub(in crate::rendering) struct CardSkin {
    material: MeshMaterial3d<FlatCardMaterial>,
    tint: MeshTag,
}

/// The skin of a card that exists.
#[derive(QueryData)]
#[query_data(mutable)]
pub(in crate::rendering) struct CardSkinMut {
    material: &'static mut MeshMaterial3d<FlatCardMaterial>,
    tint: &'static mut MeshTag,
}

impl CardSkinMutItem<'_, '_> {
    pub(super) fn show(&mut self, skin: CardSkin) {
        self.material.set_if_neq(skin.material);
        self.tint.set_if_neq(skin.tint);
    }

    /// Hold no material, so an unused one can go.
    pub(super) fn clear(&mut self) {
        self.material.set_if_neq(MeshMaterial3d(Handle::default()));
    }
}

/// A colour as a tag, and the exposure of the material that goes with it: the
/// material is brighter by two to that power. It is 0 for each colour that is
/// not brighter than white.
///
/// The tag is the complement of the sRGB bytes, the red byte lowest, so a mesh
/// with no tag is white. `flat_material.wgsl` reads it.
fn tint_of(color: Color) -> (MeshTag, u8) {
    let linear = color.to_linear();
    let brightest = linear.red.max(linear.green).max(linear.blue);
    let exposure = if brightest > 1.0 { brightest.log2().ceil().min(16.0) as u8 } else { 0 };
    let scale = f32::from(exposure).exp2().recip();
    let bytes = Srgba::from(LinearRgba {
        red: linear.red * scale,
        green: linear.green * scale,
        blue: linear.blue * scale,
        alpha: linear.alpha,
    })
    .to_u8_array();
    (MeshTag(!u32::from_le_bytes(bytes)), exposure)
}

/// The colour that a skin's material and tag make together.
pub fn card_color(material: &FlatCardMaterial, tag: &MeshTag) -> Color {
    let [red, green, blue, alpha] = (!tag.0).to_le_bytes();
    let tint = Color::srgba_u8(red, green, blue, alpha).to_linear().to_vec4();
    LinearRgba::from_vec4(tint * material.base_color.to_linear().to_vec4()).into()
}

fn exposed_white(exposure: u8) -> Color {
    let light = f32::from(exposure).exp2();
    LinearRgba::rgb(light, light, light).into()
}

impl CardMeshes {
    /// The skin of the solid part of a backdrop.
    pub(super) fn solid_skin(
        &mut self,
        texture: &Handle<Image>,
        color: Color,
        materials: &mut Assets<FlatCardMaterial>,
    ) -> CardSkin {
        let (tint, exposure) = tint_of(color);
        let material = self.solid_materials.entry((texture.id(), exposure)).or_insert_with(|| {
            RecentAsset::new(FlatCardMaterial {
                alpha_mode: SOLID_BACKDROP,
                ..sprite_material(Some(texture.clone()), exposed_white(exposure))
            }, materials)
        }).get();
        CardSkin { material: MeshMaterial3d(material), tint }
    }

    /// The skin of a card that shows `texture` in `color`.
    pub(super) fn skin(
        &mut self,
        texture: &Handle<Image>,
        color: Color,
        materials: &mut Assets<FlatCardMaterial>,
    ) -> CardSkin {
        let (tint, exposure) = tint_of(color);
        let material = self.materials.entry((texture.id(), exposure)).or_insert_with(|| {
            let texture = (*texture != Handle::default()).then(|| texture.clone());
            RecentAsset::new(sprite_material(texture, exposed_white(exposure)), materials)
        }).get();
        CardSkin { material: MeshMaterial3d(material), tint }
    }

    /// The skin of a card that shows `art` in the paint of its character.
    pub(super) fn painted_skin(
        &mut self,
        art: &Handle<Image>,
        colours: &PartColours,
        color: Color,
        paint: PartPaintUniform,
        materials: &mut Assets<FlatCardMaterial>,
    ) -> CardSkin {
        let (tint, exposure) = tint_of(color);
        let (mask, more_mask) = (&colours.mask.0, colours.more_page());
        let key = ([art.id(), mask.id(), more_mask.id()], exposure, paint.key());
        let material = self.painted_materials.entry(key).or_insert_with(|| {
            RecentAsset::new(FlatCardMaterial {
                mask: Some(mask.clone()),
                more_mask: Some(more_mask.clone()),
                paint,
                ..sprite_material(Some(art.clone()), exposed_white(exposure))
            }, materials)
        }).get();
        CardSkin { material: MeshMaterial3d(material), tint }
    }

    /// The skin of a backdrop panel, or of its `solid` part. A panel with a texel region moves its
    /// sample on one quad as the view moves, so it has a material of its own.
    pub(super) fn parallax_skin(
        &mut self,
        source: bevy::prelude::Entity,
        panel: &crate::rendering::parallax::ParallaxPanel,
        image_size: bevy::math::Vec2,
        radius: f32,
        solid: bool,
        materials: &mut Assets<FlatCardMaterial>,
    ) -> CardSkin {
        if panel.rect.is_none() && radius == 0.0 {
            return if solid {
                self.solid_skin(&panel.image, panel.color, materials)
            } else {
                self.skin(&panel.image, panel.color, materials)
            };
        };
        let rect = panel.rect.unwrap_or_else(|| bevy::math::Rect::from_corners(bevy::math::Vec2::ZERO, image_size));
        let uv = bevy::math::Affine2::from_scale_angle_translation(
            rect.size() / image_size, 0.0, rect.min / image_size,
        );
        let (tint, exposure) = tint_of(panel.color);
        let texture = (panel.image != Handle::default()).then_some(&panel.image);
        let color = exposed_white(exposure);
        let alpha_mode = if solid { SOLID_BACKDROP } else { AlphaMode::Blend };
        let handle = self.tiled_materials.entry(source).or_insert_with(|| {
            let mut material = sprite_material(texture.cloned(), color);
            material.blur_radius = radius;
            material.uv_transform = uv;
            material.alpha_mode = alpha_mode;
            RecentAsset::new(material, materials)
        }).get();
        if materials.get(&handle).is_some_and(|material| {
            material.base_color != color || material.base_color_texture.as_ref() != texture
                || material.blur_radius != radius || material.uv_transform != uv || material.alpha_mode != alpha_mode
        }) {
            let mut material = materials.get_mut(&handle).unwrap();
            material.base_color = color;
            material.base_color_texture = texture.cloned();
            material.blur_radius = radius;
            material.uv_transform = uv;
            material.alpha_mode = alpha_mode;
        }
        CardSkin { material: MeshMaterial3d(handle), tint }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_goes_through_the_tag() {
        for color in [
            Color::WHITE,
            Color::BLACK,
            Color::NONE,
            Color::srgba_u8(12, 200, 77, 5),
            LinearRgba::new(3.0, 1.0, 0.25, 0.5).into(),
        ] {
            let (tag, exposure) = tint_of(color);
            let shown = card_color(&sprite_material(None, exposed_white(exposure)), &tag).to_linear().to_f32_array();
            let wanted = color.to_linear().to_f32_array();
            for (shown, wanted) in shown.into_iter().zip(wanted) {
                assert!((shown - wanted).abs() <= 0.006 * f32::from(exposure).exp2(), "{color:?}: {shown} is not {wanted}");
            }
        }
        assert_eq!(tint_of(Color::WHITE), (MeshTag::default(), 0), "a mesh with no tag is white");
    }

    #[test]
    fn cards_of_one_picture_share_a_material() {
        let mut materials = Assets::<FlatCardMaterial>::default();
        let mut cache = CardMeshes::default();
        let picture = Handle::default();
        let mut show = |color| cache.skin(&picture, color, &mut materials);
        let (first, faded) = (show(Color::WHITE), show(Color::srgba(1.0, 0.5, 0.2, 0.3)));
        assert_eq!(first.material, faded.material);
        assert_ne!(first.tint, faded.tint);
    }
}
