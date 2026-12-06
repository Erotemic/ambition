//! Place shared backdrop art on room surfaces.

use ambition_platformer2d_shared_tangle::lifecycle::{LiveRoomInstance, LiveRooms};
use bevy::{camera::visibility::RenderLayers, prelude::*};

use super::{CardMeshes, CardPaintDepth, CardScope, CardViewSettings, TextureQuad, PERSPECTIVE_DISTANCE};
use crate::rendering::{
    camera::coverage::{GameplayOutputs, OutputFootprint},
    parallax::{FOREGROUND_PARALLAX_Z, ParallaxLayerVisual, ParallaxPanel, ParallaxWrap,
        PortalCaptureParallaxLayerVisual, TiledParallax, wrapped_scroll_x},
    per_view::ViewCopy,
    retained_entities::RetainedEntities,
};

#[derive(Component)]
pub(super) struct SpatialBackdrop;

fn layer_depth(layer: &ParallaxLayerVisual, foreground: bool) -> f32 {
    if foreground {
        return 140.0;
    }
    // Compress the old parallax range to keep the artwork in view during inspection.
    let factor = layer.factor.x.clamp(0.30, 0.9);
    PERSPECTIVE_DISTANCE * 0.28 * (1.0 - factor.recip())
}

fn texture_rect(bounds: Rect, image_bounds: Rect, texels: Vec2, mirrored: bool) -> Rect {
    let to_texel = |point: Vec2| {
        let x = if mirrored { image_bounds.max.x - point.x } else { point.x - image_bounds.min.x };
        let y = image_bounds.max.y - point.y;
        Vec2::new(x, y) / image_bounds.size() * texels
    };
    Rect {
        min: to_texel(Vec2::new(bounds.min.x, bounds.max.y)),
        max: to_texel(Vec2::new(bounds.max.x, bounds.min.y)),
    }
}

pub(super) fn realize(
    mut commands: Commands,
    settings: Res<CardViewSettings>,
    rooms: LiveRooms,
    outputs: GameplayOutputs,
    time: Res<Time>,
    layers: Query<(
        Entity, &ParallaxPanel, &ParallaxLayerVisual, Option<&TiledParallax>, Option<&ParallaxWrap>,
    ), (Without<ViewCopy>, Without<PortalCaptureParallaxLayerVisual>)>,
    images: Res<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<CardMeshes>,
    mut cards: Query<(&mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &mut Transform,
        &mut GlobalTransform, &mut CardScope, &mut CardPaintDepth, &mut Visibility),
        (With<SpatialBackdrop>, Without<Camera2d>)>,
    mut by_source: Local<RetainedEntities<Entity>>,
    #[cfg(feature = "portal_render")] captures: Option<Res<super::portal_windows::SpatialPortalCaptures>>,
) {
    by_source.reconcile(&mut commands, |source| layers.contains(*source));
    let local_views = outputs.coverage().filter_map(|output| Some((output.frame.room, output.cards?)));
    #[cfg(feature = "portal_render")]
    let portal_views = captures.as_deref().into_iter().flat_map(|captures| captures.room_footprints());
    #[cfg(not(feature = "portal_render"))]
    let portal_views = std::iter::empty();
    let views: Vec<(LiveRoomInstance, OutputFootprint)> = local_views.chain(portal_views).collect();
    for (source, panel, layer, tiled, wrap) in &layers {
        let room = rooms.of(source);
        let image_size = if panel.image == Handle::default() {
            Some(Vec2::ONE)
        } else {
            images.get(&panel.image).map(|image| image.size().as_vec2())
        };
        let Some(image_size) = image_size else {
            if let Some((.., mut visible)) = by_source.get(&source).and_then(|card| cards.get_mut(*card).ok()) {
                visible.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        let foreground = layer.z >= FOREGROUND_PARALLAX_Z;
        let depth = layer_depth(layer, foreground) * settings.scenery_depth;
        let height = layer.world_size.y.max(560.0) * layer.panel_scale
            * (1.0 - depth.min(0.0) / (2.0 * PERSPECTIVE_DISTANCE));
        let nominal = image_size * (height / image_size.y);
        let mut art = Rect::from_center_size(Vec2::ZERO, nominal);
        let mut extent = art;
        let mut panel = panel.clone();
        if let Some(wrap) = wrap {
            let shift = Vec2::X * wrapped_scroll_x(wrap.slot, wrap.speed_px_s, time.elapsed_secs(), nominal.x);
            extent = Rect::from_corners(art.min + shift, art.max + shift);
            panel.rect = None;
        } else if !foreground || tiled.is_some() {
            if let Some(tiled) = tiled {
                art = Rect::from_center_size(Vec2::ZERO, image_size * tiled.units_per_texel);
            }
            extent = views.iter().filter(|(view_room, _)| room.is_none_or(|room| room == *view_room))
                .filter_map(|(_, view)| view.bounds_at_depth(depth))
                .fold(extent.union(Rect::from_center_size(Vec2::ZERO, layer.world_size)),
                    |extent, visible| extent.union(visible));
            panel.rect = Some(texture_rect(extent, art, image_size, panel.flip_x));
            panel.flip_x = false;
        } else {
            panel.rect = None;
        }
        let quad = TextureQuad {
            rect: Rect::from_corners(Vec2::ZERO, Vec2::ONE), page: Vec2::ONE,
            size: Vec2::ONE, anchor: Vec2::ZERO, flip: [panel.flip_x, false],
        };
        let mesh = cache.quad(quad, &mut meshes);
        let material = cache.parallax_material(source, &panel, image_size, &mut materials);
        let place = Transform::from_translation(extent.center().extend(depth))
            .with_scale(extent.size().extend(1.0));
        let scope = CardScope::Backdrop(room);
        let paint = CardPaintDepth(depth + layer.z * 0.001);
        if let Some((mut old_mesh, mut old_material, mut transform, mut global, mut old_scope, mut old_paint, mut visible)) =
            by_source.get(&source).and_then(|card| cards.get_mut(*card).ok())
        {
            old_mesh.set_if_neq(Mesh3d(mesh));
            old_material.set_if_neq(MeshMaterial3d(material));
            transform.set_if_neq(place);
            global.set_if_neq(GlobalTransform::from(place));
            old_scope.set_if_neq(scope);
            old_paint.set_if_neq(paint);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            let card = commands.spawn((
                SpatialBackdrop, scope, Mesh3d(mesh), MeshMaterial3d(material), place,
                GlobalTransform::from(place), paint, Visibility::Inherited,
                RenderLayers::none(), Name::new("Spatial room backdrop"),
            )).id();
            by_source.insert(source, card);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extending_a_mirrored_panel_keeps_its_world_texels() {
        let art = Rect::from_center_size(Vec2::ZERO, Vec2::splat(100.0));
        let extended = Rect::from_corners(art.min - Vec2::new(70.0, 40.0), art.max);
        let texels = Vec2::splat(512.0);
        let sample = |bounds: Rect| {
            let uv = texture_rect(bounds, art, texels, true);
            let at = Vec2::new(-bounds.min.x, bounds.max.y) / bounds.size();
            uv.min + uv.size() * at
        };
        assert!(sample(art).abs_diff_eq(sample(extended), 0.001));
    }
}
