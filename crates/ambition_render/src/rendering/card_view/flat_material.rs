//! The material of a flat card: its art times its colour, with no light.
//!
//! Cards cover the screen several times over, so the cost of a frame on a
//! small GPU is the cost of this fragment shader. `StandardMaterial` prepares
//! its whole lighting input for each fragment, also when it is unlit. Use it
//! for solid meshes, and this material for cards.

use bevy::math::Affine2;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    AsBindGroup, AsBindGroupShaderType, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError,
};
use bevy::render::texture::GpuImage;
use bevy::shader::ShaderRef;

use super::super::actors::rigged::painted::PartPaintUniform;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
#[uniform(0, FlatCardUniform)]
#[bind_group_data(FlatCardKey)]
pub struct FlatCardMaterial {
    pub base_color: Color,
    pub blur_radius: f32,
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
    #[texture(4)]
    pub more_mask: Option<Handle<Image>>,
    pub paint: PartPaintUniform,
}

#[derive(Clone, ShaderType)]
struct FlatCardUniform {
    color: Vec4,
    uv_axes: Vec4,
    uv_origin: Vec2,
    cutoff: f32,
    blur_radius: f32,
    paint: PartPaintUniform,
}

impl AsBindGroupShaderType<FlatCardUniform> for FlatCardMaterial {
    fn as_bind_group_shader_type(&self, _images: &RenderAssets<GpuImage>) -> FlatCardUniform {
        let axes = self.uv_transform.matrix2;
        FlatCardUniform {
            color: self.base_color.to_linear().to_vec4(),
            uv_axes: axes.x_axis.extend(axes.y_axis.x).extend(axes.y_axis.y),
            uv_origin: self.uv_transform.translation,
            blur_radius: self.blur_radius,
            cutoff: if let AlphaMode::Mask(cutoff) = self.alpha_mode { cutoff } else { 0.0 },
            paint: self.paint,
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
    Soft,
    /// `Blend`, in the paint of a character.
    Painted,
}

impl From<&FlatCardMaterial> for FlatCardKey {
    fn from(material: &FlatCardMaterial) -> Self {
        match material.alpha_mode {
            AlphaMode::Opaque => Self::Opaque,
            // It cuts nothing.
            AlphaMode::Mask(cutoff) if cutoff <= 0.0 => Self::Opaque,
            AlphaMode::Mask(_) => Self::Mask,
            _ if material.blur_radius > 0.0 => Self::Soft,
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
        descriptor.label = Some(std::any::type_name::<Self>().into());
        if let Some(fragment) = &mut descriptor.fragment {
            match key.bind_group_data {
                FlatCardKey::Opaque => fragment.shader_defs.push("CARD_OPAQUE".into()),
                FlatCardKey::Mask => fragment.shader_defs.push("CARD_MASK".into()),
                FlatCardKey::Blend => {}
                FlatCardKey::Soft => fragment.shader_defs.push("CARD_SOFT".into()),
                FlatCardKey::Painted => fragment.shader_defs.push("CARD_PAINTED".into()),
            }
        }
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(super) fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "flat_material.wgsl");
    super::world_mesh::install_card_material::<FlatCardMaterial>(app);
}
