//! The parts that take their colours from the character that draws them.
//!
//! Characters that are one body in different paint share one neutral picture
//! and one mask of three paint slots. A look in other colours is the picture of its
//! base with one or two masks (`part_paint.wgsl`,
//! `docs/planning/engine/shared-part-paint.md`). A sprite reads one texture, so
//! the slot of such a part draws a quad with [`PaintedPartMaterial`] in place
//! of its sprite. The slot keeps its transform, its layers and its visibility.

use bevy::camera::primitives::Aabb;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, MeshMaterial2d};

use ambition_sprite_sheet::character::rigged::PartPaint;

/// What the slot of a painted part shows. `None` on a slot that draws its
/// sprite.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct PaintedSlot(pub Option<PaintedDraw>);

/// One painted part, in pixels of its pages and in sheet pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedDraw {
    pub page: Handle<Image>,
    pub rect: Rect,
    pub paint: PartColours,
    pub size: Vec2,
    pub anchor: Vec2,
    pub color: LinearRgba,
}

/// The masks of a painted part, and the colour of each of their slots. On the
/// copy of a part too, such as an afterimage.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct PartColours {
    pub mask: (Handle<Image>, Rect),
    pub more_mask: Option<(Handle<Image>, Rect)>,
    pub colours: PartPaint,
}

impl PartColours {
    /// The page of the last three slots. A part with one mask reads it twice.
    pub(in crate::rendering) fn more_page(&self) -> &Handle<Image> {
        &self.more_mask.as_ref().unwrap_or(&self.mask).0
    }

    /// What the shader reads, for a part at `rect` of a page of `page` texels.
    /// `None` until the masks are loaded.
    pub(in crate::rendering) fn uniform(&self, rect: Rect, page: Vec2, images: &Assets<Image>) -> Option<PartPaintUniform> {
        let uv = |(mask, at): &(Handle<Image>, Rect)| Some(mask_uv(rect, page, *at, images.get(mask)?.size_f32()));
        let mask = uv(&self.mask)?;
        let more = self.more_mask.as_ref().map_or(Some(mask), uv)?;
        Some(PartPaintUniform { mask_uv: [mask, more], colours: self.colours.map(|colour| colour.extend(0.0)) })
    }
}

/// `PartPaint` of `part_paint.wgsl`.
#[derive(ShaderType, Debug, Clone, Copy, Default, PartialEq)]
pub struct PartPaintUniform {
    pub mask_uv: [Vec4; 2],
    pub colours: [Vec4; 6],
}

/// The bits of a [`PartPaintUniform`], to find its material.
pub(in crate::rendering) type PaintKey = [[u32; 4]; 8];

impl PartPaintUniform {
    pub(in crate::rendering) fn key(&self) -> PaintKey {
        let [a, b] = self.mask_uv;
        let [c, d, e, f, g, h] = self.colours;
        [a, b, c, d, e, f, g, h].map(|value| value.to_array().map(f32::to_bits))
    }
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PaintedPartMaterial {
    #[uniform(0)]
    pub part: PaintedPartUniform,
    #[texture(1)]
    #[sampler(2)]
    pub neutral: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub mask: Handle<Image>,
    #[texture(5)]
    pub more_mask: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct PaintedPartUniform {
    pub color: Vec4,
    pub paint: PartPaintUniform,
}

impl Material2d for PaintedPartMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://ambition_render/rendering/actors/rigged/painted.wgsl".into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// The scale (xy) and the offset (zw) from the UV of `rect` on a page of
/// `page` texels to the UV of `mask_rect` on a page of `mask_page` texels.
fn mask_uv(rect: Rect, page: Vec2, mask_rect: Rect, mask_page: Vec2) -> Vec4 {
    // A mask can be smaller than its part.
    let texels = mask_rect.size() / rect.size();
    let scale = texels * page / mask_page;
    let offset = (mask_rect.min - rect.min * texels) / mask_page;
    Vec4::new(scale.x, scale.y, offset.x, offset.y)
}

/// Install the material, where this app renders.
pub(super) fn install(app: &mut App) {
    if app.world().contains_resource::<bevy::asset::io::embedded::EmbeddedAssetRegistry>() {
        bevy::asset::embedded_asset!(app, "painted.wgsl");
        if app.world().contains_resource::<Assets<bevy::shader::Shader>>() {
            bevy::shader::load_shader_library!(app, "../../part_paint.wgsl");
        }
    }
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        crate::rendering::planar_mesh::sleep_until_painted::<PaintedPartMaterial>(app, |app| {
            app.add_plugins(bevy::sprite_render::Material2dPlugin::<PaintedPartMaterial>::default());
        });
    }
}

type MeshKey = [u32; 10];
type MaterialKey = ([AssetId<Image>; 3], [u32; 4], PaintKey);

/// Give each painted slot its quad and its material, and take them off a slot
/// that draws its sprite. The quads and the materials are shared: a body that
/// moves its parts makes none.
pub fn draw_painted_slots(
    mut commands: Commands,
    images: Option<Res<Assets<Image>>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<PaintedPartMaterial>>>,
    mut quads: Local<HashMap<MeshKey, (Handle<Mesh>, Aabb)>>,
    mut painted: Local<HashMap<MaterialKey, AssetId<PaintedPartMaterial>>>,
    slots: Query<(Entity, &PaintedSlot, Has<MeshMaterial2d<PaintedPartMaterial>>), Changed<PaintedSlot>>,
) {
    let (Some(images), Some(mut meshes), Some(mut materials)) = (images, meshes, materials) else { return };
    for (slot, shown, drawn) in &slots {
        let sizes = shown.0.as_ref().and_then(|draw| {
            let page = images.get(&draw.page)?.size_f32();
            Some((draw, page, draw.paint.uniform(draw.rect, page, &images)?))
        });
        let Some((draw, page, paint)) = sizes else {
            if drawn {
                commands.entity(slot).try_remove::<(Mesh2d, MeshMaterial2d<PaintedPartMaterial>, Aabb)>();
            }
            continue;
        };
        let (rect, size, anchor) = (draw.rect, draw.size, draw.anchor);
        let key = [rect.min.x, rect.min.y, rect.max.x, rect.max.y, page.x, page.y, size.x, size.y, anchor.x, anchor.y].map(f32::to_bits);
        let (mesh, bounds) = quads.entry(key).or_insert_with(|| {
            // The quad has the anchor in its place, so that the part turns and
            // mirrors about its pivot as a sprite does.
            let centre = -anchor * size;
            let (min, max) = (rect.min / page, rect.max / page);
            let mut quad = Rectangle::from_size(size).mesh().build().translated_by(centre.extend(0.0));
            // The corners of `Rectangle`: top right, top left, bottom left, bottom right.
            quad.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[max.x, min.y], [min.x, min.y], [min.x, max.y], [max.x, max.y]]);
            let half = (size * 0.5).extend(0.5);
            (meshes.add(quad), Aabb::from_min_max(centre.extend(0.0) - half, centre.extend(0.0) + half))
        }).clone();
        let part = PaintedPartUniform { color: draw.color.to_vec4(), paint };
        let (mask, more_mask) = (&draw.paint.mask.0, draw.paint.more_page());
        // Only a slot keeps the material and its image pages alive.
        let key = ([draw.page.id(), mask.id(), more_mask.id()], part.color.to_array().map(f32::to_bits), paint.key());
        let material = painted.get(&key).and_then(|id| materials.get_strong_handle(*id)).unwrap_or_else(|| {
            let handle = materials.add(PaintedPartMaterial { part, neutral: draw.page.clone(), mask: mask.clone(), more_mask: more_mask.clone() });
            if painted.len() >= 2048 {
                painted.clear();
            }
            painted.insert(key, handle.id());
            handle
        });
        commands.entity(slot).try_insert((Mesh2d(mesh), MeshMaterial2d(material), bounds));
    }
}

#[cfg(test)]
#[test]
fn paint_releases_the_pages_when_the_last_slot_leaves() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<PaintedPartMaterial>()
        .add_systems(Update, draw_painted_slots);
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let page = images.add(Image::default());
    let mask = images.add(Image::default());
    let ids = [page.id(), mask.id()];
    let rect = Rect::from_corners(Vec2::ZERO, Vec2::ONE);
    let draw = PaintedSlot(Some(PaintedDraw {
        page, rect, size: Vec2::ONE,
        paint: PartColours { mask: (mask, rect), more_mask: None, colours: [Vec3::ONE; 6] }, anchor: Vec2::ZERO, color: LinearRgba::WHITE,
    }));
    let first = app.world_mut().spawn(draw.clone()).id();
    let last = app.world_mut().spawn(draw).id();
    app.update();
    assert_eq!(app.world().resource::<Assets<PaintedPartMaterial>>().len(), 1);
    app.world_mut().despawn(first);
    app.update();
    for id in ids {
        assert!(app.world().resource::<Assets<Image>>().contains(id));
    }
    app.world_mut().despawn(last);
    for _ in 0..4 {
        app.update();
    }
    for id in ids {
        assert!(!app.world().resource::<Assets<Image>>().contains(id));
    }
}
