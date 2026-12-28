//! One sprite, one simple visual manipulation.
//!
//! [`SpriteEffect`] names one reusable way to alter a sprite's pixels. Other
//! special-purpose ways exist: `Sprite.color` (the built-in multiply), the
//! projectile catalog's `EnergyTinted` art source, the hit-flash silhouette
//! overlay, and the portal-clip material's `tint` uniform.
//!
//! The operation matters more than the colour. A multiply cannot recolour art
//! that already has a colour: orange times green is dark mud. Only
//! [`SpriteEffect::HueShift`] turns a blue gun red and keeps its shading,
//! highlights and antialiased edges.
//!
//! | effect | what it can do | cost |
//! |---|---|---|
//! | [`Tint`](SpriteEffect::Tint) | darken / warm / flash; recolour WHITE art | free — writes `Sprite.color`, batches with every other sprite |
//! | [`HueShift`](SpriteEffect::HueShift) | recolour COLOURED art, keeping shading | one material |
//! | [`Saturate`](SpriteEffect::Saturate) | greyscale ... punchier | one material |
//! | [`Silhouette`](SpriteEffect::Silhouette) | shape only, flat colour | one material |
//! `Tint` does not use the material. The built-in sprite pipeline already
//! applies it per instance, so a mesh would only add a pipeline switch.
//! [`SpriteEffect::needs_material`] decides this split.
//! [`SpriteEffect::needs_material`] is where that split is decided, once.

use bevy::asset::embedded_asset;
use bevy::camera::primitives::Aabb;
use bevy::platform::collections::HashMap;
use bevy::image::TextureAtlasLayout;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d};

pub mod planar;
mod prepared_frame;
mod quad;
pub mod subdivision;
pub mod source_frame;

pub use prepared_frame::PreparedSpriteFrame;
pub use quad::{anchored_quad_corners, place_anchored_quad};
use planar::{install_planar_material, PlanarMesh2d, PreparedPlanarMesh};

fn effect_quad_bounds() -> Aabb {
    let half = Vec3::new(0.5, 0.5, 0.0);
    Aabb::from_min_max(-half, half)
}

/// One simple visual manipulation of a sprite's own pixels.
///
/// Attach beside a `Sprite`. [`apply_free_sprite_effects`] applies the ones the
/// built-in pipeline can do; the rest are drawn through [`SpriteFxMaterial`] by
/// whoever spawns the quad (see [`SpriteFxMaterial::for_effect`]).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum SpriteEffect {
    /// Multiply the sprite by a colour — exactly `Sprite.color`, and free.
    ///
    /// ⚠ Multiply can only ever DARKEN toward the given colour. It recolours
    /// white or greyscale art perfectly and coloured art not at all; reach for
    /// [`HueShift`](Self::HueShift) when the art already has a hue.
    Tint(Color),
    /// Rotate the hue by `degrees`, keeping luminance and saturation.
    ///
    /// Grey pixels lie on the rotation axis and are unchanged, so white
    /// highlights stay white and black outlines stay black — the sprite reads
    /// as the same drawing in a different colour rather than as a colour wash.
    HueShift { degrees: f32 },
    /// Scale saturation about luminance: `0.0` greyscale, `1.0` unchanged,
    /// `> 1.0` more vivid.
    Saturate { factor: f32 },
    /// A flat colour masked by the sprite's alpha: shape, no interior detail.
    Silhouette(Color),
}

impl SpriteEffect {
    /// Does drawing this effect require [`SpriteFxMaterial`], or can the
    /// built-in sprite pipeline express it?
    ///
    /// The one place the free/shader split is decided, so a new effect cannot
    /// disagree with itself between the spawn path and the apply system.
    pub fn needs_material(self) -> bool {
        !matches!(self, SpriteEffect::Tint(_))
    }

    /// `(operation, scalar argument, colour argument)` as the shader reads them.
    /// Kept next to the variants so the WGSL opcodes have exactly one author.
    fn shader_args(self) -> (f32, f32, Color) {
        match self {
            SpriteEffect::Tint(color) => (0.0, 0.0, color),
            SpriteEffect::HueShift { degrees } => (1.0, degrees, Color::WHITE),
            SpriteEffect::Saturate { factor } => (2.0, factor, Color::WHITE),
            SpriteEffect::Silhouette(color) => (3.0, 0.0, color),
        }
    }
}

/// The sprite colour a [`SpriteEffect::Tint`] overwrote, so the tint can be
/// taken back off.
///
/// The free path mutates `Sprite.color`, so it records the previous value to
/// stay reversible, as [`SpriteFxDrawn`] does for the mesh path. Without it,
/// removing the effect would leave the tint, and a second tint would record
/// the first as the original.
#[derive(Component, Clone, Copy, Debug)]
pub struct SpriteFxTinted {
    /// `Sprite.color` as it was before the tint.
    pub original_color: Color,
}

/// Apply the effects the built-in sprite pipeline can express, in place.
///
/// Only [`SpriteEffect::Tint`] qualifies; the others need a material and are
/// left to the caller that draws the quad, so this system never silently
/// half-applies a hue shift by writing its (white) colour argument.
///
/// It also removes the tint when the effect stops being a tint. A hue shift
/// must reach [`draw_sprite_effects`] with the untinted sprite, or the tint is
/// stored as the original and survives every restore. So this runs first in
/// `PostUpdate`.
pub fn apply_free_sprite_effects(
    mut commands: Commands,
    mut sprites: Query<(Entity, &SpriteEffect, &mut Sprite, Option<&SpriteFxTinted>)>,
) {
    for (entity, effect, mut sprite, tinted) in &mut sprites {
        if let SpriteEffect::Tint(color) = *effect {
            if tinted.is_none() {
                commands.entity(entity).insert(SpriteFxTinted {
                    original_color: sprite.color,
                });
            }
            if sprite.color != color {
                sprite.color = color;
            }
        } else if let Some(tinted) = tinted {
            // The effect changed out of `Tint`; give the colour back before the
            // mesh path clones this sprite as its original.
            sprite.color = tinted.original_color;
            commands.entity(entity).remove::<SpriteFxTinted>();
        }
    }
}

/// Give back the colour a [`SpriteEffect::Tint`] took, once the effect is gone.
///
/// The sibling of [`restore_sprites_without_effects`] for the free path. It runs
/// unconditionally — the free path has no render-stack prerequisites — so a
/// headless host cancels a tint exactly as a rendering one does.
pub fn restore_tinted_sprites_without_effects(
    mut commands: Commands,
    mut orphaned: Query<(Entity, &mut Sprite, &SpriteFxTinted), Without<SpriteEffect>>,
) {
    for (entity, mut sprite, tinted) in &mut orphaned {
        sprite.color = tinted.original_color;
        commands.entity(entity).remove::<SpriteFxTinted>();
    }
}

/// Identity of one distinct material draw, so identical ones share a handle.
///
/// ⚠ Floats are keyed by their BIT PATTERN, not their value. That is exact and
/// deliberate: two hue angles that differ in the last bit are two different
/// draws and must not collide, and `f32` has no `Eq` for the good reason that
/// `NaN != NaN`. A `NaN` angle keys consistently here and the shader renders
/// whatever it renders — a wrong colour, never a wrong entity's material.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialKey {
    control: [u32; 4],
    colour: [u32; 4],
    uv_rect: [u32; 4],
    image: AssetId<Image>,
}

impl MaterialKey {
    /// A [`FollowingSpriteEffect`]'s draw: the effect's, flipped as the sprite
    /// is and drawn in the sprite's own colour.
    fn with_colour(
        effect: SpriteEffect,
        basis: &SpriteFrameBasis,
        image: &Handle<Image>,
        flip_x: bool,
        flip_y: bool,
        colour: Color,
    ) -> Self {
        let mut key = Self::new(effect, basis, image, flip_x);
        let c = colour.to_linear();
        let bits = |v: Vec4| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits(), v.w.to_bits()];
        key.control[3] = (if flip_y { 1.0f32 } else { 0.0 }).to_bits();
        key.colour = bits(Vec4::new(c.red, c.green, c.blue, c.alpha));
        key
    }

    fn new(effect: SpriteEffect, basis: &SpriteFrameBasis, image: &Handle<Image>, flip_x: bool) -> Self {
        let (op, scalar, colour) = effect.shader_args();
        let c = colour.to_linear();
        let bits = |v: Vec4| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits(), v.w.to_bits()];
        Self {
            control: bits(Vec4::new(op, if flip_x { 1.0 } else { 0.0 }, scalar, 0.0)),
            colour: bits(Vec4::new(c.red, c.green, c.blue, c.alpha)),
            uv_rect: bits(basis.uv_rect),
            image: image.id(),
        }
    }
}

/// Marks a sprite this crate has taken over and is drawing as a mesh, holding
/// the `Sprite` it replaced so the entity can be handed back unchanged.
///
/// ⭐ The original is STORED rather than rebuilt. A sprite carries flip, anchor,
/// custom size, atlas index and image; reconstructing one from the mesh draw
/// would quietly drop whichever of those the reconstruction forgot, and the
/// entity would come back subtly different from the one that went in.
#[derive(Component, Clone, Debug)]
pub struct SpriteFxDrawn {
    /// The sprite as it was before this crate replaced its draw.
    pub original: Sprite,
    /// `Transform.scale` as it was before the quad's size was written into it.
    ///
    /// The quad's scale is not the entity's scale. The mesh is a unit
    /// `Rectangle`, so the draw writes `basis.size * scale` into the transform.
    /// Without a restore, the entity keeps that magnified scale, and it
    /// compounds on each redraw.
    pub original_scale: Vec3,
    /// The effect the current mesh draw was built for, so a CHANGED effect
    /// rebuilds and an unchanged one costs nothing.
    pub drawn_for: SpriteEffect,
}

/// Draw sprites carrying a shader [`SpriteEffect`] as a textured quad.
///
/// This makes the effect a component, not a draw protocol. A caller adds
/// [`SpriteEffect`] beside its `Sprite`; it does not build a mesh, resolve an
/// atlas frame, or own a material handle.
///
/// An unloaded texture leaves the sprite alone. `sprite_frame_basis` returns
/// `None` until the image or atlas layout arrives, and the effect applies on a
/// later frame.
pub fn draw_sprite_effects(
    mut commands: Commands,
    mut materials: ResMut<Assets<SpriteFxMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    images: Res<Assets<Image>>,
    mut quad: Local<Option<Handle<Mesh>>>,
    mut cache: Local<HashMap<MaterialKey, Handle<SpriteFxMaterial>>>,
    fresh: Query<(Entity, &SpriteEffect, &Sprite, &Transform), Without<SpriteFxDrawn>>,
    mut drawn: Query<(Entity, &SpriteEffect, &mut SpriteFxDrawn, &mut Transform)>,
) {
    for (entity, effect, sprite, transform) in &fresh {
        if !effect.needs_material() {
            continue;
        }
        let Some(basis) = sprite_frame_basis(sprite, &layouts, &images) else {
            continue;
        };
        let mesh = quad
            .get_or_insert_with(|| meshes.add(Rectangle::default()))
            .clone();
        // ⛔ CACHED, because the callers that most want an effect are the ones
        // that respawn their sprite every frame. The portal gun's visual is
        // despawned and rebuilt each tick; minting a material per entity per
        // tick would push a new asset through `Assets` sixty times a second for
        // a gun whose colour never changes. Identical draws share one handle,
        // so a hue-shifted gun costs ONE material for the life of the process.
        let key = MaterialKey::with_colour(*effect, &basis, &sprite.image, sprite.flip_x, sprite.flip_y, sprite.color);
        let material = cache
            .entry(key)
            .or_insert_with(|| {
                materials.add(
                    SpriteFxMaterial::for_effect(*effect, basis, sprite.image.clone(), sprite.flip_x)
                        .flipped_y(sprite.flip_y)
                        .coloured(sprite.color),
                )
            })
            .clone();
        let mut entity_commands = commands.entity(entity);
        entity_commands.insert((
            SpriteFxDrawn {
                original: sprite.clone(),
                original_scale: transform.scale,
                drawn_for: *effect,
            },
            PreparedPlanarMesh { mesh, material },
            effect_quad_bounds(),
            Transform {
                scale: (basis.size * transform.scale.truncate()).extend(1.0),
                ..*transform
            },
        ));
        entity_commands.remove::<Sprite>();
    }

    // An effect CHANGED on an entity already drawn as a mesh: put the sprite
    // back and let the pass above rebuild it. Restoring first is what keeps the
    // stored original authoritative rather than accumulating edits.
    for (entity, effect, mut state, mut transform) in &mut drawn {
        if state.drawn_for == *effect {
            continue;
        }
        state.drawn_for = *effect;
        transform.scale = state.original_scale;
        let mut entity_commands = commands.entity(entity);
        entity_commands.insert(state.original.clone());
        entity_commands
            .remove::<(PreparedPlanarMesh<SpriteFxMaterial>, Aabb, SpriteFxDrawn)>();
    }
}

/// Hand back a sprite whose [`SpriteEffect`] was removed.
///
/// Without this, removing the effect would leave the entity drawn as a mesh
/// forever — the effect would be un-cancellable, which is a worse bug than it
/// never having applied.
pub fn restore_sprites_without_effects(
    mut commands: Commands,
    mut orphaned: Query<(Entity, &SpriteFxDrawn, &mut Transform), Without<SpriteEffect>>,
) {
    for (entity, state, mut transform) in &mut orphaned {
        transform.scale = state.original_scale;
        let mut entity_commands = commands.entity(entity);
        entity_commands.insert(state.original.clone());
        entity_commands
            .remove::<(PreparedPlanarMesh<SpriteFxMaterial>, Aabb, SpriteFxDrawn)>();
    }
}

/// Draw the current frame through a shader [`SpriteEffect`]. The child quad
/// uses the source color. The source rasters are transparent while it draws.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct FollowingSpriteEffect(pub SpriteEffect);

/// The quad a [`FollowingSpriteEffect`] draws with: a child of the sprite.
#[derive(Component, Clone, Copy, Debug)]
pub struct FollowingFxQuad;

/// A sprite drawn by a [`FollowingFxQuad`]: the quad, and the colour the
/// sprite had, which the quad draws with and a cancel gives back.
#[derive(Component, Clone, Copy, Debug)]
pub struct FollowingFxSource {
    pub quad: Entity,
    pub original_color: Color,
}

/// Keep each [`FollowingSpriteEffect`]'s quad on its sprite's current frame:
/// spawn it once (and blank the sprite), then each tick give it the frame's
/// material, size and anchor offset.
#[allow(clippy::type_complexity)]
pub fn draw_following_sprite_effects(
    mut commands: Commands,
    mut materials: ResMut<Assets<SpriteFxMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    images: Res<Assets<Image>>,
    mut unit_quad: Local<Option<Handle<Mesh>>>,
    mut cache: Local<HashMap<MaterialKey, Handle<SpriteFxMaterial>>>,
    mut sources: Query<
        (
            Entity,
            &FollowingSpriteEffect,
            Option<&mut Sprite>,
            Option<&bevy::sprite::Anchor>,
            Option<&mut PreparedSpriteFrame>,
            Option<&FollowingFxSource>,
        ),
        Or<(With<Sprite>, With<PreparedSpriteFrame>)>,
    >,
    mut quads: Query<(&mut Transform, &mut PreparedPlanarMesh<SpriteFxMaterial>), With<FollowingFxQuad>>,
) {
    for (entity, effect, plane, anchor, prepared, source) in &mut sources {
        if !effect.0.needs_material() {
            continue;
        }
        let Some((sprite, anchor)) = PreparedSpriteFrame::select(prepared.as_deref(), plane.as_deref(), anchor, false) else {
            continue;
        };
        let colour = source.map_or(sprite.color, |source| source.original_color);
        if let Some(basis) = sprite_frame_basis(sprite, &layouts, &images) {
            let key = MaterialKey::with_colour(effect.0, &basis, &sprite.image, sprite.flip_x, sprite.flip_y, colour);
            let material = cache
                .entry(key)
                .or_insert_with(|| {
                    materials.add(
                        SpriteFxMaterial::for_effect(effect.0, basis, sprite.image.clone(), sprite.flip_x)
                            .flipped_y(sprite.flip_y)
                            .coloured(colour),
                    )
                })
                .clone();
            let anchor = anchor.map_or(Vec2::ZERO, |anchor| anchor.0);
            let placed = place_anchored_quad(&Transform::IDENTITY, anchor, basis.size);
            match source.and_then(|source| quads.get_mut(source.quad).ok()) {
                Some((mut transform, mut drawn)) => {
                    transform.set_if_neq(placed);
                    if drawn.material != material {
                        drawn.material = material;
                    }
                }
                None => {
                    let mesh = unit_quad.get_or_insert_with(|| meshes.add(Rectangle::default())).clone();
                    let quad = commands
                        .spawn((
                            FollowingFxQuad,
                            PreparedPlanarMesh { mesh, material },
                            effect_quad_bounds(),
                            placed,
                            Name::new("Following sprite effect"),
                        ))
                        .id();
                    commands.entity(entity).add_child(quad).insert(FollowingFxSource { quad, original_color: colour });
                }
            }
        } else if source.is_none() {
            continue;
        }
        // The quad keeps the draw while a replacement frame loads.
        set_following_source_color(plane, prepared, colour.with_alpha(0.0));
    }
}

fn set_following_source_color(
    plane: Option<Mut<Sprite>>,
    prepared: Option<Mut<PreparedSpriteFrame>>,
    colour: Color,
) {
    if let Some(mut plane) = plane.filter(|plane| plane.color != colour) {
        plane.color = colour;
    }
    if let Some(mut frame) = prepared.filter(|frame| frame.raster.color != colour) {
        frame.raster.color = colour;
    }
}

/// Give a sprite back its own draw once its [`FollowingSpriteEffect`] is
/// gone: its colour back, its quad despawned.
pub fn restore_sprites_without_following_effects(
    mut commands: Commands,
    mut orphaned: Query<
        (Entity, &FollowingFxSource, Option<&mut Sprite>, Option<&mut PreparedSpriteFrame>),
        Without<FollowingSpriteEffect>,
    >,
) {
    for (entity, source, plane, prepared) in &mut orphaned {
        set_following_source_color(plane, prepared, source.original_color);
        commands.entity(source.quad).try_despawn();
        commands.entity(entity).remove::<FollowingFxSource>();
    }
}

/// `Material2d` for one sprite drawn through a [`SpriteEffect`].
///
/// Bindings follow the WebGL2-friendly convention the other overlays in this
/// workspace use: plain `vec4` uniforms, no struct UBOs, no arrays.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct SpriteFxMaterial {
    /// Current atlas frame as a normalized UV rect `(min.x, min.y, max.x, max.y)`.
    #[uniform(0)]
    pub uv_rect: Vec4,
    /// `(operation, flip_x, scalar, flip_y)`.
    #[uniform(1)]
    pub control: Vec4,
    /// Colour argument (linear RGBA) for the operations that take one.
    #[uniform(2)]
    pub colour: Vec4,
    #[texture(3)]
    #[sampler(4)]
    pub color_texture: Handle<Image>,
}

impl SpriteFxMaterial {
    /// Build the material that draws `sprite`'s current frame under `effect`.
    ///
    /// `basis` comes from [`sprite_frame_basis`]; `None` there means the
    /// texture has not loaded and the caller should draw the plain sprite this
    /// frame rather than a quad sampling nothing.
    pub fn for_effect(
        effect: SpriteEffect,
        basis: SpriteFrameBasis,
        image: Handle<Image>,
        flip_x: bool,
    ) -> Self {
        let (op, scalar, colour) = effect.shader_args();
        let c = colour.to_linear();
        Self {
            uv_rect: basis.uv_rect,
            control: Vec4::new(op, if flip_x { 1.0 } else { 0.0 }, scalar, 0.0),
            colour: Vec4::new(c.red, c.green, c.blue, c.alpha),
            color_texture: image,
        }
    }
}

impl SpriteFxMaterial {
    /// The same draw mirrored top to bottom (a sprite's `flip_y`).
    pub fn flipped_y(mut self, flip_y: bool) -> Self {
        self.control.w = if flip_y { 1.0 } else { 0.0 };
        self
    }

    /// The same draw multiplied by `colour` (a hue shift's or a saturate's
    /// result, as a sprite's colour multiplies its texture).
    pub fn coloured(mut self, colour: Color) -> Self {
        if self.control.x > 0.5 && self.control.x < 2.5 {
            let c = colour.to_linear();
            self.colour = Vec4::new(c.red, c.green, c.blue, c.alpha);
        }
        self
    }
}

impl Material2d for SpriteFxMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_sprite_fx/shaders/sprite_fx.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Load the fragment inputs that the 2D and card mesh materials share.
pub fn install_mesh_fragment_shader(app: &mut App) {
    if app.get_sub_app(bevy::render::RenderApp).is_some()
        && !app.is_plugin_added::<MeshFragmentShader>()
    {
        app.add_plugins(MeshFragmentShader);
    }
}

struct MeshFragmentShader;

impl Plugin for MeshFragmentShader {
    fn build(&self, app: &mut App) {
        bevy::shader::load_shader_library!(app, "shaders/mesh_fragment.wgsl");
    }
}

/// The sprite-effect concept: the free-path system plus, where the host has a
/// real asset/render stack, the material pipeline the shader effects draw with.
///
/// A headless host (tests, servers) still gets [`SpriteEffect`] and the free
/// tint path; only the material registration is skipped, exactly as the
/// portal-clip and hit-flash materials do.
pub struct SpriteFxPlugin;

impl Plugin for SpriteFxPlugin {
    fn build(&self, app: &mut App) {
        // The free path always runs; the mesh path needs the render stack and
        // is added below with the material it draws through.
        let tinted = bevy_system_sleep::any::<Or<(With<SpriteEffect>, With<SpriteFxTinted>)>>();
        bevy_system_sleep::sleep_until(app, &[], tinted, |app| {
            app.add_systems(
                PostUpdate,
                (apply_free_sprite_effects, restore_tinted_sprites_without_effects).chain(),
            );
        });
        // `embedded_asset!` needs the AssetPlugin's registry.
        if app
            .world()
            .get_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
            .is_none()
        {
            return;
        }
        install_mesh_fragment_shader(app);
        embedded_asset!(app, "shaders/sprite_fx.wgsl");
        install_planar_material::<SpriteFxMaterial>(app);
        let shaded = bevy_system_sleep::any::<
            Or<(With<SpriteEffect>, With<SpriteFxDrawn>, With<FollowingSpriteEffect>, With<FollowingFxSource>)>,
        >();
        bevy_system_sleep::sleep_until(app, &[], shaded, |app| {
            app.add_systems(
                PostUpdate,
                (
                    restore_sprites_without_following_effects,
                    restore_sprites_without_effects,
                    // Guard the mesh path per resource. The `EmbeddedAssetRegistry` check above
                    // asks "is there an AssetPlugin"; these ask "is there a render stack". A demo
                    // composition can have the first without the second, and in Bevy 0.19 a
                    // missing system parameter fails the whole App.
                    //
                    // `Assets<SpriteFxMaterial>` is not in this list: `Material2dPlugin` above
                    // initialises it. The three below come from the render stack. Guard all
                    // three at once (chained `run_if`s are ANDed); this is the same pattern as
                    // `sync_portal_view_cones` (`ambition_portal2d_presentation/src/plugin.rs`).
                    draw_sprite_effects
                        .run_if(resource_exists::<Assets<Mesh>>)
                        .run_if(resource_exists::<Assets<TextureAtlasLayout>>)
                        .run_if(resource_exists::<Assets<Image>>),
                    draw_following_sprite_effects
                        .run_if(resource_exists::<Assets<Mesh>>)
                        .run_if(resource_exists::<Assets<TextureAtlasLayout>>)
                        .run_if(resource_exists::<Assets<Image>>),
                )
                    .chain()
                    .after(apply_free_sprite_effects)
                    .before(PlanarMesh2d::Retire)
                    // New quads and frame sizes must reach this frame's culling and draw.
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(bevy::camera::visibility::VisibilitySystems::CalculateBounds),
            );
        });
    }
}

/// The render basis of a sprite's CURRENT frame: the normalized UV rect of the
/// frame on its texture, and the world-space quad size the sprite draws at.
/// `None` while the texture / atlas layout hasn't loaded.
///
/// ⭐ Lives here, at the render floor, because it is not specific to any one
/// effect: it answers "which pixels would the sprite renderer draw right now",
/// which every mesh-drawn sprite manipulation needs. It was written for the
/// portal-clip material and the hit-flash overlay independently before that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpriteFrameBasis {
    /// `(min.x, min.y, max.x, max.y)` normalized on the sprite's texture.
    pub uv_rect: Vec4,
    /// Drawn quad size: `custom_size` when set (trimmed sheets update it per
    /// frame), else the frame's native pixel size.
    pub size: Vec2,
}

/// A rectangle in image pixels, with its origin at the top left of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureRegion {
    pub rect: Rect,
    pub page_size: Vec2,
}

impl TextureRegion {
    /// Convert the pixel rectangle to UV coordinates.
    pub fn uv_rect(self) -> Vec4 {
        let min = self.rect.min / self.page_size;
        let max = self.rect.max / self.page_size;
        Vec4::new(min.x, min.y, max.x, max.y)
    }
}

/// Resolve the atlas cell and crop of a sprite. A crop uses coordinates
/// relative to the cell. Use the atlas page size when the image is absent.
pub fn sprite_texture_region(
    sprite: &Sprite,
    layouts: Option<&Assets<TextureAtlasLayout>>,
    image_size: Option<Vec2>,
) -> Option<TextureRegion> {
    let (cell, page_size) = if let Some(atlas) = &sprite.texture_atlas {
        let layout = layouts?.get(&atlas.layout)?;
        let cell = layout.textures.get(atlas.index)?.as_rect();
        (cell, image_size.unwrap_or_else(|| layout.size.as_vec2()))
    } else {
        let page_size = image_size?;
        (Rect::from_corners(Vec2::ZERO, page_size), page_size)
    };
    let rect = sprite.rect.map_or(cell, |crop| Rect {
        min: cell.min + crop.min,
        max: cell.min + crop.max,
    });
    Some(TextureRegion { rect, page_size: page_size.max(Vec2::ONE) })
}

/// Resolve the [`SpriteFrameBasis`] for `sprite` (atlas frame or whole image),
/// sampling exactly the pixels the sprite renderer would.
pub fn sprite_frame_basis(
    sprite: &Sprite,
    layouts: &Assets<TextureAtlasLayout>,
    images: &Assets<Image>,
) -> Option<SpriteFrameBasis> {
    // The complete image at a specified draw size needs no pixel dimensions.
    if let (None, None, Some(size)) = (&sprite.texture_atlas, sprite.rect, sprite.custom_size) {
        return Some(SpriteFrameBasis { uv_rect: Vec4::new(0.0, 0.0, 1.0, 1.0), size });
    }
    let image_size = images.get(&sprite.image).map(|image| image.size().as_vec2());
    let region = sprite_texture_region(sprite, Some(layouts), image_size)?;
    Some(SpriteFrameBasis {
        uv_rect: region.uv_rect(),
        size: sprite.custom_size.unwrap_or_else(|| region.rect.size()),
    })
}

/// What a body-owned drawable that is NOT a `Sprite` would paint this frame,
/// declared so a compositor can rebuild clipped pieces of it.
///
/// This is the general road for non-sprite presentation. The portal
/// compositor redraws the uncovered part of a `Sprite` as clipped quads,
/// because it can read the sprite's frame. A drawable that carries this
/// component (for example, the hit-flash `Mesh2d` overlay) is composited the
/// same way instead of being hidden whole while its body is portal-hidden.
///
/// The drawable keeps it current: the system that updates the drawable's
/// material updates this in the same place. It lives at the render floor, like
/// [`SpriteFrameBasis`], because `ambition_render` and the portal presentation
/// crate both need it.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct DeclaredFrame {
    /// The texture the drawable samples.
    pub color_texture: Handle<Image>,
    /// `(min.x, min.y, max.x, max.y)` normalized on that texture.
    pub uv_rect: Vec4,
    pub flip_x: bool,
    /// Straight-alpha tint. In silhouette mode the alpha is the intensity, and
    /// `0.0` means "draws nothing right now".
    pub tint: Vec4,
    /// Paint `tint.rgb` masked by the sample's alpha rather than the sample's
    /// colour -- the hit-flash overlay's whole look.
    pub silhouette: bool,
    /// The quad's size BEFORE the entity's transform scale. A unit quad whose
    /// transform scale is the drawn size declares `Vec2::ONE`.
    pub size: Vec2,
    /// Where the quad pivots, in the sprite `Anchor` convention. A centre-origin
    /// mesh whose translation already includes its offset declares `Vec2::ZERO`.
    pub anchor: Vec2,
}

#[cfg(test)]
mod tests;
