//! The table in depth: a 2.5D presentation (the `spatial` feature).
//!
//! The scene stays the same scene: every system places its sprites on the
//! 1920 by 1080 canvas in its depth band ([`crate::layout::depth`]). Here
//! each physical sprite (the room, the table and its rail, the characters,
//! cards and chips) is drawn as a card, a flat textured quad, at a physical
//! depth behind the canvas plane, under a 3D camera. Text, name plates,
//! bubbles and other panels stay in front, drawn by the table's 2D camera
//! (the overlay).
//!
//! A card at depth `z` is moved out and enlarged by `(D - z) / D`, `D` the
//! eye's distance from the canvas plane, so that from the eye's rest the
//! picture is the 2D picture. The eye drifts a little, and the projection
//! stays pinned to the canvas plane (an off-axis frustum), so the overlay
//! keeps its place while what is further away moves more: the room behind,
//! the characters across, the table, and the player's character nearest.
//!
//! A middle drag over the table orbits the camera to show the layers, the
//! wheel then zooms, and a double middle click puts it back, as in the
//! game's card view: both read the gesture through [`bevy_card_orbit`].
//! While the camera is orbited, the overlay is drawn through the same eye
//! and lens, on the plates' plane, so that the plates and names stay near
//! their characters.
//!
//! The cards are blended and do not write depth, so the draw order puts one
//! in front of another. As in the game's card view, two things keep that
//! order. The cards draw in the 2D order, by their sprite's z and then by the
//! sprite ([`CardPaint`]), not by the mesh centers that Bevy keeps from when
//! it last queued each mesh. And the camera draws without indirect instance
//! compaction, which can reorder a batch. Without these, a card went under
//! the felt in some frames: the player's character and the deck, then a
//! board card when another card was dealt.

use bevy::camera::visibility::{NoFrustumCulling, RenderLayers, VisibilitySystems};
use bevy::camera::{CameraProjection, ClearColorConfig, SubCameraView};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::core_pipeline::core_3d::Transparent3d;
use bevy::ecs::entity::{EntityHashMap, EntityHashSet};
use bevy::math::{Affine2, FloatOrd, Vec3A};
use bevy::render::render_phase::ViewSortedRenderPhases;
use bevy::render::view::{ExtractedView, NoIndirectDrawing};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use bevy::prelude::*;
use bevy::sprite::{Anchor, SpriteImageMode};
use bevy::transform::TransformSystems;

use crate::layout::depth;
use crate::motion::PresentationClock;
use crate::scene::{TableCamera, TableOverlay};
use bevy_card_orbit::{CardOrbitCamera, CardOrbitSystems, CardViewOrbit};
use crate::session::TablePresentation;
use crate::viewer::{InView, TableViewer};
use crate::TableOwned;

/// The 3D camera under the overlay.
#[derive(Component)]
pub struct TableCamera3d;

/// The card that draws a physical sprite, for the sprite's viewer.
#[derive(Component)]
pub(crate) struct CardMirror {
    card: Entity,
    viewer: Entity,
    material: Handle<StandardMaterial>,
    look: Option<(AssetId<Image>, Affine2, Color)>,
}

/// A card, and the sprite it draws.
#[derive(Component)]
pub(crate) struct MirrorOf(Entity);

/// A card's place in the paint order: its sprite's 2D z, then the sprite,
/// so that the order is total and the same in every frame.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(crate) struct CardPaint {
    z: f32,
    source: Entity,
}

/// A viewer's table in depth (on the viewer's entity).
#[derive(Component, Clone, Debug)]
pub(crate) struct SpatialView {
    pub presentation: TablePresentation,
    /// The eye's distance from the canvas plane.
    pub distance: f32,
    pub quad: Handle<Mesh>,
    /// The overlay is drawn through the orbited eye.
    pub following: bool,
}

/// The physical depth (world z, the canvas plane at 0, away is negative) of
/// a 2D depth band. Bands keep their order; a band's small steps stay steps.
pub fn physical_depth(z: f32) -> f32 {
    const MAP: [(f32, f32); 11] = [
        (depth::BACKDROP, -1500.0),
        (depth::BACKDROP_DRESSING, -1420.0),
        (depth::CHARACTER, -460.0),
        (depth::TABLE, -320.0),
        (depth::CARDS_ON_TABLE, -300.0),
        (depth::RAIL_FRONT, -210.0),
        (depth::HERO_CHARACTER, -170.0),
        (depth::CHARACTER_HANDS, -150.0),
        (depth::HERO_CARDS, -40.0),
        (depth::FLYING, -20.0),
        (depth::BUBBLES, 0.0),
    ];
    if z <= MAP[0].0 {
        return MAP[0].1;
    }
    for pair in MAP.windows(2) {
        let ((z0, d0), (z1, d1)) = (pair[0], pair[1]);
        if z <= z1 {
            return d0 + (d1 - d0) * (z - z0) / (z1 - z0);
        }
    }
    MAP[MAP.len() - 1].1
}

/// A perspective projection whose frustum passes through a fixed window of
/// the canvas plane, wherever the eye is: the canvas plane keeps its place
/// on the screen while the eye moves.
#[derive(Clone, Debug)]
pub struct PinnedCanvasProjection {
    /// The eye's offset from its rest, in canvas units (x, y), and its
    /// distance from the canvas plane (z).
    pub eye: Vec3,
    /// The part of the canvas the view shows (its layout's frame).
    pub frame: Vec2,
    /// Half the canvas window the view shows: the frame, and more on the
    /// view's longer side.
    pub half: Vec2,
    /// The orbit's zoom, in doublings: the window shrinks as it grows.
    pub zoom_doublings: f32,
    pub near: f32,
    pub far: f32,
}

impl PinnedCanvasProjection {
    fn window(&self, at: f32) -> (f32, f32, f32, f32) {
        let k = at / self.eye.z.max(1.0);
        let half = self.half * (-self.zoom_doublings).exp2();
        (
            (-half.x - self.eye.x) * k,
            (half.x - self.eye.x) * k,
            (-half.y - self.eye.y) * k,
            (half.y - self.eye.y) * k,
        )
    }
}

impl CameraProjection for PinnedCanvasProjection {
    fn get_clip_from_view(&self) -> Mat4 {
        // An off-axis frustum, with reversed depth and no far plane, as
        // Bevy's own perspective has.
        let n = self.near;
        let (l, r, b, t) = self.window(n);
        Mat4::from_cols(
            Vec4::new(2.0 * n / (r - l), 0.0, 0.0, 0.0),
            Vec4::new(0.0, 2.0 * n / (t - b), 0.0, 0.0),
            Vec4::new((r + l) / (r - l), (t + b) / (t - b), 0.0, -1.0),
            Vec4::new(0.0, 0.0, n, 0.0),
        )
    }

    fn get_clip_from_view_for_sub(&self, _sub_view: &SubCameraView) -> Mat4 {
        self.get_clip_from_view()
    }

    fn update(&mut self, width: f32, height: f32) {
        // As the 2D camera's `AutoMin`: all of the frame, and more on the
        // longer side.
        let aspect = (width / height.max(1.0)).max(0.01);
        let half = self.frame * 0.5;
        self.half = Vec2::new((half.y * aspect).max(half.x), (half.x / aspect).max(half.y));
    }

    fn far(&self) -> f32 {
        self.far
    }

    fn get_frustum_corners(&self, z_near: f32, z_far: f32) -> [Vec3A; 8] {
        let corners = |at: f32| {
            let (l, r, b, t) = self.window(at.abs());
            [Vec3A::new(r, b, at), Vec3A::new(r, t, at), Vec3A::new(l, t, at), Vec3A::new(l, b, at)]
        };
        let (a, b) = (corners(z_near), corners(z_far));
        [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]
    }
}

/// The eye's rest distance for a vertical field of view: the frame's height
/// (or more, on a narrower view) fills it.
fn rest_distance(fov_degrees: f32, half: Vec2) -> f32 {
    half.y / (fov_degrees.to_radians() * 0.5).tan()
}

/// Open a viewer's 3D camera under its 2D camera, which becomes the overlay.
#[allow(clippy::too_many_arguments)]
pub(crate) fn open_spatial(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    viewer: Entity,
    presentation: TablePresentation,
    layer: &RenderLayers,
    order: isize,
    clear: Color,
    frame: Vec2,
) {
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let half = frame * 0.5;
    let (projection, distance) = match presentation {
        TablePresentation::Perspective { fov_degrees } => {
            let distance = rest_distance(fov_degrees, half);
            (
                Projection::custom(PinnedCanvasProjection { eye: Vec3::new(0.0, 0.0, distance), frame, half, zoom_doublings: 0.0, near: 1.0, far: distance + 4000.0 }),
                distance,
            )
        }
        _ => (
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: bevy::camera::ScalingMode::AutoMin { min_width: frame.x, min_height: frame.y },
                near: 0.0,
                far: 6000.0,
                ..OrthographicProjection::default_3d()
            }),
            3000.0,
        ),
    };
    let camera = commands.spawn((
        TableOwned,
        InView(viewer),
        TableCamera3d,
        layer.clone(),
        Camera3d::default(),
        Camera { order, clear_color: ClearColorConfig::Custom(clear), ..default() },
        // The art's own colours, as the 2D camera shows them.
        Tonemapping::None,
        // Indirect instance compaction can change the order of a batch, and
        // blended cards need their sorted order (as the game's card view).
        NoIndirectDrawing,
        projection,
        Transform::from_xyz(0.0, 0.0, distance),
    )).id();
    // The camera keeps its own orbit; it looks square on at the canvas.
    commands.entity(camera).insert(CardOrbitCamera::held_by(camera));
    commands.entity(viewer).insert(SpatialView { presentation, distance, quad, following: false });
}

/// The eye: at rest it looks at the canvas's middle; it drifts slowly, so
/// that depth shows. A middle drag orbits it about the canvas's middle
/// ([`CardViewOrbit`]), and the wheel then zooms the lens.
pub(crate) fn place_eye(
    clock: Res<PresentationClock>,
    mut viewers: Query<(&mut SpatialView, &crate::layout::TableLayout)>,
    mut cameras: Query<(&mut Transform, &mut Projection, Option<&CardViewOrbit>, &InView), With<TableCamera3d>>,
) {
    let t = clock.elapsed;
    let sway = Vec2::new(46.0 * (t * std::f32::consts::TAU / 17.0).sin(), 14.0 * (t * std::f32::consts::TAU / 23.0).sin());
    for (mut transform, mut projection, orbit, in_view) in &mut cameras {
        let Ok((mut table, layout)) = viewers.get_mut(in_view.0) else { continue };
        let orbit = orbit.copied().unwrap_or_default();
        let rotation = orbit.applied(Quat::IDENTITY, 0.0);
        match (table.presentation, projection.as_mut()) {
            (TablePresentation::Perspective { fov_degrees }, Projection::Custom(custom)) => {
                let Some(pinned) = custom.get_mut::<PinnedCanvasProjection>() else { continue };
                // A changed projection is updated with the view's size, so
                // its window follows the frame.
                pinned.frame = layout.frame;
                let distance = rest_distance(fov_degrees, pinned.half);
                // In view space, so the window stays pinned about the
                // canvas's middle however the camera is turned.
                pinned.eye = sway.extend(distance);
                pinned.zoom_doublings = orbit.zoom_doublings;
                pinned.far = distance + 4000.0;
                *transform = Transform::from_translation(rotation * sway.extend(distance)).with_rotation(rotation);
                table.distance = distance;
            }
            (_, Projection::Orthographic(lens)) => {
                // `ScalingMode` has no equality: compare the frame it holds.
                let framed = matches!(lens.scaling_mode, bevy::camera::ScalingMode::AutoMin { min_width, min_height } if Vec2::new(min_width, min_height) == layout.frame);
                if !framed {
                    lens.scaling_mode = bevy::camera::ScalingMode::AutoMin { min_width: layout.frame.x, min_height: layout.frame.y };
                }
                let scale = (-orbit.zoom_doublings).exp2();
                if lens.scale != scale {
                    lens.scale = scale;
                }
                let placed = Transform::from_translation(rotation * Vec3::Z * table.distance).with_rotation(rotation);
                if *transform != placed {
                    *transform = placed;
                }
            }
            _ => {}
        }
    }
}

/// A sprite drawn by the overlay rather than as a card: a panel (a plate,
/// a bubble, the result's ribbon, the nameboard), or a part of one marked
/// [`TableOverlay`].
fn is_overlay(entity: Entity, sprite: &Sprite, overlays: &Query<(), With<TableOverlay>>, parents: &Query<&ChildOf>) -> bool {
    if matches!(sprite.image_mode, SpriteImageMode::Sliced(_)) {
        return true;
    }
    let mut at = entity;
    loop {
        if overlays.contains(at) {
            return true;
        }
        match parents.get(at) {
            Ok(parent) => at = parent.parent(),
            Err(_) => return false,
        }
    }
}

/// Give each physical sprite of a viewer's table its card, take the sprite
/// out of the overlay, and keep the card where the sprite is, in depth. A
/// sprite belongs to the viewer whose layer it is on.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn mirror_sprites(
    mut commands: Commands,
    viewers: Query<(Entity, &TableViewer, &SpatialView)>,
    // Optional: a headless host (a test) has no renderer's assets, and
    // then never opens a spatial table.
    images: Option<Res<Assets<Image>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut sources: Query<
        (Entity, &Sprite, &GlobalTransform, &InheritedVisibility, Option<&Anchor>, &mut RenderLayers, Option<&mut CardMirror>),
        Without<MirrorOf>,
    >,
    overlays: Query<(), With<TableOverlay>>,
    parents: Query<&ChildOf>,
    mut cards: Query<(Entity, &MirrorOf, &mut Transform, &mut GlobalTransform, &mut Visibility, &mut InheritedVisibility, &mut CardPaint)>,
) {
    let (Some(images), Some(mut materials)) = (images, materials) else { return };
    if viewers.is_empty() {
        return;
    }
    let hidden = RenderLayers::none();
    let k_of = |table: &SpatialView, z: f32| match table.presentation {
        TablePresentation::Perspective { .. } => (table.distance - z) / table.distance,
        _ => 1.0,
    };
    for (entity, sprite, global, visible, anchor, mut layers, mirror) in &mut sources {
        let Some(mirror) = mirror else {
            let Some((viewer, seen_by, table)) = viewers.iter().find(|(_, seen_by, _)| layers.intersects(&seen_by.layer)) else { continue };
            if is_overlay(entity, sprite, &overlays, &parents) {
                continue;
            }
            // Out of the overlay; drawn as a card from now on.
            *layers = hidden.clone();
            let material = materials.add(StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                double_sided: true,
                cull_mode: None,
                fog_enabled: false,
                ..default()
            });
            let card = commands
                .spawn((
                    TableOwned,
                    InView(viewer),
                    MirrorOf(entity),
                    CardPaint { z: 0.0, source: entity },
                    seen_by.layer.clone(),
                    Mesh3d(table.quad.clone()),
                    MeshMaterial3d(material.clone()),
                    NoFrustumCulling,
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            commands.entity(entity).insert(CardMirror { card, viewer, material, look: None });
            continue;
        };
        let mut mirror = mirror;
        let Ok((_, _, table)) = viewers.get(mirror.viewer) else { continue };
        let Some(image) = images.get(&sprite.image) else { continue };
        let image_size = image.size_f32();
        let rect = sprite.rect.unwrap_or(Rect::from_corners(Vec2::ZERO, image_size));
        let size = sprite.custom_size.unwrap_or(rect.size());
        // The part of the image, flipped as the sprite is.
        let mut uv_scale = rect.size() / image_size;
        let mut uv_origin = rect.min / image_size;
        if sprite.flip_x {
            uv_origin.x += uv_scale.x;
            uv_scale.x = -uv_scale.x;
        }
        if sprite.flip_y {
            uv_origin.y += uv_scale.y;
            uv_scale.y = -uv_scale.y;
        }
        let uv = Affine2::from_scale_angle_translation(uv_scale, 0.0, uv_origin);
        let look = (sprite.image.id(), uv, sprite.color);
        if mirror.look != Some(look) {
            if let Some(mut material) = materials.get_mut(&mirror.material) {
                material.base_color_texture = Some(sprite.image.clone());
                material.base_color = sprite.color;
                material.uv_transform = uv;
            }
            mirror.look = Some(look);
        }
        // Where the sprite is, carried back to its depth.
        let (scale, rotation, translation) = global.to_scale_rotation_translation();
        let z = physical_depth(translation.z);
        let k = k_of(table, z);
        let offset = -anchor.map_or(Vec2::ZERO, |a| a.0) * size;
        let centre = translation.truncate() + (rotation * (offset * scale.truncate()).extend(0.0)).truncate();
        let placed = Transform {
            translation: (centre * k).extend(z + translation.z * 1e-3),
            rotation,
            scale: (size * scale.truncate() * k).extend(1.0),
        };
        if let Ok((_, _, mut transform, mut card_global, mut card_visibility, mut card_inherited, mut paint)) = cards.get_mut(mirror.card) {
            let order = CardPaint { z: translation.z, source: entity };
            if *paint != order {
                *paint = order;
            }
            *transform = placed;
            *card_global = GlobalTransform::from(placed);
            let shown = visible.get();
            let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
            if *card_visibility != want {
                *card_visibility = want;
            }
            *card_inherited = if shown { InheritedVisibility::VISIBLE } else { InheritedVisibility::HIDDEN };
        }
    }
    // A card whose sprite is gone goes too.
    for (card, of, ..) in &cards {
        if !sources.contains(of.0) {
            commands.entity(card).despawn();
        }
    }
}

/// Each viewer's 2D camera draws the overlay over its 3D one. While the 3D
/// camera is orbited, the overlay is drawn through its eye and lens, on the
/// plates' plane; at rest it is the flat canvas, exactly.
#[allow(clippy::type_complexity)]
pub(crate) fn overlay_camera(
    mut viewers: Query<(&TableViewer, &mut SpatialView, &crate::layout::TableLayout)>,
    mut overlays: Query<(&mut Camera, &mut Transform, &mut Projection), (With<TableCamera>, Without<TableCamera3d>)>,
    threed: Query<(&Camera, &Transform, &Projection, Option<&CardViewOrbit>, &InView), With<TableCamera3d>>,
) {
    for (base, eye, lens, orbit, in_view) in &threed {
        let Ok((seen_by, mut table, layout)) = viewers.get_mut(in_view.0) else { continue };
        let Ok((mut camera, mut transform, mut projection)) = overlays.get_mut(seen_by.camera) else { continue };
        let orbited = orbit.is_some_and(|orbit| *orbit != CardViewOrbit::default());
        if camera.order != base.order + 1 || !matches!(camera.clear_color, ClearColorConfig::None) {
            camera.order = base.order + 1;
            camera.clear_color = ClearColorConfig::None;
        }
        if orbited {
            *projection = lens.clone();
            *transform = Transform::from_translation(eye.translation + eye.rotation * Vec3::Z * depth::PLATES)
                .with_rotation(eye.rotation);
        } else if table.following {
            *projection = crate::scene::table_projection(layout.frame);
            *transform = Transform::default();
        }
        table.following = orbited;
    }
}

/// The paint order of the cards each table camera draws, in the render world.
#[derive(Resource, Default)]
struct PaintOrder {
    views: EntityHashSet,
    keys: EntityHashMap<(FloatOrd, Entity)>,
}

fn extract_paint_order(
    cameras: Extract<Query<Entity, With<TableCamera3d>>>,
    cards: Extract<Query<(Entity, &CardPaint)>>,
    mut order: ResMut<PaintOrder>,
) {
    order.views.clear();
    order.keys.clear();
    order.views.extend(cameras.iter());
    if !order.views.is_empty() {
        order.keys.extend(cards.iter().map(|(card, paint)| (card, (FloatOrd(paint.z), paint.source))));
    }
}

/// Put a table camera's cards in the 2D order. This runs after every phase
/// sorter (a host can replace Bevy's) and before the phases are batched.
fn paint_in_order(order: Res<PaintOrder>, views: Query<&ExtractedView>, mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>) {
    if order.views.is_empty() {
        return;
    }
    for view in &views {
        if !order.views.contains(&view.retained_view_entity.main_entity.id()) {
            continue;
        }
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else { continue };
        phase.items.sort_by_cached_key(|_, item| {
            let card = item.entity.1.id();
            order.keys.get(&card).copied().unwrap_or((FloatOrd(f32::NEG_INFINITY), card))
        });
    }
}

pub(crate) fn plugin(app: &mut App) {
    bevy_card_orbit::install(app);
    app.add_systems(Update, (place_eye, overlay_camera).chain().in_set(crate::TableSystems::Draw).after(CardOrbitSystems))
        .add_systems(
            PostUpdate,
            mirror_sprites
                .after(TransformSystems::Propagate)
                .after(VisibilitySystems::VisibilityPropagate)
                .before(VisibilitySystems::CheckVisibility),
        );
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_resource::<PaintOrder>()
            .add_systems(ExtractSchedule, extract_paint_order)
            .add_systems(Render, paint_in_order.in_set(RenderSystems::PrepareResources));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_bands_keep_their_order() {
        let bands = [
            depth::BACKDROP,
            depth::BACKDROP_DRESSING,
            depth::CHARACTER,
            depth::TABLE,
            depth::CHIPS,
            depth::CARDS_ON_TABLE,
            depth::RAIL_FRONT,
            depth::HERO_CHARACTER,
            depth::CHARACTER_HANDS,
            depth::HERO_CARDS,
            depth::FLYING,
        ];
        for pair in bands.windows(2) {
            assert!(physical_depth(pair[0]) < physical_depth(pair[1]), "{pair:?}");
        }
    }

    #[test]
    fn the_canvas_plane_stays_put_when_the_eye_moves() {
        // A point on the canvas plane projects to the same place from any eye.
        let point = Vec3::new(400.0, -200.0, 0.0);
        let project = |eye: Vec3| {
            let p = PinnedCanvasProjection { eye, frame: crate::layout::CANVAS, half: crate::layout::CANVAS * 0.5, zoom_doublings: 0.0, near: 1.0, far: 9000.0 };
            let clip = p.get_clip_from_view() * (point - eye).extend(1.0);
            clip.truncate().truncate() / clip.w
        };
        let rest = project(Vec3::new(0.0, 0.0, 2800.0));
        let moved = project(Vec3::new(60.0, -20.0, 2800.0));
        assert!((rest - moved).length() < 1e-4, "{rest} {moved}");
        assert!((rest - Vec2::new(400.0 / 960.0, -200.0 / 540.0)).length() < 1e-4, "{rest}");
    }
}
