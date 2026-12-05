//! The Flying Spaghetti Monster wears its wounds as sauce.
//!
//! Its sheet ships a companion `sauce` layer (`BossSheetSpec::layers`): the
//! same rows and frames, each cell a REVEAL MAP — where marinara sits on that
//! frame and at what damage it appears. This draws that layer's cell over the
//! god's sprite, cell for cell ([`BossDrawnCell`]), revealed up to the god's
//! damage fraction: no sauce at the start of the fight, a splatter by its end.
//!
//! Keyed on the LAYER, not the boss: any boss whose sheet ships a `sauce`
//! layer bleeds this way. Presentation only; the damage it reads is the one
//! the health bar reads (`FeatureView::hp_current` / `hp_max`).

use bevy::{
    image::TextureAtlasLayout,
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRooms, SessionScopedEntity, SpawnSessionScopedExt,
};
use ambition_render::rendering::planar_mesh::{install_planar_mesh_2d, PlanarUnitQuad, PreparedPlanarMesh};
use ambition_render::rendering::{BodyOwnedDrawableSync, BodySurfaceOverlay, BossOverlaySet, FeatureVisual, RoomVisual};
use ambition_sprite_fx::{place_anchored_quad, TextureRegion};
use ambition_sprite_sheet::boss::{BossAnimator, BossDrawnCell, BossDrawnQuad};

/// The companion layer this draws.
pub const SAUCE_LAYER: &str = "sauce";

/// In front of the god's sprite, behind the renderer's hit-flash overlay (1.5)
/// so a hit still flashes over the sauce.
const SAUCE_Z_BIAS: f32 = 0.8;

pub fn install(app: &mut App) {
    // A headless app has no asset/render stack, and no sauce. The shader is
    // served wherever there are assets, so an edit to it is served as saved.
    if app.world().get_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>().is_none() {
        return;
    }
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/fsm_sauce.wgsl");
    if !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    app.add_plugins(Material2dPlugin::<SauceMaterial>::default());
    app.init_resource::<PlanarUnitQuad>();
    install_planar_mesh_2d::<SauceMaterial>(app);
    #[cfg(feature = "card_view")]
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        ambition_render::rendering::card_view::install_card_mesh_material::<SauceMaterial>(app);
    }
    app.add_systems(
        Update,
        (attach_sauce_overlays, sync_sauce_overlays, cleanup_sauce_overlays)
            .chain()
            .in_set(BossOverlaySet)
            .in_set(BodyOwnedDrawableSync)
            // Each one acts on a drawn boss cell or on an overlay: with
            // neither (no boss in the room, e.g. in another game), it has no work.
            .run_if(any_with_component::<BossDrawnCell>.or_else(any_with_component::<SauceOverlay>)),
    );
}

/// `uv_rect`: the layer cell in its page; `control.x`: damage fraction,
/// `control.yz`: flip flags; `control.w`: opacity.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct SauceMaterial {
    #[uniform(0)]
    pub uv_rect: Vec4,
    #[uniform(1)]
    pub control: Vec4,
    #[texture(2)]
    #[sampler(3)]
    pub sauce_texture: Handle<Image>,
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for SauceMaterial {}

impl Material2d for SauceMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/fsm_sauce.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// On the boss sprite: its sauce sibling.
#[derive(Component, Debug, Clone, Copy)]
pub struct SauceSource {
    overlay: Entity,
}

/// On the sibling quad: whose sauce it is.
#[derive(Component, Debug, Clone, Copy)]
pub struct SauceOverlay {
    source: Entity,
}

/// A sauce sibling for every boss sprite whose sheet ships a sauce layer.
pub fn attach_sauce_overlays(
    mut commands: Commands,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<SauceMaterial>>,
    candidates: Query<
        (Entity, &FeatureVisual, &BossAnimator, Option<&SessionScopedEntity>, Option<&InRoomInstance>),
        (With<BossDrawnCell>, Without<SauceSource>),
    >,
) {
    for (source, visual, animator, session_owner, room) in &candidates {
        let Some(page) = animator.layers.iter().find(|layer| layer.name == SAUCE_LAYER).and_then(|layer| layer.pages.first()) else {
            continue;
        };
        let material = materials.add(SauceMaterial {
            uv_rect: Vec4::ZERO,
            control: Vec4::ZERO,
            sauce_texture: page.texture.clone(),
        });
        let overlay = commands
            .spawn_session_scoped(
                super::overlay_scope_of(session_owner, room),
                (
                    quad.prepare(material),
                    Transform::IDENTITY,
                    // Hidden until its first sync has placed it on a cell.
                    Visibility::Hidden,
                    SauceOverlay { source },
                    BodySurfaceOverlay::for_body(source),
                    RoomVisual,
                    Name::new(format!("Sauce overlay: {}", visual.id)),
                ),
            )
            .id();
        commands.entity(source).insert(SauceSource { overlay });
    }
}

/// Draw the sauce layer's cell for the cell the god is drawn at, revealed to
/// its damage.
pub fn sync_sauce_overlays(
    layouts: Res<Assets<TextureAtlasLayout>>,
    feature_views: Res<ambition_sim_view::FeatureViewIndex>,
    rooms: LiveRooms,
    sources: Query<
        (Entity, &FeatureVisual, &Transform, &BossAnimator, &BossDrawnCell, &SauceSource, Option<&Visibility>),
        Without<SauceOverlay>,
    >,
    mut overlays: Query<(&mut Transform, &mut Visibility, &PreparedPlanarMesh<SauceMaterial>), With<SauceOverlay>>,
    mut materials: ResMut<Assets<SauceMaterial>>,
) {
    for (entity, visual, transform, animator, drawn, source, source_visibility) in &sources {
        let Ok((mut overlay_transform, mut overlay_visibility, draw)) = overlays.get_mut(source.overlay) else {
            continue;
        };
        let damage = feature_views
            .get_in(&visual.id, rooms.of(entity))
            .filter(|view| view.hp_max > 0)
            .map_or(0.0, |view| 1.0 - view.hp_current.max(0) as f32 / view.hp_max as f32);
        let sample = (damage > 0.0 && source_visibility != Some(&Visibility::Hidden))
            .then(|| sauce_cell(&layouts, transform, animator, drawn, damage))
            .flatten();
        let Some((transform, material)) = sample else {
            overlay_visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        overlay_transform.set_if_neq(transform);
        overlay_visibility.set_if_neq(Visibility::Visible);
        if materials.get(&draw.material) != Some(&material) {
            if let Some(mut current) = materials.get_mut(&draw.material) {
                *current = material;
            }
        }
    }
}

fn sauce_cell(
    layouts: &Assets<TextureAtlasLayout>,
    transform: &Transform,
    animator: &BossAnimator,
    drawn: &BossDrawnCell,
    damage: f32,
) -> Option<(Transform, SauceMaterial)> {
    let frame = drawn.quad?;
    let (layer, cell) = animator.layer_cell(SAUCE_LAYER, drawn.row, drawn.frame)?;
    let page = layer.pages.get(cell.page as usize)?;
    let layout = layouts.get(&page.layout)?;
    let region = TextureRegion {
        rect: layout.textures.get(cell.index)?.as_rect(),
        page_size: layout.size.as_vec2().max(Vec2::ONE),
    };
    let [flip_x, flip_y] = frame.flips;
    Some((
        place_sauce_quad(transform, frame, cell.render),
        SauceMaterial {
            uv_rect: region.uv_rect(),
            control: Vec4::new(damage, u8::from(flip_x) as f32, u8::from(flip_y) as f32, frame.opacity),
            sauce_texture: page.texture.clone(),
        },
    ))
}

fn place_sauce_quad(transform: &Transform, frame: BossDrawnQuad, trim: Option<(Vec2, Vec2)>) -> Transform {
    let (size, anchor) = trim.map_or((frame.size, frame.anchor), |(size, anchor)| {
        let [flip_x, flip_y] = frame.flips;
        let signs = Vec2::new(if flip_x { -1.0 } else { 1.0 }, if flip_y { -1.0 } else { 1.0 });
        (size, anchor * signs)
    });
    let mut quad = place_anchored_quad(transform, anchor, size);
    quad.translation.z += SAUCE_Z_BIAS;
    quad
}

/// A sauce sibling whose god is gone goes with it.
pub fn cleanup_sauce_overlays(mut commands: Commands, sources: Query<(Entity, &SauceSource)>, overlays: Query<(Entity, &SauceOverlay)>) {
    for (overlay, of) in &overlays {
        if sources.get(of.source).is_err() {
            commands.entity(overlay).despawn();
        }
    }
    for (entity, source) in &sources {
        if overlays.get(source.overlay).is_err() {
            commands.entity(entity).try_remove::<SauceSource>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trimmed_sauce_cell_covers_the_reflected_boss_frame() {
        let place = Transform::from_xyz(4.0, 9.0, 10.0)
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(-0.5, 2.0, 1.0));
        let frame = BossDrawnQuad {
            size: Vec2::new(64.0, 32.0),
            anchor: Vec2::new(-0.25, -0.5),
            flips: [true, true],
            opacity: 1.0,
        };
        let trim = (Vec2::new(56.0, 22.0), Vec2::new(-0.25, 0.5));
        let quad = place_sauce_quad(&place, frame, Some(trim));
        assert!(quad.transform_point(Vec3::new(-0.5, 0.5, 0.0))
            .abs_diff_eq(Vec3::new(-40.0, 30.0, 10.8), 1e-4));
        assert!(quad.transform_point(Vec3::new(0.5, -0.5, 0.0))
            .abs_diff_eq(Vec3::new(4.0, 2.0, 10.8), 1e-4));
    }
}
