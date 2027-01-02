//! The character-body overlay: damage flash and intangibility blink.
//!
//! Both renderers use one surface overlay for a body with a complete image.
//! The shader applies a tint through the alpha mask of that image.
//!
//! [`overlay_look`] decides the priority between the five cues:
//!
//! - **impact flash**: a hot, strength-scaled pop when hitlag and a hit flash
//!   are active. A jab gives little light and a smash gives more.
//! - **parry flash**: a hard white-gold snap for a perfect shield that caught
//!   a strike. It reads `parry_flash_secs`, not `parrying()`: the parry window
//!   is open on every guard raise.
//! - **damage flash**: white highlights fade over the `hit_flash` timer.
//! - **intangibility blink**: a pale pulse, selected by the active route from
//!   the sim-published causes of untouchability. Character-owned effects stay
//!   independent, so Mary-O's empowerment can draw a quasar while a dodge
//!   still blinks.
//! - **smash-charge pulse**: amber that pulses faster and brighter as the
//!   held charge fills.
//!
//! - **gate transit** (Ultra only): a body leaping into a gate, or coming
//!   out of one, turns to cyan light in scanlines and dissolves into it, or
//!   condenses out of it. Its amount is the passage's `transit`.
//!
//! Priority: transit, impact, parry, damage flash, blink, charge. A body in a
//! gate's light can be struck by nothing, and the light is the whole picture. A landed hit is the
//! loudest fact and lasts a few frames; the damage flash is its tail. A parry
//! negates the strike, so it rarely collides with an impact; if a second strike
//! lands inside the parry beat, being struck wins. Intangibility outranks the
//! charge because misreading it wastes a whole attack.
//!
//! The parry flash is the only sign of a parry. A caught strike has no hit
//! event, no damage, and no shield-stress change.
//!
//! The blink and the charge pulse are pure functions of the sim tick, so they
//! resume at the correct phase after an impact.
//!
//! Each cue uses the selected body image and its orientation.
//!
//! Source-of-truth per body kind:
//!
//! - Actor (NPC / enemy / seated fighter): the `FeatureView` row in its live room.
//! - Boss: the boss encounter fields exposed through the same read-model seam.
//! - Player-bodied: the `BodyPoseView` component on the sprite's own entity.

use bevy::{
    mesh::MeshTag,
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d},
};

#[cfg(not(target_os = "android"))]
use super::actors::rigged::SLOT_DEPTH_STEP;
#[cfg(not(target_os = "android"))]
use super::body_image::{BodyImageReader, BodySurfaceOverlay, DirectBodyParts};
#[cfg(all(not(target_os = "android"), feature = "card_view"))]
use super::body_image::BodyPartSurface;
#[cfg(not(target_os = "android"))]
use super::recent_asset::RecentAsset;
#[cfg(not(target_os = "android"))]
use bevy::platform::collections::HashMap;
#[cfg(not(target_os = "android"))]
use super::planar_mesh::{install_planar_material, PlanarUnitQuad, PreparedPlanarMesh};
#[cfg(not(target_os = "android"))]
use bevy::{
    core_pipeline::core_2d::Transparent2d,
    render::{
        render_phase::{CachedRenderPipelinePhaseItem, SortedPhaseItem, ViewSortedRenderPhases},
        render_resource::PipelineCache,
        renderer::render_system,
        sync_world::MainEntity,
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
    },
    sprite_render::RenderMaterial2dInstances,
};
use super::primitives::{FeatureVisual, PlayerVisual, PropVisual};
#[cfg(not(target_os = "android"))]
use ambition_platformer2d_shared_tangle::lifecycle::{
    LiveRooms, PresentationOf, SessionScopedEntity, SessionSpawnScope, SpawnSessionScopedExt,
};

const SHADER_ASSET_PATH: &str = "embedded://ambition_render/rendering/hit_flash.wgsl";

/// Hold the flash at full intensity for the first 35% of the reference, then
/// fade to zero. Under a freeze of 8-19 frames (the genre's hitlag law) an
/// 80% hold read as a flat white silhouette for the whole beat; now the body
/// pops white at contact and settles while it is still frozen. A sudden cut
/// reads as a missing frame, so it still fades.
const FLASH_HOLD_FRACTION: f32 = 0.35;

const REFERENCE_FLASH_SECONDS: f32 = 0.24;

/// The intangibility blink, in sim ticks per cycle. Sim-derived so the pulse
/// is the same in a capture, a replay, and on screen, at any refresh rate. At
/// 60 Hz this is about 6 Hz: readable, but not a strobe.
const BLINK_PERIOD_TICKS: u64 = 10;

/// Peak blink intensity. Below the damage flash's 1.0, so the silhouette
/// stays visible.
const BLINK_PEAK_INTENSITY: f32 = 0.55;

/// The cue colours. White is a strike, pale blue is "cannot be touched now",
/// amber is a held smash charging.
const FLASH_TINT: Vec3 = Vec3::new(1.0, 1.0, 1.0);
const BLINK_TINT: Vec3 = Vec3::new(0.62, 0.86, 1.0);
const CHARGE_TINT: Vec3 = Vec3::new(1.0, 0.71, 0.28);
/// Armor: cool steel, darker than the blink's pale blue so the two read apart.
const ARMOR_TINT: Vec3 = Vec3::new(0.58, 0.68, 0.82);
/// The armor sheen's floor and its peak, and its period in sim ticks: a slow
/// shimmer on a steady base, never off while the window is open.
const ARMOR_BASE_INTENSITY: f32 = 0.20;
const ARMOR_PEAK_INTENSITY: f32 = 0.42;
const ARMOR_PERIOD_TICKS: u64 = 18;
/// The gate's light, the cyan of its glyphs.
const TRANSIT_TINT: Vec3 = Vec3::new(0.56, 0.96, 1.0);

/// The smash-charge pulse, in cycles per sim tick at zero and full charge.
/// At 60 Hz: about 2 Hz when the hold latches, about 10 Hz when loaded.
const CHARGE_RATE_LATCHED: f32 = 2.0 / 60.0;
const CHARGE_RATE_LOADED: f32 = 10.0 / 60.0;

/// Peak intensity at zero and full charge. The pulse also brightens, so
/// "loaded" is clear at a glance.
const CHARGE_PEAK_LATCHED: f32 = 0.34;
const CHARGE_PEAK_LOADED: f32 = 0.72;

/// The tick count where the pulse phase wraps. The seam is once a minute at
/// 60 Hz, and `tick as f32` keeps its precision.
const CHARGE_PHASE_WRAP: u64 = 3600;

/// The impact flash colour: hotter and yellower than the damage flash's white,
/// so the connect and its fading tail read as two events.
const IMPACT_TINT: Vec3 = Vec3::new(1.0, 0.93, 0.74);

/// Impact intensity at the weakest connect and at the ceiling.
///
/// The floor is non-zero: every connect with hitlag gets a frame of light.
/// Strength, not a threshold, separates a jab from a smash.
const IMPACT_MIN_INTENSITY: f32 = 0.30;
const IMPACT_MAX_INTENSITY: f32 = 1.0;

/// The parry flash: a hard white-gold snap, brighter than the guard's window
/// colour, so a catch is clearly different from holding the shield.
const PARRY_TINT: Vec3 = Vec3::new(1.0, 0.97, 0.72);
/// A frozen body: pale ice, held steady for the whole freeze.
const FROZEN_TINT: Vec3 = Vec3::new(0.66, 0.9, 1.0);
const FROZEN_INTENSITY: f32 = 0.6;
/// A paralyzed body: an electric yellow-white that flickers.
const CRACKLE_TINT: Vec3 = Vec3::new(1.0, 1.0, 0.55);
/// A body in a helpless fall goes dark, and pulses about twice a second. It is
/// the one cue that takes light away: the body has nothing left to do, and
/// each bright cue says that something occurs.
const HELPLESS_TINT: Vec3 = Vec3::new(0.05, 0.05, 0.14);
const HELPLESS_BASE_INTENSITY: f32 = 0.38;
/// A slowed body is a dull blue, held steady: weaker than the ice, and with no
/// flicker, because the body can still act.
const SLOWED_TINT: Vec3 = Vec3::new(0.24, 0.36, 0.78);
const SLOWED_INTENSITY: f32 = 0.36;
const HELPLESS_PEAK_INTENSITY: f32 = 0.62;
const HELPLESS_PERIOD_TICKS: u64 = 28;

/// How long a parry flash stays at full, as a fraction of the published beat,
/// and the beat it normalizes against.
///
/// Separate from the damage flash: a damage flash fades like a wound, a parry
/// snaps. This one holds almost the whole beat, then cuts.
const PARRY_HOLD_FRACTION: f32 = 0.70;
const REFERENCE_PARRY_SECONDS: f32 = 0.18;

/// Z bias for the overlay mesh. It must be in front of every other
/// per-character overlay. Content-owned overlays (the
/// [`super::ActorOverlaySet`] seam, for example the puppy-slug deep-dream
/// material) use ~0.9, and the HazardColumn telegraph quad uses +1.0 of boss
/// z. HUD layers are in the hundreds.
pub(super) const FLASH_OVERLAY_Z_BIAS: f32 = 1.5;
// Under the plane of an enclosure, so a pipe hides a flash with its body.
const _: () = assert!(FLASH_OVERLAY_Z_BIAS < super::BODY_DEPTH_BAND);

/// Install the material plugin behind the hit-flash overlay.
pub fn add_hit_flash_material_plugin(app: &mut App) {
    // Standalone harnesses may not install the provider lifecycle. The default
    // has no shared defense effect; a route opts in through its policy.
    app.init_resource::<
        ambition_platformer2d_shared_tangle::gameplay_presentation::ActiveDefensePresentationPolicy,
    >();
    // Android draws no flash, so its material's per-type systems are not paid.
    #[cfg(not(target_os = "android"))]
    {
        ambition_sprite_fx::install_mesh_fragment_shader(app);
        bevy::asset::embedded_asset!(app, "hit_flash.wgsl");
        install_planar_material::<HitFlashMaterial>(app);
        app.add_systems(Startup, warm_the_flash_material);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<FlashIsDrawn>()
                .add_systems(ExtractSchedule, extract_drawn_flashes)
                .add_systems(
                    Render,
                    finish_plane_flash_pipelines.in_set(RenderSystems::Render).before(render_system),
                );
        }
    }
}

/// The clear quad of [`warm_the_flash_material`].
#[cfg(not(target_os = "android"))]
#[derive(Component)]
struct FlashWarmUp;

/// Draw a clear quad of the flash material for the whole run, so that its
/// pipelines compile in the background before the first flash. The first flash
/// otherwise stops the frame until they are compiled
/// ([`finish_flash_pipelines`]).
#[cfg(not(target_os = "android"))]
fn warm_the_flash_material(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<HitFlashMaterial>>,
) {
    commands.spawn((
        PreparedPlanarMesh {
            mesh: meshes.add(Rectangle::default()),
            material: materials.add(HitFlashMaterial {
                uv_rect: Vec4::new(0.0, 0.0, 1.0, 1.0),
                control: Vec4::ZERO,
                color_texture: Handle::default(),
                tint: Vec4::ZERO,
            }),
        },
        bevy::camera::visibility::NoFrustumCulling,
        FlashWarmUp,
        Name::new("Hit flash material warm-up"),
    ));
}

/// Whether a body shows a flash in this frame. The warm-up quad is not one:
/// no frame waits for it.
#[cfg(not(target_os = "android"))]
#[derive(Resource, Default)]
pub(super) struct FlashIsDrawn(pub(super) bool);

#[cfg(not(target_os = "android"))]
fn extract_drawn_flashes(
    flashes: Extract<Query<&InheritedVisibility, (With<PreparedPlanarMesh<HitFlashMaterial>>, Without<FlashWarmUp>)>>,
    mut drawn: ResMut<FlashIsDrawn>,
) {
    drawn.0 = flashes.iter().any(|visible| visible.get());
}

#[cfg(not(target_os = "android"))]
fn finish_plane_flash_pipelines(
    drawn: Res<FlashIsDrawn>,
    instances: Res<RenderMaterial2dInstances<HitFlashMaterial>>,
    phases: Res<ViewSortedRenderPhases<Transparent2d>>,
    mut pipelines: ResMut<PipelineCache>,
) {
    if drawn.0 {
        finish_flash_pipelines(&phases, &mut pipelines, |entity| instances.contains_key(&entity));
    }
}

/// Finish queued flash pipelines before a cold pipeline can skip the cue.
#[cfg(not(target_os = "android"))]
pub(super) fn finish_flash_pipelines<Draw: SortedPhaseItem + CachedRenderPipelinePhaseItem>(
    phases: &ViewSortedRenderPhases<Draw>,
    pipelines: &mut PipelineCache,
    is_flash: impl Fn(MainEntity) -> bool,
) {
    for draw in phases.values().flat_map(|phase| phase.items.values()) {
        let pipeline = draw.cached_pipeline();
        if pipelines.get_render_pipeline(pipeline).is_none() && is_flash(draw.main_entity()) {
            pipelines.block_on_render_pipeline(pipeline);
        }
    }
}

/// Material2d backing the white-silhouette overlay.
///
/// Bindings mirror the puppy-slug deep-dream material, so they use the same
/// WebGL2-friendly layout (vec4 uniforms, no struct UBOs).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct HitFlashMaterial {
    /// Current atlas frame as a UV rect on the loaded spritesheet.
    /// `(min.x, min.y, max.x, max.y)` normalized.
    #[uniform(0)]
    pub uv_rect: Vec4,
    /// `(shown, flip_bits, transit, seconds)`. `shown` is 1 for a cue and 0
    /// for the warm-up quad. The intensity is not here: it changes each frame,
    /// and a change of a material builds its bindings again. It is the
    /// [`intensity_tag`] of the drawn entity. A `transit` above 0 draws the
    /// gate cue instead of a flat silhouette, on the clock `seconds`.
    #[uniform(1)]
    pub control: Vec4,
    #[texture(2)]
    #[sampler(3)]
    pub color_texture: Handle<Image>,
    /// RGB sets the colour. Alpha sets the fraction of light on black ink.
    #[uniform(4)]
    pub tint: Vec4,
}

#[cfg(feature = "card_view")]
impl super::card_view::CardMaterialSource for HitFlashMaterial {
    fn draws_on_card(
        &self,
        body: Option<super::card_view::CardBodyRepresentation>,
        part: Option<usize>,
    ) -> bool {
        use super::card_view::CardBodyRepresentation::{RiggedFrame, RiggedParts, Sprite};

        let warms_the_pipeline = body.is_none() && self.control.x == 0.0;
        warms_the_pipeline
            || self.control.x > 0.001
                && matches!((body, part), (Some(Sprite | RiggedFrame), None) | (Some(RiggedParts), Some(_)))
    }
}

/// The intensity of a cue for the shader: 0.0 draws nothing, and 1.0 is a full
/// silhouette. An entity with no tag draws nothing.
fn intensity_tag(intensity: f32) -> MeshTag {
    MeshTag(intensity.to_bits())
}

impl Material2d for HitFlashMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER_ASSET_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER_ASSET_PATH.into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The cue selected for the body at this presentation cut.
/// A cue with zero intensity is hidden.
///
/// The gate's scanlines use the complete body image.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct PresentedFlash {
    pub intensity: f32,
    pub tint: Vec3,
    pub(crate) transit: f32,
}

#[cfg(not(target_os = "android"))]
impl PresentedFlash {
    fn material_tint(&self) -> Vec4 {
        // Keep the face and weapon visible through a series of hits.
        // The first impact lights more of the shadows than the damage tail.
        let shadow = if self.tint == IMPACT_TINT {
            0.16
        } else if self.tint == FLASH_TINT {
            0.035
        } else {
            1.0
        };
        self.tint.extend(shadow)
    }
}

#[cfg(not(target_os = "android"))]
#[derive(Component, Default)]
pub(super) struct HitFlashSource {
    whole: Option<Entity>,
    direct: Option<DirectFlash>,
}

#[cfg(not(target_os = "android"))]
struct DirectFlash {
    root: Entity,
    quads: Vec<Option<Entity>>,
}

#[cfg(not(target_os = "android"))]
#[derive(Component)]
pub(super) struct HitFlashOverlay;

/// The flash materials by what they show. The draws of one look share a
/// material, and it stays for the next hit: a body of many parts builds one
/// for each part.
#[cfg(not(target_os = "android"))]
#[derive(Default)]
struct FlashLooks {
    materials: HashMap<(AssetId<Image>, [u32; 12]), RecentAsset<HitFlashMaterial>>,
    frames: u16,
}

/// A look that no flash shows for one to two of these goes.
#[cfg(not(target_os = "android"))]
const FLASH_LOOK_PASS_FRAMES: u16 = 300;

#[cfg(not(target_os = "android"))]
impl FlashLooks {
    fn material(&mut self, look: HitFlashMaterial, materials: &mut Assets<HitFlashMaterial>) -> Handle<HitFlashMaterial> {
        let mut bits = [0; 12];
        for (bit, value) in bits.iter_mut().zip([look.uv_rect, look.control, look.tint].iter().flat_map(Vec4::to_array)) {
            *bit = value.to_bits();
        }
        self.materials
            .entry((look.color_texture.id(), bits))
            .or_insert_with(|| RecentAsset::new(look, materials))
            .get()
    }

    fn end_frame(&mut self) {
        self.frames += 1;
        if self.frames >= FLASH_LOOK_PASS_FRAMES {
            self.frames = 0;
            self.materials.retain(|_, material| material.retain());
        }
    }
}

#[cfg(not(target_os = "android"))]
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct FlashPainter<'w, 's> {
    commands: Commands<'w, 's>,
    quad: Res<'w, PlanarUnitQuad>,
    materials: ResMut<'w, Assets<HitFlashMaterial>>,
    looks: Local<'s, FlashLooks>,
    draws: Query<'w, 's, (
        &'static mut Transform, &'static mut Visibility,
        Option<(&'static mut PreparedPlanarMesh<HitFlashMaterial>, &'static mut MeshTag)>,
    ), With<BodySurfaceOverlay>>,
}

#[cfg(not(target_os = "android"))]
impl FlashPainter<'_, '_> {
    fn show(
        &mut self,
        entity: Option<Entity>,
        transform: Transform,
        intensity: f32,
        material: HitFlashMaterial,
        scope: SessionSpawnScope,
        binding: impl Bundle,
    ) -> Entity {
        let material = self.looks.material(material, &mut self.materials);
        if let Some(entity) = entity {
            if let Ok((mut place, mut visibility, Some((mut draw, mut tag)))) = self.draws.get_mut(entity) {
                place.set_if_neq(transform);
                visibility.set_if_neq(Visibility::Visible);
                tag.set_if_neq(intensity_tag(intensity));
                if draw.material != material {
                    draw.material = material;
                }
                return entity;
            }
        }
        self.commands.spawn_session_scoped(
            scope,
            (
                self.quad.prepare(material),
                intensity_tag(intensity),
                transform,
                Visibility::Visible,
                binding,
            ),
        ).id()
    }

    fn show_parts(
        &mut self,
        state: &mut Option<DirectFlash>,
        body: Entity,
        scope: SessionSpawnScope,
        parts: DirectBodyParts<'_>,
        flash: &PresentedFlash,
    ) {
        if state.as_ref().is_some_and(|group| !self.draws.contains(group.root)) {
            *state = None;
        }
        let group = state.get_or_insert_with(|| {
            let root = self.commands.spawn_session_scoped(
                scope,
                (parts.place, Visibility::Visible, HitFlashOverlay, BodySurfaceOverlay::for_body(body)),
            ).id();
            DirectFlash { root, quads: Vec::new() }
        });
        if let Ok((mut place, _, _)) = self.draws.get_mut(group.root) {
            place.set_if_neq(parts.place);
        }
        if group.quads.len() > parts.len() {
            for entity in group.quads.drain(parts.len()..).flatten() {
                self.commands.entity(entity).try_despawn();
            }
        }
        group.quads.resize(parts.len(), None);
        for (_index, (slot, part)) in group.quads.iter_mut().zip(parts.iter()).enumerate() {
            let Some((mut transform, region, image)) = part else {
                if let Some(entity) = slot.take() {
                    self.commands.entity(entity).try_despawn();
                }
                continue;
            };
            transform.translation.z += SLOT_DEPTH_STEP * 0.5;
            let material = HitFlashMaterial {
                uv_rect: region.uv_rect(),
                control: Vec4::X,
                color_texture: image.clone(),
                tint: flash.material_tint(),
            };
            #[cfg(feature = "card_view")]
            let paint_order = BodyPartSurface(_index);
            #[cfg(not(feature = "card_view"))]
            let paint_order = ();
            *slot = Some(self.show(
                *slot,
                transform,
                flash.intensity,
                material,
                SessionSpawnScope::UNSCOPED,
                (
                    BodySurfaceOverlay,
                    PresentationOf(body),
                    paint_order,
                    ChildOf(group.root),
                    Name::new("HitFlash Part"),
                ),
            ));
        }
    }

    fn retire_parts(&mut self, state: &mut Option<DirectFlash>) {
        if let Some(group) = state.take() {
            self.commands.entity(group.root).try_despawn();
        }
    }
}

#[cfg(target_os = "android")]
pub(super) fn sync_hit_flash_overlays() {}

/// Draw the flash over the complete body image or over its sampled parts.
#[cfg(not(target_os = "android"))]
pub(super) fn sync_hit_flash_overlays(
    mut painter: FlashPainter,
    bodies: BodyImageReader,
    tick: Res<ambition_time::SimTick>,
    mut sources: Query<
        (Entity, Option<&PresentedFlash>, Option<&mut HitFlashSource>, Option<&SessionScopedEntity>),
        Or<(With<PresentedFlash>, With<HitFlashSource>)>,
    >,
) {
    for (body, flash, mut stored, session) in &mut sources {
        let mut new_state = HitFlashSource::default();
        let state = stored.as_deref_mut().unwrap_or(&mut new_state);
        let flash = flash.filter(|flash| flash.intensity > 0.001);
        let scope = session.map_or(SessionSpawnScope::UNSCOPED, |owner| SessionSpawnScope::scoped(owner.0));
        if let Some((flash, image)) = flash.and_then(|flash| bodies.get(body).map(|image| (flash, image))) {
            painter.retire_parts(&mut state.direct);
            let transform = image.overlay_transform(FLASH_OVERLAY_Z_BIAS);
            let seconds = if flash.transit > 0.0 {
                (tick.0 % CHARGE_PHASE_WRAP) as f32 / 60.0
            } else {
                0.0
            };
            let material = HitFlashMaterial {
                uv_rect: image.region.uv_rect(),
                control: Vec4::new(1.0, f32::from(image.flip_bits()), flash.transit, seconds),
                color_texture: image.image,
                tint: flash.material_tint(),
            };
            state.whole = Some(painter.show(
                state.whole,
                transform,
                flash.intensity,
                material,
                scope,
                (HitFlashOverlay, BodySurfaceOverlay::for_body(body), Name::new("HitFlash Overlay")),
            ));
        } else {
            if let Some(entity) = state.whole {
                if let Ok((_, mut visibility, _)) = painter.draws.get_mut(entity) {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
            if let Some((flash, parts)) = flash.and_then(|flash| bodies.direct_parts(body).map(|parts| (flash, parts))) {
                painter.show_parts(&mut state.direct, body, scope, parts, flash);
            } else {
                painter.retire_parts(&mut state.direct);
            }
        }
        if new_state.whole.is_some() || new_state.direct.is_some() {
            painter.commands.entity(body).try_insert(new_state);
        }
    }
    painter.looks.end_frame();
}

/// Select each body's cue before a renderer reads its drawable frame.
#[cfg(not(target_os = "android"))]
pub fn sample_hit_flashes(
    mut commands: Commands,
    tick: Res<ambition_time::SimTick>,
    clock: Option<Res<ambition_time::ClockState>>,
    defense_policy: Res<
        ambition_platformer2d_shared_tangle::gameplay_presentation::ActiveDefensePresentationPolicy,
    >,
    feature_views: Res<ambition_sim_view::FeatureViewIndex>,
    anim_frames: Res<ambition_sim_view::ActorAnimIndex>,
    rooms: LiveRooms,
    poses: Query<&ambition_sim_view::BodyPoseView>,
    passage_looks: Query<&ambition_sim_view::PassageLookView>,
    quality: Option<Res<crate::quality::ResolvedVisualQuality>>,
    mut sources: Query<
        (
            Entity,
            Option<&FeatureVisual>,
            Option<&PlayerVisual>,
            Option<&Visibility>,
            Option<&mut PresentedFlash>,
        ),
        (Or<(With<FeatureVisual>, With<PlayerVisual>)>, Without<PropVisual>),
    >,
    mut demand: ResMut<ambition_sprite_sheet::character::rigged::ComposedBodyDemand>,
) {
    let stopped = clock.is_some_and(|clock| clock.time_scale == 0.0);
    for (source, feature, player, visibility, published) in &mut sources {
        let occurrence = feature.map(|feature| (feature.id.as_str(), rooms.of(source)));
        let actor_frame = occurrence.and_then(|(id, room)| anim_frames.get_in(id, room));
        let view = occurrence.and_then(|(id, room)| feature_views.get_in(id, room));
        let mut facts = overlay_facts_for_source(source, player, view, actor_frame, &poses, defense_policy.0);
        facts.transit = transit_fact(source, actor_frame, &passage_looks, quality.as_deref());
        // The tick counts on while the clock is stopped, but i-frames do not run
        // out: the winner of a match would blink until the next one.
        facts.iframe_blink &= !stopped;
        let (intensity, tint) = overlay_look(facts, tick.0, visibility.copied());
        let transit = if tint == TRANSIT_TINT { facts.transit } else { 0.0 };
        // The gate effect uses the full body UVs.
        if transit > 0.0 {
            demand.declare(source);
        }
        let look = PresentedFlash { intensity, tint, transit };
        if let Some(mut published) = published {
            published.set_if_neq(look);
        } else if intensity > 0.0 {
            commands.entity(source).try_insert(look);
        }
    }
}

/// Remove overlays when their body is removed.
#[cfg(not(target_os = "android"))]
pub(super) fn cleanup_hit_flash_overlays(
    mut commands: Commands,
    sources: Query<&HitFlashSource>,
    overlays: Query<(Entity, &PresentationOf), With<HitFlashOverlay>>,
) {
    for (overlay, body) in &overlays {
        if !sources.get(body.0).is_ok_and(|source| {
            source.whole == Some(overlay) || source.direct.as_ref().is_some_and(|direct| direct.root == overlay)
        }) {
            commands.entity(overlay).despawn();
        }
    }
}

/// What the overlay must show for one source this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlayFacts {
    /// Seconds left on the damage flash, if this source has that timer at all.
    pub hit_flash_secs: Option<f32>,
    /// The active route opted at least one of this body's defense causes
    /// into the shared i-frame blink. Resolved from the sim cause mask and
    /// route policy; the renderer has no per-game special cases.
    pub iframe_blink: bool,
    /// Seconds left on a parry that caught a strike; usually `0.0`.
    /// Resolved sim-side from `BodyShieldState::parry_caught_timer`. Not the
    /// parry window; see the module docs.
    pub parry_flash_secs: f32,
    /// How hard the hit that freezes this body was, `0..=1`; `0.0` when no
    /// hitlag runs. Resolved sim-side from the hitlag the hit set.
    pub hit_strength: f32,
    /// The state that has this body's control away and has a look of its own
    /// (a paralysis crackles, a freeze is ice, a helpless fall dims).
    pub hold: ambition_sim_view::ReactionHold,
    /// A held smash charge, normalized `0..=1`, from
    /// `MovePlayback::smash_charge_fraction`; `None` on release. Do not derive
    /// it here from a move name or Startup progress: a tapped smash and a held
    /// one share both.
    pub move_charge: Option<f32>,
    /// How far into a gate's light the body is (`PassageLookView::transit`),
    /// `0.0` out of one or below Ultra ([`transit_fact`]).
    pub transit: f32,
    /// Its move's armor window is open (`FeatureView::armored`): a hit will
    /// not stagger it.
    pub armored: bool,
}

/// The gate-transit fact of one source: its passage's `transit`, from the
/// view on a player body's own entity or an actor's frame. `0.0` unless the
/// device draws showcase materials: below Ultra the passage's own fade is
/// the whole look.
fn transit_fact(
    source_entity: Entity,
    actor_frame: Option<&ambition_sim_view::ActorAnimFrame>,
    passage_looks: &Query<&ambition_sim_view::PassageLookView>,
    quality: Option<&crate::quality::ResolvedVisualQuality>,
) -> f32 {
    if !quality.is_some_and(|quality| quality.budget.shaders.allow_showcase_materials) {
        return 0.0;
    }
    let look = passage_looks.get(source_entity).ok().copied()
        .or_else(|| actor_frame.and_then(|frame| frame.passage_look));
    look.map_or(0.0, |look| look.transit.clamp(0.0, 1.0))
}

/// Unified overlay-fact dispatch.
///
/// One entry point for every character type, so the caller need not know the
/// source kind. Each kind publishes the same facts on its read-model row, so a
/// new body kind only needs to publish the row.
///
/// | type | read-model row |
/// |------|----------------|
/// | player-bodied | `BodyPoseView` on the sprite's own entity |
/// | enemy / NPC / seated fighter | the `FeatureView` row in its room |
/// | boss | the `FeatureView` row in its room |
fn overlay_facts_for_source(
    source_entity: Entity,
    player: Option<&PlayerVisual>,
    feature: Option<&ambition_sim_view::FeatureView>,
    actor_frame: Option<&ambition_sim_view::ActorAnimFrame>,
    poses: &Query<&ambition_sim_view::BodyPoseView>,
    defense_policy: ambition_platformer2d_shared_tangle::gameplay_presentation::DefensePresentationPolicy,
) -> OverlayFacts {
    // Player path: the `PlayerVisual` entity also carries `BodyPoseView`.
    // Per-entity, so player clones flash independently.
    if player.is_some() {
        return poses
            .get(source_entity)
            .map(|p| overlay_facts_from_pose(p, defense_policy))
            .unwrap_or_default();
    }
    // Feature path: facts are on the `FeatureView` row (actors, seated
    // fighters, bosses). The rebuild site applies "no silhouette over a boss
    // corpse". Kinds with no body get the defaults.
    let mut facts = feature
        .map(|view| overlay_facts_from_feature(view, defense_policy))
        .unwrap_or_default();
    if let Some(frame) = actor_frame {
        facts.move_charge = frame.move_charge;
        facts.hold = frame.hold;
    }
    facts
}

fn shared_iframe_blink(
    unhittable: bool,
    causes: ambition_platformer2d_shared_tangle::gameplay_presentation::DefenseCueCauses,
    policy: ambition_platformer2d_shared_tangle::gameplay_presentation::DefensePresentationPolicy,
) -> bool {
    unhittable && policy.resolve(causes).blink
}

fn overlay_facts_from_pose(
    pose: &ambition_sim_view::BodyPoseView,
    policy: ambition_platformer2d_shared_tangle::gameplay_presentation::DefensePresentationPolicy,
) -> OverlayFacts {
    OverlayFacts {
        hit_flash_secs: Some(pose.hit_flash_secs),
        parry_flash_secs: pose.parry_flash_secs,
        hit_strength: pose.hit_strength,
        hold: pose.hold,
        iframe_blink: shared_iframe_blink(pose.unhittable, pose.defense_cues, policy),
        move_charge: pose.move_charge,
        transit: 0.0,
        armored: false,
    }
}

fn overlay_facts_from_feature(
    view: &ambition_sim_view::FeatureView,
    policy: ambition_platformer2d_shared_tangle::gameplay_presentation::DefensePresentationPolicy,
) -> OverlayFacts {
    OverlayFacts {
        hit_flash_secs: Some(view.hit_flash_secs),
        parry_flash_secs: view.parry_flash_secs,
        hit_strength: view.hit_strength,
        hold: ambition_sim_view::ReactionHold::None,
        iframe_blink: shared_iframe_blink(view.unhittable, view.defense_cues, policy),
        move_charge: None,
        transit: 0.0,
        armored: view.armored,
    }
}

/// The overlay's shader intensity and colour for one source this frame.
///
/// The cues are arbitrated here, once, instead of by the last writer.
///
/// A hidden body shows nothing. The overlay is a separate root that stays
/// `Visible` (see its spawn site) and uses the source sprite's image, so it
/// does not inherit a hidden source. Without this check, a hit while balled
/// up (body `Hidden`, morph-ball sprite drawn) would paint the robot's
/// silhouette over the ball.
///
/// `Visibility::Inherited` counts as visible. That is correct at the top
/// level and safe under a hidden ancestor, whose own overlay is also
/// suppressed.
fn overlay_look(
    facts: OverlayFacts,
    tick: u64,
    source_visibility: Option<Visibility>,
) -> (f32, Vec3) {
    if matches!(source_visibility, Some(Visibility::Hidden)) {
        return (0.0, FLASH_TINT);
    }
    // In a gate's light: nothing strikes it, and the light is the picture.
    // Up fast as it meets the surface; the shader dissolves it as it goes on.
    if facts.transit > 0.0 {
        return ((facts.transit * 2.5).min(1.0), TRANSIT_TINT);
    }
    // Hitstop alone can hold the owner of a projectile when it hits.
    let flash = facts.hit_flash_secs.map_or(0.0, normalize_hit_flash);
    let impact = if flash > 0.0 {
        impact_intensity(facts.hit_strength)
    } else {
        0.0
    };
    if impact > 0.0 {
        return (impact, IMPACT_TINT);
    }
    // Parry: the only evidence, because a caught strike changes nothing else.
    let parry = normalize_parry_flash(facts.parry_flash_secs);
    if parry > 0.0 {
        return (parry, PARRY_TINT);
    }
    if flash > 0.0 {
        return (flash, FLASH_TINT);
    }
    // A victim reaction's own look, for as long as it holds: after the
    // flashes (a hit that lands on a held body shows as a hit), before the
    // armor and the blink (a held body is neither).
    match facts.hold {
        ambition_sim_view::ReactionHold::Frozen => return (FROZEN_INTENSITY, FROZEN_TINT),
        ambition_sim_view::ReactionHold::Paralyzed => return (crackle_intensity(tick), CRACKLE_TINT),
        ambition_sim_view::ReactionHold::Buried
        | ambition_sim_view::ReactionHold::Crumpling
        | ambition_sim_view::ReactionHold::Helpless
        | ambition_sim_view::ReactionHold::Slowed
        | ambition_sim_view::ReactionHold::None => {}
    }
    // Armor: a cool steel sheen while a heavy swing cannot be staggered.
    // After the flashes (a landed hit on armor still shows as a hit) and
    // before the blink (an armored body is hittable, an i-framed one is not).
    if facts.armored {
        return (armor_sheen_intensity(tick), ARMOR_TINT);
    }
    if facts.iframe_blink {
        return (blink_intensity(tick), BLINK_TINT);
    }
    if let Some(charge) = facts.move_charge {
        return (charge_pulse_intensity(charge, tick), CHARGE_TINT);
    }
    // Last: a helpless fall and a slow are long, and each cue above is about
    // this moment.
    match facts.hold {
        ambition_sim_view::ReactionHold::Helpless => (helpless_intensity(tick), HELPLESS_TINT),
        ambition_sim_view::ReactionHold::Slowed => (SLOWED_INTENSITY, SLOWED_TINT),
        _ => (0.0, FLASH_TINT),
    }
}

/// The dimming of a helpless fall at one sim tick: a slow triangle wave that
/// never clears, so the body is dark for the whole fall.
fn helpless_intensity(tick: u64) -> f32 {
    let phase = (tick % HELPLESS_PERIOD_TICKS) as f32 / HELPLESS_PERIOD_TICKS as f32;
    HELPLESS_BASE_INTENSITY + (HELPLESS_PEAK_INTENSITY - HELPLESS_BASE_INTENSITY) * (1.0 - (2.0 * phase - 1.0).abs())
}

/// A paralysis's crackle at one sim tick: bright and dim on alternate pairs
/// of ticks, so it reads as current rather than as a steady glow.
fn crackle_intensity(tick: u64) -> f32 {
    if (tick / 2) % 2 == 0 { 0.75 } else { 0.3 }
}

/// The impact flash's intensity for a connect of this strength.
///
/// `0.0` only when no hitlag runs: a body in hitlag always flashes. Between
/// the floor and ceiling the intensity is proportional, with no threshold.
fn impact_intensity(strength: f32) -> f32 {
    if strength <= 0.0 {
        return 0.0;
    }
    let strength = strength.clamp(0.0, 1.0);
    IMPACT_MIN_INTENSITY + (IMPACT_MAX_INTENSITY - IMPACT_MIN_INTENSITY) * strength
}

/// Map a parry beat's seconds-remaining into a `0..=1` intensity.
///
/// Holds near full for most of the beat, then cuts, so it reads as a snap,
/// not a slow fade.
fn normalize_parry_flash(seconds: f32) -> f32 {
    if seconds <= 0.0 {
        return 0.0;
    }
    let fade_end = REFERENCE_PARRY_SECONDS * (1.0 - PARRY_HOLD_FRACTION);
    if seconds >= fade_end {
        1.0
    } else {
        (seconds / fade_end).clamp(0.0, 1.0)
    }
}

/// The smash-charge pulse's intensity at one sim tick.
///
/// Rate and peak both rise monotonically with the held fraction: a slow dim
/// throb when the hold latches, a hard bright strobe when loaded. The exact
/// curve is tuning; that it never falls as charge rises is a rule.
fn charge_pulse_intensity(charge: f32, tick: u64) -> f32 {
    let charge = charge.clamp(0.0, 1.0);
    let rate = CHARGE_RATE_LATCHED + (CHARGE_RATE_LOADED - CHARGE_RATE_LATCHED) * charge;
    let peak = CHARGE_PEAK_LATCHED + (CHARGE_PEAK_LOADED - CHARGE_PEAK_LATCHED) * charge;
    // Wrap before the float conversion so a long match keeps precision.
    let phase = (((tick % CHARGE_PHASE_WRAP) as f32) * rate).fract();
    // Triangle, like the blink: a square wave reads as a dropped frame.
    peak * (1.0 - (2.0 * phase - 1.0).abs())
}

/// The armor sheen's intensity at one sim tick: a triangle wave between
/// [`ARMOR_BASE_INTENSITY`] and [`ARMOR_PEAK_INTENSITY`], so the body stays
/// tinted for the whole window.
fn armor_sheen_intensity(tick: u64) -> f32 {
    let phase = (tick % ARMOR_PERIOD_TICKS) as f32 / ARMOR_PERIOD_TICKS as f32;
    ARMOR_BASE_INTENSITY + (ARMOR_PEAK_INTENSITY - ARMOR_BASE_INTENSITY) * (1.0 - (2.0 * phase - 1.0).abs())
}

/// The blink's intensity at one sim tick: a triangle wave over
/// [`BLINK_PERIOD_TICKS`], peaking at [`BLINK_PEAK_INTENSITY`].
///
/// A triangle, not a square: a hard square at 6 Hz reads as a dropped frame.
fn blink_intensity(tick: u64) -> f32 {
    let phase = (tick % BLINK_PERIOD_TICKS) as f32 / BLINK_PERIOD_TICKS as f32;
    BLINK_PEAK_INTENSITY * (1.0 - (2.0 * phase - 1.0).abs())
}

/// Map seconds remaining to a [0, 1] intensity. Holds 1.0 for the first 80% of
/// `REFERENCE_FLASH_SECONDS`, then ramps linearly to 0. Clamped to 1.0 above
/// the reference and 0.0 at or below zero.
fn normalize_hit_flash(seconds: f32) -> f32 {
    if seconds <= 0.0 {
        return 0.0;
    }
    let fade_end = REFERENCE_FLASH_SECONDS * (1.0 - FLASH_HOLD_FRACTION);
    if seconds >= fade_end {
        1.0
    } else {
        (seconds / fade_end).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "android"))]
    #[test]
    fn a_damage_flash_uses_the_current_draws_and_gate_light_requests_the_whole_image() {
        use ambition_persistence::settings::{VisualQualityBudget, VisualQualityProfile};
        use ambition_platformer2d_shared_tangle::gameplay_presentation::ActiveDefensePresentationPolicy;
        use ambition_sim_view::{ActorAnimIndex, BodyPoseView, FeatureViewIndex, PassageLookView};
        use ambition_sprite_sheet::character::rigged::ComposedBodyDemand;

        let mut app = App::new();
        let profile = VisualQualityProfile::Ultra;
        app.init_resource::<ambition_time::SimTick>()
            .init_resource::<ActiveDefensePresentationPolicy>()
            .init_resource::<FeatureViewIndex>()
            .init_resource::<ActorAnimIndex>()
            .init_resource::<ComposedBodyDemand>()
            .insert_resource(crate::quality::ResolvedVisualQuality {
                profile,
                budget: VisualQualityBudget::for_profile(profile),
            })
            .add_systems(Update, sample_hit_flashes);
        let world = app.world_mut();
        let hit = world
            .spawn((
                PlayerVisual,
                BodyPoseView {
                    hit_flash_secs: 0.18,
                    ..default()
                },
            ))
            .id();
        let gate = world
            .spawn((
                PlayerVisual,
                BodyPoseView::default(),
                PassageLookView {
                    alpha: 1.0,
                    scale: 1.0,
                    transit: 0.5,
                    ..default()
                },
            ))
            .id();

        app.update();

        let world = app.world();
        assert_eq!(world.get::<PresentedFlash>(hit).unwrap().intensity, 1.0);
        assert_eq!(world.get::<PresentedFlash>(gate).unwrap().transit, 0.5);
        let demand = world.resource::<ComposedBodyDemand>();
        assert!(!demand.is_declared(hit));
        assert!(demand.is_declared(gate));
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn a_flash_follows_the_prepared_frame_without_a_plane_sprite() {
        use bevy::image::TextureAtlasLayout;
        use bevy::sprite::Anchor;
        use crate::rendering::PreparedSpriteFrame;

        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<PlanarUnitQuad>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<TextureAtlasLayout>>()
            .init_resource::<Assets<HitFlashMaterial>>()
            .init_resource::<ambition_time::SimTick>()
            .add_systems(Update, (sync_hit_flash_overlays, cleanup_hit_flash_overlays).chain());
        let world = app.world_mut();
        let mut layout = TextureAtlasLayout::new_empty(UVec2::new(40, 30));
        let index = layout.add_texture(URect::new(10, 10, 30, 25));
        let layout = world.resource_mut::<Assets<TextureAtlasLayout>>().add(layout);
        let image = Handle::<Image>::default();
        let prepared = PreparedSpriteFrame {
            raster: Sprite {
                image: image.clone(),
                texture_atlas: Some(TextureAtlas { layout, index }),
                rect: Some(Rect::new(2.0, 5.0, 10.0, 14.0)),
                custom_size: Some(Vec2::new(16.0, 18.0)),
                flip_x: true,
                flip_y: true,
                ..default()
            },
            anchor: Anchor::BOTTOM_LEFT,
        };
        let body = world.spawn((
            prepared,
            Transform::from_xyz(31.0, 43.0, 6.0),
            PresentedFlash::default(),
        )).id();
        app.update();
        assert!(app.world().get::<HitFlashSource>(body).is_none());

        app.world_mut().entity_mut(body).insert(PresentedFlash {
            intensity: 0.75,
            tint: FLASH_TINT,
            ..default()
        });
        app.update();
        let world = app.world();
        let overlay = world.get::<HitFlashSource>(body).unwrap().whole.unwrap();
        assert_eq!(world.get::<PresentationOf>(overlay).unwrap().0, body);
        assert_eq!(*world.get::<Visibility>(overlay).unwrap(), Visibility::Visible);
        let transform = world.get::<Transform>(overlay).unwrap();
        assert_eq!(transform.translation, Vec3::new(39.0, 52.0, 6.0 + FLASH_OVERLAY_Z_BIAS));
        assert_eq!(transform.scale, Vec3::new(16.0, 18.0, 1.0));
        let draw = world.get::<PreparedPlanarMesh<HitFlashMaterial>>(overlay).unwrap();
        let material = world.resource::<Assets<HitFlashMaterial>>().get(&draw.material).unwrap();
        assert_eq!(material.color_texture, image);
        assert_eq!(material.uv_rect, Vec4::new(12.0 / 40.0, 15.0 / 30.0, 20.0 / 40.0, 24.0 / 30.0));
        assert_eq!(material.control, Vec4::new(1.0, 3.0, 0.0, 0.0));
        assert_eq!(world.get::<MeshTag>(overlay), Some(&intensity_tag(0.75)));

        let prepared = app.world_mut().entity_mut(body).take::<PreparedSpriteFrame>().unwrap();
        app.update();
        assert_eq!(*app.world().get::<Visibility>(overlay).unwrap(), Visibility::Hidden);

        app.world_mut().entity_mut(body).insert(prepared);
        app.update();
        assert_eq!(*app.world().get::<Visibility>(overlay).unwrap(), Visibility::Visible);

        app.world_mut().despawn(body);
        app.update();
        assert!(app.world().get_entity(overlay).is_err());
    }

    /// Above the reference duration: full intensity.
    #[test]
    fn normalize_above_reference_saturates() {
        assert_eq!(normalize_hit_flash(0.5), 1.0);
        assert_eq!(normalize_hit_flash(REFERENCE_FLASH_SECONDS), 1.0);
    }

    /// At and below zero: dark.
    #[test]
    fn normalize_at_or_below_zero_is_dark() {
        assert_eq!(normalize_hit_flash(0.0), 0.0);
        assert_eq!(normalize_hit_flash(-0.1), 0.0);
    }

    /// Inside the fade window the value scales linearly.
    #[test]
    fn normalize_fades_in_final_window() {
        let fade_end = REFERENCE_FLASH_SECONDS * (1.0 - FLASH_HOLD_FRACTION);
        let mid = fade_end * 0.5;
        let intensity = normalize_hit_flash(mid);
        assert!(
            (intensity - 0.5).abs() < 1e-3,
            "expected ~0.5 at fade midpoint; got {intensity}",
        );
    }

    /// Above the fade window but below the reference: full white.
    #[test]
    fn normalize_in_hold_window_full_intensity() {
        let fade_end = REFERENCE_FLASH_SECONDS * (1.0 - FLASH_HOLD_FRACTION);
        let between = (fade_end + REFERENCE_FLASH_SECONDS) * 0.5;
        assert_eq!(normalize_hit_flash(between), 1.0);
    }

    /// A hidden body flashes nothing. The overlay is a separate root, always
    /// `Visible`, using the source's image. Without the visibility check, a hit
    /// while balled up painted the robot silhouette over the morph ball.
    #[test]
    fn a_hidden_source_shows_nothing_however_hard_it_was_hit() {
        assert_eq!(look(flash(10.0), 0).0, 0.0);
        assert_eq!(look(flash(0.2), 0).0, 0.0);
        // The blink is hidden by the same rule, at its peak tick.
        assert_eq!(look(intangible(), BLINK_PERIOD_TICKS / 2).0, 0.0);

        fn look(facts: OverlayFacts, tick: u64) -> (f32, Vec3) {
            overlay_look(facts, tick, Some(Visibility::Hidden))
        }
    }

    /// The guard is narrow: a visible, inherited, or unknown source flashes as
    /// before.
    #[test]
    fn a_visible_source_still_flashes_exactly_as_before() {
        for vis in [Some(Visibility::Visible), Some(Visibility::Inherited), None] {
            let (intensity, tint) = overlay_look(flash(10.0), 0, vis);
            assert_eq!(intensity, normalize_hit_flash(10.0), "{vis:?}");
            assert_eq!(tint, FLASH_TINT);
            assert_eq!(overlay_look(OverlayFacts::default(), 0, vis).0, 0.0);
        }
    }

    /// The renderer gets semantic causes plus the active route policy, not a
    /// Mary-O special case. Ordinary iframe policy leaves content-owned
    /// empowerment alone; another route can opt that cause into the blink.
    #[test]
    fn route_policy_composes_character_owned_empowerment_with_shared_iframes() {
        use ambition_platformer2d_shared_tangle::gameplay_presentation::{
            DefenseCueCauses, DefensePresentationPolicy,
        };

        let ordinary_iframes = DefensePresentationPolicy::shared_iframe_blink();
        let empowerment_blinks = ordinary_iframes.with_blink(DefenseCueCauses::EMPOWERED);

        let mut pose = ambition_sim_view::BodyPoseView {
            unhittable: true,
            defense_cues: DefenseCueCauses::EMPOWERED,
            ..Default::default()
        };

        assert!(
            !overlay_facts_from_pose(&pose, ordinary_iframes).iframe_blink,
            "content-owned empowerment was implicitly treated as a shared iframe"
        );
        assert!(
            overlay_facts_from_pose(&pose, empowerment_blinks).iframe_blink,
            "a route cannot explicitly opt empowerment into the shared effect"
        );

        // Add a move iframe on the same body. The empowerment stays independent;
        // the move iframe opts into the shared blink.
        pose.defense_cues = DefenseCueCauses::EMPOWERED.union(DefenseCueCauses::MOVE_IFRAME);
        let facts = overlay_facts_from_pose(&pose, ordinary_iframes);
        assert!(facts.iframe_blink);
        assert!(
            overlay_look(facts, BLINK_PERIOD_TICKS / 2, None).0 > 0.0,
            "a content-owned effect swallowed a simultaneous shared iframe cue"
        );

        // Respawn protection is independently optable as an ordinary iframe.
        pose.defense_cues = DefenseCueCauses::RESPAWN;
        assert!(overlay_facts_from_pose(&pose, ordinary_iframes).iframe_blink);

        // Causes do not override the canonical hit-eligibility fact.
        pose.unhittable = false;
        assert!(!overlay_facts_from_pose(&pose, ordinary_iframes).iframe_blink);
    }

    /// A body struck out of its own dodge reads as struck. Otherwise the blink
    /// would hide the flash on the frames the flash marks.
    #[test]
    fn the_damage_flash_outranks_the_intangibility_blink() {
        let both = OverlayFacts {
            hit_flash_secs: Some(0.2),
            hold: Default::default(),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            iframe_blink: true,
            move_charge: None,
            transit: 0.0,
            armored: false,
        };
        // Every tick of the blink cycle, including its peak.
        for tick in 0..BLINK_PERIOD_TICKS * 2 {
            let (intensity, tint) = overlay_look(both, tick, None);
            assert_eq!(tint, FLASH_TINT, "tick {tick}");
            assert_eq!(intensity, normalize_hit_flash(0.2), "tick {tick}");
        }
        // Once the flash drains, the blink takes over.
        let after = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.0),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            iframe_blink: true,
            move_charge: None,
            transit: 0.0,
            armored: false,
        };
        let (intensity, tint) = overlay_look(after, BLINK_PERIOD_TICKS / 2, None);
        assert_eq!(tint, BLINK_TINT);
        assert!(intensity > 0.0);
    }

    /// The blink runs for exactly as long as the body is unhittable, pulses
    /// rather than holding, and never reaches the flash's full white.
    #[test]
    fn the_blink_pulses_only_while_the_body_cannot_be_struck() {
        let mut peak: f32 = 0.0;
        let mut trough = f32::MAX;
        for tick in 0..BLINK_PERIOD_TICKS {
            let (intensity, tint) = overlay_look(intangible(), tick, None);
            assert_eq!(tint, BLINK_TINT);
            peak = peak.max(intensity);
            trough = trough.min(intensity);
        }
        assert!(peak > trough, "a blink that never varies is a tint");
        assert!(peak <= BLINK_PEAK_INTENSITY);
        assert!(peak < 1.0, "the blink must not erase the silhouette");
        // Hittable again: the overlay goes dark on the very next tick.
        assert_eq!(overlay_look(OverlayFacts::default(), 0, None).0, 0.0);
    }

    /// A merely raised shield is not intangibility. The predicate lives in the
    /// simulation, so all this side owes is: no fact, no blink.
    #[test]
    fn nothing_blinks_without_the_resolved_fact() {
        for tick in 0..BLINK_PERIOD_TICKS * 3 {
            assert_eq!(overlay_look(OverlayFacts::default(), tick, None).0, 0.0);
        }
    }

    /// The pulse gets faster and brighter as the hold fills, never dimmer.
    #[test]
    fn the_charge_pulse_quickens_and_brightens_monotonically() {
        let peak_over_a_cycle = |charge: f32| {
            // Long enough to contain a whole cycle at the slowest rate.
            (0..CHARGE_PHASE_WRAP)
                .map(|tick| charge_pulse_intensity(charge, tick))
                .fold(0.0_f32, f32::max)
        };
        let crossings = |charge: f32| {
            // How often the pulse returns to its bright half: a measured proxy
            // for rate.
            (1..600)
                .filter(|tick| {
                    let previous = charge_pulse_intensity(charge, tick - 1);
                    let now = charge_pulse_intensity(charge, *tick);
                    previous < now && previous == 0.0
                })
                .count()
        };

        let latched = peak_over_a_cycle(0.0);
        let half = peak_over_a_cycle(0.5);
        let loaded = peak_over_a_cycle(1.0);
        assert!(latched < half && half < loaded, "{latched} {half} {loaded}");
        assert!(loaded < 1.0, "the charge must not erase the silhouette");

        assert!(
            crossings(0.0) < crossings(1.0),
            "a loaded charge must pulse faster than a fresh one: {} vs {}",
            crossings(0.0),
            crossings(1.0)
        );
    }

    /// The charge is the lowest-priority cue. Being struck outranks everything;
    /// intangibility outranks a charge because misreading it wastes an attack.
    #[test]
    fn a_charge_yields_to_both_louder_cues() {
        let charging = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.0),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            iframe_blink: false,
            move_charge: Some(1.0),
            transit: 0.0,
            armored: false,
        };
        let mid = (CHARGE_PHASE_WRAP / 7) as u64;
        assert_eq!(overlay_look(charging, mid, None).1, CHARGE_TINT);

        // Intangible while charging (an armoured smash) reads as intangible.
        let intangible_and_charging = OverlayFacts {
            iframe_blink: true,
            ..charging
        };
        assert_eq!(
            overlay_look(intangible_and_charging, mid, None).1,
            BLINK_TINT
        );

        // Struck while charging reads as struck, whatever else is true.
        let struck_while_charging = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.2),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            iframe_blink: true,
            move_charge: Some(1.0),
            transit: 0.0,
            armored: false,
        };
        assert_eq!(overlay_look(struck_while_charging, mid, None).1, FLASH_TINT);
    }

    /// No charge, no pulse — at every tick. The fact is the whole gate.
    #[test]
    fn nothing_pulses_without_a_held_charge() {
        for tick in 0..CHARGE_PHASE_WRAP {
            assert_eq!(overlay_look(OverlayFacts::default(), tick, None).0, 0.0);
        }
    }

    #[test]
    fn projectile_owner_hitstop_does_not_flash() {
        let owner = OverlayFacts {
            hit_strength: 0.8,
            hit_flash_secs: Some(0.0),
            ..Default::default()
        };
        assert_eq!(overlay_look(owner, 0, None).0, 0.0);
    }

    /// A connect flashes in proportion to its strength, with no threshold. A
    /// body not in hitlag does not flash.
    #[test]
    fn the_impact_flash_scales_with_the_connect_rather_than_switching_on() {
        assert_eq!(impact_intensity(0.0), 0.0, "no hitlag, no impact");
        assert_eq!(impact_intensity(-1.0), 0.0);

        // Every connect that produced hitlag is worth light.
        let weakest = impact_intensity(f32::EPSILON);
        assert!(weakest >= IMPACT_MIN_INTENSITY, "{weakest}");

        // Proportional across the band, monotone, and capped.
        let mut previous = 0.0;
        for strength in [0.1, 0.25, 0.5, 0.75, 1.0] {
            let now = impact_intensity(strength);
            assert!(
                now > previous,
                "{strength} did not rise: {now} <= {previous}"
            );
            previous = now;
        }
        assert_eq!(impact_intensity(1.0), IMPACT_MAX_INTENSITY);
        assert_eq!(impact_intensity(9.0), IMPACT_MAX_INTENSITY);
    }

    /// The impact is the loudest cue, and the states it interrupts resume at
    /// their tick phase instead of restarting.
    #[test]
    fn an_impact_interrupts_the_states_without_resetting_them() {
        let struck_mid_charge = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.2),
            parry_flash_secs: 0.0,
            hit_strength: 0.8,
            iframe_blink: true,
            move_charge: Some(0.5),
            transit: 0.0,
            armored: false,
        };
        let tick = 17;
        assert_eq!(
            overlay_look(struck_mid_charge, tick, None).1,
            IMPACT_TINT,
            "a landed hit outranks the flash, the blink and the pulse"
        );

        // When hitlag ends, the states are where the tick puts them.
        let after = OverlayFacts {
            hit_strength: 0.0,
            ..struck_mid_charge
        };
        let (_, tint) = overlay_look(after, tick, None);
        assert_eq!(tint, FLASH_TINT, "the damage tail takes over next");

        let blinking = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.0),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            iframe_blink: true,
            move_charge: Some(0.5),
            transit: 0.0,
            armored: false,
        };
        assert_eq!(
            overlay_look(blinking, tick, None).0,
            blink_intensity(tick),
            "the blink resumes at the tick's phase, not from the start"
        );

        let pulsing = OverlayFacts {
            iframe_blink: false,
            ..blinking
        };
        assert_eq!(
            overlay_look(pulsing, tick, None).0,
            charge_pulse_intensity(0.5, tick),
            "and so does the charge pulse"
        );
    }

    /// S0.8: a frozen body is ice for its whole freeze, a paralyzed one
    /// crackles, and a hit that lands on either shows as a hit first. A buried
    /// body has no tint: its look is its posture.
    #[test]
    fn a_held_body_wears_its_reactions_look_under_a_landed_hit() {
        use ambition_sim_view::ReactionHold;
        let held = |hold| OverlayFacts { hold, hit_flash_secs: Some(0.0), ..OverlayFacts::default() };
        assert_eq!(overlay_look(held(ReactionHold::Frozen), 7, None), (FROZEN_INTENSITY, FROZEN_TINT));
        let crackle: Vec<_> = (0..4).map(|tick| overlay_look(held(ReactionHold::Paralyzed), tick, None)).collect();
        assert!(crackle.iter().all(|(_, tint)| *tint == CRACKLE_TINT));
        assert_ne!(crackle[0].0, crackle[2].0, "the crackle flickers");
        assert_eq!(overlay_look(held(ReactionHold::Buried), 7, None).0, 0.0);
        assert!((0..60).all(|tick| overlay_look(held(ReactionHold::Helpless), tick, None).1 == HELPLESS_TINT));
        let struck = OverlayFacts { hit_flash_secs: Some(10.0), ..held(ReactionHold::Frozen) };
        assert_eq!(overlay_look(struck, 7, None).1, FLASH_TINT, "the hit shows over the ice");
    }

    /// A caught parry snaps, and it is the only evidence: the body took no hit,
    /// so nothing else changed.
    #[test]
    fn a_caught_parry_snaps_and_is_the_only_evidence() {
        // A parried body: unhittable while the window is open, no charge, no
        // wound. This is the state a real parry leaves.
        let parried = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.0),
            parry_flash_secs: REFERENCE_PARRY_SECONDS,
            hit_strength: 0.0,
            iframe_blink: true,
            move_charge: None,
            transit: 0.0,
            armored: false,
        };
        let (intensity, tint) = overlay_look(parried, 0, None);
        assert_eq!(tint, PARRY_TINT, "the parry outranks the i-frame blink");
        assert_eq!(intensity, 1.0);

        // It snaps: near full for most of the beat, then cuts.
        let fade_end = REFERENCE_PARRY_SECONDS * (1.0 - PARRY_HOLD_FRACTION);
        assert_eq!(normalize_parry_flash(fade_end), 1.0);
        let cutting = normalize_parry_flash(fade_end * 0.5);
        assert!(cutting > 0.0 && cutting < 1.0, "{cutting}");
        assert_eq!(normalize_parry_flash(0.0), 0.0);
        assert_eq!(normalize_parry_flash(-1.0), 0.0);

        // Beat over: the blink it was covering resumes at the tick's phase.
        let after = OverlayFacts {
            parry_flash_secs: 0.0,
            ..parried
        };
        assert_eq!(overlay_look(after, 7, None).0, blink_intensity(7));
    }

    /// If a second strike lands inside the parry beat, being struck wins.
    #[test]
    fn a_strike_landing_inside_the_parry_beat_still_reads_as_a_strike() {
        let struck_mid_parry = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.2),
            parry_flash_secs: REFERENCE_PARRY_SECONDS,
            hit_strength: 0.6,
            iframe_blink: false,
            move_charge: None,
            transit: 0.0,
            armored: false,
        };
        assert_eq!(overlay_look(struck_mid_parry, 0, None).1, IMPACT_TINT);
    }

    /// No caught strike, no snap — at every tick, whatever else is true.
    #[test]
    fn nothing_snaps_without_a_caught_parry() {
        let raised_guard = OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.0),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            // A raised guard in its parry window is unhittable: the state a cue
            // driven by `parrying()` would fire on.
            iframe_blink: true,
            move_charge: None,
            transit: 0.0,
            armored: false,
        };
        for tick in 0..BLINK_PERIOD_TICKS * 3 {
            assert_eq!(
                overlay_look(raised_guard, tick, None).1,
                BLINK_TINT,
                "tick {tick} must read as the i-frame blink, not a parry"
            );
        }
    }

    fn flash(secs: f32) -> OverlayFacts {
        OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(secs),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            iframe_blink: false,
            move_charge: None,
            transit: 0.0,
            armored: false,
        }
    }

    fn intangible() -> OverlayFacts {
        OverlayFacts {
            hold: Default::default(),
            hit_flash_secs: Some(0.0),
            parry_flash_secs: 0.0,
            hit_strength: 0.0,
            iframe_blink: true,
            move_charge: None,
            transit: 0.0,
            armored: false,
        }
    }
}
