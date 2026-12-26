//! The material of a spatial scenery card: its art times its tint, faded
//! toward the room's atmosphere by its haze (`SceneryCardSpec::haze`), at its
//! opacity. A multiply alone cannot fade art toward a lighter colour.

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
pub(super) struct SceneryCardMaterial {
    /// Linear multiply colour; alpha is the card's opacity.
    #[uniform(0)]
    pub tint: Vec4,
    /// sRGB atmosphere colour and the amount (0 to 1) of it: the fade is a
    /// blend of sRGB values, as the composer's.
    #[uniform(1)]
    pub haze: Vec4,
    #[texture(2)]
    #[sampler(3)]
    pub texture: Handle<Image>,
}

impl Material for SceneryCardMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/card_view/scenery_card.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/card_view/scenery_card.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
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
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The opaque interior of a card (`SceneryCardSpec::core`), drawn in the
/// opaque pass before the cards: its depth hides the parts of deeper cards
/// behind it before they are shaded. It shades as [`SceneryCardMaterial`]
/// and discards any texel that is not opaque, so a stale interior can only
/// hide less, never draw what the card does not.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
pub(super) struct SceneryCoreMaterial {
    #[uniform(0)]
    pub tint: Vec4,
    #[uniform(1)]
    pub haze: Vec4,
    #[texture(2)]
    #[sampler(3)]
    pub texture: Handle<Image>,
}

impl Material for SceneryCoreMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/card_view/scenery_card.wgsl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/card_view/scenery_card.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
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
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("SCENERY_CORE".into());
        }
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(super) fn install(app: &mut App) {
    bevy::asset::embedded_asset!(app, "scenery_card.wgsl");
    app.add_plugins(MaterialPlugin::<SceneryCardMaterial>::default());
    #[cfg(feature = "portal_render")]
    super::portal_windows::clipping::register_material::<SceneryCardMaterial>(app);
    app.init_resource::<SceneryCardMaterials>();
    super::world_mesh::prepare_card_material_after_image::<SceneryCardMaterial>(app);
    app.add_plugins(MaterialPlugin::<SceneryCoreMaterial>::default());
    #[cfg(feature = "portal_render")]
    super::portal_windows::clipping::register_material::<SceneryCoreMaterial>(app);
    super::world_mesh::prepare_card_material_after_image::<SceneryCoreMaterial>(app);
}

/// The materials of the drawn cards, one for each look of a page. A material
/// no card has drawn for a while is dropped, and with it its hold on the page.
#[derive(Resource, Default)]
pub(super) struct SceneryCardMaterials {
    by_look: bevy::platform::collections::HashMap<(AssetId<Image>, [u32; 8]), (Handle<SceneryCardMaterial>, u32)>,
    cores: bevy::platform::collections::HashMap<(AssetId<Image>, [u32; 8]), (Handle<SceneryCoreMaterial>, u32)>,
    frame: u32,
}

fn look_bits(tint: Vec4, haze: Vec4) -> [u32; 8] {
    let mut bits = [0_u32; 8];
    for (slot, value) in bits.iter_mut().zip(tint.to_array().into_iter().chain(haze.to_array())) {
        *slot = value.to_bits();
    }
    bits
}

/// Frames a material is kept after its last use.
const KEEP_FRAMES: u32 = 120;

impl SceneryCardMaterials {
    pub(super) fn get(
        &mut self,
        texture: &Handle<Image>,
        tint: Vec4,
        haze: Vec4,
        materials: &mut Assets<SceneryCardMaterial>,
    ) -> Handle<SceneryCardMaterial> {
        let bits = look_bits(tint, haze);
        let frame = self.frame;
        let entry = self.by_look.entry((texture.id(), bits)).or_insert_with(|| {
            (materials.add(SceneryCardMaterial { tint, haze, texture: texture.clone() }), frame)
        });
        entry.1 = frame;
        entry.0.clone()
    }

    /// The material of a card's opaque interior in the look `tint`, `haze`.
    pub(super) fn core(
        &mut self,
        texture: &Handle<Image>,
        tint: Vec4,
        haze: Vec4,
        materials: &mut Assets<SceneryCoreMaterial>,
    ) -> Handle<SceneryCoreMaterial> {
        let frame = self.frame;
        let entry = self.cores.entry((texture.id(), look_bits(tint, haze))).or_insert_with(|| {
            (materials.add(SceneryCoreMaterial { tint, haze, texture: texture.clone() }), frame)
        });
        entry.1 = frame;
        entry.0.clone()
    }

    /// Start a frame, and drop the materials no card has drawn lately.
    pub(super) fn next_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        let frame = self.frame;
        self.by_look.retain(|_, (_, used)| frame.wrapping_sub(*used) <= KEEP_FRAMES);
        self.cores.retain(|_, (_, used)| frame.wrapping_sub(*used) <= KEEP_FRAMES);
    }
}
