//! A portal pair carries what is drawn into its entry out of its exit: every
//! kind of drawable, by one road
//! (`docs/planning/engine/portals-a-body-in-two-places.md`, "One road for
//! every drawable").
//!
//! Selection is by what goes through; the drawing is by geometry.
//!
//! * A body's own drawable ([`crate::PortalSceneBody`]) follows its physical
//!   material parts. A part can pass through an opening before the body's
//!   centre crosses its plane. A host can also lend a shallow part of its
//!   picture to a limb ([`crate::PortalHostReach`]).
//! * Any independent drawable (a held item, a flash, a trail, a slash,
//!   dust, a spark, a bolt) goes through an opening when it reaches past the
//!   entry plane, inside the opening, from the front: the rule a combat volume
//!   is cut by. It moves through square on from its own centre, or reaches
//!   from the point it says
//!   ([`ambition_platformer2d_shared_tangle::body::geometry::ReachesFrom`]: a
//!   swing, from the body that swings it), and then goes through in the wedge
//!   from that point through the opening's ends, as its hits do
//!   ([`ae::frame::thread::partition_reaching`]). No kind opts in, so a new
//!   kind is carried when it is made.
//! * A drawable that is part of another's picture (worn gear,
//!   [`PortalDrawnWith`], and each child) goes with that picture.
//!
//! Each drawable family has its own root, depth and carry camera. The source stays on
//! its world layers while the capture or its pieces are prepared. Once ready,
//! it is taken off the world's layers and put on that camera's
//! layer only ([`CarriedLayers`], given back at the start of the next frame),
//! and the camera draws it into a texture. That texture is drawn back into
//! the world cut by the pair: its part in front of the entry where it is, and
//! its part past the entry, inside the opening, out of the exit
//! ([`ae::frame::thread::partition`], the one partition combat uses). A
//! sprite, a mesh, a particle or a text is drawn the same way.
//!
//! ⛔ The carry runs in `PostUpdate`, after every `Update` writer of a
//! drawable's transform, and BEFORE the assets' events, the cameras and the
//! transform propagation: a clip quad's material changed after the assets'
//! events reached the renderer one frame late, and on the frame a body
//! crossed its pieces were cut by the planes of the frame before (the robot
//! drawn whole, under the floor, at the exit). So it reads each drawable's
//! own `Transform` (a top-level drawable's is its place in the world) and its
//! bounds as last computed.

use std::collections::HashMap;

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;

use ambition_platformer2d_core as ae;
use ambition_platformer2d_shared_tangle::body::geometry::ReachesFrom;
use ambition_platformer2d_shared_tangle::camera_layers::{
    PrivateCameraLayer, LIVE_ROOM_RENDER_LAYER_BASE, LIVE_ROOM_RENDER_LAYER_LAST,
};

use ae::frame::thread::{partition, partition_reaching, PieceBudget, PortalLink, VolumePiece};
use ambition_portal2d::{find_portal, PlacedPortal};

use ambition_sprite_fx::planar::PlanarMeshSource;
use ambition_sprite_fx::PreparedSpriteFrame;
use crate::clip_material::{clip_piece_transform, clip_plane_render, ClipQuadPool, PortalClipMaterial};
use crate::{PortalBodyPiece, PortalFrames, PortalSceneBody, PortalWorldFrame};

/// The drawable is part of the picture of another (a body's parts, the parts
/// drawn over its limbs): it goes through a pair when, and as, that one does,
/// and never by its own geometry.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalDrawnWith(pub Entity);

/// The drawable goes through a pair this frame: it is drawn by that pair's
/// carry ([`carry_through_pairs`]). Kept until the frame it no longer goes
/// through, so the systems of the next frame's `Update` read it too.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalCarried;

/// The entry piece replaces its source at the source's draw depth.
/// The exit piece uses the source's order in the portal exit band.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortalCarryOrder {
    Entry(Entity),
    Exit(Entity),
}

/// The current bounds and placement of a mesh that a spatial view can draw.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct PortalSpatialSource {
    pub bounds: Aabb,
    pub pose: GlobalTransform,
}

/// The admitted parts of a drawable family for a spatial view.
pub struct PortalSpatialFamily {
    pub frame: PortalWorldFrame,
    pub members: Vec<Entity>,
    pub pieces: Vec<PortalSpatialPiece>,
}

/// The transfer and world planes of an admitted part.
pub struct PortalSpatialPiece {
    pub map: ae::frame::Sim2,
    pub planes: Vec<Vec4>,
}

/// Spatial work for the current carry update.
#[derive(Resource, Default)]
pub struct PortalSpatialCarries(pub Vec<PortalSpatialFamily>);

/// Bookkeeping: the layers a carried drawable had before the carry put it on
/// its camera's layer. Given back at the start of each frame
/// ([`give_back_carried_layers`]), so the systems of a frame see a drawable's
/// own layers, and the carry decides again in `PostUpdate`.
#[derive(Component, Clone, Debug)]
pub struct CarriedLayers {
    original: Option<RenderLayers>,
    carry: RenderLayers,
}

/// On a carry camera ([`PortalCarryAtlas`]). The host gives it the world's
/// compositing space, as it gives a window's capture camera.
#[derive(Component, Clone, Copy, Debug)]
pub struct PortalCarryCamera {
    pub slot: usize,
}

/// Carry cameras and optional capture targets. Idle slots retain no target.
/// Sources keep their world layers until captured or proxy pieces are ready.
#[derive(Resource, Default)]
pub struct PortalCarryAtlas {
    slots: Vec<CarrySlot>,
    /// Limits for capture targets. The material proxy needs no capture target.
    pub budget: PortalCarryBudget,
    /// Current allocation and quality reductions.
    pub load: PortalCarryLoad,
    placeholder: Option<Handle<Image>>,
    warned_fallback: bool,
}

/// Capture-target storage is independent of source art and gameplay limits.
#[derive(Clone, Copy, Debug)]
pub struct PortalCarryBudget {
    /// Retained RGBA targets. In-flight GPU copies and source art are separate.
    pub max_texture_bytes: u64,
}

impl Default for PortalCarryBudget {
    fn default() -> Self { Self { max_texture_bytes: 32 * 1024 * 1024 } }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PortalCarryLoad {
    pub families: usize,
    pub texture_bytes: u64,
    pub reduced_resolution: usize,
    pub material_proxies: usize,
}

struct CarrySlot {
    camera: Entity,
    image: Option<Handle<Image>>,
    side: u32,
}

mod resources;
use resources::{assign_slots, capture_plan, replace_target, retire_target};

/// Whether the pairs carry what goes through them. On by default; off draws
/// each drawable whole on its side of a pair, to compare against (a
/// developer's A/B, `capture_scene --carry off`).
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalCarrySelection {
    pub enabled: bool,
}

impl Default for PortalCarrySelection {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// The carry slots made before the first need: two pairs carrying at once.
const WARM_SLOTS: usize = 2;
/// The clipped quads made before the first need: the pieces of two carries
/// through a pair each (here, two beside, through) and one more.
const WARM_QUADS: usize = 10;
/// The largest texture side of a carry, in texels.
const MAX_SIDE: u32 = 2048;
const MIN_SIDE: u32 = 64;
/// The camera order of the carries: after the impostor cameras (a carried
/// part-drawn body draws its composited cell) and before every window's
/// capture and view (they draw the carried pieces).
const CARRY_CAMERA_ORDER: isize = -1000;

/// Give each carried drawable its own layers back. The carry decides again,
/// late in this frame.
pub fn give_back_carried_layers(mut commands: Commands, mut carried: Query<(Entity, &CarriedLayers, Option<&mut RenderLayers>)>) {
    for (entity, layers, current) in &mut carried {
        // Another writer that changed the layers since owns them now.
        match (current, &layers.original) {
            (Some(mut current), Some(original)) if *current == layers.carry => *current = original.clone(),
            (Some(current), None) if *current == layers.carry => {
                commands.entity(entity).remove::<RenderLayers>();
            }
            _ => {}
        }
        commands.entity(entity).remove::<CarriedLayers>();
    }
}

/// One drawable family and its own material root in one live room.
struct Carry {
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    frame: PortalWorldFrame,
    /// The link it goes in by.
    link: u32,
    /// Where it comes from: the body's centre, or the first drawable's.
    root: Vec2,
    /// It reaches from `root` (a swing): it is cut by the wedge from there.
    reaching: bool,
    /// Every member uses this geometry policy.
    budget: PieceBudget,
    /// A host's picture goes in only as deep as its limb (`PortalHostReach`).
    reach: Option<f32>,
    /// The root drawable that gives the family its order.
    drawable: Entity,
    members: Vec<Entity>,
    spatial: Vec<Entity>,
    raster: bool,
    /// Engine-space bounds of what it carries.
    min: Vec2,
    max: Vec2,
    /// The render z its part in front of the entry is drawn at.
    z: f32,
    /// The bodies it carries, for the trace: entity, centre, straddled channel.
    traced: Vec<(Entity, Vec2, ambition_portal2d::PortalChannel)>,
}

/// The links of a room's portals, each pair both ways.
fn room_links(portals: &[PlacedPortal]) -> Vec<PortalLink> {
    ambition_portal2d::linked_pair_links(portals)
}

/// The engine-space bounds of a drawable: its local bounds placed by its
/// global transform.
fn engine_bounds(frame: &PortalWorldFrame, aabb: &Aabb, at: &GlobalTransform) -> (Vec2, Vec2) {
    let c = Vec3::from(aabb.center);
    let h = Vec3::from(aabb.half_extents);
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            let p = at.transform_point(c + Vec3::new(h.x * sx, h.y * sy, 0.0)).truncate();
            let p = ae::config::bevy_size_to_world(frame.size, p);
            min = min.min(p);
            max = max.max(p);
        }
    }
    (min, max)
}

fn spatial_bounds(frame: &PortalWorldFrame, source: &PortalSpatialSource) -> (Vec2, Vec2) {
    let center = source.pose.transform_point(source.bounds.center.into());
    let half = source.bounds.half_extents;
    let basis = source.pose.affine().matrix3;
    let extent = basis.x_axis.abs() * half.x + basis.y_axis.abs() * half.y + basis.z_axis.abs() * half.z;
    let center = ae::config::bevy_size_to_world(frame.size, center.truncate());
    let half = Vec2::new(extent.x, extent.y);
    (center - half, center + half)
}

/// A sprite's local bounds, as `bevy_sprite` computes its `Aabb`: its custom
/// size, its rect, its atlas cell or its image, placed by its anchor.
fn sprite_bounds(
    sprite: &Sprite,
    anchor: &bevy::sprite::Anchor,
    images: &Assets<Image>,
    atlases: Option<&Assets<TextureAtlasLayout>>,
) -> Option<Aabb> {
    let size = sprite.custom_size.or_else(|| sprite.rect.map(|rect| rect.size())).or_else(|| {
        match &sprite.texture_atlas {
            None => images.get(&sprite.image).map(Image::size_f32),
            Some(atlas) => atlas.texture_rect(atlases?).map(|rect| rect.size().as_vec2()),
        }
    })?;
    Some(Aabb { center: (-anchor.as_vec() * size).extend(0.0).into(), half_extents: (0.5 * size).extend(0.0).into() })
}

fn current_bounds(
    sprite: Option<(&Sprite, &bevy::sprite::Anchor)>,
    prepared: Option<&PreparedSpriteFrame>,
    aabb: Option<&Aabb>,
    images: &Assets<Image>,
    atlases: Option<&Assets<TextureAtlasLayout>>,
) -> Option<Aabb> {
    // Bevy can update the Aabb after the carry. Read the current image first.
    sprite
        .or_else(|| prepared.map(|frame| (&frame.raster, &frame.anchor)))
        .and_then(|(sprite, anchor)| sprite_bounds(sprite, anchor, images, atlases))
        .or_else(|| aabb.copied())
}

/// Is a drawable on these layers drawn by a world camera: the world layer,
/// or a live room's band? A drawable on another layer (the impostor atlas,
/// the parallax, a view's own layer) is not carried.
fn on_the_world(layers: Option<&RenderLayers>) -> bool {
    layers.is_none_or(|layers| {
        layers.iter().any(|layer| layer == 0 || (LIVE_ROOM_RENDER_LAYER_BASE..=LIVE_ROOM_RENDER_LAYER_LAST).contains(&layer))
    })
}

/// How far past the region a mouth cuts a picture's box may be and still be
/// partitioned ([`could_be_cut`]).
const MOUTH_SLACK: f32 = 2.0;

/// The conservative broad phase before a picture is partitioned: can any
/// mouth of `links` carry part of the box `min..max`? A carried piece is
/// behind its mouth's line. A cut from a centre carries only what is behind
/// the mouth within its span (the half-strip behind the opening, at any
/// depth), so a box that misses it is not partitioned. A reaching cut carries
/// what the wedge from its root through the mouth holds, which can open wider
/// than the span, so only a box wholly in front of the mouth's line is
/// rejected.
fn could_be_cut(min: Vec2, max: Vec2, links: &[PortalLink], reaching: bool) -> bool {
    let corners = [min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
    links.iter().any(|link| {
        let frame = link.enter.frame;
        let normal = frame.normal.normalize_or_zero();
        let along = Vec2::new(-normal.y, normal.x);
        // The box in the mouth's chart: (along, out).
        let chart: Vec<Vec2> = corners.iter()
            .map(|corner| { let d = *corner - frame.origin; Vec2::new(d.dot(along), d.dot(normal)) })
            .collect();
        if reaching {
            return chart.iter().any(|p| p.y < MOUTH_SLACK);
        }
        let span = link.enter.half_length + MOUTH_SLACK;
        // Clip the box to the half-strip: out < slack, |along| < span.
        let mut polygon = chart;
        for (axis, sign, bound) in [(1, 1.0, MOUTH_SLACK), (0, 1.0, span), (0, -1.0, span)] {
            let inside = |p: &Vec2| sign * p[axis] <= bound;
            let mut clipped = Vec::with_capacity(polygon.len() + 2);
            for (index, p) in polygon.iter().enumerate() {
                let q = polygon[(index + 1) % polygon.len()];
                if inside(p) { clipped.push(*p); }
                if inside(p) != inside(&q) {
                    let t = (bound - sign * p[axis]) / (sign * (q[axis] - p[axis]));
                    clipped.push(*p + (q - *p) * t);
                }
            }
            polygon = clipped;
            if polygon.is_empty() { return false; }
        }
        true
    })
}

/// The link a picture `min..max` goes in by, cut from `root` (by the wedge
/// from there when it is `reaching`): the mouth its first carried piece
/// passed. A cut the pairs refuse is carried too, by the mouth the refusal
/// names, so its picture is clipped to that mouth's front rather than drawn
/// through the host. `None` when nothing of it is past a mouth. The one
/// admission of every picture, a body's family or a free drawable.
fn picture_link(min: Vec2, max: Vec2, root: Vec2, links: &[PortalLink], reaching: bool, budget: PieceBudget) -> Option<u32> {
    if !could_be_cut(min, max, links, reaching) {
        return None;
    }
    let corners = vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
    let volume = ae::CombatVolume::convex(corners);
    let picture = ae::frame::thread::MaterialPrimitive::world(&volume);
    let cut = if reaching {
        partition_reaching(picture, root, links, None, budget)
    } else {
        partition(picture, root, links, None, budget)
    };
    match cut {
        Ok(cut) => cut.iter().find(|piece| piece.is_carried()).map(|piece| piece.path[0]),
        Err(refusal) => refusal.path.first().copied().or(refusal.link),
    }
}

/// A drawable and everything drawn with it: its children, what is attached
/// to it, theirs, and so on.
struct Family {
    members: Vec<Entity>,
    spatial: Vec<Entity>,
    /// The bounds of the whole family, from the root's `min..max`: an
    /// attachment can extend past the root's picture.
    min: Vec2,
    max: Vec2,
    raster: bool,
}

/// The family of `root`, whose own picture is `min..max`, gathered before it
/// is admitted: what it draws past its root's picture (a weapon, an
/// attachment) can be what reaches a mouth.
#[allow(clippy::too_many_arguments)]
fn gather_family(
    root: Entity, frame: &PortalWorldFrame, (min, max): (Vec2, Vec2), has_spatial: bool,
    families: &CarryFamilies, attached_to: &HashMap<Entity, Vec<Entity>>,
    images: &Assets<Image>, atlases: Option<&Assets<TextureAtlasLayout>>,
    transforms: &bevy::transform::helper::TransformHelper,
) -> Family {
    let mut family = Family { members: Vec::new(), spatial: Vec::new(), min, max, raster: false };
    let mut has_raster = false;
    let mut pending = vec![root];
    while let Some(entity) = pending.pop() {
        if family.members.contains(&entity) {
            continue;
        }
        family.members.push(entity);
        if let Ok(children) = families.children.get(entity) {
            pending.extend(children.iter());
        }
        if let Some(attached) = attached_to.get(&entity) {
            pending.extend(attached.iter().copied());
        }
        let on_world = on_the_world(families.layers.get(entity).ok());
        if on_world && has_spatial {
            has_raster |= families.raster.contains(entity);
            if let Ok((source, shown)) = families.spatial.get(entity) {
                if *shown != Visibility::Hidden {
                    family.spatial.push(entity);
                    let (min, max) = spatial_bounds(frame, source);
                    family.min = family.min.min(min);
                    family.max = family.max.max(max);
                }
            }
        }
        if entity != root && on_world {
            if let Ok((shown, aabb, sprite, prepared)) = families.pictures.get(entity) {
                if *shown == Visibility::Hidden {
                    continue;
                }
                if let Some(aabb) = current_bounds(sprite, prepared, aabb, images, atlases) {
                    if let Ok(at) = transforms.compute_global_transform(entity) {
                        let (min, max) = engine_bounds(frame, &aabb, &at);
                        family.min = family.min.min(min);
                        family.max = family.max.max(max);
                    }
                }
            }
        }
    }
    family.raster = family.spatial.is_empty() || has_raster;
    family
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct CarryAssets<'w> {
    images: Option<ResMut<'w, Assets<Image>>>,
    atlases: Option<Res<'w, Assets<TextureAtlasLayout>>>,
    meshes: Option<ResMut<'w, Assets<Mesh>>>,
    materials: Option<ResMut<'w, Assets<PortalClipMaterial>>>,
}

/// The texels a world unit takes on the screen: the densest main view's.
fn screen_density(cameras: &Query<(&Camera, &Projection), With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>>) -> Option<(f32, UVec2)> {
    cameras
        .iter()
        .filter_map(|(camera, projection)| {
            let physical = camera.physical_viewport_size()?;
            let Projection::Orthographic(ortho) = projection else {
                return None;
            };
            let area = ortho.area.size();
            (area.x > 0.0 && area.y > 0.0).then(|| ((physical.as_vec2() / area).max_element(), physical))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

/// The cameras the carry reads (the views', for their density) and drives.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CarryCameras<'w, 's> {
    main: Query<'w, 's, (&'static Camera, &'static Projection), With<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>>,
    carry: Query<
        'w,
        's,
        (&'static PortalCarryCamera, &'static mut Camera, &'static mut Transform, &'static mut Projection, &'static mut RenderTarget),
        Without<ambition_platformer2d_shared_tangle::camera_layers::MainCamera>,
    >,
}

// A prepared surface can supply bounds before it has a 2D binding.
type RasterPicture =
    Or<(With<Sprite>, With<PreparedSpriteFrame>, With<Mesh2d>, With<Text2d>, (With<Aabb>, With<PlanarMeshSource>))>;
type CarryablePicture = Or<(RasterPicture, With<PortalSpatialSource>)>;

/// A drawable's family and its layers.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CarryFamilies<'w, 's> {
    drawn_with: Query<'w, 's, (Entity, &'static PortalDrawnWith)>,
    children: Query<'w, 's, &'static Children>,
    spatial: Query<'w, 's, (&'static PortalSpatialSource, &'static Visibility)>,
    raster: Query<'w, 's, (), RasterPicture>,
    placed: Query<
        'w,
        's,
        (
            &'static Transform,
            &'static Visibility,
            Option<&'static Aabb>,
            Option<(&'static Sprite, &'static bevy::sprite::Anchor)>,
            Option<&'static PreparedSpriteFrame>,
        ),
        Without<PortalCarryCamera>,
    >,
    pictures: Query<
        'w,
        's,
        (
            &'static Visibility,
            Option<&'static Aabb>,
            Option<(&'static Sprite, &'static bevy::sprite::Anchor)>,
            Option<&'static PreparedSpriteFrame>,
        ),
        (Without<PortalCarryCamera>, CarryablePicture),
    >,
    layers: Query<'w, 's, &'static mut RenderLayers>,
    were_carried: Query<'w, 's, Entity, With<PortalCarried>>,
}

/// Carry what goes through each pair this frame. See the module docs.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn carry_through_pairs(
    mut commands: Commands,
    frames: PortalFrames,
    portals: Query<(Entity, &PlacedPortal)>,
    presented_time: Option<Res<crate::PortalPresentedTime>>,
    passages: Option<Res<ambition_platformer2d_shared_tangle::body::geometry::BodyGeometry>>,
    mut atlas: ResMut<PortalCarryAtlas>,
    mut assets: CarryAssets,
    mut camera_and_poses: bevy::ecs::system::ParamSet<(
        CarryCameras,
        bevy::transform::helper::TransformHelper,
    )>,
    bodies: Query<
        (
            Entity,
            &crate::PortalBodyView,
            Option<&crate::PortalTransitView>,
            Option<&crate::PortalHostReach>,
        ),
        With<PortalSceneBody>,
    >,
    // Every other drawable: its own geometry says.
    free: Query<
        (
            Entity,
            Option<&Aabb>,
            Option<(&Sprite, &bevy::sprite::Anchor)>,
            Option<&PreparedSpriteFrame>,
            &Transform,
            &Visibility,
            Option<&ReachesFrom>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::PresentationOf>,
        ),
        (
            CarryablePicture,
            Without<ChildOf>,
            Without<PortalSceneBody>,
            Without<crate::PortalFixedScenery>,
            Without<PortalDrawnWith>,
            Without<PortalBodyPiece>,
            // A portal's own parts: its line, its label, a shot.
            Without<crate::PortalLightLine>,
            Without<crate::PortalGlow>,
            Without<crate::PortalVisual>,
            Without<PortalCarryCamera>,
        ),
    >,
    mut families: CarryFamilies,
    quads: Query<(), With<PortalBodyPiece>>,
    selection: Option<Res<PortalCarrySelection>>,
    mut spatial_carries: Option<ResMut<PortalSpatialCarries>>,
    mut pool: ResMut<CarryQuadPool>,
) {
    if let Some(spatial) = spatial_carries.as_deref_mut() {
        spatial.0.clear();
    }
    let has_spatial = spatial_carries.is_some() && !families.spatial.is_empty();
    // Cut at the time bodies are drawn (`PortalPresentedTime`): a drawable
    // is drawn there, so the opening it is cut by is too. The links the
    // bodies stepped through (the tick's end) only name which link a part
    // is carried by; a link has the same key at both times.
    let presented = crate::presented_portals(portals.iter(), presented_time.as_deref());
    let by_room = frames.portals_by_room(presented.iter().map(|(entity, portal)| (*entity, portal)));
    let any_portal = by_room.rooms().any(|(_, list)| !list.is_empty())
        && selection.is_none_or(|selection| selection.enabled);
    let links_by_room: std::collections::BTreeMap<_,_> = if any_portal {
        by_room.rooms().map(|(room, portals)| (room, room_links(portals))).collect()
    } else { Default::default() };
    let stepped_links_by_room: std::collections::BTreeMap<_,_> = if any_portal {
        frames.portals_by_room(portals.iter()).rooms().map(|(room, portals)| (room, room_links(portals))).collect()
    } else { Default::default() };
    let mut carried_now: Vec<Entity> = Vec::new();
    pool.0.begin(|entity| quads.contains(entity));
    let (Some(images), Some(meshes), Some(materials)) =
        (assets.images.as_deref_mut(), assets.meshes.as_deref_mut(), assets.materials.as_deref_mut())
    else {
        // No render stack (a headless host): nothing is drawn, so nothing is
        // carried.
        return;
    };
    let density = if any_portal {
        screen_density(&camera_and_poses.p0().main).map_or(1.0, |(density,_)| density).clamp(0.05, f32::MAX)
    } else { 1.0 };
    if any_portal && atlas.slots.is_empty() {
        for slot in 0..WARM_SLOTS { atlas.slots.push(spawn_slot(&mut commands, slot)); }
        pool.0.warm(&mut commands, materials, meshes, WARM_QUADS, PortalBodyPiece);
        pool.0.begin(|_| true);
    }

    let mut carries: Vec<Carry> = Vec::new();
    // What is drawn with what, for gathering each family before it is admitted.
    let mut attached_to = HashMap::<Entity, Vec<Entity>>::new();
    if any_portal && !atlas.slots.is_empty() {
        for (entity, with) in &families.drawn_with {
            attached_to.entry(with.0).or_default().push(entity);
        }
    }
    if any_portal && !atlas.slots.is_empty() {
        let transforms = camera_and_poses.p1();
        // Bodies follow physical occupancy before and during centre transit.
        for (visual, view, transit, reach) in &bodies {
            let Some(placement) = frames.of(visual) else {
                continue;
            };
            let all = by_room.in_room(Some(placement.room));
            let Some(links) = links_by_room.get(&Some(placement.room)) else { continue; };
            if links.is_empty() { continue; }
            let active_key = if reach.is_some() {
                transit.and_then(|transit| find_portal(all, transit.straddling))
                    .map(|portal| portal.aperture())
                    .and_then(|enter| links.iter().find(|link| link.enter == enter))
                    .map(|link| link.key)
            } else {
                let Some(geometry) = passages.as_deref() else { continue; };
                let domain = ae::CombatVolume::aabb(ae::Aabb::new(Vec2::ZERO, view.canonical_size * 0.5));
                let Ok(to_world) = view.material.at(view.pos) else { continue; };
                let Ok(parts) = geometry.body_pieces(ae::frame::thread::MaterialPrimitive {
                    domain: &domain, to_world }, view.body, Some(placement.room)) else { continue; };
                parts.iter().find(|part| part.is_carried())
                    .and_then(|part| part.path.first())
                    .and_then(|key| geometry.links_in(Some(placement.room)).iter().find(|link| link.key == *key))
                    .map(|link| link.enter)
                    .and_then(|enter| {
                        stepped_links_by_room.get(&Some(placement.room))?.iter().find(|link| link.enter == enter)
                    })
                    .map(|link| link.key)
            };
            let Ok((at, shown, aabb, sprite, prepared)) = families.placed.get(visual) else {
                continue;
            };
            if *shown == Visibility::Hidden {
                continue;
            }
            let reach = reach.map(|reach| reach.0);
            let budget = match reach {
                Some(_) => PieceBudget::SINGLE_HOP,
                None => passages.as_deref().map_or(PieceBudget::SINGLE_HOP, |passages| {
                    passages.budget_for(Some(view.body), Some(placement.room))
                }),
            };
            let spatial = has_spatial.then(|| families.spatial.get(visual).ok()).flatten();
            let (min, max) = if let Some((source, _)) = spatial {
                spatial_bounds(&placement.frame, source)
            } else {
                let bounds = current_bounds(sprite, prepared, aabb, images, assets.atlases.as_deref());
                bounds.map_or((view.pos - view.size * 0.5, view.pos + view.size * 0.5), |aabb| {
                    engine_bounds(&placement.frame, &aabb, &GlobalTransform::from(*at))
                })
            };
            // The whole family's picture, gathered before it is admitted: a
            // weapon drawn on its own can reach a mouth that the body and its
            // own picture do not.
            let family = gather_family(visual, &placement.frame, (min, max), has_spatial, &families, &attached_to,
                images, assets.atlases.as_deref(), &transforms);
            // ⛔ A PICTURE PAST ITS BODY GOES THROUGH TOO. A body whose
            // material is in no opening can still draw into one: Scout's
            // blade and the head of his lunge reached a wall pair's entry
            // while his box stood outside, and drew behind the entry, about
            // 210 px a frame (`check_portal_carry.py` slash, 2026-12-05). Its
            // family's picture goes through by the rule of every other
            // drawable, from the body's centre.
            let active_key = active_key.or_else(|| {
                if reach.is_some() {
                    return None;
                }
                picture_link(family.min, family.max, view.pos, links, false, budget)
            });
            let Some(link) = links.iter().find(|link| Some(link.key) == active_key) else { continue; };
            let Some(straddled) = all.iter().find(|portal| portal.aperture() == link.enter) else { continue; };
            carries.push(Carry {
                room: placement.room,
                frame: placement.frame,
                link: link.key,
                root: view.pos,
                reaching: false,
                budget,
                reach,
                drawable: visual,
                members: family.members,
                spatial: family.spatial,
                raster: family.raster,
                min: family.min,
                max: family.max,
                z: at.translation.z,
                traced: vec![(view.body, view.pos, straddled.channel)],
            });
        }
        // Every other drawable, by its own geometry.
        for (drawable, aabb, sprite, prepared, at, shown, reaches_from, owner) in &free {
            if *shown == Visibility::Hidden || !on_the_world(families.layers.get(drawable).ok()) {
                continue;
            }
            // The room's ground is never carried.
            let spatial = has_spatial.then(|| families.spatial.get(drawable).ok()).flatten();
            if at.translation.z <= crate::PORTAL_GROUND_TOP && spatial.is_none() {
                continue;
            }
            let Some(placement) = frames.of(drawable) else {
                continue;
            };
            let all = by_room.in_room(Some(placement.room));
            if all.is_empty() {
                continue;
            }
            let (min, max) = if let Some((source, _)) = spatial {
                spatial_bounds(&placement.frame, source)
            } else {
                let Some(aabb) = current_bounds(sprite, prepared, aabb, images, assets.atlases.as_deref()) else {
                    continue;
                };
                engine_bounds(&placement.frame, &aabb, &GlobalTransform::from(*at))
            };
            // It reaches out from its own centre, or from the point it says.
            let root = reaches_from.map_or_else(
                || {
                    let center = spatial.map_or(at.translation, |(source, _)| source.pose.translation());
                    ae::config::bevy_size_to_world(placement.frame.size, center.truncate())
                },
                |from| from.0,
            );
            let Some(links) = links_by_room.get(&Some(placement.room)) else { continue; };
            let budget = passages
                .as_deref()
                .map_or(PieceBudget::SINGLE_HOP, |passages| passages.budget_for(owner.map(|owner| owner.0), Some(placement.room)));
            let family = gather_family(drawable, &placement.frame, (min, max), has_spatial, &families, &attached_to,
                images, assets.atlases.as_deref(), &transforms);
            // The mouth it reaches first (a refused cut is carried by the
            // mouth the refusal names, so it is clipped there).
            let Some(link) = picture_link(family.min, family.max, root, links, reaches_from.is_some(), budget) else {
                continue;
            };
            let z = at.translation.z;
            carries.push(Carry {
                room: placement.room,
                frame: placement.frame,
                link,
                root,
                reaching: reaches_from.is_some(),
                budget,
                reach: None,
                drawable,
                members: family.members,
                spatial: family.spatial,
                raster: family.raster,
                min: family.min,
                max: family.max,
                z,
                traced: Vec::new(),
            });
        }
    }

    // Independent roots keep their source depth order within the exit band.
    carries.sort_unstable_by(|a, b| a.room.cmp(&b.room).then(a.z.total_cmp(&b.z))
        .then(a.drawable.cmp(&b.drawable)));
    let exit_depths = carries.chunk_by(|a, b| a.room == b.room).flat_map(|room| {
        let span = crate::PORTAL_EXIT_COPY_TOP - crate::PORTAL_EXIT_COPY_Z;
        let step = span / (room.len() + 1) as f32;
        (1..=room.len()).map(move |rank| crate::PORTAL_EXIT_COPY_Z + rank as f32 * step)
    });
    let requested: Vec<_> = carries.iter().map(|carry| {
        let span = (carry.max - carry.min).max_element().max(1.0) + 4.0 / density;
        let wanted = (span * density).ceil();
        let side = if carry.raster {
            (wanted.clamp(1.0, MAX_SIDE as f32) as u32).next_power_of_two().max(MIN_SIDE)
        } else {
            0
        };
        (span, side, wanted)
    }).collect();
    let mut sides = capture_plan(&requested.iter().map(|(_,side,_)| *side).collect::<Vec<_>>(), atlas.budget.max_texture_bytes);
    let existing: Vec<_> = atlas.slots.iter().map(|slot| slot.side).collect();
    let slots = assign_slots(&mut sides, &existing, atlas.budget.max_texture_bytes);
    atlas.load = PortalCarryLoad { families: carries.len(),
        reduced_resolution: sides.iter().zip(&requested).filter(|(side,(_,_,wanted))| **side > 0 && (**side as f32) < *wanted).count(),
        material_proxies: sides.iter().zip(&carries).filter(|(side, carry)| **side == 0 && carry.raster).count(), ..Default::default() };
    if atlas.load.material_proxies > 0 && !atlas.warned_fallback {
        bevy::log::warn!(families=atlas.load.material_proxies, "portal capture storage exhausted; draw admitted material proxies");
        atlas.warned_fallback = true;
    }
    // Each carry: its slot, its camera, its members' layers, its pieces.
    let mut used = vec![false; atlas.slots.len()];
    let fresh_quads_before = pool.0.made();
    let mut cameras = camera_and_poses.p0();
    for (carry_index, (carry, exit_z)) in carries.iter().zip(exit_depths).enumerate() {
        let span = requested[carry_index].0;
        let capture = if let Some(slot) = slots[carry_index] {
            if slot == atlas.slots.len() {
                atlas.slots.push(spawn_slot(&mut commands, slot));
                used.push(false);
            }
            used[slot] = true;
            let image = replace_target(&mut atlas.slots[slot], sides[carry_index], images, materials, &mut pool.0);
            Some((slot, image))
        } else { None };
        let Some(room_links) = links_by_room.get(&Some(carry.room)) else { continue; };
        let links = match carry.reach {
            Some(depth) => {
                let mut links: Vec<_> = room_links.iter().filter(|link| link.key == carry.link).copied().collect();
                if let Some(link) = links.first_mut() { link.depth = Some(depth); }
                std::borrow::Cow::Owned(links)
            }
            None => std::borrow::Cow::Borrowed(room_links.as_slice()),
        };
        let budget = carry.budget;
        let centre = (carry.min + carry.max) * 0.5;
        let half = Vec2::splat(span * 0.5);
        let render_centre = carry.frame.to_render(centre, 0.0);
        let layer = capture.as_ref().map(|(slot,_)| PrivateCameraLayer::PortalCarry.at(*slot));
        if let Some((slot,image)) = &capture {
            if let Ok((_, mut camera, mut transform, mut projection, mut target)) = cameras.carry.get_mut(atlas.slots[*slot].camera) {
                camera.is_active = true;
                *target = RenderTarget::Image(ImageRenderTarget::from(image.clone()));
                *transform = Transform::from_translation(render_centre);
                if let Projection::Orthographic(ortho) = &mut *projection {
                    ortho.scaling_mode = ScalingMode::Fixed { width: span, height: span };
                }
            } else { continue; }
        }
        // The pieces: the part of the camera's square that holds what is
        // carried, cut by the pairs it reaches. (The whole square reached
        // openings that nothing carried is near.)
        let (lo, hi) = (carry.min.max(centre - half), carry.max.min(centre + half));
        let size = (hi - lo).max(Vec2::splat(1.0));
        let middle = (lo + hi) * 0.5;
        // Texture coordinates of that part: the camera's square spans the
        // texture, its top (least engine y) at the texture's top.
        let uv = Vec4::new(
            (lo.x - (centre.x - half.x)) / span,
            (lo.y - (centre.y - half.y)) / span,
            (hi.x - (centre.x - half.x)) / span,
            (hi.y - (centre.y - half.y)) / span,
        );
        let proxy = carry.raster && capture.is_none();
        // Keep the mesh partition the same at all capture sizes.
        let (source_map, source_middle, source_size, canonical_proxy) = if proxy && carry.spatial.is_empty() {
            match bodies.get(carry.drawable) {
                Ok((_, view, _, None)) => match view.material.at(view.pos) {
                    Ok(map) => (map, Vec2::ZERO, view.canonical_size, true),
                    Err(_) => continue,
                },
                _ => (ae::frame::Sim2::IDENTITY, middle, size, false),
            }
        } else { (ae::frame::Sim2::IDENTITY, middle, size, false) };
        let domain = if canonical_proxy {
            ae::CombatVolume::aabb(ae::Aabb::new(Vec2::ZERO, source_size * 0.5))
        } else {
            ae::CombatVolume::convex(vec![lo, Vec2::new(hi.x,lo.y), hi, Vec2::new(lo.x,hi.y)])
        };
        let material = ae::frame::thread::MaterialPrimitive { domain: &domain, to_world: source_map };
        let first = links.iter().find(|link| link.key == carry.link).map(|link| link.key);
        let cut = if carry.reaching {
            partition_reaching(material, carry.root, &links, first, budget)
        } else {
            partition(material, carry.root, &links, first, budget)
        };
        // A cut the pairs refuse draws what is in front of the mouth it
        // reaches and nothing past it, as the strike that goes with it hits
        // there and nowhere past it. Drawn whole, a held javelin refused at
        // the hop limit showed its tip through the host.
        let Ok(cut) = ae::frame::thread::short_of_refusal(cut, material, &links) else { continue; };
        if cut.is_empty() { continue; }
        if let Some(spatial) = spatial_carries.as_deref_mut().filter(|_| !carry.spatial.is_empty()) {
            spatial.0.push(PortalSpatialFamily {
                frame: carry.frame,
                members: carry.spatial.clone(),
                pieces: cut.iter().map(|piece| PortalSpatialPiece {
                    map: piece.transform(),
                    planes: piece.active_bounds().iter()
                        .map(|plane| clip_plane_render(&carry.frame, plane.point, plane.inward))
                        .collect(),
                }).collect(),
            });
        }
        if !carry.raster {
            continue;
        }
        let through = cut.iter().any(VolumePiece::is_carried);
        let image = match &capture {
            Some((_,image)) => image.clone(),
            None => atlas.placeholder.get_or_insert_with(|| resources::placeholder(images)).clone(),
        };
        let uv = if proxy { Vec4::new(0.0,0.0,1.0,1.0) } else { uv };
        for piece in &cut {
            let bounds = piece.active_bounds();
            let planes: Vec<Vec4> = bounds.iter().map(|plane| clip_plane_render(&carry.frame, plane.point, plane.inward)).collect();
            let map = piece.transform();
            let copy = ambition_portal2d::copy_transform_of(&map);
            let Ok(mapped_middle) = map.point(source_middle) else { continue; };
            let (depth, order, name) = if piece.is_carried() {
                (exit_z, PortalCarryOrder::Exit(carry.drawable), "Portal carry piece (through)")
            } else {
                (carry.z, PortalCarryOrder::Entry(carry.drawable), "Portal carry piece (here)")
            };
            let base = Transform { translation: carry.frame.to_render(mapped_middle, depth),
                rotation: Quat::from_rotation_z(copy.rolled(0.0)), scale: Vec2::splat(copy.scale).extend(1.0) };
            let flip = copy.flip_x;
            let pose = clip_piece_transform(&base, Vec2::ZERO, source_size);
            pool.0.draw(
                &mut commands,
                materials,
                meshes,
                PortalClipMaterial::new(
                    uv,
                    Vec4::new(if flip { 1.0 } else { 0.0 }, 0.0, 0.0, 1.0),
                    Vec4::ONE,
                    image.clone(),
                ),
                pose,
                &planes,
                (PortalBodyPiece, order, ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(carry.room)),
                name,
            );
        }
        // A quad made this frame may not be drawn on it: the members stay on
        // the world too, whole, for that frame.
        let handoff = pool.0.made() > fresh_quads_before;
        for member in &carry.members {
            if carry.spatial.contains(member) {
                continue;
            }
            let own = families.layers.get(*member).ok().cloned();
            let own = own.as_ref();
            // A part drawn into an impostor, a parallax panel: not the world's.
            if !on_the_world(own) {
                continue;
            }
            let carry_layers = match (handoff, own, layer) {
                (true, Some(own), Some(layer)) => own.clone().with(layer),
                (true, None, Some(layer)) => RenderLayers::layer(0).with(layer),
                (true, Some(own), None) => own.clone(),
                (true, None, None) => RenderLayers::default(),
                (false, _, Some(layer)) => RenderLayers::from_layers(&[layer]),
                (false, _, None) => RenderLayers::none(),
            };
            match families.layers.get_mut(*member) {
                Ok(mut current) => *current = carry_layers.clone(),
                Err(_) => {
                    commands.entity(*member).insert(carry_layers.clone());
                }
            }
            commands
                .entity(*member)
                .insert((CarriedLayers { original: own.cloned(), carry: carry_layers }, PortalCarried));
            carried_now.push(*member);
        }
        for (body, at, straddling) in &carry.traced {
            bevy::log::debug!(
                target: "ambition_portal::piece_trace",
                "piece body={:?} at={:.1},{:.1} straddling={} bounds={:.0},{:.0}..{:.0},{:.0} span={:.0} drawn={:.0},{:.0}..{:.0},{:.0} {}",
                body,
                at.x,
                at.y,
                straddling.name(),
                carry.min.x,
                carry.min.y,
                carry.max.x,
                carry.max.y,
                span,
                lo.x,
                lo.y,
                hi.x,
                hi.y,
                match (handoff, through) {
                    (true, _) => "pieces made: the body shows whole",
                    (false, true) => "cut",
                    (false, false) => "near piece only: nothing has crossed",
                }
            );
        }
    }
    for (slot, taken) in used.iter().enumerate() {
        if !taken {
            retire_target(&mut atlas.slots[slot], images, materials, &mut pool.0);
            if let Ok((_, mut camera, _, _, mut target)) = cameras.carry.get_mut(atlas.slots[slot].camera) {
                camera.is_active = false;
                *target = RenderTarget::Image(ImageRenderTarget::from(Handle::<Image>::default()));
            }
        }
    }
    let keep = used.iter().rposition(|taken| *taken).map_or(WARM_SLOTS, |slot| (slot + 1).max(WARM_SLOTS));
    let keep = keep.min(atlas.slots.len());
    for slot in atlas.slots.drain(keep..) { commands.entity(slot.camera).despawn(); }
    atlas.load.texture_bytes = atlas.slots.iter().map(|slot| u64::from(slot.side).pow(2) * 4).sum();
    for entity in &families.were_carried {
        if !carried_now.contains(&entity) {
            commands.entity(entity).remove::<PortalCarried>();
        }
    }
    pool.0.end(&mut commands);
}

/// Prewarm the camera. Allocate its texture only when a family needs it.
fn spawn_slot(commands: &mut Commands, slot: usize) -> CarrySlot {
    let camera = commands.spawn((Camera2d, Camera {
        order: CARRY_CAMERA_ORDER - slot as isize, is_active: false,
        clear_color: ClearColorConfig::Custom(Color::NONE), ..default()
    }, bevy::render::view::Msaa::Off,
        RenderTarget::Image(ImageRenderTarget::from(Handle::<Image>::default())),
        RenderLayers::from_layers(&[PrivateCameraLayer::PortalCarry.at(slot)]),
        Projection::Orthographic(OrthographicProjection::default_2d()),
        PortalCarryCamera { slot }, Name::new(format!("Portal carry camera {slot}")))).id();
    CarrySlot { camera, image: None, side: 0 }
}

/// The carry's clipped quads, kept from frame to frame.
#[derive(Resource, Default)]
pub struct CarryQuadPool(pub(crate) ClipQuadPool);

#[cfg(test)]
mod tests;
