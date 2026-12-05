//! Textured portal pieces with complete mesh clipping.

use ambition_sprite_fx::planar::{install_planar_mesh_2d, PreparedPlanarMesh};
use bevy::asset::{embedded_asset, RenderAssetUsages};
use bevy::math::DVec2;
use ambition_sprite_fx::subdivision::{clip_convex, HalfPlane, TexturedMesh};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};

use crate::PortalWorldFrame;

pub use ambition_sprite_fx::place_anchored_quad as clip_piece_transform;

/// Texture and colour for a clipped material region.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, PartialEq)]
pub struct PortalClipMaterial {
    #[uniform(0)]
    pub uv_rect: Vec4,
    /// Horizontal flip, vertical flip, silhouette, and alpha mode.
    /// Alpha mode 0 is straight, 1 is premultiplied, and 2 is opaque.
    #[uniform(1)]
    pub control: Vec4,
    #[uniform(2)]
    pub tint: Vec4,
    /// Exit half-plane in UV space. W enables the spatial capture.
    #[uniform(3)]
    pub sample_plane: Vec4,
    #[texture(6)]
    #[sampler(7)]
    pub color_texture: Handle<Image>,
    #[texture(8)]
    #[sampler(9)]
    spatial_texture: Option<Handle<Image>>,
}

impl PortalClipMaterial {
    pub fn new(uv_rect: Vec4, control: Vec4, tint: Vec4, color_texture: Handle<Image>) -> Self {
        Self {
            uv_rect, control, tint, sample_plane: Vec4::ZERO, color_texture, spatial_texture: None,
        }
    }

    /// Draw the RGB of a portal capture and filter at the exit plane.
    pub fn window(color: Color, image: Handle<Image>, sample_plane: Vec3) -> Self {
        let mut material = Self::new(
            Vec4::new(0.0, 0.0, 1.0, 1.0),
            Vec4::new(0.0, 0.0, 0.0, 2.0),
            color.to_linear().to_vec4(),
            image,
        );
        material.sample_plane = sample_plane.extend(0.0);
        material
    }

    /// Use the spatial capture when it contains a picture.
    pub fn with_spatial_capture(mut self, image: Handle<Image>) -> Self {
        self.sample_plane.w = 1.0;
        self.spatial_texture = Some(image);
        self
    }
}

fn clipped_piece(transform: &Transform, planes: &[Vec4]) -> TexturedMesh {
    let x = (transform.rotation * Vec3::X * transform.scale.x).truncate().as_dvec2();
    let y = (transform.rotation * Vec3::Y * transform.scale.y).truncate().as_dvec2();
    let origin = transform.translation.truncate().as_dvec2();
    let planes: Vec<_> = planes.iter().map(|plane| {
        let normal = DVec2::new(f64::from(plane.z), f64::from(plane.w));
        let point = plane.truncate().truncate().as_dvec2();
        HalfPlane {
            normal: DVec2::new(x.dot(normal), y.dot(normal)),
            offset: (origin - point).dot(normal),
        }
    }).collect();
    let quad = [DVec2::splat(-0.5), DVec2::new(0.5, -0.5), DVec2::splat(0.5), DVec2::new(-0.5, 0.5)];
    let polygon = clip_convex(&quad, &planes);
    let mut mesh = TexturedMesh::default();
    mesh.append(&polygon, |p| p.as_vec2().extend(0.0), |p| Vec2::splat(0.5) + p.as_vec2() * Vec2::new(1.0, -1.0));
    mesh
}

struct ClipSlot {
    entity: Entity,
    material: Handle<PortalClipMaterial>,
    mesh: Handle<Mesh>,
    geometry: TexturedMesh,
}

/// Reuse each piece's entity, mesh and texture material across frames.
#[derive(Default)]
pub struct ClipQuadPool {
    slots: Vec<ClipSlot>,
    used: usize,
    made: usize,
}

impl ClipQuadPool {
    pub fn begin(&mut self, alive: impl Fn(Entity) -> bool) {
        self.slots.retain(|slot| alive(slot.entity));
        self.used = 0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        commands: &mut Commands,
        materials: &mut Assets<PortalClipMaterial>,
        meshes: &mut Assets<Mesh>,
        material: PortalClipMaterial,
        transform: Transform,
        planes: &[Vec4],
        with: impl Bundle,
        name: &'static str,
    ) -> Entity {
        let geometry = clipped_piece(&transform, planes);
        let entity = match self.slots.get_mut(self.used) {
            Some(slot) => {
                if materials.get(&slot.material) != Some(&material) {
                    materials.insert(slot.material.id(), material).ok();
                }
                if slot.geometry != geometry {
                    meshes.insert(slot.mesh.id(), geometry.mesh(RenderAssetUsages::default(), true)).ok();
                    slot.geometry = geometry;
                }
                commands.entity(slot.entity).insert((transform, Visibility::Inherited, with));
                slot.entity
            }
            None => {
                let material = materials.add(material);
                let mesh = meshes.add(geometry.mesh(RenderAssetUsages::default(), true));
                let entity = commands.spawn((PreparedPlanarMesh { mesh: mesh.clone(), material: material.clone() },
                    transform, Visibility::Inherited, with, Name::new(name))).id();
                self.slots.push(ClipSlot { entity, material, mesh, geometry });
                self.made += 1;
                entity
            }
        };
        self.used += 1;
        entity
    }

    pub fn made(&self) -> usize { self.made }

    pub fn warm(
        &mut self,
        commands: &mut Commands,
        materials: &mut Assets<PortalClipMaterial>,
        meshes: &mut Assets<Mesh>,
        count: usize,
        with: impl Bundle + Clone,
    ) {
        while self.slots.len() < count {
            let material = materials.add(PortalClipMaterial::new(Vec4::new(0.0, 0.0, 1.0, 1.0), Vec4::ZERO, Vec4::ZERO, Handle::default()));
            let geometry = TexturedMesh::default();
            let mesh = meshes.add(geometry.mesh(RenderAssetUsages::default(), true));
            let entity = commands.spawn((PreparedPlanarMesh { mesh: mesh.clone(), material: material.clone() },
                Transform::default(), Visibility::Hidden, with.clone(), Name::new("Portal piece mesh"))).id();
            self.slots.push(ClipSlot { entity, material, mesh, geometry });
        }
    }

    /// Release bindings to a retired capture, including hidden pooled pieces.
    pub(crate) fn forget_image(&mut self, image: &Handle<Image>, materials: &mut Assets<PortalClipMaterial>) {
        for slot in &self.slots {
            if materials.get(&slot.material).is_some_and(|material| material.color_texture == *image) {
                if let Some(mut material) = materials.get_mut(&slot.material) {
                    material.color_texture = Handle::default();
                }
            }
        }
    }

    pub fn end(&mut self, commands: &mut Commands) {
        for slot in &self.slots[self.used..] {
            commands.entity(slot.entity).insert(Visibility::Hidden);
        }
    }
}

impl Material2d for PortalClipMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_portal2d_presentation/shaders/portal_clip.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        if self.control.w > 1.5 {
            AlphaMode2d::Opaque
        } else {
            AlphaMode2d::Blend
        }
    }
}

/// Register the clip material when the host supplies its asset prerequisites.
/// Asset-only hosts do not install the material or warm a mesh quad.
pub(crate) fn add_portal_clip_material_plugin(app: &mut App) {
    // Shader registration needs the embedded registry. Quad creation also needs
    // mesh assets; an asset registry alone does not supply them.
    if !app.world().contains_resource::<Assets<Mesh>>()
        || !app.world().contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
    {
        return;
    }
    // Ensure, do not add: `add_plugins` panics on a duplicate.
    if app.is_plugin_added::<Material2dPlugin<PortalClipMaterial>>() {
        return;
    }
    ambition_sprite_fx::install_mesh_fragment_shader(app);
    embedded_asset!(app, "shaders/portal_clip.wgsl");
    app.add_plugins(Material2dPlugin::<PortalClipMaterial>::default());
    install_planar_mesh_2d::<PortalClipMaterial>(app);
    app.add_systems(Startup, warm_the_clip_material);
}

/// A clear quad of the clip material, drawn for the whole run, so its
/// pipeline is compiled before the first piece needs it. A pipeline is
/// compiled the first time something is drawn with it, in the background:
/// until then nothing with it is drawn. The first body that crossed a portal
/// in a session was hidden whole on the frame it was first cut, and its
/// pieces were not drawn (measured with the seam lab: one frame with none of
/// the gauge, on the first crossing of each run and on no later one).
fn warm_the_clip_material(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PortalClipMaterial>>,
) {
    commands.spawn((
        PreparedPlanarMesh {
            mesh: meshes.add(Rectangle::default()),
            material: materials.add(PortalClipMaterial::new(
                Vec4::new(0.0, 0.0, 1.0, 1.0),
                Vec4::ZERO,
                Vec4::ZERO,
                Handle::default(),
            )),
        },
        bevy::camera::visibility::NoFrustumCulling,
        Name::new("Portal clip material warm-up"),
    ));
}

/// An engine-space half-plane (point + inward normal) as a mesh clip
/// render-space `(point.xy, normal.xy)` uniform. Positions go through the one
/// canonical engine→Bevy adapter ([`PortalWorldFrame::to_render`]); directions
/// only flip y (engine is y-down, render is y-up).
pub fn clip_plane_render(frame: &PortalWorldFrame, point: Vec2, normal: Vec2) -> Vec4 {
    let p = frame.to_render(point, 0.0);
    Vec4::new(p.x, p.y, normal.x, -normal.y)
}

// `SpriteFrameBasis` / `sprite_frame_basis` live in `ambition_sprite_fx` (they
// are not portal concepts) and are re-exported so callers are unchanged.
pub use ambition_sprite_fx::{sprite_frame_basis, SpriteFrameBasis};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod idempotency_tests {
    use super::*;
    use bevy::asset::AssetPlugin;

    /// Repeated installation must create one usable warm-up quad.
    #[test]
    fn adding_the_clip_material_twice_is_safe() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::mesh::MeshPlugin));
        add_portal_clip_material_plugin(&mut app);
        add_portal_clip_material_plugin(&mut app);
        app.update();
        let mut sources = app.world_mut().query::<(Entity, &PreparedPlanarMesh<PortalClipMaterial>)>();
        let (source, draw) = sources.single(app.world()).unwrap();
        let quad = draw.mesh.clone();
        let meshes = app.world().resource::<Assets<Mesh>>();
        assert!(meshes.get(&quad).is_some());
        assert_eq!(meshes.len(), 1);
        assert!(app.world().get::<Mesh2d>(source).is_none());

        app.world_mut().spawn(Camera2d);
        app.update();
        assert_eq!(app.world().get::<Mesh2d>(source).unwrap().0, quad);
    }
}
