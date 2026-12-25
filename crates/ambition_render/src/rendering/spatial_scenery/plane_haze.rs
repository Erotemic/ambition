//! The look of a hazed scenery card in the 2D view: its art times its tint,
//! faded toward the room's atmosphere (`SceneryCardSpec::haze`). A sprite's
//! multiply cannot fade art toward a lighter colour, so a piece of a hazed
//! card is a quad with this material; a piece without haze stays a sprite.

use bevy::camera::primitives::Aabb;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

use super::DrawnPiece;
use crate::rendering::planar_mesh::{install_planar_mesh_2d, PlanarUnitQuad, PreparedPlanarMesh};
use ambition_platformer2d_world::rooms::SceneryCardSpec;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
pub(in crate::rendering) struct PlaneHazeMaterial {
    /// Linear multiply colour; alpha is the card's opacity.
    #[uniform(0)]
    tint: Vec4,
    /// sRGB atmosphere colour and the amount (0 to 1) of it.
    #[uniform(1)]
    haze: Vec4,
    /// The page part of the piece: its corner at uv (0, 0), then at (1, 1).
    #[uniform(2)]
    part: Vec4,
    #[texture(3)]
    #[sampler(4)]
    page: Handle<Image>,
}

impl Material2d for PlaneHazeMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/spatial_scenery/plane_haze.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

impl PlaneHazeMaterial {
    /// The look of `piece`, for a card with haze.
    fn of(card: &SceneryCardSpec, piece: &DrawnPiece) -> Option<Self> {
        if card.haze[3] <= 0.0 {
            return None;
        }
        let page_size = piece.page_size.max(Vec2::ONE);
        let (mut from, mut to) = (piece.texels.min / page_size, piece.texels.max / page_size);
        if piece.flip_x {
            std::mem::swap(&mut from.x, &mut to.x);
        }
        Some(Self {
            tint: super::card_color(card).to_linear().to_vec4(),
            haze: Vec4::from_array(card.haze),
            part: Vec4::new(from.x, from.y, to.x, to.y),
            page: piece.image.clone(),
        })
    }
}

/// What a hazed piece is drawn with.
pub(in crate::rendering) type HazedDraw = PreparedPlanarMesh<PlaneHazeMaterial>;

/// Makes the hazed pieces' draws. A host that draws nothing makes none.
#[derive(SystemParam)]
pub(in crate::rendering) struct PlaneHaze<'w> {
    materials: Option<ResMut<'w, Assets<PlaneHazeMaterial>>>,
    quad: Option<Res<'w, PlanarUnitQuad>>,
}

impl PlaneHaze<'_> {
    /// The look of `piece` when the card has haze and this host can draw it.
    pub(super) fn look(&self, card: &SceneryCardSpec, piece: &DrawnPiece) -> Option<PlaneHazeMaterial> {
        (self.materials.is_some() && self.quad.is_some()).then(|| PlaneHazeMaterial::of(card, piece)).flatten()
    }

    pub(super) fn draw(&mut self, look: PlaneHazeMaterial) -> Option<(HazedDraw, Aabb)> {
        let material = self.materials.as_mut()?.add(look);
        Some(self.quad.as_ref()?.prepare(material))
    }

    /// Show `look` on a piece already drawn.
    pub(super) fn redraw(&mut self, draw: &HazedDraw, look: PlaneHazeMaterial) {
        let Some(materials) = self.materials.as_mut() else { return };
        if materials.get(&draw.material) != Some(&look) {
            let _ = materials.insert(draw.material.id(), look);
        }
    }
}

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_none() {
        return;
    }
    ambition_sprite_fx::install_mesh_fragment_shader(app);
    bevy::asset::embedded_asset!(app, "plane_haze.wgsl");
    app.add_plugins(Material2dPlugin::<PlaneHazeMaterial>::default());
    install_planar_mesh_2d::<PlaneHazeMaterial>(app);
}
