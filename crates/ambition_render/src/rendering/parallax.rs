//! Room-scoped generated parallax with one panel set per local view.
//!
//! Each live room has its own panel set, stamped with the room (view half V4c),
//! in its own room's theme. A panel's transform and travel depend on its
//! observer's viewport, so each view that frames the room draws its own copy,
//! keyed by [`ambition_sim_view::PresentedForView`]. Each set is re-derived
//! from its owning view's camera viewport every frame.

use ambition_platformer2d_core as ae;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
#[cfg(feature = "portal_render")]
use bevy::platform::collections::HashSet;

use super::primitives::RoomVisual;
use super::view_isolation::ProjectionRestingLayers;
use ambition_asset_manager::image_stages::{AppGpuPreparedImages, RenderWorldPresent};
use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf;
use ambition_platformer2d_world::rooms::{RoomMetadata, RoomSetPieces};
#[cfg(feature = "portal_render")]
use ambition_portal2d_presentation::PortalViewRig;
use ambition_sprite_sheet::game_assets::{BackdropPlacement, GameAssets, ParallaxLayerAsset, ParallaxTheme, ParallaxThemeLayers};

pub(super) mod scenery;
pub use scenery::SceneryLayout;
use scenery::HeadOnEye;

/// Select and place the backdrop before other cameras copy it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParallaxPresentationSet;

/// The set that selects the live room's backdrop (`present_live_room_parallax`).
/// A system that reads the selected backdrop orders itself after this set.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BackdropSelectionSet;

/// The set that places each view's parallax panels (`sync_parallax_layers`),
/// inside [`ParallaxPresentationSet`]. A system that changes a placed panel
/// orders itself after this set.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParallaxLayerPlacementSet;

/// The image and extent of a backdrop panel for a view.
#[derive(Component, Clone, Debug, Default, PartialEq)]
#[require(Transform, Visibility)]
pub struct ParallaxPanel {
    pub(super) slot: Option<ParallaxLayerAsset>,
    pub image: Handle<Image>,
    pub(super) size: Option<Vec2>,
    pub(super) flip_x: bool,
    pub(super) color: Color,
    pub(super) rect: Option<Rect>,
}

impl ParallaxPanel {
    /// The panel size in world units and its sample region in image pixels.
    pub fn geometry(&self) -> (Option<Vec2>, Option<Rect>) {
        (self.size, self.rect)
    }

    pub(super) fn sprite(&self) -> Sprite {
        Sprite {
            image: self.image.clone(),
            custom_size: self.size,
            flip_x: self.flip_x,
            color: self.color,
            rect: self.rect,
            ..default()
        }
    }

    fn bind(&self, sprite: &mut Mut<Sprite>) {
        if sprite.image != self.image || sprite.custom_size != self.size || sprite.flip_x != self.flip_x
            || sprite.color != self.color || sprite.rect != self.rect
        {
            **sprite = self.sprite();
        }
    }
}

/// A backdrop with a texture that repeats on both axes.
#[derive(Component, Clone, Copy, Debug)]
pub struct TiledParallax {
    pub units_per_texel: f32,
    pub coverage: f32,
}

impl TiledParallax {
    /// Make a panel from an image with a repeat sampler.
    pub fn with_panel(self, image: Handle<Image>, color: Color, factor: Vec2, z: f32) -> impl Bundle {
        (
            self,
            SceneryLayout::tiled(self.units_per_texel, factor.x, z),
            ParallaxPanel { image, color, ..default() },
            ParallaxLayerVisual {
                factor, z, panel_scale: self.coverage, travel: Vec2::ZERO, world_size: Vec2::ONE,
            },
            Transform::from_xyz(0.0, 0.0, z),
            Visibility::Hidden,
            parallax_resting_layers(),
            ProjectionRestingLayers(parallax_resting_layers()),
            RoomVisual,
        )
    }

    fn sample(self, layer: &ParallaxLayerVisual, center: Vec2, visible: Vec2) -> (Vec2, Rect) {
        let size = visible * layer.panel_scale;
        let min = (center * layer.factor * Vec2::new(1.0, -1.0) - size * 0.5) / self.units_per_texel;
        (size, Rect::from_corners(min, min + size / self.units_per_texel))
    }
}

/// Camera-relative background panel.
///
/// Layer parameters are fixed at spawn; [`Self::travel`] is derived each frame
/// from the owning view's viewport.
#[derive(Component, Clone, Copy, Debug)]
pub struct ParallaxLayerVisual {
    /// 0.0 is screen locked; 1.0 tracks gameplay/world motion.
    pub factor: Vec2,
    pub z: f32,
    /// Panel extent as a multiple of the longer side of what the drawing view
    /// shows of the world. Each layer is one large panel that shifts inside
    /// its overhang, so no tiles repeat.
    pub panel_scale: f32,
    /// Screen-space room-relative travel budget, derived each frame. Zero until
    /// the first sync, and zero for a panel that no view draws.
    pub travel: Vec2,
    pub world_size: Vec2,
}

impl ParallaxLayerVisual {
    /// The square panel this layer wants for a view that shows `visible` of
    /// the world (world units, not pixels: [`super::per_view::visible_world`]).
    pub fn panel_size(&self, visible: Vec2) -> Vec2 {
        Vec2::splat(visible.x.max(visible.y) * self.panel_scale)
    }

    /// How far the panel may slide inside that view before its edge shows:
    /// half the overhang, per axis, never negative.
    pub fn travel_in(&self, visible: Vec2) -> Vec2 {
        ((self.panel_size(visible) - visible) * 0.5).max(Vec2::ZERO)
    }
}


/// One panel of a layer that scrolls on its own and wraps (the room's
/// `sky_scroll`): a Hanna-Barbera loop.
///
/// The layer is drawn as [`WRAP_SLOTS`] panels side by side, every other one
/// mirrored, so the seams match whatever the art is (a mirrored edge meets
/// itself) and the loop repeats every two panels. Each panel sits at its
/// `slot` times the panel's width, plus the scroll so far wrapped into one
/// period ([`wrapped_scroll_x`]).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct ParallaxWrap {
    pub slot: i8,
    /// The layer's own speed (world px/s): the room's scroll times its
    /// parallax factor.
    pub speed_px_s: f32,
}

/// The slots of a wrapping layer: four panels cover the view at every phase
/// of the two-panel period.
pub const WRAP_SLOTS: [i8; 4] = [-2, -1, 0, 1];

/// Where panel `slot` of a wrapping layer sits, relative to the layer's
/// unwrapped position, `elapsed_s` into the scroll.
pub fn wrapped_scroll_x(slot: i8, speed_px_s: f32, elapsed_s: f32, panel_w: f32) -> f32 {
    let period = 2.0 * panel_w;
    let scroll = if period > 0.0 { (elapsed_s * speed_px_s).rem_euclid(period) } else { 0.0 };
    slot as f32 * panel_w + scroll
}

fn scroll_panel(
    transform: &mut Transform,
    wrap: Option<&ParallaxWrap>,
    size: Option<Vec2>,
    elapsed_s: f32,
) {
    if let Some((wrap, size)) = wrap.zip(size) {
        transform.translation.x += wrapped_scroll_x(wrap.slot, wrap.speed_px_s, elapsed_s, size.x);
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundParallaxLayer {
    theme: ParallaxTheme,
    asset: ParallaxLayerAsset,
}

/// A panel is placed against its view's camera, so each view that frames
/// its room draws its own ([`super::per_view`]). A portal capture's copy is
/// made by its own rule ([`sync_portal_capture_parallax_layers`]), and is not
/// a source.
impl super::per_view::FollowsEachView for ParallaxLayerVisual {
    type Sources = Without<PortalCaptureParallaxLayerVisual>;

    fn copies(builder: &mut bevy::ecs::entity::EntityClonerBuilder<'_, bevy::ecs::entity::OptIn>) {
        // Not its `Name`: `entity.name` is registered for rollback, and the
        // coverage contract would then sweep the per-view set.
        builder.allow::<(ParallaxPanel, SceneryLayout, BoundParallaxLayer, ParallaxWrap, TiledParallax, RenderLayers, ProjectionRestingLayers, RoomVisual)>();
    }
}

/// The selected backdrop of one live room. The room owns these images until
/// the replacement can draw in each view.
#[derive(Component, Debug, PartialEq)]
pub struct PresentedRoomParallax {
    scroll: Option<i32>,
    theme: ParallaxTheme,
    layers: ParallaxThemeLayers,
    alternate: Option<(ParallaxTheme, ParallaxThemeLayers)>,
    flat: bool,
    max_layers: usize,
    room_shaders: bool,
    placements: [Option<BackdropPlacement>; ParallaxLayerAsset::STACK.len()],
    /// The layers drawn at infinity: no parallax.
    at_infinity: [bool; ParallaxLayerAsset::STACK.len()],
}

impl PresentedRoomParallax {
    /// The depth of the room's farthest backdrop card, if it places one or
    /// draws a layer at infinity.
    pub fn deepest_placement(&self) -> Option<f32> {
        let at_infinity = self.at_infinity.iter().any(|layer| *layer)
            .then_some(scenery::AT_INFINITY_DEPTH);
        self.placements.iter().flatten().map(|place| place.depth).chain(at_infinity).reduce(f32::max)
    }

    pub fn image(&self, theme: ParallaxTheme, layer: ParallaxLayerAsset) -> Option<&Handle<Image>> {
        if theme == self.theme {
            self.layers.get(layer)
        } else {
            let (alternate, layers) = self.alternate.as_ref()?;
            (*alternate == theme).then(|| layers.get(layer)).flatten()
        }
    }

    pub fn is_stationary(&self) -> bool { self.flat }

    fn at_infinity(&self, layer: ParallaxLayerAsset) -> bool {
        ParallaxLayerAsset::STACK.iter().position(|slot| *slot == layer).is_some_and(|index| self.at_infinity[index])
    }

    pub fn draws_room_shaders(&self) -> bool {
        !self.flat && self.room_shaders
    }

    fn images(&self) -> impl Iterator<Item = &Handle<Image>> {
        self.layers.images().chain(self.alternate.iter().flat_map(|(_, layers)| layers.images()))
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PortalCaptureParallaxLayerVisual {
    pub(super) rig: Entity,
    source: Entity,
}

#[derive(Clone, Copy)]
struct RuntimeParallaxLayerSpec {
    asset: ParallaxLayerAsset,
    factor: f32,
    /// The factor of the layer for the height of the camera, when it is not
    /// `factor`.
    factor_y: Option<f32>,
    z: f32,
    panel_scale: f32,
}

const RUNTIME_PARALLAX_LAYERS: &[RuntimeParallaxLayerSpec] = &[
    RuntimeParallaxLayerSpec {
        asset: ParallaxLayerAsset::Sky,
        factor: 0.10,
        factor_y: None,
        z: -18.0,
        panel_scale: 1.20,
    },
    RuntimeParallaxLayerSpec {
        asset: ParallaxLayerAsset::FarBackplate,
        factor: 0.20,
        factor_y: None,
        z: -17.0,
        panel_scale: 1.34,
    },
    RuntimeParallaxLayerSpec {
        asset: ParallaxLayerAsset::NearBackground,
        factor: 0.42,
        factor_y: None,
        z: -16.0,
        panel_scale: 1.52,
    },
    RuntimeParallaxLayerSpec {
        asset: ParallaxLayerAsset::ForegroundAtmosphere,
        factor: 0.60,
        factor_y: None,
        z: -15.0,
        panel_scale: 1.72,
    },
    // The one layer in front of the play. It is the last, so a tier that
    // draws fewer layers drops it first. It is drawn only at a place that its
    // backdrop authors in the room ([`draws_foreground`]).
    RuntimeParallaxLayerSpec {
        asset: ParallaxLayerAsset::Foreground,
        factor: 1.0,
        factor_y: Some(0.1),
        z: FOREGROUND_PARALLAX_Z,
        panel_scale: 2.20,
    },
];

/// Whether the backdrop of the room `name` is drawn mirrored. Each theme has
/// one scene, and many rooms have one theme (22 sandbox rooms are `lab`): the
/// landmark of the scene would be in the same place in each one. A mirrored
/// panel moves with the camera as an unmirrored one does.
///
/// A theme with a corrupted state is never mirrored: the look of its room
/// lays the corrupted layers over the clean ones in a shader that has the
/// placement of the panel, and not its mirror (`room_sky.wgsl`).
pub fn room_mirrors_its_backdrop(name: &str, has_alternate: bool) -> bool {
    if has_alternate {
        return false;
    }
    // FNV-1a: the answer for a room is the same in each run and each build.
    let hash = name.bytes().fold(0x811C_9DC5u32, |hash, byte| (hash ^ byte as u32).wrapping_mul(0x0100_0193));
    (hash >> 7) & 1 == 1
}

/// The z of the foreground layer: in front of the actors and of their effects
/// (`WORLD_Z_FX` is 30).
pub const FOREGROUND_PARALLAX_Z: f32 = 45.0;

/// The layers every main camera renders the room's backdrop on.
///
/// This is the panel's resting mask. The per-view isolation pass replaces
/// `RenderLayers` on everything keyed by `PresentedForView`, so the layer to
/// return to after a collapse to one view cannot be read back from the entity.
/// This keeps a collapsed session's backdrop off layer 0, where the portal
/// capture cameras would draw it from the wrong eye.
fn parallax_resting_layers() -> RenderLayers {
    RenderLayers::layer(
        ambition_platformer2d_shared_tangle::camera_layers::PARALLAX_BACKGROUND_LAYER,
    )
}

fn spawn_parallax_layers(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    metadata: &RoomMetadata,
    backdrop: &PresentedRoomParallax,
    opacity: f32,
) {
    let theme = backdrop.theme;
    if backdrop.flat && backdrop.layers.get(ParallaxLayerAsset::Flat).is_some() {
        spawn_flat_backdrop(commands, session_scope, world, backdrop);
        return;
    }
    // A room whose sky scrolls draws each layer as a row of wrapping panels.
    let scroll = if backdrop.flat { None } else { metadata.visual_profile.sky_scroll_px_s.map(|px_s| px_s as f32) };
    let slots: &[Option<i8>] = if scroll.is_some() {
        &[Some(WRAP_SLOTS[0]), Some(WRAP_SLOTS[1]), Some(WRAP_SLOTS[2]), Some(WRAP_SLOTS[3])]
    } else {
        &[None]
    };
    let place_of = |asset| {
        ParallaxLayerAsset::STACK.iter().zip(backdrop.placements).find_map(|(&slot, place)| (slot == asset).then_some(place)).flatten()
    };
    let has_foreground = metadata.visual_profile.foreground_treatment.as_deref() != Some("none")
        && draws_foreground(backdrop.flat, backdrop.alternate.is_some(), place_of(ParallaxLayerAsset::Foreground).is_some());
    for (spec, image, slot) in RUNTIME_PARALLAX_LAYERS
        .iter()
        .filter(|spec| spec.asset != ParallaxLayerAsset::Foreground || has_foreground)
        .filter_map(|spec| backdrop.layers.get(spec.asset).map(|image| (spec, image)))
        .take(if backdrop.flat { 4 } else { backdrop.max_layers })
        .flat_map(|(spec, image)| slots.iter().map(move |slot| (spec, image, *slot)))
    {
        // Every other panel mirrored, so each seam meets its own edge. A
        // room whose sky does not scroll is mirrored as a whole, or not, by
        // its name: two rooms of one theme do not have the same wall behind
        // them.
        let flip_x = match slot {
            Some(slot) => slot.rem_euclid(2) == 1,
            None => room_mirrors_its_backdrop(&world.name, backdrop.alternate.is_some()),
        };
        let visual = ParallaxLayerVisual {
            factor: if backdrop.flat || backdrop.at_infinity(spec.asset) {
                Vec2::ZERO
            } else {
                Vec2::new(spec.factor, spec.factor_y.unwrap_or(spec.factor))
            },
            z: spec.z,
            panel_scale: spec.panel_scale,
            travel: Vec2::ZERO,
            world_size: Vec2::new(world.size.x.max(1.0), world.size.y.max(1.0)),
        };
        let mut layer = commands.spawn_session_scoped(
            session_scope,
            (
                ParallaxPanel { slot: Some(spec.asset), image: image.clone(), flip_x, color: Color::WHITE.with_alpha(opacity), ..default() },
                Transform::from_translation(Vec3::new(0.0, 0.0, spec.z)),
                Visibility::Inherited,
                visual,
                BoundParallaxLayer {
                    theme,
                    asset: spec.asset,
                },
                parallax_resting_layers(),
                ProjectionRestingLayers(parallax_resting_layers()),
                RoomVisual,
                Name::new(format!(
                    "Background parallax layer: {} {}{}",
                    theme.key(),
                    spec.asset.key(),
                    slot.map_or(String::new(), |slot| format!(" (wrap {slot})"))
                )),
            ),
        );
        // The flat picture and the registered two-state sky use a view composition.
        if !backdrop.flat && backdrop.alternate.is_none() {
            layer.insert(match place_of(spec.asset) {
                Some(place) => SceneryLayout::Finite {
                    room: Rect::from_center_size(place.center.into(), place.extent.into()),
                    depth: place.depth,
                    with_camera: Vec2::ZERO,
                    covers: false,
                },
                None => SceneryLayout::migrate(&visual, scenery::camera_reach(world)),
            });
        }
        if let (Some(slot), Some(scroll)) = (slot, scroll) {
            layer.insert(ParallaxWrap { slot, speed_px_s: scroll * spec.factor });
        }
    }
}

/// Whether a backdrop's foreground is drawn. What is in front of the play is a
/// thing of the room, so it needs a place there. Without one it hung on the
/// view and slid over the room when the player walked (Jon, 2026-12-26). A flat
/// backdrop, and the sky with two states, are placed by the view.
fn draws_foreground(flat: bool, two_states: bool, has_place: bool) -> bool {
    has_place && !flat && !two_states
}

/// The flat backdrop of a tier that draws no parallax: one panel of the
/// theme's flat picture, as large as the view and fixed to it.
fn spawn_flat_backdrop(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    backdrop: &PresentedRoomParallax,
) {
    let theme = backdrop.theme;
    let Some(image) = backdrop.layers.get(ParallaxLayerAsset::Flat) else {
        return;
    };
    let flip_x = room_mirrors_its_backdrop(&world.name, backdrop.alternate.is_some());
    // The panel of the sky, without its overhang and its slide: no parallax.
    let z = RUNTIME_PARALLAX_LAYERS[0].z;
    commands.spawn_session_scoped(
        session_scope,
        (
            ParallaxPanel { image: image.clone(), flip_x, ..default() },
            Transform::from_translation(Vec3::new(0.0, 0.0, z)),
            Visibility::Inherited,
            ParallaxLayerVisual {
                factor: Vec2::ZERO,
                z,
                panel_scale: 1.0,
                travel: Vec2::ZERO,
                world_size: Vec2::new(world.size.x.max(1.0), world.size.y.max(1.0)),
            },
            BoundParallaxLayer { theme, asset: ParallaxLayerAsset::Flat },
            parallax_resting_layers(),
            ProjectionRestingLayers(parallax_resting_layers()),
            RoomVisual,
            Name::new(format!("Background flat backdrop: {}", theme.key())),
        ),
    );
}

/// Select a complete backdrop for each live room after its images can draw.
pub fn present_live_room_parallax(
    mut commands: Commands,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    presented: Query<(Entity, &InRoomInstance, &PresentedRoomParallax)>,
    mut panels: Query<(Entity, &InRoomInstance, &BoundParallaxLayer, &mut ParallaxPanel, Has<super::per_view::ViewCopy>)>,
    stages: LiveRoomOf<RoomSetPieces>,
    mut fading: Local<std::collections::BTreeMap<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, ParallaxTheme>>,
    assets: Option<Res<GameAssets>>,
    quality: Option<Res<crate::quality::ResolvedVisualQuality>>,
    render_world: Option<Res<RenderWorldPresent>>,
    prepared: Option<Res<AppGpuPreparedImages>>,
    active_session: Option<Res<ActiveSessionScope>>,
) {
    let (Some(assets), Some(session_scope)) = (
        assets,
        SessionSpawnScope::for_optional_active_session(active_session.as_deref()),
    ) else {
        return;
    };
    let budget = quality.as_deref().map(|q| &q.budget);
    let renders = RenderWorldPresent::from_option(render_world.as_deref()).is_present();
    let parallax = &assets.parallax_layers;

    fading.retain(|room, _| rooms.definition_in(*room).is_some());
    for (room, definition) in rooms.live_rooms() {
        let spec = rooms.rooms().spec(definition);
        let sky = stages.in_room(room).map(|stage| &stage.sky);
        let metadata = sky.map(|sky| sky.metadata(&spec.metadata));
        let metadata = metadata.as_deref().unwrap_or(&spec.metadata);
        let compositions = assets.room_themes.backdrops_for_room(metadata);
        let (theme, composition) = compositions[0];
        let Some(layers) = parallax.requested_composition(composition, budget) else {
            continue;
        };
        let alternate = if let Some(&(alternate, composition)) = compositions.get(1) {
            let Some(layers) = parallax.requested_composition(composition, budget) else {
                continue;
            };
            Some((alternate, layers.clone()))
        } else {
            None
        };
        let replacement = PresentedRoomParallax {
            scroll: metadata.visual_profile.sky_scroll_px_s,
            theme,
            layers: layers.clone(),
            alternate,
            flat: budget.is_some_and(|q| !q.parallax.enabled),
            max_layers: budget.and_then(|q| q.parallax.max_layers).unwrap_or(usize::MAX),
            room_shaders: budget.is_none_or(|q| q.shaders.draws_screen_shaders()),
            placements: std::array::from_fn(|index| {
                assets.room_themes.backdrop_placement(theme, ParallaxLayerAsset::STACK[index])
            }),
            at_infinity: std::array::from_fn(|index| {
                assets.room_themes.backdrop_at_infinity(theme, ParallaxLayerAsset::STACK[index])
            }),
        };
        let previous = presented.iter().find(|(_, stamp, _)| stamp.0 == room);
        let changed = previous.is_none_or(|(_, _, selected)| *selected != replacement);
        if !changed && !fading.contains_key(&room) {
            continue;
        }
        if changed && renders && replacement.images().any(|image| {
            !prepared.as_ref().is_some_and(|gpu| gpu.is_prepared(image.id().untyped()))
        }) {
            continue;
        }
        let progress = sky.map_or(1., |sky| sky.progress());
        use ambition_persistence::settings::VisualQualityProfile;
        let cut = replacement.flat || quality.as_ref().is_some_and(|q| {
            matches!(q.profile, VisualQualityProfile::Low | VisualQualityProfile::Potato)
        });
        if changed {
            fading.remove(&room);
            if let Some((_, _, old)) = previous.filter(|(_, _, old)| old.theme != theme && progress < 1.) {
                if cut && progress < 0.5 { continue; }
                if !cut { fading.insert(room, old.theme); }
            }
        }
        let old = fading.get(&room).copied();
        let opacity = if old.is_some() { progress } else { 1. };
        // Keep the outgoing panels until the incoming images can draw in
        // every view. The view copier retires copies with their source.
        for (panel, stamp, layer, mut image, copy) in &mut panels {
            if stamp.0 != room { continue; }
            let alpha = if Some(layer.theme) == old && progress < 1. {
                1. - progress
            } else if !changed && layer.theme == theme {
                opacity
            } else {
                if !copy { commands.entity(panel).try_despawn(); }
                continue;
            };
            if image.color.alpha() != alpha {
                image.color.set_alpha(alpha);
            }
        }
        if progress >= 1. { fading.remove(&room); }
        if !changed { continue; }
        let scope = session_scope.in_room(Some(room));
        spawn_parallax_layers(&mut commands, scope, &spec.world, metadata, &replacement, opacity);
        if let Some((entity, _, _)) = previous {
            commands.entity(entity).try_insert(replacement);
        } else {
            commands.spawn_session_scoped(
                scope,
                (replacement, RoomVisual, Name::new("presented room parallax")),
            );
        }
    }
}

/// Demand each live room's backdrop for the current quality.
pub fn ensure_active_room_parallax_theme(
    stages: LiveRoomOf<RoomSetPieces>,
    sprite_content: Res<ambition_sprite_sheet::SpriteContent>,
    assets: Option<ResMut<GameAssets>>,
    catalog: Option<Res<ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog>>,
    asset_server: Option<Res<AssetServer>>,
    quality: Option<Res<crate::quality::ResolvedVisualQuality>>,
    rooms: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
) {
    let (Some(mut assets), Some(catalog), Some(asset_server), Some(rooms)) =
        (assets, catalog, asset_server, rooms)
    else {
        return;
    };
    let budget = quality.as_deref().map(|q| &q.budget);
    // The tables are large: they are compared only when one can differ.
    if sprite_content.is_changed() || assets.is_changed() {
        let themes = ambition_sprite_sheet::baked_sheet_rons::current(&sprite_content).room_themes();
        if assets.room_themes != *themes {
            assets.room_themes = themes.clone();
        }
    }
    for (room, definition) in rooms.live_rooms() {
        let source = &rooms.rooms().spec(definition).metadata;
        let sky = stages.in_room(room).map(|stage| stage.sky.metadata(source));
        let metadata = sky.as_deref().unwrap_or(source);
        let requested = assets.room_themes.backdrops_for_room(metadata).into_iter().all(|(_, composition)| {
            assets.parallax_layers.requested_composition(composition, budget).is_some()
        });
        let skin_requested = ParallaxTheme::named_by_room_metadata(metadata)
            .is_none_or(|named| assets.room_dressing.attempted(named));
        if skin_requested && requested {
            continue;
        }
        ambition_sprite_sheet::game_assets::ensure_parallax_layers_for_room(
            &sprite_content, &mut assets, &catalog, &asset_server, metadata, budget,
        );
    }
}

/// Each panel follows the camera that draws it, inside that camera's own
/// viewport: the sight of the view the panel is keyed to
/// ([`super::per_view::ViewSights::sight_for`]).
///
/// A panel whose view or camera cannot be resolved is hidden, and its
/// transform is not changed. It does not use another camera or fall back to
/// the origin: a missing backdrop is an obvious defect, a backdrop at the
/// origin looks like an authoring mistake.
///
/// Extent and travel come from the view's
/// [`ambition_sim_view::camera_snapshot::CameraViewport`] each frame, not from
/// `WINDOW_W`/`WINDOW_H`, so letterboxed and split-screen rectangles use the
/// same arithmetic.
#[allow(clippy::type_complexity)]
pub fn sync_parallax_layers(
    sights: Res<super::per_view::ViewSights>,
    mut layers: Query<
        (
            &mut Transform,
            &mut ParallaxPanel,
            &mut Visibility,
            &mut ParallaxLayerVisual,
            Option<&ambition_sim_view::PresentedForView>,
            Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
            Option<&ParallaxWrap>,
            Option<&TiledParallax>,
            Option<&SceneryLayout>,
        ),
        (Without<Camera>, Without<PortalCaptureParallaxLayerVisual>),
    >,
    time: Option<Res<Time>>,
    #[cfg(feature = "card_view")] card_settings: Option<Res<super::card_view::CardViewSettings>>,
    #[cfg(feature = "portal_render")] parallax_carry: Option<
        Res<ambition_portal2d_presentation::PortalParallaxCarry>,
    >,
) {
    let elapsed_s = time.map_or(0.0, |time| time.elapsed_secs());
    // Where the foreground is placed from: the camera less what portals have
    // carried it and the foreground has not followed yet (render space, y up).
    // Each view's own: a crossing in one view does not move another's.
    #[cfg(feature = "portal_render")]
    let carried = |view: Option<Entity>, camera: Vec2| {
        parallax_carry.as_deref().map_or(Vec2::ZERO, |carry| carry.at(view, camera))
    };
    #[cfg(not(feature = "portal_render"))]
    let carried = |_view: Option<Entity>, _camera: Vec2| Vec2::ZERO;
    for (mut transform, mut panel, mut visibility, mut layer, key, stamp, wrap, tiled, layout) in &mut layers {
        // A room's panel is drawn only by a view that frames that room: a view
        // of another live room declines it (V4c).
        let Some(sight) = sights.sight_for(key, stamp) else {
            // No view claims this panel, or its view has no camera. Decline (see the
            // system doc).
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
            continue;
        };
        let (camera_xy, visible, drawn_for) = (sight.center, sight.world_extent(), Some(sight.view));
        if *visibility == Visibility::Hidden {
            *visibility = Visibility::Inherited;
        }

        if let Some(layout) = layout {
            let layout = if seen_through_a_portal(&layer) { *layout } else { layout.moved(carried(drawn_for, camera_xy)) };
            let eye = HeadOnEye::new(camera_xy, sight.size.y);
            #[cfg(feature = "card_view")]
            let (eye, depth) = card_settings.as_deref().map_or((eye, layout.depth()), |settings| {
                (HeadOnEye { distance: settings.eye_distance(sight.size.y), ..eye },
                 layout.depth() * settings.scenery_depth)
            });
            #[cfg(not(feature = "card_view"))]
            let depth = layout.depth();
            if let Some(sample) = layout.project(eye, sight.bounds(), depth, wrap, elapsed_s) {
                transform.set_if_neq(Transform::from_translation(sample.rect.center().extend(layer.z)));
                let size = Some(sample.rect.size());
                if panel.size != size || panel.rect != sample.texels {
                    panel.size = size;
                    panel.rect = sample.texels;
                }
            } else if panel.size.is_some() {
                panel.size = None;
            }
            continue;
        }

        if let Some(tiled) = tiled {
            let (size, rect) = tiled.sample(&layer, camera_xy, visible);
            if panel.size != Some(size) || panel.rect != Some(rect) {
                panel.size = Some(size);
                panel.rect = Some(rect);
            }
            transform.set_if_neq(Transform::from_translation(camera_xy.extend(layer.z)));
            continue;
        }

        // Write only when the viewport changed, so a settled panel makes no change
        // ticks.
        let panel_size = layer.panel_size(visible);
        if panel.size != Some(panel_size) {
            panel.size = Some(panel_size);
        }
        let travel = layer.travel_in(visible);
        if layer.travel != travel {
            layer.travel = travel;
        }
        let placed_from = if seen_through_a_portal(&layer) { camera_xy } else { camera_xy - carried(drawn_for, camera_xy) };
        sync_parallax_transform_from(&mut transform, &layer, camera_xy, placed_from);
        scroll_panel(&mut transform, wrap, panel.size, elapsed_s);
    }
}

/// Bind a plane sprite when a 2D camera draws the panel's layers.
pub(crate) fn bind_parallax_sprites(
    mut commands: Commands,
    cameras: Query<(&Camera, Option<&RenderLayers>), With<Camera2d>>,
    mut panels: Query<(Entity, &ParallaxPanel, Option<&RenderLayers>, &Visibility, Option<&mut Sprite>)>,
) {
    if panels.is_empty() {
        return;
    }
    let masks: Vec<_> = cameras.iter().filter_map(|(camera, layers)| {
        camera.is_active.then_some(layers.unwrap_or_default())
    }).collect();
    for (entity, panel, layers, visibility, sprite) in &mut panels {
        let wanted = *visibility != Visibility::Hidden && panel.size.is_some()
            && masks.iter().any(|mask| mask.intersects(layers.unwrap_or_default()));
        match (wanted, sprite) {
            (true, Some(mut sprite)) => panel.bind(&mut sprite),
            (true, None) => { commands.entity(entity).try_insert(panel.sprite()); }
            (false, Some(_)) => { commands.entity(entity).try_remove::<Sprite>(); }
            (false, None) => {}
        }
    }
}

#[cfg(feature = "portal_render")]
pub fn sync_portal_capture_parallax_layers(
    mut commands: Commands,
    active_session: Option<Res<ActiveSessionScope>>,
    time: Option<Res<Time>>,
    #[cfg(feature = "card_view")] card_settings: Option<Res<super::card_view::CardViewSettings>>,
    sources: Query<
        (
            Entity, &ParallaxPanel, &ParallaxLayerVisual, Option<&InRoomInstance>,
            Option<&ParallaxWrap>, Option<&TiledParallax>, Option<&SceneryLayout>,
        ),
        (
            Without<PortalCaptureParallaxLayerVisual>,
            Without<super::per_view::ViewCopy>,
        ),
    >,
    rigs: Query<(Entity, &PortalViewRig), Without<PortalCaptureParallaxLayerVisual>>,
    mut copies: Query<(
        Entity,
        &PortalCaptureParallaxLayerVisual,
        &mut ParallaxPanel,
        &mut Transform,
    )>,
) {
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    let elapsed_s = time.map_or(0.0, |time| time.elapsed_secs());
    let project = |layout: &SceneryLayout, rig: &PortalViewRig, wrap: Option<&ParallaxWrap>| {
        let center = rig.parallax_anchor();
        let height = rig.parallax_view_height()?;
        let visible = Rect::from_center_size(center, rig.parallax_visible_view()?);
        let eye = HeadOnEye::new(center, height);
        #[cfg(feature = "card_view")]
        let (eye, depth) = card_settings.as_deref().map_or((eye, layout.depth()), |settings| {
            (HeadOnEye { distance: settings.eye_distance(height), ..eye }, layout.depth() * settings.scenery_depth)
        });
        #[cfg(not(feature = "card_view"))]
        let depth = layout.depth();
        layout.project(eye, visible, depth, wrap, elapsed_s)
    };
    let place = |panel: &ParallaxPanel, layer: &ParallaxLayerVisual, rig: &PortalViewRig,
                 wrap: Option<&ParallaxWrap>, tiled: Option<&TiledParallax>, layout: Option<&SceneryLayout>| {
        if let Some(layout) = layout {
            if let Some(sample) = project(layout, rig, wrap) {
                let transform = Transform::from_translation(sample.rect.center().extend(layer.z));
                return (transform, ParallaxPanel { size: Some(sample.rect.size()), rect: sample.texels, ..panel.clone() });
            }
            return (Transform::default(), ParallaxPanel { size: None, rect: None, ..panel.clone() });
        }
        portal_backdrop_layout(panel, layer, rig, wrap, tiled, elapsed_s)
    };
    let belongs_to_capture = |rig: &PortalViewRig,
                              layer: &ParallaxLayerVisual,
                              stamp: Option<&InRoomInstance>| {
        stamp.is_none_or(|stamp| stamp.0 == rig.room()) && seen_through_a_portal(layer)
    };
    let mut live: HashSet<(Entity, Entity)> = HashSet::new();
    for (entity, copy, mut drawn_panel, mut transform) in &mut copies {
        let Ok((_, panel, source_layer, stamp, wrap, tiled, layout)) = sources.get(copy.source) else {
            commands.entity(entity).despawn();
            continue;
        };
        let Ok((_, rig)) = rigs.get(copy.rig) else {
            commands.entity(entity).despawn();
            continue;
        };
        if !belongs_to_capture(rig, source_layer, stamp) {
            commands.entity(entity).despawn();
            continue;
        }
        live.insert((copy.rig, copy.source));
        let (placed, panel) = place(panel, source_layer, rig, wrap, tiled, layout);
        drawn_panel.set_if_neq(panel);
        transform.set_if_neq(placed);
    }

    for (rig_entity, rig) in &rigs {
        for (source_entity, panel, source_layer, stamp, wrap, tiled, layout) in &sources {
            if live.contains(&(rig_entity, source_entity))
                || !belongs_to_capture(rig, source_layer, stamp)
            {
                continue;
            }
            let (transform, panel) = place(panel, source_layer, rig, wrap, tiled, layout);
            let mut entity = commands.spawn_session_scoped(
                session_scope,
                (
                    panel,
                    transform,
                    *source_layer,
                    PortalCaptureParallaxLayerVisual {
                        rig: rig_entity,
                        source: source_entity,
                    },
                    RenderLayers::from_layers(&[rig.parallax_layer()]),
                    RoomVisual,
                    Name::new(format!(
                        "Portal capture parallax layer {} ({})",
                        rig.parallax_layer(),
                        rig.channel().name()
                    )),
                ),
            );
            if let Some(layout) = layout {
                entity.insert(*layout);
            }
            if let Some(wrap) = wrap {
                entity.insert(*wrap);
            }
        }
    }
}

/// Size and place the backdrop for the full mapped view. A capture crop
/// changes which part of the panel is drawn, with the same size and travel.
#[cfg(feature = "portal_render")]
fn portal_backdrop_layout(
    panel: &ParallaxPanel,
    source: &ParallaxLayerVisual,
    rig: &PortalViewRig,
    wrap: Option<&ParallaxWrap>,
    tiled: Option<&TiledParallax>,
    elapsed_s: f32,
) -> (Transform, ParallaxPanel) {
    let anchor = rig.parallax_anchor();
    if let Some(tiled) = tiled {
        let mut panel = panel.clone();
        if let Some(visible) = rig.parallax_visible_view() {
            let (size, rect) = tiled.sample(source, anchor, visible);
            panel.size = Some(size);
            panel.rect = Some(rect);
        }
        return (Transform::from_translation(anchor.extend(source.z)), panel);
    }
    let mut layer = *source;
    let panel_size = if let Some(visible) = rig.parallax_visible_view() {
        layer.travel = layer.travel_in(visible);
        Some(layer.panel_size(visible))
    } else {
        panel.size
    };
    let mut transform = Transform::default();
    sync_parallax_transform_to_camera(&mut transform, &layer, anchor);
    scroll_panel(&mut transform, wrap, panel_size, elapsed_s);
    (transform, ParallaxPanel { size: panel_size, ..panel.clone() })
}

/// Is a panel part of what a portal shows? The backdrop is behind the play, on
/// both sides of a portal, so a capture draws the far side's. The foreground
/// is between the eye and the play: it is in front of the portal, not through
/// it, and the main camera draws it over the window already. A capture that
/// drew it too showed it twice, and the far side's copy jumped to the near
/// side's at a crossing.
pub(super) fn seen_through_a_portal(layer: &ParallaxLayerVisual) -> bool {
    layer.z < FOREGROUND_PARALLAX_Z
}

#[cfg(any(feature = "portal_render", test))]
fn sync_parallax_transform_to_camera(transform: &mut Transform, layer: &ParallaxLayerVisual, camera_xy: Vec2) {
    sync_parallax_transform_from(transform, layer, camera_xy, camera_xy);
}

/// A panel over the camera at `camera_xy`, slid as a camera at `placed_from`
/// slides it. The two differ only for the foreground just after a portal
/// carried the camera ([`ambition_portal2d_presentation::PortalParallaxCarry`]).
fn sync_parallax_transform_from(
    transform: &mut Transform,
    layer: &ParallaxLayerVisual,
    camera_xy: Vec2,
    placed_from: Vec2,
) {
    let camera_xy_for_slide = placed_from;
    // `camera_xy` is centred (−size/2 ..= +size/2), so add 0.5 after dividing by
    // the full `world_size`. Without it the clamp flattens the left half of the
    // room to 0 and the backdrop stops moving there.
    let tx = if layer.world_size.x > 1.0 {
        (camera_xy_for_slide.x / layer.world_size.x + 0.5).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let ty = if layer.world_size.y > 1.0 {
        (camera_xy_for_slide.y / layer.world_size.y + 0.5).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let centered = Vec2::new(tx * 2.0 - 1.0, ty * 2.0 - 1.0);
    let offset = Vec2::new(
        -centered.x * layer.travel.x * layer.factor.x,
        -centered.y * layer.travel.y * layer.factor.y,
    );
    transform.translation.x = camera_xy.x + offset.x;
    transform.translation.y = camera_xy.y + offset.y;
    transform.translation.z = layer.z;
}

#[cfg(all(test, feature = "portal_render"))]
mod tests {
    use super::*;

    #[test]
    fn a_scaling_portal_keeps_the_backdrops_screen_size_and_scroll() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            insert_live_room_component, LiveRoomInstance,
        };
        use ambition_portal2d_presentation as portal;

        let world_size = Vec2::new(1000.0, 600.0);
        let visible = Vec2::new(800.0, 450.0);
        let left = portal::PortalChannel::Authored(portal::PortalChannelColor::Purple);
        let right = portal::PortalChannel::Authored(portal::PortalChannelColor::Yellow);
        let mut layer = ParallaxLayerVisual {
            factor: Vec2::new(0.5, 0.4),
            z: -17.0,
            panel_scale: 1.3,
            travel: Vec2::ZERO,
            world_size,
        };
        layer.travel = layer.travel_in(visible);

        for (channel, eye_x, scale) in [(left, 460.0, 0.5), (right, 570.0, 2.0)] {
            let mut app = App::new();
            insert_live_room_component(
                app.world_mut(),
                ae::RoomGeometry(ae::World::new("scaling door", world_size, Vec2::ZERO, vec![])),
            );
            let eye = Vec2::new(eye_x, 265.0);
            let observer = app.world_mut().spawn_empty().id();
            let mut observers = portal::PortalObserverViews::default();
            observers
                .of_mut(observer)
                .capture(eye, eye, eye, visible, 0.0, 0, None);
            app.insert_resource(observers)
                .insert_resource(portal::PortalViewers::one(portal::PortalViewer {
                    present: true,
                    observer: Some(observer),
                    eye,
                    room: Some(LiveRoomInstance::ACTIVATION),
                    half_size: Vec2::splat(12.0),
                    ..default()
                }))
                .insert_resource(portal::PortalEffectSelection {
                    active: portal::PortalVisualEffect::ViewCones,
                })
                .insert_resource(portal::PortalViewConeConfig {
                    mode: portal::PortalViewConeMode::Static,
                    ..default()
                })
                .init_resource::<portal::PortalCaptureQualityBudget>()
                .init_resource::<Assets<Image>>()
                .init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<portal::PortalClipMaterial>>()
                .init_resource::<Time>()
                .add_systems(
                    Update,
                    (portal::sync_portal_view_cones, sync_portal_capture_parallax_layers).chain(),
                )
                .add_systems(PostUpdate, bind_parallax_sprites);
            let world = app.world_mut();
            for (channel, x, normal, half_length) in [
                (left, 500.0, Vec2::NEG_X, 48.0),
                (right, 532.0, Vec2::X, 24.0),
            ] {
                world.spawn(
                    portal::PlacedPortal::fixed(channel, Vec2::new(x, 300.0), normal, half_length)
                        .unwrap(),
                );
            }
            let speed = 120.0;
            for slot in WRAP_SLOTS {
                world.spawn((
                    ParallaxPanel {
                        size: Some(layer.panel_size(visible)),
                        flip_x: slot.rem_euclid(2) == 1,
                        ..default()
                    },
                    layer,
                    ParallaxWrap { slot, speed_px_s: speed },
                ));
            }

            for step in 1..=2 {
                app.world_mut()
                    .resource_mut::<Time>()
                    .advance_by(std::time::Duration::from_millis(100));
                app.update();
                let world = app.world_mut();
                let mut copies = world.query::<(
                    &PortalCaptureParallaxLayerVisual, &ParallaxPanel, &Sprite, &Transform,
                )>();
                let mut shown: Vec<_> = copies
                    .iter(world)
                    .filter_map(|(copy, panel, sprite, transform)| {
                        let rig = world.get::<portal::PortalViewRig>(copy.rig)?;
                        let camera = world.get::<Camera>(copy.rig)?;
                        (rig.channel() == channel && camera.is_active)
                            .then_some((rig, panel, sprite, transform))
                    })
                    .collect();
                assert_eq!(shown.len(), WRAP_SLOTS.len());
                shown.sort_by(|a, b| a.3.translation.x.total_cmp(&b.3.translation.x));
                for ((rig, panel, sprite, transform), slot) in shown.into_iter().zip(WRAP_SLOTS) {
                    let anchor = rig.parallax_anchor();
                    let mapped_visible = visible * scale;
                    assert_eq!(rig.parallax_visible_view(), Some(mapped_visible));
                    let size = panel.size.unwrap();
                    assert!((size / mapped_visible).abs_diff_eq(layer.panel_size(visible) / visible, 1.0e-5));
                    assert_eq!(sprite.custom_size, panel.size);

                    let mut ordinary = Transform::default();
                    sync_parallax_transform_to_camera(&mut ordinary, &layer, anchor);
                    let scroll = step as f32 * 0.1 * speed;
                    let offset = Vec2::X * (slot as f32 * size.x + scroll);
                    let preview_offset = (transform.translation.truncate() - anchor - offset) / mapped_visible;
                    let ordinary_offset = (ordinary.translation.truncate() - anchor) / visible;
                    assert!(preview_offset.abs_diff_eq(ordinary_offset, 1.0e-5));
                    assert_eq!(panel.flip_x, slot.rem_euclid(2) == 1);
                    assert_eq!(sprite.flip_x, panel.flip_x);
                }
            }
        }
    }

    #[test]
    fn portal_capture_parallax_system_params_are_disjoint() {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(MinimalPlugins);
        app.add_systems(Update, sync_portal_capture_parallax_layers);

        app.update();
    }

    /// A portal shows the far side's backdrop, and not the foreground: the
    /// foreground is between the eye and the portal.
    #[test]
    fn a_portal_capture_draws_the_backdrop_and_not_the_foreground() {
        let layer = |z| ParallaxLayerVisual {
            factor: Vec2::ONE,
            z,
            panel_scale: 1.0,
            travel: Vec2::ZERO,
            world_size: Vec2::ONE,
        };
        assert!(seen_through_a_portal(&layer(-15.0)), "the nearest backdrop layer");
        assert!(!seen_through_a_portal(&layer(FOREGROUND_PARALLAX_Z)), "the foreground");
    }

    #[test]
    fn portal_captures_draw_only_their_own_rooms_backdrop() {
        use ambition_platformer2d_shared_tangle::lifecycle::{spawn_live_room, LiveRoomInstance};
        use ambition_portal2d_presentation as portal;

        let mut app = App::new();
        app.insert_resource(portal::PortalEffectSelection {
            active: portal::PortalVisualEffect::ViewCones,
        })
            .insert_resource(portal::PortalViewConeConfig {
                mode: portal::PortalViewConeMode::Static,
                ..default()
            })
            .insert_resource(portal::PortalCaptureQualityBudget { max_active_captures: 8 })
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<portal::PortalClipMaterial>>()
            .init_resource::<Time>()
            .add_systems(
                Update,
                (portal::sync_portal_view_cones, sync_portal_capture_parallax_layers).chain(),
            );
        let world_size = Vec2::new(1000.0, 600.0);
        let mut viewers = portal::PortalViewers::default();
        let mut source_for_room = bevy::platform::collections::HashMap::new();
        let world = app.world_mut();
        let rooms = [LiveRoomInstance::ACTIVATION, LiveRoomInstance::from_ordinal(1)];
        for (room, eyes) in rooms.into_iter().zip([&[300.0, 470.0][..], &[400.0][..]]) {
            let geometry = ae::World::new("portal backdrop test", world_size, Vec2::ZERO, vec![]);
            spawn_live_room(world, room, ae::RoomGeometry(geometry));
            let source = world
                .spawn((
                    InRoomInstance(room),
                    ParallaxPanel { size: Some(world_size), ..default() },
                    ParallaxLayerVisual {
                        factor: Vec2::ONE,
                        z: -17.0,
                        panel_scale: 1.0,
                        travel: Vec2::ZERO,
                        world_size,
                    },
                ))
                .id();
            source_for_room.insert(room, source);
            for (color, x, normal) in [
                (portal::PortalChannelColor::Purple, 500.0, Vec2::NEG_X),
                (portal::PortalChannelColor::Yellow, 532.0, Vec2::X),
            ] {
                let placed = portal::PlacedPortal::fixed(
                    portal::PortalChannel::Authored(color),
                    Vec2::new(x, 300.0),
                    normal,
                    48.0,
                )
                .unwrap();
                world.spawn((InRoomInstance(room), placed));
            }
            for x in eyes {
                assert!(viewers.publish(portal::PortalViewer {
                    present: true,
                    observer: Some(world.spawn_empty().id()),
                    room: Some(room),
                    eye: Vec2::new(*x, 300.0),
                    half_size: Vec2::splat(12.0),
                    ..default()
                }));
            }
        }
        app.insert_resource(viewers);
        for _ in 0..2 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(100));
            app.update();
        }
        let world = app.world_mut();
        let mut copies = world.query::<(&PortalCaptureParallaxLayerVisual, &RenderLayers)>();
        let mut captures = world.query::<(Entity, &portal::PortalViewRig, &Camera, &RenderLayers)>();
        let active: Vec<_> = captures
            .iter(world)
            .filter(|(_, _, camera, _)| camera.is_active)
            .collect();
        assert_eq!(active.len(), 6, "both portals capture for all three eyes");
        for (entity, capture, _, layers) in active {
            let shown: Vec<_> = copies
                .iter(world)
                .filter(|(_, copy_layers)| copy_layers.intersects(layers))
                .map(|(copy, _)| (copy.rig, copy.source))
                .collect();
            assert_eq!(shown, [(entity, source_for_room[&capture.room()])]);
        }
    }
}

/// A second biome gets its own backdrop, in a composition that is not the
/// shipped app.
#[cfg(test)]
mod theme_load_tests {
    use super::*;
    use ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog;
    use ambition_asset_manager::profile::AssetProfile;
    use ambition_platformer2d_shared_tangle::lifecycle::{SessionRoot, SessionScopeId};

    /// `AndroidBundle` always attempts a resolved load, so this test checks that
    /// the engine requests the art, not that a PNG exists on disk.
    fn packaged_catalog() -> Platformer2dAssetCatalog {
        let manifest = ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap();
        Platformer2dAssetCatalog::new(
            ambition_asset_manager::AmbitionAssetCatalog::new(manifest),
            AssetProfile::AndroidBundle,
        ).with_libraries(&ambition_sprite_sheet::test_support::shared_libraries()).unwrap()
    }

    /// One room, in a biome that is not the engine's default.
    fn room_set_in(theme_key: &str) -> ambition_platformer2d_world::rooms::RoomSet {
        let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
            "second_biome",
            ambition_platformer2d_core::World::new(
                "second_biome",
                ambition_platformer2d_core::Vec2::new(640.0, 480.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        room.metadata.visual_profile.parallax_theme = Some(theme_key.to_string());
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            "second_biome",
            vec![room],
            Vec::new(),
        )
    }

    /// The active room's theme is loaded by whoever presents it, in every
    /// composition. [`spawn_parallax_layers`] skips a layer with no handle, so a
    /// missing load gives a biome no sky, silently.
    #[test]
    fn a_room_in_a_second_biome_loads_its_own_parallax_theme() {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<Image>();
        app.insert_resource(GameAssets::default());
        app.insert_resource(packaged_catalog());
        let rooms = room_set_in("cave");
        // The live room root names which room of the set it is (OW1 cut 5e).
        let definition = rooms.activation_definition();
        app.world_mut().spawn((SessionRoot(SessionScopeId(1)), rooms));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(SessionScopeId(1)),
            definition,
        ));
        // Use the real plugin: a test that adds the system by hand cannot catch a missing registration.
        app.add_plugins(crate::platformer_presentation::SessionRoomVisualsPlugin);

        // Non-vacuity: nothing has this theme before the frame runs.
        assert!(app
            .world()
            .resource::<GameAssets>()
            .parallax_layers
            .get(ParallaxTheme::new("cave"), ParallaxLayerAsset::ALL[0])
            .is_none());

        app.update();

        assert!(
            app.world()
                .resource::<GameAssets>()
                .parallax_layers
                .get(ParallaxTheme::new("cave"), ParallaxLayerAsset::ALL[0])
                .is_some(),
            "the active room asked for the `cave` theme and nothing loaded it, \
             so every one of its layers would be skipped and the room would \
             draw no background at all"
        );
    }

    /// The layers move with the camera, in every composition. Otherwise a panel
    /// stays at the world origin and slides out of frame as the camera moves.
    ///
    /// The fixture spawns a local view as well as a camera, because the sync
    /// resolves a camera through its view (as `layout_world_labels` and
    /// `sync_actor_nameplates` do). `CameraObservationPlugin` spawns that view at
    /// plugin build time.
    #[test]
    fn the_backdrop_follows_the_camera_in_a_composition_that_is_not_the_app() {
        use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
        use ambition_sim_view::camera_snapshot::CameraViewport;
        use ambition_sim_view::{LocalView, LocalViewId, PresentsView};

        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<Image>();
        app.insert_resource(GameAssets::default());
        app.insert_resource(packaged_catalog());
        let rooms = room_set_in("cave");
        // The live room root names which room of the set it is (OW1 cut 5e).
        let definition = rooms.activation_definition();
        app.world_mut().spawn((SessionRoot(SessionScopeId(1)), rooms));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(SessionScopeId(1)),
            definition,
        ));
        app.add_plugins(crate::platformer_presentation::SessionRoomVisualsPlugin);

        let view = app
            .world_mut()
            .spawn((LocalView, LocalViewId(0), CameraViewport::default()))
            .id();
        // A camera well away from the origin, and one layer sitting at it.
        app.world_mut().spawn((
            MainCamera,
            PresentsView(view),
            Transform::from_xyz(900.0, 0.0, 0.0),
        ));
        let layer = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 0.0, -18.0),
                Visibility::Inherited,
                ParallaxPanel::default(),
                ParallaxLayerVisual {
                    factor: Vec2::splat(0.5),
                    z: -18.0,
                    panel_scale: 1.2,
                    travel: Vec2::ZERO,
                    world_size: Vec2::new(2000.0, 480.0),
                },
            ))
            .id();

        app.update();

        let moved = app.world().get::<Transform>(layer).unwrap().translation;
        assert!(
            moved.x != 0.0,
            "the layer never moved: the backdrop is pinned to the world origin \
             while the camera stands at x=900, which is what a composition \
             without `sync_parallax_layers` draws"
        );
    }

    /// And it does not touch `GameAssets` once the theme is in.
    #[test]
    fn a_theme_already_loaded_is_not_reloaded_every_frame() {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<Image>();
        app.insert_resource(GameAssets::default());
        app.insert_resource(packaged_catalog());
        let rooms = room_set_in("cave");
        // The live room root names which room of the set it is (OW1 cut 5e).
        let definition = rooms.activation_definition();
        app.world_mut().spawn((SessionRoot(SessionScopeId(1)), rooms));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(SessionScopeId(1)),
            definition,
        ));
        app.add_plugins(crate::platformer_presentation::SessionRoomVisualsPlugin);

        app.update();
        // A later frame: the theme is present, so it may not write the assets.
        // (`is_changed` read from outside a system is false after every
        // `update`, which clears the trackers; the write's tick is the witness.)
        let before = app.world().resource_ref::<GameAssets>().last_changed();
        app.update();
        assert_eq!(
            app.world().resource_ref::<GameAssets>().last_changed(),
            before,
            "the theme load ran again on a frame where nothing was missing"
        );
    }
}

/// Two views, two backdrops: each from its own camera and viewport.
#[cfg(test)]
mod parallax_travel_tests {
    use super::*;

    fn layer(world_w: f32) -> ParallaxLayerVisual {
        ParallaxLayerVisual {
            factor: Vec2::splat(1.0),
            z: 0.0,
            panel_scale: 1.0,
            travel: Vec2::new(100.0, 0.0),
            world_size: Vec2::new(world_w, 480.0),
        }
    }

    fn offset_at(camera_x: f32, world_w: f32) -> f32 {
        let mut t = Transform::default();
        sync_parallax_transform_to_camera(&mut t, &layer(world_w), Vec2::new(camera_x, 0.0));
        // The panel is at the camera plus a parallax offset, so only the offset is tested.
        t.translation.x - camera_x
    }

    /// The backdrop must travel across the whole room, not the right half.
    ///
    /// `camera_xy` is the centred camera transform (`camera.rs`:
    /// `center_world.x - size.x * 0.5`), so it runs −size/2 ..= +size/2 while
    /// `world_size` is the full span. Assert span and midpoint together: either
    /// alone passes for a broken mapping.
    #[test]
    fn the_backdrop_travels_the_full_width_of_the_room() {
        let w = 2000.0;
        let left = offset_at(-w / 2.0, w);
        let mid = offset_at(0.0, w);
        let right = offset_at(w / 2.0, w);

        assert!(
            (left - 100.0).abs() < 1e-3,
            "at the LEFT edge the backdrop should sit at one extreme of its \
             travel, got {left}"
        );
        assert!(
            (right + 100.0).abs() < 1e-3,
            "at the RIGHT edge it should sit at the other, got {right}"
        );
        assert!(
            mid.abs() < 1e-3,
            "at the room's centre the backdrop should be centred, got {mid}"
        );
    }

    /// A camera in the room's left half must move the backdrop.
    #[test]
    fn a_camera_in_the_left_half_still_moves_the_backdrop() {
        let w = 2000.0;
        let quarter = offset_at(-w / 4.0, w);
        let edge = offset_at(-w / 2.0, w);

        assert!(
            (quarter - edge).abs() > 1.0,
            "a quarter into the room reads the same as the far edge ({quarter} vs \
             {edge}) — the left half is pinned again"
        );
        assert!(
            quarter < edge,
            "travel should decrease monotonically from the left edge inward"
        );
    }
}

/// The air chase's sky (`sky_scroll`): it never stops moving and never shows
/// an edge.
#[cfg(test)]
mod wrapping_sky_tests {
    use super::*;

    /// At every moment of the scroll the four panels cover the view with no
    /// gap, and they move the way the scroll runs.
    #[test]
    fn the_wrapping_panels_always_cover_the_view_and_move_with_the_scroll() {
        let panel_w = 1000.0;
        let speed = -230.0;
        let view_half = panel_w * 0.5;
        for step in 0..400 {
            let t = step as f32 * 0.137;
            let mut spans: Vec<(f32, f32)> = WRAP_SLOTS
                .iter()
                .map(|slot| {
                    let x = wrapped_scroll_x(*slot, speed, t, panel_w);
                    (x - panel_w * 0.5, x + panel_w * 0.5)
                })
                .collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(spans[0].0 <= -view_half && spans[3].1 >= view_half, "the view's edge shows at {t}s: {spans:?}");
            for pair in spans.windows(2) {
                assert!((pair[0].1 - pair[1].0).abs() < 1e-2, "a gap between panels at {t}s: {spans:?}");
            }
        }
        // Between two moments inside one period, every panel moved by the
        // scroll.
        let (a, b) = (wrapped_scroll_x(0, speed, 1.0, panel_w), wrapped_scroll_x(0, speed, 1.5, panel_w));
        assert!((b - a - speed * 0.5).abs() < 1e-2, "the panel moved {} in half a second", b - a);
    }
}

#[cfg(test)]
mod two_views_one_backdrop_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::camera_layers::MainCamera;
    use ambition_sim_view::camera_snapshot::CameraViewport;
    use ambition_sim_view::{LocalView, LocalViewId, PresentedForView, PresentsView};
    use bevy::ecs::system::RunSystemOnce as _;

    /// A 2000-wide room, so the fraction is easy to check by hand.
    const WORLD_SIZE: Vec2 = Vec2::new(2000.0, 480.0);

    /// Bevy-space camera x. Bevy space is centred, so a 2000-wide room runs
    /// −1000 ..= +1000. `tx = −500/2000 + 0.5 = 0.25`, so `centered.x = −0.5` and
    /// the panel moves right by half its travel budget. The value is inside the
    /// clamp at both ends, so no expectation tests the clamp.
    const CAMERA_X: f32 = -500.0;

    /// The far camera: `tx = 500/2000 + 0.5 = 0.75`, `centered.x = +0.5`, so its
    /// panel is pulled LEFT by half its budget — the mirror image of `CAMERA_X`.
    const FAR_CAMERA_X: f32 = 500.0;

    fn viewport(w: f32, h: f32) -> CameraViewport {
        CameraViewport {
            px: Vec2::new(w, h),
            origin_px: Vec2::ZERO,
        }
    }

    fn spawn_view(world: &mut World, id: u8, viewport: CameraViewport) -> Entity {
        world.spawn((LocalView, LocalViewId(id), viewport)).id()
    }

    fn spawn_camera(world: &mut World, view: Entity, x: f32) {
        world.spawn((
            MainCamera,
            PresentsView(view),
            Transform::from_xyz(x, 0.0, 0.0),
        ));
    }

    /// `panel_scale = 2.0` and `factor = 1.0` make the numbers exact: the panel is
    /// twice the longer viewport side, and the whole travel budget is used.
    fn spawn_panel(world: &mut World, view: Option<Entity>) -> Entity {
        let mut panel = world.spawn((
            ParallaxPanel::default(),
            Transform::from_xyz(0.0, 0.0, -18.0),
            Visibility::Inherited,
            ParallaxLayerVisual {
                factor: Vec2::splat(1.0),
                z: -18.0,
                panel_scale: 2.0,
                travel: Vec2::ZERO,
                world_size: WORLD_SIZE,
            },
        ));
        if let Some(view) = view {
            panel.insert(PresentedForView(view));
        }
        panel.id()
    }

    /// The sights are published from the views and cameras, then the system runs.
    fn sync_parallax(world: &mut World) {
        world.init_resource::<crate::rendering::per_view::ViewSights>();
        world.run_system_once(crate::rendering::per_view::publish_view_sights).expect("the sights publish");
        world.run_system_once(sync_parallax_layers).expect("sync runs");
    }

    fn mirror_parallax(world: &mut World) {
        world.init_resource::<crate::rendering::per_view::ViewSights>();
        world.run_system_once(crate::rendering::per_view::publish_view_sights).expect("the sights publish");
        world
            .run_system_once(crate::rendering::per_view::mirror_for_each_view::<ParallaxLayerVisual>)
            .expect("the mirror runs");
    }

    fn panel_x(world: &World, panel: Entity) -> f32 {
        world
            .entity(panel)
            .get::<Transform>()
            .expect("a panel keeps its transform")
            .translation
            .x
    }

    /// The backdrop of a room is mirrored or not by its name, the same each
    /// time, about half of the rooms each way, and never for a theme whose
    /// look registers a second sky on it.
    #[test]
    fn a_room_mirrors_its_backdrop_by_its_name() {
        let rooms = ["scroll_lab", "crawl_lab", "morph_lab", "ladder_lab", "portal_lab", "tiny_chamber", "square_arena", "vertical_shaft", "quest_lab", "switch_lab", "cutscene_lab", "sanic_sandbox"];
        let mirrored = rooms.iter().filter(|name| room_mirrors_its_backdrop(name, false)).count();
        assert!((3..=9).contains(&mirrored), "{mirrored} of {} are mirrored", rooms.len());
        assert_eq!(
            room_mirrors_its_backdrop("scroll_lab", false),
            room_mirrors_its_backdrop("scroll_lab", false)
        );
        assert!(rooms.iter().all(|name| !room_mirrors_its_backdrop(name, true)));
    }

    /// A panel is sized against what its camera shows of the world, not against
    /// the pixels of its viewport. The play camera shows 640 by 360 of the world
    /// in a viewport of 1600 by 900 (scale 0.4): a panel of `panel_scale` 2 is
    /// 1280 across. Sized in pixels it was 3200, and the view showed the middle
    /// fifth of the art. The control is a camera with no projection, which
    /// shows a world unit for each pixel.
    #[test]
    fn a_panel_is_sized_against_what_its_camera_shows_of_the_world() {
        let mut world = World::new();
        let zoomed = spawn_view(&mut world, 0, viewport(1600.0, 900.0));
        let plain = spawn_view(&mut world, 1, viewport(1600.0, 900.0));
        world.spawn((
            MainCamera,
            PresentsView(zoomed),
            Transform::from_xyz(CAMERA_X, 0.0, 0.0),
            Projection::Orthographic(OrthographicProjection { scale: 0.4, ..OrthographicProjection::default_2d() }),
        ));
        spawn_camera(&mut world, plain, CAMERA_X);
        let zoomed_panel = spawn_panel(&mut world, Some(zoomed));
        let plain_panel = spawn_panel(&mut world, Some(plain));

        sync_parallax(&mut world);

        let size = |panel: Entity| world.entity(panel).get::<ParallaxPanel>().unwrap().size;
        assert_eq!(size(plain_panel), Some(Vec2::splat(3200.0)), "control: a unit for each pixel");
        assert_eq!(size(zoomed_panel), Some(Vec2::splat(1280.0)), "twice the 640 units the camera shows");
        let travel = world.entity(zoomed_panel).get::<ParallaxLayerVisual>().unwrap().travel;
        assert_eq!(travel, Vec2::new(320.0, 460.0), "and it slides inside what the camera shows");
    }

    /// A panel is sized and offset by its own view's viewport, not a window global.
    ///
    /// The views have different viewports and the same camera position, so only
    /// the viewport can make the results differ. Neither is 1600x900, so a build
    /// that reads the window constants fails both.
    ///
    /// - view A: 800x400 → panel `2*800 = 1600`, `travel.x = (1600-800)/2 = 400`
    /// - view B: 400x400 → panel `2*400 = 800`,  `travel.x = (800-400)/2 = 200`
    ///
    /// At `CAMERA_X` the offset is `+travel.x/2`, so A draws at `-500+200 = -300`
    /// and B at `500+100 = 600`.
    #[test]
    fn each_view_sizes_its_panel_from_its_own_viewport() {
        let mut world = World::new();
        let wide = spawn_view(&mut world, 0, viewport(800.0, 400.0));
        let narrow = spawn_view(&mut world, 1, viewport(400.0, 400.0));
        // Same camera position for both, so any difference comes from the viewport.
        spawn_camera(&mut world, wide, CAMERA_X);
        spawn_camera(&mut world, narrow, CAMERA_X);
        let wide_panel = spawn_panel(&mut world, Some(wide));
        let narrow_panel = spawn_panel(&mut world, Some(narrow));

        sync_parallax(&mut world);

        let size = |panel: Entity| world.entity(panel).get::<ParallaxPanel>().unwrap().size;
        assert_eq!(
            size(wide_panel),
            Some(Vec2::splat(1600.0)),
            "the wide view's panel must be twice ITS OWN longer side (800), not \
             twice a window constant"
        );
        assert_eq!(
            size(narrow_panel),
            Some(Vec2::splat(800.0)),
            "and the narrow view's twice its own (400) — one window-derived size \
             would have given both the same panel"
        );

        let travel = |panel: Entity| {
            world
                .entity(panel)
                .get::<ParallaxLayerVisual>()
                .unwrap()
                .travel
        };
        assert_eq!(travel(wide_panel).x, 400.0);
        assert_eq!(travel(narrow_panel).x, 200.0);

        assert_eq!(
            panel_x(&world, wide_panel),
            -300.0,
            "the wide view's backdrop is offset by ITS travel budget"
        );
        assert_eq!(
            panel_x(&world, narrow_panel),
            -400.0,
            "and the narrow view's by its own"
        );
    }

    /// Each panel follows the camera that draws it.
    ///
    /// Both views have the same viewport, so only the presenting camera separates
    /// the results. The near camera pushes its panel right (`500 + 400/2 = 700`);
    /// the far one pulls it left (`1500 - 400/2 = 1300`).
    ///
    /// The second run swaps only which view each camera presents, and the two
    /// backdrops must swap too. A "first camera the archetype yields" build passes
    /// the first run and fails the second.
    #[test]
    fn each_panel_follows_the_camera_of_the_view_it_belongs_to() {
        for first_presents_lower in [true, false] {
            let mut world = World::new();
            let lower = spawn_view(&mut world, 0, viewport(800.0, 400.0));
            let upper = spawn_view(&mut world, 1, viewport(800.0, 400.0));
            let presented = if first_presents_lower {
                [lower, upper]
            } else {
                [upper, lower]
            };
            spawn_camera(&mut world, presented[0], CAMERA_X);
            spawn_camera(&mut world, presented[1], FAR_CAMERA_X);
            let panels = presented.map(|view| spawn_panel(&mut world, Some(view)));

            sync_parallax(&mut world);

            assert_eq!(
                panel_x(&world, panels[0]),
                -300.0,
                "the panel of the view the NEAR camera presents must be placed \
                 against that camera"
            );
            assert_eq!(
                panel_x(&world, panels[1]),
                300.0,
                "and the FAR camera's view's panel against the far camera — one \
                 shared panel synced to `the` main camera cannot hold both numbers"
            );
        }
    }

    /// An unresolvable panel draws nothing. It does not draw at the world origin.
    ///
    /// A panel is unresolvable in two ordinary cases (under an adaptive split layout):
    ///
    /// - it names no view while several exist, so `ViewsOnHand` refuses to guess;
    /// - it names a view that no camera presents this frame.
    #[test]
    fn a_panel_with_no_resolvable_camera_is_hidden_rather_than_drawn_at_the_origin() {
        let mut world = World::new();
        let lower = spawn_view(&mut world, 0, viewport(800.0, 400.0));
        let upper = spawn_view(&mut world, 1, viewport(800.0, 400.0));
        spawn_camera(&mut world, lower, CAMERA_X);

        let unkeyed = spawn_panel(&mut world, None);
        let orphan = spawn_panel(&mut world, Some(upper));
        // Non-vacuity: a resolvable panel is placed in the same run, so "hide
        // everything" fails.
        let drawn = spawn_panel(&mut world, Some(lower));

        sync_parallax(&mut world);

        for (panel, why) in [
            (
                unkeyed,
                "a panel naming no view while two exist must decline: picking one \
                 is the arbitrary process-global this seam exists to delete",
            ),
            (
                orphan,
                "a panel whose view no camera presents has nobody to follow, and a \
                 full-screen sky left at the world origin looks like a level bug",
            ),
        ] {
            assert_eq!(
                *world.entity(panel).get::<Visibility>().unwrap(),
                Visibility::Hidden,
                "{why}"
            );
            assert_eq!(
                world.entity(panel).get::<ParallaxPanel>().unwrap().size,
                None,
                "an undrawn panel must not be sized against somebody else's \
                 viewport either"
            );
            assert_eq!(
                panel_x(&world, panel),
                0.0,
                "and it is left where it was rather than dragged to another \
                 view's camera"
            );
        }

        assert_eq!(
            *world.entity(drawn).get::<Visibility>().unwrap(),
            Visibility::Inherited,
            "the resolvable panel must still be drawn, or the assertions above \
             are satisfied by a system that hides everything"
        );
        assert_eq!(
            panel_x(&world, drawn),
            -300.0,
            "and it must have been placed against its own camera"
        );
    }

    /// A second view gets its own panel set; the first view keeps the entity the
    /// room spawned.
    ///
    /// One view must stay one entity per layer, so a one-view game does not
    /// allocate two sprites per layer.
    #[test]
    fn the_mirror_claims_the_root_and_copies_it_once_per_extra_view() {
        let mut world = World::new();
        let lower = spawn_view(&mut world, 0, viewport(800.0, 400.0));
        let root = spawn_panel(&mut world, None);

        mirror_parallax(&mut world);

        assert_eq!(
            world
                .entity(root)
                .get::<PresentedForView>()
                .map(|key| key.0),
            Some(lower),
            "one view claims the room's own panel rather than being handed a copy"
        );
        let mut panels = world.query_filtered::<Entity, With<ParallaxLayerVisual>>();
        assert_eq!(
            panels.iter(&world).count(),
            1,
            "a single-view composition must draw the panel it already had and \
             allocate nothing else"
        );

        // A second view appears.
        let upper = spawn_view(&mut world, 1, viewport(800.0, 400.0));
        mirror_parallax(&mut world);

        let mut keyed = world.query::<(&ParallaxLayerVisual, &PresentedForView)>();
        let mut owners: Vec<Entity> = keyed.iter(&world).map(|(_, key)| key.0).collect();
        owners.sort();
        let mut expected = vec![lower, upper];
        expected.sort();
        assert_eq!(
            owners, expected,
            "two views must own one panel each — no view without a backdrop, and \
             no backdrop belonging to nobody"
        );

        // And the second view goes away again.
        world.entity_mut(upper).despawn();
        mirror_parallax(&mut world);
        let mut panels = world.query_filtered::<Entity, With<ParallaxLayerVisual>>();
        let survivors: Vec<Entity> = panels.iter(&world).collect();
        assert_eq!(
            survivors,
            vec![root],
            "a retired view's copy is DESPAWNED, not left keyed to a view that is \
             gone — an orphan copy still draws while falling out of every query \
             that selects by view"
        );
    }

    fn framing(world: &mut World, view: Entity, room: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance) {
        world.entity_mut(view).insert(ambition_sim_view::camera_snapshot::ResolvedCameraSnapshot(Some(
            ambition_sim_view::camera_snapshot::ResolvedCameraFrame {
                snapshot: Default::default(),
                follow_world: Default::default(),
                room,
            },
        )));
    }

    /// The views each panel is drawn for, and whether it shows: `(room, view, shown)`.
    fn drawn(world: &mut World) -> Vec<(u32, Entity, bool)> {
        let mut panels = world.query::<(
            &ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance,
            &PresentedForView,
            &Visibility,
        )>();
        let mut rows: Vec<_> = panels
            .iter(world)
            .map(|(stamp, key, visibility)| (stamp.0.ordinal(), key.0, *visibility != Visibility::Hidden))
            .collect();
        rows.sort();
        rows
    }

    /// Two players in two live rooms: each view draws its own room's sky and
    /// not the other's (V4c).
    ///
    /// Each live room presents its own panel, stamped with its room. View A
    /// frames the first room and view B the second, so each panel has one
    /// drawer and nothing is copied. The control is the same two panels with
    /// both views in the first room: the first room's panel is drawn by both
    /// (one copy), and the second room's panel, which no view frames, is
    /// hidden.
    #[test]
    fn each_view_draws_only_the_sky_of_the_room_it_frames() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
        let first = LiveRoomInstance::ACTIVATION;
        let second = first.next();
        let mut world = World::new();
        let a = spawn_view(&mut world, 0, viewport(800.0, 400.0));
        let b = spawn_view(&mut world, 1, viewport(800.0, 400.0));
        spawn_camera(&mut world, a, CAMERA_X);
        spawn_camera(&mut world, b, FAR_CAMERA_X);
        for room in [first, second] {
            let panel = spawn_panel(&mut world, None);
            world.entity_mut(panel).insert(InRoomInstance(room));
        }
        let settle = |world: &mut World| {
            for _ in 0..2 {
                mirror_parallax(world);
                sync_parallax(world);
            }
        };

        // Control: both views in the first room.
        framing(&mut world, a, first);
        framing(&mut world, b, first);
        settle(&mut world);
        let mut expected = vec![(0, a, true), (0, b, true), (1, a, false)];
        expected.sort();
        assert_eq!(
            drawn(&mut world),
            expected,
            "control: two views of one room both draw its sky, and the sky of a \
             room nobody frames is hidden"
        );

        // Bob goes into the second room.
        framing(&mut world, b, second);
        settle(&mut world);
        let mut expected = vec![(0, a, true), (1, b, true)];
        expected.sort();
        assert_eq!(
            drawn(&mut world),
            expected,
            "each view must draw the sky of the room it frames, and only that one"
        );
    }
}

#[cfg(test)]
mod theme_residency_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::SessionRoot;

    fn hub_room_set() -> ambition_platformer2d_world::rooms::RoomSet {
        let mut room = ambition_platformer2d_world::rooms::RoomSpec::new(
            "hub_room",
            ambition_platformer2d_core::World::new(
                "hub_room",
                ambition_platformer2d_core::Vec2::new(640.0, 480.0),
                ambition_platformer2d_core::Vec2::new(16.0, 16.0),
                Vec::new(),
            ),
        );
        room.metadata.visual_profile.parallax_theme = Some("hub".to_string());
        ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            "hub_room",
            vec![room],
            Vec::new(),
        )
    }

    fn hub_is_resident(app: &App) -> bool {
        app.world()
            .resource::<GameAssets>()
            .parallax_layers
            .resident_themes()
            .contains(&ParallaxTheme::new("hub"))
    }

    /// A theme the residency policy evicted loads again while its room is active.
    ///
    /// Reset Sandbox rebuilds the room without a door transition. A memo of
    /// themes "already attempted" outlived the eviction, so the hub's backdrop
    /// never came back and the black grid showed through.
    #[test]
    fn an_evicted_theme_loads_again_while_its_room_is_active() {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy::asset::AssetPlugin::default());
        app.init_asset::<bevy::image::Image>();
        app.insert_resource(
            ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog::new(
                ambition_asset_manager::AmbitionAssetCatalog::new(
                    ambition_sprite_sheet::test_support::shared_libraries().asset_manifest().unwrap(),
                ),
                ambition_asset_manager::AssetProfile::AndroidBundle,
            ).with_libraries(&ambition_sprite_sheet::test_support::shared_libraries()).unwrap(),
        );
        app.init_resource::<GameAssets>();
        let mut active = ActiveSessionScope::default();
        let scope = active.begin();
        app.insert_resource(active);
        let rooms = hub_room_set();
        // The live room root names which room of the set it is (OW1 cut 5e).
        let definition = rooms.activation_definition();
        app.world_mut().spawn((SessionRoot(scope), rooms));
        app.world_mut().spawn((
            ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(scope),
            definition,
        ));
        app.add_systems(bevy::prelude::Update, ensure_active_room_parallax_theme);

        app.update();
        assert!(hub_is_resident(&app), "the active room's theme loads");

        app.world_mut()
            .resource_mut::<GameAssets>()
            .parallax_layers
            .retain_themes(|_| false);
        assert!(!hub_is_resident(&app), "the eviction applied");
        app.update();
        assert!(
            hub_is_resident(&app),
            "an evicted theme must load again while its room is active"
        );
    }
}
