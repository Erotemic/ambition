//! The void as a place: a hole in the world, made of the quads of Fia's aura.
//!
//! A room places it as a `Prop` with one of two kinds, and the shader
//! (`shaders/void_tear.wgsl`) fills the box of the prop:
//!
//! - `void.tear`: a tear from the middle of the box's foot to its top, with
//!   quads that come off it and quads that go to it. The picture near it
//!   loses a little of its colour ([`VoidAura`]).
//! - `void.motes`: a few loose quads, for the way to such a place.
//!
//! `present_when` works as on any prop: the hidden visual hides its tear.
//! Presentation only, and polish: with shaders off, the room's art stands
//! without it.

use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, SessionScopedEntity, SpawnSessionScopedExt};
use ambition_render::quality::ResolvedVisualQuality;
use ambition_render::rendering::planar_mesh::{install_planar_material, PlanarUnitQuad};
use ambition_render::rendering::{PropVisual, RoomVisual};
use ambition_render::void_field::VoidAura;
use ambition_sprite_sheet::prop_sheets::PropSheets;
use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d},
};

const KIND_PREFIX: &str = "void.";
const TEAR: &str = "void.tear";
const MOTES: &str = "void.motes";
/// How far the tear takes the colour, by the height of its box, and how much.
const DRAIN_REACH: f32 = 0.42;
const DRAIN: f32 = 0.35;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub(super) struct VoidTearMaterial {
    /// x, y = the box in world units; z = 1 for a tear, 0 for loose quads;
    /// w = a seed.
    #[uniform(0)]
    place: Vec4,
}

impl Material2d for VoidTearMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/void_tear.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for VoidTearMaterial {}

/// On a prop of this module: its quads are on it.
#[derive(Component)]
struct ShowsTheVoid;

pub(super) fn install(app: &mut App) {
    app.world_mut().get_resource_or_init::<PropSheets>().present_elsewhere(KIND_PREFIX);
    if !app.world().contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>() {
        return;
    }
    super::void_quads::install_library(app);
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/void_tear.wgsl");
    if app.get_sub_app(bevy::render::RenderApp).is_none() || !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    install_planar_material::<VoidTearMaterial>(app);
    #[cfg(feature = "card_view")]
    ambition_render::rendering::card_view::install_card_mesh_material::<VoidTearMaterial>(app);
    app.add_systems(Update, open_the_tears.run_if(any_with_component::<PropVisual>));
}

fn place_of(prop: &PropVisual) -> Option<Vec4> {
    let tear = match prop.kind.as_str() {
        TEAR => 1.0,
        MOTES => 0.0,
        _ => return None,
    };
    let seed = prop.name.bytes().fold(0u32, |seed, byte| (seed * 31 + u32::from(byte)) % 97);
    Some(prop.size.extend(tear).extend(seed as f32 * 0.1))
}

/// Put the quads on each prop that has none yet.
fn open_the_tears(
    mut commands: Commands,
    quality: Option<Res<ResolvedVisualQuality>>,
    quad: Option<Res<PlanarUnitQuad>>,
    mut materials: ResMut<Assets<VoidTearMaterial>>,
    props: Query<(Entity, &PropVisual, Option<&SessionScopedEntity>, Option<&InRoomInstance>), Without<ShowsTheVoid>>,
) {
    let Some(quad) = quad.filter(|_| quality.is_none_or(|quality| quality.budget.shaders.draws_screen_shaders())) else {
        return;
    };
    for (entity, prop, owner, room) in &props {
        let Some(place) = place_of(prop) else { continue };
        let (mesh, bounds) = quad.prepare(materials.add(VoidTearMaterial { place }));
        // A child, so it is where the prop is and is hidden when the prop is.
        commands.spawn_session_scoped(
            super::overlay_scope_of(owner, room),
            (
                Name::new("The void's quads"),
                mesh,
                bounds,
                Transform::from_scale(prop.size.extend(1.0)),
                Visibility::Inherited,
                RoomVisual,
                ChildOf(entity),
            ),
        );
        let mut shown = commands.entity(entity);
        shown.try_insert(ShowsTheVoid);
        if prop.kind == TEAR {
            shown.try_insert(VoidAura { radius: prop.size.y * DRAIN_REACH, strength: DRAIN });
        }
    }
}
