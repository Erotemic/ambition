//! The material of a flat card: its art times its colour, with no light.
//!
//! Cards cover the screen several times over, so the cost of a frame on a
//! small GPU is the cost of this fragment shader. `StandardMaterial` prepares
//! its whole lighting input for each fragment, also when it is unlit. Use it
//! for solid meshes, and this material for cards.

use bevy::math::Affine2;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    AsBindGroup, AsBindGroupShaderType, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError,
};
use bevy::render::texture::GpuImage;
use bevy::shader::ShaderRef;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
#[uniform(0, FlatCardUniform)]
#[bind_group_data(FlatCardKey)]
pub struct FlatCardMaterial {
    pub base_color: Color,
    #[texture(1)]
    #[sampler(2)]
    pub base_color_texture: Option<Handle<Image>>,
    pub uv_transform: Affine2,
    /// `Opaque`, `Mask` or `Blend`. A card has no other blend.
    pub alpha_mode: AlphaMode,
    /// The mask of the paint slots, for a card of one part of a body in the
    /// paint of its character (`actors/rigged/painted.rs`).
    #[texture(3)]
    pub mask: Option<Handle<Image>>,
    pub paint: Option<CardPaint>,
}

/// The colours of a painted card, and where its mask is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardPaint {
    pub colours: ambition_sprite_sheet::character::rigged::PartPaint,
    /// From the UV of the art to the UV of the mask: scale (xy), offset (zw).
    pub mask_uv: Vec4,
}

#[derive(Clone, ShaderType)]
struct FlatCardUniform {
    color: Vec4,
    uv_axes: Vec4,
    uv_origin: Vec2,
    cutoff: f32,
    paint: [Vec4; 3],
    mask_uv: Vec4,
}

impl AsBindGroupShaderType<FlatCardUniform> for FlatCardMaterial {
    fn as_bind_group_shader_type(&self, _images: &RenderAssets<GpuImage>) -> FlatCardUniform {
        let axes = self.uv_transform.matrix2;
        FlatCardUniform {
            color: self.base_color.to_linear().to_vec4(),
            uv_axes: axes.x_axis.extend(axes.y_axis.x).extend(axes.y_axis.y),
            uv_origin: self.uv_transform.translation,
            cutoff: if let AlphaMode::Mask(cutoff) = self.alpha_mode { cutoff } else { 0.0 },
            paint: self.paint.map_or([Vec4::ZERO; 3], |paint| paint.colours.map(|colour| colour.extend(1.0))),
            mask_uv: self.paint.map_or(Vec4::ZERO, |paint| paint.mask_uv),
        }
    }
}

/// How the fragment shader treats the alpha of a card.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlatCardKey {
    Opaque,
    Mask,
    Blend,
    /// `Blend`, in the paint of a character.
    Painted,
}

impl From<&FlatCardMaterial> for FlatCardKey {
    fn from(material: &FlatCardMaterial) -> Self {
        match material.alpha_mode {
            AlphaMode::Opaque => Self::Opaque,
            AlphaMode::Mask(_) => Self::Mask,
            _ if material.mask.is_some() => Self::Painted,
            _ => Self::Blend,
        }
    }
}

impl Material for FlatCardMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/card_view/flat_material.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/card_view/flat_material.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            match key.bind_group_data {
                FlatCardKey::Opaque => fragment.shader_defs.push("CARD_OPAQUE".into()),
                FlatCardKey::Mask => fragment.shader_defs.push("CARD_MASK".into()),
                FlatCardKey::Blend => {}
                FlatCardKey::Painted => fragment.shader_defs.push("CARD_PAINTED".into()),
            }
        }
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(super) fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "flat_material.wgsl");
    app.add_plugins(MaterialPlugin::<FlatCardMaterial>::default());
    #[cfg(feature = "portal_render")]
    super::portal_windows::clipping::register_material::<FlatCardMaterial>(app);
    super::world_mesh::prepare_card_material_after_image::<FlatCardMaterial>(app);
}
