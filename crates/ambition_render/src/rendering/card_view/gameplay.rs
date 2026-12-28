use std::{any::TypeId, collections::HashSet};

use ambition_platformer2d_shared_tangle::camera_layers::{MainCamera, PrivateCameraLayer};
use ambition_sim_view::{LocalView, LocalViewId, PresentsView, ViewsOnHand};
use bevy::camera::visibility::{RenderLayers, VisibleEntities};
use bevy::camera::{CameraMainTextureUsages, ClearColorConfig, CompositingSpace, MsaaWriteback, RenderTarget, Viewport};
use bevy::ecs::system::SystemParam;
use bevy::prelude::{
    Camera, Camera2d, Changed, Commands, Component, DetectChanges, Entity, Has, Local, Mesh3d, Query, Ref,
    RemovedComponents, Res, UVec2, With, Without,
};
use bevy::render::view::Msaa;

use super::{CardViewCamera, CardViewSettings, PresentedViewFrames};
#[cfg(feature = "portal_render")]
use super::portal_windows::clipping::{PortalCaptureCut, PortalMeshClips};
use crate::rendering::camera::coverage::ReplacedPlaneCamera;
use crate::screen_effects::{ScreenEffectCamera, ScreenEffectSettings};

#[derive(Component, PartialEq, Eq)]
pub(crate) enum CardScope {
    Source(Entity),
    /// A card of a backdrop panel. The outputs that draw the panel in 2D draw
    /// the card. A capture does not cut it at its exit plane: the panel is
    /// composed for that capture.
    Backdrop(Entity),
}

/// Read the sources of cards that the gameplay cameras show.
#[derive(SystemParam)]
pub struct VisibleCardSources<'w, 's> {
    outputs: Query<'w, 's, (&'static Camera, &'static VisibleEntities), With<CardViewCamera>>,
    scopes: Query<'w, 's, &'static CardScope>,
}

impl VisibleCardSources<'_, '_> {
    /// Get one source for each visible card in each active gameplay output.
    pub fn iter(&self) -> impl Iterator<Item = Entity> + '_ {
        self.outputs.iter()
            .filter(|(camera, _)| camera.is_active)
            .flat_map(|(_, visible)| visible.iter(TypeId::of::<Mesh3d>()))
            .filter_map(|card| match self.scopes.get(*card).ok()? {
                CardScope::Source(source) => Some(*source),
                CardScope::Backdrop(_) => None,
            })
    }
}

#[derive(Component, PartialEq, Eq)]
pub(crate) struct PlaneCameraForCard(pub Entity);

/// Use the gameplay viewport, target, and stack settings for the card view.
/// Keep the plane camera for systems that calculate placement in 2D.
pub(super) fn route_card_outputs(
    mut commands: Commands,
    frames: Res<PresentedViewFrames>,
    settings: Res<CardViewSettings>,
    views: Query<Entity, With<LocalView>>,
    mut plane_cameras: Query<
        (
            Entity,
            &mut Camera,
            &RenderTarget,
            Option<&PresentsView>,
            &CameraMainTextureUsages,
            Option<&CompositingSpace>,
            Option<&Msaa>,
            Has<ScreenEffectCamera>,
        ),
        (With<MainCamera>, With<Camera2d>, Without<CardViewCamera>),
    >,
    mut card_cameras: Query<
        (
            Entity,
            &PresentsView,
            &mut Camera,
            &mut RenderTarget,
            &mut CameraMainTextureUsages,
            Option<&CompositingSpace>,
            Option<&Msaa>,
            Option<&PlaneCameraForCard>,
            Has<ScreenEffectCamera>,
        ),
        With<CardViewCamera>,
    >,
    mut hidden: Local<HashSet<Entity>>,
    mut selected: Local<HashSet<Entity>>,
) {
    selected.clear();
    let on_hand = ViewsOnHand::survey(views.iter());
    for (rig, view, mut card, mut target, mut usages, space, msaa, plane_link, has_filter) in &mut card_cameras {
        let source = plane_cameras
            .iter_mut()
            .find(|(id, camera, target, link, ..)| {
                matches!(target, RenderTarget::Window(_) | RenderTarget::Image(_))
                    && (camera.is_active || hidden.contains(id))
                    && on_hand.presented_by(link.copied()) == Some(view.0)
            });
        let Some((entity, mut plane, plane_target, _, plane_usages, plane_space, plane_msaa, plane_filter)) =
            source.filter(|_| frames.of(view.0).is_some())
        else {
            if card.is_active {
                card.is_active = false;
            }
            if plane_link.is_some() {
                commands.entity(rig).remove::<PlaneCameraForCard>();
            }
            if has_filter {
                commands.entity(rig).remove::<(ScreenEffectCamera, ScreenEffectSettings)>();
            }
            continue;
        };
        let replacing = settings.mode.replaces_plane();
        let (active, order, viewport, clear_color, writeback) = if replacing {
            (true, plane.order, plane.viewport.clone(), plane.clear_color, plane.msaa_writeback)
        } else {
            let viewport = inset_viewport(&plane, &settings);
            (viewport.is_some(), plane.order.saturating_add(1).max(6), viewport, ClearColorConfig::None, MsaaWriteback::Auto)
        };
        if card.is_active != active || card.order != order || !same_viewport(&card.viewport, &viewport)
            || !same_clear_color(card.clear_color, clear_color) || card.msaa_writeback != writeback
        {
            card.is_active = active;
            card.order = order;
            card.viewport = viewport;
            card.clear_color = clear_color;
            card.msaa_writeback = writeback;
        }
        if target.normalize(None) != plane_target.normalize(None) {
            *target = plane_target.clone();
        }
        if usages.0 != plane_usages.0 {
            usages.0 = plane_usages.0;
        }
        if let Some(samples) = plane_msaa.filter(|samples| Some(*samples) != msaa) {
            commands.entity(rig).insert(*samples);
        }
        if space != plane_space {
            if let Some(space) = plane_space {
                commands.entity(rig).insert(*space);
            } else {
                commands.entity(rig).remove::<CompositingSpace>();
            }
        }
        if plane_link.is_none_or(|previous| previous.0 != entity) {
            commands.entity(rig).insert(PlaneCameraForCard(entity));
        }
        if has_filter != plane_filter {
            if plane_filter {
                commands.entity(rig).insert(ScreenEffectCamera);
            } else {
                commands.entity(rig).remove::<(ScreenEffectCamera, ScreenEffectSettings)>();
            }
        }
        if replacing {
            if plane.is_active {
                plane.is_active = false;
            }
            if !hidden.contains(&entity) {
                commands.entity(entity).insert(ReplacedPlaneCamera);
            }
            selected.insert(entity);
        }
    }

    for entity in hidden.difference(&selected) {
        if let Ok((_, mut camera, ..)) = plane_cameras.get_mut(*entity) {
            camera.is_active = true;
            commands.entity(*entity).remove::<ReplacedPlaneCamera>();
        }
    }
    std::mem::swap(&mut *hidden, &mut *selected);
}

fn same_viewport(a: &Option<Viewport>, b: &Option<Viewport>) -> bool {
    let rect = |viewport: &Option<Viewport>| {
        viewport.as_ref().map(|v| (v.physical_position, v.physical_size, v.depth.clone()))
    };
    rect(a) == rect(b)
}

fn same_clear_color(a: ClearColorConfig, b: ClearColorConfig) -> bool {
    use ClearColorConfig::{Custom, Default, None};
    match (a, b) {
        (Custom(a), Custom(b)) => a == b,
        (Default, Default) | (None, None) => true,
        _ => false,
    }
}

fn inset_viewport(plane: &Camera, settings: &CardViewSettings) -> Option<Viewport> {
    let size = plane.physical_viewport_size()?;
    let origin = plane.viewport.as_ref().map_or(UVec2::ZERO, |v| v.physical_position);
    let inset = settings.inset_size(size)?;
    Some(Viewport { physical_position: origin + size - inset, physical_size: inset, ..Default::default() })
}

#[cfg(feature = "portal_render")]
type OriginalCard = (Without<CardViewCamera>, Without<PortalCaptureCut>);
#[cfg(not(feature = "portal_render"))]
type OriginalCard = Without<CardViewCamera>;

/// Use the plane camera's isolation mask to select cards in its view.
///
/// A card is asked again when its source's layers, its scope or its own layers
/// changed, and every card when the routes changed or one of them clips.
#[allow(clippy::too_many_arguments)]
pub(super) fn isolate_cards(
    views: Query<(Entity, &LocalViewId), With<LocalView>>,
    mut card_cameras: Query<
        (Entity, &PresentsView, &PlaneCameraForCard, &Camera, &mut RenderLayers),
        (With<CardViewCamera>, Without<CardScope>),
    >,
    sources: Query<Option<&RenderLayers>, (Without<CardScope>, Without<CardViewCamera>)>,
    changed_sources: Query<Entity, (Changed<RenderLayers>, Without<CardScope>, Without<CardViewCamera>)>,
    mut lost_layers: RemovedComponents<RenderLayers>,
    mut cards: Query<(Entity, Ref<CardScope>, &mut RenderLayers), OriginalCard>,
    mut memberships: Local<Vec<usize>>,
    mut last_routes: Local<Vec<(usize, RenderLayers)>>,
    #[cfg(feature = "portal_render")] captures: Option<Res<super::portal_windows::SpatialPortalCaptures>>,
    #[cfg(feature = "portal_render")] mut clips: PortalMeshClips,
) {
    struct Route<'a> {
        mask: &'a RenderLayers,
        slot: usize,
        #[cfg(feature = "portal_render")]
        clip: Option<bevy::prelude::Vec4>,
    }

    let world = RenderLayers::default();
    let mut active = Vec::new();
    for (_, view, plane, camera, mut layers) in &mut card_cameras {
        if !camera.is_active {
            continue;
        }
        let Ok((_, id)) = views.get(view.0) else {
            continue;
        };
        let Ok(mask) = sources.get(plane.0) else {
            continue;
        };
        let slot = PrivateCameraLayer::CardOutput.at(usize::from(id.0));
        let desired = RenderLayers::none().with(slot);
        if *layers != desired {
            *layers = desired;
        }
        active.push(Route {
            mask: mask.unwrap_or(&world),
            slot,
            #[cfg(feature = "portal_render")]
            clip: None,
        });
    }
    #[cfg(feature = "portal_render")]
    if let Some(captures) = captures {
        for (plane, slot, clip) in captures.routes() {
            if let Ok(mask) = sources.get(plane) {
                active.push(Route { mask: mask.unwrap_or(&world), slot, clip });
            }
        }
    }

    active.sort_unstable_by_key(|route| route.slot);
    #[cfg(feature = "portal_render")]
    clips.begin();
    let mut every_card = lost_layers.read().count() > 0;
    #[cfg(feature = "portal_render")]
    {
        every_card |= active.iter().any(|route| route.clip.is_some());
    }
    if !last_routes.iter().map(|(slot, mask)| (*slot, mask)).eq(active.iter().map(|route| (route.slot, route.mask))) {
        *last_routes = active.iter().map(|route| (route.slot, route.mask.clone())).collect();
        every_card = true;
    }
    let mut changed_sources: Vec<Entity> = changed_sources.iter().collect();
    changed_sources.sort_unstable();
    // The cards share a few masks, so each is made once.
    let mut masks: Vec<(Vec<usize>, RenderLayers)> = Vec::new();
    for (_card, scope, mut layers) in &mut cards {
        let (CardScope::Source(source) | CardScope::Backdrop(source)) = &*scope;
        if !every_card && !scope.is_changed() && !layers.is_changed() && changed_sources.binary_search(source).is_err() {
            continue;
        }
        memberships.clear();
        for route in &active {
            let shown = match &*scope {
                CardScope::Source(source) => {
                    if !sources.get(*source).is_ok_and(|layers| route.mask.intersects(layers.unwrap_or(&world))) {
                        continue;
                    }
                    #[cfg(feature = "portal_render")]
                    if let Some(plane) = route.clip {
                        if !clips.admit(_card, *source, route.slot, plane) {
                            continue;
                        }
                    }
                    true
                }
                CardScope::Backdrop(panel) => {
                    sources.get(*panel).is_ok_and(|layers| route.mask.intersects(layers.unwrap_or(&world)))
                }
            };
            if shown {
                memberships.push(route.slot);
            }
        }
        let known = masks.iter().position(|(slots, _)| *slots == *memberships).unwrap_or_else(|| {
            masks.push((memberships.clone(), RenderLayers::from_layers(&memberships)));
            masks.len() - 1
        });
        let mask = &masks[known].1;
        if *layers != *mask {
            *layers = mask.clone();
        }
    }
    #[cfg(feature = "portal_render")]
    clips.finish();
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance, RoomInstanceRoot};
    use ambition_sim_view::camera_snapshot::{ResolvedCameraFrame, ResolvedCameraSnapshot};
    use crate::rendering::camera::PresentedViewFrame;
    use crate::rendering::card_view::{
        card_outputs_enabled,
        drawings::{realize_card_drawings, CardDrawing},
        retire_card_outputs, CardMeshes, CardViewMode,
    };
    use crate::rendering::retained_drawings::DrawingScope;
    use crate::rendering::view_isolation::{isolate_live_rooms, isolate_per_view_projections};
    use bevy::camera::Viewport;
    use bevy::gizmos::{retained::Gizmo, GizmoAsset};
    use bevy::prelude::{App, Assets, Image, IntoScheduleConfigs, PostUpdate, UVec2, Vec2};

    #[test]
    fn a_comparison_inset_uses_its_plane_target_and_default_visibility() {
        let mut app = App::new();
        app.insert_resource(CardViewSettings::for_game(CardViewMode::Inset))
            .init_resource::<Assets<Image>>()
            .add_systems(PostUpdate, (route_card_outputs, isolate_cards).chain());
        let world = app.world_mut();
        let image = world.resource_mut::<Assets<Image>>().add(Image::default());
        let view = world.spawn((LocalView, LocalViewId::FIRST)).id();
        world.insert_resource(PresentedViewFrames::of_views(vec![(
            view,
            PresentedViewFrame {
                room: LiveRoomInstance::ACTIVATION,
                plane_center: Vec2::ZERO,
                roll_radians: 0.0,
                orthographic_scale: 1.0,
            },
        )]));
        let plane = world.spawn((
            Camera2d,
            Camera {
                viewport: Some(Viewport {
                    physical_position: UVec2::new(200, 100),
                    physical_size: UVec2::new(800, 400),
                    ..Default::default()
                }),
                ..Default::default()
            },
            MainCamera,
            PresentsView(view),
            RenderTarget::Image(image.clone().into()),
            ScreenEffectCamera,
            Msaa::Off,
        )).id();
        let inset = world.spawn((
            CardViewCamera,
            Camera::default(),
            PresentsView(view),
            RenderLayers::none(),
            Msaa::Sample4,
        )).id();
        let world_sprite = world.spawn_empty().id();
        let private_sprite = world.spawn(RenderLayers::none().with(123)).id();
        let visible_card = world.spawn((CardScope::Source(world_sprite), RenderLayers::none())).id();
        let private_card = world.spawn((CardScope::Source(private_sprite), RenderLayers::none())).id();

        world.run_schedule(PostUpdate);

        assert!(world.get::<Camera>(plane).unwrap().is_active);
        assert_eq!(world.get::<RenderTarget>(inset).unwrap().as_image(), Some(&image));
        assert!(world.get::<ScreenEffectCamera>(inset).is_some());
        assert_eq!(world.get::<Msaa>(inset), Some(&Msaa::Off));
        let camera = world.get::<Camera>(inset).unwrap();
        assert!(camera.is_active);
        let viewport = camera.viewport.as_ref().unwrap();
        assert_eq!(viewport.physical_size, UVec2::new(384, 192));
        assert_eq!(viewport.physical_position, UVec2::new(616, 308));
        let mask = world.get::<RenderLayers>(inset).unwrap();
        assert!(mask.intersects(world.get::<RenderLayers>(visible_card).unwrap()));
        assert!(!mask.intersects(world.get::<RenderLayers>(private_card).unwrap()));
    }

    #[test]
    fn two_card_outputs_keep_their_viewports_and_release_the_plane_on_switch() {
        let mut app = App::new();
        app.insert_resource(CardViewSettings::gameplay())
            .init_resource::<CardMeshes>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<GizmoAsset>>()
            .add_systems(
                PostUpdate,
                (
                    retire_card_outputs,
                    route_card_outputs,
                    isolate_per_view_projections,
                    isolate_live_rooms,
                    realize_card_drawings.run_if(card_outputs_enabled),
                    isolate_cards,
                ).chain(),
            );
        let world = app.world_mut();
        let image = world.resource_mut::<Assets<Image>>().add(Image::default());
        let rooms = [
            LiveRoomInstance::ACTIVATION,
            LiveRoomInstance::ACTIVATION.next(),
        ];
        let mut frames = Vec::new();
        let mut outputs = Vec::new();
        for (index, room) in rooms.into_iter().enumerate() {
            world.spawn((RoomInstanceRoot, room));
            let view = world.spawn((
                LocalView,
                LocalViewId(index as u8),
                ResolvedCameraSnapshot(Some(ResolvedCameraFrame {
                    room,
                    snapshot: Default::default(),
                    follow_world: Default::default(),
                })),
            )).id();
            let origin = UVec2::new(index as u32 * 600, 0);
            let plane = world
                .spawn((
                    MainCamera,
                    Camera2d,
                    Camera {
                        order: index as isize,
                        viewport: Some(Viewport {
                            physical_position: origin,
                            physical_size: UVec2::new(600, 600),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    PresentsView(view),
                ))
                .id();
            if index == 1 {
                world.entity_mut(plane).insert(RenderTarget::Image(image.clone().into()));
            }
            let card = world
                .spawn((
                    CardViewCamera,
                    Camera::default(),
                    PresentsView(view),
                    RenderLayers::none(),
                ))
                .id();
            let source = world.spawn(InRoomInstance(room)).id();
            let model = world
                .spawn((CardScope::Source(source), RenderLayers::none()))
                .id();
            let lines = world.resource_mut::<Assets<GizmoAsset>>().add(GizmoAsset::new());
            let gizmo = Gizmo { handle: lines, ..Default::default() };
            let drawing = if index == 0 {
                world.spawn((DrawingScope::Room(room), InRoomInstance(room), gizmo))
            } else {
                world.spawn((DrawingScope::View(view), ambition_sim_view::PresentedForView(view), gizmo))
            }.id();
            frames.push((
                view,
                PresentedViewFrame {
                    room,
                    plane_center: Vec2::ZERO,
                    roll_radians: 0.0,
                    orthographic_scale: 1.0,
                },
            ));
            outputs.push((plane, card, model, origin, drawing));
        }
        world.insert_resource(PresentedViewFrames::of_views(frames));
        world.run_schedule(PostUpdate);
        let drawings = |world: &mut bevy::prelude::World| {
            world.query_filtered::<(Entity, &CardScope), With<CardDrawing>>().iter(world)
                .map(|(entity, scope)| match *scope {
                    CardScope::Source(source) => (source, entity),
                    CardScope::Backdrop(_) => unreachable!(),
                }).collect::<std::collections::BTreeMap<_, _>>()
        };
        let retained = drawings(world);
        for (index, &(plane, card, model, origin, drawing)) in outputs.iter().enumerate() {
            assert!(!world.get::<Camera>(plane).unwrap().is_active);
            assert!(world.get::<ReplacedPlaneCamera>(plane).is_some());
            let camera = world.get::<Camera>(card).unwrap();
            assert!(camera.is_active);
            assert_eq!(camera.viewport.as_ref().unwrap().physical_position, origin);
            let target = world.get::<RenderTarget>(card).unwrap();
            if index == 1 {
                assert_eq!(target.as_image(), Some(&image));
            } else {
                assert!(matches!(target, RenderTarget::Window(_)));
            }
            let layers = world.get::<RenderLayers>(model).unwrap();
            assert!(layers.intersects(world.get::<RenderLayers>(card).unwrap()));
            assert!(!layers.intersects(world.get::<RenderLayers>(outputs[1 - index].1).unwrap()));
            let product = retained[&drawing];
            let layers = world.get::<RenderLayers>(product).unwrap();
            assert!(layers.intersects(world.get::<RenderLayers>(card).unwrap()));
            assert!(!layers.intersects(world.get::<RenderLayers>(outputs[1 - index].1).unwrap()));
            assert_eq!(world.get::<Gizmo>(product).unwrap().handle, world.get::<Gizmo>(drawing).unwrap().handle);
        }
        world.run_schedule(PostUpdate);
        assert_eq!(drawings(world), retained);

        world.resource_mut::<CardViewSettings>().mode = CardViewMode::Plane;
        world.run_schedule(PostUpdate);
        for (plane, card, model, _, drawing) in outputs {
            assert!(world.get::<Camera>(plane).unwrap().is_active);
            assert!(world.get::<ReplacedPlaneCamera>(plane).is_none());
            assert!(world.get::<Camera>(card).is_none());
            assert!(world.get::<CardScope>(model).is_none());
            assert!(world.get::<Gizmo>(drawing).is_some());
        }
        assert!(drawings(world).is_empty());
    }
}
