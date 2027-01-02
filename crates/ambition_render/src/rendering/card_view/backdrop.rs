//! Draw room backdrops as spatial cards and realize view-relative effects.

use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
use ambition_sim_view::PresentedForView;
use ambition_platformer2d_world::game_look::{BackdropBlur, Look};
use ambition_sprite_sheet::game_assets::ParallaxLayerAsset;
use bevy::{camera::visibility::RenderLayers, prelude::*};

use super::{
    spatial_scenery::CORE_BEHIND,
    painted_area::{PaintedAreas, Part},
    card_camera_transform, orbit::CardViewOrbit, CardMeshes, CardPaintDepth, CardProjection, CardScope,
    physical_paint, CardSkinMut, CardViewMode, CardViewSettings, FlatCardMaterial, TextureQuad, PLAY_PLANE_Z,
};
use crate::rendering::{
    camera::coverage::{GameplayOutputs, OutputFootprint},
    camera::PresentedViewFrame,
    parallax::{
        scenery::{cover, HeadOnEye, SceneryLayout}, seen_through_a_portal,
        ParallaxLayerVisual, ParallaxPanel, ParallaxWrap, PortalCaptureParallaxLayerVisual,
        TiledParallax,
    },
    per_view::ViewSights,
    retained_entities::RetainedEntities,
};

#[derive(Component)]
pub struct SpatialBackdrop;

/// The cards of one panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Layer {
    /// What blends with the scene behind it.
    Blended,
    /// What hides it.
    Solid,
}

/// How far the solid part of a panel stands behind the panel. In one plane the
/// depths of the two, and of other panels there, would differ by rounding.
const SOLID_SET_BACK: f32 = 0.5;

/// Whether a solid part at `depth` hides only what is painted before it. In
/// one plane the order of the layers paints, not the depth: there only the
/// backmost panel can have a solid part. `others` are the panels of the same
/// picture, by depth and order.
fn solid_hides_only_what_is_behind(depth: f32, order: f32, others: impl IntoIterator<Item = (f32, f32)>) -> bool {
    others.into_iter().all(|(at, other)| {
        let coplanar = (at - depth).abs() <= 2.0 * SOLID_SET_BACK;
        !coplanar || other > order
    })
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

    /// The rectangle at `to` that this lens sees at the place of `quad` at `from`.
    fn slide(&self, quad: Rect, from: f32, to: f32) -> Rect {
        let at = |point: Vec2| {
            if self.perspective {
                let foot = self.eye.truncate();
                foot + (point - foot) * ((self.eye.z - to) / (self.eye.z - from))
            } else {
                point + self.back.truncate() * ((to - from) / self.back.z)
            }
        };
        Rect::from_corners(at(quad.min), at(quad.max))
    }

    /// The card rectangle of the 2D panel `panel` at `z`.
    fn place(&self, panel: Rect, z: f32) -> Option<Rect> {
        let magnification = self.magnification(z)?;
        Some(Rect::from_center_size(self.carry(panel.center(), z), panel.size() * magnification))
    }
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
    compensated_eye: Option<HeadOnEye>,
    footprint: Option<OutputFootprint>,
}

impl Output {
    fn bounds_at_depth(&self, z: f32) -> Option<Rect> {
        self.footprint.as_ref()?.bounds_at_depth(z)
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn realize(
    mut commands: Commands,
    settings: Res<CardViewSettings>,
    sights: Res<ViewSights>,
    outputs: GameplayOutputs,
    orbits: Query<&CardViewOrbit>,
    (time, softness): (Option<Res<Time>>, Look<BackdropBlur>),
    panels: Query<(
        Entity, &ParallaxPanel, &ParallaxLayerVisual, &Transform, &Visibility,
        Option<&PresentedForView>, Option<&InRoomInstance>, Option<&TiledParallax>, Option<&ParallaxWrap>,
        Option<&PortalCaptureParallaxLayerVisual>,
        Option<&SceneryLayout>,
    ), Without<SpatialBackdrop>>,
    images: Res<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FlatCardMaterial>>,
    (mut cache, mut areas): (ResMut<CardMeshes>, ResMut<PaintedAreas>),
    mut cards: Query<(&mut Mesh3d, CardSkinMut, &mut Transform,
        &mut GlobalTransform, &mut CardScope, &mut CardPaintDepth, &mut Visibility),
        (With<SpatialBackdrop>, Without<Camera2d>)>,
    mut by_source: Local<RetainedEntities<(Entity, Layer)>>,
    mut drawn_by: Local<Vec<Output>>,
    #[cfg(feature = "portal_render")] rigs: Query<&ambition_portal2d_presentation::PortalViewRig>,
    #[cfg(feature = "portal_render")] (captures, parallax_carry): (
        Option<Res<super::portal_windows::SpatialPortalCaptures>>,
        Option<Res<ambition_portal2d_presentation::PortalParallaxCarry>>,
    ),
) {
    by_source.reconcile(&mut commands, |(source, _)| panels.contains(*source));
    drawn_by.clear();
    for output in outputs.coverage() {
        let Some(footprint) = output.cards else { continue };
        let orbit = orbits.get(output.observer).copied().unwrap_or_default();
        let compensated_eye = (settings.projection == CardProjection::Orthographic
            && settings.mode == CardViewMode::SideOn
            && orbit.yaw_radians == 0.0 && orbit.pitch_radians == 0.0).then(|| HeadOnEye {
                center: output.frame.plane_center,
                distance: settings.eye_distance(footprint.logical_size.y * orbit.plane_scale(output.frame.orthographic_scale)),
            });
        drawn_by.push(Output {
            view: Some(output.observer),
            #[cfg(feature = "portal_render")]
            rig: None,
            lens: Lens::of_view(&settings, output.frame, &footprint, output.plane.as_ref()),
            compensated_eye,
            footprint: Some(footprint),
        });
    }
    #[cfg(feature = "portal_render")]
    if let Some(captures) = captures.as_deref() {
        for (rig, pose, perspective, footprint) in captures.sights() {
            let Ok(view) = rigs.get(rig) else { continue };
            let anchor = view.parallax_anchor();
            let back = pose.rotation * Vec3::Z;
            let compensated_eye = if !perspective && back.abs_diff_eq(Vec3::Z, 1e-5) {
                view.parallax_view_height().map(|height| HeadOnEye {
                    center: anchor, distance: settings.eye_distance(height),
                })
            } else {
                None
            };
            drawn_by.push(Output {
                view: None,
                rig: Some(rig),
                lens: Lens {
                    from: anchor, to: anchor, scale: 1.0, eye: pose.translation,
                    back, perspective,
                },
                compensated_eye,
                footprint,
            });
        }
    }

    // How far a portal carried the camera that the foreground has not followed.
    let carried = |lens: &Lens, output: &Output| {
        #[cfg(feature = "portal_render")]
        return parallax_carry.as_deref().map_or(Vec2::ZERO, |carry| carry.at(output.view, lens.from));
        #[cfg(not(feature = "portal_render"))]
        { let _ = (lens, output); Vec2::ZERO }
    };
    let elapsed_s = time.map_or(0.0, |time| time.elapsed_secs());
    let depth_of = |layer: &ParallaxLayerVisual, layout: Option<&SceneryLayout>| {
        layout.map_or_else(|| SceneryLayout::depth_from(layer.factor.x, layer.z), |layout| layout.depth()) * settings.scenery_depth
    };
    for (source, panel, layer, place, visibility, key, stamp, tiled, wrap, capture, layout) in &panels {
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
        let made = output.zip(image_size).filter(|_| !areas.is_blank(&panel.image)).and_then(|((output, lens), image_size)| {
            if let Some(layout) = layout {
                let layout = if seen_through_a_portal(layer) { *layout } else { layout.moved(carried(&lens, output)) };
                let depth = depth_of(layer, Some(&layout));
                let z = PLAY_PLANE_Z - depth;
                let sample = if let Some(eye) = output.compensated_eye {
                    layout.project(eye, output.bounds_at_depth(PLAY_PLANE_Z)?, depth, wrap, elapsed_s)?
                } else {
                    let seen = output.bounds_at_depth(z);
                    layout.covering(layout.sample(seen, wrap, elapsed_s)?, seen, wrap)
                };
                return Some((sample.rect, sample.texels, z, image_size, lens));
            }
            let size = panel.size?;
            let z = PLAY_PLANE_Z - depth_of(layer, None);
            let quad = lens.place(Rect::from_center_size(place.translation.truncate(), size), z)?;
            let about = lens.carry(lens.from, z);
            let covered = output.bounds_at_depth(z)
                .map_or(quad, |seen| cover(quad, seen, about, wrap.is_some()));
            let texels = panel.rect.filter(|_| tiled.is_some()).map(|texels| texels_over(covered, quad, texels));
            Some((covered, texels, z, image_size, lens))
        });
        let mut drawn = [None, None];
        if let Some((quad, texels, z, image_size, lens)) = made {
            // A texel region slides over the card, and its clear and solid
            // parts with it.
            let radius = panel.slot.and_then(|slot| {
                let blur = softness.stated_in(stamp.map(|room| room.0))?;
                let layer = match slot {
                    ParallaxLayerAsset::Sky => blur.sky,
                    ParallaxLayerAsset::FarBackplate => blur.far_backplate,
                    ParallaxLayerAsset::NearBackground => blur.near_background,
                    ParallaxLayerAsset::ForegroundAtmosphere => blur.foreground_atmosphere,
                    ParallaxLayerAsset::Foreground | ParallaxLayerAsset::Flat => return None,
                };
                Some(layer.unwrap_or(blur.radius))
            }).unwrap_or_default().max(0.0);
            // A soft edge can cross the bounds of a painted part.
            let whole = texels.is_some() || radius > 0.0;
            let solid = radius == 0.0 && panel.color.alpha() >= 1.0
                && if whole { areas.is_solid(&panel.image) } else { areas.has_solid(&panel.image) }
                && z < CORE_BEHIND
                && solid_hides_only_what_is_behind(depth_of(layer, layout), layer.z, panels.iter()
                    .filter(|other| other.0 != source && *other.4 != Visibility::Hidden)
                    .filter(|other| (other.5, other.6, other.9) == (key, stamp, capture))
                    .map(|other| (depth_of(other.2, other.10), other.2.z)));
            let parts = match (solid, solid && areas.is_solid(&panel.image)) {
                (false, _) => [Some(Part::Painted), None],
                (true, false) => [Some(Part::Edge), Some(Part::Solid)],
                (true, true) => [None, Some(Part::Solid)],
            };
            let mut shown = panel.clone();
            shown.rect = texels;
            drawn = parts.map(|part| part.map(|part| {
                let trimmed = (!whole).then(|| areas.mesh(&panel.image, part, panel.flip_x, &mut meshes)).flatten();
                let mesh = trimmed.unwrap_or_else(|| cache.quad(TextureQuad {
                    rect: Rect::from_corners(Vec2::ZERO, Vec2::ONE), page: Vec2::ONE,
                    size: Vec2::ONE, anchor: Vec2::ZERO, flip: [panel.flip_x, false],
                }, &mut meshes));
                let skin = cache.parallax_skin(source, &shown, image_size, radius, part == Part::Solid, &mut materials);
                if part == Part::Solid {
                    let behind = z - SOLID_SET_BACK;
                    (mesh, skin, lens.slide(quad, z, behind), behind)
                } else {
                    (mesh, skin, quad, z)
                }
            }));
        }
        for (part, drawn) in [Layer::Blended, Layer::Solid].into_iter().zip(drawn) {
            let old = by_source.get(&(source, part)).copied();
            let Some((mesh, skin, quad, z)) = drawn else {
                if let Some((.., mut visible)) = old.and_then(|card| cards.get_mut(card).ok()) {
                    visible.set_if_neq(Visibility::Hidden);
                }
                continue;
            };
            let card_place = Transform::from_translation(quad.center().extend(z)).with_scale(quad.size().extend(1.0));
            let scope = CardScope::Backdrop(source);
            // The card paints at the physical depth it is placed at, so it keeps
            // its place in the shared order of cards; the layer classification
            // only breaks ties between panels at one depth.
            let paint = physical_paint(z, layer.z);
            if let Some((mut old_mesh, mut old_skin, mut transform, mut global, mut old_scope, mut old_paint, mut visible)) =
                old.and_then(|card| cards.get_mut(card).ok())
            {
                old_mesh.set_if_neq(Mesh3d(mesh));
                old_skin.show(skin);
                transform.set_if_neq(card_place);
                global.set_if_neq(GlobalTransform::from(card_place));
                old_scope.set_if_neq(scope);
                old_paint.set_if_neq(paint);
                visible.set_if_neq(Visibility::Inherited);
            } else {
                let card = commands.spawn((
                    SpatialBackdrop, scope, Mesh3d(mesh), skin, card_place,
                    GlobalTransform::from(card_place), paint, Visibility::Inherited,
                    RenderLayers::none(), Name::new(match part {
                        Layer::Blended => "Spatial backdrop card",
                        Layer::Solid => "Solid backdrop card",
                    }),
                )).id();
                by_source.insert((source, part), card);
            }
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
    fn a_solid_part_is_seen_at_the_place_of_its_panel() {
        let quad = Rect::from_center_size(Vec2::new(260.0, 70.0), Vec2::splat(1500.0));
        for lens in [side_on(false), side_on(true), Lens { back: Vec3::new(0.3, 0.15, 1.0).normalize(), ..side_on(false) }] {
            let behind = lens.slide(quad, -600.0, -640.0);
            for (near, far) in [(quad.min, behind.min), (quad.max, behind.max)] {
                let (near, far) = (seen_on_play_plane(&lens, near, -600.0), seen_on_play_plane(&lens, far, -640.0));
                assert!(near.abs_diff_eq(far, 0.01), "{lens:?}: {near} != {far}");
            }
        }
    }

    #[test]
    fn only_the_backmost_panel_of_a_plane_has_a_solid_part() {
        let panels = [(16000.0, -20.0), (16000.0, -19.0), (600.0, -18.0)];
        let solid = |index: usize| {
            let (depth, order) = panels[index];
            let others = panels.iter().copied().enumerate().filter(|(other, _)| *other != index).map(|(_, panel)| panel);
            solid_hides_only_what_is_behind(depth, order, others)
        };
        assert_eq!([solid(0), solid(1), solid(2)], [true, false, true]);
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
        assert_eq!(covered.size(), Vec2::splat(100.0 * crate::rendering::parallax::scenery::MAX_COVER));
        assert_eq!(covered.center(), seen.center());
    }
}
