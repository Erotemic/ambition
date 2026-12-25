//! Plane draws for prepared sprites and rig images.

use std::borrow::Cow;

use bevy::camera::visibility::VisibilitySystems;
use bevy::transform::TransformSystems;

use super::*;
use crate::rendering::PreparedSpriteFrame;
use ambition_platformer2d_shared_tangle::lifecycle::PresentationOf;

#[derive(Component)]
#[relationship(relationship_target = PlaneRaster)]
pub(in crate::rendering) struct PlaneRasterOf(Entity);

#[derive(Component)]
#[relationship_target(relationship = PlaneRasterOf, linked_spawn)]
pub(in crate::rendering) struct PlaneRaster(Entity);

#[cfg(test)]
pub(super) fn raster_of(world: &World, root: Entity) -> Option<Entity> {
    world.get::<PlaneRaster>(root).map(|raster| raster.0)
}

pub(in crate::rendering) fn install(app: &mut App) {
    let bind = bind_plane_rasters
        .after(crate::rendering::view_isolation::isolate_live_rooms)
        .after(crate::rendering::camera::coverage::OutputCameraRouting)
        .before(TransformSystems::Propagate)
        .before(VisibilitySystems::CalculateBounds);
    #[cfg(feature = "portal_render")]
    let bind = bind.after(ambition_portal2d_presentation::PortalCarrySet);
    app.add_systems(PostUpdate, bind);
}

type RasterRoot = (
    Without<PlaneRasterOf>,
    Or<(
        With<PlaneRaster>,
        (
            Without<Sprite>,
            Or<(With<RiggedPresentedBy>, With<PreparedSpriteFrame>)>,
        ),
    )>,
);

fn bind_plane_rasters(
    mut commands: Commands,
    cameras: Query<(&Camera, Option<&RenderLayers>), (With<Camera2d>, Without<PlaneRasterOf>)>,
    owners: Query<(&RiggedPresentation, &RiggedLocalSample)>,
    roots: Query<
        (
            Entity,
            &Transform,
            Option<&Visibility>,
            Option<&RenderLayers>,
            Option<&ChildOf>,
            Option<&RiggedPresentedBy>,
            Option<&PreparedSpriteFrame>,
            Option<&PlaneRaster>,
            Has<Sprite>,
        ),
        RasterRoot,
    >,
    mut draws: Query<
        (
            &mut Sprite,
            &mut Anchor,
            &mut Transform,
            &mut Visibility,
            &mut RenderLayers,
            Option<&ChildOf>,
        ),
        With<PlaneRasterOf>,
    >,
) {
    let active_layers: Vec<_> = cameras.iter()
        .filter(|(camera, _)| camera.is_active)
        .map(|(_, layers)| layers.unwrap_or_default())
        .collect();

    for (root, transform, visibility, layers, parent, rig, prepared, bound, has_plane) in &roots {
        let layers = layers.unwrap_or_default();
        let wanted = active_layers.iter().any(|mask| mask.intersects(layers));
        let source = if has_plane || !wanted {
            None
        } else if let Some(rig) = rig {
            owners
                .get(rig.owner())
                .ok()
                .and_then(|(presentation, sample)| {
                    let frame = presentation
                        .composed_image()
                        .map(|(frame, _)| frame)
                        .or(sample.baked.as_ref())?;
                    let sprite = Sprite {
                        image: frame.image.clone(),
                        rect: Some(frame.rect),
                        custom_size: Some(frame.size),
                        flip_x: frame.flip_x,
                        flip_y: frame.flip_y,
                        color: Color::LinearRgba(sample.body_color),
                        ..default()
                    };
                    Some((Cow::Owned(sprite), Anchor(frame.anchor)))
                })
        } else {
            prepared.map(|frame| (Cow::Borrowed(&frame.raster), frame.anchor))
        };
        let Some((raster, anchor)) = source else {
            if let Some(bound) = bound {
                commands.entity(bound.0).try_despawn();
            }
            continue;
        };
        let parent = parent.map(ChildOf::parent);
        let visibility = visibility.copied().unwrap_or(Visibility::Inherited);
        if let Some((
            entity,
            (mut sprite, mut pivot, mut place, mut shown, mut draw_layers, current_parent),
        )) = bound.and_then(|bound| draws.get_mut(bound.0).ok().map(|draw| (bound.0, draw)))
        {
            if sprite.image != raster.image
                || sprite.texture_atlas != raster.texture_atlas
                || sprite.color != raster.color
                || sprite.flip_x != raster.flip_x
                || sprite.flip_y != raster.flip_y
                || sprite.custom_size != raster.custom_size
                || sprite.rect != raster.rect
                || sprite.image_mode != raster.image_mode
            {
                *sprite = raster.into_owned();
            }
            pivot.set_if_neq(anchor);
            place.set_if_neq(*transform);
            shown.set_if_neq(visibility);
            if *draw_layers != *layers {
                *draw_layers = layers.clone();
            }
            if current_parent.map(ChildOf::parent) != parent {
                let mut draw = commands.entity(entity);
                match parent {
                    Some(parent) => {
                        draw.try_insert(ChildOf(parent));
                    }
                    None => {
                        draw.try_remove::<ChildOf>();
                    }
                }
            }
        } else {
            // Keep the draw next to the root so both use the same parent transform.
            let mut draw = commands.spawn((
                PlaneRasterOf(root),
                PresentationOf(root),
                raster.into_owned(),
                anchor,
                *transform,
                visibility,
                layers.clone(),
                Name::new("Prepared plane raster"),
            ));
            if let Some(parent) = parent {
                draw.insert(ChildOf(parent));
            }
            #[cfg(feature = "portal_render")]
            draw.insert(ambition_portal2d_presentation::PortalDrawnWith(root));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_output_binds_only_the_rasters_in_its_layers() {
        let mut app = App::new();
        install(&mut app);

        #[cfg(feature = "portal_render")]
        {
            use ambition_portal2d_presentation::{PlacedPortal, PortalChannel, PortalChannelColor};
            let channel = PortalChannel::Authored(PortalChannelColor::Purple);
            for (channel, position) in [(channel, Vec2::ZERO), (channel.partner(), Vec2::X * 100.0)] {
                app.world_mut().spawn(
                    PlacedPortal::fixed(channel, position, Vec2::X, 32.0).unwrap(),
                );
            }
        }

        let at = Transform::from_xyz(12.0, -18.0, 20.0);
        let layers = RenderLayers::from_layers(&[260]);
        let parent = app
            .world_mut()
            .spawn((Transform::from_xyz(30.0, 50.0, 0.0), Visibility::Inherited))
            .id();
        let rect = Rect::new(2.0, 4.0, 28.0, 35.0);
        let raster = Sprite {
            texture_atlas: Some(TextureAtlas {
                index: 6,
                ..default()
            }),
            rect: Some(rect),
            custom_size: Some(Vec2::new(54.0, 60.0)),
            flip_y: true,
            color: Color::srgba(0.6, 0.3, 0.8, 0.9),
            ..default()
        };
        let anchor = Anchor::BOTTOM_LEFT;
        let root = app
            .world_mut()
            .spawn((
                PreparedSpriteFrame {
                    raster: raster.clone(),
                    anchor,
                },
                at,
                layers.clone(),
                ChildOf(parent),
            ))
            .id();
        app.update();
        assert!(app.world().get::<PlaneRaster>(root).is_none());

        let camera = app
            .world_mut()
            .spawn((Camera2d, RenderLayers::from_layers(&[261])))
            .id();
        app.update();
        assert!(app.world().get::<PlaneRaster>(root).is_none());
        app.world_mut().entity_mut(camera).insert(layers.clone());
        app.update();

        let draw = app.world().get::<PlaneRaster>(root).unwrap().0;
        let sprite = app.world().get::<Sprite>(draw).unwrap();
        assert_eq!(sprite.texture_atlas, raster.texture_atlas);
        assert_eq!(sprite.rect, raster.rect);
        assert_eq!(sprite.custom_size, raster.custom_size);
        assert_eq!(sprite.color, raster.color);
        assert!(sprite.flip_y);
        assert_eq!(app.world().get::<Anchor>(draw), Some(&anchor));
        assert_eq!(app.world().get::<Transform>(draw), Some(&at));
        assert_eq!(app.world().get::<RenderLayers>(draw), Some(&layers));
        assert_eq!(app.world().get::<ChildOf>(draw).unwrap().parent(), parent);
        #[cfg(feature = "portal_render")]
        assert_eq!(
            app.world().get::<ambition_portal2d_presentation::PortalDrawnWith>(draw),
            Some(&ambition_portal2d_presentation::PortalDrawnWith(root))
        );
        assert!(app.world().get::<Sprite>(root).is_none());

        let mut frame = app
            .world_mut()
            .get_mut::<PreparedSpriteFrame>(root)
            .unwrap();
        frame.raster.texture_atlas.as_mut().unwrap().index = 7;
        frame.anchor = Anchor::TOP_RIGHT;
        app.world_mut()
            .entity_mut(root)
            .remove::<ChildOf>()
            .insert(Visibility::Hidden);
        app.update();
        assert_eq!(app.world().get::<PlaneRaster>(root).unwrap().0, draw);
        assert_eq!(
            app.world()
                .get::<Sprite>(draw)
                .unwrap()
                .texture_atlas
                .as_ref()
                .unwrap()
                .index,
            7
        );
        assert_eq!(app.world().get::<Anchor>(draw), Some(&Anchor::TOP_RIGHT));
        assert_eq!(
            app.world().get::<Visibility>(draw),
            Some(&Visibility::Hidden)
        );
        assert!(app.world().get::<ChildOf>(draw).is_none());

        app.world_mut().get_mut::<Camera>(camera).unwrap().is_active = false;
        app.update();
        assert!(app.world().get_entity(draw).is_err());
        assert!(app.world().get::<PreparedSpriteFrame>(root).is_some());
    }
}
