//! Draw the backdrop panels of each view as cards behind the play plane.
//!
//! The 2D view composes the backdrop of a room for each view. Each layer is
//! one finite panel. Its size comes from what the view shows, and it slides
//! inside its overhang as the camera crosses the room
//! ([`ParallaxLayerVisual`]). A portal capture has its own copy of a panel,
//! composed at the mapped anchor of the capture.
//!
//! This module draws each of those panels as a card. The card stands at a
//! distance from the play plane that comes from the parallax factor of its
//! layer ([`layer_z`]). The card is put on the line of sight of the camera
//! before its orbit, so that camera sees the 2D composition: a perspective
//! camera sees the card magnified by its distance, and an oblique
//! orthographic camera sees it moved along its view direction. An orbit turns
//! the camera off that line of sight, and the depth of each layer shows.
//!
//! The art is never sampled outside its texture. When a turned camera sees
//! past the edge of a card, the card slides the least distance that covers
//! the view, and it grows only when the view is larger than the card
//! ([`cover`]). Its aspect ratio does not change. A tiled card keeps each
//! texel at its place in the world ([`texels_over`]).
//!
//! A panel that is world scenery, and not a view's backdrop, is a world
//! sprite with `SpatialSceneryDepth`; it is not drawn here.

use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_sim_view::PresentedForView;
use bevy::{camera::visibility::RenderLayers, prelude::*};

use super::{
    card_camera_transform, orbit::CardViewOrbit, CardMeshes, CardPaintDepth, CardProjection, CardScope,
    CardViewMode, CardViewSettings, TextureQuad, PLAY_PLANE_Z,
};
use crate::rendering::{
    camera::coverage::{GameplayOutputs, OutputFootprint},
    camera::PresentedViewFrame,
    parallax::{
        FOREGROUND_PARALLAX_Z, ParallaxLayerVisual, ParallaxPanel, ParallaxWrap, PortalCaptureParallaxLayerVisual,
        TiledParallax,
    },
    per_view::ViewSights,
    retained_entities::RetainedEntities,
};

/// The distance behind the play plane of a layer that follows half of the
/// camera's movement.
const LAYER_DEPTH_UNIT: f32 = 150.0;
/// The smallest parallax factor that sets a distance. A flat backdrop
/// (factor 0) stands as far back as the sky.
const FARTHEST_FACTOR: f32 = 0.1;
/// The distance of the foreground in front of the play plane.
const FOREGROUND_DISTANCE: f32 = 140.0;
/// The largest growth that keeps a turned view covered. Near the horizon the
/// footprint of a plane has no useful bound.
const MAX_COVER: f32 = 4.0;

#[derive(Component)]
pub(super) struct SpatialBackdrop;

/// The z of the card of a layer before `scenery_depth`. A layer that follows
/// less of the camera stands further behind the play plane. The foreground
/// stands in front of it.
fn layer_z(layer: &ParallaxLayerVisual) -> f32 {
    if layer.z >= FOREGROUND_PARALLAX_Z {
        return PLAY_PLANE_Z + FOREGROUND_DISTANCE;
    }
    let factor = layer.factor.x.clamp(FARTHEST_FACTOR, 1.0);
    PLAY_PLANE_Z - LAYER_DEPTH_UNIT * (factor.recip() - 1.0)
}

/// How one card output sees the play plane: the 2D composition that it
/// shows, and the line of sight that carries that composition to the depth
/// of a layer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lens {
    /// The 2D point at the centre of the composition.
    from: Vec2,
    /// The point of the play plane at the centre of the card output.
    to: Vec2,
    /// Card units for each 2D unit. An inset shows less of the world.
    scale: f32,
    /// The eye of a perspective camera, or a point on the axis of an
    /// orthographic camera.
    eye: Vec3,
    /// The direction from the play plane to the eye.
    back: Vec3,
    perspective: bool,
}

impl Lens {
    /// The lens of the card camera of a view before its orbit.
    fn of_view(settings: &CardViewSettings, frame: &PresentedViewFrame, cards: &OutputFootprint,
        plane: Option<&OutputFootprint>) -> Self {
        let scale = match plane {
            Some(plane) if settings.mode == CardViewMode::Inset && plane.logical_size.x > 0.0 => {
                cards.logical_size.x / plane.logical_size.x * settings.projection_scale(1.0)
            }
            _ => 1.0,
        };
        let base = card_camera_transform(frame, settings, CardViewOrbit::default(), cards.logical_size.y);
        Self {
            from: frame.plane_center,
            to: frame.plane_center,
            scale,
            eye: base.translation,
            back: base.rotation * Vec3::Z,
            perspective: settings.projection == CardProjection::Perspective,
        }
    }

    /// How large a card at `z` is for each unit of the 2D panel, if the
    /// camera sees that plane in front of it.
    fn magnification(&self, z: f32) -> Option<f32> {
        if !self.perspective {
            return (self.back.z > f32::EPSILON).then_some(self.scale);
        }
        let height = self.eye.z - PLAY_PLANE_Z;
        (height > f32::EPSILON && self.eye.z > z).then(|| (self.eye.z - z) / height * self.scale)
    }

    /// The point of the plane at `z` on the line of sight through the place
    /// of the 2D point `point` on the play plane.
    fn carry(&self, point: Vec2, z: f32) -> Vec2 {
        let on_plane = self.to + (point - self.from) * self.scale;
        if self.perspective {
            let foot = self.eye.truncate();
            foot + (on_plane - foot) * ((self.eye.z - z) / (self.eye.z - PLAY_PLANE_Z))
        } else {
            on_plane + self.back.truncate() * ((z - PLAY_PLANE_Z) / self.back.z)
        }
    }

    /// The card rectangle of the 2D panel `panel` at `z`.
    fn place(&self, panel: Rect, z: f32) -> Option<Rect> {
        let magnification = self.magnification(z)?;
        Some(Rect::from_center_size(self.carry(panel.center(), z), panel.size() * magnification))
    }
}

/// The card that covers `seen` with the least change to `panel`.
///
/// The card slides the least distance that covers `seen`. It grows about
/// `about` only when `seen` is larger than the card, and it grows at most
/// [`MAX_COVER`] times. A wrapping row changes only its height: its panels
/// cover the width together. Thus a slightly turned view sees the card at its
/// 2D scale, and a card that has to slide follows the camera as very distant
/// scenery does.
fn cover(panel: Rect, seen: Rect, about: Vec2, height_only: bool) -> Rect {
    let axes = if height_only { Vec2::Y } else { Vec2::ONE };
    let growth = (seen.size() / panel.size() * axes).max_element().clamp(1.0, MAX_COVER);
    let grown = Rect::from_corners(about + (panel.min - about) * growth, about + (panel.max - about) * growth);
    let shift = Vec2::select(seen.min.cmplt(grown.min), seen.min - grown.min, Vec2::ZERO)
        + Vec2::select(seen.max.cmpgt(grown.max), seen.max - grown.max, Vec2::ZERO);
    // A card larger than `seen` needs at most one of the two shifts on each
    // axis. A card at its largest growth is centred on what it can not cover.
    let shift = Vec2::select(grown.size().cmpge(seen.size()), shift, seen.center() - grown.center()) * axes;
    Rect::from_corners(grown.min + shift, grown.max + shift)
}

/// The texel region (y down) of `quad` when the same texture is laid over
/// `texels` on `from`: each texel stays at its place in the world.
fn texels_over(quad: Rect, from: Rect, texels: Rect) -> Rect {
    let at = |point: Vec2| {
        let along = Vec2::new(point.x - from.min.x, from.max.y - point.y) / from.size();
        texels.min + along * texels.size()
    };
    Rect { min: at(Vec2::new(quad.min.x, quad.max.y)), max: at(Vec2::new(quad.max.x, quad.min.y)) }
}

/// One card output that draws panels: its lens and its footprint.
pub(super) struct Output {
    view: Option<Entity>,
    #[cfg(feature = "portal_render")]
    rig: Option<Entity>,
    lens: Lens,
    footprint: OutputFootprint,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn realize(
    mut commands: Commands,
    settings: Res<CardViewSettings>,
    sights: Res<ViewSights>,
    outputs: GameplayOutputs,
    panels: Query<(
        Entity, &ParallaxPanel, &ParallaxLayerVisual, &Transform, &Visibility,
        Option<&PresentedForView>, Option<&InRoomInstance>, Option<&TiledParallax>, Option<&ParallaxWrap>,
        Option<&PortalCaptureParallaxLayerVisual>,
    ), Without<SpatialBackdrop>>,
    images: Res<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: ResMut<CardMeshes>,
    mut cards: Query<(&mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &mut Transform,
        &mut GlobalTransform, &mut CardScope, &mut CardPaintDepth, &mut Visibility),
        (With<SpatialBackdrop>, Without<Camera2d>)>,
    mut by_source: Local<RetainedEntities<Entity>>,
    mut drawn_by: Local<Vec<Output>>,
    #[cfg(feature = "portal_render")] rigs: Query<&ambition_portal2d_presentation::PortalViewRig>,
    #[cfg(feature = "portal_render")] captures: Option<Res<super::portal_windows::SpatialPortalCaptures>>,
) {
    by_source.reconcile(&mut commands, |source| panels.contains(*source));
    drawn_by.clear();
    for output in outputs.coverage() {
        let Some(footprint) = output.cards else { continue };
        drawn_by.push(Output {
            view: Some(output.observer),
            #[cfg(feature = "portal_render")]
            rig: None,
            lens: Lens::of_view(&settings, output.frame, &footprint, output.plane.as_ref()),
            footprint,
        });
    }
    #[cfg(feature = "portal_render")]
    if let Some(captures) = captures.as_deref() {
        for (rig, pose, perspective, footprint) in captures.sights() {
            let Ok(anchor) = rigs.get(rig).map(|rig| rig.parallax_anchor()) else { continue };
            drawn_by.push(Output {
                view: None,
                rig: Some(rig),
                lens: Lens {
                    from: anchor, to: anchor, scale: 1.0, eye: pose.translation,
                    back: pose.rotation * Vec3::Z, perspective,
                },
                footprint,
            });
        }
    }

    for (source, panel, layer, place, visibility, key, stamp, tiled, wrap, capture) in &panels {
        let output = if let Some(_capture) = capture {
            #[cfg(feature = "portal_render")]
            {
                drawn_by.iter().find(|output| output.rig == Some(_capture.rig)).map(|output| (output, output.lens))
            }
            #[cfg(not(feature = "portal_render"))]
            None
        } else if *visibility == Visibility::Hidden {
            None
        } else {
            sights.sight_for(key, stamp).and_then(|sight| {
                let output = drawn_by.iter().find(|output| output.view == Some(sight.view))?;
                Some((output, Lens { from: sight.center, ..output.lens }))
            })
        };
        let image_size = if panel.image == Handle::default() {
            Some(Vec2::ONE)
        } else {
            images.get(&panel.image).map(|image| image.size().as_vec2())
        };
        let z = PLAY_PLANE_Z + (layer_z(layer) - PLAY_PLANE_Z) * settings.scenery_depth;
        let made = output.zip(panel.size).zip(image_size).and_then(|(((output, lens), size), image_size)| {
            let quad = lens.place(Rect::from_center_size(place.translation.truncate(), size), z)?;
            let about = lens.carry(lens.from, z);
            let covered = output.footprint.bounds_at_depth(z)
                .map_or(quad, |seen| cover(quad, seen, about, wrap.is_some()));
            let texels = panel.rect.filter(|_| tiled.is_some()).map(|texels| texels_over(covered, quad, texels));
            Some(((covered, texels), image_size))
        });
        let Some(((quad, texels), image_size)) = made else {
            if let Some((.., mut visible)) = by_source.get(&source).and_then(|card| cards.get_mut(*card).ok()) {
                visible.set_if_neq(Visibility::Hidden);
            }
            continue;
        };
        let mut drawn = panel.clone();
        drawn.rect = texels;
        let mesh = cache.quad(TextureQuad {
            rect: Rect::from_corners(Vec2::ZERO, Vec2::ONE), page: Vec2::ONE,
            size: Vec2::ONE, anchor: Vec2::ZERO, flip: [panel.flip_x, false],
        }, &mut meshes);
        let material = cache.parallax_material(source, &drawn, image_size, &mut materials);
        let card_place = Transform::from_translation(quad.center().extend(z)).with_scale(quad.size().extend(1.0));
        let scope = CardScope::Backdrop(source);
        let paint = CardPaintDepth(z + layer.z * 0.001);
        if let Some((mut old_mesh, mut old_material, mut transform, mut global, mut old_scope, mut old_paint, mut visible)) =
            by_source.get(&source).and_then(|card| cards.get_mut(*card).ok())
        {
            old_mesh.set_if_neq(Mesh3d(mesh));
            old_material.set_if_neq(MeshMaterial3d(material));
            transform.set_if_neq(card_place);
            global.set_if_neq(GlobalTransform::from(card_place));
            old_scope.set_if_neq(scope);
            old_paint.set_if_neq(paint);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            let card = commands.spawn((
                SpatialBackdrop, scope, Mesh3d(mesh), MeshMaterial3d(material), card_place,
                GlobalTransform::from(card_place), paint, Visibility::Inherited,
                RenderLayers::none(), Name::new("Spatial backdrop card"),
            )).id();
            by_source.insert(source, card);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side_on(perspective: bool) -> Lens {
        Lens {
            from: Vec2::new(300.0, 40.0), to: Vec2::new(300.0, 40.0), scale: 1.0,
            eye: Vec3::new(300.0, 40.0, 1800.0), back: Vec3::Z, perspective,
        }
    }

    /// Project a point of the plane at `z` to the play plane from the eye.
    fn seen_on_play_plane(lens: &Lens, point: Vec2, z: f32) -> Vec2 {
        if lens.perspective {
            let foot = lens.eye.truncate();
            foot + (point - foot) * ((lens.eye.z - PLAY_PLANE_Z) / (lens.eye.z - z))
        } else {
            point - lens.back.truncate() * ((z - PLAY_PLANE_Z) / lens.back.z)
        }
    }

    #[test]
    fn a_side_on_camera_sees_the_2d_composition_at_each_depth() {
        let panel = Rect::from_center_size(Vec2::new(260.0, 70.0), Vec2::splat(1500.0));
        for perspective in [false, true] {
            let lens = side_on(perspective);
            for z in [-1350.0, -600.0, -100.0, 140.0] {
                let card = lens.place(panel, z).unwrap();
                for (corner, expected) in [(card.min, panel.min), (card.max, panel.max)] {
                    let seen = seen_on_play_plane(&lens, corner, z);
                    assert!(seen.abs_diff_eq(expected, 0.01), "{perspective} {z}: {seen} != {expected}");
                }
            }
        }
    }

    #[test]
    fn an_oblique_orthographic_camera_sees_the_2d_composition() {
        let lens = Lens { back: Vec3::new(0.3, 0.15, 1.0).normalize(), ..side_on(false) };
        let panel = Rect::from_center_size(Vec2::new(260.0, 70.0), Vec2::splat(1500.0));
        let card = lens.place(panel, -600.0).unwrap();
        assert!(seen_on_play_plane(&lens, card.center(), -600.0).abs_diff_eq(panel.center(), 0.01));
        assert_eq!(card.size(), panel.size());
    }

    #[test]
    fn layers_that_follow_less_of_the_camera_stand_further_back() {
        let layer = |factor: f32, z: f32| ParallaxLayerVisual {
            factor: Vec2::splat(factor), z, panel_scale: 1.0, travel: Vec2::ZERO, world_size: Vec2::ONE,
        };
        let depths = [0.0, 0.10, 0.20, 0.42, 0.60].map(|factor| layer_z(&layer(factor, -18.0)));
        assert_eq!(depths[0], depths[1], "a flat backdrop stands with the sky");
        assert!(depths[1..].windows(2).all(|pair| pair[0] < pair[1]), "{depths:?}");
        assert!(depths[4] < PLAY_PLANE_Z);
        assert!(layer_z(&layer(1.0, FOREGROUND_PARALLAX_Z)) > PLAY_PLANE_Z);
    }

    #[test]
    fn a_covered_view_keeps_the_card() {
        let panel = Rect::from_center_size(Vec2::ZERO, Vec2::splat(100.0));
        let seen = Rect::from_center_size(Vec2::new(5.0, 0.0), Vec2::new(80.0, 60.0));
        assert_eq!(cover(panel, seen, Vec2::ZERO, false), panel);
    }

    #[test]
    fn a_turned_view_slides_the_card_before_it_grows_it() {
        let panel = Rect::from_center_size(Vec2::ZERO, Vec2::splat(100.0));
        let seen = Rect::from_corners(Vec2::new(-20.0, -30.0), Vec2::new(90.0, 30.0));
        let covered = cover(panel, seen, Vec2::ZERO, false);
        assert_eq!(covered.size(), Vec2::splat(110.0), "it grows only to the width it sees");
        assert!(covered.contains(seen.min) && covered.contains(seen.max));
        let slid = cover(panel, Rect::from_corners(Vec2::new(-20.0, -30.0), Vec2::new(70.0, 30.0)), Vec2::ZERO, false);
        assert_eq!(slid, Rect::from_corners(Vec2::new(-30.0, -50.0), Vec2::new(70.0, 50.0)), "it slides at its own size");
        let row = cover(panel, Rect::from_corners(Vec2::new(-20.0, -30.0), Vec2::new(90.0, 60.0)), Vec2::ZERO, true);
        assert_eq!(row, Rect::from_corners(Vec2::new(-50.0, -40.0), Vec2::new(50.0, 60.0)), "a wrapping row moves only up and down");
    }

    #[test]
    fn a_tiled_card_keeps_each_texel_at_its_place() {
        let panel = Rect::from_center_size(Vec2::ZERO, Vec2::splat(100.0));
        let texels = Rect::from_corners(Vec2::new(10.0, 20.0), Vec2::new(110.0, 120.0));
        let moved = Rect::from_corners(Vec2::new(-30.0, -80.0), Vec2::new(90.0, 40.0));
        let region = texels_over(moved, panel, texels);
        // The same texel density, and the world point (0, 0) on texel (60, 70).
        assert!((region.size() / moved.size()).abs_diff_eq(texels.size() / panel.size(), 1e-5));
        let at_origin = region.min + Vec2::new(30.0, 40.0) / moved.size() * region.size();
        assert!(at_origin.abs_diff_eq(Vec2::new(60.0, 70.0), 1e-4), "{at_origin}");
    }

    #[test]
    fn a_far_turn_grows_the_card_no_more_than_its_limit() {
        let panel = Rect::from_center_size(Vec2::ZERO, Vec2::splat(100.0));
        let seen = Rect::from_center_size(Vec2::new(30.0, 0.0), Vec2::splat(1.0e6));
        let covered = cover(panel, seen, Vec2::ZERO, false);
        assert_eq!(covered.size(), Vec2::splat(100.0 * MAX_COVER));
        assert_eq!(covered.center(), seen.center());
    }
}
