//! Fire on the current body appearance.

use ambition_persistence::settings::{ActorGlowQuality, ResolvedVisualQuality};
use ambition_platformer2d_shared_tangle::gameplay_presentation::CastsLight;
use ambition_platformer2d_core::sim_random::sim_salt_for_name;
use ambition_platformer2d_shared_tangle::lifecycle::{
    InRoomInstance, LiveRoomInstance, PresentationOf, RoomFreeze, SessionScopedEntity, SessionSpawnScope,
    SpawnSessionScopedExt,
};
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_sprite_fx::{place_anchored_quad, SpriteFrameBasis};
use ambition_sprite_sheet::character::rigged::{
    ComposedBodyDemand, ComposedBodyDemandSet,
};
use ambition_vfx::{
    ignition::{AuraStyle, FlameDirection, FlameForm, FlamePalette, IgnitionLook},
    ignition_art::{FireBed, FireDepth, IgnitionRegions},
    ignition_leases::IgnitionLeases,
};
use bevy::{
    image::TextureAtlasLayout,
    prelude::*,
    reflect::TypePath,
    render::{render_resource::AsBindGroup, RenderApp},
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
};

use super::actor_glow::ActorGlowMaterial;
use super::actors::rigged::{RiggedLocalSample, RiggedPresentation, RiggedPresentedBy};
use super::body_image::{BodyImageSource, BodySurfaceOverlay, WithBodyImageSource};
use super::ignition_crop::{composed_body_bounds, crop};
use super::ignition_part::one_part;
use super::ignition_projection::{project, DesiredIgnition, IgnitionProjection};
use super::planar_mesh::{install_planar_mesh_2d, PlanarUnitQuad, PreparedPlanarMesh};

const BODY_RIM_DEPTH: f32 = 0.7;
/// How long coals take to heat and to cool, in seconds.
const COALS_HEAT_S: f32 = 1.2;
const COALS_COOL_S: f32 = 8.0;
/// How long a new fire takes to catch across its bed.
const CATCH_S: f32 = 1.1;
/// How far smoke rises, against the height of the authored flames.
const SMOKE_RISE: f32 = 1.7;
/// The depth of the light a fire throws on its room: over the bodies in it.
const FIRELIGHT_Z: f32 = ambition_platformer2d_core::config::WORLD_Z_PLAYER + 5.0;
const FIRELIGHT_STRENGTH: f32 = 0.12;
/// Over the fire's own prop, under the next one in the room.
const OWN_DEPTH: f32 = super::world::SCENERY_Z_STEP * 0.5;
/// A bed's thickness against the height of its flames: the shader finds the
/// bed by steps of the reach, and its fewest are five.
const BED_DEPTH: f32 = 0.25;
const FULL_ALPHA_STEPS: u8 = 18;
const MAX_COMPOSED_IGNITIONS: usize = 4;
const _: () = assert!(BODY_RIM_DEPTH < super::hit_flash::FLASH_OVERLAY_Z_BIAS);

pub(super) fn install(app: &mut App) {
    if app.get_sub_app(RenderApp).is_none() || !app.world().contains_resource::<Assets<Mesh>>() {
        return;
    }
    ambition_sprite_fx::install_mesh_fragment_shader(app);
    bevy::asset::embedded_asset!(app, "ignition.wgsl");
    let server = app.world().get_resource::<AssetServer>().cloned();
    let empty = app.world_mut().resource_mut::<Assets<Image>>().add(Image::transparent());
    let auras = AURA_SHEETS.map(|(style, path)| (style, FireSheet::new(path)));
    let solid = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
    app.insert_resource(FlameAtlas { server, empty, tongues: FireSheet::new(FLAME_TONGUES), auras, solid });
    app.add_plugins(Material2dPlugin::<IgnitionMaterial>::default());
    install_planar_mesh_2d::<IgnitionMaterial>(app);
    #[cfg(feature = "card_view")]
    super::card_view::install_card_mesh_material::<IgnitionMaterial>(app);

    use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
    app.init_resource::<IgnitionProjection>().add_systems(
        Update,
        project
            .after(super::BossOverlaySet)
            .in_set(super::IgnitionProjectionSet)
            .in_set(Platformer2dSimulationPhase::PresentationVisualSync),
    );
    app.add_systems(
        Update,
        declare_ignition_demand
            .after(super::IgnitionProjectionSet)
            .in_set(ComposedBodyDemandSet)
            .run_if(ignition_is_wanted.or_else(any_with_component::<IgnitionOverlay>)),
    );
    app.add_systems(
        Update,
        sync_ignition
            .after(super::IgnitionProjectionSet)
            .after(super::ActorOverlaySet)
            .after(super::actors::animate_props)
            .after(super::actors::rigged::RiggedDriveSet)
            .in_set(super::BodyOwnedDrawableSync)
            .in_set(Platformer2dSimulationPhase::PresentationVisualSync)
            .run_if(ignition_is_wanted.or_else(any_with_component::<IgnitionOverlay>)),
    );
    app.add_systems(
        Update,
        sync_firelight
            .after(sync_ignition)
            .in_set(Platformer2dSimulationPhase::PresentationVisualSync)
            .run_if(
                resource_exists::<Assets<ActorGlowMaterial>>
                    .and_then(any_with_component::<IgnitionOverlay>.or_else(any_with_component::<Firelight>)),
            ),
    );
}

#[derive(Resource)]
struct FlameAtlas {
    server: Option<AssetServer>,
    /// The texture of an app with no asset server.
    empty: Handle<Image>,
    tongues: FireSheet,
    auras: [(AuraStyle, FireSheet); AURA_SHEETS.len()],
    /// One opaque texel: the body a fire bed burns on.
    solid: Handle<Image>,
}

/// The authored flame tongues (`targets/props/flame_tongues.py` in the sprite
/// renderer): 16 frames x 3 shapes, the whole flame, its middle and its core
/// in red, green and blue. The shader's `SHEET_CELLS` names that grid. It is
/// data, so it is not read as sRGB, and it is filtered linearly. An app with
/// no asset server (a headless test) gets an empty texture and draws no tongue.
const FLAME_TONGUES: &str = "sprites/full/entities/flame_tongues.png";

/// The authored frames of each style of aura (`targets/props/power_aura.py`):
/// the shares of a look's edge, middle, core and spark in the four channels.
/// Read as the tongues are.
const AURA_SHEETS: [(AuraStyle, &str); 7] = [
    (AuraStyle::Burst, "sprites/full/entities/aura_burst.png"),
    (AuraStyle::Corona, "sprites/full/entities/aura_corona.png"),
    (AuraStyle::Surge, "sprites/full/entities/aura_surge.png"),
    (AuraStyle::Shroud, "sprites/full/entities/aura_shroud.png"),
    (AuraStyle::Instinct, "sprites/full/entities/aura_instinct.png"),
    (AuraStyle::Drill, "sprites/full/entities/aura_drill.png"),
    (AuraStyle::Null, "sprites/full/entities/aura_null.png"),
];

/// A sheet that loads when a fire first draws it, and then stays. Together the
/// sheets are 8 million pixels, and most rooms burn with none of them.
struct FireSheet {
    path: &'static str,
    image: std::sync::OnceLock<Handle<Image>>,
}

impl FireSheet {
    fn new(path: &'static str) -> Self {
        Self { path, image: Default::default() }
    }
}

impl FlameAtlas {
    fn aura(&self, style: AuraStyle) -> Handle<Image> {
        self.auras.iter().find(|(named, _)| *named == style).map_or_else(Handle::default, |(_, sheet)| self.sheet(sheet))
    }

    fn sheet(&self, sheet: &FireSheet) -> Handle<Image> {
        use bevy::image::{ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
        let Some(server) = &self.server else { return self.empty.clone() };
        sheet
            .image
            .get_or_init(|| {
                server
                    .load_builder()
                    .with_settings(|settings: &mut ImageLoaderSettings| {
                        settings.is_srgb = false;
                        settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
                    })
                    .load(sheet.path)
            })
            .clone()
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
struct IgnitionMaterial {
    #[uniform(0)]
    uv_rect: Vec4,
    #[uniform(1)]
    bounds: Vec4,
    #[uniform(2)]
    frame: Vec4,
    #[uniform(3)]
    flow: Vec4,
    #[uniform(4)]
    edge: Vec4,
    #[uniform(5)]
    middle: Vec4,
    #[uniform(6)]
    core: Vec4,
    #[texture(7)]
    #[sampler(8)]
    image: Handle<Image>,
    #[uniform(9)]
    sampling: Vec4,
    #[texture(10)]
    #[sampler(11)]
    flame_sprites: Handle<Image>,
    /// The tongue's width and the crown, then for a bed: how far the fire has
    /// caught, and its form; the heat of its coals, its smoke, the height of
    /// its authored flames (0: not a bed), and its level.
    #[uniform(12)]
    shape: [Vec4; 2],
}

impl Material2d for IgnitionMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/ignition.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[cfg(feature = "card_view")]
impl super::card_view::CardMaterialSource for IgnitionMaterial {}

/// The art that supplies the alpha for this draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgnitionSample {
    Baked,
    Composed,
    Part,
}

/// Inspect a flame where the renderer uses it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct IgnitionDraw {
    pub sample: IgnitionSample,
    pub alpha_steps: u8,
    pub intensity: f32,
}

#[derive(Component)]
struct IgnitionOverlay {
    serial: u64,
    /// The place in [`IgnitionRegions::Beds`]; 0 for a fire on the outline.
    bed: usize,
    depth: FireDepth,
    time: f32,
    intensity: f32,
    palette: FlamePalette,
    look: IgnitionLook,
    regions: IgnitionRegions,
    gravity: Option<Vec2>,
    relative_air: Vec2,
    coals: Coals,
}

/// The parts of a bed's fire that outlast its flames or run before them.
#[derive(Clone, Copy, Default)]
struct Coals {
    heat: f32,
    smoke: f32,
    /// How far from the middle of its bed the fire has caught, 0 to 1.
    caught: f32,
}

impl Coals {
    /// A fire that burned at `intensity` before anyone came in.
    fn settled(intensity: f32) -> Self {
        let on = if intensity > 0.0 { 1.0 } else { 0.0 };
        Self { heat: intensity.min(1.0), smoke: 0.0, caught: on }
    }

    fn advance(&mut self, wanted: f32, intensity: f32, dt: f32) {
        let step = if intensity > self.heat { dt / COALS_HEAT_S } else { dt / COALS_COOL_S };
        self.heat += (intensity.min(1.0) - self.heat).clamp(-step, step);
        let smoke = if wanted > 0.0 { 0.0 } else { self.heat * (1.0 - intensity.min(1.0)) };
        self.smoke += (smoke - self.smoke) * (1.0 - (-2.5 * dt).exp());
        self.caught = if wanted > 0.0 {
            (self.caught + dt / CATCH_S).min(1.0)
        } else {
            self.caught.min(intensity * 1.4)
        };
    }
}

/// The height of a bed's flames at `level`, against the authored height. A
/// low fire keeps enough height to read, and a roaring one stays in its hearth.
fn level_height(level: f32) -> f32 {
    if level <= 1.0 { level.max(0.0).powf(0.8) } else { 1.0 + (level - 1.0) * 0.65 }
}

impl IgnitionOverlay {
    fn new(look: IgnitionLook, wanted: (IgnitionRegions, FireDepth), bed: usize, seed: f32, serial: u64) -> Self {
        let (regions, depth) = wanted;
        Self {
            serial,
            bed,
            depth,
            // Fires side by side do not beat together.
            time: seed + bed as f32 * 1.7,
            intensity: 0.0,
            palette: look.palette,
            look,
            regions,
            gravity: None,
            relative_air: Vec2::ZERO,
            coals: Coals::default(),
        }
    }

    /// Start as a fire that has burned for a time.
    fn settle(&mut self, intensity: f32) {
        self.intensity = intensity;
        self.coals = Coals::settled(intensity);
    }

    fn is_bed(&self) -> bool {
        matches!(self.regions, IgnitionRegions::Beds(_))
    }

    /// Whether anything of it shows: flames, or the coals and smoke of a bed.
    fn shows(&self) -> bool {
        self.intensity > 0.001 || (self.is_bed() && self.coals.heat > 0.01)
    }

    /// How the light of the fire wavers now, about 1.
    fn flicker(&self) -> f32 {
        let t = self.time;
        let depth = if self.look.form == FlameForm::Candle { 0.45 } else { 1.0 };
        1.0 + depth * (0.09 * (t * 7.3).sin() + 0.07 * (t * 12.7 + 1.3).sin() + 0.06 * (t * 3.1 + 0.4).sin())
    }

    fn advance(&mut self, desired: Option<&DesiredIgnition>, dt: f32) {
        let intensity = desired.map_or(0.0, |wanted| {
            self.look = wanted.intent.look;
            self.gravity = wanted.gravity;
            self.relative_air = self.relative_air.lerp(wanted.relative_air, 1.0 - (-14.0 * dt).exp());
            wanted.intent.intensity
        });
        let duration = if intensity > self.intensity {
            self.look.rise_s
        } else {
            self.look.fade_s
        };
        self.intensity = if duration == 0.0 {
            intensity
        } else {
            let step = dt / duration;
            self.intensity + (intensity - self.intensity).clamp(-step, step)
        };
        let mix_palette = |from: [f32; 3], to: [f32; 3]| {
            let step = 1.1 * dt;
            std::array::from_fn(|i| from[i] + (to[i] - from[i]).clamp(-step, step))
        };
        self.palette = FlamePalette {
            edge: mix_palette(self.palette.edge, self.look.palette.edge),
            middle: mix_palette(self.palette.middle, self.look.palette.middle),
            core: mix_palette(self.palette.core, self.look.palette.core),
        };
        self.coals.advance(intensity, self.intensity, dt);
        // A fire turned up runs faster, and a low one is lazy.
        let pace = if self.is_bed() { 0.6 + 0.4 * self.intensity } else { 1.0 };
        self.time = (self.time + dt * self.look.flow_speed * pace).rem_euclid(3600.0);
    }
}

#[derive(bevy::ecs::query::QueryData)]
struct EmitterBody {
    image: BodyImageSource,
    owner: Option<&'static SessionScopedEntity>,
    room: Option<&'static InRoomInstance>,
    pose: Option<&'static ambition_sim_view::BodyPoseView>,
    sim_id: Option<&'static SimId>,
    name: Option<&'static Name>,
}

type EmitterSource = (Without<IgnitionOverlay>, WithBodyImageSource);

fn ignition_is_wanted(projected: Res<IgnitionProjection>) -> bool {
    projected
        .0
        .values()
        .any(|wanted| wanted.regions != IgnitionRegions::AuthoredOnly)
}

fn alpha_steps(quality: Option<&ResolvedVisualQuality>) -> u8 {
    match quality.map(|quality| &quality.budget.shaders) {
        Some(budget) if !budget.allow_expensive_materials => {
            if budget.draws_screen_shaders() {
                9
            } else {
                5
            }
        }
        _ => FULL_ALPHA_STEPS,
    }
}

struct IgnitionCandidate {
    entity: Entity,
    strength: f32,
    room: Option<LiveRoomInstance>,
    identity: Option<u64>,
}

fn declare_ignition_demand(
    projected: Res<IgnitionProjection>,
    fading: Query<(&PresentationOf, &IgnitionOverlay)>,
    rigged: Query<(Option<&SimId>, Option<&super::FeatureVisual>, Option<&InRoomInstance>), With<RiggedPresentedBy>>,
    quality: Option<Res<ResolvedVisualQuality>>,
    mut demand: ResMut<ComposedBodyDemand>,
    mut candidates: Local<Vec<IgnitionCandidate>>,
) {
    if alpha_steps(quality.as_deref()) < FULL_ALPHA_STEPS {
        return;
    }
    candidates.clear();
    let mut admit = |entity, strength| {
        if let Ok((id, feature, room)) = rigged.get(entity) {
            let name = id.map(SimId::as_str).or_else(|| feature.map(|feature| feature.id.as_str()));
            candidates.push(IgnitionCandidate {
                entity, strength, room: room.map(|room| room.0), identity: name.map(sim_salt_for_name),
            });
        }
    };
    for (&body, wanted) in &projected.0 {
        if wanted.regions == IgnitionRegions::Generic {
            admit(body, wanted.intent.intensity);
        }
    }
    for (body, overlay) in &fading {
        if overlay.intensity > 0.001
            && overlay.regions == IgnitionRegions::Generic
            && !projected.0.contains_key(&body.0)
        {
            admit(body.0, overlay.intensity);
        }
    }
    // Other consumers can still supply their composed frames.
    candidates.sort_unstable_by(|a, b| {
        b.strength.total_cmp(&a.strength)
            .then(a.room.cmp(&b.room))
            .then(a.identity.cmp(&b.identity))
            .then(a.entity.cmp(&b.entity))
    });
    for candidate in candidates.iter().take(MAX_COMPOSED_IGNITIONS) {
        demand.declare_outline(candidate.entity);
    }
}

/// The part of a frame a fire bed covers, as a body of its own: a solid strip
/// under the flames. Returns it with the height of its flames.
fn bed_frame(frame: SourceFrame, bed: FireBed, look: &IgnitionLook, solid: &Handle<Image>) -> Option<(SourceFrame, f32)> {
    let picture = frame.basis.size.y * frame.transform.scale.y.abs();
    let height = look.height.unwrap_or(look.reach * picture) * bed.size;
    let depth = height * BED_DEPTH / picture;
    if !depth.is_finite() || depth <= 0.0 {
        return None;
    }
    let left = bed.at[0] - bed.width * 0.5;
    let rect = Rect::new(left, bed.at[1], left + bed.width, bed.at[1] + depth);
    let (mut basis, anchor) = crop(frame.basis, frame.anchor, [frame.flip_x, frame.flip_y], rect);
    basis.uv_rect = Vec4::new(0.0, 0.0, 1.0, 1.0);
    Some((SourceFrame { basis, anchor, image: solid.clone(), ..frame }, height))
}

pub(super) struct SourceFrame {
    pub sample: IgnitionSample,
    pub basis: SpriteFrameBasis,
    pub transform: Transform,
    pub anchor: Vec2,
    pub opacity: f32,
    pub mask_opacity: f32,
    pub image: Handle<Image>,
    pub flip_x: bool,
    pub flip_y: bool,
}

fn source_frame(
    body: &EmitterBodyItem<'_, '_>,
    regions: &IgnitionRegions,
    steps: u8,
    layouts: &Assets<TextureAtlasLayout>,
    images: &Assets<Image>,
    rigs: &Query<(&RiggedLocalSample, &RiggedPresentation)>,
) -> Option<SourceFrame> {
    if body.image.visibility == Some(&Visibility::Hidden) {
        return None;
    }
    let rig = body.image.rig.and_then(|owner| rigs.get(owner.owner()).ok());
    let composed = rig.and_then(|(_, rig)| rig.composed_image());
    if *regions == IgnitionRegions::AuthoredOnly {
        return None;
    }
    if let Some((sample, rig)) = rig {
        let selected = match regions {
            IgnitionRegions::Mixed { generated_track, .. } => {
                rig.pages.flipbook.tracks().iter().position(|name| name == generated_track)
            }
            _ => None,
        };
        if let Some(track) = selected {
            if let Some(frame) = one_part(body.image.transform, sample, rig, Some(track), layouts, images) {
                return Some(frame);
            }
        }
        if sample.parts().is_some() && (steps < FULL_ALPHA_STEPS || composed.is_none()) {
            if let Some(frame) = one_part(body.image.transform, sample, rig, None, layouts, images) {
                return Some(frame);
            }
        }
    }
    let mut image = body.image.read(rig, layouts, images).or_else(|| body.image.read(None, layouts, images))?;
    // It burns on the body: not on the sword it holds, nor on its wings.
    if let Some((outline, _)) = rig.filter(|_| image.composed).and_then(|(_, rig)| rig.outline_image()) {
        if let Some(page) = images.get(&outline.image) {
            image.image = outline.image.clone();
            image.region = ambition_sprite_fx::TextureRegion { rect: outline.rect, page_size: page.size_f32() };
        }
    }
    let mut basis = SpriteFrameBasis { uv_rect: image.region.uv_rect(), size: image.size };
    let mut anchor = image.anchor;
    let sample = if image.composed {
        if let Some((sample, rig)) = rig {
            if let Some(bounds) = composed_body_bounds(sample, rig, &image.content) {
                (basis, anchor) = crop(basis, anchor, [image.flip_x, image.flip_y], bounds);
            }
        }
        IgnitionSample::Composed
    } else {
        IgnitionSample::Baked
    };
    Some(SourceFrame {
        sample,
        basis,
        anchor,
        transform: image.transform,
        opacity: image.opacity * image.mask_opacity,
        mask_opacity: image.mask_opacity,
        image: image.image,
        flip_x: image.flip_x,
        flip_y: image.flip_y,
    })
}

/// What a cell of [`AURA_SHEETS`] covers, in body heights from between the
/// feet: to each side, over the ground and under it, at this reach.
/// `ignition.wgsl` has the same numbers.
const AURA_CELL: Vec3 = Vec3::new(1.05, 2.05, 0.2);
const AURA_REACH: f32 = 0.55;
/// A body slower than this (room units a second) has no wake.
const WAKE_SPEED: f32 = 180.0;

fn flame_axes(
    body: &Transform,
    source: &Transform,
    gravity: Option<Vec2>,
    relative_air: Vec2,
    direction: FlameDirection,
) -> (Vec2, f32) {
    let body_down = || body.rotation * (Vec3::NEG_Y * body.scale.y.signum());
    let scene_down = match direction {
        // The foot of the flames is the end that goes first.
        FlameDirection::Wake if relative_air.length() > WAKE_SPEED => Vec3::new(-relative_air.x, relative_air.y, 0.0),
        FlameDirection::GravityUp | FlameDirection::Wake => {
            gravity.map_or_else(body_down, |down| Vec3::new(down.x, -down.y, 0.0))
        }
        FlameDirection::BodyUp => body_down(),
        FlameDirection::WorldUp => Vec3::NEG_Y,
    };
    let local_down = (source.rotation.inverse() * scene_down).truncate();
    let down = (local_down * source.scale.truncate().signum() * Vec2::new(1.0, -1.0))
        .try_normalize()
        .unwrap_or(Vec2::Y);
    (down, (source.scale.x * source.scale.y).signum())
}

fn sample_sprite(
    body: &EmitterBodyItem<'_, '_>,
    flames: &IgnitionOverlay,
    steps: u8,
    embers: f32,
    atlas: &FlameAtlas,
    layouts: &Assets<TextureAtlasLayout>,
    images: &Assets<Image>,
    rigs: &Query<(&RiggedLocalSample, &RiggedPresentation)>,
) -> Option<(Transform, IgnitionMaterial, IgnitionDraw)> {
    let frame = source_frame(body, &flames.regions, steps, layouts, images, rigs)?;
    let (source, bed_height) = match &flames.regions {
        IgnitionRegions::Beds(beds) => {
            let (source, height) = bed_frame(frame, *beds.get(flames.bed)?, &flames.look, &atlas.solid)?;
            (source, Some(height))
        }
        _ => (frame, None),
    };
    let physical = source.basis.size * source.transform.scale.truncate().abs();
    if !physical.is_finite() || physical.min_element() <= 0.0001 || source.opacity <= 0.0 {
        return None;
    }
    let aspect = physical.x / physical.y;
    let steps =
        if source.sample == IgnitionSample::Part && flames.regions == IgnitionRegions::Generic {
            steps.min(9)
        } else {
            steps
        };
    let gravity = body.pose.map(|pose| pose.gravity_dir).or(flames.gravity);
    let (down, sense) = flame_axes(
        body.image.transform,
        &source.transform,
        gravity,
        flames.relative_air,
        flames.look.direction,
    );
    let right = Vec2::new(down.y, -down.x) * sense;
    let air = flames.relative_air.extend(0.0) * Vec3::new(1.0, -1.0, 1.0);
    let local_air = (source.transform.rotation.inverse() * air).truncate()
        * source.transform.scale.truncate().signum() * Vec2::new(1.0, -1.0);
    let lean = (flames.look.lean + (local_air.dot(right) / 330.0).clamp(-0.95, 0.95)).clamp(-1.5, 1.5);
    let height = bed_height.or(flames.look.height);
    let full = height.map_or(flames.look.reach, |height| height / physical.y);
    // The body's length along the flames, in frame heights: an aura is sized by
    // it, so it fits a body that flies level.
    let along = down.y.abs() + down.x.abs() * aspect;
    let aura = matches!(flames.look.form, FlameForm::Aura(_));
    let reach = full * if bed_height.is_some() { level_height(flames.intensity) } else { flames.intensity }
        * if aura { along } else { 1.0 };
    // A bed is not art: nothing of it shows, so it has no lit edge or glow.
    let surface = if bed_height.is_some() { 0.0 } else { flames.intensity.min(1.0) };
    let square_to_sprite = Vec2::new(1.0 / aspect, 1.0);
    // A bed's picture also holds the sparks and the smoke over its flames.
    let (rise, side) = if bed_height.is_some() {
        let smoke = if flames.coals.smoke > 0.01 { full * SMOKE_RISE } else { 0.0 };
        ((reach * 1.45).max(smoke).max(full * 0.2), full * 0.4)
    } else if matches!(flames.look.form, FlameForm::Aura(_)) {
        let size = reach / AURA_REACH;
        let body_side = 0.5 * (right.x.abs() * aspect + right.y.abs());
        ((AURA_CELL.y * size - along).max(0.0), (AURA_CELL.x * size - body_side).max(0.0))
    } else {
        (reach, 0.092)
    };
    let displaced = (-down + right * lean) * rise * square_to_sprite;
    let foot = if matches!(flames.look.form, FlameForm::Aura(_)) { AURA_CELL.z * reach / AURA_REACH } else { 0.0 };
    let margin = (right.abs() * side + down.abs() * foot) * square_to_sprite;
    let lo = displaced.min(Vec2::ZERO) - margin;
    let hi = Vec2::ONE + displaced.max(Vec2::ZERO) + margin;
    let span = hi - lo;
    let center = ((lo + hi) * 0.5 - Vec2::splat(0.5)) * Vec2::new(1.0, -1.0);
    let mut transform = place_anchored_quad(
        &source.transform,
        (source.anchor - center) / span,
        source.basis.size * span,
    );
    transform.translation.z = body.image.transform.translation.z
        + match flames.depth {
            FireDepth::Front => BODY_RIM_DEPTH,
            FireDepth::Own => OWN_DEPTH,
        };

    let palette = flames.palette;
    Some((
        transform,
        IgnitionMaterial {
            uv_rect: source.basis.uv_rect,
            bounds: Vec4::new(lo.x, lo.y, span.x, span.y),
            frame: Vec4::new(
                aspect,
                source.opacity,
                source.flip_x as u8 as f32,
                source.flip_y as u8 as f32,
            ),
            flow: Vec4::new(down.x, down.y, reach, flames.time),
            edge: Vec3::from_array(palette.edge).extend(lean),
            middle: Vec3::from_array(palette.middle)
                .extend(flames.look.rim_strength * surface),
            core: Vec3::from_array(palette.core)
                .extend(flames.look.body_glow * surface),
            image: source.image,
            sampling: Vec4::new(f32::from(steps), source.mask_opacity.max(0.01), sense, embers * flames.look.embers),
            flame_sprites: match flames.look.form {
                FlameForm::Aura(style) => atlas.aura(style),
                FlameForm::Fire | FlameForm::Candle => atlas.sheet(&atlas.tongues),
            },
            shape: [
                Vec4::new(
                    flames.look.tongue,
                    flames.look.crown,
                    if matches!(flames.look.form, FlameForm::Aura(_)) { flames.look.light } else { flames.coals.caught },
                    match flames.look.form {
                        FlameForm::Fire => 0.0,
                        FlameForm::Candle => 1.0,
                        FlameForm::Aura(_) => 2.0,
                    },
                ),
                if matches!(flames.look.form, FlameForm::Aura(_)) {
                    let [r, g, b] = flames.look.spark;
                    Vec4::new(r, g, 0.0, b)
                } else { Vec4::new(
                    flames.coals.heat,
                    flames.coals.smoke,
                    if bed_height.is_some() { full } else { 0.0 },
                    flames.intensity,
                ) },
            ],
        },
        IgnitionDraw {
            sample: source.sample,
            alpha_steps: steps,
            intensity: flames.intensity,
        },
    ))
}

fn sync_ignition(
    mut commands: Commands,
    projected: Res<IgnitionProjection>,
    leases: Option<Res<IgnitionLeases>>,
    bodies: Query<EmitterBody, EmitterSource>,
    rigs: Query<(&RiggedLocalSample, &RiggedPresentation)>,
    mut overlays: Query<(
        Entity,
        &PresentationOf,
        &PreparedPlanarMesh<IgnitionMaterial>,
        &mut IgnitionOverlay,
        &mut Transform,
        &mut Visibility,
        &mut IgnitionDraw,
    )>,
    clock: ambition_time::PresentationTime,
    quality: Option<Res<ResolvedVisualQuality>>,
    tick: Res<ambition_time::SimTick>,
    pace: RoomFreeze,
    layouts: Res<Assets<TextureAtlasLayout>>,
    (images, atlas): (Res<Assets<Image>>, Res<FlameAtlas>),
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<IgnitionMaterial>>,
    mut drawn: Local<bevy::platform::collections::HashSet<(Entity, usize)>>,
    mut missing: Local<bevy::platform::collections::HashSet<(Entity, String, String)>>,
) {
    drawn.clear();
    missing.retain(|(body, _, _)| projected.get(*body).is_some());
    for (entity, wanted) in projected.iter() {
        let IgnitionRegions::Mixed {
            generated_track,
            authored_tracks,
        } = &wanted.regions
        else {
            continue;
        };
        let Ok(body) = bodies.get(entity) else {
            continue;
        };
        let Some((_, rig)) = body.image.rig.and_then(|owner| rigs.get(owner.owner()).ok()) else {
            continue;
        };
        let tracks = rig.pages.flipbook.tracks();
        let fields = std::iter::once(("generated_track", generated_track)).chain(
            authored_tracks
                .iter()
                .map(|track| ("authored_tracks", track)),
        );
        for (field, track) in fields {
            if !tracks.contains(track)
                && missing.insert((entity, wanted.source.producer.clone(), track.clone()))
            {
                warn!(
                    "{}: ignition regions.{field} for '{}' ({entity:?}) refers to missing track '{track}'",
                    wanted.source.producer,
                    body.name.map_or(rig.target.as_str(), Name::as_str),
                );
            }
        }
    }
    let steps = alpha_steps(quality.as_deref());
    let embers = quality.as_ref().map_or(0.5, |quality| {
        if quality.budget.shaders.allow_expensive_materials && quality.budget.particles.max_particles > 0 {
            quality.budget.particles.spawn_rate_scale
        } else {
            0.0
        }
    });
    let room_scale = pace.for_bodies();
    let dt = clock.scaled_dt();
    let serial_of = |body| {
        leases
            .as_ref()
            .map_or(0, |leases| leases.restore_serial(pace.of(body)))
    };
    for (entity, owner, draw, mut flames, mut transform, mut visibility, mut diagnostic) in
        &mut overlays
    {
        let Ok(body) = bodies.get(owner.0) else {
            materials.remove(draw.material.id());
            commands.entity(entity).despawn();
            continue;
        };
        drawn.insert((owner.0, flames.bed));
        let wanted = projected.0.get(&owner.0);
        if let Some(wanted) = wanted {
            if flames.bed >= fires(&wanted.regions) {
                materials.remove(draw.material.id());
                commands.entity(entity).despawn();
                continue;
            }
            if flames.regions != wanted.regions {
                flames.regions = wanted.regions.clone();
            }
            flames.depth = wanted.depth;
        }
        let serial = serial_of(owner.0);
        if serial != flames.serial {
            let (look, intensity) = wanted.map_or((flames.look, 0.0), |wanted| {
                (wanted.intent.look, wanted.intent.intensity)
            });
            *flames = IgnitionOverlay::new(
                look,
                (flames.regions.clone(), flames.depth),
                flames.bed,
                initial_time(body.sim_id, tick.0),
                serial,
            );
            flames.settle(intensity);
        }
        flames.advance(wanted, dt * room_scale(owner.0));
        if wanted.is_none() && !flames.shows() {
            materials.remove(draw.material.id());
            commands.entity(entity).despawn();
            continue;
        }
        let sample = flames.shows()
            .then(|| sample_sprite(&body, &flames, steps, embers, &atlas, &layouts, &images, &rigs))
            .flatten();
        if let Some((placed, material, info)) = sample {
            diagnostic.set_if_neq(info);
            transform.set_if_neq(placed);
            visibility.set_if_neq(Visibility::Inherited);
            if materials.get(&draw.material) != Some(&material) {
                if let Some(mut current) = materials.get_mut(&draw.material) {
                    *current = material;
                }
            }
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
    for (&entity, wanted) in &projected.0 {
        let count = fires(&wanted.regions);
        if (0..count).all(|bed| drawn.contains(&(entity, bed))) {
            continue;
        }
        let Ok(body) = bodies.get(entity) else {
            continue;
        };
        let intent = wanted.intent;
        for bed in (0..count).filter(|&bed| !drawn.contains(&(entity, bed))) {
            let mut flames = IgnitionOverlay::new(
                intent.look,
                (wanted.regions.clone(), wanted.depth),
                bed,
                initial_time(body.sim_id, tick.0),
                serial_of(entity),
            );
            if matches!(wanted.regions, IgnitionRegions::Beds(_)) {
                // A hearth was burning before anyone came into the room.
                flames.settle(intent.intensity);
            }
            flames.advance(Some(wanted), dt * room_scale(entity));
            let Some((transform, material, info)) =
                sample_sprite(&body, &flames, steps, embers, &atlas, &layouts, &images, &rigs)
            else {
                continue;
            };
            let scope = SessionSpawnScope::new(body.owner.map(|owner| owner.0))
                .in_room(body.room.map(|room| room.0));
            // A fire laid but not lit waits, hidden, for a scene to light it.
            let visibility = if flames.shows() { Visibility::Inherited } else { Visibility::Hidden };
            let drawable = (
                quad.prepare(materials.add(material)),
                transform,
                visibility,
                flames,
                info,
                BodySurfaceOverlay::for_body(entity),
                super::RoomVisual,
                Name::new(format!("Ignition: {}", wanted.name)),
            );
            commands.spawn_session_scoped(scope, drawable);
        }
    }
}

/// The light that one fire bed throws on its room, drawn over the bodies in
/// it. The overlay casts the same light into a dark room ([`CastsLight`]).
#[derive(Component)]
struct Firelight {
    fire: Entity,
}

fn sync_firelight(
    mut commands: Commands,
    fires: Query<(Entity, &PresentationOf, &IgnitionOverlay, &Transform, &Visibility, Option<&CastsLight>)>,
    owners: Query<(Option<&SessionScopedEntity>, Option<&InRoomInstance>)>,
    mut lights: Query<
        (Entity, &Firelight, &PreparedPlanarMesh<ActorGlowMaterial>, &mut Transform, &mut Visibility),
        Without<IgnitionOverlay>,
    >,
    quality: Option<Res<ResolvedVisualQuality>>,
    quad: Res<PlanarUnitQuad>,
    mut materials: ResMut<Assets<ActorGlowMaterial>>,
    mut lit: Local<bevy::platform::collections::HashSet<Entity>>,
) {
    let glows = quality.is_none_or(|quality| quality.budget.glow.actor_glow != ActorGlowQuality::Off);
    let light_of = |flames: &IgnitionOverlay, at: &Transform, shown: &Visibility| {
        let IgnitionRegions::Beds(beds) = &flames.regions else { return None };
        let height = flames.look.height.unwrap_or(at.scale.y.abs() * 0.5) * beds.get(flames.bed)?.size;
        let strength = flames.look.light * flames.intensity.powf(0.7) * flames.flicker();
        let palette = flames.palette;
        let color: [f32; 3] = std::array::from_fn(|i| palette.middle[i] * 0.75 + palette.edge[i] * 0.25);
        let radius = height * (2.6 + 1.1 * flames.intensity.min(1.6));
        (*shown != Visibility::Hidden && strength > 0.005).then_some((radius, strength, color))
    };
    lit.clear();
    for (entity, light, draw, mut transform, mut visibility) in &mut lights {
        let fire = fires.get(light.fire).ok().filter(|_| glows);
        let Some((_, _, flames, at, shown, _)) = fire else {
            materials.remove(draw.material.id());
            commands.entity(entity).despawn();
            continue;
        };
        lit.insert(light.fire);
        let Some((radius, strength, color)) = light_of(flames, at, shown) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        transform.set_if_neq(firelight_place(at, radius));
        if let Some(mut material) = materials.get_mut(&draw.material) {
            material.colour = Vec3::from_array(color).extend(strength * FIRELIGHT_STRENGTH);
        }
    }
    for (fire, owner, flames, at, shown, cast) in &fires {
        if !flames.is_bed() {
            continue;
        }
        let light = light_of(flames, at, shown);
        match light {
            Some((radius, strength, color)) => {
                let srgb = Color::linear_rgb(color[0], color[1], color[2]).to_srgba();
                commands.entity(fire).try_insert(CastsLight {
                    radius: radius * 1.6,
                    intensity: strength.min(1.0),
                    color: [srgb.red, srgb.green, srgb.blue],
                });
            }
            None if cast.is_some() => {
                commands.entity(fire).try_remove::<CastsLight>();
            }
            None => {}
        }
        if !glows || lit.contains(&fire) {
            continue;
        }
        let Some((radius, strength, color)) = light else { continue };
        let (session, room) = owners.get(owner.0).unwrap_or((None, None));
        let scope = SessionSpawnScope::new(session.map(|owner| owner.0)).in_room(room.map(|room| room.0));
        commands.spawn_session_scoped(
            scope,
            (
                quad.prepare(materials.add(ActorGlowMaterial {
                    colour: Vec3::from_array(color).extend(strength * FIRELIGHT_STRENGTH),
                    look: Vec4::X,
                })),
                firelight_place(at, radius),
                Visibility::Inherited,
                Firelight { fire },
                BodySurfaceOverlay::for_body(owner.0),
                super::RoomVisual,
                Name::new("Firelight"),
            ),
        );
    }
}

fn firelight_place(fire: &Transform, radius: f32) -> Transform {
    Transform::from_translation(fire.translation.truncate().extend(FIRELIGHT_Z)).with_scale(Vec3::new(radius * 2.0, radius * 2.0, 1.0))
}

/// How many fires these regions burn with.
fn fires(regions: &IgnitionRegions) -> usize {
    match regions {
        IgnitionRegions::AuthoredOnly => 0,
        IgnitionRegions::Beds(beds) => beds.len(),
        IgnitionRegions::Generic | IgnitionRegions::Mixed { .. } => 1,
    }
}

fn initial_time(sim_id: Option<&SimId>, tick: u64) -> f32 {
    // A renderer can change the entity index of the same body.
    let salt = sim_id.map_or(0, |id| sim_salt_for_name(id.as_str()));
    let offset = (salt & u64::from(u16::MAX)) as f32 / 521.0;
    offset + (tick % 216_000) as f32 / 60.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_sprite_fx::PreparedSpriteFrame;
    use bevy::{ecs::system::SystemState, sprite::Anchor};

    #[test]
    fn equal_ignition_requests_keep_their_compositor_slots_after_an_allocation_change() {
        let requested = |names: &[&str]| {
            use super::super::actors::rigged::RiggedPresentationOf;
            use ambition_vfx::ignition::{IgnitionIntent, IgnitionSource};

            let mut app = App::new();
            let mut projection = IgnitionProjection::default();
            let mut bodies = Vec::new();
            for &name in names {
                let body = app.world_mut().spawn(SimId::placement(name)).id();
                app.world_mut().spawn(RiggedPresentationOf(body));
                projection.0.insert(body, DesiredIgnition {
                    source: IgnitionSource { producer: "test".into(), key: "fire".into() },
                    name: "fire".into(),
                    intent: IgnitionIntent { look: IgnitionLook::FIRE, intensity: 1.0 },
                    regions: IgnitionRegions::Generic,
                    depth: FireDepth::Front,
                    gravity: None,
                    relative_air: Vec2::ZERO,
                });
                bodies.push((name.to_owned(), body));
            }
            app.insert_resource(projection)
                .init_resource::<ComposedBodyDemand>()
                .add_systems(Update, declare_ignition_demand);
            app.update();
            let demand = app.world().resource::<ComposedBodyDemand>();
            let selected: std::collections::BTreeSet<_> = bodies.into_iter()
                .filter_map(|(name, body)| demand.is_declared(body).then_some(name))
                .collect();
            assert_eq!(selected.len(), MAX_COMPOSED_IGNITIONS);
            selected
        };
        let names = ["ash", "beech", "cedar", "elm", "maple", "oak"];
        let mut reversed = names;
        reversed.reverse();
        assert_eq!(requested(&names), requested(&reversed));
    }

    #[test]
    fn an_ignition_uses_the_prepared_body_image_without_a_plane_sprite() {
        let mut world = World::new();
        let at = Transform::from_xyz(40.0, 12.0, 3.0);
        let size = Vec2::new(34.0, 42.0);
        let anchor = Anchor::BOTTOM_CENTER;
        let mut images = Assets::<Image>::default();
        let image = images.add(Image::default());
        let raster = Sprite {
            image: image.clone(),
            custom_size: Some(size),
            color: Color::srgba(1.0, 1.0, 1.0, 0.6),
            flip_x: true,
            ..default()
        };
        let body = world.spawn((PreparedSpriteFrame { raster, anchor }, at)).id();
        let mut state = SystemState::<(
            Query<EmitterBody, EmitterSource>,
            Query<(&RiggedLocalSample, &RiggedPresentation)>,
        )>::new(&mut world);
        let (bodies, rigs) = state.get(&world).unwrap();
        let frame = source_frame(
            &bodies.get(body).unwrap(),
            &IgnitionRegions::Generic,
            FULL_ALPHA_STEPS,
            &Assets::default(),
            &images,
            &rigs,
        ).expect("the prepared body supplies the flame mask");
        assert_eq!(frame.sample, IgnitionSample::Baked);
        assert_eq!(frame.image, image);
        assert_eq!(frame.basis.size, size);
        assert_eq!(frame.anchor, anchor.0);
        assert_eq!(frame.transform, at);
        assert_eq!(frame.opacity, 0.6);
        assert!(frame.flip_x);
    }

    #[test]
    fn downward_gravity_in_simulation_feeds_flame_from_below() {
        let body = Transform::IDENTITY;
        let (down, sense) = flame_axes(&body, &body, Some(Vec2::Y), Vec2::ZERO, FlameDirection::GravityUp);
        assert_eq!((down, sense), (Vec2::Y, 1.0));
    }

    /// The foot of a wake is the end that goes first, and a body that hangs
    /// still burns up.
    #[test]
    fn a_wake_streams_back_along_the_flight() {
        let body = Transform::IDENTITY;
        let wake = |velocity: Vec2| flame_axes(&body, &body, Some(Vec2::Y), -velocity, FlameDirection::Wake).0;
        assert!(wake(Vec2::new(700.0, 0.0)).abs_diff_eq(Vec2::X, 0.0001));
        assert!(wake(Vec2::new(0.0, -700.0)).abs_diff_eq(Vec2::NEG_Y, 0.0001));
        assert_eq!(wake(Vec2::new(20.0, 0.0)), Vec2::Y);
    }

    #[test]
    fn a_rotated_reflected_frame_keeps_the_gravity_and_lean_axes() {
        let body = Transform::IDENTITY
            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(-1.0, 1.0, 1.0));
        let (down, sense) = flame_axes(&body, &body, Some(Vec2::X), Vec2::ZERO, FlameDirection::GravityUp);
        assert!(down.abs_diff_eq(Vec2::Y, 0.0001));
        assert_eq!(sense, -1.0);
    }
}
