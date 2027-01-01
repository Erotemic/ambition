//! Named looks for a room's architecture.
//!
//! A room asks for a look with its `palette` level field. A look is
//! presentation only. It reads the room's blocks and draws over them;
//! collision does not change.
//!
//! Each quad of a look is a world-space window into one scene, so a pan of
//! the camera does not move the art on the architecture. The quad's ROLE
//! selects the layer:
//!
//! | role | quad | what it is for |
//! |---|---|---|
//! | backdrop | the room | what is behind the architecture |
//! | surface | one block | the architecture |
//! | underside | below one platform | what hangs from a platform |
//! | portal | around one door | what frames a door |
//! | overlay | the room | what floats in front of the architecture |
//!
//! Each look gives the roles its own meaning, in its own shader:
//!
//! | palette | look |
//! |---|---|
//! | `clean_corrupted` | One architecture in two states. The corrupted state is DERIVED from the same construction as the clean state, and a scalar field with a blocky front decides which state a point shows. |
//! | `debug_beautiful` | [`RoomBlueprintMaterial`]: the collision truth of the room, drawn as a drawing. A solid is a closed outline, a one-way platform has an open underside. |
//!
//! The architecture of the two-state look is published art: two terrain
//! skins, `hub_clean` and `hub_corrupt` (`terrain/two_state.py` in the sprite
//! renderer), which the room's terrain lays on the same blocks
//! (`ambition_render::rendering::terrain_skin`). [`RoomSkinMaterial`] shows
//! each skin on its side of the front; with no budget for the look, each skin
//! is a plain textured mesh and shows where the room's state is its own
//! ([`show_two_state_skins`]). So the room keeps its look with each shader
//! off, and comes with it on its first frame. [`RoomStateMaterial`] draws
//! what moves or is not a thing of the room: a blink wall's veil and the
//! overlay. The sky is authored parallax layers ([`RoomSkyMaterial`]).
//!
//! The front of the two-state look moves. The state of the room is a fact in
//! the save (`crate::room_look_state`: pure, balanced or corrupt), and
//! [`spread_room_states`] moves the front toward it, so a change of state
//! spreads across the room.
//!
//! A look also chooses the door of the room ([`RoomLook::door_art`]), with the
//! renderer's `EntityArt` seam.
//!
//! A device with no budget for a shader that fills the screen
//! ([`looks_are_in_budget`]) draws no look quad: its room is the skins.

use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, ColorMaterial, Material2d, Material2dPlugin, MeshMaterial2d},
};

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::{world_to_bevy, WORLD_Z_BLOCK};
use ambition_platformer2d_core::AabbExt;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, InRoomInstance, SessionScopeSet, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_persistence::save::AmbitionGameSave;
use ambition_persistence::settings::ResolvedVisualQuality;
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, LoadingZoneActivation, RoomSpec};
use ambition_render::rendering::label_layout::{
    StaticWorldLabel,
    WorldLabel, WorldLabelStyle,
};
use ambition_render::rendering::planar_mesh::{install_planar_material, PlanarUnitQuad, PreparedPlanarMesh};
use ambition_render::rendering::terrain_skin::{TerrainSkinMesh, SKIN_CHUNK};
use ambition_render::rendering::{
    BackdropSelectionSet, BlockVisual, EntityArt, EntityArtApplied, RoomVisualsPresented,
    LoadingZoneVisual, ParallaxLayerPlacementSet, ParallaxPanel, ParallaxPresentationSet, PresentedRoomParallax,
    RoomVisual, DOOR_SPRITE_ASPECT,
};
use ambition_sprite_sheet::game_assets::{EntitySprite, ParallaxLayerAsset, ParallaxTheme};

use crate::room_look_state::RoomLookState;

/// Above the parallax panels (`-18.0..=-15.0`), below the blocks.
const BACKDROP_Z: f32 = -14.5;
/// Behind the surfaces: ornament below a platform is not a place to stand.
const UNDERSIDE_Z: f32 = WORLD_Z_BLOCK + 0.1;
/// How far an underside reaches below its platform.
const UNDERSIDE_REACH: f32 = 230.0;
/// A block at most this tall is a platform, and gets an underside.
const PLATFORM_MAX_HEIGHT: f32 = 40.0;
/// Between the undersides and the surfaces, so a floor covers the foot of a
/// door frame. The door sprite is far above (`DOOR_Z`, over the scenery).
const PORTAL_Z: f32 = WORLD_Z_BLOCK + 0.15;
/// How far a portal quad reaches past its door's trigger box.
const PORTAL_PAD: f32 = 56.0;
/// Directly above the block sprite it replaces.
const SURFACE_Z: f32 = WORLD_Z_BLOCK + 0.2;
/// Above the surfaces, below climbables, water, doors and bodies.
const OVERLAY_Z: f32 = WORLD_Z_BLOCK + 3.0;
/// How far a surface quad reaches past its block, for art that grows past the
/// block edge.
const SURFACE_PAD: f32 = 16.0;
/// How far the backdrop reaches past the room, for a camera at the room edge.
const BACKDROP_PAD: f32 = 1200.0;

/// How fast the front of the two-state look moves when the state of the room
/// changes, in world px per second. The hub is about 2400 px across its front,
/// so a change of state spreads across it in about four seconds.
const SPREAD_SPEED: f32 = 620.0;
/// How far past the last corner of the room the front goes for a state that
/// fills the room. The shader's front is ragged by about this much: its
/// wobble, its wisps, and the depth at which its largest blocks start.
const SPREAD_MARGIN: f32 = 640.0;

const ROLE_BACKDROP: f32 = 0.0;
const ROLE_SURFACE: f32 = 1.0;
const ROLE_OVERLAY: f32 = 2.0;
const ROLE_UNDERSIDE: f32 = 3.0;
const ROLE_PORTAL: f32 = 4.0;

/// The plane distances between which the front is unsettled: past them the
/// overlay draws nothing (`look_is_settled`). The same numbers as
/// `LOOK_SURELY_CLEAN` and `LOOK_SURELY_CORRUPT` in `room_look_common.wgsl`;
/// `the_band_bounds_are_the_shaders` reads both.
const LOOK_SURELY_CLEAN: f32 = -560.0;
const LOOK_SURELY_CORRUPT: f32 = 740.0;
/// How far past the band the overlay's mesh reaches, so a pixel whose centre
/// is in the band is never left out by the rasterizer.
const BAND_MARGIN: f32 = 2.0;

/// The block kinds a look draws, as the shader reads them.
const KIND_SOLID: f32 = 0.0;
const KIND_ONE_WAY: f32 = 1.0;
const KIND_BLINK_SOFT: f32 = 2.0;
const KIND_BLINK_HARD: f32 = 3.0;

/// Text on the pale side of the two-state look: ink, with a paper halo so that
/// a sign that crosses the front stays readable.
const INK_TEXT: Color = Color::srgba(0.165, 0.140, 0.250, 0.96);
const INK_HALO: Color = Color::srgba(0.965, 0.945, 0.900, 0.80);

/// What the looks' shaders share (`ambition_content::room_look`).
const ROOM_LOOK_LIBRARY: &str = "embedded://ambition_content/presentation/shaders/room_look_common.wgsl";

/// One named look: a material whose shader draws every role.
///
/// All positions are in engine world coordinates (y down), which is where the
/// shaders do their work.
pub trait RoomLook: Material2d {
    /// The `palette` level-field value that asks for this look.
    const PALETTE: &'static str;

    /// Whether the terrain of this look (its solid and one-way blocks, and
    /// their door frames) is the room's terrain skins and not drawn by this
    /// material.
    const TERRAIN_IS_SKINS: bool = false;

    /// Whether the sky of this look is authored parallax layers
    /// ([`RoomSkyMaterial`]) and not drawn by this material.
    const SKY_IS_AUTHORED_LAYERS: bool = false;

    /// Whether this look has a moving front, which a [`FrontField`] draws.
    const HAS_FRONT: bool = false;

    /// One window into the look's scene.
    ///
    /// - `piece`: what this quad draws, `min.x, min.y, size.x, size.y`.
    /// - `room`: `x, y` = the room size, `z` = the role. `w` = the block kind
    ///   for a surface or an underside, and the width of the door sprite as
    ///   a fraction of its height for a portal, whose `piece` is the trigger
    ///   box of the door.
    /// - `front`: a point on the room's front (`x, y`) and its normal
    ///   (`z, w`).
    ///
    /// `field`: the room's front drawn one texel a cell ([`FrontField`]),
    /// which a look with a front reads in place of working it out at each
    /// pixel. [`FrontField::none`] has no cells, and the shader works it out.
    fn window(piece: Vec4, room: Vec4, front: Vec4, field: &FrontField) -> Self;

    /// The door this look gives to a door at `at` in `world`, while the
    /// front of the room has gone `advance` px into its clean side.
    fn door_art(world: &ae::World, at: ae::Vec2, advance: f32) -> EntitySprite;
}

/// One architecture in two states: clean and corrupted.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct RoomStateMaterial {
    #[uniform(0)]
    pub piece: Vec4,
    #[uniform(0)]
    pub room: Vec4,
    /// The normal points into the corrupted side.
    #[uniform(0)]
    pub front: Vec4,
    /// The grid of `field` ([`FrontField::grid`]).
    #[uniform(0)]
    pub grid: Vec4,
    #[texture(4)]
    pub field: Handle<Image>,
}

/// The corrupted sky of the two-state look, over the clean one.
///
/// The sky is authored: two parallax themes of four layers each
/// (`ParallaxTheme::new("hub_clean")`, `ParallaxTheme::new("hub_corrupt")`), made by the
/// parallax renderer (`room_look_sky.py`). A room with the look names
/// `hub_clean` as its `parallax_theme`, and the parallax system draws it.
/// This material is one quad over that: it lays the layers of `hub_corrupt`
/// where the air of the room is corrupted, and the fog between the sky and
/// the play. Its shader draws no art.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct RoomSkyMaterial {
    /// `x, y` = the room size.
    #[uniform(0)]
    pub room: Vec4,
    /// A point on the room's front (`x, y`) and its normal (`z, w`), which
    /// points into the corrupted side.
    #[uniform(1)]
    pub front: Vec4,
    /// The fog ([`RoomLookDepth::uniform`]).
    #[uniform(2)]
    pub depth: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub sky: Handle<Image>,
    #[texture(5)]
    pub far: Handle<Image>,
    #[texture(6)]
    pub near: Handle<Image>,
    #[texture(7)]
    pub atmosphere: Handle<Image>,
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for RoomSkyMaterial {}

impl Material2d for RoomSkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/room_sky.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// One terrain skin of a two-state room, shown on its side of the front.
///
/// The skins are published art: `ParallaxTheme::new("hub_clean")` and
/// `ParallaxTheme::new("hub_corrupt")` (`terrain/two_state.py` in the sprite
/// renderer), laid on the same blocks by the room's terrain. This material is
/// one mesh of a skin: it shows the skin where the room is in the skin's
/// state, and adds what the front does to the stone near it. Its shader
/// (`room_skin.wgsl`) draws no art.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct RoomSkinMaterial {
    /// `x, y` = the room size; `z` = 1 for the corrupted skin, 0 for the
    /// clean one.
    #[uniform(0)]
    pub room: Vec4,
    /// A point on the room's front (`x, y`) and its normal (`z, w`), which
    /// points into the corrupted side.
    #[uniform(1)]
    pub front: Vec4,
    #[texture(2)]
    #[sampler(3)]
    pub skin: Handle<Image>,
    /// The grid of `field` ([`FrontField::grid`]).
    #[uniform(4)]
    pub grid: Vec4,
    #[texture(5)]
    pub field: Handle<Image>,
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for RoomSkinMaterial {}

impl Material2d for RoomSkinMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/room_skin.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// A mesh of a skin of a two-state room: the room it is of, and the plain
/// material its terrain made for it, which it shows with no budget for the
/// look.
#[derive(Component, Clone, Debug)]
struct TwoStateSkin {
    room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    plain: Handle<ColorMaterial>,
}

/// Show each skin of each two-state room where the room is in its state.
///
/// In budget, a mesh of a skin draws with [`RoomSkinMaterial`], which follows
/// the moving front. Out of budget it is the plain textured mesh its terrain
/// made, and a square of the room ([`TerrainSkinMesh::centre`]) shows the skin
/// of the side of the front it is on: a room that is all one state shows that
/// skin, with no shader.
fn show_two_state_skins(
    mut commands: Commands,
    quality: Option<Res<ResolvedVisualQuality>>,
    save: Option<Res<AmbitionGameSave>>,
    rooms: LiveRoomSpecs,
    spreads: Query<(&InRoomInstance, &RoomLookSpread)>,
    terrains: Query<&InRoomInstance>,
    mut meshes: Query<(
        Entity,
        &TerrainSkinMesh,
        &ChildOf,
        &mut Visibility,
        Option<&PreparedPlanarMesh<ColorMaterial>>,
        Option<&PreparedPlanarMesh<RoomSkinMaterial>>,
        Option<&TwoStateSkin>,
    )>,
    plain: Res<Assets<ColorMaterial>>,
    mut skins: ResMut<Assets<RoomSkinMaterial>>,
    fields: Res<FrontFields>,
) {
    let in_budget = draws_looks(quality.as_deref());
    for (entity, mesh, parent, mut visibility, colour, shaded, two) in &mut meshes {
        let corrupt = match mesh.theme.key() {
            "hub_clean" => false,
            "hub_corrupt" => true,
            _ => continue,
        };
        let Ok(stamp) = terrains.get(parent.parent()) else {
            continue;
        };
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else {
            continue;
        };
        let spec = rooms.rooms().spec(definition);
        if !asks_for::<RoomStateMaterial>(spec) {
            continue;
        }
        let world = &spec.world;
        let advance = advance_of(&spreads, stamp, spec, save.as_deref());
        let shown = if in_budget {
            match (colour, shaded) {
                (Some(colour), _) => {
                    let Some(texture) = plain.get(&colour.material).and_then(|material| material.texture.clone()) else {
                        continue;
                    };
                    let field = fields.of(stamp.0);
                    let material = skins.add(RoomSkinMaterial {
                        room: Vec4::new(world.size.x, world.size.y, if corrupt { 1.0 } else { 0.0 }, 0.0),
                        front: room_front(world, advance),
                        skin: texture,
                        grid: field.grid,
                        field: field.image,
                    });
                    commands
                        .entity(entity)
                        .try_remove::<PreparedPlanarMesh<ColorMaterial>>()
                        .try_insert((
                            PreparedPlanarMesh { mesh: colour.mesh.clone(), material },
                            TwoStateSkin { room: stamp.0, plain: colour.material.clone() },
                        ));
                }
                (None, Some(shaded)) => {
                    // A picture of the skin that is another handle now (a
                    // reload) is the one the skin shows.
                    let wanted = two.and_then(|two| plain.get(&two.plain)).and_then(|material| material.texture.clone());
                    if let Some(wanted) = wanted {
                        if skins.get(&shaded.material).is_some_and(|material| material.skin != wanted) {
                            if let Some(mut material) = skins.get_mut(&shaded.material) {
                                material.skin = wanted;
                            }
                        }
                    }
                    // A skin shaded before its room's field was made, or
                    // since the field was made again, reads the field now.
                    let field = fields.of(stamp.0);
                    if skins.get(&shaded.material).is_some_and(|material| material.field != field.image) {
                        if let Some(mut material) = skins.get_mut(&shaded.material) {
                            material.grid = field.grid;
                            material.field = field.image;
                        }
                    }
                }
                (None, None) => {}
            }
            skin_can_show(world, mesh.centre, advance, corrupt)
        } else {
            if let (Some(shaded), Some(two)) = (shaded, two) {
                commands
                    .entity(entity)
                    .try_remove::<(PreparedPlanarMesh<RoomSkinMaterial>, TwoStateSkin)>()
                    .try_insert(PreparedPlanarMesh { mesh: shaded.mesh.clone(), material: two.plain.clone() });
            }
            (behind_front(world, ae::Vec2::new(mesh.centre.x, mesh.centre.y), advance) > 0.0) == corrupt
        };
        let wanted = if shown { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

/// Whether a skin of one state shows at a point of its square of the room, in
/// budget. Away from the front its shader draws nothing on the side of the
/// other state, so a square that is all there needs no draw.
fn skin_can_show(world: &ae::World, centre: Vec2, advance: f32, corrupt: bool) -> bool {
    let front = room_front(world, advance);
    let normal = Vec2::new(front.z, front.w);
    let plane = (centre - Vec2::new(front.x, front.y)).dot(normal);
    // A quad belongs to the square of its middle, and it can reach out of it
    // by half of its size: no skin quad is larger than half of a square.
    let reach = SKIN_CHUNK * 0.75 * normal.abs().element_sum();
    if corrupt {
        plane + reach >= LOOK_SURELY_CLEAN
    } else {
        plane - reach <= LOOK_SURELY_CORRUPT
    }
}

/// Out of budget the sky is the flat backdrop of the room's theme
/// (`ParallaxLayerAsset::Flat`), one picture fixed to the view. A two-state
/// room shows the flat backdrop of the state the middle of the view is in, so
/// the sky changes with the room on a tier with no shader too.
fn show_two_state_backdrop(
    backdrops: Query<(&InRoomInstance, &PresentedRoomParallax)>,
    save: Option<Res<AmbitionGameSave>>,
    rooms: LiveRoomSpecs,
    spreads: Query<(&InRoomInstance, &RoomLookSpread)>,
    mut panels: Query<(&InRoomInstance, &Transform, &mut ParallaxPanel)>,
) {
    let clean_theme = ParallaxTheme::new("hub_clean");
    let corrupt_theme = ParallaxTheme::new("hub_corrupt");
    for (stamp, transform, mut panel) in &mut panels {
        let Some((_, backdrop)) = backdrops.iter().find(|(room, _)| *room == stamp) else {
            continue;
        };
        if !backdrop.is_stationary() { continue; }
        let Some((clean, corrupted)) = ParallaxLayerAsset::ALL.iter().find_map(|&slot| {
            let clean = backdrop.image(clean_theme, slot)?;
            let corrupted = backdrop.image(corrupt_theme, slot)?;
            (panel.image == *clean || panel.image == *corrupted).then_some((clean, corrupted))
        }) else { continue; };
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else {
            continue;
        };
        let spec = rooms.rooms().spec(definition);
        let world = &spec.world;
        let advance = advance_of(&spreads, stamp, spec, save.as_deref());
        // The panel is over the camera; the room is drawn centred on the origin, y up.
        let at = ae::Vec2::new(transform.translation.x + world.size.x * 0.5, world.size.y * 0.5 - transform.translation.y);
        let wanted = if behind_front(world, at, advance) > 0.0 { corrupted } else { clean };
        if panel.image != *wanted {
            panel.image = wanted.clone();
        }
    }
}

/// How far behind the play the sky of the two-state look is drawn.
///
/// The play is sharp and clear. The sky is behind it, and it reads so when it
/// is a little out of focus and has fog in front of it. The blur is in the
/// art (`BLUR` in the parallax renderer's `room_look_sky.py`: change it there
/// and regenerate). The fog is drawn over the sky, and these are its numbers,
/// to tune by eye: the developer inspector shows them (`ambition_app::dev`),
/// `capture_scene --look-depth` photographs them, and each change is drawn in
/// the next frame.
#[derive(Resource, Reflect, Debug, Clone, Copy, PartialEq)]
#[reflect(Resource)]
pub struct RoomLookDepth {
    /// How much fog is in front of the sky, from 0 (none) to 1.
    pub fog: f32,
    /// How much the fog is in patches, from 0 (even) to 1.
    pub fog_patches: f32,
}

impl Default for RoomLookDepth {
    fn default() -> Self {
        Self { fog: 0.14, fog_patches: 0.5 }
    }
}

impl RoomLookDepth {
    /// The numbers as the shader reads them (`depth` in `room_sky.wgsl`).
    pub fn uniform(&self) -> Vec4 {
        Vec4::new(self.fog.clamp(0.0, 1.0), self.fog_patches.clamp(0.0, 1.0), 0.0, 0.0)
    }
}

/// Tell the sky of each two-state room how much fog is in front of it: when
/// the numbers change, and when a sky comes.
fn apply_look_depth(
    depth: Res<RoomLookDepth>,
    new_quads: Query<(), Added<PreparedPlanarMesh<RoomSkyMaterial>>>,
    quads: Query<&PreparedPlanarMesh<RoomSkyMaterial>>,
    mut materials: ResMut<Assets<RoomSkyMaterial>>,
) {
    if !depth.is_changed() && new_quads.is_empty() {
        return;
    }
    let wanted = depth.uniform();
    for quad in &quads {
        // Read first: a write marks the material for the renderer again.
        if materials.get(&quad.material).is_some_and(|material| material.depth != wanted) {
            if let Some(mut material) = materials.get_mut(&quad.material) {
                material.depth = wanted;
            }
        }
    }
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for RoomStateMaterial {}

impl Material2d for RoomStateMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/room_state.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

impl RoomLook for RoomStateMaterial {
    const PALETTE: &'static str = "clean_corrupted";
    const TERRAIN_IS_SKINS: bool = true;
    const SKY_IS_AUTHORED_LAYERS: bool = true;
    const HAS_FRONT: bool = true;

    fn window(piece: Vec4, room: Vec4, front: Vec4, field: &FrontField) -> Self {
        Self { piece, room, front, grid: field.grid, field: field.image.clone() }
    }

    fn door_art(world: &ae::World, at: ae::Vec2, advance: f32) -> EntitySprite {
        if behind_front(world, at, advance) > 0.0 {
            EntitySprite::DoorVoxel
        } else {
            EntitySprite::DoorStone
        }
    }
}

/// The collision truth of a room, drawn as a drawing.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct RoomBlueprintMaterial {
    #[uniform(0)]
    pub piece: Vec4,
    #[uniform(1)]
    pub room: Vec4,
    /// This look has one state. The front is not read.
    #[uniform(2)]
    pub front: Vec4,
}

#[cfg(feature = "card_view")]
impl ambition_render::rendering::card_view::CardMaterialSource for RoomBlueprintMaterial {}

impl Material2d for RoomBlueprintMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/room_blueprint.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

impl RoomLook for RoomBlueprintMaterial {
    const PALETTE: &'static str = "debug_beautiful";

    fn window(piece: Vec4, room: Vec4, front: Vec4, _field: &FrontField) -> Self {
        Self { piece, room, front }
    }

    fn door_art(_world: &ae::World, _at: ae::Vec2, _advance: f32) -> EntitySprite {
        EntitySprite::DoorBlueprint
    }
}

/// A two-state room's front, drawn one texel a 16 px cell each frame by a
/// camera of its own (`room_front_field.wgsl`), so the skins and the overlay
/// read a cell's claim in place of working it out at each pixel: three to
/// five times a pixel near the front, which made the hub the most expensive
/// room on a phone (F46). The picture is the same: `look_claim` is constant
/// on the 16 px grid.
#[derive(Clone, Debug)]
pub struct FrontField {
    pub image: Handle<Image>,
    /// `x, y` = the field's first cell in the room's world px (the room's
    /// corner less [`BACKDROP_PAD`]); `z, w` = its size in cells. No cells:
    /// the shader works the front out itself.
    pub grid: Vec4,
}

impl FrontField {
    /// No field: the shaders work the front out at each pixel.
    pub fn none() -> Self {
        Self { image: Handle::default(), grid: Vec4::ZERO }
    }
}

/// `AMBITION_ROOM_FRONT_FIELD=off` makes no field: each pixel works its front
/// out, as before the field. For an A/B of what the field buys on a device
/// (`scripts/measure/profile_android.sh --launch-env AMBITION_ROOM_FRONT_FIELD=off`).
fn front_fields_are_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("AMBITION_ROOM_FRONT_FIELD").as_deref() != Ok("off"))
}

/// The cell of the field, as `LOOK_FIELD_CELL` in `room_look_common.wgsl`.
const FRONT_FIELD_CELL: f32 = 16.0;
/// Each field draws before every camera that reads it.
const FRONT_FIELD_CAMERA_ORDER: isize = -100_100;
/// Where the fields' quads stand: far from any world, a field apart.
const FRONT_FIELD_AT: Vec2 = Vec2::new(-400_000.0, -400_000.0);
const FRONT_FIELD_SPACING: f32 = 20_000.0;

/// Draws one room's front into its field: one quad, one texel a cell.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct RoomFrontFieldMaterial {
    /// `x, y` = the quad's middle in world space; `z, w` = the field's size in
    /// cells.
    #[uniform(0)]
    pub quad: Vec4,
    /// `x, y` = the field's first cell in the room's world px.
    #[uniform(1)]
    pub origin: Vec4,
    #[uniform(2)]
    pub front: Vec4,
}

impl Material2d for RoomFrontFieldMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_content/presentation/shaders/room_front_field.wgsl".into()
    }
}

/// The front field of each live two-state room, and what draws it.
#[derive(Resource, Default)]
struct FrontFields(std::collections::HashMap<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, PresentedFrontField>);

struct PresentedFrontField {
    /// Which place far from the worlds its quad stands in.
    slot: usize,
    field: FrontField,
    material: Handle<RoomFrontFieldMaterial>,
    camera: Entity,
    quad: Entity,
}

impl FrontFields {
    fn of(&self, room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance) -> FrontField {
        self.0.get(&room).map_or_else(FrontField::none, |presented| presented.field.clone())
    }
}

/// Make the front field of `room` (`world`, front `front`): its target, its
/// camera and its quad. Neither is stamped with the room: the field is no
/// visual of the room, and the room layers would move it onto a camera that
/// draws the world. [`retire_front_fields`] takes it away with the room's
/// look.
#[allow(clippy::too_many_arguments)]
fn make_front_field(
    commands: &mut Commands,
    scope: SessionSpawnScope,
    images: &mut Assets<Image>,
    materials: &mut Assets<RoomFrontFieldMaterial>,
    quad: &Handle<Mesh>,
    slot: usize,
    world: &ae::World,
    front: Vec4,
) -> PresentedFrontField {
    use bevy::camera::visibility::RenderLayers;
    use bevy::render::render_resource::TextureFormat;
    let pad = (BACKDROP_PAD / FRONT_FIELD_CELL).ceil() * FRONT_FIELD_CELL;
    let cells = UVec2::new(
        ((world.size.x + pad * 2.0) / FRONT_FIELD_CELL).ceil() as u32,
        ((world.size.y + pad * 2.0) / FRONT_FIELD_CELL).ceil() as u32,
    );
    // sRGB, as the impostor atlas: the camera blends in linear light and the
    // reader rounds what it reads back.
    let image = images.add(Image::new_target_texture(cells.x, cells.y, TextureFormat::Rgba8UnormSrgb, None));
    let at = FRONT_FIELD_AT + Vec2::new(slot as f32 * FRONT_FIELD_SPACING, 0.0);
    let material = materials.add(RoomFrontFieldMaterial {
        quad: Vec4::new(at.x, at.y, cells.x as f32, cells.y as f32),
        origin: Vec4::new(-pad, -pad, 0.0, 0.0),
        front,
    });
    let layer = RenderLayers::layer(ambition_platformer2d_shared_tangle::camera_layers::ROOM_FRONT_FIELD_LAYER);
    let camera = commands
        .spawn_session_scoped(
            scope,
            (
                Name::new("room front field camera"),
                ambition_render::rendering::WORLD_COMPOSITING,
                Camera2d,
                Camera { order: FRONT_FIELD_CAMERA_ORDER, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
                // One texel a cell.
                Projection::Orthographic(OrthographicProjection { scale: FRONT_FIELD_CELL, ..OrthographicProjection::default_2d() }),
                bevy::render::view::Msaa::Off,
                bevy::camera::RenderTarget::Image(bevy::camera::ImageRenderTarget::from(image.clone())),
                layer.clone(),
                Transform::from_translation(at.extend(100.0)),
                PresentedRoomLook,
            ),
        )
        .id();
    let quad = commands
        .spawn_session_scoped(
            scope,
            (
                Name::new("room front field"),
                Mesh2d(quad.clone()),
                MeshMaterial2d(material.clone()),
                Transform::from_translation(at.extend(0.0))
                    .with_scale(Vec3::new(cells.x as f32 * FRONT_FIELD_CELL, cells.y as f32 * FRONT_FIELD_CELL, 1.0)),
                layer,
                PresentedRoomLook,
            ),
        )
        .id();
    PresentedFrontField {
        slot,
        field: FrontField { image, grid: Vec4::new(-pad, -pad, cells.x as f32, cells.y as f32) },
        material,
        camera,
        quad,
    }
}

/// Take away the field of each room whose look is gone: the room left, the
/// look went out of budget, or the session ended.
fn retire_front_fields(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    presented: Query<&InRoomInstance, With<PresentedRoomLook>>,
    mut fields: ResMut<FrontFields>,
) {
    if fields.0.is_empty() {
        return;
    }
    fields.0.retain(|room, field| {
        let kept = rooms.live_rooms().any(|(live, _)| live == *room) && presented.iter().any(|stamp| stamp.0 == *room);
        if !kept {
            commands.entity(field.camera).try_despawn();
            commands.entity(field.quad).try_despawn();
        }
        kept
    });
}

#[derive(Resource, Default)]
struct RoomLookInstalled;

/// Where the front of a two-state room is now: how far it has gone into the
/// clean side from the centre of the room, in world px. Negative is into the
/// corrupted side. One for each live room with a look, on an entity of its
/// own; a look with one state does not read it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
struct RoomLookSpread {
    advance: f32,
}

/// Marks each entity of a spawned look. It is stamped with the room, so it
/// leaves with the room, and the look is spawned again on a replay. A live
/// room with no such entity has no look.
#[derive(Component)]
struct PresentedRoomLook;

/// Whether this device draws a room look.
///
/// A look is a shader that fills the screen, two times. The quality budget
/// says if a device draws such shaders (the Potato tier does not), and the
/// screen filter reads the same number.
fn looks_are_in_budget(quality: Option<Res<ResolvedVisualQuality>>) -> bool {
    draws_looks(quality.as_deref())
}

/// [`looks_are_in_budget`], for a system that runs in each budget.
fn draws_looks(quality: Option<&ResolvedVisualQuality>) -> bool {
    quality.is_none_or(|quality| quality.budget.shaders.draws_screen_shaders())
}

/// Take each look away when the budget for it goes. The block sprites below
/// are then the room.
///
/// A look also dresses things that are not its own: a door's art and a sign's
/// ink. Those are undressed by the systems that dress them ([`dress_doors`],
/// [`ink_labels_on_the_clean_side`]), which run in each budget for that
/// reason. With them gated on the budget, a room that was presented when the
/// tier changed kept its look's doors and its inked signs over plain blocks.
fn retire_looks_out_of_budget(
    mut commands: Commands,
    pieces: Query<Entity, With<PresentedRoomLook>>,
) {
    for piece in &pieces {
        commands.entity(piece).try_despawn();
    }
}

/// The overlay's quad of a look with a front, cut to the front's unsettled
/// band: the room and its pad (`BACKDROP_PAD`) where the plane distance is in
/// `LOOK_SURELY_CLEAN..=LOOK_SURELY_CORRUPT`, with `BAND_MARGIN`. The overlay
/// shader returns nothing outside the band, so the cut draws the same picture
/// with fewer fragments, and none in a room whose front is out of it, where
/// the full quad blended a transparent room-sized layer each frame (F46 cut
/// 3). `None` when the band misses the quad. Vertices are local to the room's
/// centre, in Bevy's axes (y up), as a fan of the convex polygon.
fn overlay_band(world: &ae::World, front: Vec4) -> Option<Vec<[f32; 3]>> {
    let (w, h) = (world.size.x, world.size.y);
    let pad = BACKDROP_PAD;
    let mut polygon = vec![
        Vec2::new(-pad, -pad),
        Vec2::new(w + pad, -pad),
        Vec2::new(w + pad, h + pad),
        Vec2::new(-pad, h + pad),
    ];
    let at = Vec2::new(front.x, front.y);
    let normal = Vec2::new(front.z, front.w);
    let plane = |p: Vec2| (p - at).dot(normal);
    // Keep `plane >= lo`, then `plane <= hi` (Sutherland-Hodgman, one edge each).
    for (sign, bound) in [(1.0, LOOK_SURELY_CLEAN - BAND_MARGIN), (-1.0, -(LOOK_SURELY_CORRUPT + BAND_MARGIN))] {
        let inside = |p: Vec2| sign * plane(p) >= bound;
        let mut kept = Vec::with_capacity(polygon.len() + 2);
        for (i, &a) in polygon.iter().enumerate() {
            let b = polygon[(i + 1) % polygon.len()];
            if inside(a) {
                kept.push(a);
            }
            if inside(a) != inside(b) {
                let (da, db) = (sign * plane(a) - bound, sign * plane(b) - bound);
                kept.push(a + (b - a) * (da / (da - db)));
            }
        }
        polygon = kept;
        if polygon.len() < 3 {
            return None;
        }
    }
    let local = |p: Vec2| [p.x - w * 0.5, h * 0.5 - p.y, 0.0];
    let mut fan = Vec::with_capacity((polygon.len() - 2) * 3);
    for i in 1..polygon.len() - 1 {
        fan.extend([local(polygon[0]), local(polygon[i]), local(polygon[i + 1])]);
    }
    Some(fan)
}

/// The mesh of an overlay band: its triangles, with the normal and the UVs a
/// 2D mesh pipeline expects (the overlay shader reads the world position only).
fn overlay_band_mesh(vertices: Vec<[f32; 3]>) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let count = vertices.len();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
    mesh.insert_indices(Indices::U32((0..count as u32).collect()));
    mesh
}

/// The overlay quad of a look with a front: its mesh is [`overlay_band`],
/// remade when the front moves.
#[derive(Component)]
struct RoomLookOverlay;

/// Every system of the looks. They run while a live room asks for a look, and
/// on the first frame after none does, so the last pass sees the look's room
/// gone; in another game's rooms (Mary-O's, Sanic's) they sleep.
#[derive(bevy::ecs::schedule::SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct RoomLookSet;

fn a_live_room_has_a_look_or_did() -> impl FnMut(LiveRoomSpecs) -> bool + Clone {
    let mut had_one = false;
    move |rooms: LiveRoomSpecs| {
        let has_one = rooms.live_rooms().any(|(_, definition)| {
            let spec = rooms.rooms().spec(definition);
            asks_for::<RoomStateMaterial>(spec) || asks_for::<RoomBlueprintMaterial>(spec)
        });
        let run = has_one || had_one;
        had_one = has_one;
        run
    }
}

/// Install the looks and their per-room spawners. Idempotent.
pub fn install(app: &mut App) {
    if app.world().contains_resource::<RoomLookInstalled>() {
        return;
    }
    // `content_asset!` needs the asset registries.
    if app
        .world()
        .get_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
        .is_none()
    {
        return;
    }
    app.insert_resource(RoomLookInstalled);
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/room_state.wgsl");
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/room_skin.wgsl");
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/room_sky.wgsl");
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/room_blueprint.wgsl");
    ambition_platformer2d::content_asset!(app, "src/presentation/shaders/room_front_field.wgsl");
    // `ambition_content::room_look`: what the looks share. A composition with
    // no shader assets draws no look to import it.
    if app.world().contains_resource::<Assets<bevy::shader::Shader>>() {
        ambition_platformer2d::content_asset!(app, "src/presentation/shaders/room_look_common.wgsl");
        // A library is imported, never named by a material, so a held handle
        // keeps it loaded (as `load_shader_library!` does).
        let library: Handle<bevy::shader::Shader> =
            app.world().resource::<AssetServer>().load(ROOM_LOOK_LIBRARY);
        core::mem::forget(library);
    }
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        install_planar_material::<RoomSkinMaterial>(app);
        #[cfg(feature = "card_view")]
        {
            ambition_render::rendering::card_view::install_card_mesh_material::<RoomSkinMaterial>(app);
            ambition_render::rendering::card_view::install_card_mesh_material::<RoomBlueprintMaterial>(app);
            ambition_render::rendering::card_view::install_card_mesh_material::<RoomStateMaterial>(app);
            ambition_render::rendering::card_view::install_card_mesh_material::<RoomSkyMaterial>(app);
        }
        install_planar_material::<RoomSkyMaterial>(app);
        ambition_render::rendering::planar_mesh::sleep_until_painted::<RoomFrontFieldMaterial>(app, |app| {
            app.add_plugins(Material2dPlugin::<RoomFrontFieldMaterial>::default());
        });
    }
    app.init_resource::<FrontFields>();
    app.add_systems(
        Update,
        retire_front_fields
            .in_set(RoomLookSet)
            .after(present_room_look::<RoomStateMaterial>),
    );
    app.configure_sets(Update, RoomLookSet.run_if(a_live_room_has_a_look_or_did()));
    // In each budget: out of budget it gives each skin its plain mesh back.
    app.add_systems(
        Update,
        show_two_state_skins
            .in_set(RoomLookSet)
            // The room's front field is made with its look.
            .after(present_room_look::<RoomStateMaterial>)
            .run_if(resource_exists::<Assets<ColorMaterial>>)
            .run_if(resource_exists::<Assets<RoomSkinMaterial>>),
    );
    app.add_systems(
        Update,
        show_two_state_backdrop
            .in_set(RoomLookSet)
            .in_set(ParallaxPresentationSet)
            .after(ParallaxLayerPlacementSet),
    );
    app.add_systems(
        Update,
        sync_room_look_sky
            .in_set(RoomLookSet)
            .after(BackdropSelectionSet)
            .after(present_room_look::<RoomStateMaterial>)
            .run_if(resource_exists::<Assets<RoomSkyMaterial>>),
    );
    install_look::<RoomStateMaterial>(app);
    install_look::<RoomBlueprintMaterial>(app);
    app.init_resource::<RoomLookDepth>()
        .register_type::<RoomLookDepth>()
        .add_systems(
            Update,
            apply_look_depth
                .in_set(RoomLookSet)
                .run_if(resource_exists::<Assets<RoomSkyMaterial>>),
        );
    app.add_systems(
        Update,
        (
            (
                spread_room_states.run_if(looks_are_in_budget),
                // In each budget: out of budget it gives each sign its own
                // colours back.
                ink_labels_on_the_clean_side
                    .after(ambition_render::rendering::WorldLabelCopySet)
                    .before(ambition_render::rendering::WorldLabelPlacementSet),
            )
                .chain()
                .run_if(resource_exists::<Assets<RoomStateMaterial>>),
            retire_looks_out_of_budget.run_if(not(looks_are_in_budget)),
        )
            .in_set(RoomLookSet),
    );
}

fn install_look<M: RoomLook>(app: &mut App)
where
    M::Data: PartialEq + Eq + std::hash::Hash + Clone,
{
    // The material plugin installs render-world state, so it needs an app
    // that renders. An asset registry is not evidence of a renderer.
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        install_planar_material::<M>(app);
    }
    app.add_systems(
        Update,
        present_room_look::<M>
            // With the room's own visuals, which a look draws over.
            .in_set(SessionScopeSet::Presentation)
            .in_set(RoomLookSet)
            // Absent collections mean that this app does not draw.
            .run_if(resource_exists::<Assets<Mesh>>)
            .run_if(resource_exists::<Assets<M>>)
            .run_if(looks_are_in_budget),
    );
    // In each budget: the door is the look's with each shader off.
    app.add_systems(
        Update,
        dress_doors::<M>
            .in_set(RoomLookSet)
            // The first door frame must use the room's art. Flush the
            // spawn before selecting it, then flush EntityArt before bind.
            .after(RoomVisualsPresented)
            .before(EntityArtApplied)
            .run_if(resource_exists::<Assets<M>>),
    );
}

/// Whether a room asks for the look `M`.
fn asks_for<M: RoomLook>(spec: &RoomSpec) -> bool {
    spec.metadata.visual_profile.palette.as_deref() == Some(M::PALETTE)
}

/// The normal of a room's front: it points into the corrupted side.
fn front_normal() -> Vec2 {
    Vec2::new(1.0, 0.32).normalize()
}

/// The front of a room: a line with a lean, `advance` px into the clean side
/// from the centre of the room. A room has no authored front yet, so each
/// room that asks for a look gets the same one.
fn room_front(world: &ae::World, advance: f32) -> Vec4 {
    let normal = front_normal();
    let at = Vec2::new(world.size.x, world.size.y) * 0.5 - normal * advance;
    Vec4::new(at.x, at.y, normal.x, normal.y)
}

/// How far the front goes from the centre of `world` for a state that fills
/// the room: past its last corner, and past the ragged edge of the front.
fn full_advance(world: &ae::World) -> f32 {
    let normal = front_normal();
    0.5 * (normal.x.abs() * world.size.x + normal.y.abs() * world.size.y) + SPREAD_MARGIN
}

/// Where the front of the room `spec` wants to be, by the state the save
/// records for it. A composition with no save has balanced rooms.
fn wanted_advance(spec: &RoomSpec, save: Option<&AmbitionGameSave>) -> f32 {
    let state = save.map_or(RoomLookState::Balanced, |save| RoomLookState::of(save, &spec.id));
    state.level() * full_advance(&spec.world)
}

/// How far `at` is behind the front of `world`, in world px, while the front
/// has gone `advance` px into the clean side. Positive is the corrupted side
/// of the two-state look.
///
/// The shader is the authority on the front (`field` in `room_state.wgsl`).
/// This is its part that does not move by itself: the plane and the large
/// wobble. The part that moves is at most 65 px, so a sign or a door that
/// close to the front can be dressed for the other side.
fn behind_front(world: &ae::World, at: ae::Vec2, advance: f32) -> f32 {
    let front = room_front(world, advance);
    let wobble = (value_noise(Vec2::new(at.x, at.y), 260.0, 7) - 0.5) * 260.0;
    (at.x - front.x) * front.z + (at.y - front.y) * front.w + wobble
}

/// `rand_cell` of `room_look_common.wgsl`: a value in `[0, 1)` for one
/// integer cell. The two must agree bit for bit.
fn rand_cell(cell: Vec2, salt: u32) -> f32 {
    let x = cell.x.floor() as i32 as u32;
    let y = cell.y.floor() as i32 as u32;
    let mut h = x.wrapping_mul(1_597_334_677)
        ^ y.wrapping_mul(3_812_015_801)
        ^ salt.wrapping_mul(668_265_263);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// `value_noise` of `room_look_common.wgsl`.
fn value_noise(p: Vec2, scale: f32, salt: u32) -> f32 {
    let g = p / scale;
    let i = g.floor();
    let f = g - i;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let a = rand_cell(i, salt);
    let b = rand_cell(i + Vec2::X, salt);
    let c = rand_cell(i + Vec2::Y, salt);
    let d = rand_cell(i + Vec2::ONE, salt);
    (a + (b - a) * f.x) * (1.0 - f.y) + (c + (d - c) * f.x) * f.y
}

/// Give each door of a room that asks for the look `M` the door of that look.
/// The door of a two-state room follows the front, so this asks again each
/// frame and writes only a door that changes.
///
/// The door is authored art, so it is the look's in each budget: a room keeps
/// its look with each shader off.
fn dress_doors<M: RoomLook>(
    mut commands: Commands,
    save: Option<Res<AmbitionGameSave>>,
    rooms: LiveRoomSpecs,
    spreads: Query<(&InRoomInstance, &RoomLookSpread)>,
    doors: Query<(Entity, &LoadingZoneVisual, &InRoomInstance, Option<&EntityArt>)>,
) {
    for (entity, visual, stamp, dressed) in &doors {
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else {
            continue;
        };
        let spec = rooms.rooms().spec(definition);
        if !asks_for::<M>(spec) {
            continue;
        }
        let Some(zone) = spec.loading_zones.iter().find(|zone| {
            zone.id == visual.id && matches!(zone.activation, LoadingZoneActivation::Door) && zone.door_skin().is_none()
        }) else {
            continue;
        };
        let advance = advance_of(&spreads, stamp, spec, save.as_deref());
        let art = EntityArt(M::door_art(&spec.world, zone.aabb.center(), advance));
        if dressed != Some(&art) {
            // `try_insert`: a room visual can leave before the command flush.
            commands.entity(entity).try_insert(art);
        }
    }
}

/// Where the front of the live room `stamp` (of `spec`) is now. A room with no
/// spread record (its look is not spawned: out of budget, or not yet) has its
/// front where the state the save records puts it.
fn advance_of(
    spreads: &Query<(&InRoomInstance, &RoomLookSpread)>,
    stamp: &InRoomInstance,
    spec: &RoomSpec,
    save: Option<&AmbitionGameSave>,
) -> f32 {
    spreads
        .iter()
        .find(|(room, _)| room.0 == stamp.0)
        .map_or_else(|| wanted_advance(spec, save), |(_, spread)| spread.advance)
}

/// Move the front of each two-state room toward the state the save records
/// for it, and tell the room's quads where it is.
fn spread_room_states(
    time: Res<Time>,
    save: Option<Res<AmbitionGameSave>>,
    rooms: LiveRoomSpecs,
    mut spreads: Query<(&InRoomInstance, &mut RoomLookSpread)>,
    quads: Query<(&InRoomInstance, &PreparedPlanarMesh<RoomStateMaterial>)>,
    mut materials: ResMut<Assets<RoomStateMaterial>>,
    skins: Query<(&TwoStateSkin, &PreparedPlanarMesh<RoomSkinMaterial>)>,
    mut skin_materials: Option<ResMut<Assets<RoomSkinMaterial>>>,
    sky_quads: Query<(&InRoomInstance, &PreparedPlanarMesh<RoomSkyMaterial>)>,
    mut sky_materials: Option<ResMut<Assets<RoomSkyMaterial>>>,
    fields: Res<FrontFields>,
    mut field_materials: Option<ResMut<Assets<RoomFrontFieldMaterial>>>,
    mut overlays: Query<
        (&InRoomInstance, &PreparedPlanarMesh<RoomStateMaterial>, &mut Visibility),
        With<RoomLookOverlay>,
    >,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
) {
    for (stamp, mut spread) in &mut spreads {
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else {
            continue;
        };
        let spec = rooms.rooms().spec(definition);
        if !asks_for::<RoomStateMaterial>(spec) {
            continue;
        }
        let wanted = wanted_advance(spec, save.as_deref());
        if spread.advance == wanted {
            continue;
        }
        let step = SPREAD_SPEED * time.delta_secs();
        spread.advance += (wanted - spread.advance).clamp(-step, step);
        let front = room_front(&spec.world, spread.advance);
        if let Some(meshes) = meshes.as_deref_mut() {
            let band = overlay_band(&spec.world, front);
            for (overlay_stamp, draw, mut visibility) in &mut overlays {
                if overlay_stamp.0 != stamp.0 {
                    continue;
                }
                let wanted = if band.is_some() { Visibility::Inherited } else { Visibility::Hidden };
                if *visibility != wanted {
                    *visibility = wanted;
                }
                if let Some(vertices) = band.clone() {
                    let _ = meshes.insert(&draw.mesh, overlay_band_mesh(vertices));
                }
            }
        }
        if let (Some(field), Some(field_materials)) = (fields.0.get(&stamp.0), field_materials.as_deref_mut()) {
            if let Some(mut material) = field_materials.get_mut(&field.material) {
                material.front = front;
            }
        }
        for (quad_stamp, draw) in &quads {
            if quad_stamp.0 != stamp.0 {
                continue;
            }
            if let Some(mut material) = materials.get_mut(&draw.material) {
                material.front = front;
            }
        }
        if let Some(sky_materials) = sky_materials.as_deref_mut() {
            for (quad_stamp, draw) in &sky_quads {
                if quad_stamp.0 != stamp.0 {
                    continue;
                }
                if let Some(mut material) = sky_materials.get_mut(&draw.material) {
                    material.front = front;
                }
            }
        }
        let Some(skin_materials) = skin_materials.as_deref_mut() else {
            continue;
        };
        for (skin, material) in &skins {
            if skin.room != stamp.0 {
                continue;
            }
            if let Some(mut material) = skin_materials.get_mut(&material.material) {
                material.front = front;
            }
        }
    }
}

/// Give each live room that asks for the look `M` its quads, stamped with the
/// room.
fn present_room_look<M: RoomLook>(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    presented: Query<&InRoomInstance, With<PresentedRoomLook>>,
    quad: Option<Res<PlanarUnitQuad>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<M>>,
    save: Option<Res<AmbitionGameSave>>,
    active_session: Option<Res<ActiveSessionScope>>,
    mut fields: ResMut<FrontFields>,
    mut images: Option<ResMut<Assets<Image>>>,
    mut field_materials: Option<ResMut<Assets<RoomFrontFieldMaterial>>>,
) {
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    for (room, definition) in rooms.live_rooms() {
        let spec = rooms.rooms().spec(definition);
        if !asks_for::<M>(spec) {
            continue;
        }
        // The planar installer made the quad at build; without it (no
        // renderer) a look has nothing to draw on.
        let Some(quad) = quad.as_deref() else { return };
        let scope = session_scope.in_room(Some(room));
        let world = &spec.world;
        if presented.iter().any(|stamp| stamp.0 == room) {
            continue;
        }
        // A room starts in the state the save records: the front moves only
        // when the state changes while the room is live.
        let advance = wanted_advance(spec, save.as_deref());
        let front = room_front(world, advance);
        // A composition that renders draws the front one texel a cell.
        if M::HAS_FRONT && front_fields_are_on() && !fields.0.contains_key(&room) {
            if let (Some(images), Some(field_materials)) = (images.as_deref_mut(), field_materials.as_deref_mut()) {
                let slot = (0..).find(|slot| fields.0.values().all(|field| field.slot != *slot)).unwrap_or(0);
                let field = make_front_field(&mut commands, session_scope, images, field_materials, quad.mesh(), slot, world, front);
                fields.0.insert(room, field);
            }
        }
        let field = fields.of(room);
        let mut spawn = |name: String,
                         min: Vec2,
                         size: Vec2,
                         pad: f32,
                         role: f32,
                         kind: f32,
                         z: f32,
                         block: Option<&ae::Block>| {
            let center = ae::Vec2::new(min.x + size.x * 0.5, min.y + size.y * 0.5);
            let mut quad = commands.spawn_session_scoped(
                scope,
                (
                    quad.prepare(materials.add(M::window(
                        Vec4::new(min.x, min.y, size.x, size.y),
                        Vec4::new(world.size.x, world.size.y, role, kind),
                        front,
                        &field,
                    ))),
                    Transform::from_translation(world_to_bevy(world, center, z))
                        .with_scale(Vec3::new(size.x + pad * 2.0, size.y + pad * 2.0, 1.0)),
                    Name::new(name),
                    RoomVisual,
                    PresentedRoomLook,
                ),
            );
            // A quad that draws a block is a visual of that block: it leaves
            // when the block is removed, and it flinches when the block is
            // struck, as the block sprite does.
            if let Some(block) = block {
                quad.insert(BlockVisual {
                    block_name: block.name.clone(),
                    geo_id: block.id.clone(),
                });
            }
        };
        let room_size = Vec2::new(world.size.x, world.size.y);
        if !M::SKY_IS_AUTHORED_LAYERS {
            spawn(
                "room look backdrop".to_string(),
                Vec2::ZERO,
                room_size,
                BACKDROP_PAD,
                ROLE_BACKDROP,
                KIND_SOLID,
                BACKDROP_Z,
                None,
            );
        }
        for block in &world.blocks {
            let Some(kind) = look_kind(block) else {
                continue;
            };
            let (min, size) = block_rect(block);
            let is_terrain = kind == KIND_SOLID || kind == KIND_ONE_WAY;
            if M::TERRAIN_IS_SKINS && is_terrain {
                // The room's terrain skins draw it ([`show_two_state_skins`]).
                continue;
            }
            spawn(
                format!("room look surface: {}", block.name),
                min,
                size,
                SURFACE_PAD,
                ROLE_SURFACE,
                kind,
                SURFACE_Z,
                Some(block),
            );
            if is_terrain && is_platform(size) {
                spawn(
                    format!("room look underside: {}", block.name),
                    Vec2::new(min.x, min.y + size.y),
                    Vec2::new(size.x, UNDERSIDE_REACH),
                    0.0,
                    ROLE_UNDERSIDE,
                    kind,
                    UNDERSIDE_Z,
                    Some(block),
                );
            }
        }
        for zone in &spec.loading_zones {
            if !matches!(zone.activation, LoadingZoneActivation::Door) {
                continue;
            }
            let half = zone.aabb.half_size();
            let center = zone.aabb.center();
            if M::TERRAIN_IS_SKINS {
                // The door's own art is the look's ([`dress_doors`]).
                continue;
            }
            spawn(
                format!("room look portal: {}", zone.name),
                Vec2::new(center.x - half.x, center.y - half.y),
                Vec2::new(half.x * 2.0, half.y * 2.0),
                PORTAL_PAD,
                ROLE_PORTAL,
                DOOR_SPRITE_ASPECT,
                PORTAL_Z,
                None,
            );
        }
        if M::HAS_FRONT {
            // Cut to the front's band (`overlay_band`), not scaled from the unit quad.
            let band = overlay_band(world, front);
            let visibility = if band.is_some() { Visibility::Inherited } else { Visibility::Hidden };
            let mesh = match band {
                Some(vertices) => meshes.add(overlay_band_mesh(vertices)),
                None => meshes.reserve_handle(),
            };
            commands.spawn_session_scoped(
                scope,
                (
                    PreparedPlanarMesh {
                        mesh,
                        material: materials.add(M::window(
                            Vec4::new(0.0, 0.0, room_size.x, room_size.y),
                            Vec4::new(world.size.x, world.size.y, ROLE_OVERLAY, KIND_SOLID),
                            front,
                            &field,
                        )),
                    },
                    Transform::from_translation(world_to_bevy(
                        world,
                        ae::Vec2::new(room_size.x * 0.5, room_size.y * 0.5),
                        OVERLAY_Z,
                    )),
                    visibility,
                    Name::new("room look overlay"),
                    RoomLookOverlay,
                    RoomVisual,
                    PresentedRoomLook,
                ),
            );
        } else {
            spawn(
                "room look overlay".to_string(),
                Vec2::ZERO,
                room_size,
                BACKDROP_PAD,
                ROLE_OVERLAY,
                KIND_SOLID,
                OVERLAY_Z,
                None,
            );
        }
        commands.spawn_session_scoped(
            scope,
            (
                RoomLookSpread { advance },
                PresentedRoomLook,
                RoomVisual,
                Name::new("room look spread"),
            ),
        );
    }
}

/// Draw both sky states from the room's selected backdrop.
fn sync_room_look_sky(
    mut commands: Commands,
    rooms: LiveRoomSpecs,
    active_session: Option<Res<ActiveSessionScope>>,
    backdrops: Query<(&InRoomInstance, &PresentedRoomParallax)>,
    existing: Query<(Entity, &InRoomInstance, &PreparedPlanarMesh<RoomSkyMaterial>)>,
    spreads: Query<(&InRoomInstance, &RoomLookSpread)>,
    save: Option<Res<AmbitionGameSave>>,
    quad: Option<Res<PlanarUnitQuad>>,
    depth: Res<RoomLookDepth>,
    mut materials: ResMut<Assets<RoomSkyMaterial>>,
) {
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    let corrupt = ParallaxTheme::new("hub_corrupt");
    for (room, definition) in rooms.live_rooms() {
        let spec = rooms.rooms().spec(definition);
        let selected = backdrops.iter()
            .find(|(stamp, backdrop)| stamp.0 == room && backdrop.draws_room_shaders())
            .map(|(_, backdrop)| backdrop)
            .filter(|_| asks_for::<RoomStateMaterial>(spec));
        let existing = existing.iter().find(|(_, stamp, _)| stamp.0 == room);
        let [Some(sky), Some(far), Some(near), Some(atmosphere)] = [
            ParallaxLayerAsset::Sky, ParallaxLayerAsset::FarBackplate,
            ParallaxLayerAsset::NearBackground, ParallaxLayerAsset::ForegroundAtmosphere,
        ].map(|layer| selected.and_then(|backdrop| backdrop.image(corrupt, layer))) else {
            if let Some((entity, _, _)) = existing {
                commands.entity(entity).try_despawn();
            }
            continue;
        };
        if let Some((_, _, existing)) = existing {
            if materials.get(&existing.material).is_some_and(|material| {
                &material.sky != sky || &material.far != far
                    || &material.near != near || &material.atmosphere != atmosphere
            }) {
                if let Some(mut material) = materials.get_mut(&existing.material) {
                    material.sky = sky.clone();
                    material.far = far.clone();
                    material.near = near.clone();
                    material.atmosphere = atmosphere.clone();
                }
            }
            continue;
        }
        let Some(quad) = quad.as_deref() else { continue; };
        let world = &spec.world;
        let room_size = Vec2::new(world.size.x, world.size.y);
        let front = room_front(world, advance_of(&spreads, &InRoomInstance(room), spec, save.as_deref()));
        let material = materials.add(RoomSkyMaterial {
            room: room_size.extend(0.0).extend(0.0),
            front,
            depth: depth.uniform(),
            sky: sky.clone(),
            far: far.clone(),
            near: near.clone(),
            atmosphere: atmosphere.clone(),
        });
        let size = room_size + Vec2::splat(BACKDROP_PAD * 2.0);
        commands.spawn_session_scoped(
            session_scope.in_room(Some(room)),
            (
                quad.prepare(material),
                Transform::from_translation(world_to_bevy(
                    world, ae::Vec2::new(room_size.x * 0.5, room_size.y * 0.5), BACKDROP_Z,
                )).with_scale(Vec3::new(size.x, size.y, 1.0)),
                Name::new("room look sky"),
                RoomVisual,
            ),
        );
    }
}

/// The block kind a look draws `block` as, if it draws it. Terrain and blink
/// walls. A look must keep a blink wall a thing of its own, not stone: a
/// blink goes through it. A hazard or a pad says what it is with its own art,
/// and that art stays.
fn look_kind(block: &ae::Block) -> Option<f32> {
    Some(match block.kind {
        ae::BlockKind::Solid => KIND_SOLID,
        ae::BlockKind::OneWay => KIND_ONE_WAY,
        ae::BlockKind::BlinkWall { tier: ae::BlinkWallTier::Soft } => KIND_BLINK_SOFT,
        ae::BlockKind::BlinkWall { tier: ae::BlinkWallTier::Hard } => KIND_BLINK_HARD,
        _ => return None,
    })
}

/// The upper left corner and the size of `block`.
fn block_rect(block: &ae::Block) -> (Vec2, Vec2) {
    let half = block.aabb.half_size();
    let center = block.aabb.center();
    (Vec2::new(center.x - half.x, center.y - half.y), Vec2::new(half.x * 2.0, half.y * 2.0))
}

/// Whether a terrain block of `size` is a platform, which has an underside.
fn is_platform(size: Vec2) -> bool {
    size.y <= PLATFORM_MAX_HEIGHT && size.x >= 96.0
}

/// Give signs on the pale side dark ink and a light stroke.
fn ink_labels_on_the_clean_side(
    mut commands: Commands,
    quality: Option<Res<ResolvedVisualQuality>>,
    save: Option<Res<AmbitionGameSave>>,
    rooms: LiveRoomSpecs,
    spreads: Query<(&InRoomInstance, &RoomLookSpread)>,
    labels: Query<
        (
            Entity,
            &WorldLabel,
            Option<&InRoomInstance>,
            Option<&ambition_render::rendering::ViewCopy>,
            Option<&WorldLabelStyle>,
        ),
        With<StaticWorldLabel>,
    >,
    stamps: Query<&InRoomInstance>,
) {
    let in_budget = draws_looks(quality.as_deref());
    for (entity, label, stamp, copy, ink) in &labels {
        let stamp = stamp.or_else(|| copy.and_then(|copy| stamps.get(copy.source).ok()));
        let Some(stamp) = stamp else {
            continue;
        };
        let Some((_, definition)) = rooms.live_rooms().find(|(room, _)| *room == stamp.0) else {
            continue;
        };
        let spec = rooms.rooms().spec(definition);
        if !asks_for::<RoomStateMaterial>(spec) {
            continue;
        }
        let world = &spec.world;
        let at = ae::config::bevy_size_to_world(world.size, ae::Vec2::new(label.anchor.x, label.anchor.y));
        // The air is pale until about here (`air_state` in the shader).
        let pale = in_budget && behind_front(world, at, advance_of(&spreads, stamp, spec, save.as_deref())) <= -60.0;
        match (pale, ink) {
            (true, None) => {
                commands.entity(entity).try_insert(WorldLabelStyle::outlined(INK_TEXT, INK_HALO, 1.2));
            }
            (false, Some(_)) => {
                commands.entity(entity).try_remove::<WorldLabelStyle>();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_render::rendering::planar_mesh::install_planar_mesh_2d;

    #[test]
    fn fog_changes_reach_the_sky_without_a_2d_camera() {
        let mut app = App::new();
        app.init_resource::<Assets<RoomSkyMaterial>>()
            .insert_resource(RoomLookDepth { fog: 0.4, fog_patches: 0.1 })
            .add_systems(Update, apply_look_depth);
        install_planar_mesh_2d::<RoomSkyMaterial>(&mut app);
        let plane = app.world_mut().spawn((Camera2d, Camera::default())).id();
        let layer = Handle::<Image>::default();
        let material = app.world_mut().resource_mut::<Assets<RoomSkyMaterial>>().add(RoomSkyMaterial {
            room: Vec4::ZERO,
            front: Vec4::ZERO,
            depth: RoomLookDepth::default().uniform(),
            sky: layer.clone(),
            far: layer.clone(),
            near: layer.clone(),
            atmosphere: layer,
        });
        let mesh = Handle::default();
        let sky = app
            .world_mut()
            .spawn(PreparedPlanarMesh { mesh, material: material.clone() })
            .id();
        let depth_of = |app: &App| app.world().resource::<Assets<RoomSkyMaterial>>().get(&material).unwrap().depth;
        assert_ne!(depth_of(&app), Vec4::new(0.4, 0.1, 0.0, 0.0), "premise: a new sky has the default numbers");
        app.update();
        assert_eq!(depth_of(&app), Vec4::new(0.4, 0.1, 0.0, 0.0));
        assert_eq!(app.world().get::<MeshMaterial2d<RoomSkyMaterial>>(sky).unwrap().0, material);

        app.world_mut().get_mut::<Camera>(plane).unwrap().is_active = false;
        *app.world_mut().resource_mut::<RoomLookDepth>() = RoomLookDepth { fog: 7.0, fog_patches: -1.0 };
        app.update();
        assert!(app.world().get::<Mesh2d>(sky).is_none());
        assert_eq!(depth_of(&app), Vec4::new(1.0, 0.0, 0.0, 0.0));

        *app.world_mut().resource_mut::<RoomLookDepth>() = RoomLookDepth { fog: 0.2, fog_patches: 0.6 };
        app.update();
        assert!(app.world().get::<MeshMaterial2d<RoomSkyMaterial>>(sky).is_none());
        assert_eq!(depth_of(&app), Vec4::new(0.2, 0.6, 0.0, 0.0));

        app.world_mut().get_mut::<Camera>(plane).unwrap().is_active = true;
        app.update();
        assert_eq!(app.world().get::<MeshMaterial2d<RoomSkyMaterial>>(sky).unwrap().0, material);
        assert_eq!(depth_of(&app), Vec4::new(0.2, 0.6, 0.0, 0.0));
    }

    /// The band's bounds are the shader's: a cut narrower than the shader's
    /// band would leave out pixels the overlay draws.
    #[test]
    fn a_skin_shows_on_its_side_of_the_front_and_both_show_near_it() {
        let world = ae::World::new("wide", ae::Vec2::new(8000.0, 1000.0), ae::Vec2::ZERO, Vec::new());
        let shown = |x: f32, advance: f32| [false, true].map(|corrupt| skin_can_show(&world, Vec2::new(x, 500.0), advance, corrupt));
        assert_eq!(shown(200.0, 0.0), [true, false], "the clean side");
        assert_eq!(shown(4000.0, 0.0), [true, true], "the front");
        assert_eq!(shown(7800.0, 0.0), [false, true], "the corrupted side");
        let full = full_advance(&world);
        assert_eq!(shown(4000.0, -full), [true, false], "a pure room");
        assert_eq!(shown(4000.0, full), [false, true], "a corrupt room");
    }

    #[test]
    fn the_band_bounds_are_the_shaders() {
        let common = include_str!("shaders/room_look_common.wgsl");
        for (name, value) in [("LOOK_SURELY_CLEAN", LOOK_SURELY_CLEAN), ("LOOK_SURELY_CORRUPT", LOOK_SURELY_CORRUPT)] {
            let line = common
                .lines()
                .find(|line| line.trim_start().starts_with(&format!("const {name}:")))
                .unwrap_or_else(|| panic!("{name} is not in room_look_common.wgsl"));
            let stated: f32 = line.split('=').nth(1).unwrap().trim().trim_end_matches(';').parse().unwrap();
            assert_eq!(stated, value, "{name}");
        }
    }

    /// The overlay's band holds every point of its quad that the front leaves
    /// unsettled, at each advance the hub's front takes, and is gone where
    /// the front settles the whole quad. A pixel outside the band is one the
    /// shader draws nothing at, so the cut changes no pixel.
    #[test]
    fn the_overlay_band_holds_every_unsettled_point_and_only_those() {
        let world = ae::World::new("hub", ae::Vec2::new(1900.0, 1100.0), ae::Vec2::ZERO, Vec::new());
        let inside = |fan: &[[f32; 3]], q: Vec2| {
            fan.chunks(3).any(|t| {
                let (a, b, c) = (Vec2::new(t[0][0], t[0][1]), Vec2::new(t[1][0], t[1][1]), Vec2::new(t[2][0], t[2][1]));
                let side = |u: Vec2, v: Vec2| (v - u).perp_dot(q - u);
                let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
                !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
            })
        };
        let full = full_advance(&world);
        let mut checked = 0;
        for advance in [-full, -full * 0.5, -300.0, 0.0, 300.0, full * 0.5, full] {
            let front = room_front(&world, advance);
            let band = overlay_band(&world, front);
            let (at, normal) = (Vec2::new(front.x, front.y), Vec2::new(front.z, front.w));
            let pad = BACKDROP_PAD;
            let mut x = -pad;
            while x <= world.size.x + pad {
                let mut y = -pad;
                while y <= world.size.y + pad {
                    let p = Vec2::new(x, y);
                    let plane = (p - at).dot(normal);
                    let local = Vec2::new(p.x - world.size.x * 0.5, world.size.y * 0.5 - p.y);
                    let unsettled = (LOOK_SURELY_CLEAN..=LOOK_SURELY_CORRUPT).contains(&plane);
                    if unsettled {
                        let fan = band.as_ref().unwrap_or_else(|| panic!("advance {advance}: no band, but {p} is unsettled"));
                        assert!(inside(fan, local), "advance {advance}: {p} (plane {plane}) is unsettled and outside the band");
                        checked += 1;
                    } else if let Some(fan) = &band {
                        let far = plane < LOOK_SURELY_CLEAN - BAND_MARGIN - 1.0 || plane > LOOK_SURELY_CORRUPT + BAND_MARGIN + 1.0;
                        assert!(!(far && inside(fan, local)), "advance {advance}: {p} (plane {plane}) is settled and inside the band");
                    }
                    y += 37.0;
                }
                x += 37.0;
            }
        }
        assert!(checked > 1000, "premise: the sweep met unsettled points ({checked})");
        // The clean extreme settles the whole quad.
        assert!(overlay_band(&world, room_front(&world, -full - 2.0 * BACKDROP_PAD)).is_none());
    }
}
